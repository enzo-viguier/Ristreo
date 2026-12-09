# ADR 0007 — Mises à jour de l'application et des valeurs légales

- Date : 09/12/2026
- Statut : proposé. La partie « déjà en place » est livrée ; le bouton « Installer » attend l'hébergement des versions (prérequis ci-dessous).
- Contexte : les taux de pénalités et d'intérêt légal changent chaque semestre, les seuils de la franchise chaque année. On ne peut pas demander à l'utilisateur (un DJ, un artisan) de les trouver et de les saisir. Il ne doit pas non plus avoir à désinstaller, réinstaller et refaire sa configuration pour les recevoir.

## Déjà en place

1. **Les données ne sont jamais dans le dossier d'installation.** Base, logo et sauvegardes sont dans le dossier de données de l'utilisateur (`app_data_dir` de Tauri, sous Linux `~/.local/share/fr.ristreo.desktop/`). Installer une nouvelle version par-dessus l'ancienne, ou désinstaller puis réinstaller, garde le profil, les clients, les documents, les Mélanges et les règles saisies.
2. **Les valeurs légales voyagent avec l'application.** Chaque nouvelle valeur est un lot `crates/ristreo-domaine/regles/NNNN-*.tsv` inséré par la migration de même numéro au premier lancement de la nouvelle version (ajout seul, dans une transaction). Une valeur livrée pour la même période qu'une valeur saisie à la main l'emporte, car elle est ajoutée après.
3. **L'écran Règles le dit** : le bandeau annonce qu'une mise à jour apportera les valeurs, avec la source officielle de chacune ; la saisie manuelle reste possible si la mise à jour tarde.

## Décision proposée : mise à jour depuis l'application

1. **`tauri-plugin-updater` (v2)**. Au lancement, et seulement si l'utilisateur ne l'a pas désactivé, l'application lit un fichier `latest.json` sur un serveur HTTPS (version, notes, adresse et signature de chaque paquet). C'est le seul appel réseau automatique, et il ne transmet aucune donnée de l'utilisateur.
2. **Bandeau « Mise à jour disponible »** (version, résumé des nouveautés, nouvelles valeurs légales), avec un bouton **« Installer et redémarrer »**. Le paquet est téléchargé, sa signature est vérifiée avec la clé publique embarquée, puis il est installé et l'application redémarre.
3. **Copie de la base avant toute migration** : quand la version de la base est inférieure à celle de l'application, une copie est faite dans `sauvegardes/` avant de migrer. Il y a aujourd'hui une copie automatique par jour, mais elle est faite après l'ouverture, donc après la migration.
4. **Pas de canal séparé pour les règles** (téléchargement de lots sans nouvelle version) : il faudrait signer aussi ces données et maintenir un second serveur. À reconsidérer si les versions de l'application deviennent trop espacées par rapport aux changements de taux.

## Prérequis avant de l'activer

- **Hébergement des versions** : par exemple les « Releases » d'un dépôt GitHub, qui servent les paquets et `latest.json` en HTTPS.
- **Paire de clés de signature** (`cargo tauri signer generate`). La clé privée reste hors du dépôt (gestionnaire de secrets de l'intégration continue) ; sa perte empêche toute mise à jour des installations existantes.
- **Identifiant d'application figé** (`fr.ristreo.desktop`, `src-tauri/tauri.conf.json`). Le dossier de données en dépend : le changer après une première distribution ferait « perdre » leurs données aux utilisateurs (elles resteraient dans l'ancien dossier).
- **Formats de paquet** : vérifier au moment de l'activation lesquels le plugin sait mettre à jour sous Linux (AppImage à coup sûr ; `.deb` et `.rpm` selon la version du plugin). Pour un format non pris en charge, le bandeau propose le téléchargement du nouveau paquet au lieu du bouton « Installer ».

## Alternatives écartées

- **Mise à jour manuelle seule** (télécharger et réinstaller) : fonctionne déjà sans perte de données, mais personne ne pense à le faire tous les six mois.
- **Valeurs récupérées sur un site officiel au lancement** : pas d'API stable pour ces taux, et une valeur fausse imprimée sur une facture serait pire qu'un blocage.
