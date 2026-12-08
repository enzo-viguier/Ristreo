//! Calcul des totaux d'une facture (FACTURE §16).

use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

/// Nature de l'opération d'une ligne (F-48).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nature {
    Bien,
    Service,
}

/// Ligne d'un document. `taux_tva` en pourcentage (20 pour 20 %) ; `None` : pas de TVA
/// (franchise, exonération, autoliquidation).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ligne {
    pub designation: String,
    pub quantite: Decimal,
    pub unite: String,
    pub prix_unitaire_ht: Decimal,
    pub taux_tva: Option<Decimal>,
    pub nature: Nature,
}

impl Ligne {
    /// Montant HT de la ligne, arrondi à 2 décimales (EN 16931 : montants à 2 décimales).
    pub fn montant_ht(&self) -> Decimal {
        arrondir(self.quantite * self.prix_unitaire_ht)
    }
}

/// Base HT et TVA pour un taux (F-46).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TotalTaux {
    pub taux_tva: Option<Decimal>,
    pub base_ht: Decimal,
    pub tva: Decimal,
}

/// Totaux d'un document (F-46, F-47).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Totaux {
    /// Ventilation par taux, triée par taux croissant (`None` en premier).
    pub par_taux: Vec<TotalTaux>,
    pub total_ht: Decimal,
    pub total_tva: Decimal,
    pub total_ttc: Decimal,
}

/// FACTURE §16 : TVA calculée par taux sur la base HT totale, arrondie à 2 décimales ;
/// jamais en sommant des TVA de lignes arrondies.
pub fn calculer_totaux(lignes: &[Ligne]) -> Totaux {
    let mut par_taux: Vec<TotalTaux> = Vec::new();
    for ligne in lignes {
        let montant = ligne.montant_ht();
        match par_taux.iter_mut().find(|t| t.taux_tva == ligne.taux_tva) {
            Some(t) => t.base_ht += montant,
            None => par_taux.push(TotalTaux {
                taux_tva: ligne.taux_tva,
                base_ht: montant,
                tva: Decimal::ZERO,
            }),
        }
    }
    par_taux.sort_by_key(|t| t.taux_tva);
    for t in &mut par_taux {
        t.tva = t.taux_tva.map_or(Decimal::ZERO, |taux| {
            arrondir(t.base_ht * taux / Decimal::ONE_HUNDRED)
        });
    }
    let total_ht: Decimal = par_taux.iter().map(|t| t.base_ht).sum();
    let total_tva: Decimal = par_taux.iter().map(|t| t.tva).sum();
    Totaux {
        par_taux,
        total_ht,
        total_tva,
        total_ttc: total_ht + total_tva,
    }
}

/// Arrondi commercial à 2 décimales (demi éloigné de zéro).
fn arrondir(montant: Decimal) -> Decimal {
    montant.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn ligne(quantite: Decimal, prix: Decimal, taux: Option<Decimal>) -> Ligne {
        Ligne {
            designation: "Prestation".into(),
            quantite,
            unite: "h".into(),
            prix_unitaire_ht: prix,
            taux_tva: taux,
            nature: Nature::Service,
        }
    }

    #[test]
    fn f46_tva_calculee_par_taux_sur_base_totale() {
        let totaux = calculer_totaux(&[
            ligne(dec!(2), dec!(100), Some(dec!(20))),
            ligne(dec!(1), dec!(50), Some(dec!(10))),
            ligne(dec!(3), dec!(10.10), Some(dec!(20))),
        ]);
        assert_eq!(
            totaux.par_taux,
            vec![
                TotalTaux {
                    taux_tva: Some(dec!(10)),
                    base_ht: dec!(50.00),
                    tva: dec!(5.00)
                },
                TotalTaux {
                    taux_tva: Some(dec!(20)),
                    base_ht: dec!(230.30),
                    tva: dec!(46.06)
                },
            ]
        );
        assert_eq!(totaux.total_tva, dec!(51.06));
    }

    #[test]
    fn f47_total_ttc_egal_bases_plus_tva() {
        let totaux = calculer_totaux(&[
            ligne(dec!(1.5), dec!(33.33), Some(dec!(20))),
            ligne(dec!(1), dec!(80), None),
        ]);
        // 1,5 × 33,33 = 49,995 → 50,00 HT.
        assert_eq!(totaux.total_ht, dec!(130.00));
        let bases: Decimal = totaux.par_taux.iter().map(|t| t.base_ht).sum();
        let tva: Decimal = totaux.par_taux.iter().map(|t| t.tva).sum();
        assert_eq!(totaux.total_ttc, bases + tva);
        assert_eq!(totaux.total_ttc, dec!(140.00));
    }

    #[test]
    fn f46_somme_des_tva_de_lignes_arrondies_differe() {
        // Trois lignes à 0,05 € HT à 10 % : 3 × arrondi(0,005) = 0,03 €, mais arrondi(0,15 × 10 %) = 0,02 €.
        let lignes = vec![ligne(dec!(1), dec!(0.05), Some(dec!(10))); 3];
        let somme_lignes: Decimal = lignes
            .iter()
            .map(|l| arrondir(l.montant_ht() * dec!(0.10)))
            .sum();
        assert_eq!(somme_lignes, dec!(0.03));
        assert_eq!(calculer_totaux(&lignes).total_tva, dec!(0.02));
    }

    #[test]
    fn f46_sans_tva_regroupe_les_lignes_sans_taux() {
        let totaux = calculer_totaux(&[
            ligne(dec!(1), dec!(10), None),
            ligne(dec!(2), dec!(5), None),
        ]);
        assert_eq!(
            totaux.par_taux,
            vec![TotalTaux {
                taux_tva: None,
                base_ht: dec!(20),
                tva: dec!(0)
            }]
        );
        assert_eq!(totaux.total_ttc, dec!(20));
    }
}
