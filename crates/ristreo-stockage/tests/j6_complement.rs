//! Compléments J6 : isolation de `envoye_le` entre documents, factures, filtres avec l'alias SQL
//! `d`, persistance sur fichier, script des notes de version.
#![allow(clippy::unwrap_used)]
use commun::*;
use ristreo_domaine::*;
use ristreo_stockage::{Base, Envoi, GenreEnvoi};
use rust_decimal_macros::dec;

mod commun;

const H: &str = "2026-12-12T09:30:00+01:00";

fn devis(base: &mut Base, jour: chrono::NaiveDate) -> uuid::Uuid {
    let mut d = Document::nouveau(TypeDocument::Devis, jour, 30);
    d.client = Some(client());
    d.date_validite = Some(date(2027, 1, 31));
    d.lignes = vec![ligne(dec!(1000), dec!(20), Nature::Bien)];
    let (id, n) = emettre(base, d);
    n.unwrap();
    id
}

fn envoi(mode: &str, genre: GenreEnvoi) -> Envoi {
    Envoi {
        genre,
        mode: mode.into(),
        destinataires: vec![],
        objet: String::new(),
        sha256_pdf: None,
        penalites: None,
        horodatage: String::new(),
    }
}

fn envoye(base: &Base, id: uuid::Uuid) -> Option<chrono::NaiveDate> {
    base.documents(&FiltreDocuments::default())
        .unwrap()
        .into_iter()
        .find(|r| r.id == id)
        .unwrap()
        .envoye_le
}

#[test]
fn dev9_envoye_le_ne_se_melange_pas_entre_documents() {
    let mut base = base(&sas());
    let a = devis(&mut base, date(2026, 12, 1));
    let b = devis(&mut base, date(2026, 12, 2));
    let c = devis(&mut base, date(2026, 12, 3));
    base.journaliser_envoi(
        a,
        &envoi("smtp", GenreEnvoi::Document),
        "2026-12-05T10:00:00+01:00",
    )
    .unwrap();
    base.marquer_envoye(b, "2026-12-09T10:00:00+01:00").unwrap();
    assert_eq!(envoye(&base, a), Some(date(2026, 12, 5)));
    assert_eq!(envoye(&base, b), Some(date(2026, 12, 9)));
    assert_eq!(envoye(&base, c), None);
    assert_eq!(base.envoye_le(c).unwrap(), None);
    assert_eq!(base.envoye_le(uuid::Uuid::max()).unwrap(), None);
}

#[test]
fn dev9_facture_avec_envoi_reste_validee_et_porte_la_date() {
    let mut base = base(&sas());
    let f = facture(
        &mut base,
        date(2026, 12, 8),
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    base.journaliser_envoi(f, &envoi("smtp", GenreEnvoi::Document), H)
        .unwrap();
    // Le champ est rempli pour toute pièce envoyée ; le statut stocké ne bouge pas
    // (l'interface ne l'utilise que pour les devis, voir libelle_statut).
    assert_eq!(envoye(&base, f), Some(date(2026, 12, 12)));
    assert_eq!(base.document(f).unwrap().statut, Statut::Validee);
}

#[test]
fn dev9_filtres_de_liste_corrects_avec_l_alias_sql() {
    let mut base = base(&sas());
    let d = devis(&mut base, date(2026, 12, 1));
    let f = facture(
        &mut base,
        date(2026, 12, 2),
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    base.marquer_envoye(d, H).unwrap();
    // Devis d'un client enregistré (client_id renseigné).
    let enregistre = base.enregistrer_client(client()).unwrap();
    let mut pour_client = Document::nouveau(TypeDocument::Devis, date(2026, 12, 3), 30);
    pour_client.client = Some(enregistre.clone());
    pour_client.date_validite = Some(date(2027, 1, 31));
    pour_client.lignes = vec![ligne(dec!(10), dec!(20), Nature::Bien)];
    let (dc, n) = emettre(&mut base, pour_client);
    n.unwrap();
    base.marquer_envoye(dc, H).unwrap();
    let ids = |filtre: FiltreDocuments| -> Vec<uuid::Uuid> {
        let mut v: Vec<_> = base
            .documents(&filtre)
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        v.sort();
        v
    };
    let trie = |mut v: Vec<uuid::Uuid>| {
        v.sort();
        v
    };
    assert_eq!(
        ids(FiltreDocuments {
            type_document: Some(TypeDocument::Devis),
            ..Default::default()
        }),
        trie(vec![d, dc])
    );
    assert_eq!(
        ids(FiltreDocuments {
            type_document: Some(TypeDocument::Facture),
            ..Default::default()
        }),
        vec![f]
    );
    let numero = base.document(d).unwrap().numero.unwrap();
    assert_eq!(
        ids(FiltreDocuments {
            recherche: Some(numero),
            ..Default::default()
        }),
        vec![d]
    );
    assert_eq!(
        ids(FiltreDocuments {
            client_id: Some(enregistre.id),
            ..Default::default()
        }),
        vec![dc]
    );
    assert!(
        ids(FiltreDocuments {
            recherche: Some("introuvable-xyz".into()),
            ..Default::default()
        })
        .is_empty()
    );
    assert_eq!(base.envoye_le(dc).unwrap(), Some(date(2026, 12, 12)));
}

#[test]
fn dev9_envoi_ancien_lu_apres_reouverture_du_fichier() {
    // Entrées `envoi` de modes smtp/messagerie telles que les écrivait la 0.2 : relues
    // sans migration ni réécriture, la date vient du journal.
    let chemin = temporaire("sqlite");
    let (a, b);
    {
        let mut base = Base::ouvrir(&chemin).unwrap();
        base.enregistrer_entreprise(&sas()).unwrap();
        a = devis(&mut base, date(2026, 12, 1));
        b = devis(&mut base, date(2026, 12, 2));
        base.journaliser_envoi(
            a,
            &envoi("smtp", GenreEnvoi::Document),
            "2026-11-20T08:00:00+01:00",
        )
        .unwrap();
        base.journaliser_envoi(
            b,
            &envoi("messagerie", GenreEnvoi::Document),
            "2026-11-21T08:00:00+01:00",
        )
        .unwrap();
    }
    let base = Base::ouvrir(&chemin).unwrap();
    assert_eq!(base.envoye_le(a).unwrap(), Some(date(2026, 11, 20)));
    assert_eq!(base.envoye_le(b).unwrap(), Some(date(2026, 11, 21)));
    assert_eq!(
        base.verifier_journal().unwrap(),
        base.journal().unwrap().len()
    );
}

fn notes(args: &[&str]) -> std::process::Output {
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/notes-de-version.sh");
    std::process::Command::new("bash")
        .arg(script)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn notes_de_version_utilisent_nouveautes_md_et_exiger_echoue_sans_section() {
    // Sans tag : lit HEAD, ne crée rien. Skippé si git ou bash est absent.
    let Ok(sortie) = std::process::Command::new("git").arg("--version").output() else {
        return;
    };
    assert!(sortie.status.success());
    let ok = notes(&["--exiger", "v0.3.0"]);
    let texte = String::from_utf8_lossy(&ok.stdout);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(texte.contains("Marquer comme envoyé"), "{texte}");
    assert!(!texte.contains("feat("), "{texte}");
    let ko = notes(&["--exiger", "v99.0.0"]);
    assert!(!ko.status.success());
    assert!(String::from_utf8_lossy(&ko.stderr).contains("NOUVEAUTES.md"));
    // Sans --exiger, une version sans section retombe sur les commits (sortie non vide).
    assert!(notes(&["v99.0.0"]).status.success());
}
