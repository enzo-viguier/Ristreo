# Améliorations à apporter — revue de la version 0.2.0

> Revue faite le 11/12/2026 sur l'AppImage **0.2.0 publiée** (Linux, fenêtre 1280 × 860, thème clair). Deux bases :
> - une base de démonstration (`base_demo` : une SAS, un client professionnel, une Carte de 20 articles, un Mélange) ;
> - une base vide (premier lancement).
>
> Tous les écrans ont été ouverts. Un devis a été saisi, validé, puis envoyé jusqu'au dialogue d'e-mail.
> Ce document sert de réserve pour les prochains jalons. Chaque point a une priorité :
> - **P0** : bug ou contradiction ;
> - **P1** : gêne forte à la prise en main ;
> - **P2** : confort ;
> - **P3** : idée.

## Le constat principal : trop d'informations à la fois

Ristréo sait beaucoup de choses justes : règles, mentions, plateforme, e-reporting. Il les montre **toutes, tout le temps, à tout le monde**. Un artisan qui veut faire un devis voit d'abord :
- un bandeau de **7 règles légales** qui occupe tout l'écran Documents ;
- une barre latérale de **9 entrées**, dont plusieurs qui servent rarement (E-reporting, obligatoire pour les PME le 01/09/2027 seulement ; Règles) ;
- des explications légales sous presque chaque champ.

Principes proposés pour les prochains jalons :
1. **Montrer ce qui demande une action, cacher le reste.** Une information sans action possible se replie ou disparaît.
2. **Une seule alerte à la fois, résumée en une ligne**, avec un lien « Voir le détail ».
3. **Divulgation progressive** : les fonctions avancées (remise globale, acompte, Mélanges à variables, plateforme agréée, e-reporting) restent accessibles, mais repliées tant qu'on ne s'en sert pas.
4. **Le vocabulaire de l'utilisateur**, pas celui de la loi : « Ce qui change au 1er janvier » plutôt que « Règles à renouveler » ; « Vos factures électroniques » plutôt que « Plateforme agréée ».

## P0 — Bugs et contradictions

| # | Écran | Constat | Proposition |
|---|---|---|---|
| 0.1 | Éditeur et autres écrans | **Panic de l'interface** : « Tried to access a reactive value that has already been disposed ». La fenêtre affiche « Ristréo a rencontré un problème d'affichage », puis plus aucun clic ne fonctionne jusqu'à « Recharger la fenêtre ». Il se déclenche au premier mouvement de souris après avoir quitté l'éditeur, par exemple Ctrl+N depuis un devis ouvert, ou Ctrl+4 après une validation. | **Corrigé en 0.2.1.** Cause : les écouteurs `mousemove`, `mouseup` et `keydown` posés sur la fenêtre par l'éditeur, le profil et les factures reçues n'étaient jamais retirés. Ils lisaient ensuite des signaux détruits. Le helper `util::ecouter_fenetre` les retire quand l'écran disparaît. Trouvé grâce au message du build de débogage (`editeur.rs:718`). Garde-fou ajouté au J6 : un test refuse `window_event_listener` hors `util.rs` et `app.rs`. |
| 0.2 | Éditeur | Juste après la validation, le devis est marqué **« Envoyé »** (« Envoyé le 11/12/2026 — non modifiable »). Le dialogue précédent dit pourtant « Rien n'est envoyé au client à cette étape ». | Statut « Validé » (ou « Prêt à envoyer ») tant qu'aucun envoi ni téléchargement n'a eu lieu ; « Envoyé » seulement après un e-mail ou un « Marquer envoyé ». **Traité au J6** : « Validé — à envoyer » jusqu'au premier envoi noté au journal (e-mail, messagerie, « Marquer comme envoyé ») ; un simple téléchargement du PDF ne compte pas comme un envoi. |
| 0.3 | Partout | **Ponctuation espacée** : « 18 , 5 », « 0 , 00 € », « Rem . % », « auto-2026-12-11 . sqlite3 ». Cause : `font-variant-numeric: tabular-nums` avec DM Sans donne à la virgule et au point la largeur d'un chiffre. | **Corrigé en 0.2.1** : chiffres tabulaires retirés (les montants restent alignés à droite). |
| 0.4 | Assistant | Le pré-remplissage par SIREN remplit nom et adresse, mais **laisse la forme juridique sur « Micro-entrepreneur »** (essai avec une SE). Une SAS pré-remplie risque d'émettre des factures sans capital ni RCS. | La déduction existe déjà (`src-tauri/src/recherche.rs`, fonction `forme`), mais pour 6 codes INSEE seulement : pour les autres, la valeur par défaut (micro) reste affichée sans rien dire. Couvrir plus de codes ; si le code est inconnu, ne pas laisser « Micro-entrepreneur » : vider le choix et demander « Forme juridique à choisir ». **Traité au J6** : nomenclature INSEE du 01/09/2022 (SARL, SAS, SA et variantes) ; code inconnu ou ambigu (1000, SE, SEL…) : choix vidé, profil non enregistré et assistant bloqué tant qu'il manque. |
| 0.5 | Dialogue d'envoi | « Le PDF du document est joint automatiquement » s'affiche aussi sans messagerie configurée. Or « Ouvrir dans ma messagerie » (lien `mailto:`) ne peut rien joindre. | Sans SMTP : « Le PDF sera téléchargé : joignez-le à votre message ». Télécharger le PDF au même moment. **Traité au J6** : « Le PDF sera enregistré dans Documents › Ristréo : joignez-le à votre message » ; le PDF y est écrit avant l'ouverture du `mailto:`. |
| 0.6 | Dialogue d'envoi | Échap n'a pas fermé le dialogue lors de l'essai (pilotage automatique ; à confirmer à la main). | Vérifier que le focus est bien dans le dialogue à l'ouverture. **Corrigé au J6 dans `Modal`** : le dialogue d'envoi s'ouvrait sans élément focalisable (contenu en chargement), le focus restait derrière et Échap n'arrivait pas ; repli sur le dialogue lui-même. À confirmer à la main. |

## P1 — Prise en main

### Documents (écran d'accueil)

- **Le bandeau des règles occupe tout l'écran** : 7 lignes de règles, chacune avec deux boutons. La liste des documents (le vrai contenu) est sous la ligne de flottaison, même avec une base vide. Proposition :
  - **une ligne** : « 7 valeurs légales changent le 01/01/2027. Une mise à jour de Ristréo les apportera. [Voir] » ;
  - le détail seulement dans Règles ;
  - rouge seulement quand la facturation est bloquée ;
  - masquable jusqu'au lendemain tant qu'il reste plus de 7 jours.
  - **Traité au J7** : une ligne, ton neutre / orange (7 jours ou moins, nombre de jours dans le texte) / rouge (bloqué), masquable un jour en ton neutre.
- Les seuils de franchise ne concernent que les entreprises **en franchise**. La démo est une SAS au réel : ils ne devraient pas apparaître. Filtrer selon le profil (régime de TVA, clients particuliers ou non). **Traité au J7** (`regle_concerne`) : franchise, bâtiment et taille ; les taux de pénalités restent signalés, le profil ne dit pas si l'entreprise facture des professionnels.
- Liste vide : « Aucun document. Créez votre premier devis : Ctrl+N » et un bouton, c'est bien. Ajouter un **parcours de démarrage** en 3 étapes cochables : profil complet, premier client, premier devis.

### Navigation

- 9 entrées, c'est trop pour un usage courant. Proposition :
  - **Essentiel** (toujours visible) : Documents, Clients, Carte ;
  - **Suivi** : Relances, n'apparaît que s'il y a une facture échue ;
  - **Plus…** (repliable) : Mélanges, Règles, Paramètres ;
  - **E-reporting** : masqué tant que l'obligation n'a pas commencé pour l'entreprise (01/09/2027 pour les PME et micro-entreprises, FACTURE §0), avec une ligne dans Paramètres pour l'activer en avance ;
  - **Factures reçues** : reste visible. La réception électronique est obligatoire pour toutes les entreprises depuis le 01/09/2026 (FACTURE §0) : c'est aujourd'hui le seul sujet « plateforme » qui concerne tout le monde.
- Le badge « ! » de Règles dit seulement « problème », sans dire lequel. Le remplacer par une date (« 1er janv. ») ou le retirer quand l'alerte est déjà visible ailleurs.
- **Traité au J7** : groupes Essentiel / « Plus… » (mémorisé), Relances et E-reporting conditionnels (en bas du bloc), badge de date porté par « Plus… » quand le groupe est fermé, raccourcis inchangés.

### Éditeur de devis et de facture

- **Colonnes de la grille trop étroites** à 1280 px : l'unité devient « he » (heure), la TVA « 2( » (20 %), « Rem. % » passe sur deux lignes. L'aperçu occupe la moitié de la largeur alors qu'il est illisible (texte de 5 px). Propositions :
  - aperçu repliable, en miniature par défaut, agrandi au survol ou par Ctrl+Maj+P ;
  - la grille prend la place libérée ;
  - largeurs minimales par colonne.
- **Titre redondant** : « Devis · Brouillon » suivi d'une pastille « Brouillon ».
- **5 boutons d'action au-dessus d'un brouillon vide** (Valider, Appliquer un Mélange, Enregistrer comme Mélange, Dupliquer, Supprimer). Garder « Valider » et un menu « … » pour le reste. Après validation, 7 boutons : mettre en avant l'action suivante logique (« Envoyer par e-mail ») et regrouper le reste.
- « Valider » est en bouton principal alors que le document est vide et bloqué. Le désactiver visuellement, avec la raison au survol.
- **Message d'erreur en minuscule** et en panneau rouge à droite : « le document n'a pas de client : choisissez-en un avant de continuer ». Mettre une majuscule et l'afficher **sous le champ Client**, pas dans la zone de l'aperçu.
- La ligne d'aide des raccourcis (« Entrée : ligne suivante · Alt+↑/↓… ») est visible en permanence. L'afficher seulement au premier usage, puis dans l'aide (?).
- **Remise globale** visible sur chaque document. La replier dans « Ajouter une remise ».
- « Contrôles (0) » et « Prêt à envoyer » : bon principe. Fusionner en une pastille d'état près du bouton Valider (« Prêt », ou « 2 points à régler »).
- Conditions et paiement : l'aide sous « Délai d'exécution » et « Conditions de paiement » est utile, mais longue. La passer en texte d'exemple dans le champ (placeholder).

### Carte (catalogue)

- **Tableur de 7 colonnes de listes déroulantes** par article : chargé, et « Servic » est tronqué. Proposition :
  - liste lisible (désignation, prix, unité), avec édition dans un panneau latéral ou sur la ligne au clic ;
  - « Type », « Catégorie » et « Garantie légale » dans le panneau, pas dans la liste ;
  - prix affichés en euros avec deux décimales (« 18,50 € », pas « 18,5 »).
- Pas de bouton « Nouvel article » visible en haut de l'écran.

### Clients

- Dans la liste, le nom passe sur deux lignes (« Café Lumière / SARL ») pendant que la colonne « professionnel · Montpellier » prend la moitié de la place. Mettre le nom sur une ligne et la ville en dessous, en plus petit.
- **À l'ouverture d'une fiche, le nom est sélectionné** et a le focus : une frappe accidentelle l'efface. Ne mettre le focus dans le nom qu'à la création.
- Champs d'adresse trop étroits (« 3 place de la Comédi »).
- Texte orphelin « Choisissez une plateforme dans Paramètres » sous l'adresse de facturation électronique. Le masquer tant que l'obligation n'a pas commencé.
- « Le SIREN sera demandé sur les factures à partir de la date d'entrée en vigueur » : donner la date (01/09/2026 ou 2027 selon la taille, valeur datée).

### Mélanges

- Grille des lignes encore plus étroite que celle de l'éditeur : PU HT et TVA vides ou coupés, quantité tronquée.
- « Formule de quantité » avec « ex. surface * 1,1 » sur **chaque ligne** : cette colonne ne sert qu'aux Mélanges à variables. La masquer tant qu'aucune variable n'existe.
- À l'ouverture, le nom du Mélange est sélectionné (même risque que pour les clients).

### Paramètres

- La première section est « Interface » (thème, densité, animations), la moins utile. Commencer par **Entreprise**.
- Les boutons radio sont bleus (couleur native) au lieu de la couleur d'accent : ajouter `accent-color: var(--accent)`.
- **Traité au J7** : ordre Entreprise, Messagerie, Sauvegarde, Mises à jour, Plateforme agréée, Interface ; `accent-color` ; Plateforme (calendrier tiré des règles, file masquée sans plateforme ni envoi en attente) ; Sauvegarde (libellés, « Ouvrir le dossier », « Vérifier que l'historique n'a pas été modifié »). Préréglages de messagerie : J9.
- **Messagerie** : SMTP, port et TLS sont incompréhensibles pour la cible. Proposer des préréglages (Gmail, Outlook, Orange, Free, OVH, iCloud), avec le lien vers la page du fournisseur pour créer un mot de passe d'application.
- **Plateforme agréée** : choix « Aucune / Simulée » seulement. Expliquer en une phrase ce que ça change et quand (« Obligatoire depuis le 01/09/2026 pour recevoir vos factures fournisseurs ; pour émettre, à partir du 01/09/2027 pour les PME », dates tirées des règles datées), et masquer « Transmissions en attente » tant qu'aucune plateforme n'est choisie.
- **Sauvegarde** :
  - « Vérifier le journal » est du jargon : écrire « Vérifier que l'historique n'a pas été modifié » ;
  - noms de fichiers techniques (`auto-2026-12-11.sqlite3`) : afficher « Automatique — 11 décembre 2026 » ;
  - le chemin complet du dossier est long : bouton « Ouvrir le dossier ».

### E-reporting

- Écran entier facultatif jusqu'au 01/09/2027 (voir Navigation). **Traité au J7.**
- « Périodicité des transactions non renseignée par les règles : vérifiez la période choisie » : l'utilisateur ne peut rien en faire. Le reformuler, ou proposer directement la bonne période.

### Factures reçues

- Écran vide avec « Choisir une plateforme » : expliquer pourquoi il en faut une. La réception électronique est obligatoire depuis le 01/09/2026, et seule une plateforme d'essai existe dans Ristréo pour l'instant. Un lien doit mener au choix dans Paramètres. **Traité au J7** (date tirée de la règle `date.reception_electronique`, lot 0013).

### Assistant de premier lancement

- Bon point de départ : SIRET d'abord, pré-remplissage, 4 étapes annoncées.
- Le pré-remplissage pourrait partir **automatiquement** dès que 9 ou 14 chiffres sont saisis.
- « Tout est modifiable plus tard dans Profil » : la section s'appelle « Entreprise » dans les Paramètres.
- Proposer « **Essayer avec des données d'exemple** » (la base de démonstration existe déjà).

## P2 — Confort

- **Indicateur « Enregistré »** affiché dès qu'on ouvre un Mélange ou l'assistant, sans rien avoir modifié : il perd son sens. **Traité au J6** : l'enregistrement automatique signalait un succès sans rien écrire (nom vide, rien de changé) ; « Enregistré » suit désormais une écriture réelle.
- **Dates** saisies dans des champs natifs « 11 / 12 / 2026 » très espacés. Accepter aussi la saisie libre (« 15/1 », « demain »).
- **Boutons avec raccourci** (« Nouveau devis Ctrl+N ») plus hauts que leurs voisins : aligner les hauteurs, ou afficher le raccourci au survol seulement.
- **Messages longs en tête d'écran** (Relances, Carte, Mélanges) : une phrase suffit, le reste dans l'aide.
- **Aide contextuelle** : un « ? » par écran, qui ouvre une courte page (ce que fait l'écran, les 3 gestes utiles), au lieu de textes permanents.

## P3 — Idées pour plus tard

- Tableau de bord d'accueil : à encaisser, devis en attente de réponse, chiffre du mois. Les documents restent à un clic.
- Mode « simple » / « complet » dans Paramètres, qui masque d'un coup les fonctions avancées.
- Modèles de Carte par métier (DJ, plombier, photographe…) proposés à la fin de l'assistant.
- Import d'une facture ou d'un devis PDF existant pour en tirer client et lignes.

## Mises à jour : vérifié

- « Paramètres > Mises à jour » affiche la version installée (0.2.0). « Rechercher maintenant » interroge la vraie Release GitHub et répond « Ristréo est à jour. ».
- Au lancement, sans nouvelle version : aucun message, l'ouverture n'est pas retardée.
- Mise à jour réelle 0.2.0 → 0.2.1 depuis GitHub : réussie sous Linux (AppImage), données conservées. Détails : `docs/jalons/J5-compte-rendu.md`, section « Après le J5 ». Windows et macOS restent à tester.

## Découpage en jalons

Rédigés : [J6](jalons/J6.md), [J7](jalons/J7.md), [J8](jalons/J8.md), [J9](jalons/J9.md).

| Jalon | Contenu | Points |
|---|---|---|
| **J6 — Stabilité et vérité** (livré) | Statut « Envoyé » trompeur, forme juridique pré-remplie, PDF joint sans SMTP, Échap dans les dialogues ; test de non-régression des écouteurs de fenêtre (0.1, corrigé en 0.2.1) | 0.2, 0.4, 0.5, 0.6 |
| **J7 — Moins d'informations** | Bandeau des règles en une ligne et filtré selon le profil, navigation réduite, E-reporting masqué avant l'obligation, Factures reçues expliqué, Paramètres commençant par Entreprise | P1 Documents, Navigation, Paramètres |
| **J8 — Saisie plus simple** | Éditeur (colonnes, aperçu repliable, boutons regroupés, erreurs sous les champs), Carte en liste + panneau, Mélanges sans formules par défaut, focus des fiches | P1 Éditeur, Carte, Clients, Mélanges |
| **J9 — Premiers pas** | Préréglages de messagerie, parcours de démarrage, données d'exemple, pré-remplissage automatique, aide contextuelle | P1 Assistant, Messagerie, P2 |
