//! Journal d'audit en ajout seul, empreintes SHA-256 chaînées (FACTURE §10).
//! Chaque écriture se fait dans une transaction `BEGIN IMMEDIATE` ouverte par l'appelant ;
//! `UNIQUE(empreinte_precedente)` interdit deux suites à la même entrée.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{Base, Error, Result};

/// Empreinte précédant la première entrée.
const ORIGINE: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntreeJournal {
    pub id: i64,
    pub horodatage: String,
    pub evenement: String,
    pub document_id: Option<String>,
    pub donnees: String,
    pub empreinte_precedente: String,
    pub empreinte: String,
}

pub(crate) fn sha256_hex(octets: &[u8]) -> String {
    Sha256::digest(octets)
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect()
}

fn empreinte(
    precedente: &str,
    horodatage: &str,
    evenement: &str,
    document_id: Option<&str>,
    donnees: &str,
) -> String {
    let contenu = format!(
        "{precedente}\n{horodatage}\n{evenement}\n{}\n{donnees}",
        document_id.unwrap_or("")
    );
    sha256_hex(contenu.as_bytes())
}

/// Ajoute une entrée chaînée ; renvoie son empreinte.
pub(crate) fn ajouter(
    conn: &Connection,
    horodatage: &str,
    evenement: &str,
    document_id: Option<&str>,
    donnees: &str,
) -> Result<String> {
    let precedente: String = conn
        .query_row(
            "SELECT empreinte FROM journal ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(|| ORIGINE.into());
    let empreinte = empreinte(&precedente, horodatage, evenement, document_id, donnees);
    conn.execute(
        "INSERT INTO journal (horodatage, evenement, document_id, donnees, empreinte_precedente, empreinte)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![horodatage, evenement, document_id, donnees, precedente, empreinte],
    )?;
    Ok(empreinte)
}

impl Base {
    pub fn journal(&self) -> Result<Vec<EntreeJournal>> {
        let mut requete = self.conn.prepare(
            "SELECT id, horodatage, evenement, document_id, donnees, empreinte_precedente, empreinte
             FROM journal ORDER BY id",
        )?;
        let entrees = requete
            .query_map([], |r| {
                Ok(EntreeJournal {
                    id: r.get(0)?,
                    horodatage: r.get(1)?,
                    evenement: r.get(2)?,
                    document_id: r.get(3)?,
                    donnees: r.get(4)?,
                    empreinte_precedente: r.get(5)?,
                    empreinte: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(entrees)
    }

    /// Recalcule la chaîne et vérifie que chaque document émis correspond à son entrée
    /// (empreinte du figé et du PDF stockés). Renvoie le nombre d'entrées vérifiées.
    pub fn verifier_journal(&self) -> Result<usize> {
        let entrees = self.journal()?;
        // Copie d'une base du J1 (avant la migration 0005) : pas de colonne `xml`.
        let a_xml: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM pragma_table_info('document') WHERE name = 'xml')",
            [],
            |r| r.get(0),
        )?;
        let requete = format!(
            "SELECT fige, pdf, {} FROM document WHERE id = ?1 AND empreinte = ?2",
            if a_xml { "xml" } else { "NULL" }
        );
        let mut precedente = ORIGINE.to_string();
        for e in &entrees {
            let attendue = empreinte(
                &precedente,
                &e.horodatage,
                &e.evenement,
                e.document_id.as_deref(),
                &e.donnees,
            );
            if e.empreinte_precedente != precedente || e.empreinte != attendue {
                return Err(Error::JournalAltere(e.id));
            }
            if e.evenement == "emission" {
                let (fige, pdf, xml): (String, Vec<u8>, Option<Vec<u8>>) = self
                    .conn
                    .query_row(&requete, params![e.document_id, e.empreinte], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                    })
                    .optional()?
                    .ok_or(Error::JournalAltere(e.id))?;
                let donnees: serde_json::Value = serde_json::from_str(&e.donnees)?;
                // Entrées du J1 : pas de XML, pas de `sha256_xml`.
                let xml_conforme = match (&donnees["sha256_xml"], &xml) {
                    (serde_json::Value::Null, None) => true,
                    (attendu, Some(x)) => *attendu == sha256_hex(x),
                    _ => false,
                };
                if donnees["sha256_fige"] != sha256_hex(fige.as_bytes())
                    || donnees["sha256_pdf"] != sha256_hex(&pdf)
                    || !xml_conforme
                {
                    return Err(Error::JournalAltere(e.id));
                }
            }
            precedente = e.empreinte.clone();
        }
        Ok(entrees.len())
    }
}

/// Genre d'un envoi par e-mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreEnvoi {
    Document,
    Relance,
}

/// Envoi tracé dans le journal (événement `envoi`). Jamais le corps du message (minimisation)
/// ni aucun secret.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Envoi {
    pub genre: GenreEnvoi,
    /// `smtp` (envoyé par Ristréo), `messagerie` (lien `mailto:`, préparé dans la messagerie de
    /// l'utilisateur) ou `manuel` (« Marquer comme envoyé », J6).
    pub mode: String,
    pub destinataires: Vec<String>,
    pub objet: String,
    #[serde(default)]
    pub sha256_pdf: Option<String>,
    /// Relance : pénalités indicatives mentionnées.
    #[serde(default)]
    pub penalites: Option<rust_decimal::Decimal>,
    /// Renseigné à la lecture.
    #[serde(default, skip_serializing)]
    pub horodatage: String,
}

impl Base {
    pub fn journaliser_envoi(
        &mut self,
        document_id: uuid::Uuid,
        envoi: &Envoi,
        horodatage: &str,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let existe: Option<String> = tx
            .query_row(
                "SELECT statut FROM document WHERE id = ?1",
                [document_id.to_string()],
                |r| r.get(0),
            )
            .optional()?;
        if existe.is_none_or(|s| s == "brouillon") {
            return Err(Error::Transition {
                de: "brouillon".into(),
                vers: "envoi".into(),
            });
        }
        ajouter(
            &tx,
            horodatage,
            "envoi",
            Some(&document_id.to_string()),
            &serde_json::to_string(envoi)?,
        )?;
        tx.commit()?;
        Ok(())
    }

    /// « Marquer comme envoyé » : devis validé, pas encore envoyé, remis en main propre ou par un
    /// autre moyen. Ajoute un événement `envoi` de mode `manuel`, sans destinataire ni PDF ; ne
    /// modifie rien d'autre.
    pub fn marquer_envoye(&mut self, document_id: uuid::Uuid, horodatage: &str) -> Result<()> {
        let etat: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT type, statut FROM document WHERE id = ?1",
                [document_id.to_string()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let refus = |de: String| Error::Transition {
            de,
            vers: "envoi manuel".into(),
        };
        match etat {
            Some((t, s)) if t == "devis" && s == "envoye" => {}
            Some((t, s)) => return Err(refus(format!("{t} {s}"))),
            None => return Err(refus(String::new())),
        }
        if self.envoye_le(document_id)?.is_some() {
            return Err(refus("devis déjà envoyé".into()));
        }
        let envoi = Envoi {
            genre: GenreEnvoi::Document,
            mode: "manuel".into(),
            destinataires: vec![],
            objet: String::new(),
            sha256_pdf: None,
            penalites: None,
            horodatage: String::new(),
        };
        self.journaliser_envoi(document_id, &envoi, horodatage)
    }

    /// Envois d'un document, du plus ancien au plus récent.
    pub fn envois(&self, document_id: uuid::Uuid) -> Result<Vec<Envoi>> {
        let mut requete = self.conn.prepare(
            "SELECT horodatage, donnees FROM journal
             WHERE document_id = ?1 AND evenement = 'envoi' ORDER BY id",
        )?;
        let lignes = requete
            .query_map([document_id.to_string()], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .into_iter()
            .map(|(horodatage, donnees)| {
                let mut envoi: Envoi = serde_json::from_str(&donnees)?;
                envoi.horodatage = horodatage;
                Ok(envoi)
            })
            .collect()
    }

    /// Date de la première relance envoyée par Ristréo : vaut mise en demeure d'un particulier
    /// (`[C]`). Une relance préparée dans la messagerie de l'utilisateur ne compte pas : son
    /// envoi n'est pas vérifiable.
    pub fn premiere_relance(&self, document_id: uuid::Uuid) -> Result<Option<chrono::NaiveDate>> {
        Ok(premiere_relance(&self.envois(document_id)?))
    }
}

/// Voir [`Base::premiere_relance`] : sur des envois déjà lus.
pub fn premiere_relance(envois: &[Envoi]) -> Option<chrono::NaiveDate> {
    envois
        .iter()
        .find(|e| e.genre == GenreEnvoi::Relance && e.mode == "smtp")
        .and_then(|e| e.horodatage.get(..10).and_then(|j| j.parse().ok()))
}

impl Base {}
