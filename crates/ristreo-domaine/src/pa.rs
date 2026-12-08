//! Raccordement à une plateforme agréée (FACTURE §9, ADR 0005) : trait et types, sans I/O.
//!
//! Les types sont **internes à Ristréo** : aucun code de statut ni champ des spécifications DGFiP
//! n'est reproduit ici. L'adaptateur d'une PA réelle les traduit et garde le code reçu tel quel.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{EReporting, Encaissement};

/// Plateforme agréée. Synchrone : l'application l'appelle hors des fils de l'interface.
pub trait PlateformeAgreee {
    /// Nom journalisé avec chaque transmission (« simulee », nom de l'adaptateur).
    fn nom(&self) -> &str;
    fn deposer(&self, depot: &Depot) -> Result<Accuse, ErreurPa>;
    fn statuts(&self, identifiant_pa: &str) -> Result<Vec<StatutRecu>, ErreurPa>;
    fn envoyer_statut(&self, statut: &StatutEmis) -> Result<Accuse, ErreurPa>;
    fn annuaire(&self, siren: &str) -> Result<Vec<EntreeAnnuaire>, ErreurPa>;
    /// Factures fournisseurs reçues après l'identifiant donné (toutes si `None`).
    fn factures_recues(&self, apres: Option<&str>) -> Result<Vec<FactureRecue>, ErreurPa>;
    fn transmettre_ereporting(&self, declaration: &EReporting) -> Result<Accuse, ErreurPa>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatFacture {
    FacturX,
    Cii,
    Ubl,
    Autre,
}

/// Dépôt d'une facture émise : le fichier stocké à l'émission, jamais régénéré.
#[derive(Debug, Clone, PartialEq)]
pub struct Depot {
    /// Identifiant de l'opération : clé d'idempotence, identique à chaque rejeu.
    pub reference: Uuid,
    pub numero: String,
    pub format: FormatFacture,
    pub octets: Vec<u8>,
    pub sha256: String,
    /// Adresse de facturation électronique du client.
    pub destinataire: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accuse {
    pub identifiant_pa: String,
    /// Horodatage tel que donné par la PA.
    pub horodatage: String,
}

/// Statut du cycle de vie, code interne à Ristréo (liste de FACTURE §9.3, `[C]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeStatut {
    Deposee,
    Rejetee,
    Refusee,
    Encaissee,
    /// Réponse à une facture reçue (`[C]`).
    Acceptee,
    /// Code inconnu de Ristréo, conservé tel que reçu dans `code_pa`.
    Autre,
}

impl CodeStatut {
    /// Suffixe des règles `libelle.statut_pa.<cle>`.
    pub fn cle(self) -> &'static str {
        match self {
            Self::Deposee => "deposee",
            Self::Rejetee => "rejetee",
            Self::Refusee => "refusee",
            Self::Encaissee => "encaissee",
            Self::Acceptee => "acceptee",
            Self::Autre => "autre",
        }
    }

    pub fn depuis_cle(cle: &str) -> Self {
        [
            Self::Deposee,
            Self::Rejetee,
            Self::Refusee,
            Self::Encaissee,
            Self::Acceptee,
        ]
        .into_iter()
        .find(|c| c.cle() == cle)
        .unwrap_or(Self::Autre)
    }

    /// Statut après lequel aucun autre n'est attendu : la relève s'arrête.
    pub fn est_final(self) -> bool {
        matches!(self, Self::Rejetee | Self::Refusee | Self::Encaissee)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatutRecu {
    pub code: CodeStatut,
    /// Code brut de la PA, conservé.
    pub code_pa: String,
    pub libelle_pa: Option<String>,
    pub motif: Option<String>,
    pub horodatage_pa: String,
}

/// Statut émis par Ristréo : encaissement d'une facture, réponse à une facture reçue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatutEmis {
    pub reference: Uuid,
    pub identifiant_pa: String,
    pub code: CodeStatut,
    pub encaissement: Option<Encaissement>,
    pub motif: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntreeAnnuaire {
    pub siren: String,
    pub siret: Option<String>,
    pub adresse_electronique: String,
    pub libelle: Option<String>,
}

/// Facture fournisseur telle que reçue.
#[derive(Debug, Clone, PartialEq)]
pub struct FactureRecue {
    pub identifiant_pa: String,
    /// Affiché seulement, jamais utilisé comme chemin.
    pub nom_fichier: String,
    pub format: FormatFacture,
    pub octets: Vec<u8>,
}

/// Données lues dans une facture reçue (affichage).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DonneesRecues {
    pub numero: String,
    pub date: Option<String>,
    pub fournisseur: String,
    pub fournisseur_siren: Option<String>,
    pub fournisseur_tva: Option<String>,
    pub total_ht: Option<Decimal>,
    pub total_tva: Option<Decimal>,
    pub total_ttc: Option<Decimal>,
    pub echeance: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErreurPa {
    /// Coupure, délai, indisponibilité : rejeu automatique.
    #[error("plateforme injoignable : {0}")]
    Temporaire(String),
    /// Refus de la plateforme : rejeu manuel après correction.
    #[error("refusé par la plateforme : {0}")]
    Definitive(String),
    /// Accès ou secret à revoir dans Paramètres → Plateforme agréée.
    #[error("configuration de la plateforme : {0}")]
    Configuration(String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Environnement {
    #[default]
    Test,
    Production,
}

/// Réglage de la PA, sans aucun secret (le secret est au trousseau, ADR 0004 et 0005).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigPa {
    /// « aucune », « simulee », ou le nom d'un adaptateur.
    pub plateforme: String,
    pub identifiant_compte: Option<String>,
    #[serde(default)]
    pub environnement: Environnement,
}

impl Default for ConfigPa {
    fn default() -> Self {
        ConfigPa {
            plateforme: "aucune".into(),
            identifiant_compte: None,
            environnement: Environnement::Test,
        }
    }
}

impl ConfigPa {
    pub fn configuree(&self) -> bool {
        self.plateforme != "aucune"
    }
}

/// État de la file d'envoi d'un document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "etat")]
pub enum EtatFile {
    EnAttente,
    EnEchec { message: String, definitif: bool },
    Transmise,
}

/// Ce que l'interface affiche d'un document vis-à-vis de la PA.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EtatPa {
    pub file: Option<EtatFile>,
    pub dernier_statut: Option<CodeStatut>,
    /// Transmis à la PA simulée : rien n'est parti à l'administration.
    pub simulee: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fac93_statut_inconnu_conserve_en_autre() {
        assert_eq!(CodeStatut::depuis_cle("deposee"), CodeStatut::Deposee);
        assert_eq!(CodeStatut::depuis_cle("XYZ-42"), CodeStatut::Autre);
        assert!(CodeStatut::Encaissee.est_final() && !CodeStatut::Deposee.est_final());
    }
}
