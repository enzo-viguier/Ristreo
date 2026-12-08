//! Stockage du J3 : migration 0008, options retenues à l'acceptation (DEVIS §9), factures
//! échues, réglages, envois journalisés, import et export CSV des clients.
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;
use ristreo_stockage::{Base, ChoixDoublon, Envoi, GenreEnvoi};
use rust_decimal_macros::dec;

/// Devis envoyé : deux lignes ordinaires, deux options (positions 2 et 3).
fn devis_avec_options(base: &mut Base) -> uuid::Uuid {
    let mut devis = Document::nouveau(TypeDocument::Devis, date(2026, 12, 8), 30);
    devis.client = Some(client());
    devis.date_validite = Some(date(2027, 1, 31));
    let option = |prix| Ligne {
        optionnelle: true,
        ..ligne(prix, dec!(20), Nature::Bien)
    };
    devis.lignes = vec![
        ligne(dec!(1000), dec!(20), Nature::Bien),
        ligne(dec!(500), dec!(10), Nature::Service),
        option(dec!(200)),
        option(dec!(100)),
    ];
    let (id, n) = emettre(base, devis);
    n.unwrap();
    id
}

#[test]
fn dev9_options_retenues_immuables_apres_acceptation() {
    let chemin = temporaire("sqlite3");
    let mut base = Base::ouvrir(&chemin).unwrap();
    base.enregistrer_entreprise(&sas()).unwrap();
    let id = devis_avec_options(&mut base);
    let lu = base.document(id).unwrap();
    assert!(lu.lignes[2].optionnelle && !lu.lignes[0].optionnelle);
    base.accepter_devis(id, &[3], H).unwrap();
    let accepte = base.document(id).unwrap();
    assert_eq!(accepte.statut, Statut::Accepte);
    assert_eq!(accepte.options_retenues, vec![3]);
    // Facturation : seules les options retenues entrent au total.
    let facture = accepte.facturer(date(2026, 12, 9), 30).unwrap();
    assert_eq!(facture.lignes.len(), 3);
    // Le figé n'est pas réécrit.
    assert_eq!(
        base.document_fige(id).unwrap().document.options_retenues,
        Vec::<usize>::new()
    );
    // Aucune requête ne change ensuite les options, même en contournant l'API.
    let conn = rusqlite::Connection::open(&chemin).unwrap();
    for sql in [
        "UPDATE document SET options_retenues = '[2]' WHERE id = ?1",
        "UPDATE document SET options_retenues = NULL WHERE id = ?1",
    ] {
        assert!(conn.execute(sql, [id.to_string()]).is_err(), "{sql}");
    }
    drop(conn);
    let journal = base.journal().unwrap();
    let derniere = journal.last().unwrap();
    assert!(
        derniere.donnees.contains("\"options\":[3]"),
        "{}",
        derniere.donnees
    );
    assert_eq!(base.verifier_journal().unwrap(), journal.len());
    drop(base);
    std::fs::remove_file(chemin).ok();
}

#[test]
fn dev9_options_invalides_refusees_sans_changer_le_statut() {
    let mut base = base(&sas());
    let id = devis_avec_options(&mut base);
    for options in [&[0][..], &[9], &[2, 2]] {
        assert!(base.accepter_devis(id, options, H).is_err());
        assert_eq!(base.document(id).unwrap().statut, Statut::Envoye);
    }
    // Acceptation simple (sans option) par le changement de statut.
    base.changer_statut(id, Statut::Accepte, H).unwrap();
    assert!(base.document(id).unwrap().options_retenues.is_empty());
    assert!(base.accepter_devis(id, &[2], H).is_err());
}

#[test]
fn factures_echues_hors_payees_et_annulees_par_avoir() {
    let mut base = base(&sas());
    let jour = date(2026, 11, 1);
    let echue = facture(
        &mut base,
        jour,
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    let payee = facture(
        &mut base,
        jour,
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    base.changer_statut(payee, Statut::Payee, H).unwrap();
    let annulee = facture(
        &mut base,
        jour,
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    let (_, n) = emettre_avoir(&mut base, annulee, date(2026, 11, 2));
    n.unwrap();
    // Échéance : 01/12/2026 (30 jours, sans fin de mois par défaut ou fin de mois : avant le 01/01).
    let ids: Vec<_> = base
        .factures_echues(date(2027, 1, 2))
        .unwrap()
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids, vec![echue]);
    assert!(base.factures_echues(date(2026, 11, 15)).unwrap().is_empty());
}

#[test]
fn reglage_enregistre_et_relu() {
    let base = base(&sas());
    assert_eq!(base.reglage::<ConfigSmtp>("smtp").unwrap(), None);
    let config = ConfigSmtp {
        hote: "smtp.exemple.fr".into(),
        port: 587,
        securite: Securite::StartTls,
        utilisateur: "contact".into(),
        expediteur: "contact@exemple.fr".into(),
        nom_expediteur: None,
    };
    base.enregistrer_reglage("smtp", &config).unwrap();
    base.enregistrer_reglage("smtp", &config).unwrap();
    assert_eq!(base.reglage("smtp").unwrap(), Some(config));
}

#[test]
fn f10_envoi_journalise_sans_corps_et_premiere_relance() {
    let mut base = base(&sas());
    let id = facture(
        &mut base,
        date(2026, 11, 1),
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    let envoi = |genre| Envoi {
        genre,
        mode: "smtp".into(),
        destinataires: vec!["compta@cafe.example".into()],
        objet: "Facture".into(),
        sha256_pdf: None,
        penalites: None,
        horodatage: String::new(),
    };
    base.journaliser_envoi(
        id,
        &envoi(GenreEnvoi::Document),
        "2026-11-01T10:00:00+01:00",
    )
    .unwrap();
    assert_eq!(base.premiere_relance(id).unwrap(), None);
    base.journaliser_envoi(id, &envoi(GenreEnvoi::Relance), "2026-12-10T10:00:00+01:00")
        .unwrap();
    base.journaliser_envoi(id, &envoi(GenreEnvoi::Relance), "2026-12-20T10:00:00+01:00")
        .unwrap();
    assert_eq!(base.envois(id).unwrap().len(), 3);
    assert_eq!(base.premiere_relance(id).unwrap(), Some(date(2026, 12, 10)));
    let journal = base.journal().unwrap();
    assert!(journal.iter().all(|e| !e.donnees.contains("corps")));
    assert_eq!(base.verifier_journal().unwrap(), journal.len());
    // Un brouillon ne s'envoie pas.
    let brouillon = base
        .enregistrer_brouillon(
            Document::nouveau(TypeDocument::Facture, date(2026, 12, 8), 30),
            H,
        )
        .unwrap();
    assert!(
        base.journaliser_envoi(brouillon.id, &envoi(GenreEnvoi::Document), H)
            .is_err()
    );
}

#[test]
fn migration_0008_non_destructive_depuis_une_base_j2() {
    let chemin = temporaire("sqlite3");
    {
        let mut base = Base::ouvrir(&chemin).unwrap();
        base.enregistrer_entreprise(&sas()).unwrap();
        devis_accepte(&mut base, date(2026, 12, 8));
        facture(
            &mut base,
            date(2026, 12, 8),
            vec![ligne(dec!(100), dec!(20), Nature::Service)],
        );
    }
    // Retour à l'état J2 (version 7) : ce que la migration 0008 ajoute est retiré.
    let avant = {
        let conn = rusqlite::Connection::open(&chemin).unwrap();
        conn.execute_batch(
            "DROP TABLE tentative_pa; DROP TABLE operation_pa; DROP TABLE statut_pa;
             DROP TABLE encaissement; DROP TABLE ereporting; DROP TABLE facture_recue;
             DROP TRIGGER document_immuable_j3;
             DROP INDEX journal_document;
             DROP TABLE reglage;
             ALTER TABLE document DROP COLUMN options_retenues;
             ALTER TABLE ligne DROP COLUMN optionnelle;
             PRAGMA user_version = 7;",
        )
        .unwrap();
        let documents: Vec<(String, String)> = conn
            .prepare("SELECT id, fige FROM document ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        documents
    };
    let base = Base::ouvrir(&chemin).unwrap();
    let journal = base.journal().unwrap();
    assert_eq!(base.verifier_journal().unwrap(), journal.len());
    for (id, fige) in &avant {
        assert_eq!(base.fige(id.parse().unwrap()).unwrap().as_ref(), Some(fige));
        let doc = base.document(id.parse().unwrap()).unwrap();
        assert!(doc.lignes.iter().all(|l| !l.optionnelle));
        assert!(doc.options_retenues.is_empty());
    }
    drop(base);
    std::fs::remove_file(chemin).ok();
}

// --- CSV clients ---

fn client_complet() -> Client {
    Client {
        email: Some("compta@cafe.example".into()),
        telephone: Some("+33 4 67 00 00 00".into()),
        notes: Some("=HYPERLINK(\"x\")".into()),
        num_tva: Some("FR19900000002".into()),
        adresse_electronique: Some("900000002".into()),
        adresses: vec![
            AdresseClient {
                usage: UsageAdresse::Facturation,
                adresse: adresse(),
            },
            AdresseClient {
                usage: UsageAdresse::Execution,
                adresse: Adresse {
                    ligne: "Chantier ; bât. B".into(),
                    code_postal: "34070".into(),
                    ville: "Montpellier".into(),
                    pays: "FR".into(),
                },
            },
        ],
        ..client()
    }
}

#[test]
fn csv_export_puis_reimport_sans_perte_ni_doublon() {
    let source = base(&sas());
    let c1 = source.enregistrer_client(client_complet()).unwrap();
    let c2 = source
        .enregistrer_client(Client {
            type_client: TypeClient::Particulier,
            nom: "Jeanne Martin".into(),
            siren: None,
            ..client()
        })
        .unwrap();
    let csv = source.exporter_clients_csv().unwrap();
    assert!(csv.starts_with('\u{feff}'));
    // Base neuve : tout est nouveau, identique à l'identifiant près.
    let mut cible = base(&sas());
    let apercu = cible.analyser_import_clients(csv.as_bytes()).unwrap();
    assert!(
        apercu.rejets.is_empty() && apercu.doublons.is_empty(),
        "{apercu:?}"
    );
    assert_eq!(apercu.nouveaux.len(), 2);
    cible.importer_clients(&apercu, &[]).unwrap();
    let mut importes = cible.chercher_clients("").unwrap();
    importes.sort_by(|a, b| a.nom.cmp(&b.nom));
    for (importe, origine) in importes.iter().zip([&c1, &c2]) {
        assert_eq!(
            &Client {
                id: origine.id,
                ..importe.clone()
            },
            origine
        );
    }
    // Même base : tout est doublon (par identifiant), rien n'est ajouté.
    let mut meme = source;
    let apercu = meme.analyser_import_clients(csv.as_bytes()).unwrap();
    assert_eq!(apercu.doublons.len(), 2);
    assert!(apercu.doublons.iter().all(|d| d.critere == "identifiant"));
    let rapport = meme.importer_clients(&apercu, &[]).unwrap();
    assert_eq!((rapport.ajoutes, rapport.ignores), (0, 2));
    assert_eq!(meme.chercher_clients("").unwrap().len(), 2);
}

#[test]
fn csv_lignes_invalides_rapportees() {
    let base = base(&sas());
    let csv = "nom;type;siren;email\n\
               Café Lumière;professionnel;900000002;a@b.fr\n\
               ;professionnel;;\n\
               Bar;fournisseur;;\n\
               Brasserie;professionnel;1234;\n\
               Bistrot;;;pas-un-email\n\
               CAFÉ  lumière;professionnel;900 000 002;\n";
    let apercu = base.analyser_import_clients(csv.as_bytes()).unwrap();
    assert_eq!(apercu.nouveaux.len(), 1);
    let lignes: Vec<_> = apercu.rejets.iter().map(|r| r.ligne).collect();
    assert_eq!(lignes, vec![3, 4, 5, 6, 7], "{:?}", apercu.rejets);
    assert!(apercu.rejets[2].message.contains("SIREN"));
    assert!(apercu.rejets[4].message.contains("ligne 2"));
    assert!(
        base.analyser_import_clients(b"societe;ville\nX;Y\n")
            .is_err()
    );
}

#[test]
fn csv_doublon_non_ecrase_sans_confirmation() {
    let mut base = base(&sas());
    let existant = base.enregistrer_client(client()).unwrap();
    let csv = "nom;siren;email\nAutre nom;900000002;nouveau@cafe.example\n";
    let apercu = base.analyser_import_clients(csv.as_bytes()).unwrap();
    assert_eq!(apercu.doublons.len(), 1);
    assert_eq!(apercu.doublons[0].critere, "SIREN");
    base.importer_clients(&apercu, &[]).unwrap();
    assert_eq!(base.client(existant.id).unwrap(), existant);
    base.importer_clients(&apercu, &[ChoixDoublon::Remplacer])
        .unwrap();
    let remplace = base.client(existant.id).unwrap();
    assert_eq!(remplace.nom, "Autre nom");
    assert_eq!(base.chercher_clients("").unwrap().len(), 1);
}

#[test]
fn csv_cellule_formule_neutralisee_et_restituee() {
    let base = base(&sas());
    base.enregistrer_client(client_complet()).unwrap();
    let csv = base.exporter_clients_csv().unwrap();
    assert!(csv.contains("'=HYPERLINK"), "{csv}");
    assert!(csv.contains("'+33 4"), "{csv}");
    assert!(!csv.contains(";=HYPERLINK") && !csv.contains(";\"=HYPERLINK"));
    let apercu = Base::en_memoire()
        .unwrap()
        .analyser_import_clients(csv.as_bytes())
        .unwrap();
    assert_eq!(
        apercu.nouveaux[0].notes.as_deref(),
        Some("=HYPERLINK(\"x\")")
    );
    assert_eq!(
        apercu.nouveaux[0].telephone.as_deref(),
        Some("+33 4 67 00 00 00")
    );
}

#[test]
fn csv_windows_1252_decode() {
    let base = base(&sas());
    // « Café Lumière » et « Œuvre », séparateur virgule, en Windows-1252.
    let mut octets = b"nom,ville\nCaf".to_vec();
    octets.push(0xE9);
    octets.extend_from_slice(b" Lumi");
    octets.push(0xE8);
    octets.extend_from_slice(b"re,Montpellier\n");
    octets.push(0x8C);
    octets.extend_from_slice(b"uvre,Paris\n");
    let apercu = base.analyser_import_clients(&octets).unwrap();
    assert!(apercu.windows_1252);
    let noms: Vec<_> = apercu.nouveaux.iter().map(|c| c.nom.as_str()).collect();
    assert_eq!(noms, vec!["Café Lumière", "Œuvre"]);
}

#[test]
fn dev9_acceptation_partielle_refusee_en_bloc() {
    let mut base = base(&sas());
    let id = devis_avec_options(&mut base);
    let avant = base.journal().unwrap().len();
    assert!(base.accepter_devis(id, &[3, 0], H).is_err());
    let doc = base.document(id).unwrap();
    assert_eq!(doc.statut, Statut::Envoye);
    assert!(doc.options_retenues.is_empty());
    assert_eq!(base.journal().unwrap().len(), avant);
    // Un brouillon ne s'accepte pas.
    let brouillon = base
        .enregistrer_brouillon(
            Document::nouveau(TypeDocument::Devis, date(2026, 12, 8), 30),
            H,
        )
        .unwrap();
    assert!(base.accepter_devis(brouillon.id, &[], H).is_err());
}

#[test]
fn f10_envoi_journalise_seulement_les_champs_attendus() {
    let mut base = base(&sas());
    let id = facture(
        &mut base,
        date(2026, 11, 1),
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    let envoi = Envoi {
        genre: GenreEnvoi::Relance,
        mode: "smtp".into(),
        destinataires: vec!["compta@cafe.example".into()],
        objet: "Relance".into(),
        sha256_pdf: Some("ab".into()),
        penalites: Some(dec!(1.87)),
        horodatage: String::new(),
    };
    base.journaliser_envoi(id, &envoi, H).unwrap();
    let entree = base.journal().unwrap().into_iter().last().unwrap();
    let json: serde_json::Value = serde_json::from_str(&entree.donnees).unwrap();
    let mut cles: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
    cles.sort();
    assert_eq!(
        cles,
        [
            "destinataires",
            "genre",
            "mode",
            "objet",
            "penalites",
            "sha256_pdf"
        ]
    );
}

#[test]
fn csv_mal_forme_refuse_ou_rapporte_sans_panique() {
    let mut base = base(&sas());
    for octets in [
        &b""[..],
        "\u{feff}nom;siren\n".as_bytes(),
        b"nom;siren\n\"Caf\xc3\xa9;123\n",
        b"nom;siren\nA;900000002;x;y;z\n",
        &[0xFF, 0xFE, 0x00, 0x41][..],
    ] {
        if let Ok(apercu) = base.analyser_import_clients(octets) {
            base.importer_clients(&apercu, &[]).unwrap();
        }
    }
    assert!(
        base.analyser_import_clients(&vec![b'a'; 6 * 1024 * 1024])
            .is_err()
    );
}

#[test]
fn csv_doublon_par_identifiant_avant_siren() {
    let mut base = base(&sas());
    let zeta = base
        .enregistrer_client(Client {
            nom: "Zeta".into(),
            siren: Some("111111111".into()),
            ..client()
        })
        .unwrap();
    let beta = base
        .enregistrer_client(Client {
            nom: "Beta".into(),
            siren: Some("222222222".into()),
            ..client()
        })
        .unwrap();
    let csv = format!("identifiant;nom;siren\n{};Zeta;222222222\n", zeta.id);
    let apercu = base.analyser_import_clients(csv.as_bytes()).unwrap();
    assert_eq!(apercu.doublons[0].existant.id, zeta.id);
    assert_eq!(apercu.doublons[0].critere, "identifiant");
    base.importer_clients(&apercu, &[ChoixDoublon::Remplacer])
        .unwrap();
    assert_eq!(base.client(beta.id).unwrap(), beta);
}

#[test]
fn fac3_relance_preparee_dans_la_messagerie_ne_vaut_pas_mise_en_demeure() {
    let mut base = base(&sas());
    let id = facture(
        &mut base,
        date(2026, 11, 1),
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    let relance = |mode: &str| Envoi {
        genre: GenreEnvoi::Relance,
        mode: mode.into(),
        destinataires: vec!["a@b.fr".into()],
        objet: "Relance".into(),
        sha256_pdf: None,
        penalites: None,
        horodatage: String::new(),
    };
    base.journaliser_envoi(id, &relance("messagerie"), "2026-12-05T10:00:00+01:00")
        .unwrap();
    assert_eq!(base.premiere_relance(id).unwrap(), None);
    base.journaliser_envoi(id, &relance("smtp"), "2026-12-12T10:00:00+01:00")
        .unwrap();
    assert_eq!(base.premiere_relance(id).unwrap(), Some(date(2026, 12, 12)));
}

#[test]
fn csv_completer_la_fiche_existante() {
    let mut base = base(&sas());
    let existant = base.enregistrer_client(client()).unwrap();
    let csv = "nom;siren;email\nAutre nom;900000002;nouveau@cafe.example\n";
    let apercu = base.analyser_import_clients(csv.as_bytes()).unwrap();
    let rapport = base
        .importer_clients(&apercu, &[ChoixDoublon::Completer])
        .unwrap();
    assert_eq!(rapport.completes, 1);
    let fiche = base.client(existant.id).unwrap();
    // Le nom saisi reste ; l'e-mail vide est complété.
    assert_eq!(fiche.nom, existant.nom);
    assert_eq!(fiche.email.as_deref(), Some("nouveau@cafe.example"));
    assert_eq!(base.chercher_clients("").unwrap().len(), 1);
}
