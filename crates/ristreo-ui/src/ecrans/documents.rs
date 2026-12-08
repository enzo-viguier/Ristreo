//! Écran d'accueil : liste des documents.

use leptos::prelude::*;
use ristreo_domaine::{FiltreDocuments, ResumeDocument, Statut, TypeDocument, format::euros};
use wasm_bindgen::JsCast;

use crate::api::appeler;
use crate::composants::{Bandeau, Pastille, Squelette, TitreEcran, Vide, libelle_statut};
use crate::etat::{Route, Source, ctx};
use crate::util::{anti_rebond, date_fr, valeur_evt};

#[component]
pub fn Documents() -> impl IntoView {
    let c = ctx();
    let type_filtre = RwSignal::new(None::<TypeDocument>);
    let recherche = RwSignal::new(String::new());
    let lignes = RwSignal::new(None::<Vec<ResumeDocument>>);
    let erreur = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);

    let charger = move || {
        let filtre = FiltreDocuments {
            type_document: type_filtre.get_untracked(),
            client_id: None,
            recherche: Some(recherche.get_untracked()).filter(|r| !r.trim().is_empty()),
        };
        leptos::task::spawn_local(async move {
            match appeler::<Vec<ResumeDocument>>(
                "documents",
                serde_json::json!({ "filtre": filtre }),
            )
            .await
            {
                Ok(l) => {
                    lignes.set(Some(l));
                    erreur.set(None);
                }
                Err(m) => erreur.set(Some(m)),
            }
        });
    };
    Effect::new(move |_| {
        type_filtre.track();
        version.track();
        charger();
    });
    let differe = anti_rebond(150, charger);

    view! {
        <TitreEcran titre="Documents">
            <button class="btn principal" on:click=move |_| c.aller(Route::Editeur(Source::Nouveau(TypeDocument::Devis, None)))>
                "Nouveau devis " <kbd>"Ctrl+N"</kbd>
            </button>
            <button class="btn" on:click=move |_| c.aller(Route::Editeur(Source::Nouveau(TypeDocument::Facture, None)))>
                "Nouvelle facture " <kbd>"Ctrl+Maj+N"</kbd>
            </button>
        </TitreEcran>
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        <div class="outils">
            <div class="onglets" role="group" aria-label="Type de document">
                {[("Tous", None), ("Devis", Some(TypeDocument::Devis)), ("Factures", Some(TypeDocument::Facture))]
                    .into_iter().map(|(nom, t)| view! {
                        <button aria-pressed=move || (type_filtre.get() == t).to_string()
                            on:click=move |_| type_filtre.set(t)>{nom}</button>
                    }).collect_view()}
            </div>
            <input type="search" data-recherche aria-label="Rechercher un numéro ou un client"
                placeholder="Numéro ou client (/)" prop:value=move || recherche.get()
                on:input=move |ev| { recherche.set(valeur_evt(&ev)); differe(); } />
        </div>
        {move || match lignes.get() {
            None if erreur.get().is_none() => view! { <Squelette /> }.into_any(),
            None => ().into_any(),
            Some(l) if l.is_empty() => {
                let filtre_actif = !recherche.get().trim().is_empty() || type_filtre.get().is_some();
                if filtre_actif {
                    view! { <Vide texte="Aucun document ne correspond." /> }.into_any()
                } else {
                    view! {
                        <Vide texte="Aucun document. Créez votre premier devis : Ctrl+N"
                            action="Nouveau devis" sur_action=Callback::new(move |()|
                                c.aller(Route::Editeur(Source::Nouveau(TypeDocument::Devis, None)))) />
                    }.into_any()
                }
            }
            Some(l) => view! { <TableDocuments lignes=l /> }.into_any(),
        }}
    }
}

/// Table des documents (accueil et historique d'un client).
#[component]
pub fn TableDocuments(lignes: Vec<ResumeDocument>) -> impl IntoView {
    let c = ctx();
    let ouvrir = move |id| c.aller(Route::Editeur(Source::Id(id)));
    let touche_ligne = move |ev: web_sys::KeyboardEvent, id| {
        let voisin = |suivant: bool| {
            let cible = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
            let v = cible.and_then(|e| {
                if suivant {
                    e.next_element_sibling()
                } else {
                    e.previous_element_sibling()
                }
            });
            if let Some(h) = v.and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
                ev.prevent_default();
                let _ = h.focus();
            }
        };
        match ev.key().as_str() {
            "Enter" => ouvrir(id),
            "ArrowDown" => voisin(true),
            "ArrowUp" => voisin(false),
            _ => {}
        }
    };
    view! {
                <table class="liste">
                    <caption class="sr-only">"Documents"</caption>
                    <thead><tr>
                        <th scope="col">"Numéro"</th><th scope="col">"Client"</th><th scope="col">"Date"</th>
                        <th scope="col">"Statut"</th><th scope="col" class="num">"Total TTC"</th>
                    </tr></thead>
                    <tbody>
                        {lignes.into_iter().map(|d| {
                            let id = d.id;
                            let jour = c.aujourdhui.get_untracked();
                            let expire = d.type_document == TypeDocument::Devis && d.statut == Statut::Envoye
                                && d.date_validite.is_some_and(|v| jour > v);
                            let statut = libelle_statut(d.type_document, d.statut, expire);
                            view! {
                                <tr tabindex="0" on:click=move |_| ouvrir(id) on:keydown=move |ev| touche_ligne(ev, id)>
                                    <td>{d.numero.clone().unwrap_or_else(|| "Brouillon".into())}</td>
                                    <td>{d.client_nom.clone().unwrap_or_else(|| "—".into())}</td>
                                    <td>{date_fr(d.date_emission)}</td>
                                    <td><Pastille texte=statut /></td>
                                    <td class="num">{euros(d.total_ttc)}</td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
    }
}
