//! Brouillons, émission numérotée (devis envoyé, facture validée), statuts.

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use rust_decimal::Decimal;
use uuid::Uuid;

use ristreo_domaine::{
    CumulAnnuel, Document, DocumentFige, Entreprise, FactureLiee, FiltreDocuments, GenreLigne,
    Ligne, NatureFacture, Regles, ResumeDocument, Serie, Statut, TypeDocument, calculer_totaux,
    sans_tva,
};

use crate::journal::{self, sha256_hex};
use crate::{Base, Error, Result, code, date, depuis_code, lire_regles};

/// Date (`AAAA-MM-JJ`) du premier envoi d'un document `d` noté au journal. Un devis validé reste
/// au statut `envoye` (verrouillé, DEVIS §9) : seul ce calcul dit s'il est parti. L'horodatage est
/// l'heure locale avec son décalage (RFC 3339) : le jour retenu est celui du fuseau de l'envoi.
const ENVOYE_LE: &str = "(SELECT MIN(substr(j.horodatage, 1, 10)) FROM journal j
    WHERE j.document_id = d.id AND j.evenement = 'envoi'
      AND json_extract(j.donnees, '$.genre') = 'document')";

/// Ce que reçoit la production du document figé, lu dans la transaction d'émission.
pub struct Emission<'a> {
    pub document: &'a Document,
    pub entreprise: &'a Entreprise,
    pub logo: Option<&'a [u8]>,
    /// Empreinte du logo, à écrire dans le figé (`DocumentFige::logo_sha256`).
    pub logo_sha256: Option<&'a str>,
    pub regles: &'a Regles,
    pub numero: &'a str,
    /// Facture en franchise : chiffre d'affaires de l'année avant ce document (FACTURE §4.1).
    pub cumul_franchise: CumulAnnuel,
    /// Avoir : facture d'origine figée et total TTC des avoirs déjà émis sur elle.
    pub origine: Option<(DocumentFige, rust_decimal::Decimal)>,
}

/// Document figé (JSON), PDF et, pour une facture ou un avoir, XML CII joint.
pub struct Production {
    pub fige: String,
    pub pdf: Vec<u8>,
    pub xml: Option<Vec<u8>>,
    /// Dépôt auprès de la plateforme agréée mis en file dans la transaction d'émission (J4).
    pub depot_pa: bool,
}

/// Genre stocké : distingue l'avoir (type SQL « facture ») et la nature d'une facture.
fn genre_code(d: &Document) -> Option<&'static str> {
    match (d.type_document, d.nature_facture) {
        (TypeDocument::Avoir, _) => Some("avoir"),
        (TypeDocument::Devis, _) | (_, NatureFacture::Normale) => None,
        (_, NatureFacture::Acompte) => Some("acompte"),
        (_, NatureFacture::Situation) => Some("situation"),
        (_, NatureFacture::Solde) => Some("solde"),
    }
}

fn depuis_genre(t: &str, genre: Option<&str>) -> (TypeDocument, NatureFacture) {
    match (t, genre) {
        ("devis", _) => (TypeDocument::Devis, NatureFacture::Normale),
        (_, Some("avoir")) => (TypeDocument::Avoir, NatureFacture::Normale),
        (_, Some("acompte")) => (TypeDocument::Facture, NatureFacture::Acompte),
        (_, Some("situation")) => (TypeDocument::Facture, NatureFacture::Situation),
        (_, Some("solde")) => (TypeDocument::Facture, NatureFacture::Solde),
        _ => (TypeDocument::Facture, NatureFacture::Normale),
    }
}

fn type_code(t: TypeDocument) -> &'static str {
    match t {
        TypeDocument::Devis => "devis",
        TypeDocument::Facture | TypeDocument::Avoir => "facture",
    }
}

fn lire_document(conn: &Connection, id: Uuid) -> Result<Document> {
    let (entete, numero, statut, options): (String, Option<String>, String, Option<String>) = conn
        .query_row(
            "SELECT entete, numero, statut, options_retenues FROM document WHERE id = ?1",
            [id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or(Error::Introuvable)?;
    let mut document: Document = serde_json::from_str(&entete)?;
    document.id = id;
    document.numero = numero;
    document.statut = Statut::depuis_code(&statut).ok_or(Error::Introuvable)?;
    if document.statut != Statut::Brouillon {
        document.options_retenues = match options {
            Some(o) => serde_json::from_str(&o)?,
            None => Vec::new(),
        };
    }
    let mut requete = conn.prepare(
        "SELECT genre, designation, description, quantite, unite, code_unite, prix_unitaire_ht,
                taux_tva, nature, remise_pct, categorie_travaux, garantie_conformite, reference,
                optionnelle
         FROM ligne WHERE document_id = ?1 ORDER BY position",
    )?;
    let brutes = requete
        .query_map([id.to_string()], LigneBrute::lire)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    document.lignes = brutes
        .into_iter()
        .map(LigneBrute::en_ligne)
        .collect::<Result<_>>()?;
    Ok(document)
}

/// Ligne telle que stockée (montants en TEXT).
struct LigneBrute {
    genre: String,
    designation: String,
    description: Option<String>,
    quantite: String,
    unite: String,
    code_unite: String,
    prix: String,
    taux: Option<String>,
    nature: String,
    remise: Option<String>,
    categorie: Option<String>,
    garantie: bool,
    reference: Option<String>,
    optionnelle: bool,
}

impl LigneBrute {
    fn lire(r: &Row) -> rusqlite::Result<Self> {
        Ok(LigneBrute {
            genre: r.get(0)?,
            designation: r.get(1)?,
            description: r.get(2)?,
            quantite: r.get(3)?,
            unite: r.get(4)?,
            code_unite: r.get(5)?,
            prix: r.get(6)?,
            taux: r.get(7)?,
            nature: r.get(8)?,
            remise: r.get(9)?,
            categorie: r.get(10)?,
            garantie: r.get(11)?,
            reference: r.get(12)?,
            optionnelle: r.get(13)?,
        })
    }

    fn en_ligne(self) -> Result<Ligne> {
        let dec = |t: &str| {
            t.parse::<Decimal>()
                .map_err(|_| Error::Production(format!("montant illisible en base : {t}")))
        };
        Ok(Ligne {
            genre: depuis_code::<GenreLigne>(&self.genre)?,
            designation: self.designation,
            description: self.description,
            quantite: dec(&self.quantite)?,
            unite: self.unite,
            code_unite: self.code_unite,
            prix_unitaire_ht: dec(&self.prix)?,
            taux_tva: self.taux.as_deref().map(dec).transpose()?,
            nature: depuis_code(&self.nature)?,
            remise_pct: self.remise.as_deref().map(dec).transpose()?,
            categorie_travaux: self.categorie.as_deref().map(depuis_code).transpose()?,
            garantie_conformite: self.garantie,
            reference: self.reference,
            optionnelle: self.optionnelle,
            // Les formules restent dans le Mélange : une ligne de document est une copie calculée.
            formule: None,
        })
    }
}

impl Base {
    /// Crée ou met à jour un brouillon (en-tête et lignes) ; refusé si le document est émis.
    pub fn enregistrer_brouillon(
        &mut self,
        mut document: Document,
        horodatage: &str,
    ) -> Result<Document> {
        if document.id.is_nil() {
            document.id = Uuid::now_v7();
        }
        if !document.est_brouillon() || document.numero.is_some() {
            return Err(Error::DocumentVerrouille);
        }
        let entreprise = self.entreprise()?.unwrap_or_default();
        let totaux = calculer_totaux(
            &document.lignes,
            document.remise_globale.as_ref(),
            sans_tva(&entreprise, &document),
        );
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let statut: Option<String> = tx
            .query_row(
                "SELECT statut FROM document WHERE id = ?1",
                [document.id.to_string()],
                |r| r.get(0),
            )
            .optional()?;
        if statut.is_some_and(|s| s != "brouillon") {
            return Err(Error::DocumentVerrouille);
        }
        let mut entete = document.clone();
        entete.lignes.clear();
        let id = document.id.to_string();
        let client = document.client.as_ref();
        tx.execute(
            "INSERT INTO document (id, type, statut, client_id, client_nom, date_emission, date_echeance,
                 date_validite, total_ht, total_ttc, entete, devis_origine_id, version_de_id, modifie_le,
                 genre, origine_id)
             VALUES (?1, ?2, 'brouillon', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             ON CONFLICT (id) DO UPDATE SET type = excluded.type, client_id = excluded.client_id,
                 client_nom = excluded.client_nom, date_emission = excluded.date_emission,
                 date_echeance = excluded.date_echeance, date_validite = excluded.date_validite,
                 total_ht = excluded.total_ht, total_ttc = excluded.total_ttc, entete = excluded.entete,
                 devis_origine_id = excluded.devis_origine_id, version_de_id = excluded.version_de_id,
                 modifie_le = excluded.modifie_le, genre = excluded.genre, origine_id = excluded.origine_id",
            params![
                id,
                type_code(document.type_document),
                client.filter(|c| !c.id.is_nil()).map(|c| c.id.to_string()),
                client.map(|c| c.nom.clone()),
                document.date_emission.to_string(),
                (document.type_document == TypeDocument::Facture)
                    .then(|| document.date_echeance().to_string()),
                document.date_validite.map(|d| d.to_string()),
                totaux.total_ht.to_string(),
                totaux.total_ttc.to_string(),
                serde_json::to_string(&entete)?,
                document.devis_origine.map(|i| i.to_string()),
                document.version_de.map(|i| i.to_string()),
                horodatage,
                genre_code(&document),
                document
                    .facture_origine
                    .as_ref()
                    .or(document.avenant_de.as_ref())
                    .map(|r| r.id.to_string()),
            ],
        )?;
        tx.execute("DELETE FROM ligne WHERE document_id = ?1", [&id])?;
        for (position, l) in document.lignes.iter().enumerate() {
            tx.execute(
                "INSERT INTO ligne (document_id, position, genre, designation, description, quantite, unite,
                     code_unite, prix_unitaire_ht, taux_tva, nature, remise_pct, categorie_travaux,
                     garantie_conformite, reference, optionnelle)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    id,
                    position as i64,
                    code(&l.genre)?,
                    l.designation,
                    l.description,
                    l.quantite.to_string(),
                    l.unite,
                    l.code_unite,
                    l.prix_unitaire_ht.to_string(),
                    l.taux_tva.map(|t| t.to_string()),
                    code(&l.nature)?,
                    l.remise_pct.map(|r| r.to_string()),
                    l.categorie_travaux.map(|c| code(&c)).transpose()?,
                    l.garantie_conformite,
                    l.reference,
                    l.optionnelle,
                ],
            )?;
        }
        tx.commit()?;
        Ok(document)
    }

    pub fn document(&self, id: Uuid) -> Result<Document> {
        lire_document(&self.conn, id)
    }

    /// Supprime un brouillon (jamais un document émis : refusé aussi par la base).
    pub fn supprimer_brouillon(&mut self, id: Uuid) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let statut: String = tx
            .query_row(
                "SELECT statut FROM document WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Introuvable)?;
        if statut != "brouillon" {
            return Err(Error::DocumentVerrouille);
        }
        tx.execute("DELETE FROM ligne WHERE document_id = ?1", [id.to_string()])?;
        tx.execute("DELETE FROM document WHERE id = ?1", [id.to_string()])?;
        tx.commit()?;
        Ok(())
    }

    pub fn documents(&self, filtre: &FiltreDocuments) -> Result<Vec<ResumeDocument>> {
        let mut resumes = self.resumes(filtre, 500)?;
        for r in resumes.iter_mut().filter(|r| r.numero.is_some()) {
            r.pa = self.etat_pa(r.id)?;
        }
        Ok(resumes)
    }

    fn resumes(&self, filtre: &FiltreDocuments, limite: i64) -> Result<Vec<ResumeDocument>> {
        let recherche = format!("%{}%", filtre.recherche.as_deref().unwrap_or("").trim());
        // Avoir : type SQL « facture », genre « avoir ».
        let (type_sql, avoir) = match filtre.type_document {
            None => (None, None),
            Some(TypeDocument::Devis) => (Some("devis"), None),
            Some(TypeDocument::Facture) => (Some("facture"), Some(false)),
            Some(TypeDocument::Avoir) => (Some("facture"), Some(true)),
        };
        let mut requete = self.conn.prepare(
            &format!("SELECT id, type, numero, statut, client_id, client_nom, date_emission, date_validite, total_ttc, genre,
             {ENVOYE_LE}
             FROM document d
             WHERE (?1 IS NULL OR type = ?1) AND (?2 IS NULL OR client_id = ?2)
               AND (IFNULL(numero, '') LIKE ?3 OR IFNULL(client_nom, '') LIKE ?3)
               AND (?4 IS NULL OR (IFNULL(genre, '') = 'avoir') = ?4)
             ORDER BY date_emission DESC, modifie_le DESC LIMIT ?5"),
        )?;
        let lignes = requete
            .query_map(
                params![
                    type_sql,
                    filtre.client_id.map(|i| i.to_string()),
                    recherche,
                    avoir,
                    limite
                ],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, Option<String>>(7)?,
                        r.get::<_, String>(8)?,
                        r.get::<_, Option<String>>(9)?,
                        r.get::<_, Option<String>>(10)?,
                    ))
                },
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let avoirs = avoirs_par_facture(&self.conn)?;
        lignes
            .into_iter()
            .map(
                |(
                    id,
                    t,
                    numero,
                    statut,
                    client_id,
                    client_nom,
                    emission,
                    validite,
                    ttc,
                    genre,
                    envoye,
                )| {
                    let (type_document, nature_facture) = depuis_genre(&t, genre.as_deref());
                    Ok(ResumeDocument {
                        avoirs_ttc: avoirs.get(&id).copied().unwrap_or_default(),
                        id: id.parse().map_err(|_| Error::Introuvable)?,
                        type_document,
                        numero,
                        statut: Statut::depuis_code(&statut).ok_or(Error::Introuvable)?,
                        client_id: client_id.and_then(|c| c.parse().ok()),
                        client_nom,
                        date_emission: date(&emission)?,
                        date_validite: validite.as_deref().map(date).transpose()?,
                        total_ttc: decimal(&ttc)?,
                        nature_facture,
                        pa: None,
                        envoye_le: envoye.as_deref().map(date).transpose()?,
                    })
                },
            )
            .collect()
    }

    /// Date du premier envoi du document (voir [`ResumeDocument::envoye_le`]).
    pub fn envoye_le(&self, id: Uuid) -> Result<Option<NaiveDate>> {
        let envoye: Option<String> = self
            .conn
            .query_row(
                &format!("SELECT {ENVOYE_LE} FROM document d WHERE d.id = ?1"),
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        envoye.as_deref().map(date).transpose()
    }

    /// Factures validées émises sur un devis (acompte, situations, factures totales), chacune
    /// avec ses bases nettes des avoirs qui la visent (FACTURE §7).
    pub fn factures_liees(&self, devis_id: Uuid) -> Result<Vec<FactureLiee>> {
        factures_liees(&self.conn, devis_id)
    }

    /// Avoirs validés d'une facture, figés.
    pub fn avoirs_de(&self, facture_id: Uuid) -> Result<Vec<DocumentFige>> {
        avoirs_de(&self.conn, facture_id)
    }

    /// Chiffre d'affaires HT de l'année de `jour`, par nature, avoirs déduits (FACTURE §4.1).
    pub fn cumul_annuel(&self, jour: NaiveDate) -> Result<CumulAnnuel> {
        cumul_annuel(&self.conn, jour)
    }

    /// Document figé d'un document émis.
    pub fn document_fige(&self, id: Uuid) -> Result<DocumentFige> {
        let fige = self.fige(id)?.ok_or(Error::Introuvable)?;
        Ok(serde_json::from_str(&fige)?)
    }

    /// Logo imprimé sur un document émis, par son empreinte.
    pub fn logo_fige(&self, sha256: &str) -> Result<Option<Vec<u8>>> {
        Ok(self
            .conn
            .query_row(
                "SELECT octets FROM logo_fige WHERE sha256 = ?1",
                [sha256],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// XML CII stocké à la validation d'une facture ou d'un avoir.
    pub fn xml(&self, id: Uuid) -> Result<Option<Vec<u8>>> {
        Ok(self
            .conn
            .query_row(
                "SELECT xml FROM document WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Émet le brouillon : devis → envoyé (série D), facture → validée (série F).
    /// Dans une seule transaction `BEGIN IMMEDIATE` : numéro suivant de la série, contrôle de
    /// la date, production du figé et du PDF, écriture, journal chaîné. Toute erreur annule tout :
    /// aucun numéro n'est consommé.
    pub fn emettre(
        &mut self,
        id: Uuid,
        horodatage: &str,
        produire: impl FnOnce(Emission<'_>) -> std::result::Result<Production, String>,
    ) -> Result<String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let document = lire_document(&tx, id)?;
        if !document.est_brouillon() {
            return Err(Error::DocumentVerrouille);
        }
        let regles = lire_regles(&tx)?;
        let entreprise: Entreprise = tx
            .query_row("SELECT donnees FROM entreprise WHERE id = 1", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .map(|d| serde_json::from_str(&d))
            .transpose()?
            .ok_or(Error::Production(
                "le profil de l'entreprise n'est pas renseigné".into(),
            ))?;
        let logo: Option<Vec<u8>> = tx
            .query_row("SELECT logo FROM entreprise WHERE id = 1", [], |r| r.get(0))
            .optional()?
            .flatten();
        let logo_sha256 = logo.as_deref().map(sha256_hex);
        let (cumul_franchise, origine) = liens_a_l_emission(&tx, &document, &entreprise)?;

        let date_emission = document.date_emission;
        let prefixe = document.type_document.code_serie();
        let par_annee = regles.oui("numerotation.serie_par_annee", date_emission)?;
        let code_serie = if par_annee {
            format!("{prefixe}{}", date_emission.year())
        } else {
            prefixe.to_string()
        };
        tx.execute(
            "INSERT INTO serie (code, prochain) VALUES (?1, 1) ON CONFLICT (code) DO NOTHING",
            [&code_serie],
        )?;
        let (prochain, derniere): (i64, Option<String>) = tx.query_row(
            "SELECT prochain, derniere_date FROM serie WHERE code = ?1",
            [&code_serie],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if let Some(derniere) = derniere.as_deref().map(date).transpose()?
            && date_emission < derniere
        {
            return Err(Error::DateAnterieure {
                date: date_emission.format("%d/%m/%Y").to_string(),
                derniere: derniere.format("%d/%m/%Y").to_string(),
            });
        }
        let numero = format!("{prefixe}{}-{prochain:06}", date_emission.year());

        let production = produire(Emission {
            document: &document,
            entreprise: &entreprise,
            logo: logo.as_deref(),
            logo_sha256: logo_sha256.as_deref(),
            regles: &regles,
            numero: &numero,
            cumul_franchise,
            origine,
        })
        .map_err(Error::Production)?;
        if let (Some(octets), Some(sha)) = (&logo, &logo_sha256) {
            tx.execute(
                "INSERT OR IGNORE INTO logo_fige (sha256, octets) VALUES (?1, ?2)",
                params![sha, octets],
            )?;
        }

        tx.execute(
            "UPDATE serie SET prochain = ?1, derniere_date = ?2 WHERE code = ?3",
            params![prochain + 1, date_emission.to_string(), code_serie],
        )?;
        let mut donnees = serde_json::json!({
            "numero": numero,
            "sha256_fige": sha256_hex(production.fige.as_bytes()),
            "sha256_pdf": sha256_hex(&production.pdf),
        });
        if let Some(xml) = &production.xml {
            donnees["sha256_xml"] = sha256_hex(xml).into();
        }
        let donnees = donnees.to_string();
        let empreinte =
            journal::ajouter(&tx, horodatage, "emission", Some(&id.to_string()), &donnees)?;
        let statut = match document.type_document {
            TypeDocument::Devis => Statut::Envoye,
            TypeDocument::Facture | TypeDocument::Avoir => Statut::Validee,
        };
        tx.execute(
            "UPDATE document SET numero = ?1, statut = ?2, fige = ?3, pdf = ?4, empreinte = ?5, modifie_le = ?6,
                 xml = ?7
             WHERE id = ?8",
            params![
                numero,
                statut.code(),
                production.fige,
                production.pdf,
                empreinte,
                horodatage,
                production.xml,
                id.to_string()
            ],
        )?;
        if production.depot_pa {
            crate::pa::mettre_en_file(&tx, "depot", Some(id), None, "{}", horodatage)?;
        }
        tx.commit()?;
        Ok(numero)
    }

    /// Statut posé à la main : envoyé → accepté / refusé, validée → payée.
    pub fn changer_statut(&mut self, id: Uuid, vers: Statut, horodatage: &str) -> Result<()> {
        if vers == Statut::Accepte {
            return self.accepter_devis(id, &[], horodatage);
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let de: String = tx
            .query_row(
                "SELECT statut FROM document WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Introuvable)?;
        let permis = Statut::depuis_code(&de).is_some_and(|s| s.transition_manuelle_permise(vers));
        if !permis {
            return Err(Error::Transition {
                de,
                vers: vers.code().into(),
            });
        }
        tx.execute(
            "UPDATE document SET statut = ?1, modifie_le = ?2 WHERE id = ?3",
            params![vers.code(), horodatage, id.to_string()],
        )?;
        journal::ajouter(
            &tx,
            horodatage,
            "statut",
            Some(&id.to_string()),
            &serde_json::json!({ "de": de, "vers": vers.code() }).to_string(),
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Acceptation d'un devis envoyé avec les options retenues par le client (DEVIS §9) : statut
    /// et options posés dans la même requête, puis immuables (déclencheur `document_immuable_j3`).
    pub fn accepter_devis(&mut self, id: Uuid, options: &[usize], horodatage: &str) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let document = lire_document(&tx, id)?;
        if !document.statut.transition_manuelle_permise(Statut::Accepte) {
            return Err(Error::Transition {
                de: document.statut.code().into(),
                vers: Statut::Accepte.code().into(),
            });
        }
        document.verifier_options(options)?;
        let mut options = options.to_vec();
        options.sort_unstable();
        let json = serde_json::to_string(&options)?;
        tx.execute(
            "UPDATE document SET statut = 'accepte', options_retenues = ?1, modifie_le = ?2 WHERE id = ?3",
            params![json, horodatage, id.to_string()],
        )?;
        journal::ajouter(
            &tx,
            horodatage,
            "statut",
            Some(&id.to_string()),
            &serde_json::json!({ "de": "envoye", "vers": "accepte", "options": options })
                .to_string(),
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Factures (hors avoirs) validées, non payées, échéance dépassée au `jour`, reste dû positif.
    pub fn factures_echues(&self, jour: NaiveDate) -> Result<Vec<ResumeDocument>> {
        let filtre = FiltreDocuments {
            type_document: Some(TypeDocument::Facture),
            ..FiltreDocuments::default()
        };
        let echeances: std::collections::HashMap<String, String> = {
            let mut r = self.conn.prepare(
                "SELECT id, date_echeance FROM document
                 WHERE type = 'facture' AND statut = 'validee' AND IFNULL(genre, '') <> 'avoir'
                   AND date_echeance < ?1",
            )?;
            r.query_map([jour.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?
        };
        Ok(self
            .resumes(&filtre, -1)?
            .into_iter()
            .filter(|d| echeances.contains_key(&d.id.to_string()) && d.reste_du() > Decimal::ZERO)
            .collect())
    }

    /// Document figé (JSON tel que stocké) d'un document émis.
    pub fn fige(&self, id: Uuid) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT fige FROM document WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    /// PDF stocké à l'émission.
    pub fn pdf(&self, id: Uuid) -> Result<Option<Vec<u8>>> {
        Ok(self
            .conn
            .query_row(
                "SELECT pdf FROM document WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    pub fn series(&self) -> Result<Vec<Serie>> {
        let mut requete = self.conn.prepare(
            "SELECT code, prochain, premier_fixe, derniere_date FROM serie ORDER BY code",
        )?;
        let lignes = requete
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, bool>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .into_iter()
            .map(|(code, prochain, premier_fixe, derniere)| {
                Ok(Serie {
                    code,
                    prochain,
                    premier_fixe,
                    derniere_date: derniere.as_deref().map(date).transpose()?,
                })
            })
            .collect()
    }

    /// Reprise d'un autre outil : premier numéro de la série, une seule fois, avant toute attribution.
    pub fn definir_premier_numero(
        &mut self,
        code_serie: &str,
        premier: i64,
        horodatage: &str,
    ) -> Result<()> {
        if premier < 1 {
            return Err(Error::PremierNumeroFige(code_serie.into()));
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let actuel: Option<(i64, bool)> = tx
            .query_row(
                "SELECT prochain, premier_fixe FROM serie WHERE code = ?1",
                [code_serie],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if actuel.is_some_and(|(prochain, fixe)| fixe || prochain != 1) {
            return Err(Error::PremierNumeroFige(code_serie.into()));
        }
        tx.execute(
            "INSERT INTO serie (code, prochain, premier_fixe) VALUES (?1, ?2, 1)
             ON CONFLICT (code) DO UPDATE SET prochain = excluded.prochain, premier_fixe = 1",
            params![code_serie, premier],
        )?;
        journal::ajouter(
            &tx,
            horodatage,
            "premier_numero",
            None,
            &serde_json::json!({ "serie": code_serie, "premier": premier }).to_string(),
        )?;
        tx.commit()?;
        Ok(())
    }
}

pub(crate) fn decimal(texte: &str) -> Result<Decimal> {
    texte
        .parse()
        .map_err(|_| Error::Production(format!("montant illisible en base : {texte}")))
}

/// Figés des documents validés répondant à `condition` (SQL sur `document`).
fn figes(conn: &Connection, condition: &str, parametre: &str) -> Result<Vec<DocumentFige>> {
    let mut requete = conn.prepare(&format!(
        "SELECT fige FROM document WHERE statut IN ('validee', 'payee') AND fige IS NOT NULL AND {condition}
         ORDER BY numero"
    ))?;
    let lignes = requete
        .query_map([parametre], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    lignes
        .iter()
        .map(|f| serde_json::from_str(f).map_err(Error::from))
        .collect()
}

/// Total TTC des avoirs validés, par facture d'origine (calcul décimal, jamais `SUM` SQL en flottant).
fn avoirs_par_facture(conn: &Connection) -> Result<std::collections::HashMap<String, Decimal>> {
    let mut requete = conn.prepare(
        "SELECT origine_id, total_ttc FROM document
         WHERE genre = 'avoir' AND statut IN ('validee', 'payee') AND origine_id IS NOT NULL",
    )?;
    let lignes = requete
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut totaux = std::collections::HashMap::new();
    for (origine, ttc) in lignes {
        *totaux.entry(origine).or_insert(Decimal::ZERO) += decimal(&ttc)?;
    }
    Ok(totaux)
}

fn avoirs_de(conn: &Connection, facture_id: Uuid) -> Result<Vec<DocumentFige>> {
    figes(
        conn,
        "genre = 'avoir' AND origine_id = ?1",
        &facture_id.to_string(),
    )
}

fn factures_liees(conn: &Connection, devis_id: Uuid) -> Result<Vec<FactureLiee>> {
    figes(
        conn,
        "type = 'facture' AND IFNULL(genre, '') <> 'avoir' AND devis_origine_id = ?1",
        &devis_id.to_string(),
    )?
    .iter()
    .map(|f| {
        let avoirs = avoirs_de(conn, f.document.id)?;
        FactureLiee::depuis(f, &avoirs).ok_or(Error::Introuvable)
    })
    .collect()
}

fn cumul_annuel(conn: &Connection, jour: NaiveDate) -> Result<CumulAnnuel> {
    let annee = format!("{}-%", jour.year());
    Ok(CumulAnnuel::depuis(
        &figes(conn, "type = 'facture' AND date_emission LIKE ?1", &annee)?,
        jour,
    ))
}

type Liens = (CumulAnnuel, Option<(DocumentFige, Decimal)>);

/// Données liées lues dans la transaction d'émission : cumul de franchise, facture d'origine
/// d'un avoir ; refuse une situation ou un solde dont les factures déduites ne sont plus à jour.
fn liens_a_l_emission(conn: &Connection, doc: &Document, entreprise: &Entreprise) -> Result<Liens> {
    let cumul = if doc.type_document == TypeDocument::Facture
        && entreprise.en_franchise_au(doc.date_emission)
    {
        cumul_annuel(conn, doc.date_emission)?
    } else {
        CumulAnnuel::default()
    };
    let origine = match (&doc.type_document, &doc.facture_origine) {
        (TypeDocument::Avoir, Some(r)) => {
            let fige: Option<String> = conn
                .query_row(
                    "SELECT fige FROM document WHERE id = ?1 AND type = 'facture'
                     AND IFNULL(genre, '') <> 'avoir' AND statut IN ('validee', 'payee')",
                    [r.id.to_string()],
                    |row| row.get(0),
                )
                .optional()?
                .flatten();
            let fige: DocumentFige = serde_json::from_str(&fige.ok_or_else(|| {
                Error::Production(format!(
                    "la facture d'origine n° {} est introuvable ou n'est pas validée",
                    r.numero
                ))
            })?)?;
            // Un acompte ou une situation déjà déduits d'une facture suivante se corrigent par
            // un avoir sur cette dernière, sinon le cumul facturé du devis serait faussé.
            if let Some(devis) = fige.document.devis_origine {
                let suivantes = figes(
                    conn,
                    "type = 'facture' AND IFNULL(genre, '') <> 'avoir' AND devis_origine_id = ?1",
                    &devis.to_string(),
                )?;
                if let Some(f) = suivantes
                    .iter()
                    .find(|f| f.document.factures_deduites.iter().any(|d| d.id == r.id))
                {
                    return Err(Error::Production(format!(
                        "la facture n° {} est déjà déduite de la facture n° {} : établissez l'avoir sur cette dernière",
                        r.numero,
                        f.numero().unwrap_or_default()
                    )));
                }
            }
            let deja: Decimal = avoirs_de(conn, r.id)?
                .iter()
                .map(|a| a.totaux.total_ttc)
                .sum();
            Some((fige, deja))
        }
        _ => None,
    };
    if doc.type_document == TypeDocument::Facture
        && let Some(devis_id) = doc.devis_origine
    {
        let devis = lire_document(conn, devis_id)?;
        ristreo_domaine::controler_facture_de_devis(&devis, &factures_liees(conn, devis_id)?, doc)
            .map_err(|e| Error::Production(e.to_string()))?;
    }
    if matches!(
        doc.nature_facture,
        NatureFacture::Situation | NatureFacture::Solde
    ) && let Some(devis) = doc.devis_origine
    {
        let mut attendues: Vec<String> = factures_liees(conn, devis)?
            .into_iter()
            .filter(|f| !f.total_ht().is_zero())
            .map(|f| f.reference.numero)
            .collect();
        let mut deduites: Vec<String> = doc
            .factures_deduites
            .iter()
            .map(|r| r.numero.clone())
            .collect();
        attendues.sort();
        deduites.sort();
        if attendues != deduites {
            return Err(Error::Production(
                "les factures déjà émises sur ce devis ont changé depuis la préparation de cette facture : supprimez ce brouillon et recréez-le depuis le devis".into(),
            ));
        }
    }
    Ok((cumul, origine))
}
