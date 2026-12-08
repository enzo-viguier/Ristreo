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

#[test]
fn chaque_theme_du_domaine_a_son_fichier() {
    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("modeles");
    for (nom, _) in THEMES {
        let texte = std::fs::read_to_string(dossier.join(format!("{nom}.typ"))).unwrap();
        // Style seulement : la mise en page et le bloc légal viennent de commun.typ.
        assert!(texte.contains("#import \"commun.typ\": rendu"), "{nom}");
        assert!(
            !texte.contains("mentions"),
            "{nom} : le thème ne touche pas aux mentions"
        );
    }
}

#[test]
fn facturx_xml_joint_avec_chaque_theme() {
    let document = donnees::facture_sas_b2b();
    for (nom, _) in THEMES {
        let mut entreprise = donnees::sas();
        entreprise.theme.nom = (*nom).into();
        let fige = donnees::figer(&entreprise, &document, "F2026-000001").unwrap();
        let xml = ristreo_documents::generer_cii(&fige).unwrap();
        let pdf = ristreo_documents::generer_facturx(&fige, None).unwrap();
        assert_eq!(ristreo_documents::extraire_xml(&pdf).unwrap(), xml, "{nom}");
    }
}

#[test]
fn theme_inconnu_rendu_en_sobre() {
    let mut entreprise = donnees::sas();
    entreprise.theme.nom = "disparu".into();
    let fige = donnees::figer(&entreprise, &donnees::facture_sas_b2b(), "F2026-000001").unwrap();
    assert!(ristreo_documents::rendre_pdf(&fige, None, None).is_ok());
}

#[test]
fn dev9_options_rendues_dans_chaque_theme() {
    let mut devis = donnees::devis_sas_b2b();
    let mut option = devis.lignes[0].clone();
    option.designation = "Extension de garantie optionnelle".into();
    option.optionnelle = true;
    devis.lignes.push(option);
    for (nom, _) in THEMES {
        let mut entreprise = donnees::sas();
        entreprise.theme.nom = (*nom).into();
        let fige = donnees::figer(&entreprise, &devis, "D2026-000101").unwrap();
        let texte = texte_pdf(&ristreo_documents::rendre_pdf(&fige, None, None).unwrap());
        // Certains thèmes impriment les étiquettes en capitales.
        assert!(
            texte
                .to_lowercase()
                .contains(&compact(fige.libelle_options.as_deref().unwrap()).to_lowercase()),
            "{nom}"
        );
        assert!(
            texte.contains(&compact("Extension de garantie optionnelle")),
            "{nom}"
        );
        let options = fige.totaux_options.as_ref().unwrap();
        assert!(
            texte.contains(&compact(&ristreo_domaine::format::euros(options.total_ttc))),
            "{nom}"
        );
        for m in &fige.mentions {
            assert!(texte.contains(&compact(&m.texte)), "{nom} : {}", m.id);
        }
    }
}

/// DEVIS : décompte détaillé avec l'unité ; masquer sa colonne la reporte près de la quantité.
#[test]
fn devis_unite_imprimee_meme_colonne_masquee() {
    let devis = donnees::devis_sas_b2b();
    let mut entreprise = donnees::sas();
    entreprise.theme = reglages_extremes("sobre");
    let fige = donnees::figer(&entreprise, &devis, "D2026-000101").unwrap();
    let texte = texte_pdf(&ristreo_documents::rendre_pdf(&fige, None, None).unwrap());
    for l in devis.lignes.iter().filter(|l| !l.unite.is_empty()) {
        assert!(texte.contains(&compact(&l.unite)), "{}", l.unite);
    }
}
