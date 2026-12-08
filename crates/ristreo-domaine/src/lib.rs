//! Règles métier pures de Ristréo : aucune I/O, aucune horloge système.

mod facture;
mod totaux;

pub use facture::{Adresse, Exoneration, Facture, Mention, Partie};
pub use totaux::{Ligne, Nature, TotalTaux, Totaux, calculer_totaux};
