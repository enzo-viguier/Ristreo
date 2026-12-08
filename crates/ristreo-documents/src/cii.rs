//! XML CII (UN/CEFACT D16B) au profil Factur-X EN 16931.

use std::io;

use chrono::NaiveDate;
use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesText, Event};
use ristreo_domaine::{Exoneration, Facture, Partie};
use rust_decimal::Decimal;

use crate::Error;

type W = Writer<Vec<u8>>;

/// Identifiant de spécification (BT-24) du profil EN 16931 de Factur-X.
const PROFIL_EN16931: &str = "urn:cen.eu:en16931:2017";

/// Génère le XML CII d'une facture.
pub fn generer_cii(facture: &Facture) -> Result<Vec<u8>, Error> {
    let totaux = facture.totaux();
    let exoneration = match &facture.exoneration {
        Some(e) => Some(e),
        None if totaux.par_taux.iter().any(|t| t.taux_tva.is_none()) => {
            return Err(Error::ExonerationManquante);
        }
        None => None,
    };
    let mut w = Writer::new_with_indent(Vec::new(), b' ', 2);
    w.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
    w.create_element("rsm:CrossIndustryInvoice")
        .with_attributes([
            ("xmlns:rsm", "urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100"),
            ("xmlns:qdt", "urn:un:unece:uncefact:data:standard:QualifiedDataType:100"),
            (
                "xmlns:ram",
                "urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100",
            ),
            ("xmlns:udt", "urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100"),
        ])
        .write_inner_content(|w| {
            w.create_element("rsm:ExchangedDocumentContext")
                .write_inner_content(|w| {
                    bloc(w, "ram:GuidelineSpecifiedDocumentContextParameter", |w| {
                        texte(w, "ram:ID", PROFIL_EN16931)
                    })
                })?;
            bloc(w, "rsm:ExchangedDocument", |w| {
                texte(w, "ram:ID", &facture.numero)?;
                texte(w, "ram:TypeCode", "380")?; // Facture commerciale (UNTDID 1001).
                date(w, "ram:IssueDateTime", facture.date_emission)?;
                for mention in &facture.mentions {
                    bloc(w, "ram:IncludedNote", |w| {
                        texte(w, "ram:Content", &mention.texte)?;
                        match &mention.code {
                            Some(code) => texte(w, "ram:SubjectCode", code),
                            None => Ok(()),
                        }
                    })?;
                }
                Ok(())
            })?;
            bloc(w, "rsm:SupplyChainTradeTransaction", |w| {
                for (i, ligne) in facture.lignes.iter().enumerate() {
                    bloc(w, "ram:IncludedSupplyChainTradeLineItem", |w| {
                        bloc(w, "ram:AssociatedDocumentLineDocument", |w| {
                            texte(w, "ram:LineID", &(i + 1).to_string())
                        })?;
                        bloc(w, "ram:SpecifiedTradeProduct", |w| {
                            texte(w, "ram:Name", &ligne.designation)
                        })?;
                        bloc(w, "ram:SpecifiedLineTradeAgreement", |w| {
                            bloc(w, "ram:NetPriceProductTradePrice", |w| {
                                texte(w, "ram:ChargeAmount", &ligne.prix_unitaire_ht.normalize().to_string())
                            })
                        })?;
                        bloc(w, "ram:SpecifiedLineTradeDelivery", |w| {
                            w.create_element("ram:BilledQuantity")
                                .with_attribute(("unitCode", code_unite(&ligne.unite)))
                                .write_text_content(BytesText::new(&ligne.quantite.normalize().to_string()))?;
                            Ok(())
                        })?;
                        bloc(w, "ram:SpecifiedLineTradeSettlement", |w| {
                            bloc(w, "ram:ApplicableTradeTax", |w| {
                                texte(w, "ram:TypeCode", "VAT")?;
                                categorie(w, ligne.taux_tva, exoneration)?;
                                texte(w, "ram:RateApplicablePercent", &taux(ligne.taux_tva))
                            })?;
                            bloc(w, "ram:SpecifiedTradeSettlementLineMonetarySummation", |w| {
                                texte(w, "ram:LineTotalAmount", &montant(ligne.montant_ht()))
                            })
                        })
                    })?;
                }
                bloc(w, "ram:ApplicableHeaderTradeAgreement", |w| {
                    partie(w, "ram:SellerTradeParty", &facture.vendeur)?;
                    partie(w, "ram:BuyerTradeParty", &facture.client)
                })?;
                w.create_element("ram:ApplicableHeaderTradeDelivery").write_empty()?;
                bloc(w, "ram:ApplicableHeaderTradeSettlement", |w| {
                    texte(w, "ram:InvoiceCurrencyCode", "EUR")?;
                    for t in &totaux.par_taux {
                        bloc(w, "ram:ApplicableTradeTax", |w| {
                            texte(w, "ram:CalculatedAmount", &montant(t.tva))?;
                            texte(w, "ram:TypeCode", "VAT")?;
                            if let (None, Some(e)) = (t.taux_tva, exoneration) {
                                texte(w, "ram:ExemptionReason", &e.motif)?;
                            }
                            texte(w, "ram:BasisAmount", &montant(t.base_ht))?;
                            categorie(w, t.taux_tva, exoneration)?;
                            if let (None, Some(e)) = (t.taux_tva, exoneration) {
                                texte(w, "ram:ExemptionReasonCode", &e.code_motif)?;
                            }
                            texte(w, "ram:RateApplicablePercent", &taux(t.taux_tva))
                        })?;
                    }
                    bloc(w, "ram:SpecifiedTradePaymentTerms", |w| {
                        date(w, "ram:DueDateDateTime", facture.date_echeance)
                    })?;
                    bloc(w, "ram:SpecifiedTradeSettlementHeaderMonetarySummation", |w| {
                        texte(w, "ram:LineTotalAmount", &montant(totaux.total_ht))?;
                        texte(w, "ram:TaxBasisTotalAmount", &montant(totaux.total_ht))?;
                        w.create_element("ram:TaxTotalAmount")
                            .with_attribute(("currencyID", "EUR"))
                            .write_text_content(BytesText::new(&montant(totaux.total_tva)))?;
                        texte(w, "ram:GrandTotalAmount", &montant(totaux.total_ttc))?;
                        texte(w, "ram:DuePayableAmount", &montant(totaux.total_ttc))
                    })
                })
            })
        })?;
    Ok(w.into_inner())
}

fn bloc(w: &mut W, nom: &str, contenu: impl FnOnce(&mut W) -> io::Result<()>) -> io::Result<()> {
    w.create_element(nom).write_inner_content(contenu)?;
    Ok(())
}

fn texte(w: &mut W, nom: &str, valeur: &str) -> io::Result<()> {
    w.create_element(nom)
        .write_text_content(BytesText::new(valeur))?;
    Ok(())
}

fn date(w: &mut W, nom: &str, d: NaiveDate) -> io::Result<()> {
    bloc(w, nom, |w| {
        w.create_element("udt:DateTimeString")
            .with_attribute(("format", "102"))
            .write_text_content(BytesText::new(&d.format("%Y%m%d").to_string()))?;
        Ok(())
    })
}

fn partie(w: &mut W, nom: &str, p: &Partie) -> io::Result<()> {
    bloc(w, nom, |w| {
        texte(w, "ram:Name", &p.nom)?;
        if let Some(siren) = &p.siren {
            bloc(w, "ram:SpecifiedLegalOrganization", |w| {
                // 0002 : SIRENE (ISO 6523).
                w.create_element("ram:ID")
                    .with_attribute(("schemeID", "0002"))
                    .write_text_content(BytesText::new(siren))?;
                Ok(())
            })?;
        }
        bloc(w, "ram:PostalTradeAddress", |w| {
            texte(w, "ram:PostcodeCode", &p.adresse.code_postal)?;
            texte(w, "ram:LineOne", &p.adresse.ligne)?;
            texte(w, "ram:CityName", &p.adresse.ville)?;
            texte(w, "ram:CountryID", &p.adresse.pays)
        })?;
        if let Some(adresse) = &p.adresse_electronique {
            bloc(w, "ram:URIUniversalCommunication", |w| {
                // 0225 : adresse de l'annuaire français de facturation électronique.
                w.create_element("ram:URIID")
                    .with_attribute(("schemeID", "0225"))
                    .write_text_content(BytesText::new(adresse))?;
                Ok(())
            })?;
        }
        if let Some(tva) = &p.num_tva {
            bloc(w, "ram:SpecifiedTaxRegistration", |w| {
                w.create_element("ram:ID")
                    .with_attribute(("schemeID", "VA"))
                    .write_text_content(BytesText::new(tva))?;
                Ok(())
            })?;
        }
        Ok(())
    })
}

/// Catégorie de TVA : « S » (taux normal ou réduit) ou celle de l'exonération.
fn categorie(
    w: &mut W,
    taux: Option<Decimal>,
    exoneration: Option<&Exoneration>,
) -> io::Result<()> {
    let code = match (taux, exoneration) {
        (None, Some(e)) => e.categorie.as_str(),
        _ => "S",
    };
    texte(w, "ram:CategoryCode", code)
}

fn taux(taux: Option<Decimal>) -> String {
    taux.unwrap_or_default().normalize().to_string()
}

fn montant(m: Decimal) -> String {
    format!("{:.2}", m)
}

/// Code d'unité UN/ECE Rec. 20 d'après le libellé saisi.
// shortcut: table fixe de quelques unités, à remplacer par l'unité de la Carte au J1.
fn code_unite(unite: &str) -> &'static str {
    match unite {
        "h" | "heure" => "HUR",
        "j" | "jour" => "DAY",
        "m²" | "m2" => "MTK",
        "m" => "MTR",
        "kg" => "KGM",
        "forfait" => "LS",
        _ => "C62",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ristreo_domaine::{Adresse, Ligne, Nature};
    use rust_decimal_macros::dec;

    fn facture(taux: Option<Decimal>, exoneration: Option<Exoneration>) -> Facture {
        let partie = Partie {
            nom: "A & B <SAS>".into(),
            siren: Some("900000001".into()),
            num_tva: None,
            adresse_electronique: None,
            adresse: Adresse {
                ligne: "1 rue".into(),
                code_postal: "34000".into(),
                ville: "Montpellier".into(),
                pays: "FR".into(),
            },
        };
        Facture {
            numero: "F-1".into(),
            date_emission: NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
            date_echeance: NaiveDate::from_ymd_opt(2027, 1, 7).unwrap(),
            vendeur: partie.clone(),
            client: partie,
            lignes: vec![Ligne {
                designation: "Prestation".into(),
                quantite: dec!(3),
                unite: "h".into(),
                prix_unitaire_ht: dec!(33.333),
                taux_tva: taux,
                nature: Nature::Service,
                ..Ligne::default()
            }],
            exoneration,
            mentions: vec![],
        }
    }

    #[test]
    fn f43_ligne_sans_taux_exige_un_motif_d_exoneration() {
        assert!(matches!(
            generer_cii(&facture(None, None)),
            Err(Error::ExonerationManquante)
        ));
    }

    #[test]
    fn f43_exoneration_ecrite_dans_la_ventilation_de_tva() {
        let exoneration = Exoneration {
            categorie: "E".into(),
            code_motif: "VATEX-FR-FRANCHISE".into(),
            motif: "Motif".into(),
        };
        let xml =
            String::from_utf8(generer_cii(&facture(None, Some(exoneration))).unwrap()).unwrap();
        assert!(
            xml.contains("<ram:ExemptionReasonCode>VATEX-FR-FRANCHISE</ram:ExemptionReasonCode>")
        );
        assert!(xml.contains("<ram:CategoryCode>E</ram:CategoryCode>"));
        assert!(xml.contains("<ram:LineTotalAmount>100.00</ram:LineTotalAmount>"));
        assert!(xml.contains("A &amp; B &lt;SAS&gt;"));
    }

    #[test]
    fn f46_taux_normal_categorie_s() {
        let xml = String::from_utf8(generer_cii(&facture(Some(dec!(20)), None)).unwrap()).unwrap();
        assert!(xml.contains("<ram:CalculatedAmount>20.00</ram:CalculatedAmount>"));
        assert!(xml.contains("<ram:GrandTotalAmount>120.00</ram:GrandTotalAmount>"));
    }
}
