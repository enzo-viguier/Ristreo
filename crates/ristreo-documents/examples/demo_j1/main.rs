//! Écrit les PDF de démonstration du J1 (PDF/A-3b, sans XML) dans `target/demo/`.

#[path = "../commun/donnees.rs"]
mod donnees;

use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/demo");
    std::fs::create_dir_all(&dossier)?;
    for (nom, entreprise, document, numero) in donnees::demos_j1() {
        let fige = donnees::figer(&entreprise, &document, numero)?;
        let pdf = ristreo_documents::rendre_pdf(&fige, None, None)?;
        std::fs::write(dossier.join(format!("{nom}.pdf")), pdf)?;
    }
    Ok(())
}
