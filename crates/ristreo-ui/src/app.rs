//! Structure générale : barre latérale, zone principale, raccourcis globaux, aide.

use chrono::NaiveDate;
use leptos::prelude::*;
use ristreo_domaine::{Entreprise, Regle, TypeDocument};
use serde::Deserialize;

use crate::api::appeler;
use crate::composants::{Bandeau, IndicateurSauvegarde, Modal, Squelette, Toasts};
use crate::ecrans;
use crate::etat::{
    Commande, Ctx, Route, Section, Source, appliquer_preferences, ctx, entrees_navigation,
    meme_ecran,
};
use crate::palette::Palette;
use crate::util::{document_html, en_saisie, focus_sel, mod_actif, pref_ecrire};

#[derive(Deserialize)]
struct EtatInitial {
    entreprise: Option<Entreprise>,
    aujourdhui: NaiveDate,
}

fn charger(c: Ctx, pret: RwSignal<bool>, erreur: RwSignal<Option<String>>) {
    leptos::task::spawn_local(async move {
        match appeler::<EtatInitial>("etat_initial", serde_json::json!({})).await {
            Ok(e) => {
                c.aujourdhui.set(e.aujourdhui);
                if e.entreprise.is_none() {
                    c.route.set(Route::Assistant);
                }
                c.entreprise.set(e.entreprise);
                if let Ok(r) = appeler::<Vec<Regle>>("regles", serde_json::json!({})).await {
                    c.regles.set(r);
                }
                pret.set(true);
                crate::mise_a_jour::verifier_au_lancement(c);
            }
            Err(m) => erreur.set(Some(m)),
        }
    });
}

fn modale_ouverte() -> bool {
    document_html().is_some_and(|d| d.query_selector(".voile").ok().flatten().is_some())
}

fn raccourcis_globaux(c: Ctx, ev: web_sys::KeyboardEvent) {
    let touche = ev.key();
    let ctrl = mod_actif(&ev);
    if ctrl && touche.eq_ignore_ascii_case("k") {
        ev.prevent_default();
        c.palette.update(|p| *p = !*p);
        return;
    }
    if modale_ouverte() || matches!(c.route.get_untracked(), Route::Assistant) {
        return;
    }
    let dans_editeur = c.editeur.get_untracked().is_some();
    if ctrl && touche.eq_ignore_ascii_case("n") {
        ev.prevent_default();
        let t = if ev.shift_key() {
            TypeDocument::Facture
        } else {
            TypeDocument::Devis
        };
        let client = c
            .client_fiche
            .get_untracked()
            .filter(|_| matches!(c.route.get_untracked(), Route::Clients(_)))
            .map(Box::new);
        c.aller(Route::Editeur(Source::Nouveau(t, client)));
    } else if ctrl && touche.len() == 1 && ("1"..="9").contains(&touche.as_str()) {
        ev.prevent_default();
        let i = touche.parse::<usize>().unwrap_or(1) - 1;
        if let Some((_, r, _)) = entrees_navigation().into_iter().nth(i) {
            c.aller(r);
        }
    } else if ctrl && touche.eq_ignore_ascii_case("b") {
        ev.prevent_default();
        c.replie.update(|r| *r = !*r);
        pref_ecrire(
            "ristreo.replie",
            if c.replie.get_untracked() {
                "oui"
            } else {
                "non"
            },
        );
    } else if ev.alt_key() && touche.eq_ignore_ascii_case("n") && !dans_editeur {
        ev.prevent_default();
        c.aller(Route::Clients(Some(None)));
    } else if dans_editeur && ctrl {
        let cmd = match touche.to_lowercase().as_str() {
            "enter" => Some(Commande::Valider),
            "e" => Some(Commande::Exporter),
            "m" if ev.shift_key() => Some(Commande::EnvoyerEmail),
            "d" => Some(Commande::Dupliquer),
            "p" if ev.shift_key() => Some(Commande::BasculerApercu),
            _ => None,
        };
        if let Some(cmd) = cmd {
            ev.prevent_default();
            c.commander(cmd);
        }
    } else if !ctrl && !ev.alt_key() && !en_saisie() {
        if touche == "/" {
            ev.prevent_default();
            focus_sel("[data-recherche]");
        } else if touche == "?" {
            ev.prevent_default();
            c.aide.set(true);
        }
    }
}

#[component]
pub fn App() -> impl IntoView {
    let c = Ctx::nouveau();
    provide_context(c);
    appliquer_preferences(c);
    let pret = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    charger(c, pret, erreur);
    let _ = window_event_listener(leptos::ev::keydown, move |ev| raccourcis_globaux(c, ev));
    // La pompe d'envoi n'émet pas d'événement : on recharge au retour dans la fenêtre.
    let _ = window_event_listener(leptos::ev::focus, move |_| c.actualiser());
    Effect::new(move |_| {
        c.tic.track();
        c.route.track();
        if pret.get() {
            crate::pa::charger_indicateurs(c);
        }
    });

    view! {
        <a class="lien-evitement" href="#contenu">"Aller au contenu"</a>
        {move || if pret.get() {
            view! { <Coque /> }.into_any()
        } else {
            view! {
                <main class="amorce">
                    <Bandeau erreur reessayer=Callback::new(move |()| charger(c, pret, erreur)) />
                    {move || erreur.get().is_none().then(|| view! { <Squelette /> })}
                </main>
            }.into_any()
        }}
        <Toasts />
        {move || c.palette.get().then(|| view! { <Palette /> })}
        {move || c.aide.get().then(|| view! { <Aide /> })}
    }
}

#[component]
fn Coque() -> impl IntoView {
    let c = ctx();
    let assistant = move || matches!(c.route.get(), Route::Assistant);
    view! {
        <div class="app" class:replie=move || c.replie.get() class:assistant=assistant>
            {move || (!assistant()).then(|| view! { <Navigation /> })}
            <div class="principal">
                <div class="barre-haute">
                    <BandeauSimulee />
                    <IndicateurSauvegarde />
                    <button class="btn" aria-keyshortcuts="Control+K" on:click=move |_| c.palette.set(true)>
                        "Commandes " <kbd>"Ctrl+K"</kbd>
                    </button>
                </div>
                <main id="contenu" class="contenu" tabindex="-1">
                    <crate::mise_a_jour::BandeauMiseAJour />
                    {move || match c.route.get() {
                        Route::Assistant => view! { <ecrans::profil::Assistant /> }.into_any(),
                        Route::Documents => view! { <ecrans::documents::Documents /> }.into_any(),
                        Route::Editeur(s) => view! { <ecrans::editeur::Editeur source=s /> }.into_any(),
                        Route::Clients(o) => view! { <ecrans::clients::Clients ouvrir=o /> }.into_any(),
                        Route::Carte => view! { <ecrans::carte::Carte /> }.into_any(),
                        Route::Melanges => view! { <ecrans::melanges::Melanges /> }.into_any(),
                        Route::Regles(o) => view! { <ecrans::regles::Regles ouvrir=o /> }.into_any(),
                        Route::Parametres(s) => view! { <ecrans::parametres::Parametres section=s /> }.into_any(),
                        Route::Relances => view! { <ecrans::envoi::Relances /> }.into_any(),
                        Route::Recues => view! { <ecrans::recues::Recues /> }.into_any(),
                        Route::Ereporting => view! { <ecrans::ereporting::Ereporting /> }.into_any(),
                    }}
                </main>
            </div>
        </div>
    }
}

#[component]
fn Navigation() -> impl IntoView {
    let c = ctx();
    view! {
        <nav class="lateral" aria-label="Navigation principale">
            <div class="logo">
                <img class="logo-large logo-clair" src="ristreo-horizontal-principal-transparent.svg" alt="Ristréo" />
                <img class="logo-large logo-sombre" src="ristreo-horizontal-blanc-transparent.svg" alt="" />
                <img class="logo-petit logo-clair" src="ristreo-symbole-principal.svg" alt="Ristréo" />
                <img class="logo-petit logo-sombre" src="ristreo-symbole-blanc.svg" alt="" />
            </div>
            <ul>
                {entrees_navigation().into_iter().enumerate().map(|(i, (nom, route, touche))| {
                    let r2 = route.clone();
                    let r3 = route.clone();
                    let genre = match route {
                        Route::Relances => 1u8,
                        Route::Recues => 2,
                        Route::Regles(_) => 3,
                        _ => 0,
                    };
                    // Badge : nombre dans le nom accessible, pastille visuelle masquée aux lecteurs d'écran.
                    let badge = move || match genre {
                        1 => c.echues.get(),
                        2 => c.a_traiter.get(),
                        3 => c.renouveler.with(|r| r.len()),
                        _ => 0,
                    };
                    let nom_acc = move || {
                        let n = badge();
                        match (nom, n) {
                            (_, 0) => nom.to_string(),
                            ("Relances", n) => format!("{nom}, {n} {}", if n > 1 { "factures échues" } else { "facture échue" }),
                            ("Factures reçues", n) => format!("{nom}, {n} à traiter"),
                            (_, _) => format!("{nom}, règles à renouveler"),
                        }
                    };
                    view! {
                        <li class:separe=move || i == 3 || i == 6>
                            <button class="nav-entree" title=format!("{nom} (Ctrl+{touche})")
                                aria-keyshortcuts=format!("Control+{touche}")
                                aria-label=nom_acc
                                aria-current=move || {
                                    let actif = c.route.with(|cur| meme_ecran(cur, &r2)
                                        || (matches!(r2, Route::Documents) && matches!(cur, Route::Editeur(_))));
                                    actif.then_some("page")
                                }
                                on:click=move |_| c.aller(r3.clone())>
                                <span class="nav-nom" aria-hidden="true">{nom}</span>
                                {move || (badge() > 0).then(|| view! {
                                    <span class="nav-badge" aria-hidden="true">
                                        {move || if matches!(nom, "Règles") { "!".to_string() } else { badge().to_string() }}
                                    </span>
                                })}
                                <kbd class="nav-touche" aria-hidden="true">{format!("Ctrl+{touche}")}</kbd>
                            </button>
                        </li>
                    }
                }).collect_view()}
            </ul>
        </nav>
    }
}

/// Bande permanente et non masquable tant que la plateforme est simulée : rien n'est transmis.
#[component]
fn BandeauSimulee() -> impl IntoView {
    let c = ctx();
    view! {
        {move || c.pa.get().filter(|p| p.simulee()).map(|p| view! {
            <p class="bandeau-simulee" role="note">
                <span>{p.alerte_simulee}</span>" "
                <button class="lien" on:click=move |_| c.aller(Route::Parametres(Section::Plateforme))>"Paramètres"</button>
            </p>
        })}
    }
}

#[component]
fn Aide() -> impl IntoView {
    let c = ctx();
    let lignes = [
        ("Ctrl+K", "Palette de commandes"),
        ("Ctrl+N / Ctrl+Maj+N", "Nouveau devis / nouvelle facture"),
        ("Alt+N", "Nouveau client"),
        (
            "Ctrl+1 … Ctrl+9",
            "Documents, Relances, Factures reçues, Clients, Carte, Mélanges, E-reporting, Règles, Paramètres",
        ),
        ("/", "Aller à la recherche de l'écran"),
        ("Ctrl+B", "Replier la barre latérale"),
        ("Échap", "Fermer le panneau, la liste ou le dialogue ouvert"),
        ("Ctrl+Entrée", "Valider le devis ou la facture"),
        ("Ctrl+E", "Télécharger le PDF"),
        ("Ctrl+Maj+M", "Envoyer le document émis par e-mail"),
        ("Ctrl+D", "Dupliquer le document"),
        ("Ctrl+Maj+P", "Aperçu / formulaire (fenêtre étroite)"),
        (
            "Entrée dans une ligne",
            "Ligne suivante ; Alt+↑ / Alt+↓ déplace la ligne, Ctrl+Suppr la supprime",
        ),
        ("Alt+S / Alt+T", "Insérer une section / un texte libre"),
    ];
    view! {
        <Modal titre="Raccourcis clavier" on_fermer=Callback::new(move |()| c.aide.set(false))>
            <table class="aide-raccourcis">
                <tbody>
                    {lignes.into_iter().map(|(k, d)| view! { <tr><th scope="row"><kbd>{k}</kbd></th><td>{d}</td></tr> }).collect_view()}
                </tbody>
            </table>
            <div class="dialogue-actions">
                <button class="btn principal confirmer" data-autofocus on:click=move |_| c.aide.set(false)>"Fermer"</button>
            </div>
        </Modal>
    }
}
