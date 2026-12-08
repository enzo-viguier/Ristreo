//! Lecture des factures fournisseurs reçues (affichage seulement) : Factur-X ou CII.
//! La pièce est toujours conservée telle que reçue ; une lecture impossible donne `None`.

use quick_xml::Reader;
use quick_xml::events::Event;
use ristreo_domaine::{DonneesRecues, FormatFacture};

use crate::extraire_xml;

/// Au-delà, la pièce est conservée sans être lue (constante technique).
const TAILLE_MAX: usize = 20 * 1024 * 1024;

/// Format reconnu et données lues, si possible.
pub fn lire_facture_recue(octets: &[u8]) -> (FormatFacture, Option<DonneesRecues>) {
    if octets.len() > TAILLE_MAX {
        return (FormatFacture::Autre, None);
    }
    if octets.starts_with(b"%PDF") {
        let donnees = extraire_xml(octets).ok().and_then(|x| lire_cii(&x));
        return (FormatFacture::FacturX, donnees);
    }
    let debut = String::from_utf8_lossy(&octets[..octets.len().min(2048)]);
    if debut.contains("CrossIndustryInvoice") {
        (FormatFacture::Cii, lire_cii(octets))
    } else if debut.contains("urn:oasis:names:specification:ubl") {
        // UBL : conservé, données non lues au J4.
        (FormatFacture::Ubl, None)
    } else {
        (FormatFacture::Autre, None)
    }
}

/// Champs utiles d'un XML CII, repérés par leur chemin (sans préfixes). `quick-xml` ne résout
/// aucune entité externe.
fn lire_cii(xml: &[u8]) -> Option<DonneesRecues> {
    let mut lecteur = Reader::from_reader(xml);
    let mut chemin: Vec<String> = Vec::new();
    let mut d = DonneesRecues::default();
    let mut tampon = Vec::new();
    // Texte de l'élément courant : quick-xml livre `&amp;` et consorts en événements à part.
    let mut texte = String::new();
    loop {
        match lecteur.read_event_into(&mut tampon).ok()? {
            Event::Start(e) => {
                chemin.push(AsRef::<str>::as_ref(&e.local_name()).to_string());
                texte.clear();
            }
            Event::Text(t) => {
                let brut: &str = t.as_ref();
                texte.push_str(&quick_xml::escape::unescape(brut).ok()?);
            }
            Event::GeneralRef(r) => {
                if let Some(c) = r.resolve_char_ref().ok()? {
                    texte.push(c);
                } else {
                    texte.push_str(quick_xml::escape::resolve_predefined_entity(r.as_ref())?);
                }
            }
            Event::End(_) => {
                noter(&mut d, &chemin.join("/"), texte.trim());
                texte.clear();
                chemin.pop();
            }
            Event::Eof => break,
            _ => {}
        }
        tampon.clear();
    }
    (!d.numero.is_empty()).then_some(d)
}

/// Range la valeur d'un élément selon son chemin.
fn noter(d: &mut DonneesRecues, c: &str, valeur: &str) {
    if valeur.is_empty() {
        return;
    }
    let fin = |s: &str| c.ends_with(s);
    let decimal = || valeur.parse().ok();
    let v = || valeur.to_string();
    if fin("ExchangedDocument/ID") {
        d.numero = v();
    } else if fin("ExchangedDocument/IssueDateTime/DateTimeString") {
        d.date = Some(v());
    } else if fin("SellerTradeParty/Name") {
        d.fournisseur = v();
    } else if fin("SellerTradeParty/SpecifiedLegalOrganization/ID") {
        d.fournisseur_siren = Some(v());
    } else if fin("SellerTradeParty/SpecifiedTaxRegistration/ID") {
        d.fournisseur_tva = Some(v());
    } else if fin("SpecifiedTradeSettlementHeaderMonetarySummation/TaxBasisTotalAmount") {
        d.total_ht = decimal();
    } else if fin("SpecifiedTradeSettlementHeaderMonetarySummation/TaxTotalAmount") {
        d.total_tva = decimal();
    } else if fin("SpecifiedTradeSettlementHeaderMonetarySummation/GrandTotalAmount") {
        d.total_ttc = decimal();
    } else if fin("DueDateDateTime/DateTimeString") {
        d.echeance = Some(v());
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn nom_avec_entite_lu_en_entier() {
        let xml = br#"<rsm:CrossIndustryInvoice xmlns:rsm="r" xmlns:ram="a"><rsm:ExchangedDocument><ram:ID>F-1</ram:ID></rsm:ExchangedDocument><ram:SellerTradeParty><ram:Name>Martin &amp; Fils &#233;</ram:Name></ram:SellerTradeParty></rsm:CrossIndustryInvoice>"#;
        let d = lire_cii(xml).unwrap();
        assert_eq!(d.numero, "F-1");
        assert_eq!(d.fournisseur, "Martin & Fils é");
    }
}
