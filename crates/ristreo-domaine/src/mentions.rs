//! Mentions déduites du profil, du client et du document, à la date d'émission
//! (FACTURE §2 à §6, DEVIS §3 à §7). Chaque texte vient d'un gabarit de la table `regle`.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    Client, Document, Entreprise, Error, Nature, QualificationAcompte, Regles, Source, TypeClient,
    TypeDocument, calculer_totaux, format,
};

/// Mention calculée par le domaine ; un thème ne peut jamais la masquer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mention {
    /// Identifiant de la règle métier (« F-53 », « D-80 », « FACTURE §5 »…).
    pub id: String,
    /// Code de sujet UNTDID 4451 (BT-21), par ex. « PMT » pour l'indemnité de recouvrement.
    pub code: Option<String>,
    pub texte: String,
    pub source: Source,
}

/// Accumulateur : résout chaque gabarit à la date d'émission.
struct Liste<'a> {
    regles: &'a Regles,
    date: NaiveDate,
    mentions: Vec<Mention>,
}

impl Liste<'_> {
    fn ajouter(
        &mut self,
        id: &str,
        code: Option<&str>,
        cle: &str,
        variables: &[(&str, &str)],
    ) -> Result<(), Error> {
        let (texte, source) = self.regles.gabarit(cle, self.date, variables)?;
        self.mentions.push(Mention {
            id: id.into(),
            code: code.map(Into::into),
            texte,
            source,
        });
        Ok(())
    }
}

/// Le document est-il sans TVA (franchise à la date, exonération ou autoliquidation) ?
pub fn sans_tva(entreprise: &Entreprise, document: &Document) -> bool {
    entreprise.en_franchise_au(document.date_regime()) || document.motif_tva.is_some()
}

/// Dénomination imprimée, suivie de « EI » pour une entreprise individuelle (F-11, D-11).
pub fn denomination_vendeur(
    entreprise: &Entreprise,
    regles: &Regles,
    date: NaiveDate,
) -> Result<String, Error> {
    let nom = entreprise.denomination.trim();
    if !entreprise.forme.est_individuelle() {
        return Ok(nom.into());
    }
    let (ei, _) = regles.gabarit("mention.F-11", date, &[])?;
    let deja = nom.split_whitespace().any(|mot| mot == ei)
        || nom.to_lowercase().contains("entrepreneur individuel");
    Ok(if deja {
        nom.into()
    } else {
        format!("{nom} {ei}")
    })
}

/// Toutes les mentions du document, dans l'ordre d'impression.
pub fn mentions(
    entreprise: &Entreprise,
    client: &Client,
    document: &Document,
    regles: &Regles,
) -> Result<Vec<Mention>, Error> {
    let date = document.date_emission;
    let mut m = Liste {
        regles,
        date,
        mentions: Vec::new(),
    };
    let est_devis = document.type_document == TypeDocument::Devis;
    let particulier = client.type_client == TypeClient::Particulier;
    let franchise = entreprise.en_franchise_au(document.date_regime());
    let totaux = calculer_totaux(
        &document.lignes,
        document.remise_globale.as_ref(),
        sans_tva(entreprise, document),
    );

    // Vendeur (F-12 à F-16, F-19, D-12 à D-23).
    match (&entreprise.siret, &entreprise.siren) {
        (Some(siret), _) => m.ajouter("F-12", None, "mention.F-12.siret", &[("numero", siret)])?,
        (None, Some(siren)) => {
            m.ajouter("F-12", None, "mention.F-12.siren", &[("numero", siren)])?
        }
        (None, None) if entreprise.siret_en_cours => {
            m.ajouter("F-12", None, "mention.F-12.en_cours", &[])?
        }
        (None, None) => {}
    }
    if let (Some(ville), Some(siren)) = (&entreprise.rcs_ville, &entreprise.siren) {
        m.ajouter(
            "F-13",
            None,
            "mention.F-13",
            &[("ville", ville), ("siren", siren)],
        )?;
    }
    if let (true, Some(capital)) = (entreprise.forme.est_societe(), entreprise.capital) {
        let capital = format::euros(capital);
        m.ajouter(
            "F-14",
            None,
            "mention.F-14",
            &[("forme", entreprise.forme.sigle()), ("capital", &capital)],
        )?;
    }
    if entreprise.en_liquidation {
        m.ajouter("F-15", None, "mention.F-15", &[])?;
    }
    if let Some(num) = &entreprise.num_tva {
        m.ajouter("F-16", None, "mention.F-16", &[("numero", num)])?;
    }
    if let Some(texte) = &entreprise.profession_reglementee {
        m.ajouter("D-23", None, "mention.D-23", &[("texte", texte)])?;
    }
    if let Some(a) = &entreprise.assurance {
        m.ajouter(
            "F-19",
            None,
            "mention.F-19",
            &[
                ("assureur", &a.assureur),
                ("coordonnees", &a.coordonnees),
                ("contrat", &a.contrat),
                ("zone", &a.zone),
            ],
        )?;
    }

    // Liens (FACTURE §7, DEVIS §9).
    if let (TypeDocument::Avoir, Some(origine)) =
        (document.type_document, &document.facture_origine)
    {
        m.ajouter(
            "FACTURE §7",
            None,
            "mention.avoir",
            &[
                ("numero", &origine.numero),
                ("date", &format::date(origine.date)),
            ],
        )?;
    }
    if let (true, Some(origine)) = (est_devis, &document.avenant_de) {
        m.ajouter(
            "DEVIS §9",
            None,
            "mention.avenant",
            &[
                ("numero", &origine.numero),
                ("date", &format::date(origine.date)),
            ],
        )?;
    }
    // Document (F-03, F-04, F-33, D-32).
    if let (false, Some(op)) = (est_devis, document.date_operation)
        && op != date
    {
        m.ajouter("F-03", None, "mention.F-03", &[("date", &format::date(op))])?;
    }
    if let Some(bc) = &document.bon_commande {
        m.ajouter("F-04", None, "mention.F-04", &[("numero", bc)])?;
    }
    if let Some(adresse) = &document.adresse_livraison {
        let (id, cle) = if est_devis {
            ("D-32", "mention.D-32")
        } else {
            ("F-33", "mention.F-33")
        };
        m.ajouter(id, None, cle, &[("adresse", &adresse.sur_une_ligne())])?;
    }

    // TVA (FACTURE §4 et §5, DEVIS §4) : la franchise l'emporte sur tout autre motif.
    if franchise {
        m.ajouter("FACTURE §4.1", None, "mention.tva.franchise", &[])?;
    } else if let Some(motif) = document.motif_tva {
        m.ajouter(
            "FACTURE §5",
            None,
            &format!("mention.tva.{}", motif.cle()),
            &[],
        )?;
    }

    if !est_devis {
        // Nature des opérations (F-48) et option sur les débits (F-49).
        let articles = document.lignes.iter().filter(|l| l.est_article());
        let biens = articles.clone().any(|l| l.nature == Nature::Bien);
        let services = articles.clone().any(|l| l.nature == Nature::Service);
        let cle = match (biens, services) {
            (true, true) => Some("mention.F-48.mixte"),
            (true, false) => Some("mention.F-48.biens"),
            (false, true) => Some("mention.F-48.services"),
            (false, false) => None,
        };
        if let Some(cle) = cle {
            m.ajouter("F-48", None, cle, &[])?;
        }
        if entreprise.option_debits && !franchise {
            m.ajouter("F-49", None, "mention.F-49", &[])?;
        }
    }

    if est_devis {
        // DEVIS §3.1, §3.5 et §5.
        match document.prix_devis {
            Some(prix) if prix > Decimal::ZERO => m.ajouter(
                "D-05",
                None,
                "mention.D-05.payant",
                &[("montant", &format::euros(prix))],
            )?,
            _ => m.ajouter("D-05", None, "mention.D-05.gratuit", &[])?,
        }
        if entreprise.activite_batiment {
            if let Some(taux) = entreprise.taux_horaire_ttc {
                m.ajouter(
                    "DEVIS §5",
                    None,
                    "mention.batiment.taux_horaire",
                    &[("taux", &format::euros(taux))],
                )?;
            }
            if let Some(texte) = &entreprise.frais_deplacement {
                m.ajouter(
                    "DEVIS §5",
                    None,
                    "mention.batiment.deplacement",
                    &[("texte", texte)],
                )?;
            }
        }
        if let Some(texte) = &document.delai_execution {
            m.ajouter("D-50", None, "mention.D-50", &[("texte", texte)])?;
        }
        if let Some(texte) = &document.conditions_paiement {
            m.ajouter("D-51", None, "mention.D-51", &[("texte", texte)])?;
        }
        if let Some(acompte) = &document.acompte {
            let montant = crate::ligne::arrondir(
                totaux.total_ttc * acompte.pourcentage / Decimal::ONE_HUNDRED,
            );
            let cle = match acompte.qualification {
                QualificationAcompte::Acompte => "mention.D-52.acompte",
                QualificationAcompte::Arrhes => "mention.D-52.arrhes",
            };
            m.ajouter(
                "D-52",
                None,
                cle,
                &[
                    ("pourcentage", &format::nombre(acompte.pourcentage)),
                    ("montant", &format::euros(montant)),
                ],
            )?;
        }
        if particulier {
            m.ajouter("D-53", None, "mention.D-53", &[])?;
        }
        if let Some(texte) = &entreprise.cgv {
            m.ajouter("D-54", None, "mention.D-54", &[("texte", texte)])?;
        }
        if entreprise.activite_batiment {
            if let Some(texte) = &document.dechets {
                m.ajouter("D-70", None, "mention.D-70", &[("texte", texte)])?;
            }
            if entreprise.assurance.is_some() {
                m.ajouter("D-72", None, "mention.D-72", &[])?;
            }
        }
        if document.hors_etablissement && particulier {
            if document.travaux_urgents {
                m.ajouter("D-81", None, "mention.D-81", &[])?;
            } else {
                m.ajouter("D-80", None, "mention.D-80", &[])?;
            }
            m.ajouter("D-82", None, "mention.D-82", &[])?;
        }
    }

    // Règlement (F-50 à F-53, D-55 en B2B) ; F-51 aussi recommandé envers un particulier.
    match &document.escompte {
        Some(conditions) => m.ajouter(
            "F-51",
            Some("AAB"),
            "mention.F-51.conditions",
            &[("conditions", conditions)],
        )?,
        None => m.ajouter("F-51", Some("AAB"), "mention.F-51", &[])?,
    }
    if client.est_professionnel() {
        let taux = format::montant(regles.decimal("taux.penalites_bce_plus_10", date)?);
        m.ajouter("F-52", Some("PMD"), "mention.F-52", &[("taux", &taux)])?;
        let montant = format::nombre(regles.decimal("montant.indemnite_recouvrement", date)?);
        m.ajouter(
            "F-53",
            Some("PMT"),
            "mention.F-53",
            &[("montant", &montant)],
        )?;
    }

    // Consommateurs (FACTURE §6, D-22).
    if particulier {
        let garantie = document
            .lignes
            .iter()
            .any(|l| l.est_article() && l.nature == Nature::Bien && l.garantie_conformite);
        if garantie {
            m.ajouter("FACTURE §6", None, "mention.garantie_conformite", &[])?;
        }
        if let Some(med) = &entreprise.mediateur {
            m.ajouter(
                "D-22",
                None,
                "mention.mediateur",
                &[("nom", &med.nom), ("site", &med.site)],
            )?;
        }
    }

    // Champs personnalisés : texte de l'utilisateur, imprimé tel quel.
    for champ in &entreprise.champs_personnalises {
        if (est_devis && champ.sur_devis) || (!est_devis && champ.sur_factures) {
            m.mentions.push(Mention {
                id: "personnalise".into(),
                code: None,
                texte: format!("{} : {}", champ.libelle, champ.valeur),
                source: Source::Utilisateur,
            });
        }
    }

    Ok(m.mentions)
}
