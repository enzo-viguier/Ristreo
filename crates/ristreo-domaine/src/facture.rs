//! Modèle minimal d'une facture (J0). Le modèle complet arrive au J1 (FACTURE §15).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{Adresse, Exoneration, Ligne, Mention, Totaux, calculer_totaux};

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
        calculer_totaux(&self.lignes, None, false)
    }
}
