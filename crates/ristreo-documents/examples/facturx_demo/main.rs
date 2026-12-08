//! Écrit les factures Factur-X de démonstration dans `target/facturx/`.

#[path = "../commun/donnees.rs"]
mod donnees;

use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/facturx");
    std::fs::create_dir_all(&dossier)?;
    for (nom, entreprise, document, numero) in donnees::facturx() {
        let fige = donnees::figer(&entreprise, &document, numero)?;
        std::fs::write(
            dossier.join(format!("{nom}.xml")),
            ristreo_documents::generer_cii(&fige)?,
        )?;
        let pdf = ristreo_documents::generer_facturx(&fige, None)?;
        std::fs::write(dossier.join(format!("{nom}.pdf")), pdf)?;
    }
    Ok(())
}
