//! La Carte : articles et prestations réutilisables.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{CategorieTravaux, Nature};

/// Unité de la liste éditable, avec son code UN/ECE Rec. 20 (BT-130).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unite {
    pub libelle: String,
    pub code_un: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Article {
    /// `Uuid::nil()` tant que l'article n'est pas enregistré.
    pub id: Uuid,
    pub designation: String,
    pub description: Option<String>,
    pub unite: String,
    pub code_unite: String,
    pub prix_unitaire_ht: Decimal,
    pub taux_tva: Option<Decimal>,
    pub nature: Nature,
    /// Main-d'œuvre ou fournitures (D-44).
    pub categorie_travaux: Option<CategorieTravaux>,
    /// Garantie légale de conformité applicable (FACTURE §6).
    #[serde(default)]
    pub garantie_conformite: bool,
}
