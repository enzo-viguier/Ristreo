//! Commandes du J3 : envoi par e-mail et relances, messagerie SMTP, CSV des clients,
//! acceptation d'un devis avec options, liste des thèmes. Le verrou de la base n'est jamais
//! tenu pendant un envoi : lecture, verrou relâché, envoi, puis nouveau verrou pour le journal.

use crate::pa::sha256;
use std::path::PathBuf;

use chrono::NaiveDate;
use ristreo_domaine::{
    ConfigSmtp, Courriel, DocumentFige, Penalites, THEMES, TypeDocument, courriel_document,
    courriel_relance, penalites,
};
use ristreo_stockage::{
    ApercuImport, Base, ChoixDoublon, Envoi, GenreEnvoi, RapportImport, ResumeDocument,
};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::Etat;
use crate::commandes::{R, aujourdhui, base, horodatage, texte};
use crate::email::{self, MotDePasse};

const REGLAGE_SMTP: &str = "smtp";

#[derive(Serialize)]
pub struct Theme {
    id: &'static str,
    libelle: &'static str,
}

#[tauri::command]
pub fn themes() -> Vec<Theme> {
    THEMES
        .iter()
        .map(|(id, libelle)| Theme { id, libelle })
        .collect()
}

// --- Acceptation d'un devis ---

#[tauri::command]
pub async fn accepter_devis(etat: State<'_, Etat>, id: Uuid, options: Vec<usize>) -> R<()> {
    base(&etat)?
        .accepter_devis(id, &options, &horodatage())
        .map_err(texte)
}

// --- Messagerie (SMTP) ---

#[derive(Serialize)]
pub struct EtatSmtp {
    config: Option<ConfigSmtp>,
    /// Mot de passe présent dans le trousseau (jamais renvoyé).
    mot_de_passe: bool,
}

#[tauri::command]
pub async fn config_smtp(etat: State<'_, Etat>) -> R<EtatSmtp> {
    let config: Option<ConfigSmtp> = base(&etat)?.reglage(REGLAGE_SMTP).map_err(texte)?;
    // Le trousseau peut bloquer (invite du système) : hors des fils de l'interface.
    let c = config.clone();
    let mot_de_passe = tauri::async_runtime::spawn_blocking(move || {
        c.as_ref()
            .is_some_and(|c| email::lire_mot_de_passe(c).is_ok())
    })
    .await
    .map_err(texte)?;
    Ok(EtatSmtp {
        config,
        mot_de_passe,
    })
}

/// `mot_de_passe` : `None` garde celui du trousseau.
#[tauri::command]
pub async fn enregistrer_smtp(
    etat: State<'_, Etat>,
    config: ConfigSmtp,
    mot_de_passe: Option<String>,
) -> R<()> {
    config.verifier().map_err(texte)?;
    let ancienne = config_enregistree(&etat).ok();
    let nouvelle = config.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(m) = mot_de_passe.filter(|m| !m.is_empty()) {
            email::enregistrer_mot_de_passe(&nouvelle, &MotDePasse(m))?;
        }
        // Compte ou serveur changé : l'ancien secret ne reste pas dans le trousseau.
        if let Some(a) =
            ancienne.filter(|a| a.utilisateur != nouvelle.utilisateur || a.hote != nouvelle.hote)
        {
            email::oublier_mot_de_passe(&a)?;
        }
        Ok::<(), String>(())
    })
    .await
    .map_err(texte)??;
    base(&etat)?
        .enregistrer_reglage(REGLAGE_SMTP, &config)
        .map_err(texte)
}

fn config_enregistree(etat: &State<'_, Etat>) -> R<ConfigSmtp> {
    base(etat)?
        .reglage::<ConfigSmtp>(REGLAGE_SMTP)
        .map_err(texte)?
        .ok_or_else(|| "Configurez d'abord la messagerie dans Paramètres → Messagerie.".into())
}

/// Envoie un message d'essai à l'adresse d'expédition.
#[tauri::command]
pub async fn tester_smtp(etat: State<'_, Etat>) -> R<String> {
    let config = config_enregistree(&etat)?;
    let courriel = Courriel {
        destinataires: vec![config.expediteur.clone()],
        objet: "Ristréo : message d'essai".into(),
        corps: "La messagerie de Ristréo est bien configurée.".into(),
    };
    tauri::async_runtime::spawn_blocking(move || {
        let mdp = email::lire_mot_de_passe(&config)?;
        let transport = email::transport(&config, &mdp)?;
        email::envoyer_smtp(&transport, &config, &courriel, None)?;
        Ok(format!("Message d'essai envoyé à {}.", config.expediteur))
    })
    .await
    .map_err(texte)?
}

#[tauri::command]
pub async fn oublier_smtp(etat: State<'_, Etat>) -> R<()> {
    if let Ok(config) = config_enregistree(&etat) {
        email::oublier_mot_de_passe(&config)?;
    }
    Ok(())
}

// --- Envoi d'un document ou d'une relance ---

#[derive(Serialize)]
pub struct PreparationEnvoi {
    courriel: Courriel,
    /// FACTURE §9.2 : facture entre entreprises, l'e-mail ne suffira plus à l'échéance.
    alerte: Option<String>,
    smtp: bool,
    penalites: Option<Penalites>,
    /// Facture déposée ou à déposer auprès de la plateforme agréée : l'e-mail n'en est qu'une copie.
    pa: Option<ristreo_domaine::EtatPa>,
}

fn alerte_b2b(base: &Base, fige: &DocumentFige, jour: NaiveDate) -> R<Option<String>> {
    if fige.document.type_document == TypeDocument::Devis || !fige.client.est_professionnel() {
        return Ok(None);
    }
    let regles = base.regles().map_err(texte)?;
    Ok(Some(
        regles
            .valeur("alerte.email.facturation_electronique", jour)
            .map_err(texte)?
            .to_string(),
    ))
}

fn emis(base: &Base, id: Uuid) -> R<DocumentFige> {
    base.document_fige(id).map_err(|e| match e {
        ristreo_stockage::Error::Introuvable => {
            "Validez la facture ou envoyez le devis avant de l'envoyer par e-mail.".to_string()
        }
        autre => autre.to_string(),
    })
}

/// Facture échue (reste dû, pénalités au jour) ; erreur si elle ne l'est pas.
fn echue(base: &Base, id: Uuid, jour: NaiveDate) -> R<(ResumeDocument, Penalites)> {
    let resume = base
        .factures_echues(jour)
        .map_err(texte)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or("Cette facture n'est pas échue, ou elle est payée : pas de relance.")?;
    let fige = base.document_fige(id).map_err(texte)?;
    let regles = base.regles().map_err(texte)?;
    let mise_en_demeure = base.premiere_relance(id).map_err(texte)?;
    let p = penalites(&fige, resume.reste_du(), mise_en_demeure, jour, &regles);
    Ok((resume, p))
}

#[tauri::command]
pub async fn preparer_envoi(etat: State<'_, Etat>, id: Uuid, relance: bool) -> R<PreparationEnvoi> {
    let jour = aujourdhui();
    let base = base(&etat)?;
    let fige = emis(&base, id)?;
    let regles = base.regles().map_err(texte)?;
    let (courriel, p) = if relance {
        let (resume, p) = echue(&base, id, jour)?;
        (
            courriel_relance(&fige, resume.reste_du(), &p, &regles, jour).map_err(texte)?,
            Some(p),
        )
    } else {
        (
            courriel_document(&fige, &regles, jour).map_err(texte)?,
            None,
        )
    };
    Ok(PreparationEnvoi {
        courriel,
        alerte: alerte_b2b(&base, &fige, jour)?,
        smtp: base
            .reglage::<ConfigSmtp>(REGLAGE_SMTP)
            .map_err(texte)?
            .is_some(),
        penalites: p,
        pa: base.etat_pa(id).map_err(texte)?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Smtp,
    Messagerie,
}

#[derive(Serialize)]
pub struct ResultatEnvoi {
    message: String,
}

fn dossier_documents(app: &tauri::AppHandle) -> R<PathBuf> {
    let dossier = app.path().document_dir().map_err(texte)?.join("Ristréo");
    std::fs::create_dir_all(&dossier).map_err(texte)?;
    Ok(dossier)
}

#[tauri::command]
pub async fn envoyer(
    app: tauri::AppHandle,
    etat: State<'_, Etat>,
    id: Uuid,
    courriel: Courriel,
    relance: bool,
    mode: Mode,
) -> R<ResultatEnvoi> {
    let jour = aujourdhui();
    let (numero, pdf, config, montant_penalites) = {
        let base = base(&etat)?;
        let fige = emis(&base, id)?;
        let pdf = base.pdf(id).map_err(texte)?.ok_or("PDF introuvable.")?;
        let config: Option<ConfigSmtp> = base.reglage(REGLAGE_SMTP).map_err(texte)?;
        let montant = if relance {
            echue(&base, id, jour)?.1.montant
        } else {
            None
        };
        (
            fige.numero().unwrap_or_default().to_string(),
            pdf,
            config,
            montant,
        )
    };
    let nom = format!("{numero}.pdf");
    let message = match mode {
        Mode::Smtp => {
            let config =
                config.ok_or("Configurez d'abord la messagerie dans Paramètres → Messagerie.")?;
            let (c, p, n) = (courriel.clone(), pdf.clone(), nom.clone());
            tauri::async_runtime::spawn_blocking(move || {
                let mdp = email::lire_mot_de_passe(&config)?;
                let transport = email::transport(&config, &mdp)?;
                email::envoyer_smtp(&transport, &config, &c, Some((&n, &p)))
            })
            .await
            .map_err(texte)??;
            format!("E-mail envoyé à {}.", courriel.destinataires.join(", "))
        }
        Mode::Messagerie => {
            // Le PDF ne peut pas passer par `mailto:` : il est exporté et montré pour être joint.
            let chemin = dossier_documents(&app)?.join(&nom);
            std::fs::write(&chemin, &pdf).map_err(texte)?;
            let (url, tronque) = email::mailto(&courriel);
            app.opener()
                .open_url(url, None::<&str>)
                .map_err(|_| "Aucune messagerie n'a pu être ouverte sur cet ordinateur.")?;
            app.opener().reveal_item_in_dir(&chemin).ok();
            let mut m = format!(
                "Message préparé dans votre messagerie : joignez le PDF {}.",
                chemin.display()
            );
            if tronque {
                m.push_str(" Le texte était trop long et a été raccourci : complétez-le.");
            }
            m
        }
    };
    let envoi = Envoi {
        genre: if relance {
            GenreEnvoi::Relance
        } else {
            GenreEnvoi::Document
        },
        mode: match mode {
            Mode::Smtp => "smtp",
            Mode::Messagerie => "messagerie",
        }
        .into(),
        destinataires: courriel.destinataires,
        objet: courriel.objet,
        sha256_pdf: Some(sha256(&pdf)),
        penalites: montant_penalites,
        horodatage: String::new(),
    };
    // Journal écrit après l'envoi, jamais avant (ADR 0004).
    let journal = base(&etat).and_then(|mut b| {
        b.journaliser_envoi(id, &envoi, &horodatage())
            .map_err(texte)
    });
    if let Err(e) = journal {
        // Le message est parti : ne pas pousser à un second envoi.
        return Ok(ResultatEnvoi {
            message: format!(
                "{message} Attention : l'envoi n'a pas pu être noté dans le journal ({e}) ; ne le renvoyez pas."
            ),
        });
    }
    Ok(ResultatEnvoi { message })
}

#[derive(Serialize)]
pub struct LigneRelance {
    resume: ResumeDocument,
    echeance: Option<NaiveDate>,
    reste_du: rust_decimal::Decimal,
    penalites: Penalites,
    relances: usize,
    derniere_relance: Option<String>,
}

#[tauri::command]
pub async fn relances(etat: State<'_, Etat>) -> R<Vec<LigneRelance>> {
    let jour = aujourdhui();
    let base = base(&etat)?;
    let regles = base.regles().map_err(texte)?;
    base.factures_echues(jour)
        .map_err(texte)?
        .into_iter()
        .map(|resume| {
            let fige = base.document_fige(resume.id).map_err(texte)?;
            let envois = base.envois(resume.id).map_err(texte)?;
            let relances: Vec<_> = envois
                .iter()
                .filter(|e| e.genre == GenreEnvoi::Relance)
                .collect();
            let mise_en_demeure = ristreo_stockage::premiere_relance(&envois);
            let reste_du = resume.reste_du();
            Ok(LigneRelance {
                penalites: penalites(&fige, reste_du, mise_en_demeure, jour, &regles),
                echeance: fige.date_echeance,
                reste_du,
                relances: relances.len(),
                derniere_relance: relances.last().map(|e| e.horodatage.clone()),
                resume,
            })
        })
        .collect()
}

// --- CSV des clients ---

#[tauri::command]
pub async fn exporter_clients(app: tauri::AppHandle, etat: State<'_, Etat>) -> R<String> {
    let csv = base(&etat)?.exporter_clients_csv().map_err(texte)?;
    let chemin =
        dossier_documents(&app)?.join(format!("clients-{}.csv", aujourdhui().format("%Y-%m-%d")));
    std::fs::write(&chemin, csv).map_err(texte)?;
    app.opener().reveal_item_in_dir(&chemin).ok();
    Ok(chemin.display().to_string())
}

#[tauri::command]
pub async fn analyser_import_clients(etat: State<'_, Etat>, octets: Vec<u8>) -> R<ApercuImport> {
    base(&etat)?.analyser_import_clients(&octets).map_err(texte)
}

#[tauri::command]
pub async fn importer_clients(
    etat: State<'_, Etat>,
    apercu: ApercuImport,
    choix: Vec<ChoixDoublon>,
) -> R<RapportImport> {
    base(&etat)?
        .importer_clients(&apercu, &choix)
        .map_err(texte)
}
