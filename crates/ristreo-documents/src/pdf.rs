//! Rendu des devis et factures avec Typst : PDF/A-3b et aperçu SVG.
//! Le gabarit ne contient aucun texte légal : les mentions arrivent toutes faites du domaine.

use std::sync::LazyLock;

use chrono::Datelike;
use ristreo_domaine::{
    CategorieTravaux, DocumentFige, GenreLigne, THEMES, TypeClient, TypeDocument, format,
    libelle_taux, montant_ttc,
};
use serde_json::{Value, json};
use typst::foundations::{Bytes, Dict, IntoValue};
use typst_as_lib::TypstEngine;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

use crate::Error;

/// Gabarits : la mise en page commune et un fichier de style par thème (ADR 0003).
const GABARITS: [(&str, &str); 9] = [
    ("commun.typ", include_str!("../modeles/commun.typ")),
    ("sobre.typ", include_str!("../modeles/sobre.typ")),
    ("moderne.typ", include_str!("../modeles/moderne.typ")),
    ("artisan.typ", include_str!("../modeles/artisan.typ")),
    ("creatif.typ", include_str!("../modeles/creatif.typ")),
    ("compact.typ", include_str!("../modeles/compact.typ")),
    ("elegant.typ", include_str!("../modeles/elegant.typ")),
    ("classique.typ", include_str!("../modeles/classique.typ")),
    ("contraste.typ", include_str!("../modeles/contraste.typ")),
];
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

static MOTEUR: LazyLock<TypstEngine> = LazyLock::new(|| {
    TypstEngine::builder()
        .with_static_source_file_resolver(GABARITS)
        .fonts(POLICES)
        .build()
});

/// Fichier du thème figé avec le vendeur ; « sobre » si le nom est inconnu (document ancien).
fn gabarit(fige: &DocumentFige) -> String {
    let nom = fige.vendeur.theme.nom.as_str();
    if THEMES.iter().any(|(id, _)| *id == nom) {
        format!("{nom}.typ")
    } else {
        "sobre.typ".into()
    }
}

/// Logo accepté : PNG ou JPEG seulement (un SVG fourni par l'utilisateur pourrait contenir du script).
pub fn verifier_logo(logo: &[u8]) -> Result<(), Error> {
    let png = logo.starts_with(b"\x89PNG\r\n\x1a\n");
    let jpeg = logo.starts_with(&[0xFF, 0xD8, 0xFF]);
    if png || jpeg {
        Ok(())
    } else {
        Err(Error::LogoInvalide)
    }
}

fn compiler(
    fige: &DocumentFige,
    logo: Option<&[u8]>,
    xml: Option<&[u8]>,
) -> Result<PagedDocument, Error> {
    let mut entrees = Dict::new();
    entrees.insert("donnees".into(), donnees(fige).to_string().into_value());
    if let Some(logo) = logo {
        verifier_logo(logo)?;
        entrees.insert("logo".into(), Bytes::new(logo.to_vec()).into_value());
    }
    if let Some(xml) = xml {
        let xml = std::str::from_utf8(xml).map_err(|e| Error::Typst(e.to_string()))?;
        entrees.insert("xml".into(), xml.into_value());
    }
    MOTEUR
        .compile_with_input(gabarit(fige).as_str(), entrees)
        .output
        .map_err(|e| Error::Typst(e.to_string()))
}

/// PDF/A-3b du document ; `xml` : joint sous le nom `factur-x.xml` (relation `Alternative`).
pub fn rendre_pdf(
    fige: &DocumentFige,
    logo: Option<&[u8]>,
    xml: Option<&[u8]>,
) -> Result<Vec<u8>, Error> {
    let document = compiler(fige, logo, xml)?;
    let options = PdfOptions {
        ident: typst::foundations::Smart::Custom(fige.numero().unwrap_or("brouillon").to_string()),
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

/// Aperçu : une image SVG par page (WebKitGTK n'affiche pas les PDF dans la fenêtre).
pub fn rendre_apercu(fige: &DocumentFige, logo: Option<&[u8]>) -> Result<Vec<String>, Error> {
    let document = compiler(fige, logo, None)?;
    let options = typst_svg::SvgOptions::default();
    Ok(document
        .pages()
        .iter()
        .map(|page| typst_svg::svg(page, &options))
        .collect())
}

/// Données affichées, déjà formatées à la française.
fn donnees(f: &DocumentFige) -> Value {
    let doc = &f.document;
    let est_devis = doc.type_document == TypeDocument::Devis;
    let avec_tva = f.exoneration.is_none();
    let lignes: Vec<Value> = doc
        .lignes
        .iter()
        .map(|l| match l.genre {
            GenreLigne::Section => json!({ "genre": "section", "optionnelle": l.optionnelle, "designation": l.designation }),
            GenreLigne::Texte => json!({ "genre": "texte", "optionnelle": l.optionnelle, "designation": l.designation }),
            GenreLigne::Article => {
                let taux = if avec_tva { l.taux_tva } else { None };
                let montant = l.montant_ht();
                json!({
                    "genre": "article",
                    "optionnelle": l.optionnelle,
                    "designation": l.designation,
                    "description": l.description.clone().unwrap_or_default(),
                    "categorie": match l.categorie_travaux {
                        Some(CategorieTravaux::MainOeuvre) => "Main-d'œuvre",
                        Some(CategorieTravaux::Fournitures) => "Fournitures",
                        None => "",
                    },
                    "quantite": format::nombre(l.quantite),
                    "unite": l.unite,
                    "prix_unitaire_ht": format::euros(l.prix_unitaire_ht),
                    "remise": l.remise_pct.map(|r| format!("−{}\u{a0}%", format::nombre(r))).unwrap_or_default(),
                    "tva": libelle_taux(taux),
                    "montant_ht": format::euros(montant),
                    "prix_unitaire_ttc": format::euros(montant_ttc(l.prix_unitaire_ht, taux)),
                    "montant_ttc": format::euros(montant_ttc(montant, taux)),
                })
            }
        })
        .collect();
    let t = &f.totaux;
    let theme = &f.vendeur.theme;
    json!({
        "theme": {
            "couleur": theme.couleur.as_ref().filter(|c| ristreo_domaine::couleur(c).is_some()),
            "police_titres": theme.police_titres,
            "police_texte": theme.police_texte,
            "position_logo": theme.position_logo,
            "colonnes": theme.colonnes,
        },
        "options": f.totaux_options.as_ref().map(|o| json!({
            "libelle": f.libelle_options.clone().unwrap_or_default(),
            "total_ht": format::euros(o.total_ht),
            "total_ttc": format::euros(o.total_ttc),
        })),
        "titre": f.titre,
        "numero": f.numero(),
        "date": {
            "annee": doc.date_emission.year(),
            "mois": doc.date_emission.month(),
            "jour": doc.date_emission.day(),
        },
        "date_emission": format::date(doc.date_emission),
        "date_echeance": f.date_echeance.map(format::date),
        "date_validite": doc.date_validite.filter(|_| est_devis).map(format::date),
        "vendeur": {
            "nom": f.vendeur_nom,
            "lignes": vendeur(f),
        },
        "client": {
            "nom": f.client.nom,
            "lignes": client(f),
        },
        "avec_tva": avec_tva,
        "prix_ttc": f.prix_ttc,
        "lignes": lignes,
        "par_taux": t.par_taux.iter().filter(|_| avec_tva).map(|p| json!({
            "libelle": libelle_taux(p.taux_tva),
            "base_ht": format::euros(p.base_ht),
            "tva": format::euros(p.tva),
        })).collect::<Vec<_>>(),
        "total_lignes_ht": format::euros(t.total_lignes_ht),
        "remise_globale": (!t.remise_globale.is_zero()).then(|| format!("−{}", format::euros(t.remise_globale))),
        "total_ht": format::euros(t.total_ht),
        "total_tva": format::euros(t.total_tva),
        "total_ttc": format::euros(t.total_ttc),
        "conditions": doc.conditions,
        "mentions": f.mentions.iter().map(|m| &m.texte).collect::<Vec<_>>(),
        "iban": f.vendeur.iban.as_ref().filter(|_| !est_devis),
        "acceptation": f.acceptation,
        "formulaire": f.formulaire_retractation,
    })
}

fn vendeur(f: &DocumentFige) -> Vec<String> {
    let v = &f.vendeur;
    let mut lignes = vec![
        v.adresse_siege.ligne.clone(),
        format!("{} {}", v.adresse_siege.code_postal, v.adresse_siege.ville),
    ];
    if let Some(a) = &v.adresse_facturation {
        lignes.push(format!("Facturation : {}", a.sur_une_ligne()));
    }
    lignes.extend(v.telephone.iter().map(|t| format!("Tél. {t}")));
    lignes.extend(v.email.iter().cloned());
    lignes
}

fn client(f: &DocumentFige) -> Vec<String> {
    let c = &f.client;
    let mut lignes = Vec::new();
    if let Some(a) = c.adresse_facturation() {
        lignes.push(a.ligne.clone());
        let mut ville = format!("{} {}", a.code_postal, a.ville);
        if a.pays != "FR" && !a.pays.is_empty() {
            ville.push_str(&format!(" ({})", a.pays));
        }
        lignes.push(ville);
    }
    // F-32 / D-33 : SIREN et n° de TVA du client entreprise ; jamais pour un particulier.
    if c.type_client != TypeClient::Particulier {
        lignes.extend(c.siren.iter().map(|s| format!("SIREN {s}")));
        lignes.extend(c.num_tva.iter().map(|t| format!("N° TVA {t}")));
    }
    lignes
}
