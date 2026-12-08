//! Lignes d'un devis, d'une facture ou d'un Mélange (F-40 à F-45, D-40 à D-46).

use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

use crate::Article;

/// Article chiffré, titre de section ou texte libre (ces deux derniers sans montant).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreLigne {
    #[default]
    Article,
    Section,
    Texte,
}

/// Nature de l'opération d'une ligne (F-48).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nature {
    Bien,
    #[default]
    Service,
}

/// Main-d'œuvre et fournitures distinguées en travaux (D-44, F-40).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategorieTravaux {
    MainOeuvre,
    Fournitures,
}

/// Ligne d'un document. `taux_tva` en pourcentage (20 pour 20 %) ; `None` : pas de TVA
/// (franchise, exonération, autoliquidation).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ligne {
    #[serde(default)]
    pub genre: GenreLigne,
    pub designation: String,
    #[serde(default)]
    pub description: Option<String>,
    pub quantite: Decimal,
    pub unite: String,
    /// Code d'unité UN/ECE Rec. 20 (BT-130), repris de l'unité de la Carte.
    #[serde(default)]
    pub code_unite: String,
    pub prix_unitaire_ht: Decimal,
    pub taux_tva: Option<Decimal>,
    pub nature: Nature,
    /// Remise de ligne en pourcentage (F-44, D-46).
    #[serde(default)]
    pub remise_pct: Option<Decimal>,
    #[serde(default)]
    pub categorie_travaux: Option<CategorieTravaux>,
    /// Bien couvert par la garantie légale de conformité (FACTURE §6).
    #[serde(default)]
    pub garantie_conformite: bool,
    /// Ligne de déduction : numéro de la facture déduite (situation, solde, FACTURE §7).
    #[serde(default)]
    pub reference: Option<String>,
    /// Option d'un devis : hors du total, facturée seulement si le client la retient (J3).
    #[serde(default)]
    pub optionnelle: bool,
    /// Formule de quantité d'une ligne de Mélange (ex. `surface * 1,1`) ; jamais dans un document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formule: Option<String>,
}

impl Ligne {
    pub fn est_article(&self) -> bool {
        self.genre == GenreLigne::Article
    }

    /// Montant HT de la ligne, remise déduite, arrondi à 2 décimales ; zéro hors article.
    pub fn montant_ht(&self) -> Decimal {
        if !self.est_article() {
            return Decimal::ZERO;
        }
        let brut = self.quantite * self.prix_unitaire_ht;
        let remise = self
            .remise_pct
            .map_or(Decimal::ZERO, |r| brut * r / Decimal::ONE_HUNDRED);
        arrondir(brut - remise)
    }

    /// Copie d'un article de la Carte (la ligne ne garde aucun lien avec l'article).
    pub fn depuis_article(article: &Article, quantite: Decimal) -> Ligne {
        Ligne {
            genre: GenreLigne::Article,
            designation: article.designation.clone(),
            description: article.description.clone(),
            quantite,
            unite: article.unite.clone(),
            code_unite: article.code_unite.clone(),
            prix_unitaire_ht: article.prix_unitaire_ht,
            taux_tva: article.taux_tva,
            nature: article.nature,
            remise_pct: None,
            categorie_travaux: article.categorie_travaux,
            garantie_conformite: article.garantie_conformite,
            reference: None,
            optionnelle: false,
            formule: None,
        }
    }
}

/// Arrondi commercial à 2 décimales (demi éloigné de zéro).
/// La stratégie n'est pas fixée par `docs/rules` (FACTURE §16, `[C]`) : documentée ici, à confirmer.
pub(crate) fn arrondir(montant: Decimal) -> Decimal {
    montant.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn f44_remise_de_ligne_deduite_du_montant_ht() {
        let ligne = Ligne {
            quantite: dec!(3),
            prix_unitaire_ht: dec!(33.33),
            remise_pct: Some(dec!(10)),
            ..Ligne::default()
        };
        // 99,99 − 9,999 = 89,991 → 89,99.
        assert_eq!(ligne.montant_ht(), dec!(89.99));
    }

    #[test]
    fn section_et_texte_sans_montant() {
        let section = Ligne {
            genre: GenreLigne::Section,
            quantite: dec!(1),
            prix_unitaire_ht: dec!(100),
            ..Ligne::default()
        };
        assert_eq!(section.montant_ht(), Decimal::ZERO);
    }
}
