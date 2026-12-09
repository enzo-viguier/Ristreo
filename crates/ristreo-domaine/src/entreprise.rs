//! Profil de l'entreprise émettrice (FACTURE §2.2 et §15, DEVIS §3.2).

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Adresse {
    pub ligne: String,
    pub code_postal: String,
    pub ville: String,
    /// Code pays ISO 3166-1 alpha-2.
    pub pays: String,
}

impl Adresse {
    pub fn est_vide(&self) -> bool {
        self.ligne.trim().is_empty() || self.ville.trim().is_empty()
    }

    /// « 1 rue X, 34000 Montpellier » (pays omis en France).
    pub fn sur_une_ligne(&self) -> String {
        let mut texte = format!("{}, {} {}", self.ligne, self.code_postal, self.ville);
        if self.pays != "FR" && !self.pays.is_empty() {
            texte.push_str(&format!(" ({})", self.pays));
        }
        texte
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormeJuridique {
    #[default]
    MicroEntrepreneur,
    EiReel,
    Eurl,
    Sarl,
    Sas,
    Sasu,
    Sa,
    /// Forme libre, sans contrôle spécifique.
    Autre(String),
}

impl FormeJuridique {
    /// Entreprise individuelle : mention « EI » (F-11, D-11).
    pub fn est_individuelle(&self) -> bool {
        matches!(self, Self::MicroEntrepreneur | Self::EiReel)
    }

    /// Société : forme, capital et RCS (F-13, F-14, D-13, D-14).
    pub fn est_societe(&self) -> bool {
        matches!(
            self,
            Self::Eurl | Self::Sarl | Self::Sas | Self::Sasu | Self::Sa
        )
    }

    /// Sigle imprimé devant le capital (F-14).
    pub fn sigle(&self) -> &str {
        match self {
            Self::MicroEntrepreneur | Self::EiReel => "EI",
            Self::Eurl => "EURL",
            Self::Sarl => "SARL",
            Self::Sas => "SAS",
            Self::Sasu => "SASU",
            Self::Sa => "SA",
            Self::Autre(forme) => forme,
        }
    }
}

/// Régime de TVA, séparé de la forme juridique (DEVIS §4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegimeTva {
    #[default]
    Franchise,
    ReelNormal,
    ReelSimplifie,
}

/// Régime applicable à partir d'une date (historique daté).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeriodeRegime {
    pub regime: RegimeTva,
    pub depuis: NaiveDate,
}

/// Taille de l'entreprise : fixe l'entrée en vigueur des nouvelles mentions (FACTURE §9.2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Taille {
    #[default]
    Micro,
    Pme,
    Eti,
    Ge,
}

/// Assurance professionnelle (F-19, D-21, D-72).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Assurance {
    pub assureur: String,
    pub coordonnees: String,
    pub contrat: String,
    pub zone: String,
}

/// Médiateur de la consommation (D-22, FACTURE §6).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mediateur {
    pub nom: String,
    pub site: String,
}

/// Champ libre imprimé sur les devis et/ou les factures.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChampPersonnalise {
    pub libelle: String,
    pub valeur: String,
    pub sur_devis: bool,
    pub sur_factures: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Entreprise {
    pub denomination: String,
    pub forme: FormeJuridique,
    pub adresse_siege: Adresse,
    /// Adresse de facturation si différente du siège (F-10).
    pub adresse_facturation: Option<Adresse>,
    pub siren: Option<String>,
    pub siret: Option<String>,
    /// « SIRET en cours d'attribution » (FACTURE §14).
    #[serde(default)]
    pub siret_en_cours: bool,
    pub rcs_ville: Option<String>,
    pub capital: Option<Decimal>,
    pub num_tva: Option<String>,
    /// Option pour le paiement de la TVA d'après les débits (F-49).
    #[serde(default)]
    pub option_debits: bool,
    pub taille: Taille,
    /// Historique daté des régimes de TVA.
    pub regimes_tva: Vec<PeriodeRegime>,
    pub telephone: Option<String>,
    pub email: Option<String>,
    pub iban: Option<String>,
    /// Adresse de facturation électronique (annuaire, BT-34) ; exigée en Factur-X (BR-FR-13, J2).
    #[serde(default)]
    pub adresse_electronique: Option<String>,
    pub assurance: Option<Assurance>,
    pub mediateur: Option<Mediateur>,
    /// Bâtiment, dépannage, réparation, entretien (DEVIS §5).
    #[serde(default)]
    pub activite_batiment: bool,
    /// N° d'agrément, ordre, titre professionnel (D-23), texte libre.
    pub profession_reglementee: Option<String>,
    #[serde(default)]
    pub en_liquidation: bool,
    /// Référence aux conditions générales de vente (D-54).
    pub cgv: Option<String>,
    /// Taux horaire de main-d'œuvre TTC (DEVIS §5).
    pub taux_horaire_ttc: Option<Decimal>,
    /// Frais de déplacement (DEVIS §5), texte libre.
    pub frais_deplacement: Option<String>,
    #[serde(default)]
    pub champs_personnalises: Vec<ChampPersonnalise>,
    /// Thème des documents (ADR 0003), figé avec le vendeur à l'émission.
    #[serde(default)]
    pub theme: crate::ReglagesTheme,
    /// Conditions reprises sur chaque nouveau devis, modifiables ensuite devis par devis.
    #[serde(default)]
    pub devis_defaut: DevisDefaut,
}

/// Conditions habituelles d'un devis, copiées à sa création : modifier le devis ne les change pas.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DevisDefaut {
    pub delai_execution: Option<String>,
    pub conditions_paiement: Option<String>,
    /// Prix du devis lui-même (D-05) ; `None` : devis gratuit.
    pub prix_devis: Option<Decimal>,
    pub acompte: Option<crate::Acompte>,
    pub conditions: Option<String>,
}

impl DevisDefaut {
    pub fn appliquer(&self, doc: &mut crate::Document) {
        doc.delai_execution.clone_from(&self.delai_execution);
        doc.conditions_paiement
            .clone_from(&self.conditions_paiement);
        doc.prix_devis = self.prix_devis;
        doc.acompte.clone_from(&self.acompte);
        doc.conditions.clone_from(&self.conditions);
    }
}

impl Entreprise {
    /// Régime de TVA applicable à la date : la période la plus récente commencée à cette date.
    pub fn regime_au(&self, date: NaiveDate) -> Option<RegimeTva> {
        self.regimes_tva
            .iter()
            .filter(|p| p.depuis <= date)
            .max_by_key(|p| p.depuis)
            .map(|p| p.regime)
    }

    pub fn en_franchise_au(&self, date: NaiveDate) -> bool {
        self.regime_au(date) == Some(RegimeTva::Franchise)
    }

    /// Identifiant imprimé : SIRET de préférence, sinon SIREN.
    pub fn identifiant(&self) -> Option<&str> {
        self.siret.as_deref().or(self.siren.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(a: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, j).unwrap()
    }

    #[test]
    fn regime_tva_date_suit_l_historique() {
        let e = Entreprise {
            regimes_tva: vec![
                PeriodeRegime {
                    regime: RegimeTva::Franchise,
                    depuis: date(2024, 1, 1),
                },
                PeriodeRegime {
                    regime: RegimeTva::ReelSimplifie,
                    depuis: date(2027, 1, 1),
                },
            ],
            ..Entreprise::default()
        };
        assert_eq!(e.regime_au(date(2023, 12, 31)), None);
        assert!(e.en_franchise_au(date(2026, 12, 31)));
        assert_eq!(
            e.regime_au(date(2027, 1, 1)),
            Some(RegimeTva::ReelSimplifie)
        );
    }

    #[test]
    fn f11_formes_individuelles_et_societes() {
        assert!(FormeJuridique::MicroEntrepreneur.est_individuelle());
        assert!(FormeJuridique::EiReel.est_individuelle());
        assert!(FormeJuridique::Sas.est_societe());
        assert!(!FormeJuridique::Autre("SCOP".into()).est_societe());
        assert!(!FormeJuridique::Autre("SCOP".into()).est_individuelle());
    }
}
