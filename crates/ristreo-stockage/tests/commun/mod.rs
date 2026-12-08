//! Aides partagées par les tests du stockage.
#![allow(clippy::unwrap_used, dead_code)]

use std::path::PathBuf;

use chrono::NaiveDate;
use ristreo_domaine::*;
use ristreo_stockage::{Base, Emission, Error, Production};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use uuid::Uuid;

pub const H: &str = "2026-12-08T10:00:00+01:00";

pub fn date(a: i32, m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, j).unwrap()
}

pub fn temporaire(extension: &str) -> PathBuf {
    std::env::temp_dir().join(format!("ristreo-j2-{}.{extension}", Uuid::now_v7()))
}

pub fn adresse() -> Adresse {
    Adresse {
        ligne: "12 rue du Torréfacteur".into(),
        code_postal: "34000".into(),
        ville: "Montpellier".into(),
        pays: "FR".into(),
    }
}

pub fn sas() -> Entreprise {
    Entreprise {
        denomination: "Brûlerie des Remparts".into(),
        forme: FormeJuridique::Sas,
        adresse_siege: adresse(),
        siren: Some("900000001".into()),
        rcs_ville: Some("Montpellier".into()),
        capital: Some(dec!(10000)),
        num_tva: Some("FR68900000001".into()),
        regimes_tva: vec![PeriodeRegime {
            regime: RegimeTva::ReelNormal,
            depuis: date(2020, 1, 1),
        }],
        ..Entreprise::default()
    }
}

pub fn client() -> Client {
    Client {
        type_client: TypeClient::Professionnel,
        nom: "Café Lumière SARL".into(),
        siren: Some("900000002".into()),
        adresses: vec![AdresseClient {
            usage: UsageAdresse::Facturation,
            adresse: adresse(),
        }],
        ..Client::default()
    }
}

pub fn ligne(prix: Decimal, taux: Decimal, nature: Nature) -> Ligne {
    Ligne {
        designation: "Prestation".into(),
        quantite: dec!(1),
        unite: "forfait".into(),
        code_unite: "LS".into(),
        prix_unitaire_ht: prix,
        taux_tva: Some(taux),
        nature,
        ..Ligne::default()
    }
}

/// Production comme l'application : contrôles (y compris avoir et franchise), figé, faux PDF,
/// XML factice pour les factures et avoirs.
pub fn produire(e: Emission<'_>) -> Result<Production, String> {
    let mut anomalies = controler(e.entreprise, e.document, e.regles);
    anomalies.extend(controler_franchise(
        e.entreprise,
        e.document,
        e.cumul_franchise,
        e.regles,
    ));
    if let Some((origine, deja)) = &e.origine {
        anomalies.extend(controler_avoir(e.document, origine, *deja));
    }
    if !anomalies.is_empty() {
        return Err(anomalies
            .into_iter()
            .map(|a| a.message)
            .collect::<Vec<_>>()
            .join(" "));
    }
    let mut fige = preparer(e.entreprise, e.document, e.regles, Some(e.numero.into()))
        .map_err(|e| e.to_string())?;
    fige.logo_sha256 = e.logo_sha256.map(Into::into);
    let facturation = e.document.type_document.est_facturation();
    Ok(Production {
        fige: serde_json::to_string(&fige).map_err(|e| e.to_string())?,
        pdf: format!("%PDF {}", e.numero).into_bytes(),
        xml: facturation.then(|| format!("<xml>{}</xml>", e.numero).into_bytes()),
        // Comme l'application : facture ou avoir à un professionnel établi en France.
        depot_pa: flux(
            &fige.client,
            fige.document.type_document,
            fige.document.date_emission,
            e.regles,
        )
        .map_err(|e| e.to_string())?
            == Flux::FacturationElectronique,
    })
}

pub fn base(entreprise: &Entreprise) -> Base {
    let base = Base::en_memoire().unwrap();
    base.enregistrer_entreprise(entreprise).unwrap();
    base
}

pub fn emettre(base: &mut Base, doc: Document) -> (Uuid, Result<String, Error>) {
    let doc = base.enregistrer_brouillon(doc, H).unwrap();
    (doc.id, base.emettre(doc.id, H, produire))
}

pub fn facture(base: &mut Base, jour: NaiveDate, lignes: Vec<Ligne>) -> Uuid {
    let mut doc = Document::nouveau(TypeDocument::Facture, jour, 30);
    doc.client = Some(client());
    doc.lignes = lignes;
    let (id, numero) = emettre(base, doc);
    numero.unwrap();
    id
}

pub fn avoir_de(base: &Base, id: Uuid, jour: NaiveDate) -> Document {
    let origine = base.document_fige(id).unwrap();
    let reference = origine
        .document
        .reference(origine.totaux.total_ttc)
        .unwrap();
    base.document(id).unwrap().avoir(reference, jour).unwrap()
}

pub fn emettre_avoir(base: &mut Base, id: Uuid, jour: NaiveDate) -> (Uuid, Result<String, Error>) {
    let avoir = avoir_de(base, id, jour);
    emettre(base, avoir)
}

pub fn devis_accepte(base: &mut Base, jour: NaiveDate) -> Document {
    let mut devis = Document::nouveau(TypeDocument::Devis, jour, 30);
    devis.client = Some(client());
    devis.date_validite = Some(date(2027, 1, 31));
    devis.lignes = vec![
        ligne(dec!(1000), dec!(20), Nature::Bien),
        ligne(dec!(500), dec!(10), Nature::Service),
    ];
    let (id, n) = emettre(base, devis);
    n.unwrap();
    base.changer_statut(id, Statut::Accepte, H).unwrap();
    base.document(id).unwrap()
}
