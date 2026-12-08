//! Base de démonstration pour le parcours chronométré du J1 : profil SAS redevable, un client,
//! une Carte de 20 articles et un Mélange (données fictives).
//!
//! Usage : `cargo run -p ristreo-stockage --example base_demo -- <chemin de la base>`
//! Sous Linux, la base de l'application est `~/.local/share/fr.ristreo.desktop/ristreo.sqlite3`
//! (fermer Ristréo avant ; une base existante est complétée, jamais vidée).

use std::path::PathBuf;

use chrono::NaiveDate;
use ristreo_domaine::*;
use ristreo_stockage::Base;
use rust_decimal::Decimal;

fn d(t: &str) -> Decimal {
    t.parse().unwrap_or_default()
}

fn adresse(ligne: &str, cp: &str, ville: &str) -> Adresse {
    Adresse {
        ligne: ligne.into(),
        code_postal: cp.into(),
        ville: ville.into(),
        pays: "FR".into(),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let chemin: PathBuf = std::env::args()
        .nth(1)
        .ok_or("indiquez le chemin de la base")?
        .into();
    if let Some(dossier) = chemin.parent() {
        std::fs::create_dir_all(dossier)?;
    }
    let base = Base::ouvrir(&chemin)?;
    base.enregistrer_entreprise(&Entreprise {
        denomination: "Brûlerie des Remparts".into(),
        forme: FormeJuridique::Sas,
        adresse_siege: adresse("12 rue du Torréfacteur", "34000", "Montpellier"),
        siren: Some("900000001".into()),
        siret: Some("90000000100012".into()),
        rcs_ville: Some("Montpellier".into()),
        capital: Some(d("10000")),
        num_tva: Some("FR68900000001".into()),
        taille: Taille::Pme,
        regimes_tva: vec![PeriodeRegime {
            regime: RegimeTva::ReelNormal,
            depuis: NaiveDate::from_ymd_opt(2020, 1, 1).ok_or("date")?,
        }],
        telephone: Some("04 67 00 00 00".into()),
        email: Some("contact@brulerie.example.fr".into()),
        iban: Some("FR76 0000 0000 0000 0000 0000 000".into()),
        mediateur: Some(Mediateur {
            nom: "Médiateur de démonstration".into(),
            site: "mediateur.example.fr".into(),
        }),
        ..Entreprise::default()
    })?;
    base.enregistrer_client(Client {
        type_client: TypeClient::Professionnel,
        nom: "Café Lumière SARL".into(),
        siren: Some("900000002".into()),
        num_tva: Some("FR71900000002".into()),
        adresses: vec![AdresseClient {
            usage: UsageAdresse::Facturation,
            adresse: adresse("3 place de la Comédie", "34000", "Montpellier"),
        }],
        email: Some("compta@cafe-lumiere.example.fr".into()),
        ..Client::default()
    })?;
    let carte: [(&str, &str, &str, &str, &str, Nature); 20] = [
        (
            "Café en grains Ristréo, 1 kg",
            "kg",
            "KGM",
            "18.50",
            "5.5",
            Nature::Bien,
        ),
        (
            "Café moulu Ristréo, 250 g",
            "unité",
            "C62",
            "6.20",
            "5.5",
            Nature::Bien,
        ),
        (
            "Capsules compatibles, boîte de 50",
            "unité",
            "C62",
            "14.90",
            "5.5",
            Nature::Bien,
        ),
        (
            "Thé noir en vrac, 500 g",
            "unité",
            "C62",
            "11.00",
            "5.5",
            Nature::Bien,
        ),
        (
            "Sirop de caramel, 1 L",
            "unité",
            "C62",
            "8.40",
            "5.5",
            Nature::Bien,
        ),
        (
            "Gobelets carton 20 cl, carton de 1000",
            "unité",
            "C62",
            "42.00",
            "20",
            Nature::Bien,
        ),
        (
            "Tasses porcelaine, lot de 6",
            "unité",
            "C62",
            "36.00",
            "20",
            Nature::Bien,
        ),
        (
            "Moulin professionnel MX-900",
            "unité",
            "C62",
            "1290.00",
            "20",
            Nature::Bien,
        ),
        (
            "Machine expresso deux groupes",
            "unité",
            "C62",
            "4800.00",
            "20",
            Nature::Bien,
        ),
        (
            "Pichet à lait inox 600 ml",
            "unité",
            "C62",
            "19.00",
            "20",
            Nature::Bien,
        ),
        ("Tamper 58 mm", "unité", "C62", "29.00", "20", Nature::Bien),
        (
            "Formation barista",
            "heure",
            "HUR",
            "85.00",
            "20",
            Nature::Service,
        ),
        (
            "Atelier latte art",
            "heure",
            "HUR",
            "95.00",
            "20",
            Nature::Service,
        ),
        (
            "Entretien du moulin",
            "forfait",
            "LS",
            "120.00",
            "20",
            Nature::Service,
        ),
        (
            "Détartrage de la machine",
            "forfait",
            "LS",
            "90.00",
            "20",
            Nature::Service,
        ),
        (
            "Réglage de la mouture",
            "heure",
            "HUR",
            "60.00",
            "20",
            Nature::Service,
        ),
        (
            "Livraison en ville",
            "forfait",
            "LS",
            "15.00",
            "20",
            Nature::Service,
        ),
        (
            "Installation sur site",
            "forfait",
            "LS",
            "180.00",
            "20",
            Nature::Service,
        ),
        (
            "Conseil carte des boissons",
            "jour",
            "DAY",
            "650.00",
            "20",
            Nature::Service,
        ),
        (
            "Location de machine (mois)",
            "unité",
            "C62",
            "120.00",
            "20",
            Nature::Service,
        ),
    ];
    let mut articles = Vec::new();
    for (designation, unite, code, prix, taux, nature) in carte {
        articles.push(base.enregistrer_article(Article {
            designation: designation.into(),
            unite: unite.into(),
            code_unite: code.into(),
            prix_unitaire_ht: d(prix),
            taux_tva: Some(d(taux)),
            nature,
            ..Article::default()
        })?);
    }
    base.enregistrer_melange(Melange {
        nom: "Ouverture d'un café".into(),
        lignes: vec![
            Ligne {
                genre: GenreLigne::Section,
                designation: "Équipement".into(),
                ..Ligne::default()
            },
            Ligne::depuis_article(&articles[7], d("1")),
            Ligne::depuis_article(&articles[8], d("1")),
            Ligne {
                genre: GenreLigne::Section,
                designation: "Mise en route".into(),
                ..Ligne::default()
            },
            Ligne::depuis_article(&articles[17], d("1")),
            Ligne::depuis_article(&articles[11], d("4")),
        ],
        conditions: Some("Installation sous 15 jours après acceptation.".into()),
        acompte: Some(Acompte {
            pourcentage: d("30"),
            qualification: QualificationAcompte::Acompte,
        }),
        validite_jours: Some(30),
        ..Melange::default()
    })?;
    eprintln!("Base de démonstration prête : {}", chemin.display());
    Ok(())
}
