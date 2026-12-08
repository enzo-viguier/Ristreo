//! PA simulée : locale, sans état et déterministe. Chaque réponse se déduit de ce qui lui est
//! envoyé ; rien n'est transmis à l'administration (bandeau `alerte.pa.simulee`).

use chrono::NaiveDate;
use ristreo_domaine::{
    Accuse, Adresse, AdresseClient, Client, CodeStatut, Depot, Document, EReporting,
    EntreeAnnuaire, Entreprise, ErreurPa, FactureRecue, FormatFacture, FormeJuridique, Ligne,
    PeriodeRegime, PlateformeAgreee, RegimeTva, Regles, StatutEmis, StatutRecu, Taille, TypeClient,
    TypeDocument, preparer,
};
use rust_decimal::Decimal;

use super::sha256;

pub struct PaSimulee;

/// Préfixe de tout identifiant : jamais confondu avec un identifiant officiel.
const PREFIXE: &str = "SIM-";
const HORODATAGE: &str = "simulé";
const RECUE_FACTURX: &str = "SIM-RECUE-0001";
const RECUE_ILLISIBLE: &str = "SIM-RECUE-0002";

fn statut(code: CodeStatut, motif: Option<&str>) -> StatutRecu {
    StatutRecu {
        code,
        code_pa: format!("{PREFIXE}{}", code.cle().to_uppercase()),
        libelle_pa: None,
        motif: motif.map(Into::into),
        horodatage_pa: HORODATAGE.into(),
    }
}

fn accuse(genre: &str, octets: &[u8]) -> Accuse {
    Accuse {
        identifiant_pa: format!("{PREFIXE}{genre}-{}", &sha256(octets)[..16]),
        horodatage: HORODATAGE.into(),
    }
}

impl PlateformeAgreee for PaSimulee {
    fn nom(&self) -> &str {
        "simulee"
    }

    fn deposer(&self, depot: &Depot) -> Result<Accuse, ErreurPa> {
        if !depot.octets.starts_with(b"%PDF") && !depot.octets.starts_with(b"<?xml") {
            return Err(ErreurPa::Definitive(
                "fichier ni PDF ni XML : dépôt impossible".into(),
            ));
        }
        let scenario = if depot.destinataire.as_deref().is_none_or(str::is_empty) {
            "rejet"
        } else if depot.numero.to_uppercase().contains("REFUS") {
            "refus"
        } else {
            "ok"
        };
        Ok(Accuse {
            identifiant_pa: format!(
                "{PREFIXE}{scenario}-{}",
                &depot.sha256[..16.min(depot.sha256.len())]
            ),
            horodatage: HORODATAGE.into(),
        })
    }

    fn statuts(&self, identifiant_pa: &str) -> Result<Vec<StatutRecu>, ErreurPa> {
        let scenario = identifiant_pa
            .strip_prefix(PREFIXE)
            .and_then(|r| r.split('-').next())
            .ok_or_else(|| {
                ErreurPa::Definitive(format!("identifiant inconnu : {identifiant_pa}"))
            })?;
        let deposee = statut(CodeStatut::Deposee, None);
        Ok(match scenario {
            "ok" => vec![deposee],
            "rejet" => vec![
                deposee,
                statut(
                    CodeStatut::Rejetee,
                    Some("adresse électronique du client absente"),
                ),
            ],
            "refus" => vec![deposee, statut(CodeStatut::Refusee, Some("refus simulé"))],
            _ => Vec::new(),
        })
    }

    fn envoyer_statut(&self, s: &StatutEmis) -> Result<Accuse, ErreurPa> {
        let octets = serde_json::to_vec(s).map_err(|e| ErreurPa::Definitive(e.to_string()))?;
        Ok(accuse("ST", &octets))
    }

    fn annuaire(&self, siren: &str) -> Result<Vec<EntreeAnnuaire>, ErreurPa> {
        if siren.len() != 9 || !siren.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ErreurPa::Definitive("un SIREN compte 9 chiffres".into()));
        }
        if siren.starts_with("000") {
            return Ok(Vec::new());
        }
        // Forme d'adresse simulée : le SIREN (`[C]`, ADR 0001 point 4).
        Ok(vec![EntreeAnnuaire {
            siren: siren.into(),
            siret: None,
            adresse_electronique: siren.into(),
            libelle: Some("Adresse simulée".into()),
        }])
    }

    fn factures_recues(&self, apres: Option<&str>) -> Result<Vec<FactureRecue>, ErreurPa> {
        let ids = [RECUE_FACTURX, RECUE_ILLISIBLE];
        let a_rendre: Vec<&str> = match apres {
            None => ids.to_vec(),
            Some(a) => ids.into_iter().filter(|i| *i > a).collect(),
        };
        if a_rendre.is_empty() {
            return Ok(Vec::new());
        }
        let fige = facture_fournisseur().map_err(ErreurPa::Definitive)?;
        let erreur = |e: ristreo_documents::Error| ErreurPa::Definitive(e.to_string());
        a_rendre
            .into_iter()
            .map(|id| {
                let octets = if id == RECUE_FACTURX {
                    ristreo_documents::generer_facturx(&fige, None).map_err(erreur)?
                } else {
                    // PDF sans XML joint : données structurées illisibles, pièce conservée.
                    ristreo_documents::rendre_pdf(&fige, None, None).map_err(erreur)?
                };
                Ok(FactureRecue {
                    identifiant_pa: id.into(),
                    nom_fichier: format!("{id}.pdf"),
                    format: FormatFacture::FacturX,
                    octets,
                })
            })
            .collect()
    }

    fn transmettre_ereporting(&self, declaration: &EReporting) -> Result<Accuse, ErreurPa> {
        let octets =
            serde_json::to_vec(declaration).map_err(|e| ErreurPa::Definitive(e.to_string()))?;
        Ok(accuse("ER", &octets))
    }
}

/// Facture fictive d'un fournisseur fictif, datée de 2026 (taux de pénalités connu).
fn facture_fournisseur() -> Result<ristreo_domaine::DocumentFige, String> {
    let jour = NaiveDate::from_ymd_opt(2026, 11, 2).ok_or("date invalide")?;
    let adresse = |ligne: &str| Adresse {
        ligne: ligne.into(),
        code_postal: "34000".into(),
        ville: "Montpellier".into(),
        pays: "FR".into(),
    };
    let fournisseur = Entreprise {
        denomination: "Fournisseur simulé SAS".into(),
        forme: FormeJuridique::Sas,
        adresse_siege: adresse("1 rue de la Simulation"),
        siren: Some("900000009".into()),
        siret: Some("90000000900015".into()),
        rcs_ville: Some("Montpellier".into()),
        capital: Some(Decimal::new(1000, 0)),
        num_tva: Some("FR40900000009".into()),
        taille: Taille::Pme,
        regimes_tva: vec![PeriodeRegime {
            regime: RegimeTva::ReelNormal,
            depuis: jour,
        }],
        ..Entreprise::default()
    };
    let client = Client {
        type_client: TypeClient::Professionnel,
        nom: "Votre entreprise".into(),
        siren: Some("900000001".into()),
        adresses: vec![AdresseClient {
            adresse: adresse("12 rue du Client"),
            ..AdresseClient::default()
        }],
        adresse_electronique: Some("900000001".into()),
        ..Client::default()
    };
    let document = Document {
        client: Some(client),
        lignes: vec![Ligne {
            designation: "Café vert, sac de 60 kg (simulation)".into(),
            quantite: Decimal::ONE,
            unite: "sac".into(),
            code_unite: "C62".into(),
            prix_unitaire_ht: Decimal::new(420, 0),
            taux_tva: Some(Decimal::new(55, 1)),
            nature: ristreo_domaine::Nature::Bien,
            ..Ligne::default()
        }],
        ..Document::nouveau(TypeDocument::Facture, jour, 30)
    };
    let regles = Regles::initiales().map_err(|e| e.to_string())?;
    preparer(
        &fournisseur,
        &document,
        &regles,
        Some("FS-2026-0042".into()),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use uuid::Uuid;

    fn depot(numero: &str, destinataire: Option<&str>) -> Depot {
        let octets = b"%PDF-1.7 simulation".to_vec();
        Depot {
            reference: Uuid::nil(),
            numero: numero.into(),
            format: FormatFacture::FacturX,
            sha256: sha256(&octets),
            octets,
            destinataire: destinataire.map(Into::into),
        }
    }

    #[test]
    fn pa_simulee_meme_depot_meme_identifiant() {
        let pa = PaSimulee;
        let a = pa
            .deposer(&depot("F2027-000001", Some("900000002")))
            .unwrap();
        let b = pa
            .deposer(&depot("F2027-000001", Some("900000002")))
            .unwrap();
        assert_eq!(a, b);
        assert!(a.identifiant_pa.starts_with("SIM-ok-"));
        let statuts = pa.statuts(&a.identifiant_pa).unwrap();
        assert_eq!(statuts.len(), 1);
        assert_eq!(statuts[0].code, CodeStatut::Deposee);
        assert!(statuts[0].code_pa.starts_with("SIM-"));
    }

    #[test]
    fn pa_simulee_rejet_sans_adresse_electronique_et_refus() {
        let pa = PaSimulee;
        let a = pa.deposer(&depot("F2027-000002", None)).unwrap();
        let s = pa.statuts(&a.identifiant_pa).unwrap();
        assert_eq!(s.last().unwrap().code, CodeStatut::Rejetee);
        assert!(s.last().unwrap().motif.is_some());
        let a = pa.deposer(&depot("REFUS-1", Some("x"))).unwrap();
        assert_eq!(
            pa.statuts(&a.identifiant_pa).unwrap().last().unwrap().code,
            CodeStatut::Refusee
        );
        let mut d = depot("F1", Some("x"));
        d.octets = b"texte".to_vec();
        assert!(matches!(pa.deposer(&d), Err(ErreurPa::Definitive(_))));
    }

    #[test]
    fn pa_simulee_annuaire_trouve_l_adresse_du_client() {
        let pa = PaSimulee;
        let e = pa.annuaire("900000002").unwrap();
        assert_eq!(e[0].adresse_electronique, "900000002");
        assert!(pa.annuaire("000000002").unwrap().is_empty());
        assert!(pa.annuaire("12").is_err());
    }

    #[test]
    fn pa_simulee_factures_recues_stables() {
        let pa = PaSimulee;
        let toutes = pa.factures_recues(None).unwrap();
        let ids: Vec<_> = toutes.iter().map(|f| f.identifiant_pa.as_str()).collect();
        assert_eq!(ids, [RECUE_FACTURX, RECUE_ILLISIBLE]);
        assert!(toutes.iter().all(|f| f.octets.starts_with(b"%PDF")));
        assert!(ristreo_documents::extraire_xml(&toutes[0].octets).is_ok());
        assert!(ristreo_documents::extraire_xml(&toutes[1].octets).is_err());
        let suite = pa.factures_recues(Some(RECUE_FACTURX)).unwrap();
        assert_eq!(suite.len(), 1);
        assert!(
            pa.factures_recues(Some(RECUE_ILLISIBLE))
                .unwrap()
                .is_empty()
        );
    }
}
