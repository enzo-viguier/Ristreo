//! Règles métier pures de Ristréo : aucune I/O, aucune horloge système.

mod totaux;

pub use totaux::{Ligne, Nature, TotalTaux, Totaux, calculer_totaux};
