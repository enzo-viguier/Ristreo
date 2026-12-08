//! Stockage du J2 : avoirs (série A), factures liées à un devis, franchise, Factur-X stocké,
//! sauvegarde, restauration et export (FACTURE §4.1, §7, §8, §10, §11).
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use chrono::NaiveDate;
use ristreo_domaine::*;
use ristreo_stockage::{Base, Emission, Error, FiltreDocuments, Production};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const H: &str = "2026-12-08T10:00:00+01:00";

fn date(a: i32, m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, j).unwrap()
}

fn temporaire(extension: &str) -> PathBuf {
    std::env::temp_dir().join(format!("ristreo-j2-{}.{extension}", Uuid::now_v7()))
}

fn adresse() -> Adresse {
    Adresse {
        ligne: "12 rue du Torréfacteur".into(),
        code_postal: "34000".into(),
        ville: "Montpellier".into(),
        pays: "FR".into(),
    }
}

fn sas() -> Entreprise {
    Entreprise {
        denomination: "Brûlerie des Remparts".into(),
        forme: FormeJuridique::Sas,
        adresse_siege: adresse(),
        siren: Some("900000001".into()),
        rcs_ville: Some("Montpellier".into()),
        capital: Some(dec!(10000)),
        num_tva: Some("FR68900000001".into()),
        regimes_tva: vec![PeriodeRegime {
            regime: RegimeTva::ReelNormal,
            depuis: date(2020, 1, 1),
        }],
        ..Entreprise::default()
    }
}

fn client() -> Client {
    Client {
        type_client: TypeClient::Professionnel,
        nom: "Café Lumière SARL".into(),
        siren: Some("900000002".into()),
        adresses: vec![AdresseClient {
            usage: UsageAdresse::Facturation,
            adresse: adresse(),
        }],
        ..Client::default()
    }
}

fn ligne(prix: Decimal, taux: Decimal, nature: Nature) -> Ligne {
    Ligne {
        designation: "Prestation".into(),
        quantite: dec!(1),
        unite: "forfait".into(),
        code_unite: "LS".into(),
        prix_unitaire_ht: prix,
        taux_tva: Some(taux),
        nature,
        ..Ligne::default()
    }
}

/// Production comme l'application : contrôles (y compris avoir et franchise), figé, faux PDF,
/// XML factice pour les factures et avoirs.
fn produire(e: Emission<'_>) -> Result<Production, String> {
    let mut anomalies = controler(e.entreprise, e.document, e.regles);
    anomalies.extend(controler_franchise(
        e.entreprise,
        e.document,
        e.cumul_franchise,
        e.regles,
    ));
    if let Some((origine, deja)) = &e.origine {
        anomalies.extend(controler_avoir(e.document, origine, *deja));
    }
    if !anomalies.is_empty() {
        return Err(anomalies
            .into_iter()
            .map(|a| a.message)
            .collect::<Vec<_>>()
            .join(" "));
    }
    let mut fige = preparer(e.entreprise, e.document, e.regles, Some(e.numero.into()))
        .map_err(|e| e.to_string())?;
    fige.logo_sha256 = e.logo_sha256.map(Into::into);
    let facturation = e.document.type_document.est_facturation();
    Ok(Production {
        fige: serde_json::to_string(&fige).map_err(|e| e.to_string())?,
        pdf: format!("%PDF {}", e.numero).into_bytes(),
        xml: facturation.then(|| format!("<xml>{}</xml>", e.numero).into_bytes()),
    })
}

fn base(entreprise: &Entreprise) -> Base {
    let base = Base::en_memoire().unwrap();
    base.enregistrer_entreprise(entreprise).unwrap();
    base
}

fn emettre(base: &mut Base, doc: Document) -> (Uuid, Result<String, Error>) {
    let doc = base.enregistrer_brouillon(doc, H).unwrap();
    (doc.id, base.emettre(doc.id, H, produire))
}

fn facture(base: &mut Base, jour: NaiveDate, lignes: Vec<Ligne>) -> Uuid {
    let mut doc = Document::nouveau(TypeDocument::Facture, jour, 30);
    doc.client = Some(client());
    doc.lignes = lignes;
    let (id, numero) = emettre(base, doc);
    numero.unwrap();
    id
}

fn avoir_de(base: &Base, id: Uuid, jour: NaiveDate) -> Document {
    let origine = base.document_fige(id).unwrap();
    let reference = origine
        .document
        .reference(origine.totaux.total_ttc)
        .unwrap();
    base.document(id).unwrap().avoir(reference, jour).unwrap()
}

fn emettre_avoir(base: &mut Base, id: Uuid, jour: NaiveDate) -> (Uuid, Result<String, Error>) {
    let avoir = avoir_de(base, id, jour);
    emettre(base, avoir)
}

#[test]
fn f07_avoirs_serie_a_continue_reference_figee_origine_inchangee() {
    let mut base = base(&sas());
    let jour = date(2026, 12, 8);
    let f1 = facture(
        &mut base,
        jour,
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    let f2 = facture(
        &mut base,
        jour,
        vec![ligne(dec!(50), dec!(20), Nature::Service)],
    );
    let fige_avant = base.fige(f1).unwrap();
    let pdf_avant = base.pdf(f1).unwrap();
    let (a1, n1) = emettre_avoir(&mut base, f1, jour);
    let (_, n2) = emettre_avoir(&mut base, f2, jour);
    assert_eq!(n1.unwrap(), "A2026-000001");
    assert_eq!(n2.unwrap(), "A2026-000002");
    // La série des factures n'est pas consommée par les avoirs.
    let f3 = facture(
        &mut base,
        jour,
        vec![ligne(dec!(10), dec!(20), Nature::Service)],
    );
    assert_eq!(base.document(f3).unwrap().numero.unwrap(), "F2026-000003");
    // Référence figée, origine intacte.
    let avoir = base.document_fige(a1).unwrap();
    let r = avoir.document.facture_origine.unwrap();
    assert_eq!((r.numero.as_str(), r.date), ("F2026-000001", jour));
    assert_eq!(base.fige(f1).unwrap(), fige_avant);
    assert_eq!(base.pdf(f1).unwrap(), pdf_avant);
    assert_eq!(
        base.document(a1).unwrap().type_document,
        TypeDocument::Avoir
    );
    // Listes : l'avoir est un avoir ; la facture est annulée par avoir.
    let avoirs = base
        .documents(&FiltreDocuments {
            type_document: Some(TypeDocument::Avoir),
            ..FiltreDocuments::default()
        })
        .unwrap();
    assert_eq!(avoirs.len(), 2);
    let factures = base
        .documents(&FiltreDocuments {
            type_document: Some(TypeDocument::Facture),
            ..FiltreDocuments::default()
        })
        .unwrap();
    assert_eq!(factures.len(), 3);
    let r1 = factures.iter().find(|r| r.id == f1).unwrap();
    assert!(r1.annulee_par_avoir());
    assert_eq!(r1.reste_du(), dec!(0));
    assert_eq!(base.verifier_journal().unwrap(), 5);
}

#[test]
fn f07_second_avoir_au_dela_du_reste_refuse_sans_consommer_de_numero() {
    let mut base = base(&sas());
    let jour = date(2026, 12, 8);
    let f = facture(
        &mut base,
        jour,
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    let (_, n) = emettre_avoir(&mut base, f, jour);
    n.unwrap();
    let (id, refuse) = emettre_avoir(&mut base, f, jour);
    let erreur = refuse.unwrap_err().to_string();
    assert!(erreur.contains("dépasse"), "{erreur}");
    assert_eq!(base.document(id).unwrap().numero, None);
    let serie_a = base.series().unwrap().into_iter().find(|s| s.code == "A");
    assert_eq!(serie_a.unwrap().prochain, 2);
}

#[test]
fn f07_genre_et_lien_d_un_avoir_emis_immuables_en_base() {
    let mut base = base(&sas());
    let jour = date(2026, 12, 8);
    let f = facture(
        &mut base,
        jour,
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    let (a, n) = emettre_avoir(&mut base, f, jour);
    n.unwrap();
    let mut doc = base.document(a).unwrap();
    doc.statut = Statut::Brouillon;
    doc.numero = None;
    assert!(matches!(
        base.enregistrer_brouillon(doc, H),
        Err(Error::DocumentVerrouille)
    ));
}

/// Devis accepté de 1 000 € HT (20 %) + 500 € HT (10 %).
fn devis_accepte(base: &mut Base, jour: NaiveDate) -> Document {
    let mut devis = Document::nouveau(TypeDocument::Devis, jour, 30);
    devis.client = Some(client());
    devis.date_validite = Some(date(2027, 1, 31));
    devis.lignes = vec![
        ligne(dec!(1000), dec!(20), Nature::Bien),
        ligne(dec!(500), dec!(10), Nature::Service),
    ];
    let (id, n) = emettre(base, devis);
    n.unwrap();
    base.changer_statut(id, Statut::Accepte, H).unwrap();
    base.document(id).unwrap()
}

#[test]
fn acompte_puis_solde_en_base_solde_perime_refuse() {
    let mut base = base(&sas());
    let jour = date(2026, 12, 8);
    let regles = base.regles().unwrap();
    let devis = devis_accepte(&mut base, jour);
    let acompte = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(dec!(30)),
        &base.factures_liees(devis.id).unwrap(),
        &regles,
        jour,
        30,
    )
    .unwrap();
    let (acompte_id, n) = emettre(&mut base, acompte);
    assert_eq!(n.unwrap(), "F2026-000001");
    let liees = base.factures_liees(devis.id).unwrap();
    assert_eq!(liees.len(), 1);
    assert_eq!(liees[0].total_ht(), dec!(450.00));
    // Un solde préparé, puis un second acompte émis entre-temps : le solde est périmé.
    let solde = facturer_solde(&devis, &liees, &regles, jour, 30).unwrap();
    let solde = base.enregistrer_brouillon(solde, H).unwrap();
    let a2 = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(dec!(10)),
        &liees,
        &regles,
        jour,
        30,
    )
    .unwrap();
    emettre(&mut base, a2).1.unwrap();
    let erreur = base.emettre(solde.id, H, produire).unwrap_err().to_string();
    assert!(erreur.contains("ont changé"), "{erreur}");
    // Solde recréé : il déduit les deux acomptes.
    let liees = base.factures_liees(devis.id).unwrap();
    let solde = facturer_solde(&devis, &liees, &regles, jour, 30).unwrap();
    let (solde_id, n) = emettre(&mut base, solde);
    assert_eq!(n.unwrap(), "F2026-000003");
    let fige = base.document_fige(solde_id).unwrap();
    assert_eq!(fige.document.factures_deduites.len(), 2);
    assert_eq!(fige.totaux.total_ht, dec!(900.00));
    let resume = base.documents(&FiltreDocuments::default()).unwrap();
    let r = resume.iter().find(|r| r.id == acompte_id).unwrap();
    assert_eq!(r.nature_facture, NatureFacture::Acompte);
}

/// FACTURE §7 : un solde se corrige par un avoir total (déductions comprises) ; l'acompte
/// déjà déduit ne peut plus être crédité seul ; un acompte ne dépasse jamais le devis, même
/// préparé avant l'émission d'un autre ; une facture totale ne suit pas un acompte.
#[test]
fn f07_avoir_total_d_un_solde_et_cumul_du_devis_controle_a_l_emission() {
    let mut base = base(&sas());
    let jour = date(2026, 12, 8);
    let regles = base.regles().unwrap();
    let devis = devis_accepte(&mut base, jour);
    let acompte = |base: &Base, pct| {
        facturer_acompte(
            &sas(),
            &devis,
            Part::Pourcentage(pct),
            &base.factures_liees(devis.id).unwrap(),
            &regles,
            jour,
            30,
        )
        .unwrap()
    };
    // Deux acomptes de 60 % préparés avant toute émission : le second est refusé à l'émission.
    let a1 = base
        .enregistrer_brouillon(acompte(&base, dec!(60)), H)
        .unwrap();
    let a2 = base
        .enregistrer_brouillon(acompte(&base, dec!(60)), H)
        .unwrap();
    let totale = base
        .enregistrer_brouillon(devis.facturer(jour, 30).unwrap(), H)
        .unwrap();
    base.emettre(a1.id, H, produire).unwrap();
    let erreur = base.emettre(a2.id, H, produire).unwrap_err().to_string();
    assert!(erreur.contains("dépasse le reste"), "{erreur}");
    let erreur = base
        .emettre(totale.id, H, produire)
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("facturez le solde"), "{erreur}");

    let liees = base.factures_liees(devis.id).unwrap();
    let solde = facturer_solde(&devis, &liees, &regles, jour, 30).unwrap();
    let (solde_id, n) = emettre(&mut base, solde);
    assert_eq!(n.unwrap(), "F2026-000002");
    // Avoir sur l'acompte déjà déduit : refusé, il faut corriger le solde.
    let erreur = emettre_avoir(&mut base, a1.id, jour)
        .1
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("déjà déduite"), "{erreur}");
    // Avoir total du solde, sans retouche : accepté, au montant exact du solde.
    let (avoir_id, n) = emettre_avoir(&mut base, solde_id, jour);
    assert_eq!(n.unwrap(), "A2026-000001");
    assert_eq!(
        base.document_fige(avoir_id).unwrap().totaux.total_ttc,
        base.document_fige(solde_id).unwrap().totaux.total_ttc
    );
}

#[test]
fn seuil_majore_depasse_bloque_en_base_la_facture_qui_le_franchit() {
    let micro = Entreprise {
        denomination: "Camille Roux".into(),
        forme: FormeJuridique::MicroEntrepreneur,
        siret: Some("90000000300011".into()),
        num_tva: Some("FR74900000003".into()),
        regimes_tva: vec![PeriodeRegime {
            regime: RegimeTva::Franchise,
            depuis: date(2024, 1, 1),
        }],
        ..sas()
    };
    let mut base = base(&micro);
    let jour = date(2026, 12, 8);
    facture(
        &mut base,
        jour,
        vec![ligne(dec!(40000), dec!(20), Nature::Service)],
    );
    assert_eq!(base.cumul_annuel(jour).unwrap().services, dec!(40000));
    let mut doc = Document::nouveau(TypeDocument::Facture, jour, 30);
    doc.client = Some(client());
    doc.lignes = vec![ligne(dec!(2000), dec!(20), Nature::Service)];
    let (id, refuse) = emettre(&mut base, doc);
    assert!(refuse.unwrap_err().to_string().contains("seuil majoré"));
    assert_eq!(base.document(id).unwrap().numero, None);
}

#[test]
fn f10_xml_et_logo_figes_verifies_par_le_journal() {
    let mut base = base(&sas());
    let png: &[u8] = include_bytes!("../../../assets/ristreo-logos/5-web/favicon-16x16.png");
    base.enregistrer_logo(Some(png)).unwrap();
    let jour = date(2026, 12, 8);
    let f = facture(
        &mut base,
        jour,
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    assert_eq!(base.xml(f).unwrap().unwrap(), b"<xml>F2026-000001</xml>");
    let sha = base.document_fige(f).unwrap().logo_sha256.unwrap();
    let attendu: String = Sha256::digest(png)
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect();
    assert_eq!(sha, attendu);
    // Le logo change : l'aperçu du document émis garde l'ancien.
    base.enregistrer_logo(None).unwrap();
    assert_eq!(base.logo_fige(&sha).unwrap().unwrap(), png);
    assert_eq!(base.verifier_journal().unwrap(), 1);
}

/// Base sur fichier avec deux factures et un avoir.
fn base_fichier() -> (PathBuf, Base, Vec<Uuid>) {
    let chemin = temporaire("sqlite3");
    let mut base = Base::ouvrir(&chemin).unwrap();
    base.enregistrer_entreprise(&sas()).unwrap();
    let jour = date(2026, 12, 8);
    let f1 = facture(
        &mut base,
        jour,
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    let f2 = facture(
        &mut base,
        jour,
        vec![ligne(dec!(70), dec!(10), Nature::Bien)],
    );
    let (a, n) = emettre_avoir(&mut base, f1, jour);
    n.unwrap();
    (chemin, base, vec![f1, f2, a])
}

#[test]
fn f10_sauvegarde_puis_restauration_journal_verifie_documents_identiques() {
    let (chemin, mut base, ids) = base_fichier();
    let copie = temporaire("sqlite3");
    base.sauvegarder(&copie).unwrap();
    let avant: Vec<_> = ids
        .iter()
        .map(|id| {
            (
                base.fige(*id).unwrap(),
                base.pdf(*id).unwrap(),
                base.xml(*id).unwrap(),
            )
        })
        .collect();
    // Restaurer dans une base neuve (nouvel ordinateur) : tout revient à l'identique.
    let cible = temporaire("sqlite3");
    let mut neuve = Base::ouvrir(&cible).unwrap();
    let securite = temporaire("sqlite3");
    assert_eq!(neuve.restaurer(&copie, &securite).unwrap(), 3);
    let apres: Vec<_> = ids
        .iter()
        .map(|id| {
            (
                neuve.fige(*id).unwrap(),
                neuve.pdf(*id).unwrap(),
                neuve.xml(*id).unwrap(),
            )
        })
        .collect();
    assert_eq!(apres, avant);
    assert_eq!(neuve.entreprise().unwrap(), Some(sas()));
    // Restaurer la copie sur la base d'origine, inchangée depuis : accepté.
    assert_eq!(base.restaurer(&copie, &securite).unwrap(), 3);
    for f in [chemin, copie, cible, securite] {
        std::fs::remove_file(f).ok();
    }
}

/// Une copie d'une base du J1 (version 3, sans colonne `xml`) se contrôle sans erreur SQL.
#[test]
fn f10_copie_d_une_base_j1_controlee_avant_restauration() {
    let chemin = temporaire("sqlite3");
    let mut base = Base::ouvrir(&chemin).unwrap();
    base.enregistrer_entreprise(&sas()).unwrap();
    devis_accepte(&mut base, date(2026, 12, 8));
    let copie = temporaire("sqlite3");
    base.sauvegarder(&copie).unwrap();
    let conn = rusqlite::Connection::open(&copie).unwrap();
    conn.execute_batch(
        "DROP TRIGGER document_immuable_j2;
         ALTER TABLE document DROP COLUMN xml;
         PRAGMA user_version = 3;",
    )
    .unwrap();
    drop(conn);
    assert!(base.controler_sauvegarde(&copie).unwrap() >= 1);
    for f in [chemin, copie] {
        std::fs::remove_file(f).ok();
    }
}

#[test]
fn f10_restauration_refusee_si_le_journal_est_altere() {
    let (chemin, base, _) = base_fichier();
    let copie = temporaire("sqlite3");
    base.sauvegarder(&copie).unwrap();
    {
        let conn = rusqlite::Connection::open(&copie).unwrap();
        conn.execute_batch(
            "DROP TRIGGER journal_maj; UPDATE journal SET donnees = '{}' WHERE id = 1;",
        )
        .unwrap();
    }
    let mut neuve = Base::en_memoire().unwrap();
    let securite = temporaire("sqlite3");
    let erreur = neuve.restaurer(&copie, &securite).unwrap_err();
    assert!(
        matches!(erreur, Error::SauvegardeInvalide(ref m) if m.contains("journal")),
        "{erreur}"
    );
    // Rien n'a changé dans la base cible.
    assert_eq!(neuve.journal().unwrap().len(), 0);
    for f in [chemin, copie, securite] {
        std::fs::remove_file(f).ok();
    }
}

#[test]
fn f10_restauration_d_une_copie_anterieure_a_des_pieces_emises_refusee() {
    let (chemin, mut base, _) = base_fichier();
    let copie = temporaire("sqlite3");
    base.sauvegarder(&copie).unwrap();
    facture(
        &mut base,
        date(2026, 12, 9),
        vec![ligne(dec!(10), dec!(20), Nature::Service)],
    );
    let securite = temporaire("sqlite3");
    assert!(matches!(
        base.restaurer(&copie, &securite),
        Err(Error::SauvegardePerime)
    ));
    assert_eq!(base.verifier_journal().unwrap(), 4);
    for f in [chemin, copie] {
        std::fs::remove_file(f).ok();
    }
}

#[test]
fn f11_export_complet_pdf_xml_donnees_journal() {
    let (chemin, base, ids) = base_fichier();
    let parent = temporaire("d");
    let export = base.exporter(&parent, date(2026, 12, 8)).unwrap();
    assert_eq!(export.documents, 3);
    assert!(export.dossier.ends_with("Ristreo-export-2026-12-08"));
    for id in &ids {
        let numero = base.document(*id).unwrap().numero.unwrap();
        let pieces = export.dossier.join("pieces");
        assert_eq!(
            std::fs::read(pieces.join(format!("{numero}.pdf"))).unwrap(),
            base.pdf(*id).unwrap().unwrap()
        );
        assert_eq!(
            std::fs::read(pieces.join(format!("{numero}.xml"))).unwrap(),
            base.xml(*id).unwrap().unwrap()
        );
    }
    let journal: serde_json::Value =
        serde_json::from_slice(&std::fs::read(export.dossier.join("journal.json")).unwrap())
            .unwrap();
    assert_eq!(journal.as_array().unwrap().len(), 3);
    let donnees: serde_json::Value =
        serde_json::from_slice(&std::fs::read(export.dossier.join("donnees.json")).unwrap())
            .unwrap();
    assert_eq!(donnees["documents_emis"].as_array().unwrap().len(), 3);
    let lisezmoi = std::fs::read_to_string(export.dossier.join("LISEZMOI.txt")).unwrap();
    assert!(lisezmoi.contains("au moins 10 ans"));
    std::fs::remove_dir_all(parent).ok();
    std::fs::remove_file(chemin).ok();
}

#[test]
fn lots_de_regles_0003_a_0007_jamais_modifies() {
    for (lot, attendue) in [
        (
            LOT_0003,
            "83b295380d11ac5d744f5362fc67c74e0a853bbb374f80e7d391adec5111cccc",
        ),
        (
            LOT_0004,
            "6673e53cc7c80ecd8344d273c3f691a24d7916f4d61860ceb034da56db00ac4b",
        ),
        (
            LOT_0005,
            "d118b2624f6e4dcb3374df82a435fa67f81b1795e9a9101d27209df2e8e83e87",
        ),
        (
            LOT_0006,
            "aee6d801accfcfb0b6b8c187092211e2eb7d3826523a0c1446a3d872b4d20a23",
        ),
        (
            LOT_0007,
            "ff08613047600b0d10e0c2e46613c7950e1c85e8af35b6c36c20837d0ab67b48",
        ),
    ] {
        let empreinte: String = Sha256::digest(lot.as_bytes())
            .iter()
            .map(|o| format!("{o:02x}"))
            .collect();
        assert_eq!(
            empreinte, attendue,
            "créer un nouveau lot au lieu de modifier un lot commité"
        );
    }
}

/// FACTURE §7 : un acompte annulé par un avoir n'est plus déduit du solde (en base) ; le solde
/// porte alors sur la totalité du devis.
#[test]
fn f07_solde_apres_un_acompte_annule_par_avoir_en_base() {
    let mut base = base(&sas());
    let jour = date(2026, 12, 8);
    let regles = base.regles().unwrap();
    let devis = devis_accepte(&mut base, jour);
    let acompte = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(dec!(30)),
        &[],
        &regles,
        jour,
        30,
    )
    .unwrap();
    let (acompte_id, n) = emettre(&mut base, acompte);
    n.unwrap();
    let (_, n) = emettre_avoir(&mut base, acompte_id, jour);
    assert_eq!(n.unwrap(), "A2026-000001");
    let liees = base.factures_liees(devis.id).unwrap();
    assert_eq!(liees[0].total_ht(), Decimal::ZERO);
    let solde = facturer_solde(&devis, &liees, &regles, jour, 30).unwrap();
    let (solde_id, n) = emettre(&mut base, solde);
    assert_eq!(n.unwrap(), "F2026-000002");
    let fige = base.document_fige(solde_id).unwrap();
    assert_eq!(fige.totaux.total_ht, dec!(1500.00));
}

/// DEVIS §9 : un avenant est émis dans la série D (numéro suivant) ; le devis accepté d'origine
/// reste identique (numéro, statut, document figé).
#[test]
fn d09_avenant_emis_dans_la_serie_d_sans_modifier_le_devis_d_origine() {
    let mut base = base(&sas());
    let jour = date(2026, 12, 8);
    let devis = devis_accepte(&mut base, jour);
    let avant = base.document_fige(devis.id).unwrap();
    let statut_avant = base.document(devis.id).unwrap().statut;
    let reference = devis.reference(avant.totaux.total_ttc).unwrap();
    let mut avenant = devis.avenant(reference, jour).unwrap();
    avenant.date_validite = Some(date(2027, 1, 31));
    avenant
        .lignes
        .push(ligne(dec!(200), dec!(20), Nature::Service));
    let (avenant_id, n) = emettre(&mut base, avenant);
    assert_eq!(n.unwrap(), "D2026-000002");
    let emis = base.document(avenant_id).unwrap();
    assert_eq!(emis.type_document, TypeDocument::Devis);
    assert_eq!(emis.avenant_de.as_ref().unwrap().numero, "D2026-000001");
    let apres = base.document_fige(devis.id).unwrap();
    assert_eq!(
        serde_json::to_string(&avant).unwrap(),
        serde_json::to_string(&apres).unwrap()
    );
    let origine = base.document(devis.id).unwrap();
    assert_eq!(origine.numero.as_deref(), Some("D2026-000001"));
    assert_eq!(origine.statut, statut_avant);
    assert_eq!(origine.lignes.len(), 2);
}

/// FACTURE §10, §11 : l'export ne supprime rien (ni en base, ni dans le dossier), et se relance
/// le même jour sur le même dossier avec le même contenu.
#[test]
fn f11_export_relance_le_meme_jour_ne_supprime_rien() {
    let (chemin, base, ids) = base_fichier();
    let parent = temporaire("d");
    let jour = date(2026, 12, 8);
    let premier = base.exporter(&parent, jour).unwrap();
    let etranger = premier.dossier.join("pieces").join("note-utilisateur.txt");
    std::fs::write(&etranger, b"a conserver").unwrap();
    let lire = |dossier: &std::path::Path| {
        let mut noms: Vec<_> = std::fs::read_dir(dossier.join("pieces"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        noms.sort();
        (noms, std::fs::read(dossier.join("journal.json")).unwrap())
    };
    let (noms_avant, journal_avant) = lire(&premier.dossier);
    let second = base.exporter(&parent, jour).unwrap();
    assert_eq!(second.dossier, premier.dossier);
    assert_eq!(second.documents, premier.documents);
    let (noms_apres, journal_apres) = lire(&second.dossier);
    assert_eq!(noms_avant, noms_apres);
    assert_eq!(journal_avant, journal_apres);
    assert_eq!(std::fs::read(&etranger).unwrap(), b"a conserver");
    for id in ids {
        assert!(base.document(id).unwrap().numero.is_some());
    }
    assert_eq!(base.verifier_journal().unwrap(), 3);
    std::fs::remove_dir_all(parent).ok();
    std::fs::remove_file(chemin).ok();
}
