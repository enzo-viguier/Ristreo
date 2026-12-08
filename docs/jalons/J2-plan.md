# J2 — Plan d'architecture

Tâche 1 de `J2.md`. Relu par l'agent `rust-architect` : remarques et suites dans la dernière section.

## Principes (inchangés depuis le J1)

- Le domaine décide de ce qui est légal (types de factures, déductions, contrôles, franchise) ; le stockage garantit numérotation, immuabilité, journal, sauvegarde ; `documents` met en page et écrit le XML sans logique métier ; `src-tauri` orchestre.
- Toute nouvelle mention, tout libellé de ligne généré, tout seuil ou pourcentage d'alerte : règle datée (lot `0004-j2.tsv`, migration 0004).

## Domaine

### Types de documents

| Élément | Choix |
|---|---|
| `TypeDocument::Avoir` | Série `A` (`code_serie`). Montants positifs. Titre « Avoir ». |
| `NatureFacture` (`normale`, `acompte`, `situation`, `solde`) | Champ `Document::nature_facture` (`#[serde(default)]` : les brouillons J1 restent lisibles). Titre F-05 : « Facture d'acompte », « Facture de situation », « Facture de solde ». |
| `Reference { id, numero, date, total_ttc }` | Copie figée d'un document lié (numéro + date suffisent à la référence « spécifique et non équivoque », FACTURE §7). |
| `Document::facture_origine: Option<Reference>` | Avoir → facture d'origine (BG-3 en CII). |
| `Document::factures_deduites: Vec<Reference>` | Situation et solde → factures d'acompte et de situation déduites (BG-3 répété). |
| `Document::avenant_de: Option<Reference>` | Avenant → devis accepté d'origine (DEVIS §9). |
| `Ligne::reference: Option<String>` | Numéro de la facture déduite par une ligne de déduction (contrôle de cohérence). |

Tous les nouveaux champs sont `#[serde(default)]`.

### Acompte, situation, solde (FACTURE §7, §16)

Constructeurs purs sur un devis accepté, avec en paramètre ce que le stockage a lu (`FactureLiee { reference, nature, par_taux: Vec<TotalTaux> }`, bases déjà nettes des avoirs) :

- `facturer_acompte(devis, part: Part, deja: &[FactureLiee], regles, jour)` : `Part::Pourcentage(p)` ou `Part::Montant(ttc)`. Une ligne par couple (taux, nature) des bases du devis (remise globale déduite) : « Acompte de {pourcentage} % sur le devis n° {devis} » (gabarit `libelle.acompte`), PU = base × p. Un montant TTC est converti en pourcentage du TTC du devis (écart d'un centime possible sur plusieurs taux, `[C]` signalé).
- `facturer_situation(devis, avancement_cumule, deja, …)` : lignes « Situation : avancement cumulé de {pourcentage} % du devis n° {devis} » au pourcentage cumulé, puis **une ligne de déduction par facture déjà émise** sur ce devis (acompte et situations).
- `facturer_solde(devis, deja, …)` : lignes du devis (remise globale en pourcentage convertie en montant), puis les déductions.
- Ligne de déduction : quantité −1, PU = base HT nette de la facture déduite pour ce taux (EN 16931 BR-27 interdit un prix négatif, pas une quantité négative), désignation « Déduction de la facture n° {numero} du {date} » (`libelle.deduction`), `reference = numero`. La TVA reste calculée par taux sur la base nette (FACTURE §16) : la TVA de l'acompte n'est pas facturée deux fois.
- Le total facturé cumulé sur un devis est donc toujours égal au pourcentage cumulé (situation) ou au total du devis (solde).
- Contrôles : pourcentage dans ]0, 100], cumul acompte + situation ≤ 100 %, solde positif ; chaque référence déduite a ses lignes et leur montant correspond (anomalie `FACTURE §7`).

### Avoir (FACTURE §7, §16, §17)

- `Document::avoir(facture_fige, deja_avoirs_ttc, jour)` : copie lignes, client, motif, remise ; `facture_origine` renseignée. Avoir partiel : l'utilisateur retire ou réduit des lignes.
- Régime : un avoir s'apprécie à la date de la facture d'origine (`Document::date_regime()`), pour garder « les mêmes taux » (§16) même si l'entreprise a changé de régime depuis. Les mentions restent celles de la date de l'avoir.
- Contrôles (`controler`) : référence présente (§17 « Avoir : référence à la facture d'origine ») ; `controler_avoir(avoir, origine, deja)` : taux ⊆ taux de l'origine, total TTC ≤ reste (TTC origine − avoirs précédents), même client.
- Statut calculé : `ResumeDocument::avoirs_ttc` ; `annulee_par_avoir()` (avoirs ≥ TTC) et `reste_du()`.

### Avenant (DEVIS §9)

`Document::avenant(devis_accepte, jour)` : devis brouillon lié (`avenant_de`), client, conditions et motif copiés, **lignes vides** (l'avenant décrit les modifications). Numéroté dans la série `D`. Mention `mention.avenant` « Avenant au devis n° {numero} du {date} ». Un avenant accepté se facture comme un devis.

### Franchise (FACTURE §4.1)

- `CumulAnnuel { biens, services }` (HT, avoirs déduits) ; `ca_par_nature(fige) -> (biens, services)` : bases des lignes par nature, remise globale ventilée au prorata.
- `suivi_franchise(cumul, date, regles) -> SuiviFranchise` : pour chaque nature, seuils base et majoré lus à la date (`franchise.seuil_*`), état `Sous | Approche | BaseDepassee | MajoreDepasse | SeuilInconnu` ; approche au-delà de `franchise.alerte_pourcentage` (`[C]`, 90).
- Activité mixte : le total (biens + services) est comparé aux seuils « biens », les services seuls aux seuils « services » (`[C]`, règle `franchise.mixte.total_sur_seuil_biens`).
- `controler_franchise(entreprise, document, cumul, regles) -> Vec<Anomalie>` : bloque une facture en franchise dont le montant fait dépasser un seuil majoré (« TVA due dès cette opération : changez de régime dans le Profil à compter du … »). Seuil non renseigné à la date : pas de blocage (alerte seulement).
- Base du cumul : factures et avoirs validés, par date d'émission (`[C]` : le chiffre d'affaires de la franchise pourrait s'entendre des encaissements).

### Factur-X (contrôles domaine)

Avant figement d'une facture ou d'un avoir (`controler`) : BR-E-02 / BR-AE-02 / BR-IC-02 / BR-G-02 : n° de TVA du vendeur exigé pour les catégories E, AE, K, G (franchise comprise, voir ADR 0002) ; BR-O-02 : aucun n° de TVA pour la catégorie O.

## Documents

- `generer_cii` : `TypeCode` 380 / 386 (acompte) / 381 (avoir) ; BG-3 `InvoiceReferencedDocument` (origine de l'avoir, factures déduites) ; BG-27 remise de ligne (`AppliedTradeAllowanceCharge` dans le prix brut/net : prix net = PU × (1 − r), montant de ligne inchangé) ; BG-20 remise globale (`SpecifiedTradeAllowanceCharge` par taux, montant = part ventilée) ; `LineTotalAmount` en-tête = somme des lignes, `AllowanceTotalAmount`. Suppression de `Error::RemiseNonGeree`.
- Gabarit : titre et références (facture d'origine, déductions) imprimés depuis le figé.
- `extraire_xml(pdf)` public (export, test d'intégration).

## Stockage (migrations 0004 et 0005, non destructives)

- `ALTER TABLE document ADD COLUMN xml BLOB` ; `ADD COLUMN origine_id TEXT` (avoir → facture, avenant → devis) ; `ALTER TABLE ligne ADD COLUMN reference TEXT`.
- Le type SQL `avoir` est refusé par le `CHECK` de 0001 (non modifiable sans reconstruire la table) : un avoir est stocké `type = 'facture'`, `entete.type_document = avoir` fait foi ; le code de série vient du domaine. Les déclencheurs d'émission (`facture` → `validee`) s'appliquent donc tels quels.
- Déclencheurs ajoutés : `xml` et `origine_id` immuables après émission.
- Lot de règles `0004-j2.tsv`.
- `emettre` : `Emission` reçoit `liees` (factures du même devis / facture d'origine et avoirs déjà émis) et `cumul_franchise` lus dans la transaction ; `Production` gagne `xml: Option<Vec<u8>>` ; le journal ajoute `sha256_xml`, vérifié par `verifier_journal`.
- `factures_liees(devis_id)`, `avoirs_de(facture_id)`, `cumul_annuel(annee)` ; `ResumeDocument::avoirs_ttc`.
- Sauvegarde : `Base::sauvegarder(chemin)` (`rusqlite::backup`, fonctionnalité `backup`) ; `Base::restaurer(source, cible)` : ouvre la copie, `verifier_journal`, puis remplace le fichier (copie temporaire + renommage) ; refus si le journal est altéré.
- Export : `Base::exporter(dossier)` écrit `NUMERO.pdf`, `NUMERO.xml`, `donnees.json` (profil, clients, documents figés), `journal.json`, `LISEZMOI.txt` (conservation 10 ans) ; aucun zip (aucune crate présente).

## Application

Commandes : `creer_avoir`, `facturer_acompte`, `facturer_situation`, `facturer_solde`, `creer_avenant`, `factures_liees`, `suivi_franchise`, `sauvegarder`, `restaurer`, `exporter_tout`, sauvegarde automatique au démarrage (une par jour, dossier `sauvegardes/` des données de l'application, 30 dernières conservées : seules les copies de sauvegarde sont supprimées, jamais une pièce). Aperçu d'un document émis : `DocumentFige::logo_sha256` (empreinte du logo utilisé à l'émission) et table `logo_fige (sha256 PRIMARY KEY, octets)` en ajout seul (migration 0004) ; l'aperçu lit le logo par son empreinte. Documents du J1 (sans empreinte) : aperçu sans logo, avec la mention « Aperçu : le PDF exporté fait foi ».

## Interface

Écran document émis : « Créer un avoir » ; devis accepté : menu « Facturer » (acompte, situation, solde) et « Avenant » ; tableau de bord : jauge franchise ; écran « Sauvegarde et export ».

## Remarques de `rust-architect` et suites

| Remarque | Suite |
|---|---|
| Déductions à quantité −1 valides (BR-27 ne vise que le prix) si une ligne par (facture, taux, nature), remise globale jamais appliquée aux déductions, solde négatif refusé | Appliqué : `calculer_totaux` et `bases` ne ventilent la remise que sur les lignes sans `reference` ; solde négatif → message « établissez un avoir ». Vérifié avec Mustang (essai). |
| Avoir stocké `type = 'facture'` : les filtres et le cumul de franchise le liraient comme une facture | Colonne `genre` (`avoir`, `acompte`, `situation`, `solde`) ajoutée par la migration 0005, immuable après émission ; les filtres, sommes et liens la lisent. |
| Régime de l'avoir : les mentions dépendant du régime doivent suivre `date_regime()` | Appliqué (franchise, exonération, `sans_tva`) ; tests dans les deux sens. |
| `logo_fige` : déclencheurs anti-modification, empreinte calculée en Rust, `INSERT OR IGNORE`, empreinte écrite dans le figé avant l'empreinte du document, table exportée | Appliqué. |
| Remplacer le fichier de base ouvert (WAL, Windows) n'est pas sûr | Restauration par `Connection::restore` sur la connexion ouverte, après contrôle de la copie (`user_version`, `integrity_check`, `verifier_journal`) et sauvegarde automatique de la base actuelle ; `migrer()` relancé. |
| Restaurer une copie ancienne réattribuerait des numéros déjà émis | Refus si la dernière empreinte du journal actuel est absente du journal de la copie (sauf base sans journal). |
| BR-E-02 : remplir BT-32 (`FC`) au lieu de bloquer | Non retenu : le tableau « Décisions » de `J2.md` impose une source officielle pour la valeur attendue ; sans elle, blocage (ADR 0002, `[C]`, à arbitrer par l'utilisateur). |
| `verifier_journal` doit accepter les entrées du J1 sans `sha256_xml` | Appliqué. |

Écart de numérotation : le lot de règles est inséré par la migration 0004 (committée avec le domaine), le schéma par la migration 0005.
