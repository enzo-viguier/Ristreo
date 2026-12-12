//! Stockage du J6 : un devis validé n'est « envoyé » qu'après un envoi noté au journal
//! (DEVIS §9 : le statut `envoye` stocké veut dire « numéroté et verrouillé »).
#![allow(clippy::unwrap_used)]
use commun::*;
use ristreo_domaine::*;
use ristreo_stockage::{Base, Envoi, GenreEnvoi};
use rust_decimal_macros::dec;

mod commun;

const H: &str = "2026-12-12T09:30:00+01:00";

fn devis_valide(base: &mut Base) -> uuid::Uuid {
    let mut devis = Document::nouveau(TypeDocument::Devis, date(2026, 12, 8), 30);
    devis.client = Some(client());
    devis.date_validite = Some(date(2027, 1, 31));
    devis.lignes = vec![ligne(dec!(1000), dec!(20), Nature::Bien)];
    let (id, n) = emettre(base, devis);
    n.unwrap();
    id
}

fn resume(base: &Base, id: uuid::Uuid) -> ResumeDocument {
    base.documents(&FiltreDocuments::default())
        .unwrap()
        .into_iter()
        .find(|r| r.id == id)
        .unwrap()
}

fn envoi(mode: &str) -> Envoi {
    Envoi {
        genre: GenreEnvoi::Document,
        mode: mode.into(),
        destinataires: vec!["contact@cafe.example".into()],
        objet: "Devis".into(),
        sha256_pdf: None,
        penalites: None,
        horodatage: String::new(),
    }
}

#[test]
fn dev9_devis_valide_sans_envoi_n_est_pas_envoye() {
    let mut base = base(&sas());
    let id = devis_valide(&mut base);
    // Statut stocké inchangé : verrouillé.
    assert_eq!(base.document(id).unwrap().statut, Statut::Envoye);
    assert_eq!(resume(&base, id).envoye_le, None);
    assert_eq!(base.envoye_le(id).unwrap(), None);
}

#[test]
fn dev9_devis_envoye_apres_email_ou_messagerie() {
    for mode in ["smtp", "messagerie"] {
        let mut base = base(&sas());
        let id = devis_valide(&mut base);
        base.journaliser_envoi(id, &envoi(mode), H).unwrap();
        assert_eq!(
            resume(&base, id).envoye_le,
            Some(date(2026, 12, 12)),
            "{mode}"
        );
        assert_eq!(base.envoye_le(id).unwrap(), Some(date(2026, 12, 12)));
    }
}

#[test]
fn dev9_marquer_comme_envoye_ajoute_un_envoi_manuel_au_journal() {
    let mut base = base(&sas());
    let id = devis_valide(&mut base);
    let avant = base.journal().unwrap().len();
    base.marquer_envoye(id, H).unwrap();
    assert_eq!(resume(&base, id).envoye_le, Some(date(2026, 12, 12)));
    let envois = base.envois(id).unwrap();
    assert_eq!(envois.len(), 1);
    assert_eq!(envois[0].mode, "manuel");
    assert!(envois[0].destinataires.is_empty());
    // Ajout seul : une entrée de plus, chaîne intacte, statut et document inchangés.
    let journal = base.journal().unwrap();
    assert_eq!(journal.len(), avant + 1);
    assert_eq!(base.verifier_journal().unwrap(), journal.len());
    assert_eq!(base.document(id).unwrap().statut, Statut::Envoye);
    // Un second envoi garde la date du premier.
    base.journaliser_envoi(id, &envoi("smtp"), "2026-12-20T10:00:00+01:00")
        .unwrap();
    assert_eq!(base.envoye_le(id).unwrap(), Some(date(2026, 12, 12)));
}

#[test]
fn marquer_envoye_refuse_brouillon_et_facture() {
    let mut base = base(&sas());
    let brouillon = base
        .enregistrer_brouillon(
            Document::nouveau(TypeDocument::Devis, date(2026, 12, 8), 30),
            H,
        )
        .unwrap();
    assert!(base.marquer_envoye(brouillon.id, H).is_err());
    let facture = facture(
        &mut base,
        date(2026, 12, 8),
        vec![ligne(dec!(100), dec!(20), Nature::Service)],
    );
    assert!(base.marquer_envoye(facture, H).is_err());
    assert!(base.marquer_envoye(uuid::Uuid::max(), H).is_err());
    assert!(base.envois(facture).unwrap().is_empty());
}

#[test]
fn marquer_envoye_refuse_un_devis_deja_envoye_ou_accepte() {
    let mut base = base(&sas());
    let id = devis_valide(&mut base);
    base.journaliser_envoi(id, &envoi("smtp"), H).unwrap();
    assert!(base.marquer_envoye(id, H).is_err());
    let accepte = devis_valide(&mut base);
    base.changer_statut(accepte, Statut::Accepte, H).unwrap();
    assert!(base.marquer_envoye(accepte, H).is_err());
    assert_eq!(base.envois(id).unwrap().len(), 1);
    assert!(base.envois(accepte).unwrap().is_empty());
}

#[test]
fn une_relance_ne_rend_pas_un_document_envoye() {
    let mut base = base(&sas());
    let id = devis_valide(&mut base);
    let relance = Envoi {
        genre: GenreEnvoi::Relance,
        ..envoi("smtp")
    };
    base.journaliser_envoi(id, &relance, H).unwrap();
    assert_eq!(base.envoye_le(id).unwrap(), None);
}
