# J4 — Spécification des écrans

> Pour `frontend-dev` (Leptos, `crates/ristreo-ui`). Périmètre : `J4.md` tâche 6, `J4-plan.md` « Interface » et « Dettes du J3 ». Commandes : `src-tauri/src/plateforme.rs`, `src-tauri/src/envoi.rs`. Types : `ristreo_domaine::{EtatPa, EtatFile, CodeStatut, ConfigPa, Encaissement, MontantEncaisse, EReporting, LigneEReporting, GenreEReporting, Periode, EntreeAnnuaire, DonneesRecues}`, `ristreo_stockage::{LigneFile, StatutHistorise, ResumeRecue, DeclarationEnregistree, RapportImport}`. Les principes de `J1-ecrans.md` §0 restent valables (états, confirmations, montants, sauvegarde automatique).

## 0. Principes propres au J4

- **Aucun libellé de statut PA ni texte légal en dur.** Au démarrage, `config_pa()` est chargé une fois dans `Ctx` (`config`, `secret`, `libelles: Vec<(CodeStatut, String)>`, `alerte_simulee`, `depot_conseille`) et rechargé après `enregistrer_pa` / `oublier_pa`. Un statut s'affiche par `libelle(code)` ; code absent de la liste : afficher le code brut `code_pa`.
- Textes écrits par l'interface, autorisés car ils décrivent l'**outil** et non la loi : états de la file (« En attente », « Échec », « Transmise »), boutons, aides. Ne jamais y affirmer une obligation, un délai ou un statut légal.
- **Couleur jamais seule** : chaque pastille porte un texte ; la couleur vient du `CodeStatut` (pas du texte, contrairement à `Pastille` qui compare des chaînes) : `Deposee` accent, `Encaissee`/`Acceptee` succès, `Rejetee`/`Refusee` erreur, `Autre` neutre ; file `EnAttente` neutre, `EnEchec` erreur. Contrastes AA vérifiés en clair **et** en sombre (classes `pastille` existantes).
- **Rafraîchissement** : la pompe n'émet pas d'événement. Recharger à l'entrée d'un écran, après chaque action, et à l'événement `focus` de la fenêtre. « Actualiser » appelle `actualiser_pa()` puis recharge 2 s plus tard.
- **Irréversible = confirmation** (`alertdialog`, focus sur l'action, Entrée confirme, Échap annule) : Encaisser, Accepter/Refuser une facture reçue, Transmettre un e-reporting, Oublier la plateforme. Ctrl+Entrée valide tout dialogue de saisie.

## 1. Liste des documents : pastille PA

- **Place** : `TableDocuments` (accueil et historique d'un client).
- **Contenu** : nouvelle colonne « Plateforme », entre « Statut » et « Total TTC », affichée seulement si au moins une ligne a `pa: Some`. Une colonne à part, pas une 2e pastille dans « Statut » : le statut commercial (Payée…) et l'état de transmission se lisent séparément.
- **Composant `PastillePa { etat: EtatPa }`** :
  - `file = EnAttente` → « En attente » ;
  - `file = EnEchec { definitif: false }` → « Échec ↻ », infobulle « Nouvel essai automatique » ;
  - `file = EnEchec { definitif: true }` → « Échec ↻ », infobulle « À rejouer depuis la facture » ;
  - `file = Transmise` et `dernier_statut = Some(c)` → `libelle(c)` ; sans statut → « Transmise » ;
  - `simulee` → suffixe `<sup>simulée</sup>` en petit.
  - Nom accessible complet (`aria-label`) : « Plateforme : Déposée (simulée) », « Plateforme : échec, à rejouer ». Le ↻ est `aria-hidden`.
- **Actions** : aucune dans la ligne (la ligne entière est déjà un élément interactif ; pas de bouton imbriqué). Rejouer se fait dans le détail (§2) ou dans Paramètres (§6).
- **Filtre** : ajouter aux onglets de type un bouton « Échecs de transmission (n) », affiché seulement si n > 0 (filtre côté interface sur `pa.file = EnEchec`).
- **États** : inchangés (squelette, vide, bandeau d'erreur).

## 2. Détail d'une facture émise (éditeur en lecture seule)

- **Place** : sous le `bandeau-info` « Validée le … — non modifiable », un bloc repliable « Plateforme agréée » (`<details open>` si échec ou statut final récent, sinon fermé ; l'état ouvert/fermé n'est pas mémorisé).
- **Frise** (`historique_pa(id)`, plus ancien en haut) : liste ordonnée `<ol>`, une entrée par `StatutHistorise` : date (`horodatage_pa` à défaut `recu_le`, format `date_fr` + heure), `libelle(code)`, « envoyé par vous » si `sens = "emis"`, `plateforme` si « simulee » (« simulée »). Un `motif` s'affiche sous l'entrée, en clair, préfixé « Motif : ». En tête de frise, l'état de la file s'il n'est pas `Transmise` (« En attente de dépôt », « Échec : {message} »).
- **Rejeté / refusé** : bandeau erreur au-dessus de la frise : « {libelle} le {date}. Motif : {motif}. » puis l'aide « Corrigez par un avoir puis une nouvelle facture. » avec le bouton existant « Créer un avoir… ». (Immuabilité : jamais « modifier la facture ».)
- **« Rejouer »** : visible seulement pour `EnEchec { definitif: true }` ; appelle `rejouer_pa(operation_id)`. L'`operation_id` vient de `file_pa()` filtré sur `document_id`. Après succès : toast « Dépôt relancé », état « En attente ».
- **« Encaisser… »** (barre d'actions, remplace « Marquer payée » pour une facture `Validee`, et reste disponible pour une `Payee` du J3 sans montant) ; aussi dans la palette :
  - Ouverture : `proposer_encaissement(id, montant = reste dû, date = aujourd'hui)`.
  - **Client professionnel** — dialogue « Encaisser la facture {numéro} » :
    - Date d'encaissement (date, autofocus), Montant reçu TTC (prérempli : reste dû). Changer l'un des deux rappelle `proposer_encaissement` (anti-rebond 300 ms) et remplace la ventilation **seulement si l'utilisateur ne l'a pas modifiée**.
    - Tableau « Répartition par taux de TVA » : une ligne par `MontantEncaisse` : Taux (texte, non modifiable), TTC (modifiable), dont TVA (modifiable). Aide : « Répartition proposée au prorata de la facture ; corrigez-la si votre client a payé autrement. » Somme affichée sous le tableau ; écart avec le montant reçu signalé en `erreur-champ`.
    - `deja` non vide : ligne « Déjà encaissé : {somme} € ({n} fois) ».
    - Actions : « Annuler », « Encaisser » (Ctrl+Entrée) → `encaisser(id, encaissement)`. Erreur de la commande affichée telle quelle sous le tableau. Succès : toast « Encaissement enregistré », rechargement (la facture passe « Payée » si soldée).
  - **Client particulier** (`particulier: true`, ou déjà connu par `doc.client.type_client`) — dialogue « Marquer la facture {numéro} payée ? » : « Ristréo n'enregistre pas le montant ni la date des paiements de particuliers dans cette version. La facture sera simplement marquée payée. » Actions « Annuler », « Marquer payée » (Entrée). Pour ce cas, le bouton de la barre s'appelle directement « Marquer payée… ».
- **États** : chargement de la frise = 3 lignes de squelette ; erreur = message dans le bloc + « Réessayer » ; aucun historique et aucune file = le bloc n'apparaît pas (facture hors plateforme).

## 3. Dialogue d'envoi (`envoi.rs`, `DialogueEnvoi`)

- Si `prep.pa` est `Some` (facture entre entreprises suivie par la plateforme) :
  - Titre « Envoyer une copie par e-mail ».
  - **En premier**, section « Plateforme agréée » : `PastillePa` + phrase d'état (« Déposée le … » d'après le dernier statut, « En attente de dépôt », « Échec : {message} » avec « Rejouer » si définitif), puis `depot_conseille` en `bandeau-info`. L'`alerte` e-mail n'est **pas** affichée en plus (même idée, deux fois).
  - Puis intertitre « Copie par e-mail » et le formulaire existant, inchangé.
- Si `prep.pa` est `None` : comportement du J3 (alerte e-mail pour un client professionnel). Si aucune plateforme n'est configurée et que l'alerte est affichée : lien « Choisir une plateforme » → Paramètres, section Plateforme agréée.
- Clavier inchangé (Ctrl+Entrée envoie l'e-mail). Ordre de tabulation : Rejouer (s'il existe), destinataires, objet, message, boutons.

## 4. Factures reçues (nouvel écran, Ctrl+3)

- **Disposition** : liste à gauche, détail à droite (comme Clients). Titre « Factures reçues », bouton « Actualiser ».
- **Liste** (`factures_recues()`), tri par `recu_le` décroissant : Fournisseur, N°, Date, Total TTC, Réponse (`libelle(dernier_statut)` ou « À traiter »). Si `donnees` est `None` : Fournisseur = « Données illisibles », autres colonnes « — », N° remplacé par `nom_fichier` (texte seul). Recherche `/` sur fournisseur et n°. Flèches ↑/↓ entre lignes, Entrée ouvre le détail.
- **Badge** de navigation = nombre de lignes sans `dernier_statut` (« à traiter »). Calculé au démarrage, à l'entrée de l'écran, après une réponse.
- **Détail** :
  - Données lues (`DonneesRecues`) en liste de définitions : Fournisseur, SIREN, n° TVA, N°, Date, Échéance, Total HT, TVA, TTC. Champ absent : « non indiqué ». `donnees = None` : bandeau neutre « Ristréo n'a pas pu lire les données de ce fichier. Il est conservé tel que reçu : ouvrez-le pour le consulter. »
  - Mention fixe sous le titre : « Reçue le {recu_le} · conservée sans modification ». Aucun bouton de suppression, nulle part.
  - Historique (`historique_recue(id)`), même frise qu'en §2.
  - Actions : « Ouvrir le fichier » (Alt+O, `ouvrir_facture_recue`, aide « S'ouvre dans la visionneuse de votre ordinateur ») ; si pas encore de réponse : « Accepter » (Alt+A) et « Refuser… » (Alt+R).
  - Accepter : confirmation « Accepter la facture {n°} de {fournisseur} ? Votre réponse est transmise au fournisseur et ne pourra plus être changée. »
  - Refuser : dialogue avec « Motif du refus » (`textarea`, obligatoire, autofocus) ; « Refuser » désactivé tant que le motif est vide, raison en `aria-describedby`.
  - Après réponse : les deux boutons disparaissent, remplacés par « Votre réponse : {libelle} le {date} ».
- **États** : vide « Aucune facture reçue. Les factures de vos fournisseurs arrivent ici par la plateforme agréée. » ; sans plateforme : même texte + « Choisir une plateforme » ; chargement : squelette ; erreur : bandeau + Réessayer. Erreur de `ouvrir_facture_recue` : toast d'erreur avec le message.

## 5. E-reporting (nouvel écran, Ctrl+7)

- **Disposition** : titre « E-reporting », sous-titre « Les ventes et encaissements qui ne passent pas par une facture électronique, à transmettre par la plateforme. » ; onglets (`role="tablist"`, ←/→) « Transactions » (aide : « ventes aux particuliers, à l'étranger, aux organismes sans n° de TVA ») et « Paiements » (aide : « encaissements à déclarer »).
- **Période** : « Du » / « Au » (dates), préremplies par `periode_ereporting(genre)` à l'ouverture de l'onglet ; modifiables ; lien « Période proposée » pour revenir à la proposition. Recalcul (`ereporting(genre, du, au)`) à chaque changement, anti-rebond 300 ms.
- **En tête, dans cet ordre** :
  1. `manques` (non vide) : bandeau avertissement, titre « À vérifier avant de transmettre », liste à puces des messages tels quels (`role="status"`).
  2. `facultatif` : note « Transmission facultative pour cette période (obligatoire à partir du {date}). » — voir demande B1 ; sans date, « Transmission facultative pour cette période. »
  3. Déjà une déclaration de même genre et période dans `ereportings()` : avertissement « Une déclaration existe déjà pour cette période ({état}, créée le {date}). »
- **Tableau** (`lignes`) : N°, Date, Document (Facture/Avoir), Client (catégorie + pays si ≠ FR), Montants par taux (« 20 % : 120,00 € dont 20,00 € de TVA », une ligne par taux), Total TTC. Pied : totaux par taux. Vide : « Aucune opération à déclarer sur cette période. »
- **« Transmettre »** (bouton principal) : désactivé sans plateforme, avec en `aria-describedby` « Choisissez d'abord une plateforme dans Paramètres » + lien. Confirmation : « Transmettre la déclaration des {transactions|paiements} du {du} au {au} ({n} opérations) ? Elle sera enregistrée et ne pourra plus être modifiée. » (+ « {m} points à vérifier » si manques). Succès : toast, rafraîchir l'historique.
- **Historique** (`ereportings()`) sous le tableau : Genre, Période, Opérations, Créée le, État (file : « En attente », « Transmise », « Échec » + « Rejouer » si définitif). Ligne non cliquable au J4.
- **États** : chargement squelette du tableau (les en-têtes restent) ; erreur de calcul (ex. fin avant début) : `erreur-champ` sous les dates ; erreur de chargement : bandeau + Réessayer.

## 6. Paramètres → Plateforme agréée

- **Place** : section de Paramètres (voir §8).
- **Champs** :
  - Plateforme : radios « Aucune », « Simulée (essai, rien n'est transmis) ».
  - Si « Simulée » : Identifiant de compte (facultatif, texte), Secret d'accès (`type="password"`, `autocomplete="off"`, vide à chaque affichage ; si `secret: true`, aide « Un secret est enregistré dans le trousseau de l'ordinateur. Laissez vide pour le garder. »). Jamais réaffiché, jamais de bouton « afficher ».
  - Environnement : non affiché au J4 (sans effet pour la simulée).
- **Actions** : « Enregistrer » (Ctrl+Entrée dans la section, `enregistrer_pa(config, secret)`, secret vide → `None`) ; « Tester » (`tester_pa`, résultat dans une zone `role="status"`, erreur en `role="alert"`) ; « Oublier » (si plateforme ≠ aucune) : confirmation « Oublier la plateforme ? Le secret est supprimé du trousseau et plus rien n'est transmis. Les factures déjà déposées ne changent pas. ».
- **Bandeau `alerte_simulee`** : tant que la plateforme est « simulee », bande fine **permanente** dans la barre haute de toute l'application (pas seulement ici), avec lien « Paramètres ». Non masquable. Texte = `alerte_simulee`, tel quel.
- **File d'envoi** (`file_pa()`), sous le réglage, titre « Transmissions en attente ou en échec » : Document (numéro, bouton-lien qui ouvre la facture), Nature (`genre` : « depot » → « Dépôt de facture », « statut » → « Statut envoyé », « ereporting » → « E-reporting », autre → valeur brute), État, Tentatives, « Rejouer » si échec définitif. Boutons de section : « Relancer maintenant » (`rejouer_pa(None)`) et « Actualiser les statuts » (`actualiser_pa`). Vide : « Rien en attente : tout a été transmis. »

## 7. Fiche client : annuaire

- Bouton « Chercher dans l'annuaire » à droite du champ « Adresse électronique ». Désactivé, avec raison en `aria-describedby`, si : pas de SIREN (« Renseignez d'abord le SIREN ») ou pas de plateforme (« Choisissez une plateforme dans Paramètres »).
- Clic : `annuaire(siren)` ; le bouton affiche « Recherche… » (`aria-busy`). Résultats dans un panneau sous le champ (`role="region"`, `aria-label="Résultats de l'annuaire"`, focus sur le premier bouton) : une ligne par entrée (adresse en gras, libellé, SIRET) + bouton « Utiliser cette adresse ». Si le champ est déjà rempli et différent : « Remplacera : {ancienne} » sur chaque ligne.
- **Rien n'est écrit avant le clic** sur « Utiliser cette adresse » ; ce clic remplit le champ, ce qui déclenche la sauvegarde automatique habituelle, puis ferme le panneau (focus rendu au champ). Échap ferme sans rien changer.
- 0 résultat : « Aucune adresse trouvée pour ce SIREN. » ; erreur : message de la commande dans le panneau.

## 8. Dettes du J3

### 8.1 Navigation (proposition du plan validée, avec trois précisions)

| Touche | Écran | Badge |
|---|---|---|
| Ctrl+1 | Documents | — |
| Ctrl+2 | Relances | factures échues (`relances().len()`) |
| Ctrl+3 | Factures reçues | à traiter (§4) |
| Ctrl+4 | Clients | — |
| Ctrl+5 | Carte | — |
| Ctrl+6 | Mélanges | — |
| Ctrl+7 | E-reporting | — |
| Ctrl+8 | Règles | point d'alerte si règles à renouveler (§8.4) |
| Ctrl+9 | Paramètres | — |

- Validé : les trois écrans « à traiter » (badges) en tête, puis ce qu'on prépare (fichiers), puis l'administratif. Le devis en moins d'une minute ne dépend pas de la barre (Ctrl+N, client choisi dans l'éditeur), donc Clients en 4e ne ralentit rien.
- Précision 1 : **séparateurs** visuels avant Ctrl+4 et Ctrl+7 (`class:separe` à i = 3 et 6), sans intitulé de groupe.
- Précision 2 : badge = nombre dans le nom accessible du bouton (« Relances, 3 factures échues »), masqué à 0 ; la pastille visuelle est `aria-hidden`. En barre repliée, le badge reste visible sur l'entrée.
- Précision 3 : **Paramètres** devient une page à sections avec un sommaire vertical (`nav` de boutons, `aria-current`) : Interface, Entreprise (Profil, dont Apparence des documents), Messagerie, Plateforme agréée, Sauvegarde. `Route::Parametres(Section)` pour y aller directement. La palette (Ctrl+K) gagne les entrées explicites « Profil de l'entreprise », « Apparence des documents », « Messagerie », « Plateforme agréée », « Sauvegarde », « Actualiser la plateforme », « Encaisser » (sur une facture validée), puisqu'elle ne les tire plus de `entrees_navigation()`.
- Mettre à jour la ligne Ctrl+1…9 de l'aide (`?`) et les `title` / `aria-keyshortcuts`.

### 8.2 Import CSV : « Compléter la fiche existante »

- Dans chaque liste de doublons, options dans cet ordre : « Ignorer (garder la fiche existante) » (défaut, inchangé), « Compléter la fiche existante (remplit seulement les cases vides) », « Remplacer par la ligne du fichier (les cases vides effacent la valeur) ». Valeur `completer`.
- Ajouter au-dessus de la liste un sélecteur « Pour tous les doublons : … » qui applique le choix à toutes les lignes (gain de clics sur un gros fichier).
- Rapport : ajouter « {completes} complétée(s) » au message de fin (champ `completes`), omis à 0.

### 8.3 Aperçu d'Apparence

- Au-dessus de l'aperçu : bascule « Devis » / « Facture » (deux boutons `aria-pressed`, ←/→), non mémorisée. Facture d'exemple construite comme `document_demo` (même client, mêmes lignes) pour montrer le bloc légal d'une facture.
- **Toutes les pages** : retirer le `.take(1)` ; pages empilées, `alt` « Page {i} sur {n} du {devis|de la facture} d'exemple ». Légende « {Devis|Facture} d'exemple, sans valeur. »
- Contrôle thème/mentions : l'aperçu facture est le moyen de vérifier qu'aucun réglage (couleur, police, colonnes, logo) ne masque une mention ; garder la note existante « Aucun réglage ne peut masquer une mention obligatoire ».
- Si l'aperçu échoue (par exemple taux des pénalités absent après sa date de fin), afficher l'erreur et le lien « Ouvrir les Règles ».

### 8.4 Bandeau « règles à renouveler »

- **Source** : `regles_a_renouveler_bientot()` → `Vec<(cle, fin)>`. Affiché en haut de **Documents** (au-dessus de la franchise) et de **Règles**. Non masquable : le risque est le blocage des factures.
- **Texte** (nom de la règle par `libelle_cle`, dates par `date_fr`, `lendemain = fin + 1 jour`) :
  - avant la fin : titre « À mettre à jour avant le {lendemain} » ; corps « {libelle} n'a pas de valeur après le {fin}. Sans nouvelle valeur, {conséquence} à partir du {lendemain}. »
  - fin dépassée : titre « Facturation bloquée » ; corps « {libelle} n'a plus de valeur depuis le {lendemain} : {conséquence}. »
  - {conséquence} : clé `taux.penalites_*` → « vos factures à des professionnels ne pourront plus être validées » ; autre clé → « les documents qui l'utilisent ne pourront plus être validés ».
  - Bouton par règle : « Saisir la nouvelle valeur » → `Route::Regles(Some((cle, lendemain)))`, qui ouvre `DialogueRegle` avec la clé, « Valable à partir du » = lendemain, focus sur « Nouvelle valeur ». Parcours : 1 clic, la valeur, Entrée.
  - Plusieurs règles : un seul bandeau, une ligne par règle.
- **Aujourd'hui (08/12/2026)** il s'affiche donc : « À mettre à jour avant le 1 janvier 2027 — Taux des pénalités de retard (%) n'a pas de valeur après le 31 décembre 2026. Sans nouvelle valeur, vos factures à des professionnels ne pourront plus être validées à partir du 1 janvier 2027. [Saisir la nouvelle valeur] ». L'interface ne propose **aucune** valeur de taux.
- **Accessibilité** : avant la fin, bandeau avertissement sans rôle vivant (pas d'annonce à chaque navigation), placé juste après le `h1` ; fin dépassée : `role="alert"`. Le message d'anomalie « regles » de l'éditeur gagne le même bouton.

## Demandes au backend (petites, avant ou pendant l'interface)

- **B1** : `EReporting` n'a que `facultatif: bool` ; ajouter `obligatoire_le: Option<NaiveDate>` (règle `date.ereporting.*` déjà lue par le domaine) pour « facultatif avant le … ». Sans cela, texte sans date (§5).
- **B2** : `EtatEncaissement` sans reste dû ; ajouter `reste_du: Decimal` pour préremplir le montant (sinon l'éditeur n'a pas l'information sans requête supplémentaire).
- **B3** (facultatif) : un événement Tauri émis par la pompe après chaque passage éviterait le rechargement au `focus`.

## Décisions prises

1. Navigation du plan validée telle quelle, avec séparateurs (après 3 et 6), badges dans le nom accessible, Paramètres à sections et entrées de palette pour Profil, Apparence, Messagerie, Plateforme, Sauvegarde.
2. État PA dans une **colonne séparée** « Plateforme », affichée seulement si utile ; aucun bouton dans une ligne de liste ; « Rejouer » dans le détail, le dialogue d'envoi et Paramètres.
3. Couleur des pastilles déduite du `CodeStatut`, jamais du libellé (libellés venant des règles).
4. « Encaisser… » remplace « Marquer payée » pour un client professionnel ; pour un particulier, le bouton reste « Marquer payée… » avec un dialogue qui explique la limite de la v1.
5. La ventilation proposée n'écrase jamais une ventilation modifiée à la main.
6. Confirmation pour encaisser, répondre à une facture reçue, transmettre un e-reporting, oublier la plateforme (actions irréversibles ou journalisées).
7. Badge des factures reçues = « à traiter » (sans réponse), faute d'indicateur « lue » dans `ResumeRecue`.
8. Raccourcis du détail d'une facture reçue : Alt+O, Alt+A, Alt+R (pas de lettre seule, pas de Ctrl+R qui recharge la WebView).
9. Bandeau `alerte_simulee` global et non masquable ; bandeau « règles à renouveler » non masquable sur Documents et Règles.
10. Avertissement de doublon de déclaration e-reporting calculé dans l'interface depuis `ereportings()`.
11. CSV : « Ignorer » reste le choix par défaut (le plus réversible) ; ajout d'un choix groupé « Pour tous les doublons ».
12. Environnement Test/Production masqué au J4.
13. Rafraîchissement par entrée d'écran, action et `focus` de la fenêtre (pas de minuterie dans l'interface).
