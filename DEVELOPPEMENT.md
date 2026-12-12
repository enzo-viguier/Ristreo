<p align="center">
  <img src="assets/ristreo-logos/1-horizontal/ristreo-horizontal-principal-avec-slogan-transparent.svg" alt="Ristréo — Devis et factures, serrés et prêts" width="420">
</p>

# Ristréo — documentation pour les développeurs

> Vous voulez seulement utiliser Ristréo ? Lisez plutôt le [README](README.md). English: [DEVELOPMENT.md](DEVELOPMENT.md).

Ristréo est une application de bureau (Windows, macOS, Linux) pour établir des devis et des factures conformes au droit français. Elle s'adresse aux entreprises et micro-entreprises. Elle fonctionne hors ligne, sans compte, et garde les données sur votre ordinateur.

> **État du projet : J7 livré (moins d'informations : règles à renouveler en une ligne et filtrées selon le profil, barre latérale réduite, e-reporting affiché à sa date, Paramètres réordonnés), version 0.4.0 préparée en local, non publiée ([compte rendu J7](docs/jalons/J7-compte-rendu.md)). J6 : statut « Envoyé » réel, forme juridique fiable, notes de version ([compte rendu J6](docs/jalons/J6-compte-rendu.md)), publié en 0.3.0. J5 : mises à jour depuis l'application.** Versions publiées dans les [Releases GitHub](https://github.com/enzo-viguier/Ristreo/releases) ([publier une version](docs/publier-une-version.md), [compte rendu J5](docs/jalons/J5-compte-rendu.md)). Taux du 1er semestre 2027 pas encore publiés au 11/12/2026 : ils viendront par une prochaine version corrective. Améliorations relevées sur la 0.2.0 : [`docs/ameliorations.md`](docs/ameliorations.md). J4 : Interface abstraite vers une plateforme agréée, avec une plateforme **simulée** seulement (aucune plateforme réelle raccordée) : dépôt des factures B2B, statuts du cycle de vie, encaissements, e-reporting, annuaire, factures fournisseurs reçues ([compte rendu J4](docs/jalons/J4-compte-rendu.md), [J3](docs/jalons/J3-compte-rendu.md), [J2](docs/jalons/J2-compte-rendu.md), [J1](docs/jalons/J1-compte-rendu.md)). Les règles ne sont pas validées par un professionnel : voir l'avertissement juridique.

## Priorités

Dans cet ordre, en cas de conflit :

1. **Conformité** aux règles de [`docs/rules/DEVIS.md`](docs/rules/DEVIS.md) et [`docs/rules/FACTURE.md`](docs/rules/FACTURE.md).
2. **Rapidité** : un devis courant pour un client existant en moins d'une minute.
3. **Prise en main sans formation.**
4. **Design moderne et personnalisable.**

## Fonctionnalités

Statuts : **prévu** · **en cours** · **fait**. Le jalon indique la livraison visée (voir [Feuille de route](#feuille-de-route)).

### Entreprise

| Fonctionnalité | Jalon | Statut |
|---|---|---|
| Assistant de premier lancement : forme juridique, régime de TVA, SIRET, adresse, logo, IBAN, assurance, médiateur | J1 | en cours (livré, à vérifier dans l'application) |
| Pré-remplissage par l'API publique Recherche d'entreprises, saisie manuelle possible | J1 | fait |
| Mentions obligatoires déduites du profil ; champs facultatifs activables ; champs personnalisés | J1 | fait |
| Suivi des seuils de franchise en base, avec alerte | J2 | fait (jauges sur l'écran Documents, blocage au seuil majoré ; seuils 2027 à saisir dès publication) |

### Fichier clients

| Fonctionnalité | Jalon | Statut |
|---|---|---|
| Professionnels, particuliers, secteur public, associations ; SIREN, n° TVA, adresses multiples, notes | J1 | fait |
| Recherche instantanée, historique des documents | J1 | fait |
| Création d'un client sans quitter le devis en cours | J1 | en cours (livré, à vérifier dans l'application) |
| Import et export CSV | J3 | en cours (livré et testé, écrans à vérifier dans l'application) |

### La Carte (catalogue)

| Fonctionnalité | Jalon | Statut |
|---|---|---|
| Articles et prestations : désignation, unité, prix, TVA, nature (bien ou service) | J1 | fait |

### Les Mélanges (lots réutilisables)

Un Mélange regroupe des lignes, sections, textes, conditions, acompte et durée de validité. Appliqué à un devis ou une facture, il en **copie** le contenu : modifier le document ne modifie jamais le Mélange.

| Fonctionnalité | Jalon | Statut |
|---|---|---|
| Créer et appliquer un Mélange ; en cumuler plusieurs | J1 | fait |
| Enregistrer un devis existant comme Mélange | J1 | fait |
| Variables (ex. surface saisie, quantités calculées) | J3 | en cours (livré et testé, écrans à vérifier dans l'application) |

### Rapidité

| Fonctionnalité | Jalon | Statut |
|---|---|---|
| Saisie des lignes entièrement au clavier, autocomplétion depuis la Carte | J1 | en cours (livré, à vérifier dans l'application) |
| Sauvegarde automatique des brouillons | J1 | en cours (livré, à vérifier dans l'application) |
| Dupliquer un document | J1 | fait |
| Palette de commandes (Ctrl+K / Cmd+K) | J1 | en cours (livré, à vérifier dans l'application) |
| Aperçu PDF en direct | J1 | fait (rendu SVG du PDF, une image par page) |
| Devis accepté → facture totale | J1 | fait |
| Devis → facture d'acompte, de situation ou de solde en un clic | J2 | fait (menu « Facturer… » d'un devis accepté) |
| Avenant à un devis accepté | J2 | fait |
| Conditions habituelles des devis (délai, paiement, acompte, conditions) réglées dans le profil, modifiables devis par devis | — | fait |
| Options facultatives dans un devis | J3 | en cours (livré et testé, écrans à vérifier dans l'application) |

### Documents

| Fonctionnalité | Jalon | Statut |
|---|---|---|
| PDF des devis et factures | J1 | fait (PDF/A-3b validé par veraPDF) |
| Factures Factur-X (PDF/A-3 + XML CII, EN 16931) | J2 | fait (validées par veraPDF et Mustang ; XML stocké à l'émission) |
| Avoirs, suivi des statuts | J2 | fait (série A, « annulée par avoir », reste dû) |
| Au moins 8 thèmes (sobre, moderne, artisan, créatif, compact, élégant…) ; couleur, police, position du logo, colonnes ; aperçu immédiat | J3 | en cours (livré et testé, écrans à vérifier dans l'application) |
| Un thème ne peut jamais masquer une mention obligatoire | J3 | fait (test automatique : 8 thèmes × réglages extrêmes × 10 documents) |
| Envoi par e-mail, relances | J3 | en cours (livré et testé, écrans à vérifier dans l'application) |
| Devis « Validé — à envoyer » jusqu'au premier envoi noté au journal (e-mail, messagerie, « Marquer comme envoyé ») | J6 | fait (tests stockage et interface) |
| Forme juridique pré-remplie depuis la nomenclature INSEE ; à choisir si elle n'est pas sûre | J6 | fait (tests ; rendu à vérifier dans l'application) |
| Notes de version tirées de `NOUVEAUTES.md`, publication bloquée sans section | J6 | fait (script testé, workflow vérifié par actionlint) |

### Interface

| Fonctionnalité | Jalon | Statut |
|---|---|---|
| Thèmes clair, sombre et système | J1 | en cours (livré, à vérifier dans l'application) |
| Couleur d'accent et densité réglables | J3 | en cours (livré, à vérifier dans l'application) |
| Accessibilité : clavier, contrastes, taille du texte | J1 | en cours (livré, à vérifier dans l'application) |

### Données

| Fonctionnalité | Jalon | Statut |
|---|---|---|
| Local d'abord : tout fonctionne hors ligne, sans compte | J1 | fait |
| Sauvegarde, restauration, export complet | J2 | fait (sauvegarde automatique quotidienne, restauration contrôlée, export en dossier) |
| Mise à jour depuis l'application (« Mise à jour disponible », « Installer »), valeurs légales comprises, sans perte de configuration | J5 | fait sous Linux (mise à jour réelle 0.2.0 → 0.2.1 depuis la Release GitHub, données conservées ; Windows et macOS à vérifier, [ADR 0007](docs/decisions/0007-mises-a-jour.md)) |
| Raccordement à une plateforme agréée (PA), derrière une interface abstraite | J4 | en cours (interface, file d'envoi et plateforme simulée faites et testées ; plateforme réelle à raccorder) |
| Statuts du cycle de vie et encaissements par taux de TVA | J4 | fait (avec la plateforme simulée ; liste des statuts `[C]`) |
| E-reporting des transactions et des paiements | J4 | fait (calcul et transmission simulée ; format DGFiP à fournir) |
| Annuaire et réception des factures fournisseurs | J4 | fait (avec la plateforme simulée) |

### Hors périmètre de la v1

- Secteurs à modèle réglementaire : santé, chirurgie esthétique, optique, audioprothèse, funéraire, dentaire (DEVIS.md §2 et §11).
- Enregistrement d'encaissements de particuliers : l'application de l'art. 286 du CGI (logiciel de caisse) n'est pas tranchée (FACTURE.md §10). Le statut « payée » d'une facture reste suivi.
- TVA réduite sur travaux dans un logement (10 % / 5,5 %) : désactivée tant que le texte exact du BOI-LETTRE-000280 n'est pas intégré (DEVIS.md §5).
- Ristréo **n'est pas** une plateforme agréée de facturation électronique.

## Pile technique

| Brique | Choix | Version stable (crates.io, 08/12/2026) | Pourquoi |
|---|---|---|---|
| Langage | Rust, édition 2024 | 1.97 | Fiabilité, un seul langage du stockage à l'interface |
| Application de bureau | [Tauri 2](https://v2.tauri.app/) | `tauri` 2.13.0 | Binaire léger (WebView du système), multi-OS, empaquetage et mises à jour intégrés |
| Interface | [Leptos](https://leptos.dev/) (rendu client, WebAssembly), servi par [Trunk](https://trunkrs.dev/) | `leptos` 0.8.23, `trunk` 0.22.2 | Les types du domaine sont partagés avec l'interface, sans duplication en TypeScript |
| Base de données | SQLite via `rusqlite` (SQLite embarqué, `bundled`) | `rusqlite` 0.43.0 | Local d'abord, un seul fichier à sauvegarder, transactions pour la numérotation |
| PDF | [Typst](https://typst.app/) embarqué (`typst`, `typst-pdf`) | 0.15.1 | Mise en page déclarative pour les thèmes, export PDF/A et pièces jointes PDF (depuis 0.14) |
| Factur-X | `quick-xml` (XML CII), `lopdf` (métadonnées XMP Factur-X que Typst n'écrit pas, [ADR 0001](docs/decisions/0001-facturx-avec-typst.md)) | 0.42.0, 0.48.0 | XML échappé correctement ; post-traitement minimal du PDF/A-3 |
| Montants | `rust_decimal` | 1.43.0 | Calcul décimal exact, jamais de flottant |
| Erreurs | `thiserror` | 2.0.21 | Erreurs typées dans les bibliothèques |

Les versions seront figées dans `Cargo.lock` à la création du workspace. Leptos 0.9 est en version candidate : on reste sur 0.8 tant que 0.9 n'est pas stable.

**Risques identifiés**

1. **Factur-X réellement valide avec Typst** (risque n° 1, **levé au J0** : go avec post-traitement `lopdf`, ADR 0001) : PDF/A-3 conforme, XML CII joint avec la bonne relation (`AFRelationship`), métadonnées XMP Factur-X, et validation EN 16931 par un outil externe. Si Typst ne suffit pas, un post-traitement du PDF sera nécessaire.
2. **Composants Leptos** : peu de composants prêts à l'emploi. La palette de commandes, la grille de saisie au clavier et l'aperçu PDF seront développés sur mesure.
3. **Polices** : Fraunces et DM Sans (licence SIL OFL) doivent être embarquées dans l'interface **et** dans les PDF (exigence PDF/A).

## Prérequis

> Vérifiés sur Linux (Ubuntu 24.04) au J0. macOS et Windows : non testés.

Tous systèmes :

- Rust stable ≥ 1.97 via [rustup](https://rustup.rs/), puis `rustup target add wasm32-unknown-unknown`
- `cargo install trunk --locked` (0.22.2) et `cargo install tauri-cli --version "^2" --locked`
- Pour valider les factures Factur-X : Java 17+, puis veraPDF et Mustang dans `outils/` (voir l'en-tête de `scripts/valider-facturx.sh`)

| OS | Dépendances système |
|---|---|
| Linux (Debian/Ubuntu) | `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` |
| macOS | Xcode ou `xcode-select --install` |
| Windows | Microsoft C++ Build Tools (« Développement Desktop en C++ ») ; WebView2 (déjà présent sur Windows 10 récent et 11) |

## Commandes

Vérifiées au J1 sur Linux :

```sh
cargo tauri dev                                         # lancer l'application en développement (Trunk sur le port 1430)
cargo test --workspace                                  # tests
cargo fmt --all -- --check                              # format
cargo clippy --workspace --all-targets -- -D warnings   # lint
cargo tauri build --bundles deb                         # paquet .deb (sans --bundles : tous les formats de l'OS, AppImage compris)
scripts/version.sh X.Y.Z                                # nouvelle version (Cargo.toml du workspace, seule source)
scripts/notes-de-version.sh [--exiger] [vX.Y.Z]         # notes : section de NOUVEAUTES.md et nouvelles valeurs légales (--exiger : échoue sans section)
cargo run -p ristreo-documents --example facturx_demo   # trois factures Factur-X de démonstration dans target/facturx/
cargo run -p ristreo-documents --example demo           # factures, acompte, solde, avoir (Factur-X) et devis (PDF/A-3b) dans target/demo/
cargo run -p ristreo-stockage --example base_demo -- <base.sqlite3>   # profil, client, Carte de 20 articles, un Mélange
scripts/valider-facturx.sh                              # validation PDF/A-3 (veraPDF) et Factur-X (Mustang)
scripts/valider-facturx.sh --pdfa-seul                  # validation PDF/A-3 seule
```

Publier une version (tag, Release en brouillon, taux semestriels, clés de signature) : [`docs/publier-une-version.md`](docs/publier-une-version.md).

## Arborescence

```
.
├── Cargo.toml                    workspace
├── crates/
│   ├── ristreo-domaine/          règles pures, sans I/O : calculs, mentions, contrôles, règles datées
│   ├── ristreo-stockage/         SQLite : migrations, numérotation, journal d'audit chaîné
│   ├── ristreo-documents/        XML CII, Typst → PDF/A-3, assemblage Factur-X, thèmes
│   └── ristreo-ui/               interface Leptos (WebAssembly), servie par Trunk
├── src-tauri/                    application Tauri : commandes, câblage, icônes
├── scripts/                      valider-facturx.sh, version.sh, notes-de-version.sh
├── .github/workflows/            verifier.yml (chaque envoi), publier.yml (tag vX.Y.Z → Release en brouillon)
├── assets/
│   ├── ristreo-logos/            logos officiels (ne pas redessiner)
│   └── polices/                  Fraunces, DM Sans (OFL, TTF statiques)
├── outils/                       validateurs téléchargés (ignoré par Git)
└── docs/                         rules/ (règles métier), jalons/, decisions/ (ADR)
```

Icônes de l'application : générées depuis [`assets/ristreo-logos/4-icone-application/ristreo-icone-arrondie.svg`](assets/ristreo-logos/4-icone-application/ristreo-icone-arrondie.svg) (et `ristreo-icone-carree.svg` pour les plateformes qui arrondissent elles-mêmes).

## Identité visuelle

| | |
|---|---|
| Couleurs | espresso `#3B2116`, caramel `#C8692D`, crème `#F7F0E6` |
| Polices | Fraunces (titres), DM Sans (texte), embarquées |
| Logos | [`assets/ristreo-logos/`](assets/ristreo-logos/) : horizontal, vertical, symbole, icône, web ; versions principal, sombre, mono, blanc |

<p>
  <img src="assets/ristreo-logos/3-symbole/ristreo-symbole-principal.svg" alt="Symbole Ristréo" width="64">
</p>

## Feuille de route

Chaque jalon est livrable et testable. Détail : [`docs/jalons/J0.md`](docs/jalons/J0.md), [`docs/jalons/J1.md`](docs/jalons/J1.md), [`docs/jalons/J2.md`](docs/jalons/J2.md), [`docs/jalons/J3.md`](docs/jalons/J3.md), [`docs/jalons/J4.md`](docs/jalons/J4.md), [`docs/jalons/J5.md`](docs/jalons/J5.md). De J1 à J5, chaque jalon a rédigé le suivant. J6 à J9 viennent de la revue de la 0.2.0 ([`docs/ameliorations.md`](docs/ameliorations.md)) et sont rédigés d'avance ([J6](docs/jalons/J6.md), [J7](docs/jalons/J7.md), [J8](docs/jalons/J8.md), [J9](docs/jalons/J9.md)) : chacun se termine en relisant et ajustant le suivant ; J9 n'en rédige pas.

| Jalon | Contenu | Critère de fin |
|---|---|---|
| **J0 — Prototype Factur-X** (fait) | Workspace, crate domaine minimale, trois factures en dur → PDF/A-3 + XML CII via Typst, coquille Tauri + Leptos | Fait : les 3 fichiers passent veraPDF et Mustang ([compte rendu](docs/jalons/J0-compte-rendu.md)) |
| **J1 — Devis et factures PDF conformes** (fait) | Assistant entreprise, clients, Carte, Mélanges simples, saisie au clavier, palette, numérotation, validation immuable, journal d'audit, contrôles bloquants (DEVIS §10, FACTURE §17) | Fait : cas de FACTURE §18 du périmètre au vert ; chronométrage du devis à faire par l'utilisateur ([compte rendu](docs/jalons/J1-compte-rendu.md)) |
| **J2 — Facturation électronique** (fait) | Factur-X en production, acompte / situation / solde, avoirs, avenants, statuts, seuils de franchise, sauvegarde et export | Fait : factures de démonstration en Factur-X validées par veraPDF et Mustang ; parcours acompte → solde → avoir à chronométrer par l'utilisateur ([compte rendu](docs/jalons/J2-compte-rendu.md)) |
| **J3 — Confort** | 8 thèmes de document, Mélanges à variables, options de devis, CSV, e-mail, relances, personnalisation de l'interface | Thèmes vérifiés : aucune mention obligatoire masquée |
| **J4 — Plateforme agréée** | Raccordement à une PA derrière une interface abstraite, statuts du cycle de vie, e-reporting | Avant l'échéance du 01/09/2027 pour les PME et micro-entreprises |
| **J5 — Mises à jour** (livré ; taux 2027 et mise à jour réelle en attente, [compte rendu](docs/jalons/J5-compte-rendu.md)) | Mise à jour depuis l'application (Releases GitHub, ADR 0007), copie de la base avant migration, chaîne de publication, taux semestriels du 01/01/2027 | Mise à jour 0.2.0 → 0.2.1 installée depuis l'application sans perte de configuration (vérifié sous Linux le 11/12/2026) |
| **J6 — Stabilité et vérité** (livré, [compte rendu](docs/jalons/J6-compte-rendu.md)) | Statut « Envoyé » seulement après un envoi, forme juridique pré-remplie fiable, envoi sans messagerie honnête, dialogues au clavier, notes de version lisibles | Aucun devis affiché « Envoyé » sans envoi au journal ; forme inconnue jamais remplacée par une valeur par défaut |
| **J7 — Moins d'informations** (livré, [compte rendu](docs/jalons/J7-compte-rendu.md)) | Bandeau des règles en une ligne et filtré selon le profil, navigation réduite, e-reporting masqué avant l'obligation, Paramètres réordonnés | Seuils de franchise masqués pour une entreprise au réel ; tous les écrans accessibles par la palette |
| **J8 — Saisie plus simple** (prévu) | Éditeur (colonnes, aperçu repliable, bouton principal et menu, erreurs sous les champs), Carte en liste avec panneau, Mélanges et fiches allégés, dates en saisie libre | Devis courant au clavier pas plus long qu'avant le jalon |
| **J9 — Premiers pas** (prévu) | Données d'exemple dans une base séparée, parcours de démarrage, préréglages de messagerie, aide par écran | Vraie base intacte après une session d'exemple ; chaque préréglage cite sa source officielle |

## Avertissement juridique

Ristréo n'est **pas** un conseil juridique, fiscal ou comptable. Les règles de `docs/rules/` ont été établies à partir de recherches web, sans juriste ni expert-comptable ; elles ne sont pas garanties complètes. Les éléments marqués `[C]` n'ont pas été revérifiés. **Faites valider** ces règles par un professionnel avant toute utilisation en production. Le choix du taux de TVA et l'exactitude des documents émis restent sous la responsabilité de l'utilisateur.

## Licence

À définir.
