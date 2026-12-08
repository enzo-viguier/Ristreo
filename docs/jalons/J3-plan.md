# J3 — Plan d'architecture

Tâche 1 de `J3.md`. Rédigé par l'agent `rust-architect`. Dernière section : points ouverts et ADR à rédiger.

## Principes (inchangés depuis le J2)

- Le domaine décide (expressions, options, pénalités, échéances, mentions) ; le stockage garantit numérotation, immuabilité, journal ; `documents` met en page sans logique métier ; `src-tauri` orchestre et fait les I/O (SMTP, trousseau, fichiers).
- Tout nouveau texte imprimé ou envoyé qui touche au droit (modèles de relance, avertissement FACTURE §9.2, libellé des options) : règle datée. Lot `0007-j3.tsv`, inséré par la migration 0007.
- Chaque nouveau champ sérialisé porte `#[serde(default)]` : les brouillons, Mélanges et figés du J1 et du J2 restent lisibles. Les empreintes du journal portent sur le texte JSON stocké, jamais re-sérialisé (`journal.rs`) : ajouter un champ ne casse donc pas `verifier_journal`.

## Domaine

### Thèmes (`theme.rs`, nouveau)

| Élément | Choix |
|---|---|
| `ReglagesTheme { nom, couleur: Option<String>, police_titres: Option<Police>, police_texte: Option<Police>, position_logo: PositionLogo, colonnes: Colonnes }` | `Default` = `sobre`, couleurs du J1. `nom` pris dans `THEMES: &[(&str, &str)]` (identifiant, libellé). |
| `Police` | `Fraunces`, `DmSans` : les seules polices embarquées (`assets/polices`). |
| `PositionLogo` | `Gauche` (défaut), `Centre`, `Droite`. |
| `Colonnes { unite, description, numero_ligne }` | Seules colonnes masquables. Quantité, PU HT, TVA, montant et remise ne le sont jamais. Sans colonne Unité, l'unité est imprimée avec la quantité (« 6 heure »). |
| `ReglagesTheme::verifier()` | Nom connu ; couleur `#RRGGBB` avec un contraste d'au moins 4,5:1 sur blanc (WCAG AA) ; erreur `Error::Theme(String)` en français. |
| `couleur.rs` : `contraste(a, b) -> f64` | Luminance relative WCAG, partagée par l'interface (accent) et le thème. Calcul en `f64` : ce n'est pas un montant, l'invariant `Decimal` ne s'applique pas. Le commentaire le dira, pour la relecture. |

**Où vit le thème, où il est figé** : `Entreprise::theme: ReglagesTheme` (`#[serde(default)]`). `preparer` copie déjà l'entreprise dans `DocumentFige::vendeur` : le thème est donc figé à l'émission sans champ ni code de plus, et un figé du J1 ou du J2 se relit avec `sobre`. Le thème ne va pas dans `Document` : pas de choix par document au J3 (voir les points ouverts).

`DocumentFige::totaux_options: Option<Totaux>` (`#[serde(default)]`) : sous-total des options d'un devis (voir plus bas).

### Mélanges à variables (`expression.rs`, nouveau)

Grammaire (descente récursive, sans dépendance) :

```
expression := terme (("+" | "-" | "−") terme)*
terme      := facteur (("*" | "×" | "/" | "÷") facteur)*
facteur    := ("-" | "−" | "+") facteur | nombre | variable | "(" expression ")"
nombre     := chiffres ([.,] chiffres)?          // « 12,5 » et « 12.5 »
variable   := lettre (lettre | chiffre | "_")*   // lettres Unicode : « pièces »
```

- `pub fn evaluer(expression: &str, valeurs: &BTreeMap<String, Decimal>) -> Result<Decimal, ErreurExpression>` : `Decimal` uniquement, opérations `checked_*`. Résultat non arrondi.
- `ErreurExpression { position: usize, genre: GenreErreur }` ; `GenreErreur` : `Vide`, `CaractereInattendu(char)`, `ParentheseManquante`, `NombreInvalide`, `VariableInconnue(String)`, `DivisionParZero`, `Depassement`, `TropLongue`. Messages actionnables (« Variable inconnue « surfce » : variables disponibles : surface, pieces »). Ajoutée à `Error` par `Error::Expression`.
- Garde-fous : 200 caractères et 20 niveaux de parenthèses au plus (pas de débordement de pile).
- Stockage des données : `Melange::variables: Vec<Variable { nom, libelle, unite: Option<String>, defaut: Option<Decimal> }>` et `Ligne::formule: Option<String>`, tous deux `#[serde(default)]`. Le Mélange est stocké en JSON (`melange.donnees`) : aucune migration.
- `Melange::verifier()` : noms de variables uniques et valides ; chaque formule s'analyse et ne cite que des variables déclarées. Appelée avant l'enregistrement.
- `Melange::appliquer(&self, document, valeurs) -> Result<(), Error>` (signature changée, appelants mis à jour) : toutes les formules sont évaluées d'abord, puis le document est modifié. Une erreur ne laisse donc aucune application partielle. Les lignes copiées reçoivent la quantité calculée, arrondie à **2 décimales** (`MidpointAwayFromZero`), et `formule = None` : le document ne garde que le résultat, le Mélange est inchangé. Une quantité négative est refusée.
- Écart avec le tableau « Décisions » : « arrondi à la précision de la quantité » est lu comme 2 décimales fixes, car `Ligne::quantite` n'a pas de précision propre.

### Options de devis

| Élément | Choix |
|---|---|
| `Ligne::optionnelle: bool` | `#[serde(default)]`. Colonne `ligne.optionnelle` (migration 0008). |
| Totaux | `calculer_totaux` et `bases` ignorent les lignes optionnelles. Total du devis = hors options. `preparer` calcule `totaux_options` sur les seules options d'un devis. |
| D-52 | Le montant d'acompte ou d'arrhes imprimé sur le devis est calculé hors options (`[C]`). |
| `Document::options_retenues: Vec<usize>` | `#[serde(default)]`. Positions des lignes optionnelles retenues. Elles ne sont jamais écrites dans `entete` (immuable) : le stockage remplit ce champ depuis la colonne `document.options_retenues`. |
| `Document::verifier_options(&[usize])` | Chaque position désigne une ligne optionnelle, sans doublon. |
| `Document::lignes_facturables() -> Vec<Ligne>` | Lignes ordinaires, plus les options retenues devenues ordinaires (`optionnelle = false`). |
| Contrôle | `controler` : une facture ou un avoir avec une ligne optionnelle est bloqué (anomalie « FACTURE §7 »). |

**Acceptation (DEVIS §9)** : le devis émis n'est jamais modifié (`fige`, `entete` et lignes restent protégés par les déclencheurs). Le choix du client est enregistré **dans la même requête** que le passage envoyé → accepté, dans la colonne `document.options_retenues` (JSON, ex. `[3,5]`), puis rendu immuable par un déclencheur. Le journal (`statut`) reçoit `{"de":"envoye","vers":"accepte","options":[3,5]}`.

**Facturation** : `facturer`, `facturer_acompte` (bases et TTC d'un acompte en euros), `facturer_situation`, `facturer_solde` et `verifier_cumul` lisent `devis.lignes_facturables()` au lieu de `devis.lignes`. Ce remplacement a lieu à un seul endroit de `facturation.rs` (fonction `lignes_du_devis`). Les options non retenues ne sont donc jamais facturées, ni en acompte, ni en situation, ni au solde. Les options retenues entrent dans la base de l'acompte demandé après acceptation (`[C]` : l'acompte prévu au devis, lui, reste calculé hors options). `nouvelle_version` et `dupliquer` remettent `options_retenues` à vide.

### Relances (`relance.rs`, nouveau ; FACTURE §3)

- `Document::est_echue(jour)` : facture validée (non payée), reste dû > 0 (avoirs déduits), `jour > date_echeance`.
- `pub fn penalites(fige: &DocumentFige, reste_du: Decimal, mise_en_demeure: Option<NaiveDate>, jour: NaiveDate, regles: &Regles) -> Penalites`.
  - `Penalites { depuis, jours, periodes: Vec<PeriodePenalite { du, au, taux, montant }>, montant: Option<Decimal>, indemnite: Option<Decimal>, manque: Option<String> }`.
  - Client professionnel : clé `taux.penalites_bce_plus_10`, à partir du lendemain de l'échéance (`[C]` dans FACTURE §3). L'indemnité `montant.indemnite_recouvrement` est lue au lendemain de l'échéance (F-53).
  - Particulier : clé `taux.interet_legal.particuliers`, à partir de la mise en demeure (`[C]`), c'est-à-dire la première relance journalisée. Pas d'indemnité. Sans relance antérieure : pas de montant, avec le message « intérêts dus après mise en demeure ».
  - Calcul : `reste_du × taux × jours / 365`, **jour par jour selon la règle valide ce jour-là**, découpé par périodes de validité (le taux BCE + 10 change chaque semestre). Somme non arrondie, puis un seul arrondi à 2 décimales (`[C]` : ventilation par période et arrondi).
  - Une période sans règle donne `montant = None` et `manque` (« Taux des pénalités non renseigné à partir du 01/01/2027 : ajoutez-le dans Règles »). La relance part alors sans montant de pénalités (tableau « Décisions »). Rappel : le lot 0002 s'arrête au 31/12/2026.
  - Résultat indicatif, jamais facturé.
- Modèle : `pub fn courriel_relance(fige, penalites, regles, jour) -> Courriel { objet, corps }` à partir des gabarits `modele.relance.objet`, `modele.relance.corps`, et de `modele.relance.penalites`, ajouté seulement si un montant est connu. Gabarits enregistrés dans `VARIABLES` de `regle.rs`.

### E-mail (`envoi.rs`, nouveau, types sans I/O)

- `ConfigSmtp { hote, port, securite: Securite (Tls | StartTls), utilisateur, expediteur, nom_expediteur }` et `verifier()`. **Aucun champ mot de passe** : l'absence est structurelle. Le type vit dans le domaine seulement parce que l'interface ne peut dépendre que du domaine.
- `Courriel { destinataires: Vec<String>, objet, corps }`. `courriel_document(fige, regles, jour)` lit les gabarits `modele.email.devis.*` et `modele.email.facture.*`.

## Documents

### Modèle des thèmes

- `modeles/commun.typ` : fonctions obligatoires que chaque thème importe (`#import "../commun.typ": *`).
  - `pied-legal(d)` : toutes les mentions dans l'ordre reçu, l'IBAN, le bloc d'acceptation, le formulaire de rétractation (page à part) et le `pdf.attach` du `factur-x.xml`. Un thème qui l'oublie perd donc aussi son XML (échec Mustang). Texte forcé dans la couleur sombre du thème (jamais la couleur réglable), taille 8 pt minimum, `hyphenate: false` (une coupure de mot casserait la recherche du texte). Chaque mention dans un `block(breakable: false)` : une mention n'est jamais coupée par un saut de page, sinon le pied de page s'intercalerait dans le texte extrait.
  - `options(d)` : section « Options » et son sous-total (libellé : règle `libelle.options`, `[C]`).
  - Helpers de mise en forme partagés : cellules des lignes, totaux.
- `modeles/themes/{sobre,moderne,artisan,creatif,compact,elegant,classique,contraste}.typ` : mise en forme seulement (grille, couleurs, polices, position du logo, colonnes). `sobre.typ` actuel devient `themes/sobre.typ`, réécrit sur `commun.typ` à rendu égal.
- `pdf.rs` : un seul `TypstEngine` sans fichier principal, avec `with_static_source_file_resolver` (commun et les 8 thèmes en `include_str!`). `compile_with_input("themes/<nom>.typ", entrees)` avec le thème `fige.vendeur.theme`. Un nom inconnu (thème retiré dans une version future) se rend en `sobre` pour l'aperçu : le PDF stocké fait foi. `donnees()` ajoute `theme` (couleur, polices, logo, colonnes) et `options`. Les signatures de `rendre_pdf` et `rendre_apercu` ne changent pas.
- Un test vérifie que chaque nom de `THEMES` (domaine) a son fichier, et inversement.

### Test « aucune mention masquée »

Extraction faisable avec les crates présentes : `lopdf` 0.48 (déjà dépendance, `default-features = false`) expose `Document::extract_text` et décode les `ToUnicode` CMap écrits par Typst. Essai sur `target/demo/micro-franchise.pdf` : toutes les mentions ressortent, découpées par ligne. Méthode :

1. Pour chaque thème × chaque démonstration (`examples/commun/donnees.rs`, 10 cas), rendre le PDF (Factur-X pour les factures et avoirs).
2. Texte extrait et textes attendus normalisés : tous les espaces retirés (`char::is_whitespace`, espaces insécables compris).
3. Textes attendus, lus du figé : chaque `fige.mentions[].texte`, titre, numéro, dates, nom et lignes du vendeur et du client, désignation, quantité, PU et montant de chaque ligne, totaux, IBAN, acceptation, formulaire. Les colonnes masquables sont exclues de la liste quand elles sont masquées.

Test nommé `f_mentions_aucun_theme_ne_masque_une_mention` (FACTURE §2, DEVIS §3). Limite : du texte blanc ou minuscule passerait l'extraction. C'est pourquoi `pied-legal` impose couleur et taille, et pourquoi la relecture visuelle par `ux-designer` reste au programme. Une vérification sur les cadres Typst (`PagedDocument` : taille, couleur, position de chaque `TextItem`) est l'alternative si cette relecture la juge utile.

### Démonstrations et Factur-X

`examples/demo` écrit aussi `target/demo/<nom>--<theme>.pdf` (fichiers à plat, préfixe `devis-` conservé) : `scripts/valider-facturx.sh` les valide sans modification, soit 80 fichiers. Prévoir quelques minutes pour Mustang.

### Dette `ApplicableHeaderTradeDelivery`

Le code écrit déjà la date (`cii.rs` l. 190) quand `date_operation` est saisie. L'avertissement Mustang ne vient que des démonstrations sans date. Choix réversible, sans `[C]` : renseigner `date_operation` dans les démonstrations où elle a un sens, et ajouter le test `f03_date_d_operation_ecrite_en_bt72` (élément présent quand la date est saisie, vide sinon). L'option qui déduit la date d'émission quand la date d'opération est vide est écartée (`[C]`, fausse pour un acompte) : à arbitrer par l'utilisateur.

## Stockage (migrations non destructives)

| Migration | Contenu |
|---|---|
| `0007` | Lot `0007-j3.tsv` : `modele.email.devis.objet`, `modele.email.devis.corps`, `modele.email.facture.objet`, `modele.email.facture.corps`, `modele.relance.objet`, `modele.relance.corps`, `modele.relance.penalites`, `libelle.options`, `alerte.email.facturation_electronique` (texte de FACTURE §9.2). Modèles et libellé en `[C]`. |
| `0008_j3.sql` | `ALTER TABLE ligne ADD COLUMN optionnelle INTEGER NOT NULL DEFAULT 0` ; `ALTER TABLE document ADD COLUMN options_retenues TEXT` ; déclencheur `document_immuable_j3` : `options_retenues` ne change qu'avec le passage `envoye` → `accepte` ; `CREATE TABLE reglage (cle TEXT PRIMARY KEY, donnees TEXT NOT NULL)` (configuration SMTP en JSON, sans secret) ; `CREATE INDEX journal_document ON journal (document_id)`. |

- Le test `lots_de_regles_0003_a_0006_jamais_modifies` est étendu au lot 0007. Test de migration : une base J2 passe en 0008, documents et journal identiques (`verifier_journal`).
- `MIGRATIONS = 8`. Pas de migration pour les variables : elles sont dans le JSON du Mélange.
- **E-mails et relances dans le journal d'audit, sans table dédiée** : événement `envoi` (`document_id`, `{"genre":"document"|"relance","mode":"smtp"|"messagerie","destinataires":[…],"objet":…,"sha256_pdf":…,"penalites":…}`). Le journal est déjà en ajout seul, chaîné et exporté. Le corps du message n'est pas stocké (minimisation RGPD), le mot de passe jamais. `Base::envois(document_id)` et `Base::premiere_relance(document_id)` lisent le journal par `json_extract`.
- `Base::accepter_devis(id, options, horodatage)` : transaction `IMMEDIATE`, `verifier_options` sur le document lu, mise à jour statut + options, journal. `changer_statut(Accepte)` y délègue avec une liste vide. `lire_document` remplit `options_retenues`.
- `Base::factures_echues(jour) -> Vec<ResumeDocument>` : `statut = 'validee'`, genre différent de `avoir`, `date_echeance < jour`, reste dû > 0.
- `Base::reglage::<T>(cle)` / `enregistrer_reglage(cle, &T)`.
- **CSV clients** (`csv_clients.rs`, crate `csv`) :
  - Format : UTF-8 avec BOM, séparateur `;`, en-têtes français : `identifiant;type;nom;siren;num_tva;email;telephone;adresse_electronique;notes`, puis `facturation_adresse;facturation_code_postal;facturation_ville;facturation_pays`, et le même groupe pour `livraison_` et `execution_`. Toutes les données de `Client` sont couvertes : un export réimporté ne perd rien.
  - Lecture : BOM facultatif ; séparateur `;` ou `,` détecté sur l'en-tête ; un fichier qui n'est pas en UTF-8 est décodé en Windows-1252 (export par défaut d'Excel en français, table de 32 caractères) et l'aperçu le signale ; 5 Mo et 10 000 lignes au plus.
  - Injection de formules : à l'export, une cellule qui commence par `= + - @`, une tabulation ou un retour chariot est préfixée de `'` ; à l'import, ce `'` est retiré.
  - `analyser_import(texte) -> ApercuImport { nouveaux: Vec<Client>, doublons: Vec<Doublon { ligne, existant, importe, critere }>, rejets: Vec<Rejet { ligne, message }> }`. Doublon : même identifiant, sinon même SIREN (chiffres seuls), sinon même nom normalisé (minuscules, sans accents, espaces réduits) en l'absence de SIREN. Rejet : nom vide, type inconnu, SIREN qui n'a pas 9 chiffres, etc.
  - `importer(apercu, choix: Vec<ChoixDoublon>)` : `Ignorer` (défaut), `Remplacer` (garde l'identifiant existant) ou `Ajouter`, le tout en une transaction. Rien n'est écrasé sans choix explicite. Les figés gardent leur copie du client.

## Application (`src-tauri`)

| Commande | Rôle |
|---|---|
| `themes()` | Liste `THEMES`. |
| `apercu(document, theme: Option<ReglagesTheme>)` | Paramètre ajouté : aperçu d'un brouillon avec un thème essayé, ignoré pour un document émis (son figé fait foi). |
| `appliquer_melange(document, melange_id, valeurs)` | Valeurs des variables ; erreur d'expression en français. |
| `accepter_devis(id, options)` | Acceptation avec les options retenues. |
| `exporter_clients()` | Écrit `Documents/Ristréo/clients-AAAA-MM-JJ.csv` (même chemin que `exporter_pdf`). |
| `analyser_import_clients(texte)`, `importer_clients(apercu, choix)` | Le fichier est lu par l'interface (`<input type=file>`, `web-sys::File`, déjà activé) : pas de plugin `dialog`. |
| `config_smtp()`, `enregistrer_smtp(config, mot_de_passe: Option<String>)`, `tester_smtp()`, `oublier_smtp()` | Configuration en `reglage`, mot de passe dans le trousseau. |
| `preparer_envoi(id)` | Brouillon `Courriel` modifiable (document ou relance). |
| `envoyer(id, courriel)` | SMTP si configuré, sinon messagerie (`mailto:`). |
| `relances()` | Factures échues avec `Penalites`. `preparer_relance(id)`. |

- **Module `email.rs`** : `envoyer_smtp(transport: &SmtpTransport, config, courriel, pdf) -> Result<(), String>`, avec `lettre`, synchrone, dans `spawn_blocking`, délai de 30 s. Le PDF stocké est joint sous `NUMERO.pdf`. `transport(config, mot_de_passe)` ne construit que `relay` (TLS, 465) ou `starttls_relay` (587) : **jamais de SMTP en clair** en production. Adresses analysées par `lettre::message::Mailbox` (pas d'injection d'en-têtes). Le verrou de la base n'est jamais tenu pendant l'envoi : lecture du PDF, verrou relâché, envoi, puis nouveau verrou pour le journal.
- **Secret** : `keyring::Entry::new(<identifiant de l'app>, "smtp:<utilisateur>@<hote>")`. Le mot de passe passe dans un type `MotDePasse(String)` dont le `Debug` est masqué, jamais dans `tracing`. Trousseau indisponible (Linux sans Secret Service) : message « Le trousseau du système est indisponible : le mot de passe ne peut pas être enregistré. Utilisez « Ouvrir dans ma messagerie ». » Aucun repli vers un fichier ou la base.
- **Messagerie** : `tauri-plugin-opener`, appelé **depuis Rust uniquement** : `open_url("mailto:…?subject=…&body=…")` (encodé en pourcentage, corps tronqué au-delà de 1 800 caractères avec un avertissement, limite de Windows) et `reveal_item_in_dir` sur le PDF exporté. Aucune permission JavaScript ajoutée aux capabilities. Journal : `mode = "messagerie"` (préparé, envoi non confirmable).
- **FACTURE §9.2** : l'écran d'envoi d'une facture B2B affiche la règle `alerte.email.facturation_electronique`.
- **Sauvegarde au démarrage** : `setup` lance `tauri::async_runtime::spawn_blocking`, qui ouvre une **seconde connexion** `Base::ouvrir(chemin)` (la base est en WAL : lecture concurrente sûre) et appelle `sauvegarde_automatique`. La fenêtre n'attend plus, et le `Mutex` de l'état n'est pas tenu pendant la copie. Les échecs sont journalisés par `tracing::warn!`, comme aujourd'hui.

## Interface (`frontend-dev`, écrans validés par `ux-designer`)

Profil → « Apparence des documents » (8 vignettes, couleur, polices, logo, colonnes, aperçu immédiat avec `apercu(…, Some(theme))`) ; dialogue des variables à l'application d'un Mélange, et éditeur de formules dans l'écran Mélanges (erreur affichée sous le champ, à sa position) ; case « Option » par ligne dans l'éditeur de devis ; dialogue d'acceptation avec les options à cocher ; Clients : « Exporter » et « Importer… » (aperçu, doublons, rejets) ; « Envoyer par e-mail » sur un document émis ; écran Relances ; Paramètres → Messagerie (SMTP).

**Couleur d'accent** : préférence locale à l'interface (`localStorage`, clé `ristreo.accent`, comme le thème clair/sombre de `util.rs`), appliquée par la variable CSS `--accent`. Pour chaque thème (clair, sombre), si `contraste(accent, fond) < 3` (composant) ou `contraste(texte sur accent, accent) < 4,5` (texte des boutons), la teinte est éclaircie ou assombrie automatiquement jusqu'au seuil, et l'écran le dit. Jauges `<meter>` en sombre : seulement si la vérification visuelle du J2 le demande.

## Dépendances

Versions vérifiées sur crates.io le 08/12/2026 (`cargo info`) ; résolution essayée dans un projet jetable : ni `openssl-sys` ni `native-tls`.

| Crate | Version | Où | Raison, compatibilité |
|---|---|---|---|
| `lettre` | 0.11.25 (MSRV 1.85) | src-tauri | SMTP. `default-features = false`, `features = ["smtp-transport", "builder", "hostname", "rustls", "aws-lc-rs", "rustls-platform-verifier"]`. Réutilise `rustls` 0.23, `aws-lc-rs` et `rustls-platform-verifier` 0.7, déjà tirés par `reqwest` : certificats du système, sans OpenSSL. Nouvelles petites crates : `email-encoding`, `quoted_printable`, `mime`, `httpdate`, `hostname`, `email_address`. |
| `keyring` | 4.2.0 (MSRV 1.88) | src-tauri | Trousseau. Fonctionnalité par défaut `v1` : Keychain (macOS), Gestionnaire d'identification (Windows), Secret Service via `zbus` (Linux, Rust pur, `crypto-rust`). Nouveau sous-arbre `zbus` 5 (async-io…), de taille moyenne. API 4.x : `keyring::Entry` (enveloppe de `keyring-core`). |
| `csv` | 1.4.0 | stockage | Déjà dans `Cargo.lock` (via `typst-library`) : aucun nouveau code compilé. Gère guillemets et retours à la ligne dans les champs, mieux qu'une écriture manuelle. |
| `tauri-plugin-opener` | 2.7.3 (MSRV 1.90) | src-tauri | `mailto:` et affichage du dossier du PDF. Ligne 2.x : la 3.0.0-alpha vise Tauri 3, à ne pas prendre. |

Test SMTP : **aucune crate**. Un faux serveur de ~50 lignes dans le test (`std::net::TcpListener` sur `127.0.0.1:0`, un fil) répond `220/250/354/221`, annonce `AUTH PLAIN` et capture la session. Le transport de test est construit par `SmtpTransport::builder_dangerous("127.0.0.1").port(p)` : `envoyer_smtp` reçoit le transport, seul `transport()` de production impose TLS. Le test vérifie la pièce jointe, l'objet, les destinataires, et que le mot de passe ne circule que dans la commande `AUTH`.

## Risques

| Risque | Parade |
|---|---|
| Un thème masque une mention (oubli, couleur, coupure) | `pied-legal` commun et obligatoire (XML compris), couleur et taille imposées, blocs insécables, test PDF thème × démonstration, relecture `ux-designer`. |
| Une version future modifie un fichier de thème : l'aperçu d'un ancien document change | Le PDF stocké (empreinte au journal) fait foi, comme pour les documents du J1. L'aperçu d'un émis porte déjà la mention « le PDF exporté fait foi ». |
| Le trousseau est absent sous Linux (pas de GNOME Keyring ni KWallet) | Message clair et repli sur la messagerie ; jamais de stockage en clair. |
| L'envoi réussit mais l'application s'arrête avant le journal | Fenêtre de quelques millisecondes : envoi non journalisé, accepté et signalé. Le journal n'est jamais écrit avant l'envoi (il affirmerait un envoi non fait). |
| Expression piégée (longueur, imbrication, dépassement) | Limites de 200 caractères et 20 niveaux, `checked_*`. |
| CSV : injection de formules, fichier énorme, encodage d'Excel | Préfixe `'`, 5 Mo et 10 000 lignes au plus, repli Windows-1252. |
| `mailto:` trop long (Windows) | Corps tronqué avec avertissement ; SMTP conseillé. |
| Sauvegarde concurrente d'une restauration | WAL et `busy_timeout` de 10 s ; la restauration passe par `Connection::restore` (J2). |
| Pénalités : pas de taux pour 2027 dans les règles | `montant = None` et renvoi vers Règles, conformément au tableau « Décisions ». |
| Validation de 80 PDF par Mustang : lenteur | Acceptée (exécution manuelle du script, pas dans `cargo test`). |

## Éléments `[C]` (rendus configurables ou signalés)

Présentation des options et `libelle.options` ; acompte D-52 hors options, mais options retenues dans l'acompte facturé ; modèles d'e-mail et de relance (règles 0007) ; point de départ des pénalités (lendemain de l'échéance) ; mise en demeure d'un particulier assimilée à la première relance ; calcul par période de taux et arrondi unique ; seuil de contraste du thème (4,5:1, choix d'accessibilité et non règle légale) ; colonnes masquables (unité, description, n° de ligne). Hérités : arrondi commercial, « fin de mois ».

## Tests (identifiants)

- Domaine : `expression_priorites_et_parentheses`, `expression_decimal_0_1_plus_0_2_egal_0_3`, `expression_division_par_zero_refusee`, `expression_variable_inconnue_refusee`, `expression_trop_imbriquee_refusee`, `melange_a_variables_quantite_arrondie_a_2_decimales`, `melange_a_variables_inchange_apres_modification_du_document`, `melange_erreur_sans_application_partielle` ; `d52_acompte_du_devis_calcule_hors_options`, `options_hors_total_du_devis_sous_total_a_part`, `dev9_options_retenues_seules_facturees_au_total`, `options_non_retenues_exclues_de_l_acompte_de_la_situation_et_du_solde`, `f07_facture_avec_ligne_optionnelle_bloquee` ; `fac3_penalites_veille_et_jour_du_changement_de_taux` (31/12/2026 et 01/01/2027, avec une règle de test pour 2027), `fac3_penalites_sans_taux_pour_la_periode_montant_absent`, `f53_indemnite_40_absente_pour_particulier`, `fac3_particulier_interets_depuis_la_premiere_relance`, `factures_echues_hors_payees_et_annulees_par_avoir` ; `theme_couleur_contraste_insuffisant_refusee`.
- Documents : `f_mentions_aucun_theme_ne_masque_une_mention` (8 × 10), `chaque_theme_du_domaine_a_son_fichier`, `f03_date_d_operation_ecrite_en_bt72`, `facturx_xml_joint_avec_chaque_theme`.
- Stockage : `migration_0008_non_destructive_depuis_une_base_j2`, `lots_de_regles_0003_a_0007_jamais_modifies`, `dev9_options_retenues_immuables_apres_acceptation`, `dev9_options_invalides_refusees_sans_changer_le_statut`, `csv_export_puis_reimport_sans_perte_ni_doublon`, `csv_lignes_invalides_rapportees`, `csv_doublon_non_ecrase_sans_confirmation`, `csv_cellule_formule_neutralisee_et_restituee`, `csv_windows_1252_decode`.
- Application : `document_emis_garde_son_theme` (aperçu SVG et PDF identiques après un changement de thème), `envoi_smtp_contre_serveur_local`, `f10_envoi_journalise_sans_corps_ni_mot_de_passe`, `mot_de_passe_absent_de_la_base_et_du_journal` (octets du fichier SQLite et entrées du journal parcourus), `transport_de_production_toujours_chiffre`, `mailto_encode_et_tronque`.

## Commits (un par tâche de `J3.md`)

1. `docs(jalons): plan d'architecture du J3` (+ `docs(decisions): ADR 0003 thèmes de document`, `docs(decisions): ADR 0004 envoi d'e-mail et secret SMTP`).
2. `feat(domaine): évaluateur d'expressions, Mélanges à variables et lignes optionnelles`.
3. `feat(domaine): factures échues, pénalités indicatives et modèles de relance` (avec le lot `regles/0007-j3.tsv` et la migration 0007 qui l'insère, comme au J2).
4. `feat(documents): huit thèmes, fonction commune des mentions et test « aucune mention masquée »`, puis `feat(documents): démonstrations Factur-X par thème`.
5. `feat(stockage): migration 0008, options retenues, réglages et import/export CSV des clients`.
6. `build(app): lettre, keyring, tauri-plugin-opener`, `feat(app): thèmes, CSV, acceptation avec options, envoi d'e-mail et relances`, `fix(app): sauvegarde automatique hors du fil de lancement`.
7. `feat(ui): …` : un commit par écran (apparence, variables, options, CSV, envoi et relances, messagerie, accent).
8. `test(…)` / `fix(…)` après les relectures `code-reviewer` et `test-engineer`.
9. `docs: statuts du J3 dans le README et CLAUDE.md`.
10. `docs(jalons): rédaction du J4`.

## Points ouverts et ADR à rédiger

| Sujet | Proposition appliquée par défaut |
|---|---|
| Thème par document (au lieu du profil) | Non au J3 : un thème par entreprise, figé via `vendeur`. Ajout possible plus tard (`Document::theme: Option<…>`) sans migration. |
| Date de livraison déduite de la date d'émission | Non (`[C]`) : écrite seulement si saisie. |
| Arrondi des quantités calculées | 2 décimales fixes. |
| Calcul des pénalités : taux par période ou taux imprimé sur la facture | Par période (règles datées) ; l'utilisateur peut trancher pour le taux figé. |
| Envoi d'e-mail : table dédiée | Non : le journal d'audit suffit (ajout seul, chaîné, exporté). |
| ADR 0003 (thèmes : `commun.typ` obligatoire, thème figé dans `vendeur`, test par extraction `lopdf`) et ADR 0004 (`lettre` + `keyring`, aucun secret en base, TLS obligatoire, journal des envois) | À rédiger avec le commit de la tâche 1. Non écrits ici : la consigne limitait les modifications à ce fichier. |
