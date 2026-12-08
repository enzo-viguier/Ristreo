//! Assemblage Factur-X : PDF/A-3 (Typst) + XML CII joint + métadonnées XMP Factur-X.
//!
//! Typst 0.15 joint le XML (relation `Alternative`) mais ne sait pas écrire le schéma
//! d'extension XMP Factur-X : on l'ajoute après coup avec `lopdf` (ADR 0001).

use lopdf::Document;
use ristreo_domaine::DocumentFige;

use crate::{Error, generer_cii, rendre_pdf};

/// Spécification Factur-X 1.07.2, §6.3.1 : schéma d'extension XMP, à insérer dans `pdfaExtension:schemas`.
const SCHEMA_FX: &str = r#"<rdf:li rdf:parseType="Resource"><pdfaSchema:schema>Factur-X PDFA Extension Schema</pdfaSchema:schema><pdfaSchema:namespaceURI>urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#</pdfaSchema:namespaceURI><pdfaSchema:prefix>fx</pdfaSchema:prefix><pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType="Resource"><pdfaProperty:name>DocumentFileName</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>The name of the embedded XML document</pdfaProperty:description></rdf:li><rdf:li rdf:parseType="Resource"><pdfaProperty:name>DocumentType</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>The type of the hybrid document in capital letters, e.g. INVOICE or ORDER</pdfaProperty:description></rdf:li><rdf:li rdf:parseType="Resource"><pdfaProperty:name>Version</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>The actual version of the standard applying to the embedded XML document</pdfaProperty:description></rdf:li><rdf:li rdf:parseType="Resource"><pdfaProperty:name>ConformanceLevel</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>The conformance level of the embedded XML document</pdfaProperty:description></rdf:li></rdf:Seq></pdfaSchema:property></rdf:li>"#;

/// Valeurs Factur-X (§6.3.1) : profil EN 16931, version 1.0 du schéma d'extension.
const VALEURS_FX: &str = r#"<rdf:Description rdf:about="" xmlns:fx="urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#"><fx:DocumentType>INVOICE</fx:DocumentType><fx:DocumentFileName>factur-x.xml</fx:DocumentFileName><fx:Version>1.0</fx:Version><fx:ConformanceLevel>EN 16931</fx:ConformanceLevel></rdf:Description>"#;

/// Produit la facture Factur-X (profil EN 16931) : PDF/A-3b avec `factur-x.xml` joint.
pub fn generer_facturx(facture: &DocumentFige, logo: Option<&[u8]>) -> Result<Vec<u8>, Error> {
    generer_facturx_avec(facture, logo, &generer_cii(facture)?)
}

/// Factur-X avec un XML déjà généré par `generer_cii` (stocké à part à la validation).
pub fn generer_facturx_avec(
    facture: &DocumentFige,
    logo: Option<&[u8]>,
    xml: &[u8],
) -> Result<Vec<u8>, Error> {
    let pdf = rendre_pdf(facture, logo, Some(xml))?;
    ajouter_xmp_facturx(&pdf)
}

fn ajouter_xmp_facturx(pdf: &[u8]) -> Result<Vec<u8>, Error> {
    let mut document = Document::load_mem(pdf)?;
    let id = document.catalog()?.get(b"Metadata")?.as_reference()?;
    let flux = document.get_object_mut(id)?.as_stream_mut()?;
    let xmp = String::from_utf8(flux.get_plain_content()?).map_err(|_| Error::XmpInattendu)?;
    let xmp = inserer_avant(&xmp, "</rdf:Bag></pdfaExtension:schemas>", SCHEMA_FX)?;
    let xmp = inserer_avant(&xmp, "</rdf:RDF>", VALEURS_FX)?;
    flux.set_plain_content(xmp.into_bytes());
    let mut sortie = Vec::new();
    document.save_to(&mut sortie)?;
    Ok(sortie)
}

/// Insère `ajout` juste avant l'unique occurrence de `repere` ; erreur si le XMP de Typst a changé de forme.
fn inserer_avant(xmp: &str, repere: &str, ajout: &str) -> Result<String, Error> {
    match xmp.match_indices(repere).count() {
        1 => Ok(xmp.replacen(repere, &format!("{ajout}{repere}"), 1)),
        _ => Err(Error::XmpInattendu),
    }
}

/// Contenu de `factur-x.xml` joint au PDF (export, contrôle d'intégration).
pub fn extraire_xml(pdf: &[u8]) -> Result<Vec<u8>, Error> {
    use lopdf::Object;
    let document = Document::load_mem(pdf)?;
    let noms = document
        .catalog()?
        .get_deref(b"Names", &document)?
        .as_dict()?
        .get_deref(b"EmbeddedFiles", &document)?
        .as_dict()?
        .get_deref(b"Names", &document)?
        .as_array()?;
    for paire in noms.chunks(2) {
        if let [nom, spec] = paire
            && nom.as_str().is_ok_and(|n| n == b"factur-x.xml")
        {
            let flux = document
                .dereference(spec)?
                .1
                .as_dict()?
                .get_deref(b"EF", &document)?
                .as_dict()?
                .get_deref(b"F", &document)
                .and_then(Object::as_stream)?;
            return Ok(flux.get_plain_content()?);
        }
    }
    Err(Error::XmlAbsent)
}
