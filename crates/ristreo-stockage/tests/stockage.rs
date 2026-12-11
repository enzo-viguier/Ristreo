//! Stockage : migrations, dépôts, numérotation, immuabilité, journal (FACTURE §7, §8, §10, §18).
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::{Arc, Barrier};

use chrono::NaiveDate;
use ristreo_domaine::*;
use ristreo_stockage::{Base, EMPREINTE_LOT_INITIAL, Emission, Error, FiltreDocuments, Production};
use rust_decimal_macros::dec;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const H: &str = "2026-12-08T10:00:00+01:00";

fn date(a: i32, m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, j).unwrap()
}

fn fichier_temporaire() -> PathBuf {
    std::env::temp_dir().join(format!("ristreo-test-{}.sqlite3", Uuid::now_v7()))
}

fn entreprise() -> Entreprise {
    Entreprise {
        denomination: "Brûlerie des Remparts".into(),
        forme: FormeJuridique::Sas,
        adresse_siege: Adresse {
            ligne: "12 rue du Torréfacteur".into(),
            code_postal: "34000".into(),
            ville: "Montpellier".into(),
            pays: "FR".into(),
        },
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
            adresse: Adresse {
                ligne: "3 place de la Comédie".into(),
                code_postal: "34000".into(),
                ville: "Montpellier".into(),
                pays: "FR".into(),
            },
        }],
        ..Client::default()
    }
}

fn brouillon(base: &mut Base, type_document: TypeDocument, emission: NaiveDate) -> Document {
    let mut doc = Document::nouveau(type_document, emission, 30);
    doc.client = Some(client());
    doc.date_validite = Some(date(2027, 1, 31));
    doc.lignes = vec![Ligne {
        designation: "Formation barista".into(),
        quantite: dec!(1.5),
        unite: "heure".into(),
        code_unite: "HUR".into(),
        prix_unitaire_ht: dec!(85.125),
        taux_tva: Some(dec!(20)),
        remise_pct: Some(dec!(5)),
        categorie_travaux: Some(CategorieTravaux::MainOeuvre),
        ..Ligne::default()
    }];
    base.enregistrer_brouillon(doc, H).unwrap()
}

fn production_factice(e: Emission<'_>) -> Result<Production, String> {
    Ok(Production {
        fige: format!("{{\"numero\":\"{}\"}}", e.numero),
        pdf: format!("%PDF factice {}", e.numero).into_bytes(),
        xml: None,
        depot_pa: false,
    })
}

/// Production réelle côté domaine : contrôles bloquants puis figement.
fn production_domaine(e: Emission<'_>) -> Result<Production, String> {
    let anomalies = controler(e.entreprise, e.document, e.regles);
    if !anomalies.is_empty() {
        return Err(anomalies
            .into_iter()
            .map(|a| a.message)
            .collect::<Vec<_>>()
            .join(" "));
    }
    let fige = preparer(e.entreprise, e.document, e.regles, Some(e.numero.into()))
        .map_err(|e| e.to_string())?;
    Ok(Production {
        fige: serde_json::to_string(&fige).map_err(|e| e.to_string())?,
        pdf: b"%PDF".to_vec(),
        xml: None,
        depot_pa: false,
    })
}

fn base() -> Base {
    let base = Base::en_memoire().unwrap();
    base.enregistrer_entreprise(&entreprise()).unwrap();
    base
}

#[test]
fn lot_de_regles_initial_jamais_modifie() {
    let empreinte: String = Sha256::digest(LOT_INITIAL.as_bytes())
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect();
    assert_eq!(
        empreinte, EMPREINTE_LOT_INITIAL,
        "créer un nouveau lot au lieu de modifier 0002"
    );
}

#[test]
fn migrations_idempotentes_et_regles_en_base() {
    let chemin = fichier_temporaire();
    {
        let base = Base::ouvrir(&chemin).unwrap();
        assert_eq!(base.regles().unwrap(), Regles::initiales().unwrap());
        assert_eq!(base.unites().unwrap().len(), 8);
    }
    let base = Base::ouvrir(&chemin).unwrap();
    assert_eq!(
        base.regles().unwrap().lignes().len(),
        Regles::initiales().unwrap().lignes().len()
    );
    std::fs::remove_file(&chemin).ok();
}

#[test]
fn profil_logo_clients_carte_melanges() {
    let base = base();
    assert_eq!(base.entreprise().unwrap(), Some(entreprise()));
    base.enregistrer_logo(Some(b"png")).unwrap();
    assert_eq!(base.logo().unwrap().as_deref(), Some(&b"png"[..]));

    let c = base.enregistrer_client(client()).unwrap();
    assert!(!c.id.is_nil());
    assert_eq!(base.chercher_clients("lumi").unwrap().len(), 1);
    assert_eq!(base.chercher_clients("900000002").unwrap().len(), 1);
    assert_eq!(base.chercher_clients("Montpellier").unwrap().len(), 1);
    assert!(base.chercher_clients("Nîmes").unwrap().is_empty());
    assert_eq!(base.client(c.id).unwrap(), c);

    let a = base
        .enregistrer_article(Article {
            designation: "Café en grains 1 kg".into(),
            unite: "kg".into(),
            code_unite: "KGM".into(),
            prix_unitaire_ht: dec!(18.50),
            taux_tva: Some(dec!(5.5)),
            nature: Nature::Bien,
            ..Article::default()
        })
        .unwrap();
    assert_eq!(base.chercher_articles("ca").unwrap(), vec![a.clone()]);
    base.supprimer_article(a.id).unwrap();
    assert!(base.chercher_articles("").unwrap().is_empty());

    base.ajouter_unite(&Unite {
        libelle: "pièce".into(),
        code_un: "H87".into(),
    })
    .unwrap();
    assert_eq!(base.unites().unwrap().len(), 9);

    let m = base
        .enregistrer_melange(Melange {
            nom: "Entretien".into(),
            ..Melange::default()
        })
        .unwrap();
    assert_eq!(base.melange(m.id).unwrap().nom, "Entretien");
    base.supprimer_melange(m.id).unwrap();
    assert!(base.melanges().unwrap().is_empty());
}

#[test]
fn brouillon_relu_a_l_identique() {
    let mut base = base();
    let doc = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    assert_eq!(base.document(doc.id).unwrap(), doc);
    let liste = base.documents(&FiltreDocuments::default()).unwrap();
    assert_eq!(liste.len(), 1);
    // 1,5 × 85,125 = 127,6875 − 5 % = 121,303125 → 121,30 HT ; TVA 24,26.
    assert_eq!(liste[0].total_ttc, dec!(145.56));
    assert_eq!(
        base.documents(&FiltreDocuments {
            recherche: Some("lumière".into()),
            ..Default::default()
        })
        .unwrap()
        .len(),
        1
    );
    base.supprimer_brouillon(doc.id).unwrap();
    assert!(
        base.documents(&FiltreDocuments::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn f02_numerotation_continue_et_series_distinctes() {
    let mut base = base();
    let mut numeros = Vec::new();
    for t in [
        TypeDocument::Facture,
        TypeDocument::Devis,
        TypeDocument::Facture,
    ] {
        let doc = brouillon(&mut base, t, date(2026, 12, 8));
        numeros.push(base.emettre(doc.id, H, production_factice).unwrap());
    }
    assert_eq!(numeros, ["F2026-000001", "D2026-000001", "F2026-000002"]);
    assert_eq!(base.verifier_journal().unwrap(), 3);
}

#[test]
fn f02_emission_avec_controles_et_figement_du_domaine() {
    let mut base = base();
    let doc = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    let numero = base.emettre(doc.id, H, production_domaine).unwrap();
    let fige: DocumentFige = serde_json::from_str(&base.fige(doc.id).unwrap().unwrap()).unwrap();
    assert_eq!(fige.numero(), Some(numero.as_str()));
    assert!(fige.mentions.iter().any(|m| m.id == "F-53"));
    assert_eq!(base.document(doc.id).unwrap().statut, Statut::Validee);
    assert_eq!(base.pdf(doc.id).unwrap().as_deref(), Some(&b"%PDF"[..]));
}

#[test]
fn f08_echec_de_production_ne_consomme_aucun_numero() {
    let mut base = base();
    let doc = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    let erreur = base.emettre(doc.id, H, |_| {
        Err("Ligne 1 : saisissez la désignation.".into())
    });
    assert!(matches!(erreur, Err(Error::Production(_))));
    assert_eq!(base.document(doc.id).unwrap().statut, Statut::Brouillon);
    assert_eq!(
        base.emettre(doc.id, H, production_factice).unwrap(),
        "F2026-000001"
    );
}

#[test]
fn f08_date_d_emission_jamais_anterieure_a_la_derniere_de_la_serie() {
    let mut base = base();
    let premiere = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    base.emettre(premiere.id, H, production_factice).unwrap();
    let anterieure = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 7));
    assert!(matches!(
        base.emettre(anterieure.id, H, production_factice),
        Err(Error::DateAnterieure { .. })
    ));
    // Le devis a sa propre série : la date n'y est pas contrainte par les factures.
    let devis = brouillon(&mut base, TypeDocument::Devis, date(2026, 12, 7));
    assert_eq!(
        base.emettre(devis.id, H, production_factice).unwrap(),
        "D2026-000001"
    );
    let meme_jour = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    assert_eq!(
        base.emettre(meme_jour.id, H, production_factice).unwrap(),
        "F2026-000002"
    );
}

#[test]
fn modification_d_une_facture_validee_refusee() {
    // FACTURE §18 : « Modification d'une facture validée → refusée ».
    let mut base = base();
    let doc = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    base.emettre(doc.id, H, production_factice).unwrap();
    let validee = base.document(doc.id).unwrap();

    // Par l'API.
    let mut modifiee = validee.clone();
    modifiee.lignes[0].prix_unitaire_ht = dec!(1);
    assert!(matches!(
        base.enregistrer_brouillon(modifiee, H),
        Err(Error::DocumentVerrouille)
    ));
    let mut repassee = validee.clone();
    repassee.statut = Statut::Brouillon;
    repassee.numero = None;
    assert!(matches!(
        base.enregistrer_brouillon(repassee, H),
        Err(Error::DocumentVerrouille)
    ));
    assert!(matches!(
        base.supprimer_brouillon(doc.id),
        Err(Error::DocumentVerrouille)
    ));
    assert!(matches!(
        base.changer_statut(doc.id, Statut::Brouillon, H),
        Err(Error::Transition { .. })
    ));
    assert!(matches!(
        base.emettre(doc.id, H, production_factice),
        Err(Error::DocumentVerrouille)
    ));
    assert_eq!(base.document(doc.id).unwrap(), validee);

    // Payée : seule transition permise.
    base.changer_statut(doc.id, Statut::Payee, H).unwrap();
    assert_eq!(base.document(doc.id).unwrap().statut, Statut::Payee);
    assert_eq!(base.verifier_journal().unwrap(), 2);
}

#[test]
fn modification_d_une_facture_validee_refusee_par_la_base_elle_meme() {
    let chemin = fichier_temporaire();
    let mut base = Base::ouvrir(&chemin).unwrap();
    base.enregistrer_entreprise(&entreprise()).unwrap();
    let doc = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    base.emettre(doc.id, H, production_factice).unwrap();
    let id = doc.id.to_string();
    let brut = rusqlite_connexion(&chemin);
    for sql in [
        "UPDATE document SET total_ttc = '1' WHERE id = ?1",
        "UPDATE document SET statut = 'brouillon' WHERE id = ?1",
        "UPDATE document SET numero = 'F2026-000099' WHERE id = ?1",
        "DELETE FROM document WHERE id = ?1",
        "UPDATE ligne SET prix_unitaire_ht = '1' WHERE document_id = ?1",
        "DELETE FROM ligne WHERE document_id = ?1",
    ] {
        assert!(brut.execute(sql, [&id]).is_err(), "accepté à tort : {sql}");
    }
    assert!(brut.execute("DELETE FROM journal", []).is_err());
    assert!(brut.execute("UPDATE regle SET valeur = 'x'", []).is_err());
    assert!(brut.execute("DELETE FROM regle", []).is_err());
    std::fs::remove_file(&chemin).ok();
}

fn rusqlite_connexion(chemin: &std::path::Path) -> rusqlite::Connection {
    rusqlite::Connection::open(chemin).unwrap()
}

#[test]
fn deux_validations_simultanees_numeros_consecutifs_distincts() {
    // FACTURE §18 : deux connexions sur le même fichier, validations lancées ensemble.
    let chemin = fichier_temporaire();
    let ids: Vec<Uuid> = {
        let mut base = Base::ouvrir(&chemin).unwrap();
        base.enregistrer_entreprise(&entreprise()).unwrap();
        (0..2)
            .map(|_| brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8)).id)
            .collect()
    };
    let depart = Arc::new(Barrier::new(2));
    let fils: Vec<_> = ids
        .into_iter()
        .map(|id| {
            let chemin = chemin.clone();
            let depart = depart.clone();
            std::thread::spawn(move || {
                let mut base = Base::ouvrir(&chemin).unwrap();
                depart.wait();
                base.emettre(id, H, production_domaine).unwrap()
            })
        })
        .collect();
    let mut numeros: Vec<String> = fils.into_iter().map(|f| f.join().unwrap()).collect();
    numeros.sort();
    assert_eq!(numeros, ["F2026-000001", "F2026-000002"]);
    assert_eq!(
        Base::ouvrir(&chemin).unwrap().verifier_journal().unwrap(),
        2
    );
    std::fs::remove_file(&chemin).ok();
}

#[test]
fn f08_premier_numero_reglable_une_seule_fois() {
    let mut base = base();
    base.definir_premier_numero("F", 123, H).unwrap();
    assert!(matches!(
        base.definir_premier_numero("F", 200, H),
        Err(Error::PremierNumeroFige(_))
    ));
    let doc = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    assert_eq!(
        base.emettre(doc.id, H, production_factice).unwrap(),
        "F2026-000123"
    );
    // Série devis : un numéro déjà attribué interdit de fixer le premier.
    let devis = brouillon(&mut base, TypeDocument::Devis, date(2026, 12, 8));
    base.emettre(devis.id, H, production_factice).unwrap();
    assert!(matches!(
        base.definir_premier_numero("D", 50, H),
        Err(Error::PremierNumeroFige(_))
    ));
}

#[test]
fn f08_option_une_serie_par_annee() {
    let mut base = base();
    base.ajouter_regle(
        Regle {
            cle: "numerotation.serie_par_annee".into(),
            valide_du: date(2027, 1, 1),
            valide_au: None,
            valeur: "oui".into(),
            source: Source::Utilisateur,
        },
        H,
    )
    .unwrap();
    let d2026 = brouillon(&mut base, TypeDocument::Devis, date(2026, 12, 31));
    let d2027 = brouillon(&mut base, TypeDocument::Devis, date(2027, 1, 1));
    assert_eq!(
        base.emettre(d2026.id, H, production_factice).unwrap(),
        "D2026-000001"
    );
    assert_eq!(
        base.emettre(d2027.id, H, production_factice).unwrap(),
        "D2027-000001"
    );
    let codes: Vec<_> = base.series().unwrap().into_iter().map(|s| s.code).collect();
    assert_eq!(codes, ["D", "D2027"]);
}

#[test]
fn f08_changement_de_serie_refuse_en_cours_d_annee_ou_apres_emission() {
    let mut base = base();
    let regle = |du| Regle {
        cle: "numerotation.serie_par_annee".into(),
        valide_du: du,
        valide_au: None,
        valeur: "oui".into(),
        source: Source::Utilisateur,
    };
    assert!(matches!(
        base.ajouter_regle(regle(date(2026, 7, 1)), H),
        Err(Error::ChangementSerie)
    ));
    let d = brouillon(&mut base, TypeDocument::Devis, date(2027, 1, 5));
    base.emettre(d.id, H, production_factice).unwrap();
    // Un devis est déjà numéroté en 2027 : passer en séries annuelles au 01/01/2027 réutiliserait D2027-000001.
    assert!(matches!(
        base.ajouter_regle(regle(date(2027, 1, 1)), H),
        Err(Error::ChangementSerie)
    ));
    assert!(base.ajouter_regle(regle(date(2028, 1, 1)), H).is_ok());
}

#[test]
fn regle_utilisateur_ajoutee_jamais_modifiee_et_verifiee() {
    let mut base = base();
    let avant = base.regles().unwrap().lignes().len();
    let invalide = Regle {
        cle: "mention.F-53".into(),
        valide_du: date(2027, 1, 1),
        valide_au: None,
        valeur: "{inconnue}".into(),
        source: Source::Utilisateur,
    };
    assert!(base.ajouter_regle(invalide, H).is_err());
    base.ajouter_regle(
        Regle {
            cle: "taux.penalites_bce_plus_10".into(),
            valide_du: date(2027, 1, 1),
            valide_au: Some(date(2027, 6, 30)),
            valeur: "12.15".into(),
            source: Source::C,
        },
        H,
    )
    .unwrap();
    let regles = base.regles().unwrap();
    assert_eq!(regles.lignes().len(), avant + 1);
    let ajoutee = regles
        .regle("taux.penalites_bce_plus_10", date(2027, 1, 1))
        .unwrap();
    assert_eq!(
        ajoutee.source,
        Source::Utilisateur,
        "la source est forcée à « utilisateur »"
    );
    assert_eq!(base.verifier_journal().unwrap(), 1);
}

#[test]
fn f10_journal_altere_detecte() {
    let chemin = fichier_temporaire();
    let mut base = Base::ouvrir(&chemin).unwrap();
    base.enregistrer_entreprise(&entreprise()).unwrap();
    for _ in 0..3 {
        let doc = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
        base.emettre(doc.id, H, production_factice).unwrap();
    }
    assert_eq!(base.verifier_journal().unwrap(), 3);
    // Contournement délibéré des garde-fous : la vérification doit le voir.
    let brut = rusqlite_connexion(&chemin);
    brut.execute_batch(
        "DROP TRIGGER journal_maj; UPDATE journal SET horodatage = '2020-01-01' WHERE id = 2;",
    )
    .unwrap();
    assert!(matches!(
        base.verifier_journal(),
        Err(Error::JournalAltere(2))
    ));
    std::fs::remove_file(&chemin).ok();
}

#[test]
fn f10_pdf_altere_detecte() {
    let chemin = fichier_temporaire();
    let mut base = Base::ouvrir(&chemin).unwrap();
    base.enregistrer_entreprise(&entreprise()).unwrap();
    let doc = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    base.emettre(doc.id, H, production_factice).unwrap();
    let brut = rusqlite_connexion(&chemin);
    brut.execute_batch("DROP TRIGGER document_immuable; UPDATE document SET pdf = x'00';")
        .unwrap();
    assert!(matches!(
        base.verifier_journal(),
        Err(Error::JournalAltere(1))
    ));
    std::fs::remove_file(&chemin).ok();
}

#[test]
fn f02_f08_erreur_ou_date_anterieure_ne_laisse_aucune_trace_dans_le_journal() {
    let mut base = base();
    let premiere = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 8));
    base.emettre(premiere.id, H, production_factice).unwrap();
    let avant = base.verifier_journal().unwrap();
    let anterieure = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 7));
    assert!(base.emettre(anterieure.id, H, production_factice).is_err());
    assert!(
        base.emettre(anterieure.id, H, |_| Err("refus".into()))
            .is_err()
    );
    assert_eq!(base.verifier_journal().unwrap(), avant);
    assert_eq!(
        base.document(anterieure.id).unwrap().statut,
        Statut::Brouillon
    );
    assert!(base.fige(anterieure.id).unwrap().is_none());
    // Aucun numéro consommé : la facture suivante reçoit le numéro 2.
    let suivante = brouillon(&mut base, TypeDocument::Facture, date(2026, 12, 9));
    assert_eq!(
        base.emettre(suivante.id, H, production_factice).unwrap(),
        "F2026-000002"
    );
}

/// ADR 0007 §3 : une base d'une version antérieure est copiée avant sa migration.
#[test]
fn base_anterieure_copiee_avant_migration() {
    let chemin = fichier_temporaire();
    let copie = fichier_temporaire();
    let actuelle: i64 = {
        let base = Base::ouvrir(&chemin).unwrap();
        drop(base);
        let conn = rusqlite::Connection::open(&chemin).unwrap();
        let v = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        conn.pragma_update(None, "user_version", v - 1).unwrap();
        v
    };
    let mut vue = None;
    Base::ouvrir_avec_copie(&chemin, |v| {
        vue = Some(v);
        copie.clone()
    })
    .unwrap();
    assert_eq!(vue, Some(actuelle - 1));
    let version = |p: &PathBuf| -> i64 {
        rusqlite::Connection::open(p)
            .unwrap()
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    };
    assert_eq!(
        version(&copie),
        actuelle - 1,
        "copie faite avant la migration"
    );
    assert_eq!(version(&chemin), actuelle, "base migrée ensuite");
    // À jour ou neuve : aucune copie.
    let neuve = fichier_temporaire();
    Base::ouvrir_avec_copie(&chemin, |_| panic!("base à jour")).unwrap();
    Base::ouvrir_avec_copie(&neuve, |_| panic!("base neuve")).unwrap();
}

/// ADR 0007 §3 : sans copie possible, la base n'est pas migrée.
#[test]
fn copie_impossible_aucune_migration() {
    let chemin = fichier_temporaire();
    let actuelle: i64 = {
        drop(Base::ouvrir(&chemin).unwrap());
        let conn = rusqlite::Connection::open(&chemin).unwrap();
        let v = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        conn.pragma_update(None, "user_version", v - 1).unwrap();
        v
    };
    let introuvable = std::env::temp_dir()
        .join(format!("ristreo-absent-{}", Uuid::now_v7()))
        .join("copie.sqlite3");
    assert!(Base::ouvrir_avec_copie(&chemin, |_| introuvable).is_err());
    let version: i64 = rusqlite::Connection::open(&chemin)
        .unwrap()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, actuelle - 1, "base laissée dans sa version");
}
