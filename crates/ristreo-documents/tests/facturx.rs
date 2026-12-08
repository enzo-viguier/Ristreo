//! Factur-X : le XML joint au PDF est exactement celui généré (critère de fin du J0).
#![allow(clippy::unwrap_used)] // Fichier de test : un échec doit faire paniquer.

#[path = "../examples/commun/donnees.rs"]
mod donnees;

use lopdf::{Dictionary, Document, Object};

/// Renvoie le contenu de `factur-x.xml` et son `AFRelationship`, lus dans le PDF.
fn extraire_facturx(pdf: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let doc = Document::load_mem(pdf).unwrap();
    let catalogue = doc.catalog().unwrap();
    let fichiers = catalogue
        .get_deref(b"Names", &doc)
        .and_then(Object::as_dict)
        .unwrap()
        .get_deref(b"EmbeddedFiles", &doc)
        .and_then(Object::as_dict)
        .unwrap()
        .get_deref(b"Names", &doc)
        .and_then(Object::as_array)
        .unwrap();
    let [nom, spec] = fichiers.as_slice() else {
        panic!("un seul fichier joint attendu, trouvé : {fichiers:?}");
    };
    assert_eq!(nom.as_str().unwrap(), b"factur-x.xml");
    let spec: &Dictionary = doc.dereference(spec).unwrap().1.as_dict().unwrap();
    let relation = spec
        .get(b"AFRelationship")
        .unwrap()
        .as_name()
        .unwrap()
        .to_vec();
    let flux = spec
        .get_deref(b"EF", &doc)
        .and_then(Object::as_dict)
        .unwrap()
        .get_deref(b"F", &doc)
        .and_then(Object::as_stream)
        .unwrap();
    // Le fichier joint doit aussi figurer dans le tableau /AF du catalogue (PDF/A-3).
    assert!(catalogue.get(b"AF").is_ok());
    (flux.get_plain_content().unwrap(), relation)
}

#[test]
fn xml_extrait_identique_au_xml_genere() {
    let factures = donnees::demos()
        .unwrap()
        .into_iter()
        .filter(|(_, _, d, _)| d.type_document != ristreo_domaine::TypeDocument::Devis)
        .chain(donnees::facturx());
    for (nom, entreprise, document, numero) in factures {
        let fige = donnees::figer(&entreprise, &document, numero).unwrap();
        let xml = ristreo_documents::generer_cii(&fige).unwrap();
        let pdf = ristreo_documents::generer_facturx(&fige, None).unwrap();
        let (extrait, relation) = extraire_facturx(&pdf);
        assert_eq!(extrait, xml, "facture {nom}");
        assert_eq!(relation, b"Alternative", "facture {nom}");
        assert_eq!(
            ristreo_documents::extraire_xml(&pdf).unwrap(),
            xml,
            "facture {nom}"
        );
    }
}

#[test]
fn xmp_facturx_present() {
    let fige =
        donnees::figer(&donnees::sas(), &donnees::facture_sas_b2b(), "F2026-000001").unwrap();
    let pdf = ristreo_documents::generer_facturx(&fige, None).unwrap();
    let texte = String::from_utf8_lossy(&pdf);
    for attendu in [
        "<fx:ConformanceLevel>EN 16931</fx:ConformanceLevel>",
        "<fx:DocumentFileName>factur-x.xml</fx:DocumentFileName>",
        "<pdfaSchema:prefix>fx</pdfaSchema:prefix>",
        "<pdfaid:part>3</pdfaid:part>",
    ] {
        assert!(texte.contains(attendu), "absent du PDF : {attendu}");
    }
}

#[test]
fn f03_date_d_operation_ecrite_en_bt72() {
    let mut document = donnees::facture_sas_b2b();
    let fige = donnees::figer(&donnees::sas(), &document, "F2026-000001").unwrap();
    let xml = String::from_utf8(ristreo_documents::generer_cii(&fige).unwrap()).unwrap();
    assert!(
        xml.contains("ActualDeliverySupplyChainEvent")
            && xml.contains("<udt:DateTimeString format=\"102\">20261128</udt:DateTimeString>"),
        "{xml}"
    );
    // Sans date d'opération : élément de livraison vide (aucune date déduite).
    document.date_operation = None;
    let fige = donnees::figer(&donnees::sas(), &document, "F2026-000001").unwrap();
    let xml = String::from_utf8(ristreo_documents::generer_cii(&fige).unwrap()).unwrap();
    assert!(
        xml.contains("<ram:ApplicableHeaderTradeDelivery/>"),
        "{xml}"
    );
    assert!(!xml.contains("ActualDeliverySupplyChainEvent"));
}

/// J4 : facture fournisseur reçue, lue pour l'affichage (FACTURE §9.4).
#[test]
fn facture_recue_facturx_lue_et_illisible_conservee_sans_donnees() {
    use ristreo_documents::lire_facture_recue;
    use ristreo_domaine::FormatFacture;
    let fige =
        donnees::figer(&donnees::sas(), &donnees::facture_sas_b2b(), "F2026-000042").unwrap();
    let pdf = ristreo_documents::generer_facturx(&fige, None).unwrap();
    let (format, lues) = lire_facture_recue(&pdf);
    assert_eq!(format, FormatFacture::FacturX);
    let lues = lues.unwrap();
    assert_eq!(lues.numero, "F2026-000042");
    assert_eq!(
        lues.fournisseur_siren.as_deref(),
        fige.vendeur.siren.as_deref()
    );
    assert_eq!(lues.total_ttc, Some(fige.totaux.total_ttc));
    assert_eq!(lues.total_ht, Some(fige.totaux.total_ht));
    assert!(lues.date.is_some() && lues.echeance.is_some());
    // XML CII seul.
    let xml = ristreo_documents::generer_cii(&fige).unwrap();
    assert_eq!(lire_facture_recue(&xml).0, FormatFacture::Cii);
    assert_eq!(lire_facture_recue(&xml).1.unwrap().numero, "F2026-000042");
    // PDF sans XML joint : format reconnu, données illisibles.
    let simple = ristreo_documents::rendre_pdf(&fige, None, None).unwrap();
    assert_eq!(lire_facture_recue(&simple).1, None);
    // Fichier quelconque ou trop grand : non lu, sans panique.
    assert_eq!(lire_facture_recue(b"bonjour"), (FormatFacture::Autre, None));
    let enorme = vec![b'%'; 21 * 1024 * 1024];
    assert_eq!(lire_facture_recue(&enorme).1, None);
}

/// FACTURE §9.2 : les 4 nouvelles mentions dans les données structurées des PME, la veille et
/// le jour de l'obligation (31/08/2027, 01/09/2027). F-33, F-48 et F-49 ne dépendent pas de la
/// date ; seul le contrôle bloquant de F-32 en dépend (testé dans le domaine).
#[test]
fn f32_f33_f48_f49_dans_le_xml_pme_veille_et_jour() {
    for (a, m, j) in [(2027, 8, 31), (2027, 9, 1)] {
        let jour = chrono::NaiveDate::from_ymd_opt(a, m, j).unwrap();
        let (entreprise, document) = donnees::facture_pme_2027(jour);
        let fige = donnees::figer_2027(&entreprise, &document, "F2027-000001").unwrap();
        let xml = String::from_utf8(ristreo_documents::generer_cii(&fige).unwrap()).unwrap();
        // F-32 : SIREN du client en BT-47.
        let acheteur = &xml[xml.find("<ram:BuyerTradeParty>").unwrap()..];
        assert!(
            acheteur.contains("<ram:ID schemeID=\"0002\">900000002</ram:ID>"),
            "{jour}"
        );
        // F-33 : adresse de livraison en BG-15, avant la date d'opération.
        let livraison = xml.find("<ram:ShipToTradeParty>").unwrap();
        assert!(xml[livraison..].contains("<ram:LineOne>7 quai de la Fontaine</ram:LineOne>"));
        assert!(livraison < xml.find("<ram:ActualDeliverySupplyChainEvent>").unwrap());
        // F-48 et F-49 en note du document.
        for id in ["F-48", "F-49"] {
            let texte = &fige.mentions.iter().find(|m| m.id == id).unwrap().texte;
            let texte = texte.replace('\'', "&apos;");
            assert!(
                xml.contains(&format!("<ram:Content>{texte}</ram:Content>")),
                "{id} {jour}"
            );
        }
    }
}

#[test]
fn f49_absente_en_franchise() {
    let entreprise = ristreo_domaine::Entreprise {
        option_debits: true,
        ..donnees::micro()
    };
    let fige = donnees::figer(
        &entreprise,
        &donnees::facture_micro_franchise(),
        "F2026-000007",
    )
    .unwrap();
    assert!(fige.mentions.iter().all(|m| m.id != "F-49"));
}
