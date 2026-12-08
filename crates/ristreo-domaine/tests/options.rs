//! Options de devis (J3) : hors du total, choisies à l'acceptation (DEVIS §9), seules les
//! options retenues sont facturées (FACTURE §7).
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

fn jour() -> chrono::NaiveDate {
    date(2026, 12, 8)
}

/// Devis accepté (1 000 € à 20 %, 500 € à 10 %) avec deux options : 200 € à 20 %, 100 € à 10 %.
fn devis_avec_options(retenues: Vec<usize>) -> Document {
    let mut devis = devis_accepte();
    for (nom, prix, taux, nature) in [
        ("Moulin supplémentaire", "200", "20", Nature::Bien),
        ("Seconde formation", "100", "10", Nature::Service),
    ] {
        devis.lignes.push(Ligne {
            optionnelle: true,
            ..ligne(nom, "1", prix, Some(taux), nature)
        });
    }
    devis.options_retenues = retenues;
    devis
}

fn total_ht(lignes: &[Ligne]) -> rust_decimal::Decimal {
    calculer_totaux(lignes, None, false).total_ht
}

#[test]
fn options_hors_total_du_devis_sous_total_a_part() {
    let fige = fige_emis(&sas(), &devis_avec_options(vec![]));
    assert_eq!(fige.totaux.total_ht, d("1500.00"));
    let options = fige.totaux_options.unwrap();
    assert_eq!(options.total_ht, d("300.00"));
    assert_eq!(options.total_ttc, d("350.00"));
    // Sans option : pas de sous-total.
    assert!(fige_emis(&sas(), &devis_accepte()).totaux_options.is_none());
}

#[test]
fn d52_acompte_du_devis_calcule_hors_options() {
    let mut devis = devis_avec_options(vec![]);
    devis.acompte = Some(Acompte {
        pourcentage: d("30"),
        qualification: QualificationAcompte::Acompte,
    });
    let fige = fige_emis(&sas(), &devis);
    let d52 = fige.mentions.iter().find(|m| m.id == "D-52").unwrap();
    // 30 % de 1 750 € TTC (options exclues), pas de 2 100 €.
    assert!(d52.texte.contains("525,00"), "{}", d52.texte);
}

#[test]
fn dev9_options_retenues_seules_facturees_au_total() {
    let devis = devis_avec_options(vec![2]);
    let facture = devis.facturer(jour(), 30).unwrap();
    assert_eq!(facture.lignes.len(), 3);
    assert!(facture.lignes.iter().all(|l| !l.optionnelle));
    assert_eq!(total_ht(&facture.lignes), d("1700.00"));
    // Positions invalides refusées : ligne ordinaire, hors limites, doublon.
    assert!(devis.verifier_options(&[0]).is_err());
    assert!(devis.verifier_options(&[9]).is_err());
    assert!(devis.verifier_options(&[2, 2]).is_err());
    assert!(devis.verifier_options(&[2, 3]).is_ok());
}

#[test]
fn options_non_retenues_exclues_de_l_acompte_de_la_situation_et_du_solde() {
    let regles = regles();
    let devis = devis_avec_options(vec![3]);
    let acompte = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("10")),
        &[],
        &regles,
        jour(),
        30,
    )
    .unwrap();
    // 10 % de 1 600 € HT (option 2 retenue : +100 €, option 1 exclue).
    assert_eq!(total_ht(&acompte.lignes), d("160.00"));
    let situation = facturer_situation(&devis, d("50"), &[], &regles, jour(), 30).unwrap();
    assert_eq!(total_ht(&situation.lignes), d("800.00"));
    let solde = facturer_solde(&devis, &[], &regles, jour(), 30).unwrap();
    assert_eq!(total_ht(&solde.lignes), d("1600.00"));
    assert!(solde.lignes.iter().all(|l| !l.optionnelle));
}

#[test]
fn f07_facture_avec_ligne_optionnelle_bloquee() {
    let mut facture = devis_accepte().facturer(jour(), 30).unwrap();
    facture.lignes[0].optionnelle = true;
    let anomalies = controler(&sas(), &facture, &regles());
    assert!(
        anomalies
            .iter()
            .any(|a| a.id == "FACTURE §7" && a.message.contains("option")),
        "{anomalies:?}"
    );
}

#[test]
fn options_retenues_effacees_par_une_nouvelle_version_ou_un_double() {
    let devis = devis_avec_options(vec![2]);
    assert!(devis.dupliquer(jour()).options_retenues.is_empty());
    assert!(
        devis
            .nouvelle_version(jour())
            .unwrap()
            .options_retenues
            .is_empty()
    );
}
