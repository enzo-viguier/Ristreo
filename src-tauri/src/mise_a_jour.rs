//! Mise à jour de l'application depuis les Releases GitHub (ADR 0007).
//!
//! Le plugin n'est appelé que depuis Rust : aucune permission `updater:*` n'est accordée à
//! l'interface. `latest.json` n'est pas signé (seul le paquet l'est) : l'adresse de la page de
//! la Release est construite ici à partir de la version, jamais lue dans le manifeste.

use ristreo_stockage::Base;
use serde::Serialize;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Error as ErreurMaj, UpdaterExt};

use crate::Etat;
use crate::commandes::{R, base, texte};

/// Dépôt des Releases. Le point d'accès (`tauri.conf.json`) en dépend : une seule valeur à
/// changer si les Releases passent dans un autre dépôt.
pub const DEPOT: &str = "https://github.com/enzo-viguier/Ristreo";
const REGLAGE: &str = "mises_a_jour.au_lancement";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EtatMisesAJour {
    pub version: String,
    pub au_lancement: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MiseAJour {
    pub version: String,
    /// AAAA-MM-JJ.
    pub date: Option<String>,
    /// Texte brut (jamais interprété comme du HTML).
    pub notes: String,
    /// Faux quand le format installé ne se met pas à jour seul (binaire de développement).
    pub installable: bool,
    /// Paquet .deb ou .rpm : le mot de passe administrateur sera demandé.
    pub administrateur: bool,
    pub page: String,
}

fn au_lancement(base: &Base) -> bool {
    base.reglage::<bool>(REGLAGE).ok().flatten().unwrap_or(true)
}

fn page(version: &str) -> String {
    format!("{DEPOT}/releases/tag/v{version}")
}

/// Messages français actionnables ; le détail technique part dans le journal.
fn message(e: ErreurMaj) -> String {
    tracing::warn!("mise à jour : {e}");
    match e {
        ErreurMaj::Reqwest(_) | ErreurMaj::Network(_) | ErreurMaj::ReleaseNotFound => {
            "Impossible de joindre le serveur des mises à jour. Vérifiez la connexion à Internet, puis réessayez.".into()
        }
        ErreurMaj::Minisign(_)
        | ErreurMaj::Base64(_)
        | ErreurMaj::SignatureUtf8(_)
        | ErreurMaj::SignedVersionMismatch { .. }
        | ErreurMaj::MissingSignedVersion => {
            "La signature du paquet ne correspond pas : rien n'a été installé, votre version reste en place. Téléchargez la nouvelle version depuis la page de la Release.".into()
        }
        ErreurMaj::AuthenticationFailed => {
            "Installation annulée : le mot de passe administrateur est nécessaire pour mettre à jour ce paquet. Réessayez et saisissez-le quand il est demandé.".into()
        }
        ErreurMaj::TargetNotFound(_) | ErreurMaj::TargetsNotFound(_) => {
            "Cette version n'est pas encore disponible pour votre système. Réessayez plus tard ou téléchargez-la depuis la page de la Release.".into()
        }
        _ => "La mise à jour a échoué ; votre version actuelle reste en place. Réessayez plus tard ou téléchargez la nouvelle version depuis la page de la Release.".into(),
    }
}

#[tauri::command]
pub async fn etat_mises_a_jour(app: AppHandle, etat: State<'_, Etat>) -> R<EtatMisesAJour> {
    Ok(EtatMisesAJour {
        version: app.package_info().version.to_string(),
        au_lancement: au_lancement(&*base(&etat)?),
    })
}

#[tauri::command]
pub async fn regler_mises_a_jour(etat: State<'_, Etat>, au_lancement: bool) -> R<()> {
    base(&etat)?
        .enregistrer_reglage(REGLAGE, &au_lancement)
        .map_err(texte)
}

/// Lit `latest.json` (seul appel réseau automatique, aucune donnée de l'utilisateur transmise).
#[tauri::command]
pub async fn verifier_mise_a_jour(app: AppHandle) -> R<Option<MiseAJour>> {
    let maj = app
        .updater()
        .map_err(message)?
        .check()
        .await
        .map_err(message)?;
    let format = bundle_type();
    Ok(maj.map(|m| MiseAJour {
        date: m.date.map(|d| d.date().to_string()),
        notes: m.body.clone().unwrap_or_default(),
        installable: format.is_some(),
        administrateur: matches!(
            format,
            Some(tauri::utils::config::BundleType::Deb | tauri::utils::config::BundleType::Rpm)
        ),
        page: page(&m.version),
        version: m.version,
    }))
}

/// Télécharge, vérifie la signature, installe, puis redémarre proprement. L'interface a déjà
/// enregistré le brouillon ouvert ; la base sera copiée avant sa migration au relancement.
/// Sous Windows, l'installeur ferme l'application lui-même.
#[tauri::command]
pub async fn installer_mise_a_jour(app: AppHandle, version: String) -> R<()> {
    let maj = app
        .updater()
        .map_err(message)?
        .check()
        .await
        .map_err(message)?
        .ok_or("Aucune mise à jour n'est disponible : Ristréo est déjà à jour.")?;
    // N'installe que la version annoncée par le bandeau.
    if maj.version != version {
        return Err(format!(
            "Une version plus récente ({}) vient de paraître : relancez la recherche dans Paramètres > Mises à jour, puis installez-la.",
            maj.version
        ));
    }
    maj.download_and_install(|_, _| {}, || {})
        .await
        .map_err(message)?;
    tracing::info!("mise à jour {} installée, redémarrage", maj.version);
    app.request_restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conf() -> serde_json::Value {
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap()
    }

    #[test]
    fn point_d_acces_https_vers_les_releases_du_depot() {
        let c = conf();
        let points = c["plugins"]["updater"]["endpoints"].as_array().unwrap();
        assert_eq!(points.len(), 1);
        assert_eq!(
            points[0].as_str().unwrap(),
            format!("{DEPOT}/releases/latest/download/latest.json")
        );
        assert!(DEPOT.starts_with("https://"));
        let cle = c["plugins"]["updater"]["pubkey"].as_str().unwrap();
        assert!(
            cle.len() > 40 && !cle.contains("A_REMPLACER"),
            "clé publique absente"
        );
    }

    #[test]
    fn identifiant_fige() {
        // Le dossier de données en dépend : ne jamais le changer après une distribution.
        assert_eq!(conf()["identifier"], "fr.ristreo.desktop");
    }

    #[test]
    fn version_unique_celle_du_workspace() {
        // tauri.conf.json n'a pas de version : Tauri prend celle du Cargo.toml (workspace).
        assert!(conf().get("version").is_none());
        let ui = include_str!("../../crates/ristreo-ui/Cargo.toml");
        for toml in [
            include_str!("../Cargo.toml"),
            ui,
            include_str!("../../crates/ristreo-domaine/Cargo.toml"),
            include_str!("../../crates/ristreo-stockage/Cargo.toml"),
            include_str!("../../crates/ristreo-documents/Cargo.toml"),
        ] {
            assert!(toml.contains("version.workspace = true"));
        }
    }

    #[test]
    fn reglage_au_lancement_persistant_et_active_par_defaut() {
        let chemin =
            std::env::temp_dir().join(format!("ristreo-maj-{}.sqlite3", uuid::Uuid::now_v7()));
        let base = Base::ouvrir(&chemin).unwrap();
        assert!(au_lancement(&base));
        base.enregistrer_reglage(REGLAGE, &false).unwrap();
        drop(base);
        assert!(
            !au_lancement(&Base::ouvrir(&chemin).unwrap()),
            "relu après réouverture"
        );
    }

    #[test]
    fn page_de_la_release_construite_ici() {
        assert_eq!(
            page("0.2.1"),
            "https://github.com/enzo-viguier/Ristreo/releases/tag/v0.2.1"
        );
    }

    #[test]
    fn hors_ligne_message_francais() {
        let m = message(ErreurMaj::Network("délai dépassé".into()));
        assert!(m.contains("connexion à Internet"));
    }
}
