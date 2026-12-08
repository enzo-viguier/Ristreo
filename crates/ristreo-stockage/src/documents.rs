//! Brouillons, émission numérotée (devis envoyé, facture validée), statuts.

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use ristreo_domaine::{
    Document, Entreprise, GenreLigne, Ligne, Regles, Statut, TypeDocument, calculer_totaux,
    sans_tva,
};

use crate::journal::{self, sha256_hex};
use crate::{Base, Error, Result, code, date, depuis_code, lire_regles};

/// Ligne de liste : de quoi afficher et chercher sans charger le document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeDocument {
    pub id: Uuid,
    pub type_document: TypeDocument,
    pub numero: Option<String>,
    pub statut: Statut,
    pub client_id: Option<Uuid>,
    pub client_nom: Option<String>,
    pub date_emission: NaiveDate,
    pub date_validite: Option<NaiveDate>,
    pub total_ttc: Decimal,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FiltreDocuments {
    pub type_document: Option<TypeDocument>,
    pub client_id: Option<Uuid>,
    /// Numéro ou nom du client.
    pub recherche: Option<String>,
}

/// État d'une série de numérotation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Serie {
    pub code: String,
    pub prochain: i64,
    pub premier_fixe: bool,
    pub derniere_date: Option<NaiveDate>,
}

/// Ce que reçoit la production du document figé, lu dans la transaction d'émission.
pub struct Emission<'a> {
    pub document: &'a Document,
    pub entreprise: &'a Entreprise,
    pub logo: Option<&'a [u8]>,
    pub regles: &'a Regles,
    pub numero: &'a str,
}

/// Document figé (JSON) et PDF produits pour l'émission.
pub struct Production {
    pub fige: String,
    pub pdf: Vec<u8>,
}

fn type_code(t: TypeDocument) -> &'static str {
    match t {
        TypeDocument::Devis => "devis",
        TypeDocument::Facture => "facture",
    }
}

fn lire_document(conn: &Connection, id: Uuid) -> Result<Document> {
    let (entete, numero, statut): (String, Option<String>, String) = conn
        .query_row(
            "SELECT entete, numero, statut FROM document WHERE id = ?1",
            [id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Error::Introuvable)?;
    let mut document: Document = serde_json::from_str(&entete)?;
    document.id = id;
    document.numero = numero;
    document.statut = Statut::depuis_code(&statut).ok_or(Error::Introuvable)?;
    let mut requete = conn.prepare(
        "SELECT genre, designation, description, quantite, unite, code_unite, prix_unitaire_ht,
                taux_tva, nature, remise_pct, categorie_travaux, garantie_conformite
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
                 date_validite, total_ht, total_ttc, entete, devis_origine_id, version_de_id, modifie_le)
             VALUES (?1, ?2, 'brouillon', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT (id) DO UPDATE SET type = excluded.type, client_id = excluded.client_id,
                 client_nom = excluded.client_nom, date_emission = excluded.date_emission,
                 date_echeance = excluded.date_echeance, date_validite = excluded.date_validite,
                 total_ht = excluded.total_ht, total_ttc = excluded.total_ttc, entete = excluded.entete,
                 devis_origine_id = excluded.devis_origine_id, version_de_id = excluded.version_de_id,
                 modifie_le = excluded.modifie_le",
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
            ],
        )?;
        tx.execute("DELETE FROM ligne WHERE document_id = ?1", [&id])?;
        for (position, l) in document.lignes.iter().enumerate() {
            tx.execute(
                "INSERT INTO ligne (document_id, position, genre, designation, description, quantite, unite,
                     code_unite, prix_unitaire_ht, taux_tva, nature, remise_pct, categorie_travaux,
                     garantie_conformite)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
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
        let recherche = format!("%{}%", filtre.recherche.as_deref().unwrap_or("").trim());
        let mut requete = self.conn.prepare(
            "SELECT id, type, numero, statut, client_id, client_nom, date_emission, date_validite, total_ttc
             FROM document
             WHERE (?1 IS NULL OR type = ?1) AND (?2 IS NULL OR client_id = ?2)
               AND (IFNULL(numero, '') LIKE ?3 OR IFNULL(client_nom, '') LIKE ?3)
             ORDER BY date_emission DESC, modifie_le DESC LIMIT 500",
        )?;
        let lignes = requete
            .query_map(
                params![
                    filtre.type_document.map(type_code),
                    filtre.client_id.map(|i| i.to_string()),
                    recherche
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
                    ))
                },
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        lignes
            .into_iter()
            .map(
                |(id, t, numero, statut, client_id, client_nom, emission, validite, ttc)| {
                    Ok(ResumeDocument {
                        id: id.parse().map_err(|_| Error::Introuvable)?,
                        type_document: if t == "devis" {
                            TypeDocument::Devis
                        } else {
                            TypeDocument::Facture
                        },
                        numero,
                        statut: Statut::depuis_code(&statut).ok_or(Error::Introuvable)?,
                        client_id: client_id.and_then(|c| c.parse().ok()),
                        client_nom,
                        date_emission: date(&emission)?,
                        date_validite: validite.as_deref().map(date).transpose()?,
                        total_ttc: ttc.parse().unwrap_or_default(),
                    })
                },
            )
            .collect()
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
            regles: &regles,
            numero: &numero,
        })
        .map_err(Error::Production)?;

        tx.execute(
            "UPDATE serie SET prochain = ?1, derniere_date = ?2 WHERE code = ?3",
            params![prochain + 1, date_emission.to_string(), code_serie],
        )?;
        let donnees = serde_json::json!({
            "numero": numero,
            "sha256_fige": sha256_hex(production.fige.as_bytes()),
            "sha256_pdf": sha256_hex(&production.pdf),
        })
        .to_string();
        let empreinte =
            journal::ajouter(&tx, horodatage, "emission", Some(&id.to_string()), &donnees)?;
        let statut = match document.type_document {
            TypeDocument::Devis => Statut::Envoye,
            TypeDocument::Facture => Statut::Validee,
        };
        tx.execute(
            "UPDATE document SET numero = ?1, statut = ?2, fige = ?3, pdf = ?4, empreinte = ?5, modifie_le = ?6
             WHERE id = ?7",
            params![
                numero,
                statut.code(),
                production.fige,
                production.pdf,
                empreinte,
                horodatage,
                id.to_string()
            ],
        )?;
        tx.commit()?;
        Ok(numero)
    }

    /// Statut posé à la main : envoyé → accepté / refusé, validée → payée.
    pub fn changer_statut(&mut self, id: Uuid, vers: Statut, horodatage: &str) -> Result<()> {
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
