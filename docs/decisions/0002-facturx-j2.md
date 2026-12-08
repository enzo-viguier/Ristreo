# ADR 0002 — Factur-X en production : BR-E-02 et validation du XML

- Date : 08/12/2026
- Statut : accepté (jalon J2), révisable par l'utilisateur
- Contexte : `docs/jalons/J2.md`, tableau « Décisions » ; ADR 0001.

## 1. Franchise en base sans n° de TVA (BR-E-02)

Règle EN 16931 BR-E-02 : une facture dont une ligne est en catégorie `E` (exonérée, la franchise en base est codée `E` / `VATEX-FR-FRANCHISE`, règles `tva.franchise.*`, `[C]`) doit porter le n° de TVA du vendeur (BT-31), **ou** un identifiant fiscal du vendeur (BT-32, `schemeID="FC"`), ou le n° de TVA d'un représentant fiscal (BT-63).

Vérification (Mustang 2.26.0, schématron `ZF_250/FACTUR-X_EN16931.xslt`) : la facture de démonstration B sans n° de TVA échoue sur BR-E-02 (une erreur par ligne) ; avec n° de TVA, elle est valide. Une ligne à quantité −1 (déduction d'acompte) est valide.

Aucune source officielle consultée ne dit quelle valeur mettre en BT-32 pour une entreprise française sans n° de TVA (SIREN ? numéro fiscal ?). Mustang n'en vérifie que la présence.

**Décision** (proposition de `J2.md`) : pour une facture ou un avoir sans TVA de catégorie `E`, `AE`, `K` ou `G`, le domaine **bloque** la validation tant que le n° de TVA de l'entreprise n'est pas renseigné (contrôle `BR-E-02`, message en français). `[C]`.

Conséquence : un micro-entrepreneur en franchise doit demander un n° de TVA intracommunautaire pour facturer avec Ristréo, même avant son obligation d'émission électronique (01/09/2027, FACTURE §9.2).

Alternative écartée faute de source, à réévaluer dès qu'une spécification DGFiP ou FNFE la précise : écrire le SIREN en BT-32 (`FC`) et ne bloquer que si les deux manquent (proposée par la relecture d'architecture).

## 2. Validation du XML à l'émission (FACTURE §17 « XML valide »)

**Décision** : pas de validateur Java embarqué. Les règles EN 16931 que le modèle peut violer sont contrôlées par le domaine avant le figement (n° de TVA vendeur selon la catégorie, références, prix positifs, cohérence des déductions) ; le XML est produit par un seul chemin (`generer_cii`) ; chaque cas de test (démonstrations `target/demo/`) produit un Factur-X validé par veraPDF et Mustang (`scripts/valider-facturx.sh`). Un validateur Schematron en Rust est à réévaluer au J4 (plateforme agréée).

Catégorie `O` (service hors UE) : BR-O-02 à BR-O-04 interdisent les n° de TVA du vendeur et de l'acheteur dans le XML ; `generer_cii` les omet (le PDF garde la mention F-16).
