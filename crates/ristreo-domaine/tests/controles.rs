//! Contrôles bloquants : un test par case de DEVIS §10 et de FACTURE §17 (hors J2).
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

fn jour() -> chrono::NaiveDate {
    date(2026, 12, 8)
}

fn ids_anomalies(e: &Entreprise, doc: &Document) -> Vec<String> {
    controler(e, doc, &regles())
        .into_iter()
        .map(|a| a.id)
        .collect()
}

fn bloque(e: &Entreprise, doc: &Document, id: &str) -> bool {
    ids_anomalies(e, doc).iter().any(|i| i == id)
}

/// Devis bâtiment complet pour un particulier, sans anomalie.
fn devis_batiment_complet() -> Document {
    let mut mo = service("54");
    mo.categorie_travaux = Some(CategorieTravaux::MainOeuvre);
    let mut doc = devis(jour(), particulier(), vec![mo]);
    doc.delai_execution = Some("sous 15 jours".into());
    doc.dechets = Some("évacuation en déchetterie, 40 € TTC".into());
    doc
}

#[test]
fn documents_complets_sans_anomalie() {
    assert_eq!(
        ids_anomalies(&btp(), &devis_batiment_complet()),
        Vec::<String>::new()
    );
    assert_eq!(
        ids_anomalies(&sas(), &facture(jour(), pro_fr(), vec![service("1000")])),
        Vec::<String>::new()
    );
}

// --- FACTURE §17 ---

#[test]
fn f17_identite_vendeur_complete_selon_la_forme() {
    let doc = facture(jour(), pro_fr(), vec![service("100")]);
    let mut e = sas();
    e.capital = None;
    e.rcs_ville = None;
    assert!(bloque(&e, &doc, "F-13") && bloque(&e, &doc, "F-14"));
    let mut e = micro_franchise();
    e.siren = None;
    e.siret = None;
    assert!(bloque(&e, &doc, "F-12"));
    e.siret_en_cours = true;
    assert!(!bloque(&e, &doc, "F-12"));
    let mut e = sas();
    e.adresse_siege = Adresse::default();
    assert!(bloque(&e, &doc, "F-10"));
}

#[test]
fn f17_regime_de_tva_defini_a_la_date() {
    let mut e = sas();
    e.regimes_tva.clear();
    assert!(bloque(
        &e,
        &facture(jour(), pro_fr(), vec![service("100")]),
        "DEVIS §4"
    ));
}

#[test]
fn f17_identite_client_et_siren_selon_date_et_taille() {
    let mut doc = facture(jour(), pro_fr(), vec![service("100")]);
    doc.client = None;
    assert!(bloque(&sas(), &doc, "F-30"));
    // F-32 : PME, SIREN client obligatoire à partir du 01/09/2027 seulement.
    let mut sans_siren = pro_fr();
    sans_siren.siren = None;
    let avant = facture(jour(), sans_siren.clone(), vec![service("100")]);
    assert!(!bloque(&sas(), &avant, "F-32"));
    let mut regles = regles();
    regles
        .ajouter(Regle {
            cle: "taux.penalites_bce_plus_10".into(),
            valide_du: date(2027, 1, 1),
            valide_au: None,
            valeur: "12".into(),
            source: Source::Utilisateur,
        })
        .unwrap();
    let veille = facture(date(2027, 8, 31), sans_siren.clone(), vec![service("100")]);
    let jour_j = facture(date(2027, 9, 1), sans_siren, vec![service("100")]);
    let a = |doc: &Document| {
        controler(&sas(), doc, &regles)
            .iter()
            .any(|a| a.id == "F-32")
    };
    assert!(!a(&veille));
    assert!(a(&jour_j));
    // ETI : dès le 01/09/2026.
    let mut eti = sas();
    eti.taille = Taille::Eti;
    assert!(bloque(&eti, &avant, "F-32"));
}

#[test]
fn f17_chaque_ligne_designation_quantite_prix_taux() {
    let mut l = service("100");
    l.designation.clear();
    l.quantite = d("0");
    l.taux_tva = None;
    let doc = facture(jour(), pro_fr(), vec![l]);
    for id in ["F-40", "F-41", "F-43"] {
        assert!(bloque(&sas(), &doc, id), "{id}");
    }
    let mut taux_inconnu = service("100");
    taux_inconnu.taux_tva = Some(d("19.6"));
    assert!(bloque(
        &sas(),
        &facture(jour(), pro_fr(), vec![taux_inconnu]),
        "F-43"
    ));
    assert!(bloque(&sas(), &facture(jour(), pro_fr(), vec![]), "F-40"));
}

#[test]
fn f17_franchise_aucune_tva_meme_avec_taux_saisi() {
    // Les taux de la Carte sont ignorés en franchise : pas d'anomalie, TVA nulle.
    let doc = facture(jour(), pro_fr(), vec![service("100")]);
    assert!(controler(&micro_franchise(), &doc, &regles()).is_empty());
    assert_eq!(fige(&micro_franchise(), &doc).totaux.total_tva, d("0"));
}

#[test]
fn f17_autoliquidation_et_intracommunautaire_tva_des_deux_parties() {
    let mut client = pro_fr();
    client.num_tva = None;
    let mut doc = facture(jour(), client, vec![service("100")]);
    doc.motif_tva = Some(MotifTva::Autoliquidation);
    let mut e = sas();
    e.num_tva = None;
    assert!(bloque(&e, &doc, "F-31"));
    assert!(
        bloque(&e, &doc, "F-16"),
        "n° TVA vendeur exigé même sous 150 € HT"
    );
}

#[test]
fn f17_b2b_echeance_escompte_penalites_40_euros_et_plafond_de_delai() {
    let mut doc = facture(jour(), pro_fr(), vec![service("100")]);
    let f = fige(&sas(), &doc);
    assert!(f.date_echeance.is_some());
    for id in ["F-51", "F-52", "F-53"] {
        assert!(ids(&f).contains(&id));
    }
    doc.delai_paiement_jours = 60;
    assert!(!bloque(&sas(), &doc, "FACTURE §3"));
    doc.delai_paiement_jours = 61;
    assert!(bloque(&sas(), &doc, "FACTURE §3"));
    doc.delai_paiement_jours = 46;
    doc.fin_de_mois = true;
    assert!(bloque(&sas(), &doc, "FACTURE §3"));
    // Taux de pénalités introuvable à la date : bloquant, avec la clé à compléter.
    let apres = facture(date(2027, 1, 4), pro_fr(), vec![service("100")]);
    assert!(bloque(&sas(), &apres, "regles"));
}

#[test]
fn f17_b2c_pas_de_40_euros_mediateur_garantie() {
    let mut bien = ligne("Moulin", "1", "200", Some("20"), Nature::Bien);
    bien.garantie_conformite = true;
    let doc = facture(jour(), particulier(), vec![bien]);
    let f = fige(&sas(), &doc);
    assert!(!ids(&f).contains(&"F-53"));
    assert!(ids(&f).contains(&"FACTURE §6"));
    let mut e = sas();
    e.mediateur = None;
    assert!(bloque(&e, &doc, "D-22"));
}

// --- DEVIS §10 ---

#[test]
fn d10_identite_emetteur_complete_et_ei() {
    let mut e = micro_franchise();
    e.denomination.clear();
    let doc = devis(jour(), pro_fr(), vec![service("100")]);
    assert!(bloque(&e, &doc, "F-10"));
    assert_eq!(
        fige(&micro_franchise(), &doc).vendeur_nom,
        "Camille Roux EI"
    );
}

#[test]
fn d10_client_nomme() {
    let mut client = pro_fr();
    client.nom = " ".into();
    assert!(bloque(
        &sas(),
        &devis(jour(), client, vec![service("100")]),
        "F-30"
    ));
}

#[test]
fn d10_date_et_validite_renseignees() {
    let mut doc = devis(jour(), pro_fr(), vec![service("100")]);
    doc.date_validite = None;
    assert!(bloque(&sas(), &doc, "D-04"));
    doc.date_validite = Some(date(2026, 12, 1));
    assert!(bloque(&sas(), &doc, "D-04"));
}

#[test]
fn d10_chaque_ligne_designation_quantite_unite_prix() {
    let mut l = service("100");
    l.unite.clear();
    assert!(bloque(&sas(), &devis(jour(), pro_fr(), vec![l]), "D-41"));
}

#[test]
fn d10_regime_de_tva_coherent_franchise() {
    let f = fige(
        &micro_franchise(),
        &devis(jour(), pro_fr(), vec![service("100")]),
    );
    assert_eq!(f.totaux.total_tva, d("0"));
    assert!(contient(&f, "293 B"));
}

#[test]
fn d10_taux_reduit_travaux_refuse_hors_v1() {
    let mut doc = devis_batiment_complet();
    doc.lignes[0].taux_tva = Some(d("10"));
    assert!(bloque(&btp(), &doc, "DEVIS §5"));
}

#[test]
fn d10_batiment_taux_horaire_deplacement_dechets_assurance_main_d_oeuvre() {
    let mut e = btp();
    e.taux_horaire_ttc = None;
    e.frais_deplacement = None;
    e.assurance = None;
    let mut doc = devis_batiment_complet();
    doc.dechets = None;
    doc.lignes[0].categorie_travaux = None;
    let ids = ids_anomalies(&e, &doc);
    for id in ["DEVIS §5", "D-70", "F-19", "D-44"] {
        assert!(ids.iter().any(|i| i == id), "{id} absent de {ids:?}");
    }
    assert_eq!(ids.iter().filter(|i| *i == "DEVIS §5").count(), 2);
}

#[test]
fn d10_b2c_prix_ttc_delai_d_execution_mediateur_contact() {
    let mut doc = devis_batiment_complet();
    doc.delai_execution = None;
    let mut e = btp();
    e.mediateur = None;
    e.email = None;
    let ids = ids_anomalies(&e, &doc);
    for id in ["D-50", "D-22", "D-20"] {
        assert!(ids.iter().any(|i| i == id), "{id}");
    }
    assert!(fige(&btp(), &devis_batiment_complet()).prix_ttc);
}

#[test]
fn d10_hors_etablissement_retractation_jointe_pas_d_acompte() {
    let mut doc = devis_batiment_complet();
    doc.hors_etablissement = true;
    assert!(fige(&btp(), &doc).formulaire_retractation.is_some());
    doc.acompte = Some(Acompte {
        pourcentage: d("30"),
        qualification: QualificationAcompte::Acompte,
    });
    assert!(bloque(&btp(), &doc, "D-82"));
}

#[test]
fn d10_acompte_ou_arrhes_qualifie() {
    // La qualification est imposée par le type `Acompte` ; le pourcentage est contrôlé.
    let mut doc = devis(jour(), pro_fr(), vec![service("100")]);
    doc.acompte = Some(Acompte {
        pourcentage: d("120"),
        qualification: QualificationAcompte::Acompte,
    });
    assert!(bloque(&sas(), &doc, "D-52"));
}

#[test]
fn br_e_02_franchise_sans_numero_de_tva_bloque_la_facture_electronique() {
    let mut e = micro_franchise();
    e.num_tva = None;
    let doc = facture(date(2026, 12, 8), pro_fr(), vec![service("100")]);
    let anomalies = controler(&e, &doc, &regles());
    assert!(anomalies.iter().any(|a| a.id == "BR-E-02"), "{anomalies:?}");
    // Le devis n'est pas une facture électronique : non concerné.
    let devis = devis(date(2026, 12, 8), particulier(), vec![service("100")]);
    assert!(
        !controler(&e, &devis, &regles())
            .iter()
            .any(|a| a.id == "BR-E-02")
    );
}

#[test]
fn f32_controle_bloquant_micro_et_pme_31_08_2027_et_01_09_2027() {
    let mut sans_siren = pro_fr();
    sans_siren.siren = None;
    let a = |e: &Entreprise, jour| {
        let doc = facture(jour, sans_siren.clone(), vec![service("100")]);
        controler(e, &doc, &regles()).iter().any(|a| a.id == "F-32")
    };
    for (nom, e) in [("micro", micro_franchise()), ("pme", sas())] {
        assert!(!a(&e, date(2027, 8, 31)), "{nom} : veille");
        assert!(a(&e, date(2027, 9, 1)), "{nom} : jour du changement");
    }
}
