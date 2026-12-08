//! Fichier clients : « Compléter la fiche existante » (import CSV, J4).
#![allow(clippy::unwrap_used)]

mod commun;

use commun::*;
use ristreo_domaine::*;

fn adr(usage: UsageAdresse, ligne: &str) -> AdresseClient {
    AdresseClient {
        usage,
        adresse: adresse(ligne, "34000", "Montpellier", "FR"),
    }
}

#[test]
fn client_completer_ajoute_les_adresses_d_un_usage_absent_sans_remplacer() {
    let mut c = Client {
        adresses: vec![adr(UsageAdresse::Facturation, "1 rue A")],
        ..pro_fr()
    };
    let autre = Client {
        adresses: vec![
            adr(UsageAdresse::Facturation, "2 rue B"),
            adr(UsageAdresse::Livraison, "3 rue C"),
            adr(UsageAdresse::Execution, "4 rue D"),
        ],
        ..pro_fr()
    };
    c.completer(&autre);
    assert_eq!(c.adresses.len(), 3);
    // L'adresse de facturation saisie n'est pas remplacée.
    assert_eq!(
        c.adresse(UsageAdresse::Facturation).unwrap().ligne,
        "1 rue A"
    );
    assert_eq!(c.adresse(UsageAdresse::Livraison).unwrap().ligne, "3 rue C");
    assert_eq!(c.adresse(UsageAdresse::Execution).unwrap().ligne, "4 rue D");
    // Idempotent.
    c.completer(&autre);
    assert_eq!(c.adresses.len(), 3);
}

#[test]
fn client_completer_sans_adresse_prend_celles_de_l_autre() {
    let mut c = Client {
        adresses: Vec::new(),
        ..pro_fr()
    };
    c.completer(&pro_fr());
    assert_eq!(c.adresses.len(), 1);
    // Une valeur déjà saisie (même une adresse électronique) n'est jamais remplacée.
    let mut c = Client {
        adresse_electronique: Some("a".into()),
        ..pro_fr()
    };
    c.completer(&Client {
        adresse_electronique: Some("b".into()),
        ..pro_fr()
    });
    assert_eq!(c.adresse_electronique.as_deref(), Some("a"));
}
