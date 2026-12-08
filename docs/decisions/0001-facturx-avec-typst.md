# ADR 0001 — Factur-X avec Typst

- Date : 08/12/2026
- Statut : accepté (jalon J0)
- Décision : **go avec post-traitement**

## Contexte

Ristréo doit produire des factures Factur-X au profil EN 16931 : un PDF/A-3 lisible, le XML CII joint sous le nom `factur-x.xml`, et les métadonnées XMP Factur-X (FACTURE §9.2). Le README désigne ce point comme le risque technique n° 1. Le J0 devait dire si Typst, embarqué en bibliothèque, y suffit seul ou avec un post-traitement.

## Spécification de référence

- Version en vigueur : **Factur-X 1.09.2 / ZUGFeRD 2.5.2 (04/08/2026)**, d'après https://fnfe-mpe.org/factur-x/. Le paquet officiel ne se télécharge qu'en donnant une adresse e-mail : il n'a pas été récupéré au J0 (**à faire par l'utilisateur**, voir « À vérifier »).
- Texte cité ci-dessous : **Factur-X 1.07.2 (15/11/2024), version allemande** (copie publique, `easyfirma.net`). Les passages utilisés (§6.2.2, §6.3.1) sont stables depuis la 1.0 ; à confirmer sur la 1.09.2.
- Schémas et schématrons : ceux qu'embarque Mustang 2.26.0 (`ZF_250` : XSD et schématron Factur-X EN 16931, `EN16931-CII-validation.xslt` du CEN, CIUS française `20260216_BR-FR-Flux2-Schematron-CII_V1.3.0`).

### `AFRelationship`

Spécification Factur-X 1.07.2, **§6.2.2 « Abhängigkeit der Daten »**, tableau « Profile / AF Relation » : pour le profil **EN 16931 en France, `Alternative`, `Source` ou `Data`** sont admis (en Allemagne, `Alternative` seul). Le même paragraphe impose `Alternative` quand « le fichier XML structuré et la représentation visuelle contiennent exactement les mêmes informations de facturation » (« identisches Mehrstück »).

Retenu : **`Alternative`**. Le PDF et le XML sont produits à partir de la même `Facture` du domaine ; aucun n'est dérivé de l'autre (ce qui exclurait `Source`) et le XML n'est pas un sous-ensemble du PDF (cas de `Data`, réservé à MINIMUM et BASIC WL). Ce choix est aussi le seul admis en Allemagne.

### XMP Factur-X

§6.3.1 : schéma d'extension `urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#`, préfixe `fx`, champs `DocumentType` = `INVOICE`, `DocumentFileName` = `factur-x.xml`, `Version` = `1.0` (version du schéma d'extension, pas de Factur-X), `ConformanceLevel` = `EN 16931`.

## Ce que fait chaque brique

| Exigence | Typst 0.15.1 seul | Ristréo |
|---|---|---|
| PDF/A-3 (polices embarquées, ICC, XMP pdfaid) | oui : `PdfStandard::A_3b` | tel quel |
| XML joint, `/AF` du catalogue, `AFRelationship` | oui : `pdf.attach(..., relationship: "alternative", mime-type: "text/xml")` | tel quel |
| Schéma d'extension XMP `fx` | **non** : ni `typst-pdf` ni `krilla` 0.8.2 n'acceptent d'XMP personnalisé | **post-traitement `lopdf`** |

Post-traitement (`crates/ristreo-documents/src/facturx.rs`) : relire le PDF, prendre le flux `/Metadata` du catalogue, insérer la définition du schéma `fx` dans le `pdfaExtension:schemas` déjà écrit par Typst et une description `fx:` avant `</rdf:RDF>`, réécrire le PDF. Si l'XMP de Typst change de forme (repère absent ou multiple), l'assemblage échoue avec `Error::XmpInattendu` au lieu de produire un fichier faux.

## Résultats des validations

Trois factures de démonstration (`cargo run -p ristreo-documents --example facturx_demo`) : A (SAS, 20 % et 10 %), B (micro-entreprise en franchise, catégorie `E`, `VATEX-FR-FRANCHISE`), C (sous-traitant BTP, catégorie `AE`, `VATEX-EU-AE`).

**Sans post-traitement** (PDF de Typst seul) : veraPDF PASS 3b ; Mustang invalide :

```
XMP Metadata: ConformanceLevel not found
XMP Metadata: DocumentType not found
XMP Metadata: DocumentFileName not found
XMP Metadata: Version not found
```

**Avec post-traitement**, `scripts/valider-facturx.sh` :

```
OK     PDF/A-3  a.pdf (3b)
OK     Factur-X a.pdf (urn:cen.eu:en16931:2017)
OK     PDF/A-3  b.pdf (3b)
OK     Factur-X b.pdf (urn:cen.eu:en16931:2017)
OK     PDF/A-3  c.pdf (3b)
OK     Factur-X c.pdf (urn:cen.eu:en16931:2017)
```

Extrait Mustang (facture B) :

```
<pdf>ValidationResult [flavour=3b, totalAssertions=9290, assertions=[], isCompliant=true]
  <summary status="valid"/>
</pdf>
<xml>
  <profile>urn:cen.eu:en16931:2017</profile>
  <rules><fired>63</fired><failed>1</failed></rules>
  <warning>[PEPPOL-EN16931-R008]-Document MUST not contain empty elements. (still status warning)</warning>
  <summary status="valid"/>
</xml>
<summary status="valid"/>
```

0 erreur. Un avertissement subsiste : `ApplicableHeaderTradeDelivery` est vide (le XSD l'exige, aucune donnée de livraison au J0). Il disparaîtra avec la date de livraison ou de fin de prestation (F-03, BT-72).

Test automatisé `crates/ristreo-documents/tests/facturx.rs` : le `factur-x.xml` extrait de chaque PDF est identique octet pour octet au XML généré, avec `AFRelationship /Alternative` et une entrée `/AF` dans le catalogue.

Note : Mustang peut annoncer `status="valid"` malgré une erreur XMP. Le script compte donc aussi les balises `<error>`.

## Décision

**Go avec post-traitement** : Typst produit le PDF/A-3b et joint le XML ; `lopdf` ajoute les métadonnées XMP Factur-X. Le XML CII est écrit avec `quick-xml`, jamais par gabarit texte.

Si un jour Typst sait écrire un XMP personnalisé, le post-traitement disparaîtra (une fonction à supprimer). Alternative de repli, non nécessaire : générer le PDF directement avec `krilla`.

## Versions exactes

| Élément | Version |
|---|---|
| `typst`, `typst-pdf`, `typst-layout` | 0.15.1 |
| `typst-as-lib` | 0.18.0 |
| `krilla` (via Typst) | 0.8.2 |
| `lopdf` | 0.48.0 (sans fonctionnalités par défaut) |
| `quick-xml` | 0.42.0 |
| Mustang CLI | 2.26.0 |
| veraPDF | 1.30.4 |
| Java | OpenJDK 17.0.21.1 |

## Points ouverts

1. **Franchise sans n° de TVA** : la règle BR-E-02 exige le n° de TVA du vendeur (BT-31) ou un identifiant fiscal (BT-32, `schemeID="FC"`). Or une micro-entreprise en franchise peut ne pas avoir de n° de TVA (F-16). La valeur attendue en BT-32 n'est pas établie : la démo B porte donc un n° de TVA. **À trancher avant J2.**
2. **Codes d'exonération** `VATEX-FR-FRANCHISE` (catégorie `E`) et `VATEX-EU-AE` (catégorie `AE`) : présents dans la liste de codes du schématron CEN embarqué et acceptés par les validateurs. Leur choix pour ces situations reste `[C]` : ce sont des données (règles datées au J1), pas du code.
3. **Codes de note** `AAB` (escompte), `PMD` (pénalités), `PMT` (indemnité de 40 €) : exigés par BR-FR-05 de la CIUS française v1.3.0.
4. **Adresses électroniques** BT-34 / BT-49 (`schemeID="0225"`, commençant par le SIREN) : exigées par BR-FR-12 et BR-FR-13. La démo y met le SIREN ; la vraie valeur viendra de l'annuaire (J4).
5. Profil PDF/A : **A-3b**. Le A-3a (accessibilité, recommandé par la spec) n'a pas été essayé.

## À vérifier par l'utilisateur

- Télécharger la spécification Factur-X 1.09.2 (formulaire FNFE-MPE) et confirmer §6.2.2 (`AFRelationship`) et §6.3.1 (XMP).
- Rejouer la validation avec la version la plus récente de Mustang ou un autre validateur (par exemple le service FNFE) si possible.
