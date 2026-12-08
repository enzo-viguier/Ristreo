//! Application Tauri de Ristréo : état, commandes et câblage.

mod commandes;
mod recherche;

use std::sync::Mutex;

use ristreo_stockage::Base;
use tauri::Manager;

/// Base unique ; le verrou n'est tenu que le temps des lectures et écritures.
pub struct Etat {
    pub base: Mutex<Base>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            let dossier = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dossier)?;
            let base = Base::ouvrir(&dossier.join("ristreo.sqlite3"))
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            tracing::info!("base ouverte dans {}", dossier.display());
            app.manage(Etat {
                base: Mutex::new(base),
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
            commandes::lire_document,
            commandes::documents,
            commandes::enregistrer_brouillon,
            commandes::supprimer_brouillon,
            commandes::controler_document,
            commandes::apercu,
            commandes::emettre,
            commandes::changer_statut,
            commandes::dupliquer,
            commandes::nouvelle_version,
            commandes::facturer_devis,
            commandes::exporter_pdf,
            commandes::regles,
            commandes::ajouter_regle,
            commandes::series,
            commandes::definir_premier_numero,
            commandes::verifier_journal,
        ])
        .run(tauri::generate_context!())
}
