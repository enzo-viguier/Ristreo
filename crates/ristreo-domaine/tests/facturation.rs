//! FACTURE §7 et §16 : facture d'acompte, de situation et de solde depuis un devis accepté ;
//! DEVIS §9 : avenant.
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;
use rust_decimal::Decimal;

const JOUR: (i32, u32, u32) = (2026, 12, 8);

fn jour() -> chrono::NaiveDate {
    date(JOUR.0, JOUR.1, JOUR.2)
}

/// Émet un brouillon de facture et le transforme en facture liée (bases nettes des avoirs).
fn liee(doc: Document, id: u128, numero: &str, avoirs: &[DocumentFige]) -> FactureLiee {
    let doc = emis(doc, id, numero, Statut::Validee);
    FactureLiee::depuis(&fige_emis(&sas(), &doc), avoirs).unwrap()
}

#[test]
fn f07_acompte_une_ligne_par_taux_et_nature_avec_reference_au_devis() {
    let devis = devis_accepte();
    let acompte = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("30")),
        &[],
        &regles(),
        jour(),
        30,
    )
    .unwrap();
    assert_eq!(acompte.nature_facture, NatureFacture::Acompte);
    assert_eq!(acompte.titre(), "Facture d'acompte");
    assert_eq!(acompte.devis_origine, Some(devis.id));
    assert_eq!(acompte.lignes.len(), 2);
    assert!(
        acompte.lignes[0]
            .designation
            .contains("Acompte de 30 % sur le devis n° D2026-000004")
    );
    let t = calculer_totaux(&acompte.lignes, None, false);
    // 30 % de 1 000 à 20 % et de 500 à 10 % : 300 + 150 HT, TVA 60 + 15.
    assert_eq!(t.total_ht, d("450.00"));
    assert_eq!(t.total_tva, d("75.00"));
    assert!(controler(&sas(), &acompte, &regles()).is_empty());
}

#[test]
fn f07_acompte_en_montant_ttc_converti_en_pourcentage() {
    // Devis : 1 200 TTC (20 %) + 550 TTC (10 %) = 1 750 TTC ; 175 TTC = 10 %.
    let acompte = facturer_acompte(
        &sas(),
        &devis_accepte(),
        Part::Montant(d("175")),
        &[],
        &regles(),
        jour(),
        30,
    )
    .unwrap();
    assert_eq!(
        calculer_totaux(&acompte.lignes, None, false).total_ttc,
        d("175.00")
    );
}

#[test]
fn f07_acompte_refuse_hors_bornes_ou_devis_non_accepte() {
    let devis = devis_accepte();
    let regles = regles();
    for p in ["0", "120"] {
        assert!(
            facturer_acompte(
                &sas(),
                &devis,
                Part::Pourcentage(d(p)),
                &[],
                &regles,
                jour(),
                30
            )
            .is_err()
        );
    }
    let mut envoye = devis.clone();
    envoye.statut = Statut::Envoye;
    assert_eq!(
        facturer_acompte(
            &sas(),
            &envoye,
            Part::Pourcentage(d("30")),
            &[],
            &regles,
            jour(),
            30
        ),
        Err(Error::DevisNonAccepte)
    );
}

#[test]
fn f07_acompte_au_dela_du_reste_a_facturer_refuse() {
    let devis = devis_accepte();
    let regles = regles();
    let a1 = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("80")),
        &[],
        &regles,
        jour(),
        30,
    )
    .unwrap();
    let deja = [liee(a1, 10, "F2026-000010", &[])];
    let err = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("30")),
        &deja,
        &regles,
        jour(),
        30,
    )
    .unwrap_err();
    assert!(err.to_string().contains("reste à facturer"), "{err}");
}

#[test]
fn f07_situations_cumulees_puis_solde_total_egal_au_devis() {
    let devis = devis_accepte();
    let regles = regles();
    let s1 = facturer_situation(&devis, d("40"), &[], &regles, jour(), 30).unwrap();
    assert_eq!(s1.titre(), "Facture de situation");
    let mut deja = vec![liee(s1, 11, "F2026-000011", &[])];
    let s2 = facturer_situation(&devis, d("70"), &deja, &regles, jour(), 30).unwrap();
    // 70 % cumulé − 40 % déjà facturé = 30 % de 1 500 HT.
    assert_eq!(
        calculer_totaux(&s2.lignes, None, false).total_ht,
        d("450.00")
    );
    assert_eq!(s2.factures_deduites[0].numero, "F2026-000011");
    assert!(verifier_deductions(&s2).is_empty());
    deja.push(liee(s2, 12, "F2026-000012", &[]));
    // Avancement inférieur à ce qui est déjà facturé : rien à facturer.
    assert!(facturer_situation(&devis, d("60"), &deja, &regles, jour(), 30).is_err());
    let solde = facturer_solde(&devis, &deja, &regles, jour(), 30).unwrap();
    let t = calculer_totaux(&solde.lignes, None, false);
    assert_eq!(t.total_ht, d("450.00"));
    let cumul: Decimal = deja.iter().map(FactureLiee::total_ht).sum::<Decimal>() + t.total_ht;
    assert_eq!(cumul, d("1500.00"));
}

#[test]
fn f07_solde_a_zero_refuse_quand_le_devis_est_entierement_facture() {
    let devis = devis_accepte();
    let regles = regles();
    let s = facturer_situation(&devis, d("100"), &[], &regles, jour(), 30).unwrap();
    let deja = vec![liee(s, 11, "F2026-000011", &[])];
    assert!(facturer_solde(&devis, &deja, &regles, jour(), 30).is_err());
}

#[test]
fn f07_avoir_d_un_solde_garde_ses_deductions_justifiees() {
    let devis = devis_accepte();
    let regles = regles();
    let a = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("30")),
        &[],
        &regles,
        jour(),
        30,
    )
    .unwrap();
    let deja = vec![liee(a, 11, "F2026-000011", &[])];
    let solde = emis(
        facturer_solde(&devis, &deja, &regles, jour(), 30).unwrap(),
        12,
        "F2026-000012",
        Statut::Validee,
    );
    let reference = solde.reference(d("1")).unwrap();
    let avoir = solde.avoir(reference, jour()).unwrap();
    assert_eq!(avoir.factures_deduites, solde.factures_deduites);
    assert!(verifier_deductions(&avoir).is_empty());
}

#[test]
fn f16_remise_globale_du_solde_jamais_appliquee_aux_deductions() {
    let mut devis = devis_accepte();
    devis.remise_globale = Some(Remise::Pourcentage(d("10")));
    let regles = regles();
    let a = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("30")),
        &[],
        &regles,
        jour(),
        30,
    )
    .unwrap();
    // Acompte : 30 % de (1 500 − 10 %) = 405 HT.
    assert_eq!(
        calculer_totaux(&a.lignes, None, false).total_ht,
        d("405.00")
    );
    let deja = [liee(a, 13, "F2026-000013", &[])];
    let solde = facturer_solde(&devis, &deja, &regles, jour(), 30).unwrap();
    let t = calculer_totaux(&solde.lignes, solde.remise_globale.as_ref(), false);
    // 1 500 − remise 150 − acompte 405 = 945 HT ; la remise reste 10 % du devis.
    assert_eq!(t.remise_globale, d("150.00"));
    assert_eq!(t.total_ht, d("945.00"));
}

#[test]
fn f07_deduction_supprimee_ou_orpheline_detectee() {
    let devis = devis_accepte();
    let regles = regles();
    let a = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("30")),
        &[],
        &regles,
        jour(),
        30,
    )
    .unwrap();
    let deja = [liee(a, 14, "F2026-000014", &[])];
    let mut solde = facturer_solde(&devis, &deja, &regles, jour(), 30).unwrap();
    solde.lignes.retain(|l| l.reference.is_none());
    let anomalies = controler(&sas(), &solde, &regles);
    assert!(
        anomalies.iter().any(|a| a.id == "FACTURE §7"),
        "{anomalies:?}"
    );
    solde.factures_deduites.clear();
    solde.lignes.push(Ligne {
        reference: Some("F2026-999999".into()),
        ..service("10")
    });
    assert!(!verifier_deductions(&solde).is_empty());
}

#[test]
fn f07_acompte_annule_par_avoir_n_est_plus_deduit() {
    let devis = devis_accepte();
    let regles = regles();
    let a = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("30")),
        &[],
        &regles,
        jour(),
        30,
    )
    .unwrap();
    let a = emis(a, 15, "F2026-000015", Statut::Validee);
    let fige_a = fige_emis(&sas(), &a);
    let avoir = a
        .avoir(a.reference(fige_a.totaux.total_ttc).unwrap(), jour())
        .unwrap();
    let avoir = fige_emis(&sas(), &emis(avoir, 16, "A2026-000001", Statut::Validee));
    let liee = FactureLiee::depuis(&fige_a, &[avoir]).unwrap();
    assert_eq!(liee.total_ht(), Decimal::ZERO);
    let solde = facturer_solde(&devis, &[liee], &regles, jour(), 30).unwrap();
    assert_eq!(
        calculer_totaux(&solde.lignes, None, false).total_ht,
        d("1500.00")
    );
}

#[test]
fn d09_avenant_lie_au_devis_accepte_sans_lignes() {
    let devis = devis_accepte();
    let reference = devis.reference(d("1750")).unwrap();
    let mut avenant = devis.avenant(reference, jour()).unwrap();
    assert_eq!(avenant.type_document, TypeDocument::Devis);
    assert_eq!(avenant.titre(), "Avenant");
    assert!(avenant.lignes.is_empty());
    assert_eq!(avenant.numero, None);
    assert_eq!(avenant.avenant_de.as_ref().unwrap().numero, "D2026-000004");
    avenant.lignes.push(service("200"));
    let f = preparer(&sas(), &avenant, &regles(), None).unwrap();
    assert_eq!(f.titre, "Avenant");
    assert!(contient(
        &f,
        "Avenant au devis n° D2026-000004 du 02/11/2026"
    ));
    let mut envoye = devis;
    envoye.statut = Statut::Envoye;
    assert!(
        envoye
            .avenant(envoye.reference(d("0")).unwrap(), jour())
            .is_err()
    );
}

/// FACTURE §7 : acompte en euros, arrondi au centime ligne par ligne ; le pourcentage déduit
/// est arrondi à 4 décimales, d'où un écart d'au plus quelques centimes avec le montant saisi.
#[test]
fn f07_acompte_en_montant_arrondi_au_centime_sur_chaque_ligne() {
    // 100 € sur 1 750 € TTC = 5,7143 % : 57,143 -> 57,14 (20 %) et 28,5715 -> 28,57 (10 %).
    let acompte = facturer_acompte(
        &sas(),
        &devis_accepte(),
        Part::Montant(d("100")),
        &[],
        &regles(),
        jour(),
        30,
    )
    .unwrap();
    let mut montants: Vec<_> = acompte.lignes.iter().map(|l| l.prix_unitaire_ht).collect();
    montants.sort();
    assert_eq!(montants, vec![d("28.57"), d("57.14")]);
    for m in &montants {
        assert_eq!(m.round_dp(2), *m);
    }
    let ttc = calculer_totaux(&acompte.lignes, None, false).total_ttc;
    assert!((ttc - d("100")).abs() <= d("0.05"), "{ttc}");
}

/// FACTURE §7 : un montant supérieur au devis (pourcentage > 100) ou nul est refusé.
#[test]
fn f07_acompte_en_montant_hors_du_devis_ou_nul_refuse() {
    for m in ["1750.01", "0"] {
        let r = facturer_acompte(
            &sas(),
            &devis_accepte(),
            Part::Montant(d(m)),
            &[],
            &regles(),
            jour(),
            30,
        );
        assert!(r.is_err(), "{m}");
    }
}

/// FACTURE §7 : un avoir partiel ne reprend pas forcément les déductions du solde, mais une
/// ligne de déduction orpheline reste détectée ; une facture, elle, exige ses déductions.
#[test]
fn f07_verifier_deductions_sur_avoir_partiel() {
    let devis = devis_accepte();
    let regles = regles();
    let a = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("30")),
        &[],
        &regles,
        jour(),
        30,
    )
    .unwrap();
    let deja = vec![liee(a, 11, "F2026-000011", &[])];
    let solde = emis(
        facturer_solde(&devis, &deja, &regles, jour(), 30).unwrap(),
        12,
        "F2026-000012",
        Statut::Validee,
    );
    let mut avoir = solde
        .avoir(solde.reference(d("1")).unwrap(), jour())
        .unwrap();
    // Avoir partiel : seulement la première ligne du devis, sans ligne de déduction.
    avoir.lignes.truncate(1);
    assert!(verifier_deductions(&avoir).is_empty());
    // La même suppression sur une facture de solde est une anomalie.
    let mut facture = solde.clone();
    facture.lignes.truncate(1);
    assert!(!verifier_deductions(&facture).is_empty());
    // Une ligne de déduction dont la facture n'est plus listée reste signalée sur l'avoir.
    let mut orphelin = solde
        .avoir(solde.reference(d("1")).unwrap(), jour())
        .unwrap();
    orphelin.factures_deduites.clear();
    assert!(!verifier_deductions(&orphelin).is_empty());
}
