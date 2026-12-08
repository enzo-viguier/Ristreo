# DEVIS.md : règles françaises du devis (spécification Ristréo)

Version du 8 décembre 2026. À lire avec `FACTURE.md` (identité, TVA, mentions fiscales).

> **Limites.** Document établi à partir de recherches web, pas par un juriste. Il vise à être large, mais **ne peut pas être garanti complet à 100 %** : des professions réglementées ont leurs propres textes. À faire valider par un expert-comptable ou un avocat avant la mise en production.

## Légende

| Marque | Sens |
|---|---|
| `OBL` | Obligatoire |
| `COND` | Obligatoire si la condition est remplie |
| `RECO` | Recommandé (preuve, usage), pas imposé |
| `[V]` | Vu dans une source consultée (officielle ou spécialisée, voir §12) |
| `[C]` | Connaissance générale **non revérifiée** : à valider avant de coder en dur |

## 1. Principes

- Un devis est une offre de contrat. Il engage le professionnel quand le client l'accepte ; le client est engagé par sa signature. `[V]`
- Aucun texte unique ne liste les mentions de **tous** les devis. Le contenu découle du droit de la consommation (C. conso. L111-1, L111-2) et de textes sectoriels. `[V]`
- Le devis n'est pas une facture : il n'entre pas dans la facturation électronique. `[C]`
- **Choix Ristréo :** appliquer le socle du §3 à tous les devis, puis ajouter les blocs conditionnels.

## 2. Quand le devis est obligatoire (client particulier)

| Secteur | Seuil | Particularités | Src |
|---|---|---|---|
| Dépannage, réparation, entretien (bâtiment et équipement de la maison) | dès le 1er euro | Arrêté du 24/01/2017, voir §5 | `[V]` |
| Déménagement | toujours | Volume, adresses de chargement et de livraison, prix définitif, conditions générales | `[V]` |
| Services à la personne | ≥ 100 € TTC par mois, ou sur demande | Voir §6 | `[V]` |
| Perte d'autonomie (produits et prestations) | ≥ 500 € TTC, location au-delà de la prise en charge, ou sur mesure | | `[V]` |
| Chirurgie esthétique | ≥ 300 € ou anesthésie générale, sinon sur demande | 2 exemplaires, mention manuscrite « devis accepté après réflexion », délai de réflexion de 15 jours `[C]` | `[V]` |
| Optique, audioprothèse | toujours | 2 exemplaires, conservation 1 an minimum, modèles réglementaires `[C]` | `[V]` |
| Funéraire | toujours | Modèle réglementaire `[C]` | `[V]` |
| Location de véhicule < 3,5 t sans chauffeur ni option d'achat | selon texte | | `[V]` |
| Dentaire (prothèses, etc.) | selon convention | Devis conventionnel type | `[C]` |

- L'ancien seuil de 150 € (arrêté du 2 mars 1990) circule encore sur le web : il est remplacé par l'arrêté de 2017. `[C]`
- Sanction si un devis obligatoire n'est pas remis : amende administrative jusqu'à **3 000 €** (personne physique) ou **15 000 €** (personne morale). `[V]`
- Entre professionnels, pas d'obligation générale de devis. `[C]`

## 3. Socle commun à tous les devis

### 3.1 Document

| ID | Champ | Niveau | Règle |
|---|---|---|---|
| D-01 | Titre « Devis » | RECO | |
| D-02 | Numéro unique | RECO | Séquence **distincte** de celle des factures |
| D-03 | Date d'établissement | OBL | `[V]` |
| D-04 | Durée de validité | OBL | Date de fin ou durée. `[V]` Pas de durée légale par défaut |
| D-05 | Gratuit ou payant (et prix du devis) | COND | Obligatoire dépannage/bâtiment `[V]`, recommandé partout |

### 3.2 Émetteur

| ID | Champ | Niveau | Condition |
|---|---|---|---|
| D-10 | Nom ou dénomination et adresse | OBL | |
| D-11 | « Entrepreneur individuel » ou « EI » accolé au nom | COND | Toute entreprise individuelle, micro comprise `[V]` |
| D-12 | SIREN / SIRET | OBL | `[V]` (documents commerciaux, C. com. R123-237) |
| D-13 | « RCS » + ville du greffe | COND | Immatriculé au RCS `[V]` |
| D-14 | Forme juridique et capital social | COND | Société `[V]` |
| D-15 | « En liquidation » | COND | `[V]` |
| D-16 | « Locataire-gérant » ou « gérant-mandataire » | COND | `[V]` |
| D-17 | Contrat d'appui au projet d'entreprise : nom, siège et numéro de la structure | COND | `[V]` |
| D-18 | Société étrangère : forme, siège, n° d'immatriculation | COND | `[V]` |
| D-19 | N° de TVA intracommunautaire | COND | Assujetti redevable |
| D-20 | Téléphone, e-mail | OBL en B2C | Information précontractuelle `[C]` |
| D-21 | Assurance professionnelle : assureur ou garant, coordonnées, contrat, couverture géographique | COND | Artisan ou activité à assurance obligatoire `[V]` |
| D-22 | Médiateur de la consommation (nom et site) | COND | Client particulier `[C]` |
| D-23 | N° d'agrément, d'autorisation, titre professionnel, ordre | COND | Profession réglementée `[C]` |

### 3.3 Client

| ID | Champ | Niveau |
|---|---|---|
| D-30 | Nom ou dénomination | OBL `[V]` |
| D-31 | Adresse | RECO (nécessaire à la facture) |
| D-32 | Lieu d'exécution | COND : travaux, dépannage, prestation sur site `[V]` |
| D-33 | SIREN et n° de TVA | RECO en B2B (repris sur la facture) |

### 3.4 Lignes et prix

| ID | Champ | Niveau |
|---|---|---|
| D-40 | Désignation précise (nature, marque, référence) | OBL |
| D-41 | Quantité et **unité** (heure, m, m², forfait) | OBL `[V]` |
| D-42 | Prix unitaire | OBL `[V]` |
| D-43 | Taux de TVA par ligne | COND : redevable de la TVA |
| D-44 | Main-d'œuvre et fournitures distinguées | OBL en travaux `[V]` |
| D-45 | Frais de déplacement, port, emballage | COND |
| D-46 | Remises | COND |
| D-47 | Total HT, TVA par taux, total TTC | OBL |
| D-48 | Éco-participation (DEEE, meubles) affichée à part | COND `[V]` pour la facture |

- **Client particulier :** les prix doivent être affichés **TTC**. `[C]`
- Devise en euros. Rédaction en français pour un client en France (loi Toubon). `[C]`

### 3.5 Conditions

| ID | Champ | Niveau |
|---|---|---|
| D-50 | Date ou délai d'exécution ou de livraison | OBL en B2C (C. conso. L111-1) `[V]` |
| D-51 | Modalités et échéances de paiement, moyens acceptés | RECO, OBL en B2C `[C]` |
| D-52 | Acompte ou arrhes : montant **et qualification** | COND |
| D-53 | Garanties légales (conformité, vices cachés), garantie commerciale, SAV | COND : B2C `[C]` |
| D-54 | CGV jointes ou référencées, avec preuve d'acceptation | RECO |
| D-55 | B2B : pénalités de retard, indemnité 40 €, escompte | RECO (obligatoires sur la facture) |

**Acompte et arrhes** `[V]` : l'acompte engage les deux parties ; les arrhes permettent au client de renoncer en les perdant, et au professionnel en rendant le double. Sans précision, la somme est traitée comme des arrhes. Le logiciel doit donc imposer le choix.

### 3.6 Acceptation

| ID | Champ | Niveau |
|---|---|---|
| D-60 | Zone date + signature + « Bon pour accord » ou « Bon pour travaux » | RECO, indiqué par Service-Public pour les travaux `[V]` |
| D-61 | Signature électronique avec piste de preuve (horodatage, IP, hash du PDF) | RECO `[C]` |
| D-62 | Version figée du document signé, non modifiable | RECO |

## 4. Régimes de TVA sur le devis

| Profil | Affichage | Mention |
|---|---|---|
| **Franchise en base** (souvent micro-entreprise) | Aucun taux ni montant de TVA, un seul total | jusqu'au 31/12/2026 : `TVA non applicable, art. 293 B du CGI` ; dès le 01/01/2027 : `TVA non applicable, article L. 233-3 du CIBS` `[V]` |
| Redevable | HT, TVA par taux, TTC | aucune |
| Exonéré (santé, formation, etc.) | Sans TVA | Référence d'exonération (voir FACTURE.md) |
| Autoliquidation | HT seul | `Autoliquidation` `[V]` |

- Micro-entreprise **n'implique pas** franchise : au-delà des seuils ou sur option, elle facture la TVA. Stocker `regime_tva` séparément du statut juridique.
- Les anciennes références CGI restent admises jusqu'au 30/06/2028. `[V]`
- La référence à utiliser dépend de la **date d'émission** du document.

## 5. Bâtiment, dépannage, réparation, entretien

Information à donner **avant** le contrat (arrêté du 24/01/2017, art. 2) `[V]` :

- taux horaire de main-d'œuvre **TTC** ;
- modalités de décompte du temps estimé ;
- prix TTC des forfaits (m, m²) ;
- frais de déplacement ;
- caractère gratuit ou payant du devis et son coût ;
- toute autre condition de rémunération.

Devis détaillé (art. 4) `[V]` : date, nom et adresse de l'entreprise, nom du client, lieu d'exécution, nature exacte des réparations, décompte détaillé (dénomination, prix unitaire, unité, quantité), frais de déplacement, somme globale HT et TTC, durée de validité, gratuit ou payant. Il s'ajoute aux mentions L111-1 et L111-2 du code de la consommation.

Compléments :

| ID | Règle | Src |
|---|---|---|
| D-70 | **Déchets** (construction, rénovation, démolition, jardinage) : modalités d'enlèvement et de gestion **et coûts** (décret 2020-1817) | `[V]` |
| D-71 | Détail déchets : quantité estimée, tri, points de collecte (nom, adresse, type) | `[C]` |
| D-72 | **Décennale** : assureur, coordonnées, zone couverte ; attestation **jointe** au devis et à la facture | `[V]` |
| D-73 | Sous-traitance : voir autoliquidation dans FACTURE.md | `[V]` |

### TVA réduite sur travaux dans un logement (10 % ou 5,5 %)

- Depuis le 16/02/2025, l'attestation Cerfa est remplacée par une **certification du client portée sur le devis ou la facture**. `[V]`
- Elle porte sur : local d'habitation achevé depuis plus de 2 ans ; travaux ne concourant pas, sur 2 ans au plus, à produire un immeuble neuf ni à augmenter la surface de plancher de plus de 10 % ; en 5,5 %, travaux de rénovation énergétique. `[V]`
- Sur le devis : déclaration signée commençant par « Je soussigné(e)… certifie ». Sur la facture : « Par le règlement de la présente facture, le client certifie… ». `[V]`
- **Ne pas inventer le texte :** copier mot pour mot les modèles du **BOI-LETTRE-000280** (version du 09/09/2026). Je n'ai pas pu les récupérer. **À faire avant de coder.**
- Réparation et entretien < 1 000 € TTC : certification non exigée, mais la facture doit indiquer nom et adresse du client, adresse du local, nature des travaux et ancienneté de plus de 2 ans. `[V]`

## 6. Services à la personne

Dès 100 € TTC par mois `[V]` : date et durée de validité, nom et adresse du prestataire, nom du client, n° de déclaration, d'agrément ou d'autorisation, montant total (ou mensuel ou hebdomadaire) HT et TTC. `[V]` Compléter avec lieu, nature exacte, taux horaire et frais annexes d'après la fiche DGCCRF.

## 7. Contrat hors établissement ou à distance (particulier)

Cas : devis signé au domicile du client, démarchage, signature en ligne sans rencontre.

| ID | Règle | Src |
|---|---|---|
| D-80 | Droit de rétractation de **14 jours**, à informer, avec **formulaire de rétractation** | délai `[V]`, formulaire `[C]` |
| D-81 | Exception : travaux urgents d'entretien ou de réparation expressément demandés | `[V]` |
| D-82 | Hors établissement : **aucun paiement avant 7 jours** (sauf exceptions, C. conso. L221-10) | `[C]` |
| D-83 | Contrat remis sur support durable avec les mentions L221-5 et L221-9 | `[V]` |

Un professionnel de 5 salariés au plus, contractant hors établissement et hors de son activité principale, bénéficie des protections du consommateur. `[C]`

## 8. Variantes selon le type d'entreprise

| Type | À ajouter |
|---|---|
| EI et micro-entrepreneur | « EI » / « Entrepreneur individuel » ; franchise le cas échéant |
| EURL, SARL, SAS, SASU, SA, SCI | Forme, capital, RCS + ville |
| Artisan | Assurance (D-21). Mention du registre des métiers / RNE : `[C]`, à confirmer |
| Commerçant | RCS + ville |
| Profession libérale | Ordre, n° professionnel ; association agréée le cas échéant |
| Association | Dénomination, adresse, SIREN s'il existe ; mention de non-assujettissement ou d'exonération |
| Entreprise en création | « SIRET en cours d'attribution » `[V]` (facture) |

## 9. Cycle de vie dans le logiciel

```
brouillon -> envoyé -> accepté -> facturé (acompte / situation / solde)
                    -> refusé
                    -> expiré
accepté -> avenant (nouveau devis lié) -> accepté
```

- Un devis envoyé ne se modifie pas : créer une nouvelle version.
- Un devis accepté est verrouillé ; tout changement passe par un avenant.
- Conservation : au moins 5 ans (prescription commerciale), 10 ans s'il est une pièce justificative ; contrats électroniques B2C ≥ 120 € : 10 ans. `[C]` **Ristréo : 10 ans partout.**
- RGPD : minimisation, droits d'accès et de rectification, sans suppression des pièces à conservation légale. `[C]`

## 10. Contrôles bloquants avant envoi

- [ ] Identité émetteur complète selon la forme juridique
- [ ] « EI » présent si entreprise individuelle
- [ ] Client nommé
- [ ] Date et validité renseignées
- [ ] Chaque ligne : désignation, quantité, unité, prix unitaire
- [ ] Régime de TVA cohérent (franchise : aucune TVA + mention datée)
- [ ] Taux réduit travaux : certification présente (ou cas < 1 000 €)
- [ ] Bâtiment : taux horaire TTC, déplacement, gratuit/payant, déchets, assurance
- [ ] B2C : prix TTC, délai d'exécution, médiateur
- [ ] Hors établissement : rétractation jointe, pas d'acompte avant 7 jours
- [ ] Acompte / arrhes qualifié

## 11. Points à valider avant production

1. Texte exact des certifications TVA réduite (BOI-LETTRE-000280).
2. Tous les éléments marqués `[C]`.
3. Modèles réglementaires santé et funéraire (**non détaillés ici** : à traiter comme modules séparés ou à exclure du périmètre).
4. La fiche Service-Public F31144 consultée date de sa vérification du 09/09/2022.
5. Métiers non couverts : agents immobiliers, transport, hôtellerie, enseignement de la conduite, professions juridiques, etc.

## 12. Sources

- Service-Public, devis obligatoire : https://entreprendre.service-public.gouv.fr/vosdroits/F31144
- DGCCRF, devis : https://www.economie.gouv.fr/dgccrf/les-fiches-pratiques/devis
- Arrêté du 24/01/2017 : https://www.legifrance.gouv.fr/jorf/id/JORFTEXT000033935513
- Décret n° 2020-1817 (déchets), sur Légifrance
- Travaux dans le logement : BOI-TVA-LIQ-30-20-90-40 et BOI-LETTRE-000280, sur bofip.impots.gouv.fr
- C. com. R123-237, sur Légifrance
- Rétractation : C. conso. L221-18 et suivants, sur Légifrance
- TVA réduite (source secondaire) : https://ouvria.com/blog/tva-reduite-attestation-supprimee
- CIBS : ordonnance n° 2026-671 du 27/07/2026 et BOFiP BOI-RES-TVA-000253
