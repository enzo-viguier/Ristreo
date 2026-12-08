//! Production des documents de Ristréo : XML CII (EN 16931), PDF (Typst), Factur-X.

mod cii;
mod facturx;
mod pdf;

pub use cii::generer_cii;
pub use facturx::generer_facturx;
pub use pdf::rendre_pdf;

/// Erreurs de production d'un document.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("écriture du XML Factur-X impossible : {0}")]
    Xml(#[from] std::io::Error),
    #[error("la facture contient des lignes sans taux de TVA mais aucun motif d'exonération")]
    ExonerationManquante,
    #[error("rendu PDF impossible : {0}")]
    Typst(String),
    #[error("post-traitement Factur-X du PDF impossible : {0}")]
    Pdf(#[from] lopdf::Error),
    #[error("métadonnées XMP produites par Typst inattendues : ajout Factur-X impossible")]
    XmpInattendu,
}
