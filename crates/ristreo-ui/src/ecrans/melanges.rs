//! Mélanges : modèles réutilisables de lignes et de conditions.

use leptos::prelude::*;
use ristreo_domaine::{Acompte, Melange, QualificationAcompte, Unite};

use crate::api::appeler;
use crate::composants::{Bandeau, Champ, Modal, Squelette, TitreEcran, Vide};
use crate::ecrans::grille::{Grille, GrilleVue};
use crate::etat::{Modif, autosave, ctx};
use crate::util::{dans, decimal, focus_id, saisie, valeur_evt, vide_en_none};

#[component]
pub fn Melanges() -> impl IntoView {
    let c = ctx();
    let liste = RwSignal::new(None::<Vec<Melange>>);
    let erreur = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);
    let courant = RwSignal::new(Melange::default());
    let ouvert = RwSignal::new(false);
    let grille = Grille::nouvelle();
    let pct = RwSignal::new(String::new());
    let qual = RwSignal::new(String::new());
    let validite = RwSignal::new(String::new());
    let erreur_nom = RwSignal::new(None::<String>);
    let unites = RwSignal::new(Vec::<Unite>::new());
    let a_supprimer = RwSignal::new(false);
    let modif = RwSignal::new(0u64);
    provide_context(Modif(modif));
    let notifier = Callback::new(move |()| modif.update(|n| *n += 1));

    let charger = move || {
        leptos::task::spawn_local(async move {
            let u = appeler::<Vec<Unite>>("unites", serde_json::json!({}))
                .await
                .unwrap_or_default();
            let _ = unites.try_set(u);
            match appeler::<Vec<Melange>>("melanges", serde_json::json!({})).await {
                Ok(l) => {
                    let _ = liste.try_set(Some(l));
                    let _ = erreur.try_set(None);
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    Effect::new(move |_| {
        version.track();
        charger();
    });

    let afficher = move |m: Melange| {
        pct.set(
            m.acompte
                .as_ref()
                .map(|a| saisie(a.pourcentage))
                .unwrap_or_default(),
        );
        qual.set(
            match m.acompte.as_ref().map(|a| a.qualification) {
                Some(QualificationAcompte::Acompte) => "acompte",
                Some(QualificationAcompte::Arrhes) => "arrhes",
                None => "",
            }
            .into(),
        );
        validite.set(m.validite_jours.map(|j| j.to_string()).unwrap_or_default());
        grille.charger(m.lignes.clone());
        erreur_nom.set(None);
        courant.set(m);
        ouvert.set(true);
        focus_id("melange-nom".into());
    };
    let ouvrir = move |m: Melange| {
        c.flush.update(|n| *n += 1);
        dans(0, move || afficher(m));
    };

    autosave(c, modif, move || async move {
        let mut m = courant.get_untracked();
        if m.nom.trim().is_empty() {
            erreur_nom.set(Some("Le Mélange doit avoir un nom.".into()));
            return Ok(());
        }
        erreur_nom.set(None);
        m.lignes = grille.lignes();
        m.validite_jours = validite.get_untracked().trim().parse().ok();
        m.acompte = match (decimal(&pct.get_untracked()), qual.get_untracked().as_str()) {
            (Some(p), "acompte") => Some(Acompte {
                pourcentage: p,
                qualification: QualificationAcompte::Acompte,
            }),
            (Some(p), "arrhes") => Some(Acompte {
                pourcentage: p,
                qualification: QualificationAcompte::Arrhes,
            }),
            _ => None,
        };
        let r: Melange = appeler("enregistrer_melange", serde_json::json!({"melange": m})).await?;
        let _ = courant.try_update(|x| x.id = r.id);
        let _ = version.try_update(|v| *v += 1);
        Ok(())
    });

    let supprimer = move |_| {
        let id = courant.get_untracked().id;
        a_supprimer.set(false);
        leptos::task::spawn_local(async move {
            if !id.is_nil()
                && let Err(m) =
                    appeler::<()>("supprimer_melange", serde_json::json!({"id": id})).await
            {
                let _ = erreur.try_set(Some(m));
                return;
            }
            let _ = ouvert.try_set(false);
            let _ = version.try_update(|v| *v += 1);
        });
    };

    view! {
        <TitreEcran titre="Mélanges">
            <button class="btn principal" on:click=move |_| ouvrir(Melange::default())>"Nouveau Mélange"</button>
        </TitreEcran>
        <p class="doux">"Mélange : modèle réutilisable de lignes et conditions. Appliquer un Mélange copie son contenu dans le document. Modifier le document ne change pas le Mélange."</p>
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        <div class="deux-col">
            <div>
                {move || match liste.get() {
                    None if erreur.get().is_none() => view! { <Squelette /> }.into_any(),
                    None => ().into_any(),
                    Some(l) if l.is_empty() => view! {
                        <Vide texte="Aucun Mélange. Créez-en un ici ou depuis un devis : palette → Enregistrer comme Mélange."
                            action="Nouveau Mélange" sur_action=Callback::new(move |()| ouvrir(Melange::default())) />
                    }.into_any(),
                    Some(l) => view! {
                        <ul class="liste-lat" aria-label="Mélanges">
                            {l.into_iter().map(|m| {
                                let (id, nom, n) = (m.id, m.nom.clone(), m.lignes.len());
                                view! { <li><button aria-current=move || (ouvert.get() && courant.with(|x| x.id == id)).then_some("true")
                                    on:click=move |_| ouvrir(m.clone())>
                                    <span>{nom}</span><span class="doux">{format!("{n} lignes")}</span></button></li> }
                            }).collect_view()}
                        </ul>
                    }.into_any(),
                }}
            </div>
            <div class="fiche">
                {move || if !ouvert.get() {
                    view! { <p class="doux">"Choisissez un Mélange, ou créez-en un."</p> }.into_any()
                } else {
                    view! {
                        <Champ label="Nom du Mélange" etat=courant id="melange-nom" requis=true
                            lire=|m: &Melange| m.nom.clone() ecrire=|m: &mut Melange, v: String| m.nom = v
                            erreur=Signal::derive(move || erreur_nom.get()) />
                        <h3>"Lignes"</h3>
                        <GrilleVue grille lecture_seule=false franchise=Signal::derive(move || c.en_franchise())
                            taux=Signal::derive(move || c.taux_tva()) unites=unites modif=notifier prefixe="mel" />
                        <Champ label="Conditions" etat=courant multiligne=true
                            lire=|m: &Melange| m.conditions.clone().unwrap_or_default()
                            ecrire=|m: &mut Melange, v: String| m.conditions = vide_en_none(v) />
                        <div class="rangee">
                            <div class="champ">
                                <label for="mel-pct">"Acompte (%)"</label>
                                <input id="mel-pct" class="num" inputmode="decimal" prop:value=move || pct.get()
                                    on:input=move |ev| { pct.set(valeur_evt(&ev)); notifier.run(()); } />
                            </div>
                            <fieldset class="choix-radio">
                                <legend class="sr-only">"Acompte ou arrhes"</legend>
                                <label><input type="radio" name="mel-qual" prop:checked=move || qual.get() == "acompte"
                                    on:change=move |_| { qual.set("acompte".into()); notifier.run(()); } />"Acompte"</label>
                                <label><input type="radio" name="mel-qual" prop:checked=move || qual.get() == "arrhes"
                                    on:change=move |_| { qual.set("arrhes".into()); notifier.run(()); } />"Arrhes"</label>
                            </fieldset>
                            <div class="champ">
                                <label for="mel-validite">"Durée de validité (jours)"</label>
                                <input id="mel-validite" class="num" inputmode="numeric" prop:value=move || validite.get()
                                    on:input=move |ev| { validite.set(valeur_evt(&ev)); notifier.run(()); } />
                            </div>
                        </div>
                        {move || (!pct.get().trim().is_empty() && qual.get().is_empty()).then(|| view! {
                            <p class="erreur-champ" role="alert">"Choisissez Acompte ou Arrhes : l'acompte n'est pas enregistré sans ce choix."</p>
                        })}
                        <p><button class="btn danger" on:click=move |_| a_supprimer.set(true)>"Supprimer ce Mélange"</button></p>
                    }.into_any()
                }}
            </div>
        </div>
        {move || a_supprimer.get().then(|| view! {
            <Modal titre="Supprimer ce Mélange ?" alerte=true on_fermer=Callback::new(move |()| a_supprimer.set(false))>
                <p>"Les documents déjà faits ne changent pas."</p>
                <div class="dialogue-actions">
                    <button class="btn" data-autofocus on:click=move |_| a_supprimer.set(false)>"Annuler"</button>
                    <button class="btn danger confirmer" on:click=supprimer>"Supprimer"</button>
                </div>
            </Modal>
        })}
    }
}
