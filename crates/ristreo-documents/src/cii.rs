//! XML CII (UN/CEFACT D16B) au profil Factur-X EN 16931.

use std::io;

use chrono::NaiveDate;
use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesText, Event};
use ristreo_domaine::{Adresse, DocumentFige, Exoneration, TypeClient};
use rust_decimal::Decimal;

use crate::Error;

type W = Writer<Vec<u8>>;

/// Identifiant de spécification (BT-24) du profil EN 16931 de Factur-X.
const PROFIL_EN16931: &str = "urn:cen.eu:en16931:2017";

/// Partie du XML : vendeur ou acheteur.
struct Partie<'a> {
    nom: &'a str,
    siren: Option<&'a str>,
    num_tva: Option<&'a str>,
    adresse_electronique: Option<&'a str>,
    adresse: Option<&'a Adresse>,
}

/// Génère le XML CII d'une facture figée.
pub fn generer_cii(facture: &DocumentFige) -> Result<Vec<u8>, Error> {
    let doc = &facture.document;
    // shortcut: remises non écrites dans le XML (BG-20, BG-27) ; Factur-X en production au J2.
    if doc.remise_globale.is_some() || doc.lignes.iter().any(|l| l.remise_pct.is_some()) {
        return Err(Error::RemiseNonGeree);
    }
    let totaux = &facture.totaux;
    let exoneration = facture.exoneration.as_ref();
    let numero = facture.numero().unwrap_or_default();
    let vendeur = Partie {
        nom: &facture.vendeur_nom,
        siren: facture.vendeur.siren.as_deref(),
        num_tva: facture.vendeur.num_tva.as_deref(),
        adresse_electronique: facture.vendeur.adresse_electronique.as_deref(),
        adresse: Some(&facture.vendeur.adresse_siege),
    };
    let pro = facture.client.type_client != TypeClient::Particulier;
    let acheteur = Partie {
        nom: &facture.client.nom,
        siren: facture.client.siren.as_deref().filter(|_| pro),
        num_tva: facture.client.num_tva.as_deref().filter(|_| pro),
        adresse_electronique: facture.client.adresse_electronique.as_deref(),
        adresse: facture.client.adresse_facturation(),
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
                texte(w, "ram:ID", numero)?;
                texte(w, "ram:TypeCode", "380")?; // Facture commerciale (UNTDID 1001).
                date(w, "ram:IssueDateTime", doc.date_emission)?;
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
                for (i, ligne) in doc.lignes.iter().filter(|l| l.est_article()).enumerate() {
                    let taux_ligne = if exoneration.is_some() { None } else { ligne.taux_tva };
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
                            let unite = if ligne.code_unite.is_empty() { "C62" } else { &ligne.code_unite };
                            w.create_element("ram:BilledQuantity")
                                .with_attribute(("unitCode", unite))
                                .write_text_content(BytesText::new(&ligne.quantite.normalize().to_string()))?;
                            Ok(())
                        })?;
                        bloc(w, "ram:SpecifiedLineTradeSettlement", |w| {
                            bloc(w, "ram:ApplicableTradeTax", |w| {
                                texte(w, "ram:TypeCode", "VAT")?;
                                categorie(w, taux_ligne, exoneration)?;
                                texte(w, "ram:RateApplicablePercent", &taux(taux_ligne))
                            })?;
                            bloc(w, "ram:SpecifiedTradeSettlementLineMonetarySummation", |w| {
                                texte(w, "ram:LineTotalAmount", &montant(ligne.montant_ht()))
                            })
                        })
                    })?;
                }
                bloc(w, "ram:ApplicableHeaderTradeAgreement", |w| {
                    partie(w, "ram:SellerTradeParty", &vendeur)?;
                    partie(w, "ram:BuyerTradeParty", &acheteur)
                })?;
                match doc.date_operation {
                    Some(op) => bloc(w, "ram:ApplicableHeaderTradeDelivery", |w| {
                        bloc(w, "ram:ActualDeliverySupplyChainEvent", |w| {
                            date(w, "ram:OccurrenceDateTime", op)
                        })
                    })?,
                    None => {
                        w.create_element("ram:ApplicableHeaderTradeDelivery").write_empty()?;
                    }
                }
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
                    if let Some(echeance) = facture.date_echeance {
                        bloc(w, "ram:SpecifiedTradePaymentTerms", |w| {
                            date(w, "ram:DueDateDateTime", echeance)
                        })?;
                    }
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
        texte(w, "ram:Name", p.nom)?;
        if let Some(siren) = p.siren {
            bloc(w, "ram:SpecifiedLegalOrganization", |w| {
                // 0002 : SIRENE (ISO 6523).
                w.create_element("ram:ID")
                    .with_attribute(("schemeID", "0002"))
                    .write_text_content(BytesText::new(siren))?;
                Ok(())
            })?;
        }
        if let Some(a) = p.adresse {
            bloc(w, "ram:PostalTradeAddress", |w| {
                texte(w, "ram:PostcodeCode", &a.code_postal)?;
                texte(w, "ram:LineOne", &a.ligne)?;
                texte(w, "ram:CityName", &a.ville)?;
                texte(w, "ram:CountryID", &a.pays)
            })?;
        }
        if let Some(adresse) = p.adresse_electronique {
            bloc(w, "ram:URIUniversalCommunication", |w| {
                // 0225 : adresse de l'annuaire français de facturation électronique.
                w.create_element("ram:URIID")
                    .with_attribute(("schemeID", "0225"))
                    .write_text_content(BytesText::new(adresse))?;
                Ok(())
            })?;
        }
        if let Some(tva) = p.num_tva {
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use ristreo_domaine::*;
    use rust_decimal_macros::dec;

    fn fige(regime: RegimeTva, motif: Option<MotifTva>) -> DocumentFige {
        let adresse = Adresse {
            ligne: "1 rue".into(),
            code_postal: "34000".into(),
            ville: "Montpellier".into(),
            pays: "FR".into(),
        };
        let entreprise = Entreprise {
            denomination: "A & B <SAS>".into(),
            forme: FormeJuridique::Sas,
            adresse_siege: adresse.clone(),
            siren: Some("900000001".into()),
            regimes_tva: vec![PeriodeRegime {
                regime,
                depuis: NaiveDate::from_ymd_opt(2020, 1, 1).unwrap(),
            }],
            ..Entreprise::default()
        };
        let mut doc = Document::nouveau(
            TypeDocument::Facture,
            NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
            30,
        );
        doc.client = Some(Client {
            nom: "Client".into(),
            adresses: vec![AdresseClient {
                usage: UsageAdresse::Facturation,
                adresse,
            }],
            ..Client::default()
        });
        doc.motif_tva = motif;
        doc.lignes = vec![Ligne {
            designation: "Prestation".into(),
            quantite: dec!(3),
            unite: "heure".into(),
            code_unite: "HUR".into(),
            prix_unitaire_ht: dec!(33.333),
            taux_tva: Some(dec!(20)),
            ..Ligne::default()
        }];
        preparer(
            &entreprise,
            &doc,
            &Regles::initiales().unwrap(),
            Some("F2026-000001".into()),
        )
        .unwrap()
    }

    fn xml(f: &DocumentFige) -> String {
        String::from_utf8(generer_cii(f).unwrap()).unwrap()
    }

    #[test]
    fn f43_franchise_ecrite_dans_la_ventilation_de_tva() {
        let xml = xml(&fige(RegimeTva::Franchise, None));
        assert!(
            xml.contains("<ram:ExemptionReasonCode>VATEX-FR-FRANCHISE</ram:ExemptionReasonCode>")
        );
        assert!(xml.contains("<ram:CategoryCode>E</ram:CategoryCode>"));
        assert!(xml.contains("<ram:LineTotalAmount>100.00</ram:LineTotalAmount>"));
        assert!(xml.contains("A &amp; B &lt;SAS&gt;"));
        assert!(xml.contains("unitCode=\"HUR\""));
    }

    #[test]
    fn f46_taux_normal_categorie_s() {
        let xml = xml(&fige(RegimeTva::ReelNormal, None));
        assert!(xml.contains("<ram:CalculatedAmount>20.00</ram:CalculatedAmount>"));
        assert!(xml.contains("<ram:GrandTotalAmount>120.00</ram:GrandTotalAmount>"));
    }

    #[test]
    fn autoliquidation_categorie_ae() {
        let xml = xml(&fige(
            RegimeTva::ReelNormal,
            Some(MotifTva::Autoliquidation),
        ));
        assert!(xml.contains("<ram:CategoryCode>AE</ram:CategoryCode>"));
        assert!(xml.contains("<ram:TaxTotalAmount currencyID=\"EUR\">0.00</ram:TaxTotalAmount>"));
    }

    #[test]
    fn remise_refusee_tant_que_factur_x_n_est_pas_complet() {
        let mut f = fige(RegimeTva::ReelNormal, None);
        f.document.remise_globale = Some(Remise::Pourcentage(dec!(5)));
        assert!(matches!(generer_cii(&f), Err(crate::Error::RemiseNonGeree)));
    }
}
