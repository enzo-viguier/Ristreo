//! Mélanges : lots réutilisables de lignes, sections, textes et conditions.
//! Appliquer un Mélange **copie** son contenu : modifier le document ne modifie jamais le Mélange.

use chrono::Days;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Acompte, Document, Ligne, TypeDocument};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Melange {
    /// `Uuid::nil()` tant que le Mélange n'est pas enregistré.
    pub id: Uuid,
    pub nom: String,
    pub lignes: Vec<Ligne>,
    pub conditions: Option<String>,
    pub acompte: Option<Acompte>,
    pub validite_jours: Option<u32>,
}

impl Melange {
    /// Ajoute le contenu au document (cumul possible). Acompte et validité ne concernent que les devis.
    pub fn appliquer(&self, document: &mut Document) {
        document.lignes.extend(self.lignes.iter().cloned());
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
        m.appliquer(&mut devis);
        m.appliquer(&mut devis);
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

    #[test]
    fn devis_enregistre_comme_melange_aller_retour() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let mut devis = Document::nouveau(TypeDocument::Devis, date, 30);
        melange().appliquer(&mut devis);
        let copie = Melange::depuis_document(&devis, "Entretien bis".into());
        assert_eq!(copie.lignes, devis.lignes);
        assert_eq!(copie.conditions, devis.conditions);
        assert_eq!(copie.acompte, devis.acompte);
        assert_eq!(copie.validite_jours, Some(30));
        assert!(copie.id.is_nil());
    }
}
