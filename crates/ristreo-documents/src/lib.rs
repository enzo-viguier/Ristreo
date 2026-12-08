//! Production des documents de Ristréo : XML CII (EN 16931), PDF (Typst), Factur-X.

mod cii;

pub use cii::generer_cii;

/// Erreurs de production d'un document.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("écriture du XML Factur-X impossible : {0}")]
    Xml(#[from] std::io::Error),
    #[error("la facture contient des lignes sans taux de TVA mais aucun motif d'exonération")]
    ExonerationManquante,
}
