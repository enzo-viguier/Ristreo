//! J7 : ce que l'interface montre selon le profil (alertes de règles, écran E-reporting).
//! Aucune incidence sur les documents : les mentions ne passent jamais par ces fonctions.
#![allow(clippy::unwrap_used)]
mod commun;

use commun::*;
use ristreo_domaine::*;

const SEUILS: [&str; 5] = [
    "franchise.seuil_base.biens",
    "franchise.seuil_base.services",
    "franchise.seuil_majore.biens",
    "franchise.seuil_majore.services",
    "mention.tva.franchise",
];

#[test]
fn regle_concerne_seuils_affiches_en_franchise() {
    let e = micro_franchise();
    for cle in SEUILS {
        assert!(regle_concerne(&e, cle, date(2026, 12, 12)), "{cle}");
    }
}

#[test]
fn regle_concerne_seuils_masques_au_reel_normal() {
    let e = sas();
    for cle in SEUILS {
        assert!(!regle_concerne(&e, cle, date(2026, 12, 12)), "{cle}");
    }
    // Passage en franchise prévu plus tard : les seuils reviennent.
    let mut e = sas();
    e.regimes_tva.push(PeriodeRegime {
        regime: RegimeTva::Franchise,
        depuis: date(2027, 1, 1),
    });
    assert!(regle_concerne(&e, SEUILS[0], date(2026, 12, 12)));
}

#[test]
fn regle_concerne_sans_regime_ou_cle_inconnue_affichee() {
    let mut e = sas();
    e.regimes_tva.clear();
    assert!(regle_concerne(&e, SEUILS[0], date(2026, 12, 12)));
    let e = sas();
    for cle in [
        "cle.inconnue",
        "taux.penalites_bce_plus_10",
        "taux.interet_legal.particuliers",
        "taux.interet_legal.professionnels",
    ] {
        assert!(regle_concerne(&e, cle, date(2026, 12, 12)), "{cle}");
    }
}

#[test]
fn regle_concerne_batiment_et_taille() {
    let j = date(2026, 12, 12);
    assert!(!regle_concerne(&sas(), "mention.batiment.deplacement", j));
    assert!(regle_concerne(&btp(), "mention.batiment.deplacement", j));
    let pme = sas();
    assert!(regle_concerne(&pme, "date.ereporting.pme_micro", j));
    assert!(!regle_concerne(&pme, "date.ereporting.eti_ge", j));
    let eti = Entreprise {
        taille: Taille::Eti,
        ..sas()
    };
    assert!(regle_concerne(&eti, "date.ereporting.eti_ge", j));
    assert!(!regle_concerne(&eti, "date.ereporting.pme_micro", j));
}

/// FACTURE §0 : e-reporting des PME le 01/09/2027 (règle datée `date.ereporting.pme_micro`).
#[test]
fn ereporting_masque_la_veille_et_visible_le_jour_pour_une_pme() {
    let r = regles();
    let pme = sas();
    assert!(!ereporting_visible(&pme, date(2027, 8, 31), &r, false));
    assert!(ereporting_visible(&pme, date(2027, 9, 1), &r, false));
    // Affiché plus tôt sur demande.
    assert!(ereporting_visible(&pme, date(2027, 8, 31), &r, true));
    // Date introuvable : visible.
    assert!(ereporting_visible(
        &pme,
        date(2027, 8, 31),
        &Regles::new(vec![]),
        false
    ));
}

#[test]
fn date_de_reception_obligatoire_livree() {
    let r = regles();
    assert_eq!(
        r.date("date.reception_electronique", date(2026, 12, 12))
            .unwrap(),
        date(2026, 9, 1)
    );
}

/// FACTURE §0 : pour une ETI, l'obligation d'e-reporting suit `date.ereporting.eti_ge` ([C]) :
/// 31/08/2026 masqué, 01/09/2026 visible.
#[test]
fn ereporting_masque_la_veille_et_visible_le_jour_pour_une_eti() {
    let r = regles();
    let eti = Entreprise {
        taille: Taille::Eti,
        ..sas()
    };
    assert!(!ereporting_visible(&eti, date(2026, 8, 31), &r, false));
    assert!(ereporting_visible(&eti, date(2026, 9, 1), &r, false));
    assert!(ereporting_visible(&eti, date(2026, 8, 31), &r, true));
}

/// Une règle de réception (toutes tailles) n'est filtrée par aucune taille ni régime.
#[test]
fn regle_concerne_date_reception_pour_toutes_les_tailles() {
    for taille in [Taille::Pme, Taille::Eti, Taille::Ge] {
        let e = Entreprise { taille, ..sas() };
        assert!(regle_concerne(
            &e,
            "date.reception_electronique",
            date(2026, 12, 12)
        ));
    }
}
