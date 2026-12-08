//! Suivi de la franchise en base (FACTURE §4.1) : chiffre d'affaires de l'année civile par
//! nature, seuils datés, alerte à l'approche et blocage au dépassement du seuil majoré.
//!
//! Base du cumul : factures et avoirs validés, HT, par date d'émission (`[C]` : le chiffre
//! d'affaires de la franchise pourrait s'entendre des encaissements).

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::facturation::bases;
use crate::{Anomalie, Document, DocumentFige, Entreprise, Nature, Regles, TypeDocument, format};

/// Chiffre d'affaires HT de l'année, avoirs déduits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct CumulAnnuel {
    pub biens: Decimal,
    pub services: Decimal,
}

impl CumulAnnuel {
    /// Ajoute une facture (ou retranche un avoir).
    pub fn ajouter(&mut self, document: &Document) {
        let signe = if document.type_document == TypeDocument::Avoir {
            Decimal::NEGATIVE_ONE
        } else {
            Decimal::ONE
        };
        for b in bases(&document.lignes, document.remise_globale.as_ref()) {
            match b.nature {
                Nature::Bien => self.biens += signe * b.base_ht,
                Nature::Service => self.services += signe * b.base_ht,
            }
        }
    }

    /// Cumul des factures et avoirs validés de l'année de `date`.
    pub fn depuis<'a>(figes: impl IntoIterator<Item = &'a DocumentFige>, date: NaiveDate) -> Self {
        let mut cumul = CumulAnnuel::default();
        for f in figes {
            let d = &f.document;
            if d.type_document.est_facturation() && d.date_emission.year() == date.year() {
                cumul.ajouter(d);
            }
        }
        cumul
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatSeuil {
    Sous,
    Approche,
    /// TVA due au 1er janvier suivant.
    BaseDepassee,
    /// TVA due dès l'opération qui franchit le seuil.
    MajoreDepasse,
    /// Seuils absents des règles à cette date : à ajouter dans l'écran Règles.
    SeuilInconnu,
}

/// Situation d'une nature d'activité face à ses seuils.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Jauge {
    pub nature: Nature,
    /// Montant comparé aux seuils (activité mixte : total pour les biens, `[C]`).
    pub montant: Decimal,
    pub seuil_base: Option<Decimal>,
    pub seuil_majore: Option<Decimal>,
    pub etat: EtatSeuil,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuiviFranchise {
    pub annee: i32,
    pub cumul: CumulAnnuel,
    pub jauges: Vec<Jauge>,
}

/// Message d'alerte d'une règle datée ; l'erreur (règle absente) devient le message.
fn message_alerte(
    regles: &Regles,
    cle: &str,
    date: NaiveDate,
    variables: &[(&str, &str)],
) -> String {
    regles
        .gabarit(cle, date, variables)
        .map_or_else(|e| e.to_string(), |(texte, _)| texte)
}

fn cle(nature: Nature) -> &'static str {
    match nature {
        Nature::Bien => "biens",
        Nature::Service => "services",
    }
}

fn jauge(nature: Nature, montant: Decimal, date: NaiveDate, regles: &Regles) -> Jauge {
    let base = regles
        .decimal(&format!("franchise.seuil_base.{}", cle(nature)), date)
        .ok();
    let majore = regles
        .decimal(&format!("franchise.seuil_majore.{}", cle(nature)), date)
        .ok();
    let alerte = regles
        .decimal("franchise.alerte_pourcentage", date)
        .unwrap_or(Decimal::ONE_HUNDRED);
    let libelle = match nature {
        Nature::Bien => "Ventes de biens",
        Nature::Service => "Prestations de services",
    };
    let (etat, message) = match (base, majore) {
        (Some(_), Some(majore)) if montant > majore => (
            EtatSeuil::MajoreDepasse,
            message_alerte(
                regles,
                "alerte.franchise.majore_depasse",
                date,
                &[("nature", libelle), ("seuil", &format::euros(majore))],
            ),
        ),
        (Some(base), Some(_)) if montant > base => {
            // Année d'effet lue dans les règles (FACTURE §4.1 : 1er janvier suivant).
            let annee = regles
                .entier("franchise.seuil_base.report_annees", date)
                .map(|n| (date.year() + i32::try_from(n).unwrap_or(1)).to_string())
                .unwrap_or_else(|_| "suivant".into());
            (
                EtatSeuil::BaseDepassee,
                message_alerte(
                    regles,
                    "alerte.franchise.base_depassee",
                    date,
                    &[
                        ("nature", libelle),
                        ("seuil", &format::euros(base)),
                        ("annee", &annee),
                    ],
                ),
            )
        }
        (Some(base), Some(_)) if montant * Decimal::ONE_HUNDRED > base * alerte => (
            EtatSeuil::Approche,
            format!(
                "{libelle} : {} sur {} ; le seuil approche.",
                format::euros(montant),
                format::euros(base)
            ),
        ),
        (Some(base), Some(_)) => (
            EtatSeuil::Sous,
            format!(
                "{libelle} : {} sur {}.",
                format::euros(montant),
                format::euros(base)
            ),
        ),
        _ => (
            EtatSeuil::SeuilInconnu,
            format!(
                "{libelle} : seuil {} non renseigné. Ajoutez « franchise.seuil_base.{} » et « franchise.seuil_majore.{} » dans l'écran Règles dès leur publication.",
                date.year(),
                cle(nature),
                cle(nature)
            ),
        ),
    };
    Jauge {
        nature,
        montant,
        seuil_base: base,
        seuil_majore: majore,
        etat,
        message,
    }
}

/// Jauges biens et services au `date`. Activité mixte (`[C]`, règle
/// `franchise.mixte.total_sur_seuil_biens`) : le total est comparé aux seuils des biens.
pub fn suivi_franchise(cumul: CumulAnnuel, date: NaiveDate, regles: &Regles) -> SuiviFranchise {
    let mixte_total = regles
        .oui("franchise.mixte.total_sur_seuil_biens", date)
        .unwrap_or(false);
    let biens = if mixte_total {
        cumul.biens + cumul.services
    } else {
        cumul.biens
    };
    SuiviFranchise {
        annee: date.year(),
        cumul,
        jauges: vec![
            jauge(Nature::Bien, biens, date, regles),
            jauge(Nature::Service, cumul.services, date, regles),
        ],
    }
}

/// Contrôle bloquant (FACTURE §4.1, §18 « seuil majoré dépassé ») : une facture en franchise
/// qui fait franchir un seuil majoré ne peut pas être émise sans TVA. `cumul` : avant ce document.
pub fn controler_franchise(
    entreprise: &Entreprise,
    document: &Document,
    cumul: CumulAnnuel,
    regles: &Regles,
) -> Vec<Anomalie> {
    let date = document.date_emission;
    if document.type_document != TypeDocument::Facture || !entreprise.en_franchise_au(date) {
        return Vec::new();
    }
    let mut apres = cumul;
    apres.ajouter(document);
    suivi_franchise(apres, date, regles)
        .jauges
        .into_iter()
        .filter(|j| j.etat == EtatSeuil::MajoreDepasse)
        .map(|j| Anomalie {
            id: "FACTURE §4.1".into(),
            message: format!(
                "{} Cette facture doit porter la TVA : ajoutez au Profil un régime redevable à compter du {}, puis validez-la.",
                j.message,
                format::date(date)
            ),
        })
        .collect()
}
