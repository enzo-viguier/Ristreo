//! Modèle minimal d'une facture (J0). Le modèle complet arrive au J1 (FACTURE §15).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{Ligne, Totaux, calculer_totaux};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Adresse {
    pub ligne: String,
    pub code_postal: String,
    pub ville: String,
    /// Code pays ISO 3166-1 alpha-2.
    pub pays: String,
}

/// Vendeur ou client (F-10, F-12, F-16, F-30 à F-32).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Partie {
    /// Dénomination telle qu'affichée, mention « EI » comprise le cas échéant.
    pub nom: String,
    pub siren: Option<String>,
    pub num_tva: Option<String>,
    /// Adresse de facturation électronique (BT-34 / BT-49), issue de l'annuaire ; commence par le SIREN.
    pub adresse_electronique: Option<String>,
    pub adresse: Adresse,
}

/// Mention imprimée et reprise en note du XML (BT-22).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mention {
    /// Code de sujet UNTDID 4451 (BT-21), par ex. « PMT » pour l'indemnité de recouvrement.
    pub code: Option<String>,
    pub texte: String,
}

/// Motif d'absence de TVA appliqué aux lignes sans taux (FACTURE §5).
/// Les codes (catégorie EN 16931, code VATEX) et le libellé viennent des règles datées, jamais du code.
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
pub struct Facture {
    pub numero: String,
    pub date_emission: NaiveDate,
    pub date_echeance: NaiveDate,
    pub vendeur: Partie,
    pub client: Partie,
    pub lignes: Vec<Ligne>,
    /// Obligatoire si au moins une ligne n'a pas de taux.
    pub exoneration: Option<Exoneration>,
    /// Mentions figées, dans l'ordre d'impression.
    pub mentions: Vec<Mention>,
}

impl Facture {
    pub fn totaux(&self) -> Totaux {
        calculer_totaux(&self.lignes)
    }
}
