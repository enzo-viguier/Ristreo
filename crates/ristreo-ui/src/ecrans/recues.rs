//! Factures reçues par la plateforme agréée : liste, détail, réponse (accepter, refuser).
//! Le fichier reçu est conservé tel quel ; il n'existe aucune suppression.

use leptos::prelude::*;
use ristreo_domaine::{CodeStatut, format::euros};
use rust_decimal::Decimal;
use uuid::Uuid;
use wasm_bindgen::JsCast;

use crate::api::appeler;
use crate::composants::{Bandeau, Modal, Squelette, TitreEcran, Vide};
use crate::ecrans::regles::{date_longue, date_regle};
use crate::etat::{Route, Section, ctx};
use crate::pa::{Frise, ResumeRecue, StatutHistorise, jour, libelle};
use crate::util::{norm, valeur_evt};

fn montant_opt(d: Option<Decimal>) -> String {
    d.map_or_else(|| "non indiqué".to_string(), euros)
}

fn texte_opt(t: Option<&str>) -> String {
    t.filter(|t| !t.is_empty())
        .map_or_else(|| "non indiqué".to_string(), str::to_string)
}

#[component]
pub fn Recues() -> impl IntoView {
    let c = ctx();
    let liste = RwSignal::new(None::<Vec<ResumeRecue>>);
    let erreur = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);
    let recherche = RwSignal::new(String::new());
    let choix = RwSignal::new(None::<Uuid>);
    Effect::new(move |_| {
        version.track();
        c.tic.track();
        leptos::task::spawn_local(async move {
            match appeler::<Vec<ResumeRecue>>("factures_recues", serde_json::json!({})).await {
                Ok(mut l) => {
                    l.sort_by(|a, b| b.recu_le.cmp(&a.recu_le));
                    let _ = liste.try_set(Some(l));
                    let _ = erreur.try_set(None);
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    });
    let actualiser = move |_| {
        leptos::task::spawn_local(async move {
            match appeler::<()>("actualiser_pa", serde_json::json!({})).await {
                Ok(()) => c.toast("Actualisation demandée à la plateforme."),
                Err(m) => c.toast(m),
            }
            crate::util::dans(2000, move || version.update(|v| *v += 1));
        });
    };
    let filtrees = move || {
        let q = norm(recherche.get().trim());
        liste
            .get()
            .unwrap_or_default()
            .into_iter()
            .filter(|r| {
                q.is_empty()
                    || r.donnees.as_ref().is_some_and(|d| {
                        norm(&d.fournisseur).contains(&q) || norm(&d.numero).contains(&q)
                    })
            })
            .collect::<Vec<_>>()
    };
    let touche_ligne = move |ev: web_sys::KeyboardEvent, id: Uuid| {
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
            "Enter" => choix.set(Some(id)),
            "ArrowDown" => voisin(true),
            "ArrowUp" => voisin(false),
            _ => {}
        }
    };
    // Memo : le détail (et ses dialogues ouverts) ne se reconstruit que si la facture change.
    let selection = Memo::new(move |_| {
        let id = choix.get()?;
        liste.with(|l| {
            l.as_ref()
                .and_then(|l| l.iter().find(|r| r.id == id).cloned())
        })
    });
    let sans_pa = move || c.pa.get().is_some_and(|p| !p.config.configuree());
    // Date de la règle `date.reception_electronique` (FACTURE §0), verbe selon le jour.
    let texte_sans_pa = move || {
        let jour = c.aujourdhui.get();
        let obligation = c
            .regles
            .with(|r| date_regle(r, "date.reception_electronique", jour))
            .map(|d| {
                let date = date_longue(d);
                if d <= jour {
                    format!("Depuis le {date}, toutes les entreprises doivent pouvoir recevoir leurs factures fournisseurs par une plateforme agréée. ")
                } else {
                    format!("À partir du {date}, toutes les entreprises devront pouvoir recevoir leurs factures fournisseurs par une plateforme agréée. ")
                }
            })
            .unwrap_or_default();
        format!(
            "{obligation}Ristréo propose pour l'instant une plateforme d'essai, qui ne transmet rien. Le raccordement à une plateforme réelle arrive dans une prochaine version."
        )
    };
    view! {
        <TitreEcran titre="Factures reçues">
            <button class="btn" on:click=actualiser>"Actualiser"</button>
        </TitreEcran>
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        {move || match liste.get() {
            None if erreur.get().is_none() => view! { <Squelette /> }.into_any(),
            None => ().into_any(),
            Some(l) if l.is_empty() && sans_pa() => view! {
                <Vide texte=texte_sans_pa()
                    action="Voir les plateformes"
                    sur_action=Callback::new(move |()| c.aller(Route::Parametres(Section::Plateforme))) />
            }.into_any(),
            Some(l) if l.is_empty() => view! {
                <Vide texte="Aucune facture reçue. Les factures de vos fournisseurs arrivent ici par la plateforme agréée." />
            }.into_any(),
            Some(_) => view! {
                <div class="outils">
                    <input type="search" data-recherche aria-label="Rechercher un fournisseur ou un numéro"
                        placeholder="Fournisseur ou numéro (/)" prop:value=move || recherche.get()
                        on:input=move |ev| recherche.set(valeur_evt(&ev)) />
                </div>
                <div class="deux-col recues">
                    <table class="liste">
                        <caption class="sr-only">"Factures reçues"</caption>
                        <thead><tr>
                            <th scope="col">"Fournisseur"</th><th scope="col">"N°"</th><th scope="col">"Date"</th>
                            <th scope="col" class="num">"Total TTC"</th><th scope="col">"Réponse"</th>
                        </tr></thead>
                        <tbody>
                            {move || {
                                let l = filtrees();
                                if l.is_empty() {
                                    return view! { <tr><td colspan="5" class="doux">"Aucune facture ne correspond."</td></tr> }.into_any();
                                }
                                l.into_iter().map(|r| {
                                    let id = r.id;
                                    let reponse = match r.dernier_statut {
                                        Some(code) => libelle(c, code, None),
                                        None => "À traiter".to_string(),
                                    };
                                    let (fournisseur, numero, date, total) = match &r.donnees {
                                        Some(d) => (
                                            d.fournisseur.clone(),
                                            d.numero.clone(),
                                            d.date.as_deref().map_or_else(|| "—".to_string(), jour),
                                            d.total_ttc.map_or_else(|| "—".to_string(), euros),
                                        ),
                                        None => ("Données illisibles".to_string(), r.nom_fichier.clone(), "—".to_string(), "—".to_string()),
                                    };
                                    view! {
                                        <tr tabindex="0" aria-current=move || (choix.get() == Some(id)).then_some("true")
                                            class:selection=move || choix.get() == Some(id)
                                            on:click=move |_| choix.set(Some(id))
                                            on:keydown=move |ev| touche_ligne(ev, id)>
                                            <td>{fournisseur}</td><td>{numero}</td><td>{date}</td>
                                            <td class="num">{total}</td><td>{reponse}</td>
                                        </tr>
                                    }
                                }).collect_view().into_any()
                            }}
                        </tbody>
                    </table>
                    <div>
                        {move || {
                            match selection.get() {
                                Some(r) => view! { <DetailRecue r version /> }.into_any(),
                                None => view! { <p class="doux">"Choisissez une facture pour la consulter (Entrée sur une ligne)."</p> }.into_any(),
                            }
                        }}
                    </div>
                </div>
            }.into_any(),
        }}
    }
}

#[component]
fn DetailRecue(r: ResumeRecue, version: RwSignal<u64>) -> impl IntoView {
    let c = ctx();
    let id = r.id;
    let histo = RwSignal::new(None::<Vec<StatutHistorise>>);
    let erreur_h = RwSignal::new(None::<String>);
    let rev = RwSignal::new(0u64);
    Effect::new(move |_| {
        rev.track();
        leptos::task::spawn_local(async move {
            match appeler::<Vec<StatutHistorise>>("historique_recue", serde_json::json!({"id": id}))
                .await
            {
                Ok(h) => {
                    let _ = histo.try_set(Some(h));
                    let _ = erreur_h.try_set(None);
                }
                Err(m) => {
                    let _ = erreur_h.try_set(Some(m));
                }
            }
        });
    });
    let accepter = RwSignal::new(false);
    let refuser = RwSignal::new(false);
    let motif = RwSignal::new(String::new());
    let occupe = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    let a_repondre = r.dernier_statut.is_none();
    let fournisseur = r
        .donnees
        .as_ref()
        .map_or_else(|| "ce fournisseur".to_string(), |d| d.fournisseur.clone());
    let numero = r
        .donnees
        .as_ref()
        .map_or_else(|| r.nom_fichier.clone(), |d| d.numero.clone());
    let ouvrir = move || {
        leptos::task::spawn_local(async move {
            if let Err(m) =
                appeler::<()>("ouvrir_facture_recue", serde_json::json!({"id": id})).await
            {
                c.toast(m);
            }
        });
    };
    let repondre = move |code: CodeStatut, m: Option<String>| {
        occupe.set(true);
        erreur.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<()>(
                "repondre_facture_recue",
                serde_json::json!({"id": id, "reponse": code, "motif": m}),
            )
            .await
            {
                Ok(()) => {
                    let _ = accepter.try_set(false);
                    let _ = refuser.try_set(false);
                    c.toast("Réponse enregistrée");
                    version.update(|v| *v += 1);
                    c.actualiser();
                    let _ = rev.try_update(|n| *n += 1);
                }
                Err(e) => {
                    let _ = erreur.try_set(Some(e));
                }
            }
            let _ = occupe.try_set(false);
        });
    };
    // Alt+O, Alt+A, Alt+R : pas de lettre seule, pas de Ctrl+R (recharge la WebView).
    crate::util::ecouter_fenetre(leptos::ev::keydown, move |ev| {
        if !ev.alt_key()
            || ev.ctrl_key()
            || ev.meta_key()
            || crate::util::document_html()
                .is_some_and(|d| d.query_selector(".voile").ok().flatten().is_some())
        {
            return;
        }
        match ev.code().as_str() {
            "KeyO" => {
                ev.prevent_default();
                ouvrir();
            }
            "KeyA" if a_repondre => {
                ev.prevent_default();
                accepter.set(true);
            }
            "KeyR" if a_repondre => {
                ev.prevent_default();
                refuser.set(true);
            }
            _ => {}
        }
    });
    let titre = r.donnees.as_ref().map_or_else(
        || r.nom_fichier.clone(),
        |d| format!("{} · {}", d.fournisseur, d.numero),
    );
    let donnees = r.donnees.clone();
    let f2 = fournisseur.clone();
    let n2 = numero.clone();
    view! {
        <section class="fiche" aria-labelledby="recue-titre">
            <h2 id="recue-titre">{titre}</h2>
            <p class="doux">{format!("Reçue le {} · conservée sans modification", jour(&r.recu_le))}</p>
            {match donnees {
                Some(d) => view! {
                    <dl class="dl-grille">
                        <dt>"Fournisseur"</dt><dd>{d.fournisseur.clone()}</dd>
                        <dt>"SIREN"</dt><dd>{texte_opt(d.fournisseur_siren.as_deref())}</dd>
                        <dt>"N° de TVA"</dt><dd>{texte_opt(d.fournisseur_tva.as_deref())}</dd>
                        <dt>"N°"</dt><dd>{texte_opt(Some(&d.numero))}</dd>
                        <dt>"Date"</dt><dd>{d.date.as_deref().map_or_else(|| "non indiqué".to_string(), jour)}</dd>
                        <dt>"Échéance"</dt><dd>{d.echeance.as_deref().map_or_else(|| "non indiqué".to_string(), jour)}</dd>
                        <dt>"Total HT"</dt><dd>{montant_opt(d.total_ht)}</dd>
                        <dt>"TVA"</dt><dd>{montant_opt(d.total_tva)}</dd>
                        <dt>"Total TTC"</dt><dd>{montant_opt(d.total_ttc)}</dd>
                    </dl>
                }.into_any(),
                None => view! {
                    <p class="bandeau-info" role="note">"Ristréo n'a pas pu lire les données de ce fichier. Il est conservé tel que reçu : ouvrez-le pour le consulter."</p>
                }.into_any(),
            }}
            <h3>"Historique"</h3>
            {move || match (histo.get(), erreur_h.get()) {
                (_, Some(m)) => view! {
                    <div class="bandeau-erreur" role="alert"><span>{m}</span>
                        <button class="btn" on:click=move |_| rev.update(|n| *n += 1)>"Réessayer"</button></div>
                }.into_any(),
                (None, None) => view! { <Squelette /> }.into_any(),
                (Some(h), None) if h.is_empty() => view! { <p class="doux">"Aucune réponse pour le moment."</p> }.into_any(),
                (Some(h), None) => view! { <Frise statuts=h /> }.into_any(),
            }}
            <div class="dialogue-actions gauche">
                <button class="btn" aria-describedby="recue-ouvrir-aide" aria-keyshortcuts="Alt+O" on:click=move |_| ouvrir()>
                    "Ouvrir le fichier "<kbd>"Alt+O"</kbd>
                </button>
                {a_repondre.then(|| view! {
                    <button class="btn principal" aria-keyshortcuts="Alt+A" on:click=move |_| accepter.set(true)>"Accepter "<kbd>"Alt+A"</kbd></button>
                    <button class="btn" aria-keyshortcuts="Alt+R" on:click=move |_| refuser.set(true)>"Refuser… "<kbd>"Alt+R"</kbd></button>
                })}
            </div>
            <p id="recue-ouvrir-aide" class="aide">"S'ouvre dans la visionneuse de votre ordinateur."</p>
            {(!a_repondre).then(|| view! {
                <p role="status">
                    {move || {
                        let rep = histo.get().and_then(|h| h.into_iter().rfind(|s| s.sens == "emis"));
                        match (r.dernier_statut, rep) {
                            (Some(code), Some(s)) => format!("Votre réponse : {} le {}", libelle(c, code, None), jour(s.horodatage_pa.as_deref().unwrap_or(&s.recu_le))),
                            (Some(code), None) => format!("Votre réponse : {}", libelle(c, code, None)),
                            _ => String::new(),
                        }
                    }}
                </p>
            })}
        </section>
        {move || accepter.get().then(|| {
            let (f, n) = (f2.clone(), n2.clone());
            view! {
                <Modal titre="Accepter la facture ?" alerte=true on_fermer=Callback::new(move |()| accepter.set(false))>
                    <p>{format!("Accepter la facture {n} de {f} ? Votre réponse est transmise au fournisseur et ne pourra plus être changée.")}</p>
                    {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
                    <div class="dialogue-actions">
                        <button class="btn" on:click=move |_| accepter.set(false)>"Annuler"</button>
                        <button class="btn principal confirmer" disabled=move || occupe.get()
                            on:click=move |_| repondre(CodeStatut::Acceptee, None)>"Accepter"</button>
                    </div>
                </Modal>
            }
        })}
        {move || refuser.get().then(|| view! {
            <Modal titre="Refuser la facture" alerte=true on_fermer=Callback::new(move |()| refuser.set(false))>
                <p>"Votre réponse est transmise au fournisseur avec ce motif et ne pourra plus être changée."</p>
                <div class="champ">
                    <label for="refus-motif">"Motif du refus"<span class="requis" aria-hidden="true">" *"</span></label>
                    <textarea id="refus-motif" rows="4" data-autofocus aria-required="true" aria-describedby="refus-aide"
                        prop:value=move || motif.get() on:input=move |e| motif.set(valeur_evt(&e))
                        on:keydown=move |e: web_sys::KeyboardEvent| {
                            if crate::util::mod_actif(&e) && e.key() == "Enter" {
                                e.prevent_default();
                                if !motif.get_untracked().trim().is_empty() && !occupe.get_untracked() {
                                    repondre(CodeStatut::Refusee, Some(motif.get_untracked().trim().to_string()));
                                }
                            }
                        }></textarea>
                    <div id="refus-aide" class="aide">
                        {move || if motif.get().trim().is_empty() { "Indiquez le motif du refus pour pouvoir refuser." } else { "Ctrl+Entrée pour refuser." }}
                    </div>
                </div>
                {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
                <div class="dialogue-actions">
                    <button class="btn" on:click=move |_| refuser.set(false)>"Annuler"</button>
                    <button class="btn danger confirmer" aria-describedby="refus-aide"
                        disabled=move || occupe.get() || motif.get().trim().is_empty()
                        on:click=move |_| repondre(CodeStatut::Refusee, Some(motif.get_untracked().trim().to_string()))>"Refuser"</button>
                </div>
            </Modal>
        })}
    }
}
