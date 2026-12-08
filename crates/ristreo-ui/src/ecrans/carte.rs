//! La Carte : articles et prestations habituels, tableau éditable au clavier.

use leptos::prelude::*;
use ristreo_domaine::{Article, CategorieTravaux, Nature, Unite};
use wasm_bindgen::JsCast;

use crate::api::appeler;
use crate::composants::{Bandeau, Modal, Squelette, TitreEcran};
use crate::etat::{Indicateur, ctx};
use crate::util::{anti_rebond, decimal, focus_id, saisie, valeur_evt, vide_en_none};

const AJOUTER_UNITE: &str = "__ajouter_unite__";

#[derive(Clone, Copy)]
struct Rangee {
    cle: u64,
    article: RwSignal<Article>,
    prix: RwSignal<String>,
}

fn nouvelle_rangee(cle: u64, a: Article) -> Rangee {
    let prix = if a.id.is_nil() && a.prix_unitaire_ht.is_zero() {
        String::new()
    } else {
        saisie(a.prix_unitaire_ht)
    };
    Rangee {
        cle,
        article: RwSignal::new(a),
        prix: RwSignal::new(prix),
    }
}

fn cell(cle: u64, col: &str) -> String {
    format!("carte-{cle}-{col}")
}

#[component]
pub fn Carte() -> impl IntoView {
    let c = ctx();
    let rangees = RwSignal::new(Vec::<Rangee>::new());
    let unites = RwSignal::new(Vec::<Unite>::new());
    let charge = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);
    let recherche = RwSignal::new(String::new());
    let prochain = RwSignal::new(1u64);
    let a_supprimer = RwSignal::new(None::<Rangee>);
    let details = RwSignal::new(None::<Rangee>);
    let dialogue_unite = RwSignal::new(None::<Rangee>);
    let franchise = Memo::new(move |_| c.en_franchise());
    let taux = Memo::new(move |_| c.taux_tva());

    let article_vide = move || Article {
        taux_tva: if c.en_franchise() {
            None
        } else {
            c.taux_tva()
                .iter()
                .find(|t| *t == "20")
                .and_then(|t| decimal(t))
        },
        unite: unites
            .get_untracked()
            .first()
            .map(|u| u.libelle.clone())
            .unwrap_or_default(),
        code_unite: unites
            .get_untracked()
            .first()
            .map(|u| u.code_un.clone())
            .unwrap_or_default(),
        ..Article::default()
    };

    let charger = move || {
        let q = recherche.get_untracked();
        leptos::task::spawn_local(async move {
            let u = appeler::<Vec<Unite>>("unites", serde_json::json!({})).await;
            let a =
                appeler::<Vec<Article>>("chercher_articles", serde_json::json!({"recherche": q}))
                    .await;
            match (u, a) {
                (Ok(u), Ok(a)) => {
                    let _ = unites.try_set(u);
                    let mut v: Vec<Rangee> = a
                        .into_iter()
                        .map(|x| {
                            let k = prochain.get_untracked();
                            prochain.set(k + 1);
                            nouvelle_rangee(k, x)
                        })
                        .collect();
                    let k = prochain.get_untracked();
                    prochain.set(k + 1);
                    v.push(nouvelle_rangee(k, article_vide()));
                    let vide = v.len() == 1 && q.trim().is_empty();
                    let derniere = v.last().map(|r| r.cle);
                    let _ = rangees.try_set(v);
                    let _ = erreur.try_set(None);
                    let _ = charge.try_set(true);
                    if vide && let Some(k) = derniere {
                        focus_id(cell(k, "des"));
                    }
                }
                (Err(m), _) | (_, Err(m)) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    Effect::new(move |_| {
        version.track();
        charger();
    });
    let differe = anti_rebond(150, move || version.update(|v| *v += 1));

    // Enregistre une ligne (désignation non vide) ; la dernière ligne vide est recréée si besoin.
    let sauver = Callback::new(move |r: Rangee| {
        let mut a = r.article.get_untracked();
        if a.designation.trim().is_empty() {
            return;
        }
        a.prix_unitaire_ht = decimal(&r.prix.get_untracked()).unwrap_or_default();
        c.indicateur.set(Indicateur::EnCours);
        leptos::task::spawn_local(async move {
            match appeler::<Article>("enregistrer_article", serde_json::json!({"article": a})).await
            {
                Ok(s) => {
                    let _ = r.article.try_update(|x| x.id = s.id);
                    let _ = c.indicateur.try_set(Indicateur::Ok);
                    let derniere_pleine = rangees
                        .try_with_untracked(|v| v.last().is_some_and(|l| l.cle == r.cle))
                        .unwrap_or(false);
                    if derniere_pleine {
                        let k = prochain.get_untracked();
                        prochain.set(k + 1);
                        let _ = rangees.try_update(|v| v.push(nouvelle_rangee(k, article_vide())));
                    }
                }
                Err(m) => {
                    let _ = c.indicateur.try_set(Indicateur::Echec(m));
                }
            }
        });
    });
    let reessayer = Callback::new(move |()| {
        for r in rangees.get_untracked() {
            sauver.run(r);
        }
    });
    Effect::new(move |p: Option<()>| {
        c.reessai.track();
        if p.is_some() {
            reessayer.run(());
        }
    });
    Effect::new(move |p: Option<()>| {
        c.flush.track();
        if p.is_some() {
            for r in rangees.get_untracked() {
                sauver.run(r);
            }
        }
    });

    let supprimer = move || {
        if let Some(r) = a_supprimer.get_untracked() {
            let id = r.article.get_untracked().id;
            a_supprimer.set(None);
            leptos::task::spawn_local(async move {
                if !id.is_nil()
                    && let Err(m) =
                        appeler::<()>("supprimer_article", serde_json::json!({"id": id})).await
                {
                    erreur.set(Some(m));
                    return;
                }
                let _ = rangees.try_update(|v| v.retain(|x| x.cle != r.cle));
            });
        }
    };

    view! {
        <TitreEcran titre="La Carte" />
        <p class="doux">"La Carte : vos articles et prestations habituels. Ils se complètent tout seuls dans vos devis et factures."</p>
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        <div class="outils">
            <input type="search" data-recherche aria-label="Rechercher dans la Carte" placeholder="Rechercher (/)"
                prop:value=move || recherche.get() on:input=move |ev| { recherche.set(valeur_evt(&ev)); differe(); } />
        </div>
        {move || if !charge.get() {
            erreur.get().is_none().then(|| view! { <Squelette /> }).into_any()
        } else {
            view! {
                {move || (rangees.with(|v| v.len() == 1) && recherche.get().trim().is_empty()).then(|| view! {
                    <p class="doux">"Votre Carte est vide. Tapez la désignation de votre première prestation."</p>
                })}
                <div class="defile">
                <table class="liste grille-carte" role="grid" aria-label="Articles de la Carte">
                    <thead><tr>
                        <th scope="col">"Désignation *"</th><th scope="col">"Unité"</th><th scope="col" class="num">"Prix HT"</th>
                        {move || (!franchise.get()).then(|| view! { <th scope="col">"TVA"</th> })}
                        <th scope="col">"Type"</th><th scope="col">"Catégorie"</th><th scope="col">"Garantie légale"</th><th scope="col"><span class="sr-only">"Actions"</span></th>
                    </tr></thead>
                    <tbody>
                        <For each=move || rangees.get() key=|r| r.cle let:r>
                            <LigneCarte r rangees unites taux franchise sauver
                                demander_suppression=Callback::new(move |r| a_supprimer.set(Some(r)))
                                details=Callback::new(move |r| details.set(Some(r)))
                                unite_dialogue=Callback::new(move |r| dialogue_unite.set(Some(r))) />
                        </For>
                    </tbody>
                </table>
                </div>
            }.into_any()
        }}
        {move || a_supprimer.get().map(|_| view! {
            <Modal titre="Retirer de la Carte ?" alerte=true on_fermer=Callback::new(move |()| a_supprimer.set(None))>
                <p>"Les documents déjà faits ne changent pas."</p>
                <div class="dialogue-actions">
                    <button class="btn" data-autofocus on:click=move |_| a_supprimer.set(None)>"Annuler"</button>
                    <button class="btn principal confirmer" on:click=move |_| supprimer()>"Retirer"</button>
                </div>
            </Modal>
        })}
        {move || details.get().map(|r| view! {
            <Modal titre="Détails de l'article" on_fermer=Callback::new(move |()| { sauver.run(r); details.set(None) })>
                <div class="champ">
                    <label for="carte-description">"Description"</label>
                    <textarea id="carte-description" rows="4" data-autofocus
                        prop:value=move || r.article.with(|a| a.description.clone().unwrap_or_default())
                        on:input=move |ev| { let v = valeur_evt(&ev); r.article.update(|a| a.description = vide_en_none(v)); }></textarea>
                </div>
                <div class="dialogue-actions">
                    <button class="btn danger" on:click=move |_| { details.set(None); a_supprimer.set(Some(r)); }>"Retirer de la Carte"</button>
                    <button class="btn principal confirmer" on:click=move |_| { sauver.run(r); details.set(None) }>"Terminer"</button>
                </div>
            </Modal>
        })}
        {move || dialogue_unite.get().map(|r| view! { <DialogueUnite r unites fermer=Callback::new(move |()| dialogue_unite.set(None)) sauver /> })}
    }
}

#[component]
fn DialogueUnite(
    r: Rangee,
    unites: RwSignal<Vec<Unite>>,
    fermer: Callback<()>,
    sauver: Callback<Rangee>,
) -> impl IntoView {
    let libelle = RwSignal::new(String::new());
    let code = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let valider = move |_| {
        let u = Unite {
            libelle: libelle.get_untracked().trim().to_string(),
            code_un: code.get_untracked().trim().to_uppercase(),
        };
        leptos::task::spawn_local(async move {
            match appeler::<()>("ajouter_unite", serde_json::json!({"unite": u})).await {
                Ok(()) => {
                    let _ = unites.try_update(|l| l.push(u.clone()));
                    let _ = r.article.try_update(|a| {
                        a.unite = u.libelle.clone();
                        a.code_unite = u.code_un.clone();
                    });
                    sauver.run(r);
                    fermer.run(());
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    view! {
        <Modal titre="Ajouter une unité" on_fermer=fermer>
            <div class="champ">
                <label for="unite-libelle">"Libellé"</label>
                <input id="unite-libelle" data-autofocus prop:value=move || libelle.get() on:input=move |ev| libelle.set(valeur_evt(&ev)) />
            </div>
            <div class="champ">
                <label for="unite-code">"Code UN/ECE"</label>
                <input id="unite-code" aria-describedby="unite-aide" prop:value=move || code.get() on:input=move |ev| code.set(valeur_evt(&ev)) />
                <div id="unite-aide" class="aide">"Exemples : H87 pièce, HUR heure, DAY jour, MTK m², LTR litre, C62 unité."</div>
            </div>
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                <button class="btn principal confirmer" on:click=valider>"Ajouter"</button>
            </div>
        </Modal>
    }
}

#[component]
fn LigneCarte(
    r: Rangee,
    rangees: RwSignal<Vec<Rangee>>,
    unites: RwSignal<Vec<Unite>>,
    taux: Memo<Vec<String>>,
    franchise: Memo<bool>,
    sauver: Callback<Rangee>,
    demander_suppression: Callback<Rangee>,
    details: Callback<Rangee>,
    unite_dialogue: Callback<Rangee>,
) -> impl IntoView {
    let differe = anti_rebond(600, move || sauver.run(r));
    let a = r.article;
    let touche = move |ev: web_sys::KeyboardEvent, col: &'static str| {
        let cles: Vec<u64> = rangees.get_untracked().iter().map(|x| x.cle).collect();
        let pos = cles.iter().position(|k| *k == r.cle).unwrap_or(0);
        match ev.key().as_str() {
            "Enter" => {
                ev.prevent_default();
                sauver.run(r);
                if let Some(k) = cles.get(pos + 1) {
                    focus_id(cell(*k, "des"));
                }
            }
            "ArrowDown" if col != "uni" && col != "tva" && col != "nat" && col != "cat" => {
                ev.prevent_default();
                if let Some(k) = cles.get(pos + 1) {
                    focus_id(cell(*k, col));
                }
            }
            "ArrowUp" if col != "uni" && col != "tva" && col != "nat" && col != "cat" => {
                ev.prevent_default();
                if pos > 0 {
                    focus_id(cell(cles[pos - 1], col));
                }
            }
            "Delete" if ev.ctrl_key() || ev.meta_key() => {
                ev.prevent_default();
                demander_suppression.run(r);
            }
            _ => {}
        }
    };
    let sortie = move |ev: web_sys::FocusEvent| {
        let reste_dedans = ev
            .related_target()
            .and_then(|t| t.dyn_into::<web_sys::Node>().ok())
            .zip(
                ev.current_target()
                    .and_then(|t| t.dyn_into::<web_sys::Node>().ok()),
            )
            .is_some_and(|(cible, ligne)| ligne.contains(Some(&cible)));
        if !reste_dedans {
            sauver.run(r);
        }
    };
    let libelle_ligne = move || {
        let n = rangees.with(|v| v.iter().position(|x| x.cle == r.cle).unwrap_or(0)) + 1;
        format!("Article {n}")
    };
    let modifie = Callback::new(move |()| differe());
    view! {
        <tr on:focusout=sortie>
            <td><input id=cell(r.cle, "des") aria-label=move || format!("{}, désignation", libelle_ligne())
                prop:value=move || a.with(|x| x.designation.clone())
                on:input=move |ev| { let v = valeur_evt(&ev); a.update(|x| x.designation = v); modifie.run(()); }
                on:keydown=move |ev| touche(ev, "des") /></td>
            <td><select id=cell(r.cle, "uni") aria-label=move || format!("{}, unité", libelle_ligne())
                on:keydown=move |ev| touche(ev, "uni")
                on:change=move |ev| {
                    let v = valeur_evt(&ev);
                    if v == AJOUTER_UNITE {
                        unite_dialogue.run(r);
                        return;
                    }
                    let code = unites.with_untracked(|l| l.iter().find(|u| u.libelle == v).map(|u| u.code_un.clone()).unwrap_or_default());
                    a.update(|x| { x.unite = v; x.code_unite = code; });
                    modifie.run(());
                }>
                {move || {
                    let courante = a.with(|x| x.unite.clone());
                    let mut l = unites.get();
                    if !courante.is_empty() && !l.iter().any(|u| u.libelle == courante) {
                        l.push(Unite { libelle: courante.clone(), code_un: String::new() });
                    }
                    l.into_iter().map(|u| {
                        let sel = u.libelle == courante;
                        view! { <option value=u.libelle.clone() selected=sel>{u.libelle.clone()}</option> }
                    }).collect_view()
                }}
                <option value=AJOUTER_UNITE>"Ajouter une unité…"</option>
            </select></td>
            <td><input class="num" inputmode="decimal" id=cell(r.cle, "prix") aria-label=move || format!("{}, prix HT", libelle_ligne())
                prop:value=move || r.prix.get()
                on:input=move |ev| { r.prix.set(valeur_evt(&ev)); modifie.run(()); }
                on:keydown=move |ev| touche(ev, "prix") /></td>
            {move || (!franchise.get()).then(|| view! {
                <td><select id=cell(r.cle, "tva") aria-label=move || format!("{}, TVA", libelle_ligne())
                    on:keydown=move |ev| touche(ev, "tva")
                    on:change=move |ev| { let v = valeur_evt(&ev); a.update(|x| x.taux_tva = decimal(&v)); modifie.run(()); }>
                    <option value="" selected=move || a.with(|x| x.taux_tva.is_none())>"Aucune"</option>
                    {move || taux.get().into_iter().map(|t| {
                        let t2 = t.clone();
                        view! { <option value=t.clone() selected=move || a.with(|x| x.taux_tva == decimal(&t2))>{format!("{} %", t.replace('.', ","))}</option> }
                    }).collect_view()}
                </select></td>
            })}
            <td><select id=cell(r.cle, "nat") aria-label=move || format!("{}, type", libelle_ligne())
                on:keydown=move |ev| touche(ev, "nat")
                on:change=move |ev| { let b = valeur_evt(&ev) == "bien"; a.update(|x| x.nature = if b { Nature::Bien } else { Nature::Service }); modifie.run(()); }>
                <option value="service" selected=move || a.with(|x| x.nature == Nature::Service)>"Service"</option>
                <option value="bien" selected=move || a.with(|x| x.nature == Nature::Bien)>"Bien"</option>
            </select></td>
            <td><select id=cell(r.cle, "cat") aria-label=move || format!("{}, catégorie", libelle_ligne())
                on:keydown=move |ev| touche(ev, "cat")
                on:change=move |ev| {
                    let v = valeur_evt(&ev);
                    a.update(|x| x.categorie_travaux = match v.as_str() {
                        "mo" => Some(CategorieTravaux::MainOeuvre),
                        "fo" => Some(CategorieTravaux::Fournitures),
                        _ => None,
                    });
                    modifie.run(());
                }>
                <option value="" selected=move || a.with(|x| x.categorie_travaux.is_none())>"—"</option>
                <option value="mo" selected=move || a.with(|x| x.categorie_travaux == Some(CategorieTravaux::MainOeuvre))>"Main-d'œuvre"</option>
                <option value="fo" selected=move || a.with(|x| x.categorie_travaux == Some(CategorieTravaux::Fournitures))>"Fournitures"</option>
            </select></td>
            <td><input type="checkbox" id=cell(r.cle, "gar") aria-label=move || format!("{}, garantie légale", libelle_ligne())
                prop:checked=move || a.with(|x| x.garantie_conformite)
                on:keydown=move |ev| touche(ev, "gar")
                on:change=move |ev| {
                    let v = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()).is_some_and(|i| i.checked());
                    a.update(|x| x.garantie_conformite = v);
                    modifie.run(());
                } /></td>
            <td><button class="btn petit" aria-label=move || format!("{}, détails et suppression", libelle_ligne())
                on:click=move |_| details.run(r)>"⋯"</button></td>
        </tr>
    }
}
