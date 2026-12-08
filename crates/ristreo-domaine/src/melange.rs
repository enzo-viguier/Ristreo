//! Mélanges : lots réutilisables de lignes, sections, textes et conditions.
//! Appliquer un Mélange **copie** son contenu : modifier le document ne modifie jamais le Mélange.

use std::collections::BTreeMap;

use chrono::Days;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::expression::{evaluer, variables_citees};
use crate::{Acompte, Document, Error, Ligne, TypeDocument};

/// Variable saisie à l'application d'un Mélange (ex. surface en m²).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    pub nom: String,
    pub libelle: String,
    #[serde(default)]
    pub unite: Option<String>,
    #[serde(default)]
    pub defaut: Option<Decimal>,
}

fn nom_valide(nom: &str) -> bool {
    let mut c = nom.chars();
    c.next().is_some_and(char::is_alphabetic) && c.all(|c| c.is_alphanumeric() || c == '_')
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Melange {
    /// `Uuid::nil()` tant que le Mélange n'est pas enregistré.
    pub id: Uuid,
    pub nom: String,
    pub lignes: Vec<Ligne>,
    pub conditions: Option<String>,
    pub acompte: Option<Acompte>,
    pub validite_jours: Option<u32>,
    #[serde(default)]
    pub variables: Vec<Variable>,
}

impl Melange {
    /// Noms de variables uniques et valides ; chaque formule ne cite que des variables déclarées.
    pub fn verifier(&self) -> Result<(), Error> {
        for (i, v) in self.variables.iter().enumerate() {
            if !nom_valide(&v.nom) {
                return Err(Error::Melange(format!(
                    "nom de variable « {} » invalide : une lettre, puis lettres, chiffres ou _",
                    v.nom
                )));
            }
            if self.variables[..i].iter().any(|w| w.nom == v.nom) {
                return Err(Error::Melange(format!(
                    "la variable « {} » est déclarée deux fois",
                    v.nom
                )));
            }
        }
        // Valeurs factices non nulles : seule la syntaxe et les noms sont vérifiés ici.
        let essai: BTreeMap<String, Decimal> = self
            .variables
            .iter()
            .map(|v| (v.nom.clone(), Decimal::ONE))
            .collect();
        for (i, l) in self.lignes.iter().enumerate() {
            if let Some(f) = &l.formule {
                for nom in variables_citees(f) {
                    if !essai.contains_key(&nom) {
                        return Err(Error::Melange(format!(
                            "ligne {} : la formule cite « {nom} », qui n'est pas une variable du Mélange",
                            i + 1
                        )));
                    }
                }
                if let Err(erreur) = evaluer(f, &essai) {
                    if !matches!(erreur.genre, crate::GenreErreur::DivisionParZero) {
                        return Err(Error::Expression {
                            ligne: i + 1,
                            erreur,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    /// Ajoute le contenu au document (cumul possible), formules évaluées avec `valeurs` :
    /// toutes d'abord, puis le document est modifié (aucune application partielle).
    /// Quantité arrondie à 2 décimales ; le document ne garde que le résultat.
    /// Acompte et validité ne concernent que les devis.
    pub fn appliquer(
        &self,
        document: &mut Document,
        valeurs: &BTreeMap<String, Decimal>,
    ) -> Result<(), Error> {
        let mut lignes = Vec::with_capacity(self.lignes.len());
        for (i, l) in self.lignes.iter().enumerate() {
            let mut copie = l.clone();
            if let Some(f) = copie.formule.take() {
                let q = evaluer(&f, valeurs)
                    .map_err(|erreur| Error::Expression {
                        ligne: i + 1,
                        erreur,
                    })?
                    .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
                if q < Decimal::ZERO {
                    return Err(Error::Melange(format!(
                        "ligne {} : la quantité calculée est négative ({q})",
                        i + 1
                    )));
                }
                copie.quantite = q;
            }
            lignes.push(copie);
        }
        document.lignes.extend(lignes);
        if let Some(conditions) = &self.conditions {
            document.conditions = Some(match document.conditions.take() {
                Some(avant) if !avant.is_empty() => format!("{avant}\n{conditions}"),
                _ => conditions.clone(),
            });
        }
        if document.type_document == TypeDocument::Devis {
            if let Some(acompte) = &self.acompte {
                document.acompte = Some(acompte.clone());
            }
            if let Some(jours) = self.validite_jours {
                document.date_validite = document
                    .date_emission
                    .checked_add_days(Days::new(u64::from(jours)));
            }
        }
        Ok(())
    }

    /// Enregistre le contenu d'un document comme Mélange.
    pub fn depuis_document(document: &Document, nom: String) -> Melange {
        Melange {
            id: Uuid::nil(),
            nom,
            lignes: document.lignes.clone(),
            conditions: document.conditions.clone(),
            acompte: document.acompte.clone(),
            validite_jours: document.date_validite.and_then(|v| {
                u32::try_from(v.signed_duration_since(document.date_emission).num_days()).ok()
            }),
            variables: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::QualificationAcompte;
    use chrono::NaiveDate;
    use rust_decimal_macros::dec;

    fn melange() -> Melange {
        Melange {
            nom: "Entretien".into(),
            lignes: vec![Ligne {
                designation: "Détartrage".into(),
                quantite: dec!(1),
                prix_unitaire_ht: dec!(60),
                ..Ligne::default()
            }],
            conditions: Some("Intervention sous 8 jours".into()),
            acompte: Some(Acompte {
                pourcentage: dec!(30),
                qualification: QualificationAcompte::Acompte,
            }),
            validite_jours: Some(30),
            ..Melange::default()
        }
    }

    #[test]
    fn appliquer_copie_et_cumule() {
        let m = melange();
        let date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let mut devis = Document::nouveau(TypeDocument::Devis, date, 30);
        m.appliquer(&mut devis, &BTreeMap::new()).unwrap();
        m.appliquer(&mut devis, &BTreeMap::new()).unwrap();
        assert_eq!(devis.lignes.len(), 2);
        assert_eq!(
            devis.conditions.as_deref(),
            Some("Intervention sous 8 jours\nIntervention sous 8 jours")
        );
        assert_eq!(devis.date_validite, NaiveDate::from_ymd_opt(2027, 1, 7));
        // Modifier le document ne touche pas le Mélange.
        devis.lignes[0].designation = "Autre".into();
        assert_eq!(m.lignes[0].designation, "Détartrage");
        assert_eq!(
            Melange::depuis_document(&devis, "Copie".into()).validite_jours,
            Some(30)
        );
    }

    fn melange_a_variables() -> Melange {
        let mut m = melange();
        m.variables = vec![Variable {
            nom: "surface".into(),
            libelle: "Surface".into(),
            unite: Some("m²".into()),
            defaut: None,
        }];
        m.lignes[0].formule = Some("surface * 1,1 / 3".into());
        m
    }

    #[test]
    fn melange_a_variables_quantite_arrondie_a_2_decimales() {
        let m = melange_a_variables();
        m.verifier().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let mut devis = Document::nouveau(TypeDocument::Devis, date, 30);
        let valeurs = BTreeMap::from([("surface".to_string(), dec!(10))]);
        m.appliquer(&mut devis, &valeurs).unwrap();
        // 10 × 1,1 / 3 = 3,666… → 3,67 ; le document ne garde que le résultat.
        assert_eq!(devis.lignes[0].quantite, dec!(3.67));
        assert_eq!(devis.lignes[0].formule, None);
    }

    #[test]
    fn melange_a_variables_inchange_apres_modification_du_document() {
        let m = melange_a_variables();
        let date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let mut devis = Document::nouveau(TypeDocument::Devis, date, 30);
        let valeurs = BTreeMap::from([("surface".to_string(), dec!(10))]);
        m.appliquer(&mut devis, &valeurs).unwrap();
        devis.lignes[0].quantite = dec!(99);
        assert_eq!(m.lignes[0].formule.as_deref(), Some("surface * 1,1 / 3"));
        assert_eq!(m.lignes[0].quantite, dec!(1));
    }

    #[test]
    fn melange_erreur_sans_application_partielle() {
        let mut m = melange_a_variables();
        m.lignes.push(Ligne {
            formule: Some("10 / (surface - 10)".into()),
            ..m.lignes[0].clone()
        });
        let date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let mut devis = Document::nouveau(TypeDocument::Devis, date, 30);
        let valeurs = BTreeMap::from([("surface".to_string(), dec!(10))]);
        let e = m.appliquer(&mut devis, &valeurs).unwrap_err();
        assert!(
            e.to_string().starts_with("ligne 2 : division par zéro"),
            "{e}"
        );
        assert!(devis.lignes.is_empty());
        assert_eq!(devis.conditions, None);
        // Valeur manquante : erreur nommée.
        assert!(m.appliquer(&mut devis, &BTreeMap::new()).is_err());
    }

    #[test]
    fn melange_verifie_variables_et_formules() {
        let mut m = melange_a_variables();
        m.lignes[0].formule = Some("surfce * 2".into());
        assert!(m.verifier().unwrap_err().to_string().contains("surfce"));
        m.lignes[0].formule = Some("surface *".into());
        assert!(m.verifier().is_err());
        let mut m = melange_a_variables();
        m.variables.push(m.variables[0].clone());
        assert!(m.verifier().unwrap_err().to_string().contains("deux fois"));
        m.variables[1].nom = "2x".into();
        assert!(m.verifier().is_err());
    }

    #[test]
    fn devis_enregistre_comme_melange_aller_retour() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let mut devis = Document::nouveau(TypeDocument::Devis, date, 30);
        melange().appliquer(&mut devis, &BTreeMap::new()).unwrap();
        let copie = Melange::depuis_document(&devis, "Entretien bis".into());
        assert_eq!(copie.lignes, devis.lignes);
        assert_eq!(copie.conditions, devis.conditions);
        assert_eq!(copie.acompte, devis.acompte);
        assert_eq!(copie.validite_jours, Some(30));
        assert!(copie.id.is_nil());
    }
}
