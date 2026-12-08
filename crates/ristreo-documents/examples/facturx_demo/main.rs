//! Écrit les factures de démonstration dans `target/facturx/`.

mod factures;

use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/facturx");
    std::fs::create_dir_all(&dossier)?;
    for (nom, facture) in factures::toutes() {
        let xml = ristreo_documents::generer_cii(&facture)?;
        std::fs::write(dossier.join(format!("{nom}.xml")), &xml)?;
        let pdf = ristreo_documents::generer_facturx(&facture)?;
        std::fs::write(dossier.join(format!("{nom}.pdf")), pdf)?;
    }
    Ok(())
}
