//! Import CSV des clients : fichier, aperçu (nouveaux, doublons, rejets), choix par doublon.

use leptos::prelude::*;
use ristreo_domaine::Client;
use serde::Deserialize;
use wasm_bindgen::JsCast;

use crate::api::appeler;
use crate::composants::Modal;
use crate::etat::ctx;

#[derive(Deserialize, Clone)]
struct Doublon {
    ligne: usize,
    existant: Client,
    importe: Client,
    critere: String,
}

#[derive(Deserialize, Clone)]
struct Rejet {
    ligne: usize,
    message: String,
}

#[derive(Deserialize, Clone)]
struct Apercu {
    nouveaux: Vec<Client>,
    doublons: Vec<Doublon>,
    rejets: Vec<Rejet>,
    windows_1252: bool,
}

#[derive(Deserialize)]
struct Rapport {
    ajoutes: usize,
    remplaces: usize,
    ignores: usize,
    #[serde(default)]
    completes: usize,
}

fn resume(c: &Client) -> String {
    let mut p = vec![c.nom.clone()];
    p.extend(c.siren.clone());
    p.extend(c.email.clone());
    p.join(" · ")
}

fn pluriel(n: usize, un: &str, plusieurs: &str) -> String {
    format!("{n} {}", if n > 1 { plusieurs } else { un })
}

#[component]
pub fn DialogueImport(fermer: Callback<()>, fait: Callback<()>) -> impl IntoView {
    let c = ctx();
    // `valeur` brute renvoyée telle quelle à `importer_clients` ; `apercu` sert à l'affichage.
    let brut = RwSignal::new(None::<serde_json::Value>);
    let apercu = RwSignal::new(None::<Apercu>);
    let choix = RwSignal::new(Vec::<RwSignal<String>>::new());
    let erreur = RwSignal::new(None::<String>);
    let occupe = RwSignal::new(false);
    let pour_tous = RwSignal::new(String::new());

    let lire = move |ev: web_sys::Event| {
        let Some(fichier) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
            .and_then(|i| i.files())
            .and_then(|f| f.get(0))
        else {
            return;
        };
        erreur.set(None);
        apercu.set(None);
        occupe.set(true);
        leptos::task::spawn_local(async move {
            let lu = wasm_bindgen_futures::JsFuture::from(fichier.array_buffer()).await;
            let Ok(buf) = lu else {
                let _ = erreur.try_set(Some(
                    "Impossible de lire ce fichier : vérifiez qu'il n'est pas ouvert ailleurs, puis choisissez-le à nouveau.".into(),
                ));
                let _ = occupe.try_set(false);
                return;
            };
            let octets = js_sys::Uint8Array::new(&buf).to_vec();
            match appeler::<serde_json::Value>(
                "analyser_import_clients",
                serde_json::json!({"octets": octets}),
            )
            .await
            {
                Ok(v) => match serde_json::from_value::<Apercu>(v.clone()) {
                    Ok(a) => {
                        // Par défaut, rien n'est écrasé : « Ignorer ».
                        let _ = choix.try_set(
                            a.doublons
                                .iter()
                                .map(|_| RwSignal::new("ignorer".to_string()))
                                .collect(),
                        );
                        let _ = brut.try_set(Some(v));
                        let _ = apercu.try_set(Some(a));
                    }
                    Err(e) => {
                        let _ = erreur.try_set(Some(format!("Réponse inattendue : {e}")));
                    }
                },
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
            let _ = occupe.try_set(false);
        });
    };

    let importer = move |_| {
        let Some(valeur) = brut.get_untracked() else {
            return;
        };
        let choix_v: Vec<String> = choix
            .get_untracked()
            .iter()
            .map(|s| s.get_untracked())
            .collect();
        occupe.set(true);
        erreur.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<Rapport>(
                "importer_clients",
                serde_json::json!({"apercu": valeur, "choix": choix_v}),
            )
            .await
            {
                Ok(r) => {
                    let mut parties = vec![
                        pluriel(r.ajoutes, "client ajouté", "clients ajoutés"),
                        pluriel(r.remplaces, "remplacé", "remplacés"),
                    ];
                    if r.completes > 0 {
                        parties.push(pluriel(r.completes, "complété", "complétés"));
                    }
                    parties.push(pluriel(r.ignores, "ignoré", "ignorés"));
                    c.toast(format!("Import terminé : {}.", parties.join(", ")));
                    fait.run(());
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                    let _ = occupe.try_set(false);
                }
            }
        });
    };
    // Récapitulatif dynamique selon les choix de doublons.
    let libelle_import = move || {
        let Some(a) = apercu.get() else {
            return "Importer".to_string();
        };
        let choix_v: Vec<String> = choix.get().iter().map(|s| s.get()).collect();
        let remplaces = choix_v.iter().filter(|c| *c == "remplacer").count();
        let completes = choix_v.iter().filter(|c| *c == "completer").count();
        let ajoutes = a.nouveaux.len() + choix_v.iter().filter(|c| *c == "ajouter").count();
        let mut suite = vec![];
        if remplaces > 0 {
            suite.push(format!("{remplaces} remplacés"));
        }
        if completes > 0 {
            suite.push(format!("{completes} complétés"));
        }
        let base = format!("Importer {}", pluriel(ajoutes, "client", "clients"));
        if suite.is_empty() {
            base
        } else {
            format!("{base} ({})", suite.join(", "))
        }
    };
    let rien_a_importer = move || {
        apercu.with(|a| {
            a.as_ref()
                .is_none_or(|a| a.nouveaux.is_empty() && a.doublons.is_empty())
        })
    };

    view! {
        <Modal titre="Importer des clients (CSV)" on_fermer=fermer>
            <div class="champ">
                <label for="import-fichier">"Fichier CSV"</label>
                <input id="import-fichier" type="file" accept=".csv,text/csv" data-autofocus on:click=move |e| {
                    // Permet de recharger le même fichier après l'avoir corrigé.
                    if let Some(i) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) { i.set_value(""); }
                } on:change=lire />
                <div class="aide">"Colonnes de l'export de Ristréo ; UTF-8 ou Windows-1252 (Excel). Rien n'est écrit avant votre confirmation."</div>
            </div>
            <p class="doux" role="status">{move || occupe.get().then_some("Analyse du fichier…")}</p>
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            {move || apercu.get().map(|a| view! {
                {a.windows_1252.then(|| view! {
                    <p class="bandeau-info" role="note">"Ce fichier n'est pas en UTF-8 : il a été lu en Windows-1252. Vérifiez les accents ci-dessous avant d'importer."</p>
                })}
                <p aria-live="polite"><strong>{format!("{} · {} · {}",
                    pluriel(a.nouveaux.len(), "nouveau client", "nouveaux clients"),
                    pluriel(a.doublons.len(), "doublon", "doublons"),
                    pluriel(a.rejets.len(), "ligne rejetée", "lignes rejetées"))}</strong></p>
                {(!a.nouveaux.is_empty()).then(|| view! {
                    <h3>"Nouveaux clients"</h3>
                    <ul class="import-liste">{a.nouveaux.iter().map(|n| view! { <li>{resume(n)}</li> }).collect_view()}</ul>
                })}
                {(!a.doublons.is_empty()).then(|| view! {
                    <h3>"Doublons"</h3>
                    <p class="doux">"Aucune fiche n'est modifiée sans votre choix ; par défaut, le doublon est ignoré."</p>
                    <div class="champ">
                        <label for="import-pour-tous">"Pour tous les doublons"</label>
                        <select id="import-pour-tous" prop:value=move || pour_tous.get()
                            on:change=move |e| {
                                let v = crate::util::valeur_evt(&e);
                                if !v.is_empty() {
                                    choix.with_untracked(|l| l.iter().for_each(|s| s.set(v.clone())));
                                }
                                pour_tous.set(v);
                            }>
                            <option value="">"Choisir pour chaque ligne"</option>
                            <option value="ignorer">"Ignorer (garder la fiche existante)"</option>
                            <option value="completer">"Compléter la fiche existante (remplit seulement les cases vides)"</option>
                            <option value="remplacer">"Remplacer par la ligne du fichier (les cases vides effacent la valeur)"</option>
                            <option value="ajouter">"Ajouter comme nouveau client"</option>
                        </select>
                    </div>
                    <ul class="import-liste">
                        {a.doublons.iter().cloned().enumerate().map(|(i, d)| {
                            let id = format!("import-doublon-{i}");
                            let sel = choix.with_untracked(|c| c.get(i).copied());
                            view! {
                                <li class="import-doublon">
                                    <div>
                                        <strong>{format!("Ligne {} · même {}", d.ligne, d.critere)}</strong><br />
                                        <span class="doux">"Existant : "</span>{resume(&d.existant)}<br />
                                        <span class="doux">"Fichier : "</span>{resume(&d.importe)}
                                    </div>
                                    {sel.map(|sel| view! {
                                        <div class="champ">
                                            <label for=id.clone()>{format!("Choix pour la ligne {}", d.ligne)}</label>
                                            <select id=id.clone() prop:value=move || sel.get()
                                                on:change=move |e| sel.set(crate::util::valeur_evt(&e))>
                                                <option value="ignorer">"Ignorer (garder la fiche existante)"</option>
                                                <option value="completer">"Compléter la fiche existante (remplit seulement les cases vides)"</option>
                                                <option value="remplacer">"Remplacer par la ligne du fichier (les cases vides effacent la valeur)"</option>
                                                <option value="ajouter">"Ajouter comme nouveau client"</option>
                                            </select>
                                        </div>
                                    })}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                })}
                {(!a.rejets.is_empty()).then(|| view! {
                    <h3>"Lignes rejetées"</h3>
                    <p class="doux">"Corrigez ces lignes dans le fichier puis réimportez-le : elles ne sont pas importées."</p>
                    <ul class="import-liste">
                        {a.rejets.iter().map(|r| view! { <li class="erreur-champ">{format!("Ligne {} : {}", r.ligne, r.message)}</li> }).collect_view()}
                    </ul>
                })}
            })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                <button class="btn principal confirmer" disabled=move || occupe.get() || rien_a_importer() on:click=importer>{libelle_import}</button>
            </div>
        </Modal>
    }
}
