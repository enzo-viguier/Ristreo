//! Devis et factures, du brouillon à l'émission (DEVIS §9, FACTURE §7).

use chrono::{Datelike, Days, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Adresse, Client, Error, Ligne, Remise};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeDocument {
    Devis,
    #[default]
    Facture,
    /// Avoir (FACTURE §7) : montants positifs, lié à une facture validée.
    Avoir,
}

impl TypeDocument {
    /// Code de la série de numérotation (FACTURE §8, D-02) : séries distinctes.
    pub fn code_serie(self) -> &'static str {
        match self {
            Self::Devis => "D",
            Self::Facture => "F",
            Self::Avoir => "A",
        }
    }

    /// Facture ou avoir : pièce comptable validée, Factur-X, immuable.
    pub fn est_facturation(self) -> bool {
        matches!(self, Self::Facture | Self::Avoir)
    }
}

/// Nature d'une facture (FACTURE §7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureFacture {
    #[default]
    Normale,
    Acompte,
    /// Situation de travaux : avancement cumulé, factures précédentes déduites.
    Situation,
    /// Solde : montant total, acomptes et situations déduits.
    Solde,
}

/// Référence figée à un autre document : numéro et date la rendent « spécifique et non
/// équivoque » (FACTURE §7) ; l'identifiant sert aux liens en base.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reference {
    pub id: Uuid,
    pub numero: String,
    pub date: NaiveDate,
    pub total_ttc: Decimal,
}

/// Statuts J1. « Expiré » n'est pas stocké : il se déduit de la date de validité.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Statut {
    #[default]
    Brouillon,
    /// Devis envoyé : numéroté et verrouillé.
    Envoye,
    Accepte,
    Refuse,
    /// Facture validée : numérotée, figée, immuable.
    Validee,
    /// Facture marquée payée (sans enregistrement d'encaissement).
    Payee,
}

impl Statut {
    pub fn code(self) -> &'static str {
        match self {
            Self::Brouillon => "brouillon",
            Self::Envoye => "envoye",
            Self::Accepte => "accepte",
            Self::Refuse => "refuse",
            Self::Validee => "validee",
            Self::Payee => "payee",
        }
    }

    pub fn depuis_code(code: &str) -> Option<Self> {
        [
            Self::Brouillon,
            Self::Envoye,
            Self::Accepte,
            Self::Refuse,
            Self::Validee,
            Self::Payee,
        ]
        .into_iter()
        .find(|s| s.code() == code)
    }

    /// Changements de statut posés à la main après émission (DEVIS §9, FACTURE §7).
    /// L'émission elle-même (brouillon → envoyé / validée) passe par la numérotation.
    pub fn transition_manuelle_permise(self, vers: Statut) -> bool {
        matches!(
            (self, vers),
            (Self::Envoye, Self::Accepte)
                | (Self::Envoye, Self::Refuse)
                | (Self::Validee, Self::Payee)
        )
    }
}

/// Acompte ou arrhes : la qualification est imposée dès qu'un montant est demandé (D-52).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualificationAcompte {
    Acompte,
    Arrhes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Acompte {
    /// Pourcentage du total TTC.
    pub pourcentage: Decimal,
    pub qualification: QualificationAcompte,
}

/// Motif d'absence de TVA choisi pour le document (FACTURE §5).
/// La franchise en base n'en fait pas partie : elle se déduit du profil à la date d'émission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotifTva {
    Autoliquidation,
    /// Sous-traitance BTP, sous-traitant redevable (CGI 283, 2 nonies).
    AutoliquidationBtp,
    LivraisonIntracommunautaire,
    Exportation,
    ServiceUe,
    ServiceHorsUe,
}

impl MotifTva {
    /// Suffixe des clés de règles (`mention.tva.<cle>`, `tva.<cle>.categorie`…).
    pub fn cle(self) -> &'static str {
        match self {
            Self::Autoliquidation => "autoliquidation",
            Self::AutoliquidationBtp => "autoliquidation_btp",
            Self::LivraisonIntracommunautaire => "livraison_ue",
            Self::Exportation => "export",
            Self::ServiceUe => "service_ue",
            Self::ServiceHorsUe => "service_hors_ue",
        }
    }

    /// N° de TVA du client et du vendeur exigés (F-31, FACTURE §5).
    pub fn exige_tva_des_deux_parties(self) -> bool {
        matches!(
            self,
            Self::Autoliquidation
                | Self::AutoliquidationBtp
                | Self::LivraisonIntracommunautaire
                | Self::ServiceUe
        )
    }
}

/// Brouillon ou document émis. Les champs « devis » sont ignorés pour une facture et inversement.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Document {
    /// `Uuid::nil()` tant que le document n'est pas enregistré.
    pub id: Uuid,
    pub type_document: TypeDocument,
    /// Attribué uniquement à l'émission (FACTURE §8).
    pub numero: Option<String>,
    pub statut: Statut,
    pub date_emission: NaiveDate,
    pub client: Option<Client>,
    /// Adresse de livraison (F-33) ou lieu d'exécution (D-32), si différent de la facturation.
    pub adresse_livraison: Option<Adresse>,
    pub lignes: Vec<Ligne>,
    pub remise_globale: Option<Remise>,
    pub motif_tva: Option<MotifTva>,
    /// Conditions et textes libres (issus des Mélanges ou saisis).
    pub conditions: Option<String>,

    // Devis.
    pub date_validite: Option<NaiveDate>,
    /// Date ou délai d'exécution ou de livraison (D-50).
    pub delai_execution: Option<String>,
    /// Modalités et échéances de paiement, moyens acceptés (D-51).
    pub conditions_paiement: Option<String>,
    pub acompte: Option<Acompte>,
    /// Prix du devis TTC ; `None` : devis gratuit (D-05).
    pub prix_devis: Option<Decimal>,
    /// Contrat hors établissement (D-80 à D-83).
    #[serde(default)]
    pub hors_etablissement: bool,
    /// Travaux urgents expressément demandés : pas de droit de rétractation (D-81).
    #[serde(default)]
    pub travaux_urgents: bool,
    /// Modalités d'enlèvement et de gestion des déchets, et leurs coûts (D-70).
    pub dechets: Option<String>,

    // Facture.
    /// Date de la vente ou de fin de prestation, si différente de l'émission (F-03).
    pub date_operation: Option<NaiveDate>,
    pub bon_commande: Option<String>,
    pub delai_paiement_jours: u32,
    /// Délai exprimé « fin de mois » (FACTURE §3).
    #[serde(default)]
    pub fin_de_mois: bool,
    /// Conditions d'escompte ; `None` : « néant » (F-51).
    pub escompte: Option<String>,
    pub devis_origine: Option<Uuid>,
    /// Devis dont celui-ci est une nouvelle version (DEVIS §9).
    pub version_de: Option<Uuid>,

    // J2.
    #[serde(default)]
    pub nature_facture: NatureFacture,
    /// Avoir : facture d'origine (FACTURE §7, §17).
    #[serde(default)]
    pub facture_origine: Option<Reference>,
    /// Situation, solde : factures d'acompte et de situation déduites (FACTURE §7).
    #[serde(default)]
    pub factures_deduites: Vec<Reference>,
    /// Avenant : devis accepté qu'il modifie (DEVIS §9).
    #[serde(default)]
    pub avenant_de: Option<Reference>,
    /// Devis accepté : positions des lignes optionnelles retenues par le client (DEVIS §9).
    /// Jamais dans l'en-tête figé : le stockage le remplit depuis sa propre colonne.
    #[serde(default)]
    pub options_retenues: Vec<usize>,
}

impl Document {
    pub fn nouveau(
        type_document: TypeDocument,
        date_emission: NaiveDate,
        delai_paiement_jours: u32,
    ) -> Self {
        Document {
            type_document,
            date_emission,
            delai_paiement_jours,
            ..Document::default()
        }
    }

    pub fn est_brouillon(&self) -> bool {
        self.statut == Statut::Brouillon
    }

    /// Date à laquelle s'apprécie le régime de TVA : celle de la facture d'origine pour un
    /// avoir (mêmes taux que l'origine, FACTURE §16), sinon la date d'émission.
    pub fn date_regime(&self) -> NaiveDate {
        match (&self.type_document, &self.facture_origine) {
            (TypeDocument::Avoir, Some(origine)) => origine.date,
            _ => self.date_emission,
        }
    }

    /// Titre imprimé (F-05).
    pub fn titre(&self) -> &'static str {
        match (self.type_document, self.nature_facture) {
            (TypeDocument::Devis, _) if self.avenant_de.is_some() => "Avenant",
            (TypeDocument::Devis, _) => "Devis",
            (TypeDocument::Avoir, _) => "Avoir",
            (TypeDocument::Facture, NatureFacture::Normale) => "Facture",
            (TypeDocument::Facture, NatureFacture::Acompte) => "Facture d'acompte",
            (TypeDocument::Facture, NatureFacture::Situation) => "Facture de situation",
            (TypeDocument::Facture, NatureFacture::Solde) => "Facture de solde",
        }
    }

    /// Référence figée à ce document émis ; `None` pour un brouillon.
    pub fn reference(&self, total_ttc: Decimal) -> Option<Reference> {
        Some(Reference {
            id: self.id,
            numero: self.numero.clone()?,
            date: self.date_emission,
            total_ttc,
        })
    }

    /// Échéance : émission + délai ; « fin de mois » : dernier jour du mois atteint (`[C]`).
    pub fn date_echeance(&self) -> NaiveDate {
        let date = self
            .date_emission
            .checked_add_days(Days::new(u64::from(self.delai_paiement_jours)))
            .unwrap_or(self.date_emission);
        if self.fin_de_mois {
            dernier_jour_du_mois(date)
        } else {
            date
        }
    }

    /// Devis envoyé dont la date de validité est dépassée.
    pub fn est_expire(&self, aujourdhui: NaiveDate) -> bool {
        self.type_document == TypeDocument::Devis
            && self.statut == Statut::Envoye
            && self.date_validite.is_some_and(|d| aujourdhui > d)
    }

    /// Copie en brouillon sans numéro, datée du jour.
    pub fn dupliquer(&self, aujourdhui: NaiveDate) -> Document {
        let mut copie = self.clone();
        copie.id = Uuid::nil();
        copie.numero = None;
        copie.statut = Statut::Brouillon;
        copie.version_de = None;
        copie.avenant_de = None;
        copie.options_retenues.clear();
        if let Some(validite) = self.date_validite {
            let duree = validite.signed_duration_since(self.date_emission);
            copie.date_validite = aujourdhui.checked_add_signed(duree);
        }
        copie.date_emission = aujourdhui;
        copie
    }

    /// Contrôle des options retenues : chaque position désigne une ligne optionnelle, sans doublon.
    pub fn verifier_options(&self, positions: &[usize]) -> Result<(), Error> {
        for (i, p) in positions.iter().enumerate() {
            if !self.lignes.get(*p).is_some_and(|l| l.optionnelle) {
                return Err(Error::Options(format!(
                    "la ligne {} n'est pas une option de ce devis",
                    p + 1
                )));
            }
            if positions[..i].contains(p) {
                return Err(Error::Options(format!(
                    "l'option {} est citée deux fois",
                    p + 1
                )));
            }
        }
        Ok(())
    }

    /// Lignes à facturer : lignes ordinaires et options retenues, devenues ordinaires.
    pub fn lignes_facturables(&self) -> Vec<Ligne> {
        self.lignes
            .iter()
            .enumerate()
            .filter(|(i, l)| !l.optionnelle || self.options_retenues.contains(i))
            .map(|(_, l)| Ligne {
                optionnelle: false,
                ..l.clone()
            })
            .collect()
    }

    /// Nouvelle version d'un devis envoyé ou accepté, liée à l'original (DEVIS §9).
    pub fn nouvelle_version(&self, aujourdhui: NaiveDate) -> Result<Document, Error> {
        if self.type_document != TypeDocument::Devis || self.est_brouillon() {
            return Err(Error::VersionImpossible);
        }
        let mut version = self.dupliquer(aujourdhui);
        version.version_de = Some(self.id);
        Ok(version)
    }

    /// Facture totale d'un devis accepté : copie des lignes et des conditions.
    pub fn facturer(
        &self,
        aujourdhui: NaiveDate,
        delai_paiement_jours: u32,
    ) -> Result<Document, Error> {
        if self.type_document != TypeDocument::Devis || self.statut != Statut::Accepte {
            return Err(Error::DevisNonAccepte);
        }
        Ok(Document {
            client: self.client.clone(),
            adresse_livraison: self.adresse_livraison.clone(),
            lignes: self.lignes_facturables(),
            remise_globale: self.remise_globale.clone(),
            motif_tva: self.motif_tva,
            conditions: self.conditions.clone(),
            devis_origine: Some(self.id),
            ..Document::nouveau(TypeDocument::Facture, aujourdhui, delai_paiement_jours)
        })
    }

    /// Avoir total d'une facture validée (FACTURE §7) : lignes, client et motif copiés,
    /// référence figée à l'origine. Avoir partiel : retirer ou réduire des lignes du brouillon.
    pub fn avoir(&self, origine: Reference, aujourdhui: NaiveDate) -> Result<Document, Error> {
        if self.type_document != TypeDocument::Facture
            || !matches!(self.statut, Statut::Validee | Statut::Payee)
        {
            return Err(Error::AvoirImpossible);
        }
        Ok(Document {
            client: self.client.clone(),
            adresse_livraison: self.adresse_livraison.clone(),
            lignes: self.lignes.clone(),
            remise_globale: self.remise_globale.clone(),
            motif_tva: self.motif_tva,
            // Avoir d'un solde ou d'une situation : ses lignes de déduction restent justifiées.
            factures_deduites: self.factures_deduites.clone(),
            facture_origine: Some(origine),
            ..Document::nouveau(TypeDocument::Avoir, aujourdhui, 0)
        })
    }

    /// Avenant à un devis accepté (DEVIS §9) : nouveau devis lié, sans lignes (il décrit
    /// les modifications), numéroté dans la série des devis. L'original n'est pas modifié.
    pub fn avenant(&self, origine: Reference, aujourdhui: NaiveDate) -> Result<Document, Error> {
        if self.type_document != TypeDocument::Devis || self.statut != Statut::Accepte {
            return Err(Error::DevisNonAccepte);
        }
        let mut avenant = self.dupliquer(aujourdhui);
        avenant.lignes.clear();
        avenant.acompte = None;
        avenant.remise_globale = None;
        avenant.avenant_de = Some(origine);
        Ok(avenant)
    }
}

fn dernier_jour_du_mois(date: NaiveDate) -> NaiveDate {
    let (annee, mois) = if date.month() == 12 {
        (date.year() + 1, 1)
    } else {
        (date.year(), date.month() + 1)
    };
    NaiveDate::from_ymd_opt(annee, mois, 1)
        .and_then(|d| d.pred_opt())
        .unwrap_or(date)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(a: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, j).unwrap()
    }

    #[test]
    fn f50_echeance_par_defaut_et_fin_de_mois() {
        let mut d = Document::nouveau(TypeDocument::Facture, date(2026, 12, 8), 30);
        assert_eq!(d.date_echeance(), date(2027, 1, 7));
        d.delai_paiement_jours = 45;
        d.fin_de_mois = true;
        assert_eq!(d.date_echeance(), date(2027, 1, 31));
    }

    #[test]
    fn devis_expire_apres_la_date_de_validite() {
        let mut d = Document::nouveau(TypeDocument::Devis, date(2026, 12, 1), 30);
        d.statut = Statut::Envoye;
        d.date_validite = Some(date(2026, 12, 31));
        assert!(!d.est_expire(date(2026, 12, 31)));
        assert!(d.est_expire(date(2027, 1, 1)));
    }

    #[test]
    fn f07_seules_les_transitions_listees_sont_permises() {
        assert!(Statut::Validee.transition_manuelle_permise(Statut::Payee));
        assert!(!Statut::Validee.transition_manuelle_permise(Statut::Brouillon));
        assert!(!Statut::Accepte.transition_manuelle_permise(Statut::Envoye));
        assert!(Statut::Envoye.transition_manuelle_permise(Statut::Refuse));
    }

    #[test]
    fn duplication_sans_numero_en_brouillon() {
        let mut d = Document::nouveau(TypeDocument::Devis, date(2026, 11, 1), 30);
        d.numero = Some("D2026-000001".into());
        d.statut = Statut::Accepte;
        d.date_validite = Some(date(2026, 12, 1));
        let copie = d.dupliquer(date(2026, 12, 8));
        assert_eq!(copie.numero, None);
        assert_eq!(copie.statut, Statut::Brouillon);
        assert_eq!(copie.date_validite, Some(date(2027, 1, 7)));
    }

    #[test]
    fn d09_nouvelle_version_liee_et_facture_depuis_devis_accepte() {
        let mut devis = Document::nouveau(TypeDocument::Devis, date(2026, 11, 1), 30);
        devis.id = Uuid::from_u128(7);
        assert!(devis.nouvelle_version(date(2026, 12, 8)).is_err());
        assert!(devis.facturer(date(2026, 12, 8), 30).is_err());
        devis.statut = Statut::Accepte;
        assert_eq!(
            devis
                .nouvelle_version(date(2026, 12, 8))
                .unwrap()
                .version_de,
            Some(devis.id)
        );
        let facture = devis.facturer(date(2026, 12, 8), 30).unwrap();
        assert_eq!(facture.type_document, TypeDocument::Facture);
        assert_eq!(facture.devis_origine, Some(devis.id));
        assert_eq!(facture.numero, None);
    }
}
