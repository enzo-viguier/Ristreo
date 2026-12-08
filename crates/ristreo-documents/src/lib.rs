//! Production des documents de Ristréo : PDF/A-3b et aperçu SVG (Typst), XML CII (EN 16931), Factur-X.

mod cii;
mod facturx;
mod pdf;
mod recue;

pub use cii::generer_cii;
pub use facturx::{extraire_xml, generer_facturx, generer_facturx_avec};
pub use pdf::{rendre_apercu, rendre_pdf, verifier_logo};
pub use recue::lire_facture_recue;

/// Erreurs de production d'un document.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("écriture du XML Factur-X impossible : {0}")]
    Xml(#[from] std::io::Error),
    #[error("rendu PDF impossible : {0}")]
    Typst(String),
    #[error("post-traitement Factur-X du PDF impossible : {0}")]
    Pdf(#[from] lopdf::Error),
    #[error("métadonnées XMP produites par Typst inattendues : ajout Factur-X impossible")]
    XmpInattendu,
    #[error("logo refusé : choisissez une image PNG ou JPEG")]
    LogoInvalide,
    #[error("le PDF ne contient pas de fichier factur-x.xml")]
    XmlAbsent,
}
