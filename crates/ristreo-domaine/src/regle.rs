//! Règles datées : toute mention, référence légale, taux ou seuil (CLAUDE.md, FACTURE §0).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Origine d'une valeur : vue dans une source (`V`), non revérifiée (`C`), ou ajoutée par l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    V,
    C,
    Utilisateur,
}

/// Valeur d'une clé sur une période ; `valide_au` inclus, `None` : sans fin connue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regle {
    pub cle: String,
    pub valide_du: NaiveDate,
    pub valide_au: Option<NaiveDate>,
    pub valeur: String,
    pub source: Source,
}
