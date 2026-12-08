//! PDF : devis en PDF/A-3b sans pièce jointe, aperçu SVG, logo PNG/JPEG seulement.
#![allow(clippy::unwrap_used)]

#[path = "../examples/commun/donnees.rs"]
mod donnees;

#[test]
fn devis_de_demonstration_sans_piece_jointe() {
    let devis = donnees::demos()
        .unwrap()
        .into_iter()
        .filter(|(_, _, d, _)| d.type_document == ristreo_domaine::TypeDocument::Devis);
    for (nom, entreprise, document, numero) in devis {
        let fige = donnees::figer(&entreprise, &document, numero).unwrap();
        let pdf = ristreo_documents::rendre_pdf(&fige, None, None).unwrap();
        let texte = String::from_utf8_lossy(&pdf);
        assert!(
            texte.contains("<pdfaid:part>3</pdfaid:part>"),
            "{nom} : PDF/A-3 attendu"
        );
        assert!(
            !texte.contains("factur-x.xml"),
            "{nom} : aucun XML joint à un devis"
        );
    }
}

#[test]
fn apercu_svg_une_image_par_page() {
    // Le devis hors établissement porte le formulaire de rétractation sur une page à part.
    let fige = donnees::figer(
        &donnees::btp(),
        &donnees::devis_btp_particulier(),
        "D2026-000012",
    )
    .unwrap();
    let pages = ristreo_documents::rendre_apercu(&fige, None).unwrap();
    assert_eq!(pages.len(), 2);
    assert!(pages.iter().all(|p| p.starts_with("<svg")));
    assert!(pages.iter().all(|p| !p.contains("<script")));
}

#[test]
fn logo_png_accepte_svg_refuse() {
    let png: &[u8] = include_bytes!("../../../assets/ristreo-logos/5-web/favicon-16x16.png");
    let fige =
        donnees::figer(&donnees::sas(), &donnees::facture_sas_b2b(), "F2026-000001").unwrap();
    if let Err(e) = ristreo_documents::rendre_pdf(&fige, Some(png), None) {
        panic!("{e}");
    }
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' onload='alert(1)'/>";
    assert!(matches!(
        ristreo_documents::rendre_pdf(&fige, Some(svg), None),
        Err(ristreo_documents::Error::LogoInvalide)
    ));
}
