//! Stockage SQLite de Ristréo : migrations, dépôts, numérotation transactionnelle,
//! figement des documents émis et journal d'audit chaîné.

mod csv_clients;
mod documents;
mod journal;
mod pa;
mod sauvegarde;

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use ristreo_domaine::{
    Article, Client, Entreprise, LOT_0003, LOT_0004, LOT_0005, LOT_0006, LOT_0007, LOT_0009,
    LOT_0011, LOT_0012, LOT_0013, LOT_INITIAL, Melange, Regle, Regles, Source, Unite, lire_lot,
    verifier_regle,
};

pub use csv_clients::{ApercuImport, ChoixDoublon, Doublon, RapportImport, Rejet};
pub use documents::{Emission, Production};
pub use journal::{EntreeJournal, Envoi, GenreEnvoi, premiere_relance};
pub use pa::{
    DeclarationEnregistree, EnvoiPa, LigneFile, OperationPa, ResumeRecue, StatutHistorise,
    Tentative,
};
pub use ristreo_domaine::{FiltreDocuments, ResumeDocument, Serie};
pub use sauvegarde::Export;

/// Empreinte SHA-256 du lot de règles initial inséré par la migration 0002 : le lot ne doit
/// jamais changer (un nouveau lot s'ajoute par une nouvelle migration).
pub const EMPREINTE_LOT_INITIAL: &str =
    "9662eec91c6cf42cf1c2378168550664de2a3aaafb7e813dffdb69ee4b3421f4";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("erreur de la base de données : {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("données enregistrées illisibles : {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Domaine(#[from] ristreo_domaine::Error),
    #[error("élément introuvable : il a peut-être été supprimé")]
    Introuvable,
    #[error(
        "ce document est émis : il ne peut plus être modifié. Créez une nouvelle version (devis) ; pour une facture, la correction passe par un avoir."
    )]
    DocumentVerrouille,
    #[error(
        "la date d'émission ({date}) est antérieure à celle du dernier document de la série ({derniere}) : choisissez une date au moins égale"
    )]
    DateAnterieure { date: String, derniere: String },
    #[error(
        "le premier numéro de la série {0} ne peut plus être fixé : il l'a déjà été, ou un numéro a déjà été attribué"
    )]
    PremierNumeroFige(String),
    #[error(
        "le découpage des séries par année ne peut changer qu'au 1er janvier d'une année où aucun document n'a encore été émis : choisissez une date de début au 1er janvier à venir"
    )]
    ChangementSerie,
    #[error("changement de statut impossible : {de} → {vers}")]
    Transition { de: String, vers: String },
    #[error("émission impossible : {0}")]
    Production(String),
    #[error(
        "journal d'audit altéré à l'entrée n° {0} : contactez le support avant toute autre opération"
    )]
    JournalAltere(i64),
    #[error("cette base a été créée par une version plus récente de Ristréo")]
    VersionInconnue,
    #[error("import CSV impossible : {0}")]
    Csv(String),
    #[error("sauvegarde refusée : {0}")]
    SauvegardeInvalide(String),
    #[error(
        "cette sauvegarde est plus ancienne que des documents déjà émis : la restaurer les ferait disparaître. Choisissez une sauvegarde plus récente."
    )]
    SauvegardePerime,
    #[error("plateforme agréée : {0}")]
    Pa(String),
    #[error("fichier inaccessible : {0}")]
    Fichier(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Unités initiales (J1.md) avec leur code UN/ECE Rec. 20.
const UNITES: [(&str, &str); 8] = [
    ("heure", "HUR"),
    ("jour", "DAY"),
    ("m", "MTR"),
    ("m²", "MTK"),
    ("m³", "MTQ"),
    ("unité", "C62"),
    ("forfait", "LS"),
    ("kg", "KGM"),
];

pub(crate) const MIGRATIONS: i64 = 13;

pub struct Base {
    conn: Connection,
}

impl Base {
    /// Ouvre (ou crée) la base et applique les migrations.
    pub fn ouvrir(chemin: &Path) -> Result<Base> {
        let conn = Connection::open(chemin)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Base::preparer(conn)
    }

    /// Comme `ouvrir`, mais une base d'une version antérieure est d'abord copiée vers
    /// `copie(version)` (ADR 0007 §3) : une migration qui échouerait laisse une copie intacte.
    pub fn ouvrir_avec_copie(chemin: &Path, copie: impl FnOnce(i64) -> PathBuf) -> Result<Base> {
        let conn = Connection::open(chemin)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > 0 && version < MIGRATIONS {
            conn.backup(
                rusqlite::MAIN_DB,
                copie(version),
                None::<fn(rusqlite::backup::Progress)>,
            )?;
        }
        Base::preparer(conn)
    }

    /// Base en mémoire, pour les tests.
    pub fn en_memoire() -> Result<Base> {
        Base::preparer(Connection::open_in_memory()?)
    }

    fn preparer(conn: Connection) -> Result<Base> {
        conn.busy_timeout(Duration::from_secs(10))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let mut base = Base { conn };
        base.migrer()?;
        Ok(base)
    }

    fn migrer(&mut self) -> Result<()> {
        let version: i64 = self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > MIGRATIONS {
            return Err(Error::VersionInconnue);
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if version < 1 {
            tx.execute_batch(include_str!("../migrations/0001_schema.sql"))?;
        }
        if version < 2 {
            // 0002 : lot de règles initial du domaine et unités.
            for regle in lire_lot(LOT_INITIAL)? {
                inserer_regle(&tx, &regle, "0002-initiales")?;
            }
            for (libelle, code) in UNITES {
                tx.execute(
                    "INSERT INTO unite (libelle, code_un) VALUES (?1, ?2)",
                    params![libelle, code],
                )?;
            }
        }
        if version < 3 {
            // 0003 : seuil F-16 et taux réduits travaux, sortis du code (ajout seul).
            for regle in lire_lot(LOT_0003)? {
                inserer_regle(&tx, &regle, "0003-seuils")?;
            }
        }
        if version < 4 {
            // 0004 : règles du J2 (avoirs, acomptes, situations, soldes, avenants, franchise).
            for regle in lire_lot(LOT_0004)? {
                inserer_regle(&tx, &regle, "0004-j2")?;
            }
        }
        if version < 5 {
            // 0005 : schéma du J2 (genre, liens, XML, logo figé) et durée de conservation.
            tx.execute_batch(include_str!("../migrations/0005_j2.sql"))?;
            for regle in lire_lot(LOT_0005)? {
                inserer_regle(&tx, &regle, "0005-conservation")?;
            }
        }
        if version < 6 {
            // 0006 : messages d'alerte de la franchise, sortis du code (ajout seul).
            for regle in lire_lot(LOT_0006)? {
                inserer_regle(&tx, &regle, "0006-franchise")?;
            }
        }
        if version < 7 {
            // 0007 : modèles d'e-mail et de relance, libellé des options, rappel e-invoicing.
            for regle in lire_lot(LOT_0007)? {
                inserer_regle(&tx, &regle, "0007-j3")?;
            }
        }
        if version < 8 {
            tx.execute_batch(include_str!("../migrations/0008_j3.sql"))?;
        }
        if version < 9 {
            // 0009 : plateforme agréée, e-reporting, statuts du cycle de vie (ajout seul).
            for regle in lire_lot(LOT_0009)? {
                inserer_regle(&tx, &regle, "0009-j4")?;
            }
        }
        if version < 10 {
            tx.execute_batch(include_str!("../migrations/0010_j4.sql"))?;
        }
        if version < 11 {
            // 0011 : choix [C] du J4 rendus configurables (ajout seul, nouvelles clés).
            for regle in lire_lot(LOT_0011)? {
                inserer_regle(&tx, &regle, "0011-j4-decisions")?;
            }
        }
        if version < 12 {
            // 0012 : taux d'intérêt légal des professionnels corrigé (même période, remplace 0002).
            for regle in lire_lot(LOT_0012)? {
                inserer_regle(&tx, &regle, "0012-correction-interet-legal")?;
            }
        }
        if version < 13 {
            // 0013 : date d'obligation de réception des factures électroniques (ajout seul).
            for regle in lire_lot(LOT_0013)? {
                inserer_regle(&tx, &regle, "0013-reception")?;
            }
        }
        tx.pragma_update(None, "user_version", MIGRATIONS)?;
        tx.commit()?;
        Ok(())
    }

    // --- Réglages (JSON, jamais de secret) ---

    pub fn reglage<T: DeserializeOwned>(&self, cle: &str) -> Result<Option<T>> {
        let donnees: Option<String> = self
            .conn
            .query_row("SELECT donnees FROM reglage WHERE cle = ?1", [cle], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(donnees.map(|d| serde_json::from_str(&d)).transpose()?)
    }

    pub fn enregistrer_reglage<T: Serialize>(&self, cle: &str, valeur: &T) -> Result<()> {
        self.conn.execute(
            "INSERT INTO reglage (cle, donnees) VALUES (?1, ?2)
             ON CONFLICT (cle) DO UPDATE SET donnees = excluded.donnees",
            params![cle, serde_json::to_string(valeur)?],
        )?;
        Ok(())
    }

    // --- Entreprise ---

    pub fn entreprise(&self) -> Result<Option<Entreprise>> {
        let donnees: Option<String> = self
            .conn
            .query_row("SELECT donnees FROM entreprise WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(donnees.map(|d| serde_json::from_str(&d)).transpose()?)
    }

    pub fn enregistrer_entreprise(&self, entreprise: &Entreprise) -> Result<()> {
        self.conn.execute(
            "INSERT INTO entreprise (id, donnees) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET donnees = excluded.donnees",
            [serde_json::to_string(entreprise)?],
        )?;
        Ok(())
    }

    pub fn logo(&self) -> Result<Option<Vec<u8>>> {
        Ok(self
            .conn
            .query_row("SELECT logo FROM entreprise WHERE id = 1", [], |r| r.get(0))
            .optional()?
            .flatten())
    }

    /// Le profil doit exister. `None` retire le logo.
    pub fn enregistrer_logo(&self, logo: Option<&[u8]>) -> Result<()> {
        match self
            .conn
            .execute("UPDATE entreprise SET logo = ?1 WHERE id = 1", [logo])?
        {
            0 => Err(Error::Introuvable),
            _ => Ok(()),
        }
    }

    // --- Clients ---

    pub fn enregistrer_client(&self, mut client: Client) -> Result<Client> {
        if client.id.is_nil() {
            client.id = Uuid::now_v7();
        }
        inserer_client(&self.conn, &client)?;
        Ok(client)
    }

    pub fn client(&self, id: Uuid) -> Result<Client> {
        let donnees: String = self
            .conn
            .query_row(
                "SELECT donnees FROM client WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Introuvable)?;
        Ok(serde_json::from_str(&donnees)?)
    }

    /// Recherche par nom, SIREN ou ville (vide : tous, par nom).
    pub fn chercher_clients(&self, recherche: &str) -> Result<Vec<Client>> {
        self.lister(
            "SELECT donnees FROM client
             WHERE nom LIKE ?1 OR siren LIKE ?1 OR ville LIKE ?1
             ORDER BY nom COLLATE NOCASE LIMIT 200",
            &motif(recherche),
        )
    }

    // --- Carte ---

    pub fn enregistrer_article(&self, mut article: Article) -> Result<Article> {
        if article.id.is_nil() {
            article.id = Uuid::now_v7();
        }
        self.conn.execute(
            "INSERT INTO article (id, designation, donnees) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO UPDATE SET designation = excluded.designation, donnees = excluded.donnees",
            params![
                article.id.to_string(),
                article.designation,
                serde_json::to_string(&article)?
            ],
        )?;
        Ok(article)
    }

    pub fn chercher_articles(&self, recherche: &str) -> Result<Vec<Article>> {
        self.lister(
            "SELECT donnees FROM article WHERE designation LIKE ?1
             ORDER BY designation COLLATE NOCASE LIMIT 500",
            &motif(recherche),
        )
    }

    /// Les documents gardent leur copie des lignes : supprimer un article ne les touche pas.
    pub fn supprimer_article(&self, id: Uuid) -> Result<()> {
        self.conn
            .execute("DELETE FROM article WHERE id = ?1", [id.to_string()])?;
        Ok(())
    }

    pub fn unites(&self) -> Result<Vec<Unite>> {
        let mut requete = self
            .conn
            .prepare("SELECT libelle, code_un FROM unite ORDER BY rowid")?;
        let unites = requete
            .query_map([], |r| {
                Ok(Unite {
                    libelle: r.get(0)?,
                    code_un: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(unites)
    }

    pub fn ajouter_unite(&self, unite: &Unite) -> Result<()> {
        self.conn.execute(
            "INSERT INTO unite (libelle, code_un) VALUES (?1, ?2)
             ON CONFLICT (libelle) DO UPDATE SET code_un = excluded.code_un",
            params![unite.libelle.trim(), unite.code_un.trim()],
        )?;
        Ok(())
    }

    // --- Mélanges ---

    pub fn enregistrer_melange(&self, mut melange: Melange) -> Result<Melange> {
        if melange.id.is_nil() {
            melange.id = Uuid::now_v7();
        }
        self.conn.execute(
            "INSERT INTO melange (id, nom, donnees) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO UPDATE SET nom = excluded.nom, donnees = excluded.donnees",
            params![
                melange.id.to_string(),
                melange.nom,
                serde_json::to_string(&melange)?
            ],
        )?;
        Ok(melange)
    }

    pub fn melanges(&self) -> Result<Vec<Melange>> {
        self.lister(
            "SELECT donnees FROM melange WHERE nom LIKE ?1 ORDER BY nom COLLATE NOCASE",
            "%",
        )
    }

    pub fn melange(&self, id: Uuid) -> Result<Melange> {
        let donnees: String = self
            .conn
            .query_row(
                "SELECT donnees FROM melange WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Introuvable)?;
        Ok(serde_json::from_str(&donnees)?)
    }

    pub fn supprimer_melange(&self, id: Uuid) -> Result<()> {
        self.conn
            .execute("DELETE FROM melange WHERE id = ?1", [id.to_string()])?;
        Ok(())
    }

    // --- Règles datées ---

    /// Toutes les règles, dans l'ordre d'ajout (la base fait foi à l'exécution).
    pub fn regles(&self) -> Result<Regles> {
        lire_regles(&self.conn)
    }

    /// Ajoute une valeur datée de l'utilisateur ; jamais de modification d'une ligne existante.
    pub fn ajouter_regle(&mut self, mut regle: Regle, horodatage: &str) -> Result<()> {
        regle.source = Source::Utilisateur;
        verifier_regle(&regle)?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        // Changer de découpage en cours d'année réutiliserait des numéros déjà attribués.
        if regle.cle == "numerotation.serie_par_annee" {
            use chrono::Datelike;
            let deja_emis: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM document WHERE numero IS NOT NULL AND date_emission >= ?1)",
                [regle.valide_du.to_string()],
                |r| r.get(0),
            )?;
            if regle.valide_du.ordinal() != 1 || deja_emis {
                return Err(Error::ChangementSerie);
            }
        }
        inserer_regle(&tx, &regle, "utilisateur")?;
        journal::ajouter(
            &tx,
            horodatage,
            "regle_ajoutee",
            None,
            &serde_json::to_string(&regle)?,
        )?;
        tx.commit()?;
        Ok(())
    }

    fn lister<T: DeserializeOwned>(&self, sql: &str, parametre: &str) -> Result<Vec<T>> {
        let mut requete = self.conn.prepare(sql)?;
        let lignes = requete
            .query_map([parametre], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .iter()
            .map(|d| serde_json::from_str(d).map_err(Error::from))
            .collect()
    }
}

/// `%texte%` pour `LIKE`.
fn motif(recherche: &str) -> String {
    format!("%{}%", recherche.trim())
}

/// Crée ou remplace une fiche client (identifiant déjà attribué).
fn inserer_client(conn: &Connection, client: &Client) -> Result<()> {
    let ville = client.adresse_facturation().map(|a| a.ville.clone());
    conn.execute(
        "INSERT INTO client (id, nom, siren, ville, donnees) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (id) DO UPDATE SET nom = excluded.nom, siren = excluded.siren,
             ville = excluded.ville, donnees = excluded.donnees",
        params![
            client.id.to_string(),
            client.nom,
            client.siren,
            ville,
            serde_json::to_string(client)?
        ],
    )?;
    Ok(())
}

fn inserer_regle(conn: &Connection, regle: &Regle, lot: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO regle (cle, valide_du, valide_au, valeur, source, lot) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            regle.cle,
            regle.valide_du.to_string(),
            regle.valide_au.map(|d| d.to_string()),
            regle.valeur,
            code(&regle.source)?,
            lot
        ],
    )?;
    Ok(())
}

fn lire_regles(conn: &Connection) -> Result<Regles> {
    let mut requete =
        conn.prepare("SELECT cle, valide_du, valide_au, valeur, source FROM regle ORDER BY id")?;
    let lignes = requete
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let regles = lignes
        .into_iter()
        .map(|(cle, du, au, valeur, source)| {
            Ok(Regle {
                cle,
                valide_du: date(&du)?,
                valide_au: au.as_deref().map(date).transpose()?,
                valeur,
                source: depuis_code(&source)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Regles::new(regles))
}

fn date(texte: &str) -> Result<chrono::NaiveDate> {
    texte
        .parse()
        .map_err(|_| Error::Production(format!("date illisible en base : {texte}")))
}

/// Valeur `serde` d'une énumération sans données (« main_oeuvre »…).
fn code<T: Serialize>(valeur: &T) -> Result<String> {
    Ok(serde_json::to_string(valeur)?.trim_matches('"').to_string())
}

fn depuis_code<T: DeserializeOwned>(code: &str) -> Result<T> {
    Ok(serde_json::from_value(serde_json::Value::String(
        code.into(),
    ))?)
}
