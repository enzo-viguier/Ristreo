//! Détail d'une facture émise : état de transmission à la plateforme (frise, rejouer) et
//! encaissement.

use chrono::NaiveDate;
use leptos::prelude::*;
use ristreo_domaine::{
    CodeStatut, Encaissement, EtatFile, MontantEncaisse, format::euros, libelle_taux,
};
use rust_decimal::Decimal;
use serde::Deserialize;
use uuid::Uuid;

use crate::api::appeler;
use crate::composants::{Modal, Squelette};
use crate::etat::ctx;
use crate::pa::{Frise, LigneFile, StatutHistorise, jour, libelle, nature, rejouer};
use crate::util::{anti_rebond, decimal, valeur_evt};

fn tete(l: &LigneFile) -> String {
    let depot = l.genre == "depot";
    match &l.etat {
        EtatFile::EnAttente if depot => "En attente de dépôt".into(),
        EtatFile::EnAttente => format!("{} : en attente", nature(&l.genre)),
        EtatFile::EnEchec { message, .. } if depot => format!("Échec : {message}"),
        EtatFile::EnEchec { message, .. } => format!("{} : échec, {message}", nature(&l.genre)),
        EtatFile::Transmise => String::new(),
    }
}

/// Bloc repliable « Plateforme agréée » ; absent pour une facture hors plateforme.
#[component]
pub fn BlocPlateforme(id: Uuid, #[prop(optional)] avoir: Option<Callback<()>>) -> impl IntoView {
    let c = ctx();
    let donnees = RwSignal::new(None::<(Vec<StatutHistorise>, Vec<LigneFile>)>);
    let erreur = RwSignal::new(None::<String>);
    let rev = RwSignal::new(0u64);
    Effect::new(move |_| {
        rev.track();
        c.tic.track();
        leptos::task::spawn_local(async move {
            let h = appeler::<Vec<StatutHistorise>>("historique_pa", serde_json::json!({"id": id}))
                .await;
            let f = appeler::<Vec<LigneFile>>("file_pa", serde_json::json!({})).await;
            match (h, f) {
                (Ok(h), Ok(f)) => {
                    let f = f
                        .into_iter()
                        .filter(|l| l.document_id == Some(id))
                        .collect();
                    let _ = donnees.try_set(Some((h, f)));
                    let _ = erreur.try_set(None);
                }
                (Err(m), _) | (_, Err(m)) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    });
    move || {
        if let Some(m) = erreur.get() {
            return view! {
                <section class="bandeau-erreur" role="alert">
                    <span>{format!("Plateforme agréée : {m}")}</span>
                    <button class="btn" on:click=move |_| rev.update(|n| *n += 1)>"Réessayer"</button>
                </section>
            }
            .into_any();
        }
        let Some((histo, file)) = donnees.get() else {
            return view! { <Squelette /> }.into_any();
        };
        if histo.is_empty() && file.is_empty() {
            return ().into_any();
        }
        let echec = file
            .iter()
            .any(|l| matches!(l.etat, EtatFile::EnEchec { .. }));
        // Ouvert quand une action est attendue : échec, rejet ou refus (créer un avoir).
        let ouvert = echec
            || histo
                .last()
                .is_some_and(|s| matches!(s.code, CodeStatut::Rejetee | CodeStatut::Refusee));
        let refus = histo
            .iter()
            .rev()
            .find(|s| matches!(s.code, CodeStatut::Rejetee | CodeStatut::Refusee))
            .cloned()
            .filter(|_| {
                histo
                    .last()
                    .is_some_and(|s| matches!(s.code, CodeStatut::Rejetee | CodeStatut::Refusee))
            });
        let en_tete: Vec<String> = file.iter().map(tete).filter(|t| !t.is_empty()).collect();
        let a_rejouer: Vec<Uuid> = file
            .iter()
            .filter(|l| {
                matches!(
                    l.etat,
                    EtatFile::EnEchec {
                        definitif: true,
                        ..
                    }
                )
            })
            .map(|l| l.operation_id)
            .collect();
        view! {
            <details class="bloc-pa" open=ouvert>
                <summary>"Plateforme agréée"</summary>
                {refus.map(|s| {
                    let lib = libelle(c, s.code, s.code_pa.as_deref());
                    let date = jour(s.horodatage_pa.as_deref().unwrap_or(&s.recu_le));
                    let motif = s.motif.clone().unwrap_or_else(|| "non précisé".into());
                    view! {
                        <div class="bandeau-erreur" role="alert">
                            <span>
                                {format!("{lib} le {date}. Motif : {motif}. ")}
                                "Corrigez par un avoir puis une nouvelle facture."
                            </span>
                            {avoir.map(|a| view! { <button class="btn" on:click=move |_| a.run(())>"Créer un avoir…"</button> })}
                        </div>
                    }
                })}
                <Frise statuts=histo tete=en_tete />
                {a_rejouer.into_iter().next().map(|op| view! {
                    <button class="btn" on:click=move |_| { rejouer(c, Some(op), "Dépôt relancé"); rev.update(|n| *n += 1); }>"Rejouer"</button>
                })}
            </details>
        }
        .into_any()
    }
}

#[derive(Deserialize, Clone)]
struct EtatEnc {
    proposition: Encaissement,
    deja: Vec<Encaissement>,
    reste_du: Decimal,
}

#[derive(Clone, Copy)]
struct LigneEnc {
    taux: Option<Decimal>,
    ttc: RwSignal<String>,
    tva: RwSignal<String>,
}

fn saisie2(d: Decimal) -> String {
    format!("{:.2}", d.round_dp(2)).replace('.', ",")
}

async fn proposer(id: Uuid, montant: Decimal, date: NaiveDate) -> Result<EtatEnc, String> {
    appeler(
        "proposer_encaissement",
        serde_json::json!({"id": id, "montant": montant, "date": date}),
    )
    .await
}

fn texte_taux(t: Option<Decimal>) -> String {
    let l = libelle_taux(t);
    if l.is_empty() { "Sans TVA".into() } else { l }
}

/// Encaissement d'une facture. Client particulier : simple confirmation « Marquer payée »
/// (les paiements de particuliers ne sont pas enregistrés dans cette version).
#[component]
pub fn DialogueEncaisser(
    id: Uuid,
    numero: String,
    particulier: bool,
    payer: Callback<()>,
    fermer: Callback<()>,
    fait: Callback<()>,
) -> impl IntoView {
    if particulier {
        return view! {
            <Modal titre=format!("Marquer la facture {numero} payée ?") alerte=true on_fermer=fermer>
                <p>"Ristréo n'enregistre pas le montant ni la date des paiements de particuliers dans cette version. La facture sera simplement marquée payée."</p>
                <div class="dialogue-actions">
                    <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                    <button class="btn principal confirmer" on:click=move |_| { fermer.run(()); payer.run(()) }>"Marquer payée"</button>
                </div>
            </Modal>
        }
        .into_any();
    }
    let c = ctx();
    let etat = RwSignal::new(None::<EtatEnc>);
    let date = RwSignal::new(c.aujourdhui.get_untracked().to_string());
    let recu = RwSignal::new(String::new());
    let lignes = RwSignal::new(Vec::<LigneEnc>::new());
    let modifie = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    let occupe = RwSignal::new(false);
    let generation = RwSignal::new(0u64);

    let appliquer = move |p: &Encaissement| {
        lignes.set(
            p.montants
                .iter()
                .map(|m| LigneEnc {
                    taux: m.taux_tva,
                    ttc: RwSignal::new(saisie2(m.ttc)),
                    tva: RwSignal::new(saisie2(m.tva)),
                })
                .collect(),
        );
    };
    // Ouverture : un premier appel donne le reste dû, un second la ventilation de ce montant.
    leptos::task::spawn_local(async move {
        let jour_j = c.aujourdhui.get_untracked();
        match proposer(id, Decimal::ZERO, jour_j).await {
            Ok(e) => {
                let reste = e.reste_du;
                let _ = recu.try_set(saisie2(reste));
                let _ = etat.try_set(Some(e));
                if reste > Decimal::ZERO {
                    match proposer(id, reste, jour_j).await {
                        Ok(p) => {
                            appliquer(&p.proposition);
                        }
                        Err(m) => {
                            let _ = erreur.try_set(Some(m));
                        }
                    }
                }
            }
            Err(m) => {
                let _ = erreur.try_set(Some(m));
            }
        }
    });
    // Changer la date ou le montant reçu repropose la ventilation, sauf si elle a été corrigée.
    let reproposer = anti_rebond(300, move || {
        if modifie.get_untracked() {
            return;
        }
        let (Some(m), Ok(d)) = (
            decimal(&recu.get_untracked()),
            date.get_untracked().parse::<NaiveDate>(),
        ) else {
            return;
        };
        let g = generation.get_untracked() + 1;
        generation.set(g);
        leptos::task::spawn_local(async move {
            let r = proposer(id, m, d).await;
            if generation.try_get_untracked() != Some(g)
                || modifie.try_get_untracked() != Some(false)
            {
                return;
            }
            match r {
                Ok(p) => {
                    appliquer(&p.proposition);
                    let _ = erreur.try_set(None);
                }
                Err(e) => {
                    let _ = erreur.try_set(Some(e));
                }
            }
        });
    });
    let somme = Memo::new(move |_| {
        lignes.with(|l| {
            l.iter()
                .map(|x| decimal(&x.ttc.get()))
                .sum::<Option<Decimal>>()
        })
    });
    let ecart = Memo::new(move |_| {
        let r = decimal(&recu.get())?;
        let s = somme.get()?;
        (r != s).then_some(r - s)
    });
    let invalide = Memo::new(move |_| {
        lignes.with(|l| l.is_empty()) || somme.get().is_none() || ecart.get().is_some()
    });
    let valider = move |_| {
        let Ok(jour_enc) = date.get_untracked().parse::<NaiveDate>() else {
            erreur.set(Some("Indiquez la date d'encaissement.".into()));
            return;
        };
        let montants: Option<Vec<MontantEncaisse>> = lignes
            .get_untracked()
            .iter()
            .map(|l| {
                Some(MontantEncaisse {
                    taux_tva: l.taux,
                    ttc: decimal(&l.ttc.get_untracked())?,
                    tva: decimal(&l.tva.get_untracked()).unwrap_or(Decimal::ZERO),
                })
            })
            .collect();
        let Some(montants) = montants else {
            erreur.set(Some(
                "Un montant n'est pas un nombre : saisissez par exemple 120,00.".into(),
            ));
            return;
        };
        let enc = Encaissement {
            date: jour_enc,
            montants,
        };
        occupe.set(true);
        erreur.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<()>(
                "encaisser",
                serde_json::json!({"id": id, "encaissement": enc}),
            )
            .await
            {
                Ok(()) => {
                    c.toast("Encaissement enregistré");
                    c.actualiser();
                    fait.run(());
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                    let _ = occupe.try_set(false);
                }
            }
        });
    };
    view! {
        <Modal titre=format!("Encaisser la facture {numero}") alerte=true on_fermer=fermer>
            {move || match etat.get() {
                None => view! { <Squelette /> }.into_any(),
                Some(e) if e.reste_du.is_zero() => view! {
                    <p>"Cette facture n'a plus de reste dû : il n'y a rien à encaisser."</p>
                    <div class="dialogue-actions"><button class="btn principal confirmer" on:click=move |_| fermer.run(())>"Fermer"</button></div>
                }.into_any(),
                Some(e) => {
                    let (r1, r2) = (reproposer.clone(), reproposer.clone());
                    let deja: Decimal = e.deja.iter().map(Encaissement::total_ttc).sum();
                    let n = e.deja.len();
                    view! {
                        <div class="rangee">
                            <div class="champ"><label for="enc-date">"Date d'encaissement"</label>
                                <input id="enc-date" type="date" data-autofocus prop:value=move || date.get()
                                    on:input=move |ev| { date.set(valeur_evt(&ev)); r1(); } /></div>
                            <div class="champ"><label for="enc-recu">"Montant reçu TTC (€)"</label>
                                <input id="enc-recu" class="num" inputmode="decimal" prop:value=move || recu.get()
                                    on:input=move |ev| { recu.set(valeur_evt(&ev)); r2(); } /></div>
                        </div>
                        <p class="aide">{format!("Reste dû : {}", euros(e.reste_du))}</p>
                        {(n > 0).then(|| view! { <p class="aide">{format!("Déjà encaissé : {} ({n} fois)", euros(deja))}</p> })}
                        <table class="liste fixe">
                            <caption>"Répartition par taux de TVA"</caption>
                            <thead><tr><th scope="col">"Taux"</th><th scope="col" class="num">"TTC (€)"</th><th scope="col" class="num">"dont TVA (€)"</th></tr></thead>
                            <tbody>
                                {move || lignes.get().into_iter().map(|l| {
                                    let t = texte_taux(l.taux);
                                    view! {
                                        <tr>
                                            <th scope="row">{t.clone()}</th>
                                            <td><input class="num" inputmode="decimal" aria-label=format!("TTC à {t}") prop:value=move || l.ttc.get()
                                                on:input=move |ev| { l.ttc.set(valeur_evt(&ev)); modifie.set(true); } /></td>
                                            <td><input class="num" inputmode="decimal" aria-label=format!("dont TVA à {t}") prop:value=move || l.tva.get()
                                                on:input=move |ev| { l.tva.set(valeur_evt(&ev)); modifie.set(true); } /></td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                        <p id="enc-aide" class="aide">"Répartition proposée au prorata de la facture ; corrigez-la si votre client a payé autrement."</p>
                        <p class="aide" role="status">
                            {move || somme.get().map(|s| format!("Total réparti : {}", euros(s)))}
                            {move || ecart.get().map(|d| view! { <span class="erreur-champ">{format!(" — écart de {} avec le montant reçu", euros(d))}</span> })}
                        </p>
                        {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
                        <div class="dialogue-actions">
                            <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                            <button class="btn principal confirmer" aria-describedby="enc-aide"
                                disabled=move || occupe.get() || invalide.get() on:click=valider>
                                {move || if occupe.get() { "Enregistrement…" } else { "Encaisser" }}" "<kbd>"Ctrl+Entrée"</kbd>
                            </button>
                        </div>
                    }.into_any()
                }
            }}
        </Modal>
    }
    .into_any()
}
