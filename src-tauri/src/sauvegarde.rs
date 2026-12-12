//! Sauvegardes (manuelles et automatiques), restauration et export complet.
//!
//! Les copies vivent dans `<données de l'application>/sauvegardes/`. Seules les copies
//! automatiques au-delà des `GARDER_AUTO` plus récentes sont supprimées : jamais une pièce.

use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDate};
use ristreo_stockage::{Base, Export};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::Etat;
use crate::commandes::{R, aujourdhui, base, texte};

/// Nombre de sauvegardes automatiques (une par jour d'ouverture) conservées.
const GARDER_AUTO: usize = 30;
const PREFIXE_AUTO: &str = "auto-";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sauvegarde {
    pub nom: String,
    pub automatique: bool,
    pub octets: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EtatSauvegardes {
    pub dossier: String,
    /// Nombre de sauvegardes automatiques gardées.
    pub garder_auto: usize,
    pub sauvegardes: Vec<Sauvegarde>,
}

pub fn dossier(app: &AppHandle) -> R<PathBuf> {
    let d = app
        .path()
        .app_data_dir()
        .map_err(texte)?
        .join("sauvegardes");
    std::fs::create_dir_all(&d).map_err(texte)?;
    Ok(d)
}

/// Copies présentes, les plus récentes d'abord (les noms commencent par la date).
pub fn lister(dossier: &Path) -> R<Vec<Sauvegarde>> {
    let mut liste: Vec<Sauvegarde> = std::fs::read_dir(dossier)
        .map_err(texte)?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let nom = e.file_name().into_string().ok()?;
            let nom_sans = nom.strip_suffix(".sqlite3")?;
            Some(Sauvegarde {
                automatique: nom_sans.starts_with(PREFIXE_AUTO),
                octets: e.metadata().ok()?.len(),
                nom,
            })
        })
        .collect();
    liste.sort_by(|a, b| {
        let cle = |s: &Sauvegarde| s.nom.trim_start_matches(PREFIXE_AUTO).to_string();
        cle(b).cmp(&cle(a))
    });
    Ok(liste)
}

/// Une copie automatique par jour ; les plus anciennes au-delà de `GARDER_AUTO` sont retirées.
pub fn sauvegarde_automatique(base: &Base, dossier: &Path, jour: NaiveDate) -> R<()> {
    let chemin = dossier.join(format!("{PREFIXE_AUTO}{}.sqlite3", jour.format("%Y-%m-%d")));
    if !chemin.exists() {
        base.sauvegarder(&chemin).map_err(texte)?;
    }
    let anciennes = lister(dossier)?
        .into_iter()
        .filter(|s| s.automatique)
        .skip(GARDER_AUTO);
    for s in anciennes {
        std::fs::remove_file(dossier.join(&s.nom)).map_err(texte)?;
    }
    Ok(())
}

/// Nom de fichier simple, présent dans le dossier des sauvegardes (aucun chemin accepté).
fn chemin_sauvegarde(dossier: &Path, nom: &str) -> R<PathBuf> {
    let simple = Path::new(nom).file_name().is_some_and(|f| f == nom);
    if !simple || !nom.ends_with(".sqlite3") {
        return Err("Nom de sauvegarde invalide.".into());
    }
    let chemin = dossier.join(nom);
    if !chemin.is_file() {
        return Err(format!("La sauvegarde « {nom} » est introuvable."));
    }
    Ok(chemin)
}

// --- Commandes ---

#[tauri::command]
pub async fn sauvegardes(app: AppHandle) -> R<EtatSauvegardes> {
    let d = dossier(&app)?;
    Ok(EtatSauvegardes {
        dossier: d.display().to_string(),
        garder_auto: GARDER_AUTO,
        sauvegardes: lister(&d)?,
    })
}

/// Ouvre le dossier des sauvegardes dans le gestionnaire de fichiers.
#[tauri::command]
pub async fn ouvrir_dossier_sauvegardes(app: AppHandle) -> R<()> {
    use tauri_plugin_opener::OpenerExt;
    let d = dossier(&app)?;
    app.opener()
        .open_path(d.display().to_string(), None::<&str>)
        .map_err(texte)
}

#[tauri::command]
pub async fn sauvegarder(app: AppHandle) -> R<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let nom = format!("{}.sqlite3", Local::now().format("%Y-%m-%d-%H%M%S"));
        let chemin = dossier(&app)?.join(&nom);
        base(&app.state::<Etat>())?
            .sauvegarder(&chemin)
            .map_err(texte)?;
        Ok(nom)
    })
    .await
    .map_err(texte)?
}

/// Restaure une sauvegarde du dossier ; l'état actuel est d'abord copié (« avant-restauration »).
#[tauri::command]
pub async fn restaurer(app: AppHandle, nom: String) -> R<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = dossier(&app)?;
        let source = chemin_sauvegarde(&d, &nom)?;
        let securite = d.join(format!(
            "{}-avant-restauration.sqlite3",
            Local::now().format("%Y-%m-%d-%H%M%S")
        ));
        let etat = app.state::<Etat>();
        let mut base = base(&etat)?;
        base.restaurer(&source, &securite).map_err(texte)
    })
    .await
    .map_err(texte)?
}

/// Export complet dans Documents/Ristréo/Ristreo-export-AAAA-MM-JJ/.
#[tauri::command]
pub async fn exporter_tout(app: AppHandle) -> R<Export> {
    tauri::async_runtime::spawn_blocking(move || {
        let parent = app.path().document_dir().map_err(texte)?.join("Ristréo");
        let etat = app.state::<Etat>();
        let base = base(&etat)?;
        base.exporter(&parent, aujourdhui()).map_err(texte)
    })
    .await
    .map_err(texte)?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier_temporaire() -> PathBuf {
        let d = std::env::temp_dir().join(format!("ristreo-sauv-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn une_sauvegarde_automatique_par_jour_les_plus_anciennes_retirees() {
        let d = dossier_temporaire();
        let base = Base::en_memoire().unwrap();
        std::fs::write(d.join("2026-01-01-120000.sqlite3"), b"manuelle").unwrap();
        let debut = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
        for i in 0..35 {
            let jour = debut + chrono::Days::new(i);
            sauvegarde_automatique(&base, &d, jour).unwrap();
            sauvegarde_automatique(&base, &d, jour).unwrap();
        }
        let liste = lister(&d).unwrap();
        assert_eq!(liste.iter().filter(|s| s.automatique).count(), GARDER_AUTO);
        assert_eq!(liste[0].nom, "auto-2026-11-04.sqlite3");
        // Une copie manuelle n'est jamais retirée.
        assert!(liste.iter().any(|s| !s.automatique));
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn restauration_limitee_au_dossier_des_sauvegardes() {
        let d = dossier_temporaire();
        std::fs::write(d.join("a.sqlite3"), b"").unwrap();
        assert!(chemin_sauvegarde(&d, "a.sqlite3").is_ok());
        for nom in ["../a.sqlite3", "/etc/passwd", "b.sqlite3", "a.txt"] {
            assert!(chemin_sauvegarde(&d, nom).is_err(), "{nom}");
        }
        std::fs::remove_dir_all(d).ok();
    }
}
