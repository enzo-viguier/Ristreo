# ADR 0004 — Envoi d'e-mail et secret SMTP

- Date : 08/12/2026
- Statut : accepté (J3, mode autonome ; révisable par l'utilisateur)
- Contexte : J3 envoie devis, factures et relances par e-mail, sans compte Ristréo et hors ligne d'abord.

## Décision

1. **SMTP de l'utilisateur** avec `lettre` 0.11 (rustls, sans OpenSSL). Transport de production chiffré uniquement : TLS implicite (465) ou STARTTLS (587), jamais en clair.
2. **Mot de passe dans le trousseau du système** (`keyring` 4 : Keychain, Gestionnaire d'identification Windows, Secret Service). Jamais en base, dans un fichier, dans le journal ou dans les traces. La configuration SMTP (sans secret) est un réglage en base. Trousseau indisponible : pas de repli en clair, l'utilisateur passe par sa messagerie.
3. **Repli « Ouvrir dans ma messagerie »** : `mailto:` (via `tauri-plugin-opener`, appelé depuis Rust) et affichage du PDF exporté à joindre.
4. **Journalisation dans le journal d'audit** (événement `envoi` : destinataires, objet, empreinte du PDF, mode), sans le corps du message ni aucun secret. Pas de table dédiée : le journal est déjà en ajout seul, chaîné et exporté.
5. **Avertissement FACTURE §9.2** affiché à l'envoi d'une facture B2B : à l'échéance, l'e-mail ne remplace pas la transmission par une plateforme agréée (règle datée).

## Alternatives écartées

- Mot de passe chiffré en base avec une clé locale : la clé serait sur le même disque.
- Service d'envoi tiers : contraire au « local d'abord, sans compte ».
- `mailto:` seul : pas de pièce jointe possible.

## Conséquences

- Sous Linux, l'enregistrement du mot de passe exige un service Secret Service actif (GNOME Keyring, KWallet).
- Un envoi réussi mais non journalisé (arrêt brutal entre les deux) est possible et accepté ; le journal n'est jamais écrit avant l'envoi.
