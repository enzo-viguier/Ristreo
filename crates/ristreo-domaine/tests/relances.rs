//! FACTURE §3 : factures échues, pénalités de retard indicatives, modèles de relance et d'envoi.
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

/// Facture émise le 01/11/2026, payable à 30 jours : échéance le 01/12/2026, 1 200 € TTC.
fn facture_echue(client: Client) -> DocumentFige {
    let mut doc = facture(date(2026, 11, 1), client, vec![service("1000")]);
    doc.delai_paiement_jours = 30;
    doc.fin_de_mois = false;
    let doc = emis(doc, 7, "F2026-000007", Statut::Validee);
    fige_emis(&sas(), &doc)
}

fn regles_2027() -> Regles {
    let mut r = regles();
    r.ajouter(Regle {
        cle: "taux.penalites_bce_plus_10".into(),
        valide_du: date(2027, 1, 1),
        valide_au: Some(date(2027, 6, 30)),
        valeur: "13.00".into(),
        source: Source::V,
    })
    .unwrap();
    r
}

#[test]
fn fac3_penalites_veille_et_jour_du_changement_de_taux() {
    let f = facture_echue(pro_fr());
    assert_eq!(f.date_echeance, Some(date(2026, 12, 1)));
    let r = regles_2027();
    // Veille : 30 jours (02/12 au 31/12) à 12,40 % sur 1 000 € → 10,19 €.
    let veille = penalites(&f, d("1000"), None, date(2026, 12, 31), &r);
    assert_eq!(veille.jours, 30);
    assert_eq!(veille.montant, Some(d("10.19")));
    // Jour du changement : + 1 jour à 13 %, un seul arrondi sur la somme → 10,55 €.
    let jour = penalites(&f, d("1000"), None, date(2027, 1, 1), &r);
    assert_eq!(jour.periodes.len(), 2);
    assert_eq!(jour.periodes[1].taux, d("13.00"));
    assert_eq!(jour.montant, Some(d("10.55")));
}

#[test]
fn fac3_penalites_sans_taux_pour_la_periode_montant_absent() {
    let f = facture_echue(pro_fr());
    let p = penalites(&f, d("1000"), None, date(2027, 1, 1), &regles());
    assert_eq!(p.montant, None);
    assert!(p.manque.unwrap().contains("01/01/2027"));
    // Avant l'échéance : rien n'est dû.
    let avant = penalites(&f, d("1000"), None, date(2026, 12, 1), &regles());
    assert_eq!(avant.montant, Some(d("0")));
}

#[test]
fn f53_indemnite_40_absente_pour_particulier() {
    let pro = penalites(
        &facture_echue(pro_fr()),
        d("1000"),
        None,
        date(2026, 12, 10),
        &regles(),
    );
    assert_eq!(pro.indemnite, Some(d("40")));
    let part = penalites(
        &facture_echue(particulier()),
        d("1000"),
        Some(date(2026, 12, 5)),
        date(2026, 12, 10),
        &regles(),
    );
    assert_eq!(part.indemnite, None);
}

#[test]
fn fac3_particulier_interets_depuis_la_premiere_relance() {
    let f = facture_echue(particulier());
    let sans = penalites(&f, d("1000"), None, date(2026, 12, 20), &regles());
    assert_eq!(sans.montant, None);
    assert!(sans.manque.unwrap().contains("mise en demeure"));
    // Relance le 10/12 : 10 jours (11/12 au 20/12) à 6,84 % → 1,87 €.
    let avec = penalites(
        &f,
        d("1000"),
        Some(date(2026, 12, 10)),
        date(2026, 12, 20),
        &regles(),
    );
    assert_eq!(avec.depuis, Some(date(2026, 12, 11)));
    assert_eq!(avec.jours, 10);
    assert_eq!(avec.montant, Some(d("1.87")));
}

#[test]
fn factures_echues_hors_payees_soldees_et_non_echues() {
    let f = facture_echue(pro_fr());
    let jour = date(2026, 12, 2);
    assert!(est_echue(&f, Statut::Validee, d("1200"), jour));
    assert!(!est_echue(&f, Statut::Payee, d("1200"), jour));
    assert!(
        !est_echue(&f, Statut::Validee, d("0"), jour),
        "annulée par avoir"
    );
    assert!(!est_echue(
        &f,
        Statut::Validee,
        d("1200"),
        date(2026, 12, 1)
    ));
}

#[test]
fn courriel_de_relance_avec_penalites_seulement_si_connues() {
    let f = facture_echue(pro_fr());
    let r = regles();
    let jour = date(2026, 12, 31);
    let p = penalites(&f, d("1200"), None, jour, &r);
    let c = courriel_relance(&f, d("1200"), &p, &r, jour).unwrap();
    assert!(c.objet.contains("F2026-000007") && c.objet.contains("01/12/2026"));
    assert!(c.corps.contains("200,00"), "{}", c.corps);
    assert!(
        c.corps.contains("pénalités") && c.corps.contains("40,00"),
        "{}",
        c.corps
    );
    let sans = penalites(&f, d("1200"), None, date(2027, 1, 5), &r);
    let c = courriel_relance(&f, d("1200"), &sans, &r, date(2027, 1, 5)).unwrap();
    assert!(
        !c.corps.contains("pénalités de retard s'élèvent"),
        "{}",
        c.corps
    );
}

#[test]
fn courriel_d_envoi_d_un_devis_et_d_une_facture() {
    let r = regles();
    let devis = fige_emis(&sas(), &devis_accepte());
    let c = courriel_document(&devis, &r, date(2026, 12, 8)).unwrap();
    assert!(c.objet.starts_with("Devis n° D2026-000004"), "{}", c.objet);
    assert!(c.corps.contains("750,00"), "{}", c.corps);
    let f = facture_echue(pro_fr());
    let c = courriel_document(&f, &r, date(2026, 12, 8)).unwrap();
    assert!(
        c.objet.starts_with("Facture n° F2026-000007"),
        "{}",
        c.objet
    );
    assert!(
        c.corps.contains("au plus tard le 01/12/2026"),
        "{}",
        c.corps
    );
    assert_eq!(
        c.destinataires,
        f.client.email.iter().cloned().collect::<Vec<_>>()
    );
}

#[test]
fn configuration_smtp_verifiee_sans_mot_de_passe() {
    let mut c = ConfigSmtp {
        hote: "smtp.exemple.fr".into(),
        port: 465,
        securite: Securite::Tls,
        utilisateur: "contact@exemple.fr".into(),
        expediteur: "contact@exemple.fr".into(),
        nom_expediteur: None,
    };
    assert!(c.verifier().is_ok());
    c.expediteur = "contact".into();
    assert!(c.verifier().is_err());
    c.expediteur = "contact@exemple.fr".into();
    c.port = 0;
    assert!(c.verifier().is_err());
}

#[test]
fn fac3_courriel_relance_particulier_sans_interets_ni_indemnite() {
    let f = facture_echue(particulier());
    let r = regles();
    let jour = date(2026, 12, 20);
    let p = penalites(&f, d("1200"), None, jour, &r);
    let c = courriel_relance(&f, d("1200"), &p, &r, jour).unwrap();
    assert!(
        !c.corps.contains("pénalités de retard s'élèvent"),
        "{}",
        c.corps
    );
    assert!(!c.corps.contains("indemnité forfaitaire"), "{}", c.corps);
    assert!(c.corps.contains("200,00"));
}
