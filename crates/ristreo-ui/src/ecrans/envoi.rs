//! Envoi d'un document par e-mail (SMTP ou messagerie du système) et relances des factures échues.

use leptos::prelude::*;
use ristreo_domaine::{Courriel, EtatFile, EtatPa, Penalites, ResumeDocument, format::euros};
use rust_decimal::Decimal;
use serde::Deserialize;
use uuid::Uuid;

use crate::api::appeler;
use crate::composants::{Bandeau, Modal, Squelette, TitreEcran, Vide};
use crate::etat::{Route, Section, ctx};
use crate::pa::{PastillePa, StatutHistorise, jour, libelle, operation_a_rejouer, rejouer};
use crate::util::{date_fr, mod_actif, valeur_evt};

#[derive(Deserialize, Clone)]
struct Preparation {
    courriel: Courriel,
    alerte: Option<String>,
    smtp: bool,
    penalites: Option<Penalites>,
    /// Facture suivie par la plateforme agréée : l'état remplace l'alerte e-mail.
    #[serde(default)]
    pa: Option<EtatPa>,
}

#[derive(Deserialize)]
struct Resultat {
    message: String,
}

/// Pénalités calculées par le domaine : toujours présentées comme indicatives.
#[component]
fn PenalitesIndicatives(
    penalites: Penalites,
    #[prop(optional)] fermer: Option<Callback<()>>,
) -> impl IntoView {
    let c = ctx();
    view! {
        <div class="penalites">
            <strong>"Pénalités de retard indicatives"</strong>
            ", citées dans le message pour information : aucune facture n'est créée. "
            {match penalites.montant {
                Some(m) => view! { <span>{euros(m)}</span> }.into_any(),
                None => view! { <span class="doux">"non calculées"</span> }.into_any(),
            }}
            {penalites.indemnite.map(|i| view! { " · indemnité forfaitaire de recouvrement : "{euros(i)} })}
            {penalites.manque.map(|m| view! {
                <p class="bandeau-info" role="note">{m}" "
                    <button class="lien" on:click=move |_| { if let Some(f) = fermer { f.run(()) } c.aller(Route::Regles(None)); }>"Ouvrir l'écran Règles"</button>
                </p>
            })}
        </div>
    }
}

/// Un lien `mailto:` ne peut rien joindre : sans messagerie configurée, le PDF est enregistré
/// dans Documents › Ristréo (commande `envoyer`, mode `messagerie`) pour être joint à la main.
fn texte_piece_jointe(smtp: bool) -> &'static str {
    if smtp {
        "Le PDF du document est joint automatiquement."
    } else {
        "Le PDF sera enregistré dans Documents › Ristréo : joignez-le à votre message."
    }
}

fn separer(destinataires: &str) -> Vec<String> {
    destinataires
        .split([',', ';', ' ', '\n'])
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(String::from)
        .collect()
}

/// Phrase d'état de la facture auprès de la plateforme et opération à rejouer.
fn charger_pa(
    c: crate::etat::Ctx,
    id: Uuid,
    etat: EtatPa,
    phrase: RwSignal<Option<String>>,
    operation: RwSignal<Option<Uuid>>,
) {
    leptos::task::spawn_local(async move {
        let texte = match &etat.file {
            Some(EtatFile::EnAttente) => Some("En attente de dépôt".to_string()),
            Some(EtatFile::EnEchec { message, .. }) => Some(format!("Échec : {message}")),
            _ => match etat.dernier_statut {
                Some(code) => {
                    let date = appeler::<Vec<StatutHistorise>>(
                        "historique_pa",
                        serde_json::json!({"id": id}),
                    )
                    .await
                    .ok()
                    .and_then(|h| h.into_iter().last())
                    .map(|s| jour(s.horodatage_pa.as_deref().unwrap_or(&s.recu_le)));
                    let l = libelle(c, code, None);
                    Some(match date {
                        Some(d) => format!("{l} le {d}"),
                        None => l,
                    })
                }
                None => None,
            },
        };
        let _ = phrase.try_set(texte);
        let _ = operation.try_set(operation_a_rejouer(id).await);
    });
}

/// Dialogue d'envoi : destinataires, objet et corps modifiables.
#[component]
pub fn DialogueEnvoi(
    id: Uuid,
    relance: bool,
    fermer: Callback<()>,
    #[prop(optional)] fait: Option<Callback<()>>,
) -> impl IntoView {
    let c = ctx();
    let prep = RwSignal::new(None::<Preparation>);
    let erreur = RwSignal::new(None::<String>);
    let destinataires = RwSignal::new(String::new());
    let objet = RwSignal::new(String::new());
    let corps = RwSignal::new(String::new());
    let occupe = RwSignal::new(false);
    let retour = RwSignal::new(None::<String>);
    let erreur_envoi = RwSignal::new(None::<String>);
    // État de la plateforme : date du dernier statut et opération à rejouer.
    let phrase_pa = RwSignal::new(None::<String>);
    let operation = RwSignal::new(None::<Uuid>);

    let charger = move || {
        erreur.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<Preparation>(
                "preparer_envoi",
                serde_json::json!({"id": id, "relance": relance}),
            )
            .await
            {
                Ok(p) => {
                    let _ = destinataires.try_set(p.courriel.destinataires.join(", "));
                    let _ = objet.try_set(p.courriel.objet.clone());
                    let _ = corps.try_set(p.courriel.corps.clone());
                    if let Some(etat) = p.pa.clone() {
                        charger_pa(c, id, etat, phrase_pa, operation);
                    }
                    let _ = prep.try_set(Some(p));
                    // Contenu arrivé après l'ouverture : le focus passe du dialogue au premier champ.
                    crate::util::focus_id("envoi-destinataires".into());
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    charger();

    let envoyer = move |mode: &'static str| {
        let liste = separer(&destinataires.get_untracked());
        if liste.is_empty() {
            erreur_envoi.set(Some(
                "Ajoutez au moins une adresse de destinataire (la fiche du client n'a pas d'e-mail).".into(),
            ));
            crate::util::focus_id("envoi-destinataires".into());
            return;
        }
        let courriel = Courriel {
            destinataires: liste,
            objet: objet.get_untracked(),
            corps: corps.get_untracked(),
        };
        erreur_envoi.set(None);
        occupe.set(true);
        leptos::task::spawn_local(async move {
            match appeler::<Resultat>(
                "envoyer",
                serde_json::json!({"id": id, "courriel": courriel, "relance": relance, "mode": mode}),
            )
            .await
            {
                Ok(r) => {
                    let _ = retour.try_set(Some(r.message));
                    if let Some(f) = fait {
                        f.run(());
                    }
                }
                Err(m) => {
                    let _ = erreur_envoi.try_set(Some(m));
                }
            }
            let _ = occupe.try_set(false);
        });
    };

    let titre = Signal::derive(move || {
        if relance {
            "Relancer par e-mail"
        } else if prep.with(|p| p.as_ref().is_some_and(|p| p.pa.is_some())) {
            "Envoyer une copie par e-mail"
        } else {
            "Envoyer par e-mail"
        }
        .to_string()
    });
    view! {
        <Modal titre=titre on_fermer=fermer>
            <div on:keydown=move |e: web_sys::KeyboardEvent| {
                if mod_actif(&e) && e.key() == "Enter" && prep.with_untracked(|p| p.as_ref().is_some_and(|p| p.smtp))
                    && !occupe.get_untracked() && retour.get_untracked().is_none() {
                    e.prevent_default();
                    envoyer("smtp");
                }
            }>
            <Bandeau erreur reessayer=Callback::new(move |()| charger()) />
            {move || match (prep.get(), erreur.get()) {
                (None, None) => view! { <Squelette /> }.into_any(),
                (None, Some(_)) => view! {
                    <div class="dialogue-actions"><button class="btn" data-autofocus on:click=move |_| fermer.run(())>"Fermer"</button></div>
                }.into_any(),
                (Some(p), _) => {
                    let smtp = p.smtp;
                    view! {
                        {match p.pa.clone() {
                            Some(etat) => view! {
                                <section aria-labelledby="envoi-pa-titre" class="penalites">
                                    <h3 id="envoi-pa-titre">"Plateforme agréée"</h3>
                                    <p>
                                        <PastillePa etat=etat />" "
                                        {move || phrase_pa.get()}
                                    </p>
                                    {move || operation.get().map(|op| view! {
                                        <button class="btn" on:click=move |_| { rejouer(c, Some(op), "Dépôt relancé"); fermer.run(()); }>"Rejouer"</button>
                                    })}
                                    {move || c.pa.get().map(|c| view! { <p class="bandeau-info" role="note">{c.depot_conseille}</p> })}
                                </section>
                                <h3>"Copie par e-mail"</h3>
                            }.into_any(),
                            None => p.alerte.map(|a| view! {
                                <p class="bandeau-info" role="note">{a}" "
                                    {move || c.pa.get().is_some_and(|p| !p.config.configuree()).then(|| view! {
                                        <button class="lien" on:click=move |_| { fermer.run(()); c.aller(Route::Parametres(Section::Plateforme)); }>"Choisir une plateforme"</button>
                                    })}
                                </p>
                            }).into_any(),
                        }}
                        {p.penalites.map(|pen| view! { <PenalitesIndicatives penalites=pen fermer /> })}
                        <div class="champ">
                            <label for="envoi-destinataires">"Destinataires"</label>
                            <input id="envoi-destinataires" type="text" data-autofocus aria-describedby="envoi-dest-aide"
                                prop:value=move || destinataires.get() on:input=move |e| destinataires.set(valeur_evt(&e)) />
                            <div id="envoi-dest-aide" class="aide">"Séparez plusieurs adresses par une virgule."</div>
                        </div>
                        <div class="champ">
                            <label for="envoi-objet">"Objet"</label>
                            <input id="envoi-objet" type="text" prop:value=move || objet.get() on:input=move |e| objet.set(valeur_evt(&e)) />
                        </div>
                        <div class="champ">
                            <label for="envoi-corps">"Message"</label>
                            <textarea id="envoi-corps" rows="9" prop:value=move || corps.get() on:input=move |e| corps.set(valeur_evt(&e))></textarea>
                            <div class="aide">{texte_piece_jointe(smtp)}</div>
                        </div>
                        {(!smtp).then(|| view! {
                            <p class="doux">"Pour envoyer directement depuis Ristréo, configurez votre messagerie dans "
                                <button class="lien" on:click=move |_| { fermer.run(()); c.aller(Route::Parametres(Section::Messagerie)); }>"Paramètres, Messagerie"</button>"."</p>
                        })}
                        {move || erreur_envoi.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
                        {move || retour.get().map(|m| view! { <p class="succes-texte" role="status">{m}</p> })}
                        <div class="dialogue-actions">
                            <button class="btn" on:click=move |_| fermer.run(())>{move || if retour.get().is_some() { "Fermer" } else { "Annuler" }}</button>
                            <button class="btn" disabled=move || occupe.get() || retour.get().is_some() aria-describedby=relance.then_some("envoi-messagerie-aide") on:click=move |_| envoyer("messagerie")>"Ouvrir dans ma messagerie"</button>
                            {smtp.then(|| view! {
                                <button class="btn principal" disabled=move || occupe.get() || retour.get().is_some() on:click=move |_| envoyer("smtp")>
                                    {move || if occupe.get() { "Envoi en cours…" } else { "Envoyer" }}" "<kbd>"Ctrl+Entrée"</kbd>
                                </button>
                            })}
                        </div>
                        {relance.then(|| view! {
                            <p id="envoi-messagerie-aide" class="doux">"Ristréo ne peut pas vérifier l'envoi depuis votre messagerie : cette relance ne vaut pas mise en demeure."</p>
                        })}
                    }.into_any()
                }
            }}
            </div>
        </Modal>
    }
}

#[derive(Deserialize, Clone)]
struct LigneRelance {
    resume: ResumeDocument,
    echeance: Option<chrono::NaiveDate>,
    reste_du: Decimal,
    penalites: Penalites,
    relances: usize,
    derniere_relance: Option<String>,
}

#[component]
pub fn Relances() -> impl IntoView {
    let c = ctx();
    let liste = RwSignal::new(None::<Vec<LigneRelance>>);
    let erreur = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);
    let relancer = RwSignal::new(None::<Uuid>);
    Effect::new(move |_| {
        version.track();
        leptos::task::spawn_local(async move {
            match appeler::<Vec<LigneRelance>>("relances", serde_json::json!({})).await {
                Ok(l) => {
                    let _ = liste.try_set(Some(l));
                    let _ = erreur.try_set(None);
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    });
    view! {
        <TitreEcran titre="Relances" />
        <crate::composants::Intro phrase="Factures échues et non payées."
            detail="Factures validées dont l'échéance est dépassée et qui ne sont pas payées. Les pénalités affichées sont indicatives : elles ne sont jamais facturées automatiquement." />
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        {move || match liste.get() {
            None if erreur.get().is_none() => view! { <Squelette /> }.into_any(),
            None => ().into_any(),
            Some(l) if l.is_empty() => view! { <Vide texte="Aucune facture échue : rien à relancer." /> }.into_any(),
            Some(l) => view! {
                <div class="defile">
                <table class="liste">
                    <caption class="sr-only">"Factures échues"</caption>
                    <thead><tr>
                        <th scope="col">"Facture"</th><th scope="col">"Client"</th><th scope="col">"Échéance"</th>
                        <th scope="col" class="num">"Retard"</th><th scope="col" class="num">"Reste dû"</th>
                        <th scope="col">"Pénalités indicatives"</th><th scope="col">"Relances"</th><th scope="col"><span class="sr-only">"Action"</span></th>
                    </tr></thead>
                    <tbody>
                        {l.into_iter().map(|r| {
                            let id = r.resume.id;
                            let numero = r.resume.numero.clone().unwrap_or_default();
                            let p = r.penalites.clone();
                            view! {
                                <tr>
                                    <th scope="row"><button class="lien" on:click=move |_| c.aller(Route::Editeur(crate::etat::Source::Id(id)))>{numero.clone()}</button></th>
                                    <td>{r.resume.client_nom.clone().unwrap_or_default()}</td>
                                    <td>{r.echeance.map(date_fr).unwrap_or_default()}</td>
                                    <td class="num">{format!("{} j", p.jours)}</td>
                                    <td class="num">{euros(r.reste_du)}</td>
                                    <td>{match (p.montant, p.manque.clone()) {
                                        (Some(m), _) => view! { <span>{euros(m)}</span>{p.indemnite.map(|i| view! { <br /><span class="doux">{format!("+ indemnité {}", euros(i))}</span> })} }.into_any(),
                                        (None, Some(m)) => view! { <span class="doux">{m}" "<button class="lien" on:click=move |_| c.aller(Route::Regles(None))>"Règles"</button></span> }.into_any(),
                                        (None, None) => view! { <span class="doux">"Pas encore de pénalités"</span> }.into_any(),
                                    }}</td>
                                    <td>{if r.relances == 0 { "Aucune".to_string() } else {
                                        format!("{}{}", r.relances, r.derniere_relance.as_ref().and_then(|h| h.get(..10)).map(|j| format!(" (dernière le {})", j.split('-').rev().collect::<Vec<_>>().join("/"))).unwrap_or_default())
                                    }}</td>
                                    <td><button class="btn petit" aria-label=format!("Relancer la facture {numero}") on:click=move |_| relancer.set(Some(id))>"Relancer"</button></td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
                </div>
            }.into_any(),
        }}
        {move || relancer.get().map(|id| view! {
            <DialogueEnvoi id relance=true fermer=Callback::new(move |()| relancer.set(None))
                fait=Callback::new(move |()| version.update(|v| *v += 1)) />
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::texte_piece_jointe;

    #[test]
    fn sans_smtp_le_dialogue_ne_promet_pas_de_piece_jointe() {
        assert!(!texte_piece_jointe(false).contains("joint automatiquement"));
        assert!(texte_piece_jointe(false).contains("enregistré dans Documents"));
        assert!(texte_piece_jointe(true).contains("joint automatiquement"));
    }
}
