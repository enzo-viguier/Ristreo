//! Fichier clients (FACTURE §2.3, DEVIS §3.3).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Adresse;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeClient {
    #[default]
    Professionnel,
    Particulier,
    Public,
    Association,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageAdresse {
    #[default]
    Facturation,
    Livraison,
    /// Lieu d'exécution des travaux ou de la prestation (D-32).
    Execution,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AdresseClient {
    pub usage: UsageAdresse,
    pub adresse: Adresse,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Client {
    /// `Uuid::nil()` tant que le client n'est pas enregistré.
    pub id: Uuid,
    pub type_client: TypeClient,
    pub nom: String,
    pub siren: Option<String>,
    pub num_tva: Option<String>,
    pub adresses: Vec<AdresseClient>,
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub notes: Option<String>,
    /// Adresse de facturation électronique (annuaire) ; exigée en Factur-X (BR-FR-12, J2).
    pub adresse_electronique: Option<String>,
}

impl Client {
    /// Client professionnel au sens des règles de règlement (F-50 à F-53) : tout sauf le particulier.
    /// Secteur public et associations sont traités en professionnels (`[C]`).
    pub fn est_professionnel(&self) -> bool {
        self.type_client != TypeClient::Particulier
    }

    /// Adresse de facturation, à défaut la première adresse saisie.
    pub fn adresse_facturation(&self) -> Option<&Adresse> {
        self.adresses
            .iter()
            .find(|a| a.usage == UsageAdresse::Facturation)
            .or(self.adresses.first())
            .map(|a| &a.adresse)
    }

    pub fn adresse(&self, usage: UsageAdresse) -> Option<&Adresse> {
        self.adresses
            .iter()
            .find(|a| a.usage == usage)
            .map(|a| &a.adresse)
    }

    /// Complète les champs vides avec ceux d'`autre` et ajoute les adresses d'un usage absent ;
    /// ne remplace jamais une valeur déjà saisie (import CSV, « Compléter la fiche existante »).
    pub fn completer(&mut self, autre: &Client) {
        let vide = |c: &Option<String>| c.as_deref().is_none_or(|v| v.trim().is_empty());
        for (champ, valeur) in [
            (&mut self.siren, &autre.siren),
            (&mut self.num_tva, &autre.num_tva),
            (&mut self.email, &autre.email),
            (&mut self.telephone, &autre.telephone),
            (&mut self.notes, &autre.notes),
            (&mut self.adresse_electronique, &autre.adresse_electronique),
        ] {
            if vide(champ) && !vide(valeur) {
                champ.clone_from(valeur);
            }
        }
        for a in &autre.adresses {
            if !self.adresses.iter().any(|b| b.usage == a.usage) {
                self.adresses.push(a.clone());
            }
        }
    }

    /// Pays de l'adresse de facturation (France si aucune adresse).
    pub fn pays(&self) -> &str {
        self.adresse_facturation().map_or("FR", |a| a.pays.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_completer_ne_remplace_aucun_champ_rempli() {
        let mut c = Client {
            nom: "A".into(),
            email: Some("a@exemple.fr".into()),
            telephone: Some(" ".into()),
            ..Client::default()
        };
        let autre = Client {
            nom: "B".into(),
            email: Some("b@exemple.fr".into()),
            telephone: Some("0102030405".into()),
            siren: Some("123456789".into()),
            adresses: vec![AdresseClient::default()],
            ..Client::default()
        };
        c.completer(&autre);
        assert_eq!(c.nom, "A");
        assert_eq!(c.email.as_deref(), Some("a@exemple.fr"));
        assert_eq!(c.telephone.as_deref(), Some("0102030405"));
        assert_eq!(c.siren.as_deref(), Some("123456789"));
        assert_eq!(c.adresses.len(), 1);
        c.completer(&autre);
        assert_eq!(c.adresses.len(), 1);
    }
}
