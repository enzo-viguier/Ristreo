//! J7 : migration 13 (lot 0013-reception), date d'obligation de réception (FACTURE §0, [V]).
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::LOT_0013;
use ristreo_stockage::Base;
use sha2::{Digest, Sha256};

const CLE: &str = "date.reception_electronique";

fn date_reception(base: &Base) -> chrono::NaiveDate {
    base.regles()
        .unwrap()
        .date(CLE, date(2026, 12, 12))
        .unwrap()
}

#[test]
fn base_neuve_porte_la_date_de_reception_du_lot_0013() {
    let base = Base::en_memoire().unwrap();
    assert_eq!(date_reception(&base), date(2026, 9, 1));
}

/// Une base à la version 12 (sans la règle) reçoit la règle, une seule fois, sous la source du lot.
#[test]
fn migration_0013_ajoute_la_date_de_reception_a_une_base_v12() {
    let chemin = temporaire("sqlite3");
    drop(Base::ouvrir(&chemin).unwrap());
    {
        let conn = rusqlite::Connection::open(&chemin).unwrap();
        // Le déclencheur d'ajout seul est levé le temps de reconstituer l'état v12.
        conn.execute("DROP TRIGGER regle_suppr", []).unwrap();
        conn.execute("DELETE FROM regle WHERE lot = '0013-reception'", [])
            .unwrap();
        conn.pragma_update(None, "user_version", 12).unwrap();
    }
    let base = Base::ouvrir_avec_copie(&chemin, |v| {
        let mut p = chemin.clone();
        p.set_extension(format!("avant-v{v}"));
        p
    })
    .unwrap();
    assert_eq!(date_reception(&base), date(2026, 9, 1));
    drop(base);
    let conn = rusqlite::Connection::open(&chemin).unwrap();
    let (n, lot, valeur): (i64, String, String) = conn
        .query_row(
            "SELECT COUNT(*), MIN(lot), MIN(valeur) FROM regle WHERE cle = ?1",
            [CLE],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        (n, lot.as_str(), valeur.as_str()),
        (1, "0013-reception", "2026-09-01")
    );
    // Réouverture : idempotent, pas de doublon.
    drop(Base::ouvrir(&chemin).unwrap());
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM regle WHERE cle = ?1", [CLE], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(n, 1);
    std::fs::remove_file(&chemin).ok();
    std::fs::remove_file(chemin.with_extension("avant-v12")).ok();
}

/// Le lot 0013 ne change jamais une fois commité (un nouveau lot s'ajoute par une migration).
#[test]
fn lot_0013_jamais_modifie() {
    let h: String = Sha256::digest(LOT_0013.as_bytes())
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect();
    assert_eq!(
        h,
        "973d7c3ba1b86b4152085c021eb0385a383a1395cd61e18db3e32246413b3159"
    );
}
