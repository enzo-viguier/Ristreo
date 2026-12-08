# J0 — Choix et écarts à connaître

Points sur lesquels le J0 a dû choisir seul ou s'écarter de `J0.md`. Pour chacun : ce qui a été fait, et ce qu'il te reste à faire. Détail technique : [ADR 0001](../decisions/0001-facturx-avec-typst.md) et [compte rendu](J0-compte-rendu.md).

## 1. Spécification Factur-X lue en 1.07.2, pas en 1.09.2

- **Constat** : la version en vigueur est Factur-X 1.09.2 / ZUGFeRD 2.5.2 (04/08/2026). FNFE-MPE ne la fournit qu'en échange d'une adresse e-mail, que je n'ai pas transmise.
- **Fait** : les sections citées dans l'ADR (§6.2.2 `AFRelationship`, §6.3.1 XMP) viennent de la version 1.07.2 (copie publique, en allemand). Les schémas et schématrons utilisés sont ceux de Mustang 2.26.0.
- **À faire** : télécharger la 1.09.2 sur https://fnfe-mpe.org/factur-x/ et confirmer ces deux sections.

## 2. Micro-entreprise en franchise sans n° de TVA

- **Constat** : la règle EN 16931 BR-E-02 exige, pour une ligne exonérée (catégorie `E`), le n° de TVA du vendeur (BT-31) ou un identifiant fiscal (BT-32). Or une micro-entreprise en franchise peut ne pas avoir de n° de TVA (F-16). La valeur à mettre en BT-32 n'est pas établie.
- **Fait** : la facture de démonstration B porte un n° de TVA, pour passer les validateurs. Aucune valeur n'a été inventée pour BT-32.
- **À faire** : trancher avant J2 (source officielle ou expert-comptable).

## 3. Port de développement 1430 au lieu de 1420

- **Constat** : le serveur Vite du projet `Retake` occupe déjà `127.0.0.1:1420`, le port par défaut de Tauri.
- **Fait** : Trunk sert l'interface sur le port 1430 (`crates/ristreo-ui/Trunk.toml`, `devUrl` dans `src-tauri/tauri.conf.json`).
- **À faire** : rien, sauf préférence pour un autre port (à changer aux deux endroits).

## 4. Installations hors du dossier du projet

- **Fait** :
  - `rustup target add wasm32-unknown-unknown`, dans `~/.rustup` (prérequis du README). On le retire avec `rustup target remove wasm32-unknown-unknown`.
  - Trunk a téléchargé `wasm-bindgen` 0.2.130 dans `~/.cache/trunk`.
  - `trunk`, veraPDF et Mustang sont dans `outils/` (ignoré par Git).
- **Conséquence** : `trunk` n'est pas dans le `PATH`, donc `cargo tauri dev` échoue avec `sh: 1: trunk: not found`. Voir le point 5.

## 5. `trunk` doit être dans le `PATH`

- **Constat** : `cargo tauri dev` et `cargo tauri build` lancent `trunk`. Au J0, il a été installé dans `outils/trunk/bin`, hors du `PATH`. Je l'ai testé avec `PATH=$PWD/outils/trunk/bin:$PATH`.
- **À faire**, au choix :
  - installer `trunk` pour l'utilisateur, comme le demandent les prérequis du README : `cargo install trunk --locked`, ou copier le binaire déjà compilé : `cp outils/trunk/bin/trunk ~/.cargo/bin/` ;
  - ou lancer `PATH=$PWD/outils/trunk/bin:$PATH cargo tauri dev`.

## 6. Codes d'exonération et de note marqués `[C]`

- **Fait** : franchise = catégorie `E` + `VATEX-FR-FRANCHISE` ; autoliquidation = catégorie `AE` + `VATEX-EU-AE`. Ces codes figurent dans la liste du schématron CEN et les validateurs les acceptent, mais leur choix pour ces situations n'est pas confirmé. Ce sont des données de démonstration, pas du code.
- **Fait aussi**, car exigé par la norme française XP Z12-012 : codes de note `AAB` (escompte), `PMD` (pénalités), `PMT` (indemnité de 40 €) ; adresse électronique du vendeur et du client (`schemeID` 0225), qui vaut le SIREN dans la démo.
- **À faire** : les faire confirmer ; ils iront dans la table `regle` au J1.

## 7. Arrondi de la TVA

- **Fait** : TVA calculée par taux sur la base totale (FACTURE §16), arrondie à 2 décimales, demi éloigné de zéro (arrondi commercial). Cette stratégie est en dur dans `calculer_totaux`.
- **À faire** : confirmer la stratégie, ou décider au J1 d'en faire une règle.

## 8. Autres choix réversibles

| Sujet | Choix | À faire |
|---|---|---|
| Profil PDF/A | A-3b (A-3a, recommandé pour l'accessibilité, non essayé) | Choisir si A-3a doit être visé |
| Identifiant d'application | `fr.ristreo.desktop` (Tauri déconseille le suffixe `.app`) | Confirmer, ou donner un nom de domaine |
| Licence | Non renseignée dans `Cargo.toml` | Choisir une licence |
| Polices | TTF statiques des dépôts amont (Google Fonts ne publie que des polices variables) | Rien |
| `beforeDevCommand` | `trunk serve --config crates/ristreo-ui/Trunk.toml` (la forme `{ script, cwd }` échouait) | Rien |
| Paquets | `.deb` vérifié ; AppImage et RPM non essayés ; macOS et Windows non testés | Tester sur d'autres OS si possible |

## 9. Limite de surveillance de fichiers (inotify)

- **Constat** : `cargo tauri dev` échouait avec `OS file watch limit reached`. Sur ta machine, `fs.inotify.max_user_watches` (65 536) est entièrement utilisé, surtout par Claude Desktop (~44 000) et le `fsnotifier` de WebStorm (~18 500) : il ne restait même plus de place pour surveiller un seul dossier.
- **Fait** :
  - `crates/ristreo-ui/Trunk.toml` ne surveille que `src`, `index.html`, `style.css` et `../ristreo-domaine/src` ;
  - `beforeDevCommand` lance Trunk en **mode sondage** (`--poll --poll-interval 1s`), sans inotify : il ne dépend plus de cette limite. Coût négligeable sur ces quelques fichiers ; une modification est prise en compte en 1 s au plus.
- **Facultatif** (hors projet, `sudo`), pour revenir à inotify : `echo fs.inotify.max_user_watches=524288 | sudo tee /etc/sysctl.d/60-inotify.conf && sudo sysctl --system`, puis retirer `--poll --poll-interval 1s` de `src-tauri/tauri.conf.json`.
