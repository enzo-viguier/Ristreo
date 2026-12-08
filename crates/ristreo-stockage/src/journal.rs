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
