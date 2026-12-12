# J7 — Maquettes (texte)

Tâche 1 de `J7.md`. Validées par `ux-designer` avant de coder ; ses remarques et leurs suites sont en fin de fichier.

## 1. Ligne du bandeau des règles (écran Documents)

Une seule ligne, au-dessus de la liste. Les valeurs sont filtrées selon le profil (`regle_concerne`) : une SAS au réel ne voit pas les seuils de franchise.

| Ton | Quand | Texte | Actions |
|---|---|---|---|
| neutre | échéance dans plus de 7 jours | « 3 valeurs légales changent le 01/01/2027. Une mise à jour de Ristréo les apportera. » | [Voir] [Masquer jusqu'à demain] |
| orange | échéance dans 7 jours ou moins | même texte | [Voir] |
| rouge | une valeur manque à la date du jour | « Facturation bloquée : 3 valeurs légales manquent depuis le 01/01/2027. » | [Voir] |

- Si une mise à jour est disponible, la phrase « Une mise à jour de Ristréo les apportera. » devient « La version 0.3.1 de Ristréo est disponible. » avec le bouton [Voir la mise à jour] à la place de [Masquer jusqu'à demain].
- Singulier : « 1 valeur légale change le … » / « … manque depuis le … ».
- [Voir] ouvre l'écran Règles, qui garde le détail actuel (liste, source, « Saisir moi-même »).
- « Masquer jusqu'à demain » : préférence locale (`localStorage`, clé `ristreo.bandeau_regles`, valeur = date du jour). Jamais plus d'un jour, et jamais en orange ni en rouge.
- Rôle `alert` en rouge seulement ; `status` sinon.

## 2. Barre latérale

```
[logo]
Documents          Ctrl+1
Clients            Ctrl+4
Carte              Ctrl+5
Relances      (2)  Ctrl+2   ← seulement s'il y a une facture échue
Factures reçues (1) Ctrl+3
E-reporting        Ctrl+7   ← seulement à partir de la date d'obligation (ou case cochée)
───────────────
▸ Plus…                     ← bouton repliable (aria-expanded), état mémorisé
    Mélanges       Ctrl+6
    Règles  1er janv. Ctrl+8
    Paramètres     Ctrl+9
    Relances / E-reporting quand ils sont masqués en haut
```

- Les numéros Ctrl+1 à Ctrl+9 **ne changent pas** : chaque écran garde son raccourci, même masqué ou replié. La palette liste toujours tous les écrans.
- Badge de Règles : date courte du prochain changement (« 1er janv. », « 1er juil. ») au lieu de « ! » ; aucun badge sur l'écran Documents, où la ligne du bandeau le dit déjà. Nom accessible : « Règles, des valeurs changent le 1er janvier ».
- Si l'écran actif est dans « Plus… », le groupe s'ouvre pour qu'il reste visible.
- Barre repliée (Ctrl+B) : « Plus… » devient une icône « ⋯ » avec le même comportement.

## 3. Factures reçues, sans plateforme

```
Factures reçues
┌──────────────────────────────────────────────────────────────┐
│ Depuis le 01/09/2026, toutes les entreprises doivent pouvoir │
│ recevoir leurs factures fournisseurs par une plateforme      │
│ agréée. Ristréo propose pour l'instant une plateforme        │
│ d'essai, qui ne transmet rien.                               │
│                                   [Choisir une plateforme]   │
└──────────────────────────────────────────────────────────────┘
```

La date vient de la nouvelle règle datée `date.reception_electronique` (FACTURE §0, `[V]`), lot `0013`. Le bouton ouvre Paramètres > Plateforme agréée.

## 4. Paramètres

Sommaire : **Entreprise**, Messagerie, Sauvegarde, Mises à jour, Plateforme agréée, Interface. Ctrl+9 ouvre Entreprise.

**Plateforme agréée**, en tête :

> Réception de vos factures fournisseurs : obligatoire depuis le 01/09/2026. Émission de vos factures en électronique : à partir du 01/09/2027 pour votre entreprise.

(dates des règles datées ; la seconde selon la taille). « Transmissions en attente ou en échec » n'apparaît qu'une fois une plateforme choisie. Case : « Afficher E-reporting dans le menu dès maintenant » (avant la date d'obligation seulement).

**Sauvegarde** :

| Avant | Après (le nom du fichier au survol, `title`) |
|---|---|
| `auto-2026-12-11.sqlite3` | Automatique — 11 décembre 2026 |
| `2026-12-11-143000.sqlite3` | Manuelle — 11 décembre 2026 à 14 h 30 |
| `…-avant-restauration.sqlite3` | Avant une restauration — 11 décembre 2026 à 14 h 30 |
| `…-avant-migration-v12.sqlite3` | Avant une mise à jour de Ristréo — 11 décembre 2026 |

Boutons : [Sauvegarder maintenant] [Exporter tout] [Vérifier que l'historique n'a pas été modifié] [Ouvrir le dossier].

Boutons radio et cases à la couleur d'accent (`accent-color: var(--accent)`).

## 5. Messages en tête d'écran

Une phrase, puis « En savoir plus » (`<details>`) pour le reste :

| Écran | Phrase |
|---|---|
| Relances | « Factures échues et non payées. » ; détail : pénalités indicatives, jamais facturées automatiquement. |
| Carte | « Vos articles et prestations habituels, proposés pendant la saisie. » |
| Mélanges | « Modèles de lignes et de conditions à appliquer à un devis ou une facture. » ; détail : appliquer copie, modifier le document ne change pas le Mélange. |
| E-reporting | « Ventes et encaissements hors facture électronique, à transmettre par la plateforme. » |

Aide des raccourcis sous la grille de l'éditeur : affichée aux 3 premières ouvertures de l'éditeur (compteur local `ristreo.aide_grille`), puis seulement dans l'aide (`?`), où une ligne la reprend déjà.

## Validation `ux-designer` : validé avec changements

Retenu avant de coder :
1. Barre : « Factures reçues » avant « Relances ». Les entrées conditionnelles vont en bas du bloc, pour ne rien faire bouger.
2. Badge de Règles porté par « Plus… » (« ⋯ » barre repliée) quand le groupe est fermé. Pas de badge tant que la ligne du bandeau est affichée sur l'écran courant ; il revient si elle est masquée jusqu'à demain.
3. Verbe selon la date du jour : « obligatoire depuis le {date} » ou « obligatoire à partir du {date} » (Factures reçues, Plateforme).
4. « Transmissions en attente ou en échec » masqué seulement si aucune plateforme n'est choisie **et** que rien n'attend.
5. La phrase de mise à jour disponible s'applique aussi au rouge, avec [Voir la mise à jour].
6. Après « Masquer jusqu'à demain », le focus va au titre de l'écran.
7. Factures reçues : bouton « Voir les plateformes », et la phrase « Le raccordement à une plateforme réelle arrive dans une prochaine version. »
8. En orange, l'urgence est dans le texte : « changent dans 5 jours, le 1er janvier 2027 » (WCAG 1.4.1).
10. Raccourcis de la barre affichés au survol et au focus seulement (`title`, `aria-keyshortcuts` gardés) : dans le nouvel ordre, ils se liraient 1, 4, 5, 3, 2…
11. « ⋯ » : nom accessible « Plus d'écrans ».
12. E-reporting : « Ventes aux particuliers ou à l'étranger, et encaissements, à déclarer par votre plateforme. » (même périmètre que la fiche `date.ereporting.*`).

Non retenu :
- 9. « Impossible de valider un document » au lieu de « Facturation bloquée » : le blocage (F-52, taux de pénalités) touche les factures, pas les devis. « Facturation bloquée » est exact.

Écarts à `J7.md`, notés au compte rendu :
- « Avant une mise à jour de Ristréo » au lieu de « Avant la mise à jour 0.2.1 » : le fichier porte la version du schéma (vN), pas celle de l'application.
- Aide repliable `<details>` (« En savoir plus ») plutôt qu'une fenêtre.
