//! Écran d'accueil : liste des documents.

use leptos::prelude::*;
use ristreo_domaine::{
    EtatFile, EtatSeuil, FiltreDocuments, Nature, ResumeDocument, Statut, SuiviFranchise,
    TypeDocument, format::euros,
};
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
    let echecs = RwSignal::new(false);
    let nb_echecs = Memo::new(move |_| {
        lignes.with(|l| {
            l.as_ref().map_or(0, |l| {
                l.iter()
                    .filter(|d| {
                        d.pa.as_ref()
                            .is_some_and(|p| matches!(p.file, Some(EtatFile::EnEchec { .. })))
                    })
                    .count()
            })
        })
    });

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
        c.tic.track();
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
        <crate::ecrans::regles::BandeauRegles />
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        <Franchise version />
        <div class="outils">
            <div class="onglets" role="group" aria-label="Type de document">
                {[("Tous", None), ("Devis", Some(TypeDocument::Devis)), ("Factures", Some(TypeDocument::Facture)), ("Avoirs", Some(TypeDocument::Avoir))]
                    .into_iter().map(|(nom, t)| view! {
                        <button aria-pressed=move || (type_filtre.get() == t).to_string()
                            on:click=move |_| type_filtre.set(t)>{nom}</button>
                    }).collect_view()}
            </div>
            {move || (nb_echecs.get() > 0).then(|| view! {
                <button class="btn" aria-pressed=move || echecs.get().to_string()
                    on:click=move |_| echecs.update(|e| *e = !*e)>
                    {format!("Échecs de transmission ({})", nb_echecs.get())}
                </button>
            })}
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
            Some(l) => {
                let l = if echecs.get() && nb_echecs.get() > 0 {
                    l.into_iter()
                        .filter(|d| d.pa.as_ref().is_some_and(|p| matches!(p.file, Some(EtatFile::EnEchec { .. }))))
                        .collect()
                } else {
                    l
                };
                view! { <TableDocuments lignes=l /> }.into_any()
            }
        }}
    }
}

/// Jauges de la franchise en base (FACTURE §4.1) ; rien hors franchise.
#[component]
fn Franchise(version: RwSignal<u64>) -> impl IntoView {
    let suivi = RwSignal::new(None::<SuiviFranchise>);
    Effect::new(move |_| {
        version.track();
        leptos::task::spawn_local(async move {
            if let Ok(s) =
                appeler::<Option<SuiviFranchise>>("suivi_franchise_annee", serde_json::json!({}))
                    .await
            {
                suivi.set(s);
            }
        });
    });
    move || {
        suivi.get().map(|s| view! {
        <section class="franchise" aria-labelledby="titre-franchise">
            <h2 id="titre-franchise">{format!("Franchise en base {}", s.annee)}</h2>
            {s.jauges.into_iter().map(|j| {
                // Activité mixte : le montant comparé au seuil des biens est le total (règle `[C]`).
                let nature = match j.nature {
                    Nature::Bien if j.montant != s.cumul.biens => "Activité mixte : biens et services",
                    Nature::Bien => "Ventes de biens",
                    Nature::Service => "Prestations de services",
                };
                let alerte = !matches!(j.etat, EtatSeuil::Sous);
                let max = j.seuil_majore.or(j.seuil_base);
                view! {
                    <div class="jauge" class:alerte=alerte>
                        <div class="jauge-ligne">
                            <span>{nature}</span>
                            <span class="num">{euros(j.montant)}
                                {j.seuil_base.map(|b| format!(" / seuil {}", euros(b)))}</span>
                        </div>
                        {max.map(|m| view! {
                            <meter min="0" max=m.to_string() value=j.montant.to_string()
                                low=j.seuil_base.unwrap_or(m).to_string() high=j.seuil_base.unwrap_or(m).to_string()
                                aria-label=format!("{nature} : {} sur {}", euros(j.montant), euros(m))></meter>
                        })}
                        {(!j.message.is_empty()).then(|| view! {
                            <p class=if alerte { "jauge-message" } else { "aide" } role=alerte.then_some("status")>{j.message.clone()}</p>
                        })}
                    </div>
                }
            }).collect_view()}
        </section>
    })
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
    let avec_pa = lignes.iter().any(|d| d.pa.is_some());
    view! {
                <table class="liste">
                    <caption class="sr-only">"Documents"</caption>
                    <thead><tr>
                        <th scope="col">"Numéro"</th><th scope="col">"Client"</th><th scope="col">"Date"</th>
                        <th scope="col">"Statut"</th>
                        {avec_pa.then(|| view! { <th scope="col">"Plateforme"</th> })}
                        <th scope="col" class="num">"Total TTC"</th>
                    </tr></thead>
                    <tbody>
                        {lignes.into_iter().map(|d| {
                            let id = d.id;
                            let jour = c.aujourdhui.get_untracked();
                            let expire = d.type_document == TypeDocument::Devis && d.statut == Statut::Envoye
                                && d.date_validite.is_some_and(|v| jour > v);
                            let statut = if d.annulee_par_avoir() {
                                "Annulée par avoir".to_string()
                            } else {
                                libelle_statut(d.type_document, d.statut, expire, d.envoye_le)
                            };
                            view! {
                                <tr tabindex="0" on:click=move |_| ouvrir(id) on:keydown=move |ev| touche_ligne(ev, id)>
                                    <td>{d.numero.clone().unwrap_or_else(|| "Brouillon".into())}</td>
                                    <td>{d.client_nom.clone().unwrap_or_else(|| "—".into())}</td>
                                    <td>{date_fr(d.date_emission)}</td>
                                    <td><Pastille texte=statut /></td>
                                    {avec_pa.then(|| view! { <td>{d.pa.clone().map(|p| view! { <crate::pa::PastillePa etat=p /> })}</td> })}
                                    <td class="num">{euros(d.total_ttc)}</td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
    }
}
