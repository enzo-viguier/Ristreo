//! Commandes du J4 : plateforme agréée (réglage, file d'envoi, statuts), encaissements,
//! annuaire, factures reçues, e-reporting, règles à renouveler. Tout appel à la PA se fait hors
//! des fils de l'interface, verrou de la base relâché.

use chrono::{Datelike, Days, NaiveDate};
use ristreo_domaine::{
    CodeStatut, ConfigPa, EReporting, Encaissement, EntreeAnnuaire, GenreEReporting, Periode,
    encaissement_a_transmettre, ereporting_paiements, ereporting_transactions, periode_calendaire,
    periode_paiements, regle_concerne, regles_a_renouveler, ventiler,
};
use ristreo_stockage::{DeclarationEnregistree, LigneFile, ResumeRecue, StatutHistorise};
use rust_decimal::Decimal;
use serde::Serialize;
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::Etat;
use crate::commandes::{R, aujourdhui, base, horodatage, texte};
use crate::pa::{self, Secret, pompe};

/// Préavis du bandeau « règles à renouveler » (constante d'interface, sans portée légale).
const PREAVIS_JOURS: u64 = 30;

#[derive(Serialize)]
pub struct EtatConfigPa {
    config: ConfigPa,
    /// Un secret est au trousseau.
    secret: bool,
    /// Libellés des statuts (règles `libelle.statut_pa.*`) et alertes, à la date du jour.
    libelles: Vec<(CodeStatut, String)>,
    alerte_simulee: String,
    depot_conseille: String,
}

#[tauri::command]
pub async fn config_pa(etat: State<'_, Etat>) -> R<EtatConfigPa> {
    let jour = aujourdhui();
    let (config, regles) = {
        let b = base(&etat)?;
        (pa::config(&b)?, b.regles().map_err(texte)?)
    };
    let c = config.clone();
    let secret = tauri::async_runtime::spawn_blocking(move || {
        c.configuree() && pa::lire_secret(&c).ok().flatten().is_some()
    })
    .await
    .map_err(texte)?;
    let libelle = |cle: &str| regles.valeur(cle, jour).map(str::to_string).map_err(texte);
    let libelles = [
        CodeStatut::Deposee,
        CodeStatut::Rejetee,
        CodeStatut::Refusee,
        CodeStatut::Encaissee,
        CodeStatut::Acceptee,
        CodeStatut::Autre,
    ]
    .into_iter()
    .map(|c| Ok((c, libelle(&format!("libelle.statut_pa.{}", c.cle()))?)))
    .collect::<R<Vec<_>>>()?;
    Ok(EtatConfigPa {
        config,
        secret,
        libelles,
        alerte_simulee: libelle("alerte.pa.simulee")?,
        depot_conseille: libelle("alerte.pa.depot_conseille")?,
    })
}

/// `secret` : `None` garde celui du trousseau. Seules « aucune » et « simulee » existent au J4.
#[tauri::command]
pub async fn enregistrer_pa(
    app: tauri::AppHandle,
    etat: State<'_, Etat>,
    config: ConfigPa,
    secret: Option<String>,
) -> R<()> {
    if !matches!(config.plateforme.as_str(), "aucune" | "simulee") {
        return Err(format!(
            "Aucun adaptateur pour la plateforme « {} » dans cette version.",
            config.plateforme
        ));
    }
    let ancienne = pa::config(&*base(&etat)?)?;
    let ancienne_plateforme = ancienne.plateforme.clone();
    let nouvelle = config.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(s) = secret.filter(|s| !s.is_empty()) {
            pa::enregistrer_secret(&nouvelle, &Secret(s))?;
        }
        // Plateforme ou compte changé : l'ancien secret ne reste pas dans le trousseau.
        if ancienne.configuree()
            && (ancienne.plateforme != nouvelle.plateforme
                || ancienne.identifiant_compte != nouvelle.identifiant_compte)
        {
            pa::oublier_secret(&ancienne)?;
        }
        Ok::<(), String>(())
    })
    .await
    .map_err(texte)??;
    pa::enregistrer_config(&*base(&etat)?, &config)?;
    // Nouvelle plateforme : les factures déposées ailleurs (la simulée…) y sont redéposées.
    if config.configuree() && ancienne_plateforme != config.plateforme {
        let n = base(&etat)?
            .remettre_en_file_depots(&config.plateforme, &horodatage())
            .map_err(texte)?;
        tracing::info!(
            "{n} facture(s) remise(s) en file pour {}",
            config.plateforme
        );
    }
    pompe::reveiller(&app, true);
    Ok(())
}

#[tauri::command]
pub async fn oublier_pa(etat: State<'_, Etat>) -> R<()> {
    let config = pa::config(&*base(&etat)?)?;
    tauri::async_runtime::spawn_blocking(move || pa::oublier_secret(&config))
        .await
        .map_err(texte)??;
    pa::enregistrer_config(&*base(&etat)?, &ConfigPa::default())
}

/// Appelle la PA configurée hors des fils de l'interface.
async fn avec_pa<T: Send + 'static>(
    etat: &State<'_, Etat>,
    appel: impl FnOnce(&dyn ristreo_domaine::PlateformeAgreee) -> R<T> + Send + 'static,
) -> R<T> {
    let config = pa::config(&*base(etat)?)?;
    tauri::async_runtime::spawn_blocking(move || {
        let secret = pa::lire_secret(&config)?;
        let p = pa::construire(&config, secret.as_ref())
            .map_err(texte)?
            .ok_or("Choisissez d'abord une plateforme dans Paramètres → Plateforme agréée.")?;
        appel(p.as_ref()).map_err(|e| pa::nettoyer(&e, secret.as_ref()))
    })
    .await
    .map_err(texte)?
}

/// Essai : recherche du SIREN de l'entreprise dans l'annuaire.
#[tauri::command]
pub async fn tester_pa(etat: State<'_, Etat>) -> R<String> {
    let siren = base(&etat)?
        .entreprise()
        .map_err(texte)?
        .and_then(|e| e.siren)
        .ok_or("Renseignez le SIREN de l'entreprise dans le Profil.")?;
    avec_pa(&etat, move |p| {
        let entrees = p.annuaire(&siren).map_err(texte)?;
        Ok(format!(
            "Plateforme « {} » joignable : {} entrée(s) dans l'annuaire pour votre SIREN.",
            p.nom(),
            entrees.len()
        ))
    })
    .await
}

/// Annuaire : rien n'est écrit, l'interface propose et l'utilisateur confirme.
#[tauri::command]
pub async fn annuaire(etat: State<'_, Etat>, siren: String) -> R<Vec<EntreeAnnuaire>> {
    let siren: String = siren.chars().filter(|c| !c.is_whitespace()).collect();
    avec_pa(&etat, move |p| p.annuaire(&siren).map_err(texte)).await
}

#[tauri::command]
pub async fn file_pa(etat: State<'_, Etat>) -> R<Vec<LigneFile>> {
    base(&etat)?.file_pa().map_err(texte)
}

/// Sans identifiant : réveille la pompe ; avec : rejoue un échec définitif.
#[tauri::command]
pub async fn rejouer_pa(
    app: tauri::AppHandle,
    etat: State<'_, Etat>,
    operation_id: Option<Uuid>,
) -> R<()> {
    if let Some(id) = operation_id {
        base(&etat)?
            .rejouer_operation(id, &horodatage())
            .map_err(texte)?;
    }
    pompe::reveiller(&app, false);
    Ok(())
}

#[tauri::command]
pub async fn actualiser_pa(app: tauri::AppHandle) -> R<()> {
    pompe::reveiller(&app, true);
    Ok(())
}

#[tauri::command]
pub async fn historique_pa(etat: State<'_, Etat>, id: Uuid) -> R<Vec<StatutHistorise>> {
    base(&etat)?.historique_pa(id).map_err(texte)
}

#[derive(Serialize)]
pub struct EtatEncaissement {
    /// Ventilation proposée, modifiable.
    proposition: Encaissement,
    deja: Vec<Encaissement>,
    /// TTC moins avoirs et encaissements déjà notés : montant proposé.
    reste_du: Decimal,
    /// Client particulier : pas d'encaissement enregistré (périmètre v1), « Marquer payée ».
    particulier: bool,
}

#[tauri::command]
pub async fn proposer_encaissement(
    etat: State<'_, Etat>,
    id: Uuid,
    montant: Decimal,
    date: NaiveDate,
) -> R<EtatEncaissement> {
    let b = base(&etat)?;
    let fige = b.document_fige(id).map_err(texte)?;
    let deja = b.encaissements(id).map_err(texte)?;
    let avoirs: Decimal = b
        .avoirs_de(id)
        .map_err(texte)?
        .iter()
        .map(|a| a.totaux.total_ttc)
        .sum();
    let encaisse: Decimal = deja.iter().map(Encaissement::total_ttc).sum();
    Ok(EtatEncaissement {
        proposition: ventiler(&fige, montant, date),
        reste_du: (fige.totaux.total_ttc - avoirs - encaisse).max(Decimal::ZERO),
        deja,
        particulier: !fige.client.est_professionnel(),
    })
}

#[tauri::command]
pub async fn encaisser(
    app: tauri::AppHandle,
    etat: State<'_, Etat>,
    id: Uuid,
    encaissement: Encaissement,
) -> R<()> {
    {
        let mut b = base(&etat)?;
        let fige = b.document_fige(id).map_err(texte)?;
        let regles = b.regles().map_err(texte)?;
        let transmettre = encaissement_a_transmettre(&fige, &regles).map_err(texte)?;
        b.encaisser(id, &encaissement, transmettre, &horodatage())
            .map_err(texte)?;
    }
    pompe::reveiller(&app, false);
    Ok(())
}

#[tauri::command]
pub async fn factures_recues(etat: State<'_, Etat>) -> R<Vec<ResumeRecue>> {
    base(&etat)?.factures_recues().map_err(texte)
}

#[tauri::command]
pub async fn historique_recue(etat: State<'_, Etat>, id: Uuid) -> R<Vec<StatutHistorise>> {
    base(&etat)?.historique_recue(id).map_err(texte)
}

/// Copie la pièce reçue sous un nom à Ristréo (jamais celui de la PA) et l'ouvre avec la
/// visionneuse du système : aucun fichier étranger n'est lu dans l'interface.
#[tauri::command]
pub async fn ouvrir_facture_recue(app: tauri::AppHandle, etat: State<'_, Etat>, id: Uuid) -> R<()> {
    let octets = base(&etat)?.facture_recue_octets(id).map_err(texte)?;
    let extension = if octets.starts_with(b"%PDF") {
        "pdf"
    } else {
        "xml"
    };
    let dossier = app
        .path()
        .document_dir()
        .map_err(texte)?
        .join("Ristréo")
        .join("recues");
    std::fs::create_dir_all(&dossier).map_err(texte)?;
    let chemin = dossier.join(format!("{id}.{extension}"));
    std::fs::write(&chemin, &octets).map_err(texte)?;
    app.opener()
        .open_path(chemin.to_string_lossy(), None::<&str>)
        .map_err(texte)
}

#[tauri::command]
pub async fn repondre_facture_recue(
    app: tauri::AppHandle,
    etat: State<'_, Etat>,
    id: Uuid,
    reponse: CodeStatut,
    motif: Option<String>,
) -> R<()> {
    base(&etat)?
        .repondre_facture_recue(id, reponse, motif.as_deref(), &horodatage())
        .map_err(texte)?;
    pompe::reveiller(&app, false);
    Ok(())
}

/// Période proposée : la dernière période terminée (paiements : selon le régime ; transactions :
/// le mois précédent, faute de périodicité dans les règles).
#[tauri::command]
pub async fn periode_ereporting(etat: State<'_, Etat>, genre: GenreEReporting) -> R<Periode> {
    let jour = aujourdhui();
    let b = base(&etat)?;
    let courante = match genre {
        GenreEReporting::Transactions => periode_calendaire(jour, 1),
        GenreEReporting::Paiements => {
            let e = b.entreprise().map_err(texte)?.unwrap_or_default();
            periode_paiements(&e, jour, &b.regles().map_err(texte)?).map_err(texte)?
        }
    };
    let veille = courante
        .du
        .checked_sub_days(Days::new(1))
        .ok_or("date invalide")?;
    let mois = (courante.au.year() - courante.du.year()) as u32 * 12 + courante.au.month()
        - courante.du.month()
        + 1;
    Ok(periode_calendaire(veille, mois))
}

fn calculer(
    etat: &State<'_, Etat>,
    genre: GenreEReporting,
    du: NaiveDate,
    au: NaiveDate,
) -> R<EReporting> {
    if au < du {
        return Err("La fin de la période précède son début.".into());
    }
    let b = base(etat)?;
    let e = b.entreprise().map_err(texte)?.unwrap_or_default();
    let regles = b.regles().map_err(texte)?;
    let periode = Periode { du, au };
    match genre {
        GenreEReporting::Transactions => {
            let docs = b.figes_emis_entre(du, au).map_err(texte)?;
            ereporting_transactions(&e, &docs, periode, &regles)
        }
        GenreEReporting::Paiements => {
            let encs = b.encaissements_entre(du, au).map_err(texte)?;
            ereporting_paiements(&e, &encs, periode, &regles)
        }
    }
    .map_err(texte)
}

/// Aperçu de la déclaration, manques en tête.
#[tauri::command]
pub async fn ereporting(
    etat: State<'_, Etat>,
    genre: GenreEReporting,
    du: NaiveDate,
    au: NaiveDate,
) -> R<EReporting> {
    calculer(&etat, genre, du, au)
}

#[tauri::command]
pub async fn transmettre_ereporting(
    app: tauri::AppHandle,
    etat: State<'_, Etat>,
    genre: GenreEReporting,
    du: NaiveDate,
    au: NaiveDate,
) -> R<Uuid> {
    if !pa::config(&*base(&etat)?)?.configuree() {
        return Err(
            "Choisissez d'abord une plateforme dans Paramètres → Plateforme agréée.".into(),
        );
    }
    let declaration = calculer(&etat, genre, du, au)?;
    let id = base(&etat)?
        .enregistrer_ereporting(&declaration, &horodatage())
        .map_err(texte)?;
    pompe::reveiller(&app, false);
    Ok(id)
}

#[tauri::command]
pub async fn ereportings(etat: State<'_, Etat>) -> R<Vec<DeclarationEnregistree>> {
    base(&etat)?.ereportings().map_err(texte)
}

/// Règles dont la dernière période s'achève bientôt (taux semestriels) : sans elles, les
/// documents concernés seront bloqués.
#[tauri::command]
/// Seules les règles qui concernent l'entreprise sont gardées (`regle_concerne`, J7).
pub async fn regles_a_renouveler_bientot(etat: State<'_, Etat>) -> R<Vec<(String, NaiveDate)>> {
    let base = base(&etat)?;
    let regles = base.regles().map_err(texte)?;
    let jour = aujourdhui();
    let liste = regles_a_renouveler(&regles, jour, PREAVIS_JOURS);
    // Sans profil, rien n'est filtré : en cas de doute, la règle concerne l'entreprise.
    Ok(match base.entreprise().map_err(texte)? {
        Some(e) => liste
            .into_iter()
            .filter(|(cle, _)| regle_concerne(&e, cle, jour))
            .collect(),
        None => liste,
    })
}
