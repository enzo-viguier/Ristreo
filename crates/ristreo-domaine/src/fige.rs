//! Document prêt à imprimer : copies du vendeur, du client, des lignes et des mentions,
//! figées à l'émission (FACTURE §7, DEVIS §9). Sert aussi à l'aperçu du brouillon.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::Ligne;
use crate::mentions::{denomination_vendeur, sans_tva};
use crate::{
    Client, Document, Entreprise, Error, Mention, Regles, Totaux, TypeClient, TypeDocument,
    calculer_totaux, format, mentions,
};

/// Motif d'absence de TVA appliqué aux lignes sans taux (FACTURE §5).
/// Codes (catégorie EN 16931, code VATEX) et libellé viennent des règles datées.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Exoneration {
    /// Catégorie de TVA EN 16931 (BT-118), par ex. « E » ou « AE ».
    pub categorie: String,
    /// Code de motif VATEX (BT-121).
    pub code_motif: String,
    /// Libellé du motif (BT-120), identique à la mention imprimée.
    pub motif: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentFige {
    /// Brouillon tel qu'émis (lignes comprises), numéro renseigné.
    pub document: Document,
    pub titre: String,
    pub vendeur: Entreprise,
    /// Dénomination imprimée, « EI » compris (F-11).
    pub vendeur_nom: String,
    pub client: Client,
    pub totaux: Totaux,
    pub mentions: Vec<Mention>,
    pub exoneration: Option<Exoneration>,
    /// Facture : échéance (F-50).
    pub date_echeance: Option<NaiveDate>,
    /// Devis à un particulier : prix affichés TTC (`[C]`, règle `devis.particulier.prix_ttc`).
    pub prix_ttc: bool,
    /// Devis : libellé du bloc d'acceptation (D-60).
    pub acceptation: Option<String>,
    /// Devis hors établissement : formulaire de rétractation (D-80, D-83).
    pub formulaire_retractation: Option<String>,
    /// Empreinte SHA-256 du logo imprimé à l'émission (aperçu fidèle d'un document émis).
    #[serde(default)]
    pub logo_sha256: Option<String>,
    /// Devis : sous-total des lignes optionnelles, hors du total (J3, présentation `[C]`).
    #[serde(default)]
    pub totaux_options: Option<Totaux>,
    /// Intitulé du bloc des options (règle `libelle.options`), présent avec `totaux_options`.
    #[serde(default)]
    pub libelle_options: Option<String>,
}

impl DocumentFige {
    pub fn numero(&self) -> Option<&str> {
        self.document.numero.as_deref()
    }
}

/// Exonération du document : franchise à la date, sinon motif choisi.
pub fn exoneration(
    entreprise: &Entreprise,
    document: &Document,
    regles: &Regles,
) -> Result<Option<Exoneration>, Error> {
    let date = document.date_emission;
    let cle = if entreprise.en_franchise_au(document.date_regime()) {
        "franchise"
    } else if let Some(motif) = document.motif_tva {
        motif.cle()
    } else {
        return Ok(None);
    };
    Ok(Some(Exoneration {
        categorie: regles.valeur(&format!("tva.{cle}.categorie"), date)?.into(),
        code_motif: regles.valeur(&format!("tva.{cle}.vatex"), date)?.into(),
        motif: regles.gabarit(&format!("mention.tva.{cle}"), date, &[])?.0,
    }))
}

/// Prépare le document pour l'impression ; `numero` : `None` pour un aperçu de brouillon.
pub fn preparer(
    entreprise: &Entreprise,
    document: &Document,
    regles: &Regles,
    numero: Option<String>,
) -> Result<DocumentFige, Error> {
    let client = document.client.clone().ok_or(Error::ClientManquant)?;
    let date = document.date_emission;
    let est_devis = document.type_document == TypeDocument::Devis;
    let particulier = client.type_client == TypeClient::Particulier;
    let mut document = document.clone();
    document.numero = numero;
    let formulaire =
        if est_devis && document.hors_etablissement && particulier && !document.travaux_urgents {
            let adresse = entreprise.adresse_siege.sur_une_ligne();
            let vendeur = denomination_vendeur(entreprise, regles, date)?;
            let numero = document.numero.clone().unwrap_or_default();
            Some(
                regles
                    .gabarit(
                        "formulaire.D-80",
                        date,
                        &[
                            ("vendeur", &vendeur),
                            ("adresse", &adresse),
                            ("numero", &numero),
                        ],
                    )?
                    .0,
            )
        } else {
            None
        };
    Ok(DocumentFige {
        titre: document.titre().into(),
        vendeur_nom: denomination_vendeur(entreprise, regles, date)?,
        totaux: calculer_totaux(
            &document.lignes,
            document.remise_globale.as_ref(),
            sans_tva(entreprise, &document),
        ),
        mentions: mentions(entreprise, &client, &document, regles)?,
        exoneration: exoneration(entreprise, &document, regles)?,
        date_echeance: (document.type_document == TypeDocument::Facture)
            .then(|| document.date_echeance()),
        prix_ttc: est_devis && particulier && regles.oui("devis.particulier.prix_ttc", date)?,
        acceptation: if est_devis {
            Some(regles.gabarit("libelle.D-60", date, &[])?.0)
        } else {
            None
        },
        formulaire_retractation: formulaire,
        logo_sha256: None,
        totaux_options: totaux_options(entreprise, &document),
        libelle_options: match totaux_options(entreprise, &document) {
            Some(_) => Some(regles.valeur("libelle.options", date)?.to_string()),
            None => None,
        },
        vendeur: entreprise.clone(),
        client,
        document,
    })
}

/// Sous-total des options d'un devis, sans remise globale ; `None` sans option.
fn totaux_options(entreprise: &Entreprise, document: &Document) -> Option<Totaux> {
    let options: Vec<Ligne> = document
        .lignes
        .iter()
        .filter(|l| l.optionnelle)
        .map(|l| Ligne {
            optionnelle: false,
            ..l.clone()
        })
        .collect();
    (document.type_document == TypeDocument::Devis && !options.is_empty())
        .then(|| calculer_totaux(&options, None, sans_tva(entreprise, document)))
}

/// Montant TTC d'une ligne pour l'affichage (devis à un particulier), arrondi à 2 décimales.
pub fn montant_ttc(montant_ht: Decimal, taux: Option<Decimal>) -> Decimal {
    let taux = taux.unwrap_or_default();
    crate::ligne::arrondir(montant_ht + montant_ht * taux / Decimal::ONE_HUNDRED)
}

/// « 20 % » ; vide sans taux.
pub fn libelle_taux(taux: Option<Decimal>) -> String {
    taux.map(|t| format!("{}\u{a0}%", format::nombre(t)))
        .unwrap_or_default()
}
