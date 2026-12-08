//! Commandes du J2 autour des liens entre documents : avoir, acompte, situation, solde,
//! avenant (FACTURE §7, DEVIS §9), et suivi de la franchise (FACTURE §4.1).

use chrono::NaiveDate;
use ristreo_domaine::{
    Document, FactureLiee, Part, SuiviFranchise, facturer_acompte, facturer_situation,
    facturer_solde, suivi_franchise,
};
use ristreo_stockage::Base;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::Etat;
use crate::commandes::{R, aujourdhui, base, horodatage, texte};

/// Facturation demandée depuis un devis accepté.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Facturation {
    Acompte(Part),
    /// Avancement cumulé, en pourcentage.
    Situation(Decimal),
    Solde,
}

fn delai(base: &Base, jour: NaiveDate) -> R<u32> {
    base.regles()
        .map_err(texte)?
        .entier("delai.paiement.defaut_jours", jour)
        .map_err(texte)
}

/// Brouillon d'avoir total sur une facture validée, enregistré.
pub fn preparer_avoir(base: &mut Base, facture_id: Uuid, jour: NaiveDate) -> R<Document> {
    let fige = base.document_fige(facture_id).map_err(texte)?;
    let reference = fige
        .document
        .reference(fige.totaux.total_ttc)
        .ok_or("Validez la facture avant de créer un avoir.")?;
    let deja: Decimal = base
        .avoirs_de(facture_id)
        .map_err(texte)?
        .iter()
        .map(|a| a.totaux.total_ttc)
        .sum();
    if deja >= fige.totaux.total_ttc {
        return Err(format!(
            "La facture {} est déjà entièrement créditée par avoir.",
            reference.numero
        ));
    }
    // Lignes reprises du figé (copie exacte de la pièce émise).
    let mut facture = base.document(facture_id).map_err(texte)?;
    facture.lignes = fige.document.lignes.clone();
    let avoir = facture.avoir(reference, jour).map_err(texte)?;
    base.enregistrer_brouillon(avoir, &horodatage())
        .map_err(texte)
}

/// Brouillon de facture d'acompte, de situation ou de solde sur un devis accepté, enregistré.
pub fn preparer_facturation(
    base: &mut Base,
    devis_id: Uuid,
    demande: Facturation,
    jour: NaiveDate,
) -> R<Document> {
    let devis = base.document(devis_id).map_err(texte)?;
    let deja: Vec<FactureLiee> = base.factures_liees(devis_id).map_err(texte)?;
    let regles = base.regles().map_err(texte)?;
    let entreprise = base.entreprise().map_err(texte)?.unwrap_or_default();
    let delai = delai(base, jour)?;
    let facture = match demande {
        Facturation::Acompte(part) => {
            facturer_acompte(&entreprise, &devis, part, &deja, &regles, jour, delai)
        }
        Facturation::Situation(avancement) => {
            facturer_situation(&devis, avancement, &deja, &regles, jour, delai)
        }
        Facturation::Solde => facturer_solde(&devis, &deja, &regles, jour, delai),
    }
    .map_err(texte)?;
    base.enregistrer_brouillon(facture, &horodatage())
        .map_err(texte)
}

/// Facture totale (J1) : refusée si des acomptes ou situations existent déjà (passer par le solde).
pub fn preparer_facture_totale(base: &mut Base, devis_id: Uuid, jour: NaiveDate) -> R<Document> {
    if !base.factures_liees(devis_id).map_err(texte)?.is_empty() {
        return Err("Ce devis a déjà des factures (acompte ou situation) : utilisez « Facturer le solde » pour les déduire.".into());
    }
    let delai = delai(base, jour)?;
    let facture = base
        .document(devis_id)
        .map_err(texte)?
        .facturer(jour, delai)
        .map_err(texte)?;
    base.enregistrer_brouillon(facture, &horodatage())
        .map_err(texte)
}

/// Brouillon d'avenant à un devis accepté, enregistré.
pub fn preparer_avenant(base: &mut Base, devis_id: Uuid, jour: NaiveDate) -> R<Document> {
    let fige = base.document_fige(devis_id).map_err(texte)?;
    let reference = fige
        .document
        .reference(fige.totaux.total_ttc)
        .ok_or("Envoyez le devis avant de créer un avenant.")?;
    let avenant = base
        .document(devis_id)
        .map_err(texte)?
        .avenant(reference, jour)
        .map_err(texte)?;
    base.enregistrer_brouillon(avenant, &horodatage())
        .map_err(texte)
}

/// Jauges de la franchise de l'année ; `None` si l'entreprise n'est pas en franchise ce jour.
pub fn suivi(base: &Base, jour: NaiveDate) -> R<Option<SuiviFranchise>> {
    let Some(entreprise) = base.entreprise().map_err(texte)? else {
        return Ok(None);
    };
    if !entreprise.en_franchise_au(jour) {
        return Ok(None);
    }
    let cumul = base.cumul_annuel(jour).map_err(texte)?;
    Ok(Some(suivi_franchise(
        cumul,
        jour,
        &base.regles().map_err(texte)?,
    )))
}

// --- Commandes ---

#[tauri::command]
pub async fn creer_avoir(etat: State<'_, Etat>, id: Uuid) -> R<Document> {
    preparer_avoir(&mut *base(&etat)?, id, aujourdhui())
}

#[tauri::command]
pub async fn facturer(etat: State<'_, Etat>, id: Uuid, demande: Facturation) -> R<Document> {
    preparer_facturation(&mut *base(&etat)?, id, demande, aujourdhui())
}

#[tauri::command]
pub async fn creer_avenant(etat: State<'_, Etat>, id: Uuid) -> R<Document> {
    preparer_avenant(&mut *base(&etat)?, id, aujourdhui())
}

#[tauri::command]
pub async fn factures_liees(etat: State<'_, Etat>, id: Uuid) -> R<Vec<FactureLiee>> {
    base(&etat)?.factures_liees(id).map_err(texte)
}

#[tauri::command]
pub async fn suivi_franchise_annee(etat: State<'_, Etat>) -> R<Option<SuiviFranchise>> {
    suivi(&*base(&etat)?, aujourdhui())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commandes::{emettre_document, nouveau};
    use ristreo_domaine::*;
    use rust_decimal_macros::dec;

    fn sas() -> Entreprise {
        Entreprise {
            denomination: "Brûlerie des Remparts".into(),
            forme: FormeJuridique::Sas,
            adresse_siege: Adresse {
                ligne: "12 rue du Torréfacteur".into(),
                code_postal: "34000".into(),
                ville: "Montpellier".into(),
                pays: "FR".into(),
            },
            siren: Some("900000001".into()),
            rcs_ville: Some("Montpellier".into()),
            capital: Some(dec!(10000)),
            num_tva: Some("FR68900000001".into()),
            regimes_tva: vec![PeriodeRegime {
                regime: RegimeTva::ReelNormal,
                depuis: NaiveDate::from_ymd_opt(2020, 1, 1).unwrap(),
            }],
            ..Entreprise::default()
        }
    }

    fn client(base: &Base) -> Client {
        base.enregistrer_client(Client {
            type_client: TypeClient::Professionnel,
            nom: "Café Lumière SARL".into(),
            siren: Some("900000002".into()),
            adresses: vec![AdresseClient {
                usage: UsageAdresse::Facturation,
                adresse: sas().adresse_siege,
            }],
            ..Client::default()
        })
        .unwrap()
    }

    /// Parcours du critère de fin : acompte puis solde depuis un devis accepté, puis avoir
    /// partiel ; chaque pièce est un Factur-X dont le XML joint est celui stocké.
    #[test]
    fn acompte_solde_puis_avoir_partiel_depuis_un_devis_accepte() {
        let mut base = Base::en_memoire().unwrap();
        base.enregistrer_entreprise(&sas()).unwrap();
        let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let mut devis = nouveau(&base, TypeDocument::Devis, jour).unwrap();
        devis.client = Some(client(&base));
        devis.lignes = vec![Ligne {
            designation: "Machine espresso".into(),
            quantite: dec!(1),
            unite: "unité".into(),
            code_unite: "C62".into(),
            prix_unitaire_ht: dec!(2000),
            taux_tva: Some(dec!(20)),
            nature: Nature::Bien,
            ..Ligne::default()
        }];
        let devis = base.enregistrer_brouillon(devis, "h").unwrap();
        assert_eq!(
            emettre_document(&mut base, devis.id, jour).unwrap(),
            "D2026-000001"
        );
        base.changer_statut(devis.id, Statut::Accepte, "h").unwrap();

        let acompte = preparer_facturation(
            &mut base,
            devis.id,
            Facturation::Acompte(Part::Pourcentage(dec!(30))),
            jour,
        )
        .unwrap();
        assert_eq!(
            emettre_document(&mut base, acompte.id, jour).unwrap(),
            "F2026-000001"
        );
        // Facture totale refusée : il faut passer par le solde.
        assert!(preparer_facture_totale(&mut base, devis.id, jour).is_err());
        let solde = preparer_facturation(&mut base, devis.id, Facturation::Solde, jour).unwrap();
        assert_eq!(
            emettre_document(&mut base, solde.id, jour).unwrap(),
            "F2026-000002"
        );
        let fige = base.document_fige(solde.id).unwrap();
        assert_eq!(fige.totaux.total_ht, dec!(1400.00));
        assert_eq!(fige.document.factures_deduites[0].numero, "F2026-000001");

        let mut avoir = preparer_avoir(&mut base, solde.id, jour).unwrap();
        avoir.lignes.retain(|l| l.reference.is_none());
        avoir.lignes[0].prix_unitaire_ht = dec!(100);
        let avoir = base.enregistrer_brouillon(avoir, "h").unwrap();
        assert_eq!(
            emettre_document(&mut base, avoir.id, jour).unwrap(),
            "A2026-000001"
        );
        for id in [acompte.id, solde.id, avoir.id] {
            let pdf = base.pdf(id).unwrap().unwrap();
            let xml = base.xml(id).unwrap().unwrap();
            assert_eq!(ristreo_documents::extraire_xml(&pdf).unwrap(), xml);
        }
        let xml = String::from_utf8(base.xml(avoir.id).unwrap().unwrap()).unwrap();
        assert!(xml.contains("<ram:TypeCode>381</ram:TypeCode>"));
        assert!(xml.contains("<ram:IssuerAssignedID>F2026-000002</ram:IssuerAssignedID>"));
        assert_eq!(base.verifier_journal().unwrap(), 5);
    }

    #[test]
    fn avenant_et_suivi_hors_franchise() {
        let mut base = Base::en_memoire().unwrap();
        base.enregistrer_entreprise(&sas()).unwrap();
        let jour = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        assert_eq!(suivi(&base, jour).unwrap(), None);
        let mut devis = nouveau(&base, TypeDocument::Devis, jour).unwrap();
        devis.client = Some(client(&base));
        devis.lignes = vec![Ligne {
            designation: "Formation".into(),
            quantite: dec!(1),
            unite: "forfait".into(),
            prix_unitaire_ht: dec!(500),
            taux_tva: Some(dec!(20)),
            ..Ligne::default()
        }];
        let devis = base.enregistrer_brouillon(devis, "h").unwrap();
        emettre_document(&mut base, devis.id, jour).unwrap();
        assert!(preparer_avenant(&mut base, devis.id, jour).is_err());
        base.changer_statut(devis.id, Statut::Accepte, "h").unwrap();
        let avenant = preparer_avenant(&mut base, devis.id, jour).unwrap();
        assert_eq!(avenant.avenant_de.unwrap().numero, "D2026-000001");
        assert!(avenant.lignes.is_empty());
    }
}
