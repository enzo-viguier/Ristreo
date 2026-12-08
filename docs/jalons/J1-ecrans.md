# J1 — Spécification des écrans

> Pour `frontend-dev` (Leptos, `crates/ristreo-ui`). Périmètre : `J1.md`, tâche 10. Commandes : `src-tauri/src/commandes.rs` ; types : `ristreo-domaine` (`Entreprise`, `Client`, `Article`, `Document`, `Ligne`, `Melange`, `Regle`, `Anomalie`) et `ristreo-stockage` (`ResumeDocument`, `FiltreDocuments`, `Serie`). Les erreurs des commandes sont déjà en français : les afficher telles quelles.

## 0. Principes communs

- **Aucun texte légal, taux ou seuil dans l'interface** : taux de TVA lus dans la règle `tva.taux.metropole` (`regles()`, valeur `20;10;5.5;2.1`), mentions rendues par le domaine dans l'aperçu. Ce que l'interface marque « obligatoire » se limite aux contrôles de `controler_document` ; le reste est « selon votre activité ».
- **Vocabulaire** : « Envoyer le devis », « Valider la facture » (jamais « émettre »), « Carte » (catalogue), « Mélange » (modèle réutilisable). Sous-titre d'aide d'une ligne la première fois : « La Carte : vos articles et prestations habituels ».
- **Sauvegarde automatique** partout (formulaires et éditeur) : 600 ms après la dernière frappe, et immédiatement à la sortie du champ ou de l'écran. Indicateur discret en haut à droite : « Enregistré » / « Enregistrement… » / « Non enregistré — Réessayer » (bouton). Pas de bouton « Enregistrer ».
- **États** : chargement = squelette gris des lignes (pas de spinner plein écran) affiché après 150 ms seulement ; vide = une phrase + une action principale avec son raccourci ; erreur = bandeau `role="alert"` au-dessus du contenu, message de la commande + « Réessayer ».
- **Montants** : chaînes `Decimal` (jamais `f64`), affichés `1 234,50 €` ; saisie acceptant `,` ou `.`.
- **Confirmation** : seulement pour une action irréversible (Envoyer, Valider, supprimer). Dialogue modal `role="alertdialog"`, focus sur l'action, Entrée confirme, Échap annule.

## 1. Structure générale

```
┌───────────┬──────────────────────────────────────────────┐
│ logo      │ Titre de l'écran           [indicateur]  ⌘K  │
│ Documents │                                              │
│ Clients   │              zone principale                 │
│ Carte     │                                              │
│ Mélanges  │                                              │
│ ───────   │                                              │
│ Profil    │                                              │
│ Règles    │                                              │
│ Paramètres│                                              │
└───────────┴──────────────────────────────────────────────┘
```

- **Barre latérale** (220 px, repliable à 56 px icônes seules avec Ctrl+B) : logo `1-horizontal/ristreo-horizontal-principal-transparent.svg` (thème clair) ou `ristreo-horizontal-blanc-transparent.svg` (sombre) ; replié : `3-symbole/ristreo-symbole-principal.svg` / `-blanc.svg`. Copiés tels quels dans `crates/ristreo-ui`, jamais redessinés. Chaque entrée affiche son raccourci au survol et dans `aria-keyshortcuts`. `<nav aria-label="Navigation principale">`, entrée active `aria-current="page"`.
- **Écran d'accueil = Documents** : liste `documents(FiltreDocuments)` (colonnes : numéro ou « Brouillon », client, date, statut, total TTC), filtres Devis / Factures / Tous, recherche (numéro ou client). Devis dont `date_validite` est dépassée et non accepté : statut affiché « Expiré » (calculé à l'affichage). Entrée ouvre l'éditeur. Vide : « Aucun document. Créez votre premier devis : Ctrl+N ».
- **Raccourcis globaux** (Ctrl = Cmd sous macOS ; aide affichée par `?` hors champ de saisie) :

| Touche | Action |
|---|---|
| Ctrl+K | Palette de commandes |
| Ctrl+N / Ctrl+Maj+N | Nouveau devis / nouvelle facture |
| Ctrl+1 … Ctrl+7 | Documents, Clients, Carte, Mélanges, Profil, Règles, Paramètres |
| `/` | Focus sur la recherche de l'écran (hors champ de saisie) |
| Ctrl+B | Replier la barre latérale |
| Échap | Ferme le panneau, la liste ou le dialogue ouvert (un niveau à la fois) |

### Palette Ctrl/Cmd+K

Fenêtre modale centrée (560 px), champ en haut, liste dessous (8 résultats visibles). `role="combobox"` + `role="listbox"`, `aria-activedescendant`.

Actions, dans cet ordre quand le champ est vide (les actions contextuelles n'apparaissent que dans l'éditeur) :

1. Nouveau devis — `nouveau_document(Devis)`
2. Nouvelle facture — `nouveau_document(Facture)`
3. Nouveau client — ouvre Clients avec une fiche vierge
4. Appliquer un Mélange… (éditeur, brouillon) — sous-liste `melanges()` puis `appliquer_melange`
5. Dupliquer ce document (éditeur) — `dupliquer`
6. Envoyer le devis / Valider la facture (éditeur, brouillon) — même parcours que Ctrl+Entrée
7. Exporter le PDF (éditeur, document émis) — `exporter_pdf`
8. Aller à : Documents, Clients, Carte, Mélanges, Profil, Règles, Paramètres

Filtrage : insensible à la casse et aux accents, sur les mots de l'action (« dev » → Nouveau devis, « fac » → Nouvelle facture). Dès 2 lettres, la palette ajoute deux groupes sous les actions : **Clients** (`chercher_clients`, 5 max, Entrée ouvre la fiche) et **Documents** (`documents({recherche})`, 5 max, Entrée ouvre l'éditeur) ; requêtes 150 ms après la dernière frappe. ↑/↓ déplacent la sélection (bouclage), Entrée exécute, Échap ferme et rend le focus à l'élément précédent. La première action correspondante est présélectionnée. Raccourci de chaque action affiché à droite.

## 2. Assistant de premier lancement

**Objectif** : profil complet en 2 minutes, avec ou sans réseau. Affiché si `etat_initial().entreprise` est `None` ; ensuite, le même formulaire vit dans **Profil** (une page, mêmes sections).

**Disposition** : colonne centrale de 640 px, barre d'étapes « 1 sur 4 » (texte, pas seulement des points), boutons « Précédent » / « Continuer » (Entrée dans le dernier champ = Continuer). « Terminer plus tard » dès l'étape 2 : enregistre, l'émission restera bloquée par les contrôles tant que le profil est incomplet.

1. **Votre entreprise** : champ « SIREN ou SIRET » + bouton « Pré-remplir » (Alt+P) → `rechercher_entreprise(numero)` ; pendant l'appel : bouton désactivé « Recherche… » ; succès : champs remplis et surlignés 2 s, modifiables ; échec : message de la commande sous le champ + « Continuez en saisissant vous-même », aucun blocage. Puis : forme juridique (liste : Micro-entrepreneur, Entreprise individuelle au réel, EURL, SARL, SAS, SASU, SA, Autre + champ libre), dénomination, adresse du siège (ligne, code postal, ville ; pays = France), case « Adresse de facturation différente » (déplie une 2e adresse), case « SIRET en cours d'attribution ».
2. **TVA** : régime (Franchise en base / Réel normal / Réel simplifié, avec une phrase d'aide chacun) + « depuis le » (date) → `regimes_tva` ; n° de TVA intracommunautaire ; « TVA sur les débits » (case, aide : « si vous avez opté pour payer la TVA à la facturation ») ; taille (Micro / PME / ETI / Grande entreprise ; défaut Micro). Historique : dans Profil, bouton « Changer de régime à partir du… » ajoute une période, jamais n'en modifie une.
3. **Coordonnées et paiement** : téléphone, e-mail, IBAN, logo (`<input type=file accept=".png,.jpg,.jpeg">` (PNG ou JPEG seulement : un SVG pourrait contenir du script) → octets → `enregistrer_logo` après `enregistrer_entreprise` ; erreur de `verifier_logo` affichée sous le champ ; « Retirer » → `enregistrer_logo(None)`), conditions générales de vente (référence).
4. **Votre activité** : « Bâtiment, dépannage, réparation ou entretien » (oui/non) → déplie taux horaire TTC, frais de déplacement, assurance (assureur, coordonnées, n° de contrat, zone couverte) ; médiateur de la consommation (nom, site) ; profession réglementée (texte libre : n°, ordre) ; « Entreprise en liquidation » ; champs personnalisés (libellé, valeur, cases « sur les devis » / « sur les factures »).

Récapitulatif final : liste de ce qui manque, calculée par `controler_document` sur un document vide (ne garder que les anomalies F-10, F-12, F-13, F-14, DEVIS §4), chaque ligne cliquable ramène au champ. Bouton « Commencer » → Documents.

**Champs exigés selon la forme** (astérisque + `aria-required`) — miroir des contrôles, à ne pas étendre :

| Forme | Exigés |
|---|---|
| Toutes | Dénomination, adresse du siège, SIREN ou SIRET (ou « en cours »), régime de TVA et date |
| EURL, SARL, SAS, SASU, SA | + SIREN, ville du RCS, capital social |
| Hors franchise | n° de TVA : « exigé au-delà de 150 € HT » affiché comme aide (la valeur vient du contrôle, pas de l'interface) |

Commandes : `etat_initial`, `rechercher_entreprise`, `enregistrer_entreprise` (sauvegarde auto à chaque étape), `enregistrer_logo`, `a_un_logo`, `lire_entreprise` (Profil).

## 3. Clients (Ctrl+2)

**Objectif** : retrouver un client en 2 frappes, le créer en 30 s.
**Disposition** : liste à gauche (320 px : nom, type, ville) + fiche à droite. Champ de recherche en tête de liste (`/`), `chercher_clients(recherche)` 150 ms après la frappe (nom, SIREN, ville). ↑/↓ dans la liste, Entrée ouvre la fiche (focus sur le nom), Échap revient à la liste. Bouton « Nouveau client » (Alt+N).
**Fiche** : type (Professionnel / Particulier / Secteur public / Association, boutons radio), nom*, SIREN, n° TVA, pays (défaut FR), adresses (liste : usage Facturation / Livraison / Lieu des travaux + adresse ; « Ajouter une adresse »), e-mail, téléphone, adresse de facturation électronique (aide : « facultative aujourd'hui »), notes. Aides contextuelles, non bloquantes ici : « L'adresse de facturation sera demandée pour facturer » ; Professionnel en France : « Le SIREN sera demandé sur les factures à partir de la date d'entrée en vigueur ». SIREN et n° TVA masqués pour un particulier.
**Historique** : sous la fiche, `documents({client_id})`, mêmes colonnes que Documents ; bouton « Nouveau devis pour ce client » (Ctrl+N depuis la fiche : client prérempli).
**États** : vide « Aucun client. Alt+N pour en créer un » ; recherche sans résultat « Aucun client pour « xyz » — Créer « xyz » (Entrée) ». Erreur d'enregistrement (nom vide) sous le champ.
**Commandes** : `chercher_clients`, `enregistrer_client` (auto 600 ms ; le premier enregistrement attribue l'`id`), `documents`.

## 4. La Carte (Ctrl+3)

**Objectif** : constituer 20 articles en quelques minutes, au clavier.
**Disposition** : tableau éditable plein écran, mêmes règles clavier que la grille de l'éditeur (§5). Colonnes : Désignation*, Unité, Prix HT, TVA, Type (Bien / Service), Catégorie (Main-d'œuvre / Fournitures / —), Garantie légale (case), menu « ⋯ » (Description, Supprimer). Dernière ligne vide = nouvel article. Recherche en tête (`/`).
- Unité : liste `unites()` ; dernier choix « Ajouter une unité… » → dialogue libellé + code UN/ECE (exemples affichés : H87 pièce, HUR heure, DAY jour, MTK m², LTR litre, C62 unité) → `ajouter_unite`. `code_unite` de l'article repris de l'unité choisie.
- TVA : taux de `tva.taux.metropole` + « Aucune » ; défaut 20 si présent. Entreprise en franchise : colonne masquée, `taux_tva = None`.
- Supprimer (Ctrl+Suppr sur la ligne) : confirmation « Retirer de la Carte ? Les documents déjà faits ne changent pas. » → `supprimer_article`.
**États** : vide « Votre Carte est vide. Tapez la désignation de votre première prestation. » (focus dans la ligne vide).
**Commandes** : `chercher_articles`, `enregistrer_article` (auto à la sortie de ligne ou 600 ms), `supprimer_article`, `unites`, `ajouter_unite`, `regles`.

## 5. Éditeur de devis / facture

**Objectif** : un devis de 3 lignes pour un client existant en moins de 60 s sans souris.

```
┌─ Devis · Brouillon ───── [Enregistré] ── [Dupliquer] [Envoyer ⌃↵] ┐
│ Client [Café Lumière ▾]  Date [08/12/2026]  Valable jusqu'au [..] │
├───────────────────────────────────────┬───────────────────────────┤
│ Désignation │Qté│Unité│PU HT│TVA│Rem.%│ │                         │
│ Total HT                               │   Aperçu SVG (page 1/n)  │
│ ▸ Contrôles (2)                        │   <img data:svg…>        │
│ ▸ Conditions et paiement               │                          │
│ Total HT · TVA par taux · Total TTC    │                          │
└───────────────────────────────────────┴───────────────────────────┘
```

- **Disposition** : 60 % gauche (formulaire), 40 % droite (aperçu), séparateur déplaçable ; sous 1100 px, l'aperçu passe en onglet (Ctrl+Maj+P bascule). En-tête : type, numéro ou « Brouillon », statut (pastille texte + couleur), indicateur d'enregistrement, actions.
- **Ouverture** : `nouveau_document(type)` (non enregistré, `id` nil ; premier `enregistrer_brouillon` à la première modification, qui renvoie l'`id`) ou `lire_document(id)`. Focus initial sur Client si vide, sinon sur la première ligne vide.
- **Client** (combobox) : frappe → `chercher_clients` dès 1 lettre, 150 ms ; ↑/↓, Entrée choisit et place le focus dans la première ligne. Dernière option « Créer « texte » » (ou Alt+N) : **panneau latéral** par-dessus l'aperçu avec la fiche client (§3, nom prérempli) ; Ctrl+Entrée ou « Utiliser ce client » → `enregistrer_client` puis le client est posé sur le document ; Échap ferme sans rien poser. Le client est copié dans `document.client`.
- **Grille de lignes** (`role="grid"`, une `<input>` par cellule, `aria-label` « Ligne 2, Quantité ») :
  - Tab / Maj+Tab : cellule suivante / précédente (ordre Désignation → Qté → Unité → PU HT → TVA → Remise %, puis Désignation de la ligne suivante).
  - Entrée : hors liste d'autocomplétion, crée une ligne sous la ligne courante (ou va à la suivante si elle est vide) et place le focus sur sa Désignation.
  - ↑/↓ : même colonne, ligne précédente / suivante (sauf liste ouverte). Alt+↑/↓ : déplacer la ligne. Ctrl+Suppr : supprimer la ligne (annulable : toast « Ligne supprimée — Annuler (Ctrl+Z) » 5 s).
  - Alt+S : insérer une section (titre, `GenreLigne::Section`) ; Alt+T : un texte libre (`GenreLigne::Texte`) ; ces lignes n'ont que la Désignation.
  - **Autocomplétion Carte** dès la 2e lettre de Désignation : `chercher_articles` 150 ms, liste de 6 max (désignation, unité, prix HT), première présélectionnée ; Entrée ou Tab choisit : désignation, description, unité, code_unite, prix, TVA, nature, catégorie, garantie copiés dans la ligne, focus sur Qté (valeur 1 sélectionnée). Échap ferme la liste et garde le texte libre. Dernière option : « Ajouter « texte » à la Carte » → `enregistrer_article` avec les valeurs de la ligne une fois complète.
  - Une ligne Article dont la désignation est vide n'est pas envoyée à `enregistrer_brouillon` ni au contrôle (ligne de saisie).
  - Total HT de la ligne calculé à l'affichage (lecture seule). Franchise : colonne TVA masquée.
- **Sous la grille** : remise globale (% ou montant), totaux (HT, TVA par taux, TTC) ; client Particulier : TTC mis en avant (règle `[C]`, voir Règles). Section repliable « Conditions et paiement » : devis → date de validité, délai d'exécution, conditions de paiement, acompte (pourcentage + choix **obligatoire** Acompte / Arrhes dès qu'un pourcentage est saisi, aide d'une ligne pour chacun), prix du devis (vide = gratuit), « Signé hors de vos locaux (domicile du client…) » (`hors_etablissement`) → déplie « Travaux urgents demandés par le client », déchets (si activité bâtiment) ; facture → date de l'opération, bon de commande, délai de paiement (jours, « fin de mois »), escompte (vide = néant), motif d'absence de TVA (liste `MotifTva` en clair : « Autoliquidation », « Sous-traitance BTP », « Livraison dans l'UE », « Export hors UE », « Service à un pro de l'UE », « Service hors UE ») ; commun → adresse de livraison / lieu des travaux, conditions (texte libre).
- **Sauvegarde automatique** : `enregistrer_brouillon(document)` 600 ms après la dernière modification ; une seule requête en vol, la suivante part à la fin avec l'état le plus récent. Échec : indicateur « Non enregistré — Réessayer », les saisies restent en mémoire.
- **Aperçu** : `apercu(document)` 800 ms après la dernière modification (requête précédente ignorée si une plus récente part). Chaque page : `<img src="data:image/svg+xml;charset=utf-8,{encodeURIComponent(svg)}" alt="Aperçu, page 1 sur 2">`, largeur 100 %, pages empilées. Pendant le rendu : l'ancien aperçu reste, opacité 0,6, `aria-busy="true"`. Erreur : l'ancien aperçu reste + message court au-dessus. Document émis : aperçu figé, rendu une fois.
- **Contrôles** (`controler_document(document)`, lancé avec l'aperçu) : section « Contrôles (n) » sous la grille, repliée si 0 (« Prêt à envoyer » en vert). Chaque `Anomalie` : message (tel quel) + identifiant discret (`F-30`) ; Entrée sur une anomalie place le focus sur le champ concerné (correspondance id → champ : F-30/F-31/F-32 → client, F-40 à F-44/D-41/D-44 → grille, F-10 à F-16 et DEVIS §4 → lien « Ouvrir le Profil »). `aria-live="polite"` sur le compteur uniquement.
- **Actions et statuts** :

| Statut | Actions (barre d'en-tête) |
|---|---|
| Devis Brouillon | **Envoyer** (Ctrl+Entrée), Appliquer un Mélange, Enregistrer comme Mélange, Dupliquer, Supprimer le brouillon |
| Devis Envoyé | Marquer accepté / refusé, **Exporter le PDF** (Ctrl+E), Nouvelle version, Dupliquer |
| Devis Accepté | **Facturer ce devis**, Exporter le PDF, Dupliquer |
| Devis Refusé / Expiré | Exporter le PDF, Nouvelle version, Dupliquer |
| Facture Brouillon | **Valider** (Ctrl+Entrée), Appliquer un Mélange, Dupliquer, Supprimer le brouillon |
| Facture Validée | Marquer payée, **Exporter le PDF**, Dupliquer |
| Facture Payée | Exporter le PDF, Dupliquer |

  - **Envoyer / Valider** : forcer la sauvegarde, `controler_document` ; s'il reste des anomalies : ouvrir « Contrôles », focus sur la première, pas de dialogue. Sinon dialogue : « Envoyer le devis ? Il reçoit son numéro et ne pourra plus être modifié (une nouvelle version restera possible). » / « Valider la facture ? Elle reçoit son numéro définitif et ne pourra plus jamais être modifiée. » → `emettre(id)` → toast « Devis D2026-000004 envoyé — Exporter le PDF (Ctrl+E) ». Erreur : message de la commande dans le dialogue.
  - Document émis : tous les champs en lecture seule (`readonly`, pas `disabled`, pour rester lisibles et focusables), bandeau « Envoyé le … — non modifiable ».
  - Statuts : `changer_statut(id, Accepte|Refuse|Payee)`, sans dialogue, toast avec « Annuler » non proposé (statut journalisé).
  - Dupliquer (Ctrl+D) → `dupliquer(id)` ; Nouvelle version → `nouvelle_version(id)` ; Facturer ce devis → `facturer_devis(id)` : tous ouvrent le nouveau brouillon dans l'éditeur, toast « Copie créée (brouillon sans numéro) ».
  - Exporter le PDF (Ctrl+E) → `exporter_pdf(id)` → toast « PDF enregistré : {chemin} » (chemin sélectionnable). Sur un brouillon, l'action est absente (la commande refuse de toute façon).
  - Supprimer le brouillon → confirmation → `supprimer_brouillon(id)` → Documents.
  - Enregistrer comme Mélange → petit dialogue « Nom du Mélange » → `melange_depuis_document`.

## 6. Scénario chronométré (< 60 s, sans souris)

Base de démonstration : client « Café Lumière », Carte de 20 articles. Séquence exacte (≈ 30 frappes) :

| # | Touches | Effet |
|---|---|---|
| 1 | Ctrl+K, `dev`, Entrée | Nouveau devis ; focus sur Client |
| 2 | `caf`, Entrée | Client posé ; focus sur Désignation ligne 1 |
| 3 | `po`, Entrée, `2`, Entrée | Article de la Carte, quantité 2 ; ligne 2 créée |
| 4 | `ma`, Entrée, `3`, Entrée | Ligne 2 ; ligne 3 créée |
| 5 | `dé`, Entrée, Entrée | Ligne 3 (quantité 1 conservée) ; ligne 4 vide ignorée |
| 6 | Ctrl+Entrée, Entrée | Sauvegarde, contrôles, dialogue, `emettre` |
| 7 | Ctrl+E | `exporter_pdf`, toast avec le chemin |

Conditions : aucune étape n'attend l'aperçu ; le focus ne sort jamais de la grille entre les étapes 3 et 5 ; la liste d'autocomplétion apparaît en moins de 200 ms. À chronométrer par l'utilisateur.

## 7. Mélanges (Ctrl+4)

**Objectif** : réutiliser un ensemble de lignes et de conditions. Le nom « Mélange » est toujours accompagné, sur cet écran, de « modèle réutilisable de lignes et conditions ».
**Disposition** : liste à gauche (nom, nombre de lignes) + éditeur à droite : nom*, grille de lignes (même composant que §5, sans aperçu), conditions, acompte (% + Acompte/Arrhes obligatoire), durée de validité (jours). Aide fixe : « Appliquer un Mélange copie son contenu dans le document. Modifier le document ne change pas le Mélange. »
**Appliquer** : depuis l'éditeur (palette ou bouton) → liste filtrable `melanges()` → `appliquer_melange(document, melange_id)` → l'éditeur prend le document renvoyé ; lignes ajoutées à la suite (cumul possible), toast « 4 lignes ajoutées ».
**États** : vide « Aucun Mélange. Créez-en un ici ou depuis un devis : palette → Enregistrer comme Mélange. »
**Commandes** : `melanges`, `enregistrer_melange` (auto 600 ms), `supprimer_melange` (confirmation : « Les documents déjà faits ne changent pas. »), `appliquer_melange`, `melange_depuis_document`.

## 8. Règles (Ctrl+6)

**Objectif** : rendre visibles les valeurs légales utilisées et leur fiabilité, sans jamais permettre d'en réécrire une.
**Disposition** : tableau `regles()` groupé par préfixe de clé (`mention.`, `tva.`, `delai.`, `date.`…), colonnes : libellé (clé en police à chasse fixe dessous), valeur, valable du, valable au (« — » si ouverte), source. Recherche (`/`). Ligne en vigueur aujourd'hui en gras ; anciennes et futures en couleur atténuée.
- Source : `V` → « Vérifiée » ; `Utilisateur` → « Ajoutée par vous » ; `C` → badge **« À confirmer »** (texte `[C]` visible dans le badge, fond `--avertissement-fond`, `title` et texte d'aide : « Valeur non vérifiée : à confirmer avec un professionnel ou la source officielle »). Filtre « Seulement à confirmer ».
- **Ajouter une valeur datée** (Entrée sur une ligne ou bouton) : dialogue avec la clé (lecture seule), valeur actuelle rappelée, nouvelle valeur*, « valable à partir du »* (défaut : aujourd'hui), « jusqu'au » (facultatif) ; texte : « La valeur actuelle est conservée pour les documents antérieurs. » → `ajouter_regle(Regle { source: Utilisateur, … })`. Aucun bouton modifier ni supprimer.
- **Numérotation** (sous-section) : `series()` : Factures (F), Avoirs (A, « utilisée à partir du J2 »), Devis (D) ; prochain numéro, date du dernier document. Si `premier_fixe` est faux et la série n'a jamais servi : « Reprendre une numérotation existante » → dialogue « Premier numéro » (entier ≥ 1) + avertissement « Réglable une seule fois » → confirmation → `definir_premier_numero(code, premier)`. Ensuite : texte « Premier numéro fixé » sans action.
- Pied d'écran : « Vérifier l'intégrité du journal » → `verifier_journal()` → « Journal intact : n entrées » ou erreur en `role="alert"`.

## 9. Paramètres d'interface (Ctrl+7)

- Thème : Clair / Sombre / Système (radio ; « Système » suit `prefers-color-scheme`). Taille du texte : 87,5 % / 100 % / 112,5 % / 125 % (radio, appliquée à `html { font-size }`, toutes les tailles en `rem`). Réduire les animations (défaut : suit `prefers-reduced-motion`). Stockage : `localStorage` (préférence d'affichage, pas de donnée métier). Application immédiate, sans bouton.

## 10. Thèmes, focus, contrastes

Polices embarquées (`assets/polices`) : Fraunces pour les titres d'écran et de section (600), DM Sans pour tout le reste (400/500/700), chiffres tabulaires (`font-variant-numeric: tabular-nums`) dans grilles et totaux. Corps 15 px (`0.9375rem`), grille 14 px, interligne 1,45.

```css
:root, [data-theme="clair"] {
  --espresso: #3B2116; --caramel: #C8692D; --creme: #F7F0E6;
  --fond: #F7F0E6;           /* crème */
  --surface: #FFFCF8;        /* panneaux, grille, dialogues */
  --surface-2: #EFE5D8;      /* survol, ligne sélectionnée, barre latérale */
  --texte: #3B2116;          /* espresso : 13:1 sur crème */
  --texte-doux: #6B5446;     /* 6,2:1 sur crème */
  --bordure: #D9CBB9;
  --accent: #C8692D;         /* caramel : décor, bordures, anneau de focus (3,4:1, ≥ 3:1 non textuel) */
  --accent-texte: #9A4E1F;   /* liens et texte d'accent : 5,3:1 */
  --bouton-fond: #9A4E1F; --bouton-texte: #F7F0E6;   /* bouton principal : 5,3:1 */
  --succes: #2F6B3A; --erreur: #A32A1F;
  --avertissement-fond: #F6DFC4; --avertissement-texte: #6B3410;
  --focus: 0 0 0 2px var(--surface), 0 0 0 4px var(--accent);
  --rayon: 6px; --police-titre: "Fraunces", serif; --police-texte: "DM Sans", sans-serif;
}
[data-theme="sombre"] {
  --fond: #1E120C; --surface: #2A1A12; --surface-2: #3B2116;   /* espresso pour la sélection */
  --texte: #F7F0E6;          /* crème : 16:1 */
  --texte-doux: #BFAE9C;     /* 7,8:1 sur surface */
  --bordure: #4A3226;
  --accent: #D9823F;         /* caramel éclairci : 5,8:1 sur surface */
  --accent-texte: #E3955A;
  --bouton-fond: #D9823F; --bouton-texte: #1E120C;   /* 6,3:1 */
  --succes: #8FD19E; --erreur: #F08A7A;
  --avertissement-fond: #4A2E14; --avertissement-texte: #F6DFC4;
}
```

- Le caramel `#C8692D` n'est **jamais** une couleur de texte sur crème (3,4:1 < 4,5:1) : utiliser `--accent-texte`.
- Focus : `:focus-visible { outline: none; box-shadow: var(--focus); }` sur tout élément interactif, y compris cellules de grille et options de liste ; jamais retiré. Ordre de tabulation = ordre visuel.
- Statuts : pastille avec texte, jamais couleur seule. Cibles cliquables ≥ 24 px. Toasts : `role="status"`, 5 s, pause au survol et au focus.
- L'aperçu SVG garde ses propres couleurs (document) quel que soit le thème d'interface : fond blanc, ombre légère, pas d'inversion en sombre.
- Animations ≤ 150 ms (ouverture de palette, panneaux), supprimées si « réduire les animations ».
