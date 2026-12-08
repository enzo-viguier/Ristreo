//! J4 : file d'envoi vers la plateforme agréée, statuts, encaissements, e-reporting, factures
//! reçues (FACTURE §9, §10, §11).
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;
use ristreo_stockage::{Base, EnvoiPa, Tentative};
use rust_decimal_macros::dec;
use sha2::{Digest, Sha256};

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
        base.documents_a_relever(
            "simulee",
            &[
                CodeStatut::Rejetee,
                CodeStatut::Refusee,
                CodeStatut::Encaissee
            ]
        )
        .unwrap(),
        vec![(id, "SIM-ok-1".into())]
    );
    // Statut final reçu : plus de relève. Autre plateforme : rien à relever.
    assert!(
        base.documents_a_relever(
            "autre",
            &[
                CodeStatut::Rejetee,
                CodeStatut::Refusee,
                CodeStatut::Encaissee
            ]
        )
        .unwrap()
        .is_empty()
    );
    base.ajouter_statuts(id, &[statut(CodeStatut::Refusee, "t")], "simulee", H)
        .unwrap();
    assert!(
        base.documents_a_relever(
            "simulee",
            &[
                CodeStatut::Rejetee,
                CodeStatut::Refusee,
                CodeStatut::Encaissee
            ]
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn changement_de_plateforme_redepose_les_factures_deposees_ailleurs() {
    let mut base = base(&sas());
    let id = facture_pro(&mut base);
    let (op, _) = depot(&mut base, H);
    base.noter_tentative(op, &reussie("SIM-ok-1"), "simulee", H)
        .unwrap();
    assert_eq!(base.remettre_en_file_depots("simulee", H).unwrap(), 0);
    assert_eq!(base.remettre_en_file_depots("reelle", H).unwrap(), 1);
    // Une seule fois : le redépôt en attente n'est pas doublé.
    assert_eq!(base.remettre_en_file_depots("reelle", H).unwrap(), 0);
    let (nouvelle, d) = depot(&mut base, PLUS_TARD);
    assert_ne!(nouvelle, op);
    assert_eq!(d.reference, nouvelle);
    // Tant que le redépôt n'a pas réussi, aucun identifiant de la simulée n'est réutilisé.
    let fige = base.document_fige(id).unwrap();
    base.encaisser(id, &ventiler(&fige, dec!(20), date(2026, 12, 10)), true, H)
        .unwrap();
    assert_eq!(base.operations_a_traiter(PLUS_TARD).unwrap().len(), 1);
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
    // L'ancienne opération reste en trace mais n'est plus proposée ni rejouable : un second
    // rejeu (double clic) déposerait la facture deux fois.
    assert_eq!(base.file_pa().unwrap().len(), 1);
    assert!(base.rejouer_operation(op, H).is_err());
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
    // Encaissée avant que le dépôt soit fait : le statut attend le dépôt, il n'est pas perdu.
    base.encaisser(id, &enc, true, H).unwrap();
    let (op, _) = depot(&mut base, H);
    base.noter_tentative(op, &reussie("SIM-ok-9"), "simulee", H)
        .unwrap();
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

fn sha(texte: &str) -> String {
    Sha256::digest(texte.as_bytes())
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect()
}

/// Les lots de règles livrés (0003 à 0009) ne changent jamais : un nouveau lot s'ajoute par
/// une nouvelle migration (il n'y a pas de lot TSV 0008).
#[test]
fn lots_de_regles_0003_a_0011_jamais_modifies() {
    let attendus = [
        (
            "0003-seuils",
            LOT_0003,
            "83b295380d11ac5d744f5362fc67c74e0a853bbb374f80e7d391adec5111cccc",
        ),
        (
            "0004-j2",
            LOT_0004,
            "6673e53cc7c80ecd8344d273c3f691a24d7916f4d61860ceb034da56db00ac4b",
        ),
        (
            "0005-conservation",
            LOT_0005,
            "d118b2624f6e4dcb3374df82a435fa67f81b1795e9a9101d27209df2e8e83e87",
        ),
        (
            "0006-franchise",
            LOT_0006,
            "aee6d801accfcfb0b6b8c187092211e2eb7d3826523a0c1446a3d872b4d20a23",
        ),
        (
            "0007-j3",
            LOT_0007,
            "ff08613047600b0d10e0c2e46613c7950e1c85e8af35b6c36c20837d0ab67b48",
        ),
        (
            "0009-j4",
            LOT_0009,
            "82370f0f28e32682a49b920c40ce6bf1cea0096e018384d32f3079a910ef0481",
        ),
        (
            "0011-j4-decisions",
            LOT_0011,
            "6cc608f9179290f0281cbe0b5247b92bfb0fc2126d7166e77991675970dd6cce",
        ),
    ];
    for (nom, lot, empreinte) in attendus {
        assert_eq!(
            sha(lot),
            empreinte,
            "lot {nom} modifié : créer un nouveau lot au lieu de le modifier"
        );
    }
}

#[test]
fn fac93_encaissement_d_une_facture_avec_avoir_limite_au_reste_du() {
    let mut base = base(&sas());
    // 100 € + 50 € HT à 20 % : 180 € TTC.
    let id = facture(
        &mut base,
        date(2026, 12, 8),
        vec![
            ligne(dec!(100), dec!(20), Nature::Service),
            ligne(dec!(50), dec!(20), Nature::Service),
        ],
    );
    // Avoir partiel d'une seule ligne : 120 € TTC. Reste dû : 60 €.
    let mut avoir = avoir_de(&base, id, date(2026, 12, 9));
    avoir.lignes.truncate(1);
    let (_, numero) = emettre(&mut base, avoir);
    numero.unwrap();
    let fige = base.document_fige(id).unwrap();
    let trop = ventiler(&fige, dec!(60.01), date(2026, 12, 10));
    assert!(base.encaisser(id, &trop, false, H).is_err());
    // Le montant de la facture entière est refusé : l'avoir est déduit.
    let entier = ventiler(&fige, dec!(180), date(2026, 12, 10));
    assert!(base.encaisser(id, &entier, false, H).is_err());
    assert_eq!(base.document(id).unwrap().statut, Statut::Validee);
    let reste = ventiler(&fige, dec!(60), date(2026, 12, 10));
    base.encaisser(id, &reste, false, H).unwrap();
    assert_eq!(base.document(id).unwrap().statut, Statut::Payee);
}

#[test]
fn fac92_pdf_altere_jamais_depose_echec_definitif() {
    let (mut base, chemin) = base_disque();
    let id = facture_pro(&mut base);
    {
        // Falsification hors de l'application : on retire d'abord le garde-fou d'immuabilité.
        let conn = brut(&chemin);
        assert!(
            conn.execute(
                "UPDATE document SET pdf = x'00' WHERE id = ?1",
                [id.to_string()]
            )
            .is_err(),
            "le déclencheur d'immuabilité doit refuser la modification"
        );
        conn.execute_batch("DROP TRIGGER document_immuable;")
            .unwrap();
        conn.execute(
            "UPDATE document SET pdf = x'00' WHERE id = ?1",
            [id.to_string()],
        )
        .unwrap();
    }
    // Rien n'est offert à la pompe : la plateforme n'est jamais appelée.
    assert!(base.operations_a_traiter(PLUS_TARD).unwrap().is_empty());
    let file = base.file_pa().unwrap();
    assert_eq!(file.len(), 1);
    assert!(matches!(
        &file[0].etat,
        EtatFile::EnEchec { definitif: true, message } if message.contains("PDF")
    ));
    // Aucun nouveau passage : l'échec définitif ne se rejoue pas tout seul.
    assert!(base.operations_a_traiter(PLUS_TARD).unwrap().is_empty());
    assert!(
        base.documents_a_relever(
            "simulee",
            &[
                CodeStatut::Rejetee,
                CodeStatut::Refusee,
                CodeStatut::Encaissee
            ]
        )
        .unwrap()
        .is_empty()
    );
    std::fs::remove_file(&chemin).ok();
}

#[test]
fn fac92_delai_exponentiel_plafonne_a_6_h() {
    use chrono::{DateTime, Duration};
    let mut base = base(&sas());
    facture_pro(&mut base);
    let mut t = DateTime::parse_from_rfc3339(H).unwrap();
    // Délai après le n-ième échec : 2^(n-1) minutes, au plus 360 minutes.
    let attendus = [1, 2, 4, 8, 16, 32, 64, 128, 256, 360, 360, 360];
    for (n, minutes) in attendus.into_iter().enumerate() {
        let (op, _) = depot(&mut base, &t.to_rfc3339());
        base.noter_tentative(
            op,
            &Tentative::EchecTemporaire("coupure".into()),
            "simulee",
            &t.to_rfc3339(),
        )
        .unwrap();
        let juste_avant = (t + Duration::minutes(minutes) - Duration::seconds(1)).to_rfc3339();
        assert!(
            base.operations_a_traiter(&juste_avant).unwrap().is_empty(),
            "échec {} : trop tôt",
            n + 1
        );
        t += Duration::minutes(minutes);
        assert_eq!(
            base.operations_a_traiter(&t.to_rfc3339()).unwrap().len(),
            1,
            "échec {} : prêt après {minutes} min",
            n + 1
        );
    }
}

#[test]
fn operation_illisible_notee_en_echec_sans_bloquer_la_file() {
    let (mut base, chemin) = base_disque();
    brut(&chemin)
        .execute(
            "INSERT INTO operation_pa (id, genre, donnees, cree_le)
             VALUES ('00000000-0000-7000-8000-000000000001', 'statut', '{', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    facture_pro(&mut base);
    // Le dépôt de la facture part quand même ; l'opération illisible est en échec définitif.
    depot(&mut base, H);
    let file = base.file_pa().unwrap();
    assert!(file.iter().any(|l| matches!(
        l.etat,
        EtatFile::EnEchec {
            definitif: true,
            ..
        }
    )));
}

#[test]
fn declaration_rejouee_listee_une_fois_avec_sa_derniere_operation() {
    let mut base = base(&sas());
    let declaration = EReporting {
        genre: GenreEReporting::Transactions,
        periode: periode_calendaire(date(2026, 11, 8), 1),
        lignes: Vec::new(),
        manques: Vec::new(),
        facultatif: true,
        obligatoire_le: None,
    };
    base.enregistrer_ereporting(&declaration, H).unwrap();
    let op = base.ereportings().unwrap()[0].operation_id.unwrap();
    base.noter_tentative(op, &Tentative::EchecDefinitif("refus".into()), "simulee", H)
        .unwrap();
    let nouvelle = base.rejouer_operation(op, H).unwrap();
    let liste = base.ereportings().unwrap();
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0].operation_id, Some(nouvelle));
    assert_eq!(liste[0].etat, EtatFile::EnAttente);
}
