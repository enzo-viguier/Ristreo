# J1 — Compte rendu

> Jalon exécuté en mode autonome le 08/12/2026, sur Linux (Ubuntu). Statut : **fait**, sous réserve des vérifications manuelles listées en fin de document.
> Prérequis vérifié : J0 `go avec post-traitement` (ADR 0001).

## Critères de fin

| Critère | État | Preuve |
|---|---|---|
| fmt, clippy `-D warnings`, `cargo test --workspace` | ✅ | 141 tests passés, 1 ignoré (appel réseau réel, lancé à la main : passé). Compilation wasm de l'interface et `trunk build` passent. |
| Cas de FACTURE §18 du J1 | ✅ | `crates/ristreo-domaine/tests/cas_facture_18.rs` : `micro_en_franchise_au_31_12_2026_mention_293b_aucun_taux`, `meme_entreprise_au_01_01_2027_mention_l233_3_cibs`, `sas_vers_pro_150_ht_numero_tva_omissible_40_present`, `sous_traitant_btp_redevable_ht_seul_autoliquidation`, `sous_traitant_btp_en_franchise_mention_de_franchise`, `vente_de_biens_a_un_pro_belge_exoneration_262_ter_deux_numeros_tva`, `particulier_ni_40_euros_ni_siren_client` ; `crates/ristreo-stockage/tests/stockage.rs` : `modification_d_une_facture_validee_refusee` (+ `_par_la_base_elle_meme`), `deux_validations_simultanees_numeros_consecutifs_distincts` (deux connexions, barrière). |
| Un test par mention couverte | ✅ | `crates/ristreo-domaine/tests/mentions.rs` (48 tests nommés d'après l'identifiant), complété par `regles_datees.rs`. |
| Un test par case DEVIS §10 et FACTURE §17 (hors J2) | ✅ | `crates/ristreo-domaine/tests/controles.rs`. Cases J2 non testées : avoir (référence à la facture d'origine), régime de la marge, XML valide après 09/2027. |
| Aucun texte légal, taux ou seuil en dur | ✅ après correction | La relecture `code-reviewer` a trouvé le seuil F-16 (150 €), les taux travaux (10 % / 5,5 %) et « 7 jours » dans un message : sortis du code (lot de règles `0003-seuils.tsv`, migration 0003 ; message reformulé). |
| Parcours chronométré < 60 s sans souris | ⏳ à vérifier par l'utilisateur | Préparé : `cargo run -p ristreo-stockage --example base_demo -- ~/.local/share/fr.ristreo.desktop/ristreo.sqlite3` (Ristréo fermé) crée profil SAS, client « Café Lumière SARL », Carte de 20 articles, Mélange « Ouverture d'un café ». Séquence de touches : `docs/jalons/J1-ecrans.md` §6. Vérifié en navigateur avec des commandes simulées jusqu'au dialogue d'envoi. |
| Parcours de premier lancement (micro, SAS, avec/sans réseau) | ⏳ à vérifier par l'utilisateur | Pré-remplissage testé contre l'API réelle (`recherche_reelle_par_siren`) ; échec réseau → message et saisie manuelle (code relu). Émission de bout en bout testée sans interface (`parcours_facture_du_brouillon_au_pdf_stocke`). |
| PDF de démonstration dans `target/demo/`, relus | ✅ | `cargo run -p ristreo-documents --example demo_j1` : micro-franchise, sas-b2b, particulier, btp-autoliquidation, devis-btp-particulier (hors établissement, formulaire de rétractation), devis-sas-b2b (remise, acompte). Tous PDF/A-3b selon veraPDF (`scripts/valider-facturx.sh --pdfa-seul`). Textes relus avec `pdftotext` : mentions attendues présentes (293 B, autoliquidation, pénalités et 40 € en B2B seulement, garantie légale et médiateur pour le particulier, assurance et taux horaire TTC en BTP, rétractation). Factur-X J0 reconstruit sur le nouveau modèle : `a/b/c.pdf` passent veraPDF et Mustang. |
| `cargo tauri build` sur Linux | ✅ | `target/release/bundle/deb/Ristréo_0.1.0_amd64.deb` (24 Mo), reconstruit après les corrections. macOS, Windows : **non testés**. |
| `docs/jalons/J2.md` rédigé | ✅ | Avec sa tâche finale « rédiger J3.md ». Soumis à l'utilisateur ; non commencé. |

## Choix faits (mode autonome)

- **Décisions du tableau de J1 appliquées** : numérotation continue sans remise à zéro (option « une série par année » en règle `[C]`) ; UUID v7 ; commandes Tauri typées ; `reqwest` 0.13 ; PDF/A-3b sans XML ; modèle J0 remplacé (`facture.rs` supprimé, un seul modèle).
- **Écart au tableau « Décisions »** : l'en-tête du document est stocké en JSON (colonne `donnees`) avec les colonnes de recherche (type, numéro, statut, client, dates, total) en relationnel, et les lignes en table. Accepté par `rust-architect` : évite une colonne par champ facultatif.
- `controler(entreprise, document, regles)` lit le client dans `document.client` (le plan prévoyait un `&Client` séparé) : un client absent devient lui-même une anomalie (F-30).
- **Date d'émission = jour de la validation** : l'éditeur permet de la modifier sur un brouillon, mais `emettre` la remplace par la date du jour. Une date future bloquait toute la série (relecture), une date passée antidatait la pièce.
- **Découpage des séries par année** : changeable seulement au 1er janvier d'une année sans document émis (sinon numéros réutilisés).
- **Mentions et formulaires** : une valeur ajoutée par l'utilisateur ne peut être ni vide ni privée de ses variables (`{numero}`…), pour qu'une mention obligatoire ne puisse pas disparaître.
- **Taux de pénalités au 1er semestre 2027** : inconnu, donc absent. Une facture B2B datée de 2027 est bloquée avec un message qui nomme la clé à ajouter dans l'écran Règles. Aucun taux inventé.
- Aperçu : SVG de Typst affiché en `<img src="data:…">` (WebKitGTK n'affiche pas les PDF). Logo : PNG ou JPEG seulement (un SVG pourrait porter du script).
- Arrondi : demi éloigné de zéro, par taux, sur la base HT totale (`[C]`). Remise globale ventilée au prorata des bases, le reste sur la dernière.
- Client « secteur public » et « association » traités comme professionnels (pénalités, 40 €) : `[C]`.
- Échéance « fin de mois » : date + délai, puis fin du mois (`[C]`).
- Zone TVA : champ omis (métropole seule en J1).
- D-16, D-17, D-18 : couverts par les champs personnalisés. D-72 (« attestation jointe ») : la mention est imprimée, mais J1 n'a pas de pièces jointes.
- Interface : livrée en un seul commit (`4f2b2bd`), les écrans partageant contexte et composants. Écarts de détail à la spécification : libellés de règles = clé humanisée ; pays porté par chaque adresse ; acompte envoyé seulement après le choix acompte/arrhes ; densité ajoutée aux paramètres ; barre repliée en initiales (pas d'icônes).
- Types `ResumeDocument`, `FiltreDocuments`, `Serie` déplacés dans le domaine (l'interface ne peut pas dépendre du stockage) ; ré-exportés par le stockage.

## Éléments `[C]` utilisés (tous configurables dans la table `regle`, badge visible dans l'écran Règles)

`tva.taux.metropole` ; `tva.{franchise,autoliquidation,autoliquidation_btp,livraison_ue,export,service_ue,service_hors_ue}.{categorie,vatex}` ; `mention.D-23`, `mention.D-51`, `mention.D-52.acompte`, `mention.D-52.arrhes`, `mention.D-53`, `mention.D-54`, `mention.D-72`, `mention.D-80`, `mention.D-81`, `mention.D-82`, `mention.mediateur`, `formulaire.D-80` ; `devis.particulier.prix_ttc` ; `numerotation.serie_par_annee`.
Hors table (choix de calcul, signalés comme `[C]` dans le code) : stratégie d'arrondi, interprétation « fin de mois », assimilation secteur public/association à professionnel.

## Dépendances ajoutées

| Crate | Version | Où | Raison |
|---|---|---|---|
| `uuid` | 1 (`serde`, `v7` dans le stockage) | domaine, stockage, ui | identifiants d'entités |
| `thiserror` | 2 | domaine | erreurs typées (déjà au workspace) |
| `rusqlite` | 0.43 (`bundled`) | stockage | SQLite embarqué |
| `sha2` | 0.11 | stockage | journal chaîné, empreintes du figé et du PDF |
| `serde_json` | 1 | stockage, app, ui | document figé, en-tête, corps des appels `invoke` |
| `typst-svg` | 0.15.1 | documents | aperçu SVG |
| `reqwest` | 0.13 (`json`, rustls par défaut) | app | API Recherche d'entreprises |
| `tracing` | 0.1 | app | journalisation technique |
| `chrono` (`clock`) | workspace | app | date du jour et horodatage (le domaine reste sans horloge) |
| `js-sys`, `web-sys` | 0.3 | ui | DOM, clavier, `localStorage`, fichier du logo |
| `rust_decimal_macros` | workspace | tests | montants littéraux |

## Migrations (aucune destructive)

- `0001_schema.sql` : tables entreprise, client, unite, article, melange, regle, serie, document, ligne, journal ; déclencheurs d'immuabilité (document émis, lignes, journal et règles en ajout seul, transitions de statut listées).
- `0002` : lot de règles `0002-initiales.tsv` (79 règles, empreinte SHA-256 figée par test) et 8 unités avec code UN/ECE.
- `0003` : lot `0003-seuils.tsv` (seuil F-16, taux réduits travaux), ajouté après la relecture.

## Fichiers déplacés ou supprimés

- `crates/ristreo-domaine/src/facture.rs` (modèle du J0) : supprimé, remplacé par le modèle J1.
- `crates/ristreo-documents/examples/facturx_demo/factures.rs` → `examples/commun/donnees.rs` (données partagées par les exemples et les tests).
- Commande Tauri de démonstration du J0 (`calculer_totaux_demo`) : supprimée.

## Dettes et points ouverts (repris dans J2.md)

- Factur-X : remises (BG-20, BG-27) non écrites dans le XML (`shortcut:` dans `cii.rs`) ; BR-E-02 pour une franchise sans n° de TVA (ADR 0001, point ouvert).
- API Recherche d'entreprises : limites de débit non gérées (un appel par clic).
- Aperçu d'un document émis : rendu depuis le figé avec le logo **actuel** ; peut différer du PDF stocké si le logo a changé. L'export, lui, écrit le PDF stocké (et écrase un fichier du même nom, identique).
- Pas de test automatique de l'interface (Leptos) ; pas de test « aucun thème ne masque une mention » (un seul thème au J1).

## À vérifier par l'utilisateur

1. **Chronométrage** du scénario §6 de `docs/jalons/J1-ecrans.md` dans la fenêtre Tauri (`cargo tauri dev`), avec la base `base_demo`. Après Ctrl+Entrée, attendre le dialogue avant le second Entrée.
2. **Premier lancement** sans base : l'assistant s'ouvre ; parcours micro-entrepreneur en franchise et SAS redevable, avec puis sans réseau ; émission d'une facture.
3. **Appels réels depuis l'interface** : envoyer/valider, exporter le PDF (dossier Documents/Ristréo), aperçu, logo PNG/JPEG, Pré-remplir, Mélanges, Règles (ajout d'une valeur datée, premier numéro).
4. **Rendu visuel** : thème sombre, barre latérale repliée, fenêtre étroite (onglet Aperçu), polices, contrastes.
5. **macOS et Windows** : non testés.
6. **Règles** : faire valider `docs/rules/` et les éléments `[C]` ci-dessus par un professionnel avant toute utilisation réelle ; ajouter le taux de pénalités du 1er semestre 2027 dès sa publication.
