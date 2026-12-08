//! Fichier clients (FACTURE §2.3, DEVIS §3.3).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Adresse;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeClient {
    #[default]
    Professionnel,
    Particulier,
    Public,
    Association,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageAdresse {
    #[default]
    Facturation,
    Livraison,
    /// Lieu d'exécution des travaux ou de la prestation (D-32).
    Execution,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AdresseClient {
    pub usage: UsageAdresse,
    pub adresse: Adresse,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Client {
    /// `Uuid::nil()` tant que le client n'est pas enregistré.
    pub id: Uuid,
    pub type_client: TypeClient,
    pub nom: String,
    pub siren: Option<String>,
    pub num_tva: Option<String>,
    pub adresses: Vec<AdresseClient>,
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub notes: Option<String>,
    /// Adresse de facturation électronique (annuaire) ; exigée en Factur-X (BR-FR-12, J2).
    pub adresse_electronique: Option<String>,
}

impl Client {
    /// Client professionnel au sens des règles de règlement (F-50 à F-53) : tout sauf le particulier.
    /// Secteur public et associations sont traités en professionnels (`[C]`).
    pub fn est_professionnel(&self) -> bool {
        self.type_client != TypeClient::Particulier
    }

    /// Adresse de facturation, à défaut la première adresse saisie.
    pub fn adresse_facturation(&self) -> Option<&Adresse> {
        self.adresses
            .iter()
            .find(|a| a.usage == UsageAdresse::Facturation)
            .or(self.adresses.first())
            .map(|a| &a.adresse)
    }

    pub fn adresse(&self, usage: UsageAdresse) -> Option<&Adresse> {
        self.adresses
            .iter()
            .find(|a| a.usage == usage)
            .map(|a| &a.adresse)
    }

    /// Pays de l'adresse de facturation (France si aucune adresse).
    pub fn pays(&self) -> &str {
        self.adresse_facturation().map_or("FR", |a| a.pays.as_str())
    }
}
