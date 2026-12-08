//! La pompe : seule à appeler la plateforme agréée. Le verrou de la base n'est jamais tenu
//! pendant un appel : lecture de la file, verrou relâché, appel, puis verrou pour noter le
//! résultat. Une seule pompe tourne à la fois ; l'index `tentative_reussie` garantit en plus
//! qu'une opération ne réussit qu'une fois.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ristreo_domaine::{ErreurPa, PlateformeAgreee, statuts_finaux};
use ristreo_stockage::{Base, EnvoiPa, Tentative};
use tauri::Manager;

use super::{Secret, nettoyer};
use crate::Etat;
use crate::commandes::{R, horodatage, texte};

/// Réveil périodique de la pompe et intervalle de relève des statuts (constantes techniques).
pub const PERIODE: Duration = Duration::from_secs(5 * 60);
const RELEVE: Duration = Duration::from_secs(60 * 60);

#[derive(Default)]
pub struct Pompe {
    en_cours: AtomicBool,
    encore: AtomicBool,
    releve_demandee: AtomicBool,
    derniere_releve: Mutex<Option<Instant>>,
}

fn verrou(base: &Mutex<Base>) -> R<std::sync::MutexGuard<'_, Base>> {
    base.lock()
        .map_err(|_| "La base est indisponible : redémarrez Ristréo.".to_string())
}

/// Transmet les opérations prêtes ; renvoie le nombre de réussites.
pub fn pomper(
    base: &Mutex<Base>,
    pa: &dyn PlateformeAgreee,
    secret: Option<&Secret>,
    maintenant: &str,
) -> R<usize> {
    let operations = verrou(base)?
        .operations_a_traiter(maintenant)
        .map_err(texte)?;
    let mut reussies = 0;
    for op in operations {
        let resultat = match &op.envoi {
            EnvoiPa::Depot(d) => pa.deposer(d),
            EnvoiPa::Statut(s) => pa.envoyer_statut(s),
            EnvoiPa::EReporting(e) => pa.transmettre_ereporting(e),
        };
        let tentative = match resultat {
            Ok(a) => {
                reussies += 1;
                Tentative::Reussie {
                    identifiant_pa: a.identifiant_pa,
                }
            }
            // Une configuration à revoir se rejoue d'elle-même une fois corrigée.
            Err(e @ (ErreurPa::Temporaire(_) | ErreurPa::Configuration(_))) => {
                Tentative::EchecTemporaire(nettoyer(&e.to_string(), secret))
            }
            Err(e @ ErreurPa::Definitive(_)) => {
                Tentative::EchecDefinitif(nettoyer(&e.to_string(), secret))
            }
        };
        verrou(base)?
            .noter_tentative(op.id, &tentative, pa.nom(), maintenant)
            .map_err(texte)?;
    }
    Ok(reussies)
}

/// Relève les statuts des factures déposées et les factures fournisseurs reçues.
pub fn relever(
    base: &Mutex<Base>,
    pa: &dyn PlateformeAgreee,
    secret: Option<&Secret>,
    maintenant: &str,
) -> R<(usize, usize)> {
    let a_relever = {
        let b = verrou(base)?;
        let regles = b.regles().map_err(texte)?;
        let finaux = statuts_finaux(crate::commandes::aujourdhui(), &regles).map_err(texte)?;
        b.documents_a_relever(pa.nom(), &finaux).map_err(texte)?
    };
    let mut statuts = 0;
    for (document_id, identifiant_pa) in a_relever {
        match pa.statuts(&identifiant_pa) {
            Ok(s) => {
                statuts += verrou(base)?
                    .ajouter_statuts(document_id, &s, pa.nom(), maintenant)
                    .map_err(texte)?;
            }
            Err(ErreurPa::Temporaire(m)) => return Err(nettoyer(&m, secret)),
            Err(e) => tracing::warn!(
                "statuts de {identifiant_pa} illisibles : {}",
                nettoyer(&e.to_string(), secret)
            ),
        }
    }
    let apres = verrou(base)?.derniere_facture_recue().map_err(texte)?;
    let mut recues = 0;
    let recues_pa = pa
        .factures_recues(apres.as_deref())
        .map_err(|e| nettoyer(&e.to_string(), secret))?;
    for f in recues_pa {
        let (_, donnees) = ristreo_documents::lire_facture_recue(&f.octets);
        if verrou(base)?
            .recevoir_facture(&f, donnees.as_ref(), maintenant)
            .map_err(texte)?
        {
            recues += 1;
        }
    }
    Ok((statuts, recues))
}

/// Un tour : PA du réglage, transmission, puis relève si demandée ou due.
fn tour(etat: &Etat) -> R<()> {
    let config = super::config(&*verrou(&etat.base)?)?;
    let secret = super::lire_secret(&config).unwrap_or(None);
    let Some(pa) = super::construire(&config, secret.as_ref()).map_err(texte)? else {
        return Ok(());
    };
    pomper(&etat.base, pa.as_ref(), secret.as_ref(), &horodatage())?;
    let due = etat
        .pompe
        .derniere_releve
        .lock()
        .map(|d| d.is_none_or(|d| d.elapsed() >= RELEVE))
        .unwrap_or(true);
    if etat.pompe.releve_demandee.swap(false, Ordering::SeqCst) || due {
        relever(&etat.base, pa.as_ref(), secret.as_ref(), &horodatage())?;
        // Les statuts reçus peuvent appeler un envoi (rien aujourd'hui) : un second passage est sans coût.
        pomper(&etat.base, pa.as_ref(), secret.as_ref(), &horodatage())?;
        if let Ok(mut d) = etat.pompe.derniere_releve.lock() {
            *d = Some(Instant::now());
        }
    }
    Ok(())
}

/// Réveille la pompe, hors des fils de l'interface ; sans effet visible si elle tourne déjà
/// (elle refait alors un tour). `releve` : relève immédiate des statuts et factures reçues.
pub fn reveiller(app: &tauri::AppHandle, releve: bool) {
    let etat = app.state::<Etat>();
    etat.pompe.encore.store(true, Ordering::SeqCst);
    if releve {
        etat.pompe.releve_demandee.store(true, Ordering::SeqCst);
    }
    if etat.pompe.en_cours.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let etat = app.state::<Etat>();
        let _garde = GardePanique(&etat.pompe.en_cours);
        loop {
            while etat.pompe.encore.swap(false, Ordering::SeqCst) {
                if let Err(e) = tour(&etat) {
                    tracing::warn!("plateforme agréée : {e}");
                }
            }
            etat.pompe.en_cours.store(false, Ordering::SeqCst);
            // Un réveil arrivé entre la fin de la boucle et la ligne précédente n'est pas perdu.
            if !etat.pompe.encore.load(Ordering::SeqCst)
                || etat.pompe.en_cours.swap(true, Ordering::SeqCst)
            {
                break;
            }
        }
    });
}

/// Libère la pompe si un tour panique (PDF reçu malformé…) : sinon plus rien ne partirait.
struct GardePanique<'a>(&'a AtomicBool);

impl Drop for GardePanique<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.store(false, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use std::cell::Cell;

    use chrono::NaiveDate;
    use ristreo_domaine::*;
    use ristreo_stockage::Base;
    use rust_decimal_macros::dec;

    use super::*;
    use crate::commandes::emettre_document;
    use crate::pa::PaSimulee;

    const H1: &str = "2027-09-01T10:00:00+02:00";
    const H2: &str = "2027-09-01T10:01:00+02:00";
    const H3: &str = "2027-09-01T10:03:00+02:00";

    /// PA simulée qui échoue en coupure aux `n` premiers appels.
    struct AvecPannes {
        pannes: Cell<usize>,
    }

    impl PlateformeAgreee for AvecPannes {
        fn nom(&self) -> &str {
            "simulee"
        }
        fn deposer(&self, d: &Depot) -> Result<Accuse, ErreurPa> {
            if self.pannes.get() > 0 {
                self.pannes.set(self.pannes.get() - 1);
                return Err(ErreurPa::Temporaire("coupure du réseau".into()));
            }
            PaSimulee.deposer(d)
        }
        fn statuts(&self, i: &str) -> Result<Vec<StatutRecu>, ErreurPa> {
            PaSimulee.statuts(i)
        }
        fn envoyer_statut(&self, s: &StatutEmis) -> Result<Accuse, ErreurPa> {
            PaSimulee.envoyer_statut(s)
        }
        fn annuaire(&self, s: &str) -> Result<Vec<EntreeAnnuaire>, ErreurPa> {
            PaSimulee.annuaire(s)
        }
        fn factures_recues(&self, a: Option<&str>) -> Result<Vec<FactureRecue>, ErreurPa> {
            PaSimulee.factures_recues(a)
        }
        fn transmettre_ereporting(&self, e: &EReporting) -> Result<Accuse, ErreurPa> {
            PaSimulee.transmettre_ereporting(e)
        }
    }

    fn jour() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()
    }

    fn sas() -> Entreprise {
        Entreprise {
            denomination: "Brûlerie des Remparts".into(),
            forme: FormeJuridique::Sas,
            adresse_siege: Adresse {
                ligne: "12 rue du Torréfacteur".into(),
                code_postal: "34000".into(),
                ville: "Montpellier".into(),
                pays: "FR".into(),
            },
            siren: Some("900000001".into()),
            siret: Some("90000000100012".into()),
            rcs_ville: Some("Montpellier".into()),
            capital: Some(dec!(10000)),
            num_tva: Some("FR68900000001".into()),
            taille: Taille::Pme,
            regimes_tva: vec![PeriodeRegime {
                regime: RegimeTva::ReelNormal,
                depuis: NaiveDate::from_ymd_opt(2020, 1, 1).unwrap(),
            }],
            ..Entreprise::default()
        }
    }

    /// Base avec une facture B2B émise, PA simulée configurée ou non.
    fn base_avec_facture(pa: bool) -> (Base, uuid::Uuid) {
        let mut base = Base::en_memoire().unwrap();
        base.enregistrer_entreprise(&sas()).unwrap();
        if pa {
            crate::pa::enregistrer_config(
                &base,
                &ConfigPa {
                    plateforme: "simulee".into(),
                    ..ConfigPa::default()
                },
            )
            .unwrap();
        }
        let client = base
            .enregistrer_client(Client {
                nom: "Café Lumière SARL".into(),
                siren: Some("900000002".into()),
                num_tva: Some("FR71900000002".into()),
                adresse_electronique: Some("900000002".into()),
                adresses: vec![AdresseClient {
                    adresse: sas().adresse_siege,
                    ..AdresseClient::default()
                }],
                ..Client::default()
            })
            .unwrap();
        let mut doc = Document::nouveau(TypeDocument::Facture, jour(), 30);
        doc.client = Some(client);
        doc.lignes = vec![Ligne {
            designation: "Conseil".into(),
            quantite: dec!(1),
            unite: "forfait".into(),
            code_unite: "LS".into(),
            prix_unitaire_ht: dec!(100),
            taux_tva: Some(dec!(20)),
            ..Ligne::default()
        }];
        let doc = base.enregistrer_brouillon(doc, H1).unwrap();
        emettre_document(&mut base, doc.id, jour()).unwrap();
        (base, doc.id)
    }

    #[test]
    fn fac92_facture_b2b_avant_l_echeance_sans_pa_non_mise_en_file() {
        let (base, _) = base_avec_facture(false);
        assert!(base.file_pa().unwrap().is_empty());
        let (base, id) = base_avec_facture(true);
        assert_eq!(base.file_pa().unwrap().len(), 1);
        assert_eq!(base.file_pa().unwrap()[0].document_id, Some(id));
    }

    #[test]
    fn fac92_coupure_pendant_le_depot_validation_conservee_puis_rejeu() {
        let (base, id) = base_avec_facture(true);
        let numero = base.document(id).unwrap().numero;
        let base = Mutex::new(base);
        let pa = AvecPannes {
            pannes: Cell::new(2),
        };
        assert_eq!(pomper(&base, &pa, None, H1).unwrap(), 0);
        // Délai d'une minute : rien n'est retenté avant.
        assert_eq!(pomper(&base, &pa, None, H1).unwrap(), 0);
        assert_eq!(pomper(&base, &pa, None, H2).unwrap(), 0);
        assert_eq!(pomper(&base, &pa, None, H3).unwrap(), 1);
        let b = base.lock().unwrap();
        // La validation n'a jamais dépendu du réseau : numéro et PDF inchangés.
        assert_eq!(b.document(id).unwrap().numero, numero);
        assert_eq!(
            b.etat_pa(id).unwrap().unwrap().file,
            Some(EtatFile::Transmise)
        );
        drop(b);
        // Plus rien à transmettre ; la relève donne le statut « déposée ».
        assert_eq!(pomper(&base, &PaSimulee, None, H3).unwrap(), 0);
        let (statuts, recues) = relever(&base, &PaSimulee, None, H3).unwrap();
        assert_eq!((statuts, recues), (1, 2));
        let b = base.lock().unwrap();
        assert_eq!(
            b.etat_pa(id).unwrap().unwrap().dernier_statut,
            Some(CodeStatut::Deposee)
        );
        assert_eq!(b.factures_recues().unwrap().len(), 2);
        assert!(b.factures_recues().unwrap().iter().any(|r| {
            r.donnees
                .as_ref()
                .is_some_and(|d| d.numero == "FS-2026-0042")
        }));
        assert_eq!(b.verifier_journal().unwrap(), b.journal().unwrap().len());
        drop(b);
        // Relève idempotente.
        assert_eq!(relever(&base, &PaSimulee, None, H3).unwrap(), (0, 0));
    }

    /// PA dont la relève des statuts est en panne temporaire ; compte les lectures des factures reçues.
    struct StatutsEnPanne {
        lectures_recues: Cell<usize>,
    }

    impl PlateformeAgreee for StatutsEnPanne {
        fn nom(&self) -> &str {
            "simulee"
        }
        fn deposer(&self, d: &Depot) -> Result<Accuse, ErreurPa> {
            PaSimulee.deposer(d)
        }
        fn statuts(&self, _: &str) -> Result<Vec<StatutRecu>, ErreurPa> {
            Err(ErreurPa::Temporaire("coupure du réseau".into()))
        }
        fn envoyer_statut(&self, s: &StatutEmis) -> Result<Accuse, ErreurPa> {
            PaSimulee.envoyer_statut(s)
        }
        fn annuaire(&self, s: &str) -> Result<Vec<EntreeAnnuaire>, ErreurPa> {
            PaSimulee.annuaire(s)
        }
        fn factures_recues(&self, a: Option<&str>) -> Result<Vec<FactureRecue>, ErreurPa> {
            self.lectures_recues.set(self.lectures_recues.get() + 1);
            PaSimulee.factures_recues(a)
        }
        fn transmettre_ereporting(&self, e: &EReporting) -> Result<Accuse, ErreurPa> {
            PaSimulee.transmettre_ereporting(e)
        }
    }

    #[test]
    fn fac93_releve_s_arrete_sur_une_erreur_temporaire() {
        let (base, id) = base_avec_facture(true);
        let base = Mutex::new(base);
        assert_eq!(pomper(&base, &PaSimulee, None, H1).unwrap(), 1);
        let pa = StatutsEnPanne {
            lectures_recues: Cell::new(0),
        };
        let erreur = relever(&base, &pa, None, H2).unwrap_err();
        assert!(erreur.contains("coupure"), "{erreur}");
        // La relève s'est arrêtée : les factures reçues ne sont pas lues et rien n'est enregistré.
        assert_eq!(pa.lectures_recues.get(), 0);
        let b = base.lock().unwrap();
        assert!(b.factures_recues().unwrap().is_empty());
        assert_eq!(b.etat_pa(id).unwrap().unwrap().dernier_statut, None);
        drop(b);
        // La panne passée, la relève suivante rattrape tout.
        assert_eq!(relever(&base, &PaSimulee, None, H3).unwrap(), (1, 2));
    }

    #[test]
    fn fac93_encaissement_b2b_puis_ereporting_transmis_par_la_pa_simulee() {
        let (base, id) = base_avec_facture(true);
        let base = Mutex::new(base);
        pomper(&base, &PaSimulee, None, H1).unwrap();
        {
            let mut b = base.lock().unwrap();
            let fige = b.document_fige(id).unwrap();
            let enc = ventiler(&fige, dec!(120), jour());
            let transmettre = encaissement_a_transmettre(&fige, &b.regles().unwrap()).unwrap();
            assert!(transmettre);
            b.encaisser(id, &enc, transmettre, H1).unwrap();
            let er = EReporting {
                genre: GenreEReporting::Paiements,
                periode: periode_calendaire(jour(), 1),
                lignes: Vec::new(),
                manques: Vec::new(),
                facultatif: true,
                obligatoire_le: None,
            };
            b.enregistrer_ereporting(&er, H1).unwrap();
        }
        assert_eq!(pomper(&base, &PaSimulee, None, H1).unwrap(), 2);
        let b = base.lock().unwrap();
        assert!(b.file_pa().unwrap().is_empty());
        assert_eq!(b.ereportings().unwrap()[0].etat, EtatFile::Transmise);
    }

    #[test]
    fn secret_pa_absent_des_messages_et_du_reglage() {
        let secret = Secret("cle-api-tres-secrete".into());
        let m = nettoyer("refus : cle-api-tres-secrete invalide", Some(&secret));
        assert!(!m.contains("cle-api-tres-secrete"));
        assert_eq!(format!("{secret:?}"), "Secret(***)");
        assert_eq!(nettoyer(&"x".repeat(900), None).len(), 500);
        let config = serde_json::to_string(&ConfigPa::default()).unwrap();
        assert!(!config.contains("secret"));
    }

    /// PA qui renvoie le secret dans son message d'erreur.
    struct Bavarde;

    impl PlateformeAgreee for Bavarde {
        fn nom(&self) -> &str {
            "bavarde"
        }
        fn deposer(&self, _: &Depot) -> Result<Accuse, ErreurPa> {
            Err(ErreurPa::Definitive(
                "clé cle-api-tres-secrete refusée".into(),
            ))
        }
        fn statuts(&self, i: &str) -> Result<Vec<StatutRecu>, ErreurPa> {
            PaSimulee.statuts(i)
        }
        fn envoyer_statut(&self, s: &StatutEmis) -> Result<Accuse, ErreurPa> {
            PaSimulee.envoyer_statut(s)
        }
        fn annuaire(&self, s: &str) -> Result<Vec<EntreeAnnuaire>, ErreurPa> {
            PaSimulee.annuaire(s)
        }
        fn factures_recues(&self, _: Option<&str>) -> Result<Vec<FactureRecue>, ErreurPa> {
            Ok(Vec::new())
        }
        fn transmettre_ereporting(&self, e: &EReporting) -> Result<Accuse, ErreurPa> {
            PaSimulee.transmettre_ereporting(e)
        }
    }

    #[test]
    fn secret_pa_absent_de_la_base_du_journal_et_des_erreurs() {
        let chemin =
            std::env::temp_dir().join(format!("ristreo-pa-{}.sqlite3", uuid::Uuid::now_v7()));
        {
            let (memoire, _) = base_avec_facture(true);
            memoire.sauvegarder(&chemin).unwrap();
        }
        let base = Mutex::new(Base::ouvrir(&chemin).unwrap());
        let secret = Secret("cle-api-tres-secrete".into());
        pomper(&base, &Bavarde, Some(&secret), H1).unwrap();
        let file = base.lock().unwrap().file_pa().unwrap();
        assert!(
            matches!(&file[0].etat, EtatFile::EnEchec { message, definitif: true } if message.contains("***"))
        );
        drop(base);
        for suffixe in ["", "-wal"] {
            let f = std::path::PathBuf::from(format!("{}{suffixe}", chemin.display()));
            if let Ok(octets) = std::fs::read(&f) {
                assert!(
                    !octets.windows(20).any(|w| w == b"cle-api-tres-secrete"),
                    "secret trouvé dans {}",
                    f.display()
                );
            }
        }
        std::fs::remove_file(&chemin).ok();
    }
}
