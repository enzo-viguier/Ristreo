# CLAUDE.md — Ristréo

## Contexte
- Ristréo : application de bureau (Windows, macOS, Linux) de devis et factures pour entreprises et micro-entreprises françaises.
- Rust : Tauri 2 + Leptos (WebAssembly), SQLite (`rusqlite`), Typst pour le PDF, Factur-X (PDF/A-3 + XML CII, EN 16931).
- Local d'abord : hors ligne, sans compte. Interface, documentation et messages en français.
- État : J7 terminé (règles à renouveler en une ligne filtrées par `regle_concerne`, barre latérale en deux groupes, e-reporting affiché à sa date, Paramètres réordonnés, lot 0013 `date.reception_electronique` ; compte rendu `docs/jalons/J7-compte-rendu.md`), version 0.4.0 préparée en local, non publiée. J6 publié en 0.3.0 (statut « Envoyé » réel, forme juridique INSEE, notes de version tirées de `NOUVEAUTES.md`). J5 : mises à jour depuis les Releases GitHub, copie de la base avant migration, chaîne de publication. Ouverts : taux du 1er semestre 2027 (non publiés au 11/12/2026, à livrer par la prochaine version corrective selon `docs/publier-une-version.md`), raccordement à une PA réelle quand l'utilisateur en choisit une. Améliorations relevées sur la 0.2.0 : `docs/ameliorations.md`. Jalons suivants rédigés d'avance, non commencés : `docs/jalons/J8.md` et `J9.md` (chacun relit et ajuste le suivant à la fin ; J9 n'en rédige pas). Feuille de route et statuts : `DEVELOPPEMENT.md` (anglais : `DEVELOPMENT.md`). `README.md` / `README.en.md` : pour les utilisateurs, sans détail technique.
- Ristréo n'est pas une plateforme agréée (PA) : il s'y raccorde derrière une interface abstraite.

Priorités, dans l'ordre, en cas de conflit :
1. Conformité à `docs/rules/DEVIS.md` et `docs/rules/FACTURE.md`.
2. Rapidité : un devis courant pour un client existant en moins d'une minute.
3. Prise en main sans formation.
4. Design moderne et personnalisable.

## Chemins de référence
- `docs/rules/DEVIS.md`, `docs/rules/FACTURE.md` : règles métier, identifiants `D-xx` / `F-xx`. Les lire avant toute tâche métier ; ne pas les recopier dans le code ou ailleurs.
- `docs/jalons/JN.md` : périmètre, tâches et critères de fin du jalon N. Pour « fais le jalon N », lire ce fichier en entier et suivre ses tâches dans l'ordre ; s'il n'existe pas, le signaler au lieu d'improviser.
- Chaque jalon N ≥ 1 se termine par la rédaction de `docs/jalons/J(N+1).md` (même structure que `J1.md`, fondé sur `DEVELOPPEMENT.md`, les ADR et ce que le jalon N a réellement livré), qui contient à son tour la tâche de rédiger le suivant. Si `J(N+1).md` existe déjà (J6 à J9, rédigés d'avance), le relire et l'ajuster au lieu de le réécrire. Le dernier jalon de la feuille de route n'en rédige pas. Ne jamais enchaîner sur le jalon suivant sans accord de l'utilisateur.
- `docs/decisions/` : décisions d'architecture (ADR), à lire avant de remettre un choix en cause.
- `assets/ristreo-logos/` : logos officiels (voir `LISEZMOI.txt`). Ne jamais les redessiner ni les modifier.
  - Icône : `4-icone-application/ristreo-icone-arrondie.svg` (+ `png/`), `ristreo-icone-carree.svg`.
  - Interface : `1-horizontal/` (thème clair : `principal`, sombre : `blanc`), `3-symbole/`.
- Identité : espresso `#3B2116`, caramel `#C8692D`, crème `#F7F0E6` ; Fraunces (titres), DM Sans (texte), embarquées.

## Carte du dépôt
| Chemin | Responsabilité |
|---|---|
| `crates/ristreo-domaine` | Règles pures : modèle, calculs, mentions, contrôles bloquants, règles datées, Mélanges, facturation liée (`facturation.rs` : acompte, situation, solde), franchise (`franchise.rs`), thèmes (`theme.rs`), expressions des Mélanges (`expression.rs`), relances et pénalités (`relance.rs`), trait `PlateformeAgreee` et types de la PA (`pa.rs`), flux, encaissements et e-reporting (`ereporting.rs`). Aucune I/O. |
| `crates/ristreo-stockage` | SQLite : migrations (`migrations/`, lots de règles du domaine), dépôts, numérotation transactionnelle (`Base::emettre`), journal d'audit chaîné, sauvegarde, restauration et export (`sauvegarde.rs`), CSV des clients (`csv_clients.rs`), envois journalisés et réglages, file d'envoi vers la PA, statuts, encaissements, e-reporting et factures reçues (`pa.rs`, tables en ajout seul). Exemple `base_demo`. |
| `crates/ristreo-documents` | XML CII (`quick-xml`), rendu Typst → PDF/A-3b et aperçu SVG (`modeles/commun.typ` : mise en page et bloc légal ; un fichier de style par thème), assemblage Factur-X (XMP par `lopdf`, ADR 0001), thèmes, lecture des factures reçues (`recue.rs`). Exemples `facturx_demo`, `demo` (données communes dans `examples/commun/`). |
| `crates/ristreo-ui` | Interface Leptos (binaire, cible `wasm32-unknown-unknown`), servie par Trunk (`Trunk.toml`, port 1430). |
| `src-tauri` | Application Tauri (crate `ristreo`, bibliothèque `ristreo_lib`) : commandes (`commandes.rs`, `facturation.rs`, `sauvegarde.rs` : copies dans `<données>/sauvegardes/`, une automatique par jour, 30 gardées, plus une copie `…-avant-migration-vN` hors rotation), mise à jour de l'application (`mise_a_jour.rs`, `tauri-plugin-updater` appelé depuis Rust seulement ; `tauri.publication.conf.json` active les artefacts signés en CI), e-mail SMTP et trousseau (`email.rs`, `envoi.rs`), plateforme agréée (`pa/` : PA simulée, pompe d'envoi, secret au trousseau ; commandes dans `plateforme.rs`), câblage, fichiers, réseau (API Recherche d'entreprises, e-mail, PA). |
| `assets/polices` | Fraunces et DM Sans (TTF statiques, OFL), embarquées dans l'interface et les PDF. |
| `scripts/valider-facturx.sh` | Validation PDF/A-3 (veraPDF) et Factur-X (Mustang) de `target/facturx/*.pdf`. |
| `scripts/version.sh`, `scripts/notes-de-version.sh` | Numéro de version (Cargo.toml du workspace, seule source) et notes de version (section de `NOUVEAUTES.md`, nouvelles valeurs légales). |
| `.github/workflows/` | `verifier.yml` (fmt, clippy, tests à chaque envoi), `publier.yml` (tag `vX.Y.Z` → Release GitHub en brouillon, paquets signés, `latest.json`). Procédure : `docs/publier-une-version.md`. |
| `outils/` | Validateurs et outils téléchargés (ignoré par Git), installation décrite dans le script ci-dessus. |
| `docs/decisions/` | ADR. |

## Dépendances autorisées entre crates
```
ristreo-domaine    → aucune crate interne
ristreo-stockage   → domaine
ristreo-documents  → domaine
ristreo-ui         → domaine (types uniquement ; appelle l'application via les commandes Tauri)
src-tauri          → domaine, stockage, documents
```
- Pas de cycle. `ui` ne dépend jamais de `stockage` ni `documents`.
- `ristreo-domaine` : ni `std::fs`, ni réseau, ni horloge système (la date est un paramètre), ni SQLite, ni Tauri. Dépendances autorisées : `rust_decimal`, `serde`, `thiserror`, `uuid`, une crate de dates.
- Implémentations de `PlateformeAgreee` : hors du domaine (dans `src-tauri` ou une crate dédiée, à signaler).

## Commandes
Vérifiées au J1 (Linux) :
```sh
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo tauri dev                                               # lance Trunk (port 1430, sondage sans inotify) puis l'application
cargo tauri build --bundles deb                               # paquet .deb (autres formats : voir DEVELOPPEMENT.md)
cargo run -p ristreo-documents --example facturx_demo         # écrit target/facturx/{a,b,c}.pdf
cargo run -p ristreo-documents --example demo                 # écrit target/demo/*.pdf (factures et avoir Factur-X, devis PDF/A-3b)
cargo run -p ristreo-stockage --example base_demo -- <base>   # base de démonstration (profil, client, Carte, Mélange)
scripts/valider-facturx.sh                                    # veraPDF + Mustang sur target/demo/*.pdf et target/facturx/*.pdf (devis : veraPDF seul)
scripts/valider-facturx.sh --pdfa-seul                        # veraPDF seul
cargo build -p ristreo-ui --target wasm32-unknown-unknown     # compilation de l'interface
scripts/version.sh X.Y.Z                                      # nouvelle version (vérifié au J5)
scripts/notes-de-version.sh [--exiger] [vX.Y.Z]               # notes de version : section de NOUVEAUTES.md (--exiger : échoue sans elle)
outils/actionlint/actionlint .github/workflows/*.yml          # validation des workflows (actionlint téléchargé dans outils/)
```
Publier une version, routine des taux semestriels, perte de clé : `docs/publier-une-version.md`. Ne jamais pousser ni créer de tag sans accord explicite de l'utilisateur.
`trunk` doit être dans le `PATH` (`cargo install trunk --locked`) ; sinon `PATH=$PWD/outils/trunk/bin:$PATH` s'il a été installé dans `outils/`.
Si une commande change, mettre à jour ce fichier, `DEVELOPPEMENT.md` et `DEVELOPMENT.md` dans le même commit.

## Invariants métier non négociables
- **Montants** : `rust_decimal::Decimal` partout (calcul, stockage en TEXT, XML). Jamais `f32`/`f64`. TVA calculée par taux sur la base HT totale, arrondie à 2 décimales (FACTURE §16).
- **Numérotation** : numéro attribué uniquement à la validation, dans une transaction SQLite ; séquence continue, sans trou ni doublon ; séries distinctes au moins pour factures, avoirs et devis, chacune continue ; date d'émission jamais antérieure à la dernière de la série (FACTURE §8, F-02, D-02).
- **Immuabilité** : une facture validée n'est jamais modifiée ni supprimée ; correction = avoir. Vendeur, client, lignes et mentions sont des copies figées à la validation. Devis envoyé ou accepté : nouvelle version ou avenant (DEVIS §9).
- **Journal d'audit** : ajout seul, empreinte chaînée (`empreinte`, `empreinte_precedente`), aucune suppression (FACTURE §10).
- **Règles datées** : toute mention, référence légale, taux ou seuil vit dans une table `regle(valide_du, valide_au, valeur)`, résolue par la date d'émission du document. Jamais en dur dans l'interface ni dans les modèles Typst. Livraison : lot TSV `crates/ristreo-domaine/regles/NNNN-*.tsv` (jamais modifié une fois commité) inséré par la migration de même numéro ; ajout utilisateur par l'écran Règles (ajout seul).
- **Mentions** : déduites du profil entreprise, du client et du document par le domaine. Un thème ne peut jamais masquer une mention obligatoire.
- **Mélanges** : appliquer un Mélange copie son contenu ; modifier le document ne modifie jamais le Mélange.
- **Conservation** : 10 ans minimum ; aucune suppression de pièce à conservation légale.

## Périmètre v1 (décisions)
- Exclus : secteurs à modèle réglementaire (santé, chirurgie esthétique, optique, audioprothèse, funéraire, dentaire).
- Pas d'enregistrement d'encaissements de particuliers (art. 286 CGI non tranché, FACTURE §10). Le statut « payée » reste suivi.
- TVA réduite travaux 10 % / 5,5 % désactivée tant que le texte du BOI-LETTRE-000280 n'est pas fourni. Ne jamais inventer ce texte.

## Éléments `[C]`
Les éléments marqués `[C]` dans `docs/rules/` ne sont pas vérifiés.
- Les rendre configurables (règle datée ou paramètre), jamais codés comme certains.
- Les signaler dans le compte rendu (identifiant ou section + ce qui a été rendu configurable).
- Ne jamais les présenter comme certains dans l'interface, un commentaire ou un document.

## Conventions
- **Langue** : métier en français sans accents (`Facture`, `Devis`, `Melange`, `Carte`, `valider_facture`, `valide_du`) ; technique en anglais (`Error`, `Repository`, `config`, `migrate`). Ne pas mélanger dans un même identifiant. Commentaires et messages d'interface en français.
- **Erreurs** : `thiserror` dans les bibliothèques, une erreur par crate ; messages utilisateur en français, actionnables.
- **Pas de `unwrap()` ni `expect()` hors tests** : activer `clippy::unwrap_used` et `clippy::expect_used` dans `[workspace.lints]`.
- Pas de `unsafe`. Pas de `println!` hors outils : utiliser `tracing`.
- Migrations SQLite numérotées et versionnées ; jamais modifier une migration déjà commitée.
- Commits : Conventional Commits en français, `type(portée): résumé` à l'impératif, une intention par commit. Types : `feat`, `fix`, `docs`, `test`, `refactor`, `chore`, `build`. Portées : nom de crate sans préfixe (`domaine`, `stockage`, `documents`, `ui`, `app`), `jalons`, `regles`, `agents`. Corps facultatif : le pourquoi. Jamais de ligne `Co-Authored-By` ni d'autre attribution.

## Tests
- Chaque règle légale a au moins un test dont le nom ou le commentaire cite son identifiant : `#[test] fn f53_indemnite_40_absente_pour_particulier()`.
- Les cas de `docs/rules/FACTURE.md` §18 sont tous couverts (un test par ligne du tableau, nommé d'après le cas).
- Contrôles bloquants : DEVIS §10 et FACTURE §17, un test par case.
- Règles datées : tester la veille et le jour du changement (ex. 31/12/2026 et 01/01/2027 pour la franchise).
- Numérotation : test de deux validations concurrentes → numéros consécutifs distincts.
- Factur-X : chaque fichier produit par les tests passe le validateur choisi au J0.

## Définition de « terminé »
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace` passent.
- Les règles touchées ont leurs tests avec identifiant.
- Aucun texte légal, taux ou seuil en dur hors des règles datées.
- Statuts de `DEVELOPPEMENT.md` mis à jour (prévu / en cours / fait) ; rien n'est marqué « fait » sans test.
- Compte rendu écrit (voir ci-dessous).

## Exécuter un jalon (mode autonome)
Déclenché par « Effectue le jalon N » ou « fais le jalon N ». L'utilisateur peut être sur mobile : avancer au maximum, sans attendre de réponse.
- Lire `docs/jalons/JN.md` en entier, vérifier ses prérequis, puis suivre les tâches dans l'ordre.
- Ne pas poser de question bloquante. Décision ouverte : appliquer la proposition du tableau « Décisions » ; sans proposition, choisir l'option la plus réversible. Noter chaque choix dans le compte rendu.
- Un commit par tâche terminée (code vert : fmt, clippy, tests).
- Critère que seul un humain peut vérifier (chronométrage, autre OS, rendu visuel) : préparer ce qu'il faut, puis le lister « à vérifier par l'utilisateur » au lieu de le cocher.
- Outils téléchargés (validateurs, jars) : dans `outils/`, ignoré par Git.
- S'arrêter seulement si : prérequis non rempli (ex. J0 absent ou `no-go`), outil système manquant nécessitant `sudo` ou une installation hors du projet, ou action hors du dossier du projet. Dans ce cas, committer ce qui est fait et écrire le compte rendu.
- Fin : écrire `docs/jalons/JN-compte-rendu.md` (critères cochés avec preuves, choix faits, `[C]` utilisés, dépendances, migrations, écarts, à vérifier par l'utilisateur), rédiger le jalon suivant, ne pas le commencer.

## Autorisations
- Carte blanche dans le dossier du projet : ajouter, modifier, déplacer ou supprimer, sans demander confirmation. L'autorisation s'arrête au dossier du projet.
- Faire un commit avant toute suppression ou réorganisation importante.
- Ne jamais réécrire l'historique Git (pas de `rebase`, `reset --hard` sur des commits existants, `push --force`, `commit --amend`).
- Résumer en fin de tâche ce qui a été déplacé ou supprimé.

## À signaler dans le compte rendu
- Toute nouvelle dépendance (crate, version, raison).
- Toute migration destructive (suppression ou transformation de données).
- Tout changement d'une règle légale ou d'une valeur datée.
- Tout élément `[C]` utilisé, et ce qui a été rendu configurable.
- Fichiers déplacés ou supprimés.

## Agents et skills
