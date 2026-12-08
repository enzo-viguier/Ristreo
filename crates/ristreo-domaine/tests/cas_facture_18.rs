//! FACTURE §18 : cas de test du J1 (côté domaine). Les cas « modification d'une facture validée »
//! et « deux validations simultanées » sont dans `ristreo-stockage`. Seuil majoré et acompte/solde : J2.
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

#[test]
fn micro_en_franchise_au_31_12_2026_mention_293b_aucun_taux() {
    let f = fige(
        &micro_franchise(),
        &facture(date(2026, 12, 31), pro_fr(), vec![service("500")]),
    );
    assert!(contient(&f, "TVA non applicable, art. 293 B du CGI"));
    assert!(f.totaux.par_taux.iter().all(|t| t.taux_tva.is_none()));
    assert_eq!(f.totaux.total_ttc, f.totaux.total_ht);
}

#[test]
fn meme_entreprise_au_01_01_2027_mention_l233_3_cibs() {
    let mut regles = regles();
    // Taux des pénalités du 1er semestre 2027 saisi par l'utilisateur (non connu à ce jour).
    regles
        .ajouter(Regle {
            cle: "taux.penalites_bce_plus_10".into(),
            valide_du: date(2027, 1, 1),
            valide_au: Some(date(2027, 6, 30)),
            valeur: "12.15".into(),
            source: Source::Utilisateur,
        })
        .unwrap();
    let doc = facture(date(2027, 1, 1), pro_fr(), vec![service("500")]);
    let f = preparer(&micro_franchise(), &doc, &regles, None).unwrap();
    assert!(contient(&f, "TVA non applicable, article L. 233-3 du CIBS"));
    assert!(!contient(&f, "293 B"));
}

#[test]
fn sas_vers_pro_150_ht_numero_tva_omissible_40_present() {
    let mut e = sas();
    e.num_tva = None;
    let doc = facture(date(2026, 12, 8), pro_fr(), vec![service("150")]);
    let regles = regles();
    assert!(
        controler(&e, &doc, &regles).is_empty(),
        "n° TVA omissible à 150 € HT"
    );
    let f = preparer(&e, &doc, &regles, None).unwrap();
    assert!(texte(&f, "F-53").is_some());
    // Au-delà de 150 € HT, le n° de TVA redevient obligatoire.
    let doc = facture(date(2026, 12, 8), pro_fr(), vec![service("150.01")]);
    assert!(controler(&e, &doc, &regles).iter().any(|a| a.id == "F-16"));
}

#[test]
fn sous_traitant_btp_redevable_ht_seul_autoliquidation() {
    let mut doc = facture(date(2026, 12, 8), pro_fr(), vec![service("1000")]);
    doc.motif_tva = Some(MotifTva::AutoliquidationBtp);
    let f = fige(&btp(), &doc);
    assert_eq!(f.totaux.total_tva, d("0"));
    assert_eq!(f.totaux.total_ttc, d("1000"));
    assert!(contient(&f, "Autoliquidation"));
}

#[test]
fn sous_traitant_btp_en_franchise_mention_de_franchise() {
    let mut e = btp();
    e.regimes_tva = vec![PeriodeRegime {
        regime: RegimeTva::Franchise,
        depuis: date(2024, 1, 1),
    }];
    let mut doc = facture(date(2026, 12, 8), pro_fr(), vec![service("1000")]);
    doc.motif_tva = Some(MotifTva::AutoliquidationBtp);
    let f = fige(&e, &doc);
    assert!(contient(&f, "TVA non applicable, art. 293 B du CGI"));
    assert!(!contient(&f, "Autoliquidation"));
}

#[test]
fn vente_de_biens_a_un_pro_belge_exoneration_262_ter_deux_numeros_tva() {
    let mut doc = facture(
        date(2026, 12, 8),
        pro_belge(),
        vec![ligne(
            "Torréfacteur 5 kg",
            "1",
            "8000",
            Some("20"),
            Nature::Bien,
        )],
    );
    doc.motif_tva = Some(MotifTva::LivraisonIntracommunautaire);
    let f = fige(&sas(), &doc);
    assert!(contient(&f, "Exonération TVA, art. 262 ter-I du CGI"));
    assert_eq!(f.totaux.total_tva, d("0"));
    assert!(f.vendeur.num_tva.is_some() && f.client.num_tva.is_some());
    // Sans n° de TVA client : contrôle bloquant.
    let mut sans = doc.clone();
    sans.client.as_mut().unwrap().num_tva = None;
    assert!(
        controler(&sas(), &sans, &regles())
            .iter()
            .any(|a| a.id == "F-31")
    );
}

#[test]
fn particulier_ni_40_euros_ni_siren_client() {
    let f = fige(
        &sas(),
        &facture(date(2026, 12, 8), particulier(), vec![service("100")]),
    );
    assert!(!contient(&f, "40 €"));
    assert_eq!(f.client.siren, None);
    assert!(
        controler(
            &sas(),
            &facture(date(2026, 12, 8), particulier(), vec![service("100")]),
            &regles()
        )
        .is_empty()
    );
}
