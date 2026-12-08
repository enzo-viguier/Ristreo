//! Types d'échange entre l'interface et l'application pour les listes de documents et les séries.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Statut, TypeDocument};

/// Ligne de liste : de quoi afficher et chercher sans charger le document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeDocument {
    pub id: Uuid,
    pub type_document: TypeDocument,
    pub numero: Option<String>,
    pub statut: Statut,
    pub client_id: Option<Uuid>,
    pub client_nom: Option<String>,
    pub date_emission: NaiveDate,
    pub date_validite: Option<NaiveDate>,
    pub total_ttc: Decimal,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FiltreDocuments {
    pub type_document: Option<TypeDocument>,
    pub client_id: Option<Uuid>,
    /// Numéro ou nom du client.
    pub recherche: Option<String>,
}

/// État d'une série de numérotation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Serie {
    pub code: String,
    pub prochain: i64,
    pub premier_fixe: bool,
    pub derniere_date: Option<NaiveDate>,
}
