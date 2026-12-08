//! Mentions couvertes en J1 : un test par identifiant (J1.md, « Mentions couvertes en J1 »).
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

const JOUR: (i32, u32, u32) = (2026, 12, 8);

fn jour() -> chrono::NaiveDate {
    date(JOUR.0, JOUR.1, JOUR.2)
}

// --- Facture : document (FACTURE §2.1) ---

#[test]
fn f01_f02_f05_date_numero_et_titre() {
    let f = fige(&sas(), &facture(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(f.document.date_emission, jour());
    assert_eq!(f.numero(), Some("F2026-000001"));
    assert_eq!(f.titre, "Facture");
}

#[test]
fn f03_date_de_prestation_si_differente() {
    let mut doc = facture(jour(), pro_fr(), vec![service("100")]);
    doc.date_operation = Some(jour());
    assert!(!ids(&fige(&sas(), &doc)).contains(&"F-03"));
    doc.date_operation = Some(date(2026, 11, 30));
    assert_eq!(
        texte(&fige(&sas(), &doc), "F-03"),
        Some("Date de la vente ou de la prestation : 30/11/2026")
    );
}

#[test]
fn f04_bon_de_commande() {
    let mut doc = facture(jour(), pro_fr(), vec![service("100")]);
    doc.bon_commande = Some("BC-77".into());
    assert_eq!(
        texte(&fige(&sas(), &doc), "F-04"),
        Some("Bon de commande n° BC-77")
    );
}

// --- Vendeur (FACTURE §2.2, DEVIS §3.2) ---

#[test]
fn f10_d10_nom_et_adresses_du_vendeur_figes() {
    let mut e = sas();
    e.adresse_facturation = Some(adresse("BP 12", "34001", "Montpellier", "FR"));
    let f = fige(&e, &facture(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(f.vendeur_nom, "Brûlerie des Remparts");
    assert_eq!(f.vendeur.adresse_siege.ville, "Montpellier");
    assert!(f.vendeur.adresse_facturation.is_some());
}

#[test]
fn f11_d11_ei_accole_au_nom() {
    let f = fige(
        &micro_franchise(),
        &facture(jour(), pro_fr(), vec![service("100")]),
    );
    assert_eq!(f.vendeur_nom, "Camille Roux EI");
    let mut e = micro_franchise();
    e.denomination = "Camille Roux EI".into();
    assert_eq!(
        fige(&e, &facture(jour(), pro_fr(), vec![])).vendeur_nom,
        "Camille Roux EI"
    );
}

#[test]
fn f12_d12_siret_ou_en_cours_d_attribution() {
    let f = fige(&sas(), &facture(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(texte(&f, "F-12"), Some("SIRET 90000000100012"));
    let mut e = sas();
    e.siren = None;
    e.siret = None;
    e.siret_en_cours = true;
    let f = fige(&e, &facture(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(texte(&f, "F-12"), Some("SIRET en cours d'attribution"));
}

#[test]
fn f13_f14_d13_d14_rcs_forme_et_capital() {
    let f = fige(&sas(), &devis(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(texte(&f, "F-13"), Some("RCS Montpellier 900000001"));
    assert_eq!(
        texte(&f, "F-14"),
        Some("SAS au capital de 10\u{a0}000,00\u{a0}€")
    );
    let micro = fige(
        &micro_franchise(),
        &devis(jour(), pro_fr(), vec![service("100")]),
    );
    assert!(!ids(&micro).contains(&"F-14"));
}

#[test]
fn f15_d15_en_liquidation() {
    let mut e = sas();
    e.en_liquidation = true;
    assert_eq!(
        texte(&fige(&e, &facture(jour(), pro_fr(), vec![])), "F-15"),
        Some("En liquidation")
    );
    assert!(!ids(&fige(&sas(), &facture(jour(), pro_fr(), vec![]))).contains(&"F-15"));
}

#[test]
fn d16_d17_d18_par_champ_personnalise() {
    // Locataire-gérant, contrat d'appui, société étrangère : champs personnalisés en J1.
    let mut e = sas();
    e.champs_personnalises.push(ChampPersonnalise {
        libelle: "Locataire-gérant".into(),
        valeur: "fonds de Mme X".into(),
        sur_devis: true,
        sur_factures: false,
    });
    assert!(contient(
        &fige(&e, &devis(jour(), pro_fr(), vec![])),
        "Locataire-gérant : fonds de Mme X"
    ));
    assert!(!contient(
        &fige(&e, &facture(jour(), pro_fr(), vec![])),
        "Locataire-gérant"
    ));
}

#[test]
fn f16_d19_numero_de_tva_du_vendeur() {
    let f = fige(&sas(), &facture(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(
        texte(&f, "F-16"),
        Some("N° TVA intracommunautaire : FR68900000001")
    );
}

#[test]
fn f19_d21_assurance_professionnelle() {
    let f = fige(&btp(), &devis(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(
        texte(&f, "F-19"),
        Some(
            "Assurance professionnelle : Assureur fictif, 1 place X, 75000 Paris, contrat DEC-123, couverture géographique : France métropolitaine"
        )
    );
}

#[test]
fn d20_telephone_et_email_du_vendeur_figes() {
    let f = fige(&sas(), &devis(jour(), particulier(), vec![service("100")]));
    assert!(f.vendeur.telephone.is_some() && f.vendeur.email.is_some());
}

#[test]
fn d22_mediateur_pour_un_particulier_seulement() {
    let f = fige(&sas(), &devis(jour(), particulier(), vec![service("100")]));
    assert_eq!(
        texte(&f, "D-22"),
        Some("Médiateur de la consommation : Médiateur fictif (mediateur.example.fr)")
    );
    assert!(!ids(&fige(&sas(), &devis(jour(), pro_fr(), vec![]))).contains(&"D-22"));
}

#[test]
fn d23_profession_reglementee() {
    let mut e = sas();
    e.profession_reglementee = Some("Ordre des architectes, n° 12345".into());
    assert_eq!(
        texte(&fige(&e, &devis(jour(), pro_fr(), vec![])), "D-23"),
        Some("Ordre des architectes, n° 12345")
    );
}

// --- Client (FACTURE §2.3, DEVIS §3.3) ---

#[test]
fn f30_d30_d31_f32_d33_client_fige_avec_siren_et_tva() {
    let f = fige(&sas(), &facture(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(f.client.nom, "Café Lumière SARL");
    assert!(f.client.adresse_facturation().is_some());
    assert_eq!(f.client.siren.as_deref(), Some("900000002"));
    assert_eq!(f.client.num_tva.as_deref(), Some("FR71900000002"));
}

#[test]
fn f33_d32_adresse_de_livraison_ou_lieu_d_execution() {
    let mut doc = facture(jour(), pro_fr(), vec![service("100")]);
    doc.adresse_livraison = Some(adresse("Entrepôt 4", "34070", "Montpellier", "FR"));
    assert_eq!(
        texte(&fige(&sas(), &doc), "F-33"),
        Some("Adresse de livraison : Entrepôt 4, 34070 Montpellier")
    );
    doc.type_document = TypeDocument::Devis;
    assert_eq!(
        texte(&fige(&sas(), &doc), "D-32"),
        Some("Lieu d'exécution : Entrepôt 4, 34070 Montpellier")
    );
}

// --- Lignes et totaux (FACTURE §2.4, DEVIS §3.4) ---

#[test]
fn f40_a_f43_d40_a_d43_lignes_figees_avec_taux() {
    let f = fige(&sas(), &facture(jour(), pro_fr(), vec![service("100")]));
    let l = &f.document.lignes[0];
    assert_eq!(l.designation, "Prestation de conseil");
    assert_eq!(
        (l.quantite, l.unite.as_str(), l.prix_unitaire_ht),
        (d("1"), "unité", d("100"))
    );
    assert_eq!(libelle_taux(l.taux_tva), "20\u{a0}%");
}

#[test]
fn d44_main_d_oeuvre_et_fournitures_distinguees() {
    let mut mo = service("54");
    mo.categorie_travaux = Some(CategorieTravaux::MainOeuvre);
    let mut fourniture = ligne("Disjoncteur", "2", "40", Some("20"), Nature::Bien);
    fourniture.categorie_travaux = Some(CategorieTravaux::Fournitures);
    let f = fige(&btp(), &devis(jour(), pro_fr(), vec![mo, fourniture]));
    assert_eq!(
        f.document.lignes[0].categorie_travaux,
        Some(CategorieTravaux::MainOeuvre)
    );
    assert_eq!(
        f.document.lignes[1].categorie_travaux,
        Some(CategorieTravaux::Fournitures)
    );
}

#[test]
fn f45_d45_frais_de_deplacement_en_ligne() {
    let deplacement = ligne(
        "Frais de déplacement",
        "1",
        "25",
        Some("20"),
        Nature::Service,
    );
    let f = fige(
        &btp(),
        &devis(jour(), pro_fr(), vec![service("100"), deplacement]),
    );
    assert_eq!(f.totaux.total_ht, d("125.00"));
}

#[test]
fn f44_d46_remises() {
    let mut l = service("100");
    l.remise_pct = Some(d("10"));
    let mut doc = facture(jour(), pro_fr(), vec![l]);
    doc.remise_globale = Some(Remise::Montant(d("10")));
    let f = fige(&sas(), &doc);
    assert_eq!(f.totaux.total_lignes_ht, d("90.00"));
    assert_eq!(f.totaux.remise_globale, d("10.00"));
    assert_eq!(f.totaux.total_ht, d("80.00"));
}

#[test]
fn f46_f47_d47_totaux_par_taux() {
    let f = fige(
        &sas(),
        &facture(
            jour(),
            pro_fr(),
            vec![
                service("100"),
                ligne("Café", "2", "10", Some("5.5"), Nature::Bien),
            ],
        ),
    );
    assert_eq!(f.totaux.par_taux.len(), 2);
    assert_eq!(f.totaux.total_ht, d("120.00"));
    assert_eq!(f.totaux.total_tva, d("21.10"));
    assert_eq!(f.totaux.total_ttc, d("141.10"));
}

#[test]
fn f48_nature_des_operations() {
    let services = fige(&sas(), &facture(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(
        texte(&services, "F-48"),
        Some("Nature des opérations : prestation de services")
    );
    let mixte = fige(
        &sas(),
        &facture(
            jour(),
            pro_fr(),
            vec![
                service("100"),
                ligne("Café", "1", "10", Some("5.5"), Nature::Bien),
            ],
        ),
    );
    assert_eq!(
        texte(&mixte, "F-48"),
        Some("Nature des opérations : livraison de biens et prestation de services")
    );
}

#[test]
fn f49_option_sur_les_debits() {
    let mut e = sas();
    e.option_debits = true;
    assert_eq!(
        texte(
            &fige(&e, &facture(jour(), pro_fr(), vec![service("1")])),
            "F-49"
        ),
        Some("Option pour le paiement de la taxe d'après les débits")
    );
    assert!(!ids(&fige(&sas(), &facture(jour(), pro_fr(), vec![]))).contains(&"F-49"));
}

// --- Règlement (FACTURE §2.5, D-55) ---

#[test]
fn f50_echeance_a_30_jours_par_defaut() {
    let f = fige(&sas(), &facture(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(f.date_echeance, Some(date(2027, 1, 7)));
}

#[test]
fn f51_escompte_neant_ou_conditions() {
    let mut doc = facture(jour(), pro_fr(), vec![service("100")]);
    let f = fige(&sas(), &doc);
    assert_eq!(
        texte(&f, "F-51"),
        Some("Escompte pour paiement anticipé : néant")
    );
    assert_eq!(
        f.mentions
            .iter()
            .find(|m| m.id == "F-51")
            .unwrap()
            .code
            .as_deref(),
        Some("AAB")
    );
    doc.escompte = Some("2 % sous 10 jours".into());
    assert_eq!(
        texte(&fige(&sas(), &doc), "F-51"),
        Some("Escompte pour paiement anticipé : 2 % sous 10 jours")
    );
}

#[test]
fn f52_f53_penalites_et_40_euros_en_b2b() {
    let f = fige(&sas(), &facture(jour(), pro_fr(), vec![service("100")]));
    assert_eq!(
        texte(&f, "F-52"),
        Some("Pénalités de retard : 12,40 % l'an (taux de la BCE majoré de 10 points)")
    );
    assert_eq!(
        texte(&f, "F-53"),
        Some(
            "Indemnité forfaitaire pour frais de recouvrement en cas de retard de paiement : 40 €"
        )
    );
    let codes: Vec<_> = f
        .mentions
        .iter()
        .filter_map(|m| m.code.as_deref())
        .collect();
    assert_eq!(codes, ["AAB", "PMD", "PMT"]);
}

#[test]
fn f53_indemnite_40_absente_pour_particulier() {
    let f = fige(
        &sas(),
        &facture(jour(), particulier(), vec![service("100")]),
    );
    assert!(!ids(&f).contains(&"F-53"));
    assert!(!ids(&f).contains(&"F-52"));
}

#[test]
fn d55_devis_b2b_reprend_penalites_indemnite_et_escompte() {
    let f = fige(&sas(), &devis(jour(), pro_fr(), vec![service("100")]));
    for id in ["F-51", "F-52", "F-53"] {
        assert!(ids(&f).contains(&id), "{id} absent du devis B2B");
    }
}

// --- TVA (FACTURE §4.1 et §5) ---

#[test]
fn facture_s4_franchise_aucune_tva_et_mention() {
    let f = fige(
        &micro_franchise(),
        &facture(jour(), pro_fr(), vec![service("100")]),
    );
    assert_eq!(f.totaux.total_tva, d("0"));
    assert_eq!(
        texte(&f, "FACTURE §4.1"),
        Some("TVA non applicable, art. 293 B du CGI")
    );
    let ex = f.exoneration.unwrap();
    assert_eq!(
        (ex.categorie.as_str(), ex.code_motif.as_str()),
        ("E", "VATEX-FR-FRANCHISE")
    );
}

fn avec_motif(e: &Entreprise, client: Client, motif: MotifTva) -> DocumentFige {
    let mut doc = facture(jour(), client, vec![service("1000")]);
    doc.motif_tva = Some(motif);
    fige(e, &doc)
}

#[test]
fn facture_s5_autoliquidation_general_et_sous_traitance_btp() {
    for motif in [MotifTva::Autoliquidation, MotifTva::AutoliquidationBtp] {
        let f = avec_motif(&btp(), pro_fr(), motif);
        assert_eq!(texte(&f, "FACTURE §5"), Some("Autoliquidation"));
        assert_eq!(f.totaux.total_tva, d("0"));
        assert_eq!(f.exoneration.unwrap().categorie, "AE");
    }
}

#[test]
fn facture_s5_livraison_intracommunautaire() {
    let f = avec_motif(&sas(), pro_belge(), MotifTva::LivraisonIntracommunautaire);
    assert_eq!(
        texte(&f, "FACTURE §5"),
        Some("Exonération TVA, art. 262 ter-I du CGI")
    );
}

#[test]
fn facture_s5_exportation() {
    let f = avec_motif(&sas(), pro_belge(), MotifTva::Exportation);
    assert_eq!(
        texte(&f, "FACTURE §5"),
        Some("Exonération de TVA, art. 262 I du CGI")
    );
}

#[test]
fn facture_s5_services_b2b_ue_et_hors_ue() {
    let ue = avec_motif(&sas(), pro_belge(), MotifTva::ServiceUe);
    assert_eq!(texte(&ue, "FACTURE §5"), Some("Autoliquidation"));
    let hors_ue = avec_motif(&sas(), pro_belge(), MotifTva::ServiceHorsUe);
    assert_eq!(
        texte(&hors_ue, "FACTURE §5"),
        Some("TVA non applicable, art. 259, 1° du CGI")
    );
}

// --- FACTURE §6 ---

#[test]
fn facture_s6_garantie_legale_pour_un_bien_vendu_a_un_particulier() {
    let mut bien = ligne("Moulin à café", "1", "200", Some("20"), Nature::Bien);
    bien.garantie_conformite = true;
    let f = fige(&sas(), &facture(jour(), particulier(), vec![bien.clone()]));
    assert!(ids(&f).contains(&"FACTURE §6"));
    let pro = fige(&sas(), &facture(jour(), pro_fr(), vec![bien]));
    assert!(!ids(&pro).contains(&"FACTURE §6"));
}

#[test]
fn facture_s6_mediateur_et_assurance_sur_facture() {
    let f = fige(
        &btp(),
        &facture(jour(), particulier(), vec![service("100")]),
    );
    assert!(ids(&f).contains(&"D-22"));
    assert!(ids(&f).contains(&"F-19"));
}

// --- Devis (DEVIS §3, §5, §7) ---

#[test]
fn d01_d02_d03_d04_titre_numero_date_validite() {
    let doc = devis(jour(), pro_fr(), vec![service("100")]);
    let f = preparer(&sas(), &doc, &regles(), Some("D2026-000001".into())).unwrap();
    assert_eq!(f.titre, "Devis");
    assert_eq!(f.numero(), Some("D2026-000001"));
    assert_eq!(f.document.date_emission, jour());
    assert_eq!(f.document.date_validite, Some(date(2027, 1, 7)));
}

#[test]
fn d05_devis_gratuit_ou_payant() {
    let mut doc = devis(jour(), particulier(), vec![service("100")]);
    assert_eq!(texte(&fige(&btp(), &doc), "D-05"), Some("Devis gratuit"));
    doc.prix_devis = Some(d("45"));
    assert_eq!(
        texte(&fige(&btp(), &doc), "D-05"),
        Some("Devis payant : 45,00\u{a0}€ TTC")
    );
}

#[test]
fn devis_s5_taux_horaire_ttc_et_deplacement() {
    let f = fige(&btp(), &devis(jour(), particulier(), vec![service("100")]));
    assert!(contient(
        &f,
        "Taux horaire de main-d'œuvre : 54,00\u{a0}€ TTC"
    ));
    assert!(contient(
        &f,
        "Frais de déplacement : 30 € TTC par intervention"
    ));
}

#[test]
fn d50_d51_delai_et_modalites_de_paiement() {
    let mut doc = devis(jour(), particulier(), vec![service("100")]);
    doc.delai_execution = Some("sous 3 semaines".into());
    doc.conditions_paiement = Some("virement à réception".into());
    let f = fige(&sas(), &doc);
    assert_eq!(
        texte(&f, "D-50"),
        Some("Délai d'exécution : sous 3 semaines")
    );
    assert_eq!(
        texte(&f, "D-51"),
        Some("Modalités de paiement : virement à réception")
    );
}

#[test]
fn d52_acompte_ou_arrhes_qualifie_avec_montant() {
    let mut doc = devis(jour(), pro_fr(), vec![service("100")]);
    doc.acompte = Some(Acompte {
        pourcentage: d("30"),
        qualification: QualificationAcompte::Arrhes,
    });
    let texte_arrhes = texte(&fige(&sas(), &doc), "D-52").unwrap().to_string();
    // 30 % de 120,00 € TTC.
    assert!(texte_arrhes.starts_with("Arrhes de 30 % du total TTC, soit 36,00\u{a0}€"));
}

#[test]
fn d53_garanties_legales_pour_un_particulier() {
    assert!(ids(&fige(&sas(), &devis(jour(), particulier(), vec![]))).contains(&"D-53"));
    assert!(!ids(&fige(&sas(), &devis(jour(), pro_fr(), vec![]))).contains(&"D-53"));
}

#[test]
fn d54_conditions_generales_de_vente() {
    let mut e = sas();
    e.cgv = Some("jointes au devis".into());
    assert_eq!(
        texte(&fige(&e, &devis(jour(), pro_fr(), vec![])), "D-54"),
        Some("Conditions générales de vente : jointes au devis")
    );
}

#[test]
fn d60_bloc_bon_pour_accord() {
    let f = fige(&sas(), &devis(jour(), pro_fr(), vec![]));
    assert_eq!(f.acceptation.as_deref(), Some("Bon pour accord"));
    assert_eq!(
        fige(&sas(), &facture(jour(), pro_fr(), vec![])).acceptation,
        None
    );
}

#[test]
fn d70_d72_dechets_et_attestation_d_assurance_en_batiment() {
    let mut doc = devis(jour(), particulier(), vec![service("100")]);
    doc.dechets = Some("évacuation en déchetterie, 40 € TTC".into());
    let f = fige(&btp(), &doc);
    assert_eq!(
        texte(&f, "D-70"),
        Some("Gestion des déchets : évacuation en déchetterie, 40 € TTC")
    );
    assert!(ids(&f).contains(&"D-72"));
}

#[test]
fn d80_d82_d83_hors_etablissement_retractation_et_formulaire() {
    let mut doc = devis(jour(), particulier(), vec![service("100")]);
    doc.hors_etablissement = true;
    let f = preparer(&btp(), &doc, &regles(), Some("D2026-000004".into())).unwrap();
    assert!(texte(&f, "D-80").unwrap().contains("14 jours"));
    assert!(ids(&f).contains(&"D-82"));
    // D-83 : le devis remis (PDF) porte le formulaire, rempli avec le vendeur et le numéro.
    let formulaire = f.formulaire_retractation.unwrap();
    assert!(formulaire.contains("Électricité Garrigues"));
    assert!(formulaire.contains("D2026-000004"));
}

#[test]
fn d81_travaux_urgents_sans_retractation() {
    let mut doc = devis(jour(), particulier(), vec![service("100")]);
    doc.hors_etablissement = true;
    doc.travaux_urgents = true;
    let f = fige(&btp(), &doc);
    assert!(ids(&f).contains(&"D-81"));
    assert!(!ids(&f).contains(&"D-80"));
    assert_eq!(f.formulaire_retractation, None);
}

#[test]
fn d34_particulier_prix_affiches_ttc() {
    // DEVIS §3.4 : prix TTC pour un particulier (`[C]`, règle `devis.particulier.prix_ttc`).
    assert!(fige(&sas(), &devis(jour(), particulier(), vec![])).prix_ttc);
    assert!(!fige(&sas(), &devis(jour(), pro_fr(), vec![])).prix_ttc);
    assert_eq!(montant_ttc(d("100"), Some(d("20"))), d("120.00"));
}

#[test]
fn mention_introuvable_donne_une_erreur_actionnable() {
    // Le taux des pénalités du 1er semestre 2027 n'est pas encore connu.
    let err = preparer(
        &sas(),
        &facture(date(2027, 1, 4), pro_fr(), vec![]),
        &regles(),
        None,
    )
    .unwrap_err();
    assert!(err.to_string().contains("taux.penalites_bce_plus_10"));
    assert!(err.to_string().contains("écran Règles"));
}
