# J7 — Compte rendu

> Jalon exécuté en mode autonome le 12/12/2026, sur Linux. Statut : **livré**. Version **0.4.0** préparée en local (commit `chore: version 0.4.0`) : **aucun tag, aucun envoi, aucune Release**. Ils attendent l'accord de l'utilisateur.
>
> Prérequis vérifiés :
> - J6 terminé (`docs/jalons/J6-compte-rendu.md`) et 0.3.0 publiée par l'utilisateur.
> - Lus : `docs/ameliorations.md` (constat principal, P1 Documents, Navigation, Paramètres, E-reporting, Factures reçues), FACTURE §0.
> - Taux du 1er semestre 2027 : toujours pas publiés à la date du jalon. Ils restent à livrer par une version corrective.

## Critères de fin

- [x] **`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` passent.**
  - Exécutés après le dernier commit de code : fmt sans écart, clippy sans avertissement (natif et `wasm32-unknown-unknown`), **385 tests verts** (363 au J6), 1 ignoré (appel réseau réel, déjà ignoré avant).
- [x] **`regle_concerne` testée** (`crates/ristreo-domaine/tests/affichage.rs`) :
  - `regle_concerne_seuils_affiches_en_franchise` ;
  - `regle_concerne_seuils_masques_au_reel_normal` (dont un passage en franchise prévu plus tard : seuils de nouveau affichés) ;
  - `regle_concerne_sans_regime_ou_cle_inconnue_affichee` ;
  - `regle_concerne_batiment_et_taille`, `regle_concerne_date_reception_pour_toutes_les_tailles`.
- [x] **E-reporting masqué le 31/08/2027 et visible le 01/09/2027 pour une PME** : `ereporting_masque_la_veille_et_visible_le_jour_pour_une_pme` ; même chose pour une ETI au 31/08/2026 et au 01/09/2026 (`…_pour_une_eti`).
- [x] **Aucune date de la réforme écrite en dur dans l'interface** : vérifié par `code-reviewer`. Les dates viennent de `date.reception_electronique` (nouvelle, lot 0013), `date.emission_electronique.*` et `date.ereporting.*`. Le verbe (« depuis » ou « à partir du ») dépend du jour (`depuis_ou_a_partir`).
- [x] **Aucun changement des PDF** : aucun fichier de `crates/ristreo-documents` ni de modèle Typst touché ; les tests des mentions et des thèmes passent sans modification.
- [ ] **Tous les écrans accessibles par la palette et les raccourcis** : à vérifier par l'utilisateur. Preuves côté code :
  - Ctrl+1 à Ctrl+9 et la palette passent toujours par `entrees_navigation` (inchangée, sauf Paramètres qui ouvre désormais la section Entreprise) ;
  - tests `chaque_ecran_garde_son_raccourci` et `essentiel_en_haut_conditionnels_en_bas` (`crates/ristreo-ui/src/etat.rs`).
- [ ] **Rendu, tons du bandeau et ordre des Paramètres** : à vérifier par l'utilisateur. **Pas de captures** : l'application Tauri n'a pas pu être lancée dans la session. `ux-designer` a relu le code de vue et les textes à la place (voir « À vérifier par l'utilisateur »).
- [x] **`scripts/notes-de-version.sh --exiger v0.4.0`** : affiche la section 0.4.0, code de retour 0 (vérifié après le commit de la documentation).
- [x] **Garde-fou des écouteurs** : `ecouteurs_de_fenetre_seulement_dans_util_et_app` vert, aucune exception ajoutée (aucun nouvel écouteur de fenêtre).

## Ce qui a été livré

| Tâche | Commit |
|---|---|
| 1. Maquettes, validées par `ux-designer` (`docs/jalons/J7-maquettes.md`, 11 changements retenus, 1 non retenu) | `docs(jalons): maquettes du J7…` |
| 2. Domaine : `regle_concerne`, `ereporting_visible`, lot 0013 | `feat(domaine): règles qui concernent l'entreprise…` |
| 3. Ligne des règles sur Documents | `feat(ui): règles à renouveler en une ligne…` |
| 4. Barre latérale | `feat(ui): barre latérale en deux groupes…` |
| 5. Factures reçues sans plateforme | `feat(ui): Factures reçues sans plateforme…` |
| 6. Paramètres | `feat(ui): Paramètres réordonnés…` |
| 7. Messages d'en-tête, aide de la grille | `feat(ui): messages d'en-tête en une phrase…` |
| 8. Relectures | `fix(ui): relectures du J7…`, `test(stockage): migration 13…` |
| 9. Documentation, version | `docs: nouveautés 0.4.0…`, `chore: version 0.4.0` |

- **Ligne des règles** (`BandeauRegles`, `crates/ristreo-ui/src/ecrans/regles.rs`) :
  - neutre au-delà de 7 jours, masquable jusqu'au lendemain ;
  - orange à 7 jours ou moins, avec « dans N jours » / « demain » dans le texte (WCAG 1.4.1) ;
  - rouge quand une valeur manque déjà (« Facturation bloquée : … manquent depuis le … »), `role="alert"`.
  - Une mise à jour disponible est citée, avec « Voir la mise à jour ». Le détail règle par règle est désormais `DetailRegles`, sur l'écran Règles seulement.
- **Barre latérale** : Documents, Clients, Carte, Factures reçues ; Relances (s'il y a une facture échue) et E-reporting (à sa date) en bas du bloc ; « Plus… » repliable pour le reste. Le badge de Règles est la date courte du prochain changement (« 1er janv. »), porté par « Plus… » quand le groupe est fermé. Il est absent tant que la ligne de Documents est affichée.
- **Paramètres** : Entreprise, Messagerie, Sauvegarde, Mises à jour, Plateforme agréée, Interface.
  - Plateforme agréée : calendrier de la réforme, et une case « Afficher E-reporting dans le menu dès maintenant » avant la date.
  - La file d'envoi est masquée seulement si aucune plateforme n'est choisie et que rien n'attend.
  - Sauvegarde : libellés lisibles, avec le nom du fichier au survol. Nouvelle commande `ouvrir_dossier_sauvegardes` (opener côté Rust : aucune capacité ajoutée).
- **En-têtes** : composant `Intro` (une phrase, `<details>` « En savoir plus »), utilisé par Relances, Carte, Mélanges, E-reporting et Plateforme agréée.

## Choix faits (mode autonome)

- **Clés rattachées au profil** (`regle_concerne`) :
  - franchise : `franchise.*`, `alerte.franchise.*`, `tva.franchise.*`, `mention.tva.franchise` et `ereporting.paiements.periodicite_mois.franchise`. Concernées si l'entreprise est en franchise au jour, y passe plus tard, ou n'a déclaré aucun régime ;
  - bâtiment : `mention.batiment.*`, selon `activite_batiment` ;
  - taille : clés finissant par `.pme_micro` ou `.eti_ge`.
  - **Laissées « concernées par défaut »** : les taux de pénalités et d'intérêt légal (le profil ne dit pas si l'entreprise facture des professionnels), et toute autre clé.
  - Sans profil enregistré, rien n'est filtré.
- **Réglages d'interface ajoutés**, stockés dans `localStorage` comme le thème ou la densité (pas en base, donc pas d'`autosave`) :
  - `ristreo.bandeau_regles` (jour du masquage) ;
  - `ristreo.nav_plus` (groupe ouvert) ;
  - `ristreo.ereporting_tot` (E-reporting affiché plus tôt) ;
  - `ristreo.aide_grille` (nombre d'ouvertures de l'éditeur).
  - Ce sont des préférences de poste, effacées sans conséquence. Le contrat `Ok(true/false)` de l'enregistrement automatique ne les concerne pas.
- **Nouvelle règle datée** pour la date de réception (FACTURE §0, `[V]`), plutôt qu'une date déduite de `date.emission_electronique.eti_ge` : même valeur aujourd'hui, mais pas le même sens.
- **Bouton « Plus… »** quand l'écran ouvert est dans le groupe : groupe forcé ouvert, bouton `aria-disabled` (toujours focalisable), clic ignoré, raison au survol.
- **Badge de date** : texte court affiché, date en toutes lettres pour les lecteurs d'écran ; « facturation bloquée » en rouge.
- **Ligne rouge** : « Facturation bloquée » gardé. `ux-designer` proposait « Impossible de valider un document », mais le blocage (taux de pénalités, F-52) touche les factures, pas les devis.

## Écarts par rapport à `J7.md`

- « Avant une mise à jour de Ristréo — … » au lieu de « Avant la mise à jour 0.2.1 » : le nom du fichier porte le numéro de schéma (`-avant-migration-vN`), pas la version de l'application.
- Détail des en-têtes en `<details>` plutôt qu'en dialogue : plus simple, accessible au clavier sans code.
- Factures reçues : bouton « Voir les plateformes » plutôt que « Choisir une plateforme », et « Le raccordement à une plateforme réelle n'est pas encore disponible » (aucune promesse de date).
- Raccourcis de la barre affichés au survol et au focus seulement : c'était déjà le cas, rien à changer.
- Captures de la tâche 8 et `docs/captures/editeur.png` : non faites (application non lançable ici). L'éditeur n'a changé que d'une ligne d'aide.

## Éléments `[C]` utilisés

- `date.ereporting.eti_ge` (lot 0009, `[C]`, déjà configurable) : sert à `ereporting_visible` pour les ETI et grandes entreprises. Aucune nouvelle valeur `[C]`.

## Dépendances, migrations, règles

- **Aucune nouvelle dépendance.**
- **Migration 13** (non destructive, ajout seul) : lot `crates/ristreo-domaine/regles/0013-reception.tsv`, une ligne `date.reception_electronique` = 2026-09-01, du 01/01/2000 sans fin, `[V]`. Tests : base neuve, base v12 migrée sans doublon, empreinte du lot figée (`crates/ristreo-stockage/tests/j7.rs`).
- **Règles légales** : aucune valeur existante changée. Une valeur datée ajoutée (ci-dessus), et sa fiche dans `crates/ristreo-ui/src/fiches_regles.tsv`.
- **Fichiers déplacés ou supprimés** : aucun. Composant renommé : l'ancien `BandeauRegles` (liste détaillée) s'appelle `DetailRegles` ; `BandeauRegles` est la nouvelle ligne.

## Relectures

- **`code-reviewer`** :
  - corrigé : la barre se reconstruisait à chaque changement d'écran (perte du focus) ; « Plus… » désactivé hors du parcours clavier ; profil absent filtré comme une micro-entreprise ; E-reporting masqué sans profil ; helper de date dupliqué ; promesse de livraison dans un texte.
  - non repris : clonage des règles à chaque calcul (négligeable aujourd'hui, reporté au J8).
- **`ux-designer`** (sur le code, sans captures) :
  - corrigé : `aria-disabled`, date en toutes lettres et « facturation bloquée » dans les noms accessibles ; « ? (hors d'une case) » ; texte rouge avec mise à jour ; phrase sur le trousseau remise sous « En savoir plus » ; « 9 h 05 » ; infobulle et message de vérification de l'historique ; « Plus… » sorti de sa liste d'un élément ; fond rouge pâle pour la ligne bloquée.
  - non repris : ligne `role="status"` recréée quand `maj` ou le masquage change (annonce possible en double ; reporté au J8).
- **`test-engineer`** : 8 tests ajoutés (ETI la veille et le jour, réception pour toutes les tailles, migration 13, seuils 8 et 7 jours, navigation, noms de sauvegarde invalides). Aucun défaut trouvé.

## À vérifier par l'utilisateur

Lancer `cargo tauri dev` sur la base de démonstration (SAS au réel), thèmes clair et sombre, fenêtre de 1280 px :
1. **Documents** : une seule ligne « N valeurs légales changent le 1er janvier 2027 » (sans les seuils de franchise). « Masquer jusqu'à demain » la fait disparaître, et le focus va au titre.
2. **Barre latérale** :
   - Relances seulement avec une facture échue ;
   - E-reporting absent avant le 01/09/2027 (la case de Paramètres › Plateforme le fait apparaître) ;
   - « Plus… » s'ouvre et se ferme, et reste dans le même état après redémarrage ;
   - le badge « 1er janv. » est lisible ;
   - barre repliée (Ctrl+B) : « ⋯ » seul ;
   - après un clic sur une entrée, le focus reste dans la barre.
3. **Raccourcis** : Ctrl+1 à Ctrl+9 et la palette ouvrent chaque écran, y compris quand « Plus… » est fermé.
4. **Factures reçues** sans plateforme : texte et bouton « Voir les plateformes ».
5. **Paramètres** : l'ordre ; le calendrier de la Plateforme ; la sauvegarde (libellés, « Ouvrir le dossier » ouvre bien le gestionnaire de fichiers) ; radios et cases en caramel.
6. **En savoir plus** : lisibilité et contour au focus.
7. **Aide de la grille** : affichée aux 3 premières ouvertures de l'éditeur, puis plus.
8. Le chronométrage et les vérifications manuelles des jalons précédents restent en attente (voir leurs comptes rendus).

## Reporté au J8

Recopié dans `docs/jalons/J8.md` (« Après le J7 »).
