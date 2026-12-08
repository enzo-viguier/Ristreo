//! FACTURE §9 : flux vers la plateforme agréée, dates d'obligation, encaissements et e-reporting.
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

fn association(tva: Option<&str>) -> Client {
    Client {
        type_client: TypeClient::Association,
        num_tva: tva.map(Into::into),
        ..pro_fr()
    }
}

/// Facture émise par la SAS le 02/11/2026 : 1 000 € HT de service à 20 %, 500 € HT de bien à 5,5 %.
fn facture_emise(client: Client, lignes: Vec<Ligne>) -> DocumentFige {
    let doc = emis(
        facture(date(2026, 11, 2), client, lignes),
        3,
        "F2026-000003",
        Statut::Validee,
    );
    fige_emis(&sas(), &doc)
}

fn mixte() -> Vec<Ligne> {
    vec![
        service("1000"),
        ligne("Sac de café", "1", "500", Some("5.5"), Nature::Bien),
    ]
}

/// Flux au 01/09/2027 avec les règles livrées.
fn f(client: &Client, type_document: TypeDocument) -> Flux {
    flux(client, type_document, date(2027, 9, 1), &regles()).unwrap()
}

/// Règles livrées, une valeur `[C]` remplacée par l'utilisateur à partir du 01/01/2027.
fn regles_avec(cle: &str, valeur: &str) -> Regles {
    let mut r = regles();
    r.ajouter(Regle {
        cle: cle.into(),
        valide_du: date(2027, 1, 1),
        valide_au: None,
        valeur: valeur.into(),
        source: Source::Utilisateur,
    })
    .unwrap();
    r
}

#[test]
fn choix_c_du_j4_configurables_par_les_regles() {
    let jour = date(2027, 9, 1);
    // Association avec n° de TVA : assujettie par défaut, pas avec « non ».
    let asso = association(Some("FR00123456789"));
    assert_eq!(
        f(&asso, TypeDocument::Facture),
        Flux::FacturationElectronique
    );
    let r = regles_avec("flux.association_assujettie_si_tva", "non");
    assert_eq!(
        flux(&asso, TypeDocument::Facture, jour, &r).unwrap(),
        Flux::EReportingTransaction
    );
    // Périodes : seules les périodes calendaires sont calculées.
    assert!(verifier_periodes(jour, &regles()).is_ok());
    let r = regles_avec("ereporting.periodes_calendaires", "non");
    assert!(verifier_periodes(jour, &r).is_err());
    // Statuts finaux lus dans la règle ; un statut inconnu est refusé.
    assert_eq!(
        statuts_finaux(jour, &regles()).unwrap(),
        vec![
            CodeStatut::Rejetee,
            CodeStatut::Refusee,
            CodeStatut::Encaissee
        ]
    );
    let r = regles_avec("pa.statuts_finaux", "rejetee payee");
    assert!(statuts_finaux(jour, &r).is_err());
}

#[test]
fn fac91_facture_b2b_france_en_facturation_electronique_franchise_comprise() {
    // La franchise du vendeur ne change pas le flux : il dépend du client.
    assert_eq!(
        f(&pro_fr(), TypeDocument::Facture),
        Flux::FacturationElectronique
    );
    assert_eq!(
        f(&pro_fr(), TypeDocument::Avoir),
        Flux::FacturationElectronique
    );
    assert_eq!(
        f(&association(Some("FR00123456789")), TypeDocument::Facture),
        Flux::FacturationElectronique
    );
}

#[test]
fn fac91_particulier_etranger_et_association_sans_tva_en_ereporting() {
    for client in [particulier(), pro_belge(), association(None)] {
        assert_eq!(
            f(&client, TypeDocument::Facture),
            Flux::EReportingTransaction
        );
    }
}

#[test]
fn fac91_secteur_public_hors_perimetre_et_devis_jamais_depose() {
    let public = Client {
        type_client: TypeClient::Public,
        ..pro_fr()
    };
    assert_eq!(f(&public, TypeDocument::Facture), Flux::HorsPerimetre);
    assert_eq!(f(&pro_fr(), TypeDocument::Devis), Flux::Aucun);
}

#[test]
fn fac92_depot_obligatoire_pme_31_08_2027_et_01_09_2027() {
    let r = regles();
    assert!(!depot_obligatoire(&sas(), date(2027, 8, 31), &r).unwrap());
    assert!(depot_obligatoire(&sas(), date(2027, 9, 1), &r).unwrap());
    assert!(!depot_obligatoire(&micro_franchise(), date(2027, 8, 31), &r).unwrap());
    assert!(depot_obligatoire(&micro_franchise(), date(2027, 9, 1), &r).unwrap());
}

#[test]
fn fac92_depot_obligatoire_eti_31_08_2026_et_01_09_2026() {
    let eti = Entreprise {
        taille: Taille::Eti,
        ..sas()
    };
    let r = regles();
    assert!(!depot_obligatoire(&eti, date(2026, 8, 31), &r).unwrap());
    assert!(depot_obligatoire(&eti, date(2026, 9, 1), &r).unwrap());
}

#[test]
fn fac93_ereporting_facultatif_31_08_2027_obligatoire_01_09_2027() {
    let r = regles();
    assert!(!ereporting_obligatoire(&sas(), date(2027, 8, 31), &r).unwrap());
    assert!(ereporting_obligatoire(&sas(), date(2027, 9, 1), &r).unwrap());
}

#[test]
fn fac93_paiements_franchise_tous_les_2_mois_reel_normal_mensuel() {
    let r = regles();
    let p = periode_paiements(&micro_franchise(), date(2027, 10, 15), &r).unwrap();
    assert_eq!((p.du, p.au), (date(2027, 9, 1), date(2027, 10, 31)));
    let p = periode_paiements(&sas(), date(2027, 10, 15), &r).unwrap();
    assert_eq!((p.du, p.au), (date(2027, 10, 1), date(2027, 10, 31)));
}

#[test]
fn fac93_reel_simplifie_periodicite_absente_signalee() {
    let e = Entreprise {
        regimes_tva: vec![PeriodeRegime {
            regime: RegimeTva::ReelSimplifie,
            depuis: date(2020, 1, 1),
        }],
        ..sas()
    };
    let erreur = periode_paiements(&e, date(2027, 10, 15), &regles()).unwrap_err();
    assert!(matches!(erreur, Error::RegleManquante { .. }));
    assert!(erreur.to_string().contains("Règles"));
}

#[test]
fn fac93_transactions_b2c_par_document_et_par_taux() {
    let periode = periode_calendaire(date(2026, 11, 2), 1);
    let docs = [
        facture_emise(particulier(), mixte()),
        facture_emise(pro_fr(), mixte()),
        facture_emise(pro_belge(), vec![service("200")]),
    ];
    let er = ereporting_transactions(&sas(), &docs, periode, &regles()).unwrap();
    assert_eq!(er.genre, GenreEReporting::Transactions);
    // La facture B2B française part par la PA, pas en e-reporting.
    assert_eq!(er.lignes.len(), 2);
    let l = &er.lignes[0];
    assert_eq!(l.type_client, TypeClient::Particulier);
    assert_eq!(l.montants.len(), 2);
    let total: rust_decimal::Decimal = l.montants.iter().map(|m| m.ttc).sum();
    assert_eq!(total, docs[0].totaux.total_ttc);
    assert_eq!(er.lignes[1].pays_client, "BE");
    // 2026 : avant l'obligation des PME.
    assert!(er.facultatif);
    assert!(!er.manques.is_empty());
    // Hors période : rien.
    let vide = ereporting_transactions(
        &sas(),
        &docs,
        periode_calendaire(date(2026, 12, 1), 1),
        &regles(),
    )
    .unwrap();
    assert!(vide.lignes.is_empty());
}

fn encaisse(f: &DocumentFige, montant: &str) -> (DocumentFige, Encaissement) {
    (f.clone(), ventiler(f, d(montant), date(2026, 11, 20)))
}

#[test]
fn fac93_encaissement_ventile_par_taux_tva_comprise_arrondie() {
    let f = facture_emise(pro_fr(), mixte());
    // TTC : 1 200 (20 %) + 527,50 (5,5 %) = 1 727,50.
    assert_eq!(f.totaux.total_ttc, d("1727.50"));
    let e = ventiler(&f, d("1727.50"), date(2026, 11, 20));
    assert_eq!(e.total_ttc(), d("1727.50"));
    let t20 = e
        .montants
        .iter()
        .find(|m| m.taux_tva == Some(d("20")))
        .unwrap();
    assert_eq!((t20.ttc, t20.tva), (d("1200.00"), d("200.00")));
    // Acompte partiel : prorata, l'écart d'arrondi sur le dernier taux.
    let e = ventiler(&f, d("100"), date(2026, 11, 20));
    assert_eq!(e.total_ttc(), d("100"));
    e.verifier(&f, f.totaux.total_ttc).unwrap();
}

#[test]
fn fac93_encaissement_refuse_pour_un_particulier() {
    let f = facture_emise(particulier(), vec![service("100")]);
    let e = ventiler(&f, d("120"), date(2026, 11, 20));
    assert!(matches!(
        e.verifier(&f, d("120")),
        Err(Error::Encaissement(_))
    ));
}

#[test]
fn fac93_encaissement_superieur_au_reste_du_ou_taux_absent_refuse() {
    let f = facture_emise(pro_fr(), vec![service("100")]);
    let e = ventiler(&f, d("120"), date(2026, 11, 20));
    assert!(e.verifier(&f, d("119.99")).is_err());
    e.verifier(&f, d("120")).unwrap();
    let mut autre = e.clone();
    autre.montants[0].taux_tva = Some(d("10"));
    assert!(autre.verifier(&f, d("120")).is_err());
    let mut avant = e;
    avant.date = date(2026, 11, 1);
    assert!(avant.verifier(&f, d("120")).is_err());
}

#[test]
fn fac93_paiements_de_services_hors_b2b_france_seulement() {
    let periode = periode_calendaire(date(2026, 11, 20), 1);
    let encs = [
        encaisse(&facture_emise(pro_belge(), vec![service("100")]), "120"),
        encaisse(&facture_emise(pro_fr(), vec![service("100")]), "120"),
        encaisse(
            &facture_emise(
                pro_belge(),
                vec![ligne("Sac", "1", "100", Some("20"), Nature::Bien)],
            ),
            "120",
        ),
    ];
    let er = ereporting_paiements(&sas(), &encs, periode, &regles()).unwrap();
    // B2B français : statut « encaissée » ; biens seuls : pas de paiement déclaré.
    assert_eq!(er.lignes.len(), 1);
    assert_eq!(er.lignes[0].pays_client, "BE");
    assert!(encaissement_a_transmettre(&encs[1].0, &regles()).unwrap());
    assert!(!encaissement_a_transmettre(&encs[0].0, &regles()).unwrap());
}

#[test]
fn fac93_paiements_des_particuliers_signales_absents() {
    let periode = periode_calendaire(date(2026, 11, 20), 1);
    let er = ereporting_paiements(&sas(), &[], periode, &regles()).unwrap();
    assert!(er.manques.iter().any(|m| m.contains("particuliers")));
}

#[test]
fn fac93_aucun_paiement_declare_avec_option_debits() {
    let vendeur = Entreprise {
        option_debits: true,
        ..sas()
    };
    let doc = emis(
        facture(date(2026, 11, 2), pro_belge(), vec![service("100")]),
        4,
        "F2026-000004",
        Statut::Validee,
    );
    let f = fige_emis(&vendeur, &doc);
    let encs = [encaisse(&f, "120")];
    let er = ereporting_paiements(
        &vendeur,
        &encs,
        periode_calendaire(date(2026, 11, 20), 1),
        &regles(),
    )
    .unwrap();
    assert!(er.lignes.is_empty());
}

#[test]
fn fac93_aucun_paiement_declare_en_autoliquidation() {
    let mut doc = facture(date(2026, 11, 2), pro_belge(), vec![service("100")]);
    doc.motif_tva = Some(MotifTva::Autoliquidation);
    let f = fige_emis(&sas(), &emis(doc, 5, "F2026-000005", Statut::Validee));
    let encs = [(
        f.clone(),
        ventiler(&f, f.totaux.total_ttc, date(2026, 11, 20)),
    )];
    let er = ereporting_paiements(
        &sas(),
        &encs,
        periode_calendaire(date(2026, 11, 20), 1),
        &regles(),
    )
    .unwrap();
    assert!(er.lignes.is_empty());
}

#[test]
fn fac93_facture_mixte_part_des_services_signalee() {
    let f = facture_emise(pro_belge(), mixte());
    let encs = [encaisse(&f, "1727.50")];
    let er = ereporting_paiements(
        &sas(),
        &encs,
        periode_calendaire(date(2026, 11, 20), 1),
        &regles(),
    )
    .unwrap();
    assert_eq!(er.lignes.len(), 1);
    assert!(er.manques.iter().any(|m| m.contains("mixte")));
}

#[test]
fn regles_a_renouveler_signale_le_taux_qui_expire() {
    let r = regles();
    let cles = |j| -> Vec<String> {
        regles_a_renouveler(&r, j, 30)
            .into_iter()
            .map(|(c, _)| c)
            .collect()
    };
    assert!(!cles(date(2026, 11, 30)).contains(&"taux.penalites_bce_plus_10".to_string()));
    let dec = cles(date(2026, 12, 1));
    assert!(dec.contains(&"taux.penalites_bce_plus_10".to_string()));
    // Une clé remplacée par une période suivante n'est pas signalée.
    let mut r2 = r.clone();
    r2.ajouter(Regle {
        cle: "taux.penalites_bce_plus_10".into(),
        valide_du: date(2027, 1, 1),
        valide_au: Some(date(2027, 6, 30)),
        valeur: "13.00".into(),
        source: Source::Utilisateur,
    })
    .unwrap();
    assert!(
        !regles_a_renouveler(&r2, date(2026, 12, 1), 30)
            .iter()
            .any(|(c, _)| c == "taux.penalites_bce_plus_10")
    );
}

#[test]
fn fac93_avoir_dans_l_ereporting_des_transactions() {
    let f = facture_emise(particulier(), mixte());
    let avoir = f
        .document
        .avoir(
            f.document.reference(f.totaux.total_ttc).unwrap(),
            date(2026, 11, 10),
        )
        .unwrap();
    let avoir = emis(avoir, 4, "A2026-000001", Statut::Validee);
    let avoir = fige_emis(&sas(), &avoir);
    let periode = periode_calendaire(date(2026, 11, 2), 1);
    let er =
        ereporting_transactions(&sas(), &[f.clone(), avoir.clone()], periode, &regles()).unwrap();
    assert_eq!(er.lignes.len(), 2);
    let l = er
        .lignes
        .iter()
        .find(|l| l.type_document == TypeDocument::Avoir)
        .expect("l'avoir figure dans l'e-reporting");
    assert_eq!(l.numero, "A2026-000001");
    assert_eq!(l.date, date(2026, 11, 10));
    let total: rust_decimal::Decimal = l.montants.iter().map(|m| m.ttc).sum();
    assert_eq!(total, avoir.totaux.total_ttc);
    // Hors période d'émission de l'avoir : seule la facture reste.
    let seule = ereporting_transactions(
        &sas(),
        &[f, avoir],
        Periode {
            du: date(2026, 11, 1),
            au: date(2026, 11, 9),
        },
        &regles(),
    )
    .unwrap();
    assert_eq!(seule.lignes.len(), 1);
}

#[test]
fn fac93_ventilation_taux_absent_franchise_tva_nulle() {
    let doc = emis(
        facture(
            date(2026, 11, 2),
            pro_fr(),
            vec![ligne("Prestation", "1", "100", None, Nature::Service)],
        ),
        5,
        "F2026-000005",
        Statut::Validee,
    );
    let f = fige_emis(&micro_franchise(), &doc);
    let e = ventiler(&f, d("100"), date(2026, 11, 20));
    assert_eq!(e.montants.len(), 1);
    assert_eq!(e.montants[0].taux_tva, None);
    assert_eq!((e.montants[0].ttc, e.montants[0].tva), (d("100"), d("0")));
    e.verifier(&f, d("100")).unwrap();
}

#[test]
fn fac93_ventilation_montant_zero_sans_ligne() {
    let f = facture_emise(pro_fr(), mixte());
    let e = ventiler(&f, d("0"), date(2026, 11, 20));
    assert!(e.montants.is_empty());
    assert_eq!(e.total_ttc(), d("0"));
}

#[test]
fn periode_calendaire_fin_d_annee_et_fevrier_bissextile() {
    let j = |a, m, jr| date(a, m, jr);
    let p = |du, au| Periode { du, au };
    // Fin d'année : la période ne déborde jamais sur l'année suivante.
    assert_eq!(
        periode_calendaire(j(2026, 12, 31), 1),
        p(j(2026, 12, 1), j(2026, 12, 31))
    );
    assert_eq!(
        periode_calendaire(j(2026, 12, 31), 3),
        p(j(2026, 10, 1), j(2026, 12, 31))
    );
    assert_eq!(
        periode_calendaire(j(2026, 12, 31), 12),
        p(j(2026, 1, 1), j(2026, 12, 31))
    );
    // 2028 est bissextile, 2027 non.
    assert_eq!(
        periode_calendaire(j(2028, 2, 29), 1),
        p(j(2028, 2, 1), j(2028, 2, 29))
    );
    assert_eq!(
        periode_calendaire(j(2028, 1, 15), 2),
        p(j(2028, 1, 1), j(2028, 2, 29))
    );
    assert_eq!(
        periode_calendaire(j(2027, 2, 28), 1),
        p(j(2027, 2, 1), j(2027, 2, 28))
    );
    // Périodicités hors bornes ramenées à 1..=12.
    assert_eq!(
        periode_calendaire(j(2027, 5, 10), 0),
        p(j(2027, 5, 1), j(2027, 5, 31))
    );
    assert_eq!(
        periode_calendaire(j(2027, 5, 10), 99),
        p(j(2027, 1, 1), j(2027, 12, 31))
    );
    assert!(periode_calendaire(j(2028, 2, 29), 1).contient(j(2028, 2, 29)));
    assert!(!periode_calendaire(j(2028, 2, 29), 1).contient(j(2028, 3, 1)));
}

#[test]
fn regles_a_renouveler_cle_terminee_sans_successeur_signalee() {
    let mut r = regles();
    r.ajouter(Regle {
        cle: "taux.test_termine".into(),
        valide_du: date(2026, 1, 1),
        valide_au: Some(date(2026, 6, 30)),
        valeur: "1".into(),
        source: Source::Utilisateur,
    })
    .unwrap();
    let signalees = |j| regles_a_renouveler(&r, j, 30);
    // Déjà terminée sans suite : signalée, avec sa date de fin.
    assert!(
        signalees(date(2026, 12, 8))
            .iter()
            .any(|(c, fin)| c == "taux.test_termine" && *fin == date(2026, 6, 30))
    );
    // Fin dans plus de 30 jours : pas encore.
    assert!(
        !signalees(date(2026, 5, 30))
            .iter()
            .any(|(c, _)| c == "taux.test_termine")
    );
    assert!(
        signalees(date(2026, 5, 31))
            .iter()
            .any(|(c, _)| c == "taux.test_termine")
    );
}
