//! Contrôles bloquants avant envoi d'un devis (DEVIS §10) ou validation d'une facture
//! (FACTURE §17, hors avoirs, marge et XML : J2). Chaque message dit quoi corriger.

use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::mentions::sans_tva;
use crate::{
    Document, Entreprise, Regles, Taille, TypeClient, TypeDocument, calculer_totaux, format,
    mentions,
};

/// Problème bloquant : identifiant de la règle et message en français.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anomalie {
    pub id: String,
    pub message: String,
}

struct Liste(Vec<Anomalie>);

impl Liste {
    fn si(&mut self, condition: bool, id: &str, message: impl Into<String>) {
        if condition {
            self.0.push(Anomalie {
                id: id.into(),
                message: message.into(),
            });
        }
    }
}

fn vide(texte: &Option<String>) -> bool {
    texte.as_deref().is_none_or(|t| t.trim().is_empty())
}

/// Taux d'une règle « a;b;c » ; vide si la règle manque à cette date.
fn taux(regles: &Regles, cle: &str, date: chrono::NaiveDate) -> Vec<Decimal> {
    regles
        .valeur(cle, date)
        .map(|v| {
            v.split(';')
                .filter_map(|t| Decimal::from_str(t.trim()).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Contrôles propres à un avoir (FACTURE §7, §16) : même client que la facture d'origine,
/// mêmes taux, montant au plus égal au reste non encore crédité.
pub fn controler_avoir(
    avoir: &Document,
    origine: &crate::DocumentFige,
    avoirs_precedents_ttc: Decimal,
) -> Vec<Anomalie> {
    let mut a = Liste(Vec::new());
    let meme_client = avoir.client.as_ref().is_some_and(|c| {
        if c.id.is_nil() || origine.client.id.is_nil() {
            c.nom == origine.client.nom
        } else {
            c.id == origine.client.id
        }
    });
    a.si(
        !meme_client,
        "FACTURE §7",
        "L'avoir doit être adressé au client de la facture d'origine.",
    );
    let taux_origine: Vec<_> = origine.document.lignes.iter().map(|l| l.taux_tva).collect();
    for (i, l) in avoir
        .lignes
        .iter()
        .enumerate()
        .filter(|(_, l)| l.est_article())
    {
        a.si(
            !taux_origine.contains(&l.taux_tva),
            "FACTURE §16",
            format!(
                "Ligne {} : un avoir reprend les taux de la facture d'origine ; ce taux n'y figure pas.",
                i + 1
            ),
        );
    }
    let ttc = calculer_totaux(
        &avoir.lignes,
        avoir.remise_globale.as_ref(),
        origine.exoneration.is_some(),
    )
    .total_ttc;
    let reste = origine.totaux.total_ttc - avoirs_precedents_ttc;
    a.si(
        ttc > reste,
        "FACTURE §7",
        format!(
            "L'avoir ({}) dépasse ce qui reste à créditer sur la facture {} ({}).",
            format::euros(ttc),
            origine.numero().unwrap_or_default(),
            format::euros(reste)
        ),
    );
    a.si(
        ttc <= Decimal::ZERO,
        "FACTURE §7",
        "L'avoir doit avoir un montant positif.",
    );
    a.0
}

/// Contrôles bloquants du document ; vide : le document peut être émis.
pub fn controler(entreprise: &Entreprise, document: &Document, regles: &Regles) -> Vec<Anomalie> {
    let mut a = Liste(Vec::new());
    let date = document.date_emission;
    let est_devis = document.type_document == TypeDocument::Devis;
    let franchise = entreprise.en_franchise_au(document.date_regime());
    let sans_tva = sans_tva(entreprise, document);
    let totaux = calculer_totaux(&document.lignes, document.remise_globale.as_ref(), sans_tva);

    // Identité du vendeur selon la forme (FACTURE §17, DEVIS §10).
    a.si(
        entreprise.denomination.trim().is_empty() || entreprise.adresse_siege.est_vide(),
        "F-10",
        "Renseignez le nom et l'adresse du siège de l'entreprise (Profil).",
    );
    a.si(
        entreprise.regime_au(document.date_regime()).is_none(),
        "DEVIS §4",
        "Aucun régime de TVA n'est défini à la date du document : complétez l'historique dans le Profil.",
    );
    a.si(
        vide(&entreprise.siren) && vide(&entreprise.siret) && !entreprise.siret_en_cours,
        "F-12",
        "Renseignez le SIREN ou le SIRET (ou cochez « SIRET en cours d'attribution ») dans le Profil.",
    );
    if entreprise.forme.est_societe() {
        a.si(
            vide(&entreprise.rcs_ville) || vide(&entreprise.siren),
            "F-13",
            "Société : renseignez la ville du greffe (RCS) et le SIREN dans le Profil.",
        );
        a.si(
            entreprise.capital.is_none(),
            "F-14",
            "Société : renseignez le capital social dans le Profil.",
        );
    }
    let tva_des_deux = document
        .motif_tva
        .is_some_and(|m| m.exige_tva_des_deux_parties());
    match regles.decimal("seuil.F-16.omission_ht", date) {
        Ok(seuil) => a.si(
            vide(&entreprise.num_tva) && !franchise && (totaux.total_ht > seuil || tva_des_deux),
            "F-16",
            format!(
                "Renseignez le n° de TVA intracommunautaire de l'entreprise (Profil) : il n'est omissible qu'en franchise ou jusqu'à {} HT.",
                format::euros(seuil)
            ),
        ),
        Err(e) => a.si(true, "regles", e.to_string()),
    }

    if document.type_document.est_facturation() {
        // Factur-X (EN 16931 BR-E-02, BR-AE-02, BR-IC-02, BR-G-02) : n° de TVA du vendeur.
        // Franchise sans n° de TVA : pas d'identifiant de substitution vérifié (ADR 0002, `[C]`).
        let categorie = crate::exoneration(entreprise, document, regles)
            .ok()
            .flatten()
            .map(|e| e.categorie);
        a.si(
            categorie.is_some_and(|c| matches!(c.as_str(), "E" | "AE" | "K" | "G"))
                && vide(&entreprise.num_tva),
            "BR-E-02",
            "Facture électronique : renseignez le n° de TVA intracommunautaire de l'entreprise dans le Profil (il se demande au service des impôts). Avec la catégorie de TVA réglée dans les Règles, la norme EN 16931 l'attend ; ce choix est à confirmer (ADR 0002).",
        );
        for message in crate::verifier_deductions(document) {
            a.si(true, "FACTURE §7", message);
        }
    }
    a.si(
        document.type_document.est_facturation() && document.lignes.iter().any(|l| l.optionnelle),
        "FACTURE §7",
        "Une facture ne contient pas d'option : retirez la case « Option » des lignes, ou facturez depuis le devis accepté.",
    );
    a.si(
        document.type_document == TypeDocument::Avoir && document.facture_origine.is_none(),
        "FACTURE §17",
        "Un avoir doit référencer la facture d'origine : créez-le depuis la facture à corriger.",
    );
    // Client.
    let Some(client) = &document.client else {
        a.si(true, "F-30", "Choisissez ou créez un client.");
        return a.0;
    };
    let particulier = client.type_client == TypeClient::Particulier;
    a.si(
        client.nom.trim().is_empty(),
        "F-30",
        "Le client doit avoir un nom.",
    );
    a.si(
        !est_devis && client.adresse_facturation().is_none_or(|ad| ad.est_vide()),
        "F-30",
        "Renseignez l'adresse de facturation du client.",
    );
    a.si(
        tva_des_deux && vide(&client.num_tva),
        "F-31",
        "Autoliquidation ou opération intracommunautaire : renseignez le n° de TVA du client.",
    );
    if !est_devis && client.type_client == TypeClient::Professionnel && client.pays() == "FR" {
        let cle = match entreprise.taille {
            Taille::Micro | Taille::Pme => "date.nouvelles_mentions.pme_micro",
            Taille::Eti | Taille::Ge => "date.nouvelles_mentions.eti_ge",
        };
        let obligatoire = regles.date(cle, date).is_ok_and(|depuis| date >= depuis);
        a.si(
            obligatoire && vide(&client.siren),
            "F-32",
            "Renseignez le SIREN du client : mention obligatoire à cette date.",
        );
    }

    // Lignes (F-40 à F-43, D-40 à D-43).
    let taux_admis = taux(regles, "tva.taux.metropole", date);
    let taux_travaux = taux(regles, "tva.taux.travaux_reduits", date);
    if taux_travaux.is_empty() {
        a.si(true, "regles", "Règle « tva.taux.travaux_reduits » absente à cette date : ajoutez-la dans l'écran Règles.");
    }
    let articles: Vec<_> = document
        .lignes
        .iter()
        .enumerate()
        .filter(|(_, l)| l.est_article())
        .collect();
    a.si(
        articles.is_empty(),
        "F-40",
        "Ajoutez au moins une ligne chiffrée.",
    );
    for (i, l) in &articles {
        let n = i + 1;
        a.si(
            l.designation.trim().is_empty(),
            "F-40",
            format!("Ligne {n} : saisissez la désignation."),
        );
        a.si(
            l.quantite.is_zero(),
            "F-41",
            format!("Ligne {n} : la quantité ne peut pas être nulle."),
        );
        a.si(
            est_devis && l.unite.trim().is_empty(),
            "D-41",
            format!("Ligne {n} : choisissez une unité (heure, m², forfait…)."),
        );
        if !sans_tva {
            match l.taux_tva {
                None => a.si(true, "F-43", format!("Ligne {n} : choisissez un taux de TVA, ou un motif d'exonération pour le document.")),
                Some(t) => a.si(
                    !taux_admis.contains(&t),
                    "F-43",
                    format!("Ligne {n} : le taux de {} % n'est pas un taux de TVA en vigueur.", format::nombre(t)),
                ),
            }
        }
        if entreprise.activite_batiment {
            a.si(
                l.categorie_travaux.is_none(),
                "D-44",
                format!("Ligne {n} : indiquez s'il s'agit de main-d'œuvre ou de fournitures."),
            );
        }
        // TVA réduite sur travaux dans un logement : hors v1 (BOI-LETTRE-000280 non intégré).
        let reduit = l.taux_tva.is_some_and(|t| taux_travaux.contains(&t));
        a.si(
            entreprise.activite_batiment && particulier && reduit && !sans_tva,
            "DEVIS §5",
            format!("Ligne {n} : la TVA réduite sur travaux n'est pas encore prise en charge par Ristréo ; utilisez le taux normal."),
        );
    }

    // Règlement B2B : plafonds de délai (FACTURE §3).
    if !est_devis && client.est_professionnel() {
        let (cle, libelle) = if document.fin_de_mois {
            ("delai.paiement.max_fin_de_mois_jours", " fin de mois")
        } else {
            ("delai.paiement.max_jours", "")
        };
        if let Ok(max) = regles.entier(cle, date) {
            a.si(
                document.delai_paiement_jours > max,
                "FACTURE §3",
                format!("Délai de paiement trop long : {max} jours{libelle} au plus entre professionnels."),
            );
        }
    }

    // Particulier : médiateur (D-22, FACTURE §6).
    a.si(
        particulier && entreprise.mediateur.is_none(),
        "D-22",
        "Client particulier : renseignez votre médiateur de la consommation dans le Profil.",
    );
    a.si(
        entreprise.activite_batiment && entreprise.assurance.is_none(),
        "F-19",
        "Activité du bâtiment : renseignez votre assurance professionnelle dans le Profil.",
    );

    if est_devis {
        a.si(
            document.date_validite.is_none_or(|v| v < date),
            "D-04",
            "Indiquez la date de fin de validité du devis (postérieure à sa date).",
        );
        if particulier {
            a.si(
                vide(&entreprise.telephone) || vide(&entreprise.email),
                "D-20",
                "Client particulier : renseignez votre téléphone et votre e-mail dans le Profil.",
            );
            a.si(
                vide(&document.delai_execution),
                "D-50",
                "Client particulier : indiquez la date ou le délai d'exécution.",
            );
        }
        if entreprise.activite_batiment {
            a.si(
                entreprise.taux_horaire_ttc.is_none(),
                "DEVIS §5",
                "Bâtiment : renseignez votre taux horaire de main-d'œuvre TTC dans le Profil.",
            );
            a.si(
                vide(&entreprise.frais_deplacement),
                "DEVIS §5",
                "Bâtiment : renseignez vos frais de déplacement dans le Profil (« aucun » si gratuits).",
            );
            a.si(
                vide(&document.dechets),
                "D-70",
                "Bâtiment : décrivez l'enlèvement et la gestion des déchets, et leur coût.",
            );
        }
        if let Some(acompte) = &document.acompte {
            a.si(
                acompte.pourcentage <= Decimal::ZERO || acompte.pourcentage > Decimal::ONE_HUNDRED,
                "D-52",
                "Le pourcentage d'acompte ou d'arrhes doit être compris entre 0 et 100 %.",
            );
            a.si(
                document.hors_etablissement && particulier && !document.travaux_urgents,
                "D-82",
                "Contrat hors établissement : aucun paiement ne peut être exigé avant la fin du délai légal ; retirez l'acompte.",
            );
        }
    }

    // Toutes les règles datées nécessaires aux mentions doivent exister à la date.
    if let Err(e) = mentions(entreprise, client, document, regles) {
        a.si(true, "regles", e.to_string());
    }
    a.0
}
