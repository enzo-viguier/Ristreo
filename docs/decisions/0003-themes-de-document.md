# ADR 0003 — Thèmes de document

- Date : 08/12/2026
- Statut : accepté (J3, mode autonome ; révisable par l'utilisateur)
- Contexte : J3 demande au moins 8 thèmes réglables et l'assurance qu'aucun thème ne masque une mention obligatoire (CLAUDE.md, invariant « Mentions »).

## Décision

1. **Une fonction commune obligatoire.** `modeles/commun.typ` imprime toutes les mentions, l'IBAN, le bloc d'acceptation, le formulaire de rétractation et joint le `factur-x.xml` (`pied-legal`). Chaque thème (`modeles/themes/<nom>.typ`) ne fait que de la mise en forme et doit l'appeler. Un thème qui l'oublie perd aussi son XML : Mustang échoue.
2. **Styles imposés aux mentions.** Couleur sombre du thème (jamais la couleur réglable), 8 pt minimum, sans césure, chaque mention insécable.
3. **Thème par entreprise, figé via le vendeur.** `Entreprise::theme` (`serde(default)` = `sobre`). `preparer` copie déjà l'entreprise dans `DocumentFige::vendeur` : un document émis garde son thème, et les figés du J1/J2 se relisent en `sobre`. Pas de thème par document au J3 (ajout possible sans migration).
4. **Preuve par extraction du texte.** Le test `f_mentions_aucun_theme_ne_masque_une_mention` rend chaque thème × chaque démonstration et cherche dans le texte extrait du PDF (`lopdf::Document::extract_text`) chaque mention du figé, espaces retirés.

## Alternatives écartées

- Thèmes libres sans fonction commune : rien n'empêcherait d'omettre une mention.
- Contrôle visuel seul : non reproductible.
- Analyse des cadres Typst (taille, couleur, position de chaque texte) : plus complète, plus coûteuse ; gardée en réserve si la relecture visuelle trouve un cas que l'extraction ne voit pas.

## Conséquences

- Limite connue : un texte blanc ou minuscule passerait l'extraction ; d'où les styles imposés (point 2) et la relecture `ux-designer`.
- Modifier un fichier de thème dans une version future change l'aperçu d'un ancien document, pas son PDF stocké, qui fait foi (empreinte au journal).
- Le contraste de la couleur réglable (4,5:1 sur blanc) est calculé en `f64` : ce n'est pas un montant.
