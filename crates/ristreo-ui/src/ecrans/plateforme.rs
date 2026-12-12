//! Paramètres → Plateforme agréée : réglage, essai, oubli, file d'envoi.

use leptos::prelude::*;
use ristreo_domaine::{ConfigPa, EtatFile, Regles, Taille, ereporting_obligatoire};
use uuid::Uuid;

use crate::api::appeler;
use crate::composants::{Modal, Squelette};
use crate::ecrans::regles::{date_regle, depuis_ou_a_partir, ev_coche};
use crate::etat::{Route, Source, ctx};
use crate::pa::{LigneFile, charger_config, nature, rejouer, texte_file};
use crate::util::{mod_actif, pref_ecrire, valeur_evt, vide_en_none};

#[component]
pub fn Plateforme() -> impl IntoView {
    let c = ctx();
    let choix = RwSignal::new("aucune".to_string());
    let compte = RwSignal::new(String::new());
    let secret = RwSignal::new(String::new());
    let initialise = RwSignal::new(false);
    let occupe = RwSignal::new(false);
    let essai = RwSignal::new(false);
    let message = RwSignal::new(None::<(bool, String)>);
    let confirmation = RwSignal::new(false);
    let file = RwSignal::new(None::<Vec<LigneFile>>);
    let erreur_file = RwSignal::new(None::<String>);
    let rev = RwSignal::new(0u64);

    charger_config(c);
    // Calendrier de la réforme : dates des règles datées, verbe selon le jour (FACTURE §0).
    let calendrier = move || {
        let jour = c.aujourdhui.get();
        let suffixe = c.entreprise.with(|e| match e.as_ref().map(|e| e.taille) {
            Some(Taille::Eti | Taille::Ge) => "eti_ge",
            _ => "pme_micro",
        });
        c.regles.with(|r| {
            let reception = date_regle(r, "date.reception_electronique", jour)
                .map(|d| format!("Réception de vos factures fournisseurs : obligatoire {}.", depuis_ou_a_partir(d, jour)));
            let emission = date_regle(r, &format!("date.emission_electronique.{suffixe}"), jour)
                .map(|d| format!("Émission de vos factures en électronique : obligatoire {} pour votre entreprise.", depuis_ou_a_partir(d, jour)));
            [reception, emission].into_iter().flatten().collect::<Vec<_>>().join(" ")
        })
    };
    let ereporting_deja = move || {
        let jour = c.aujourdhui.get();
        c.entreprise.with(|e| {
            e.as_ref().is_some_and(|e| {
                ereporting_obligatoire(e, jour, &Regles::new(c.regles.get())).unwrap_or(true)
            })
        })
    };
    // Masquée seulement sans plateforme et sans rien en attente : un échec ne disparaît jamais.
    let montrer_file = move || {
        c.pa.get().is_some_and(|p| p.config.configuree())
            || file.with(|f| f.as_ref().is_some_and(|f| !f.is_empty()))
            || erreur_file.with(Option::is_some)
    };
    // Les champs reprennent le réglage enregistré, une seule fois par chargement.
    Effect::new(move |_| {
        if let Some(p) = c.pa.get()
            && !initialise.get_untracked()
        {
            choix.set(p.config.plateforme.clone());
            compte.set(p.config.identifiant_compte.clone().unwrap_or_default());
            initialise.set(true);
        }
    });
    Effect::new(move |_| {
        rev.track();
        c.tic.track();
        leptos::task::spawn_local(async move {
            match appeler::<Vec<LigneFile>>("file_pa", serde_json::json!({})).await {
                Ok(f) => {
                    let _ = file.try_set(Some(f));
                    let _ = erreur_file.try_set(None);
                }
                Err(m) => {
                    let _ = erreur_file.try_set(Some(m));
                }
            }
        });
    });

    let enregistrer = move || {
        let Some(actuel) = c.pa.get_untracked() else {
            return;
        };
        let config = ConfigPa {
            plateforme: choix.get_untracked(),
            identifiant_compte: vide_en_none(compte.get_untracked().trim().to_string()),
            environnement: actuel.config.environnement,
        };
        let s = vide_en_none(secret.get_untracked().trim().to_string());
        occupe.set(true);
        message.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<()>(
                "enregistrer_pa",
                serde_json::json!({"config": config, "secret": s}),
            )
            .await
            {
                Ok(()) => {
                    let _ = secret.try_set(String::new());
                    let _ = initialise.try_set(false);
                    charger_config(c);
                    c.actualiser();
                    c.toast("Plateforme enregistrée");
                }
                Err(m) => {
                    let _ = message.try_set(Some((false, m)));
                }
            }
            let _ = occupe.try_set(false);
        });
    };
    let tester = move |_| {
        essai.set(true);
        message.set(None);
        leptos::task::spawn_local(async move {
            let r = appeler::<String>("tester_pa", serde_json::json!({})).await;
            let _ = message.try_set(Some(match r {
                Ok(t) => (true, t),
                Err(m) => (false, m),
            }));
            let _ = essai.try_set(false);
        });
    };
    let oublier = move |_| {
        occupe.set(true);
        leptos::task::spawn_local(async move {
            match appeler::<()>("oublier_pa", serde_json::json!({})).await {
                Ok(()) => {
                    let _ = initialise.try_set(false);
                    let _ = secret.try_set(String::new());
                    let _ = message.try_set(None);
                    charger_config(c);
                    c.actualiser();
                    c.toast("Plateforme oubliée");
                }
                Err(m) => {
                    let _ = message.try_set(Some((false, m)));
                }
            }
            let _ = confirmation.try_set(false);
            let _ = occupe.try_set(false);
        });
    };
    let configuree = move || c.pa.get().is_some_and(|p| p.config.configuree());
    let simulee = move || choix.get() == "simulee";

    view! {
        <section aria-labelledby="plateforme-titre"
            on:keydown=move |e: web_sys::KeyboardEvent| {
                if mod_actif(&e) && e.key() == "Enter" && !occupe.get_untracked() {
                    e.prevent_default();
                    enregistrer();
                }
            }>
            <h2 id="plateforme-titre" tabindex="-1">"Plateforme agréée"</h2>
            <crate::composants::Intro phrase=Signal::derive(calendrier)
                detail="Ristréo dépose vos factures auprès d'une plateforme agréée, qui les transmet à vos clients et vous renvoie leurs statuts. Le secret d'accès est gardé dans le trousseau de votre système, jamais dans la base ni dans les sauvegardes." />
            {move || (!ereporting_deja()).then(|| view! {
                <label class="inline"><input type="checkbox" prop:checked=move || c.ereporting_tot.get()
                    on:change=move |ev| {
                        let oui = ev_coche(&ev);
                        c.ereporting_tot.set(oui);
                        pref_ecrire("ristreo.ereporting_tot", if oui { "oui" } else { "non" });
                    } />" Afficher E-reporting dans le menu dès maintenant"</label>
            })}
            {move || if c.pa.get().is_none() { view! { <Squelette /> }.into_any() } else {
                view! {
                    <fieldset class="choix-radio-groupe">
                        <legend>"Plateforme"</legend>
                        <div class="choix-radio">
                            <label><input type="radio" name="pa-choix" prop:checked=move || choix.get() == "aucune"
                                on:change=move |_| choix.set("aucune".into()) />"Aucune"</label>
                            <label><input type="radio" name="pa-choix" prop:checked=move || choix.get() == "simulee"
                                on:change=move |_| choix.set("simulee".into()) />"Simulée (essai, rien n'est transmis)"</label>
                        </div>
                    </fieldset>
                    {move || simulee().then(|| view! {
                        <div class="rangee">
                            <div class="champ"><label for="pa-compte">"Identifiant de compte (facultatif)"</label>
                                <input id="pa-compte" type="text" prop:value=move || compte.get() on:input=move |e| compte.set(valeur_evt(&e)) /></div>
                            <div class="champ"><label for="pa-secret">"Secret d'accès"</label>
                                <input id="pa-secret" type="password" autocomplete="off" aria-describedby="pa-secret-aide"
                                    prop:value=move || secret.get() on:input=move |e| secret.set(valeur_evt(&e)) />
                                <div id="pa-secret-aide" class="aide">
                                    {move || if c.pa.get().is_some_and(|p| p.secret) {
                                        "Un secret est enregistré dans le trousseau de l'ordinateur. Laissez vide pour le garder."
                                    } else {
                                        "Aucun secret enregistré. Il sera gardé dans le trousseau de l'ordinateur."
                                    }}
                                </div>
                            </div>
                        </div>
                    })}
                    {move || message.get().map(|(ok, m)| view! {
                        <p class=if ok { "succes-texte" } else { "erreur-champ" } role=if ok { "status" } else { "alert" }>{m}</p>
                    })}
                    <div class="dialogue-actions gauche">
                        <button class="btn principal" disabled=move || occupe.get() on:click=move |_| enregistrer()>
                            {move || if occupe.get() { "Enregistrement…" } else { "Enregistrer" }}" "<kbd>"Ctrl+Entrée"</kbd>
                        </button>
                        <button class="btn" disabled=move || essai.get() || occupe.get() || !configuree() on:click=tester
                            title="Essaie la plateforme enregistrée : enregistrez d'abord vos changements">
                            {move || if essai.get() { "Essai en cours…" } else { "Tester" }}
                        </button>
                        {move || configuree().then(|| view! {
                            <button class="btn danger" on:click=move |_| confirmation.set(true)>"Oublier"</button>
                        })}
                    </div>
                }.into_any()
            }}
            {move || montrer_file().then(|| view! {
            <h3 class="regles-groupe">"Transmissions en attente ou en échec"</h3>
            <div class="dialogue-actions gauche">
                <button class="btn" on:click=move |_| rejouer(c, None, "Envois relancés")>"Relancer maintenant"</button>
                <button class="btn" on:click=move |_| {
                    leptos::task::spawn_local(async move {
                        match appeler::<()>("actualiser_pa", serde_json::json!({})).await {
                            Ok(()) => c.toast("Actualisation demandée à la plateforme."),
                            Err(m) => c.toast(m),
                        }
                        crate::util::dans(2000, move || rev.update(|n| *n += 1));
                    });
                }>"Actualiser les statuts"</button>
            </div>
            {move || erreur_file.get().map(|m| view! {
                <div class="bandeau-erreur" role="alert"><span>{m}</span>
                    <button class="btn" on:click=move |_| rev.update(|n| *n += 1)>"Réessayer"</button></div>
            })}
            {move || match file.get() {
                None if erreur_file.get().is_none() => view! { <Squelette /> }.into_any(),
                None => ().into_any(),
                Some(f) if f.is_empty() => view! { <p class="doux">"Rien en attente : tout a été transmis."</p> }.into_any(),
                Some(f) => view! {
                    <div class="defile">
                    <table class="liste fixe">
                        <caption class="sr-only">"File d'envoi"</caption>
                        <thead><tr><th scope="col">"Document"</th><th scope="col">"Nature"</th><th scope="col">"État"</th>
                            <th scope="col" class="num">"Tentatives"</th><th scope="col"><span class="sr-only">"Action"</span></th></tr></thead>
                        <tbody>
                            {f.into_iter().map(|l| {
                                let doc = l.document_id;
                                let numero = l.numero.clone();
                                let definitif = matches!(l.etat, EtatFile::EnEchec { definitif: true, .. });
                                let op: Uuid = l.operation_id;
                                view! {
                                    <tr>
                                        <td>{match (doc, numero) {
                                            (Some(id), n) => view! {
                                                <button class="lien" on:click=move |_| c.aller(Route::Editeur(Source::Id(id)))>
                                                    {n.unwrap_or_else(|| "Document".into())}
                                                </button>
                                            }.into_any(),
                                            (None, _) => view! { <span class="doux">"—"</span> }.into_any(),
                                        }}</td>
                                        <td>{nature(&l.genre)}</td>
                                        <td>{texte_file(&l.etat)}{match &l.etat { EtatFile::EnEchec { message, .. } => format!(" : {message}"), _ => String::new() }}</td>
                                        <td class="num">{l.tentatives}</td>
                                        <td>{definitif.then(|| view! {
                                            <button class="btn petit" on:click=move |_| { rejouer(c, Some(op), "Dépôt relancé"); rev.update(|n| *n += 1); }>"Rejouer"</button>
                                        })}</td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                    </div>
                }.into_any(),
            }}
            })}
        </section>
        {move || confirmation.get().then(|| view! {
            <Modal titre="Oublier la plateforme ?" alerte=true on_fermer=Callback::new(move |()| confirmation.set(false))>
                <p>"Le secret est supprimé du trousseau et plus rien n'est transmis. Les factures déjà déposées ne changent pas."</p>
                <div class="dialogue-actions">
                    <button class="btn" on:click=move |_| confirmation.set(false)>"Annuler"</button>
                    <button class="btn danger confirmer" disabled=move || occupe.get() on:click=oublier>"Oublier"</button>
                </div>
            </Modal>
        })}
    }
}
