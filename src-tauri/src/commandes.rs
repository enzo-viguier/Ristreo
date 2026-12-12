//! Commandes appelées par l'interface. Types du domaine en entrée et en sortie ; erreurs
//! rendues en messages français. Le verrou de la base n'est jamais tenu pendant un rendu
//! d'aperçu ni un appel réseau.

use std::fmt::Display;
use std::sync::MutexGuard;

use chrono::{Days, Local, NaiveDate};
use ristreo_domaine::{
    Anomalie, Article, Client, Document, DocumentFige, Entreprise, Flux, Melange, Regle, Statut,
    TypeDocument, Unite, controler, controler_avoir, controler_franchise, depot_obligatoire, flux,
    preparer,
};
use ristreo_stockage::{Base, Emission, FiltreDocuments, Production, ResumeDocument, Serie};
use serde::Serialize;
use tauri::{Manager, State};
use uuid::Uuid;

use crate::Etat;

pub(crate) type R<T> = Result<T, String>;

pub(crate) fn texte(e: impl Display) -> String {
    e.to_string()
}

pub(crate) fn base<'a>(etat: &'a State<'_, Etat>) -> R<MutexGuard<'a, Base>> {
    etat.base
        .lock()
        .map_err(|_| "La base est indisponible : redémarrez Ristréo.".to_string())
}

pub(crate) fn aujourdhui() -> NaiveDate {
    Local::now().date_naive()
}

pub(crate) fn horodatage() -> String {
    Local::now().to_rfc3339()
}

/// Durée de validité proposée pour un nouveau devis (aucune durée légale : simple défaut).
const VALIDITE_DEVIS_JOURS: u64 = 30;

// --- Logique testable, sans Tauri ---

/// Nouveau brouillon daté du jour, délai de paiement par défaut des règles.
pub fn nouveau(base: &Base, type_document: TypeDocument, jour: NaiveDate) -> R<Document> {
    let regles = base.regles().map_err(texte)?;
    let delai = regles
        .entier("delai.paiement.defaut_jours", jour)
        .map_err(texte)?;
    let mut doc = Document::nouveau(type_document, jour, delai);
    if type_document == TypeDocument::Devis {
        doc.date_validite = jour.checked_add_days(Days::new(VALIDITE_DEVIS_JOURS));
        if let Some(e) = base.entreprise().map_err(texte)? {
            e.devis_defaut.appliquer(&mut doc);
        }
    }
    Ok(doc)
}

/// Production à l'émission : contrôles bloquants refaits dans la transaction (document,
/// franchise, avoir), figement, puis Factur-X (facture, avoir) ou PDF/A-3b (devis).
/// `pa_configuree` : une plateforme agréée est choisie (dépôt avant même l'obligation).
pub fn produire(e: Emission<'_>, pa_configuree: bool) -> R<Production> {
    let mut anomalies = controler(e.entreprise, e.document, e.regles);
    anomalies.extend(controler_franchise(
        e.entreprise,
        e.document,
        e.cumul_franchise,
        e.regles,
    ));
    if let Some((origine, deja)) = &e.origine {
        anomalies.extend(controler_avoir(e.document, origine, *deja));
    }
    if !anomalies.is_empty() {
        return Err(anomalies
            .into_iter()
            .map(|a| a.message)
            .collect::<Vec<_>>()
            .join(" "));
    }
    let mut fige =
        preparer(e.entreprise, e.document, e.regles, Some(e.numero.into())).map_err(texte)?;
    fige.logo_sha256 = e.logo_sha256.map(Into::into);
    let (pdf, xml) = if e.document.type_document.est_facturation() {
        let xml = ristreo_documents::generer_cii(&fige).map_err(texte)?;
        let pdf = ristreo_documents::generer_facturx_avec(&fige, e.logo, &xml).map_err(texte)?;
        (pdf, Some(xml))
    } else {
        (
            ristreo_documents::rendre_pdf(&fige, e.logo, None).map_err(texte)?,
            None,
        )
    };
    // FACTURE §9.1 et §9.2 : facture B2B française, déposée à l'obligation ou dès qu'une PA
    // est choisie. Sans PA avant l'échéance, rien n'est mis en file : configurer une PA plus
    // tard ne redépose pas des factures déjà envoyées autrement.
    let depot_pa = flux(
        &fige.client,
        fige.document.type_document,
        e.document.date_emission,
        e.regles,
    )
    .map_err(texte)?
        == Flux::FacturationElectronique
        && (pa_configuree
            || depot_obligatoire(e.entreprise, e.document.date_emission, e.regles)
                .map_err(texte)?);
    Ok(Production {
        fige: serde_json::to_string(&fige).map_err(texte)?,
        pdf,
        xml,
        depot_pa,
    })
}

/// Émet un brouillon : copie du client à jour, date d'émission = jour de la validation
/// (une date future bloquerait la série, une date passée antidaterait le document).
pub fn emettre_document(base: &mut Base, id: Uuid, jour: NaiveDate) -> R<String> {
    let mut doc = base.document(id).map_err(texte)?;
    let mut modifie = doc.date_emission != jour;
    doc.date_emission = jour;
    if let Some(c) = doc.client.as_ref().filter(|c| !c.id.is_nil())
        && let Ok(a_jour) = base.client(c.id)
    {
        doc.client = Some(a_jour);
        modifie = true;
    }
    if modifie {
        base.enregistrer_brouillon(doc, &horodatage())
            .map_err(texte)?;
    }
    let pa_configuree = crate::pa::config(base)?.configuree();
    base.emettre(id, &horodatage(), |e| produire(e, pa_configuree))
        .map_err(texte)
}

/// Ce qu'il faut pour afficher un aperçu : soit le figé d'un document émis, soit un brouillon à préparer.
enum SourceApercu {
    Fige(Box<DocumentFige>),
    Brouillon(Box<(Entreprise, Document, ristreo_domaine::Regles)>),
}

// --- Commandes ---

#[derive(Serialize)]
pub struct EtatInitial {
    entreprise: Option<Entreprise>,
    aujourdhui: NaiveDate,
}

#[tauri::command]
pub async fn etat_initial(etat: State<'_, Etat>) -> R<EtatInitial> {
    Ok(EtatInitial {
        entreprise: base(&etat)?.entreprise().map_err(texte)?,
        aujourdhui: aujourdhui(),
    })
}

#[tauri::command]
pub async fn lire_entreprise(etat: State<'_, Etat>) -> R<Option<Entreprise>> {
    base(&etat)?.entreprise().map_err(texte)
}

#[tauri::command]
pub async fn enregistrer_entreprise(etat: State<'_, Etat>, entreprise: Entreprise) -> R<()> {
    entreprise.theme.verifier().map_err(texte)?;
    base(&etat)?
        .enregistrer_entreprise(&entreprise)
        .map_err(texte)
}

#[tauri::command]
pub async fn enregistrer_logo(etat: State<'_, Etat>, octets: Option<Vec<u8>>) -> R<()> {
    if let Some(o) = &octets {
        ristreo_documents::verifier_logo(o).map_err(texte)?;
    }
    base(&etat)?
        .enregistrer_logo(octets.as_deref())
        .map_err(|_| "Enregistrez d'abord le profil de l'entreprise.".to_string())
}

#[tauri::command]
pub async fn a_un_logo(etat: State<'_, Etat>) -> R<bool> {
    Ok(base(&etat)?.logo().map_err(texte)?.is_some())
}

#[tauri::command]
pub async fn rechercher_entreprise(numero: String) -> R<crate::recherche::Preremplissage> {
    crate::recherche::rechercher(&numero).await
}

#[tauri::command]
pub async fn chercher_clients(etat: State<'_, Etat>, recherche: String) -> R<Vec<Client>> {
    base(&etat)?.chercher_clients(&recherche).map_err(texte)
}

#[tauri::command]
pub async fn enregistrer_client(etat: State<'_, Etat>, client: Client) -> R<Client> {
    if client.nom.trim().is_empty() {
        return Err("Le client doit avoir un nom.".into());
    }
    base(&etat)?.enregistrer_client(client).map_err(texte)
}

#[tauri::command]
pub async fn chercher_articles(etat: State<'_, Etat>, recherche: String) -> R<Vec<Article>> {
    base(&etat)?.chercher_articles(&recherche).map_err(texte)
}

#[tauri::command]
pub async fn enregistrer_article(etat: State<'_, Etat>, article: Article) -> R<Article> {
    if article.designation.trim().is_empty() {
        return Err("L'article doit avoir une désignation.".into());
    }
    base(&etat)?.enregistrer_article(article).map_err(texte)
}

#[tauri::command]
pub async fn supprimer_article(etat: State<'_, Etat>, id: Uuid) -> R<()> {
    base(&etat)?.supprimer_article(id).map_err(texte)
}

#[tauri::command]
pub async fn unites(etat: State<'_, Etat>) -> R<Vec<Unite>> {
    base(&etat)?.unites().map_err(texte)
}

#[tauri::command]
pub async fn ajouter_unite(etat: State<'_, Etat>, unite: Unite) -> R<()> {
    if unite.libelle.trim().is_empty() || unite.code_un.trim().is_empty() {
        return Err(
            "Indiquez le libellé de l'unité et son code UN/ECE (ex. « H87 » pour pièce).".into(),
        );
    }
    base(&etat)?.ajouter_unite(&unite).map_err(texte)
}

#[tauri::command]
pub async fn melanges(etat: State<'_, Etat>) -> R<Vec<Melange>> {
    base(&etat)?.melanges().map_err(texte)
}

#[tauri::command]
pub async fn enregistrer_melange(etat: State<'_, Etat>, melange: Melange) -> R<Melange> {
    if melange.nom.trim().is_empty() {
        return Err("Le Mélange doit avoir un nom.".into());
    }
    melange.verifier().map_err(texte)?;
    base(&etat)?.enregistrer_melange(melange).map_err(texte)
}

#[tauri::command]
pub async fn supprimer_melange(etat: State<'_, Etat>, id: Uuid) -> R<()> {
    base(&etat)?.supprimer_melange(id).map_err(texte)
}

/// Copie le contenu du Mélange dans le brouillon et renvoie le brouillon enregistré.
#[tauri::command]
pub async fn appliquer_melange(
    etat: State<'_, Etat>,
    document: Document,
    melange_id: Uuid,
    valeurs: Option<std::collections::BTreeMap<String, rust_decimal::Decimal>>,
) -> R<Document> {
    let mut base = base(&etat)?;
    let melange = base.melange(melange_id).map_err(texte)?;
    let mut document = document;
    melange
        .appliquer(&mut document, &valeurs.unwrap_or_default())
        .map_err(texte)?;
    base.enregistrer_brouillon(document, &horodatage())
        .map_err(texte)
}

#[tauri::command]
pub async fn melange_depuis_document(
    etat: State<'_, Etat>,
    document: Document,
    nom: String,
) -> R<Melange> {
    if nom.trim().is_empty() {
        return Err("Donnez un nom au Mélange.".into());
    }
    base(&etat)?
        .enregistrer_melange(Melange::depuis_document(&document, nom))
        .map_err(texte)
}

#[tauri::command]
pub async fn nouveau_document(etat: State<'_, Etat>, type_document: TypeDocument) -> R<Document> {
    let base = base(&etat)?;
    nouveau(&base, type_document, aujourdhui())
}

#[tauri::command]
pub async fn lire_document(etat: State<'_, Etat>, id: Uuid) -> R<Document> {
    base(&etat)?.document(id).map_err(texte)
}

#[tauri::command]
pub async fn documents(etat: State<'_, Etat>, filtre: FiltreDocuments) -> R<Vec<ResumeDocument>> {
    base(&etat)?.documents(&filtre).map_err(texte)
}

#[tauri::command]
pub async fn enregistrer_brouillon(etat: State<'_, Etat>, document: Document) -> R<Document> {
    base(&etat)?
        .enregistrer_brouillon(document, &horodatage())
        .map_err(texte)
}

#[tauri::command]
pub async fn supprimer_brouillon(etat: State<'_, Etat>, id: Uuid) -> R<()> {
    base(&etat)?.supprimer_brouillon(id).map_err(texte)
}

#[tauri::command]
pub async fn controler_document(etat: State<'_, Etat>, document: Document) -> R<Vec<Anomalie>> {
    let base = base(&etat)?;
    let entreprise = base.entreprise().map_err(texte)?.unwrap_or_default();
    Ok(controler(
        &entreprise,
        &document,
        &base.regles().map_err(texte)?,
    ))
}

/// Aperçu en SVG, une chaîne par page : figé pour un document émis, préparé pour un brouillon.
#[tauri::command]
pub async fn apercu(
    etat: State<'_, Etat>,
    document: Document,
    theme: Option<ristreo_domaine::ReglagesTheme>,
) -> R<Vec<String>> {
    let (source, logo) = {
        let base = base(&etat)?;
        if document.est_brouillon() {
            let mut entreprise = base.entreprise().map_err(texte)?.unwrap_or_default();
            // Thème essayé : aperçu seulement ; un document émis garde le thème de son figé.
            if let Some(t) = theme {
                t.verifier().map_err(texte)?;
                entreprise.theme = t;
            }
            let source = SourceApercu::Brouillon(Box::new((
                entreprise,
                document,
                base.regles().map_err(texte)?,
            )));
            (source, base.logo().map_err(texte)?)
        } else {
            // Document émis : le logo imprimé à l'émission, jamais le logo actuel.
            let fige = base.document_fige(document.id).map_err(texte)?;
            let logo = match &fige.logo_sha256 {
                Some(sha) => base.logo_fige(sha).map_err(texte)?,
                None => None,
            };
            (SourceApercu::Fige(Box::new(fige)), logo)
        }
    };
    tauri::async_runtime::spawn_blocking(move || {
        let fige = match source {
            SourceApercu::Fige(f) => *f,
            SourceApercu::Brouillon(b) => preparer(&b.0, &b.1, &b.2, None).map_err(texte)?,
        };
        ristreo_documents::rendre_apercu(&fige, logo.as_deref()).map_err(texte)
    })
    .await
    .map_err(texte)?
}

/// Valide une facture ou envoie un devis : numéro, figement, PDF, journal.
#[tauri::command]
pub async fn emettre(app: tauri::AppHandle, id: Uuid) -> R<String> {
    // Le rendu du PDF a lieu dans la transaction : hors du fil asynchrone, pour ne pas le bloquer.
    let app2 = app.clone();
    let numero = tauri::async_runtime::spawn_blocking(move || {
        let etat = app2.state::<Etat>();
        let mut base = base(&etat)?;
        emettre_document(&mut base, id, aujourdhui())
    })
    .await
    .map_err(texte)?;
    if numero.is_ok() {
        crate::pa::pompe::reveiller(&app, false);
    }
    numero
}

#[tauri::command]
pub async fn changer_statut(etat: State<'_, Etat>, id: Uuid, statut: Statut) -> R<()> {
    base(&etat)?
        .changer_statut(id, statut, &horodatage())
        .map_err(texte)
}

/// Date du premier envoi d'un document (« Envoyé le … ») ; aucune : devis à envoyer.
#[tauri::command]
pub async fn envoye_le(etat: State<'_, Etat>, id: Uuid) -> R<Option<chrono::NaiveDate>> {
    base(&etat)?.envoye_le(id).map_err(texte)
}

/// Devis remis en main propre ou par un autre moyen : envoi `manuel` ajouté au journal.
#[tauri::command]
pub async fn marquer_envoye(etat: State<'_, Etat>, id: Uuid) -> R<()> {
    base(&etat)?
        .marquer_envoye(id, &horodatage())
        .map_err(|e| match e {
            ristreo_stockage::Error::Transition { .. } => {
                "Seul un devis validé et pas encore envoyé peut être marqué comme envoyé."
                    .to_string()
            }
            e => texte(e),
        })
}

#[tauri::command]
pub async fn dupliquer(etat: State<'_, Etat>, id: Uuid) -> R<Document> {
    let mut base = base(&etat)?;
    let copie = base.document(id).map_err(texte)?.dupliquer(aujourdhui());
    base.enregistrer_brouillon(copie, &horodatage())
        .map_err(texte)
}

#[tauri::command]
pub async fn nouvelle_version(etat: State<'_, Etat>, id: Uuid) -> R<Document> {
    let mut base = base(&etat)?;
    let version = base
        .document(id)
        .map_err(texte)?
        .nouvelle_version(aujourdhui())
        .map_err(texte)?;
    base.enregistrer_brouillon(version, &horodatage())
        .map_err(texte)
}

#[tauri::command]
pub async fn facturer_devis(etat: State<'_, Etat>, id: Uuid) -> R<Document> {
    crate::facturation::preparer_facture_totale(&mut *base(&etat)?, id, aujourdhui())
}

/// Écrit le PDF stocké à l'émission dans Documents/Ristréo ; renvoie le chemin.
#[tauri::command]
pub async fn exporter_pdf(app: tauri::AppHandle, etat: State<'_, Etat>, id: Uuid) -> R<String> {
    let (numero, pdf) = {
        let base = base(&etat)?;
        let doc = base.document(id).map_err(texte)?;
        let pdf = base.pdf(id).map_err(texte)?;
        match (doc.numero, pdf) {
            (Some(n), Some(p)) => (n, p),
            _ => return Err("Validez la facture ou envoyez le devis avant d'exporter son PDF : un brouillon n'a pas de numéro.".into()),
        }
    };
    let dossier = app.path().document_dir().map_err(texte)?.join("Ristréo");
    std::fs::create_dir_all(&dossier).map_err(texte)?;
    let chemin = dossier.join(format!("{numero}.pdf"));
    std::fs::write(&chemin, pdf).map_err(texte)?;
    // Montre le fichier : l'utilisateur sait où le retrouver ou le joindre.
    {
        use tauri_plugin_opener::OpenerExt;
        app.opener().reveal_item_in_dir(&chemin).ok();
    }
    Ok(chemin.display().to_string())
}

#[tauri::command]
pub async fn regles(etat: State<'_, Etat>) -> R<Vec<Regle>> {
    Ok(base(&etat)?.regles().map_err(texte)?.lignes().to_vec())
}

#[tauri::command]
pub async fn ajouter_regle(etat: State<'_, Etat>, regle: Regle) -> R<()> {
    base(&etat)?
        .ajouter_regle(regle, &horodatage())
        .map_err(texte)
}

#[tauri::command]
pub async fn series(etat: State<'_, Etat>) -> R<Vec<Serie>> {
    base(&etat)?.series().map_err(texte)
}

#[tauri::command]
pub async fn definir_premier_numero(etat: State<'_, Etat>, code: String, premier: i64) -> R<()> {
    base(&etat)?
        .definir_premier_numero(&code, premier, &horodatage())
        .map_err(texte)
}

#[tauri::command]
pub async fn verifier_journal(etat: State<'_, Etat>) -> R<usize> {
    base(&etat)?.verifier_journal().map_err(texte)
}

/// Sites officiels qu'une fiche de règle peut ouvrir, et les Releases de Ristréo (bandeau de
/// mise à jour) : l'interface ne choisit pas l'adresse librement.
const SOURCES_OFFICIELLES: &[&str] = &[
    "https://entreprendre.service-public.gouv.fr/",
    "https://www.service-public.gouv.fr/",
];

fn source_admise(url: &str) -> bool {
    SOURCES_OFFICIELLES.iter().any(|s| url.starts_with(s))
        || url
            .strip_prefix(crate::mise_a_jour::DEPOT)
            .is_some_and(|reste| reste.starts_with("/releases/"))
}

#[tauri::command]
pub async fn ouvrir_source(app: tauri::AppHandle, url: String) -> R<()> {
    use tauri_plugin_opener::OpenerExt;
    if !source_admise(&url) {
        return Err("Cette adresse n'est pas une source officielle connue de Ristréo.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "Aucun navigateur n'a pu être ouvert sur cet ordinateur.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ristreo_domaine::*;
    use rust_decimal_macros::dec;

    fn entreprise() -> Entreprise {
        Entreprise {
            denomination: "Camille Roux".into(),
            forme: FormeJuridique::MicroEntrepreneur,
            adresse_siege: Adresse {
                ligne: "8 chemin des Oliviers".into(),
                code_postal: "30000".into(),
                ville: "Nîmes".into(),
                pays: "FR".into(),
            },
            siret: Some("90000000300011".into()),
            num_tva: Some("FR74900000003".into()),
            regimes_tva: vec![PeriodeRegime {
                regime: RegimeTva::Franchise,
                depuis: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            }],
            ..Entreprise::default()
        }
    }

    #[test]
    fn seules_les_sources_officielles_s_ouvrent() {
        assert!(source_admise(
            "https://entreprendre.service-public.gouv.fr/vosdroits/F23211"
        ));
        assert!(!source_admise("https://exemple.fr/"));
        assert!(!source_admise(
            "https://www.service-public.gouv.fr.exemple.fr/"
        ));
        assert!(!source_admise("file:///etc/passwd"));
        assert!(source_admise(
            "https://github.com/enzo-viguier/Ristreo/releases/tag/v0.2.1"
        ));
        assert!(!source_admise(
            "https://github.com/enzo-viguier/Ristreo/issues"
        ));
        assert!(!source_admise(
            "https://github.com/enzo-viguier/Ristreo.exemple.fr/releases/"
        ));
    }

    #[test]
    fn nouveau_devis_reprend_les_conditions_du_profil() {
        let base = Base::en_memoire().unwrap();
        let mut e = entreprise();
        e.devis_defaut = DevisDefaut {
            delai_execution: Some("Le jour de l'événement".into()),
            conditions_paiement: Some("Solde le jour de la prestation".into()),
            acompte: Some(Acompte {
                pourcentage: dec!(30),
                qualification: QualificationAcompte::Arrhes,
            }),
            ..DevisDefaut::default()
        };
        base.enregistrer_entreprise(&e).unwrap();
        let jour = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let devis = nouveau(&base, TypeDocument::Devis, jour).unwrap();
        assert_eq!(
            devis.delai_execution.as_deref(),
            Some("Le jour de l'événement")
        );
        assert_eq!(devis.acompte, e.devis_defaut.acompte);
        assert_eq!(devis.prix_devis, None);
        // Une facture ne reprend pas les conditions du devis.
        let facture = nouveau(&base, TypeDocument::Facture, jour).unwrap();
        assert_eq!(facture.conditions_paiement, None);
    }

    #[test]
    fn parcours_facture_du_brouillon_au_pdf_stocke() {
        let mut base = Base::en_memoire().unwrap();
        base.enregistrer_entreprise(&entreprise()).unwrap();
        let client = base
            .enregistrer_client(Client {
                nom: "Café Lumière".into(),
                adresses: vec![AdresseClient {
                    usage: UsageAdresse::Facturation,
                    adresse: entreprise().adresse_siege,
                }],
                ..Client::default()
            })
            .unwrap();
        let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        // F-02 : brouillon daté par erreur dans le futur ; il prend la date du jour de validation.
        let futur = NaiveDate::from_ymd_opt(2062, 12, 8).unwrap();
        let mut doc = nouveau(&base, TypeDocument::Facture, futur).unwrap();
        assert_eq!(doc.delai_paiement_jours, 30);
        doc.client = Some(client.clone());
        doc.lignes.push(Ligne {
            designation: "Création graphique".into(),
            quantite: dec!(1),
            unite: "forfait".into(),
            prix_unitaire_ht: dec!(450),
            ..Ligne::default()
        });
        let doc = base.enregistrer_brouillon(doc, "h").unwrap();
        // Le client change de nom avant la validation : la copie figée prend la version à jour.
        base.enregistrer_client(Client {
            nom: "Café Lumière SARL".into(),
            ..client
        })
        .unwrap();
        let numero = emettre_document(&mut base, doc.id, jour).unwrap();
        assert_eq!(numero, "F2026-000001");
        let pdf = base.pdf(doc.id).unwrap().unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let fige: DocumentFige =
            serde_json::from_str(&base.fige(doc.id).unwrap().unwrap()).unwrap();
        assert_eq!(fige.client.nom, "Café Lumière SARL");
        assert_eq!(fige.document.date_emission, jour);
        // Factur-X stocké : le XML joint au PDF est celui stocké, identique au XML régénéré.
        let xml = base.xml(doc.id).unwrap().unwrap();
        assert_eq!(ristreo_documents::extraire_xml(&pdf).unwrap(), xml);
        assert_eq!(ristreo_documents::generer_cii(&fige).unwrap(), xml);
        assert_eq!(base.verifier_journal().unwrap(), 1);
    }

    #[test]
    fn document_emis_garde_son_theme() {
        let mut base = Base::en_memoire().unwrap();
        let mut e = entreprise();
        e.theme.nom = "moderne".into();
        base.enregistrer_entreprise(&e).unwrap();
        let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let mut doc = nouveau(&base, TypeDocument::Facture, jour).unwrap();
        doc.client = Some(Client {
            nom: "Café Lumière".into(),
            adresses: vec![AdresseClient {
                usage: UsageAdresse::Facturation,
                adresse: e.adresse_siege.clone(),
            }],
            ..Client::default()
        });
        doc.lignes.push(Ligne {
            designation: "Création graphique".into(),
            quantite: dec!(1),
            unite: "forfait".into(),
            prix_unitaire_ht: dec!(450),
            ..Ligne::default()
        });
        let doc = base.enregistrer_brouillon(doc, "h").unwrap();
        emettre_document(&mut base, doc.id, jour).unwrap();
        let avant =
            ristreo_documents::rendre_apercu(&base.document_fige(doc.id).unwrap(), None).unwrap();
        let pdf = base.pdf(doc.id).unwrap();
        // Le profil change de thème après l'émission : le document émis n'en est pas affecté.
        e.theme.nom = "classique".into();
        base.enregistrer_entreprise(&e).unwrap();
        let fige = base.document_fige(doc.id).unwrap();
        assert_eq!(fige.vendeur.theme.nom, "moderne");
        assert_eq!(
            ristreo_documents::rendre_apercu(&fige, None).unwrap(),
            avant
        );
        assert_eq!(base.pdf(doc.id).unwrap(), pdf);
        let mut autre = fige.clone();
        autre.vendeur.theme.nom = "classique".into();
        assert_ne!(
            ristreo_documents::rendre_apercu(&autre, None).unwrap(),
            avant
        );
    }

    #[test]
    fn emission_refusee_avec_les_controles_bloquants() {
        let mut base = Base::en_memoire().unwrap();
        base.enregistrer_entreprise(&entreprise()).unwrap();
        let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let doc = nouveau(&base, TypeDocument::Devis, jour).unwrap();
        let doc = base.enregistrer_brouillon(doc, "h").unwrap();
        let erreur = emettre_document(&mut base, doc.id, jour).unwrap_err();
        assert!(erreur.contains("Choisissez ou créez un client"), "{erreur}");
        assert_eq!(base.document(doc.id).unwrap().numero, None);
    }
}
