//! Mise à jour de l'application (ADR 0007) : vérification au lancement, bandeau, section des
//! Paramètres. L'installation est toujours demandée par l'utilisateur, jamais silencieuse.

use leptos::prelude::*;
use serde::Deserialize;

use crate::api::appeler;
use crate::etat::{Ctx, Indicateur, ctx};
use crate::util::{dans, date_fr, focus_id};

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct MiseAJour {
    pub version: String,
    pub date: Option<String>,
    pub notes: String,
    pub installable: bool,
    pub administrateur: bool,
    pub page: String,
}

#[derive(Clone, Debug, Deserialize)]
struct EtatMisesAJour {
    version: String,
    au_lancement: bool,
}

/// Au lancement, en arrière-plan : hors ligne ou en échec, rien n'est affiché (journal côté Rust).
pub fn verifier_au_lancement(c: Ctx) {
    leptos::task::spawn_local(async move {
        let actif = appeler::<EtatMisesAJour>("etat_mises_a_jour", serde_json::json!({}))
            .await
            .is_ok_and(|e| e.au_lancement);
        if actif
            && let Ok(Some(m)) =
                appeler::<Option<MiseAJour>>("verifier_mise_a_jour", serde_json::json!({})).await
        {
            c.maj.set(Some(m));
        }
    });
}

/// Ramène le bandeau (après « Plus tard ») et y place le focus.
pub fn montrer(c: Ctx) {
    c.maj_plus_tard.set(false);
    dans(0, || focus_id("maj-titre".into()));
}

fn ouvrir(page: String) {
    leptos::task::spawn_local(async move {
        let _ = appeler::<()>("ouvrir_source", serde_json::json!({ "url": page })).await;
    });
}

/// Enregistre l'écran courant (brouillon ouvert), attend la fin de l'enregistrement, puis
/// installe ; l'application redémarre d'elle-même.
fn installer(c: Ctx, occupe: RwSignal<bool>, erreur: RwSignal<Option<String>>) {
    occupe.set(true);
    erreur.set(None);
    c.flush.update(|n| *n += 1);
    attendre_enregistrement(c, occupe, erreur, 50);
}

fn attendre_enregistrement(
    c: Ctx,
    occupe: RwSignal<bool>,
    erreur: RwSignal<Option<String>>,
    essais: u32,
) {
    dans(200, move || match c.indicateur.get_untracked() {
        Indicateur::EnCours if essais > 0 => attendre_enregistrement(c, occupe, erreur, essais - 1),
        Indicateur::EnCours | Indicateur::Echec(_) => {
            occupe.set(false);
            erreur.set(Some(
                "Le document ouvert n'a pas pu être enregistré : la mise à jour n'a pas été lancée. Réglez l'erreur d'enregistrement, puis réessayez.".into(),
            ));
        }
        _ => leptos::task::spawn_local(async move {
            let version = c.maj.get_untracked().map(|m| m.version).unwrap_or_default();
            if let Err(m) = appeler::<()>(
                "installer_mise_a_jour",
                serde_json::json!({ "version": version }),
            )
            .await
            {
                let _ = erreur.try_set(Some(m));
                let _ = occupe.try_set(false);
            }
        }),
    });
}

/// Bandeau « Mise à jour disponible », en tête de la zone principale.
#[component]
pub fn BandeauMiseAJour() -> impl IntoView {
    let c = ctx();
    let occupe = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    move || {
        let m = c.maj.get().filter(|_| !c.maj_plus_tard.get())?;
        let page = m.page.clone();
        // La date arrive au format AAAA-MM-JJ : affichée en JJ/MM/AAAA.
        let date = m
            .date
            .as_deref()
            .and_then(|d| d.parse::<chrono::NaiveDate>().ok());
        let titre = match date {
            Some(d) => format!(
                "Mise à jour disponible : Ristréo {}, publiée le {}",
                m.version,
                date_fr(d)
            ),
            None => format!("Mise à jour disponible : Ristréo {}", m.version),
        };
        Some(view! {
            <section class="bandeau-maj" aria-labelledby="maj-titre">
                <h2 id="maj-titre" tabindex="-1">{titre}</h2>
                // Texte brut : les notes viennent de latest.json, qui n'est pas signé.
                {(!m.notes.trim().is_empty()).then(|| view! {
                    // Focusable : la zone défile, elle doit pouvoir défiler au clavier.
                    <div class="maj-notes" tabindex="0" role="region" aria-label="Nouveautés de cette version">{m.notes.clone()}</div>
                })}
                {m.administrateur.then(|| view! {
                    <p class="aide">"Le mot de passe de votre ordinateur (administrateur) vous sera demandé pendant l'installation."</p>
                })}
                {(!m.installable).then(|| view! {
                    <p class="aide">"Sur cet ordinateur, Ristréo ne peut pas s'installer seul : « Télécharger » ouvre la page de la nouvelle version, d'où vous l'installerez comme la première fois. Vos documents et réglages sont conservés."</p>
                })}
                {move || erreur.get().map(|e| view! { <p class="erreur-champ" role="alert">{e}</p> })}
                <div class="actions">
                    {if m.installable {
                        view! {
                            <button class="btn principal" disabled=move || occupe.get() aria-busy=move || occupe.get().then_some("true")
                                on:click=move |_| installer(c, occupe, erreur)>
                                {move || if occupe.get() { "Téléchargement et installation…" } else { "Installer et redémarrer" }}
                            </button>
                        }.into_any()
                    } else {
                        view! {
                            <button class="btn principal" on:click=move |_| ouvrir(page.clone())>
                                "Télécharger"<span aria-hidden="true">" ↗"</span><span class="sr-only">" (ouvre le navigateur)"</span>
                            </button>
                        }.into_any()
                    }}
                    <button class="btn" disabled=move || occupe.get() on:click=move |_| { c.maj_plus_tard.set(true); dans(0, || focus_id("contenu".into())); }>"Plus tard"</button>
                </div>
            </section>
        })
    }
}

/// Section « Mises à jour » des Paramètres.
#[component]
pub fn SectionMisesAJour() -> impl IntoView {
    let c = ctx();
    let etat = RwSignal::new(None::<EtatMisesAJour>);
    let message = RwSignal::new(None::<(bool, String)>);
    let occupe = RwSignal::new(false);
    leptos::task::spawn_local(async move {
        match appeler::<EtatMisesAJour>("etat_mises_a_jour", serde_json::json!({})).await {
            Ok(e) => {
                let _ = etat.try_set(Some(e));
            }
            Err(m) => {
                let _ = message.try_set(Some((true, m)));
            }
        }
    });
    let regler = move |actif: bool| {
        leptos::task::spawn_local(async move {
            match appeler::<()>(
                "regler_mises_a_jour",
                serde_json::json!({ "auLancement": actif }),
            )
            .await
            {
                Ok(()) => {
                    let _ = etat.try_update(|e| {
                        if let Some(e) = e {
                            e.au_lancement = actif;
                        }
                    });
                }
                Err(m) => {
                    let _ = message.try_set(Some((true, m)));
                }
            }
        });
    };
    let rechercher = move |_| {
        occupe.set(true);
        message.set(None);
        leptos::task::spawn_local(async move {
            let r =
                appeler::<Option<MiseAJour>>("verifier_mise_a_jour", serde_json::json!({})).await;
            let _ = occupe.try_set(false);
            let texte = match r {
                Ok(None) => (false, "Ristréo est à jour.".to_string()),
                Ok(Some(m)) => {
                    let v = m.version.clone();
                    c.maj.set(Some(m));
                    montrer(c);
                    (
                        false,
                        format!(
                            "La version {v} est disponible : le bandeau en haut de l'écran permet de l'installer."
                        ),
                    )
                }
                Err(m) => (true, m),
            };
            let _ = message.try_set(Some(texte));
        });
    };
    view! {
        <section aria-labelledby="maj-section-titre">
            <h2 id="maj-section-titre" tabindex="-1">"Mises à jour"</h2>
            <p>"Version installée : "<strong>{move || etat.get().map_or_else(|| "…".to_string(), |e| e.version)}</strong></p>
            <div class="champ case"><label>
                <input type="checkbox" aria-describedby="maj-aide"
                    prop:checked=move || etat.get().is_some_and(|e| e.au_lancement)
                    disabled=move || etat.get().is_none()
                    on:change=move |e| regler(event_target_checked(&e)) />
                "Rechercher les mises à jour au lancement"
            </label></div>
            <p id="maj-aide" class="aide">
                "Ristréo consulte seulement la liste des nouvelles versions (publiée sur GitHub) : aucune donnée de votre entreprise n'est envoyée. Rien n'est installé sans votre accord. Les mises à jour apportent aussi les nouveaux taux et seuils légaux. Vos documents et réglages sont conservés, et une sauvegarde est faite automatiquement avant la mise à niveau."
            </p>
            <button class="btn" disabled=move || occupe.get() aria-busy=move || occupe.get().then_some("true") on:click=rechercher>
                {move || if occupe.get() { "Recherche…" } else { "Rechercher maintenant" }}
            </button>
            <div role="status">
                {move || message.get().map(|(erreur, m)| view! { <p class:erreur-champ=erreur>{m}</p> })}
            </div>
        </section>
    }
}
