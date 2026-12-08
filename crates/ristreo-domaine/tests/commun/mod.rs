//! Jeux d'essai partagés (données fictives, SIREN 90000000x).
#![allow(dead_code, clippy::unwrap_used)]

use chrono::NaiveDate;
use ristreo_domaine::*;
use rust_decimal::Decimal;

pub fn date(a: i32, m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, j).unwrap()
}

pub fn d(texte: &str) -> Decimal {
    texte.parse().unwrap()
}

pub fn adresse(ligne: &str, cp: &str, ville: &str, pays: &str) -> Adresse {
    Adresse {
        ligne: ligne.into(),
        code_postal: cp.into(),
        ville: ville.into(),
        pays: pays.into(),
    }
}

pub fn regles() -> Regles {
    Regles::initiales().unwrap()
}

/// Micro-entrepreneur en franchise depuis 2024.
pub fn micro_franchise() -> Entreprise {
    Entreprise {
        denomination: "Camille Roux".into(),
        forme: FormeJuridique::MicroEntrepreneur,
        adresse_siege: adresse("8 chemin des Oliviers", "30000", "Nîmes", "FR"),
        siren: Some("900000003".into()),
        siret: Some("90000000300011".into()),
        // Exigé en Factur-X pour une facture sans TVA (BR-E-02, ADR 0002).
        num_tva: Some("FR74900000003".into()),
        taille: Taille::Micro,
        regimes_tva: vec![PeriodeRegime {
            regime: RegimeTva::Franchise,
            depuis: date(2024, 1, 1),
        }],
        telephone: Some("04 66 00 00 00".into()),
        email: Some("camille@example.fr".into()),
        mediateur: Some(Mediateur {
            nom: "Médiateur fictif".into(),
            site: "mediateur.example.fr".into(),
        }),
        ..Entreprise::default()
    }
}

/// SAS redevable (réel normal), PME.
pub fn sas() -> Entreprise {
    Entreprise {
        denomination: "Brûlerie des Remparts".into(),
        forme: FormeJuridique::Sas,
        adresse_siege: adresse("12 rue du Torréfacteur", "34000", "Montpellier", "FR"),
        siren: Some("900000001".into()),
        siret: Some("90000000100012".into()),
        rcs_ville: Some("Montpellier".into()),
        capital: Some(d("10000")),
        num_tva: Some("FR68900000001".into()),
        taille: Taille::Pme,
        regimes_tva: vec![PeriodeRegime {
            regime: RegimeTva::ReelNormal,
            depuis: date(2020, 1, 1),
        }],
        telephone: Some("04 67 00 00 00".into()),
        email: Some("contact@example.fr".into()),
        mediateur: Some(Mediateur {
            nom: "Médiateur fictif".into(),
            site: "mediateur.example.fr".into(),
        }),
        ..Entreprise::default()
    }
}

/// SARL du bâtiment redevable, assurée, avec taux horaire et déplacement.
pub fn btp() -> Entreprise {
    Entreprise {
        denomination: "Électricité Garrigues".into(),
        forme: FormeJuridique::Sarl,
        adresse_siege: adresse("21 avenue de Lodève", "34070", "Montpellier", "FR"),
        siren: Some("900000004".into()),
        siret: Some("90000000400013".into()),
        rcs_ville: Some("Montpellier".into()),
        capital: Some(d("5000")),
        num_tva: Some("FR77900000004".into()),
        taille: Taille::Micro,
        regimes_tva: vec![PeriodeRegime {
            regime: RegimeTva::ReelSimplifie,
            depuis: date(2020, 1, 1),
        }],
        telephone: Some("04 67 11 11 11".into()),
        email: Some("garrigues@example.fr".into()),
        assurance: Some(Assurance {
            assureur: "Assureur fictif".into(),
            coordonnees: "1 place X, 75000 Paris".into(),
            contrat: "DEC-123".into(),
            zone: "France métropolitaine".into(),
        }),
        mediateur: Some(Mediateur {
            nom: "Médiateur fictif".into(),
            site: "mediateur.example.fr".into(),
        }),
        activite_batiment: true,
        taux_horaire_ttc: Some(d("54")),
        frais_deplacement: Some("30 € TTC par intervention".into()),
        ..Entreprise::default()
    }
}

fn client(type_client: TypeClient, nom: &str, a: Adresse) -> Client {
    Client {
        type_client,
        nom: nom.into(),
        adresses: vec![AdresseClient {
            usage: UsageAdresse::Facturation,
            adresse: a,
        }],
        ..Client::default()
    }
}

pub fn pro_fr() -> Client {
    Client {
        siren: Some("900000002".into()),
        num_tva: Some("FR71900000002".into()),
        ..client(
            TypeClient::Professionnel,
            "Café Lumière SARL",
            adresse("3 place de la Comédie", "34000", "Montpellier", "FR"),
        )
    }
}

pub fn particulier() -> Client {
    Client {
        email: Some("dominique@example.fr".into()),
        ..client(
            TypeClient::Particulier,
            "Dominique Martin",
            adresse("5 rue des Lilas", "34000", "Montpellier", "FR"),
        )
    }
}

pub fn pro_belge() -> Client {
    Client {
        num_tva: Some("BE0123456789".into()),
        ..client(
            TypeClient::Professionnel,
            "Koffie Brussel BV",
            adresse("Rue Neuve 1", "1000", "Bruxelles", "BE"),
        )
    }
}

pub fn ligne(
    designation: &str,
    qte: &str,
    prix: &str,
    taux: Option<&str>,
    nature: Nature,
) -> Ligne {
    Ligne {
        designation: designation.into(),
        quantite: d(qte),
        unite: "unité".into(),
        code_unite: "C62".into(),
        prix_unitaire_ht: d(prix),
        taux_tva: taux.map(d),
        nature,
        ..Ligne::default()
    }
}

pub fn document(
    type_document: TypeDocument,
    emission: NaiveDate,
    client: Client,
    lignes: Vec<Ligne>,
) -> Document {
    Document {
        client: Some(client),
        lignes,
        date_validite: (type_document == TypeDocument::Devis)
            .then(|| emission + chrono::Days::new(30)),
        ..Document::nouveau(type_document, emission, 30)
    }
}

pub fn facture(emission: NaiveDate, client: Client, lignes: Vec<Ligne>) -> Document {
    document(TypeDocument::Facture, emission, client, lignes)
}

pub fn devis(emission: NaiveDate, client: Client, lignes: Vec<Ligne>) -> Document {
    document(TypeDocument::Devis, emission, client, lignes)
}

pub fn service(prix: &str) -> Ligne {
    ligne(
        "Prestation de conseil",
        "1",
        prix,
        Some("20"),
        Nature::Service,
    )
}

pub fn fige(e: &Entreprise, doc: &Document) -> DocumentFige {
    preparer(e, doc, &regles(), Some("F2026-000001".into())).unwrap()
}

pub fn ids(f: &DocumentFige) -> Vec<&str> {
    f.mentions.iter().map(|m| m.id.as_str()).collect()
}

pub fn texte<'a>(f: &'a DocumentFige, id: &str) -> Option<&'a str> {
    f.mentions
        .iter()
        .find(|m| m.id == id)
        .map(|m| m.texte.as_str())
}

pub fn contient(f: &DocumentFige, extrait: &str) -> bool {
    f.mentions.iter().any(|m| m.texte.contains(extrait))
}

/// Document émis : identifiant, numéro et statut posés comme le ferait le stockage.
pub fn emis(mut doc: Document, id: u128, numero: &str, statut: Statut) -> Document {
    doc.id = uuid::Uuid::from_u128(id);
    doc.numero = Some(numero.into());
    doc.statut = statut;
    doc
}

/// Figé d'un document émis (sans contrôle), pour les liens entre documents.
pub fn fige_emis(e: &Entreprise, doc: &Document) -> DocumentFige {
    preparer(e, doc, &regles(), doc.numero.clone()).unwrap()
}

/// Devis accepté de la SAS : 1 000 € HT à 20 % et 500 € HT à 10 %.
pub fn devis_accepte() -> Document {
    emis(
        devis(
            date(2026, 11, 2),
            pro_fr(),
            vec![
                ligne("Machine espresso", "1", "1000", Some("20"), Nature::Bien),
                ligne("Formation barista", "1", "500", Some("10"), Nature::Service),
            ],
        ),
        1,
        "D2026-000004",
        Statut::Accepte,
    )
}
