//! Règles métier pures de Ristréo : aucune I/O, aucune horloge système.

mod article;
mod client;
mod controles;
mod document;
mod entreprise;
mod error;
mod fige;
pub mod format;
mod ligne;
mod melange;
mod mentions;
mod regle;
mod resume;
mod totaux;

pub use article::{Article, Unite};
pub use client::{AdresseClient, Client, TypeClient, UsageAdresse};
pub use controles::{Anomalie, controler};
pub use document::{Acompte, Document, MotifTva, QualificationAcompte, Statut, TypeDocument};
pub use entreprise::{
    Adresse, Assurance, ChampPersonnalise, Entreprise, FormeJuridique, Mediateur, PeriodeRegime,
    RegimeTva, Taille,
};
pub use error::Error;
pub use fige::{DocumentFige, Exoneration, exoneration, libelle_taux, montant_ttc, preparer};
pub use ligne::{CategorieTravaux, GenreLigne, Ligne, Nature};
pub use melange::Melange;
pub use mentions::{Mention, denomination_vendeur, mentions, sans_tva};
pub use regle::{
    LOT_0003, LOT_INITIAL, Regle, Regles, Source, lire_lot, verifier as verifier_regle,
};
pub use resume::{FiltreDocuments, ResumeDocument, Serie};
pub use totaux::{Remise, TotalTaux, Totaux, calculer_totaux};
