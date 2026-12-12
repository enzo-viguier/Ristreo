//! Règles métier pures de Ristréo : aucune I/O, aucune horloge système.

mod article;
mod client;
mod controles;
mod document;
mod entreprise;
mod ereporting;
mod error;
mod expression;
mod facturation;
mod fige;
pub mod format;
mod franchise;
mod ligne;
mod melange;
mod mentions;
mod pa;
mod regle;
mod relance;
mod resume;
mod theme;
mod totaux;

pub use article::{Article, Unite};
pub use client::{AdresseClient, Client, TypeClient, UsageAdresse};
pub use controles::{Anomalie, controler, controler_avoir};
pub use document::{
    Acompte, Document, MotifTva, NatureFacture, QualificationAcompte, Reference, Statut,
    TypeDocument,
};
pub use entreprise::{
    Adresse, Assurance, ChampPersonnalise, DevisDefaut, Entreprise, FormeJuridique, Mediateur,
    PeriodeRegime, RegimeTva, Taille,
};
pub use ereporting::{
    EReporting, Encaissement, Flux, GenreEReporting, LigneEReporting, MontantEncaisse, Periode,
    depot_obligatoire, encaissement_a_transmettre, ereporting_obligatoire, ereporting_paiements,
    ereporting_transactions, ereporting_visible, flux, periode_calendaire, periode_paiements,
    statuts_finaux, ventiler, verifier_periodes,
};
pub use error::Error;
pub use expression::{ErreurExpression, GenreErreur, evaluer, variables_citees};
pub use facturation::{
    BaseTaux, FactureLiee, Part, bases, controler_facture_de_devis, facturer_acompte,
    facturer_situation, facturer_solde, verifier_deductions,
};
pub use fige::{DocumentFige, Exoneration, exoneration, libelle_taux, montant_ttc, preparer};
pub use franchise::{
    CumulAnnuel, EtatSeuil, Jauge, SuiviFranchise, controler_franchise, suivi_franchise,
};
pub use ligne::{CategorieTravaux, GenreLigne, Ligne, Nature};
pub use melange::{Melange, Variable};
pub use mentions::{Mention, denomination_vendeur, mentions, sans_tva};
pub use pa::{
    Accuse, CodeStatut, ConfigPa, Depot, DonneesRecues, EntreeAnnuaire, Environnement, ErreurPa,
    EtatFile, EtatPa, FactureRecue, FormatFacture, PlateformeAgreee, StatutEmis, StatutRecu,
};
pub use regle::{
    LOT_0003, LOT_0004, LOT_0005, LOT_0006, LOT_0007, LOT_0009, LOT_0011, LOT_0012, LOT_0013,
    LOT_INITIAL, Regle, Regles, Source, lire_lot, regle_concerne, regles_a_renouveler,
    verifier as verifier_regle,
};
pub use relance::{
    ConfigSmtp, Courriel, Penalites, PeriodePenalite, Securite, courriel_document,
    courriel_relance, est_echue, penalites,
};
pub use resume::{FiltreDocuments, ResumeDocument, Serie};
pub use theme::{
    CONTRASTE_MIN, Colonnes, Police, PositionLogo, ReglagesTheme, THEMES, contraste, couleur,
};
pub use totaux::{Remise, TotalTaux, Totaux, calculer_totaux};
