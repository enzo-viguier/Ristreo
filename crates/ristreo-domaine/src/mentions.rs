//! Mentions imprimées et reprises en note du XML (BT-22).

use serde::{Deserialize, Serialize};

use crate::Source;

/// Mention calculée par le domaine ; un thème ne peut jamais la masquer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mention {
    /// Identifiant de la règle métier (« F-53 », « D-80 », « FACTURE §5 »…).
    pub id: String,
    /// Code de sujet UNTDID 4451 (BT-21), par ex. « PMT » pour l'indemnité de recouvrement.
    pub code: Option<String>,
    pub texte: String,
    pub source: Source,
}
