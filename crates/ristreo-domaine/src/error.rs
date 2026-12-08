use chrono::NaiveDate;

/// Erreurs du domaine, en français et actionnables.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error(
        "aucune règle « {cle} » n'est valable au {}. Ajoutez une valeur datée dans l'écran Règles.",
        date.format("%d/%m/%Y")
    )]
    RegleManquante { cle: String, date: NaiveDate },
    #[error("la règle « {cle} » utilise la variable {{{variable}}}, inconnue pour ce gabarit")]
    VariableInconnue { cle: String, variable: String },
    #[error("la règle « {cle} » contient une accolade non fermée")]
    GabaritInvalide { cle: String },
    #[error("règle « {cle} » invalide : {raison}")]
    RegleInvalide { cle: String, raison: String },
    #[error("ligne {ligne} du lot de règles illisible : {raison}")]
    LotInvalide { ligne: usize, raison: String },
    #[error("seul un devis accepté peut être transformé en facture")]
    DevisNonAccepte,
    #[error("seul un devis envoyé ou accepté peut recevoir une nouvelle version")]
    VersionImpossible,
    #[error("seule une facture validée peut recevoir un avoir")]
    AvoirImpossible,
    #[error("{0}")]
    Facturation(String),
    #[error("le document n'a pas de client : choisissez-en un avant de continuer")]
    ClientManquant,
    #[error("ligne {ligne} : {erreur}")]
    Expression {
        ligne: usize,
        erreur: crate::expression::ErreurExpression,
    },
    #[error("{0}")]
    Melange(String),
    #[error("{0}")]
    Options(String),
    #[error("{0}")]
    Theme(String),
    #[error("{0}")]
    Configuration(String),
    #[error("{0}")]
    Encaissement(String),
}
