//! Relances (FACTURE §3) : factures échues, pénalités de retard indicatives (jamais facturées
//! automatiquement), modèles d'e-mail lus dans les règles datées.

use chrono::{Days, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::ligne::arrondir;
use crate::{DocumentFige, Error, Regles, Statut, TypeDocument, format};

/// Période de calcul à taux constant (une règle datée).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeriodePenalite {
    pub du: NaiveDate,
    pub au: NaiveDate,
    pub taux: Decimal,
    /// Non arrondi : un seul arrondi sur la somme (`[C]`).
    pub montant: Decimal,
}

/// Pénalités indicatives d'une facture échue.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Penalites {
    /// Premier jour de retard compté ; `None` si les intérêts ne courent pas encore.
    pub depuis: Option<NaiveDate>,
    pub jours: i64,
    pub periodes: Vec<PeriodePenalite>,
    /// `None` si un taux manque pour une partie de la période (voir `manque`).
    pub montant: Option<Decimal>,
    /// Indemnité forfaitaire de recouvrement (F-53), professionnels seulement.
    pub indemnite: Option<Decimal>,
    pub manque: Option<String>,
}

/// Facture validée non payée, reste dû positif, échéance dépassée.
pub fn est_echue(fige: &DocumentFige, statut: Statut, reste_du: Decimal, jour: NaiveDate) -> bool {
    fige.document.type_document == TypeDocument::Facture
        && statut == Statut::Validee
        && reste_du > Decimal::ZERO
        && fige.date_echeance.is_some_and(|e| jour > e)
}

/// Pénalités au `jour` sur `reste_du`, calculées jour par jour selon la règle valable ce jour-là :
/// `reste dû × taux × jours / 365`. Professionnel : taux BCE + 10 points dès le lendemain de
/// l'échéance (`[C]`) et indemnité forfaitaire. Particulier : taux légal des particuliers à partir
/// du lendemain de la mise en demeure, ici la première relance (`[C]`), sans indemnité.
pub fn penalites(
    fige: &DocumentFige,
    reste_du: Decimal,
    mise_en_demeure: Option<NaiveDate>,
    jour: NaiveDate,
    regles: &Regles,
) -> Penalites {
    let Some(echeance) = fige.date_echeance else {
        return Penalites::default();
    };
    let pro = fige.client.est_professionnel();
    let lendemain = |d: NaiveDate| d.checked_add_days(Days::new(1)).unwrap_or(d);
    let indemnite = pro
        .then(|| {
            regles
                .decimal("montant.indemnite_recouvrement", lendemain(echeance))
                .ok()
        })
        .flatten();
    let (cle, depuis) = if pro {
        ("taux.penalites_bce_plus_10", lendemain(echeance))
    } else {
        match mise_en_demeure {
            Some(m) => (
                "taux.interet_legal.particuliers",
                lendemain(m.max(echeance)),
            ),
            None => {
                return Penalites {
                    manque: Some(
                        "Particulier : les intérêts de retard courent après une mise en demeure (première relance)."
                            .into(),
                    ),
                    ..Penalites::default()
                };
            }
        }
    };
    if jour < depuis {
        return Penalites {
            depuis: Some(depuis),
            montant: Some(Decimal::ZERO),
            indemnite,
            ..Penalites::default()
        };
    }
    let mut periodes: Vec<PeriodePenalite> = Vec::new();
    let mut manque = None;
    let mut cle_periode: Option<(NaiveDate, String)> = None;
    let mut d = depuis;
    while d <= jour {
        match regles
            .regle(cle, d)
            .ok()
            .and_then(|r| r.valeur.parse::<Decimal>().ok().map(|t| (r, t)))
        {
            Some((r, taux)) => {
                let part = reste_du * taux / Decimal::ONE_HUNDRED / Decimal::from(365);
                let meme = cle_periode
                    .as_ref()
                    .is_some_and(|(du, v)| *du == r.valide_du && *v == r.valeur);
                match periodes.last_mut() {
                    Some(p) if meme => {
                        p.au = d;
                        p.montant += part;
                    }
                    _ => {
                        cle_periode = Some((r.valide_du, r.valeur.clone()));
                        periodes.push(PeriodePenalite {
                            du: d,
                            au: d,
                            taux,
                            montant: part,
                        });
                    }
                }
            }
            None => {
                manque.get_or_insert_with(|| {
                    format!(
                        "Taux de pénalités non renseigné à partir du {} : ajoutez-le dans l'écran Règles (clé « {cle} »).",
                        d.format("%d/%m/%Y")
                    )
                });
                cle_periode = None;
            }
        }
        d = lendemain(d);
    }
    let montant = manque
        .is_none()
        .then(|| arrondir(periodes.iter().map(|p| p.montant).sum()));
    Penalites {
        depuis: Some(depuis),
        jours: (jour - depuis).num_days() + 1,
        periodes,
        montant,
        indemnite,
        manque,
    }
}

/// E-mail prêt à envoyer ou à modifier.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Courriel {
    pub destinataires: Vec<String>,
    pub objet: String,
    pub corps: String,
}

fn date_fr(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

fn destinataires(fige: &DocumentFige) -> Vec<String> {
    fige.client
        .email
        .iter()
        .filter(|e| !e.trim().is_empty())
        .cloned()
        .collect()
}

/// E-mail d'envoi d'un devis, d'une facture ou d'un avoir émis (modèles `modele.email.*`).
pub fn courriel_document(
    fige: &DocumentFige,
    regles: &Regles,
    jour: NaiveDate,
) -> Result<Courriel, Error> {
    let numero = fige.numero().unwrap_or_default();
    let montant = format::euros(fige.totaux.total_ttc);
    let vendeur = fige.vendeur_nom.as_str();
    let (objet, corps) = if fige.document.type_document == TypeDocument::Devis {
        let validite = fige.document.date_validite.map(date_fr).unwrap_or_default();
        (
            regles.gabarit(
                "modele.email.devis.objet",
                jour,
                &[("numero", numero), ("vendeur", vendeur)],
            )?,
            regles.gabarit(
                "modele.email.devis.corps",
                jour,
                &[
                    ("numero", numero),
                    ("montant", &montant),
                    ("validite", &validite),
                    ("vendeur", vendeur),
                ],
            )?,
        )
    } else {
        let echeance = fige
            .date_echeance
            .map(|e| format!(", à régler au plus tard le {}", date_fr(e)))
            .unwrap_or_default();
        let titre_minuscule = fige.titre.to_lowercase();
        (
            regles.gabarit(
                "modele.email.facture.objet",
                jour,
                &[
                    ("titre", &fige.titre),
                    ("numero", numero),
                    ("vendeur", vendeur),
                ],
            )?,
            regles.gabarit(
                "modele.email.facture.corps",
                jour,
                &[
                    ("titre_minuscule", &titre_minuscule),
                    ("numero", numero),
                    ("montant", &montant),
                    ("echeance", &echeance),
                    ("vendeur", vendeur),
                ],
            )?,
        )
    };
    Ok(Courriel {
        destinataires: destinataires(fige),
        objet: objet.0,
        corps: corps.0,
    })
}

/// E-mail de relance d'une facture échue ; pénalités ajoutées seulement si leur montant est connu.
pub fn courriel_relance(
    fige: &DocumentFige,
    reste_du: Decimal,
    penalites: &Penalites,
    regles: &Regles,
    jour: NaiveDate,
) -> Result<Courriel, Error> {
    let numero = fige.numero().unwrap_or_default();
    let echeance = fige.date_echeance.map(date_fr).unwrap_or_default();
    let mut texte_penalites = String::new();
    if let Some(m) = penalites.montant.filter(|m| !m.is_zero()) {
        texte_penalites = regles
            .gabarit(
                "modele.relance.penalites",
                jour,
                &[("montant", &format::euros(m)), ("jour", &date_fr(jour))],
            )?
            .0;
    }
    if let Some(i) = penalites
        .indemnite
        .filter(|_| penalites.depuis.is_some_and(|d| jour >= d))
    {
        texte_penalites.push_str(
            &regles
                .gabarit(
                    "modele.relance.indemnite",
                    jour,
                    &[("montant", &format::euros(i))],
                )?
                .0,
        );
    }
    let objet = regles.gabarit(
        "modele.relance.objet",
        jour,
        &[("numero", numero), ("echeance", &echeance)],
    )?;
    let corps = regles.gabarit(
        "modele.relance.corps",
        jour,
        &[
            ("numero", numero),
            ("date", &date_fr(fige.document.date_emission)),
            ("echeance", &echeance),
            ("montant", &format::euros(reste_du)),
            ("penalites", &texte_penalites),
            ("vendeur", &fige.vendeur_nom),
        ],
    )?;
    Ok(Courriel {
        destinataires: destinataires(fige),
        objet: objet.0,
        corps: corps.0,
    })
}

/// Sécurité de la connexion SMTP : toujours chiffrée.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Securite {
    /// TLS implicite (port 465 en général).
    #[default]
    Tls,
    /// STARTTLS (port 587 en général).
    StartTls,
}

/// Configuration SMTP de l'utilisateur. Aucun mot de passe : il vit dans le trousseau (ADR 0004).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigSmtp {
    pub hote: String,
    pub port: u16,
    pub securite: Securite,
    pub utilisateur: String,
    pub expediteur: String,
    #[serde(default)]
    pub nom_expediteur: Option<String>,
}

impl ConfigSmtp {
    pub fn verifier(&self) -> Result<(), Error> {
        let erreur = |m: &str| Err(Error::Configuration(m.into()));
        if self.hote.trim().is_empty() || self.hote.contains(char::is_whitespace) {
            return erreur("serveur SMTP invalide : saisissez par exemple « smtp.exemple.fr »");
        }
        if self.port == 0 {
            return erreur("port SMTP invalide : 465 (TLS) ou 587 (STARTTLS) en général");
        }
        let (local, domaine) = self.expediteur.split_once('@').unwrap_or_default();
        if local.is_empty() || !domaine.contains('.') {
            return erreur(
                "adresse d'expédition invalide : saisissez par exemple « contact@exemple.fr »",
            );
        }
        Ok(())
    }
}
