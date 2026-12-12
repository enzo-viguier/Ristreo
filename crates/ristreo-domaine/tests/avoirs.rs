//! FACTURE §7, §16, §17 : avoirs.
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

fn facture_validee() -> (Document, DocumentFige) {
    let f = emis(
        facture(
            date(2026, 12, 1),
            pro_fr(),
            vec![
                ligne("Café en grains", "10", "20", Some("5.5"), Nature::Bien),
                service("300"),
            ],
        ),
        20,
        "F2026-000020",
        Statut::Validee,
    );
    let fige = fige_emis(&sas(), &f);
    (f, fige)
}

fn avoir_total() -> (Document, DocumentFige) {
    let (f, fige) = facture_validee();
    let avoir = f
        .avoir(
            f.reference(fige.totaux.total_ttc).unwrap(),
            date(2026, 12, 8),
        )
        .unwrap();
    (avoir, fige)
}

#[test]
fn f07_avoir_total_copie_les_lignes_et_reference_l_origine() {
    let (avoir, origine) = avoir_total();
    assert_eq!(avoir.type_document, TypeDocument::Avoir);
    assert_eq!(avoir.type_document.code_serie(), "A");
    assert_eq!(avoir.titre(), "Avoir");
    assert_eq!(avoir.lignes, origine.document.lignes);
    let r = avoir.facture_origine.as_ref().unwrap();
    assert_eq!(
        (r.numero.as_str(), r.date),
        ("F2026-000020", date(2026, 12, 1))
    );
    assert!(controler(&sas(), &avoir, &regles()).is_empty());
    assert!(controler_avoir(&avoir, &origine, d("0")).is_empty());
    let f = preparer(&sas(), &avoir, &regles(), Some("A2026-000001".into())).unwrap();
    assert!(contient(
        &f,
        "Avoir sur la facture n° F2026-000020 du 01/12/2026"
    ));
    assert_eq!(f.totaux.total_ttc, origine.totaux.total_ttc);
    assert_eq!(f.date_echeance, None);
}

#[test]
fn f17_avoir_sans_reference_a_la_facture_d_origine_bloque() {
    let (mut avoir, _) = avoir_total();
    avoir.facture_origine = None;
    let anomalies = controler(&sas(), &avoir, &regles());
    assert!(
        anomalies.iter().any(|a| a.id == "FACTURE §17"),
        "{anomalies:?}"
    );
}

#[test]
fn f07_avoir_partiel_puis_depassement_du_reste_refuse() {
    let (mut avoir, origine) = avoir_total();
    avoir.lignes.truncate(1);
    // 10 × 20 € à 5,5 % = 211 TTC.
    assert!(controler_avoir(&avoir, &origine, d("0")).is_empty());
    // Après un premier avoir de 211 €, un avoir total dépasse le reste.
    let (total, _) = avoir_total();
    let anomalies = controler_avoir(&total, &origine, d("211"));
    assert!(
        anomalies.iter().any(|a| a.message.contains("dépasse")),
        "{anomalies:?}"
    );
}

#[test]
fn f16_avoir_reprend_les_taux_et_le_client_de_l_origine() {
    let (mut avoir, origine) = avoir_total();
    avoir.lignes[0].taux_tva = Some(d("10"));
    avoir.client = Some(particulier());
    let anomalies = controler_avoir(&avoir, &origine, d("0"));
    assert!(anomalies.iter().any(|a| a.id == "FACTURE §16"));
    assert!(anomalies.iter().any(|a| a.message.contains("client")));
}

#[test]
fn f16_avoir_sur_facture_en_franchise_apres_passage_au_reel_reste_sans_tva() {
    let mut e = micro_franchise();
    e.regimes_tva.push(PeriodeRegime {
        regime: RegimeTva::ReelSimplifie,
        depuis: date(2026, 12, 5),
    });
    let f = emis(
        facture(date(2026, 12, 1), pro_fr(), vec![service("500")]),
        21,
        "F2026-000021",
        Statut::Validee,
    );
    let origine = fige_emis(&e, &f);
    assert!(origine.exoneration.is_some());
    let avoir = f
        .avoir(
            f.reference(origine.totaux.total_ttc).unwrap(),
            date(2026, 12, 8),
        )
        .unwrap();
    let fige = preparer(&e, &avoir, &regles(), Some("A2026-000001".into())).unwrap();
    assert_eq!(fige.totaux.total_tva, d("0"));
    assert!(contient(&fige, "293 B"));
    assert!(controler_avoir(&avoir, &origine, d("0")).is_empty());
}

#[test]
fn f16_avoir_sur_facture_au_reel_apres_passage_en_franchise_garde_la_tva() {
    let mut e = sas();
    e.regimes_tva.push(PeriodeRegime {
        regime: RegimeTva::Franchise,
        depuis: date(2026, 12, 5),
    });
    let (f, _) = facture_validee();
    let origine = fige_emis(&e, &f);
    let avoir = f
        .avoir(
            f.reference(origine.totaux.total_ttc).unwrap(),
            date(2026, 12, 8),
        )
        .unwrap();
    let fige = preparer(&e, &avoir, &regles(), Some("A2026-000001".into())).unwrap();
    assert_eq!(fige.totaux.total_tva, origine.totaux.total_tva);
    assert!(!contient(&fige, "293 B"));
}

#[test]
fn f07_avoir_impossible_sur_un_brouillon_ou_un_devis() {
    let brouillon = facture(date(2026, 12, 1), pro_fr(), vec![service("10")]);
    let r = Reference {
        id: uuid::Uuid::nil(),
        numero: "F".into(),
        date: date(2026, 12, 1),
        total_ttc: d("12"),
    };
    assert_eq!(
        brouillon.avoir(r.clone(), date(2026, 12, 8)),
        Err(Error::AvoirImpossible)
    );
    assert!(devis_accepte().avoir(r, date(2026, 12, 8)).is_err());
}

#[test]
fn f07_statut_calcule_annulee_par_avoir_et_reste_du() {
    let mut r = ResumeDocument {
        id: uuid::Uuid::nil(),
        type_document: TypeDocument::Facture,
        numero: Some("F2026-000020".into()),
        statut: Statut::Validee,
        client_id: None,
        client_nom: None,
        date_emission: date(2026, 12, 1),
        date_validite: None,
        total_ttc: d("571"),
        nature_facture: NatureFacture::Normale,
        avoirs_ttc: d("211"),
        pa: None,
        envoye_le: None,
    };
    assert!(!r.annulee_par_avoir());
    assert_eq!(r.reste_du(), d("360"));
    r.avoirs_ttc = d("571");
    assert!(r.annulee_par_avoir());
    assert_eq!(r.reste_du(), d("0"));
}

/// FACTURE §7 : le contrôle compare les id quand ils existent ; un homonyme d'id différent
/// n'est pas le client de la facture d'origine, un même id renommé l'est.
#[test]
fn f07_avoir_au_client_homonyme_d_id_different_refuse() {
    let e = sas();
    let mut client = pro_fr();
    client.id = uuid::Uuid::from_u128(100);
    let f = emis(
        facture(date(2026, 12, 1), client.clone(), vec![service("300")]),
        30,
        "F2026-000030",
        Statut::Validee,
    );
    let origine = fige_emis(&e, &f);
    let avoir = f
        .avoir(
            f.reference(origine.totaux.total_ttc).unwrap(),
            date(2026, 12, 8),
        )
        .unwrap();
    assert!(controler_avoir(&avoir, &origine, d("0")).is_empty());

    let mut homonyme = avoir.clone();
    homonyme.client.as_mut().unwrap().id = uuid::Uuid::from_u128(101);
    let anomalies = controler_avoir(&homonyme, &origine, d("0"));
    assert!(
        anomalies.iter().any(|a| a.message.contains("client")),
        "{anomalies:?}"
    );

    let mut renomme = avoir;
    renomme.client.as_mut().unwrap().nom = "Café Lumière SAS".into();
    assert!(controler_avoir(&renomme, &origine, d("0")).is_empty());
}
