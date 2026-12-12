//! État partagé de l'application : navigation, indicateur d'enregistrement, toasts, préférences.

use std::future::Future;

use chrono::NaiveDate;
use leptos::prelude::*;
use ristreo_domaine::{Client, Entreprise, Regle, Statut, TypeDocument};
use uuid::Uuid;

use crate::util::{anti_rebond, dans, pref_ecrire, pref_lire};

#[derive(Clone, Debug)]
pub enum Source {
    Id(Uuid),
    Nouveau(TypeDocument, Option<Box<Client>>),
}

#[derive(Clone, Debug)]
pub enum Route {
    Assistant,
    Documents,
    Editeur(Source),
    /// `Some(None)` : fiche vierge ; `Some(Some(c))` : ouvrir ce client.
    Clients(Option<Option<Client>>),
    Carte,
    Melanges,
    /// Écran Règles ; `Some((clé, date))` ouvre le dialogue d'ajout d'une valeur datée.
    Regles(Option<(String, NaiveDate)>),
    Parametres(Section),
    Relances,
    Recues,
    Ereporting,
}

/// Sections de la page Paramètres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Interface,
    Entreprise,
    Messagerie,
    Plateforme,
    Sauvegarde,
    MisesAJour,
}

/// Ordre des entrées de la barre latérale (Ctrl+1 à Ctrl+9) : ce qui est « à traiter », puis ce
/// qu'on prépare, puis l'administratif.
/// Entrée de la barre latérale : nom, écran, chiffre du raccourci Ctrl.
pub type EntreeNav = (&'static str, Route, &'static str);

pub fn entrees_navigation() -> Vec<EntreeNav> {
    vec![
        ("Documents", Route::Documents, "1"),
        ("Relances", Route::Relances, "2"),
        ("Factures reçues", Route::Recues, "3"),
        ("Clients", Route::Clients(None), "4"),
        ("Carte", Route::Carte, "5"),
        ("Mélanges", Route::Melanges, "6"),
        ("E-reporting", Route::Ereporting, "7"),
        ("Règles", Route::Regles(None), "8"),
        ("Paramètres", Route::Parametres(Section::Entreprise), "9"),
    ]
}

/// Barre latérale (J7) : écrans essentiels en haut, les autres dans « Plus… ». Les entrées
/// conditionnelles vont en bas du bloc du haut, pour ne pas faire bouger les autres.
/// Les numéros Ctrl+1 à Ctrl+9 restent ceux de `entrees_navigation`.
pub fn groupes_navigation(echues: bool, ereporting: bool) -> (Vec<EntreeNav>, Vec<EntreeNav>) {
    let haut_si = |r: &Route| match r {
        Route::Documents | Route::Clients(_) | Route::Carte | Route::Recues => true,
        Route::Relances => echues,
        Route::Ereporting => ereporting,
        _ => false,
    };
    let rang = |r: &Route| match r {
        Route::Documents => 0,
        Route::Clients(_) => 1,
        Route::Carte => 2,
        Route::Recues => 3,
        Route::Relances => 4,
        Route::Ereporting => 5,
        _ => 6,
    };
    let (mut haut, plus): (Vec<_>, Vec<_>) = entrees_navigation()
        .into_iter()
        .partition(|e| haut_si(&e.1));
    haut.sort_by_key(|e| rang(&e.1));
    (haut, plus)
}

pub fn meme_ecran(a: &Route, b: &Route) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// Action demandée à l'éditeur (palette, raccourcis).
#[derive(Clone, Debug)]
pub enum Commande {
    Valider,
    Exporter,
    Dupliquer,
    AppliquerMelange(Uuid),
    EnregistrerMelange,
    SupprimerBrouillon,
    Accepter,
    Refuser,
    /// Devis validé remis en main propre ou par un autre moyen.
    MarquerEnvoye,
    Payee,
    NouvelleVersion,
    Facturer,
    Avoir,
    Avenant,
    BasculerApercu,
    /// Écran Clients.
    ExporterClients,
    ImporterClients,
    /// Dialogue d'envoi par e-mail du document émis ouvert.
    EnvoyerEmail,
    /// Encaissement (ou « Marquer payée » pour un particulier) de la facture ouverte.
    Encaisser,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Indicateur {
    Rien,
    EnCours,
    Ok,
    Echec(String),
}

/// Ce que la palette doit savoir de l'éditeur ouvert.
#[derive(Clone, Debug, PartialEq)]
pub struct InfoEditeur {
    pub type_document: TypeDocument,
    pub statut: Statut,
    pub enregistre: bool,
    /// Le client n'est pas un professionnel : « Marquer payée » au lieu d'« Encaisser ».
    pub particulier: bool,
    /// Devis validé : au moins un envoi noté au journal.
    pub envoye: bool,
    /// Devis dont la date de validité est dépassée.
    pub expire: bool,
}

#[derive(Clone)]
pub struct Toast {
    pub id: u64,
    pub texte: String,
    pub action: Option<(String, Callback<()>)>,
}

#[derive(Clone, Copy)]
pub struct Ctx {
    pub route: RwSignal<Route>,
    pub indicateur: RwSignal<Indicateur>,
    /// Incrémenté pour forcer l'enregistrement immédiat de l'écran courant.
    pub flush: RwSignal<u64>,
    pub reessai: RwSignal<u64>,
    pub toasts: RwSignal<Vec<Toast>>,
    pub toasts_pause: RwSignal<bool>,
    pub prochain_toast: RwSignal<u64>,
    pub palette: RwSignal<bool>,
    pub aide: RwSignal<bool>,
    pub replie: RwSignal<bool>,
    pub entreprise: RwSignal<Option<Entreprise>>,
    pub aujourdhui: RwSignal<NaiveDate>,
    pub regles: RwSignal<Vec<Regle>>,
    pub editeur: RwSignal<Option<InfoEditeur>>,
    pub commande: RwSignal<Option<(u64, Commande)>>,
    /// Client dont la fiche est ouverte (Ctrl+N crée alors un devis pour lui).
    pub client_fiche: RwSignal<Option<Client>>,
    pub theme: RwSignal<String>,
    pub taille: RwSignal<String>,
    pub densite: RwSignal<String>,
    pub animations: RwSignal<String>,
    /// Couleur d'accent `#RRGGBB` choisie ; vide : couleur de la marque.
    pub accent: RwSignal<String>,
    /// Réglage de la plateforme agréée et libellés de statuts (commande `config_pa`).
    pub pa: RwSignal<Option<crate::pa::EtatConfigPa>>,
    /// Factures échues (badge de Relances) et factures reçues sans réponse (badge).
    pub echues: RwSignal<usize>,
    pub a_traiter: RwSignal<usize>,
    /// Règles à renouveler : (clé, dernier jour de validité).
    pub renouveler: RwSignal<Vec<(String, NaiveDate)>>,
    /// Incrémenté au focus de la fenêtre et après les actions : les écrans rechargent.
    pub tic: RwSignal<u64>,
    /// Mise à jour disponible (ADR 0007) ; « Plus tard » masque le bandeau jusqu'au lancement suivant.
    pub maj: RwSignal<Option<crate::mise_a_jour::MiseAJour>>,
    pub maj_plus_tard: RwSignal<bool>,
    /// Jour (`AAAA-MM-JJ`) où la ligne des règles à renouveler a été masquée ; vide sinon.
    pub regles_masquees: RwSignal<String>,
    /// Groupe « Plus… » de la barre latérale ouvert.
    pub nav_plus: RwSignal<bool>,
    /// E-reporting dans le menu avant la date d'obligation.
    pub ereporting_tot: RwSignal<bool>,
}

impl Ctx {
    pub fn nouveau() -> Self {
        let pref = |cle: &str, defaut: &str| pref_lire(cle).unwrap_or_else(|| defaut.to_string());
        Ctx {
            route: RwSignal::new(Route::Documents),
            indicateur: RwSignal::new(Indicateur::Rien),
            flush: RwSignal::new(0),
            reessai: RwSignal::new(0),
            toasts: RwSignal::new(vec![]),
            toasts_pause: RwSignal::new(false),
            prochain_toast: RwSignal::new(1),
            palette: RwSignal::new(false),
            aide: RwSignal::new(false),
            replie: RwSignal::new(pref("ristreo.replie", "non") == "oui"),
            entreprise: RwSignal::new(None),
            aujourdhui: RwSignal::new(NaiveDate::default()),
            regles: RwSignal::new(vec![]),
            editeur: RwSignal::new(None),
            commande: RwSignal::new(None),
            client_fiche: RwSignal::new(None),
            theme: RwSignal::new(pref("ristreo.theme", "systeme")),
            taille: RwSignal::new(pref("ristreo.taille", "100")),
            densite: RwSignal::new(pref("ristreo.densite", "confortable")),
            animations: RwSignal::new(pref("ristreo.animations", "systeme")),
            accent: RwSignal::new(pref("ristreo.accent", "")),
            pa: RwSignal::new(None),
            echues: RwSignal::new(0),
            a_traiter: RwSignal::new(0),
            renouveler: RwSignal::new(vec![]),
            tic: RwSignal::new(0),
            maj: RwSignal::new(None),
            maj_plus_tard: RwSignal::new(false),
            regles_masquees: RwSignal::new(pref("ristreo.bandeau_regles", "")),
            nav_plus: RwSignal::new(pref("ristreo.nav_plus", "non") == "oui"),
            ereporting_tot: RwSignal::new(pref("ristreo.ereporting_tot", "non") == "oui"),
        }
    }

    /// Demande aux écrans et aux badges de se recharger.
    pub fn actualiser(&self) {
        self.tic.update(|n| *n += 1);
    }

    /// Change d'écran après avoir laissé l'écran courant enregistrer.
    pub fn aller(&self, route: Route) {
        self.flush.update(|n| *n += 1);
        let ctx = *self;
        dans(0, move || {
            ctx.indicateur.set(Indicateur::Rien);
            ctx.route.set(route)
        });
    }

    pub fn toast(&self, texte: impl Into<String>) {
        self.pousser(texte.into(), None);
    }

    pub fn toast_action(&self, texte: impl Into<String>, libelle: &str, action: Callback<()>) {
        self.pousser(texte.into(), Some((libelle.to_string(), action)));
    }

    fn pousser(&self, texte: String, action: Option<(String, Callback<()>)>) {
        let id = self.prochain_toast.get_untracked();
        self.prochain_toast.set(id + 1);
        self.toasts.update(|t| t.push(Toast { id, texte, action }));
        self.programmer_retrait(id);
    }

    fn programmer_retrait(&self, id: u64) {
        let ctx = *self;
        dans(5000, move || {
            if ctx.toasts_pause.get_untracked() {
                ctx.programmer_retrait(id);
            } else {
                ctx.toasts.update(|t| t.retain(|x| x.id != id));
            }
        });
    }

    pub fn retirer_toast(&self, id: u64) {
        self.toasts.update(|t| t.retain(|x| x.id != id));
    }

    /// Envoie une commande à l'éditeur ouvert.
    pub fn commander(&self, c: Commande) {
        let n = self.commande.get_untracked().map_or(0, |(n, _)| n) + 1;
        self.commande.set(Some((n, c)));
    }

    /// Taux de TVA de la règle `tva.taux.metropole` en vigueur (valeurs séparées par `;`).
    pub fn taux_tva(&self) -> Vec<String> {
        let jour = self.aujourdhui.get();
        self.regles
            .get()
            .iter()
            .find(|r| {
                r.cle == "tva.taux.metropole"
                    && r.valide_du <= jour
                    && r.valide_au.is_none_or(|f| f >= jour)
            })
            .map(|r| r.valeur.split(';').map(|t| t.trim().to_string()).collect())
            .unwrap_or_default()
    }

    pub fn en_franchise(&self) -> bool {
        let jour = self.aujourdhui.get();
        self.entreprise
            .get()
            .is_some_and(|e| e.en_franchise_au(jour))
    }
}

pub fn ctx() -> Ctx {
    expect_context::<Ctx>()
}

/// Compteur de modifications d'un formulaire : fourni en contexte, incrémenté par les champs.
#[derive(Clone, Copy)]
pub struct Modif(pub RwSignal<u64>);

/// Enregistrement automatique : 600 ms après la dernière modification, immédiat à la sortie de
/// l'écran (`flush`) ou sur « Réessayer ». Une seule requête en vol ; la suivante part à la fin.
/// `sauver` renvoie `Ok(true)` s'il a écrit, `Ok(false)` sinon (rien n'a changé, nom manquant) :
/// « Enregistré » ne s'affiche qu'après une écriture réelle.
pub fn autosave<F, Fut>(ctx: Ctx, modif: RwSignal<u64>, sauver: F)
where
    F: Fn() -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = Result<bool, String>> + 'static,
{
    let en_vol = RwSignal::new(false);
    let attente = RwSignal::new(false);
    let vivant = StoredValue::new(());
    let lancer = move || {
        if en_vol.get_untracked() {
            attente.set(true);
            return;
        }
        let sauver = sauver.clone();
        leptos::task::spawn_local(async move {
            en_vol.set(true);
            // Une écriture suivie d'un passage sans changement reste « Enregistré ».
            let mut ecrit_total = false;
            loop {
                attente.set(false);
                match sauver().await {
                    Ok(ecrit) => {
                        ecrit_total |= ecrit;
                        if attente.try_get_untracked().unwrap_or(false)
                            && vivant.try_get_value().is_some()
                        {
                            continue;
                        }
                        ctx.indicateur.set(if ecrit_total {
                            Indicateur::Ok
                        } else {
                            Indicateur::Rien
                        });
                    }
                    Err(e) => ctx.indicateur.set(Indicateur::Echec(e)),
                }
                break;
            }
            let _ = en_vol.try_set(false);
        });
    };
    let differe = anti_rebond(600, lancer.clone());
    let sale = RwSignal::new(false);
    Effect::new(move |precedent: Option<()>| {
        modif.track();
        if precedent.is_some() {
            sale.set(true);
            ctx.indicateur.set(Indicateur::EnCours);
            differe();
        }
    });
    let l2 = lancer.clone();
    Effect::new(move |precedent: Option<()>| {
        ctx.flush.track();
        if precedent.is_some() && sale.get_untracked() {
            sale.set(false);
            l2();
        }
    });
    Effect::new(move |precedent: Option<()>| {
        ctx.reessai.track();
        if precedent.is_some() {
            lancer();
        }
    });
}

/// Applique les préférences d'affichage à `<html>` (thème, taille du texte, densité, animations).
pub fn appliquer_preferences(ctx: Ctx) {
    use wasm_bindgen::JsCast;
    let sombre_systeme = || {
        crate::util::fenetre()
            .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
            .is_some_and(|m| m.matches())
    };
    let mouvement_reduit = || {
        crate::util::fenetre()
            .and_then(|w| {
                w.match_media("(prefers-reduced-motion: reduce)")
                    .ok()
                    .flatten()
            })
            .is_some_and(|m| m.matches())
    };
    let suivi = RwSignal::new(0u32);
    // Le thème « Système » suit les changements du système sans recharger.
    if let Some(m) = crate::util::fenetre()
        .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
    {
        let rappel =
            wasm_bindgen::closure::Closure::<dyn Fn()>::new(move || suivi.update(|n| *n += 1));
        let _ = m.add_event_listener_with_callback("change", rappel.as_ref().unchecked_ref());
        rappel.forget();
    }
    Effect::new(move |_| {
        suivi.track();
        let (theme, taille, densite, anim, accent) = (
            ctx.theme.get(),
            ctx.taille.get(),
            ctx.densite.get(),
            ctx.animations.get(),
            ctx.accent.get(),
        );
        for (cle, v) in [
            ("ristreo.theme", &theme),
            ("ristreo.taille", &taille),
            ("ristreo.densite", &densite),
            ("ristreo.animations", &anim),
            ("ristreo.accent", &accent),
        ] {
            pref_ecrire(cle, v);
        }
        let Some(racine) = crate::util::document_html().and_then(|d| d.document_element()) else {
            return;
        };
        let resolu = match theme.as_str() {
            "clair" => "clair",
            "sombre" => "sombre",
            _ if sombre_systeme() => "sombre",
            _ => "clair",
        };
        let _ = racine.set_attribute("data-theme", resolu);
        let _ = racine.set_attribute("data-densite", &densite);
        let reduit = anim == "reduites" || (anim == "systeme" && mouvement_reduit());
        let _ = racine.set_attribute(
            "data-animations",
            if reduit { "reduites" } else { "normales" },
        );
        if let Some(h) = racine.dyn_ref::<web_sys::HtmlElement>() {
            let pct = taille.parse::<f64>().unwrap_or(100.0);
            let _ = h.style().set_property("font-size", &format!("{pct}%"));
            // Accent personnalisé : posé en ligne, il l'emporte sur les variables du thème.
            let style = h.style();
            let ajuste = crate::accent::ajuster(&accent, resolu == "sombre");
            for (nom, valeur) in [
                ("--accent", ajuste.as_ref().map(|a| a.accent.clone())),
                (
                    "--accent-texte",
                    ajuste.as_ref().map(|a| a.accent_texte.clone()),
                ),
                (
                    "--bouton-fond",
                    ajuste.as_ref().map(|a| a.bouton_fond.clone()),
                ),
                (
                    "--bouton-texte",
                    ajuste.as_ref().map(|a| a.bouton_texte.clone()),
                ),
            ] {
                match valeur {
                    Some(v) => {
                        let _ = style.set_property(nom, &v);
                    }
                    None => {
                        let _ = style.remove_property(nom);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests_navigation {
    use super::*;

    fn noms(l: &[EntreeNav]) -> Vec<&'static str> {
        l.iter().map(|e| e.0).collect()
    }

    #[test]
    fn essentiel_en_haut_conditionnels_en_bas() {
        let (haut, plus) = groupes_navigation(false, false);
        assert_eq!(
            noms(&haut),
            ["Documents", "Clients", "Carte", "Factures reçues"]
        );
        assert_eq!(
            noms(&plus),
            [
                "Relances",
                "Mélanges",
                "E-reporting",
                "Règles",
                "Paramètres"
            ]
        );
        let (haut, plus) = groupes_navigation(true, true);
        assert_eq!(
            noms(&haut),
            [
                "Documents",
                "Clients",
                "Carte",
                "Factures reçues",
                "Relances",
                "E-reporting"
            ]
        );
        assert_eq!(noms(&plus), ["Mélanges", "Règles", "Paramètres"]);
    }

    #[test]
    fn chaque_ecran_garde_son_raccourci() {
        let (haut, plus) = groupes_navigation(true, false);
        let mut touches: Vec<_> = haut.iter().chain(&plus).map(|e| e.2).collect();
        touches.sort();
        assert_eq!(touches, ["1", "2", "3", "4", "5", "6", "7", "8", "9"]);
    }

    #[test]
    fn relances_et_ereporting_independants_dans_le_groupe_du_haut() {
        let (haut, plus) = groupes_navigation(true, false);
        assert!(noms(&haut).contains(&"Relances") && !noms(&haut).contains(&"E-reporting"));
        assert!(noms(&plus).contains(&"E-reporting"));
        let (haut, plus) = groupes_navigation(false, true);
        assert!(noms(&haut).contains(&"E-reporting") && !noms(&haut).contains(&"Relances"));
        assert!(noms(&plus).contains(&"Relances"));
        // Paramètres et Règles ne montent jamais.
        assert!(!noms(&haut).contains(&"Paramètres") && !noms(&haut).contains(&"Règles"));
    }
}
