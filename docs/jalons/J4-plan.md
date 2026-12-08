# J4 — Plan d'architecture

Tâche 1 de `J4.md`. Rédigé par l'agent `rust-architect`. Décisions structurantes : ADR 0005 (raccordement à une plateforme agréée) et ADR 0006 (validation EN 16931). Dernière section : points ouverts.

## Principes

- **Aucune PA réelle, aucun appel réseau.** Le jalon livre le trait `PlateformeAgreee`, une PA simulée, la file d'envoi, les statuts, l'e-reporting, l'annuaire et la réception. Le raccordement réel est « à faire par l'utilisateur » (choix de la PA, accès de test).
- **Rien d'inventé des spécifications DGFiP.** Codes de statut, champs et format d'e-reporting de la DGFiP ne sont pas dans le dépôt. Le domaine ne manipule que des **types internes à Ristréo**. L'adaptateur d'une PA réelle les traduira dans son format et gardera le code reçu tel quel. Seules des valeurs citées par `FACTURE.md` deviennent des règles datées. Les valeurs non vérifiées sont marquées `[C]` ; celles que `FACTURE.md` ne donne pas restent **absentes**, et le domaine signale le manque (`manques`) au lieu de supposer.
- Même répartition qu'aux jalons précédents. Le domaine décide : flux, périodes, données à déclarer, ventilation d'un encaissement. Le stockage garantit l'ajout seul, le journal chaîné et la conservation. `documents` lit et écrit le XML. `src-tauri` fait les I/O : PA, trousseau, fichiers.
- **Toute nouvelle table est en ajout seul**, avec des déclencheurs `BEFORE UPDATE` / `BEFORE DELETE` qui la protègent, comme `journal`, `regle` et `logo_fige`. L'état d'une file d'envoi se **déduit** des tentatives : on ne réécrit jamais une ligne.
- Chaque nouveau champ sérialisé porte `#[serde(default)]` : les figés, brouillons et réglages du J1 au J3 se relisent sans migration.

## Domaine

### `pa.rs` (nouveau) : trait et types, sans I/O

```rust
pub trait PlateformeAgreee {
    /// Nom journalisé avec chaque transmission (« simulee », nom de l'adaptateur).
    fn nom(&self) -> &str;
    fn deposer(&self, depot: &Depot) -> Result<Accuse, ErreurPa>;
    fn statuts(&self, identifiant_pa: &str) -> Result<Vec<StatutRecu>, ErreurPa>;
    fn envoyer_statut(&self, statut: &StatutEmis) -> Result<Accuse, ErreurPa>;
    fn annuaire(&self, siren: &str) -> Result<Vec<EntreeAnnuaire>, ErreurPa>;
    fn factures_recues(&self, apres: Option<&str>) -> Result<Vec<FactureRecue>, ErreurPa>;
    fn transmettre_ereporting(&self, declaration: &EReporting) -> Result<Accuse, ErreurPa>;
}
```

| Type | Contenu |
|---|---|
| `Depot` | `reference: Uuid` (identifiant de l'opération, **clé d'idempotence** : un rejeu porte la même), `numero`, `format: FormatFacture`, `octets: Vec<u8>` (le Factur-X stocké, jamais régénéré), `sha256`, `destinataire: Option<String>` (adresse électronique du client). |
| `Accuse` | `identifiant_pa: String`, `horodatage: String` (tel que donné par la PA). |
| `FormatFacture` | `FacturX`, `Cii`, `Ubl`, `Autre`. |
| `CodeStatut` | **Codes internes à Ristréo**, non DGFiP : `Deposee`, `Rejetee`, `Refusee`, `Encaissee` (liste de FACTURE §9.3, `[C]`), `Acceptee` (réponse à une facture reçue, `[C]`), `Autre` (code inconnu, conservé). Libellés : règles `libelle.statut_pa.*`. |
| `StatutRecu` | `code: CodeStatut`, `code_pa: String` (brut, conservé), `libelle_pa: Option<String>`, `motif: Option<String>`, `horodatage_pa: String`. |
| `StatutEmis` | `reference: Uuid`, `identifiant_pa`, `code`, `encaissement: Option<Encaissement>`, `motif: Option<String>`. |
| `EntreeAnnuaire` | `siren`, `siret: Option<String>`, `adresse_electronique`, `libelle: Option<String>`. |
| `FactureRecue` | `identifiant_pa`, `nom_fichier` (affiché seulement, jamais utilisé comme chemin), `format`, `octets`. |
| `ErreurPa` | `Temporaire(String)` (coupure, délai, indisponibilité : rejeu automatique), `Definitive(String)` (refus de la PA : rejeu manuel), `Configuration(String)` (accès, secret). Messages en français, jamais de secret. |
| `ConfigPa` | `plateforme: String` (`"aucune"`, `"simulee"`, puis le nom d'un adaptateur), `identifiant_compte: Option<String>`, `environnement: Environnement` (`Test` / `Production`). **Aucun champ secret**, comme `ConfigSmtp` (ADR 0004). |
| `EtatPa` (pour l'interface) | `file: Option<EtatFile>` (`EnAttente`, `EnEchec { message, definitif }`, `Transmise`), `dernier_statut: Option<CodeStatut>`, `simulee: bool`. Ajouté à `ResumeDocument` sous la forme `pa: Option<EtatPa>`, avec `#[serde(default)]`. |

Le trait est **synchrone**, ce qui garde le domaine sans `async` ni tokio. L'application l'appelle dans `spawn_blocking`, verrou de la base relâché. Les types sont `Serialize`/`Deserialize` : l'interface ne dépend que du domaine.

### `flux.rs` (nouveau, FACTURE §9.1 et §9.2)

- `pub enum Flux { FacturationElectronique, EReportingTransaction, HorsPerimetre(&'static str), Aucun }`.
- `pub fn flux(vendeur: &Entreprise, client: &Client, type_document: TypeDocument) -> Flux` :
  - devis → `Aucun` ;
  - professionnel établi en France (`pays() == "FR"`) → `FacturationElectronique`. La franchise est comprise (FACTURE §9.1) ;
  - association avec un n° de TVA → `FacturationElectronique`, association sans n° de TVA → `EReportingTransaction`. La notion d'assujetti est déduite du n° de TVA (`[C]`). Ce choix évite d'ajouter un champ au client ;
  - particulier, client hors de France → `EReportingTransaction` ;
  - secteur public → `HorsPerimetre("Chorus Pro")` (`[C]`, exclu du J4).
- `pub fn depot_obligatoire(vendeur, date, regles) -> Result<bool, Error>` : règles `date.emission_electronique.pme_micro` et `date.emission_electronique.eti_ge`.
- `pub fn ereporting_obligatoire(vendeur, date, regles)` : règles `date.ereporting.*`.

### `encaissement.rs` (nouveau, FACTURE §9.3 ; enrichit « payée »)

- `Encaissement { date: NaiveDate, montants: Vec<MontantEncaisse> }` et `MontantEncaisse { taux_tva: Option<Decimal>, ttc: Decimal, tva: Decimal }`, tous en `Decimal`.
- `pub fn ventiler(fige: &DocumentFige, montant_ttc: Decimal, date) -> Encaissement` : proposition au prorata du TTC de chaque taux (`[C]`). La TVA comprise vaut `ttc × t / (100 + t)`, arrondie à 2 décimales (`[C]`). Le dernier taux reçoit l'écart d'arrondi. L'utilisateur peut corriger la proposition.
- `Encaissement::verifier(&self, fige, deja_encaisse: Decimal, reste_du: Decimal) -> Result<(), Error>` :
  - **refus pour un client particulier** (périmètre v1, FACTURE §10 : l'encaissement des particuliers n'est pas enregistré, la facture reste « payée » sans montant) ;
  - montants positifs ;
  - taux présents sur la facture ;
  - somme inférieure ou égale au reste dû (avoirs déduits) ;
  - devis et avoir refusés.
  Erreur `Error::Encaissement(String)`, en français.
- `pub fn paiement_a_declarer(vendeur, fige) -> Result<bool, Error>` (FACTURE §9.3) :
  - faux si l'option sur les débits est prise (`ereporting.paiements.exclu.option_debits`) ;
  - faux en autoliquidation (`motif_tva` d'autoliquidation, `ereporting.paiements.exclu.autoliquidation`) ;
  - faux si la facture ne porte que des biens ;
  - vrai pour des services ou un acompte sur des services ;
  - une facture **mixte** est déclarée avec un manque : « part des services à préciser » (aucun prorata inventé).
- **Statut « payée » inchangé** : `Statut::Payee` reste. L'encaissement est une table à part, en ajout seul. Une facture passe à `payee` quand le cumul des encaissements atteint le reste dû. Une facture marquée payée au J3, sans montant, se lit « Payée (montants non saisis) » : on peut lui ajouter un encaissement plus tard.

### `ereporting.rs` (nouveau, FACTURE §9.1 et §9.3)

- `Periode { du, au }`. `pub fn periode_paiements(vendeur, jour, regles) -> Result<Option<Periode>, Error>` lit `ereporting.paiements.periodicite_mois.<regime>` : 2 mois en franchise, 1 au réel normal. Les périodes sont calées sur le calendrier : janvier-février, mars-avril… (`[C]`). Le réel simplifié n'a **pas de règle**, car FACTURE ne la donne pas : le domaine renvoie un manque (« périodicité non renseignée pour le réel simplifié : ajoutez-la dans Règles »).
- Les transactions n'ont pas de règle de périodicité, FACTURE ne la donne pas : l'utilisateur choisit la période (le mois par défaut) et le manque est signalé.
- `pub fn ereporting_transactions(vendeur, documents: &[DocumentFige], periode, regles) -> EReporting`. On garde les factures et avoirs émis dont le flux vaut `EReportingTransaction`. Une ligne par document : `numero`, `date`, `genre` (facture / avoir, signe), `categorie_client` (particulier, étranger, non assujetti), `nature` (F-48), `par_taux: Vec<{ taux, base_ht, tva }>`, `ttc`. Ce **niveau de détail est le plus fin possible** : l'adaptateur pourra regrouper, il ne pourrait pas détailler.
- `pub fn ereporting_paiements(vendeur, encaissements: &[(DocumentFige, Encaissement)], periode, regles) -> EReporting` : encaissements dans la période dont la facture vérifie `paiement_a_declarer` et a pour flux `EReportingTransaction`. Les clients professionnels étrangers en font partie. **Les paiements des particuliers n'existent pas** dans la base : un manque est toujours ajouté (« encaissements des particuliers non enregistrés, périmètre v1 », règle `alerte.ereporting.particuliers`). Pour une facture B2B française, l'encaissement part comme **statut « encaissée »** (`StatutEmis`) et non en e-reporting (`[C]`).
- `EReporting { genre: GenreEReporting (Transactions | Paiements), periode, lignes, manques: Vec<String>, facultatif: bool }`. `facultatif` est vrai avant `date.ereporting.*`. C'est un format interne : l'adaptateur le traduit.

### Règles à renouveler (dette J3, taux de pénalités)

- `pub fn regles_a_renouveler(regles: &Regles, jour) -> Vec<(String, NaiveDate)>` renvoie chaque clé dont la **dernière** période se termine (`valide_au`) dans les 30 jours ou est déjà terminée. Le préavis de 30 jours est une constante d'interface, sans portée légale. La fonction est générique : sans liste de clés en dur, elle couvre `taux.penalites_bce_plus_10` et `taux.interet_legal.*`.
- Raison : à partir du 01/01/2027, **toute facture B2B est bloquée** tant que le taux du 1er semestre 2027 n'est pas saisi. La mention F-52 lit `taux.penalites_bce_plus_10`, et `controler` renvoie l'anomalie « regles ». Le bandeau prévient l'utilisateur avant le blocage.

### Autres changements du domaine

- `Client::completer(&mut self, autre: &Client)` (dette CSV) : remplit seulement les champs vides et ajoute les adresses d'un usage absent. Rien n'est écrasé.
- `DonneesRecues` (données d'une facture reçue, affichées) : `numero`, `date`, `type_code`, `fournisseur { nom, siren, num_tva }`, `total_ht`, `total_tva`, `total_ttc`, `echeance`, `par_taux`. Montants en `Decimal`.
- `regle.rs` : `LOT_0009` et `Regles::initiales()` étendu.
- `lib.rs` : exports.

## PA simulée (hors domaine : `src-tauri/src/pa/simulee.rs`)

**Choix : module de `src-tauri`, pas de nouvelle crate.** Elle a besoin de `ristreo-documents` pour fabriquer une facture fournisseur, une dépendance que seul `src-tauri` a. Les tests de la file y vivent déjà. Une crate de plus serait à maintenir sans second utilisateur. L'adaptateur réel ira à côté, dans `src-tauri/src/pa/<nom>.rs`. Si plusieurs adaptateurs apparaissent, une crate `ristreo-pa` sera créée.

**Sans état et déterministe** : elle ne garde rien en mémoire et ne crée aucun fichier. Le même dépôt donne toujours la même réponse, même après un redémarrage.

| Méthode | Comportement documenté |
|---|---|
| `deposer` | Octets qui ne commencent ni par `%PDF` ni par `<?xml` : `Definitive`. Sinon : identifiant `SIM-<scénario>-<16 premiers caractères hex du sha256>`, scénario `ok`, `rejet` (aucun `destinataire`) ou `refus` (nom du fichier ou numéro contenant « REFUS », pour la démonstration). |
| `statuts` | Lus dans l'identifiant : `ok` donne `[Deposee]`, `rejet` donne `[Deposee, Rejetee (motif : adresse électronique absente)]`, `refus` donne `[Deposee, Refusee]`. `code_pa` vaut `"SIM-…"`, pour qu'on ne le confonde jamais avec un code officiel. |
| `envoyer_statut`, `transmettre_ereporting` | Accusé `SIM-ST-…` / `SIM-ER-…` calculé à partir de l'empreinte. |
| `annuaire` | SIREN de 9 chiffres : une entrée dont l'adresse est le SIREN (forme vue dans les démonstrations du J2, ADR 0001 point 4). SIREN commençant par `000` : aucune entrée. Mauvais format : `Definitive`. |
| `factures_recues` | Deux pièces fixes : un Factur-X fournisseur généré par `ristreo-documents` depuis un figé fixe (date 02/09/2027), et un PDF sans XML, qui montre le cas « données illisibles ». Le paramètre `apres` est respecté. |

Une variante de test, `PaSimulee::avec_pannes(n)` (`#[cfg(test)]`), échoue en `Temporaire` aux `n` premiers appels : elle simule une coupure. Toutes ses données sont marquées `simulee` : journal, `EtatPa::simulee`, bandeau `alerte.pa.simulee` (« rien n'est transmis à l'administration »).

## Stockage

### Migrations (non destructives)

| Migration | Contenu |
|---|---|
| `0009` | Lot `regles/0009-j4.tsv` (voir plus bas), ajout seul. |
| `0010_j4.sql` | Six tables en ajout seul et leurs déclencheurs ; aucune colonne modifiée, aucun `CHECK` existant touché. `MIGRATIONS = 10`. |

```sql
CREATE TABLE operation_pa (            -- file d'envoi : une ligne par chose à transmettre
    id TEXT PRIMARY KEY,               -- UUID, clé d'idempotence envoyée à la PA
    genre TEXT NOT NULL CHECK (genre IN ('depot', 'statut', 'ereporting')),
    document_id TEXT, facture_recue_id TEXT, ereporting_id TEXT,
    donnees TEXT NOT NULL,             -- JSON (StatutEmis…), jamais de secret
    cree_le TEXT NOT NULL);
CREATE TABLE tentative_pa (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    operation_id TEXT NOT NULL REFERENCES operation_pa (id),
    horodatage TEXT NOT NULL, plateforme TEXT NOT NULL,
    resultat TEXT NOT NULL CHECK (resultat IN ('reussi', 'echec_temporaire', 'echec_definitif')),
    identifiant_pa TEXT, message TEXT);
CREATE UNIQUE INDEX tentative_reussie ON tentative_pa (operation_id) WHERE resultat = 'reussi';
CREATE TABLE statut_pa (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cle TEXT NOT NULL UNIQUE,          -- sha256(cible, code_pa, horodatage_pa) : dédoublonnage
    document_id TEXT, facture_recue_id TEXT,
    sens TEXT NOT NULL CHECK (sens IN ('recu', 'emis')),
    code TEXT NOT NULL, code_pa TEXT, motif TEXT, horodatage_pa TEXT,
    plateforme TEXT NOT NULL, recu_le TEXT NOT NULL,
    CHECK ((document_id IS NULL) <> (facture_recue_id IS NULL)));
CREATE TABLE encaissement (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    document_id TEXT NOT NULL REFERENCES document (id),
    date TEXT NOT NULL, montants TEXT NOT NULL, cree_le TEXT NOT NULL);  -- Decimal en texte (JSON)
CREATE TABLE ereporting (
    id TEXT PRIMARY KEY, genre TEXT NOT NULL, du TEXT NOT NULL, au TEXT NOT NULL,
    donnees TEXT NOT NULL, sha256 TEXT NOT NULL, cree_le TEXT NOT NULL);
CREATE TABLE facture_recue (
    id TEXT PRIMARY KEY, identifiant_pa TEXT NOT NULL UNIQUE,
    recu_le TEXT NOT NULL, nom_fichier TEXT NOT NULL, format TEXT NOT NULL,
    octets BLOB NOT NULL, sha256 TEXT NOT NULL,
    donnees TEXT);                     -- DonneesRecues lues à la réception, NULL si illisible
-- Pour chacune des six tables : <table>_maj et <table>_suppr → RAISE(ABORT, '… : ajout seul').
CREATE INDEX operation_pa_document ON operation_pa (document_id);
CREATE INDEX tentative_pa_operation ON tentative_pa (operation_id);
CREATE INDEX statut_pa_document ON statut_pa (document_id);
CREATE INDEX encaissement_document ON encaissement (document_id);
```

Points de conception :
- **État de la file déduit** : une opération est en attente s'il n'existe ni tentative `reussi` ni tentative `echec_definitif`. L'index unique partiel interdit deux réussites : **un seul dépôt réussi par opération**, même si deux tâches se chevauchent.
- Après un échec définitif, rejouer crée **une nouvelle opération**. L'ancienne reste en échec, comme trace.
- Délai entre deux tentatives automatiques : `min(2^(n−1) minutes, 6 h)`, calculé par `operations_a_traiter(maintenant)`. Constante technique, non légale.
- Le statut `sens = 'emis'` (« encaissée », « acceptée », « refusée » pour une facture reçue) est écrit quand l'opération est créée. Sa transmission se lit dans la file.

### `Base` (nouvelles fonctions)

| Fonction | Rôle |
|---|---|
| `emettre` | `Production` gagne `depot_pa: bool` (calculé par l'application, voir plus bas). S'il est vrai, l'opération `depot` est insérée **dans la transaction d'émission**. La validation ne contacte jamais la PA, et un arrêt juste après la validation ne perd aucun dépôt. |
| `operations_a_traiter(maintenant) -> Vec<OperationPa>` | Opérations en attente dont le délai est écoulé, avec leurs octets (PDF stocké, JSON). |
| `noter_tentative(operation_id, Tentative, horodatage)` | Transaction `IMMEDIATE`. Une réussite écrit l'événement de journal `transmission_pa` (`{operation, genre, plateforme, identifiant_pa, sha256}`). Avant un dépôt, on vérifie que le `sha256` du PDF lu est égal au `sha256_pdf` de l'événement `emission` : une pièce altérée n'est jamais déposée. |
| `rejouer(operation_id)` | Nouvelle opération après un échec définitif. |
| `ajouter_statuts(cible, &[StatutRecu], plateforme, horodatage)` | `INSERT OR IGNORE` sur `cle`. Événement de journal `statut_pa` pour chaque ligne réellement ajoutée. |
| `encaisser(id, &Encaissement, transmettre: bool, horodatage)` | Transaction `IMMEDIATE` : `verifier` sur le figé, le reste dû et le cumul ; insertion ; journal `encaissement`. Passage `validee → payee` si le cumul est atteint, par la transition déjà permise. Si `transmettre`, crée l'opération `statut` (encaissée). |
| `encaissements(id)` | Lecture. |
| `enregistrer_ereporting(&EReporting, horodatage) -> Uuid` | Déclaration figée, empreinte, journal `ereporting`, opération `ereporting`. Une correction est une nouvelle déclaration. |
| `recevoir_facture(FactureRecue, Option<DonneesRecues>, horodatage)` | `INSERT OR IGNORE` sur `identifiant_pa` (relève idempotente), journal `reception` (`{identifiant_pa, sha256, format}`). |
| `factures_recues()`, `facture_recue(id)`, `repondre_facture_recue(id, code, motif)` | Liste, lecture, réponse (opération `statut`). |
| `etat_pa(document_id)`, `historique_pa(document_id)` | Pour la liste (rempli dans `documents()` par sous-requête) et le détail. |
| `exporter` | Ajoute `recues/<id>.<ext>` (octets tels que reçus) et `ereporting.json`. Les statuts et transmissions sont déjà dans `journal.json`. |
| `csv_clients::importer` | `ChoixDoublon::Completer` appelle `Client::completer`. |

### Lot `regles/0009-j4.tsv`

| Clé | Valeur | Source |
|---|---|---|
| `date.emission_electronique.pme_micro` | 2027-09-01 | V (FACTURE §0) |
| `date.emission_electronique.eti_ge` | 2026-09-01 | V (FACTURE §0) |
| `date.ereporting.pme_micro` | 2027-09-01 | V (FACTURE §0) |
| `date.ereporting.eti_ge` | 2026-09-01 | **C** (FACTURE ne date que l'émission des GE/ETI) |
| `ereporting.paiements.periodicite_mois.franchise` | 2 | V (§9.3) |
| `ereporting.paiements.periodicite_mois.reel_normal` | 1 | V (§9.3, « au moins mensuel ») |
| `ereporting.paiements.exclu.option_debits` | oui | V (§9.3) |
| `ereporting.paiements.exclu.autoliquidation` | oui | V (§9.3) |
| `libelle.statut_pa.{deposee,rejetee,refusee,encaissee,acceptee,autre}` | Déposée, Rejetée, Refusée, Encaissée, Acceptée, Autre statut | **C** |
| `alerte.pa.simulee` | « Plateforme simulée : rien n'est transmis à l'administration. » | C |
| `alerte.ereporting.particuliers` | « Les encaissements des particuliers ne sont pas enregistrés (périmètre v1) : leurs données de paiement ne sont pas transmises. » | C |
| `alerte.pa.depot_conseille` | rappel FACTURE §9.2 pour l'écran d'envoi | V |

Toutes les règles commencent le 2000-01-01 ; les dates d'obligation sont des **valeurs**. Absentes volontairement : `ereporting.paiements.periodicite_mois.reel_simplifie` et toute périodicité des transactions (non données par FACTURE) ; tout code DGFiP.

## Documents

- **F-33 en données structurées** : `generer_cii` écrit l'adresse de livraison (`Document::adresse_livraison`) dans `ApplicableHeaderTradeDelivery/ShipToTradeParty/PostalTradeAddress` (BG-15, EN 16931), avant `ActualDeliverySupplyChainEvent`, dans l'ordre du XSD. L'élément vide actuel n'est écrit que si ni date ni adresse.
- **F-32** : déjà fait. Le SIREN du client professionnel est écrit en BT-47 (`SpecifiedLegalOrganization/ID schemeID="0002"`), et le contrôle bloquant est daté par `date.nouvelles_mentions.*` (test `f17_identite_client_et_siren_selon_date_et_taille` : 31/08/2027 et 01/09/2027).
- **F-48 et F-49** : déjà déduites (`mentions.rs`) et écrites en `IncludedNote` du XML. Leur **codage structuré** dépend des spécifications externes DGFiP, absentes : rien n'est inventé, et le point est listé « à faire par l'utilisateur ».
- F-33, F-48 et F-49 ne dépendent pas de la date : elles sont présentes **la veille comme le jour**. La règle ne prévoit pas qu'elles soient absentes. Seul le blocage de F-32 dépend de la date.
- **`recue.rs` (nouveau)** : `lire_facture_recue(octets) -> (FormatFacture, Option<DonneesRecues>)`.
  - PDF : pièce jointe `factur-x.xml` extraite par `lopdf`, déjà en dépendance.
  - XML : racine `CrossIndustryInvoice` lue par `quick-xml`, en lecture seule. `quick-xml` ne résout pas les entités externes : pas de XXE.
  - UBL : reconnu, conservé, données non lues au J4.
  - Taille maximale de 20 Mo, constante technique. En cas d'erreur : `None`, et la pièce est conservée quand même.
- **Démonstrations** : `examples/demo` ajoute `pme-2027-08-31.pdf` et `pme-2027-09-01.pdf` : PME, client professionnel avec SIREN, adresse de livraison, biens et services, option sur les débits. Ces dates exigent un taux de pénalités pour 2027, absent des lots. L'exemple ajoute donc une règle `Source::Utilisateur` **marquée « valeur d'essai, non officielle »**, jamais livrée dans un lot. Fichiers validés par veraPDF et Mustang.

## Application (`src-tauri`)

### Modules

- `pa/mod.rs` : `construire(config, secret) -> R<Box<dyn PlateformeAgreee + Send>>`. `"simulee"` donne `PaSimulee` ; tout autre nom donne « adaptateur non disponible ».
- `pa/pompe.rs` : la **pompe**, seule à appeler la PA.
  - Tâche `tauri::async_runtime::spawn`, réveillée par un `tokio::sync::Notify` (après chaque émission, encaissement, déclaration ou « Rejouer »), au démarrage, puis toutes les 5 minutes.
  - Un `AtomicBool` garantit qu'**une seule pompe tourne à la fois**.
  - Boucle : verrou de la base, `operations_a_traiter`, verrou relâché ; puis pour chaque opération, `spawn_blocking(pa.deposer…)` sans verrou ; puis verrou, `noter_tentative`, verrou relâché.
  - Relève : `statuts` des documents transmis qui n'ont pas de statut final, et `factures_recues(apres = dernier identifiant)`, toutes les heures et sur « Actualiser ».
  - Les messages d'erreur sont coupés à 500 caractères et le secret en est retiré (`replace`) avant d'être stockés.
- `trousseau.rs` : l'accès au trousseau de `email.rs` (entrée, lecture, oubli) sort dans un module commun. `MotDePasse` est renommé `Secret`, avec `Debug` masqué. Entrée : `keyring::Entry::new("fr.ristreo.desktop", "pa:<plateforme>:<identifiant_compte>")`. Aucun repli en clair.
- `plateforme.rs` : les commandes ci-dessous.
- **Mise en file à l'émission** (`commandes::emettre`, fermeture `produire`) : `depot_pa = flux == FacturationElectronique && (depot_obligatoire(date) || PA configurée)`. Avant l'échéance, sans PA configurée, rien n'est mis en file. Configurer une PA plus tard ne dépose donc pas d'anciennes factures déjà envoyées par e-mail, ce qui ferait doublon chez le client.

### Commandes Tauri

| Commande | Rôle |
|---|---|
| `config_pa()`, `enregistrer_pa(config, secret: Option<String>)`, `tester_pa()`, `oublier_pa()` | Réglage `pa` (JSON sans secret) et trousseau. `tester_pa` interroge l'annuaire sur le SIREN de l'entreprise. |
| `file_pa()` | Opérations en attente ou en échec (document, genre, dernière erreur, prochaine tentative). |
| `rejouer_pa(operation_id: Option<Uuid>)` | Réveille la pompe ; avec un identifiant, rejoue un échec définitif. |
| `actualiser_pa()` | Relève les statuts et les factures reçues tout de suite. |
| `historique_pa(id)` | Statuts reçus et émis, tentatives. |
| `proposer_encaissement(id, montant, date)`, `encaisser(id, encaissement)` | Ventilation proposée, puis enregistrement. `transmettre = flux B2B && document transmis && paiement_a_declarer`. |
| `annuaire(siren)` | Entrées trouvées. L'interface propose de remplir `adresse_electronique` ; rien n'est écrit sans confirmation. |
| `factures_recues()`, `facture_recue(id)`, `ouvrir_facture_recue(id)`, `repondre_facture_recue(id, code, motif)` | `ouvrir` écrit `Documents/Ristréo/recues/<id>.pdf` (nom à nous, jamais celui de la PA) et l'ouvre avec `tauri-plugin-opener`, déjà présent. Aucune lecture de PDF étranger dans la WebView. |
| `ereporting(genre, du, au)`, `transmettre_ereporting(genre, du, au)`, `ereportings()` | Calcul (aperçu avec les manques), enregistrement et mise en file, historique. |
| `regles_a_renouveler()` | Bandeau de la dette J3. |
| `envoi::preparer_envoi` | Pour une facture B2B, renvoie aussi l'`EtatPa` : le dépôt PA est montré en premier, l'e-mail devient « envoyer une copie ». |

Aucune nouvelle permission JavaScript dans les capabilities : tout passe par des commandes Rust.

## Interface (`frontend-dev`, écrans validés par `ux-designer` avant le code)

- **Documents** : pastille PA dans la liste (En attente, Échec ↻, Déposée, Rejetée, Refusée, Encaissée ; « simulée » en exposant). Détail d'une facture : frise des statuts, motif de rejet, « Rejouer », « Encaisser… ».
  - Dialogue d'encaissement : date, montant, ventilation par taux pré-remplie et modifiable.
  - Pour un particulier, le dialogue est remplacé par « Marquer payée » avec la raison (périmètre v1).
- **Envoi** : facture B2B, l'état du dépôt PA d'abord, puis l'e-mail en copie.
- **Factures reçues** (nouvel écran, badge des nouvelles) : liste (fournisseur, n°, date, TTC, dernier statut), données structurées, « Ouvrir le PDF », « Accepter » / « Refuser » (motif obligatoire). Aucun bouton de suppression.
- **E-reporting** (nouvel écran) : période proposée selon le régime, onglets Transactions / Paiements, manques en tête, mention « facultatif avant le … », « Transmettre », historique.
- **Paramètres → Plateforme agréée** : choix (Aucune, Simulée), identifiant, secret (champ masqué), Tester, Oublier, bandeau `alerte.pa.simulee`. File en échec avec « Rejouer ».
- **Fiche client** : « Chercher dans l'annuaire » à côté de l'adresse électronique.
- **Dettes J3** :
  - **Navigation** (proposition soumise à `ux-designer`) : Ctrl+1 Documents, Ctrl+2 Relances (badge des échues), Ctrl+3 Factures reçues (badge), Ctrl+4 Clients, Ctrl+5 Carte, Ctrl+6 Mélanges, Ctrl+7 E-reporting, Ctrl+8 Règles, Ctrl+9 Paramètres. Profil et Sauvegarde passent dans Paramètres et restent dans la palette Ctrl+K. L'aide des raccourcis est mise à jour.
  - **CSV** : troisième choix « Compléter la fiche existante ».
  - **Apparence** : bascule Devis / Facture (facture d'exemple construite comme le devis d'exemple) et toutes les pages. `rendre_apercu` renvoie déjà toutes les pages : aucune commande nouvelle.
  - **Bandeau « règles à renouveler »** (Documents et Règles), avec un lien vers l'écran Règles prérempli (clé, date du lendemain).

## Dettes du J3 : décisions

| Dette | Décision (la plus réversible) |
|---|---|
| Taux des pénalités hors du 2e semestre 2026 | **Taux semestriels à saisir** dans Règles, comme aujourd'hui. Le calcul par période ne change pas. Ajouts : bandeau `regles_a_renouveler` 30 jours avant la fin, et message de l'anomalie qui renvoie à l'écran Règles. Écarté : reprendre le taux imprimé sur la facture (F-52). Ce taux est celui de la date d'émission, alors que le taux BCE + 10 change chaque semestre (`[C]`). Ce choix pourra être revu sans migration : un repli dans `penalites`. **Aucun taux 2027 n'est ajouté aux lots** : il n'est pas publié au 08/12/2026. |
| Relances : place et badge | Proposition de navigation ci-dessus, validée par `ux-designer`. |
| CSV « Compléter » | `Client::completer` + `ChoixDoublon::Completer`. |
| Aperçu d'Apparence | Interface seulement. |

## Dépendances

**Aucune nouvelle crate.** `keyring`, `tauri-plugin-opener`, `sha2`, `lopdf`, `quick-xml` et `uuid` sont déjà là. `tokio::sync::Notify` est fourni par le `tokio` que Tauri tire déjà : l'ajouter dans `src-tauri/Cargo.toml` (même version que celle de `Cargo.lock`, fonctionnalité `sync`) ne compile aucun code nouveau. À défaut, `std::sync::mpsc` suffit. `reqwest`, déjà présent, servira à l'adaptateur réel. Validateur EN 16931 : aucun (ADR 0006).

## Risques

| Risque | Parade |
|---|---|
| Dépôt réussi côté PA, mais réponse perdue (coupure) : le rejeu dépose deux fois | `Depot::reference` (UUID de l'opération) est envoyé comme clé d'idempotence. La simulée en tient compte. L'adaptateur réel doit l'utiliser, ou vérifier le dépôt par numéro de facture avant de rejouer : point bloquant du cahier des charges de l'adaptateur (ADR 0005). |
| Deux pompes en même temps (réveil et minuterie) | `AtomicBool` et index unique partiel `tentative_reussie`. |
| Validation bloquée par le réseau | Impossible : l'émission n'insère qu'une ligne, la PA n'est appelée que par la pompe (test de coupure). |
| PDF modifié entre l'émission et le dépôt | Empreinte comparée au journal ; dépôt refusé en `echec_definitif`. |
| Secret dans la base, le journal, les erreurs ou les traces | `ConfigPa` sans champ secret, `Secret` avec `Debug` masqué, messages nettoyés, test qui parcourt les octets du fichier SQLite. |
| Fichier reçu malveillant (PDF piégé, XML énorme, nom de fichier `../`) | Octets stockés sans interprétation ; lecture limitée à 20 Mo ; `quick-xml` sans entités externes ; nom de fichier interne ; ouverture par la visionneuse du système, au choix de l'utilisateur. |
| L'utilisateur croit transmettre avec la PA simulée | Bandeau permanent, `simulee` dans la liste et le journal. Au passage à une PA réelle : « Déposer sur la nouvelle plateforme » crée de nouvelles opérations pour les dépôts simulés. |
| Codes de statut ou format DGFiP différents des types internes | Codes internes et code brut conservés ; seul l'adaptateur traduit ; `Autre` pour l'inconnu. |
| Facture B2B bloquée au 01/01/2027 (taux F-52 absent) | Bandeau 30 jours avant, anomalie actionnable. À signaler dans le compte rendu. |
| Volume : statuts relevés pour des milliers de factures | Relève limitée aux documents sans statut final ; index par document. |
| Facture mixte, réel simplifié, périodicité des transactions | Manques affichés, jamais de valeur supposée. |

## Éléments `[C]`

Liste et libellés des statuts (FACTURE §9.3) et statut « acceptée » d'une facture reçue ; `date.ereporting.eti_ge` ; périodes calées sur le calendrier ; encaissement B2B français transmis comme statut et non en e-reporting ; ventilation proposée au prorata et TVA comprise arrondie à 2 décimales ; association assujettie si elle a un n° de TVA ; secteur public hors périmètre (Chorus Pro) ; architecture « solution compatible » (FACTURE §9.4) ; forme de l'adresse électronique de l'annuaire simulé (SIREN). Les codes structurés de F-48 et F-49, le format d'e-reporting et les codes de statut DGFiP ne sont **pas** des `[C]` : ils sont **absents**, à fournir.

## Tests (identifiants)

- **Domaine** :
  - Flux et dates : `fac91_facture_b2b_france_en_facturation_electronique_franchise_comprise`, `fac91_particulier_etranger_et_association_sans_tva_en_ereporting`, `fac91_secteur_public_hors_perimetre`, `fac91_devis_jamais_depose`, `fac92_depot_obligatoire_pme_31_08_2027_et_01_09_2027`, `fac92_depot_obligatoire_eti_31_08_2026_et_01_09_2026`.
  - Paiements : `fac93_paiements_franchise_tous_les_2_mois`, `fac93_paiements_reel_normal_mensuel`, `fac93_reel_simplifie_periodicite_absente_signalee`, `fac93_aucun_paiement_declare_avec_option_debits`, `fac93_aucun_paiement_declare_en_autoliquidation`, `fac93_biens_seuls_sans_paiement_declare`, `fac93_facture_mixte_part_des_services_signalee`.
  - Transactions et paiements B2C : `fac93_transactions_b2c_par_document_et_par_taux`, `fac93_paiements_des_particuliers_signales_absents`, `fac93_ereporting_facultatif_31_08_2027_obligatoire_01_09_2027`.
  - Encaissement : `fac93_encaissement_ventile_par_taux_tva_comprise_arrondie`, `fac93_encaissement_refuse_pour_un_particulier`, `fac93_encaissement_superieur_au_reste_du_refuse`.
  - Autres : `fac93_statut_inconnu_conserve_en_autre`, `regles_a_renouveler_signale_le_taux_qui_expire`, `client_completer_ne_remplace_aucun_champ_rempli`.
- **Documents** : `f32_siren_client_ecrit_en_bt47_veille_et_jour`, `f33_adresse_de_livraison_ecrite_en_bg15`, `f48_f49_ecrites_en_note_du_xml_veille_et_jour`, `f49_absente_en_franchise`, `facture_recue_facturx_lue`, `facture_recue_illisible_conservee_sans_donnees`, `facture_recue_trop_grande_non_lue`.
- **PA simulée** : `pa_simulee_meme_depot_meme_identifiant`, `pa_simulee_rejet_sans_adresse_electronique`, `pa_simulee_annuaire_trouve_l_adresse_du_client`, `pa_simulee_factures_recues_stables`.
- **Stockage** :
  - Migration et lots : `migration_0010_non_destructive_depuis_une_base_j3`, `lots_de_regles_0003_a_0009_jamais_modifies`.
  - Dépôt : `fac92_depot_mis_en_file_dans_la_transaction_d_emission`, `fac92_depot_reussi_jamais_rejoue`, `fac92_fichier_depose_identique_au_fichier_emis`, `fac92_echec_definitif_rejoue_par_une_nouvelle_operation`.
  - Statuts et encaissements : `fac93_historique_des_statuts_ajout_seul`, `fac93_statut_recu_deux_fois_enregistre_une_fois`, `fac93_encaissement_passe_en_payee_et_journalise`, `fac93_payee_du_j3_sans_montant_reste_lisible`.
  - E-reporting et réception : `fac93_ereporting_enregistre_journalise_et_immuable`, `fac11_facture_recue_conservee_sans_modification_ni_suppression`, `fac11_facture_recue_en_double_ignoree`, `export_contient_les_factures_recues`.
  - Journal et CSV : `fac10_journal_verifie_apres_depot_statuts_et_reception`, `csv_completer_la_fiche_existante`.
- **Application** : `fac92_coupure_pendant_le_depot_validation_conservee_puis_rejeu` (`avec_pannes(2)`), `fac92_une_seule_pompe_un_seul_depot`, `fac92_facture_b2b_avant_l_echeance_sans_pa_non_mise_en_file`, `fac93_encaissement_b2b_transmis_comme_statut`, `fac93_ereporting_calcule_et_transmis_par_la_pa_simulee`, `annuaire_remplit_l_adresse_apres_confirmation`, `secret_pa_absent_de_la_base_du_journal_et_des_erreurs`.

## Commits (un par tâche de `J4.md`)

1. `docs(jalons): plan d'architecture du J4, ADR 0005 (raccordement PA) et 0006 (validation EN 16931)`.
2. `feat(domaine): trait PlateformeAgreee, flux, encaissements et e-reporting` (avec le lot `0009-j4.tsv` et la migration 0009 qui l'insère, comme au J3).
3. `feat(app): plateforme agréée simulée et déterministe`.
4. `feat(stockage): migration 0010, file d'envoi, statuts, encaissements, e-reporting et factures reçues`.
5. `feat(app): pompe d'envoi, secret de la PA au trousseau et commandes de la plateforme`.
6. `feat(ui): …` : un commit par écran (statuts et encaissement, factures reçues, e-reporting, plateforme, annuaire, navigation et dettes du J3).
7. `feat(documents): adresse de livraison en BG-15 et démonstrations du 01/09/2027`.
8. `test(…)` / `fix(…)` après les relectures `code-reviewer` et `test-engineer`.
9. `docs: statuts du J4 dans le README et CLAUDE.md` (carte du dépôt : `pa/`, `flux.rs`, `ereporting.rs`, `recue.rs`).
10. `docs(jalons): compte rendu du J4` (dernier jalon : aucun suivant).

## Points ouverts

| Sujet | Proposition appliquée par défaut |
|---|---|
| PA réelle | À faire par l'utilisateur : choix, accès de test. L'adaptateur doit respecter l'idempotence, la traduction des codes, ne laisser aucun secret dans les messages, et classer les erreurs temporaires et définitives (ADR 0005). |
| Spécifications externes DGFiP | À fournir : codes de statut, format d'e-reporting, codage structuré de F-48 / F-49, 34 données obligatoires. Les types internes ne changent pas : seuls l'adaptateur et des règles s'ajoutent. |
| Validateur EN 16931 embarqué | Non au J4 (ADR 0006). |
| Encaissements des particuliers | Toujours exclus (art. 286 CGI non tranché) ; manque affiché dans l'e-reporting de paiement. |
| Lecture des factures reçues UBL | Conservées, données non lues ; à ajouter si la PA en livre. |
