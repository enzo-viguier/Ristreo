//! E-reporting : transactions et paiements à déclarer par la plateforme agréée. Le calcul, les
//! manques et la date d'obligation viennent du domaine ; l'interface les affiche.

use chrono::NaiveDate;
use leptos::prelude::*;
use ristreo_domaine::{
    EReporting, EtatFile, GenreEReporting, LigneEReporting, MontantEncaisse, Periode, TypeClient,
    TypeDocument, format::euros, libelle_taux,
};
use rust_decimal::Decimal;

use crate::api::appeler;
use crate::composants::{Bandeau, Modal, Squelette, TitreEcran};
use crate::etat::{Route, Section, ctx};
use crate::pa::{DeclarationEnregistree, LigneFile, jour, rejouer, texte_file};
use crate::util::{anti_rebond, date_fr, valeur_evt};

fn nom_genre(g: GenreEReporting) -> &'static str {
    match g {
        GenreEReporting::Transactions => "transactions",
        GenreEReporting::Paiements => "paiements",
    }
}

fn texte_taux(t: Option<Decimal>) -> String {
    let l = libelle_taux(t);
    if l.is_empty() { "Sans TVA".into() } else { l }
}

fn categorie(t: TypeClient) -> &'static str {
    match t {
        TypeClient::Professionnel => "Professionnel",
        TypeClient::Particulier => "Particulier",
        TypeClient::Public => "Secteur public",
        TypeClient::Association => "Association",
    }
}

fn montant_taux(m: &MontantEncaisse) -> String {
    format!(
        "{} : {} dont {} de TVA",
        texte_taux(m.taux_tva),
        euros(m.ttc),
        euros(m.tva)
    )
}

/// Total TTC d'une ligne ; un avoir se retranche.
fn total_ligne(l: &LigneEReporting) -> Decimal {
    let t: Decimal = l.montants.iter().map(|m| m.ttc).sum();
    if l.type_document == TypeDocument::Avoir {
        -t
    } else {
        t
    }
}

/// Totaux par taux (les avoirs sont retranchés), dans l'ordre d'apparition.
fn totaux_par_taux(lignes: &[LigneEReporting]) -> Vec<(Option<Decimal>, Decimal, Decimal)> {
    let mut v: Vec<(Option<Decimal>, Decimal, Decimal)> = vec![];
    for l in lignes {
        let signe = if l.type_document == TypeDocument::Avoir {
            Decimal::NEGATIVE_ONE
        } else {
            Decimal::ONE
        };
        for m in &l.montants {
            match v.iter_mut().find(|(t, _, _)| *t == m.taux_tva) {
                Some((_, ttc, tva)) => {
                    *ttc += signe * m.ttc;
                    *tva += signe * m.tva;
                }
                None => v.push((m.taux_tva, signe * m.ttc, signe * m.tva)),
            }
        }
    }
    v
}

#[component]
pub fn Ereporting() -> impl IntoView {
    let c = ctx();
    let genre = RwSignal::new(GenreEReporting::Transactions);
    let du = RwSignal::new(String::new());
    let au = RwSignal::new(String::new());
    let proposee = RwSignal::new(None::<Periode>);
    let declaration = RwSignal::new(None::<EReporting>);
    let erreur_dates = RwSignal::new(None::<String>);
    let erreur = RwSignal::new(None::<String>);
    let historique = RwSignal::new(None::<Vec<DeclarationEnregistree>>);
    let echecs_definitifs = RwSignal::new(0usize);
    let confirmation = RwSignal::new(false);
    let occupe = RwSignal::new(false);
    let erreur_envoi = RwSignal::new(None::<String>);
    let generation = RwSignal::new(0u64);
    let version = RwSignal::new(0u64);

    let calculer = anti_rebond(300, move || {
        let (Ok(d), Ok(a)) = (
            du.get_untracked().parse::<NaiveDate>(),
            au.get_untracked().parse::<NaiveDate>(),
        ) else {
            return;
        };
        let g = generation.get_untracked() + 1;
        generation.set(g);
        let genre = genre.get_untracked();
        declaration.set(None);
        leptos::task::spawn_local(async move {
            let r = appeler::<EReporting>(
                "ereporting",
                serde_json::json!({"genre": genre, "du": d, "au": a}),
            )
            .await;
            if generation.try_get_untracked() != Some(g) {
                return;
            }
            match r {
                Ok(e) => {
                    let _ = erreur_dates.try_set(None);
                    let _ = declaration.try_set(Some(e));
                }
                Err(m) => {
                    let _ = erreur_dates.try_set(Some(m));
                }
            }
        });
    });
    // Période proposée à l'ouverture de chaque onglet.
    let proposer = move || {
        let g = genre.get_untracked();
        leptos::task::spawn_local(async move {
            match appeler::<Periode>("periode_ereporting", serde_json::json!({"genre": g})).await {
                Ok(p) => {
                    let _ = erreur.try_set(None);
                    let _ = proposee.try_set(Some(p));
                    let _ = du.try_set(p.du.to_string());
                    let _ = au.try_set(p.au.to_string());
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    Effect::new(move |_| {
        genre.track();
        proposer();
    });
    {
        let calculer = calculer.clone();
        Effect::new(move |_| {
            genre.track();
            du.track();
            au.track();
            version.track();
            calculer();
        });
    }
    Effect::new(move |_| {
        version.track();
        c.tic.track();
        leptos::task::spawn_local(async move {
            match appeler::<Vec<DeclarationEnregistree>>("ereportings", serde_json::json!({})).await
            {
                Ok(mut h) => {
                    h.sort_by(|a, b| b.cree_le.cmp(&a.cree_le));
                    let _ = historique.try_set(Some(h));
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
            if let Ok(f) = appeler::<Vec<LigneFile>>("file_pa", serde_json::json!({})).await {
                let n = f
                    .iter()
                    .filter(|l| {
                        l.genre == "ereporting"
                            && matches!(
                                l.etat,
                                EtatFile::EnEchec {
                                    definitif: true,
                                    ..
                                }
                            )
                    })
                    .count();
                let _ = echecs_definitifs.try_set(n);
            }
        });
    });

    let tab_clavier = move |ev: web_sys::KeyboardEvent| {
        let autre = match ev.key().as_str() {
            "ArrowRight" | "ArrowLeft" => match genre.get_untracked() {
                GenreEReporting::Transactions => GenreEReporting::Paiements,
                GenreEReporting::Paiements => GenreEReporting::Transactions,
            },
            _ => return,
        };
        ev.prevent_default();
        genre.set(autre);
        let id = match autre {
            GenreEReporting::Transactions => "onglet-transactions",
            GenreEReporting::Paiements => "onglet-paiements",
        };
        crate::util::focus_id(id.into());
    };
    let doublon = move || {
        let (Ok(d), Ok(a)) = (du.get().parse::<NaiveDate>(), au.get().parse::<NaiveDate>()) else {
            return None;
        };
        let g = genre.get();
        historique.with(|h| {
            h.as_ref().and_then(|h| {
                h.iter()
                    .find(|x| {
                        x.declaration.genre == g
                            && x.declaration.periode.du == d
                            && x.declaration.periode.au == a
                    })
                    .map(|x| {
                        format!(
                            "Une déclaration existe déjà pour cette période ({}, créée le {}).",
                            texte_file(&x.etat).to_lowercase(),
                            jour(&x.cree_le)
                        )
                    })
            })
        })
    };
    let sans_pa = move || c.pa.get().is_some_and(|p| !p.config.configuree());
    let nb_lignes = move || declaration.with(|d| d.as_ref().map_or(0, |d| d.lignes.len()));
    let transmettre = move |_| {
        let (Ok(d), Ok(a)) = (
            du.get_untracked().parse::<NaiveDate>(),
            au.get_untracked().parse::<NaiveDate>(),
        ) else {
            return;
        };
        let g = genre.get_untracked();
        occupe.set(true);
        erreur_envoi.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<serde_json::Value>(
                "transmettre_ereporting",
                serde_json::json!({"genre": g, "du": d, "au": a}),
            )
            .await
            {
                Ok(_) => {
                    let _ = confirmation.try_set(false);
                    c.toast("Déclaration enregistrée : transmission en cours");
                    c.actualiser();
                    let _ = version.try_update(|v| *v += 1);
                }
                Err(m) => {
                    let _ = erreur_envoi.try_set(Some(m));
                }
            }
            let _ = occupe.try_set(false);
        });
    };

    view! {
        <TitreEcran titre="E-reporting" />
        <crate::composants::Intro phrase="Ventes aux particuliers ou à l'étranger, et encaissements, à déclarer par votre plateforme."
            detail="Ce sont les opérations qui ne passent pas par une facture électronique entre entreprises françaises. Ristréo les prépare ; la plateforme agréée les transmet à l'administration." />
        <Bandeau erreur reessayer=Callback::new(move |()| { version.update(|v| *v += 1); proposer(); }) />
        <div role="tablist" aria-label="Genre de déclaration" class="onglets-tablist">
            <button role="tab" id="onglet-transactions" aria-controls="panneau-ereporting"
                aria-selected=move || (genre.get() == GenreEReporting::Transactions).to_string()
                tabindex=move || if genre.get() == GenreEReporting::Transactions { "0" } else { "-1" }
                on:keydown=tab_clavier on:click=move |_| genre.set(GenreEReporting::Transactions)>"Transactions"</button>
            <button role="tab" id="onglet-paiements" aria-controls="panneau-ereporting"
                aria-selected=move || (genre.get() == GenreEReporting::Paiements).to_string()
                tabindex=move || if genre.get() == GenreEReporting::Paiements { "0" } else { "-1" }
                on:keydown=tab_clavier on:click=move |_| genre.set(GenreEReporting::Paiements)>"Paiements"</button>
        </div>
        <div id="panneau-ereporting" role="tabpanel"
            aria-labelledby=move || if genre.get() == GenreEReporting::Transactions { "onglet-transactions" } else { "onglet-paiements" }>
            <p class="aide">{move || match genre.get() {
                GenreEReporting::Transactions => "Ventes aux particuliers, à l'étranger, aux organismes sans n° de TVA.",
                GenreEReporting::Paiements => "Encaissements à déclarer.",
            }}</p>
            <div class="rangee">
                <div class="champ"><label for="er-du">"Du"</label>
                    <input id="er-du" type="date" prop:value=move || du.get() on:input=move |e| du.set(valeur_evt(&e))
                        aria-invalid=move || erreur_dates.get().is_some().then_some("true") aria-describedby="er-dates-aide" /></div>
                <div class="champ"><label for="er-au">"Au"</label>
                    <input id="er-au" type="date" prop:value=move || au.get() on:input=move |e| au.set(valeur_evt(&e))
                        aria-invalid=move || erreur_dates.get().is_some().then_some("true") aria-describedby="er-dates-aide" /></div>
            </div>
            <div id="er-dates-aide" class="aide">
                {move || erreur_dates.get().map(|m| view! { <span class="erreur-champ" role="alert">{m}</span> })}
                {move || proposee.get().filter(|p| du.get() != p.du.to_string() || au.get() != p.au.to_string()).map(|p| view! {
                    <button class="lien" on:click=move |_| { du.set(p.du.to_string()); au.set(p.au.to_string()); }>"Période proposée"</button>
                })}
            </div>
            {move || declaration.get().map(|d| {
                let manques = d.manques.clone();
                view! {
                    {(!manques.is_empty()).then(|| view! {
                        <section class="bandeau-avert" role="status" aria-label="À vérifier avant de transmettre">
                            <h3>"À vérifier avant de transmettre"</h3>
                            <ul>{manques.into_iter().map(|m| view! { <li>{m}</li> }).collect_view()}</ul>
                        </section>
                    })}
                    {d.facultatif.then(|| view! {
                        <p class="bandeau-info" role="note">{match d.obligatoire_le {
                            Some(o) => format!("Transmission facultative pour cette période (obligatoire à partir du {}).", date_fr(o)),
                            None => "Transmission facultative pour cette période.".to_string(),
                        }}</p>
                    })}
                }
            })}
            {move || doublon().map(|m| view! { <p class="bandeau-avert" role="status">{m}</p> })}
            <div class="defile">
                <table class="liste fixe">
                    <caption class="sr-only">"Opérations à déclarer"</caption>
                    <thead><tr>
                        <th scope="col">"N°"</th><th scope="col">"Date"</th><th scope="col">"Document"</th><th scope="col">"Client"</th>
                        <th scope="col">"Montants par taux"</th><th scope="col" class="num">"Total TTC"</th>
                    </tr></thead>
                    {move || match declaration.get() {
                        None => view! { <tbody><tr><td colspan="6"><Squelette /></td></tr></tbody> }.into_any(),
                        Some(d) if d.lignes.is_empty() => view! {
                            <tbody><tr><td colspan="6" class="doux">"Aucune opération à déclarer sur cette période."</td></tr></tbody>
                        }.into_any(),
                        Some(d) => {
                            let totaux = totaux_par_taux(&d.lignes);
                            view! {
                                <tbody>
                                    {d.lignes.iter().map(|l| view! {
                                        <tr>
                                            <td>{l.numero.clone()}</td>
                                            <td>{date_fr(l.date)}</td>
                                            <td>{if l.type_document == TypeDocument::Avoir { "Avoir" } else { "Facture" }}</td>
                                            <td>{categorie(l.type_client)}{(l.pays_client != "FR").then(|| format!(" · {}", l.pays_client))}</td>
                                            <td>{l.montants.iter().map(|m| view! { <div>{montant_taux(m)}</div> }).collect_view()}</td>
                                            <td class="num">{euros(total_ligne(l))}</td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                                <tfoot>
                                    <tr><th scope="row" colspan="4">"Totaux par taux (avoirs déduits)"</th>
                                        <td>{totaux.iter().map(|(t, ttc, tva)| view! { <div>{montant_taux(&MontantEncaisse { taux_tva: *t, ttc: *ttc, tva: *tva })}</div> }).collect_view()}</td>
                                        <td class="num">{euros(totaux.iter().map(|(_, t, _)| *t).sum())}</td></tr>
                                </tfoot>
                            }.into_any()
                        }
                    }}
                </table>
            </div>
            <div class="dialogue-actions gauche">
                <button class="btn principal" aria-describedby="er-transmettre-aide"
                    disabled=move || sans_pa() || nb_lignes() == 0 || declaration.with(|d| d.is_none()) || erreur_dates.get().is_some()
                    on:click=move |_| { erreur_envoi.set(None); confirmation.set(true); }>"Transmettre"</button>
                <span id="er-transmettre-aide" class="aide">
                    {move || sans_pa().then(|| view! {
                        "Choisissez d'abord une plateforme dans Paramètres. "
                        <button class="lien" on:click=move |_| c.aller(Route::Parametres(Section::Plateforme))>"Choisir une plateforme"</button>
                    })}
                </span>
            </div>
        </div>
        <section aria-labelledby="er-historique">
            <h2 id="er-historique" class="regles-groupe">"Déclarations enregistrées"</h2>
            {move || (echecs_definitifs.get() > 0).then(|| view! {
                <p>
                    <button class="btn" on:click=move |_| {
                        leptos::task::spawn_local(async move {
                            let f = appeler::<Vec<LigneFile>>("file_pa", serde_json::json!({})).await.unwrap_or_default();
                            for l in f.into_iter().filter(|l| l.genre == "ereporting" && matches!(l.etat, EtatFile::EnEchec { definitif: true, .. })) {
                                rejouer(c, Some(l.operation_id), "Transmission relancée");
                            }
                        });
                    }>{format!("Rejouer les déclarations en échec ({})", echecs_definitifs.get())}</button>
                </p>
            })}
            {move || match historique.get() {
                None => view! { <Squelette /> }.into_any(),
                Some(h) if h.is_empty() => view! { <p class="doux">"Aucune déclaration enregistrée."</p> }.into_any(),
                Some(h) => view! {
                    <table class="liste fixe">
                        <caption class="sr-only">"Déclarations enregistrées"</caption>
                        <thead><tr><th scope="col">"Genre"</th><th scope="col">"Période"</th><th scope="col" class="num">"Opérations"</th>
                            <th scope="col">"Créée le"</th><th scope="col">"État"</th></tr></thead>
                        <tbody>
                            {h.into_iter().map(|x| view! {
                                <tr>
                                    <td>{match x.declaration.genre { GenreEReporting::Transactions => "Transactions", GenreEReporting::Paiements => "Paiements" }}</td>
                                    <td>{format!("du {} au {}", date_fr(x.declaration.periode.du), date_fr(x.declaration.periode.au))}</td>
                                    <td class="num">{x.declaration.lignes.len()}</td>
                                    <td>{jour(&x.cree_le)}</td>
                                    <td>{texte_file(&x.etat)}{match &x.etat { EtatFile::EnEchec { message, .. } => format!(" : {message}"), _ => String::new() }}
                                        {(matches!(x.etat, EtatFile::EnEchec { definitif: true, .. })).then_some(x.operation_id).flatten().map(|op| view! {
                                            " " <button class="lien" on:click=move |_| rejouer(c, Some(op), "Transmission relancée")>"Rejouer"</button>
                                        })}</td>
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                }.into_any(),
            }}
        </section>
        {move || confirmation.get().then(|| {
            let n = nb_lignes();
            let m = declaration.with(|d| d.as_ref().map_or(0, |d| d.manques.len()));
            view! {
                <Modal titre="Transmettre la déclaration ?" alerte=true on_fermer=Callback::new(move |()| confirmation.set(false))>
                    <p>{format!("Transmettre la déclaration des {} du {} au {} ({n} opérations) ? Elle sera enregistrée et ne pourra plus être modifiée.",
                        nom_genre(genre.get_untracked()),
                        du.get_untracked().parse::<NaiveDate>().map(date_fr).unwrap_or_default(),
                        au.get_untracked().parse::<NaiveDate>().map(date_fr).unwrap_or_default())}</p>
                    {(m > 0).then(|| view! { <p class="bandeau-avert">{format!("{m} points à vérifier")}</p> })}
                    {move || erreur_envoi.get().map(|e| view! { <p class="erreur-champ" role="alert">{e}</p> })}
                    <div class="dialogue-actions">
                        <button class="btn" on:click=move |_| confirmation.set(false)>"Annuler"</button>
                        <button class="btn principal confirmer" disabled=move || occupe.get() on:click=transmettre>
                            {move || if occupe.get() { "Transmission…" } else { "Transmettre" }}
                        </button>
                    </div>
                </Modal>
            }
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn ligne(type_document: TypeDocument, ttc: i64) -> LigneEReporting {
        LigneEReporting {
            numero: "X".into(),
            date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap_or_default(),
            type_document,
            type_client: TypeClient::Particulier,
            pays_client: "FR".into(),
            montants: vec![MontantEncaisse {
                taux_tva: Some(Decimal::new(20, 0)),
                ttc: Decimal::new(ttc, 0),
                tva: Decimal::new(ttc / 6, 0),
            }],
        }
    }

    #[test]
    fn un_avoir_se_retranche_des_totaux() {
        let l = [
            ligne(TypeDocument::Facture, 120),
            ligne(TypeDocument::Avoir, 60),
        ];
        let t = totaux_par_taux(&l);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].1, Decimal::new(60, 0));
        assert_eq!(total_ligne(&l[1]), Decimal::new(-60, 0));
    }
}
