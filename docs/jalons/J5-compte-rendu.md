# J5 — Compte rendu

> Jalon exécuté en mode autonome le 11/12/2026, sur Linux. **Dernier jalon de la feuille de route : aucun jalon suivant n'est rédigé.**
> Statut : **livré**, avec deux points ouverts qui dépendent de l'extérieur :
> - les taux du 1er semestre 2027 ne sont pas encore publiés ; ils seront livrés par la version corrective 0.2.1 ;
> - la mise à jour réelle 0.2.0 → 0.2.1 demande une Release publiée par l'utilisateur.
>
> Prérequis vérifiés : J4 terminé (`docs/jalons/J4-compte-rendu.md`), retours du 09/12/2026 intégrés (lot 0012). Clé publique et secrets GitHub fournis par l'utilisateur. Visibilité du dépôt **non précisée** : le message contenait encore « <public | privé> ».

## ⚠️ Point urgent : taux du 1er semestre 2027

Les taux qui s'appliquent à partir du 01/01/2027 **ne sont pas publiés** à la date du jalon. Aucune valeur n'a été calculée ni inventée.

| Clé | Source consultée le 11/12/2026 | Ce qu'elle affiche |
|---|---|---|
| `taux.penalites_bce_plus_10` | https://entreprendre.service-public.gouv.fr/vosdroits/F23211 (« Vérifié le 07 août 2026 ») | 1er semestre 2026 : 12,15 % ; 2e semestre 2026 : 12,40 %. Rien pour 2027. Le taux dépend du taux de refinancement de la BCE en vigueur au 1er janvier 2027, après la réunion du 17/12/2026. |
| `taux.interet_legal.professionnels`, `taux.interet_legal.particuliers` | https://www.service-public.gouv.fr/particuliers/actualites/A15398 (« Publié le 30 juin 2026 ») | 2e semestre 2026 seulement : 2,75 % (professionnels) et 6,84 % (particuliers). L'arrêté du 1er semestre 2027 paraît fin décembre au Journal officiel. |

Les sites privés qui avancent déjà « 12,65 % ou 12,90 % » ne sont pas des sources officielles : ils n'ont pas été utilisés.

**Conséquence** : à partir du 01/01/2027, toute facture à un professionnel est bloquée (F-52) tant que le taux de pénalités manque. L'écran Règles l'annonce déjà, et la saisie manuelle reste possible.

**Procédure** (`docs/publier-une-version.md`, « Routine des 1er janvier et 1er juillet ») :
1. lot `crates/ristreo-domaine/regles/0013-taux-2027-s1.tsv`, migration 13 ;
2. tests du 31/12/2026 et du 01/01/2027 ;
3. version 0.2.1.

Tâche 1 du J5 : **ouverte**.

## Critères de fin

| Critère | État | Preuve |
|---|---|---|
| fmt, clippy `-D warnings`, `cargo test --workspace` | ✅ | **346 tests passés**, 0 échec, 1 ignoré (appel réseau réel, hérité du J1). Clippy et fmt sans remarque. L'interface compile pour wasm, et clippy y passe aussi. |
| Taux du 1er semestre 2027 | ⏳ ouvert | Non publiés (voir ci-dessus). Procédure de la version corrective écrite dans `docs/publier-une-version.md`. |
| Base d'une version antérieure copiée avant sa migration | ✅ | `Base::ouvrir_avec_copie` (`crates/ristreo-stockage/src/lib.rs`), test `base_anterieure_copiee_avant_migration` : une base en version `MIGRATIONS − 1` est copiée dans l'état d'avant, puis migrée ; une base à jour ou neuve n'est pas copiée. Dans l'application : `sauvegardes/AAAA-MM-JJ-HHMMSS-avant-migration-vN.sqlite3`, hors de la rotation des 30 copies `auto-*`. Un échec de copie empêche l'ouverture (rien n'est migré sans copie). |
| Point d'accès HTTPS vers les Releases ; clé publique présente | ✅ | `point_d_acces_https_vers_les_releases_du_depot` : seul point d'accès `https://github.com/enzo-viguier/Ristreo/releases/latest/download/latest.json`, clé présente. La clé fournie se décode en clé minisign `9F999506EB46A90F`. `publier.yml` échoue si la clé est absente ou invalide, ou si le secret de signature manque. |
| Commandes de vérification et d'installation, permissions minimales ; hors ligne, l'application s'ouvre | ✅ | `src-tauri/src/mise_a_jour.rs` : `verifier_mise_a_jour`, `installer_mise_a_jour`, `etat_mises_a_jour`, `regler_mises_a_jour`. Plugin appelé depuis Rust seulement : **aucune permission ajoutée** dans `capabilities/`. La vérification part en tâche asynchrone après l'ouverture ; une erreur est journalisée (`tracing::warn!`) et ignorée au lancement. Test `hors_ligne_message_francais`. |
| Réglage « Rechercher les mises à jour au lancement » persistant | ✅ | `reglage_au_lancement_persistant_et_active_par_defaut` (activé par défaut, relu après réouverture du fichier). |
| Versions de `tauri.conf.json` et du workspace alignées | ✅ | Le champ `version` est retiré de `tauri.conf.json`, et Tauri prend celle du `Cargo.toml`. Test `version_unique_celle_du_workspace`. `publier.yml` refuse un tag différent de la version. |
| Workflows présents et valides | ✅ | `actionlint` 1.7.12 (téléchargé dans `outils/actionlint/`, somme SHA-256 vérifiée) : aucune erreur sur `verifier.yml` et `publier.yml`. `shellcheck` absent : scripts relus à la main. `scripts/notes-de-version.sh` et `scripts/version.sh` essayés dans un clone jetable (tags fictifs, jamais dans le dépôt). |
| `cargo tauri build --bundles deb,appimage` avec la clé de test | ✅ | Commande : `TAURI_SIGNING_PRIVATE_KEY="$(cat outils/cle-test/ristreo-test.key)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD=test-local cargo tauri build --bundles deb,appimage --config src-tauri/tauri.publication.conf.json`. Elle produit `Ristréo_0.1.0_amd64.deb` (29,7 Mo) et `Ristréo_0.1.0_amd64.AppImage` (104 Mo), chacun avec son `.sig`. Tauri avertit que la clé de test ne correspond pas à la clé publique : c'est attendu. Sans clé, `cargo tauri build --bundles deb` fonctionne toujours. macOS et Windows : **non testés** (seulement par la CI, à la première Release). |
| Bandeau, Paramètres, lien depuis Règles ; mise à jour réelle | 👤 à vérifier par l'utilisateur | Voir la liste finale. |
| Aucun taux en dur hors de la table `regle` | ✅ | `code-reviewer` sur `git diff f814a60..HEAD` : « non, aucune valeur ajoutée ». Le bandeau Règles et le script de notes lisent seulement les lots. |

## Choix faits (mode autonome)

- **Plan relu par `rust-architect`**. Corrections intégrées :
  - `installable` est déduit de `bundle_type()`. Un binaire nu donne « Télécharger » ; un `.deb` ou un `.rpm` annonce le mot de passe administrateur.
  - L'adresse de la Release est construite en Rust, car `latest.json` n'est pas signé. Les notes s'affichent en texte brut.
  - Le redémarrage passe par `request_restart()`, qui ferme proprement.
  - `tagName` vaut `github.ref_name`, et le checkout utilise `fetch-depth: 0`.
- **Pas de `tauri-plugin-process`** (écart au J5) : `AppHandle::request_restart()` du cœur de Tauri suffit. Une dépendance en moins.
- **Pas de progression chiffrée** pendant le téléchargement : l'interface n'écoute aucun événement aujourd'hui. Le bouton affiche « Téléchargement et installation… ».
- **`createUpdaterArtifacts`** est activé dans un fichier à part, `src-tauri/tauri.publication.conf.json`, passé par `--config` en CI. `cargo tauri build --bundles deb` reste possible en local sans clé.
- **Brouillon enregistré avant l'installation** : le bandeau déclenche l'enregistrement de l'écran courant (`flush`), attend sa fin (10 s au plus), puis installe. Si l'enregistrement échoue, rien n'est installé.
- **« Plus tard »** masque le bandeau jusqu'au lancement suivant. Le bandeau Règles et « Rechercher maintenant » le font réapparaître.
- **Windows** : installation NSIS en mode `passive`, avec une barre de progression et sans question.
- **Version 0.1.0 conservée** : le passage à 0.2.0 (`scripts/version.sh 0.2.0`) fait partie des étapes de publication, à faire par l'utilisateur avec le tag.
- **Notes de la première version** : sans tag précédent, le script écrit un texte court plutôt que tout l'historique.
- **Visibilité du dépôt non précisée** : rien n'en dépend dans le code. Si le dépôt reste privé, voir « À faire » (point 3).
- **Remote `origin` ajouté** (`https://github.com/enzo-viguier/Ristreo.git`). Rien n'a été poussé, aucun tag n'a été créé.

## Éléments `[C]` utilisés

Aucun.

## Dépendances

| Crate | Version | Raison |
|---|---|---|
| `tauri-plugin-updater` | 2.14.1 | Vérification, téléchargement, contrôle de signature (minisign) et installation des mises à jour (ADR 0007). Entraîne notamment `minisign-verify`, `zip`, `tar`, `flate2`. |

Outils hors du dépôt, dans `outils/` (ignoré par Git) :
- `actionlint` 1.7.12 ;
- une clé de test `outils/cle-test/ristreo-test.key`, mot de passe `test-local`, à ne **jamais** utiliser pour publier.

Actions GitHub utilisées :
- `actions/checkout@v4`, `dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2` ;
- `taiki-e/install-action@v2` (trunk, tauri-cli 2) ;
- `tauri-apps/tauri-action@v0`.

## Migrations

Aucune nouvelle migration (`MIGRATIONS` reste à 12) : le lot 0013 attend la publication des taux. Aucune donnée transformée ni supprimée. Aucune règle légale ni valeur datée modifiée.

## Fichiers ajoutés, déplacés ou supprimés

- Ajoutés hors des crates :
  - `.github/workflows/verifier.yml`, `.github/workflows/publier.yml` ;
  - `scripts/version.sh`, `scripts/notes-de-version.sh` ;
  - `docs/publier-une-version.md` ;
  - `src-tauri/tauri.publication.conf.json`.
- Ajoutés dans les crates : `src-tauri/src/mise_a_jour.rs`, `crates/ristreo-ui/src/mise_a_jour.rs`.
- Retiré : le champ `version` de `src-tauri/tauri.conf.json` (la version vient du workspace).
- Aucun fichier supprimé ni déplacé.

## Limites

- **Paquets Windows et macOS non signés** (ni Authenticode ni notarisation) : SmartScreen et Gatekeeper avertissent à l'installation. La mise à jour elle-même est signée par la clé Tauri.
- **Linux** : AppImage, `.deb` et `.rpm` se mettent à jour (plugin 2.14.1) ; `.deb` et `.rpm` demandent le mot de passe administrateur. Seuls AppImage et `.deb` sont construits.
- **Dépôt privé** : les paquets d'une Release privée ne se téléchargent pas sans jeton.
- **macOS universel** : la présence de `darwin-aarch64` et `darwin-x86_64` dans `latest.json` est à vérifier sur la première Release brouillon.
- **Workflow de publication jamais exécuté** : il ne peut l'être qu'après un envoi et un tag.

## Dettes et points ouverts

- **Relecture `code-reviewer`** : aucun défaut bloquant.
  - Corrigés (`f0764f7`, `304cc82`) :
    - la publication n'exécutait pas les tests : `publier.yml` appelle maintenant `verifier.yml` avant de construire ;
    - les actions tierces qui voient la clé de signature sont épinglées par SHA ;
    - `installer_mise_a_jour` pouvait installer une version plus récente que celle annoncée : il reçoit maintenant la version attendue ;
    - un test couvre la copie impossible : la base n'est alors pas migrée ;
    - le délimiteur des notes est aléatoire ;
    - les notes affichent des libellés lisibles, tirés de `fiches_regles.tsv`, et seulement les phrases de source des lots.
  - Reste : si la copie avant migration échoue (disque plein, droits), l'application se ferme sans message, comme pour tout échec d'ouverture de la base depuis le J1. Un dialogue demanderait `tauri-plugin-dialog`. À faire si le cas se présente.
  - Reste à vérifier sur la première Release : les trois constructions parallèles écrivent `latest.json`, qui doit lister toutes les plateformes.
- **Relecture `ux-designer`** (`53dc35f`) :
  - date au format JJ/MM/AAAA ;
  - notes atteignables au clavier ;
  - textes simplifiés (« mot de passe de votre ordinateur ») ;
  - focus rendu à la zone principale après « Plus tard ».
- **`test-engineer` non lancé** (écart) : la seule lacune signalée par la relecture, le cas d'échec de la copie, a été testée directement.
- **Progression du téléchargement** non affichée (voir les choix).
- **Visibilité du dépôt** à trancher (voir plus bas).

## À faire par l'utilisateur (commandes exactes)

1. **Visibilité du dépôt**, à décider. Les installations ne peuvent télécharger les paquets que depuis un dépôt **public**. Deux options :
   - rendre `enzo-viguier/Ristreo` public ;
   - créer un second dépôt public, par exemple `enzo-viguier/Ristreo-versions`, réservé aux Releases. Il faut alors changer `DEPOT` (`src-tauri/src/mise_a_jour.rs`) et l'adresse de `tauri.conf.json`, et adapter `publier.yml` (paramètre `owner`/`repo` de `tauri-action` et un jeton avec droit d'écriture sur l'autre dépôt). Me le demander.
2. **Vérifier les secrets** : `Settings > Secrets and variables > Actions` doit contenir `TAURI_SIGNING_PRIVATE_KEY` (le **contenu** du fichier `~/.tauri/ristreo.key`, pas son chemin) et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Garder aussi une copie de la clé et du mot de passe hors de GitHub.
3. **Premier envoi**, si vous l'acceptez (je ne l'ai pas fait) :
   ```sh
   git push -u origin master
   ```
   Le workflow `Vérifier` doit passer (onglet Actions).
4. **Version 0.2.0** :
   ```sh
   scripts/version.sh 0.2.0
   git commit -am "chore: version 0.2.0"
   git tag v0.2.0
   git push origin master v0.2.0
   ```
5. **Vérifier la Release brouillon** créée par `Publier` :
   - paquets AppImage, `.deb`, `-setup.exe`, `.dmg` et `.app.tar.gz`, chacun avec son `.sig` ;
   - `latest.json` avec les plateformes Linux, Windows et `darwin-aarch64` / `darwin-x86_64` ;
   - notes justes.
   Puis la **publier** (« Publish release »).
6. **Dès la publication des taux** (BCE le 17/12/2026, arrêté de l'intérêt légal fin décembre), me demander de livrer le lot 0013 et la version 0.2.1. Je relirai les sources officielles, je n'utiliserai que leurs valeurs, et j'écrirai les tests veille/jour. Ou bien suivre `docs/publier-une-version.md`. Avant le 01/01/2027 si possible, sinon les factures B2B sont bloquées à partir de cette date.

## À vérifier par l'utilisateur

1. **Mise à jour réelle 0.2.0 → 0.2.1** :
   - installer la 0.2.0 depuis la Release (AppImage ou `.deb`) et créer un brouillon ;
   - publier la 0.2.1 ;
   - relancer la 0.2.0 : le bandeau doit apparaître, avec les taux 2027 dans les notes ;
   - cliquer « Installer et redémarrer ».
   Attendu après le redémarrage :
   - la version 0.2.1 dans Paramètres > Mises à jour ;
   - le brouillon, le profil et les réglages intacts ;
   - une copie `…-avant-migration-v12.sqlite3` dans Paramètres > Sauvegarde ;
   - le bandeau Règles disparu.
2. **Bandeau « Mise à jour disponible »** en thème clair et sombre : notes longues (défilement), « Plus tard », message hors ligne (couper le réseau puis « Rechercher maintenant »), demande du mot de passe administrateur avec le `.deb`.
3. **Paramètres > Mises à jour** : version affichée, case à cocher conservée après redémarrage, « Rechercher maintenant » (« Ristréo est à jour. » quand rien n'est publié). Aussi par la palette (Ctrl+K, « Mises à jour »).
4. **Lien depuis le bandeau Règles** (« Voir la mise à jour ») quand une mise à jour est disponible.
5. **Windows et macOS** : installation et mise à jour non testées (alertes SmartScreen et Gatekeeper attendues).
6. **Points restés en attente du J1 au J4** : voir les comptes rendus précédents, sections « À vérifier par l'utilisateur ».

## Après le J5

- **Première publication** : la v0.2.0 est publiée le 11/12/2026. Son `latest.json` contient 9 entrées de plateformes, toutes signées, et le point d'accès public répond. Dans l'AppImage 0.2.0, « Rechercher maintenant » répond « Ristréo est à jour ».
- **Mise à jour testée en local le 11/12/2026**, sans rien publier.
  - Montage :
    - deux AppImage 0.2.0 et 0.2.1, construites avec `--config` : clé minisign jetable et point d'accès `http://127.0.0.1:8765/latest.json` (`dangerousInsecureTransportProtocol`) ;
    - `latest.json` signé, servi par `python3 -m http.server` ;
    - copie des données de démonstration.
  - Résultat :
    - au lancement, le bandeau « Mise à jour disponible : Ristréo 0.2.1 » apparaît ;
    - « Installer et redémarrer » télécharge la mise à jour, vérifie la signature et remplace l'AppImage (empreinte identique à celle de la 0.2.1) ;
    - l'application redémarre seule en 0.2.1 (*Paramètres > Mises à jour*), sans bandeau ;
    - les données sont intactes : entreprise, client, 20 articles, Mélange, 7 documents.
- **Mise à jour réelle vérifiée le 11/12/2026**, avec l'accord de l'utilisateur.
  - Publication :
    - tag v0.2.1 poussé ; workflow « Publier » au vert (vérification, contrôle, 3 constructions) ;
    - brouillon vérifié : 10 fichiers, `latest.json` 0.2.1 avec 9 plateformes signées, puis Release publiée ; le point d'accès public annonce 0.2.1.
  - Test depuis l'AppImage 0.2.0 officielle, sur des données de démonstration :
    - bandeau avec les notes de version ;
    - « Installer et redémarrer » : AppImage remplacée par celle de la Release (empreinte identique), redémarrage en 0.2.1 ;
    - « Rechercher maintenant » répond « Ristréo est à jour » ;
    - données intactes.
  - Restent à tester à la main : Windows (NSIS) et macOS.
- **Revue des écrans de la 0.2.0** : `docs/ameliorations.md`. Deux bugs trouvés pendant la revue sont corrigés en 0.2.1 : le panic des écouteurs de fenêtre et la ponctuation espacée dans les montants.
