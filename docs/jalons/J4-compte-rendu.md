# J4 — Compte rendu

> Jalon exécuté en mode autonome le 08/12/2026, sur Linux. **Dernier jalon de la feuille de route : aucun jalon suivant n'est rédigé.**
> Statut : **fait**, avec une plateforme agréée **simulée** seulement. Le raccordement à une plateforme réelle reste à faire par l'utilisateur, ainsi que les vérifications manuelles listées en fin de document.
> Prérequis vérifié : J3 terminé (`docs/jalons/J3-compte-rendu.md`). Ni plateforme agréée choisie ni spécifications externes DGFiP fournies : le jalon s'est déroulé selon le plan B de `J4.md`.

## ⚠️ Point urgent

Le taux de pénalités BCE + 10 (`taux.penalites_bce_plus_10`, mention F-52) n'est saisi que jusqu'au **31/12/2026**. Sans le taux du 1er semestre 2027, **aucune facture à un professionnel ne pourra être validée à partir du 01/01/2027**. Le contrôle renvoie alors l'anomalie « règles ». À saisir dans l'écran Règles dès la publication du taux. Depuis ce jalon, un bandeau l'annonce sur Documents et Règles, avec un bouton « Saisir la nouvelle valeur » prérempli. Aucune valeur n'a été inventée.

## Critères de fin

| Critère | État | Preuve |
|---|---|---|
| fmt, clippy `-D warnings`, `cargo test --workspace` | ✅ | 331 tests passés, 0 échec, 1 ignoré (appel réseau réel, hérité du J1). L'interface compile pour la cible wasm. |
| Trait `PlateformeAgreee` dans le domaine, sans I/O ; implémentations hors du domaine | ✅ | `crates/ristreo-domaine/src/pa.rs` (types et trait, sans I/O). PA simulée dans `src-tauri/src/pa/simulee.rs` (commits `9fad189`, `b375f92`). |
| Facture B2B validée : déposée, statut reçu et historisé ; une coupure n'empêche ni la validation ni le rejeu | ✅ | Pompe (`src-tauri/src/pa/pompe.rs`) : `fac92_coupure_pendant_le_depot_validation_conservee_puis_rejeu` (deux coupures, délai respecté, dépôt, puis relève du statut « déposée »), `fac92_facture_b2b_avant_l_echeance_sans_pa_non_mise_en_file`, `fac93_releve_s_arrete_sur_une_erreur_temporaire`. Stockage (`tests/j4.rs`) : `fac92_depot_mis_en_file_dans_la_transaction_d_emission`, `fac92_depot_reussi_jamais_rejoue` (index unique partiel), `fac92_fichier_depose_identique_au_fichier_emis`, `fac92_pdf_altere_jamais_depose_echec_definitif`, `fac92_echec_temporaire_attend_puis_se_rejoue`, `fac92_delai_exponentiel_plafonne_a_6_h`, `fac92_echec_definitif_rejoue_par_une_nouvelle_operation`. |
| Statuts affichés et journalisés ; « encaissée » porte date et montants par taux | ✅ | `fac93_statut_recu_deux_fois_enregistre_une_fois_et_historique_ajout_seul`, `fac93_encaissement_passe_en_payee_et_journalise`, `fac93_encaissement_b2b_transmis_comme_statut_apres_depot`, `fac93_encaissement_d_une_facture_avec_avoir_limite_au_reste_du`, domaine `fac93_encaissement_ventile_par_taux_tva_comprise_arrondie`. Affichage : pastille et frise dans l'interface (`cfd5c19`), à vérifier visuellement. |
| E-reporting selon régime et périodicité ; rien en cas d'option sur les débits ou d'autoliquidation | ✅ | `crates/ristreo-domaine/tests/ereporting.rs` : `fac93_paiements_franchise_tous_les_2_mois_reel_normal_mensuel`, `fac93_reel_simplifie_periodicite_absente_signalee`, `fac93_aucun_paiement_declare_avec_option_debits`, `fac93_aucun_paiement_declare_en_autoliquidation`, `fac93_transactions_b2c_par_document_et_par_taux`, `fac93_avoir_dans_l_ereporting_des_transactions`, `fac93_facture_mixte_part_des_services_signalee`, `fac93_paiements_des_particuliers_signales_absents`, `fac93_ereporting_facultatif_31_08_2027_obligatoire_01_09_2027`. Transmission : `fac93_encaissement_b2b_puis_ereporting_transmis_par_la_pa_simulee`. |
| Annuaire : adresse trouvée par la PA simulée | ✅ | `pa_simulee_annuaire_trouve_l_adresse_du_client`. L'interface propose l'adresse et n'écrit rien sans confirmation. |
| Factures fournisseurs reçues, conservées sans modification ni suppression | ✅ | `fac11_facture_recue_conservee_sans_modification_ni_suppression` (UPDATE et DELETE refusés en SQL direct, relève idempotente, refus avec motif obligatoire), `export_contient_les_factures_recues`, `facture_recue_facturx_lue_et_illisible_conservee_sans_donnees`. |
| F-32, F-33, F-48, F-49 dans le XML des PME, veille et jour ; démonstrations validées | ✅ | `f32_f33_f48_f49_dans_le_xml_pme_veille_et_jour`, `f49_absente_en_franchise`, `f32_controle_bloquant_micro_et_pme_31_08_2027_et_01_09_2027`, `fac92_depot_obligatoire_pme_31_08_2027_et_01_09_2027`. `target/demo/pme-2027-08-31.pdf` et `pme-2027-09-01.pdf` : `scripts/valider-facturx.sh` → **52 OK, 0 échec**. |
| Secret d'API absent de la base et des journaux | ✅ | `secret_pa_absent_de_la_base_du_journal_et_des_erreurs` : une PA qui renvoie le secret dans son erreur ; le fichier SQLite et le WAL sont parcourus octet par octet. `secret_pa_absent_des_messages_et_du_reglage`. |
| Aucun texte légal, code, statut, taux ou seuil en dur | ✅ | Relecture complète par `code-reviewer` (`git diff 31f9b86..HEAD`) : « satisfait au sens strict ». Dates d'obligation, périodicités, exclusions, libellés de statut et alertes sont lus dans `regle` (lot `0009-j4.tsv`). Les codes `deposee`, `rejetee`… sont des clés internes, pas des codes DGFiP. Restent seulement des constantes techniques : délais de rejeu, 6 h, 5 min, 1 h, 20 Mo, 30 jours, 500 caractères. Les quatre règles de décision `[C]` signalées par la relecture sont devenues des règles datées (lot `0011-j4-decisions.tsv`, `9085c75`). |
| Raccordement à une PA réelle | ⏳ à faire par l'utilisateur | Aucune PA choisie. Cahier des charges de l'adaptateur : ADR 0005 (idempotence, traduction des codes, erreurs temporaires et définitives, aucun secret dans les messages). |
| `cargo tauri build --bundles deb` | ✅ | `target/release/bundle/deb/Ristréo_0.1.0_amd64.deb` (27,6 Mo). macOS et Windows : **non testés**. |

## Choix faits (mode autonome)

- **Plan et ADR** : `docs/jalons/J4-plan.md` (par `rust-architect`), ADR 0005 (raccordement à une PA) et ADR 0006 (pas de validateur EN 16931 embarqué au J4 : les crates Schematron disponibles demandent une version de Rust plus récente que celle du projet, ou sont trop jeunes).
- **PA simulée** : un module de `src-tauri`, pas une crate dédiée. Elle a besoin de `ristreo-documents` pour fabriquer les factures fournisseurs. Elle ne garde aucun état et elle est déterministe ; tous ses identifiants commencent par `SIM-`.
- **Modules du domaine** : `flux.rs` et `encaissement.rs` du plan sont réunis dans `ereporting.rs`, pour un seul module au lieu de trois.
- **Mise en file** : le dépôt est inséré dans la transaction d'émission, pour toute facture B2B française, à l'obligation ou dès qu'une PA est choisie. Sans PA avant l'échéance, rien n'est mis en file : une PA configurée plus tard ne redépose pas d'anciennes factures.
- **Pompe** : une seule à la fois, sans `tokio` (indicateurs atomiques et fil périodique toutes les 5 minutes). Le verrou de la base n'est jamais tenu pendant un appel. Les statuts sont relevés toutes les heures ou sur « Actualiser ». Une erreur de configuration est retentée automatiquement ; un refus définitif se rejoue à la main par une nouvelle opération.
- **« Payée » enrichi** : le statut existant ne change pas. Les encaissements sont dans une table à part ; la facture passe à « payée » quand le reste dû est soldé. Un particulier est refusé (périmètre v1, art. 286 CGI non tranché).
- **Taux de pénalités (dette J3)** : on garde les taux semestriels à saisir dans Règles, avec le bandeau « règles à renouveler » (fonction générique `regles_a_renouveler`). Reprendre le taux imprimé sur la facture n'a pas été retenu ; le choix est réversible sans migration.
- **Interface** (spécification `docs/jalons/J4-ecrans.md` par `ux-designer`, code par `frontend-dev`) :
  - navigation à 9 entrées (Ctrl+1 à Ctrl+9) avec badges ; Profil et Sauvegarde passent dans Paramètres et la palette Ctrl+K ;
  - bandeau permanent « plateforme simulée » ;
  - choix Test / Production masqué ;
  - confirmation avant d'encaisser, de répondre à une facture reçue, de transmettre un e-reporting ou d'oublier la plateforme.
- **Écarts de l'interface** :
  - quatre types du stockage sont recopiés en lecture seule dans `crates/ristreo-ui/src/pa.rs`, car l'interface ne dépend pas du stockage ;
  - le bouton « Rejouer les déclarations en échec » rejoue tout le lot, faute d'identifiant d'opération exposé par `ereportings` ;
  - les totaux de l'e-reporting sont additionnés côté interface, avoirs déduits (montants des avoirs positifs).

## Éléments `[C]` utilisés

| Élément | Ce qui a été rendu configurable |
|---|---|
| Liste et libellés des statuts (FACTURE §9.3), statut « acceptée » d'une facture reçue | Règles `libelle.statut_pa.*` (lot 0009) ; statuts après lesquels la relève s'arrête : règle `pa.statuts_finaux` (lot 0011). Codes internes à Ristréo, le code brut de la PA est conservé. |
| Date de l'e-reporting des GE/ETI | Règle `date.ereporting.eti_ge`. |
| Périodes calées sur le calendrier ; ventilation d'un encaissement au prorata, TVA comprise arrondie à 2 décimales | Règle `ereporting.periodes_calendaires` (lot 0011 ; « non » : calcul refusé, rien n'est supposé). La ventilation est modifiable par l'utilisateur à chaque encaissement. |
| Encaissement B2B français transmis comme statut « encaissée », pas en e-reporting | Règle `ereporting.encaissement_b2b_en_statut` (lot 0011 ; « non » : déclaré en e-reporting des paiements). |
| Association assujettie si elle a un n° de TVA ; secteur public hors périmètre (Chorus Pro) | Règle `flux.association_assujettie_si_tva` (lot 0011). Le secteur public reste hors périmètre v1 (code du domaine, `flux`) : aucun flux Chorus Pro n'est implémenté, il n'y a donc rien à configurer. |
| Architecture « solution compatible » (FACTURE §9.4) | ADR 0005. |
| Forme de l'adresse de l'annuaire simulé (le SIREN) | PA simulée seulement. |
| Alertes de l'interface (plateforme simulée, particuliers, périodicité des transactions) | Règles `alerte.*` du lot 0009. |

## Données des spécifications externes DGFiP

**Aucune utilisée** : elles ne sont pas dans le dépôt. Restent absents, sans rien inventer à leur place :
- les codes de statut officiels ;
- le format de l'e-reporting ;
- le codage structuré de F-48 et F-49, aujourd'hui en note du XML ;
- la liste des 34 données obligatoires ;
- les périodicités du réel simplifié et des transactions. Ces manques sont signalés à l'écran.

## Dépendances

Aucune nouvelle crate. `keyring`, `tauri-plugin-opener`, `sha2`, `lopdf` et `quick-xml` étaient déjà présents.

## Migrations (aucune destructive)

- **0009** : insère le lot `regles/0009-j4.tsv` (ajout seul, nouvelles clés seulement).
- **0010** (`migrations/0010_j4.sql`) : six tables en ajout seul (`operation_pa`, `tentative_pa`, `statut_pa`, `encaissement`, `ereporting`, `facture_recue`), protégées par des déclencheurs. Test `migration_0010_non_destructive_depuis_une_base_j3`.
- **0011** : insère le lot `regles/0011-j4-decisions.tsv` (ajout seul, quatre nouvelles clés `[C]`). Empreinte vérifiée par `lots_de_regles_0003_a_0011_jamais_modifies`.
- Aucune règle légale ni valeur datée existante modifiée. Le test du J3 `migration_0008_non_destructive_depuis_une_base_j2` retire aussi les tables du J4 pour simuler une base J2.

## Fichiers déplacés ou supprimés

- La fonction `sha256` de `src-tauri/src/envoi.rs` est déplacée dans `src-tauri/src/pa/mod.rs` (partagée).
- Aucun fichier supprimé.

## Dettes et points ouverts

- **Relecture `code-reviewer`** faite. Corrigés (`2bd0d09`, `de3c229`, avec tests) :
  - **bloquant**, double dépôt par un second rejeu ;
  - une opération illisible arrêtait toute la file ;
  - un « encaissée » saisi avant le dépôt n'était jamais transmis ;
  - une panique bloquait la pompe jusqu'au redémarrage ;
  - relève horaire sans fin après un encaissement émis ;
  - secret non retiré des erreurs de relève ;
  - entités XML (`&amp;`) tronquées dans les factures reçues ;
  - réveil de la pompe perdu entre deux tours.
- **Corrigés ensuite** (`9085c75`, avec tests) : redépôt automatique des factures quand on change de plateforme, relève limitée à la plateforme actuelle, curseur des factures reçues fondé sur l'ordre rendu par la PA (contrat documenté dans le trait), quatre choix `[C]` rendus configurables.
- **Restent de la relecture** :
  - mineurs : reste dû calculé à trois endroits (résultats identiques, testés), totaux d'e-reporting avec avoirs additionnés côté interface (affichage seulement), alerte `alerte.pa.depot_conseille` marquée `V` alors que c'est une rédaction Ristréo (lot jamais modifié : à corriger par un nouveau lot si besoin).
  - corrigés (`fix(stockage)` suivant) : déclaration listée deux fois après un rejeu, rejeu déclaration par déclaration (identifiant d'opération exposé), ventilation jamais négative.
- **Lecture de la file** : `operations_a_traiter` relit toutes les opérations à chaque tour. Le coût croît avec l'historique, à indexer si le volume grandit (`shortcut:` à poser lors de la relecture).
- **Événements de la pompe vers l'interface** non faits : l'interface recharge à l'entrée d'un écran, après une action et au retour sur la fenêtre.
- Déplacer dans le domaine les types partagés avec l'interface (`LigneFile`, `StatutHistorise`, `ResumeRecue`, `DeclarationEnregistree`).
- Lecture des factures reçues au format UBL : conservées, mais leurs données ne sont pas lues.
- Rien n'a été écrit pour le validateur EN 16931 embarqué (ADR 0006).

## À faire ou vérifier par l'utilisateur

1. **Avant le 01/01/2027** : saisir le taux de pénalités du 1er semestre 2027 dans Règles (sinon les factures B2B sont bloquées). Même chose pour les seuils de franchise 2027.
2. **Choisir une plateforme agréée** et obtenir un accès de test ; fournir les spécifications externes DGFiP. L'adaptateur sera alors écrit selon l'ADR 0005.
3. **Écrans du J4**, jamais lancés dans l'application :
   - navigation et badges, barre repliée (Ctrl+B) ;
   - Paramètres à sections et Plateforme agréée (choisir « Simulée », Tester, file d'envoi) ;
   - émission d'une facture B2B puis pastille « déposée » ;
   - dialogue Encaisser ;
   - Factures reçues : « Actualiser », ouvrir, refuser ;
   - E-reporting ;
   - annuaire dans la fiche client ;
   - bandeau des règles à renouveler ;
   - aperçu d'Apparence devis / facture ;
   - import CSV avec « Compléter ».
4. **Contrastes** des pastilles et des bandeaux en thème clair et sombre.
5. **Points restés en attente du J1 au J3** :
   - chronométrage du devis (moins d'une minute) et du parcours acompte → solde → avoir (moins de deux minutes) ;
   - rendu des 8 thèmes ;
   - messagerie SMTP réelle et trousseau sous Linux ;
   - validation des éléments `[C]` par un professionnel ;
   - macOS et Windows non testés.

## Après le J4 : retours de test (09/12/2026)

Corrections et ajouts faits à la demande de l'utilisateur pendant ses premiers essais.

- **Règle légale corrigée** : `taux.interet_legal.professionnels` valait 8,25 % au 2e semestre 2026, ce qui est le plancher des pénalités (3 × le taux légal). Le lot `0012-correction-interet-legal.tsv` (migration 12, ajout seul) le remplace par 2,75 % sur la même période (arrêté du 26 juin 2026). Cette clé n'entrait dans aucun calcul.
- **Saisie** : les espaces disparaissaient dans les champs texte facultatifs, et la virgule dans les montants (12,5 devenait 125). Corrigé dans `vide_en_none` et le composant `Champ`.
- **Conditions habituelles des devis** dans le profil (`Entreprise.devis_defaut`, JSON du profil, sans migration) : délai d'exécution, conditions de paiement, prix du devis, acompte ou arrhes, conditions ; copiées sur chaque nouveau devis.
- **Écran Règles** : une fiche par règle avec nom lisible, explication et source officielle (`crates/ristreo-ui/src/fiches_regles.tsv`, texte d'interface sans valeur légale). La saisie manuelle passe derrière « Saisie manuelle (avancé) ». Nouvelle commande `ouvrir_source`, limitée aux sites service-public.
- **Mises à jour** : [ADR 0007](../decisions/0007-mises-a-jour.md) (proposé). Le bouton « Installer » attend l'hébergement des versions et une clé de signature.
- **Aucune nouvelle dépendance.**

À vérifier par l'utilisateur : le nouvel écran Règles et son bandeau en thème clair et sombre, la section « Vos devis » du profil, la saisie de « 12,5 » et de textes avec espaces.
