//! Sauvegarde, restauration et export complet (FACTURE §10, §11).
//!
//! La sauvegarde est une copie SQLite cohérente (API de sauvegarde). La restauration remplace
//! le contenu de la base ouverte par celui d'une copie contrôlée, sans toucher aux fichiers
//! (base en WAL, fichier ouvert sous Windows) ; elle est refusée si elle ferait disparaître des
//! pièces émises depuis la copie. L'export écrit des fichiers lisibles sans Ristréo.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, MAIN_DB, OpenFlags, OptionalExtension};
use serde::Serialize;

use crate::{Base, Error, MIGRATIONS, Result};

/// Résultat d'un export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Export {
    pub dossier: PathBuf,
    pub documents: usize,
}

fn erreur_fichier(chemin: &Path, e: std::io::Error) -> Error {
    Error::Fichier(format!("{} : {e}", chemin.display()))
}

fn ecrire(chemin: &Path, contenu: &[u8]) -> Result<()> {
    std::fs::write(chemin, contenu).map_err(|e| erreur_fichier(chemin, e))
}

fn derniere_empreinte(conn: &Connection) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT empreinte FROM journal ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

impl Base {
    /// Copie cohérente de la base dans `chemin` (fichier SQLite autonome).
    pub fn sauvegarder(&self, chemin: &Path) -> Result<()> {
        self.conn
            .backup(MAIN_DB, chemin, None::<fn(rusqlite::backup::Progress)>)?;
        Ok(())
    }

    /// Contrôle une copie avant restauration : version, intégrité SQLite, journal chaîné et
    /// présence de toutes les pièces de la base actuelle. Renvoie le nombre d'entrées du journal.
    pub fn controler_sauvegarde(&self, source: &Path) -> Result<usize> {
        let conn = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| Error::SauvegardeInvalide("fichier illisible".into()))?;
        let version: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| Error::SauvegardeInvalide("ce n'est pas une base Ristréo".into()))?;
        if version == 0 || version > MIGRATIONS {
            return Err(Error::SauvegardeInvalide(
                "ce n'est pas une base Ristréo, ou elle vient d'une version plus récente".into(),
            ));
        }
        let integrite: String = conn.pragma_query_value(None, "integrity_check", |r| r.get(0))?;
        if integrite != "ok" {
            return Err(Error::SauvegardeInvalide(format!(
                "fichier endommagé ({integrite})"
            )));
        }
        let copie = Base { conn };
        let entrees = copie.verifier_journal().map_err(|e| match e {
            Error::JournalAltere(n) => {
                Error::SauvegardeInvalide(format!("journal d'audit altéré à l'entrée n° {n}"))
            }
            autre => autre,
        })?;
        // La copie doit contenir la dernière entrée du journal actuel : sinon des pièces
        // émises depuis disparaîtraient et leurs numéros seraient réattribués.
        if let Some(derniere) = derniere_empreinte(&self.conn)? {
            let presente: bool = copie.conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM journal WHERE empreinte = ?1)",
                [&derniere],
                |r| r.get(0),
            )?;
            if !presente {
                return Err(Error::SauvegardePerime);
            }
        }
        Ok(entrees)
    }

    /// Remplace le contenu de la base par la copie `source`, après contrôle ; l'état actuel est
    /// d'abord sauvegardé dans `securite`. Les migrations sont réappliquées ensuite.
    pub fn restaurer(&mut self, source: &Path, securite: &Path) -> Result<usize> {
        self.controler_sauvegarde(source)?;
        self.sauvegarder(securite)?;
        self.conn
            .restore(MAIN_DB, source, None::<fn(rusqlite::backup::Progress)>)?;
        self.migrer()?;
        self.verifier_journal()
    }

    /// Export complet dans `parent/Ristreo-export-AAAA-MM-JJ/` : PDF et XML de chaque pièce
    /// émise, `donnees.json`, `journal.json`, logos figés, `LISEZMOI.txt`. Rien n'est supprimé.
    pub fn exporter(&self, parent: &Path, jour: chrono::NaiveDate) -> Result<Export> {
        let dossier = parent.join(format!("Ristreo-export-{}", jour.format("%Y-%m-%d")));
        let pieces = dossier.join("pieces");
        let logos = dossier.join("logos");
        for d in [&pieces, &logos] {
            std::fs::create_dir_all(d).map_err(|e| erreur_fichier(d, e))?;
        }
        let mut requete = self.conn.prepare(
            "SELECT numero, fige, pdf, xml FROM document
             WHERE numero IS NOT NULL ORDER BY type, numero",
        )?;
        let emis = requete
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<Vec<u8>>>(2)?,
                    r.get::<_, Option<Vec<u8>>>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut figes = Vec::new();
        for (numero, fige, pdf, xml) in &emis {
            if let Some(pdf) = pdf {
                ecrire(&pieces.join(format!("{numero}.pdf")), pdf)?;
            }
            if let Some(xml) = xml {
                ecrire(&pieces.join(format!("{numero}.xml")), xml)?;
            }
            if let Some(f) = fige {
                figes.push(serde_json::from_str::<serde_json::Value>(f)?);
            }
        }
        let mut requete = self.conn.prepare("SELECT sha256, octets FROM logo_fige")?;
        let logos_figes = requete
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (sha, octets) in &logos_figes {
            let extension = if octets.starts_with(b"\x89PNG") {
                "png"
            } else {
                "jpg"
            };
            ecrire(&logos.join(format!("{sha}.{extension}")), octets)?;
        }
        // Factures fournisseurs reçues, octets tels que reçus (conservation, FACTURE §11).
        let mut requete = self
            .conn
            .prepare("SELECT id, format, octets FROM facture_recue ORDER BY recu_le")?;
        let recues = requete
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if !recues.is_empty() {
            let dossier_recues = dossier.join("recues");
            std::fs::create_dir_all(&dossier_recues)
                .map_err(|e| erreur_fichier(&dossier_recues, e))?;
            for (id, format, octets) in &recues {
                let extension = if octets.starts_with(b"%PDF") {
                    "pdf"
                } else if format == "ubl" || octets.starts_with(b"<") {
                    "xml"
                } else {
                    "bin"
                };
                ecrire(&dossier_recues.join(format!("{id}.{extension}")), octets)?;
            }
        }
        let ereportings = self.ereportings()?;
        let mut requete = self
            .conn
            .prepare("SELECT donnees FROM client ORDER BY nom")?;
        let clients = requete
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .iter()
            .map(|c| serde_json::from_str::<serde_json::Value>(c))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let donnees = serde_json::json!({
            "export": jour.to_string(),
            "entreprise": self.entreprise()?,
            "clients": clients,
            "documents_emis": figes,
            "regles": self.regles()?.lignes(),
            "series": self.series()?,
            "ereporting": ereportings,
        });
        ecrire(
            &dossier.join("donnees.json"),
            serde_json::to_string_pretty(&donnees)?.as_bytes(),
        )?;
        ecrire(
            &dossier.join("journal.json"),
            serde_json::to_string_pretty(&self.journal()?)?.as_bytes(),
        )?;
        let duree = self.regles()?.entier("conservation.duree_ans", jour)?;
        let lisezmoi = format!(
            "Export Ristréo du {}\n\n\
             pieces/        PDF (Factur-X pour les factures et avoirs) et XML de chaque document émis\n\
             logos/         logos imprimés sur les documents émis, nommés par empreinte SHA-256\n\
             donnees.json   profil, clients, documents émis figés, règles datées, séries\n\
             journal.json   journal d'audit chaîné (empreintes SHA-256)\n\n\
             Conservez ces pièces au moins {duree} ans, dans leur format d'origine (FACTURE §11).\n",
            jour.format("%d/%m/%Y")
        );
        ecrire(&dossier.join("LISEZMOI.txt"), lisezmoi.as_bytes())?;
        Ok(Export {
            dossier,
            documents: emis.len(),
        })
    }
}
