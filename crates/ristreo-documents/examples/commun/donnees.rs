//! Données de démonstration partagées par les exemples et les tests (fictives, SIREN 90000000x).
//! Les mentions et les codes ne sont jamais écrits ici : le domaine les déduit des règles datées.
#![allow(dead_code)]

use chrono::NaiveDate;
use ristreo_domaine::*;
use rust_decimal::Decimal;

fn d(texte: &str) -> Decimal {
    texte.parse().unwrap_or_default()
}

pub fn jour() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 8).unwrap_or_default()
}

fn adresse(ligne: &str, cp: &str, ville: &str, pays: &str) -> Adresse {
    Adresse {
        ligne: ligne.into(),
        code_postal: cp.into(),
        ville: ville.into(),
        pays: pays.into(),
    }
}

fn depuis(regime: RegimeTva) -> Vec<PeriodeRegime> {
    vec![PeriodeRegime {
        regime,
        depuis: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap_or_default(),
    }]
}

fn mediateur() -> Option<Mediateur> {
    Some(Mediateur {
        nom: "Médiateur de démonstration".into(),
        site: "mediateur.example.fr".into(),
    })
}

pub fn sas() -> Entreprise {
    Entreprise {
        denomination: "Brûlerie des Remparts".into(),
        forme: FormeJuridique::Sas,
        adresse_siege: adresse("12 rue du Torréfacteur", "34000", "Montpellier", "FR"),
        siren: Some("900000001".into()),
        siret: Some("90000000100012".into()),
        rcs_ville: Some("Montpellier".into()),
        capital: Some(d("10000")),
        num_tva: Some("FR68900000001".into()),
        adresse_electronique: Some("900000001".into()),
        taille: Taille::Pme,
        regimes_tva: depuis(RegimeTva::ReelNormal),
        telephone: Some("04 67 00 00 00".into()),
        email: Some("contact@brulerie.example.fr".into()),
        iban: Some("FR76 0000 0000 0000 0000 0000 000".into()),
        mediateur: mediateur(),
        ..Entreprise::default()
    }
}

pub fn micro() -> Entreprise {
    Entreprise {
        denomination: "Camille Roux".into(),
        forme: FormeJuridique::MicroEntrepreneur,
        adresse_siege: adresse("8 chemin des Oliviers", "30000", "Nîmes", "FR"),
        siren: Some("900000003".into()),
        siret: Some("90000000300011".into()),
        // BR-E-02 (Factur-X) : n° de TVA ou identifiant fiscal exigé ; point ouvert de l'ADR 0001.
        num_tva: Some("FR74900000003".into()),
        adresse_electronique: Some("900000003".into()),
        regimes_tva: depuis(RegimeTva::Franchise),
        telephone: Some("04 66 00 00 00".into()),
        email: Some("camille@example.fr".into()),
        mediateur: mediateur(),
        ..Entreprise::default()
    }
}

pub fn btp() -> Entreprise {
    Entreprise {
        denomination: "Électricité Garrigues".into(),
        forme: FormeJuridique::Sarl,
        adresse_siege: adresse("21 avenue de Lodève", "34070", "Montpellier", "FR"),
        siren: Some("900000004".into()),
        siret: Some("90000000400013".into()),
        rcs_ville: Some("Montpellier".into()),
        capital: Some(d("5000")),
        num_tva: Some("FR77900000004".into()),
        adresse_electronique: Some("900000004".into()),
        regimes_tva: depuis(RegimeTva::ReelSimplifie),
        telephone: Some("04 67 11 11 11".into()),
        email: Some("contact@garrigues.example.fr".into()),
        assurance: Some(Assurance {
            assureur: "Assurances de démonstration".into(),
            coordonnees: "1 place de la Bourse, 75002 Paris".into(),
            contrat: "DEC-2026-123".into(),
            zone: "France métropolitaine".into(),
        }),
        mediateur: mediateur(),
        activite_batiment: true,
        taux_horaire_ttc: Some(d("54")),
        frais_deplacement: Some("35 € TTC par intervention dans un rayon de 30 km".into()),
        ..Entreprise::default()
    }
}

fn client(type_client: TypeClient, nom: &str, a: Adresse) -> Client {
    Client {
        type_client,
        nom: nom.into(),
        adresses: vec![AdresseClient {
            usage: UsageAdresse::Facturation,
            adresse: a,
        }],
        ..Client::default()
    }
}

pub fn cafe_lumiere() -> Client {
    Client {
        siren: Some("900000002".into()),
        num_tva: Some("FR71900000002".into()),
        adresse_electronique: Some("900000002".into()),
        ..client(
            TypeClient::Professionnel,
            "Café Lumière SARL",
            adresse("3 place de la Comédie", "34000", "Montpellier", "FR"),
        )
    }
}

pub fn particulier() -> Client {
    client(
        TypeClient::Particulier,
        "Dominique Martin",
        adresse("5 rue des Lilas", "34000", "Montpellier", "FR"),
    )
}

fn ligne(
    designation: &str,
    qte: &str,
    unite: &str,
    code: &str,
    prix: &str,
    taux: Option<&str>,
    nature: Nature,
) -> Ligne {
    Ligne {
        designation: designation.into(),
        quantite: d(qte),
        unite: unite.into(),
        code_unite: code.into(),
        prix_unitaire_ht: d(prix),
        taux_tva: taux.map(d),
        nature,
        ..Ligne::default()
    }
}

fn travaux(mut l: Ligne, categorie: CategorieTravaux) -> Ligne {
    l.categorie_travaux = Some(categorie);
    l
}

fn document(type_document: TypeDocument, client: Client, lignes: Vec<Ligne>) -> Document {
    Document {
        client: Some(client),
        lignes,
        date_validite: (type_document == TypeDocument::Devis)
            .then(|| jour().checked_add_days(chrono::Days::new(30)))
            .flatten(),
        ..Document::nouveau(type_document, jour(), 30)
    }
}

/// SAS redevable, client professionnel, deux taux.
pub fn facture_sas_b2b() -> Document {
    let mut doc = document(
        TypeDocument::Facture,
        cafe_lumiere(),
        vec![
            ligne(
                "Formation barista",
                "4",
                "heure",
                "HUR",
                "85",
                Some("20"),
                Nature::Service,
            ),
            ligne(
                "Café en grains Ristréo, sachet 1 kg",
                "12",
                "kg",
                "KGM",
                "18.50",
                Some("5.5"),
                Nature::Bien,
            ),
            Ligne {
                remise_pct: Some(d("15")),
                ..ligne(
                    "Entretien du moulin",
                    "1",
                    "forfait",
                    "LS",
                    "120",
                    Some("20"),
                    Nature::Service,
                )
            },
        ],
    );
    // Livraison ou fin de prestation : BT-72 (FACTURE F-03).
    doc.date_operation = Some(NaiveDate::from_ymd_opt(2026, 11, 28).unwrap_or_default());
    doc
}

/// Micro-entreprise en franchise en base.
pub fn facture_micro_franchise() -> Document {
    let mut doc = document(
        TypeDocument::Facture,
        cafe_lumiere(),
        vec![
            ligne(
                "Création de la carte des boissons",
                "1",
                "forfait",
                "LS",
                "450",
                None,
                Nature::Service,
            ),
            ligne(
                "Photographies des produits",
                "6",
                "heure",
                "HUR",
                "55",
                None,
                Nature::Service,
            ),
        ],
    );
    doc.date_operation = Some(NaiveDate::from_ymd_opt(2026, 11, 30).unwrap_or_default());
    doc
}

/// SAS vers un particulier : bien sous garantie légale.
pub fn facture_particulier() -> Document {
    let mut moulin = ligne(
        "Moulin à café électrique MX-200",
        "1",
        "unité",
        "C62",
        "249",
        Some("20"),
        Nature::Bien,
    );
    moulin.garantie_conformite = true;
    let mut doc = document(
        TypeDocument::Facture,
        particulier(),
        vec![
            moulin,
            ligne(
                "Café en grains Ristréo, sachet 1 kg",
                "2",
                "kg",
                "KGM",
                "18.50",
                Some("5.5"),
                Nature::Bien,
            ),
        ],
    );
    // Livraison ou fin de prestation : BT-72 (FACTURE F-03).
    doc.date_operation = Some(NaiveDate::from_ymd_opt(2026, 11, 27).unwrap_or_default());
    doc
}

/// Sous-traitant BTP redevable : autoliquidation.
pub fn facture_btp_autoliquidation() -> Document {
    let mut doc = document(
        TypeDocument::Facture,
        cafe_lumiere(),
        vec![
            travaux(
                ligne(
                    "Mise aux normes du tableau électrique",
                    "14",
                    "heure",
                    "HUR",
                    "48",
                    Some("20"),
                    Nature::Service,
                ),
                CategorieTravaux::MainOeuvre,
            ),
            travaux(
                ligne(
                    "Disjoncteurs différentiels 30 mA",
                    "6",
                    "unité",
                    "C62",
                    "62.40",
                    Some("20"),
                    Nature::Bien,
                ),
                CategorieTravaux::Fournitures,
            ),
        ],
    );
    doc.motif_tva = Some(MotifTva::AutoliquidationBtp);
    doc.bon_commande = Some("BC-2026-118".into());
    doc.date_operation = Some(NaiveDate::from_ymd_opt(2026, 11, 25).unwrap_or_default());
    doc
}

/// Devis bâtiment pour un particulier, signé à domicile (hors établissement).
pub fn devis_btp_particulier() -> Document {
    let mut doc = document(
        TypeDocument::Devis,
        particulier(),
        vec![
            Ligne {
                genre: GenreLigne::Section,
                designation: "Cuisine".into(),
                ..Ligne::default()
            },
            travaux(
                ligne(
                    "Pose de 4 prises de courant",
                    "3",
                    "heure",
                    "HUR",
                    "45",
                    Some("20"),
                    Nature::Service,
                ),
                CategorieTravaux::MainOeuvre,
            ),
            travaux(
                ligne(
                    "Prise de courant 16 A",
                    "4",
                    "unité",
                    "C62",
                    "12.50",
                    Some("20"),
                    Nature::Bien,
                ),
                CategorieTravaux::Fournitures,
            ),
        ],
    );
    doc.hors_etablissement = true;
    doc.delai_execution = Some("dans les 3 semaines suivant l'acceptation".into());
    doc.dechets = Some("gravats évacués en déchetterie par nos soins, inclus dans le prix".into());
    doc
}

/// Devis SAS B2B avec remise, acompte et conditions.
pub fn devis_sas_b2b() -> Document {
    let mut doc = document(
        TypeDocument::Devis,
        cafe_lumiere(),
        vec![
            ligne(
                "Formation barista",
                "8",
                "heure",
                "HUR",
                "85",
                Some("20"),
                Nature::Service,
            ),
            Ligne {
                remise_pct: Some(d("10")),
                ..ligne(
                    "Moulin professionnel MX-900",
                    "1",
                    "unité",
                    "C62",
                    "1290",
                    Some("20"),
                    Nature::Bien,
                )
            },
        ],
    );
    doc.remise_globale = Some(Remise::Montant(d("50")));
    doc.acompte = Some(Acompte {
        pourcentage: d("30"),
        qualification: QualificationAcompte::Acompte,
    });
    doc.conditions = Some(
        "Livraison et installation comprises.\nFormation sur site, en deux demi-journées.".into(),
    );
    doc
}

/// Document figé, prêt à imprimer, ou message d'erreur.
pub fn figer(e: &Entreprise, doc: &Document, numero: &str) -> Result<DocumentFige, String> {
    let regles = Regles::initiales().map_err(|e| e.to_string())?;
    let anomalies = controler(e, doc, &regles);
    if !anomalies.is_empty() {
        return Err(format!("{numero} : {anomalies:?}"));
    }
    preparer(e, doc, &regles, Some(numero.into())).map_err(|e| e.to_string())
}

/// Document émis (numéro, statut) pour construire les documents liés.
fn emis(mut doc: Document, numero: &str, statut: Statut) -> Document {
    doc.numero = Some(numero.into());
    doc.statut = statut;
    doc
}

/// Devis SAS accepté, facture d'acompte de 30 %, facture de solde qui la déduit.
pub fn acompte_situation_solde() -> Result<(Document, Document, Document), String> {
    let regles = Regles::initiales().map_err(|e| e.to_string())?;
    let devis = emis(devis_sas_b2b(), "D2026-000003", Statut::Accepte);
    let lier = |doc: &Document, numero: &str| -> Result<(Document, FactureLiee), String> {
        let fige = figer(&sas(), doc, numero)?;
        let fige = DocumentFige {
            document: emis(fige.document, numero, Statut::Validee),
            ..fige
        };
        let liee = FactureLiee::depuis(&fige, &[]).ok_or("facture sans numéro")?;
        Ok((fige.document, liee))
    };
    let acompte = facturer_acompte(
        &sas(),
        &devis,
        Part::Pourcentage(d("30")),
        &[],
        &regles,
        jour(),
        30,
    )
    .map_err(|e| e.to_string())?;
    let (acompte, l1) = lier(&acompte, "F2026-000010")?;
    // Situation à 60 % cumulés : l'acompte est déduit.
    let situation = facturer_situation(
        &devis,
        d("60"),
        std::slice::from_ref(&l1),
        &regles,
        jour(),
        30,
    )
    .map_err(|e| e.to_string())?;
    let (situation, l2) = lier(&situation, "F2026-000011")?;
    // Solde : deux déductions (BG-3 répété), remise du devis sur la seule partie remisable.
    let solde =
        facturer_solde(&devis, &[l1, l2], &regles, jour(), 30).map_err(|e| e.to_string())?;
    Ok((acompte, situation, solde))
}

/// Avoir partiel sur la facture SAS B2B (le café en grains est repris).
pub fn avoir_partiel() -> Result<Document, String> {
    let origine = figer(&sas(), &facture_sas_b2b(), "F2026-000001")?;
    let facture = emis(origine.document.clone(), "F2026-000001", Statut::Validee);
    let reference = facture
        .reference(origine.totaux.total_ttc)
        .ok_or("facture sans numéro")?;
    let mut avoir = facture
        .avoir(reference, jour())
        .map_err(|e| e.to_string())?;
    avoir.lignes.retain(|l| l.nature == Nature::Bien);
    avoir.remise_globale = None;
    Ok(avoir)
}

/// Démonstrations (`target/demo/`) : factures et avoir en Factur-X, devis en PDF/A-3b.
pub fn demos() -> Result<Vec<(&'static str, Entreprise, Document, &'static str)>, String> {
    let (acompte, situation, solde) = acompte_situation_solde()?;
    Ok(vec![
        (
            "micro-franchise",
            micro(),
            facture_micro_franchise(),
            "F2026-000042",
        ),
        ("sas-b2b", sas(), facture_sas_b2b(), "F2026-000001"),
        ("particulier", sas(), facture_particulier(), "F2026-000002"),
        (
            "btp-autoliquidation",
            btp(),
            facture_btp_autoliquidation(),
            "F2026-000107",
        ),
        ("acompte", sas(), acompte, "F2026-000010"),
        ("situation", sas(), situation, "F2026-000011"),
        ("solde", sas(), solde, "F2026-000012"),
        ("avoir", sas(), avoir_partiel()?, "A2026-000001"),
        (
            "devis-btp-particulier",
            btp(),
            devis_btp_particulier(),
            "D2026-000012",
        ),
        ("devis-sas-b2b", sas(), devis_sas_b2b(), "D2026-000003"),
    ])
}

/// Les trois factures Factur-X du J0, sur le nouveau modèle.
pub fn facturx() -> Vec<(&'static str, Entreprise, Document, &'static str)> {
    vec![
        ("a", sas(), facture_sas_b2b(), "F2026-000001"),
        ("b", micro(), facture_micro_franchise(), "F2026-000042"),
        ("c", btp(), facture_btp_autoliquidation(), "F2026-000107"),
    ]
}

/// J4 : facture d'une PME à une entreprise, datée du `jour` (31/08 ou 01/09/2027) : SIREN du
/// client (F-32), adresse de livraison (F-33), biens et services (F-48), option sur les débits
/// (F-49).
pub fn facture_pme_2027(jour: NaiveDate) -> (Entreprise, Document) {
    let entreprise = Entreprise {
        option_debits: true,
        ..sas()
    };
    let mut doc = facture_sas_b2b();
    doc.date_emission = jour;
    doc.date_operation = Some(jour);
    doc.adresse_livraison = Some(adresse("7 quai de la Fontaine", "30000", "Nîmes", "FR"));
    (entreprise, doc)
}

/// Règles livrées plus un taux de pénalités 2027 **d'essai, non officiel** (`Source::Utilisateur`) :
/// le taux du 2e semestre 2027 n'est pas publié ; il n'est jamais livré dans un lot.
pub fn regles_essai_2027() -> Result<Regles, String> {
    let mut regles = Regles::initiales().map_err(|e| e.to_string())?;
    regles
        .ajouter(Regle {
            cle: "taux.penalites_bce_plus_10".into(),
            valide_du: NaiveDate::from_ymd_opt(2027, 1, 1).unwrap_or_default(),
            valide_au: None,
            valeur: "12.40".into(),
            source: Source::Utilisateur,
        })
        .map_err(|e| e.to_string())?;
    Ok(regles)
}

/// Comme [`figer`], avec [`regles_essai_2027`].
pub fn figer_2027(e: &Entreprise, doc: &Document, numero: &str) -> Result<DocumentFige, String> {
    let regles = regles_essai_2027()?;
    let anomalies = controler(e, doc, &regles);
    if !anomalies.is_empty() {
        return Err(format!("{numero} : {anomalies:?}"));
    }
    preparer(e, doc, &regles, Some(numero.into())).map_err(|e| e.to_string())
}
