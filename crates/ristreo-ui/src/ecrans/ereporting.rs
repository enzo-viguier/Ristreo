//! E-reporting : déclarations de transactions et de paiements.

use leptos::prelude::*;

use crate::composants::{TitreEcran, Vide};

#[component]
pub fn Ereporting() -> impl IntoView {
    view! {
        <TitreEcran titre="E-reporting" />
        <Vide texte="Aucune opération à déclarer." />
    }
}
