//! Règles datées, séries de numérotation, intégrité du journal.

use chrono::NaiveDate;
use leptos::prelude::*;
use ristreo_domaine::{Regle, Serie, Source};

use crate::api::appeler;
use crate::composants::{Bandeau, Modal, Squelette, TitreEcran};
use crate::etat::{Route, ctx};
use crate::util::{date_fr, libelle_cle, norm, valeur_evt};

const AIDE_C: &str =
    "Valeur non vérifiée : à confirmer avec un professionnel ou la source officielle";

fn en_vigueur(r: &Regle, jour: NaiveDate) -> bool {
    r.valide_du <= jour && r.valide_au.is_none_or(|f| f >= jour)
}

fn nom_serie(code: &str) -> String {
    match code {
        "F" => "Factures (F)".into(),
        "A" => "Avoirs (A) — utilisée à partir du J2".into(),
        "D" => "Devis (D)".into(),
        autre => format!("Série {autre}"),
    }
}

/// Conséquence d'une règle sans valeur (texte d'interface : ce que l'outil bloque).
fn consequence(cle: &str) -> &'static str {
    if cle.starts_with("taux.penalites_") {
        "vos factures à des professionnels ne pourront plus être validées"
    } else {
        "les documents qui l'utilisent ne pourront plus être validés"
    }
}

/// Bandeau « règles à renouveler » : non masquable, une ligne par règle. Après la fin de validité,
/// la facturation est bloquée (`role="alert"`) ; avant, simple avertissement sans rôle vivant.
#[component]
pub fn BandeauRegles() -> impl IntoView {
    let c = ctx();
    move || {
        let liste = c.renouveler.get();
        if liste.is_empty() {
            return ().into_any();
        }
        let jour = c.aujourdhui.get();
        let lendemain = |fin: NaiveDate| fin.succ_opt().unwrap_or(fin);
        let bloque = liste.iter().any(|(_, fin)| *fin < jour);
        let echeance = liste
            .iter()
            .map(|(_, f)| lendemain(*f))
            .min()
            .unwrap_or(jour);
        let titre = if bloque {
            "Facturation bloquée".to_string()
        } else {
            format!("À mettre à jour avant le {}", date_fr(echeance))
        };
        view! {
            <section class="bandeau-regles" class:bloque=bloque role=bloque.then_some("alert") aria-label="Règles à renouveler">
                <h2>{titre}</h2>
                <ul>
                    {liste.into_iter().map(|(cle, fin)| {
                        let l = lendemain(fin);
                        let nom = libelle_cle(&cle);
                        let corps = if fin < jour {
                            format!("{nom} n'a plus de valeur depuis le {} : {}.", date_fr(l), consequence(&cle))
                        } else {
                            format!(
                                "{nom} n'a pas de valeur après le {}. Sans nouvelle valeur, {} à partir du {}.",
                                date_fr(fin), consequence(&cle), date_fr(l)
                            )
                        };
                        view! {
                            <li>
                                <span>{corps}</span>
                                <button class="btn petit" on:click=move |_| c.aller(Route::Regles(Some((cle.clone(), l))))>
                                    "Saisir la nouvelle valeur"
                                </button>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            </section>
        }.into_any()
    }
}

#[component]
pub fn Regles(ouvrir: Option<(String, NaiveDate)>) -> impl IntoView {
    let c = ctx();
    let regles = RwSignal::new(None::<Vec<Regle>>);
    let series = RwSignal::new(Vec::<Serie>::new());
    let erreur = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);
    let recherche = RwSignal::new(String::new());
    let seulement_c = RwSignal::new(false);
    let ajout = RwSignal::new(ouvrir);
    let reprise = RwSignal::new(None::<String>);
    let integrite = RwSignal::new(None::<Result<usize, String>>);

    Effect::new(move |_| {
        version.track();
        leptos::task::spawn_local(async move {
            match appeler::<Vec<Regle>>("regles", serde_json::json!({})).await {
                Ok(l) => {
                    c.regles.set(l.clone());
                    let _ = regles.try_set(Some(l));
                    let _ = erreur.try_set(None);
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
            if let Ok(s) = appeler::<Vec<Serie>>("series", serde_json::json!({})).await {
                let _ = series.try_set(s);
            }
        });
    });

    let lignes = move || {
        let q = norm(recherche.get().trim());
        let mut l: Vec<Regle> = regles
            .get()
            .unwrap_or_default()
            .into_iter()
            .filter(|r| !seulement_c.get() || r.source == Source::C)
            .filter(|r| {
                q.is_empty()
                    || norm(&r.cle).contains(&q)
                    || norm(&libelle_cle(&r.cle)).contains(&q)
                    || norm(&r.valeur).contains(&q)
            })
            .collect();
        l.sort_by(|a, b| a.cle.cmp(&b.cle).then(a.valide_du.cmp(&b.valide_du)));
        l
    };

    view! {
        <TitreEcran titre="Règles" />
        <BandeauRegles />
        <p class="doux">"Les valeurs légales utilisées par Ristréo, avec leur période de validité. Une valeur n'est jamais modifiée : on en ajoute une nouvelle, datée."</p>
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        <div class="outils">
            <input type="search" data-recherche aria-label="Rechercher une règle" placeholder="Rechercher (/)"
                prop:value=move || recherche.get() on:input=move |ev| recherche.set(valeur_evt(&ev)) />
            <label class="inline"><input type="checkbox" prop:checked=move || seulement_c.get()
                on:change=move |ev| seulement_c.set(ev_coche(&ev)) />" Seulement à confirmer"</label>
        </div>
        <p class="aide"><span class="badge-c" title=AIDE_C>"[C] À confirmer"</span>" "{AIDE_C}"."</p>
        {move || if regles.get().is_none() {
            erreur.get().is_none().then(|| view! { <Squelette /> }).into_any()
        } else {
            let jour = c.aujourdhui.get();
            let mut dernier = String::new();
            let mut blocs = vec![];
            for r in lignes() {
                let groupe = r.cle.split('.').next().unwrap_or("").to_string();
                if groupe != dernier {
                    blocs.push(view! { <tr class="groupe"><th scope="rowgroup" colspan="6" class="regles-groupe">{format!("{groupe}.")}</th></tr> }.into_any());
                    dernier = groupe;
                }
                let classe = if en_vigueur(&r, jour) { "en-vigueur" } else if r.valide_du > jour { "future" } else { "passee" };
                let cle = r.cle.clone();
                let cle2 = r.cle.clone();
                let source = match r.source {
                    Source::V => view! { <span>"Vérifiée"</span> }.into_any(),
                    Source::Utilisateur => view! { <span>"Ajoutée par vous"</span> }.into_any(),
                    Source::C => view! { <span class="badge-c" title=AIDE_C>"[C] À confirmer"</span> }.into_any(),
                };
                blocs.push(view! {
                    <tr class=classe tabindex="0"
                        on:keydown=move |ev| if ev.key() == "Enter" { ajout.set(Some((cle.clone(), jour))) }>
                        <td><div>{libelle_cle(&r.cle)}</div><div class="cle">{r.cle.clone()}</div></td>
                        <td class="valeur">{r.valeur.clone()}</td>
                        <td>{date_fr(r.valide_du)}</td>
                        <td>{r.valide_au.map(date_fr).unwrap_or_else(|| "—".into())}</td>
                        <td>{source}</td>
                        <td><button class="btn petit" on:click=move |_| ajout.set(Some((cle2.clone(), jour)))>"Ajouter une valeur"</button></td>
                    </tr>
                }.into_any());
            }
            if blocs.is_empty() {
                view! { <p class="doux">"Aucune règle ne correspond."</p> }.into_any()
            } else {
                view! {
                    <table class="liste regles">
                        <caption class="sr-only">"Règles en vigueur et valeurs datées"</caption>
                        <thead><tr><th scope="col">"Règle"</th><th scope="col">"Valeur"</th><th scope="col">"Valable du"</th>
                            <th scope="col">"Valable au"</th><th scope="col">"Source"</th><th scope="col"><span class="sr-only">"Action"</span></th></tr></thead>
                        <tbody>{blocs}</tbody>
                    </table>
                }.into_any()
            }
        }}
        <section>
            <h2 class="regles-groupe">"Numérotation"</h2>
            <table class="liste">
                <thead><tr><th scope="col">"Série"</th><th scope="col" class="num">"Prochain numéro"</th><th scope="col">"Dernier document"</th><th scope="col"><span class="sr-only">"Action"</span></th></tr></thead>
                <tbody>
                    {move || series.get().into_iter().map(|s| {
                        let code = s.code.clone();
                        view! {
                            <tr>
                                <td>{nom_serie(&s.code)}</td>
                                <td class="num">{s.prochain}</td>
                                <td>{s.derniere_date.map(date_fr).unwrap_or_else(|| "—".into())}</td>
                                <td>{if s.premier_fixe {
                                    view! { <span class="doux">"Premier numéro fixé"</span> }.into_any()
                                } else if s.derniere_date.is_none() {
                                    view! { <button class="btn petit" on:click=move |_| reprise.set(Some(code.clone()))>"Reprendre une numérotation existante"</button> }.into_any()
                                } else { ().into_any() }}</td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
        </section>
        <section class="pied">
            <button class="btn" on:click=move |_| {
                integrite.set(None);
                leptos::task::spawn_local(async move {
                    let r = appeler::<usize>("verifier_journal", serde_json::json!({})).await;
                    let _ = integrite.try_set(Some(r));
                });
            }>"Vérifier l'intégrité du journal"</button>
            {move || integrite.get().map(|r| match r {
                Ok(n) => view! { <p class="succes-texte" role="status">{format!("Journal intact : {n} entrées")}</p> }.into_any(),
                Err(m) => view! { <p class="erreur-champ" role="alert">{m}</p> }.into_any(),
            })}
        </section>
        {move || ajout.get().filter(|_| regles.with(|r| r.is_some())).map(|(cle, du)| view! { <DialogueRegle cle du fermer=Callback::new(move |()| ajout.set(None))
            fait=Callback::new(move |()| { ajout.set(None); version.update(|v| *v += 1); }) regles /> })}
        {move || reprise.get().map(|code| view! { <DialogueReprise code fermer=Callback::new(move |()| reprise.set(None))
            fait=Callback::new(move |()| { reprise.set(None); version.update(|v| *v += 1); }) /> })}
    }
}

fn ev_coche(ev: &web_sys::Event) -> bool {
    use wasm_bindgen::JsCast;
    ev.target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        .is_some_and(|i| i.checked())
}

#[component]
fn DialogueRegle(
    cle: String,
    du: NaiveDate,
    fermer: Callback<()>,
    fait: Callback<()>,
    regles: RwSignal<Option<Vec<Regle>>>,
) -> impl IntoView {
    let c = ctx();
    let jour = c.aujourdhui.get_untracked();
    let actuelle = regles
        .get_untracked()
        .unwrap_or_default()
        .into_iter()
        .find(|r| r.cle == cle && en_vigueur(r, jour))
        .map(|r| r.valeur)
        .unwrap_or_else(|| "—".into());
    let valeur = RwSignal::new(String::new());
    let du = RwSignal::new(du.to_string());
    let au = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let cle2 = cle.clone();
    let valider = move |_| {
        let Ok(valide_du) = NaiveDate::parse_from_str(&du.get_untracked(), "%Y-%m-%d") else {
            erreur.set(Some(
                "Indiquez la date à partir de laquelle la valeur s'applique.".into(),
            ));
            return;
        };
        let r = Regle {
            cle: cle2.clone(),
            valide_du,
            valide_au: NaiveDate::parse_from_str(&au.get_untracked(), "%Y-%m-%d").ok(),
            valeur: valeur.get_untracked(),
            source: Source::Utilisateur,
        };
        leptos::task::spawn_local(async move {
            match appeler::<()>("ajouter_regle", serde_json::json!({"regle": r})).await {
                Ok(()) => fait.run(()),
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    view! {
        <Modal titre="Ajouter une valeur datée" on_fermer=fermer>
            <div class="champ"><label for="rg-cle">"Règle"</label><input id="rg-cle" readonly prop:value=cle.clone() /></div>
            <p class="aide">"Valeur actuelle : "<strong>{actuelle}</strong></p>
            <div class="champ"><label for="rg-valeur">"Nouvelle valeur"<span class="requis" aria-hidden="true">" *"</span></label>
                <input id="rg-valeur" data-autofocus aria-required="true" prop:value=move || valeur.get() on:input=move |ev| valeur.set(valeur_evt(&ev)) /></div>
            <div class="rangee">
                <div class="champ"><label for="rg-du">"Valable à partir du"<span class="requis" aria-hidden="true">" *"</span></label>
                    <input id="rg-du" type="date" aria-required="true" prop:value=move || du.get() on:input=move |ev| du.set(valeur_evt(&ev)) /></div>
                <div class="champ"><label for="rg-au">"Jusqu'au (facultatif)"</label>
                    <input id="rg-au" type="date" prop:value=move || au.get() on:input=move |ev| au.set(valeur_evt(&ev)) /></div>
            </div>
            <p class="aide">"La valeur actuelle est conservée pour les documents antérieurs."</p>
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                <button class="btn principal confirmer" on:click=valider>"Ajouter"</button>
            </div>
        </Modal>
    }
}

#[component]
fn DialogueReprise(code: String, fermer: Callback<()>, fait: Callback<()>) -> impl IntoView {
    let premier = RwSignal::new("1".to_string());
    let erreur = RwSignal::new(None::<String>);
    let code2 = code.clone();
    let valider = move |_| match premier.get_untracked().trim().parse::<i64>() {
        Ok(p) if p >= 1 => {
            let code = code2.clone();
            leptos::task::spawn_local(async move {
                match appeler::<()>(
                    "definir_premier_numero",
                    serde_json::json!({"code": code, "premier": p}),
                )
                .await
                {
                    Ok(()) => fait.run(()),
                    Err(m) => {
                        let _ = erreur.try_set(Some(m));
                    }
                }
            });
        }
        _ => erreur.set(Some(
            "Indiquez un nombre entier supérieur ou égal à 1.".into(),
        )),
    };
    view! {
        <Modal titre="Reprendre une numérotation existante" alerte=true on_fermer=fermer>
            <p>{format!("Série : {}", nom_serie(&code))}</p>
            <div class="champ"><label for="rp-premier">"Premier numéro"</label>
                <input id="rp-premier" class="num" inputmode="numeric" data-autofocus prop:value=move || premier.get() on:input=move |ev| premier.set(valeur_evt(&ev)) /></div>
            <p class="aide"><strong>"Réglable une seule fois."</strong>" La séquence reste ensuite continue, sans trou."</p>
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                <button class="btn principal confirmer" on:click=valider>"Fixer ce premier numéro"</button>
            </div>
        </Modal>
    }
}
