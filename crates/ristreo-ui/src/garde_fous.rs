//! Garde-fous sur les sources de l'interface (tests natifs : ils lisent `src/`).

use std::path::{Path, PathBuf};

/// Fichiers autorisés à poser directement un écouteur sur la fenêtre (motif ci-dessous).
const ECOUTEURS_AUTORISES: [&str; 2] = ["util.rs", "app.rs"];

fn sources(dossier: &Path, fichiers: &mut Vec<PathBuf>) {
    for entree in std::fs::read_dir(dossier).unwrap() {
        let chemin = entree.unwrap().path();
        if chemin.is_dir() {
            sources(&chemin, fichiers);
        } else if chemin.extension().is_some_and(|e| e == "rs") {
            fichiers.push(chemin);
        }
    }
}

/// Plantage corrigé en 0.2.1 (point 0.1 de `docs/ameliorations.md`) : un écouteur posé sur la
/// fenêtre par un écran et jamais retiré lit ensuite des signaux détruits.
#[test]
fn ecouteurs_de_fenetre_seulement_dans_util_et_app() {
    let racine = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut fichiers = vec![];
    sources(&racine, &mut fichiers);
    assert!(
        fichiers.len() > 10,
        "sources introuvables dans {}",
        racine.display()
    );
    let motif = ["window_event", "_listener"].concat();
    let fautifs: Vec<String> = fichiers
        .iter()
        .filter(|f| {
            let parent = f.parent() == Some(racine.as_path());
            let nom = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
            !(parent && ECOUTEURS_AUTORISES.contains(&nom))
        })
        .filter(|f| std::fs::read_to_string(f).unwrap().contains(&motif))
        .map(|f| f.strip_prefix(&racine).unwrap().display().to_string())
        .collect();
    assert!(
        fautifs.is_empty(),
        "{motif} appelé directement dans {fautifs:?}. Un écouteur posé sur la fenêtre par un écran \
         n'est jamais retiré : quand l'écran disparaît, il lit des signaux détruits et l'interface \
         plante (« reactive value that has already been disposed », corrigé en 0.2.1). Utilisez \
         `crate::util::ecouter_fenetre`, qui le retire à la disparition de l'écran. Seul `app.rs` \
         pose des écouteurs qui vivent aussi longtemps que l'application."
    );
}
