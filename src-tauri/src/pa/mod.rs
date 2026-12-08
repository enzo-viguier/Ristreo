//! Plateformes agréées (ADR 0005) : la PA simulée, puis les adaptateurs réels à côté.

pub mod simulee;

use ristreo_domaine::{ConfigPa, ErreurPa, PlateformeAgreee};

pub use simulee::PaSimulee;

/// PA du réglage ; `None` si aucune n'est choisie. Le secret, lu au trousseau, ne sert qu'aux
/// adaptateurs réels.
pub fn construire(
    config: &ConfigPa,
    _secret: Option<&str>,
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
