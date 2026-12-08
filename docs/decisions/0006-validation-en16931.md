# ADR 0006 — Validation EN 16931 avant le dépôt

- Date : 08/12/2026
- Statut : accepté (J4, mode autonome ; révisable par l'utilisateur)
- Contexte : ADR 0002 §2 (« validateur Schematron en Rust à réévaluer au J4 »), `docs/jalons/J4.md`.

## Contexte

FACTURE §9.2 exige des factures conformes à EN 16931. Aujourd'hui :
- le domaine contrôle avant le figement les règles que le modèle peut violer ;
- le XML n'a qu'un seul chemin de production (`generer_cii`) ;
- chaque démonstration passe veraPDF et Mustang (`scripts/valider-facturx.sh`, Java, hors de l'application).

La question est d'embarquer un validateur Schematron (règles CEN EN 16931 et CIUS française BR-FR) dans l'application.

Évaluation du 08/12/2026 (`cargo search`, `cargo info`) :

| Crate | Version | MSRV | Constat |
|---|---|---|---|
| `schematron` | 0.20.0 | 1.98 | Moteur ISO Schematron en Rust pur. MSRV au-dessus de celle du projet (1.97). |
| `einvoice-schematron` | 0.4.0 | 1.99 | Vise les schématrons de facture électronique. MSRV au-dessus de celle du projet, série 0.x. |
| `oxixml-schematron` | 0.1.3 | 1.85 | Très jeune (0.1). |
| `xee-*` (XSLT 3.0) | 0.1.x | — | Compilateur XSLT expérimental ; les schématrons CEN sont livrés en XSLT 2. |

Aucune de ces crates n'a été essayée sur les fichiers `target/demo/` contre le résultat de référence de Mustang.

## Décision

**Pas de validateur EN 16931 embarqué au J4.** On garde :
1. les contrôles du domaine avant le figement (FACTURE §17, BR-E-02 et les autres règles déjà codées) ;
2. Mustang et veraPDF hors de l'application, sur toutes les démonstrations, à chaque jalon ;
3. la validation par la PA : un rejet revient en statut `Rejetee`, avec son motif, est affiché sur la facture et se corrige par un avoir et une nouvelle facture.

Point d'extension réservé, non codé : `ristreo_documents::valider_en16931(xml) -> Vec<Anomalie>`, appelé avant la mise en file si un validateur est adopté.

## Alternatives écartées

- **Embarquer une crate Schematron maintenant** : MSRV incompatible ou maturité insuffisante, résultats non comparés à Mustang. Un faux positif bloquerait des factures valides ; un faux négatif donnerait une fausse assurance.
- **Embarquer Mustang (Java)** : il faudrait livrer un environnement Java dans le paquet. C'est lourd et contraire à une application de bureau légère.
- **Service de validation en ligne** : contraire au « local d'abord », et il transmettrait les factures à un tiers.

## Conditions de réévaluation

À reprendre quand toutes ces conditions sont remplies :
- une crate a une MSRV inférieure ou égale à celle du projet ;
- elle est en Rust pur ;
- elle charge les schématrons CEN et BR-FR en vigueur ;
- elle donne **les mêmes résultats que Mustang** sur tout le corpus `target/demo/` et `target/facturx/`, y compris sur des fichiers volontairement faux.

L'adoption ajoutera un contrôle avant la mise en file, sans changer le schéma ni le trait `PlateformeAgreee`.
