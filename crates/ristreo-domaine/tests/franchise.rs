//! FACTURE §4.1 : suivi de la franchise en base (seuils datés, alerte, blocage).
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

fn cumul(biens: &str, services: &str) -> CumulAnnuel {
    CumulAnnuel {
        biens: d(biens),
        services: d(services),
    }
}

fn etat(s: &SuiviFranchise, nature: Nature) -> EtatSeuil {
    s.jauges.iter().find(|j| j.nature == nature).unwrap().etat
}

#[test]
fn f41_jauges_sous_approche_base_et_majore() {
    let r = regles();
    let jour = date(2026, 12, 8);
    assert_eq!(
        etat(
            &suivi_franchise(cumul("0", "10000"), jour, &r),
            Nature::Service
        ),
        EtatSeuil::Sous
    );
    // Alerte à 90 % du seuil de base (`[C]`).
    assert_eq!(
        etat(
            &suivi_franchise(cumul("0", "34000"), jour, &r),
            Nature::Service
        ),
        EtatSeuil::Approche
    );
    assert_eq!(
        etat(
            &suivi_franchise(cumul("0", "38000"), jour, &r),
            Nature::Service
        ),
        EtatSeuil::BaseDepassee
    );
    assert_eq!(
        etat(
            &suivi_franchise(cumul("0", "41251"), jour, &r),
            Nature::Service
        ),
        EtatSeuil::MajoreDepasse
    );
}

#[test]
fn f41_activite_mixte_total_compare_aux_seuils_des_biens() {
    let s = suivi_franchise(cumul("60000", "30000"), date(2026, 6, 1), &regles());
    assert_eq!(etat(&s, Nature::Bien), EtatSeuil::BaseDepassee);
    assert_eq!(etat(&s, Nature::Service), EtatSeuil::Sous);
}

#[test]
fn f41_seuils_2026_au_31_12_2026_non_renseignes_au_01_01_2027() {
    let r = regles();
    let veille = suivi_franchise(cumul("0", "1000"), date(2026, 12, 31), &r);
    assert_eq!(etat(&veille, Nature::Service), EtatSeuil::Sous);
    let jour = suivi_franchise(cumul("0", "1000"), date(2027, 1, 1), &r);
    let j = jour
        .jauges
        .iter()
        .find(|j| j.nature == Nature::Service)
        .unwrap();
    assert_eq!(j.etat, EtatSeuil::SeuilInconnu);
    assert!(
        j.message.contains("seuil 2027 non renseigné"),
        "{}",
        j.message
    );
}

#[test]
fn f41_cumul_annuel_par_nature_avoirs_deduits_autres_annees_ignorees() {
    let e = micro_franchise();
    let f1 = fige_emis(
        &e,
        &emis(
            facture(
                date(2026, 3, 1),
                // Particulier : pas de taux de pénalités (connu seulement depuis le 01/07/2026).
                particulier(),
                vec![
                    ligne("Tasses", "10", "10", None, Nature::Bien),
                    service("400"),
                ],
            ),
            30,
            "F2026-000030",
            Statut::Validee,
        ),
    );
    let f0 = fige_emis(
        &e,
        &emis(
            facture(date(2025, 12, 31), particulier(), vec![service("999")]),
            31,
            "F2025-000031",
            Statut::Validee,
        ),
    );
    let avoir = f1
        .document
        .avoir(
            f1.document.reference(f1.totaux.total_ttc).unwrap(),
            date(2026, 4, 1),
        )
        .unwrap();
    let mut avoir = emis(avoir, 32, "A2026-000001", Statut::Validee);
    avoir.lignes.truncate(1);
    let avoir = fige_emis(&e, &avoir);
    let c = CumulAnnuel::depuis([&f1, &f0, &avoir], date(2026, 12, 8));
    assert_eq!(c, cumul("0", "400"));
}

#[test]
fn f41_facture_sous_le_seuil_majore_non_bloquee() {
    let doc = facture(date(2026, 12, 8), pro_fr(), vec![service("1000")]);
    assert!(
        controler_franchise(&micro_franchise(), &doc, cumul("0", "40000"), &regles()).is_empty()
    );
    // Un redevable n'est jamais concerné.
    assert!(controler_franchise(&sas(), &doc, cumul("0", "90000"), &regles()).is_empty());
}

/// FACTURE §4.1 : messages issus des règles datées (lot 0006), année d'effet calculée.
#[test]
fn f41_messages_d_alerte_lus_dans_les_regles() {
    let r = regles();
    let jour = date(2026, 12, 8);
    let message = |c| {
        suivi_franchise(c, jour, &r)
            .jauges
            .into_iter()
            .find(|j| j.nature == Nature::Service)
            .unwrap()
            .message
    };
    let base = message(cumul("0", "38000"));
    assert!(base.contains("1er janvier 2027"), "{base}");
    let majore = message(cumul("0", "41251"));
    assert!(majore.contains("dès l'opération"), "{majore}");
}

/// FACTURE §4.1 : l'année d'effet vient de `franchise.seuil_base.report_annees` (lot 0006) ;
/// une nouvelle valeur datée s'applique le jour de son entrée en vigueur, pas la veille.
#[test]
fn f41_annee_d_effet_lue_dans_report_annees_veille_et_jour_du_changement() {
    let mut r = regles();
    r.ajouter(Regle {
        cle: "franchise.seuil_base.report_annees".into(),
        valide_du: date(2026, 7, 1),
        valide_au: None,
        valeur: "2".into(),
        source: Source::Utilisateur,
    })
    .unwrap();
    let message = |jour| {
        suivi_franchise(cumul("0", "38000"), jour, &r)
            .jauges
            .into_iter()
            .find(|j| j.nature == Nature::Service)
            .unwrap()
            .message
    };
    assert!(
        message(date(2026, 6, 30)).contains("1er janvier 2027"),
        "{}",
        message(date(2026, 6, 30))
    );
    assert!(
        message(date(2026, 7, 1)).contains("1er janvier 2028"),
        "{}",
        message(date(2026, 7, 1))
    );
}
