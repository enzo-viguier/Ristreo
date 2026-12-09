//! Règles datées : la veille et le jour de chaque changement de valeur du lot initial
//! (`regles/0002-initiales.tsv`). Bascule de la mention de franchise : voir `cas_facture_18.rs`.
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

/// Une règle bornée : absente la veille du début, présente le jour du début et le dernier jour,
/// absente le lendemain de la fin.
fn assert_fenetre(cle: &str, debut: (i32, u32, u32), fin: (i32, u32, u32)) {
    let r = regles();
    let (d0, d1) = (date(debut.0, debut.1, debut.2), date(fin.0, fin.1, fin.2));
    assert!(
        r.valeur(cle, d0.pred_opt().unwrap()).is_err(),
        "{cle} veille du début"
    );
    assert!(r.valeur(cle, d0).is_ok(), "{cle} jour du début");
    assert!(r.valeur(cle, d1).is_ok(), "{cle} dernier jour");
    assert!(
        r.valeur(cle, d1.succ_opt().unwrap()).is_err(),
        "{cle} lendemain de la fin"
    );
}

#[test]
fn f52_taux_de_penalites_semestriel_veille_et_jour_du_changement() {
    assert_fenetre("taux.penalites_bce_plus_10", (2026, 7, 1), (2026, 12, 31));
}

#[test]
fn f52_taux_d_interet_legal_semestriel_veille_et_jour_du_changement() {
    assert_fenetre(
        "taux.interet_legal.professionnels",
        (2026, 7, 1),
        (2026, 12, 31),
    );
    assert_fenetre(
        "taux.interet_legal.particuliers",
        (2026, 7, 1),
        (2026, 12, 31),
    );
}

#[test]
fn f52_facture_sans_taux_de_penalites_bloquee_la_veille_acceptee_le_jour_du_taux() {
    let doc = |j| facture(j, pro_fr(), vec![service("100")]);
    let bloque = |j| {
        controler(&sas(), &doc(j), &regles())
            .iter()
            .any(|a| a.id == "regles")
    };
    assert!(
        bloque(date(2026, 6, 30)),
        "taux du 2e semestre pas encore en vigueur"
    );
    assert!(!bloque(date(2026, 7, 1)));
    assert!(!bloque(date(2026, 12, 31)));
    assert!(
        bloque(date(2027, 1, 1)),
        "taux du 1er semestre 2027 inconnu : jamais inventé"
    );
}

#[test]
fn franchise_seuils_2026_veille_et_jour_du_changement() {
    for cle in [
        "franchise.seuil_base.biens",
        "franchise.seuil_majore.biens",
        "franchise.seuil_base.services",
        "franchise.seuil_majore.services",
    ] {
        assert_fenetre(cle, (2026, 1, 1), (2026, 12, 31));
    }
}

#[test]
fn f32_siren_client_eti_obligatoire_des_le_01_09_2026_pas_la_veille() {
    let mut eti = sas();
    eti.taille = Taille::Eti;
    let mut client = pro_fr();
    client.siren = None;
    let f32 = |j| {
        controler(
            &eti,
            &facture(j, client.clone(), vec![service("100")]),
            &regles(),
        )
        .iter()
        .any(|a| a.id == "F-32")
    };
    assert!(!f32(date(2026, 8, 31)));
    assert!(f32(date(2026, 9, 1)));
}

#[test]
fn f52_taux_d_interet_legal_professionnels_corrige_par_le_lot_0012() {
    // Le lot 0002 portait 8,25 % (plancher des pénalités) ; le lot 0012 le remplace sur la même période.
    let r = regles();
    assert_eq!(
        r.valeur("taux.interet_legal.professionnels", date(2026, 7, 1))
            .unwrap(),
        "2.75"
    );
}
