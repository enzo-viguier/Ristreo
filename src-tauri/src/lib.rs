//! Application Tauri de Ristréo : état, commandes et câblage.

mod commandes;
mod email;
mod envoi;
mod facturation;
mod mise_a_jour;
mod pa;
mod plateforme;
mod recherche;
mod sauvegarde;

use std::sync::Mutex;

use ristreo_stockage::Base;
use tauri::Manager;

/// Base unique ; le verrou n'est tenu que le temps des lectures et écritures.
pub struct Etat {
    pub base: Mutex<Base>,
    /// Transmission à la plateforme agréée, hors des fils de l'interface (J4).
    pub pompe: pa::pompe::Pompe,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dossier = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dossier)?;
            // Copie avant migration (ADR 0007 §3) : hors de la rotation des copies `auto-*`.
            let sauvegardes = sauvegarde::dossier(app.handle());
            let base = Base::ouvrir_avec_copie(&dossier.join("ristreo.sqlite3"), |v| {
                let nom = format!(
                    "{}-avant-migration-v{v}.sqlite3",
                    chrono::Local::now().format("%Y-%m-%d-%H%M%S")
                );
                match &sauvegardes {
                    Ok(d) => d.join(nom),
                    Err(_) => dossier.join(nom),
                }
            })
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            tracing::info!("base ouverte dans {}", dossier.display());
            // Une copie automatique par jour d'ouverture, hors du fil de lancement et sur une
            // seconde connexion (base en WAL) : la fenêtre n'attend pas, l'état n'est pas
            // verrouillé. Un échec n'empêche pas de travailler.
            match sauvegardes {
                Ok(d) => {
                    let chemin = dossier.join("ristreo.sqlite3");
                    tauri::async_runtime::spawn_blocking(move || {
                        let resultat =
                            Base::ouvrir(&chemin)
                                .map_err(|e| e.to_string())
                                .and_then(|b| {
                                    sauvegarde::sauvegarde_automatique(
                                        &b,
                                        &d,
                                        commandes::aujourdhui(),
                                    )
                                });
                        if let Err(e) = resultat {
                            tracing::warn!("sauvegarde automatique impossible : {e}");
                        }
                    });
                }
                Err(e) => tracing::warn!("dossier des sauvegardes indisponible : {e}"),
            }
            app.manage(Etat {
                base: Mutex::new(base),
                pompe: pa::pompe::Pompe::default(),
            });
            // Réveil au démarrage puis périodique de la pompe (reprise après coupure).
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    pa::pompe::reveiller(&handle, false);
                    std::thread::sleep(pa::pompe::PERIODE);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commandes::etat_initial,
            commandes::lire_entreprise,
            commandes::enregistrer_entreprise,
            commandes::enregistrer_logo,
            commandes::a_un_logo,
            commandes::rechercher_entreprise,
            commandes::chercher_clients,
            commandes::enregistrer_client,
            commandes::chercher_articles,
            commandes::enregistrer_article,
            commandes::supprimer_article,
            commandes::unites,
            commandes::ajouter_unite,
            commandes::melanges,
            commandes::enregistrer_melange,
            commandes::supprimer_melange,
            commandes::appliquer_melange,
            commandes::melange_depuis_document,
            commandes::nouveau_document,
            commandes::ouvrir_source,
            commandes::lire_document,
            commandes::documents,
            commandes::enregistrer_brouillon,
            commandes::supprimer_brouillon,
            commandes::controler_document,
            commandes::apercu,
            commandes::emettre,
            commandes::changer_statut,
            commandes::envoye_le,
            commandes::marquer_envoye,
            commandes::dupliquer,
            commandes::nouvelle_version,
            commandes::facturer_devis,
            commandes::exporter_pdf,
            commandes::regles,
            commandes::ajouter_regle,
            commandes::series,
            commandes::definir_premier_numero,
            commandes::verifier_journal,
            facturation::creer_avoir,
            facturation::facturer,
            facturation::creer_avenant,
            facturation::factures_liees,
            facturation::suivi_franchise_annee,
            sauvegarde::sauvegardes,
            sauvegarde::ouvrir_dossier_sauvegardes,
            sauvegarde::sauvegarder,
            sauvegarde::restaurer,
            sauvegarde::exporter_tout,
            envoi::themes,
            envoi::accepter_devis,
            envoi::config_smtp,
            envoi::enregistrer_smtp,
            envoi::tester_smtp,
            envoi::oublier_smtp,
            envoi::preparer_envoi,
            envoi::envoyer,
            envoi::relances,
            envoi::exporter_clients,
            envoi::analyser_import_clients,
            envoi::importer_clients,
            plateforme::config_pa,
            plateforme::enregistrer_pa,
            plateforme::oublier_pa,
            plateforme::tester_pa,
            plateforme::annuaire,
            plateforme::file_pa,
            plateforme::rejouer_pa,
            plateforme::actualiser_pa,
            plateforme::historique_pa,
            plateforme::proposer_encaissement,
            plateforme::encaisser,
            plateforme::factures_recues,
            plateforme::historique_recue,
            plateforme::ouvrir_facture_recue,
            plateforme::repondre_facture_recue,
            plateforme::periode_ereporting,
            plateforme::ereporting,
            plateforme::transmettre_ereporting,
            plateforme::ereportings,
            plateforme::regles_a_renouveler_bientot,
            mise_a_jour::etat_mises_a_jour,
            mise_a_jour::regler_mises_a_jour,
            mise_a_jour::verifier_mise_a_jour,
            mise_a_jour::installer_mise_a_jour,
        ])
        .run(tauri::generate_context!())
}
