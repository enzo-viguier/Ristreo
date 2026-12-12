# J6 — Compte rendu

> Jalon exécuté en mode autonome le 12/12/2026, sur Linux. Statut : **livré**. Version **0.3.0** préparée en local (commit `chore: version 0.3.0`) : **aucun tag, aucun envoi, aucune Release**. Ils attendent l'accord de l'utilisateur.
>
> Prérequis vérifiés :
> - J5 terminé (`docs/jalons/J5-compte-rendu.md`, « Après le J5 ») et v0.2.1 publiée.
> - Lus : `docs/ameliorations.md` (P0, P2), DEVIS §9 et §10, FACTURE §10.
> - Taux du 1er semestre 2027 : toujours pas publiés à la date du jalon, donc rien à livrer avant le J6. Ils restent à livrer par une version corrective.

## Critères de fin

- [x] **`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` passent.**
  - Exécutés après le dernier commit de code : fmt sans écart, clippy sans avertissement, **363 tests verts, 1 ignoré** (l'appel réseau réel `recherche_reelle_par_siren`, déjà ignoré avant).
  - Clippy passe aussi pour la cible `wasm32-unknown-unknown` de l'interface.
- [x] **Un devis validé sans envoi n'est jamais affiché « Envoyé ». Après un e-mail, un `mailto:` ou « Marquer comme envoyé », il l'est.**
  - Stockage (`crates/ristreo-stockage/tests/j6.rs`) :
    - `dev9_devis_valide_sans_envoi_n_est_pas_envoye` ;
    - `dev9_devis_envoye_apres_email_ou_messagerie` (modes `smtp` et `messagerie`, c'est-à-dire le `mailto:`) ;
    - `dev9_marquer_comme_envoye_ajoute_un_envoi_manuel_au_journal` ;
    - `une_relance_ne_rend_pas_un_document_envoye` ;
    - `marquer_envoye_refuse_brouillon_et_facture`, `marquer_envoye_refuse_un_devis_deja_envoye_ou_accepte`.
  - Compléments écrits par `test-engineer` (`tests/j6_complement.rs`) : pas de mélange entre documents, filtres de liste avec l'alias SQL, base rouverte sans migration.
  - Libellé (`crates/ristreo-ui/src/composants.rs`) : `dev9_devis_valide_dit_envoye_seulement_apres_un_envoi`. Sans envoi : « Validé — à envoyer ». Avec envoi : « Envoyé le JJ/MM/AAAA ». L'expiration prime dans les deux cas.
- [x] **Aucune migration ; le journal reste en ajout seul.**
  - `git diff f4dfbe7..HEAD` ne touche ni `crates/ristreo-stockage/migrations/` ni `crates/ristreo-domaine/regles/`.
  - « Marquer comme envoyé » passe par `Base::journaliser_envoi` (insertion chaînée).
  - `verifier_journal` est vérifié après l'envoi manuel (`dev9_marquer_comme_envoye…`). Les tests de chaîne existants (`stockage.rs`, `j2.rs`, `j3.rs`, `j4.rs`) restent verts.
- [x] **Code INSEE inconnu : forme vide, et l'assistant refuse d'avancer.**
  - `src-tauri/src/recherche.rs` : `un_code_connu_par_forme`, `code_inconnu_ou_ambigu_donne_none`.
  - `crates/ristreo-ui/src/ecrans/profil.rs` :
    - `assistant_refuse_d_avancer_sans_forme_juridique` (`etape_bloquee`) ;
    - `forme_a_choisir_rien_n_est_enregistre` : le profil n'est pas enregistré tant que la forme manque, sinon la forme par défaut serait écrite.
  - Le contrôle vit dans l'interface : c'est elle qui sait que la forme n'a pas été déduite. Le test est donc natif dans `ristreo-ui`, comme le permettait `J6.md`.
- [x] **Sans SMTP, le texte ne promet pas de pièce jointe et le PDF est téléchargé.**
  - Texte : test `sans_smtp_le_dialogue_ne_promet_pas_de_piece_jointe` (`envoi.rs`).
  - Le PDF est écrit dans `Documents/Ristréo` **avant** l'ouverture du `mailto:` (commande `envoyer`, mode `messagerie`, inchangée depuis le J3), puis l'envoi est journalisé.
  - Rendu réel : **à vérifier par l'utilisateur** (ci-dessous).
- [x] **Test « pas de `window_event_listener` hors `util.rs` et `app.rs` » présent et vert.**
  - `crates/ristreo-ui/src/garde_fous.rs`, test `ecouteurs_de_fenetre_seulement_dans_util_et_app`.
  - Vérifié dans les deux sens : un appel ajouté pour l'essai dans `ecrans/carte.rs` fait échouer le test avec le message explicatif, puis l'essai a été retiré.
- [x] **`scripts/notes-de-version.sh v0.3.0` affiche la section de `NOUVEAUTES.md` ; le workflow échoue sans section.**
  - `scripts/notes-de-version.sh --exiger v0.3.0` affiche la section 0.3.0 et rend 0 (le tag n'existe pas : le script prend alors HEAD).
  - `--exiger v0.9.9` rend 1 avec `::error::NOUVEAUTES.md n'a pas de section « ## 0.9.9 »…`.
  - `publier.yml` appelle le script avec `--exiger`, et `outils/actionlint/actionlint .github/workflows/*.yml` ne signale rien.
  - L'étape « Notes de version » a été extraite du workflow et rejouée avec `bash -e` (shell par défaut de GitHub) : `v0.9.9` rend 1, `v0.3.0` rend 0.
  - Test automatique : `notes_de_version_utilisent_nouveautes_md_et_exiger_echoue_sans_section`.
- [x] **Échap et focus dans chaque dialogue : listés « à vérifier par l'utilisateur ».**

## Ce qui a été livré

1. **Statut d'un devis** :
   - `ResumeDocument::envoye_le`, calculé par une sous-requête sur le journal (`ENVOYE_LE`, `documents.rs`), avec la date du premier envoi de genre `document` ;
   - commandes `envoye_le` et `marquer_envoye` ;
   - le libellé est le même dans la liste, la fiche client (même tableau) et l'éditeur ;
   - éditeur : bandeau « Validé le … : non modifiable. Pas encore envoyé au client. » ;
   - devis à envoyer : « Envoyer par e-mail » devient l'action principale, avec à côté « Marquer comme envoyé » ; une fois envoyé, « Marquer accepté » devient l'action principale ;
   - entrée de palette « Marquer comme envoyé », masquée pour un devis expiré.
2. **Forme juridique** :
   - correspondances INSEE ;
   - option « À choisir… » avec un message, qui s'affiche d'abord comme une aide neutre puis en erreur après « Continuer » (dans Profil, en erreur d'emblée) ;
   - aide « Seul associé ? Choisissez EURL ou SASU. » quand la forme est SARL ou SAS.
3. **Envoi sans SMTP** : « Le PDF sera enregistré dans Documents › Ristréo : joignez-le à votre message. »
4. **Dialogues** (`Modal`) :
   - focus sur le premier élément actif, sinon sur le dialogue lui-même ;
   - un clic sur le voile ne sort plus le focus ;
   - le dialogue d'envoi passe au champ des destinataires une fois chargé.
5. **« Enregistré »** : `autosave` attend `Ok(true)` (écrit) ou `Ok(false)` (rien écrit). Profil, clients et Mélanges comparent avec l'état chargé ou dernièrement enregistré.
6. **Garde-fou des écouteurs** : test natif.
7. **Notes de version** :
   - `NOUVEAUTES.md` (sections 0.3.0 et 0.2.1) ;
   - script (`--exiger`, option inconnue refusée, titre `## X.Y.Z` ou `## vX.Y.Z`) ;
   - `publier.yml` ;
   - `docs/publier-une-version.md` ;
   - commande mise à jour dans `CLAUDE.md`, `DEVELOPPEMENT.md` et `DEVELOPMENT.md`.

## Choix faits (mode autonome)

| Sujet | Choix | Raison |
|---|---|---|
| Plan (tâche 1) | Écrit sans l'agent `rust-architect` (`docs/jalons/J6-plan.md`) | Le tableau « Décisions » tranchait déjà tout ce qui est structurant (aucune migration, statut stocké inchangé). Il ne restait que des choix d'emplacement. Le `code-reviewer` a relu l'ensemble ensuite. |
| Où calculer « au moins un envoi » | Sous-requête SQL dans les résumés + commande `envoye_le` pour l'éditeur | Un seul calcul, rien de stocké, réversible. |
| Date affichée | Date du **premier** envoi | « Envoyé le » dit quand le client l'a reçu la première fois. |
| Canal `mailto:` | Valeur `messagerie` **gardée** au lieu de `mailto` | Les journaux écrits depuis le J3 l'utilisent déjà : deux valeurs pour le même canal compliqueraient toute lecture. Écart à `J6.md`. |
| Canal « Marquer comme envoyé » | `manuel`, sans destinataire ni PDF ; refusé hors devis validé non envoyé | Décision de `J6.md`, durcie à la suite de la relecture. |
| Téléchargement du PDF | Pas compté comme un envoi | Télécharger ne prouve pas que le client l'a reçu. `J6.md` ne cite que l'e-mail, le `mailto:` et « Marquer comme envoyé ». |
| Code `1000` (entrepreneur individuel) | Aucune forme | L'INSEE ne distingue pas micro-entrepreneur et EI au réel : en déduire une serait faux une fois sur deux. |
| `5499` → SARL, `5710` → SAS | Gardés, avec l'aide « Seul associé ? Choisissez EURL ou SASU. » | Depuis 2020, la nomenclature ne distingue plus EURL (5498) ni SASU (5720). Une EURL est juridiquement une SARL, et une SASU une SAS. |
| SEL, SPFPL, fonds, SE (`5800`) | Aucune forme | Le sigle n'est pas celui de la variante la plus proche (SELARL ≠ SARL, SE ≠ SA). |
| Forme à choisir dans Profil | Profil non enregistré tant qu'elle manque | Sinon l'ancienne forme (micro par défaut) partait avec le reste (relecture `code-reviewer`). |
| Emplacement du PDF sans SMTP | `Documents/Ristréo` (commande existante) au lieu de Téléchargements | `J6.md` demande la commande existante. Le texte nomme le vrai dossier, sur l'avis de `ux-designer`. |
| Version | 0.3.0 en local (`scripts/version.sh`), sans tag | Décision de `J6.md` et consigne de l'utilisateur. |

## Relectures et suites

### `code-reviewer` (aucun point bloquant)

| Remarque | Suite |
|---|---|
| Forme « à choisir » affichée, mais l'ancienne forme enregistrée | **Corrigé** : pas d'enregistrement tant qu'elle manque, test `forme_a_choisir_rien_n_est_enregistre`. |
| Indicateur remis à vide après une écriture suivie d'un passage sans changement | **Corrigé** (`ecrit_total`). |
| Effet relancé à chaque frappe, réponses dans le désordre | **Corrigé** : `Memo` sur (document, verrouillé) et réponses périmées ignorées. |
| Palette : « Marquer comme envoyé » pour un devis expiré | **Corrigé** (`InfoEditeur::expire`). |
| Le stockage accepte un second envoi manuel | **Corrigé** + test. |
| Commentaire de `envoye_le`, fuseau horaire | **Corrigés** (commentaires). |
| Script : option mal tapée acceptée, titre `## vX.Y.Z` | **Corrigés**. |
| Classe de pastille déduite du texte | **Laissé** : le comportement est correct et le texte est centralisé dans une constante. À reprendre au J8 si les pastilles changent. |

### `ux-designer`

| Remarque | Suite |
|---|---|
| Ordre des boutons selon l'état | **Appliqué**. |
| Focus perdu après « Marquer comme envoyé » | **Corrigé** : focus sur l'action principale. Le même risque existe pour « Marquer accepté / refusé » (antérieur au J6) : noté pour J8, qui revoit ces boutons. |
| « téléchargé » → « enregistré dans Documents › Ristréo », paragraphe redondant | **Appliqué**. |
| Message de forme : ordre clair et raison | **Appliqué**. |
| Message neutre avant toute tentative | **Appliqué**. |
| NOUVEAUTES.md (puce sur les notes retirée, micro-entreprise, EURL / SASU) | **Appliqué**. |
| Bandeau en deux phrases, toast « noté comme envoyé aujourd'hui » | **Appliqué**. |
| Option « À choisir… » désactivée | **Appliqué**. |
| Pastille « À envoyer » au lieu de « Validé — à envoyer » | **Non appliqué** : `J6.md` fixe le libellé. À revoir au J8 avec l'éditeur. |
| « Marquer comme envoyé » à côté de « Marquer accepté » | **Non appliqué** : libellé fixé par `J6.md`. Harmonisation des trois boutons proposée au J8. |
| Annuler « Marquer comme envoyé » | **Non** : le journal est en ajout seul (FACTURE §10). |

### `test-engineer`

- 5 tests ajoutés dans `tests/j6_complement.rs`, commités tels quels ; aucun bug trouvé.
- Non couverts, comme l'agent le signale : le repli du script sur les commits (il faudrait un dépôt git temporaire avec des tags) et une base J5 figée (absente du dépôt ; la réouverture d'un fichier suffit puisqu'il n'y a aucune migration).

## Canaux d'envoi dans le journal (à signaler)

- Événement `envoi`, données JSON `Envoi { genre, mode, destinataires, objet, sha256_pdf, penalites }`, inchangées.
- `mode` vaut `smtp`, `messagerie` (lien `mailto:`, existant) ou `manuel` (nouveau ; `destinataires` vide, `objet` vide, `sha256_pdf` nul).
- Les entrées existantes restent lisibles sans conversion. `premiere_relance` ne compte toujours que `smtp`.

## Codes INSEE couverts (à signaler)

Source : nomenclature des catégories juridiques, version du 01/09/2022, https://www.insee.fr/fr/information/2028129 (`cj_septembre_2022.xls`).

| Codes | Forme |
|---|---|
| `5410` à `5460` et `5499` (toutes les SARL, sauf SEL et SPFPL) | SARL |
| `5498` (absent de la nomenclature actuelle) | EURL |
| `5710` | SAS |
| `5720` (absent de la nomenclature actuelle) | SASU |
| `55xx`, `56xx` (sauf `5520`, `5570`, `5585`, `5620`, `5670`, `5685`) | SA |
| `1000`, `5470`, `5485`, `5520`, `5570`, `5585`, `5620`, `5670`, `5685`, `5770`, `5785`, `5800` et tout autre code | aucune : à choisir |

## Écarts

- Valeur `messagerie` gardée au lieu de `mailto` (voir « Choix faits »).
- PDF enregistré dans `Documents/Ristréo`, et non dans Téléchargements (commande existante).
- Plan écrit sans l'agent `rust-architect`.
- **Commit `f537b18` au message « wip »** : erreur de manipulation pendant l'essai du script de notes. Il contient `NOUVEAUTES.md` et la première version du script. L'historique n'est pas réécrit (règle du projet) ; le commit suivant `7023be6` porte le vrai message (`build: notes de version tirées de NOUVEAUTES.md…`).
- Aucune dépendance ajoutée. Aucune migration. Aucune règle légale ni valeur datée changée. Aucun élément `[C]` utilisé. Aucun fichier déplacé ni supprimé.

## À vérifier par l'utilisateur

Dans l'application (`cargo tauri dev`), base de démonstration :

1. **Échap et focus dans chaque dialogue** : à l'ouverture, le focus est dans le dialogue (premier champ ou bouton principal), Tab y reste, et Échap le ferme en rendant le focus à l'élément d'origine. Pour chacun :
   - envoi par e-mail : ouvrir puis Échap **tout de suite**, pendant le chargement ; puis une fois chargé, le focus doit être dans « Destinataires » ;
   - validation d'un devis ;
   - encaissement d'une facture ;
   - nom du Mélange (« Enregistrer comme Mélange ») ;
   - suppression d'un brouillon ;
   - import CSV des clients.
2. **Devis** : valider un devis. La pastille indique « Validé — à envoyer » dans l'éditeur, dans la liste et dans l'historique de la fiche client, et « Envoyer par e-mail » est le bouton principal. Ensuite « Marquer comme envoyé » : la pastille passe à « Envoyé le 12/12/2026 », le toast apparaît, et le focus va sur « Marquer accepté ».
3. **Sans messagerie configurée** : le texte du dialogue d'envoi annonce le PDF enregistré dans Documents › Ristréo. « Ouvrir dans ma messagerie » écrit le PDF, ouvre la messagerie et montre le fichier. Le devis passe ensuite à « Envoyé le … ».
4. **Assistant** (base vide) : avec un SIREN de SAS, la forme est pré-remplie avec l'aide EURL / SASU. Avec un SIREN de société européenne ou d'entrepreneur individuel, l'écran affiche « À choisir… » et le message neutre ; « Continuer » le passe en erreur sans avancer.
5. **« Enregistré »** : ouvrir un Mélange, un client et l'assistant sans rien toucher, puis vérifier que l'indicateur reste vide.
6. Windows et macOS : non essayés.

## Ensuite

- `J7.md` relu et ajusté (voir sa section « Après le J6 »). **J7 non commencé.**
- Publication de la 0.3.0 : `git tag v0.3.0 && git push origin master v0.3.0`, puis vérifier le brouillon (`docs/publier-une-version.md`). **Seulement avec l'accord de l'utilisateur.**
