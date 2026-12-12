//! Types d'échange entre l'interface et l'application pour les listes de documents et les séries.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{NatureFacture, Statut, TypeDocument};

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
    #[serde(default)]
    pub nature_facture: NatureFacture,
    /// Facture : total TTC des avoirs validés qui la visent.
    #[serde(default)]
    pub avoirs_ttc: Decimal,
    /// Facture ou avoir : état vis-à-vis de la plateforme agréée (J4).
    #[serde(default)]
    pub pa: Option<crate::EtatPa>,
    /// Date du premier envoi noté au journal (e-mail, messagerie ou « marqué envoyé »), pour tout
    /// document ; seul le libellé des devis s'en sert. Calculé à la lecture, jamais stocké.
    #[serde(default)]
    pub envoye_le: Option<NaiveDate>,
}

impl ResumeDocument {
    /// Facture entièrement créditée par avoir (statut calculé, FACTURE §7).
    pub fn annulee_par_avoir(&self) -> bool {
        self.type_document == TypeDocument::Facture
            && !self.avoirs_ttc.is_zero()
            && self.avoirs_ttc >= self.total_ttc
    }

    /// Reste dû : TTC moins les avoirs ; zéro pour un devis ou une facture payée.
    pub fn reste_du(&self) -> Decimal {
        if self.type_document != TypeDocument::Facture || self.statut == Statut::Payee {
            return Decimal::ZERO;
        }
        (self.total_ttc - self.avoirs_ttc).max(Decimal::ZERO)
    }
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
