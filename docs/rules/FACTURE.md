# FACTURE.md : règles françaises de facturation (spécification Ristréo)

Version du 8 décembre 2026.

> **Limites.** Document établi à partir de recherches web, pas par un juriste ni un expert-comptable. Il vise à être large, mais **ne peut pas être garanti complet à 100 %** (secteurs réglementés, outre-mer, international, textes en cours de parution). À faire valider avant la mise en production.

## Légende

`OBL` obligatoire · `COND` obligatoire sous condition · `RECO` recommandé
`[V]` vu dans une source consultée (officielle ou spécialisée, §20) · `[C]` connaissance générale **non revérifiée**, à valider

## 0. Dates à coder comme règles datées

| Date | Changement | Src |
|---|---|---|
| 01/09/2026 (passé) | Toutes les entreprises assujetties doivent **recevoir** des factures électroniques. Grandes entreprises et ETI doivent **émettre** | `[V]` |
| 01/01/2027 | La TVA passe du CGI au CIBS : nouvelles références sur les factures (anciennes admises jusqu'au 30/06/2028) | `[V]` |
| 01/01/2027 | Nouveaux taux semestriels de pénalités de retard à relever | `[C]` |
| 01/09/2027 | **PME, TPE, micro** : émission électronique, e-reporting, 4 nouvelles mentions | `[V]` |

Ne jamais coder une mention ou un taux en dur : table `regle(valide_du, valide_au, valeur)`, résolue selon la date d'émission.

## 1. Quand une facture est obligatoire

| Cas | Règle | Src |
|---|---|---|
| Entre professionnels | Toujours | `[V]` |
| Acompte (B2B) | Facture d'acompte (exception : livraisons intracommunautaires de biens) | `[V]`, exception `[C]` |
| Service à un particulier ≥ 25 € TTC | Note obligatoire, avant paiement (arrêté 83-50/A) | `[V]` |
| Service < 25 € TTC | Sur demande | `[V]` |
| Travaux immobiliers pour un particulier | Note obligatoire (CGI 290 quinquies) | `[V]` |
| Vente de biens à un particulier | En principe sur demande ; obligatoire pour la vente à distance intracommunautaire et certains cas | `[C]` |

**Note à un particulier** (minimum) `[V]` : date de rédaction, nom et adresse du prestataire, nom du client (sauf opposition), date et lieu d'exécution, décompte détaillé (quantité, prix), total HT et TTC. Ristréo applique le format facture complet.

**Moment d'émission** : dès la livraison ou la fin de la prestation `[V]`. Facture récapitulative mensuelle possible ; en intracommunautaire, au plus tard le 15 du mois suivant `[C]`.

## 2. Mentions générales

Sources principales : CGI ann. II art. 242 nonies A, C. com. L441-9 et R123-237, Service-Public F31808.

### 2.1 Document

| ID | Mention | Niveau |
|---|---|---|
| F-01 | Date d'émission | OBL `[V]` |
| F-02 | Numéro unique, séquence **chronologique et continue** | OBL `[V]` |
| F-03 | Date de la vente, de fin de prestation ou de versement de l'acompte | COND : déterminée et différente de l'émission `[V]` |
| F-04 | N° de bon de commande | COND : établi par l'acheteur `[V]` |
| F-05 | Titre « Facture », « Facture d'acompte », « Avoir » | RECO |

### 2.2 Vendeur

| ID | Mention | Niveau |
|---|---|---|
| F-10 | Nom ou dénomination, adresse du siège ; adresse de facturation si différente | OBL `[V]` |
| F-11 | « EI » ou « Entrepreneur individuel » avant ou après le nom | COND : entreprise individuelle `[V]` |
| F-12 | SIREN / SIRET | OBL `[V]` |
| F-13 | « RCS » + ville du greffe | COND `[V]` |
| F-14 | Forme juridique et capital social | COND : société `[V]` |
| F-15 | « En liquidation » ; « locataire-gérant » / « gérant-mandataire » ; contrat d'appui ; données de société étrangère | COND `[V]` |
| F-16 | N° de TVA intracommunautaire | COND : peut être omis si ≤ 150 € HT ou franchise `[V]` (sauf opérations intracommunautaires, §5) |
| F-17 | Représentant fiscal : nom, adresse, n° TVA | COND `[V]` |
| F-18 | « Membre d'un assujetti unique » + nom, adresse, n° TVA | COND `[V]` |
| F-19 | Assurance professionnelle : assureur ou garant, coordonnées, couverture géographique, contrat | COND : artisan / assurance obligatoire `[V]` |
| F-20 | Association agréée : adhésion et acceptation des chèques et cartes | COND `[V]` |

### 2.3 Client

| ID | Mention | Niveau |
|---|---|---|
| F-30 | Nom ou dénomination et adresse ; adresse de facturation si différente | OBL `[V]` (particulier : sauf opposition) |
| F-31 | N° TVA du client | COND : il est redevable (autoliquidation) ou livraison intracommunautaire `[V]` |
| F-32 | **SIREN du client** | COND : client entreprise, nouvelle mention §9 `[V]` |
| F-33 | **Adresse de livraison** si différente | COND : nouvelle mention §9 `[V]` |

### 2.4 Lignes et totaux

| ID | Mention | Niveau |
|---|---|---|
| F-40 | Désignation précise (nature, marque, référence ; matériaux et main-d'œuvre) | OBL `[V]` |
| F-41 | Quantité | OBL `[V]` |
| F-42 | Prix unitaire HT | OBL `[V]` |
| F-43 | Taux de TVA ou exonération, par ligne | OBL `[V]` |
| F-44 | Rabais, remises, ristournes acquis et liés à l'opération | COND `[V]` |
| F-45 | Majorations (transport, emballage) | COND `[V]` |
| F-46 | Total HT **par taux**, TVA par taux, TVA totale | OBL `[V]` |
| F-47 | Total HT et total TTC | OBL `[V]` |
| F-48 | **Nature des opérations** : biens, services, ou les deux | COND : nouvelle mention §9 `[V]` |
| F-49 | « Option pour le paiement de la taxe d'après les débits » | COND : option exercée, §9 `[V]` |

### 2.5 Règlement

| ID | Mention | B2B | B2C |
|---|---|---|---|
| F-50 | Date d'échéance | OBL `[V]` | RECO |
| F-51 | Conditions d'escompte ; sinon `Escompte pour paiement anticipé : néant` | OBL `[V]` | RECO |
| F-52 | Taux des pénalités de retard | OBL `[V]` | non requis |
| F-53 | `Indemnité forfaitaire pour frais de recouvrement en cas de retard de paiement : 40 €` | OBL `[V]` | **ne pas appliquer** `[V]` |

## 3. Délais et pénalités (B2B)

- Délai par défaut : **30 jours** après réception des marchandises ou exécution. `[V]`
- Délai convenu maximal : **60 jours** après émission, ou **45 jours fin de mois** si prévu expressément. `[V]`
- Facture périodique : 45 jours après émission maximum. `[C]` Certains secteurs (alimentaire, transport) ont des délais plus courts. `[C]`
- Taux contractuel : **au moins 3 fois le taux d'intérêt légal** (8,25 % au 2e semestre 2026). `[V]`
- Sans taux prévu : taux BCE + 10 points (12,40 % au 2e semestre 2026). `[V]`
- Pénalités dues sans rappel dès le lendemain de l'échéance. `[C]`
- Calcul : `TTC impayé × taux × jours de retard / 365`.
- Particulier : intérêt au taux légal des particuliers après mise en demeure (6,84 % au 2e semestre 2026), pas d'indemnité de 40 €. taux `[V]`, mise en demeure `[C]`
- Clients publics : régime propre de la commande publique (30 jours en général). `[C]`

## 4. Régimes de TVA

### 4.1 Franchise en base (dont beaucoup de micro-entreprises)

- Aucune TVA sur la facture : ni taux, ni montant. Pas de TVA récupérable.
- Mention obligatoire `[V]` :
  - jusqu'au 31/12/2026 : `TVA non applicable, art. 293 B du CGI`
  - à partir du 01/01/2027 : `TVA non applicable, article L. 233-3 du CIBS`
- Le n° de TVA peut être omis. `[V]` Les autres mentions restent obligatoires.
- La franchise **n'exonère pas** de la facturation électronique ni du e-reporting. `[V]`

Seuils 2026 `[V]` :

| Activité | Seuil de base | Seuil majoré |
|---|---|---|
| Ventes de marchandises, hébergement | 85 000 € | 93 500 € |
| Prestations de services | 37 500 € | 41 250 € |
| Avocats, auteurs, artistes (activités spécifiques) | 50 000 € | à vérifier |

- Base dépassée (sans le majoré) : TVA au 1er janvier suivant. Majoré dépassé : TVA **dès le dépassement**. `[V]`
- Activités mixtes, prorata de création, outre-mer : seuils différents. `[C]`
- Le logiciel doit **alerter** à l'approche des seuils et permettre de changer de régime à une date donnée.
- Une facture qui affiche de la TVA rend cette TVA due, même émise à tort. `[C]`

### 4.2 Taux (redevables)

| Zone | Taux | Src |
|---|---|---|
| Métropole | 20 %, 10 %, 5,5 %, 2,1 % | `[C]` |
| Corse (taux particuliers) | 0,9 %, 2,1 %, 10 %, 13 % (+ 20 %) | `[C]` |
| Guadeloupe, Martinique, Réunion | 8,5 %, 2,1 %, taux spécifiques 1,75 % et 1,05 % | `[C]` |
| Guyane, Mayotte | TVA non applicable (`art. 294 du CGI`) | `[C]` |

Taux paramétrables, jamais figés. Le choix du taux reste la responsabilité de l'utilisateur.

Travaux en logement à 10 % / 5,5 % : certification du client (voir DEVIS.md §5, modèles BOI-LETTRE-000280). `[V]`

### 4.3 TVA sur les débits / encaissements

Biens : exigible à la livraison. Services : à l'encaissement, sauf option pour les débits. `[V]` Stocker l'option au niveau de l'entreprise.

## 5. Mentions particulières de TVA

| Situation | Mention jusqu'au 31/12/2026 | À partir de 2027 | Src |
|---|---|---|---|
| Autoliquidation (général) | `Autoliquidation` | inchangée | `[V]` |
| Sous-traitance BTP (sous-traitant redevable) | `Autoliquidation` (CGI 283, 2 nonies), HT seul | libellé inchangé | `[V]` |
| Sous-traitant BTP **en franchise** | mention de franchise, **pas** d'autoliquidation | idem | `[V]` |
| Livraison intracommunautaire de biens | `Exonération TVA, art. 262 ter-I du CGI` + n° TVA vendeur **et** client | `art. L. 213-13 du CIBS` (probable) | `[V]` |
| Exportation de biens | `Exonération de TVA, art. 262 I du CGI` | `art. L. 213-14 du CIBS` (probable) | `[V]` secondaire |
| Service B2B, client UE | `Autoliquidation` + n° TVA des deux parties | `art. L. 211-92 du CIBS` (probable) | `[V]` secondaire |
| Service B2B, client hors UE | `TVA non applicable, art. 259, 1° du CGI` | `art. L. 211-92 du CIBS` (probable) | `[V]` secondaire |
| Biens d'occasion (marge) | `Régime particulier - Biens d'occasion` ; **aucune TVA affichée** | à vérifier | `[V]`, libellé `[C]` |
| Objets d'art | `Régime particulier - Objets d'art` | à vérifier | `[C]` |
| Collection, antiquités | `Régime particulier - Objets de collection et d'antiquité` | à vérifier | `[C]` |
| Agences de voyages | `Régime particulier - Agences de voyages` | à vérifier | `[V]` |
| Auto-facturation | `Autofacturation` | inchangée | `[V]` |
| Soins de santé | `Exonération de TVA, art. 261, 4, 1° du CGI` | à vérifier | `[C]` |
| Formation professionnelle exonérée | `Exonération de TVA, art. 261, 4, 4° du CGI` | à vérifier | `[C]` |
| Association non lucrative exonérée | `Exonération de TVA, art. 261, 7, 1° du CGI` | à vérifier | `[C]` |

- Les références CIBS marquées « probable » attendent un décret. Les références CGI restent admises jusqu'au 30/06/2028 `[V]` : **par défaut, les conserver** sauf pour la franchise (L. 233-3).
- Toute exonération exige sa référence (omission possible si ≤ 150 € HT, hors intracommunautaire). `[V]`
- Ventes à distance à des particuliers de l'UE : au-delà de 10 000 € par an, TVA du pays du client (guichet OSS). `[C]`
- Moyens de transport neufs intracommunautaires : caractéristiques obligatoires. `[V]` Ventes aux enchères : règles propres. `[V]`

## 6. Autres mentions sectorielles

| Situation | Mention | Src |
|---|---|---|
| Équipements électriques, meubles | Éco-participation, affichée à part | `[V]` |
| Supports d'enregistrement | Rémunération pour copie privée | `[V]` |
| Biens vendus à un particulier : électroménager, informatique, électronique, téléphonie, photo, bricolage/jardinage motorisé, jeux, sport, montres, luminaires, lunettes de soleil, ameublement | Existence et durée de la garantie légale de conformité (2 ans minimum) | `[V]` |
| Client particulier | Médiateur de la consommation | `[C]` |
| Artisan / bâtiment | Assurance ; attestation décennale jointe | `[V]` |
| Travaux avec déchets | Bordereau de dépôt des déchets disponible | `[C]` |

## 7. Types de documents

| Type | Règles |
|---|---|
| Facture | §2 |
| **Acompte** | Facture à part entière, numérotée ; TVA selon exigibilité ; lien vers le devis |
| **Solde** | Montant total, **déduction des acomptes** avec leurs numéros et dates |
| **Situation** (travaux) | Avancement cumulé, déjà facturé, à payer ; retenue de garantie (5 % max) `[C]` |
| **Avoir / rectificative** | Référence **spécifique et non équivoque** à la facture d'origine ; mentions d'une facture ; numérotation continue `[V]` |
| Récurrente | Chaque occurrence est une facture complète |
| Pro forma | **Pas une facture** : l'indiquer, séquence distincte, hors comptabilité `[C]` |
| Auto-facture / mandat | Mandat préalable écrit ; mention `Autofacturation` `[V]` |

**Une facture émise n'est jamais modifiée ni supprimée.** Correction = avoir, puis nouvelle facture si besoin.

## 8. Numérotation (règles de développement)

- Séquence chronologique et continue, sans trou ni doublon. `[V]`
- Séries multiples possibles (par année, site, type) si justifiées, chacune continue. `[C]` Format conseillé : `F2027-000123`, avoirs `A2027-000001`.
- Numéro attribué **uniquement à la validation** (transaction atomique en base), jamais au brouillon.
- Date d'émission non antérieure à la dernière facture de la série.
- Une facture annulée garde son numéro.
- Reprise depuis un autre outil : permettre de fixer le premier numéro, une seule fois.

## 9. Facturation électronique

### 9.1 Périmètre

| Flux | Obligation |
|---|---|
| B2B entre assujettis établis en France (franchise comprise) | **E-invoicing** via une plateforme agréée (PA) |
| B2C, associations non assujetties, clients étrangers | **E-reporting** de transaction |
| Services encaissés (TVA à l'encaissement), acomptes | **E-reporting de paiement** |
| Secteur public (B2G) | Chorus Pro `[C]` |

`[V]` sauf mention. Une association non assujettie n'a ni émission, ni réception, ni e-reporting. `[V]` Les assujettis non établis en France sont hors e-invoicing. `[V]`

### 9.2 Formats et contenu

- Formats : **Factur-X** (PDF + XML), **UBL**, **CII**, conformes à **EN 16931**. `[V]`
- Un PDF simple envoyé par e-mail ne suffit plus en B2B à partir de l'échéance. `[V]`
- Les mentions doivent figurer dans les **données structurées**, pas seulement sur le PDF. `[V]`
- 4 nouvelles mentions (F-32, F-33, F-48, F-49) : depuis le 01/09/2026 pour GE/ETI, **01/09/2027 pour PME et micro**. `[V]`
- La DGFiP indique 34 données obligatoires à partir de 2027. `[V]` Récupérer la liste dans les **spécifications externes** de la DGFiP (non détaillées ici).

### 9.3 Statuts et e-reporting

- Statuts obligatoires du cycle de vie : déposée, rejetée, refusée, encaissée. `[C]`
- « Encaissée » transporte date et montant encaissé par taux de TVA. `[V]`
- Données de paiement : franchise en base, **tous les 2 mois** ; réel normal mensuel, au moins mensuel. Les autres fréquences dépendent du régime. `[V]`
- Pas d'e-reporting de paiement si option débits ou autoliquidation. `[V]`

### 9.4 Architecture conseillée

Ristréo **n'a pas besoin d'être une plateforme agréée** : il se raccorde à une PA par API (« solution compatible »). `[C]` Prévoir : génération Factur-X, validation EN 16931, annuaire (adresse de facturation électronique du client), réception des factures fournisseurs, retour des statuts.

## 10. Logiciel et lutte contre la fraude à la TVA

- L'article 286, I-3° bis du CGI impose aux logiciels **de caisse** : inaltérabilité, sécurisation, conservation, archivage. `[V]`
- Preuve : certificat d'un organisme accrédité **ou attestation de l'éditeur** (rétablie par la loi de finances 2026). `[V]`
- Un logiciel de facturation qui **enregistre des paiements de particuliers** peut être concerné ; franchisés et opérations exclusivement B2B en sont en principe dispensés. `[C]` **À trancher avec un fiscaliste avant de développer l'encaissement.**
- Dans tous les cas : journal d'audit en ajout seul, empreintes chaînées des factures, clôtures périodiques, aucune suppression, export des données.

## 11. Conservation

- **10 ans** pour les factures (pièces comptables, à partir de la clôture de l'exercice). `[V]`
- Délai fiscal : 6 ans jusqu'ici ; la version de l'art. L102 B du LPF datée du 01/01/2027 sur Légifrance indique **10 ans**. `[V]` Ristréo : 10 ans minimum.
- Conserver le format d'origine (électronique reste électronique), contenu non modifiable. `[V]`
- Intégrité et authenticité : piste d'audit fiable, signature qualifiée ou format structuré encadré. `[C]`
- Export complet possible, y compris après résiliation de l'abonnement. `RECO`

## 12. Paiements

- Espèces : 1 000 € maximum si le débiteur est résident fiscal français ou professionnel ; 15 000 € pour un particulier non résident. `[C]`
- Surfacturation du paiement par carte d'un consommateur interdite. `[C]`
- IBAN sur la facture : `RECO`.

## 13. Sanctions

| Manquement | Sanction | Src |
|---|---|---|
| Règles de facturation B2B (C. com. L441-9) | jusqu'à 75 000 € (personne physique), 375 000 € (personne morale) | `[V]` |
| Mention manquante ou inexacte (CGI 1737) | 15 € par erreur, plafonné à 25 % du montant | `[V]` secondaire |
| Facture non émise sous forme électronique | 50 € par facture, plafond annuel 15 000 € | `[V]` secondaire |
| E-reporting non transmis | 500 € par transmission, plafond annuel annoncé 15 000 € | `[V]` secondaire, **sources divergentes sur les plafonds** |
| Mentions RCS et société (R123-237) | contravention de 4e classe | `[C]` |

## 14. Selon le type d'entreprise

| Type | Spécificités |
|---|---|
| Micro-entrepreneur | EI ; franchise (le plus souvent) ou TVA ; e-invoicing en 2027 |
| EI au réel | EI ; TVA ; RCS si commerçant |
| EURL, SARL, SAS, SASU, SA, SCA | Forme, capital, RCS + ville, n° TVA |
| SCI | Forme, capital, RCS ; loyers nus souvent exonérés ou sur option `[C]` |
| Artisan | Assurance ; décennale ; registre (RNE) `[C]` |
| Profession libérale | Références ordinales ; exonération éventuelle ; association agréée |
| Association | Assujettie ou non selon ses activités lucratives (seuil de 81 051 € cité par la DGFiP pour 2026) `[V]` |
| En cours d'immatriculation | Au nom de la société + `SIRET en cours d'attribution` `[V]` |
| Entreprise étrangère | Hors e-invoicing si non établie ; e-reporting possible `[V]` |

## 15. Modèle de données minimal

```ts
type RegimeTVA = 'franchise' | 'reel_normal' | 'reel_simplifie' | 'non_assujetti' | 'exonere';

interface Entreprise {
  nom: string; formeJuridique: string; estEI: boolean;
  siren: string; siret: string; rcsVille?: string; capital?: number;
  adresse: Adresse; numTVA?: string;
  regimeTVA: { regime: RegimeTVA; depuis: Date }[];
  optionDebits: boolean;
  taille: 'micro' | 'pme' | 'eti' | 'ge';
  zoneTVA: 'metropole' | 'corse' | 'gp_mq_re' | 'gf_yt';
  assurance?: { assureur: string; coordonnees: string; contrat: string; zone: string };
  mediateur?: { nom: string; url: string };
  enLiquidation?: boolean;
}

interface Client {
  type: 'pro' | 'particulier' | 'public' | 'association';
  nom: string; adresse: Adresse; adresseLivraison?: Adresse;
  pays: string; siren?: string; numTVA?: string;
}

interface Ligne {
  designation: string; quantite: Decimal; unite: string;
  prixUnitaireHT: Decimal; remise?: Decimal;
  tauxTVA: Decimal | null; motifExoneration?: string;
  nature: 'bien' | 'service';
}

interface Facture {
  type: 'facture' | 'acompte' | 'solde' | 'situation' | 'avoir';
  numero?: string;               // attribué à la validation
  dateEmission: Date; dateOperation?: Date; dateEcheance: Date;
  vendeur: Entreprise;           // copie figée
  client: Client;                // copie figée
  lignes: Ligne[]; mentions: string[]; // figées à la validation
  factureOrigine?: string; bonCommande?: string; devisId?: string;
  statut: 'brouillon' | 'validee' | 'deposee' | 'rejetee' | 'refusee' | 'encaissee';
  empreinte?: string; empreintePrecedente?: string;
}
```

## 16. Calculs

- Types décimaux uniquement (jamais de flottants).
- EN 16931 : TVA calculée **par taux** sur la base HT totale, arrondie à 2 décimales ; ne pas sommer des TVA de lignes arrondies. `[C]`
- `TTC = somme(base HT par taux) + somme(TVA par taux)`.
- `net à payer = TTC - acomptes déjà réglés`.
- Remise globale ventilée au prorata sur chaque base de TVA.
- Avoir : mêmes taux que la facture d'origine.

## 17. Contrôles bloquants à la validation

- [ ] Identité vendeur complète selon la forme (EI, capital, RCS)
- [ ] Identité client ; SIREN si entreprise française (obligatoire selon date et taille)
- [ ] Numéro unique, continu, date cohérente
- [ ] Chaque ligne : désignation, quantité, prix HT, taux ou motif
- [ ] Franchise : aucune TVA + mention correspondant à la date
- [ ] Autoliquidation / intracommunautaire : n° TVA des deux parties, TVA à 0
- [ ] Marge : aucune TVA affichée
- [ ] B2B : échéance, escompte, pénalités, 40 €
- [ ] B2C : pas d'indemnité de 40 €, médiateur, garantie si bien concerné
- [ ] Avoir : référence à la facture d'origine
- [ ] Après 09/2027 : 4 nouvelles mentions + XML valide

## 18. Cas de test

| Cas | Attendu |
|---|---|
| Micro en franchise, 31/12/2026 | Mention 293 B, aucun taux |
| Même entreprise, 01/01/2027 | Mention L. 233-3 CIBS |
| Seuil majoré dépassé en cours d'année | TVA dès le dépassement |
| SAS vers pro, 150 € HT | N° TVA omissible, 40 € présent |
| Sous-traitant BTP redevable | HT seul, `Autoliquidation` |
| Sous-traitant BTP en franchise | Mention de franchise |
| Vente de biens à un pro belge | Exonération 262 ter, 2 n° TVA |
| Particulier | Ni 40 € ni SIREN client |
| Acompte 30 % puis solde | Solde déduit l'acompte référencé |
| Modification d'une facture validée | Refusée |
| Deux validations simultanées | Numéros consécutifs distincts |

## 19. À valider avant production

1. Tous les `[C]`.
2. Décret CIBS sur les mentions (références « probables »).
3. Spécifications externes DGFiP et liste officielle des plateformes agréées.
4. Application de l'art. 286 (logiciel de caisse) à Ristréo.
5. Montants et plafonds des amendes.
6. Taux de pénalités du 1er semestre 2027.
7. Hors périmètre : TGAP, accises, secteurs réglementés (alcool, transport, immobilier, assurance, banque), collectivités d'outre-mer, DEB/DES et déclarations fiscales.

## 20. Sources

- Mentions d'une facture : https://entreprendre.service-public.gouv.fr/vosdroits/F31808
- CGI ann. II art. 242 nonies A : https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000050811276
- C. com. R123-237, L441-9, L441-10, sur Légifrance
- Arrêté 83-50/A : https://www.legifrance.gouv.fr/loda/id/JORFTEXT000000494187/
- LPF L102 B : https://www.legifrance.gouv.fr/codes/article_lc/LEGIARTI000054566874/2027-01-01
- Franchise en base : https://entreprendre.service-public.gouv.fr/vosdroits/F21746
- Facturation électronique : https://www.impots.gouv.fr/professionnel/je-decouvre-la-facturation-electronique
- FAQ DGFiP : https://www.impots.gouv.fr/sites/default/files/media/1_metier/2_professionnel/EV/2_gestion/290_facturation_electronique/faq---fe_je-decouvre-la-facturation-electronique.pdf
- Données de paiement : https://www.impots.gouv.fr/e-reporting-donnees-de-paiement
- Mentions des factures : BOFiP, bofip.impots.gouv.fr
- Logiciels de caisse : https://www.economie.gouv.fr/entreprises/gerer-son-entreprise-au-quotidien/gerer-sa-comptabilite-et-ses-demarches/ce-quil-faut-savoir-sur-la-certification-des-logiciels-de-caisse
- Secondaire : https://www.legifiscal.fr/actualites-fiscales/4650-echanges-internationaux-nouvelles-mentions-obligatoires-factures-2027.html
- CIBS : ordonnance n° 2026-671 du 27/07/2026 et BOFiP BOI-RES-TVA-000253
