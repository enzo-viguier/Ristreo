//! Factures reçues par la plateforme agréée.

use leptos::prelude::*;

use crate::composants::{TitreEcran, Vide};

#[component]
pub fn Recues() -> impl IntoView {
    view! {
        <TitreEcran titre="Factures reçues" />
        <Vide texte="Aucune facture reçue." />
    }
}
