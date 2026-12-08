//! Plateformes agréées (ADR 0005) : la PA simulée, puis les adaptateurs réels à côté.

pub mod pompe;
pub mod simulee;

use ristreo_domaine::{ConfigPa, ErreurPa, PlateformeAgreee};

pub use simulee::PaSimulee;

/// PA du réglage ; `None` si aucune n'est choisie. Le secret, lu au trousseau, ne sert qu'aux
/// adaptateurs réels.
pub fn construire(
    config: &ConfigPa,
    _secret: Option<&Secret>,
) -> Result<Option<Box<dyn PlateformeAgreee + Send>>, ErreurPa> {
    match config.plateforme.as_str() {
        "aucune" => Ok(None),
        "simulee" => Ok(Some(Box::new(PaSimulee))),
        autre => Err(ErreurPa::Configuration(format!(
            "aucun adaptateur pour la plateforme « {autre} » dans cette version"
        ))),
    }
}

/// Empreinte SHA-256 en hexadécimal.
pub fn sha256(octets: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(octets)
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect()
}

const REGLAGE_PA: &str = "pa";
const TROUSSEAU_INDISPONIBLE: &str = "Le trousseau du système est indisponible : le secret de la plateforme ne peut pas être enregistré.";

/// Réglage de la PA (sans secret) ; « aucune » par défaut.
pub fn config(base: &ristreo_stockage::Base) -> Result<ConfigPa, String> {
    Ok(base
        .reglage::<ConfigPa>(REGLAGE_PA)
        .map_err(|e| e.to_string())?
        .unwrap_or_default())
}

pub fn enregistrer_config(base: &ristreo_stockage::Base, config: &ConfigPa) -> Result<(), String> {
    base.enregistrer_reglage(REGLAGE_PA, config)
        .map_err(|e| e.to_string())
}

/// Secret d'API, jamais affiché ni journalisé.
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

fn entree(config: &ConfigPa) -> Result<keyring::Entry, String> {
    keyring::Entry::new(
        crate::email::SERVICE,
        &format!(
            "pa:{}:{}",
            config.plateforme,
            config.identifiant_compte.as_deref().unwrap_or("")
        ),
    )
    .map_err(|_| TROUSSEAU_INDISPONIBLE.to_string())
}

pub fn enregistrer_secret(config: &ConfigPa, secret: &Secret) -> Result<(), String> {
    entree(config)?
        .set_password(&secret.0)
        .map_err(|_| TROUSSEAU_INDISPONIBLE.to_string())
}

/// Secret au trousseau ; `None` s'il n'y en a pas (la PA simulée n'en demande pas).
pub fn lire_secret(config: &ConfigPa) -> Result<Option<Secret>, String> {
    match entree(config)?.get_password() {
        Ok(s) => Ok(Some(Secret(s))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(TROUSSEAU_INDISPONIBLE.into()),
    }
}

pub fn oublier_secret(config: &ConfigPa) -> Result<(), String> {
    match entree(config)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(TROUSSEAU_INDISPONIBLE.into()),
    }
}

/// Message d'erreur stockable : sans le secret, 500 caractères au plus.
pub fn nettoyer(message: &str, secret: Option<&Secret>) -> String {
    let mut m = message.to_string();
    if let Some(s) = secret.filter(|s| !s.0.is_empty()) {
        m = m.replace(&s.0, "***");
    }
    m.chars().take(500).collect()
}
