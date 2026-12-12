//! Éditeur de devis et de factures : saisie au clavier, aperçu SVG, contrôles, actions, statuts.

use leptos::prelude::*;
use std::collections::BTreeMap;

use ristreo_domaine::{
    Acompte, Adresse, Anomalie, Client, Document, Melange, MotifTva, QualificationAcompte, Remise,
    Statut, TypeDocument, Unite, calculer_totaux, format::euros, libelle_taux, sans_tva,
};
use rust_decimal::Decimal;
use uuid::Uuid;
use wasm_bindgen::JsCast;

use crate::api::appeler;
use crate::composants::{Case, Champ, Choix, LectureSeule, Modal, Pastille, libelle_statut};
use crate::ecrans::clients::FicheClient;
use crate::ecrans::grille::{Grille, GrilleVue, id_cellule};
use crate::etat::{Commande, InfoEditeur, Modif, Route, Section, Source, autosave, ctx};
use crate::util::{
    anti_rebond, date_fr, decimal, focus_id, norm, saisie, saisie_opt, valeur_evt, vide_en_none,
};

/// Enregistre le PDF d'un document émis dans Documents/Ristréo et montre le fichier. Ne dépend
/// d'aucun signal de l'éditeur : sûr même si l'éditeur est fermé entre-temps.
fn telecharger_pdf(c: crate::etat::Ctx, id: Uuid) {
    leptos::task::spawn_local(async move {
        match appeler::<String>("exporter_pdf", serde_json::json!({"id": id})).await {
            Ok(chemin) => c.toast(format!("PDF enregistré : {chemin}")),
            Err(m) => c.toast(m),
        }
    });
}

/// Valeurs saisies qui n'ont pas de champ simple dans le document.
#[derive(Clone, Copy)]
struct Locaux {
    acompte_pct: RwSignal<String>,
    acompte_qual: RwSignal<String>,
    remise_type: RwSignal<String>,
    remise_val: RwSignal<String>,
}

impl Locaux {
    fn nouveau() -> Self {
        Locaux {
            acompte_pct: RwSignal::new(String::new()),
            acompte_qual: RwSignal::new(String::new()),
            remise_type: RwSignal::new("pct".into()),
            remise_val: RwSignal::new(String::new()),
        }
    }

    fn charger(&self, d: &Document) {
        self.acompte_pct.set(
            d.acompte
                .as_ref()
                .map(|a| saisie(a.pourcentage))
                .unwrap_or_default(),
        );
        self.acompte_qual.set(
            match d.acompte.as_ref().map(|a| a.qualification) {
                Some(QualificationAcompte::Acompte) => "acompte",
                Some(QualificationAcompte::Arrhes) => "arrhes",
                None => "",
            }
            .into(),
        );
        match &d.remise_globale {
            Some(Remise::Pourcentage(p)) => {
                self.remise_type.set("pct".into());
                self.remise_val.set(saisie(*p));
            }
            Some(Remise::Montant(m)) => {
                self.remise_type.set("montant".into());
                self.remise_val.set(saisie(*m));
            }
            None => self.remise_val.set(String::new()),
        }
    }

    fn remise(&self, suivi: bool) -> Option<Remise> {
        let (t, v) = if suivi {
            (self.remise_type.get(), self.remise_val.get())
        } else {
            (
                self.remise_type.get_untracked(),
                self.remise_val.get_untracked(),
            )
        };
        let v = decimal(&v).filter(|v| !v.is_zero())?;
        Some(if t == "pct" {
            Remise::Pourcentage(v)
        } else {
            Remise::Montant(v)
        })
    }

    fn acompte(&self) -> Option<Acompte> {
        let pourcentage = decimal(&self.acompte_pct.get_untracked())?;
        let qualification = match self.acompte_qual.get_untracked().as_str() {
            "acompte" => QualificationAcompte::Acompte,
            "arrhes" => QualificationAcompte::Arrhes,
            _ => return None,
        };
        Some(Acompte {
            pourcentage,
            qualification,
        })
    }
}

fn construire(doc: RwSignal<Document>, grille: Grille, l: Locaux) -> Document {
    let mut d = doc.get_untracked();
    d.lignes = grille.lignes();
    d.remise_globale = l.remise(false);
    d.acompte = l.acompte();
    d
}

async fn enregistrer(
    doc: RwSignal<Document>,
    grille: Grille,
    l: Locaux,
) -> Result<Document, String> {
    let d = construire(doc, grille, l);
    let r: Document = appeler(
        "enregistrer_brouillon",
        serde_json::json!({ "document": d }),
    )
    .await?;
    let _ = doc.try_update(|x| x.id = r.id);
    Ok(r)
}

fn charger_document(d: Document, doc: RwSignal<Document>, grille: Grille, l: Locaux) {
    l.charger(&d);
    grille.charger(d.lignes.clone());
    doc.set(Document {
        lignes: vec![],
        ..d
    });
}

#[derive(Clone, Copy, PartialEq)]
enum CibleAnomalie {
    Client,
    Grille,
    Profil,
    Conditions,
}

fn cible_anomalie(id: &str) -> CibleAnomalie {
    match id {
        "F-30" | "F-31" | "F-32" => CibleAnomalie::Client,
        "F-40" | "F-41" | "F-42" | "F-43" | "F-44" | "D-41" | "D-44" => CibleAnomalie::Grille,
        "F-10" | "F-11" | "F-12" | "F-13" | "F-14" | "F-15" | "F-16" | "F-19" | "D-04" => {
            CibleAnomalie::Profil
        }
        _ => CibleAnomalie::Conditions,
    }
}

fn motifs() -> Vec<(String, String)> {
    let m = [
        (MotifTva::Autoliquidation, "Autoliquidation"),
        (MotifTva::AutoliquidationBtp, "Sous-traitance BTP"),
        (MotifTva::LivraisonIntracommunautaire, "Livraison dans l'UE"),
        (MotifTva::Exportation, "Export hors UE"),
        (MotifTva::ServiceUe, "Service à un pro de l'UE"),
        (MotifTva::ServiceHorsUe, "Service hors UE"),
    ];
    let mut v = vec![(
        String::new(),
        "Aucun (TVA applicable ou franchise)".to_string(),
    )];
    v.extend(
        m.into_iter()
            .map(|(m, l)| (m.cle().to_string(), l.to_string())),
    );
    v
}

fn motif_depuis(cle: &str) -> Option<MotifTva> {
    [
        MotifTva::Autoliquidation,
        MotifTva::AutoliquidationBtp,
        MotifTva::LivraisonIntracommunautaire,
        MotifTva::Exportation,
        MotifTva::ServiceUe,
        MotifTva::ServiceHorsUe,
    ]
    .into_iter()
    .find(|m| m.cle() == cle)
}

fn date_opt(d: Option<chrono::NaiveDate>) -> String {
    d.map(|d| d.to_string()).unwrap_or_default()
}

fn parse_date(s: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

#[component]
pub fn Editeur(source: Source) -> impl IntoView {
    let c = ctx();
    // Aide des raccourcis sous la grille : aux 3 premières ouvertures de l'éditeur, puis par `?`.
    let ouvertures = crate::util::pref_lire("ristreo.aide_grille")
        .and_then(|n| n.parse::<u32>().ok())
        .unwrap_or(0);
    crate::util::pref_ecrire(
        "ristreo.aide_grille",
        &ouvertures.saturating_add(1).to_string(),
    );
    let sans_aide = ouvertures >= 3;
    let doc = RwSignal::new(Document::default());
    let grille = Grille::nouvelle();
    let locaux = Locaux::nouveau();
    let modif = RwSignal::new(0u64);
    provide_context(Modif(modif));
    let charge = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    let unites = RwSignal::new(Vec::<Unite>::new());
    let brouillon = Memo::new(move |_| doc.with(|d| d.est_brouillon()));
    // Devis validé : date du premier envoi noté au journal, relue après chaque envoi.
    let envoye_le = RwSignal::new(None::<chrono::NaiveDate>);
    let version_envoi = RwSignal::new(0u64);
    // Relu seulement quand le document ouvert ou son verrouillage change, pas à chaque frappe.
    let devis_verrouille = Memo::new(move |_| {
        doc.with(|d| {
            (
                d.id,
                d.type_document == TypeDocument::Devis && !d.est_brouillon(),
            )
        })
    });
    let lecture_envoi = StoredValue::new(0u64);
    Effect::new(move |_| {
        version_envoi.track();
        let (id, verrouille) = devis_verrouille.get();
        lecture_envoi.update_value(|n| *n += 1);
        let moi = lecture_envoi.get_value();
        if id.is_nil() || !verrouille {
            envoye_le.set(None);
            return;
        }
        leptos::task::spawn_local(async move {
            let e =
                appeler::<Option<chrono::NaiveDate>>("envoye_le", serde_json::json!({"id": id}))
                    .await;
            // Une réponse plus ancienne qu'une lecture suivante est ignorée.
            if let Ok(e) = e
                && lecture_envoi.try_get_value() == Some(moi)
            {
                let _ = envoye_le.try_set(e);
            }
        });
    });
    provide_context(LectureSeule(Signal::derive(move || !brouillon.get())));
    let est_devis = Memo::new(move |_| doc.with(|d| d.type_document == TypeDocument::Devis));
    let franchise = Memo::new(move |_| {
        let (e, j) = (c.entreprise.get(), doc.with(|d| d.date_emission));
        e.is_some_and(|e| e.en_franchise_au(j))
    });

    // Aperçu et contrôles.
    let pages = RwSignal::new(Vec::<String>::new());
    let apercu_occupe = RwSignal::new(false);
    let apercu_erreur = RwSignal::new(None::<String>);
    let anomalies = RwSignal::new(Vec::<Anomalie>::new());
    let generation = RwSignal::new(0u64);
    let controles_ouverts = RwSignal::new(false);
    let rafraichir_f = {
        let lancer = move || {
            let g = generation.get_untracked() + 1;
            generation.set(g);
            let d = construire(doc, grille, locaux);
            apercu_occupe.set(true);
            leptos::task::spawn_local(async move {
                let p = appeler::<Vec<String>>(
                    "apercu",
                    serde_json::json!({"document": d, "theme": null}),
                )
                .await;
                let a = appeler::<Vec<Anomalie>>(
                    "controler_document",
                    serde_json::json!({"document": d}),
                )
                .await;
                if generation.try_get_untracked() != Some(g) {
                    return;
                }
                match p {
                    Ok(p) => {
                        let _ = pages.try_set(p);
                        let _ = apercu_erreur.try_set(None);
                    }
                    Err(m) => {
                        let _ = apercu_erreur.try_set(Some(m));
                    }
                }
                if let Ok(a) = a {
                    let _ = anomalies.try_set(a);
                }
                let _ = apercu_occupe.try_set(false);
            });
        };
        anti_rebond(800, lancer)
    };
    let rafraichir = Callback::new(move |()| rafraichir_f());
    Effect::new(move |p: Option<()>| {
        modif.track();
        if p.is_some() {
            rafraichir.run(());
        }
    });

    autosave(c, modif, move || async move {
        if !doc
            .try_with_untracked(|d| d.est_brouillon())
            .unwrap_or(false)
        {
            return Ok(false);
        }
        enregistrer(doc, grille, locaux).await.map(|_| true)
    });
    let notifier = Callback::new(move |()| modif.update(|n| *n += 1));

    // Ouverture.
    let focus_initial = move || {
        if doc.with_untracked(|d| d.client.is_none()) {
            focus_id("ed-client".into());
        } else if let Some(k) = grille.premiere_vide() {
            focus_id(id_cellule("ed", k, "des"));
        }
    };
    let ouvrir_f = {
        let source = source.clone();
        move || {
            let source = source.clone();
            leptos::task::spawn_local(async move {
                let u = appeler::<Vec<Unite>>("unites", serde_json::json!({}))
                    .await
                    .unwrap_or_default();
                let _ = unites.try_set(u);
                let r: Result<Document, String> = match &source {
                    Source::Id(id) => appeler("lire_document", serde_json::json!({"id": id})).await,
                    Source::Nouveau(t, _) => {
                        appeler("nouveau_document", serde_json::json!({"typeDocument": t})).await
                    }
                };
                match r {
                    Ok(mut d) => {
                        if let Source::Nouveau(_, Some(cl)) = &source {
                            d.client = Some(Client::clone(cl));
                        }
                        let est_brouillon = d.est_brouillon();
                        charger_document(d, doc, grille, locaux);
                        let _ = charge.try_set(true);
                        let _ = erreur.try_set(None);
                        rafraichir.run(());
                        if est_brouillon {
                            focus_initial();
                        }
                    }
                    Err(m) => {
                        let _ = erreur.try_set(Some(m));
                    }
                }
            });
        }
    };
    let ouvrir = Callback::new(move |()| ouvrir_f());
    ouvrir.run(());

    // Informations pour la palette.
    Effect::new(move |_| {
        let envoye = envoye_le.with(Option::is_some);
        let expire = doc.with(|d| d.est_expire(c.aujourdhui.get()));
        let info = doc.with(|d| InfoEditeur {
            envoye,
            expire,
            type_document: d.type_document,
            statut: d.statut,
            enregistre: !d.id.is_nil(),
            particulier: d.client.as_ref().is_some_and(|c| !c.est_professionnel()),
        });
        c.editeur.set(Some(info));
    });
    on_cleanup(move || {
        let _ = c.editeur.try_set(None);
    });

    // Client.
    let texte_client = RwSignal::new(String::new());
    let liste_client = RwSignal::new(None::<(Vec<Client>, usize)>);
    let panneau = RwSignal::new(None::<RwSignal<Client>>);
    let onglet_apercu = RwSignal::new(false);
    // Sur fenêtre étroite, le panneau client s'affiche dans l'onglet Aperçu.
    Effect::new(move |p: Option<bool>| {
        let ouvert = panneau.with(|x| x.is_some());
        if p.is_some() || ouvert {
            onglet_apercu.set(ouvert);
        }
        ouvert
    });
    let ouvert_conditions = RwSignal::new(false);
    Effect::new(move |_| {
        let nom = doc.with(|d| d.client.as_ref().map(|c| c.nom.clone()).unwrap_or_default());
        texte_client.set(nom);
    });
    let requete_client = RwSignal::new(String::new());
    let chercher_client_f = anti_rebond(150, move || {
        let q = requete_client.get_untracked();
        leptos::task::spawn_local(async move {
            let r = appeler::<Vec<Client>>("chercher_clients", serde_json::json!({"recherche": q}))
                .await;
            if requete_client.try_get_untracked().as_deref() == Some(q.as_str()) {
                let _ = liste_client.try_set(Some((
                    r.unwrap_or_default().into_iter().take(6).collect(),
                    0,
                )));
            }
        });
    });
    let chercher_client = Callback::new(move |()| chercher_client_f());
    let poser_client = move |cl: Client| {
        doc.update(|d| d.client = Some(cl));
        liste_client.set(None);
        modif.update(|n| *n += 1);
        match grille.rangees.get_untracked().first() {
            Some(r) => focus_id(id_cellule("ed", r.cle, "des")),
            None => focus_id("ed-client".into()),
        }
    };
    let creer_client = move |nom: String| {
        liste_client.set(None);
        panneau.set(Some(RwSignal::new(Client {
            nom,
            ..Client::default()
        })));
    };
    let touche_client = move |ev: web_sys::KeyboardEvent| {
        let n = liste_client.with_untracked(|l| l.as_ref().map(|(v, _)| v.len() + 1));
        let Some(n) = n else { return };
        match ev.key().as_str() {
            "ArrowDown" => {
                ev.prevent_default();
                liste_client.update(|l| {
                    if let Some((_, i)) = l {
                        *i = (*i + 1) % n
                    }
                });
            }
            "ArrowUp" => {
                ev.prevent_default();
                liste_client.update(|l| {
                    if let Some((_, i)) = l {
                        *i = (*i + n - 1) % n
                    }
                });
            }
            "Enter" => {
                ev.prevent_default();
                if let Some((v, i)) = liste_client.get_untracked() {
                    match v.get(i) {
                        Some(cl) => poser_client(cl.clone()),
                        None => creer_client(requete_client.get_untracked()),
                    }
                }
            }
            "Escape" => {
                ev.stop_propagation();
                liste_client.set(None);
            }
            _ => {}
        }
    };
    crate::util::ecouter_fenetre(leptos::ev::keydown, move |ev| {
        if ev.alt_key() && ev.code() == "KeyN" && brouillon.get_untracked() {
            ev.prevent_default();
            creer_client(String::new());
        } else if ev.key() == "Escape"
            && panneau.get_untracked().is_some()
            && !ev.default_prevented()
        {
            panneau.set(None);
        }
    });

    // Actions.
    let dialogue_emission = RwSignal::new(false);
    // Numéro du document qui vient d'être émis : le dialogue propose alors la suite.
    let emis = RwSignal::new(None::<String>);
    let erreur_emission = RwSignal::new(None::<String>);
    let en_cours_emission = RwSignal::new(false);
    let dialogue_suppression = RwSignal::new(false);
    let dialogue_melange = RwSignal::new(false);
    let dialogue_nom_melange = RwSignal::new(false);
    // Devis à facturer : celui ouvert, ou celui choisi depuis une nouvelle facture.
    let dialogue_facturer = RwSignal::new(None::<Uuid>);
    let dialogue_choix_devis = RwSignal::new(false);
    let dialogue_avoir = RwSignal::new(false);
    let dialogue_variables = RwSignal::new(None::<Melange>);
    let dialogue_email = RwSignal::new(false);
    let dialogue_acceptation = RwSignal::new(false);
    let dialogue_encaisser = RwSignal::new(false);
    let sous_apercu = RwSignal::new(false);
    let _ = sous_apercu;
    let exporter = Callback::new(move |()| {
        let id = doc.with_untracked(|d| d.id);
        if id.is_nil() || brouillon.get_untracked() {
            return;
        }
        telecharger_pdf(c, id);
    });
    let recharger = move |id: Uuid| {
        leptos::task::spawn_local(async move {
            if let Ok(d) = appeler::<Document>("lire_document", serde_json::json!({"id": id})).await
            {
                // Éditeur quitté pendant l'appel : ses signaux n'existent plus.
                if doc.is_disposed() {
                    return;
                }
                let _ = doc.try_set(Document::default());
                charger_document(d, doc, grille, locaux);
                rafraichir.run(());
            }
        });
    };
    let marquer_envoye = Callback::new(move |()| {
        let id = doc.with_untracked(|d| d.id);
        if id.is_nil() || envoye_le.get_untracked().is_some() {
            return;
        }
        leptos::task::spawn_local(async move {
            match appeler::<()>("marquer_envoye", serde_json::json!({"id": id})).await {
                Ok(()) => {
                    let _ = version_envoi.try_update(|v| *v += 1);
                    c.toast("Devis noté comme envoyé aujourd'hui.");
                    // Le bouton disparaît : le focus passe à l'action principale qui le remplace.
                    crate::util::dans(150, || {
                        crate::util::focus_sel(".entete-actions .btn.principal")
                    });
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    });
    let valider = Callback::new(move |()| {
        if !brouillon.get_untracked() {
            return;
        }
        // Le focus quitte la grille pendant l'enregistrement et les contrôles : un Entrée
        // tapé avant l'ouverture du dialogue ne doit pas créer de ligne.
        if let Some(e) = crate::util::element_actif() {
            let _ = e.blur();
        }
        leptos::task::spawn_local(async move {
            if let Err(m) = enregistrer(doc, grille, locaux).await {
                erreur.set(Some(m));
                return;
            }
            if doc.is_disposed() {
                return;
            }
            let d = construire(doc, grille, locaux);
            let controle =
                appeler::<Vec<Anomalie>>("controler_document", serde_json::json!({"document": d}))
                    .await;
            if doc.is_disposed() {
                return;
            }
            match controle {
                Ok(a) if !a.is_empty() => {
                    anomalies.set(a);
                    controles_ouverts.set(true);
                    focus_id("ed-premiere-anomalie".into());
                }
                Ok(_) => {
                    anomalies.set(vec![]);
                    erreur_emission.set(None);
                    dialogue_emission.set(true);
                }
                Err(m) => erreur.set(Some(m)),
            }
        });
    });
    let confirmer_emission = move |_| {
        let id = doc.with_untracked(|d| d.id);
        let devis = est_devis.get_untracked();
        en_cours_emission.set(true);
        leptos::task::spawn_local(async move {
            match appeler::<String>("emettre", serde_json::json!({"id": id})).await {
                Ok(numero) => {
                    if doc.is_disposed() {
                        // Éditeur quitté pendant la validation : le PDF reste dans Documents.
                        c.toast(format!(
                            "{} {numero} validé{}.",
                            if devis { "Devis" } else { "Facture" },
                            if devis { "" } else { "e" }
                        ));
                        return;
                    }
                    let _ = dialogue_emission.try_set(false);
                    let _ = emis.try_set(Some(numero));
                    recharger(id);
                }
                Err(m) => {
                    let _ = erreur_emission.try_set(Some(m));
                }
            }
            let _ = en_cours_emission.try_set(false);
        });
    };
    // Duplication, nouvelle version, facturation : ouvrent le nouveau brouillon.
    let derive = move |commande: &'static str| {
        leptos::task::spawn_local(async move {
            let id = match enregistrer_si_brouillon(doc, grille, locaux).await {
                Ok(id) => id,
                Err(m) => {
                    erreur.set(Some(m));
                    return;
                }
            };
            match appeler::<Document>(commande, serde_json::json!({"id": id})).await {
                Ok(copie) => {
                    c.toast("Copie créée (brouillon sans numéro).");
                    c.aller(Route::Editeur(Source::Id(copie.id)));
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    let statut = move |s: Statut| {
        let id = doc.with_untracked(|d| d.id);
        leptos::task::spawn_local(async move {
            match appeler::<()>("changer_statut", serde_json::json!({"id": id, "statut": s})).await
            {
                Ok(()) => recharger(id),
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    // Un devis à options s'accepte avec le choix du client ; sans option, directement.
    let accepter = move || {
        if grille.lignes().iter().any(|l| l.optionnelle) {
            dialogue_acceptation.set(true);
        } else {
            statut(Statut::Accepte);
        }
    };
    let supprimer = move |_| {
        let id = doc.with_untracked(|d| d.id);
        leptos::task::spawn_local(async move {
            if !id.is_nil()
                && let Err(m) =
                    appeler::<()>("supprimer_brouillon", serde_json::json!({"id": id})).await
            {
                let _ = erreur.try_set(Some(m));
                let _ = dialogue_suppression.try_set(false);
                return;
            }
            c.aller(Route::Documents);
        });
    };
    let appliquer_avec = move |m: Melange, valeurs: Option<BTreeMap<String, Decimal>>| {
        dialogue_melange.set(false);
        dialogue_variables.set(None);
        leptos::task::spawn_local(async move {
            let avant = grille.rangees.with_untracked(|v| v.len());
            let d = construire(doc, grille, locaux);
            let avant_n = d.lignes.len();
            match appeler::<Document>(
                "appliquer_melange",
                serde_json::json!({"document": d, "melangeId": m.id, "valeurs": valeurs}),
            )
            .await
            {
                Ok(r) => {
                    let ajoutees = r.lignes.len().saturating_sub(avant_n);
                    let _ = avant;
                    charger_document(r, doc, grille, locaux);
                    rafraichir.run(());
                    c.toast(if ajoutees == 1 {
                        "1 ligne ajoutée".to_string()
                    } else {
                        format!("{ajoutees} lignes ajoutées")
                    });
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    // Un Mélange à variables demande d'abord leurs valeurs.
    let appliquer = move |m: Melange| {
        if m.variables.is_empty() {
            appliquer_avec(m, None);
        } else {
            dialogue_melange.set(false);
            dialogue_variables.set(Some(m));
        }
    };
    let nom_melange = RwSignal::new(String::new());
    let creer_melange = move |_| {
        let nom = nom_melange.get_untracked();
        let d = construire(doc, grille, locaux);
        leptos::task::spawn_local(async move {
            match appeler::<Melange>(
                "melange_depuis_document",
                serde_json::json!({"document": d, "nom": nom}),
            )
            .await
            {
                Ok(m) => {
                    let _ = dialogue_nom_melange.try_set(false);
                    c.toast(format!("Mélange « {} » enregistré.", m.nom));
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };

    // Commandes de la palette et raccourcis.
    let derniere = StoredValue::new(c.commande.get_untracked().map(|x| x.0));
    Effect::new(move |_| {
        let Some((n, cmd)) = c.commande.get() else {
            return;
        };
        if derniere.get_value() == Some(n) {
            return;
        }
        derniere.set_value(Some(n));
        match cmd {
            Commande::Valider => valider.run(()),
            Commande::Exporter => exporter.run(()),
            Commande::Dupliquer => derive("dupliquer"),
            Commande::NouvelleVersion => derive("nouvelle_version"),
            Commande::Facturer => dialogue_facturer.set(Some(doc.with_untracked(|d| d.id))),
            Commande::Avoir => dialogue_avoir.set(true),
            Commande::Avenant => derive("creer_avenant"),
            Commande::AppliquerMelange(id) => {
                leptos::task::spawn_local(async move {
                    if let Ok(l) = appeler::<Vec<Melange>>("melanges", serde_json::json!({})).await
                        && let Some(m) = l.into_iter().find(|m| m.id == id)
                    {
                        appliquer(m);
                    }
                });
            }
            Commande::EnregistrerMelange => dialogue_nom_melange.set(true),
            Commande::SupprimerBrouillon => dialogue_suppression.set(true),
            Commande::Accepter => accepter(),
            Commande::Refuser => statut(Statut::Refuse),
            Commande::MarquerEnvoye => marquer_envoye.run(()),
            Commande::Payee => statut(Statut::Payee),
            Commande::Encaisser
                if !brouillon.get_untracked()
                    && doc.with_untracked(|d| d.type_document == TypeDocument::Facture) =>
            {
                dialogue_encaisser.set(true)
            }
            Commande::BasculerApercu => onglet_apercu.update(|b| *b = !*b),
            Commande::EnvoyerEmail
                if !brouillon.get_untracked() && !doc.with_untracked(|d| d.id.is_nil()) =>
            {
                dialogue_email.set(true)
            }
            _ => {}
        }
    });

    // Disposition : séparateur déplaçable.
    let part = RwSignal::new(60.0f64);
    let glisse = RwSignal::new(false);
    crate::util::ecouter_fenetre(leptos::ev::mousemove, move |ev| {
        if glisse.get_untracked()
            && let Some(w) = crate::util::fenetre()
                .and_then(|w| w.inner_width().ok())
                .and_then(|v| v.as_f64())
        {
            // Zone principale : la largeur de la fenêtre moins la barre latérale (approximation).
            let p = (f64::from(ev.client_x()) - 220.0) / (w - 220.0) * 100.0;
            part.set(p.clamp(35.0, 75.0));
        }
    });
    crate::util::ecouter_fenetre(leptos::ev::mouseup, move |_| glisse.set(false));

    let aller_anomalie = move |id: String| match cible_anomalie(&id) {
        CibleAnomalie::Client => focus_id("ed-client".into()),
        CibleAnomalie::Grille => {
            if let Some(r) = grille.rangees.get_untracked().first() {
                focus_id(id_cellule("ed", r.cle, "des"));
            }
        }
        CibleAnomalie::Profil => c.aller(Route::Parametres(Section::Entreprise)),
        CibleAnomalie::Conditions => {
            ouvert_conditions.set(true);
            focus_id("ed-conditions-bouton".into());
        }
    };

    let titre = move || {
        doc.with(|d| {
            format!(
                "{} · {}",
                d.titre(),
                d.numero.clone().unwrap_or_else(|| "Brouillon".into())
            )
        })
    };
    let expire = move || doc.with(|d| d.est_expire(c.aujourdhui.get()));
    let statut_txt =
        move || doc.with(|d| libelle_statut(d.type_document, d.statut, expire(), envoye_le.get()));

    view! {
        {move || erreur.get().map(|m| view! {
            <div class="bandeau-erreur" role="alert"><span>{m}</span>
                <button class="btn" on:click=move |_| { erreur.set(None); if !charge.get_untracked() { ouvrir.run(()) } }>"Réessayer"</button></div>
        })}
        {move || if !charge.get() {
            erreur.get().is_none().then(|| view! { <crate::composants::Squelette /> }).into_any()
        } else {
            view! {
                <header class="entete-ecran entete-editeur">
                    <h1 id="titre-ecran" tabindex="-1">{titre}</h1>
                    <Pastille texte=Signal::derive(statut_txt) />
                    <div class="entete-actions">
                        <ActionsEditeur doc expire=Signal::derive(expire) valider exporter
                            derive=Callback::new(move |s: &'static str| derive(s))
                            facturer=Callback::new(move |()| dialogue_facturer.set(Some(doc.with_untracked(|d| d.id))))
                            partir_devis=Callback::new(move |()| dialogue_choix_devis.set(true))
                            avoir=Callback::new(move |()| dialogue_avoir.set(true))
                            envoyer=Callback::new(move |()| dialogue_email.set(true))
                            envoye=Signal::derive(move || envoye_le.with(Option::is_some))
                            marquer_envoye
                            encaisser=Callback::new(move |()| dialogue_encaisser.set(true))
                            statut=Callback::new(move |s: Statut| if s == Statut::Accepte { accepter() } else { statut(s) })
                            melange=Callback::new(move |()| dialogue_melange.set(true))
                            enreg_melange=Callback::new(move |()| dialogue_nom_melange.set(true))
                            supprimer=Callback::new(move |()| dialogue_suppression.set(true)) />
                    </div>
                </header>
                {move || (!brouillon.get() && !est_devis.get() && !doc.with(|d| d.id.is_nil())).then(|| {
                    let facture = doc.with_untracked(|d| d.type_document == TypeDocument::Facture);
                    let id = doc.with_untracked(|d| d.id);
                    if facture {
                        view! { <crate::ecrans::plateforme_doc::BlocPlateforme id
                            avoir=Callback::new(move |()| dialogue_avoir.set(true)) /> }.into_any()
                    } else {
                        view! { <crate::ecrans::plateforme_doc::BlocPlateforme id /> }.into_any()
                    }
                })}
                {move || (!brouillon.get()).then(|| view! {
                    <p class="bandeau-info" role="note">
                        {move || doc.with(|d| match (d.type_document, envoye_le.get()) {
                            (TypeDocument::Devis, Some(e)) => format!("Envoyé le {} : non modifiable.", date_fr(e)),
                            (TypeDocument::Devis, None) => format!("Validé le {} : non modifiable. Pas encore envoyé au client.", date_fr(d.date_emission)),
                            (TypeDocument::Facture, _) => format!("Validée le {} : non modifiable.", date_fr(d.date_emission)),
                            (TypeDocument::Avoir, _) => format!("Validé le {} : non modifiable.", date_fr(d.date_emission)),
                        })}
                        {doc.with(|d| d.facture_origine.as_ref().or(d.avenant_de.as_ref()).map(|r|
                            format!(" · se rapporte à {} du {}", r.numero, date_fr(r.date))))}
                    </p>
                })}
                <OptionsRetenues doc grille />
                <div class="onglets-etroits">
                    <button class="btn" aria-pressed=move || (!onglet_apercu.get()).to_string() on:click=move |_| onglet_apercu.set(false)>"Formulaire"</button>
                    <button class="btn" aria-pressed=move || onglet_apercu.get().to_string() on:click=move |_| onglet_apercu.set(true)>"Aperçu"</button>
                </div>
                <div class="editeur" class:voir-apercu=move || onglet_apercu.get() style:--part=move || format!("{}%", part.get())>
                    <div class="formulaire">
                        <div class="entete-doc">
                            <div class="champ combo">
                                <label for="ed-client">"Client"<span class="requis" aria-hidden="true">" *"</span></label>
                                <input id="ed-client" role="combobox" aria-autocomplete="list" aria-required="true" autocomplete="off"
                                    readonly=move || !brouillon.get()
                                    aria-expanded=move || liste_client.with(|l| l.is_some()).to_string()
                                    aria-controls="ed-client-liste"
                                    aria-activedescendant=move || liste_client.with(|l| l.as_ref().map(|(_, i)| format!("ed-client-opt-{i}")))
                                    prop:value=move || texte_client.get()
                                    on:focus=move |ev| { if let Some(i) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) { i.select(); } }
                                    on:blur=move |_| crate::util::dans(120, move || { let _ = liste_client.try_set(None); })
                                    on:input=move |ev| {
                                        let v = valeur_evt(&ev);
                                        texte_client.set(v.clone());
                                        requete_client.set(v);
                                        chercher_client.run(());
                                    }
                                    on:keydown=touche_client />
                                {move || liste_client.get().map(|(v, i)| {
                                    let n = v.len();
                                    let q = requete_client.get_untracked();
                                    view! {
                                        <ul class="suggestions" role="listbox" id="ed-client-liste" aria-label="Clients">
                                            {v.into_iter().enumerate().map(|(k, cl)| {
                                                let cl2 = cl.clone();
                                                view! {
                                                    <li role="option" id=format!("ed-client-opt-{k}") class:actif=move || liste_client.with(|l| l.as_ref().is_some_and(|(_, j)| *j == k))
                                                        aria-selected=move || liste_client.with(|l| l.as_ref().is_some_and(|(_, j)| *j == k)).to_string()
                                                        on:mousedown=move |ev| { ev.prevent_default(); poser_client(cl2.clone()); }>
                                                        <span>{cl.nom.clone()}</span>
                                                        <span class="doux">{cl.adresse_facturation().map(|a| a.ville.clone()).unwrap_or_default()}</span>
                                                    </li>
                                                }
                                            }).collect_view()}
                                            <li role="option" id=format!("ed-client-opt-{n}") class:actif=move || liste_client.with(|l| l.as_ref().is_some_and(|(_, j)| *j == n))
                                                aria-selected=(i == n).to_string()
                                                on:mousedown=move |ev| { ev.prevent_default(); creer_client(requete_client.get_untracked()); }>
                                                {format!("Créer « {q} » ")}<kbd>"Alt+N"</kbd>
                                            </li>
                                        </ul>
                                    }
                                })}
                            </div>
                            <Champ label="Date d'émission" etat=doc type_="date" id="ed-date"
                                lire=|d: &Document| d.date_emission.to_string()
                                ecrire=|d: &mut Document, v: String| if let Some(x) = parse_date(&v) { d.date_emission = x } />
                            {move || est_devis.get().then(|| view! {
                                <Champ label="Valable jusqu'au" etat=doc type_="date"
                                    lire=|d: &Document| date_opt(d.date_validite)
                                    ecrire=|d: &mut Document, v: String| d.date_validite = parse_date(&v) />
                            })}
                        </div>
                        <GrilleVue grille lecture_seule=Signal::derive(move || !brouillon.get()) franchise=Signal::derive(move || franchise.get())
                            taux=Signal::derive(move || c.taux_tva()) unites=unites modif=notifier prefixe="ed" options=est_devis.get_untracked() sans_aide />
                        <Sous locaux doc grille franchise=Signal::derive(move || franchise.get()) />
                        <section class="repliable">
                            <h2>
                                <button id="ed-controles-bouton" class="repli" aria-expanded=move || controles_ouverts.get().to_string()
                                    aria-controls="ed-controles" on:click=move |_| controles_ouverts.update(|o| *o = !*o)>
                                    "Contrôles ("<span aria-live="polite">{move || anomalies.with(|a| a.len())}</span>")"
                                </button>
                            </h2>
                            {move || anomalies.with(|a| a.is_empty()).then(|| view! { <p class="pret">"Prêt à envoyer"</p> })}
                            <div id="ed-controles" hidden=move || !controles_ouverts.get() || anomalies.with(|a| a.is_empty())>
                                <ul class="anomalies">
                                    {move || anomalies.get().into_iter().enumerate().map(|(i, a)| {
                                        let id = a.id.clone();
                                        let profil = cible_anomalie(&a.id) == CibleAnomalie::Profil;
                                        let regles = a.id == "regles";
                                        view! {
                                            <li>
                                                <button class="lien" id=(i == 0).then_some("ed-premiere-anomalie")
                                                    on:click=move |_| aller_anomalie(id.clone())>{a.message.clone()}</button>
                                                " "<span class="cle">{a.id.clone()}</span>
                                                {profil.then(|| view! { <button class="lien" on:click=move |_| c.aller(Route::Parametres(Section::Entreprise))>"Ouvrir le Profil"</button> })}
                                                {regles.then(|| view! {
                                                    <button class="lien" on:click=move |_| {
                                                        let cible = c.renouveler.get_untracked().into_iter().next();
                                                        c.aller(Route::Regles(cible.map(|(k, fin)| (k, fin.succ_opt().unwrap_or(fin)))));
                                                    }>{move || if c.renouveler.with(|r| r.is_empty()) { "Ouvrir les Règles" } else { "Saisir la nouvelle valeur" }}</button>
                                                })}
                                            </li>
                                        }
                                    }).collect_view()}
                                </ul>
                            </div>
                        </section>
                        <section class="repliable">
                            <h2>
                                <button id="ed-conditions-bouton" class="repli" aria-expanded=move || ouvert_conditions.get().to_string()
                                    aria-controls="ed-conditions" on:click=move |_| ouvert_conditions.update(|o| *o = !*o)>
                                    "Conditions et paiement"
                                </button>
                            </h2>
                            <div id="ed-conditions" hidden=move || !ouvert_conditions.get()>
                                <Conditions doc locaux est_devis />
                            </div>
                        </section>
                    </div>
                    <div class="separateur" role="separator" tabindex="0" aria-orientation="vertical" aria-label="Largeur du formulaire"
                        aria-valuenow=move || part.get().round().to_string() aria-valuemin="35" aria-valuemax="75"
                        on:mousedown=move |ev| { ev.prevent_default(); glisse.set(true); }
                        on:keydown=move |ev| match ev.key().as_str() {
                            "ArrowLeft" => part.update(|p| *p = (*p - 2.0).max(35.0)),
                            "ArrowRight" => part.update(|p| *p = (*p + 2.0).min(75.0)),
                            _ => {}
                        }></div>
                    <aside class="apercu" aria-label="Aperçu du document">
                        {move || panneau.get().map(|cl| view! { <PanneauClient client=cl fermer=Callback::new(move |()| panneau.set(None))
                            utiliser=Callback::new(move |c: Client| { panneau.set(None); poser_client(c) }) /> })}
                        {move || apercu_erreur.get().map(|m| view! { <p class="bandeau-erreur" role="alert">{m}</p> })}
                        <div class="pages" aria-busy=move || apercu_occupe.get().to_string() class:occupe=move || apercu_occupe.get()>
                            {move || {
                                let p = pages.get();
                                let n = p.len();
                                p.into_iter().enumerate().map(|(i, svg)| {
                                    let src = format!("data:image/svg+xml;charset=utf-8,{}", String::from(js_sys::encode_uri_component(&svg)));
                                    view! { <img class="page" src=src alt=format!("Aperçu, page {} sur {}", i + 1, n) /> }
                                }).collect_view()
                            }}
                            {move || (pages.with(|p| p.is_empty()) && apercu_erreur.get().is_none()).then(|| view! { <p class="doux">"Aperçu en préparation…"</p> })}
                        </div>
                    </aside>
                </div>
            }.into_any()
        }}
        {move || dialogue_emission.get().then(|| view! {
            <Modal titre=if est_devis.get_untracked() { "Valider le devis ?" } else { "Valider la facture ?" } alerte=true
                on_fermer=Callback::new(move |()| if !en_cours_emission.get_untracked() { dialogue_emission.set(false) })>
                <p>{if est_devis.get_untracked() {
                    "Il reçoit son numéro et ne pourra plus être modifié (une nouvelle version restera possible)."
                } else {
                    "Elle reçoit son numéro définitif et ne pourra plus jamais être modifiée."
                }}</p>
                <p class="aide">"Rien n'est envoyé au client à cette étape : vous choisirez ensuite de l'envoyer par e-mail ou de télécharger le PDF."</p>
                {move || erreur_emission.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
                <div class="dialogue-actions">
                    <button class="btn" disabled=move || en_cours_emission.get() on:click=move |_| dialogue_emission.set(false)>"Annuler"</button>
                    <button class="btn principal confirmer" disabled=move || en_cours_emission.get() on:click=confirmer_emission>
                        {move || if en_cours_emission.get() { "Validation et création du PDF…" } else { "Valider" }}
                    </button>
                </div>
            </Modal>
        })}
        {move || emis.get().map(|numero| {
            let id = doc.with_untracked(|d| d.id);
            let devis = est_devis.get_untracked();
            let fermer = Callback::new(move |()| emis.set(None));
            view! {
                <Modal titre=format!("{} {numero} validé{}", if devis { "Devis" } else { "Facture" }, if devis { "" } else { "e" }) on_fermer=fermer>
                    <p>"Que voulez-vous en faire ?"</p>
                    <div class="dialogue-actions">
                        <button class="btn" on:click=move |_| fermer.run(())>"Plus tard"</button>
                        <button class="btn" on:click=move |_| { telecharger_pdf(c, id); emis.set(None); }>"Télécharger le PDF"</button>
                        <button class="btn principal confirmer" on:click=move |_| { emis.set(None); dialogue_email.set(true); }>"Envoyer par e-mail"</button>
                    </div>
                    <p class="aide">"Plus tard : boutons « Télécharger le PDF » et « Envoyer par e-mail » en haut du document."</p>
                </Modal>
            }
        })}
        {move || dialogue_facturer.get().map(|id| view! {
            <DialogueFacturer id on_fermer=Callback::new(move |()| dialogue_facturer.set(None)) />
        })}
        {move || dialogue_choix_devis.get().then(|| {
            let client = doc.with_untracked(|d| d.client.as_ref().map(|c| c.nom.clone()).unwrap_or_default());
            view! {
                <DialogueChoixDevis client on_fermer=Callback::new(move |()| dialogue_choix_devis.set(false))
                    choisir=Callback::new(move |id: Uuid| { dialogue_choix_devis.set(false); dialogue_facturer.set(Some(id)); }) />
            }
        })}
        {move || dialogue_avoir.get().then(|| view! {
            <Modal titre="Créer un avoir ?" on_fermer=Callback::new(move |()| dialogue_avoir.set(false))>
                <p>"Le brouillon d'avoir reprend toutes les lignes de la facture (avoir total). "
                   "Pour un avoir partiel, retirez ou réduisez des lignes avant de le valider. La facture d'origine ne change pas."</p>
                <div class="dialogue-actions">
                    <button class="btn" on:click=move |_| dialogue_avoir.set(false)>"Annuler"</button>
                    <button class="btn principal confirmer" on:click=move |_| { dialogue_avoir.set(false); derive("creer_avoir") }>"Créer le brouillon d'avoir"</button>
                </div>
            </Modal>
        })}
        {move || dialogue_suppression.get().then(|| view! {
            <Modal titre="Supprimer ce brouillon ?" alerte=true on_fermer=Callback::new(move |()| dialogue_suppression.set(false))>
                <p>"Le brouillon n'a pas de numéro : sa suppression ne laisse aucun trou dans la numérotation."</p>
                <div class="dialogue-actions">
                    <button class="btn" data-autofocus on:click=move |_| dialogue_suppression.set(false)>"Annuler"</button>
                    <button class="btn danger confirmer" on:click=supprimer>"Supprimer"</button>
                </div>
            </Modal>
        })}
        {move || dialogue_nom_melange.get().then(|| view! {
            <Modal titre="Enregistrer comme Mélange" on_fermer=Callback::new(move |()| dialogue_nom_melange.set(false))>
                <p class="aide">"Mélange : modèle réutilisable de lignes et conditions."</p>
                <div class="champ">
                    <label for="nom-melange">"Nom du Mélange"</label>
                    <input id="nom-melange" data-autofocus prop:value=move || nom_melange.get() on:input=move |ev| nom_melange.set(valeur_evt(&ev)) />
                </div>
                <div class="dialogue-actions">
                    <button class="btn" on:click=move |_| dialogue_nom_melange.set(false)>"Annuler"</button>
                    <button class="btn principal confirmer" on:click=creer_melange>"Enregistrer"</button>
                </div>
            </Modal>
        })}
        {move || dialogue_email.get().then(|| view! {
            <crate::ecrans::envoi::DialogueEnvoi id=doc.with_untracked(|d| d.id) relance=false
                fermer=Callback::new(move |()| dialogue_email.set(false))
                fait=Callback::new(move |()| version_envoi.update(|v| *v += 1)) />
        })}
        {move || dialogue_encaisser.get().then(|| view! {
            <crate::ecrans::plateforme_doc::DialogueEncaisser
                id=doc.with_untracked(|d| d.id)
                numero=doc.with_untracked(|d| d.numero.clone().unwrap_or_default())
                particulier=doc.with_untracked(|d| d.client.as_ref().is_some_and(|c| !c.est_professionnel()))
                payer=Callback::new(move |()| statut(Statut::Payee))
                fermer=Callback::new(move |()| dialogue_encaisser.set(false))
                fait=Callback::new(move |()| { dialogue_encaisser.set(false); recharger(doc.with_untracked(|d| d.id)); }) />
        })}
        {move || dialogue_variables.get().map(|m| view! {
            <DialogueVariables melange=m appliquer=Callback::new(move |(m, v): (Melange, BTreeMap<String, Decimal>)| appliquer_avec(m, Some(v)))
                fermer=Callback::new(move |()| dialogue_variables.set(None)) />
        })}
        {move || dialogue_acceptation.get().then(|| view! {
            <DialogueAcceptation doc grille
                fermer=Callback::new(move |()| dialogue_acceptation.set(false))
                fait=Callback::new(move |id: Uuid| { dialogue_acceptation.set(false); recharger(id); }) />
        })}
        {move || dialogue_melange.get().then(|| view! { <ChoixMelange choisir=Callback::new(appliquer) fermer=Callback::new(move |()| dialogue_melange.set(false)) /> })}
    }
}

/// Enregistre le brouillon si besoin et renvoie l'identifiant du document.
async fn enregistrer_si_brouillon(
    doc: RwSignal<Document>,
    grille: Grille,
    l: Locaux,
) -> Result<Uuid, String> {
    if doc.with_untracked(|d| d.est_brouillon()) {
        Ok(enregistrer(doc, grille, l).await?.id)
    } else {
        Ok(doc.with_untracked(|d| d.id))
    }
}

#[component]
fn ActionsEditeur(
    doc: RwSignal<Document>,
    expire: Signal<bool>,
    valider: Callback<()>,
    exporter: Callback<()>,
    derive: Callback<&'static str>,
    facturer: Callback<()>,
    partir_devis: Callback<()>,
    avoir: Callback<()>,
    statut: Callback<Statut>,
    envoyer: Callback<()>,
    #[prop(into)] envoye: Signal<bool>,
    marquer_envoye: Callback<()>,
    encaisser: Callback<()>,
    melange: Callback<()>,
    enreg_melange: Callback<()>,
    supprimer: Callback<()>,
) -> impl IntoView {
    let (type_doc, st) = (
        Memo::new(move |_| doc.with(|d| d.type_document)),
        Memo::new(move |_| doc.with(|d| d.statut)),
    );
    let enregistre = Memo::new(move |_| doc.with(|d| !d.id.is_nil()));
    let btn = |libelle: &'static str, touche: &'static str, f: Callback<()>, principal: bool| {
        view! {
            <button class=if principal { "btn principal" } else { "btn" } on:click=move |_| f.run(())>
                {libelle}{(!touche.is_empty()).then(|| view! { " "<kbd>{touche}</kbd> })}
            </button>
        }
    };
    view! {
        {move || {
            let devis = type_doc.get() == TypeDocument::Devis;
            let mut v: Vec<AnyView> = vec![];
            match (devis, st.get()) {
                (_, Statut::Brouillon) => {
                    v.push(btn("Valider", "Ctrl+Entrée", valider, true).into_any());
                    if type_doc.get() == TypeDocument::Facture {
                        v.push(btn("Partir d'un devis…", "", partir_devis, false).into_any());
                    }
                    v.push(btn("Appliquer un Mélange", "", melange, false).into_any());
                    v.push(btn("Enregistrer comme Mélange", "", enreg_melange, false).into_any());
                    v.push(btn("Dupliquer", "Ctrl+D", Callback::new(move |()| derive.run("dupliquer")), false).into_any());
                    if enregistre.get() {
                        v.push(btn("Supprimer le brouillon", "", supprimer, false).into_any());
                    }
                }
                (true, Statut::Envoye) if !expire.get() && !envoye.get() => {
                    // À envoyer : l'envoi est l'étape suivante.
                    v.push(btn("Envoyer par e-mail", "Ctrl+Maj+M", envoyer, true).into_any());
                    v.push(btn("Marquer comme envoyé", "", marquer_envoye, false).into_any());
                    v.push(btn("Télécharger le PDF", "Ctrl+E", exporter, false).into_any());
                    v.push(btn("Marquer accepté", "", Callback::new(move |()| statut.run(Statut::Accepte)), false).into_any());
                    v.push(btn("Marquer refusé", "", Callback::new(move |()| statut.run(Statut::Refuse)), false).into_any());
                    v.push(btn("Nouvelle version", "", Callback::new(move |()| derive.run("nouvelle_version")), false).into_any());
                    v.push(btn("Dupliquer", "Ctrl+D", Callback::new(move |()| derive.run("dupliquer")), false).into_any());
                }
                (true, Statut::Envoye) if !expire.get() => {
                    // Envoyé : on attend la réponse du client.
                    v.push(btn("Marquer accepté", "", Callback::new(move |()| statut.run(Statut::Accepte)), true).into_any());
                    v.push(btn("Marquer refusé", "", Callback::new(move |()| statut.run(Statut::Refuse)), false).into_any());
                    v.push(btn("Envoyer par e-mail", "Ctrl+Maj+M", envoyer, false).into_any());
                    v.push(btn("Télécharger le PDF", "Ctrl+E", exporter, false).into_any());
                    v.push(btn("Nouvelle version", "", Callback::new(move |()| derive.run("nouvelle_version")), false).into_any());
                    v.push(btn("Dupliquer", "Ctrl+D", Callback::new(move |()| derive.run("dupliquer")), false).into_any());
                }
                (true, Statut::Accepte) => {
                    v.push(btn("Facturer…", "", facturer, true).into_any());
                    v.push(btn("Créer un avenant", "", Callback::new(move |()| derive.run("creer_avenant")), false).into_any());
                    v.push(btn("Envoyer par e-mail", "Ctrl+Maj+M", envoyer, false).into_any());
                    v.push(btn("Télécharger le PDF", "Ctrl+E", exporter, false).into_any());
                    v.push(btn("Dupliquer", "Ctrl+D", Callback::new(move |()| derive.run("dupliquer")), false).into_any());
                }
                (true, _) => {
                    v.push(btn("Télécharger le PDF", "Ctrl+E", exporter, true).into_any());
                    v.push(btn("Nouvelle version", "", Callback::new(move |()| derive.run("nouvelle_version")), false).into_any());
                    v.push(btn("Dupliquer", "Ctrl+D", Callback::new(move |()| derive.run("dupliquer")), false).into_any());
                }
                (false, Statut::Validee | Statut::Payee) if type_doc.get() == TypeDocument::Facture => {
                    let particulier = doc.with(|d| d.client.as_ref().is_some_and(|c| !c.est_professionnel()));
                    if st.get() == Statut::Validee || !particulier {
                        v.push(btn(if particulier { "Marquer payée…" } else { "Encaisser…" }, "", encaisser, false).into_any());
                    }
                    v.push(btn("Télécharger le PDF", "Ctrl+E", exporter, true).into_any());
                    v.push(btn("Créer un avoir…", "", avoir, false).into_any());
                    v.push(btn("Envoyer par e-mail", "Ctrl+Maj+M", envoyer, false).into_any());
                    v.push(btn("Dupliquer", "Ctrl+D", Callback::new(move |()| derive.run("dupliquer")), false).into_any());
                }
                (false, _) => {
                    v.push(btn("Télécharger le PDF", "Ctrl+E", exporter, true).into_any());
                    v.push(btn("Envoyer par e-mail", "Ctrl+Maj+M", envoyer, false).into_any());
                    v.push(btn("Dupliquer", "Ctrl+D", Callback::new(move |()| derive.run("dupliquer")), false).into_any());
                }
            }
            v
        }}
    }
}

/// Choix du devis dont part une nouvelle facture : recherche par client ou numéro. Seul un devis
/// accepté se facture ; un devis envoyé s'ouvre pour être marqué accepté.
#[component]
fn DialogueChoixDevis(
    client: String,
    on_fermer: Callback<()>,
    choisir: Callback<Uuid>,
) -> impl IntoView {
    let c = ctx();
    let recherche = RwSignal::new(client);
    let devis = RwSignal::new(None::<Vec<ristreo_domaine::ResumeDocument>>);
    let erreur = RwSignal::new(None::<String>);
    let charger = move || {
        let filtre = ristreo_domaine::FiltreDocuments {
            type_document: Some(TypeDocument::Devis),
            client_id: None,
            recherche: Some(recherche.get_untracked()).filter(|r| !r.trim().is_empty()),
        };
        leptos::task::spawn_local(async move {
            match appeler::<Vec<ristreo_domaine::ResumeDocument>>(
                "documents",
                serde_json::json!({ "filtre": filtre }),
            )
            .await
            {
                Ok(l) => {
                    let l = l
                        .into_iter()
                        .filter(|d| matches!(d.statut, Statut::Accepte | Statut::Envoye))
                        .collect();
                    let _ = devis.try_set(Some(l));
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    charger();
    let differe = anti_rebond(150, charger);
    view! {
        <Modal titre="Partir d'un devis" on_fermer>
            <p class="aide">"Une nouvelle facture est créée à partir du devis choisi : totale, acompte, situation ou solde."</p>
            <div class="champ">
                <label for="choix-devis-recherche">"Client ou n° de devis"</label>
                <input id="choix-devis-recherche" type="search" data-autofocus prop:value=move || recherche.get()
                    on:input=move |ev| { recherche.set(valeur_evt(&ev)); differe(); } />
            </div>
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            {move || devis.get().map(|l| if l.is_empty() {
                view! { <p class="doux">"Aucun devis envoyé ou accepté ne correspond."</p> }.into_any()
            } else {
                view! {
                    <ul class="choix-devis">
                        {l.into_iter().map(|d| {
                            let id = d.id;
                            let accepte = d.statut == Statut::Accepte;
                            view! {
                                <li>
                                    <span>
                                        <strong>{d.numero.clone().unwrap_or_default()}</strong>" · "
                                        {d.client_nom.clone().unwrap_or_default()}" · "{date_fr(d.date_emission)}" · "{euros(d.total_ttc)}" TTC"
                                        {(!accepte).then(|| view! { <span class="doux">" · pas encore accepté"</span> })}
                                    </span>
                                    {if accepte {
                                        view! { <button class="btn petit principal" on:click=move |_| choisir.run(id)>"Facturer ce devis"</button> }.into_any()
                                    } else {
                                        view! { <button class="btn petit" title="Ouvrir le devis pour le marquer accepté" on:click=move |_| {
                                            on_fermer.run(());
                                            c.aller(Route::Editeur(Source::Id(id)));
                                        }>"Ouvrir le devis"</button> }.into_any()
                                    }}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| on_fermer.run(())>"Annuler"</button>
            </div>
        </Modal>
    }
}

/// Choix de facturation d'un devis accepté : totale, acompte, situation ou solde (FACTURE §7).
#[component]
fn DialogueFacturer(id: Uuid, on_fermer: Callback<()>) -> impl IntoView {
    let c = ctx();
    let liees = RwSignal::new(None::<Vec<ristreo_domaine::FactureLiee>>);
    let choix = RwSignal::new("acompte".to_string());
    let valeur = RwSignal::new("30".to_string());
    let en_euros = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    let occupe = RwSignal::new(false);
    leptos::task::spawn_local(async move {
        match appeler::<Vec<ristreo_domaine::FactureLiee>>(
            "factures_liees",
            serde_json::json!({"id": id}),
        )
        .await
        {
            Ok(l) => {
                if !l.is_empty() {
                    choix.set("solde".into());
                }
                liees.set(Some(l));
            }
            Err(m) => erreur.set(Some(m)),
        }
    });
    let confirmer = move |_| {
        let ch = choix.get_untracked();
        let nombre = decimal(&valeur.get_untracked());
        let demande = match (ch.as_str(), nombre) {
            ("totale", _) => serde_json::Value::Null,
            ("solde", _) => serde_json::json!("solde"),
            ("acompte", Some(n)) if en_euros.get_untracked() => {
                serde_json::json!({"acompte": {"montant": n}})
            }
            ("acompte", Some(n)) => serde_json::json!({"acompte": {"pourcentage": n}}),
            ("situation", Some(n)) => serde_json::json!({"situation": n}),
            _ => {
                erreur.set(Some("Saisissez un nombre (ex. 30 ou 30,5).".into()));
                return;
            }
        };
        occupe.set(true);
        leptos::task::spawn_local(async move {
            let r = if demande.is_null() {
                appeler::<Document>("facturer_devis", serde_json::json!({"id": id})).await
            } else {
                appeler::<Document>(
                    "facturer",
                    serde_json::json!({"id": id, "demande": demande}),
                )
                .await
            };
            match r {
                Ok(f) => {
                    on_fermer.run(());
                    c.toast("Facture créée (brouillon sans numéro).");
                    c.aller(Route::Editeur(Source::Id(f.id)));
                }
                Err(m) => erreur.set(Some(m)),
            }
            occupe.set(false);
        });
    };
    let options = move || {
        let deja = liees.with(|l| l.as_ref().is_some_and(|l| !l.is_empty()));
        let mut v = vec![];
        if !deja {
            v.push(("totale", "Facture totale", "Tout le devis en une facture."));
        }
        v.push((
            "acompte",
            "Acompte",
            "Une part du devis, avant l'exécution ; déduite au solde.",
        ));
        v.push((
            "situation",
            "Situation",
            "Selon l'avancement cumulé des travaux (en %).",
        ));
        if deja {
            v.push((
                "solde",
                "Solde",
                "Le reste du devis, factures précédentes déduites.",
            ));
        }
        v
    };
    view! {
        <Modal titre="Facturer ce devis" on_fermer>
            {move || liees.get().filter(|l| !l.is_empty()).map(|l| view! {
                <p class="aide">"Déjà facturé : "
                    {l.iter().map(|f| format!("{} ({})", f.reference.numero, euros(f.reference.total_ttc))).collect::<Vec<_>>().join(", ")}
                </p>
            })}
            <fieldset class="choix-radio-groupe" aria-describedby="facturer-aide">
                <legend>"Type de facture"</legend>
                <div class="choix-radio">
                    {move || options().into_iter().map(|(v, l, aide)| view! {
                        <label title=aide>
                            <input type="radio" name="facturer" value=v prop:checked=move || choix.get() == v
                                on:change=move |_| choix.set(v.to_string()) />
                            {l}
                        </label>
                    }).collect_view()}
                </div>
            </fieldset>
            <p class="aide" id="facturer-aide">{move || {
                let ch = choix.get();
                options().into_iter().find(|o| o.0 == ch).map(|o| o.2)
            }}</p>
            {move || matches!(choix.get().as_str(), "acompte" | "situation").then(|| view! {
                <div class="champ">
                    <label for="facturer-valeur">{move || if choix.get() == "situation" {
                        "Avancement cumulé (%)"
                    } else if en_euros.get() { "Montant TTC (€)" } else { "Part du devis (%)" }}</label>
                    <input id="facturer-valeur" data-autofocus inputmode="decimal" prop:value=move || valeur.get()
                        on:input=move |ev| valeur.set(valeur_evt(&ev)) />
                </div>
                {move || (choix.get() == "acompte").then(|| view! {
                    <label><input type="checkbox" prop:checked=move || en_euros.get()
                        on:change=move |_| { en_euros.update(|b| *b = !*b); valeur.set(String::new()) } />" Saisir un montant en euros"</label>
                })}
            })}
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| on_fermer.run(())>"Annuler"</button>
                <button class="btn principal confirmer" disabled=move || occupe.get() on:click=confirmer>"Créer la facture"</button>
            </div>
        </Modal>
    }
}

/// Remise globale et totaux.
#[component]
fn Sous(
    locaux: Locaux,
    doc: RwSignal<Document>,
    grille: Grille,
    #[prop(into)] franchise: Signal<bool>,
) -> impl IntoView {
    let c = ctx();
    let modif = use_context::<Modif>();
    let ro = use_context::<LectureSeule>();
    let notifier = move || {
        if let Some(m) = modif {
            m.0.update(|n| *n += 1);
        }
    };
    let totaux = Memo::new(move |_| {
        let lignes = grille.lignes_suivies();
        let remise = locaux.remise(true);
        let e = c.entreprise.get().unwrap_or_default();
        let sans = doc.with(|d| sans_tva(&e, d));
        calculer_totaux(&lignes, remise.as_ref(), sans)
    });
    // Sous-total des lignes optionnelles, calculé par le domaine et affiché à part.
    let options = Memo::new(move |_| {
        let lignes: Vec<_> = grille
            .lignes_suivies()
            .into_iter()
            .filter(|l| l.optionnelle)
            .collect();
        let e = c.entreprise.get().unwrap_or_default();
        let sans = doc.with(|d| sans_tva(&e, d));
        (!lignes.is_empty()).then(|| calculer_totaux(&lignes, None, sans))
    });
    let particulier =
        Memo::new(move |_| doc.with(|d| d.client.as_ref().is_some_and(|c| !c.est_professionnel())));
    let lecture = move || ro.is_some_and(|r| r.0.get());
    let _ = franchise;
    view! {
        <div class="sous-grille">
            <div class="remise">
                <label for="ed-remise">"Remise globale"</label>
                <div class="outils">
                    <input id="ed-remise" class="num" inputmode="decimal" readonly=lecture prop:value=move || locaux.remise_val.get()
                        on:input=move |ev| { locaux.remise_val.set(valeur_evt(&ev)); notifier(); } />
                    <select aria-label="Type de remise globale" disabled=lecture
                        on:change=move |ev| { locaux.remise_type.set(valeur_evt(&ev)); notifier(); }>
                        <option value="pct" selected=move || locaux.remise_type.get() == "pct">"%"</option>
                        <option value="montant" selected=move || locaux.remise_type.get() == "montant">"€"</option>
                    </select>
                </div>
            </div>
            <dl class="totaux">
                <div><dt>"Total HT"</dt><dd class="num">{move || euros(totaux.with(|t| t.total_ht))}</dd></div>
                {move || totaux.with(|t| t.par_taux.iter().filter(|x| x.taux_tva.is_some()).map(|x| view! {
                    <div><dt>{format!("TVA {}", libelle_taux(x.taux_tva))}</dt><dd class="num">{euros(x.tva)}</dd></div>
                }).collect_view())}
                <div class:ttc-fort=move || particulier.get()><dt>"Total TTC"</dt><dd class="num">{move || euros(totaux.with(|t| t.total_ttc))}</dd></div>
                {move || options.with(|o| o.as_ref().map(|o| view! {
                    <div class="options-hors-total"><dt>"Options (hors total, HT)"</dt><dd class="num">{euros(o.total_ht)}</dd></div>
                }))}
            </dl>
        </div>
    }
}

#[component]
fn Conditions(doc: RwSignal<Document>, locaux: Locaux, est_devis: Memo<bool>) -> impl IntoView {
    let c = ctx();
    let modif = use_context::<Modif>();
    let ro = use_context::<LectureSeule>();
    let notifier = move || {
        if let Some(m) = modif {
            m.0.update(|n| *n += 1);
        }
    };
    let lecture = move || ro.is_some_and(|r| r.0.get());
    let hors_etab = Memo::new(move |_| doc.with(|d| d.hors_etablissement));
    let batiment = Memo::new(move |_| {
        c.entreprise
            .with(|e| e.as_ref().is_some_and(|e| e.activite_batiment))
    });
    let pct_sans_qualif = Memo::new(move |_| {
        !locaux.acompte_pct.get().trim().is_empty() && locaux.acompte_qual.get().is_empty()
    });
    view! {
        {move || if est_devis.get() {
            view! {
                <div class="rangee">
                    <Champ label="Délai d'exécution" etat=doc aide="Quand la prestation aura lieu. Ex. : « Le 14/06/2027 », « Sous 15 jours »"
                        lire=|d: &Document| d.delai_execution.clone().unwrap_or_default()
                        ecrire=|d: &mut Document, v: String| d.delai_execution = vide_en_none(v) />
                    <Champ label="Conditions de paiement" etat=doc aide="Quand et comment payer. Ex. : « Solde le jour de la prestation, par virement »"
                        lire=|d: &Document| d.conditions_paiement.clone().unwrap_or_default()
                        ecrire=|d: &mut Document, v: String| d.conditions_paiement = vide_en_none(v) />
                    <Champ label="Prix du devis (€, vide = gratuit)" etat=doc
                        lire=|d: &Document| saisie_opt(d.prix_devis)
                        ecrire=|d: &mut Document, v: String| d.prix_devis = decimal(&v) />
                </div>
                <fieldset>
                    <legend>"Acompte"</legend>
                    <div class="rangee">
                        <div class="champ">
                            <label for="ed-acompte">"Pourcentage"</label>
                            <input id="ed-acompte" class="num" inputmode="decimal" readonly=lecture prop:value=move || locaux.acompte_pct.get()
                                on:input=move |ev| { locaux.acompte_pct.set(valeur_evt(&ev)); notifier(); } />
                        </div>
                        <fieldset class="choix-radio" aria-describedby="ed-acompte-aide">
                            <legend class="sr-only">"Acompte ou arrhes"</legend>
                            <label><input type="radio" name="qualif" disabled=lecture prop:checked=move || locaux.acompte_qual.get() == "acompte"
                                on:change=move |_| { locaux.acompte_qual.set("acompte".into()); notifier(); } />"Acompte"</label>
                            <label><input type="radio" name="qualif" disabled=lecture prop:checked=move || locaux.acompte_qual.get() == "arrhes"
                                on:change=move |_| { locaux.acompte_qual.set("arrhes".into()); notifier(); } />"Arrhes"</label>
                        </fieldset>
                    </div>
                    <p id="ed-acompte-aide" class="aide">
                        "Acompte : le client s'engage, vous aussi. Arrhes : chacun peut renoncer en perdant ou en rendant le double."
                    </p>
                    {move || pct_sans_qualif.get().then(|| view! { <p class="erreur-champ" role="alert">"Choisissez Acompte ou Arrhes : l'acompte n'est pas enregistré sans ce choix."</p> })}
                </fieldset>
                <Case label="Signé hors de vos locaux (domicile du client…)" etat=doc
                    lire=|d: &Document| d.hors_etablissement ecrire=|d: &mut Document, v: bool| d.hors_etablissement = v />
                {move || hors_etab.get().then(|| view! {
                    <Case label="Travaux urgents demandés par le client" etat=doc
                        lire=|d: &Document| d.travaux_urgents ecrire=|d: &mut Document, v: bool| d.travaux_urgents = v />
                    {batiment.get().then(|| view! {
                        <Champ label="Déchets (gestion et évacuation)" etat=doc
                            lire=|d: &Document| d.dechets.clone().unwrap_or_default()
                            ecrire=|d: &mut Document, v: String| d.dechets = vide_en_none(v) />
                    })}
                })}
            }.into_any()
        } else {
            view! {
                <div class="rangee">
                    <Champ label="Date de l'opération" etat=doc type_="date"
                        lire=|d: &Document| date_opt(d.date_operation)
                        ecrire=|d: &mut Document, v: String| d.date_operation = parse_date(&v) />
                    <Champ label="Bon de commande" etat=doc
                        lire=|d: &Document| d.bon_commande.clone().unwrap_or_default()
                        ecrire=|d: &mut Document, v: String| d.bon_commande = vide_en_none(v) />
                    <Champ label="Délai de paiement (jours)" etat=doc type_="number"
                        lire=|d: &Document| d.delai_paiement_jours.to_string()
                        ecrire=|d: &mut Document, v: String| d.delai_paiement_jours = v.trim().parse().unwrap_or(0) />
                    <Champ label="Escompte (vide = néant)" etat=doc
                        lire=|d: &Document| d.escompte.clone().unwrap_or_default()
                        ecrire=|d: &mut Document, v: String| d.escompte = vide_en_none(v) />
                </div>
                <Case label="Paiement à la fin du mois" etat=doc
                    lire=|d: &Document| d.fin_de_mois ecrire=|d: &mut Document, v: bool| d.fin_de_mois = v />
                <Choix label="Motif d'absence de TVA" etat=doc options=motifs()
                    lire=|d: &Document| d.motif_tva.map(|m| m.cle().to_string()).unwrap_or_default()
                    ecrire=|d: &mut Document, v: String| d.motif_tva = motif_depuis(&v) />
            }.into_any()
        }}
        <div class="rangee">
            <Champ label="Adresse de livraison ou lieu des travaux" etat=doc
                lire=|d: &Document| d.adresse_livraison.as_ref().map(|a| a.ligne.clone()).unwrap_or_default()
                ecrire=|d: &mut Document, v: String| adresse_doc(d).ligne = v />
            <Champ label="Code postal (livraison)" etat=doc
                lire=|d: &Document| d.adresse_livraison.as_ref().map(|a| a.code_postal.clone()).unwrap_or_default()
                ecrire=|d: &mut Document, v: String| adresse_doc(d).code_postal = v />
            <Champ label="Ville (livraison)" etat=doc
                lire=|d: &Document| d.adresse_livraison.as_ref().map(|a| a.ville.clone()).unwrap_or_default()
                ecrire=|d: &mut Document, v: String| adresse_doc(d).ville = v />
        </div>
        <Champ label="Conditions" etat=doc multiligne=true
            lire=|d: &Document| d.conditions.clone().unwrap_or_default()
            ecrire=|d: &mut Document, v: String| d.conditions = vide_en_none(v) />
    }
}

fn adresse_doc(d: &mut Document) -> &mut Adresse {
    d.adresse_livraison.get_or_insert_with(|| Adresse {
        pays: "FR".into(),
        ..Adresse::default()
    })
}

/// Panneau latéral : fiche client complète, posée sur le document avec « Utiliser ce client ».
#[component]
fn PanneauClient(
    client: RwSignal<Client>,
    fermer: Callback<()>,
    utiliser: Callback<Client>,
) -> impl IntoView {
    let c = ctx();
    provide_context(Modif(RwSignal::new(0)));
    let erreur = RwSignal::new(None::<String>);
    let valider = move |_| {
        let cl = client.get_untracked();
        leptos::task::spawn_local(async move {
            match appeler::<Client>("enregistrer_client", serde_json::json!({"client": cl})).await {
                Ok(s) => utiliser.run(s),
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    let _ = c;
    focus_id("client-nom".into());
    view! {
        <div class="panneau" role="dialog" aria-label="Nouveau client"
            on:keydown=move |ev| {
                if ev.key() == "Escape" { ev.stop_propagation(); ev.prevent_default(); fermer.run(()); }
                else if ev.key() == "Enter" && crate::util::mod_actif(&ev) { ev.prevent_default(); ev.stop_propagation(); valider(()); }
            }>
            <h2>"Nouveau client"</h2>
            <FicheClient client erreur_nom=Signal::derive(move || erreur.get()) />
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                <button class="btn principal" on:click=move |_| valider(())>"Utiliser ce client "<kbd>"Ctrl+Entrée"</kbd></button>
            </div>
        </div>
    }
}

#[component]
fn ChoixMelange(choisir: Callback<Melange>, fermer: Callback<()>) -> impl IntoView {
    let liste = RwSignal::new(None::<Vec<Melange>>);
    let filtre = RwSignal::new(String::new());
    leptos::task::spawn_local(async move {
        let l = appeler::<Vec<Melange>>("melanges", serde_json::json!({}))
            .await
            .unwrap_or_default();
        let _ = liste.try_set(Some(l));
    });
    view! {
        <Modal titre="Appliquer un Mélange" on_fermer=fermer>
            <p class="aide">"Appliquer un Mélange copie son contenu dans le document. Modifier le document ne change pas le Mélange."</p>
            <input type="search" data-autofocus aria-label="Filtrer les Mélanges" placeholder="Filtrer…"
                prop:value=move || filtre.get() on:input=move |ev| filtre.set(valeur_evt(&ev)) />
            <ul class="liste-lat">
                {move || {
                    let q = norm(&filtre.get());
                    match liste.get() {
                        None => view! { <li class="doux">"Chargement…"</li> }.into_any(),
                        Some(l) if l.is_empty() => view! { <li class="doux">"Aucun Mélange. Créez-en un dans l'écran Mélanges."</li> }.into_any(),
                        Some(l) => l.into_iter().filter(|m| norm(&m.nom).contains(&q)).map(|m| {
                            let m2 = m.clone();
                            view! { <li><button on:click=move |_| choisir.run(m2.clone())>
                                <span>{m.nom.clone()}</span><span class="doux">{format!("{} lignes", m.lignes.len())}</span></button></li> }
                        }).collect_view().into_any(),
                    }
                }}
            </ul>
            <div class="dialogue-actions"><button class="btn" on:click=move |_| fermer.run(())>"Fermer"</button></div>
        </Modal>
    }
}

/// Valeurs des variables d'un Mélange avant son application ; les formules sont évaluées par le domaine.
#[component]
fn DialogueVariables(
    melange: Melange,
    appliquer: Callback<(Melange, BTreeMap<String, Decimal>)>,
    fermer: Callback<()>,
) -> impl IntoView {
    let champs: Vec<(String, String, Option<String>, RwSignal<String>)> = melange
        .variables
        .iter()
        .map(|v| {
            (
                v.nom.clone(),
                v.libelle.clone(),
                v.unite.clone(),
                RwSignal::new(saisie_opt(v.defaut)),
            )
        })
        .collect();
    let erreur = RwSignal::new(None::<String>);
    let champs2 = champs.clone();
    let m2 = melange.clone();
    let confirmer = move |_| {
        let mut valeurs = BTreeMap::new();
        for (nom, libelle, _, v) in &champs2 {
            match decimal(&v.get_untracked()) {
                Some(d) => {
                    valeurs.insert(nom.clone(), d);
                }
                None => {
                    erreur.set(Some(format!(
                        "Saisissez un nombre pour « {libelle} » (ex. 12,5)."
                    )));
                    focus_id(format!("var-{nom}"));
                    return;
                }
            }
        }
        appliquer.run((m2.clone(), valeurs));
    };
    view! {
        <Modal titre=format!("Appliquer « {} »", melange.nom) on_fermer=fermer>
            <p>"Renseignez les valeurs : les quantités des lignes à formule sont calculées avec."</p>
            {champs.into_iter().enumerate().map(|(i, (nom, libelle, unite, v))| {
                let id = format!("var-{nom}");
                view! {
                    <div class="champ">
                        <label for=id.clone()>{libelle}{unite.map(|u| format!(" ({u})"))}</label>
                        <input id=id class="num" inputmode="decimal" data-autofocus=(i == 0).then_some("")
                            prop:value=move || v.get()
                            on:input=move |e| { v.set(valeur_evt(&e)); erreur.set(None); } />
                    </div>
                }
            }).collect_view()}
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                <button class="btn principal confirmer" on:click=confirmer>"Appliquer"</button>
            </div>
        </Modal>
    }
}

/// Acceptation d'un devis qui a des options : le client retient celles qu'il veut.
#[component]
fn DialogueAcceptation(
    doc: RwSignal<Document>,
    grille: Grille,
    fermer: Callback<()>,
    fait: Callback<Uuid>,
) -> impl IntoView {
    let lignes = grille.lignes();
    let options: Vec<(usize, String, Decimal, RwSignal<bool>)> = lignes
        .iter()
        .enumerate()
        .filter(|(_, l)| l.optionnelle)
        .map(|(i, l)| {
            (
                i,
                l.designation.clone(),
                l.montant_ht(),
                RwSignal::new(false),
            )
        })
        .collect();
    let choix = options.clone();
    let erreur = RwSignal::new(None::<String>);
    let occupe = RwSignal::new(false);
    let confirmer = move |_| {
        let id = doc.with_untracked(|d| d.id);
        let retenues: Vec<usize> = choix
            .iter()
            .filter(|(_, _, _, c)| c.get_untracked())
            .map(|(i, ..)| *i)
            .collect();
        occupe.set(true);
        leptos::task::spawn_local(async move {
            match appeler::<()>(
                "accepter_devis",
                serde_json::json!({"id": id, "options": retenues}),
            )
            .await
            {
                Ok(()) => fait.run(id),
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                    let _ = occupe.try_set(false);
                }
            }
        });
    };
    let total = {
        let o = options.clone();
        move || {
            o.iter()
                .filter(|(_, _, _, c)| c.get())
                .map(|(_, _, m, _)| *m)
                .sum::<Decimal>()
        }
    };
    view! {
        <Modal titre="Accepter le devis" on_fermer=fermer>
            <fieldset class="choix-options">
                <legend>"Options retenues par le client"</legend>
                {options.into_iter().map(|(i, des, montant, coche)| view! {
                    <label class="inline">
                        <input type="checkbox" data-autofocus=(i == options_premiere(&lignes)).then_some("")
                            prop:checked=move || coche.get()
                            on:change=move |e| coche.set(e.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()).is_some_and(|x| x.checked())) />
                        <span>{des}" · "{euros(montant)}" HT"</span>
                    </label>
                }).collect_view()}
            </fieldset>
            <p class="doux" aria-live="polite">{move || format!("Options retenues : {} HT, ajoutées au total accepté.", euros(total()))}</p>
            <p class="doux">"Le choix est figé à l'acceptation. Pour le modifier, créez un avenant."</p>
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                <button class="btn principal confirmer" disabled=move || occupe.get() on:click=confirmer>"Accepter le devis"</button>
            </div>
        </Modal>
    }
}

fn options_premiere(lignes: &[ristreo_domaine::Ligne]) -> usize {
    lignes.iter().position(|l| l.optionnelle).unwrap_or(0)
}

/// Devis accepté : options retenues par le client.
#[component]
fn OptionsRetenues(doc: RwSignal<Document>, grille: Grille) -> impl IntoView {
    view! {
        {move || {
            let lignes = grille.lignes_suivies();
            let (statut, retenues) = doc.with(|d| (d.statut, d.options_retenues.clone()));
            let a_options = lignes.iter().any(|l| l.optionnelle);
            (statut == Statut::Accepte && a_options).then(|| {
                let noms: Vec<String> = lignes.iter().enumerate()
                    .filter(|(i, l)| l.optionnelle && retenues.contains(i))
                    .map(|(_, l)| l.designation.clone()).collect();
                view! {
                    <p class="bandeau-info" role="note">
                        {if noms.is_empty() { "Aucune option retenue.".to_string() } else { format!("Options retenues : {}.", noms.join(", ")) }}
                    </p>
                }
            })
        }}
    }
}
