# J2 — Compte rendu

> Jalon exécuté en mode autonome le 08/12/2026, sur Linux (Ubuntu). Statut : **fait**, sous réserve des vérifications manuelles listées en fin de document.
> Prérequis vérifié : J1 terminé (`docs/jalons/J1-compte-rendu.md`). Les vérifications manuelles du J1 restent à faire (voir la dernière section).

## Critères de fin

| Critère | État | Preuve |
|---|---|---|
| fmt, clippy `-D warnings`, `cargo test --workspace` | ✅ | 198 tests passés, 1 ignoré (appel réseau réel). Compilation et clippy wasm de l'interface passent. |
| Cas de FACTURE §18 au vert, dont « seuil majoré dépassé » et « acompte puis solde » | ✅ | `crates/ristreo-domaine/tests/cas_facture_18.rs` : `seuil_majore_depasse_en_cours_d_annee_tva_des_le_depassement`, `acompte_30_pourcent_puis_solde_solde_deduit_l_acompte_reference` (en plus des cas du J1). En base : `crates/ristreo-stockage/tests/j2.rs` `seuil_majore_depasse_bloque_en_base_la_facture_qui_le_franchit`, `acompte_puis_solde_en_base_solde_perime_refuse`. |
| Chaque case de FACTURE §17 testée, dont avoir et XML valide | ✅ | Avoir : `tests/avoirs.rs` `f17_avoir_sans_reference_a_la_facture_d_origine_bloque`. XML valide : pas de validateur embarqué (décision du tableau, ADR 0002) ; preuve par les règles critiques vérifiées par le domaine (`br_e_02_…`, déductions, avoir) et par Mustang sur chaque cas de démonstration (ligne suivante). |
| Démonstrations Factur-X dans `target/demo/` validées par veraPDF **et** Mustang | ✅ | `cargo run -p ristreo-documents --example demo` puis `scripts/valider-facturx.sh` : **24 OK, 0 échec**. Factures : micro-franchise, sas-b2b (remise de ligne 15 % et remise globale), particulier, btp-autoliquidation, acompte (386), situation (déduit l'acompte), solde (deux déductions, BG-3 répété, remise du devis), avoir partiel (381). Devis : PDF/A-3b seul. Plus `target/facturx/{a,b,c}.pdf` du J0. Avertissement Mustang connu sur chaque fichier : `ApplicableHeaderTradeDelivery` vide (sans effet sur la validité). |
| Facture validée par l'application : XML extrait = XML stocké = XML régénéré | ✅ | `src-tauri/src/commandes.rs` (test d'intégration du parcours) et `src-tauri/src/facturation.rs` `acompte_solde_puis_avoir_partiel_depuis_un_devis_accepte` (acompte, solde, avoir : XML joint au PDF = XML stocké ; avoir en 381 avec BG-3 vers le solde). |
| Avoir : série `A` continue, référence figée, origine inchangée | ✅ | `tests/j2.rs` `f07_avoirs_serie_a_continue_reference_figee_origine_inchangee`, `f07_second_avoir_au_dela_du_reste_refuse_sans_consommer_de_numero`, `f07_genre_et_lien_d_un_avoir_emis_immuables_en_base`, `f07_avoir_total_d_un_solde_et_cumul_du_devis_controle_a_l_emission`. |
| Sauvegarde puis restauration ; refus si journal altéré | ✅ | `tests/j2.rs` `f10_sauvegarde_puis_restauration_journal_verifie_documents_identiques` (figé, PDF et XML identiques, base neuve et base d'origine), `f10_restauration_refusee_si_le_journal_est_altere`, `f10_restauration_d_une_copie_anterieure_a_des_pieces_emises_refusee`, `f10_copie_d_une_base_j1_controlee_avant_restauration`. |
| Export complet | ✅ | `tests/j2.rs` `f11_export_complet_pdf_xml_donnees_journal` : un PDF par document émis, un XML par facture et avoir, `donnees.json`, `journal.json`, logos figés, `LISEZMOI.txt`. |
| Aucun texte légal, taux ou seuil en dur | ✅ après correction | Relecture `code-reviewer` sur `7442db9..786afed`. Libellés d'acompte, de situation et de déduction, mentions d'avoir et d'avenant, alerte de franchise, règle d'activité mixte et durée de conservation : tous en règles datées (lots `0004-j2.tsv`, `0005-conservation.tsv`). Interface et `LISEZMOI.txt` lisent `conservation.duree_ans`. Points corrigés : le message BR-E-02 présentait un élément `[C]` comme certain (reformulé) ; l'échéance « 1er janvier suivant » et les messages d'alerte de la franchise étaient dans `franchise.rs` (sortis vers le lot `0006-franchise.tsv`, migration 0006, test `f41_messages_d_alerte_lus_dans_les_regles` et veille/jour `f41_annee_d_effet_lue_dans_report_annees_veille_et_jour_du_changement`). |
| Parcours manuel acompte → solde → avoir partiel < 2 min | ⏳ à vérifier par l'utilisateur | Préparé : sur un devis accepté, bouton « Facturer… » (acompte en % ou en €, situation, solde), puis « Créer un avoir » sur la facture validée. Le même parcours est automatisé sans interface (test cité plus haut). Mesure automatisée de la fenêtre impossible ici : `WebKitWebDriver` (paquet système `webkit2gtk-driver`, installation par `sudo`) et `tauri-driver` absents, pas de contrôle de l'écran dans la session ; cas d'arrêt prévu par CLAUDE.md (outil système nécessitant `sudo`). |
| `cargo tauri build --bundles deb` | ✅ | `target/release/bundle/deb/Ristréo_0.1.0_amd64.deb` (24,9 Mo). macOS et Windows : **non testés**. |
| `docs/jalons/J3.md` rédigé | ✅ | Avec sa tâche finale « rédiger J4.md ». Soumis à l'utilisateur, non commencé. |

## Choix faits (mode autonome)

- **Décisions du tableau de J2 appliquées** : factures J1 non régénérées (seules les démonstrations le sont) ; BR-E-02 : blocage avec demande du n° de TVA (ADR 0002 ; aucune source officielle trouvée pour un identifiant `FC` de substitution) ; pas de validateur XML embarqué ; `TypeDocument::Avoir` avec `facture_origine` ; `nature_facture` + factures déduites figées ; sauvegarde par l'API SQLite et export en dossier (pas de crate zip présente, donc pas d'archive) ; seuils de franchise 2027 non inventés.
- **Commits** : les tâches domaine 2 à 5 ont été livrées en un seul commit (`b4cff68`), car les quatre modules partagent le modèle (`Reference`, `nature_facture`, `date_regime`).
- **Migrations séparées** : `0004` insère le lot de règles du J2, `0005` le schéma (colonnes `genre`, `origine_id`, `xml`, `ligne.reference`, table `logo_fige`) et le lot `0005-conservation.tsv`. Ce découpage suit la règle « un lot = la migration de même numéro ».
- **Avoir en base** : stocké `type='facture'` + `genre='avoir'`, numéroté dans la série `A`. Le régime de TVA d'un avoir s'évalue à la date de la facture d'origine (`date_regime`).
- **Avoir d'un solde** : il garde ses lignes de déduction et la liste des factures déduites, donc un avoir total annule exactement le solde. Un avoir partiel peut omettre les déductions. Un avoir sur un acompte ou une situation déjà déduits d'une facture suivante est refusé : il faut corriger cette dernière.
- **Lignes de déduction** : quantité −1, prix positif (BR-27 interdit un prix négatif). La remise globale ne s'applique jamais à ces lignes.
- **Contrôles refaits à l'émission**, dans la transaction : un acompte ne dépasse pas le reste du devis, une facture totale ne suit pas une facture déjà émise, une situation ou un solde périmés sont refusés. Un solde à 0 € est refusé (relecture).
- **Acompte en euros** : converti en pourcentage du TTC du devis, puis appliqué base par base, avec un arrondi au centime par base (`[C]`, écart possible d'un centime avec le montant saisi).
- **Avenant** : devis lié (`avenant_de`), sans lignes au départ (il décrit les modifications), numéroté dans la série D. Il se facture comme un devis à part, une fois accepté.
- **Franchise** : chiffre d'affaires compté par date d'émission (`[C]`) ; avoirs déduits ; seuil d'alerte à 90 % (`[C]`) ; en activité mixte, le total est comparé au seuil des biens (`[C]`), et la jauge s'intitule alors « Activité mixte : biens et services ».
- **Sauvegardes** : dans `<données de l'application>/sauvegardes/`, une automatique par jour d'ouverture (`auto-AAAA-MM-JJ.sqlite3`), 30 gardées. Seules les copies `auto-*` sont supprimées. La restauration n'accepte qu'un nom de fichier simple de ce dossier, copie d'abord l'état actuel (`…-avant-restauration.sqlite3`) et refuse une copie altérée ou antérieure à la dernière pièce émise.
- **Aperçu figé** : un document émis s'affiche avec le logo figé à l'émission (`logo_fige`, par SHA-256). Les documents du J1, sans empreinte de logo, s'affichent sans logo ; leur PDF stocké fait foi.
- **API Recherche d'entreprises** : aucune limite chiffrée n'est codée. Une réponse 429 donne le message « Trop de recherches en peu de temps : réessayez dans quelques secondes. »
- **Libellés des règles** : table de libellés lisibles dans l'interface (`libelle_cle`), avec repli sur la clé humanisée pour les mentions `D-xx` et `F-xx`.
- **Relectures de la tâche 9 et 10** : `ux-designer` a validé les écrans du J2 avec réserves (corrections faites : bouton « Créer la facture » désactivé pendant l'appel, explications des choix lisibles au clavier, champ vidé au passage en euros, « Marquer remboursé » pour un avoir, état vide et focus sur « Annuler » dans l'écran Sauvegarde ; commit `2d844b0`). `test-engineer` a ajouté 8 tests (acompte en euros et arrondi, avoir à un homonyme, avoir partiel, report de la franchise veille/jour, avenant en série D, solde après avoir, export relancé ; commit `98f127d`), sans bug de production trouvé.
- **Réserves `ux-designer` levées** : focus sur « Annuler » dans tous les dialogues de suppression (éditeur, Carte, Mélanges, restauration) ; confirmation avant « Créer un avoir… » qui explique total ou partiel ; erreurs d'action de l'écran Sauvegarde affichées à part (bouton « Fermer », plus de « Réessayer » trompeur) ; nombre de sauvegardes gardées lu dans la réponse de l'application. Gardés tels quels : 30 % pré-rempli pour l'acompte (suggestion modifiable) et alerte de franchise non annoncée à chaque ouverture (choix volontaire, pour éviter le bruit).

## Éléments `[C]` utilisés

Nouveaux (règles datées, lot `0004-j2.tsv`, badge `[C]` dans l'écran Règles) : `libelle.acompte`, `libelle.situation`, `mention.avenant`, `franchise.alerte_pourcentage` (90), `franchise.mixte.total_sur_seuil_biens` (oui).
Décision `[C]` hors table (ADR 0002) : blocage BR-E-02 d'une facture en franchise sans n° de TVA. La décision dépend de `tva.franchise.categorie` (`E`, `[C]` depuis le J1).
Choix de calcul `[C]` signalés dans le code : base de chiffre d'affaires par date d'émission ; conversion d'un acompte en euros en pourcentage.

## Dépendances ajoutées

| Crate | Version | Où | Raison |
|---|---|---|---|
| `rusqlite` (fonctionnalité `backup`) | 0.43 | stockage | API de sauvegarde et de restauration SQLite (crate déjà présente) |

## Migrations (aucune destructive)

- `0004` : lot `0004-j2.tsv` (7 règles : `mention.avoir`, `libelle.deduction`, `libelle.acompte`, `libelle.situation`, `mention.avenant`, `franchise.alerte_pourcentage`, `franchise.mixte.total_sur_seuil_biens`).
- `0005_j2.sql` : colonnes `document.genre` (CHECK), `document.origine_id`, `document.xml`, `ligne.reference` ; index `document_origine` et `document_devis` ; déclencheur `document_immuable_j2` ; table `logo_fige` en ajout seul. Plus le lot `0005-conservation.tsv` (`conservation.duree_ans` = 10, `[V]`).
- `0006` : lot `0006-franchise.tsv` (`franchise.seuil_base.report_annees` = 1, `alerte.franchise.base_depassee`, `alerte.franchise.majore_depasse`, tous `[V]`, FACTURE §4.1), après la relecture.
- Empreintes des lots 0003 à 0006 figées par le test `lots_de_regles_0003_a_0006_jamais_modifies`.
- Aucune règle légale existante modifiée.

## Fichiers déplacés ou supprimés

- `crates/ristreo-documents/examples/demo_j1/` → `examples/demo/` (`git mv`) ; commandes du README et de CLAUDE.md mises à jour.
- Un exemple temporaire d'essai Mustang, jamais commité, a été supprimé.

## Dettes et points ouverts

- **Seuils de franchise 2027** absents des règles. À partir du 01/01/2027, l'état est « seuil non renseigné » et le blocage au seuil majoré ne s'applique plus tant qu'ils ne sont pas ajoutés dans l'écran Règles.
- Retenue de garantie (BTP) non gérée sur les situations.
- Restauration : les brouillons, clients et réglages modifiés depuis la copie sont perdus. Le dialogue le dit, et la copie « avant-restauration » les garde.
- Une copie déposée à la main sous un nom `auto-AAAA-MM-JJ.sqlite3` ancien peut être supprimée par la rotation.
- La sauvegarde automatique au démarrage est synchrone (lancement plus lent si la base est grosse).
- Pas de test automatique de l'interface (Leptos).
- `ApplicableHeaderTradeDelivery` vide : avertissement Mustang sans effet, à remplir si une date de livraison est saisie (J3 ou J4).

## À vérifier par l'utilisateur

1. **Parcours chronométré** (< 2 min) dans `cargo tauri dev` : devis accepté → « Facturer… » acompte 30 % → valider → « Facturer… » solde → valider → « Créer un avoir » sur le solde, réduire une ligne → valider.
2. **Écrans J2** : jauges `<meter>` en thème clair et sombre (couleurs natives de WebKitGTK), dialogue « Facturer… », boutons « Créer un avoir » et « Créer un avenant », jauges de franchise (profil micro en franchise), écran Sauvegarde et export (Ctrl+8), restauration d'une sauvegarde, export dans Documents/Ristréo, thème sombre.
3. **Vérifications du J1 toujours en attente** : chronométrage du devis < 1 min, premier lancement (micro, SAS, avec et sans réseau), appels réels depuis l'interface, rendu visuel.
4. **macOS et Windows** : non testés.
5. **Règles** : faire valider par un professionnel les éléments `[C]` ci-dessus et la décision BR-E-02 ; ajouter les seuils de franchise 2027 et le taux de pénalités du 1er semestre 2027 dès leur publication.
