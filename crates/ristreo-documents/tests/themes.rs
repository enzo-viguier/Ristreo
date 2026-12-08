//! Thèmes de document (ADR 0003) : aucun thème ni réglage ne masque une mention obligatoire.
#![allow(clippy::unwrap_used)]

#[path = "../examples/commun/donnees.rs"]
mod donnees;

use ristreo_domaine::{Colonnes, Police, PositionLogo, ReglagesTheme, THEMES};

/// Texte du PDF, sans espaces ni retours (les mentions longues sont coupées en lignes).
fn texte_pdf(pdf: &[u8]) -> String {
    let doc = lopdf::Document::load_mem(pdf).unwrap();
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    doc.extract_text(&pages)
        .unwrap()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

fn compact(texte: &str) -> String {
    texte.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Réglages les plus « réducteurs » : colonnes masquables masquées, polices et logo changés.
fn reglages_extremes(nom: &str) -> ReglagesTheme {
    ReglagesTheme {
        nom: nom.into(),
        couleur: Some("#123456".into()),
        police_titres: Some(Police::DmSans),
        police_texte: Some(Police::Fraunces),
        position_logo: PositionLogo::Droite,
        colonnes: Colonnes {
            unite: false,
            description: false,
            numero_ligne: true,
        },
    }
}

#[test]
fn f_mentions_aucun_theme_ne_masque_une_mention() {
    let demos = donnees::demos().unwrap();
    for (nom_theme, _) in THEMES {
        for reglages in [
            ReglagesTheme {
                nom: (*nom_theme).into(),
                ..ReglagesTheme::default()
            },
            reglages_extremes(nom_theme),
        ] {
            for (nom, entreprise, document, numero) in &demos {
                let mut entreprise = entreprise.clone();
                entreprise.theme = reglages.clone();
                let fige = donnees::figer(&entreprise, document, numero).unwrap();
                let pdf = ristreo_documents::rendre_pdf(&fige, None, None).unwrap();
                let texte = texte_pdf(&pdf);
                assert!(!fige.mentions.is_empty(), "{nom}");
                for m in &fige.mentions {
                    assert!(
                        texte.contains(&compact(&m.texte)),
                        "thème {nom_theme}, {nom} : mention {} absente",
                        m.id
                    );
                }
                assert!(texte.contains(&compact(&ristreo_domaine::format::euros(
                    fige.totaux.total_ttc
                ))));
            }
        }
    }
}
