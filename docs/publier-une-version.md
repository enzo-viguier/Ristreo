# Publier une version de Ristréo

Les versions sont publiées dans les Releases GitHub de `enzo-viguier/Ristreo` ([ADR 0007](decisions/0007-mises-a-jour.md)). Les installations lisent `https://github.com/enzo-viguier/Ristreo/releases/latest/download/latest.json` au lancement et proposent la mise à jour. Une Release en **brouillon** n'est jamais proposée : seule la publication manuelle la rend visible.

## Étapes d'une version

1. **Code vert** sur `master` : `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Le workflow `Vérifier` fait de même à chaque envoi.
2. **Numéro** : `scripts/version.sh X.Y.Z`. Il modifie `[workspace.package]` dans `Cargo.toml`, qui est la seule source : `tauri.conf.json` n'a pas de champ `version`. Le test `version_unique_celle_du_workspace` le vérifie. Correctif (taux, correction) : `Z + 1`. Nouveautés : `Y + 1`.
3. **Notes** : écrire la section `## X.Y.Z` de `NOUVEAUTES.md`, pour l'utilisateur et non pour un développeur (« L'application ne se bloque plus après avoir quitté un devis », pas « retirer les écouteurs de fenêtre »). Puis `scripts/notes-de-version.sh vX.Y.Z` (le tag n'a pas besoin d'exister) affiche ce que contiendra la Release :
   - les nouveautés : la section de `NOUVEAUTES.md` ;
   - les nouvelles valeurs légales, tirées des lots `crates/ristreo-domaine/regles/*.tsv` ajoutés, avec la source écrite dans leur commentaire.
   Sans section, le script revient aux sujets des commits `feat` et `fix`, mais le workflow `Publier` **échoue** (`--exiger`) : mieux vaut une erreur visible que des notes illisibles. Le bandeau de mise à jour affiche ce texte tel quel. Pour le corriger, il faut changer `NOUVEAUTES.md` ou les commentaires du lot **avant** le tag : `latest.json` est produit à la construction, et modifier la Release brouillon ensuite ne le change pas.
4. **Commit et tag** :
   ```sh
   git commit -am "chore: version X.Y.Z"
   git tag vX.Y.Z
   git push origin master vX.Y.Z
   ```
5. **Construction** : le tag déclenche le workflow `Publier` (`.github/workflows/publier.yml`). Il contrôle d'abord :
   - que le tag correspond à la version du `Cargo.toml` ;
   - que la clé publique et le secret de signature sont présents ;
   - que `NOUVEAUTES.md` a une section pour la version.
   Il construit ensuite Linux (AppImage, `.deb`), Windows (NSIS) et macOS (universel), signe les paquets de mise à jour (`.sig`), puis crée la Release **en brouillon** avec `latest.json`.
6. **Vérification** du brouillon (GitHub, onglet Releases) :
   - chaque paquet est présent avec son `.sig` ;
   - `latest.json` liste `linux-x86_64` (et `linux-x86_64-deb`, `linux-x86_64-appimage`), `windows-x86_64` (et `-nsis`), `darwin-aarch64` et `darwin-x86_64` ;
   - les notes sont justes ;
   - installer au moins un paquet sur une machine de test.
7. **Publication** : bouton « Publish release ». Dès ce moment, les installations proposent la mise à jour au lancement suivant.

Pour annuler une version encore en brouillon, supprimer le brouillon puis le tag (`git push origin :refs/tags/vX.Y.Z`). Une version déjà publiée ne se retire pas : publier une version corrective.

## Routine des 1er janvier et 1er juillet

Les taux semestriels arrivent fin décembre et fin juin. Sans eux, toute facture à un professionnel datée du nouveau semestre est bloquée (contrôle F-52) : l'écran Règles l'annonce un mois avant. Ne jamais calculer ni deviner une valeur. Si elle n'est pas publiée, attendre, et le dire dans l'écran Règles : la saisie manuelle par l'utilisateur reste possible.

| Clé | Où la trouver (sources officielles uniquement) | Publiée |
|---|---|---|
| `taux.penalites_bce_plus_10` | service-public : [F23211](https://entreprendre.service-public.gouv.fr/vosdroits/F23211), qui donne le taux BCE au 1er janvier ou au 1er juillet majoré de 10 points ; ou l'avis au Journal officiel. | après la réunion de la BCE de décembre ou de juin, page mise à jour début janvier ou juillet |
| `taux.interet_legal.professionnels` et `taux.interet_legal.particuliers` | arrêté au Journal officiel (Légifrance), repris par l'actualité service-public A15398 (adresse renouvelée chaque semestre) et la fiche [F783](https://www.service-public.gouv.fr/particuliers/vosdroits/F783) | fin décembre ou fin juin |
| Seuils de la franchise (`franchise.*`, une fois par an) | loi de finances, BOFiP | variable |

Pour chaque valeur :

1. **Nouveau lot** `crates/ristreo-domaine/regles/NNNN-taux-AAAA-sN.tsv`, avec NNNN le numéro de migration suivant (après 0012, ce sera 0013, puis 0014…). Format, une ligne par clé, séparée par des tabulations : `clé	valide_du	valide_au	V	valeur`. Exemple : du `2027-01-01` au `2027-06-30`. En commentaire (`#`) : l'URL de la source, le texte qui fixe la valeur et la date de consultation. Un lot commité n'est **jamais** modifié : une erreur se corrige par un nouveau lot.
2. **Brancher le lot** comme le lot 0012 (commit `7fe2e10`) :
   - constante `LOT_NNNN` dans `crates/ristreo-domaine/src/regle.rs`, ajoutée à `Regles::initiales()` et exportée dans `lib.rs` ;
   - bloc `if version < NNNN` dans `Base::migrer` (`crates/ristreo-stockage/src/lib.rs`), puis `MIGRATIONS = NNNN`.
3. **Tests** dans `crates/ristreo-domaine/tests/regles_datees.rs`, pour chaque clé :
   - la veille du changement (31/12 ou 30/06) donne l'ancienne valeur ;
   - le jour du changement (01/01 ou 01/07) donne la nouvelle ;
   - une facture à un professionnel datée du jour du changement n'est plus bloquée.
   Mettre à jour le décompte des règles livrées s'il est testé. Vérifier que `crates/ristreo-ui/src/fiches_regles.tsv` couvre la clé (test existant).
4. **Commit** `feat(regles): taux du Ns AAAA` ; le corps cite les sources.
5. **Version corrective** (`Z + 1`), selon les étapes ci-dessus. Les notes listent automatiquement les nouvelles valeurs ; la section de `NOUVEAUTES.md` reste obligatoire (une ligne suffit : « Taux légaux du 1er semestre AAAA »).

## Clés de signature

- La **clé privée** (`~/.tauri/ristreo.key`) et son mot de passe ne sont jamais dans le dépôt. Ils sont dans les secrets GitHub `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, et doivent être gardés aussi hors de GitHub (gestionnaire de mots de passe, copie hors ligne).
- La **clé publique** est dans `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). Chaque installation vérifie la signature des paquets avec la clé publique qu'elle embarque.
- `outils/cle-test/` contient une clé de test locale (ignorée par Git). Elle sert à vérifier que la construction produit les `.sig`. Elle ne sert **jamais** à publier.

### En cas de perte de la clé privée (ou de son mot de passe)

Les installations existantes ne pourront **plus jamais** se mettre à jour seules : elles refusent tout paquet qui n'est pas signé par la clé qu'elles connaissent. Leurs données ne sont pas touchées.

1. Générer une nouvelle paire : `cargo tauri signer generate -w ~/.tauri/ristreo.key`.
2. Remplacer la clé publique dans `tauri.conf.json` et les deux secrets GitHub.
3. Publier une version (`Y + 1`) dont les notes expliquent la situation.
4. Prévenir les utilisateurs par un autre moyen (site, e-mail) : ils doivent télécharger le nouveau paquet depuis la page des Releases et l'installer par-dessus l'ancien. Leurs données sont conservées : elles sont dans le dossier de données, et l'identifiant `fr.ristreo.desktop` ne change jamais.

En cas de **fuite** de la clé privée, procéder de la même façon, sans attendre : quelqu'un pourrait signer un faux paquet. Il ne pourrait toutefois le distribuer que par les Releases du dépôt.

## Limites connues

- Paquets Windows et macOS **non signés** (pas de certificat Authenticode ni de notarisation Apple) : SmartScreen ou Gatekeeper avertissent au premier lancement.
- `.deb` et `.rpm` : la mise à jour demande le mot de passe administrateur. Un binaire lancé hors paquet (`cargo tauri dev`) ne se met pas à jour : le bandeau propose « Télécharger ».
- Les Releases d'un dépôt **privé** ne se téléchargent pas sans jeton. Il faut un dépôt public, ou un second dépôt public réservé aux Releases. Dans ce cas, changer `DEPOT` (`src-tauri/src/mise_a_jour.rs`) et le point d'accès de `tauri.conf.json`, que le test `point_d_acces_https_vers_les_releases_du_depot` garde alignés.
