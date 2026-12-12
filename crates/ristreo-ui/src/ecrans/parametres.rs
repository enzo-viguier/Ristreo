//! Paramètres d'interface : thème, taille du texte, densité, animations (stockés localement).

use leptos::prelude::*;

use crate::composants::TitreEcran;
use crate::etat::{Section, ctx};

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

/// Couleur d'accent de l'interface : ajustée si elle manque de contraste dans un thème.
#[component]
fn Accent() -> impl IntoView {
    let c = ctx();
    let valeur = move || {
        let a = c.accent.get();
        if a.is_empty() {
            "#c8692d".to_string()
        } else {
            a
        }
    };
    let notes = move || {
        let a = c.accent.get();
        [("clair", false), ("sombre", true)]
            .into_iter()
            .filter_map(|(nom, sombre)| {
                crate::accent::ajuster(&a, sombre).filter(|x| x.modifie).map(|x| {
                    format!(
                        "Thème {nom} : cette teinte manquait de contraste ; elle est remplacée automatiquement par {} (boutons : {}).",
                        x.accent, x.bouton_fond
                    )
                })
            })
            .collect::<Vec<_>>()
    };
    view! {
        <fieldset class="choix-radio-groupe">
            <legend>"Couleur d'accent"</legend>
            <div class="rangee-couleur">
                <label for="accent-interface" class="sr-only">"Couleur d'accent de l'interface"</label>
                <input id="accent-interface" type="color" aria-describedby="accent-aide" prop:value=valeur
                    on:input=move |e| c.accent.set(crate::util::valeur_evt(&e)) />
                <button class="btn petit" on:click=move |_| c.accent.set(String::new())>"Couleur Ristréo"</button>
            </div>
            <div id="accent-aide" class="aide">
                "Boutons, repères et liens de l'interface (pas les documents). Si la teinte est trop claire ou trop foncée pour un thème, Ristréo l'ajuste pour garder le texte lisible."
                <div role="status">{move || notes().into_iter().map(|n| view! { <p>{n}</p> }).collect_view()}</div>
            </div>
        </fieldset>
    }
}

/// Sommaire : (section, libellé).
const SECTIONS: [(Section, &str); 6] = [
    (Section::Entreprise, "Entreprise"),
    (Section::Messagerie, "Messagerie"),
    (Section::Sauvegarde, "Sauvegarde"),
    (Section::MisesAJour, "Mises à jour"),
    (Section::Plateforme, "Plateforme agréée"),
    (Section::Interface, "Interface"),
];

#[component]
fn Interface() -> impl IntoView {
    let c = ctx();
    view! {
        <section aria-labelledby="interface-titre">
            <h2 id="interface-titre" tabindex="-1">"Interface"</h2>
            <p class="doux">"Ces préférences d'affichage restent sur cet ordinateur ; elles s'appliquent tout de suite."</p>
            <Radios legende="Thème" nom="theme" valeur=c.theme
                options=vec![("clair", "Clair"), ("sombre", "Sombre"), ("systeme", "Système")] />
            <Radios legende="Taille du texte" nom="taille" valeur=c.taille
                options=vec![("87.5", "87,5 %"), ("100", "100 %"), ("112.5", "112,5 %"), ("125", "125 %")] />
            <Radios legende="Densité" nom="densite" valeur=c.densite
                options=vec![("confortable", "Confortable"), ("compacte", "Compacte")] />
            <Radios legende="Animations" nom="animations" valeur=c.animations
                options=vec![("systeme", "Suivre le système"), ("normales", "Activées"), ("reduites", "Réduites")] />
            <Accent />
        </section>
    }
}

/// Page à sections : sommaire vertical à gauche, section choisie à droite.
#[component]
pub fn Parametres(section: Section) -> impl IntoView {
    let courante = RwSignal::new(section);
    view! {
        <TitreEcran titre="Paramètres" />
        <div class="deux-col parametres">
            <nav aria-label="Sections des paramètres" class="sommaire">
                <ul>
                    {SECTIONS.into_iter().map(|(s, nom)| view! {
                        <li>
                            <button class="nav-section" aria-current=move || (courante.get() == s).then_some("true")
                                on:click=move |_| courante.set(s)>{nom}</button>
                        </li>
                    }).collect_view()}
                </ul>
            </nav>
            <div class="section-param">
                {move || match courante.get() {
                    Section::Interface => view! { <Interface /> }.into_any(),
                    Section::Entreprise => view! { <crate::ecrans::profil::Profil /> }.into_any(),
                    Section::Messagerie => view! { <crate::ecrans::messagerie::Messagerie /> }.into_any(),
                    Section::Plateforme => view! { <crate::ecrans::plateforme::Plateforme /> }.into_any(),
                    Section::Sauvegarde => view! { <crate::ecrans::sauvegarde::Sauvegardes /> }.into_any(),
                    Section::MisesAJour => view! { <crate::mise_a_jour::SectionMisesAJour /> }.into_any(),
                }}
            </div>
        </div>
    }
}
