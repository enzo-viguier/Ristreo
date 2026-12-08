//! Trois factures de démonstration du J0, aux données fictives (SIREN 90000000x).
//!
//! Les mentions et codes d'exonération sont ici des données d'essai : au J1 ils viennent
//! des règles datées (`regle(valide_du, valide_au, valeur)`).

use chrono::NaiveDate;
use ristreo_domaine::{Adresse, Exoneration, Facture, Ligne, Mention, Nature, Partie, Source};
use rust_decimal::Decimal;

fn d(texte: &str) -> Decimal {
    texte.parse().unwrap_or_default()
}

fn date(a: i32, m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, j).unwrap_or_default()
}

/// Partie française dont l'adresse électronique (annuaire) est le SIREN.
fn partie(
    nom: &str,
    siren: &str,
    num_tva: &str,
    ligne: &str,
    code_postal: &str,
    ville: &str,
) -> Partie {
    Partie {
        nom: nom.into(),
        siren: Some(siren.into()),
        num_tva: Some(num_tva.into()),
        adresse_electronique: Some(siren.into()),
        adresse: Adresse {
            ligne: ligne.into(),
            code_postal: code_postal.into(),
            ville: ville.into(),
            pays: "FR".into(),
        },
    }
}

fn brulerie() -> Partie {
    partie(
        "Brûlerie des Remparts SAS",
        "900000001",
        "FR68900000001",
        "12 rue du Torréfacteur",
        "34000",
        "Montpellier",
    )
}

fn cafe_lumiere() -> Partie {
    partie(
        "Café Lumière SARL",
        "900000002",
        "FR71900000002",
        "3 place de la Comédie",
        "34000",
        "Montpellier",
    )
}

fn ligne(
    designation: &str,
    quantite: &str,
    unite: &str,
    prix: &str,
    taux: Option<&str>,
    nature: Nature,
) -> Ligne {
    Ligne {
        designation: designation.into(),
        quantite: d(quantite),
        unite: unite.into(),
        prix_unitaire_ht: d(prix),
        taux_tva: taux.map(d),
        nature,
        ..Ligne::default()
    }
}

fn mention(code: Option<&str>, texte: &str) -> Mention {
    Mention {
        id: String::new(),
        code: code.map(Into::into),
        texte: texte.into(),
        source: Source::V,
    }
}

/// Mentions propres à la facture, suivies de F-51, F-52, F-53 (codes de note UNTDID 4451, BR-FR-05).
fn mentions(premieres: &[&str]) -> Vec<Mention> {
    let mut m: Vec<Mention> = premieres.iter().map(|t| mention(None, t)).collect();
    m.extend([
        mention(Some("AAB"), "Escompte pour paiement anticipé : néant"),
        mention(Some("PMD"), "Pénalités de retard : taux BCE + 10 points"),
        mention(
            Some("PMT"),
            "Indemnité forfaitaire pour frais de recouvrement en cas de retard de paiement : 40 €",
        ),
    ]);
    m
}

/// A. SAS redevable, client professionnel français, deux taux (20 % et 10 %).
pub fn facture_a() -> Facture {
    Facture {
        numero: "F-2026-0001".into(),
        date_emission: date(2026, 12, 8),
        date_echeance: date(2027, 1, 7),
        vendeur: brulerie(),
        client: cafe_lumiere(),
        lignes: vec![
            ligne(
                "Formation barista",
                "4",
                "h",
                "85",
                Some("20"),
                Nature::Service,
            ),
            ligne(
                "Café en grains Ristréo, sachet 1 kg",
                "12",
                "kg",
                "18.50",
                Some("10"),
                Nature::Bien,
            ),
            ligne(
                "Entretien du moulin",
                "1",
                "forfait",
                "120",
                Some("20"),
                Nature::Service,
            ),
        ],
        exoneration: None,
        mentions: mentions(&["SAS au capital de 10 000 € - RCS Montpellier 900 000 001"]),
    }
}

/// B. Micro-entreprise en franchise en base : aucune TVA.
pub fn facture_b() -> Facture {
    let motif = "TVA non applicable, art. 293 B du CGI";
    Facture {
        numero: "F-2026-0042".into(),
        date_emission: date(2026, 12, 8),
        date_echeance: date(2027, 1, 7),
        // BR-E-02 exige le n° de TVA (BT-31) ou un identifiant fiscal (BT-32). F-16 rend le n° de TVA
        // facultatif en franchise ; sans lui, la valeur de BT-32 reste à établir (ADR 0001).
        vendeur: partie(
            "Camille Roux EI",
            "900000003",
            "FR74900000003",
            "8 chemin des Oliviers",
            "30000",
            "Nîmes",
        ),
        client: cafe_lumiere(),
        lignes: vec![
            ligne(
                "Création de la carte des boissons",
                "1",
                "forfait",
                "450",
                None,
                Nature::Service,
            ),
            ligne(
                "Photographies des produits",
                "6",
                "h",
                "55",
                None,
                Nature::Service,
            ),
        ],
        exoneration: Some(Exoneration {
            categorie: "E".into(),
            code_motif: "VATEX-FR-FRANCHISE".into(),
            motif: motif.into(),
        }),
        mentions: mentions(&[motif]),
    }
}

/// C. Sous-traitant BTP en autoliquidation (catégorie AE).
pub fn facture_c() -> Facture {
    let motif = "Autoliquidation";
    Facture {
        numero: "F-2026-0107".into(),
        date_emission: date(2026, 12, 8),
        date_echeance: date(2027, 1, 7),
        vendeur: partie(
            "Électricité Garrigues SARL",
            "900000004",
            "FR77900000004",
            "21 avenue de Lodève",
            "34070",
            "Montpellier",
        ),
        client: brulerie(),
        lignes: vec![
            ligne(
                "Mise aux normes du tableau électrique (main-d'œuvre)",
                "14",
                "h",
                "48",
                None,
                Nature::Service,
            ),
            ligne(
                "Disjoncteurs différentiels 30 mA",
                "6",
                "pièce",
                "62.40",
                None,
                Nature::Bien,
            ),
        ],
        exoneration: Some(Exoneration {
            categorie: "AE".into(),
            code_motif: "VATEX-EU-AE".into(),
            motif: motif.into(),
        }),
        mentions: mentions(&[motif]),
    }
}

pub fn toutes() -> [(&'static str, Facture); 3] {
    [("a", facture_a()), ("b", facture_b()), ("c", facture_c())]
}
