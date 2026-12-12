//! Règles datées : toute mention, référence légale, taux ou seuil (CLAUDE.md, FACTURE §0).

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::Error;

/// Origine d'une valeur : vue dans une source (`V`), non revérifiée (`C`), ou ajoutée par l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    V,
    C,
    Utilisateur,
}

/// Valeur d'une clé sur une période ; `valide_au` inclus, `None` : sans fin connue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regle {
    pub cle: String,
    pub valide_du: NaiveDate,
    pub valide_au: Option<NaiveDate>,
    pub valeur: String,
    pub source: Source,
}

/// Lot de règles initiales, inséré par la migration 0002 du stockage. Jamais modifié : un nouveau
/// lot s'ajoute pour toute évolution. À l'exécution, l'application lit les règles en base.
pub const LOT_INITIAL: &str = include_str!("../regles/0002-initiales.tsv");

/// Seuil d'omission du n° de TVA (F-16) et taux réduits travaux (garde-fou DEVIS §5) : migration 0003.
pub const LOT_0003: &str = include_str!("../regles/0003-seuils.tsv");

/// Avoirs, acomptes, situations, soldes, avenants, suivi de la franchise : migration 0004.
pub const LOT_0004: &str = include_str!("../regles/0004-j2.tsv");

/// Durée de conservation (export) : migration 0005.
pub const LOT_0005: &str = include_str!("../regles/0005-conservation.tsv");

/// Messages d'alerte de la franchise et report de la TVA après le seuil de base : migration 0006.
pub const LOT_0006: &str = include_str!("../regles/0006-franchise.tsv");

/// Modèles d'e-mail et de relance, libellé des options, rappel e-invoicing : migration 0007.
pub const LOT_0007: &str = include_str!("../regles/0007-j3.tsv");

/// Plateforme agréée, e-reporting, statuts du cycle de vie (J4) : migration 0009.
pub const LOT_0009: &str = include_str!("../regles/0009-j4.tsv");
pub const LOT_0011: &str = include_str!("../regles/0011-j4-decisions.tsv");

/// Correction du taux d'intérêt légal des professionnels (2e semestre 2026) : migration 0012.
pub const LOT_0012: &str = include_str!("../regles/0012-correction-interet-legal.tsv");

/// Date d'obligation de réception des factures électroniques (FACTURE §0) : migration 0013.
pub const LOT_0013: &str = include_str!("../regles/0013-reception.tsv");

/// Variables admises par gabarit ; toute autre clé n'en admet aucune.
const VARIABLES: &[(&str, &[&str])] = &[
    ("mention.F-12.siret", &["numero"]),
    ("mention.F-12.siren", &["numero"]),
    ("mention.F-13", &["ville", "siren"]),
    ("mention.F-14", &["forme", "capital"]),
    ("mention.F-16", &["numero"]),
    (
        "mention.F-19",
        &["assureur", "coordonnees", "contrat", "zone"],
    ),
    ("mention.D-23", &["texte"]),
    ("mention.F-03", &["date"]),
    ("mention.F-04", &["numero"]),
    ("mention.F-33", &["adresse"]),
    ("mention.D-32", &["adresse"]),
    ("mention.F-51.conditions", &["conditions"]),
    ("mention.F-52", &["taux"]),
    ("mention.F-53", &["montant"]),
    ("mention.mediateur", &["nom", "site"]),
    ("mention.D-05.payant", &["montant"]),
    ("mention.D-50", &["texte"]),
    ("mention.D-51", &["texte"]),
    ("mention.D-52.acompte", &["pourcentage", "montant"]),
    ("mention.D-52.arrhes", &["pourcentage", "montant"]),
    ("mention.D-54", &["texte"]),
    ("mention.batiment.taux_horaire", &["taux"]),
    ("mention.batiment.deplacement", &["texte"]),
    ("mention.D-70", &["texte"]),
    ("formulaire.D-80", &["vendeur", "adresse", "numero"]),
    ("mention.avoir", &["numero", "date"]),
    ("libelle.deduction", &["numero", "date"]),
    (
        "alerte.franchise.base_depassee",
        &["nature", "seuil", "annee"],
    ),
    ("alerte.franchise.majore_depasse", &["nature", "seuil"]),
    ("modele.email.devis.objet", &["numero", "vendeur"]),
    (
        "modele.email.devis.corps",
        &["numero", "montant", "validite", "vendeur"],
    ),
    (
        "modele.email.facture.objet",
        &["titre", "numero", "vendeur"],
    ),
    (
        "modele.email.facture.corps",
        &[
            "titre_minuscule",
            "numero",
            "montant",
            "echeance",
            "vendeur",
        ],
    ),
    ("modele.relance.objet", &["numero", "echeance"]),
    (
        "modele.relance.corps",
        &[
            "numero",
            "date",
            "echeance",
            "montant",
            "penalites",
            "vendeur",
        ],
    ),
    ("modele.relance.penalites", &["montant", "jour"]),
    ("modele.relance.indemnite", &["montant"]),
    ("libelle.acompte", &["pourcentage", "devis"]),
    ("libelle.situation", &["pourcentage", "devis"]),
    ("mention.avenant", &["numero", "date"]),
];

/// Ensemble des règles, dans l'ordre d'ajout.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Regles {
    lignes: Vec<Regle>,
}

impl Regles {
    /// Règles déjà vérifiées (lues en base) ; l'ordre est l'ordre d'ajout.
    pub fn new(lignes: Vec<Regle>) -> Self {
        Regles { lignes }
    }

    /// Lots livrés avec l'application, dans l'ordre des migrations : pour les tests.
    pub fn initiales() -> Result<Self, Error> {
        let mut lignes = lire_lot(LOT_INITIAL)?;
        lignes.extend(lire_lot(LOT_0003)?);
        lignes.extend(lire_lot(LOT_0004)?);
        lignes.extend(lire_lot(LOT_0005)?);
        lignes.extend(lire_lot(LOT_0006)?);
        lignes.extend(lire_lot(LOT_0007)?);
        lignes.extend(lire_lot(LOT_0009)?);
        lignes.extend(lire_lot(LOT_0011)?);
        lignes.extend(lire_lot(LOT_0012)?);
        lignes.extend(lire_lot(LOT_0013)?);
        Ok(Regles::new(lignes))
    }

    pub fn lignes(&self) -> &[Regle] {
        &self.lignes
    }

    /// Ajoute une valeur datée qui remplace les précédentes à partir de `valide_du`.
    pub fn ajouter(&mut self, regle: Regle) -> Result<(), Error> {
        verifier(&regle)?;
        self.lignes.push(regle);
        Ok(())
    }

    /// Règle valable à la date : `valide_du` le plus récent, à égalité la dernière ajoutée.
    pub fn regle(&self, cle: &str, date: NaiveDate) -> Result<&Regle, Error> {
        self.lignes
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.cle == cle && r.valide_du <= date && r.valide_au.is_none_or(|f| date <= f)
            })
            .max_by_key(|(i, r)| (r.valide_du, *i))
            .map(|(_, r)| r)
            .ok_or_else(|| Error::RegleManquante {
                cle: cle.into(),
                date,
            })
    }

    pub fn valeur(&self, cle: &str, date: NaiveDate) -> Result<&str, Error> {
        self.regle(cle, date).map(|r| r.valeur.as_str())
    }

    pub fn decimal(&self, cle: &str, date: NaiveDate) -> Result<Decimal, Error> {
        let valeur = self.valeur(cle, date)?;
        valeur.parse().map_err(|_| Error::RegleInvalide {
            cle: cle.into(),
            raison: format!("« {valeur} » n'est pas un nombre"),
        })
    }

    pub fn entier(&self, cle: &str, date: NaiveDate) -> Result<u32, Error> {
        let valeur = self.valeur(cle, date)?;
        valeur.parse().map_err(|_| Error::RegleInvalide {
            cle: cle.into(),
            raison: format!("« {valeur} » n'est pas un nombre entier"),
        })
    }

    pub fn date(&self, cle: &str, date: NaiveDate) -> Result<NaiveDate, Error> {
        let valeur = self.valeur(cle, date)?;
        NaiveDate::parse_from_str(valeur, "%Y-%m-%d").map_err(|_| Error::RegleInvalide {
            cle: cle.into(),
            raison: format!("« {valeur} » n'est pas une date AAAA-MM-JJ"),
        })
    }

    pub fn oui(&self, cle: &str, date: NaiveDate) -> Result<bool, Error> {
        Ok(self.valeur(cle, date)? == "oui")
    }

    /// Texte du gabarit à la date, variables remplacées, avec la source de la règle.
    pub fn gabarit(
        &self,
        cle: &str,
        date: NaiveDate,
        variables: &[(&str, &str)],
    ) -> Result<(String, Source), Error> {
        let regle = self.regle(cle, date)?;
        let texte = remplacer(&regle.cle, &regle.valeur, |nom| {
            variables.iter().find(|(n, _)| *n == nom).map(|(_, v)| *v)
        })?;
        Ok((texte, regle.source))
    }
}

/// Clés dont la dernière période se termine avant `jour + jours` (déjà terminée comprise), avec
/// la date de fin : un taux semestriel à renouveler, sinon les documents seront bloqués.
pub fn regles_a_renouveler(
    regles: &Regles,
    jour: NaiveDate,
    jours: u64,
) -> Vec<(String, NaiveDate)> {
    let limite = jour + chrono::Days::new(jours);
    let mut cles: Vec<&str> = regles.lignes.iter().map(|r| r.cle.as_str()).collect();
    cles.sort_unstable();
    cles.dedup();
    cles.into_iter()
        .filter_map(|cle| {
            let derniere = regles
                .lignes
                .iter()
                .enumerate()
                .filter(|(_, r)| r.cle == cle)
                .max_by_key(|(i, r)| (r.valide_du, *i))?
                .1;
            derniere
                .valide_au
                .filter(|fin| *fin <= limite)
                .map(|fin| (cle.to_string(), fin))
        })
        .collect()
}

/// La règle `cle` concerne-t-elle cette entreprise ? Sert à filtrer les alertes de l'interface
/// (règles à renouveler), jamais les mentions d'un document. En cas de doute : oui, mieux vaut une
/// alerte de trop qu'une valeur manquante sans prévenir.
/// - franchise (seuils, mention, catégorie et motif de TVA, alertes) : seulement si l'entreprise
///   est en franchise à `jour`, y passe plus tard, ou n'a encore déclaré aucun régime ;
/// - bâtiment : seulement pour une activité du bâtiment ;
/// - dates selon la taille (`….pme_micro`, `….eti_ge`) : seulement pour la taille correspondante.
///
/// Les taux de pénalités et d'intérêt légal restent concernés : le profil ne dit pas si
/// l'entreprise facture des professionnels ou des particuliers.
pub fn regle_concerne(entreprise: &crate::Entreprise, cle: &str, jour: NaiveDate) -> bool {
    use crate::{RegimeTva, Taille};
    let franchise = cle.starts_with("franchise.")
        || cle.starts_with("alerte.franchise.")
        || cle.starts_with("tva.franchise.")
        || cle == "mention.tva.franchise"
        || cle == "ereporting.paiements.periodicite_mois.franchise";
    if franchise {
        return entreprise.regimes_tva.is_empty()
            || entreprise.en_franchise_au(jour)
            || entreprise
                .regimes_tva
                .iter()
                .any(|p| p.regime == RegimeTva::Franchise && p.depuis > jour);
    }
    if cle.starts_with("mention.batiment.") {
        return entreprise.activite_batiment;
    }
    let grande = matches!(entreprise.taille, Taille::Eti | Taille::Ge);
    if cle.ends_with(".pme_micro") {
        return !grande;
    }
    if cle.ends_with(".eti_ge") {
        return grande;
    }
    true
}

/// Vérifie qu'une règle n'utilise que les variables admises par sa clé.
pub fn verifier(regle: &Regle) -> Result<(), Error> {
    if regle.cle.trim().is_empty() {
        return Err(Error::RegleInvalide {
            cle: regle.cle.clone(),
            raison: "clé vide".into(),
        });
    }
    if regle.valide_au.is_some_and(|f| f < regle.valide_du) {
        return Err(Error::RegleInvalide {
            cle: regle.cle.clone(),
            raison: "la fin de validité précède le début".into(),
        });
    }
    let admises = VARIABLES
        .iter()
        .find(|(cle, _)| *cle == regle.cle)
        .map_or(&[][..], |(_, v)| *v);
    remplacer(&regle.cle, &regle.valeur, |nom| {
        admises.contains(&nom).then_some("")
    })?;
    // Une mention ou un formulaire ne peut être ni vidé ni privé de ses données (numéro, ville…).
    if regle.cle.starts_with("mention.") || regle.cle.starts_with("formulaire.") {
        if regle.valeur.trim().is_empty() {
            return Err(Error::RegleInvalide {
                cle: regle.cle.clone(),
                raison: "une mention obligatoire ne peut pas être vide".into(),
            });
        }
        if let Some(v) = admises
            .iter()
            .find(|v| !regle.valeur.contains(&format!("{{{v}}}")))
        {
            return Err(Error::RegleInvalide {
                cle: regle.cle.clone(),
                raison: format!("le texte doit contenir {{{v}}}"),
            });
        }
    }
    Ok(())
}

fn remplacer<'a>(
    cle: &str,
    gabarit: &str,
    variable: impl Fn(&str) -> Option<&'a str>,
) -> Result<String, Error> {
    let mut sortie = String::with_capacity(gabarit.len());
    let mut reste = gabarit;
    while let Some(debut) = reste.find('{') {
        sortie.push_str(&reste[..debut]);
        let apres = &reste[debut + 1..];
        let fin = apres
            .find('}')
            .ok_or_else(|| Error::GabaritInvalide { cle: cle.into() })?;
        let nom = &apres[..fin];
        let valeur = variable(nom).ok_or_else(|| Error::VariableInconnue {
            cle: cle.into(),
            variable: nom.into(),
        })?;
        sortie.push_str(valeur);
        reste = &apres[fin + 1..];
    }
    sortie.push_str(reste);
    Ok(sortie)
}

/// Lit un lot TSV : clé, valable du, valable au, source (`V` ou `C`), valeur ; « \n » = retour à la ligne.
pub fn lire_lot(texte: &str) -> Result<Vec<Regle>, Error> {
    let mut regles = Vec::new();
    for (i, ligne) in texte.lines().enumerate() {
        if ligne.trim().is_empty() || ligne.starts_with('#') {
            continue;
        }
        let invalide = |raison: &str| Error::LotInvalide {
            ligne: i + 1,
            raison: raison.into(),
        };
        let [cle, du, au, source, valeur] = ligne.split('\t').collect::<Vec<_>>()[..] else {
            return Err(invalide(
                "cinq colonnes séparées par des tabulations attendues",
            ));
        };
        let date = |t: &str| NaiveDate::parse_from_str(t, "%Y-%m-%d");
        let regle = Regle {
            cle: cle.into(),
            valide_du: date(du).map_err(|_| invalide("date de début invalide"))?,
            valide_au: match au {
                "" => None,
                t => Some(date(t).map_err(|_| invalide("date de fin invalide"))?),
            },
            source: match source {
                "V" => Source::V,
                "C" => Source::C,
                _ => return Err(invalide("source V ou C attendue")),
            },
            valeur: valeur.replace("\\n", "\n"),
        };
        verifier(&regle)?;
        regles.push(regle);
    }
    Ok(regles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn date(a: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, j).unwrap()
    }

    #[test]
    fn lot_initial_lisible() {
        let regles = Regles::initiales().unwrap();
        assert_eq!(lire_lot(LOT_INITIAL).unwrap().len(), 79);
        assert_eq!(lire_lot(LOT_0004).unwrap().len(), 7);
        assert_eq!(regles.lignes().len(), 126);
    }

    #[test]
    fn franchise_bascule_293b_vers_cibs_le_01_01_2027() {
        let regles = Regles::initiales().unwrap();
        assert_eq!(
            regles
                .valeur("mention.tva.franchise", date(2026, 12, 31))
                .unwrap(),
            "TVA non applicable, art. 293 B du CGI"
        );
        assert_eq!(
            regles
                .valeur("mention.tva.franchise", date(2027, 1, 1))
                .unwrap(),
            "TVA non applicable, article L. 233-3 du CIBS"
        );
    }

    #[test]
    fn f52_taux_de_penalites_absent_au_01_01_2027() {
        // Le taux du 1er semestre 2027 n'est pas connu (FACTURE §19) : jamais inventé.
        let regles = Regles::initiales().unwrap();
        assert_eq!(
            regles
                .decimal("taux.penalites_bce_plus_10", date(2026, 12, 31))
                .unwrap(),
            dec!(12.40)
        );
        assert!(matches!(
            regles.decimal("taux.penalites_bce_plus_10", date(2027, 1, 1)),
            Err(Error::RegleManquante { .. })
        ));
    }

    #[test]
    fn regle_utilisateur_remplace_sans_modifier() {
        let mut regles = Regles::initiales().unwrap();
        let avant = regles.lignes().len();
        regles
            .ajouter(Regle {
                cle: "montant.indemnite_recouvrement".into(),
                valide_du: date(2027, 1, 1),
                valide_au: None,
                valeur: "45".into(),
                source: Source::Utilisateur,
            })
            .unwrap();
        assert_eq!(regles.lignes().len(), avant + 1);
        assert_eq!(
            regles
                .valeur("montant.indemnite_recouvrement", date(2026, 12, 31))
                .unwrap(),
            "40"
        );
        assert_eq!(
            regles
                .valeur("montant.indemnite_recouvrement", date(2027, 1, 1))
                .unwrap(),
            "45"
        );
    }

    #[test]
    fn a_egalite_de_date_la_derniere_ajoutee_l_emporte() {
        let mut regles = Regles::initiales().unwrap();
        regles
            .ajouter(Regle {
                cle: "mention.F-15".into(),
                valide_du: date(2000, 1, 1),
                valide_au: None,
                valeur: "Société en liquidation".into(),
                source: Source::Utilisateur,
            })
            .unwrap();
        let regle = regles.regle("mention.F-15", date(2026, 1, 1)).unwrap();
        assert_eq!(regle.valeur, "Société en liquidation");
        assert_eq!(regle.source, Source::Utilisateur);
    }

    #[test]
    fn gabarit_remplace_les_variables() {
        let regles = Regles::initiales().unwrap();
        let (texte, source) = regles
            .gabarit("mention.F-53", date(2026, 12, 8), &[("montant", "40")])
            .unwrap();
        assert_eq!(
            texte,
            "Indemnité forfaitaire pour frais de recouvrement en cas de retard de paiement : 40 €"
        );
        assert_eq!(source, Source::V);
    }

    #[test]
    fn variable_inconnue_refusee() {
        let mut regles = Regles::initiales().unwrap();
        let regle = Regle {
            cle: "mention.F-53".into(),
            valide_du: date(2027, 1, 1),
            valide_au: None,
            valeur: "Indemnité : {somme} €".into(),
            source: Source::Utilisateur,
        };
        assert!(matches!(
            regles.ajouter(regle),
            Err(Error::VariableInconnue { .. })
        ));
        let sans_fin = Regle {
            cle: "mention.F-15".into(),
            valide_du: date(2027, 1, 1),
            valide_au: None,
            valeur: "En liquidation {".into(),
            source: Source::Utilisateur,
        };
        assert!(matches!(
            regles.ajouter(sans_fin),
            Err(Error::GabaritInvalide { .. })
        ));
    }

    #[test]
    fn validite_inclusive_aux_bornes() {
        let regles = Regles::initiales().unwrap();
        assert!(
            regles
                .valeur("franchise.seuil_base.services", date(2026, 1, 1))
                .is_ok()
        );
        assert!(
            regles
                .valeur("franchise.seuil_base.services", date(2026, 12, 31))
                .is_ok()
        );
        assert!(
            regles
                .valeur("franchise.seuil_base.services", date(2027, 1, 1))
                .is_err()
        );
    }

    #[test]
    fn mention_ni_videe_ni_privee_de_ses_variables() {
        let regle = |valeur: &str| Regle {
            cle: "mention.F-16".into(),
            valide_du: date(2027, 1, 1),
            valide_au: None,
            valeur: valeur.into(),
            source: Source::Utilisateur,
        };
        assert!(verifier(&regle("")).is_err());
        assert!(verifier(&regle("N° TVA")).is_err());
        assert!(verifier(&regle("TVA : {numero}")).is_ok());
    }
}
