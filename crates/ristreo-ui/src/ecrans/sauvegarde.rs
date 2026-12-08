//! Sauvegarde, restauration et export complet (FACTURE §10, §11).

use leptos::prelude::*;
use serde::Deserialize;

use crate::api::appeler;
use crate::composants::{Bandeau, Modal, Squelette, TitreEcran, Vide};
use crate::etat::ctx;

#[derive(Clone, Deserialize)]
struct Sauvegarde {
    nom: String,
    automatique: bool,
    octets: u64,
}

#[derive(Clone, Deserialize)]
struct EtatSauvegardes {
    dossier: String,
    garder_auto: usize,
    sauvegardes: Vec<Sauvegarde>,
}

#[derive(Clone, Deserialize)]
struct Export {
    dossier: String,
    documents: usize,
}

fn taille(octets: u64) -> String {
    if octets >= 1_048_576 {
        format!("{:.1} Mo", octets as f64 / 1_048_576.0).replace('.', ",")
    } else {
        format!("{} ko", octets.div_ceil(1024))
    }
}

#[component]
pub fn Sauvegardes() -> impl IntoView {
    let c = ctx();
    let etat = RwSignal::new(None::<EtatSauvegardes>);
    let erreur = RwSignal::new(None::<String>);
    // Échec d'une action (sauvegarder, exporter, vérifier, restaurer) : message sans « Réessayer ».
    let erreur_action = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);
    let occupe = RwSignal::new(false);
    let a_restaurer = RwSignal::new(None::<String>);

    Effect::new(move |_| {
        version.track();
        leptos::task::spawn_local(async move {
            match appeler::<EtatSauvegardes>("sauvegardes", serde_json::json!({})).await {
                Ok(e) => {
                    etat.set(Some(e));
                    erreur.set(None);
                }
                Err(m) => erreur.set(Some(m)),
            }
        });
    });

    let sauvegarder = move |_| {
        occupe.set(true);
        erreur_action.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<String>("sauvegarder", serde_json::json!({})).await {
                Ok(nom) => {
                    c.toast(format!("Sauvegarde « {nom} » créée."));
                    version.update(|v| *v += 1);
                }
                Err(m) => erreur_action.set(Some(m)),
            }
            occupe.set(false);
        });
    };
    let exporter = move |_| {
        occupe.set(true);
        erreur_action.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<Export>("exporter_tout", serde_json::json!({})).await {
                Ok(e) => c.toast(format!(
                    "{} document(s) exporté(s) dans {}.",
                    e.documents, e.dossier
                )),
                Err(m) => erreur_action.set(Some(m)),
            }
            occupe.set(false);
        });
    };
    let verifier = move |_| {
        occupe.set(true);
        erreur_action.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<usize>("verifier_journal", serde_json::json!({})).await {
                Ok(n) => c.toast(format!(
                    "Journal d'audit intact : {n} entrée(s) vérifiée(s)."
                )),
                Err(m) => erreur_action.set(Some(m)),
            }
            occupe.set(false);
        });
    };
    let confirmer_restauration = move |_| {
        let Some(nom) = a_restaurer.get_untracked() else {
            return;
        };
        occupe.set(true);
        erreur_action.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<usize>("restaurer", serde_json::json!({ "nom": nom })).await {
                Ok(n) => {
                    a_restaurer.set(None);
                    c.toast(format!(
                        "Sauvegarde restaurée ({n} entrée(s) du journal vérifiées). L'état précédent a été copié."
                    ));
                    version.update(|v| *v += 1);
                }
                Err(m) => {
                    a_restaurer.set(None);
                    erreur_action.set(Some(m));
                }
            }
            occupe.set(false);
        });
    };

    view! {
        <TitreEcran titre="Sauvegarde et export" sous=true>
            <button class="btn principal" disabled=move || occupe.get() on:click=sauvegarder>"Sauvegarder maintenant"</button>
            <button class="btn" disabled=move || occupe.get() on:click=exporter>"Exporter tout"</button>
            <button class="btn" disabled=move || occupe.get() on:click=verifier
                title="Contrôle que l'historique des documents émis n'a pas été modifié">"Vérifier le journal"</button>
        </TitreEcran>
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        {move || erreur_action.get().map(|m| view! {
            <p class="bandeau-erreur" role="alert"><span>{m}</span>
                <button class="btn" on:click=move |_| erreur_action.set(None)>"Fermer"</button></p>
        })}
        <p class="doux">
            {move || etat.with(|e| match e {
                Some(e) => format!("Une sauvegarde automatique est faite chaque jour à l'ouverture (les {} dernières sont gardées). ", e.garder_auto),
                None => "Une sauvegarde automatique est faite chaque jour à l'ouverture. ".to_string(),
            })}
            "« Exporter tout » écrit dans Documents/Ristréo les PDF, XML, données et journal, lisibles sans Ristréo. "
            {move || {
                // Durée lue dans les règles datées (FACTURE §11), jamais écrite ici.
                let regles = ristreo_domaine::Regles::new(c.regles.get());
                match regles.entier("conservation.duree_ans", c.aujourdhui.get()) {
                    Ok(n) => format!("Les factures se conservent au moins {n} ans : aucune n'est jamais supprimée."),
                    Err(_) => "Aucune facture n'est jamais supprimée.".to_string(),
                }
            }}
        </p>
        {move || match etat.get() {
            None => erreur.get().is_none().then(|| view! { <Squelette /> }).into_any(),
            Some(e) => { let vide = e.sauvegardes.is_empty(); view! {
                <p class="aide">"Dossier des sauvegardes : " <code>{e.dossier.clone()}</code>
                    " — copiez-y un fichier de sauvegarde pour le restaurer."</p>
                {vide.then(|| view! {
                    <Vide texte="Aucune sauvegarde pour l'instant. La première est faite automatiquement à la prochaine ouverture." />
                })}
                <table class="liste" hidden=vide>
                    <caption class="sr-only">"Sauvegardes"</caption>
                    <thead><tr>
                        <th scope="col">"Fichier"</th><th scope="col">"Type"</th>
                        <th scope="col" class="num">"Taille"</th><th scope="col"><span class="sr-only">"Action"</span></th>
                    </tr></thead>
                    <tbody>
                        {e.sauvegardes.into_iter().map(|s| {
                            let nom = s.nom.clone();
                            view! {
                                <tr>
                                    <td>{s.nom.clone()}</td>
                                    <td>{if s.automatique { "Automatique" } else { "Manuelle" }}</td>
                                    <td class="num">{taille(s.octets)}</td>
                                    <td><button class="btn" on:click=move |_| a_restaurer.set(Some(nom.clone()))>"Restaurer…"</button></td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
            }.into_any() }
        }}
        {move || a_restaurer.get().map(|nom| view! {
            <Modal titre="Restaurer cette sauvegarde ?" alerte=true on_fermer=Callback::new(move |()| a_restaurer.set(None))>
                <p>{format!("Le contenu actuel sera remplacé par « {nom} ». ")}
                   "Il est d'abord copié dans le dossier des sauvegardes. Les brouillons, clients et réglages modifiés "
                   "depuis cette sauvegarde seront perdus (ils restent dans la copie « avant-restauration »). "
                   "La restauration est refusée si la copie est altérée ou plus ancienne qu'un document déjà émis."</p>
                <div class="dialogue-actions">
                    <button class="btn" data-autofocus on:click=move |_| a_restaurer.set(None)>"Annuler"</button>
                    <button class="btn danger confirmer" disabled=move || occupe.get() on:click=confirmer_restauration>"Restaurer"</button>
                </div>
            </Modal>
        })}
    }
}
