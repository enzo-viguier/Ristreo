//! J4 : file d'envoi vers la plateforme agréée, statuts, encaissements, e-reporting, factures
//! reçues (FACTURE §9, §10, §11).
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;
use ristreo_stockage::{Base, EnvoiPa, Tentative};
use rust_decimal_macros::dec;

const PLUS_TARD: &str = "2026-12-09T10:00:00+01:00";

fn facture_pro(base: &mut Base) -> uuid::Uuid {
    facture(
        base,
        date(2026, 12, 8),
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    )
}

fn depot(base: &mut Base, maintenant: &str) -> (uuid::Uuid, Depot) {
    let ops = base.operations_a_traiter(maintenant).unwrap();
    assert_eq!(ops.len(), 1);
    match &ops[0].envoi {
        EnvoiPa::Depot(d) => (ops[0].id, d.clone()),
        autre => panic!("dépôt attendu : {autre:?}"),
    }
}

/// Base sur disque, pour vérifier l'ajout seul depuis une seconde connexion SQL.
fn base_disque() -> (Base, std::path::PathBuf) {
    let chemin = temporaire("sqlite3");
    let base = Base::ouvrir(&chemin).unwrap();
    base.enregistrer_entreprise(&sas()).unwrap();
    (base, chemin)
}

fn brut(chemin: &std::path::Path) -> rusqlite::Connection {
    rusqlite::Connection::open(chemin).unwrap()
}

fn reussie(id: &str) -> Tentative {
    Tentative::Reussie {
        identifiant_pa: id.into(),
    }
}

#[test]
fn fac92_depot_mis_en_file_dans_la_transaction_d_emission() {
    let mut base = base(&sas());
    let id = facture_pro(&mut base);
    let file = base.file_pa().unwrap();
    assert_eq!(file.len(), 1);
    assert_eq!(file[0].etat, EtatFile::EnAttente);
    assert_eq!(file[0].document_id, Some(id));
    let etat = base.etat_pa(id).unwrap().unwrap();
    assert_eq!(etat.file, Some(EtatFile::EnAttente));
    // La liste des documents porte l'état.
    let liste = base.documents(&FiltreDocuments::default()).unwrap();
    assert_eq!(
        liste[0].pa.as_ref().unwrap().file,
        Some(EtatFile::EnAttente)
    );
}

#[test]
fn fac92_facture_a_un_particulier_jamais_deposee() {
    let mut base = base(&Entreprise {
        mediateur: Some(Mediateur {
            nom: "Médiateur fictif".into(),
            site: "mediateur.example.fr".into(),
        }),
        ..sas()
    });
    let mut doc = Document::nouveau(TypeDocument::Facture, date(2026, 12, 8), 30);
    doc.client = Some(Client {
        type_client: TypeClient::Particulier,
        siren: None,
        ..client()
    });
    doc.lignes = vec![ligne(dec!(100), dec!(20), Nature::Service)];
    let (id, n) = emettre(&mut base, doc);
    n.unwrap();
    assert!(base.file_pa().unwrap().is_empty());
    assert_eq!(base.etat_pa(id).unwrap(), None);
}

#[test]
fn fac92_fichier_depose_identique_au_fichier_emis() {
    let mut base = base(&sas());
    let id = facture_pro(&mut base);
    let (_, d) = depot(&mut base, H);
    assert_eq!(Some(d.octets.clone()), base.pdf(id).unwrap());
    assert_eq!(d.numero, "F2026-000001");
    assert_eq!(d.sha256.len(), 64);
}

#[test]
fn fac92_depot_reussi_jamais_rejoue() {
    let mut base = base(&sas());
    let id = facture_pro(&mut base);
    let (op, _) = depot(&mut base, H);
    base.noter_tentative(op, &reussie("SIM-ok-1"), "simulee", H)
        .unwrap();
    assert!(base.operations_a_traiter(PLUS_TARD).unwrap().is_empty());
    assert!(base.file_pa().unwrap().is_empty());
    // Une seconde réussite pour la même opération est refusée par la base.
    assert!(
        base.noter_tentative(op, &reussie("SIM-ok-2"), "simulee", H)
            .is_err()
    );
    let etat = base.etat_pa(id).unwrap().unwrap();
    assert_eq!(etat.file, Some(EtatFile::Transmise));
    assert!(etat.simulee);
    assert_eq!(
        base.documents_a_relever().unwrap(),
        vec![(id, "SIM-ok-1".into())]
    );
}

#[test]
fn fac92_echec_temporaire_attend_puis_se_rejoue() {
    let mut base = base(&sas());
    facture_pro(&mut base);
    let (op, _) = depot(&mut base, H);
    base.noter_tentative(
        op,
        &Tentative::EchecTemporaire("coupure".into()),
        "simulee",
        H,
    )
    .unwrap();
    // Une minute de délai après le premier échec.
    assert!(base.operations_a_traiter(H).unwrap().is_empty());
    assert_eq!(depot(&mut base, PLUS_TARD).0, op);
    assert!(matches!(
        base.file_pa().unwrap()[0].etat,
        EtatFile::EnEchec {
            definitif: false,
            ..
        }
    ));
}

#[test]
fn fac92_echec_definitif_rejoue_par_une_nouvelle_operation() {
    let mut base = base(&sas());
    facture_pro(&mut base);
    let (op, _) = depot(&mut base, H);
    // Un échec temporaire ne se rejoue pas à la main : la pompe s'en charge.
    base.noter_tentative(
        op,
        &Tentative::EchecTemporaire("coupure".into()),
        "simulee",
        H,
    )
    .unwrap();
    assert!(base.rejouer_operation(op, H).is_err());
    base.noter_tentative(op, &Tentative::EchecDefinitif("refus".into()), "simulee", H)
        .unwrap();
    assert!(base.operations_a_traiter(PLUS_TARD).unwrap().is_empty());
    let nouvelle = base.rejouer_operation(op, H).unwrap();
    assert_ne!(nouvelle, op);
    assert_eq!(depot(&mut base, PLUS_TARD).0, nouvelle);
    // L'ancienne opération reste en trace, en échec.
    assert_eq!(base.file_pa().unwrap().len(), 2);
}

fn statut(code: CodeStatut, horodatage: &str) -> StatutRecu {
    StatutRecu {
        code,
        code_pa: format!("SIM-{}", code.cle()),
        libelle_pa: None,
        motif: None,
        horodatage_pa: horodatage.into(),
    }
}

#[test]
fn fac93_statut_recu_deux_fois_enregistre_une_fois_et_historique_ajout_seul() {
    let (mut base, chemin) = base_disque();
    let id = facture_pro(&mut base);
    let s = [statut(CodeStatut::Deposee, "t1")];
    assert_eq!(base.ajouter_statuts(id, &s, "simulee", H).unwrap(), 1);
    assert_eq!(base.ajouter_statuts(id, &s, "simulee", H).unwrap(), 0);
    let s2 = [
        statut(CodeStatut::Deposee, "t1"),
        statut(CodeStatut::Rejetee, "t2"),
    ];
    assert_eq!(base.ajouter_statuts(id, &s2, "simulee", H).unwrap(), 1);
    let h = base.historique_pa(id).unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(h[1].code, CodeStatut::Rejetee);
    assert_eq!(
        base.etat_pa(id).unwrap().unwrap().dernier_statut,
        Some(CodeStatut::Rejetee)
    );
    // Ajout seul, y compris en SQL direct.
    let conn = brut(&chemin);
    assert!(
        conn.execute("UPDATE statut_pa SET code = 'deposee'", [])
            .is_err()
    );
    assert!(conn.execute("DELETE FROM statut_pa", []).is_err());
    assert!(conn.execute("DELETE FROM operation_pa", []).is_err());
}

#[test]
fn fac93_encaissement_passe_en_payee_et_journalise() {
    let mut base = base(&sas());
    let id = facture_pro(&mut base);
    let fige = base.document_fige(id).unwrap();
    // Acompte de 50 € : la facture reste validée.
    let partiel = ventiler(&fige, dec!(50), date(2026, 12, 10));
    base.encaisser(id, &partiel, false, H).unwrap();
    assert_eq!(base.document(id).unwrap().statut, Statut::Validee);
    // Plus que le reste dû : refusé.
    let trop = ventiler(&fige, dec!(70.01), date(2026, 12, 11));
    assert!(base.encaisser(id, &trop, false, H).is_err());
    let solde = ventiler(&fige, dec!(70), date(2026, 12, 11));
    base.encaisser(id, &solde, false, H).unwrap();
    assert_eq!(base.document(id).unwrap().statut, Statut::Payee);
    let e = base.encaissements(id).unwrap();
    assert_eq!(e.len(), 2);
    assert_eq!(e[1].montants[0].tva, dec!(11.67));
    assert_eq!(
        base.journal()
            .unwrap()
            .iter()
            .filter(|j| j.evenement == "encaissement")
            .count(),
        2
    );
    // Facture payée : plus d'encaissement.
    assert!(base.encaisser(id, &partiel, false, H).is_err());
    assert_eq!(
        base.encaissements_entre(date(2026, 12, 1), date(2026, 12, 10))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn fac93_encaissement_b2b_transmis_comme_statut_apres_depot() {
    let mut base = base(&sas());
    let id = facture_pro(&mut base);
    let fige = base.document_fige(id).unwrap();
    let enc = ventiler(&fige, dec!(20), date(2026, 12, 10));
    // Pas encore déposée : rien à transmettre.
    base.encaisser(id, &enc, true, H).unwrap();
    let (op, _) = depot(&mut base, H);
    base.noter_tentative(op, &reussie("SIM-ok-9"), "simulee", H)
        .unwrap();
    base.encaisser(id, &enc, true, H).unwrap();
    let ops = base.operations_a_traiter(PLUS_TARD).unwrap();
    assert_eq!(ops.len(), 1);
    let EnvoiPa::Statut(s) = &ops[0].envoi else {
        panic!("statut attendu");
    };
    assert_eq!(s.code, CodeStatut::Encaissee);
    assert_eq!(s.identifiant_pa, "SIM-ok-9");
    assert_eq!(s.encaissement.as_ref().unwrap().total_ttc(), dec!(20));
    let h = base.historique_pa(id).unwrap();
    assert!(
        h.iter()
            .any(|s| s.sens == "emis" && s.code == CodeStatut::Encaissee)
    );
}

#[test]
fn fac93_payee_du_j3_sans_montant_reste_lisible() {
    let mut base = base(&sas());
    let id = facture_pro(&mut base);
    base.changer_statut(id, Statut::Payee, H).unwrap();
    assert!(base.encaissements(id).unwrap().is_empty());
    assert_eq!(base.document(id).unwrap().statut, Statut::Payee);
}

#[test]
fn fac93_ereporting_enregistre_journalise_et_immuable() {
    let (mut base, chemin) = base_disque();
    let declaration = EReporting {
        genre: GenreEReporting::Transactions,
        periode: periode_calendaire(date(2026, 12, 8), 1),
        lignes: Vec::new(),
        manques: vec!["essai".into()],
        facultatif: true,
        obligatoire_le: None,
    };
    let id = base.enregistrer_ereporting(&declaration, H).unwrap();
    let liste = base.ereportings().unwrap();
    assert_eq!(liste.len(), 1);
    assert_eq!((liste[0].id, &liste[0].declaration), (id, &declaration));
    assert_eq!(liste[0].etat, EtatFile::EnAttente);
    let ops = base.operations_a_traiter(H).unwrap();
    assert!(matches!(&ops[0].envoi, EnvoiPa::EReporting(e) if *e == declaration));
    assert!(
        base.journal()
            .unwrap()
            .iter()
            .any(|j| j.evenement == "ereporting")
    );
    assert!(
        brut(&chemin)
            .execute("UPDATE ereporting SET donnees = '{}'", [])
            .is_err()
    );
}

fn recue(id: &str) -> FactureRecue {
    FactureRecue {
        identifiant_pa: id.into(),
        nom_fichier: "../../etc/passwd".into(),
        format: FormatFacture::FacturX,
        octets: b"%PDF-1.7 fournisseur".to_vec(),
    }
}

#[test]
fn fac11_facture_recue_conservee_sans_modification_ni_suppression() {
    let (mut base, chemin) = base_disque();
    let donnees = DonneesRecues {
        numero: "FS-1".into(),
        fournisseur: "Fournisseur".into(),
        total_ttc: Some(dec!(443.10)),
        ..DonneesRecues::default()
    };
    assert!(
        base.recevoir_facture(&recue("SIM-RECUE-0001"), Some(&donnees), H)
            .unwrap()
    );
    // Relève idempotente.
    assert!(
        !base
            .recevoir_facture(&recue("SIM-RECUE-0001"), None, H)
            .unwrap()
    );
    assert!(
        base.recevoir_facture(&recue("SIM-RECUE-0002"), None, H)
            .unwrap()
    );
    let liste = base.factures_recues().unwrap();
    assert_eq!(liste.len(), 2);
    let premiere = liste
        .iter()
        .find(|r| r.identifiant_pa == "SIM-RECUE-0001")
        .unwrap();
    assert_eq!(premiere.donnees.as_ref(), Some(&donnees));
    assert_eq!(
        base.facture_recue_octets(premiere.id).unwrap(),
        b"%PDF-1.7 fournisseur"
    );
    assert_eq!(
        base.derniere_facture_recue().unwrap().as_deref(),
        Some("SIM-RECUE-0002")
    );
    let conn = brut(&chemin);
    assert!(
        conn.execute("UPDATE facture_recue SET octets = x'00'", [])
            .is_err()
    );
    assert!(conn.execute("DELETE FROM facture_recue", []).is_err());

    // Réponse : motif exigé pour un refus, une seule réponse.
    assert!(
        base.repondre_facture_recue(premiere.id, CodeStatut::Refusee, Some(" "), H)
            .is_err()
    );
    base.repondre_facture_recue(
        premiere.id,
        CodeStatut::Refusee,
        Some("quantité erronée"),
        H,
    )
    .unwrap();
    assert!(
        base.repondre_facture_recue(premiere.id, CodeStatut::Acceptee, None, H)
            .is_err()
    );
    let liste = base.factures_recues().unwrap();
    let premiere = liste
        .iter()
        .find(|r| r.identifiant_pa == "SIM-RECUE-0001")
        .unwrap();
    assert_eq!(premiere.dernier_statut, Some(CodeStatut::Refusee));
    let ops = base.operations_a_traiter(H).unwrap();
    assert!(matches!(&ops[0].envoi, EnvoiPa::Statut(s) if s.identifiant_pa == "SIM-RECUE-0001"));
}

#[test]
fn fac10_journal_verifie_apres_depot_statuts_et_reception() {
    let mut base = base(&sas());
    let id = facture_pro(&mut base);
    let (op, _) = depot(&mut base, H);
    base.noter_tentative(op, &reussie("SIM-ok-1"), "simulee", H)
        .unwrap();
    base.ajouter_statuts(id, &[statut(CodeStatut::Deposee, "t")], "simulee", H)
        .unwrap();
    base.recevoir_facture(&recue("SIM-RECUE-0001"), None, H)
        .unwrap();
    let journal = base.journal().unwrap();
    for e in ["transmission_pa", "statut_pa", "reception"] {
        assert!(journal.iter().any(|j| j.evenement == e), "{e}");
    }
    assert_eq!(base.verifier_journal().unwrap(), journal.len());
}

#[test]
fn migration_0010_non_destructive_depuis_une_base_j3() {
    let chemin = temporaire("sqlite3");
    {
        let mut base = Base::ouvrir(&chemin).unwrap();
        base.enregistrer_entreprise(&sas()).unwrap();
        facture_pro(&mut base);
    }
    let avant = {
        let conn = rusqlite::Connection::open(&chemin).unwrap();
        conn.execute_batch(
            "DROP TABLE tentative_pa; DROP TABLE operation_pa; DROP TABLE statut_pa;
             DROP TABLE encaissement; DROP TABLE ereporting; DROP TABLE facture_recue;
             PRAGMA user_version = 9;",
        )
        .unwrap();
        conn.query_row("SELECT fige FROM document", [], |r| r.get::<_, String>(0))
            .unwrap()
    };
    let base = Base::ouvrir(&chemin).unwrap();
    let id = base.documents(&FiltreDocuments::default()).unwrap()[0].id;
    assert_eq!(base.fige(id).unwrap(), Some(avant));
    // Les factures émises avant le J4 ne sont pas mises en file rétroactivement.
    assert!(base.file_pa().unwrap().is_empty());
    assert_eq!(
        base.verifier_journal().unwrap(),
        base.journal().unwrap().len()
    );
    std::fs::remove_file(&chemin).ok();
}

#[test]
fn export_contient_les_factures_recues() {
    let mut base = base(&sas());
    base.recevoir_facture(&recue("SIM-RECUE-0001"), None, H)
        .unwrap();
    let parent = temporaire("d");
    let export = base.exporter(&parent, date(2026, 12, 8)).unwrap();
    let recues: Vec<_> = std::fs::read_dir(export.dossier.join("recues"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(recues.len(), 1);
    assert_eq!(std::fs::read(&recues[0]).unwrap(), b"%PDF-1.7 fournisseur");
    // Nom interne, jamais celui donné par la plateforme.
    assert!(!recues[0].to_string_lossy().contains("passwd"));
    std::fs::remove_dir_all(&parent).ok();
}
