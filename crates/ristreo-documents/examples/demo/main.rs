//! Écrit les documents de démonstration dans `target/demo/` : factures et avoir en Factur-X
//! (PDF/A-3b + `factur-x.xml`), devis en PDF/A-3b sans XML.

#[path = "../commun/donnees.rs"]
mod donnees;

use std::path::Path;

use ristreo_domaine::TypeDocument;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/demo");
    std::fs::create_dir_all(&dossier)?;
    for (nom, entreprise, document, numero) in donnees::demos()? {
        let fige = donnees::figer(&entreprise, &document, numero)?;
        let pdf = if document.type_document == TypeDocument::Devis {
            ristreo_documents::rendre_pdf(&fige, None, None)?
        } else {
            ristreo_documents::generer_facturx(&fige, None)?
        };
        std::fs::write(dossier.join(format!("{nom}.pdf")), pdf)?;
    }
    Ok(())
}
