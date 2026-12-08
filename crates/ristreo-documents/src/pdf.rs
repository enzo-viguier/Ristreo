//! Rendu PDF/A-3 d'une facture avec Typst, XML Factur-X joint.

use std::sync::LazyLock;

use chrono::Datelike;
use ristreo_domaine::{Facture, Partie};
use rust_decimal::Decimal;
use serde_json::json;
use typst::foundations::{Dict, IntoValue};
use typst_as_lib::TypstEngine;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

use crate::Error;

const GABARIT_SOBRE: &str = include_str!("../modeles/sobre.typ");
const LOGO: &[u8] = include_bytes!(
    "../../../assets/ristreo-logos/1-horizontal/ristreo-horizontal-principal-transparent.svg"
);
const POLICES: [&[u8]; 8] = [
    include_bytes!("../../../assets/polices/dm-sans/DMSans-Regular.ttf"),
    include_bytes!("../../../assets/polices/dm-sans/DMSans-Medium.ttf"),
    include_bytes!("../../../assets/polices/dm-sans/DMSans-Bold.ttf"),
    include_bytes!("../../../assets/polices/dm-sans/DMSans-Italic.ttf"),
    include_bytes!("../../../assets/polices/fraunces/Fraunces9pt-Regular.ttf"),
    include_bytes!("../../../assets/polices/fraunces/Fraunces9pt-SemiBold.ttf"),
    include_bytes!("../../../assets/polices/fraunces/Fraunces9pt-Bold.ttf"),
    include_bytes!("../../../assets/polices/fraunces/Fraunces9pt-Italic.ttf"),
];

static MOTEUR: LazyLock<TypstEngine<typst_as_lib::TypstTemplateMainFile>> = LazyLock::new(|| {
    TypstEngine::builder()
        .main_file(GABARIT_SOBRE)
        .fonts(POLICES)
        .with_static_file_resolver([("logo.svg", LOGO)])
        .build()
});

/// Produit le PDF/A-3b de la facture, `xml` joint sous le nom `factur-x.xml` (relation `Alternative`).
pub fn rendre_pdf(facture: &Facture, xml: &[u8]) -> Result<Vec<u8>, Error> {
    let donnees = donnees(facture).to_string();
    let xml = std::str::from_utf8(xml).map_err(|e| Error::Typst(e.to_string()))?;
    let mut entrees = Dict::new();
    entrees.insert("donnees".into(), donnees.into_value());
    entrees.insert("xml".into(), xml.into_value());
    let document: PagedDocument = MOTEUR
        .compile_with_input(entrees)
        .output
        .map_err(|e| Error::Typst(e.to_string()))?;
    let options = PdfOptions {
        ident: typst::foundations::Smart::Custom(facture.numero.clone()),
        standards: PdfStandards::new(&[PdfStandard::A_3b])
            .map_err(|e| Error::Typst(e.message().to_string()))?,
        ..PdfOptions::default()
    };
    typst_pdf::pdf(&document, &options).map_err(|e| {
        Error::Typst(
            e.iter()
                .map(|d| d.message.as_str())
                .collect::<Vec<_>>()
                .join(" ; "),
        )
    })
}

/// Données affichées, déjà formatées à la française.
fn donnees(f: &Facture) -> serde_json::Value {
    let totaux = f.totaux();
    let libelle_taux = |taux: Option<Decimal>| match (taux, &f.exoneration) {
        (Some(t), _) => format!("{} %", nombre(t.normalize())),
        (None, Some(e)) => e.categorie.clone(),
        (None, None) => String::new(),
    };
    json!({
        "titre": "Facture",
        "numero": f.numero,
        "date": {
            "annee": f.date_emission.year(),
            "mois": f.date_emission.month(),
            "jour": f.date_emission.day(),
        },
        "date_emission": f.date_emission.format("%d/%m/%Y").to_string(),
        "date_echeance": f.date_echeance.format("%d/%m/%Y").to_string(),
        "vendeur": partie(&f.vendeur),
        "client": partie(&f.client),
        "lignes": f.lignes.iter().map(|l| json!({
            "designation": l.designation,
            "quantite": nombre(l.quantite.normalize()),
            "unite": l.unite,
            "prix_unitaire_ht": euros(l.prix_unitaire_ht),
            "tva": libelle_taux(l.taux_tva),
            "montant_ht": euros(l.montant_ht()),
        })).collect::<Vec<_>>(),
        "par_taux": totaux.par_taux.iter().map(|t| json!({
            "libelle": libelle_taux(t.taux_tva),
            "base_ht": euros(t.base_ht),
            "tva": euros(t.tva),
        })).collect::<Vec<_>>(),
        "total_ht": euros(totaux.total_ht),
        "total_tva": euros(totaux.total_tva),
        "total_ttc": euros(totaux.total_ttc),
        "mentions": f.mentions.iter().map(|m| &m.texte).collect::<Vec<_>>(),
    })
}

fn partie(p: &Partie) -> serde_json::Value {
    let mut lignes = vec![
        p.adresse.ligne.clone(),
        format!("{} {}", p.adresse.code_postal, p.adresse.ville),
    ];
    if let Some(siren) = &p.siren {
        lignes.push(format!("SIREN {siren}"));
    }
    if let Some(tva) = &p.num_tva {
        lignes.push(format!("N° TVA {tva}"));
    }
    json!({ "nom": p.nom, "lignes": lignes })
}

/// « 1 234,5 » : virgule décimale, espace insécable pour les milliers.
fn nombre(d: Decimal) -> String {
    let texte = d.to_string();
    let (entier, decimales) = texte.split_once('.').unwrap_or((&texte, ""));
    let (signe, chiffres) = entier.strip_prefix('-').map_or(("", entier), |c| ("-", c));
    let mut groupe = String::new();
    for (i, c) in chiffres.chars().enumerate() {
        if i > 0 && (chiffres.len() - i) % 3 == 0 {
            groupe.push('\u{a0}');
        }
        groupe.push(c);
    }
    match decimales {
        "" => format!("{signe}{groupe}"),
        _ => format!("{signe}{groupe},{decimales}"),
    }
}

/// « 1 234,50 € » : au moins 2 décimales, sans perdre celles d'un prix unitaire plus précis.
fn euros(d: Decimal) -> String {
    let mut d = d.normalize();
    if d.scale() < 2 {
        d.rescale(2);
    }
    format!("{}\u{a0}€", nombre(d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn format_francais_des_montants() {
        assert_eq!(euros(dec!(1234.5)), "1\u{a0}234,50\u{a0}€");
        assert_eq!(euros(dec!(-0.5)), "-0,50\u{a0}€");
        assert_eq!(nombre(dec!(1234567)), "1\u{a0}234\u{a0}567");
        assert_eq!(nombre(dec!(12.5)), "12,5");
        assert_eq!(euros(dec!(33.333)), "33,333\u{a0}€");
    }
}
