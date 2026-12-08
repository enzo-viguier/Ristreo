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
    loop {
        match lecteur.read_event_into(&mut tampon).ok()? {
            Event::Start(e) => {
                let nom = AsRef::<str>::as_ref(&e.local_name()).to_string();
                chemin.push(nom);
            }
            Event::End(_) => {
                chemin.pop();
            }
            Event::Text(t) => {
                let brut: &str = t.as_ref();
                let valeur = quick_xml::escape::unescape(brut).ok()?.trim().to_string();
                if valeur.is_empty() {
                    continue;
                }
                let c = chemin.join("/");
                let fin = |s: &str| c.ends_with(s);
                let decimal = || valeur.parse().ok();
                if fin("ExchangedDocument/ID") {
                    d.numero = valeur;
                } else if fin("ExchangedDocument/IssueDateTime/DateTimeString") {
                    d.date = Some(valeur);
                } else if fin("SellerTradeParty/Name") {
                    d.fournisseur = valeur;
                } else if fin("SellerTradeParty/SpecifiedLegalOrganization/ID") {
                    d.fournisseur_siren = Some(valeur);
                } else if fin("SellerTradeParty/SpecifiedTaxRegistration/ID") {
                    d.fournisseur_tva = Some(valeur);
                } else if fin("SpecifiedTradeSettlementHeaderMonetarySummation/TaxBasisTotalAmount")
                {
                    d.total_ht = decimal();
                } else if fin("SpecifiedTradeSettlementHeaderMonetarySummation/TaxTotalAmount") {
                    d.total_tva = decimal();
                } else if fin("SpecifiedTradeSettlementHeaderMonetarySummation/GrandTotalAmount") {
                    d.total_ttc = decimal();
                } else if fin("DueDateDateTime/DateTimeString") {
                    d.echeance = Some(valeur);
                }
            }
            Event::Eof => break,
            _ => {}
        }
        tampon.clear();
    }
    (!d.numero.is_empty()).then_some(d)
}
