# J1 — Plan d'architecture

Tâche 1 de `J1.md`. Relu par l'agent `rust-architect` : remarques et suites dans la dernière section.

## Principes

- Le domaine décide de tout ce qui est légal (mentions, contrôles, totaux, figement) ; le stockage garantit numérotation, immuabilité et journal ; `documents` met en page sans logique ; `src-tauri` orchestre ; l'interface n'appelle que des commandes.
- **Aucun texte de mention en dur** : chaque mention est un gabarit de la table `regle` (clé `mention.<id>`), avec des variables `{nom}` remplies par le domaine. Les taux, montants (40 €), délais et dates d'entrée en vigueur sont aussi des règles.
- Le modèle minimal du J0 (`Facture`, `Partie`, `Exoneration`, `Mention`) est **remplacé** : `Partie` disparaît au profit de `Entreprise` et `Client` ; `Mention` est étendu ; `Exoneration` est conservé (résolu depuis les règles) ; `Facture` devient `Document` + `DocumentFige`. `cii.rs` et l'exemple `facturx_demo` passent au nouveau modèle.

## Domaine (`ristreo-domaine`)

| Module | Contenu |
|---|---|
| `entreprise` | `Entreprise` (profil, FACTURE §15), `FormeJuridique`, `RegimeTva` + historique `PeriodeRegime { regime, depuis }`, `Taille`, `Assurance`, `Mediateur`, `ChampPersonnalise` ; `regime_au(date)`, `denomination_affichee(regles)` (F-11) |
| `client` | `Client`, `TypeClient` (pro, particulier, public, association), `AdresseClient { usage, adresse }` |
| `article` | `Article` (Carte), `Unite { libelle, code_un }`, `CategorieTravaux` (main-d'œuvre / fournitures, D-44) |
| `ligne` | `Ligne` (remplace celle du J0) : `genre` (article, section, texte), désignation, description, quantité, unité + code UN/ECE, PU HT, taux, nature, remise %, catégorie travaux, garantie de conformité |
| `totaux` | `calculer_totaux(lignes, remise_globale, sans_tva)` : remises de ligne, remise globale (pourcentage ou montant) ventilée au prorata des bases, TVA par taux sur la base, arrondi demi éloigné de zéro (stratégie documentée, `[C]`) |
| `regle` | `Regle { cle, valide_du, valide_au, valeur, source }`, `Source` (`V`, `C`, `Utilisateur`), `Regles` : `valeur(cle, date)` = ligne valide à la date au `valide_du` le plus récent, à égalité la dernière ajoutée (une règle utilisateur remplace sans modifier) ; `gabarit(cle, date, variables)` ; `Regles::initiales()` lit le lot `regles/0002-initiales.tsv` (embarqué par `include_str!`, pas d'I/O) |
| `document` | `Document` (brouillon de devis ou de facture), `TypeDocument`, `Statut`, `Acompte { pourcentage, qualification }` (D-52 : qualification obligatoire par le type), `MotifTva` (autoliquidation, sous-traitance BTP, livraison UE, export, services UE / hors UE ; la franchise est déduite du profil), `Remise` ; échéance, validité, statut affiché (« expiré » calculé), devis → facture, nouvelle version |
| `melange` | `Melange` ; `appliquer(&Melange, &mut Document)` = copie |
| `mentions` | `Mention { id, code, texte, source }` (J0 étendu) ; `mentions(entreprise, client, document, regles) -> Result<Vec<Mention>, Error>` |
| `controles` | `Anomalie { id, message }` ; `controler(entreprise, client, document, regles) -> Vec<Anomalie>` (DEVIS §10 ou FACTURE §17 selon le type) |
| `fige` | `DocumentFige { document, vendeur, client, totaux, mentions, exoneration, date_echeance, … }` ; `preparer(entreprise, document, regles, numero)` (sert à l'aperçu et au figement) |
| `Error` | `thiserror` : règle manquante à une date, gabarit invalide, document incomplet |

## Stockage (`ristreo-stockage`, nouveau)

Dépend de `domaine`, `rusqlite` (`bundled`), `serde_json`, `sha2`, `uuid`, `thiserror`. `Base::ouvrir(chemin)` applique les migrations (`PRAGMA user_version`), WAL, `busy_timeout`.

Schéma initial (`0001`) :

| Table | Colonnes principales |
|---|---|
| `entreprise` | `id = 1`, `donnees` (JSON du profil), `logo` (BLOB) |
| `client` | `id` (UUID v7), `nom`, `siren`, `ville`, `donnees` (JSON) — colonnes dupliquées pour la recherche |
| `unite` | `libelle` (PK), `code_un` |
| `article` | `id`, `designation`, `donnees` (JSON) |
| `melange` | `id`, `nom`, `donnees` (JSON) |
| `regle` | `id` (ordre d'ajout), `cle`, `valide_du`, `valide_au`, `valeur`, `source`, `lot` |
| `serie` | `code` (PK : `F`, `A`, `D`, ou `F2027` si une série par année), `prochain`, `premier_fixe`, `derniere_date` |
| `document` | `id`, `type`, `statut`, `numero` (UNIQUE), `client_id`, `date_emission`, `total_ht`, `total_ttc`, `entete` (JSON des champs d'en-tête du brouillon), `devis_origine_id`, `version_de_id`, `fige` (JSON), `pdf` (BLOB), `empreinte` |
| `ligne` | `document_id`, `position`, colonnes de `Ligne` (montants en TEXT) |
| `journal` | `id`, `horodatage`, `evenement`, `document_id`, `donnees`, `empreinte`, `empreinte_precedente` |

Migration `0002` : insère le lot de règles initiales du domaine et les unités (avec codes UN/ECE).

Garde-fous dans la base (en plus du code) : déclencheurs qui refusent toute modification ou suppression d'un document non brouillon (seuls les changements de statut autorisés passent), des lignes d'un document non brouillon, et toute modification ou suppression dans `journal` et `regle`.

Validation (`valider(id, horodatage, produire)`) : transaction `BEGIN IMMEDIATE` ; lecture de la série ; refus si la date d'émission est antérieure à `derniere_date` ; numéro = `{code}{année}-{n:06}` ; appel de `produire(numero)` (fourni par l'application : figement du domaine + PDF) ; écriture du figé, du PDF, du statut ; entrée de journal chaînée (SHA-256 de l'empreinte précédente et du contenu) ; commit. Toute erreur annule tout : aucun numéro consommé.

Premier numéro : réglable une seule fois par série, tant qu'aucun numéro n'est attribué.

## Documents (`ristreo-documents`)

- `rendre_pdf(&DocumentFige, logo) -> PDF/A-3b` sans pièce jointe (J1) ; `generer_facturx(&DocumentFige, logo)` garde la pièce jointe et le XMP (J2).
- `rendre_apercu(&DocumentFige, logo) -> Vec<String>` : pages en SVG (`typst-svg`, à signaler) pour l'aperçu en direct ; WebKitGTK n'affiche pas les PDF dans une `iframe`.
- Gabarit `sobre.typ` : devis et facture, bloc d'acceptation, formulaire de rétractation, colonnes TTC (particulier), mentions dans l'ordre reçu. Aucun texte légal dans le gabarit.
- `cii.rs` : passe au nouveau modèle ; le code d'unité vient de la ligne (table provisoire supprimée).

## Application (`src-tauri`)

État : `Mutex<Base>` ouvert dans `app_data_dir()/ristreo.sqlite3`. Commandes (types du domaine en entrée et sortie, erreurs converties en messages français) :

| Groupe | Commandes |
|---|---|
| Profil | `lire_entreprise`, `enregistrer_entreprise`, `enregistrer_logo`, `rechercher_entreprise(siren_ou_siret)` (API Recherche d'entreprises, `reqwest`) |
| Clients | `chercher_clients(q)`, `lire_client`, `enregistrer_client`, `documents_du_client` |
| Carte | `articles`, `chercher_articles(q)`, `enregistrer_article`, `supprimer_article`, `unites`, `ajouter_unite` |
| Mélanges | `melanges`, `enregistrer_melange`, `supprimer_melange`, `appliquer_melange(document, melange_id)`, `melange_depuis_document` |
| Documents | `nouveau_document(type)`, `lire_document`, `documents(filtre)`, `enregistrer_brouillon`, `controler_document`, `apercu`, `valider_facture`, `envoyer_devis`, `changer_statut`, `dupliquer`, `nouvelle_version`, `facturer_devis`, `exporter_pdf` (dossier Documents/Ristréo) |
| Règles | `regles`, `ajouter_regle`, `series`, `definir_premier_numero` |

## Interface (`ristreo-ui`)

Écrans dans l'ordre de J1 : assistant de premier lancement, clients, Carte, éditeur avec aperçu, palette Ctrl+K, Mélanges, Règles, paramètres d'interface. Navigation latérale, tout au clavier.

## Dépendances nouvelles

`rusqlite` 0.43 (`bundled`), `sha2` 0.11, `uuid` 1 (`v7`, `serde`), `serde_json` (stockage, application), `reqwest` 0.13 (`json`, `rustls`), `tracing` 0.1, `typst-svg` 0.15.1, `web-sys`/`js-sys` (fonctionnalités `File`, déjà dans l'arbre via Leptos).

## Remarques de `rust-architect` et suites données

| Remarque | Suite |
|---|---|
| Le déclencheur de statut laissait passer `validee → brouillon` | Liste fermée de transitions dans le déclencheur : `envoye→accepte`, `envoye→refuse`, `validee→payee` ; `numero`, `fige`, `pdf`, `empreinte`, `date_emission`, `type` non modifiables une fois le document sorti du brouillon |
| Client figé absent ; `mentions()` et `controler()` sans client | `DocumentFige.client` ; `&Client` en paramètre des deux fonctions |
| Journal : risque de double suite | Toute écriture du journal dans une transaction `BEGIN IMMEDIATE` ; `UNIQUE(empreinte_precedente)` ; empreinte calculée sur les octets stockés (JSON figé tel qu'écrit + SHA-256 du PDF) |
| Devis envoyé : même chemin que la facture | `envoyer_devis` passe par `valider` sur la série `D` (numéro, figement, PDF, journal) |
| Domaine compilé en wasm | `uuid` avec `serde` seulement (pas `v7`) dans le domaine ; identifiants générés par le stockage ; `thiserror` ajouté au domaine |
| Verrou de la base pendant un rendu ou un appel réseau | La base n'est verrouillée que le temps des lectures/écritures ; aperçu et `reqwest` hors verrou ; aperçu espacé pendant la saisie (délai côté interface) |
| En-tête JSON | Accepté ; colonnes pour `statut`, `client_id`, `date_emission`, `date_echeance`, `date_validite` ; après validation, le JSON figé fait foi. **Écart** avec « Décisions » de J1.md, noté au compte rendu |
| Lot TSV des règles | Un test fige le SHA-256 du fichier ; à l'exécution, règles lues en base seulement ; variable de gabarit inconnue = erreur (au chargement et à `ajouter_regle`) |
| `produire(numero)` dans la transaction | Reçoit le brouillon et les règles lus dans la transaction, refait les contrôles bloquants, ne touche pas à `Base` ; test de concurrence sur deux connexions au même fichier |
| Aperçu SVG | Affiché par `<img src="data:image/svg+xml;base64,…">`, jamais par `innerHTML` ; logos PNG ou JPEG seulement |
