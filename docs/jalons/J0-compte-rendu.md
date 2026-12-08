# J0 — Compte rendu

> Jalon exécuté le 08/12/2026 en mode autonome. Décision : **go avec post-traitement** ([ADR 0001](../decisions/0001-facturx-avec-typst.md)). J1 n'est pas commencé.

> Points à arbitrer : [J0-choix-et-ecarts.md](J0-choix-et-ecarts.md).

## Réponses aux deux questions du jalon

1. **Typst produit-il une facture Factur-X valide ?** Oui, avec un post-traitement. Typst 0.15.1 produit le PDF/A-3b et joint `factur-x.xml` en relation `Alternative`. Il ne sait pas écrire le schéma d'extension XMP Factur-X : `lopdf` l'ajoute ensuite. Les trois factures passent veraPDF et Mustang, avec 0 erreur.
2. **La chaîne Tauri 2 + Leptos + Trunk fonctionne-t-elle ?** Oui, sur Linux : `cargo tauri dev` ouvre la fenêtre avec le logo et le total calculé par le domaine (capture `J0-fenetre-linux.png`).

## Critères de fin

- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` passent : 11 tests, 0 échec, clippy sans remarque.
- [x] `cargo run -p ristreo-documents --example facturx_demo` produit `target/facturx/{a,b,c}.pdf` (et les `.xml` correspondants).
- [x] `scripts/valider-facturx.sh` : les 3 fichiers sont PDF/A-3b conformes (veraPDF 1.30.4) et Factur-X EN 16931 valides (Mustang 2.26.0), 0 erreur. Sortie collée dans l'ADR :
  ```
  OK     PDF/A-3  a.pdf (3b)
  OK     Factur-X a.pdf (urn:cen.eu:en16931:2017)
  OK     PDF/A-3  b.pdf (3b)
  OK     Factur-X b.pdf (urn:cen.eu:en16931:2017)
  OK     PDF/A-3  c.pdf (3b)
  OK     Factur-X c.pdf (urn:cen.eu:en16931:2017)
  ```
  Reste un seul avertissement par fichier (PEPPOL-EN16931-R008, `ApplicableHeaderTradeDelivery` vide, voir l'ADR). Le chemin d'échec du script a été vérifié : sur un PDF dont le `fx:ConformanceLevel` est corrompu, il sort en erreur (code 1).
- [x] Le XML extrait d'un PDF est identique à celui généré : test `xml_extrait_identique_au_xml_genere` (`crates/ristreo-documents/tests/facturx.rs`), qui vérifie aussi `AFRelationship /Alternative` et `/AF`.
- [x] `cargo tauri dev` ouvre la fenêtre avec le logo, le titre en Fraunces, le texte en DM Sans et « 796,20 € » renvoyé par la commande `calculer_totaux_demo`, sur Linux (Ubuntu 24.04, X11 via `GDK_BACKEND=x11` pour la capture). macOS et Windows : **non testé**.
- [x] ADR 0001 rédigé, décision `go avec post-traitement`.
- [x] README et CLAUDE.md à jour (commandes vérifiées, carte du dépôt, statuts).
- [x] `docs/jalons/J1.md` revu et corrigé ; changements listés ci-dessous, **à valider par l'utilisateur**.

En plus du jalon : `cargo tauri build --bundles deb` produit `target/release/bundle/deb/Ristréo_0.1.0_amd64.deb` (3,4 Mo, compilation release en 1 min 53 s). Le paquet n'a pas été installé. AppImage et RPM : non essayés.

## Choix faits (décisions ouvertes)

| Sujet | Choix | Raison |
|---|---|---|
| Version Factur-X | 1.09.2 / ZUGFeRD 2.5.2 (04/08/2026), confirmée sur fnfe-mpe.org | Le paquet ne se télécharge qu'avec une adresse e-mail, que je n'ai pas transmise : spec lue en version 1.07.2 (copie publique) |
| Profil | EN 16931 | Proposition de J0 |
| `AFRelationship` | `Alternative` | Spec 1.07.2 §6.2.2 : `Data`, `Source` ou `Alternative` admis en France pour EN 16931 ; `Alternative` = contenus identiques (détail dans l'ADR) |
| Rendu Typst | `typst-as-lib` 0.18.0 + `typst-pdf` 0.15.1 | Fournit le `World` (polices et fichiers statiques) sans code maison |
| Données vers Typst | JSON dans `sys.inputs.donnees`, montants déjà formatés à la française en Rust | Gabarit sans logique de calcul ni de formatage |
| PDF/A | A-3b | Proposition de J0 ; A-3a non essayé |
| Post-traitement | `lopdf` 0.48 (sans fonctionnalités par défaut) | Typst et krilla n'écrivent pas d'XMP personnalisé |
| Validateurs | veraPDF 1.30.4 + Mustang 2.26.0 | Mustang applique aussi la CIUS française XP Z12-012 v1.3.0 |
| Polices | TTF statiques (Fraunces 9pt, DM Sans) des dépôts amont | Google Fonts ne publie que des polices variables ; statiques plus sûres pour PDF/A |
| Arrondi | Demi éloigné de zéro, à 2 décimales, par taux | Arrondi commercial usuel ; la stratégie n'est pas fixée par `docs/rules` (voir `[C]`) |
| Port de développement | 1430 (au lieu du 1420 par défaut de Tauri) | Un serveur Vite d'un autre projet (`Retake`) occupe déjà 127.0.0.1:1420 sur la machine |
| Identifiant Tauri | `fr.ristreo.desktop` | Tauri déconseille le suffixe `.app` (macOS) ; nom de domaine à confirmer |
| Licence | non renseignée dans `Cargo.toml` (`publish = false`) | « À définir » dans le README |
| Démo B (franchise) | Vendeur **avec** n° de TVA | BR-E-02 exige BT-31 ou BT-32 ; la valeur de BT-32 sans n° de TVA n'est pas établie (point ouvert 1 de l'ADR) |
| Adresse électronique (BT-34/BT-49) | Champ `adresse_electronique` dans `Partie` ; la démo y met le SIREN, `schemeID` 0225 | Exigé par BR-FR-12/13 de la CIUS française |
| Codes de note | `Mention { code, texte }`, codes `AAB`, `PMD`, `PMT` | Exigés par BR-FR-05 |

## Éléments `[C]` utilisés

| Référence | Usage | Rendu configurable ? |
|---|---|---|
| FACTURE §16 (TVA par taux sur la base totale) | `calculer_totaux` | Méthode confirmée par les validateurs EN 16931 (BR-CO). La **stratégie d'arrondi** (demi éloigné de zéro) est en dur : à décider en J1 (règle datée ou constante documentée) |
| Codes VATEX et catégories (`E` + `VATEX-FR-FRANCHISE`, `AE` + `VATEX-EU-AE`) | Données des factures de démonstration B et C | Oui : ce sont des données (`Exoneration`), pas du code ; ils iront dans la table `regle` au J1. Présents dans la liste de codes du schématron CEN embarqué |
| Libellés de mentions de la démo (pénalités « taux BCE + 10 points », capital, RCS) | Données de démonstration uniquement (`examples/`) | Pas dans le code de la bibliothèque ; table `regle` au J1 |
| Codes d'unité UN/ECE Rec. 20 (`HUR`, `DAY`, `MTK`, `MTR`, `KGM`, `LS`, `C62`) | `code_unite` dans `cii.rs` | Non : table provisoire marquée `shortcut:`, à remplacer par l'unité de la Carte au J1 (noté dans J1.md) |

La mention de franchise `TVA non applicable, art. 293 B du CGI` (`[V]`, valable jusqu'au 31/12/2026) apparaît dans la donnée de démonstration B, datée du 08/12/2026.

## Dépendances ajoutées

| Crate | Version | Où | Raison |
|---|---|---|---|
| `rust_decimal` (`serde-str`) | 1.43.0 | domaine, documents, src-tauri | Montants exacts |
| `rust_decimal_macros` | 1.40.0 (dernière publiée) | tests | `dec!` |
| `serde` | 1.0.229 | domaine | Types partagés avec l'interface |
| `chrono` (sans horloge) | 0.4.45 | domaine, documents | Dates d'émission et d'échéance |
| `thiserror` | 2.0.21 | documents | Erreur de la crate |
| `quick-xml` | 0.42.0 | documents | Écriture du XML CII |
| `serde_json` | 1.0.157 | documents | Données passées au gabarit Typst |
| `typst`, `typst-pdf`, `typst-layout` | 0.15.1 | documents | Rendu PDF/A-3 |
| `typst-as-lib` | 0.18.0 | documents | `World` Typst |
| `lopdf` | 0.48.0 | documents (+ tests) | XMP Factur-X ; lecture du fichier joint dans le test |
| `tauri` / `tauri-build` | 2.13.0 / 2.8.0 | src-tauri | Application de bureau |
| `leptos` (`csr`) | 0.8.23 | ui | Interface |
| `wasm-bindgen`, `wasm-bindgen-futures`, `serde-wasm-bindgen` | 0.2.130, 0.4.80, 0.6.5 | ui | Appel de `invoke` Tauri depuis le WebAssembly |

`thiserror` n'est pas encore utilisé par le domaine (aucune erreur au J0).

## Outils installés

- Dans le projet (`outils/`, ignoré par Git) : Mustang CLI 2.26.0, veraPDF 1.30.4 (installation IzPack sans interface), `trunk` 0.22.2 (`cargo install --root outils/trunk`).
- **Hors du projet**, à signaler :
  - `rustup target add wasm32-unknown-unknown`, dans `~/.rustup`. C'est un prérequis listé dans J0 et le README ; on le retire avec `rustup target remove wasm32-unknown-unknown`.
  - `trunk` a téléchargé `wasm-bindgen` 0.2.130 dans son cache utilisateur (`~/.cache/trunk`).

## Migrations

Aucune : pas de base de données au J0.

## Fichiers supprimés ou déplacés

- `src/main.rs` et le paquet `Ristreo` du `Cargo.toml` racine (devenu workspace virtuel).
- `crates/ristreo-ui/src/lib.rs` : créé puis remplacé par `src/main.rs` au cours du jalon, car Trunk construit un binaire.
- Icônes mobiles `src-tauri/icons/android` et `ios`, générées par `cargo tauri icon` puis retirées (application de bureau uniquement).

## Écarts par rapport à J0.md

- Spec Factur-X citée en version 1.07.2 au lieu de 1.09.2 (téléchargement soumis à une adresse e-mail).
- `tauri.conf.json` : `beforeDevCommand` utilise `trunk serve --config crates/ristreo-ui/Trunk.toml` plutôt qu'un `cwd`, car la forme `{ script, cwd }` a échoué (« failed to run `trunk serve` »).
- L'exemple écrit aussi les `.xml` à côté des `.pdf`, pour la validation séparée du XML (tâche 5).
- Ajouts hors liste, imposés par la CIUS française : codes de note et adresse électronique.

## Changements apportés à J1.md

1. Prérequis : accepte `go avec post-traitement` ; liste l'environnement vérifié (wasm, trunk, validateurs).
2. Clients : ajout de l'adresse de facturation électronique (facultative).
3. Carte : chaque unité porte son code UN/ECE Rec. 20 (remplace `code_unite`).
4. Mentions : le moteur renvoie aussi le code de note UNTDID 4451 ; `Mention` du J0 étendu, pas doublé.
5. Table `regle` : ajoute catégorie EN 16931 et code VATEX par motif d'absence de TVA (`[C]`).
6. Thème `sobre` : part du gabarit du J0 (`modeles/sobre.typ`, données JSON).
7. Décisions : PDF de facture J1 en PDF/A-3b sans XML (Factur-X reste J2) ; le modèle minimal du J0 est remplacé ou étendu, jamais dupliqué.
8. Tâches 6 et 8 : rappel des totaux du J0 ; validation PDF/A des PDF de test.
9. Critère `cargo tauri build` : `--bundles deb` vérifié ; l'AppImage télécharge ses outils hors du projet.
10. Dépendances attendues : `serde_json` déjà présent ; liste de celles du J0.

## À vérifier par l'utilisateur

- **Rendu visuel** du PDF (`target/facturx/a.pdf`) et de la fenêtre. Le **thème sombre** n'a pas été vu : passer le système en sombre et relancer `cargo tauri dev`.
- **macOS et Windows** : `cargo tauri dev` non testé.
- **Spécification Factur-X 1.09.2** : la télécharger (formulaire FNFE-MPE) et confirmer §6.2.2 et §6.3.1.
- **Franchise sans n° de TVA** (BR-E-02, BT-32) : à trancher avant J2.
- **Licence** du projet et **identifiant** d'application (`fr.ristreo.desktop`).
- Valider les changements apportés à **J1.md** avant de lancer J1.
