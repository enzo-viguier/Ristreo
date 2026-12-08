# J3 — Compte rendu

> Jalon exécuté en mode autonome le 08/12/2026, sur Linux (Ubuntu). Statut : **fait**, sous réserve des vérifications manuelles listées en fin de document.
> Prérequis vérifié : J2 terminé (`docs/jalons/J2-compte-rendu.md`). Les vérifications manuelles du J1 et du J2 restent à faire (voir la dernière section).

## Critères de fin

| Critère | État | Preuve |
|---|---|---|
| fmt, clippy `-D warnings`, `cargo test --workspace` | ✅ | 261 tests passés, 1 ignoré (appel réseau réel). L'interface compile pour la cible wasm. |
| Au moins 8 thèmes ; toutes les mentions présentes dans le PDF de chaque thème | ✅ | 8 thèmes : sobre, moderne, artisan, créatif, compact, élégant, classique, contrasté. `crates/ristreo-documents/tests/themes.rs` `f_mentions_aucun_theme_ne_masque_une_mention` : 8 thèmes × 2 réglages (défaut et extrêmes : colonnes masquées, polices et logo changés) × 10 démonstrations, texte extrait du PDF. Contrôle inverse : le test échoue si le bloc légal est retiré du modèle. Autres tests : `dev9_options_rendues_dans_chaque_theme`, `devis_unite_imprimee_meme_colonne_masquee`, `chaque_theme_du_domaine_a_son_fichier`, `theme_inconnu_rendu_en_sobre`. |
| Démonstrations Factur-X par thème validées par veraPDF et Mustang | ✅ | `cargo run -p ristreo-documents --example demo` puis `scripts/valider-facturx.sh` : **48 OK, 0 échec, aucun avertissement**. Les 8 factures `theme-*.pdf` passent veraPDF et Mustang, les 8 devis `devis-theme-*.pdf` (avec une option) passent veraPDF. Avec la date d'opération (BT-72), l'avertissement `ApplicableHeaderTradeDelivery` du J2 a disparu. `facturx_xml_joint_avec_chaque_theme` : le XML extrait est identique au XML généré. |
| Un document émis garde son thème | ✅ | `src-tauri/src/commandes.rs` `document_emis_garde_son_theme` : après un changement de thème du profil, l'aperçu SVG et le PDF stocké sont identiques, et le figé garde « moderne ». |
| Mélanges à variables | ✅ | `expression.rs` : `expression_priorites_et_parentheses`, `expression_decimal_0_1_plus_0_2_egal_0_3`, `expression_division_par_zero_refusee`, `expression_variable_inconnue_refusee`, `expression_trop_imbriquee_ou_trop_longue_refusee`, `expression_syntaxe_invalide_situee`. `melange.rs` : `melange_a_variables_quantite_arrondie_a_2_decimales`, `melange_a_variables_inchange_apres_modification_du_document`, `melange_erreur_sans_application_partielle`. |
| Options : hors total, exclues de l'acompte, seules les retenues facturées | ✅ | `crates/ristreo-domaine/tests/options.rs` : `options_hors_total_du_devis_sous_total_a_part`, `d52_acompte_du_devis_calcule_hors_options`, `dev9_options_retenues_seules_facturees_au_total`, `options_non_retenues_exclues_de_l_acompte_de_la_situation_et_du_solde`, `f07_facture_avec_ligne_optionnelle_bloquee`. En base (`crates/ristreo-stockage/tests/j3.rs`) : `dev9_options_retenues_immuables_apres_acceptation` (un déclencheur refuse toute modification en SQL direct), `dev9_options_invalides_refusees_sans_changer_le_statut`, `dev9_acceptation_partielle_refusee_en_bloc`. |
| CSV : export puis réimport sans perte ni doublon ; lignes invalides rapportées | ✅ | `tests/j3.rs` : `csv_export_puis_reimport_sans_perte_ni_doublon`, `csv_lignes_invalides_rapportees`, `csv_doublon_non_ecrase_sans_confirmation`, `csv_doublon_par_identifiant_avant_siren`, `csv_cellule_formule_neutralisee_et_restituee`, `csv_windows_1252_decode`, `csv_mal_forme_refuse_ou_rapporte_sans_panique`. |
| E-mail : serveur SMTP de test local, mot de passe absent, envoi journalisé | ✅ | `src-tauri/src/email.rs` : `envoi_smtp_contre_serveur_local` (faux serveur `TcpListener` ; pièce jointe, destinataires, mot de passe seulement dans `AUTH`), `transport_de_production_toujours_chiffre`, `destinataire_invalide_ou_absent_refuse_sans_envoi` (pas d'injection d'en-tête), `mot_de_passe_absent_de_la_base_et_du_journal`, `mailto_encode_et_tronque`. Journal : `f10_envoi_journalise_seulement_les_champs_attendus` (liste blanche des clés : ni corps ni secret), `f10_envoi_journalise_sans_corps_et_premiere_relance`. |
| Relances : factures échues, pénalités depuis les règles datées (veille et jour) | ✅ | `crates/ristreo-domaine/tests/relances.rs` : `fac3_penalites_veille_et_jour_du_changement_de_taux` (31/12/2026 : 10,19 € ; 01/01/2027 : 10,55 €), `fac3_penalites_sans_taux_pour_la_periode_montant_absent`, `f53_indemnite_40_absente_pour_particulier`, `fac3_particulier_interets_depuis_la_premiere_relance`, `fac3_courriel_relance_particulier_sans_interets_ni_indemnite`. En base : `factures_echues_hors_payees_et_annulees_par_avoir`, `fac3_relance_preparee_dans_la_messagerie_ne_vaut_pas_mise_en_demeure`. |
| Aucun texte légal, taux ou seuil en dur | ✅ | Relecture `code-reviewer` sur `784aae4..HEAD` : modèles d'e-mail, de relance, libellé des options et alerte FACTURE §9.2 sont dans le lot `0007-j3.tsv`, les taux et l'indemnité sont lus dans les règles datées. Restent dans l'interface ou le modèle quelques libellés sans portée légale (« Options HT », descriptions des thèmes). |
| Rendu des thèmes, couleur d'accent et contrastes | ⏳ à vérifier par l'utilisateur | Contraste garanti par le code : couleur des documents ≥ 4,5:1 sur blanc (`theme_couleur_contraste_insuffisant_refusee`), accent de l'interface ajusté automatiquement (tests de `accent.rs`). Relecture `ux-designer` faite (voir « Choix faits »). Seuls les thèmes « moderne », « élégant » et « classique » ont été regardés, en basse résolution. |
| `cargo tauri build --bundles deb` | ✅ | `target/release/bundle/deb/Ristréo_0.1.0_amd64.deb`. macOS et Windows : **non testés**. |
| `docs/jalons/J4.md` rédigé | ✅ | Dernier jalon de la feuille de route : il ne contient pas de tâche « rédiger J5 ». Soumis à l'utilisateur, non commencé. |

## Choix faits (mode autonome)

- **Plan et ADR** : plan d'architecture `docs/jalons/J3-plan.md` (par `rust-architect`), ADR 0003 (thèmes) et ADR 0004 (e-mail et secret SMTP).
- **Emplacement des thèmes** : `modeles/<nom>.typ` à côté de `modeles/commun.typ`, et non `modeles/themes/<nom>.typ` comme le proposait le tableau de J3. Le résolveur Typst embarqué est plus simple sans sous-dossier ; l'effet est le même.
- **Structure des thèmes** : un thème ne fournit qu'un dictionnaire de style. La mise en page et le bloc légal (`pied-legal`, en taille 8 pt et encre foncée, que le thème ne règle pas) sont dans `commun.typ`. Un thème inconnu (document ancien) est rendu en « sobre ».
- **Thème figé** : `Entreprise::theme` est copié dans le figé avec le vendeur, à l'émission. Aucune migration : le profil et le figé sont en JSON avec valeur par défaut.
- **Unité toujours imprimée** : si la colonne Unité est masquée, l'unité passe dans la cellule Quantité. Ce choix découle du décompte détaillé exigé sur le devis (DEVIS), relevé par `ux-designer`.
- **Signature du devis** : le bloc d'acceptation est placé juste après les totaux, avant les mentions, pour qu'il ne parte pas seul en page 2.
- **Options** : les positions retenues sont dans une colonne `document.options_retenues`, posée dans la même requête que le passage envoyé → accepté, puis rendue immuable par un déclencheur. Le devis émis et son figé ne changent pas.
- **Pénalités** : calculées jour par jour avec le taux valable ce jour-là, avec un seul arrondi sur la somme, sans jamais être facturées. Sans taux pour une partie de la période, aucun montant n'est affiché, et l'écran renvoie aux Règles. Un taux illisible est traité comme manquant.
- **Mise en demeure d'un particulier** : c'est la première relance **envoyée par Ristréo (SMTP)**. Une relance préparée dans la messagerie de l'utilisateur n'est pas vérifiable, et l'interface dit qu'elle ne vaut pas mise en demeure (relevé par `code-reviewer` et `ux-designer`).
- **E-mail** : SMTP de l'utilisateur, TLS implicite ou STARTTLS seulement. Mot de passe dans le trousseau du système, sans repli en clair. Le journal (événement `envoi`) est écrit après l'envoi ; s'il échoue, l'utilisateur est prévenu de ne pas renvoyer. Si le serveur ou le compte change, l'ancien secret est retiré du trousseau.
- **CSV** : doublons recherchés par priorité de clé (identifiant, puis SIREN, puis nom normalisé). « Remplacer » remplace toute la fiche ; l'interface le dit (« les cases vides effacent la valeur »). Une fusion champ par champ n'a pas été faite.
- **Tests du stockage** : aides partagées déplacées de `tests/j2.rs` vers `tests/commun/mod.rs`.
- **Commits de l'interface** : variables des Mélanges et options de devis sont dans un même commit (`d45577b`), car ils touchent les mêmes fichiers.
- **Corrections après relectures** :
  - `ux-designer` : Entrée dans le dialogue d'envoi n'envoie plus le message, et Entrée sur une case à cocher ne valide plus un dialogue. Boutons désactivés après un envoi. Récapitulatif avant import. Libellés et accessibilité (annonces des lecteurs d'écran, `colspan`, port SMTP).
  - `code-reviewer` : priorité de l'identifiant pour les doublons CSV, BOM d'un fichier non UTF-8, erreurs d'envoi non masquées, trousseau appelé hors des fils de l'interface.

## Éléments `[C]` utilisés

| Élément | Ce qui a été rendu configurable |
|---|---|
| Modèles d'e-mail (devis, facture) et de relance, libellé du bloc d'options | Règles datées du lot `0007-j3.tsv` (`modele.email.*`, `modele.relance.*`, `libelle.options`), à modifier dans l'écran Règles. |
| Présentation des options (hors total, sous-total à part) ; montant D-52 imprimé calculé hors options ; options retenues incluses dans un acompte demandé après acceptation | Comportement du domaine, documenté dans le plan ; libellé configurable. |
| Point de départ des pénalités (lendemain de l'échéance) ; calcul par période de taux et arrondi unique ; mise en demeure d'un particulier assimilée à la première relance SMTP | Taux et indemnité en règles datées ; le reste est du code, signalé ici. |
| Secteur public et associations traités en professionnels (hérité du J1) | Inchangé. |
| Colonnes masquables (unité reportée, description, n° de ligne) ; seuil de contraste 4,5:1 (choix d'accessibilité, pas une règle légale) | Réglages du thème ; seuil `CONTRASTE_MIN`. |

## Dépendances ajoutées

| Crate | Version | Où | Raison |
|---|---|---|---|
| `lettre` | 0.11.25 (sans fonctionnalités par défaut ; `smtp-transport`, `builder`, `hostname`, `rustls`, `aws-lc-rs`, `rustls-platform-verifier`) | src-tauri | Envoi SMTP chiffré, sans OpenSSL (vérifié : `openssl-sys` absent). |
| `keyring` | 4.2.0 | src-tauri | Mot de passe SMTP dans le trousseau (Keychain, Gestionnaire d'identification, Secret Service). |
| `tauri-plugin-opener` | 2.7.3 | src-tauri | Ouverture du lien `mailto:` et du dossier du PDF, appelée depuis Rust uniquement ; aucune permission JavaScript ajoutée. |
| `csv` | 1.4 | stockage | Lecture et écriture CSV (déjà présent dans `Cargo.lock` via Typst). |
| `sha2` | 0.11 | src-tauri | Empreinte du PDF journalisée (déjà utilisée par le stockage). |

## Migrations (aucune destructive)

- **0007** : insère le lot `regles/0007-j3.tsv` (modèles d'e-mail et de relance, libellé des options, alerte FACTURE §9.2). Ajout seul.
- **0008** (`migrations/0008_j3.sql`) : colonnes `ligne.optionnelle` (défaut 0) et `document.options_retenues`, déclencheur `document_immuable_j3`, table `reglage` (configuration SMTP sans secret), index `journal_document`. Test `migration_0008_non_destructive_depuis_une_base_j2` : une base ramenée à la version 7 migre, et les figés comme le journal restent identiques.
- Aucune règle légale ni valeur datée existante modifiée : nouvelles clés seulement.

## Fichiers déplacés ou supprimés

- Aides des tests du stockage déplacées de `crates/ristreo-stockage/tests/j2.rs` vers `crates/ristreo-stockage/tests/commun/mod.rs`.
- `crates/ristreo-documents/modeles/sobre.typ` réécrit : il ne contient plus que le style, la mise en page est passée dans `commun.typ`.
- Aucun fichier supprimé.

## Dettes et points ouverts

- **Taux de pénalités** : le lot 0002 ne couvre que le 2e semestre 2026. Pour une facture échue avant le 01/07/2026, ou au-delà du 31/12/2026, aucun montant n'est affiché tant que le taux du semestre n'est pas ajouté dans l'écran Règles. Une alternative relevée par `code-reviewer` serait de reprendre le taux imprimé sur la facture (F-52). Elle n'a pas été retenue : à trancher par l'utilisateur.
- **Import CSV** : une seule adresse par usage est exportée (l'écran client n'en saisit qu'une). « Compléter la fiche existante » (fusion) n'est pas proposé.
- **Interface** : pas de colonne Formule dans l'éditeur de document (les formules vivent dans les Mélanges) ; l'aperçu d'Apparence montre seulement la page 1 d'un devis d'exemple.
- **Suggestions `ux-designer` non faites** : Relances plus haut dans la navigation, avec un badge ; pastilles de couleur au lieu des codes hexadécimaux ; thème « contrasté » plus distinct de « classique » ; aperçu facture et devis dans Apparence ; bouton « Afficher le dossier » après l'export des clients.
- **Tests encore faibles** : `transport_de_production_toujours_chiffre` vérifie la construction, pas les paramètres TLS. Le test « aucune mention masquée » vérifie la présence du texte, pas sa visibilité : celle-ci est garantie par la structure (couleur et taille fixes dans `pied-legal`).
- Le chevauchement d'un logo centré avec l'en-tête du thème « élégant » n'est pas vérifié (les démonstrations n'ont pas de logo).

## À vérifier par l'utilisateur

1. **Rendu des 8 thèmes** : ouvrir `target/demo/theme-*.pdf` et `devis-theme-*.pdf` (régénérables par `cargo run -p ristreo-documents --example demo`). Regarder la lisibilité, le bloc des options et la signature avec les totaux, et un logo dans chacune des 3 positions.
2. **Profil → Apparence** : l'aperçu se met à jour pour chaque thème, une couleur trop claire est refusée, les vignettes sont utilisables au clavier.
3. **Mélanges** : une formule fausse (ex. `surface * (2`) affiche l'erreur à sa position. Appliquer un Mélange à variables depuis un devis.
4. **Devis avec options** : case « Option », sous-total à part, dialogue d'acceptation (Entrée sur une case ne valide plus), « Options retenues » affichées ensuite.
5. **Clients** :
   - Export dans `Documents/Ristréo`.
   - Import avec doublons et rejets, puis d'un CSV enregistré par Excel (Windows-1252).
6. **Messagerie** :
   - Enregistrement, puis message d'essai contre votre vrai serveur.
   - Sous Linux, comportement sans trousseau (GNOME Keyring ou KWallet requis).
   - Envoi d'une facture et d'une relance ; alerte B2B affichée ; « Ouvrir dans ma messagerie ».
7. **Couleur d'accent** : essayer un jaune pâle et un bleu très foncé en thème clair et sombre.
8. **Navigation** : Ctrl+9 ouvre Relances ; vérifier la barre latérale à 9 entrées, en mode replié.
9. **Points restés en attente du J1 et du J2** :
   - Parcours chronométrés : devis courant en moins d'une minute, acompte → solde → avoir en moins de deux minutes.
   - Premier lancement.
   - Jauges et dialogues du J2.
   - Éléments `[C]` et BR-E-02 à faire valider par un professionnel.
   - Seuils de franchise 2027 à saisir dès leur publication.
