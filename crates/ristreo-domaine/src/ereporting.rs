//! Flux de facturation électronique, encaissements et e-reporting (FACTURE §9.1 à §9.3).
//!
//! Format interne à Ristréo : l'adaptateur de la PA le traduit. Rien n'est supposé de ce que
//! FACTURE ne donne pas : les données manquantes sont signalées dans `manques`.

use chrono::{Datelike, Months, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::ligne::arrondir;
use crate::{
    Client, DocumentFige, Entreprise, Error, MotifTva, Nature, RegimeTva, Regles, Taille,
    TypeClient, TypeDocument,
};

/// Flux d'un document vers l'administration (FACTURE §9.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flux {
    /// B2B entre assujettis établis en France, franchise comprise : dépôt auprès de la PA.
    FacturationElectronique,
    /// B2C, client non assujetti ou étranger : données de transaction.
    EReportingTransaction,
    /// Secteur public : Chorus Pro (`[C]`), hors du J4.
    HorsPerimetre,
    /// Devis : rien n'est transmis.
    Aucun,
}

/// FACTURE §9.1. Une association est assujettie si elle a un n° de TVA (`[C]`).
pub fn flux(client: &Client, type_document: TypeDocument) -> Flux {
    if type_document == TypeDocument::Devis {
        return Flux::Aucun;
    }
    let assujetti = match client.type_client {
        TypeClient::Professionnel => true,
        TypeClient::Association => client.num_tva.as_deref().is_some_and(|t| !t.is_empty()),
        TypeClient::Particulier => false,
        TypeClient::Public => return Flux::HorsPerimetre,
    };
    if assujetti && client.pays() == "FR" {
        Flux::FacturationElectronique
    } else {
        Flux::EReportingTransaction
    }
}

fn taille(vendeur: &Entreprise) -> &'static str {
    match vendeur.taille {
        Taille::Micro | Taille::Pme => "pme_micro",
        Taille::Eti | Taille::Ge => "eti_ge",
    }
}

/// FACTURE §0 et §9.2 : émission électronique obligatoire à la date.
pub fn depot_obligatoire(
    vendeur: &Entreprise,
    date: NaiveDate,
    regles: &Regles,
) -> Result<bool, Error> {
    let cle = format!("date.emission_electronique.{}", taille(vendeur));
    Ok(date >= regles.date(&cle, date)?)
}

/// FACTURE §0 : e-reporting obligatoire à la date.
pub fn ereporting_obligatoire(
    vendeur: &Entreprise,
    date: NaiveDate,
    regles: &Regles,
) -> Result<bool, Error> {
    Ok(date >= date_ereporting(vendeur, date, regles)?)
}

fn date_ereporting(
    vendeur: &Entreprise,
    date: NaiveDate,
    regles: &Regles,
) -> Result<NaiveDate, Error> {
    regles.date(&format!("date.ereporting.{}", taille(vendeur)), date)
}

/// Montant encaissé pour un taux de TVA (FACTURE §9.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MontantEncaisse {
    pub taux_tva: Option<Decimal>,
    pub ttc: Decimal,
    pub tva: Decimal,
}

/// Encaissement d'une facture : date et montants par taux (statut « encaissée »).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Encaissement {
    pub date: NaiveDate,
    pub montants: Vec<MontantEncaisse>,
}

impl Encaissement {
    pub fn total_ttc(&self) -> Decimal {
        self.montants.iter().map(|m| m.ttc).sum()
    }

    /// Contrôle avant enregistrement ; `reste_du` : TTC moins avoirs et encaissements déjà notés.
    pub fn verifier(&self, fige: &DocumentFige, reste_du: Decimal) -> Result<(), Error> {
        let erreur = |m: &str| Err(Error::Encaissement(m.into()));
        if fige.document.type_document != TypeDocument::Facture {
            return erreur("seule une facture peut être encaissée");
        }
        if !fige.client.est_professionnel() {
            return erreur(
                "les encaissements des particuliers ne sont pas enregistrés (périmètre v1) : marquez la facture payée",
            );
        }
        if self.montants.is_empty() || self.montants.iter().any(|m| m.ttc <= Decimal::ZERO) {
            return erreur("saisissez un montant encaissé positif");
        }
        if self
            .montants
            .iter()
            .any(|m| m.tva < Decimal::ZERO || m.tva > m.ttc)
        {
            return erreur("la TVA d'un montant doit être comprise entre zéro et son TTC");
        }
        let taux = |t: &Option<Decimal>| fige.totaux.par_taux.iter().any(|p| &p.taux_tva == t);
        if !self.montants.iter().all(|m| taux(&m.taux_tva)) {
            return erreur("un taux de TVA ne figure pas sur la facture");
        }
        if self.date < fige.document.date_emission {
            return erreur("la date d'encaissement précède la date de la facture");
        }
        if self.total_ttc() > reste_du {
            return Err(Error::Encaissement(format!(
                "le montant dépasse le reste dû ({reste_du} €)"
            )));
        }
        Ok(())
    }
}

/// Ventilation proposée d'un montant TTC au prorata du TTC de chaque taux (`[C]`) ; la TVA
/// comprise vaut `ttc × t / (100 + t)`, arrondie à 2 décimales (`[C]`). Le dernier taux
/// reçoit l'écart d'arrondi. L'utilisateur peut corriger la proposition.
pub fn ventiler(fige: &DocumentFige, montant_ttc: Decimal, date: NaiveDate) -> Encaissement {
    let total = fige.totaux.total_ttc;
    let n = fige.totaux.par_taux.len();
    let mut reste = montant_ttc;
    let montants = fige
        .totaux
        .par_taux
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let ttc = if i + 1 == n || total.is_zero() {
                reste
            } else {
                arrondir(montant_ttc * (p.base_ht + p.tva) / total)
            };
            reste -= ttc;
            let tva = p.taux_tva.map_or(Decimal::ZERO, |t| {
                arrondir(ttc * t / (Decimal::ONE_HUNDRED + t))
            });
            MontantEncaisse {
                taux_tva: p.taux_tva,
                ttc,
                tva,
            }
        })
        .filter(|m| !m.ttc.is_zero())
        .collect();
    Encaissement { date, montants }
}

/// Paiement à déclarer en e-reporting (FACTURE §9.3) : services, hors option sur les débits et
/// autoliquidation. `Some(manque)` : facture mixte, part des services à préciser.
fn paiement_a_declarer(
    fige: &DocumentFige,
    regles: &Regles,
) -> Result<Option<Option<String>>, Error> {
    let date = fige.document.date_emission;
    if fige.vendeur.option_debits && regles.oui("ereporting.paiements.exclu.option_debits", date)? {
        return Ok(None);
    }
    let autoliquidation = matches!(
        fige.document.motif_tva,
        Some(MotifTva::Autoliquidation | MotifTva::AutoliquidationBtp)
    );
    if autoliquidation && regles.oui("ereporting.paiements.exclu.autoliquidation", date)? {
        return Ok(None);
    }
    let articles = fige
        .document
        .lignes
        .iter()
        .filter(|l| l.est_article() && !l.optionnelle);
    let biens = articles.clone().any(|l| l.nature == Nature::Bien);
    let services = articles.clone().any(|l| l.nature == Nature::Service);
    Ok(match (biens, services) {
        (_, false) => None,
        (false, true) => Some(None),
        (true, true) => Some(Some(format!(
            "{} : facture mixte, part des services à préciser",
            fige.numero().unwrap_or("?")
        ))),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Periode {
    pub du: NaiveDate,
    pub au: NaiveDate,
}

impl Periode {
    pub fn contient(&self, date: NaiveDate) -> bool {
        self.du <= date && date <= self.au
    }
}

/// Période de `mois` mois calée sur le calendrier (`[C]`) qui contient `jour`.
pub fn periode_calendaire(jour: NaiveDate, mois: u32) -> Periode {
    let mois = mois.clamp(1, 12);
    let debut = (jour.month0() / mois) * mois + 1;
    let du = NaiveDate::from_ymd_opt(jour.year(), debut, 1).unwrap_or(jour);
    let au = du
        .checked_add_months(Months::new(mois))
        .and_then(|d| d.pred_opt())
        .unwrap_or(jour);
    Periode { du, au }
}

/// Période d'e-reporting des paiements qui contient `jour`, selon le régime (FACTURE §9.3).
/// Sans règle pour le régime (réel simplifié), l'erreur renvoie à l'écran Règles.
pub fn periode_paiements(
    vendeur: &Entreprise,
    jour: NaiveDate,
    regles: &Regles,
) -> Result<Periode, Error> {
    let regime = match vendeur.regime_au(jour).unwrap_or_default() {
        RegimeTva::Franchise => "franchise",
        RegimeTva::ReelNormal => "reel_normal",
        RegimeTva::ReelSimplifie => "reel_simplifie",
    };
    let mois = regles.entier(
        &format!("ereporting.paiements.periodicite_mois.{regime}"),
        jour,
    )?;
    Ok(periode_calendaire(jour, mois))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreEReporting {
    Transactions,
    Paiements,
}

/// Une pièce déclarée, au niveau de détail le plus fin : l'adaptateur pourra regrouper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LigneEReporting {
    pub numero: String,
    /// Émission (transactions) ou encaissement (paiements).
    pub date: NaiveDate,
    /// Facture ou avoir (avoir : montants à retrancher).
    pub type_document: TypeDocument,
    pub type_client: TypeClient,
    pub pays_client: String,
    pub montants: Vec<MontantEncaisse>,
}

/// Déclaration d'e-reporting, format interne (FACTURE §9.1, §9.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EReporting {
    pub genre: GenreEReporting,
    pub periode: Periode,
    pub lignes: Vec<LigneEReporting>,
    pub manques: Vec<String>,
    /// Vrai avant la date d'obligation (`date.ereporting.*`).
    pub facultatif: bool,
    /// Date d'obligation de l'e-reporting pour le vendeur.
    #[serde(default)]
    pub obligatoire_le: Option<NaiveDate>,
}

fn ligne(fige: &DocumentFige, date: NaiveDate, montants: Vec<MontantEncaisse>) -> LigneEReporting {
    LigneEReporting {
        numero: fige.numero().unwrap_or_default().into(),
        date,
        type_document: fige.document.type_document,
        type_client: fige.client.type_client,
        pays_client: fige.client.pays().into(),
        montants,
    }
}

/// Transactions de la période : factures et avoirs émis dont le flux est l'e-reporting.
/// FACTURE ne donne pas la périodicité des transactions : la période est choisie par l'utilisateur.
pub fn ereporting_transactions(
    vendeur: &Entreprise,
    documents: &[DocumentFige],
    periode: Periode,
    regles: &Regles,
) -> Result<EReporting, Error> {
    let lignes = documents
        .iter()
        .filter(|f| f.document.type_document.est_facturation())
        .filter(|f| periode.contient(f.document.date_emission))
        .filter(|f| flux(&f.client, f.document.type_document) == Flux::EReportingTransaction)
        .map(|f| {
            let montants = f
                .totaux
                .par_taux
                .iter()
                .map(|p| MontantEncaisse {
                    taux_tva: p.taux_tva,
                    ttc: p.base_ht + p.tva,
                    tva: p.tva,
                })
                .collect();
            ligne(f, f.document.date_emission, montants)
        })
        .collect();
    Ok(EReporting {
        genre: GenreEReporting::Transactions,
        periode,
        lignes,
        manques: vec![
            regles
                .valeur("alerte.ereporting.periodicite_transactions", periode.au)?
                .into(),
        ],
        facultatif: !ereporting_obligatoire(vendeur, periode.au, regles)?,
        obligatoire_le: Some(date_ereporting(vendeur, periode.au, regles)?),
    })
}

/// Paiements de la période (FACTURE §9.3) : encaissements de services hors option sur les
/// débits et autoliquidation, pour les factures en e-reporting. Une facture B2B française
/// transmet son encaissement en statut « encaissée » (`[C]`), pas ici.
pub fn ereporting_paiements(
    vendeur: &Entreprise,
    encaissements: &[(DocumentFige, Encaissement)],
    periode: Periode,
    regles: &Regles,
) -> Result<EReporting, Error> {
    let mut lignes = Vec::new();
    // Les encaissements des particuliers ne sont jamais enregistrés (périmètre v1).
    let mut manques = vec![
        regles
            .valeur("alerte.ereporting.particuliers", periode.au)?
            .to_string(),
    ];
    for (fige, enc) in encaissements {
        if !periode.contient(enc.date)
            || flux(&fige.client, fige.document.type_document) != Flux::EReportingTransaction
        {
            continue;
        }
        let Some(manque) = paiement_a_declarer(fige, regles)? else {
            continue;
        };
        manques.extend(manque);
        lignes.push(ligne(fige, enc.date, enc.montants.clone()));
    }
    Ok(EReporting {
        genre: GenreEReporting::Paiements,
        periode,
        lignes,
        manques,
        facultatif: !ereporting_obligatoire(vendeur, periode.au, regles)?,
        obligatoire_le: Some(date_ereporting(vendeur, periode.au, regles)?),
    })
}

/// Encaissement à transmettre en statut « encaissée » : facture B2B française dont le paiement
/// serait déclarable (services, hors débits et autoliquidation).
pub fn encaissement_a_transmettre(fige: &DocumentFige, regles: &Regles) -> Result<bool, Error> {
    Ok(
        flux(&fige.client, fige.document.type_document) == Flux::FacturationElectronique
            && paiement_a_declarer(fige, regles)?.is_some(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periode_calendaire_de_2_mois_et_d_un_mois() {
        let j = |m, d| NaiveDate::from_ymd_opt(2027, m, d).unwrap();
        assert_eq!(
            periode_calendaire(j(4, 15), 2),
            Periode {
                du: j(3, 1),
                au: j(4, 30)
            }
        );
        assert_eq!(
            periode_calendaire(j(12, 31), 2),
            Periode {
                du: j(11, 1),
                au: j(12, 31)
            }
        );
        assert_eq!(
            periode_calendaire(j(2, 10), 1),
            Periode {
                du: j(2, 1),
                au: j(2, 28)
            }
        );
    }
}
