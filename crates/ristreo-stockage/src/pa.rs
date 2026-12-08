//! Plateforme agréée (J4, ADR 0005) : file d'envoi, statuts du cycle de vie, encaissements,
//! e-reporting et factures reçues. Toutes les tables sont en ajout seul (migration 0010) ; l'état
//! d'une opération se déduit de ses tentatives.

use chrono::{DateTime, Duration, NaiveDate};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use ristreo_domaine::{
    CodeStatut, Depot, DocumentFige, DonneesRecues, EReporting, Encaissement, EtatFile, EtatPa,
    FactureRecue, FormatFacture, Statut, StatutEmis, StatutRecu, TypeDocument,
};

use crate::journal::{self, sha256_hex};
use crate::{Base, Error, Result, date};

/// Ce que la pompe doit transmettre.
#[derive(Debug, Clone, PartialEq)]
pub enum EnvoiPa {
    Depot(Depot),
    Statut(StatutEmis),
    EReporting(EReporting),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationPa {
    pub id: Uuid,
    pub document_id: Option<Uuid>,
    pub envoi: EnvoiPa,
}

/// Résultat d'un appel à la PA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tentative {
    Reussie { identifiant_pa: String },
    EchecTemporaire(String),
    EchecDefinitif(String),
}

/// Ligne de la file affichée (en attente ou en échec).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LigneFile {
    pub operation_id: Uuid,
    pub genre: String,
    pub document_id: Option<Uuid>,
    pub numero: Option<String>,
    pub etat: EtatFile,
    pub tentatives: usize,
}

/// Statut de l'historique d'un document ou d'une facture reçue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatutHistorise {
    pub sens: String,
    pub code: CodeStatut,
    pub code_pa: Option<String>,
    pub motif: Option<String>,
    pub horodatage_pa: Option<String>,
    pub plateforme: String,
    pub recu_le: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeRecue {
    pub id: Uuid,
    pub identifiant_pa: String,
    pub recu_le: String,
    pub nom_fichier: String,
    pub donnees: Option<DonneesRecues>,
    pub dernier_statut: Option<CodeStatut>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclarationEnregistree {
    pub id: Uuid,
    pub declaration: EReporting,
    pub cree_le: String,
    pub etat: EtatFile,
    /// Dernière opération de transmission, pour la rejouer.
    pub operation_id: Option<Uuid>,
}

fn uuid(texte: &str) -> Result<Uuid> {
    texte.parse().map_err(|_| Error::Introuvable)
}

fn code(c: CodeStatut) -> &'static str {
    c.cle()
}

/// Insère une opération dans la transaction de l'appelant ; renvoie son identifiant.
pub(crate) fn mettre_en_file(
    conn: &Connection,
    genre: &str,
    document_id: Option<Uuid>,
    cible: Option<(&str, Uuid)>,
    donnees: &str,
    horodatage: &str,
) -> Result<Uuid> {
    let id = Uuid::now_v7();
    let (recue, ereporting) = match cible {
        Some(("facture_recue", c)) => (Some(c.to_string()), None),
        Some((_, c)) => (None, Some(c.to_string())),
        None => (None, None),
    };
    conn.execute(
        "INSERT INTO operation_pa (id, genre, document_id, facture_recue_id, ereporting_id, donnees, cree_le)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id.to_string(),
            genre,
            document_id.map(|d| d.to_string()),
            recue,
            ereporting,
            donnees,
            horodatage
        ],
    )?;
    Ok(id)
}

/// Opération lue : (id, genre, document, déclaration, données).
type LigneOperation = (String, String, Option<String>, Option<String>, String);

/// Tentatives d'une opération : (résultat, horodatage, identifiant, message), dans l'ordre.
type Tentatives = Vec<(String, String, Option<String>, Option<String>)>;

fn tentatives(conn: &Connection, operation_id: &str) -> Result<Tentatives> {
    let mut requete = conn.prepare(
        "SELECT resultat, horodatage, identifiant_pa, message FROM tentative_pa
         WHERE operation_id = ?1 ORDER BY id",
    )?;
    let lignes = requete
        .query_map([operation_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(lignes)
}

fn etat(t: &Tentatives) -> EtatFile {
    if t.iter().any(|(r, ..)| r == "reussi") {
        return EtatFile::Transmise;
    }
    match t.last() {
        None => EtatFile::EnAttente,
        Some((r, _, _, m)) => EtatFile::EnEchec {
            message: m.clone().unwrap_or_default(),
            definitif: r == "echec_definitif",
        },
    }
}

/// Délai avant la tentative suivante : min(2^(n−1) minutes, 6 h). Constante technique.
fn prete(t: &Tentatives, maintenant: &str) -> bool {
    let Some((_, derniere, ..)) = t.last() else {
        return true;
    };
    let (Ok(derniere), Ok(maintenant)) = (
        DateTime::parse_from_rfc3339(derniere),
        DateTime::parse_from_rfc3339(maintenant),
    ) else {
        return true;
    };
    let minutes = 1i64 << (t.len() - 1).min(9);
    maintenant >= derniere + Duration::minutes(minutes.min(360))
}

/// Vrai si l'opération a déjà été rejouée : une opération plus récente porte le même envoi.
fn remplacee(conn: &Connection, operation_id: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM operation_pa o JOIN operation_pa n
           ON n.rowid > o.rowid AND n.genre = o.genre AND n.donnees = o.donnees
          AND n.document_id IS o.document_id AND n.facture_recue_id IS o.facture_recue_id
          AND n.ereporting_id IS o.ereporting_id
         WHERE o.id = ?1)",
        [operation_id],
        |r| r.get(0),
    )?)
}

fn identifiant_depot(conn: &Connection, document_id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            // Dernier dépôt seulement : un redépôt en attente (changement de plateforme) fait attendre.
            "SELECT t.identifiant_pa FROM operation_pa o
             LEFT JOIN tentative_pa t ON t.operation_id = o.id AND t.resultat = 'reussi'
             WHERE o.document_id = ?1 AND o.genre = 'depot'
             ORDER BY o.rowid DESC LIMIT 1",
            [document_id],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

impl Base {
    /// Opérations en attente dont le délai est écoulé, prêtes à transmettre. Un PDF dont
    /// l'empreinte diffère de celle notée à l'émission est noté en échec définitif, jamais déposé.
    pub fn operations_a_traiter(&mut self, maintenant: &str) -> Result<Vec<OperationPa>> {
        let lignes: Vec<LigneOperation> = {
            let mut requete = self.conn.prepare(
                "SELECT id, genre, document_id, ereporting_id, donnees FROM operation_pa ORDER BY cree_le, rowid",
            )?;
            requete
                .query_map([], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        let mut sortie = Vec::new();
        for (id, genre, document_id, ereporting_id, donnees) in lignes {
            let t = tentatives(&self.conn, &id)?;
            if etat(&t) != EtatFile::EnAttente
                && !matches!(
                    etat(&t),
                    EtatFile::EnEchec {
                        definitif: false,
                        ..
                    }
                )
            {
                continue;
            }
            if !prete(&t, maintenant) {
                continue;
            }
            // Une opération illisible est notée en échec définitif sans bloquer les suivantes.
            let envoi = match self.preparer_envoi(
                uuid(&id)?,
                &genre,
                document_id.as_deref(),
                ereporting_id.as_deref(),
                &donnees,
            ) {
                Ok(Some(envoi)) => envoi,
                // Statut d'encaissement dont le dépôt n'est pas encore fait : attend.
                Ok(None) => continue,
                Err(message) => {
                    self.noter_tentative(
                        uuid(&id)?,
                        &Tentative::EchecDefinitif(message),
                        "ristreo",
                        maintenant,
                    )?;
                    continue;
                }
            };
            sortie.push(OperationPa {
                id: uuid(&id)?,
                document_id: document_id.as_deref().map(uuid).transpose()?,
                envoi,
            });
        }
        Ok(sortie)
    }

    /// Dépôt d'une facture émise : son PDF stocké, vérifié contre l'empreinte du journal.
    /// Envoi d'une opération ; `Err` : opération illisible, à noter en échec définitif.
    fn preparer_envoi(
        &self,
        operation: Uuid,
        genre: &str,
        document_id: Option<&str>,
        ereporting_id: Option<&str>,
        donnees: &str,
    ) -> std::result::Result<Option<EnvoiPa>, String> {
        let illisible = |e: &dyn std::fmt::Display| format!("opération illisible : {e}");
        match genre {
            "depot" => {
                let doc = document_id.ok_or("document absent")?;
                // Un PDF différent de celui émis renvoie aussi `Err` : jamais déposé.
                self.depot(doc, operation)
                    .map_err(|e| illisible(&e))?
                    .map(|d| Some(EnvoiPa::Depot(d)))
            }
            "statut" => {
                let mut statut: StatutEmis =
                    serde_json::from_str(donnees).map_err(|e| illisible(&e))?;
                if statut.identifiant_pa.is_empty() {
                    let doc = document_id.ok_or("document absent")?;
                    match identifiant_depot(&self.conn, doc).map_err(|e| illisible(&e))? {
                        Some(i) => statut.identifiant_pa = i,
                        None => return Ok(None),
                    }
                }
                Ok(Some(EnvoiPa::Statut(statut)))
            }
            _ => {
                let er: String = self
                    .conn
                    .query_row(
                        "SELECT donnees FROM ereporting WHERE id = ?1",
                        [ereporting_id.unwrap_or_default()],
                        |r| r.get(0),
                    )
                    .map_err(|e| illisible(&e))?;
                serde_json::from_str(&er)
                    .map(|e| Some(EnvoiPa::EReporting(e)))
                    .map_err(|e| illisible(&e))
            }
        }
    }

    fn depot(
        &self,
        document_id: &str,
        reference: Uuid,
    ) -> Result<std::result::Result<Depot, String>> {
        let (numero, fige, pdf): (String, String, Vec<u8>) = self.conn.query_row(
            "SELECT numero, fige, pdf FROM document WHERE id = ?1",
            [document_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let attendu: Option<String> = self
            .conn
            .query_row(
                "SELECT json_extract(donnees, '$.sha256_pdf') FROM journal
                 WHERE document_id = ?1 AND evenement = 'emission' ORDER BY id LIMIT 1",
                [document_id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let sha256 = sha256_hex(&pdf);
        if attendu.as_deref() != Some(sha256.as_str()) {
            return Ok(Err(
                "le PDF stocké ne correspond plus à celui de l'émission : dépôt refusé".into(),
            ));
        }
        let fige: DocumentFige = serde_json::from_str(&fige)?;
        Ok(Ok(Depot {
            reference,
            numero,
            format: FormatFacture::FacturX,
            octets: pdf,
            sha256,
            destinataire: fige.client.adresse_electronique,
        }))
    }

    /// Note le résultat d'une transmission ; une réussite est journalisée (FACTURE §10).
    pub fn noter_tentative(
        &mut self,
        operation_id: Uuid,
        tentative: &Tentative,
        plateforme: &str,
        horodatage: &str,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (genre, document_id): (String, Option<String>) = tx.query_row(
            "SELECT genre, document_id FROM operation_pa WHERE id = ?1",
            [operation_id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (resultat, identifiant, message) = match tentative {
            Tentative::Reussie { identifiant_pa } => {
                ("reussi", Some(identifiant_pa.as_str()), None)
            }
            Tentative::EchecTemporaire(m) => ("echec_temporaire", None, Some(m.as_str())),
            Tentative::EchecDefinitif(m) => ("echec_definitif", None, Some(m.as_str())),
        };
        tx.execute(
            "INSERT INTO tentative_pa (operation_id, horodatage, plateforme, resultat, identifiant_pa, message)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![operation_id.to_string(), horodatage, plateforme, resultat, identifiant, message],
        )?;
        if let Some(identifiant) = identifiant {
            journal::ajouter(
                &tx,
                horodatage,
                "transmission_pa",
                document_id.as_deref(),
                &serde_json::json!({
                    "operation": operation_id.to_string(),
                    "genre": genre,
                    "plateforme": plateforme,
                    "identifiant_pa": identifiant,
                })
                .to_string(),
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Rejoue une opération en échec définitif : nouvelle opération, l'ancienne reste en trace.
    pub fn rejouer_operation(&mut self, operation_id: Uuid, horodatage: &str) -> Result<Uuid> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (genre, document_id, recue, ereporting, donnees): (
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            String,
        ) = tx
            .query_row(
                "SELECT genre, document_id, facture_recue_id, ereporting_id, donnees FROM operation_pa WHERE id = ?1",
                [operation_id.to_string()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
            .ok_or(Error::Introuvable)?;
        if !matches!(
            etat(&tentatives(&tx, &operation_id.to_string())?),
            EtatFile::EnEchec {
                definitif: true,
                ..
            }
        ) {
            return Err(Error::Pa(
                "seule une transmission refusée définitivement se rejoue à la main".into(),
            ));
        }
        if remplacee(&tx, &operation_id.to_string())? {
            return Err(Error::Pa("cette transmission a déjà été rejouée".into()));
        }
        let cible = match (recue.as_deref(), ereporting.as_deref()) {
            (Some(r), _) => Some(("facture_recue", uuid(r)?)),
            (_, Some(e)) => Some(("ereporting", uuid(e)?)),
            _ => None,
        };
        let id = mettre_en_file(
            &tx,
            &genre,
            document_id.as_deref().map(uuid).transpose()?,
            cible,
            &donnees,
            horodatage,
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Opérations en attente ou en échec, pour l'écran de la file.
    pub fn file_pa(&self) -> Result<Vec<LigneFile>> {
        let mut requete = self.conn.prepare(
            "SELECT o.id, o.genre, o.document_id, d.numero FROM operation_pa o
             LEFT JOIN document d ON d.id = o.document_id ORDER BY o.cree_le, o.rowid",
        )?;
        let lignes = requete
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut sortie = Vec::new();
        for (id, genre, document_id, numero) in lignes {
            let t = tentatives(&self.conn, &id)?;
            let etat = etat(&t);
            if etat == EtatFile::Transmise || remplacee(&self.conn, &id)? {
                continue;
            }
            sortie.push(LigneFile {
                operation_id: uuid(&id)?,
                genre,
                document_id: document_id.as_deref().map(uuid).transpose()?,
                numero,
                etat,
                tentatives: t.len(),
            });
        }
        Ok(sortie)
    }

    /// État d'un document vis-à-vis de la PA : dernière opération de dépôt et dernier statut.
    pub fn etat_pa(&self, document_id: Uuid) -> Result<Option<EtatPa>> {
        let doc = document_id.to_string();
        let operation: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM operation_pa WHERE document_id = ?1 AND genre = 'depot'
                 ORDER BY cree_le DESC, rowid DESC LIMIT 1",
                [&doc],
                |r| r.get(0),
            )
            .optional()?;
        let Some(operation) = operation else {
            return Ok(None);
        };
        let t = tentatives(&self.conn, &operation)?;
        let simulee: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM tentative_pa t JOIN operation_pa o ON o.id = t.operation_id
             WHERE o.document_id = ?1 AND t.plateforme = 'simulee')",
            [&doc],
            |r| r.get(0),
        )?;
        let dernier: Option<String> = self
            .conn
            .query_row(
                "SELECT code FROM statut_pa WHERE document_id = ?1 ORDER BY id DESC LIMIT 1",
                [&doc],
                |r| r.get(0),
            )
            .optional()?;
        Ok(Some(EtatPa {
            file: Some(etat(&t)),
            dernier_statut: dernier.as_deref().map(CodeStatut::depuis_cle),
            simulee,
        }))
    }

    /// Documents déposés sur `plateforme` sans statut final (`finaux`, règle `pa.statuts_finaux`) :
    /// à relever auprès de la PA.
    pub fn documents_a_relever(
        &self,
        plateforme: &str,
        finaux: &[CodeStatut],
    ) -> Result<Vec<(Uuid, String)>> {
        let mut requete = self.conn.prepare(
            "SELECT o.document_id, t.identifiant_pa FROM operation_pa o
             JOIN tentative_pa t ON t.operation_id = o.id AND t.resultat = 'reussi'
             WHERE o.genre = 'depot' AND t.plateforme = ?1 ORDER BY o.rowid",
        )?;
        let lignes = requete
            .query_map([plateforme], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut codes = self
            .conn
            .prepare("SELECT code FROM statut_pa WHERE document_id = ?1")?;
        let mut sortie = Vec::new();
        for (d, i) in lignes {
            let fini = codes
                .query_map([&d], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?
                .iter()
                .any(|c| finaux.contains(&CodeStatut::depuis_cle(c)));
            if !fini {
                sortie.push((uuid(&d)?, i));
            }
        }
        Ok(sortie)
    }

    /// Changement de plateforme : les factures dont le dernier dépôt a réussi sur une autre
    /// plateforme (la simulée…) sont remises en file pour `plateforme`. Renvoie leur nombre.
    pub fn remettre_en_file_depots(&mut self, plateforme: &str, horodatage: &str) -> Result<usize> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let documents = tx
            .prepare(
                "SELECT o.document_id FROM operation_pa o
                 JOIN tentative_pa t ON t.operation_id = o.id AND t.resultat = 'reussi'
                 WHERE o.genre = 'depot' AND t.plateforme <> ?1 AND NOT EXISTS (
                     SELECT 1 FROM operation_pa n WHERE n.genre = 'depot'
                       AND n.document_id = o.document_id AND n.rowid > o.rowid)",
            )?
            .query_map([plateforme], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for d in &documents {
            mettre_en_file(&tx, "depot", Some(uuid(d)?), None, "{}", horodatage)?;
        }
        tx.commit()?;
        Ok(documents.len())
    }

    /// Ajoute les statuts reçus d'un document ; un statut déjà connu est ignoré. Renvoie le
    /// nombre de statuts nouveaux, chacun journalisé.
    pub fn ajouter_statuts(
        &mut self,
        document_id: Uuid,
        statuts: &[StatutRecu],
        plateforme: &str,
        horodatage: &str,
    ) -> Result<usize> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let doc = document_id.to_string();
        let mut nouveaux = 0;
        for s in statuts {
            let cle = sha256_hex(format!("{doc}\n{}\n{}", s.code_pa, s.horodatage_pa).as_bytes());
            let ajoute = tx.execute(
                "INSERT OR IGNORE INTO statut_pa (cle, document_id, sens, code, code_pa, motif, horodatage_pa, plateforme, recu_le)
                 VALUES (?1, ?2, 'recu', ?3, ?4, ?5, ?6, ?7, ?8)",
                params![cle, doc, code(s.code), s.code_pa, s.motif, s.horodatage_pa, plateforme, horodatage],
            )?;
            if ajoute == 1 {
                nouveaux += 1;
                journal::ajouter(
                    &tx,
                    horodatage,
                    "statut_pa",
                    Some(&doc),
                    &serde_json::json!({
                        "sens": "recu", "code": code(s.code), "code_pa": s.code_pa, "plateforme": plateforme,
                    })
                    .to_string(),
                )?;
            }
        }
        tx.commit()?;
        Ok(nouveaux)
    }

    /// Historique des statuts d'un document, du plus ancien au plus récent.
    pub fn historique_pa(&self, document_id: Uuid) -> Result<Vec<StatutHistorise>> {
        historique(&self.conn, "document_id", &document_id.to_string())
    }

    /// Encaissement d'une facture (FACTURE §9.3) : contrôlé, enregistré, journalisé ; la facture
    /// passe à « payée » quand le reste dû est soldé. `transmettre` : statut « encaissée » mis en
    /// file si la facture a été déposée.
    pub fn encaisser(
        &mut self,
        document_id: Uuid,
        encaissement: &Encaissement,
        transmettre: bool,
        horodatage: &str,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let doc = document_id.to_string();
        let (statut, fige): (String, Option<String>) = tx
            .query_row(
                "SELECT statut, fige FROM document WHERE id = ?1",
                [&doc],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(Error::Introuvable)?;
        let fige: DocumentFige = serde_json::from_str(&fige.ok_or(Error::Introuvable)?)?;
        if statut != Statut::Validee.code() {
            return Err(Error::Pa(
                "seule une facture validée, non encore payée, peut être encaissée".into(),
            ));
        }
        let reste = fige.totaux.total_ttc - avoirs_ttc(&tx, &doc)? - encaisse(&tx, &doc)?;
        encaissement.verifier(&fige, reste)?;
        tx.execute(
            "INSERT INTO encaissement (document_id, date, montants, cree_le) VALUES (?1, ?2, ?3, ?4)",
            params![
                doc,
                encaissement.date.to_string(),
                serde_json::to_string(&encaissement.montants)?,
                horodatage
            ],
        )?;
        journal::ajouter(
            &tx,
            horodatage,
            "encaissement",
            Some(&doc),
            &serde_json::to_string(encaissement)?,
        )?;
        if encaissement.total_ttc() == reste {
            tx.execute(
                "UPDATE document SET statut = 'payee', modifie_le = ?1 WHERE id = ?2",
                params![horodatage, doc],
            )?;
            journal::ajouter(
                &tx,
                horodatage,
                "statut",
                Some(&doc),
                &serde_json::json!({ "de": "validee", "vers": "payee" }).to_string(),
            )?;
        }
        // Dépôt encore en attente : l'identifiant de la PA est résolu à l'envoi du statut.
        let depot_en_file: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM operation_pa WHERE genre = 'depot' AND document_id = ?1)",
            [&doc],
            |r| r.get(0),
        )?;
        if transmettre && depot_en_file {
            let identifiant_pa = identifiant_depot(&tx, &doc)?.unwrap_or_default();
            let reference = Uuid::now_v7();
            let emis = StatutEmis {
                reference,
                identifiant_pa,
                code: CodeStatut::Encaissee,
                encaissement: Some(encaissement.clone()),
                motif: None,
            };
            noter_statut_emis(
                &tx,
                Some(&doc),
                None,
                CodeStatut::Encaissee,
                None,
                horodatage,
            )?;
            mettre_en_file(
                &tx,
                "statut",
                Some(document_id),
                None,
                &serde_json::to_string(&emis)?,
                horodatage,
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn encaissements(&self, document_id: Uuid) -> Result<Vec<Encaissement>> {
        let mut requete = self.conn.prepare(
            "SELECT date, montants FROM encaissement WHERE document_id = ?1 ORDER BY id",
        )?;
        let lignes = requete
            .query_map([document_id.to_string()], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .into_iter()
            .map(|(d, m)| {
                Ok(Encaissement {
                    date: date(&d)?,
                    montants: serde_json::from_str(&m)?,
                })
            })
            .collect()
    }

    /// Encaissements datés de la période, avec la facture figée (e-reporting des paiements).
    pub fn encaissements_entre(
        &self,
        du: NaiveDate,
        au: NaiveDate,
    ) -> Result<Vec<(DocumentFige, Encaissement)>> {
        let mut requete = self.conn.prepare(
            "SELECT d.fige, e.date, e.montants FROM encaissement e JOIN document d ON d.id = e.document_id
             WHERE e.date BETWEEN ?1 AND ?2 ORDER BY e.date, e.id",
        )?;
        let lignes = requete
            .query_map([du.to_string(), au.to_string()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .into_iter()
            .map(|(f, d, m)| {
                Ok((
                    serde_json::from_str(&f)?,
                    Encaissement {
                        date: date(&d)?,
                        montants: serde_json::from_str(&m)?,
                    },
                ))
            })
            .collect()
    }

    /// Factures et avoirs émis dans la période (e-reporting des transactions).
    pub fn figes_emis_entre(&self, du: NaiveDate, au: NaiveDate) -> Result<Vec<DocumentFige>> {
        let mut requete = self.conn.prepare(
            "SELECT fige FROM document WHERE type = 'facture' AND numero IS NOT NULL
             AND date_emission BETWEEN ?1 AND ?2 ORDER BY date_emission, numero",
        )?;
        let lignes = requete
            .query_map([du.to_string(), au.to_string()], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .iter()
            .map(|f| Ok(serde_json::from_str::<DocumentFige>(f)?))
            .filter(|f| {
                f.as_ref()
                    .map_or(true, |f| f.document.type_document != TypeDocument::Devis)
            })
            .collect()
    }

    /// Déclaration figée, empreinte, journal et mise en file. Une correction est une nouvelle
    /// déclaration.
    pub fn enregistrer_ereporting(
        &mut self,
        declaration: &EReporting,
        horodatage: &str,
    ) -> Result<Uuid> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = Uuid::now_v7();
        let donnees = serde_json::to_string(declaration)?;
        let sha = sha256_hex(donnees.as_bytes());
        let genre = serde_json::to_value(declaration.genre)?;
        let genre = genre.as_str().unwrap_or_default();
        tx.execute(
            "INSERT INTO ereporting (id, genre, du, au, donnees, sha256, cree_le) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id.to_string(),
                genre,
                declaration.periode.du.to_string(),
                declaration.periode.au.to_string(),
                donnees,
                sha,
                horodatage
            ],
        )?;
        journal::ajouter(
            &tx,
            horodatage,
            "ereporting",
            None,
            &serde_json::json!({ "id": id.to_string(), "genre": genre, "sha256": sha }).to_string(),
        )?;
        mettre_en_file(
            &tx,
            "ereporting",
            None,
            Some(("ereporting", id)),
            "{}",
            horodatage,
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub fn ereportings(&self) -> Result<Vec<DeclarationEnregistree>> {
        let mut requete = self.conn.prepare(
            "SELECT e.id, e.donnees, e.cree_le, o.id FROM ereporting e
             LEFT JOIN operation_pa o ON o.id = (SELECT n.id FROM operation_pa n
                 WHERE n.ereporting_id = e.id ORDER BY n.rowid DESC LIMIT 1)
             ORDER BY e.cree_le DESC",
        )?;
        let lignes = requete
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .into_iter()
            .map(|(id, d, cree_le, op)| {
                let t = match &op {
                    Some(op) => tentatives(&self.conn, op)?,
                    None => Vec::new(),
                };
                Ok(DeclarationEnregistree {
                    id: uuid(&id)?,
                    declaration: serde_json::from_str(&d)?,
                    cree_le,
                    etat: etat(&t),
                    operation_id: op.as_deref().map(uuid).transpose()?,
                })
            })
            .collect()
    }

    /// Conserve une facture reçue telle quelle ; une pièce déjà reçue est ignorée (relève
    /// idempotente). Renvoie vrai si elle est nouvelle.
    pub fn recevoir_facture(
        &mut self,
        facture: &FactureRecue,
        donnees: Option<&DonneesRecues>,
        horodatage: &str,
    ) -> Result<bool> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = Uuid::now_v7().to_string();
        let sha = sha256_hex(&facture.octets);
        let format = serde_json::to_value(facture.format)?;
        let format = format.as_str().unwrap_or_default();
        let ajoute = tx.execute(
            "INSERT OR IGNORE INTO facture_recue (id, identifiant_pa, recu_le, nom_fichier, format, octets, sha256, donnees)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                facture.identifiant_pa,
                horodatage,
                facture.nom_fichier,
                format,
                facture.octets,
                sha,
                donnees.map(serde_json::to_string).transpose()?
            ],
        )?;
        if ajoute == 1 {
            journal::ajouter(
                &tx,
                horodatage,
                "reception",
                None,
                &serde_json::json!({
                    "facture_recue": id, "identifiant_pa": facture.identifiant_pa, "sha256": sha, "format": format,
                })
                .to_string(),
            )?;
        }
        tx.commit()?;
        Ok(ajoute == 1)
    }

    /// Identifiant PA de la dernière facture reçue (relève suivante).
    pub fn derniere_facture_recue(&self) -> Result<Option<String>> {
        Ok(self
            .conn
            // Dernière reçue dans l'ordre rendu par la PA (ordre d'insertion), pas le plus grand
            // identifiant : les identifiants d'une PA ne sont pas forcément triables.
            .query_row(
                "SELECT identifiant_pa FROM facture_recue ORDER BY rowid DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn factures_recues(&self) -> Result<Vec<ResumeRecue>> {
        let mut requete = self.conn.prepare(
            "SELECT f.id, f.identifiant_pa, f.recu_le, f.nom_fichier, f.donnees,
                    (SELECT code FROM statut_pa s WHERE s.facture_recue_id = f.id ORDER BY s.id DESC LIMIT 1)
             FROM facture_recue f ORDER BY f.recu_le DESC, f.identifiant_pa DESC",
        )?;
        let lignes = requete
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .into_iter()
            .map(
                |(id, identifiant_pa, recu_le, nom_fichier, donnees, statut)| {
                    Ok(ResumeRecue {
                        id: uuid(&id)?,
                        identifiant_pa,
                        recu_le,
                        nom_fichier,
                        donnees: donnees.as_deref().map(serde_json::from_str).transpose()?,
                        dernier_statut: statut.as_deref().map(CodeStatut::depuis_cle),
                    })
                },
            )
            .collect()
    }

    /// Fichier tel que reçu.
    pub fn facture_recue_octets(&self, id: Uuid) -> Result<Vec<u8>> {
        self.conn
            .query_row(
                "SELECT octets FROM facture_recue WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Introuvable)
    }

    pub fn historique_recue(&self, id: Uuid) -> Result<Vec<StatutHistorise>> {
        historique(&self.conn, "facture_recue_id", &id.to_string())
    }

    /// Réponse à une facture reçue (acceptée ou refusée, motif obligatoire pour un refus) :
    /// historisée, journalisée et mise en file.
    pub fn repondre_facture_recue(
        &mut self,
        id: Uuid,
        reponse: CodeStatut,
        motif: Option<&str>,
        horodatage: &str,
    ) -> Result<()> {
        if !matches!(reponse, CodeStatut::Acceptee | CodeStatut::Refusee) {
            return Err(Error::Pa("réponse possible : acceptée ou refusée".into()));
        }
        let motif = motif.map(str::trim).filter(|m| !m.is_empty());
        if reponse == CodeStatut::Refusee && motif.is_none() {
            return Err(Error::Pa("indiquez le motif du refus".into()));
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let identifiant_pa: String = tx
            .query_row(
                "SELECT identifiant_pa FROM facture_recue WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Introuvable)?;
        let deja: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM statut_pa WHERE facture_recue_id = ?1 AND sens = 'emis')",
            [id.to_string()],
            |r| r.get(0),
        )?;
        if deja {
            return Err(Error::Pa("cette facture a déjà reçu votre réponse".into()));
        }
        noter_statut_emis(&tx, None, Some(&id.to_string()), reponse, motif, horodatage)?;
        let emis = StatutEmis {
            reference: Uuid::now_v7(),
            identifiant_pa,
            code: reponse,
            encaissement: None,
            motif: motif.map(Into::into),
        };
        mettre_en_file(
            &tx,
            "statut",
            None,
            Some(("facture_recue", id)),
            &serde_json::to_string(&emis)?,
            horodatage,
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn avoirs_ttc(conn: &Connection, facture_id: &str) -> Result<rust_decimal::Decimal> {
    let mut requete = conn.prepare(
        "SELECT total_ttc FROM document
         WHERE genre = 'avoir' AND statut IN ('validee', 'payee') AND origine_id = ?1",
    )?;
    let lignes = requete
        .query_map([facture_id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    lignes.iter().map(|t| crate::documents::decimal(t)).sum()
}

fn encaisse(conn: &Connection, document_id: &str) -> Result<rust_decimal::Decimal> {
    let mut requete = conn.prepare("SELECT montants FROM encaissement WHERE document_id = ?1")?;
    let lignes = requete
        .query_map([document_id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut total = rust_decimal::Decimal::ZERO;
    for m in lignes {
        let montants: Vec<ristreo_domaine::MontantEncaisse> = serde_json::from_str(&m)?;
        total += montants
            .iter()
            .map(|m| m.ttc)
            .sum::<rust_decimal::Decimal>();
    }
    Ok(total)
}

fn noter_statut_emis(
    conn: &Connection,
    document_id: Option<&str>,
    facture_recue_id: Option<&str>,
    statut: CodeStatut,
    motif: Option<&str>,
    horodatage: &str,
) -> Result<()> {
    let cible = document_id.or(facture_recue_id).unwrap_or_default();
    let cle = sha256_hex(
        format!(
            "{cible}\nemis\n{}\n{horodatage}\n{}",
            code(statut),
            Uuid::now_v7()
        )
        .as_bytes(),
    );
    conn.execute(
        "INSERT INTO statut_pa (cle, document_id, facture_recue_id, sens, code, motif, plateforme, recu_le)
         VALUES (?1, ?2, ?3, 'emis', ?4, ?5, 'ristreo', ?6)",
        params![cle, document_id, facture_recue_id, code(statut), motif, horodatage],
    )?;
    journal::ajouter(
        conn,
        horodatage,
        "statut_pa",
        document_id,
        &serde_json::json!({
            "sens": "emis", "code": code(statut), "facture_recue": facture_recue_id, "motif": motif,
        })
        .to_string(),
    )?;
    Ok(())
}

fn historique(conn: &Connection, colonne: &str, id: &str) -> Result<Vec<StatutHistorise>> {
    // `colonne` vient du code, jamais de l'utilisateur.
    let mut requete = conn.prepare(&format!(
        "SELECT sens, code, code_pa, motif, horodatage_pa, plateforme, recu_le FROM statut_pa
         WHERE {colonne} = ?1 ORDER BY id"
    ))?;
    let lignes = requete
        .query_map([id], |r| {
            Ok(StatutHistorise {
                sens: r.get(0)?,
                code: CodeStatut::depuis_cle(&r.get::<_, String>(1)?),
                code_pa: r.get(2)?,
                motif: r.get(3)?,
                horodatage_pa: r.get(4)?,
                plateforme: r.get(5)?,
                recu_le: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(lignes)
}
