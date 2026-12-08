//! Calcul des totaux d'une facture (FACTURE §16).

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::Ligne;
use crate::ligne::arrondir;

/// Remise globale (F-44, D-46), ventilée au prorata des bases de TVA.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Remise {
    Pourcentage(Decimal),
    Montant(Decimal),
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
    /// Ventilation par taux, triée par taux croissant (`None` en premier), remise globale déduite.
    pub par_taux: Vec<TotalTaux>,
    /// Somme des montants HT des lignes, avant remise globale.
    pub total_lignes_ht: Decimal,
    /// Remise globale totale (somme des parts ventilées sur chaque base).
    pub remise_globale: Decimal,
    pub total_ht: Decimal,
    pub total_tva: Decimal,
    pub total_ttc: Decimal,
}

/// FACTURE §16 : TVA calculée par taux sur la base HT totale, arrondie à 2 décimales ;
/// jamais en sommant des TVA de lignes arrondies. La remise globale est ventilée au prorata
/// des bases. `sans_tva` (franchise, exonération, autoliquidation) : aucun taux appliqué.
pub fn calculer_totaux(lignes: &[Ligne], remise: Option<&Remise>, sans_tva: bool) -> Totaux {
    // Bases remisables : hors lignes de déduction (une remise ne porte jamais sur un acompte déduit).
    let mut par_taux: Vec<(TotalTaux, Decimal)> = Vec::new();
    for ligne in lignes.iter().filter(|l| l.est_article() && !l.optionnelle) {
        let taux = if sans_tva { None } else { ligne.taux_tva };
        let montant = ligne.montant_ht();
        let remisable = if ligne.reference.is_some() {
            Decimal::ZERO
        } else {
            montant
        };
        match par_taux.iter_mut().find(|(t, _)| t.taux_tva == taux) {
            Some((t, r)) => {
                t.base_ht += montant;
                *r += remisable;
            }
            None => par_taux.push((
                TotalTaux {
                    taux_tva: taux,
                    base_ht: montant,
                    tva: Decimal::ZERO,
                },
                remisable,
            )),
        }
    }
    par_taux.sort_by_key(|(t, _)| t.taux_tva);
    let remisables: Vec<Decimal> = par_taux.iter().map(|(_, r)| *r).collect();
    let mut par_taux: Vec<TotalTaux> = par_taux.into_iter().map(|(t, _)| t).collect();
    let total_lignes_ht: Decimal = par_taux.iter().map(|t| t.base_ht).sum();
    let parts = ventiler(&remisables, remise);
    for (t, part) in par_taux.iter_mut().zip(&parts) {
        t.base_ht -= part;
        t.tva = t.taux_tva.map_or(Decimal::ZERO, |taux| {
            arrondir(t.base_ht * taux / Decimal::ONE_HUNDRED)
        });
    }
    let total_ht: Decimal = par_taux.iter().map(|t| t.base_ht).sum();
    let total_tva: Decimal = par_taux.iter().map(|t| t.tva).sum();
    Totaux {
        par_taux,
        total_lignes_ht,
        remise_globale: parts.iter().sum(),
        total_ht,
        total_tva,
        total_ttc: total_ht + total_tva,
    }
}

/// Part de la remise globale sur chaque base remisable : au prorata, arrondie ; la dernière
/// base reçoit le reste pour que la somme des parts égale exactement une remise en montant.
pub(crate) fn ventiler(bases: &[Decimal], remise: Option<&Remise>) -> Vec<Decimal> {
    let zero = vec![Decimal::ZERO; bases.len()];
    let total: Decimal = bases.iter().sum();
    if total <= Decimal::ZERO {
        return zero;
    }
    match remise {
        None => zero,
        Some(Remise::Pourcentage(p)) => bases
            .iter()
            .map(|b| arrondir(*b * *p / Decimal::ONE_HUNDRED))
            .collect(),
        Some(Remise::Montant(m)) => {
            let montant = arrondir((*m).clamp(Decimal::ZERO, total));
            let mut parts: Vec<Decimal> = bases
                .iter()
                .map(|b| arrondir(montant * *b / total))
                .collect();
            if parts.pop().is_some() {
                let deja: Decimal = parts.iter().sum();
                parts.push(montant - deja);
            }
            parts
        }
    }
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
            ..Ligne::default()
        }
    }

    #[test]
    fn f46_tva_calculee_par_taux_sur_base_totale() {
        let totaux = calculer_totaux(
            &[
                ligne(dec!(2), dec!(100), Some(dec!(20))),
                ligne(dec!(1), dec!(50), Some(dec!(10))),
                ligne(dec!(3), dec!(10.10), Some(dec!(20))),
            ],
            None,
            false,
        );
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
        let totaux = calculer_totaux(
            &[
                ligne(dec!(1.5), dec!(33.33), Some(dec!(20))),
                ligne(dec!(1), dec!(80), None),
            ],
            None,
            false,
        );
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
        assert_eq!(calculer_totaux(&lignes, None, false).total_tva, dec!(0.02));
    }

    #[test]
    fn f46_sans_tva_regroupe_les_lignes_sans_taux() {
        let totaux = calculer_totaux(
            &[
                ligne(dec!(1), dec!(10), None),
                ligne(dec!(2), dec!(5), None),
            ],
            None,
            false,
        );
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

    #[test]
    fn f44_remise_globale_en_pourcentage_par_base() {
        let lignes = [
            ligne(dec!(1), dec!(100), Some(dec!(20))),
            ligne(dec!(1), dec!(50), Some(dec!(10))),
        ];
        let t = calculer_totaux(&lignes, Some(&Remise::Pourcentage(dec!(10))), false);
        assert_eq!(t.total_lignes_ht, dec!(150));
        assert_eq!(t.remise_globale, dec!(15.00));
        assert_eq!(t.total_ht, dec!(135.00));
        // 10 % : base 45 → 4,50 ; 20 % : base 90 → 18,00.
        assert_eq!(t.total_tva, dec!(22.50));
        assert_eq!(t.total_ttc, dec!(157.50));
    }

    #[test]
    fn f44_remise_globale_en_montant_ventilee_au_prorata() {
        let lignes = [
            ligne(dec!(1), dec!(200), Some(dec!(20))),
            ligne(dec!(1), dec!(100), Some(dec!(10))),
        ];
        let t = calculer_totaux(&lignes, Some(&Remise::Montant(dec!(10))), false);
        // 10 € répartis 1/3 (10 %) et 2/3 (20 %) : 3,33 puis le reste 6,67.
        assert_eq!(t.par_taux[0].base_ht, dec!(96.67));
        assert_eq!(t.par_taux[1].base_ht, dec!(193.33));
        assert_eq!(t.remise_globale, dec!(10.00));
        assert_eq!(t.total_ht, dec!(290.00));
    }

    #[test]
    fn remise_en_montant_plafonnee_au_total() {
        let t = calculer_totaux(
            &[ligne(dec!(1), dec!(50), Some(dec!(20)))],
            Some(&Remise::Montant(dec!(80))),
            false,
        );
        assert_eq!(t.total_ht, dec!(0));
    }

    #[test]
    fn sans_tva_aucun_taux_applique() {
        let t = calculer_totaux(&[ligne(dec!(2), dec!(50), Some(dec!(20)))], None, true);
        assert_eq!(t.par_taux[0].taux_tva, None);
        assert_eq!(t.total_tva, dec!(0));
        assert_eq!(t.total_ttc, dec!(100));
    }
}
