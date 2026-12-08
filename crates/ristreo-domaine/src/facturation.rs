//! Facturation d'un devis accepté par acompte, situations et solde (FACTURE §7, §16).
//!
//! Chaque facture déjà émise sur le devis est déduite par des lignes de quantité −1 (une par
//! taux et nature), à son montant HT net des avoirs : la TVA reste calculée par taux sur la
//! base nette, et le cumul facturé égale toujours l'avancement (situation) ou le devis (solde).

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::ligne::arrondir;
use crate::mentions::sans_tva;
use crate::totaux::ventiler;
use crate::{
    Document, DocumentFige, Entreprise, Error, GenreLigne, Ligne, Nature, NatureFacture, Reference,
    Regles, Remise, Statut, TypeDocument, calculer_totaux, format,
};

/// Base HT d'un couple (taux, nature), remise globale déduite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaseTaux {
    pub taux_tva: Option<Decimal>,
    pub nature: Nature,
    pub base_ht: Decimal,
}

/// Facture déjà émise sur le devis, avec ses bases nettes des avoirs qui la visent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactureLiee {
    pub reference: Reference,
    pub nature: NatureFacture,
    pub bases: Vec<BaseTaux>,
}

impl FactureLiee {
    /// `avoirs` : avoirs validés dont la facture d'origine est `facture`.
    pub fn depuis(facture: &DocumentFige, avoirs: &[DocumentFige]) -> Option<FactureLiee> {
        let mut bases = bases(
            &facture.document.lignes,
            facture.document.remise_globale.as_ref(),
        );
        for avoir in avoirs {
            for b in bases_doc(avoir) {
                ajouter(&mut bases, b.taux_tva, b.nature, -b.base_ht);
            }
        }
        Some(FactureLiee {
            reference: facture.document.reference(facture.totaux.total_ttc)?,
            nature: facture.document.nature_facture,
            bases,
        })
    }

    pub fn total_ht(&self) -> Decimal {
        self.bases.iter().map(|b| b.base_ht).sum()
    }
}

fn bases_doc(f: &DocumentFige) -> Vec<BaseTaux> {
    bases(&f.document.lignes, f.document.remise_globale.as_ref())
}

fn ajouter(bases: &mut Vec<BaseTaux>, taux: Option<Decimal>, nature: Nature, montant: Decimal) {
    match bases
        .iter_mut()
        .find(|b| b.taux_tva == taux && b.nature == nature)
    {
        Some(b) => b.base_ht += montant,
        None => bases.push(BaseTaux {
            taux_tva: taux,
            nature,
            base_ht: montant,
        }),
    }
}

/// Bases HT par (taux, nature), remise globale ventilée au prorata des lignes remisables
/// (hors déductions), comme dans `calculer_totaux`.
pub fn bases(lignes: &[Ligne], remise: Option<&Remise>) -> Vec<BaseTaux> {
    let mut bases = Vec::new();
    let mut remisables = Vec::new();
    for l in lignes.iter().filter(|l| l.est_article() && !l.optionnelle) {
        ajouter(&mut bases, l.taux_tva, l.nature, l.montant_ht());
        let r = if l.reference.is_some() {
            Decimal::ZERO
        } else {
            l.montant_ht()
        };
        ajouter(&mut remisables, l.taux_tva, l.nature, r);
    }
    let cle = |b: &BaseTaux| (b.taux_tva, b.nature == Nature::Service);
    bases.sort_by_key(cle);
    remisables.sort_by_key(cle);
    let montants: Vec<Decimal> = remisables.iter().map(|b| b.base_ht).collect();
    for (b, part) in bases.iter_mut().zip(ventiler(&montants, remise)) {
        b.base_ht -= part;
    }
    bases
}

/// Part du devis facturée en acompte.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// Pourcentage du total du devis.
    Pourcentage(Decimal),
    /// Montant TTC (converti en pourcentage du TTC du devis).
    Montant(Decimal),
}

fn verifier_devis(devis: &Document) -> Result<&str, Error> {
    if devis.type_document != TypeDocument::Devis || devis.statut != Statut::Accepte {
        return Err(Error::DevisNonAccepte);
    }
    devis.numero.as_deref().ok_or(Error::DevisNonAccepte)
}

fn erreur(message: impl Into<String>) -> Error {
    Error::Facturation(message.into())
}

/// Brouillon de facture lié au devis : client, adresse, motif et conditions copiés.
fn brouillon(devis: &Document, nature: NatureFacture, jour: NaiveDate, delai: u32) -> Document {
    Document {
        client: devis.client.clone(),
        adresse_livraison: devis.adresse_livraison.clone(),
        motif_tva: devis.motif_tva,
        conditions: devis.conditions.clone(),
        devis_origine: Some(devis.id),
        nature_facture: nature,
        ..Document::nouveau(TypeDocument::Facture, jour, delai)
    }
}

fn ligne_forfait(designation: String, b: &BaseTaux, montant: Decimal) -> Ligne {
    Ligne {
        genre: GenreLigne::Article,
        designation,
        quantite: Decimal::ONE,
        unite: "forfait".into(),
        code_unite: "LS".into(),
        prix_unitaire_ht: montant,
        taux_tva: b.taux_tva,
        nature: b.nature,
        ..Ligne::default()
    }
}

/// Lignes de déduction des factures déjà émises (quantité −1 : EN 16931 BR-27 interdit un prix négatif).
fn deduire(
    doc: &mut Document,
    deja: &[FactureLiee],
    regles: &Regles,
    jour: NaiveDate,
) -> Result<(), Error> {
    // Une facture entièrement annulée par avoir n'a plus rien à déduire.
    for f in deja
        .iter()
        .filter(|f| f.bases.iter().any(|b| !b.base_ht.is_zero()))
    {
        let date = format::date(f.reference.date);
        let (designation, _) = regles.gabarit(
            "libelle.deduction",
            jour,
            &[("numero", &f.reference.numero), ("date", &date)],
        )?;
        for b in f.bases.iter().filter(|b| !b.base_ht.is_zero()) {
            doc.lignes.push(Ligne {
                quantite: if b.base_ht > Decimal::ZERO {
                    Decimal::NEGATIVE_ONE
                } else {
                    Decimal::ONE
                },
                reference: Some(f.reference.numero.clone()),
                ..ligne_forfait(designation.clone(), b, b.base_ht.abs())
            });
        }
        doc.factures_deduites.push(f.reference.clone());
    }
    Ok(())
}

fn total_ht(doc: &Document) -> Decimal {
    calculer_totaux(
        &doc.lignes_facturables(),
        doc.remise_globale.as_ref(),
        false,
    )
    .total_ht
}

/// Le cumul facturé ne dépasse jamais le devis.
fn verifier_cumul(devis: &Document, deja: &[FactureLiee], nouveau: Decimal) -> Result<(), Error> {
    let deja: Decimal = deja.iter().map(FactureLiee::total_ht).sum();
    let reste = total_ht(devis) - deja;
    if nouveau > reste {
        return Err(erreur(format!(
            "le montant facturé ({}) dépasse le reste à facturer sur ce devis ({}).",
            format::euros(nouveau),
            format::euros(reste)
        )));
    }
    Ok(())
}

/// Contrôle, à l'émission, d'une facture créée depuis un devis face aux factures déjà émises
/// sur ce devis : une facture totale n'en suit aucune, un acompte ne dépasse pas le reste.
pub fn controler_facture_de_devis(
    devis: &Document,
    deja: &[FactureLiee],
    doc: &Document,
) -> Result<(), Error> {
    match doc.nature_facture {
        NatureFacture::Normale if deja.iter().any(|f| !f.total_ht().is_zero()) => Err(erreur(
            "ce devis a déjà des factures émises : supprimez ce brouillon et facturez le solde depuis le devis.",
        )),
        NatureFacture::Acompte => verifier_cumul(devis, deja, total_ht(doc)),
        _ => Ok(()),
    }
}

/// Facture d'acompte sur un devis accepté : une ligne par taux et nature du devis.
pub fn facturer_acompte(
    entreprise: &Entreprise,
    devis: &Document,
    part: Part,
    deja: &[FactureLiee],
    regles: &Regles,
    jour: NaiveDate,
    delai: u32,
) -> Result<Document, Error> {
    let numero = verifier_devis(devis)?;
    let pourcentage = match part {
        Part::Pourcentage(p) => p,
        Part::Montant(m) => {
            let ttc = calculer_totaux(
                &devis.lignes_facturables(),
                devis.remise_globale.as_ref(),
                sans_tva(entreprise, devis),
            )
            .total_ttc;
            if ttc <= Decimal::ZERO {
                return Err(erreur("le devis n'a pas de montant à facturer."));
            }
            (m * Decimal::ONE_HUNDRED / ttc).round_dp(4)
        }
    };
    if pourcentage <= Decimal::ZERO || pourcentage > Decimal::ONE_HUNDRED {
        return Err(erreur(
            "l'acompte doit être compris entre 0 et 100 % du devis.",
        ));
    }
    let (designation, _) = regles.gabarit(
        "libelle.acompte",
        jour,
        &[
            ("pourcentage", &format::nombre(pourcentage.round_dp(2))),
            ("devis", numero),
        ],
    )?;
    let mut doc = brouillon(devis, NatureFacture::Acompte, jour, delai);
    for b in bases(&devis.lignes_facturables(), devis.remise_globale.as_ref()) {
        let montant = arrondir(b.base_ht * pourcentage / Decimal::ONE_HUNDRED);
        if !montant.is_zero() {
            doc.lignes
                .push(ligne_forfait(designation.clone(), &b, montant));
        }
    }
    verifier_cumul(devis, deja, total_ht(&doc))?;
    Ok(doc)
}

/// Facture de situation : avancement cumulé du devis, factures précédentes déduites.
pub fn facturer_situation(
    devis: &Document,
    avancement_cumule: Decimal,
    deja: &[FactureLiee],
    regles: &Regles,
    jour: NaiveDate,
    delai: u32,
) -> Result<Document, Error> {
    let numero = verifier_devis(devis)?;
    if avancement_cumule <= Decimal::ZERO || avancement_cumule > Decimal::ONE_HUNDRED {
        return Err(erreur(
            "l'avancement cumulé doit être compris entre 0 et 100 %.",
        ));
    }
    let (designation, _) = regles.gabarit(
        "libelle.situation",
        jour,
        &[
            ("pourcentage", &format::nombre(avancement_cumule)),
            ("devis", numero),
        ],
    )?;
    let mut doc = brouillon(devis, NatureFacture::Situation, jour, delai);
    for b in bases(&devis.lignes_facturables(), devis.remise_globale.as_ref()) {
        let montant = arrondir(b.base_ht * avancement_cumule / Decimal::ONE_HUNDRED);
        if !montant.is_zero() {
            doc.lignes
                .push(ligne_forfait(designation.clone(), &b, montant));
        }
    }
    deduire(&mut doc, deja, regles, jour)?;
    if total_ht(&doc) <= Decimal::ZERO {
        return Err(erreur(
            "l'avancement cumulé ne dépasse pas ce qui est déjà facturé : rien à facturer.",
        ));
    }
    Ok(doc)
}

/// Facture de solde : lignes du devis, acomptes et situations déduits avec numéro et date.
pub fn facturer_solde(
    devis: &Document,
    deja: &[FactureLiee],
    regles: &Regles,
    jour: NaiveDate,
    delai: u32,
) -> Result<Document, Error> {
    verifier_devis(devis)?;
    let mut doc = brouillon(devis, NatureFacture::Solde, jour, delai);
    doc.lignes = devis.lignes_facturables();
    // La remise ne porte que sur les lignes du devis, jamais sur les déductions (`calculer_totaux`).
    doc.remise_globale = devis.remise_globale.clone();
    deduire(&mut doc, deja, regles, jour)?;
    if total_ht(&doc) < Decimal::ZERO {
        return Err(erreur(
            "les factures déjà émises dépassent le devis : établissez un avoir plutôt qu'un solde.",
        ));
    }
    if total_ht(&doc).is_zero() {
        return Err(erreur(
            "le devis est déjà entièrement facturé : aucun solde à facturer.",
        ));
    }
    Ok(doc)
}

/// Cohérence des déductions (FACTURE §7) : chaque facture déduite a ses lignes, chaque ligne
/// de déduction vise une facture listée. Renvoie les messages d'anomalie.
pub fn verifier_deductions(doc: &Document) -> Vec<String> {
    let mut messages = Vec::new();
    // Un avoir partiel peut ne créditer qu'une partie du solde, sans ses déductions.
    let partiel_permis = doc.type_document == TypeDocument::Avoir;
    for r in doc.factures_deduites.iter().filter(|_| !partiel_permis) {
        if !doc
            .lignes
            .iter()
            .any(|l| l.reference.as_deref() == Some(r.numero.as_str()))
        {
            messages.push(format!(
                "La facture déduite n° {} n'a plus de ligne de déduction : recréez la facture depuis le devis.",
                r.numero
            ));
        }
    }
    for l in doc.lignes.iter().filter_map(|l| l.reference.as_deref()) {
        if !doc.factures_deduites.iter().any(|r| r.numero == l) {
            messages.push(format!(
                "Une ligne déduit la facture n° {l}, absente des références du document."
            ));
        }
    }
    messages.dedup();
    messages
}
