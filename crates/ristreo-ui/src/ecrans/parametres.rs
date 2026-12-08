//! Paramètres d'interface : thème, taille du texte, densité, animations (stockés localement).

use leptos::prelude::*;

use crate::composants::TitreEcran;
use crate::etat::ctx;

#[component]
fn Radios(
    legende: &'static str,
    nom: &'static str,
    valeur: RwSignal<String>,
    options: Vec<(&'static str, &'static str)>,
) -> impl IntoView {
    view! {
        <fieldset class="choix-radio-groupe">
            <legend>{legende}</legend>
            <div class="choix-radio">
                {options.into_iter().map(|(v, l)| view! {
                    <label>
                        <input type="radio" name=nom value=v prop:checked=move || valeur.get() == v
                            on:change=move |_| valeur.set(v.to_string()) />
                        {l}
                    </label>
                }).collect_view()}
            </div>
        </fieldset>
    }
}

#[component]
pub fn Parametres() -> impl IntoView {
    let c = ctx();
    view! {
        <TitreEcran titre="Paramètres d'interface" />
        <p class="doux">"Ces préférences d'affichage restent sur cet ordinateur ; elles s'appliquent tout de suite."</p>
        <Radios legende="Thème" nom="theme" valeur=c.theme
            options=vec![("clair", "Clair"), ("sombre", "Sombre"), ("systeme", "Système")] />
        <Radios legende="Taille du texte" nom="taille" valeur=c.taille
            options=vec![("87.5", "87,5 %"), ("100", "100 %"), ("112.5", "112,5 %"), ("125", "125 %")] />
        <Radios legende="Densité" nom="densite" valeur=c.densite
            options=vec![("confortable", "Confortable"), ("compacte", "Compacte")] />
        <Radios legende="Animations" nom="animations" valeur=c.animations
            options=vec![("systeme", "Suivre le système"), ("normales", "Activées"), ("reduites", "Réduites")] />
        <crate::ecrans::messagerie::Messagerie />
    }
}
