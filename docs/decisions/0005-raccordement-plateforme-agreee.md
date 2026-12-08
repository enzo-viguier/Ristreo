# ADR 0005 — Raccordement à une plateforme agréée

- Date : 08/12/2026
- Statut : accepté (J4, mode autonome ; révisable par l'utilisateur)
- Contexte : `docs/jalons/J4.md`, FACTURE §9 à §11, plan `docs/jalons/J4-plan.md`.

## Contexte

À partir du 01/09/2027, les PME et micro-entreprises doivent émettre leurs factures B2B par une plateforme agréée (PA), transmettre l'e-reporting et suivre les statuts du cycle de vie (FACTURE §9). Ristréo n'est pas une PA : il s'y raccorde (« solution compatible », `[C]` FACTURE §9.4).

Deux contraintes :
- Aucune PA n'est choisie et aucun accès n'est fourni.
- Les spécifications externes DGFiP (codes de statut, format de l'e-reporting, 34 données obligatoires) ne sont pas dans le dépôt.

Ristréo doit rester local d'abord. La validation d'une facture (numéro, figé, PDF) ne doit jamais attendre le réseau.

## Décision

1. **Trait `PlateformeAgreee` dans le domaine, synchrone, sans I/O.** Opérations couvertes : déposer, lire les statuts, envoyer un statut, interroger l'annuaire, recevoir les factures, transmettre l'e-reporting. Les implémentations sont hors du domaine (`src-tauri/src/pa/`). L'application les appelle dans `spawn_blocking`, verrou de la base relâché, comme l'envoi d'e-mail (ADR 0004).
2. **Types internes à Ristréo.** Les codes de statut (`Deposee`, `Rejetee`, `Refusee`, `Encaissee`, `Acceptee`, `Autre`), l'e-reporting (une ligne par document et par taux) et les erreurs (`Temporaire`, `Definitive`, `Configuration`) sont propres à Ristréo. L'adaptateur d'une PA traduit dans les deux sens et **conserve le code brut reçu**. Aucun code ni champ DGFiP n'est écrit dans le code ; les valeurs citées par FACTURE sont des règles datées (lot 0009), les autres sont absentes et signalées.
3. **PA simulée** dans `src-tauri` (pas de crate dédiée tant qu'il n'existe qu'une implémentation) : sans état, déterministe, scénarios lus dans l'identifiant qu'elle renvoie. Tout ce qu'elle produit est marqué « simulée ». C'est la seule PA disponible au J4.
4. **File d'envoi en ajout seul** : `operation_pa` (une ligne par chose à transmettre) et `tentative_pa` (une ligne par essai). L'état d'une opération se déduit de ses tentatives, rien n'est réécrit. Un index unique partiel interdit deux réussites pour la même opération. Une réussite écrit l'événement `transmission_pa` dans le journal chaîné.
5. **Mise en file dans la transaction d'émission**, appel à la PA par une seule tâche de fond (la « pompe »), avec reprise automatique (délai croissant, 6 h au plus) et rejeu manuel. Un échec définitif se rejoue par une nouvelle opération.
6. **Idempotence** : l'identifiant de l'opération est envoyé comme clé de dépôt. L'empreinte du fichier déposé doit être celle de l'émission (journal), sinon le dépôt est refusé.
7. **Secret d'API au trousseau** (`keyring`, entrée `pa:<plateforme>:<compte>`), jamais en base, dans le journal, dans les erreurs ni dans les traces. Le réglage `pa` ne contient aucun champ secret.
8. **Statuts en historique ajout seul** (`statut_pa`, dédoublonnés par empreinte). Le statut affiché est le dernier reçu.
9. **« Payée » enrichi sans migration destructive** : table `encaissement` (date, montants par taux de TVA). Le statut `payee` existant est atteint quand le cumul couvre le reste dû. Pas d'encaissement pour un particulier (périmètre v1).
10. **Factures reçues stockées telles que reçues** (`facture_recue`, octets, empreinte, identifiant de la PA unique), jamais modifiées ni supprimées. Leurs données sont lues à la réception, à titre d'affichage.

## Alternatives écartées

- **Trait `async` dans le domaine** : il imposerait un exécuteur et des dépendances d'I/O au domaine.
- **Table de file avec une colonne d'état mise à jour** : plus simple à lire, mais pas en ajout seul ; la trace des tentatives serait perdue.
- **Dépôt synchrone pendant la validation** : une coupure bloquerait la numérotation, ou forcerait à annuler une facture validée.
- **Codes DGFiP « probables » en dur ou en règles** : ce serait inventer une valeur légale. Les codes internes et le code brut conservé suffisent jusqu'à la publication des spécifications.
- **Crate `ristreo-pa`** : prématurée pour une seule implémentation, qui dépend de `ristreo-documents` comme `src-tauri`.
- **PA simulée avec état persistant** : il faudrait un stockage en plus ; le déterminisme par identifiant suffit aux tests et à la démonstration.

## Conséquences

- L'adaptateur d'une PA réelle doit :
  - respecter la clé d'idempotence, ou vérifier un dépôt par numéro de facture avant de rejouer ;
  - classer ses erreurs en temporaires et définitives ;
  - ne jamais recopier le secret dans un message ;
  - traduire les codes de statut.
  À faire par l'utilisateur avec l'accès fourni.
- Les dépôts faits sur la PA simulée ne valent pas dépôt. Au passage à une PA réelle, ils sont proposés à nouveau.
- Avant l'échéance, une facture n'est mise en file que si une PA est configurée. Configurer une PA plus tard ne redépose pas des factures déjà envoyées par e-mail.
- Spécifications DGFiP publiées : on ajoute des règles et on modifie l'adaptateur, sans migration du schéma.
