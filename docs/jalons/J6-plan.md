# J6 — Plan

Tâche 1 de `J6.md`. Plan court, écrit sans agent `rust-architect` : le tableau « Décisions » de `J6.md` tranche déjà les choix structurants (aucune migration, aucun changement de schéma), il ne restait que des choix d'emplacement. Écart noté dans le compte rendu.

## 1. Libellé du statut d'un devis

| Élément | Choix |
|---|---|
| Où calculer « au moins un envoi » | Dans la requête des résumés (`Base::resumes`, `crates/ristreo-stockage/src/documents.rs`) : sous-requête sur `journal` (`evenement = 'envoi'`, `json_extract(donnees, '$.genre') = 'document'`), date du **premier** envoi. Un seul calcul pour la liste des documents, la fiche client (historique), le choix du devis à facturer. |
| Type | `ResumeDocument::envoye_le: Option<NaiveDate>` (`#[serde(default)]`). Rien de stocké : champ calculé. |
| Éditeur | Il lit un `Document`, pas un résumé : commande `envoye_le(id)` → `Base::envoye_le`, même sous-requête. Rechargée après un envoi ou « Marquer comme envoyé ». |
| Libellé | `libelle_statut(type, statut, expire, envoye_le) -> String` dans `ristreo-ui` (seul endroit) : devis `Envoye` sans envoi → « Validé — à envoyer » ; avec envoi → « Envoyé le JJ/MM/AAAA » ; expiré → « Expiré » (inchangé, la validité prime). Test natif. |
| Statut stocké | Inchangé (`envoye` = numéroté et verrouillé, DEVIS §9). Filtres, relances, palette, expiration inchangés. |

## 2. Canaux d'envoi

Événement `envoi` du journal, données JSON `Envoi { genre, mode, destinataires, objet, sha256_pdf, penalites }`, en ajout seul (`Base::journaliser_envoi`).

| `mode` | Origine | État |
|---|---|---|
| `smtp` | Envoyé par Ristréo | existant |
| `messagerie` | Lien `mailto:` (« Ouvrir dans ma messagerie ») | existant depuis le J3 ; **gardé tel quel** au lieu de `mailto` (J6.md) pour ne pas avoir deux valeurs pour le même canal dans les journaux déjà écrits |
| `manuel` | « Marquer comme envoyé » (remise en main propre, courrier…) | nouveau : `Base::marquer_envoye(id, horodatage)`, devis uniquement, `destinataires` vide, pas de PDF |

Les entrées existantes restent lisibles (mêmes champs). `premiere_relance` ne compte que `smtp` : inchangé.

## 3. Forme juridique

- `recherche::forme` : correspondances depuis la nomenclature INSEE des catégories juridiques (niveau III, version du 01/09/2022, https://www.insee.fr/fr/information/2028129).
- `1000` (entrepreneur individuel) → aucune : l'INSEE ne distingue pas micro-entrepreneur et EI au réel.
- Commande `rechercher_entreprise` → `Preremplissage { entreprise, forme_trouvee }`. Forme inconnue : l'interface vide le choix (« Forme juridique à choisir : nous n'avons pas pu la déduire ») ; l'assistant refuse « Continuer » à l'étape 1 tant qu'elle n'est pas choisie (`etape_bloquee`, test natif dans `ristreo-ui`).

## 4. Envoi sans SMTP

Le serveur exporte déjà le PDF dans `Documents/Ristréo` avant d'ouvrir le `mailto:` et journalise l'envoi. Seul le texte du dialogue change selon `smtp`.

## 5. Dialogues

`Modal` : focus sur le premier élément **actif** (les boutons désactivés sont ignorés), sinon sur le dialogue lui-même (`tabindex="-1"`) ; un clic sur le voile ne sort pas le focus du dialogue. Échap reste géré par le dialogue.

## 6. « Enregistré »

`autosave` : la fonction d'enregistrement renvoie `Ok(true)` si elle a écrit, `Ok(false)` sinon (rien changé depuis le dernier état chargé ou enregistré, nom vide) ; « Enregistré » seulement après `Ok(true)`. Profil, clients et Mélanges comparent avec une référence posée au chargement.

## 7. Garde-fou des écouteurs

Test natif `ristreo-ui` qui parcourt `src/` et refuse `window_event_listener` hors `util.rs` et `app.rs`.

## 8. Notes de version

`NOUVEAUTES.md` (section `## 0.3.0`) ; `scripts/notes-de-version.sh` l'extrait, sinon revient aux commits ; option `--exiger` utilisée par `publier.yml` pour échouer si la section manque.

## Tests prévus

- Stockage : devis validé → `envoye_le` vide ; après `smtp`, `messagerie`, `manuel` → date ; facture non concernée ; `marquer_envoye` refusé sur un brouillon et sur une facture ; chaîne du journal vérifiée après « manuel ».
- `src-tauri` : un code connu par forme, code inconnu → `None`.
- `ristreo-ui` : `libelle_statut`, `etape_bloquee`, garde-fou des écouteurs.
