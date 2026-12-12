//! Sauvegarde, restauration et export complet (FACTURE §10, §11).

use leptos::prelude::*;
use serde::Deserialize;

use crate::api::appeler;
use crate::composants::{Bandeau, Modal, Squelette, TitreEcran, Vide};
use crate::ecrans::regles::date_longue;
use crate::etat::ctx;

#[derive(Clone, Deserialize)]
struct Sauvegarde {
    nom: String,
    octets: u64,
}

#[derive(Clone, Deserialize)]
struct EtatSauvegardes {
    dossier: String,
    garder_auto: usize,
    sauvegardes: Vec<Sauvegarde>,
}

#[derive(Clone, Deserialize)]
struct Export {
    dossier: String,
    documents: usize,
}

fn taille(octets: u64) -> String {
    if octets >= 1_048_576 {
        format!("{:.1} Mo", octets as f64 / 1_048_576.0).replace('.', ",")
    } else {
        format!("{} ko", octets.div_ceil(1024))
    }
}

/// Libellé lisible d'un fichier de sauvegarde ; le nom du fichier reste au survol.
/// Noms produits par `src-tauri` : `auto-AAAA-MM-JJ`, `AAAA-MM-JJ-HHMMSS` suivi ou non de
/// `-avant-restauration` ou `-avant-migration-vN`.
fn libelle_sauvegarde(nom: &str) -> String {
    use chrono::{NaiveDate, NaiveTime};
    let base = nom.strip_suffix(".sqlite3").unwrap_or(nom);
    if let Some(j) = base.strip_prefix("auto-")
        && let Ok(d) = NaiveDate::parse_from_str(j, "%Y-%m-%d")
    {
        return format!("Automatique — {}", date_longue(d));
    }
    let (Some(d), Some(h)) = (
        base.get(..10)
            .and_then(|j| NaiveDate::parse_from_str(j, "%Y-%m-%d").ok()),
        base.get(11..17)
            .and_then(|h| NaiveTime::parse_from_str(h, "%H%M%S").ok()),
    ) else {
        return nom.to_string();
    };
    let quand = format!("{} à {}", date_longue(d), h.format("%-H h %M"));
    let reste = base.get(17..).unwrap_or("");
    if reste.starts_with("-avant-migration") {
        format!("Avant une mise à jour de Ristréo — {quand}")
    } else if reste == "-avant-restauration" {
        format!("Avant une restauration — {quand}")
    } else if reste.is_empty() {
        format!("Manuelle — {quand}")
    } else {
        nom.to_string()
    }
}

#[component]
pub fn Sauvegardes() -> impl IntoView {
    let c = ctx();
    let etat = RwSignal::new(None::<EtatSauvegardes>);
    let erreur = RwSignal::new(None::<String>);
    // Échec d'une action (sauvegarder, exporter, vérifier, restaurer) : message sans « Réessayer ».
    let erreur_action = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);
    let occupe = RwSignal::new(false);
    let a_restaurer = RwSignal::new(None::<String>);

    Effect::new(move |_| {
        version.track();
        leptos::task::spawn_local(async move {
            match appeler::<EtatSauvegardes>("sauvegardes", serde_json::json!({})).await {
                Ok(e) => {
                    etat.set(Some(e));
                    erreur.set(None);
                }
                Err(m) => erreur.set(Some(m)),
            }
        });
    });

    let sauvegarder = move |_| {
        occupe.set(true);
        erreur_action.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<String>("sauvegarder", serde_json::json!({})).await {
                Ok(nom) => {
                    c.toast(format!("Sauvegarde « {nom} » créée."));
                    version.update(|v| *v += 1);
                }
                Err(m) => erreur_action.set(Some(m)),
            }
            occupe.set(false);
        });
    };
    let exporter = move |_| {
        occupe.set(true);
        erreur_action.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<Export>("exporter_tout", serde_json::json!({})).await {
                Ok(e) => c.toast(format!(
                    "{} document(s) exporté(s) dans {}.",
                    e.documents, e.dossier
                )),
                Err(m) => erreur_action.set(Some(m)),
            }
            occupe.set(false);
        });
    };
    let ouvrir_dossier = move |_| {
        leptos::task::spawn_local(async move {
            if let Err(m) = appeler::<()>("ouvrir_dossier_sauvegardes", serde_json::json!({})).await
            {
                erreur_action.set(Some(m));
            }
        });
    };
    let verifier = move |_| {
        occupe.set(true);
        erreur_action.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<usize>("verifier_journal", serde_json::json!({})).await {
                Ok(n) => c.toast(format!(
                    "Historique intact : {n} {}.",
                    if n > 1 {
                        "opérations vérifiées"
                    } else {
                        "opération vérifiée"
                    }
                )),
                Err(m) => erreur_action.set(Some(m)),
            }
            occupe.set(false);
        });
    };
    let confirmer_restauration = move |_| {
        let Some(nom) = a_restaurer.get_untracked() else {
            return;
        };
        occupe.set(true);
        erreur_action.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<usize>("restaurer", serde_json::json!({ "nom": nom })).await {
                Ok(n) => {
                    a_restaurer.set(None);
                    c.toast(format!(
                        "Sauvegarde restaurée ({n} entrée(s) du journal vérifiées). L'état précédent a été copié."
                    ));
                    version.update(|v| *v += 1);
                }
                Err(m) => {
                    a_restaurer.set(None);
                    erreur_action.set(Some(m));
                }
            }
            occupe.set(false);
        });
    };

    view! {
        <TitreEcran titre="Sauvegarde et export" sous=true>
            <button class="btn principal" disabled=move || occupe.get() on:click=sauvegarder>"Sauvegarder maintenant"</button>
            <button class="btn" disabled=move || occupe.get() on:click=exporter>"Exporter tout"</button>
            <button class="btn" disabled=move || occupe.get() on:click=verifier
                title="Contrôle que les factures et devis émis n'ont pas été modifiés depuis leur validation">"Vérifier que l'historique n'a pas été modifié"</button>
            <button class="btn" on:click=ouvrir_dossier>"Ouvrir le dossier"</button>
        </TitreEcran>
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        {move || erreur_action.get().map(|m| view! {
            <p class="bandeau-erreur" role="alert"><span>{m}</span>
                <button class="btn" on:click=move |_| erreur_action.set(None)>"Fermer"</button></p>
        })}
        <p class="doux">
            {move || etat.with(|e| match e {
                Some(e) => format!("Une sauvegarde automatique est faite chaque jour à l'ouverture (les {} dernières sont gardées). ", e.garder_auto),
                None => "Une sauvegarde automatique est faite chaque jour à l'ouverture. ".to_string(),
            })}
            "« Exporter tout » écrit dans Documents/Ristréo les PDF, XML, données et journal, lisibles sans Ristréo. "
            {move || {
                // Durée lue dans les règles datées (FACTURE §11), jamais écrite ici.
                let regles = ristreo_domaine::Regles::new(c.regles.get());
                match regles.entier("conservation.duree_ans", c.aujourdhui.get()) {
                    Ok(n) => format!("Les factures se conservent au moins {n} ans : aucune n'est jamais supprimée."),
                    Err(_) => "Aucune facture n'est jamais supprimée.".to_string(),
                }
            }}
        </p>
        {move || match etat.get() {
            None => erreur.get().is_none().then(|| view! { <Squelette /> }).into_any(),
            Some(e) => { let vide = e.sauvegardes.is_empty(); view! {
                <p class="aide">"Dossier des sauvegardes : " <code>{e.dossier.clone()}</code>
                    " — copiez-y un fichier de sauvegarde pour le restaurer."</p>
                {vide.then(|| view! {
                    <Vide texte="Aucune sauvegarde pour l'instant. La première est faite automatiquement à la prochaine ouverture." />
                })}
                <table class="liste" hidden=vide>
                    <caption class="sr-only">"Sauvegardes"</caption>
                    <thead><tr>
                        <th scope="col">"Sauvegarde"</th>
                        <th scope="col" class="num">"Taille"</th><th scope="col"><span class="sr-only">"Action"</span></th>
                    </tr></thead>
                    <tbody>
                        {e.sauvegardes.into_iter().map(|s| {
                            let nom = s.nom.clone();
                            view! {
                                <tr>
                                    <td title=s.nom.clone()>{libelle_sauvegarde(&s.nom)}</td>
                                    <td class="num">{taille(s.octets)}</td>
                                    <td><button class="btn" on:click=move |_| a_restaurer.set(Some(nom.clone()))>"Restaurer…"</button></td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
            }.into_any() }
        }}
        {move || a_restaurer.get().map(|nom| view! {
            <Modal titre="Restaurer cette sauvegarde ?" alerte=true on_fermer=Callback::new(move |()| a_restaurer.set(None))>
                <p>{format!("Le contenu actuel sera remplacé par « {nom} ». ")}
                   "Il est d'abord copié dans le dossier des sauvegardes. Les brouillons, clients et réglages modifiés "
                   "depuis cette sauvegarde seront perdus (ils restent dans la copie « avant-restauration »). "
                   "La restauration est refusée si la copie est altérée ou plus ancienne qu'un document déjà émis."</p>
                <div class="dialogue-actions">
                    <button class="btn" data-autofocus on:click=move |_| a_restaurer.set(None)>"Annuler"</button>
                    <button class="btn danger confirmer" disabled=move || occupe.get() on:click=confirmer_restauration>"Restaurer"</button>
                </div>
            </Modal>
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::libelle_sauvegarde;

    #[test]
    fn noms_de_fichier_en_clair() {
        assert_eq!(
            libelle_sauvegarde("auto-2026-12-11.sqlite3"),
            "Automatique — 11 décembre 2026"
        );
        assert_eq!(
            libelle_sauvegarde("2026-12-11-143000.sqlite3"),
            "Manuelle — 11 décembre 2026 à 14 h 30"
        );
        assert_eq!(
            libelle_sauvegarde("2026-12-11-143000-avant-restauration.sqlite3"),
            "Avant une restauration — 11 décembre 2026 à 14 h 30"
        );
        assert_eq!(
            libelle_sauvegarde("2026-12-01-090500-avant-migration-v12.sqlite3"),
            "Avant une mise à jour de Ristréo — 1er décembre 2026 à 9 h 05"
        );
        assert_eq!(libelle_sauvegarde("copie.sqlite3"), "copie.sqlite3");
    }

    #[test]
    fn noms_inattendus_et_suffixes_inconnus_gardes_tels_quels() {
        for nom in [
            "auto-2026-13-40.sqlite3",
            "2026-12-11-250000.sqlite3",
            "2026-12-11-143000-autre.sqlite3",
            "",
            "é",
        ] {
            assert_eq!(libelle_sauvegarde(nom), nom, "{nom}");
        }
        // Sans extension : même résultat.
        assert_eq!(
            libelle_sauvegarde("auto-2026-12-11"),
            "Automatique — 11 décembre 2026"
        );
    }
}
