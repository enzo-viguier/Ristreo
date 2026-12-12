//! Palette de commandes (Ctrl/Cmd+K).

use leptos::prelude::*;
use ristreo_domaine::{Client, FiltreDocuments, Melange, ResumeDocument, Statut, TypeDocument};
use uuid::Uuid;

use crate::api::appeler;
use crate::composants::Modal;
use crate::etat::{Commande, Route, Section, Source, ctx, entrees_navigation};
use crate::util::{anti_rebond, norm, valeur_evt};

#[derive(Clone)]
enum Cible {
    NouveauDevis,
    NouvelleFacture,
    NouveauClient,
    ChoisirMelange,
    Aller(Route),
    Editeur(Commande),
    Client(Client),
    Document(Uuid),
    Melange(Uuid),
    /// Aller à Clients puis y lancer la commande.
    Clients(Commande),
    ActualiserPa,
    /// Aller à une section de Paramètres, puis donner le focus à son titre (`id`).
    Section(Section, &'static str),
}

#[derive(Clone)]
struct Entree {
    libelle: String,
    raccourci: String,
    groupe: &'static str,
    cible: Cible,
}

fn e(libelle: &str, raccourci: &str, cible: Cible) -> Entree {
    Entree {
        libelle: libelle.into(),
        raccourci: raccourci.into(),
        groupe: "",
        cible,
    }
}

fn actions(editeur: Option<&crate::etat::InfoEditeur>) -> Vec<Entree> {
    let mut v = vec![
        e("Nouveau devis", "Ctrl+N", Cible::NouveauDevis),
        e("Nouvelle facture", "Ctrl+Maj+N", Cible::NouvelleFacture),
        e("Nouveau client", "Alt+N", Cible::NouveauClient),
        e(
            "Exporter les clients (CSV)",
            "",
            Cible::Clients(Commande::ExporterClients),
        ),
        e(
            "Importer des clients (CSV)…",
            "",
            Cible::Clients(Commande::ImporterClients),
        ),
    ];
    if let Some(i) = editeur {
        let devis = i.type_document == TypeDocument::Devis;
        let br = i.statut == Statut::Brouillon;
        if br {
            v.push(e("Appliquer un Mélange…", "", Cible::ChoisirMelange));
        }
        if i.enregistre {
            v.push(e(
                "Dupliquer ce document",
                "Ctrl+D",
                Cible::Editeur(Commande::Dupliquer),
            ));
        }
        if br {
            let l = if devis {
                "Valider le devis"
            } else {
                "Valider la facture"
            };
            v.push(e(l, "Ctrl+Entrée", Cible::Editeur(Commande::Valider)));
            v.push(e(
                "Enregistrer comme Mélange",
                "",
                Cible::Editeur(Commande::EnregistrerMelange),
            ));
            if i.enregistre {
                v.push(e(
                    "Supprimer le brouillon",
                    "",
                    Cible::Editeur(Commande::SupprimerBrouillon),
                ));
            }
        } else {
            v.push(e(
                "Télécharger le PDF",
                "Ctrl+E",
                Cible::Editeur(Commande::Exporter),
            ));
        }
        if !br {
            v.push(e(
                "Envoyer par e-mail",
                "Ctrl+Maj+M",
                Cible::Editeur(Commande::EnvoyerEmail),
            ));
        }
        if devis && i.statut == Statut::Envoye && !i.envoye && !i.expire {
            v.push(e(
                "Marquer comme envoyé",
                "",
                Cible::Editeur(Commande::MarquerEnvoye),
            ));
        }
        if i.statut == Statut::Envoye {
            v.push(e("Marquer accepté", "", Cible::Editeur(Commande::Accepter)));
            v.push(e("Marquer refusé", "", Cible::Editeur(Commande::Refuser)));
        }
        if i.statut == Statut::Validee {
            if i.type_document == TypeDocument::Avoir {
                v.push(e("Marquer remboursé", "", Cible::Editeur(Commande::Payee)));
            } else {
                let libelle = if i.particulier {
                    "Marquer payée…"
                } else {
                    "Encaisser…"
                };
                v.push(e(libelle, "", Cible::Editeur(Commande::Encaisser)));
            }
        }
        if devis && matches!(i.statut, Statut::Envoye | Statut::Refuse) {
            v.push(e(
                "Nouvelle version",
                "",
                Cible::Editeur(Commande::NouvelleVersion),
            ));
        }
        if devis && i.statut == Statut::Accepte {
            v.push(e(
                "Facturer ce devis…",
                "",
                Cible::Editeur(Commande::Facturer),
            ));
            v.push(e("Créer un avenant", "", Cible::Editeur(Commande::Avenant)));
        }
        if i.type_document == TypeDocument::Facture
            && matches!(i.statut, Statut::Validee | Statut::Payee)
        {
            v.push(e("Créer un avoir", "", Cible::Editeur(Commande::Avoir)));
        }
    }
    for (nom, route, touche) in entrees_navigation() {
        v.push(e(
            &format!("Aller à : {nom}"),
            &format!("Ctrl+{touche}"),
            Cible::Aller(route),
        ));
    }
    // Les sections de Paramètres ne sont plus des entrées de la barre : entrées explicites.
    for (nom, s, id) in [
        (
            "Profil de l'entreprise",
            Section::Entreprise,
            "titre-section",
        ),
        (
            "Apparence des documents",
            Section::Entreprise,
            "apparence-titre",
        ),
        ("Messagerie", Section::Messagerie, "messagerie-titre"),
        ("Plateforme agréée", Section::Plateforme, "plateforme-titre"),
        ("Sauvegarde", Section::Sauvegarde, "titre-section"),
        ("Mises à jour", Section::MisesAJour, "maj-section-titre"),
    ] {
        v.push(e(&format!("Aller à : {nom}"), "", Cible::Section(s, id)));
    }
    v.push(e("Actualiser la plateforme", "", Cible::ActualiserPa));
    v
}

#[component]
pub fn Palette() -> impl IntoView {
    let c = ctx();
    let requete = RwSignal::new(String::new());
    let choix = RwSignal::new(0usize);
    let clients = RwSignal::new(Vec::<Client>::new());
    let docs = RwSignal::new(Vec::<ResumeDocument>::new());
    let melanges = RwSignal::new(None::<Vec<Melange>>);

    let entrees = Signal::derive(move || {
        let q = norm(requete.get().trim());
        if let Some(liste) = melanges.get() {
            return liste
                .iter()
                .filter(|m| q.is_empty() || norm(&m.nom).contains(&q))
                .map(|m| Entree {
                    libelle: m.nom.clone(),
                    raccourci: format!("{} lignes", m.lignes.len()),
                    groupe: "Mélanges",
                    cible: Cible::Melange(m.id),
                })
                .collect::<Vec<_>>();
        }
        let mots: Vec<&str> = q.split_whitespace().collect();
        let mut liste: Vec<Entree> = actions(c.editeur.get().as_ref())
            .into_iter()
            .filter(|a| {
                let l = norm(&a.libelle);
                mots.iter().all(|m| {
                    l.split(|ch: char| !ch.is_alphanumeric())
                        .any(|w| w.starts_with(m))
                })
            })
            .collect();
        if q.chars().count() >= 2 {
            liste.extend(clients.get().into_iter().take(5).map(|cl| Entree {
                libelle: cl.nom.clone(),
                raccourci: String::new(),
                groupe: "Clients",
                cible: Cible::Client(cl),
            }));
            liste.extend(docs.get().into_iter().take(5).map(|d| Entree {
                libelle: format!(
                    "{} · {}",
                    d.numero.clone().unwrap_or_else(|| "Brouillon".into()),
                    d.client_nom.clone().unwrap_or_default()
                ),
                raccourci: String::new(),
                groupe: "Documents",
                cible: Cible::Document(d.id),
            }));
        }
        liste
    });

    let chercher = anti_rebond(150, move || {
        let q = requete.get_untracked().trim().to_string();
        if q.chars().count() < 2 {
            clients.set(vec![]);
            docs.set(vec![]);
            return;
        }
        leptos::task::spawn_local(async move {
            let r = appeler::<Vec<Client>>("chercher_clients", serde_json::json!({"recherche": q}))
                .await;
            let d = appeler::<Vec<ResumeDocument>>(
                "documents",
                serde_json::json!({"filtre": FiltreDocuments { recherche: Some(q.clone()), ..Default::default() }}),
            )
            .await;
            if requete.try_get_untracked().map(|x| x.trim() == q) == Some(true) {
                clients.set(r.unwrap_or_default());
                docs.set(d.unwrap_or_default());
            }
        });
    });

    let fermer = Callback::new(move |()| c.palette.set(false));
    let executer = move |cible: Cible| {
        match cible {
            Cible::ChoisirMelange => {
                requete.set(String::new());
                choix.set(0);
                leptos::task::spawn_local(async move {
                    let l = appeler::<Vec<Melange>>("melanges", serde_json::json!({}))
                        .await
                        .unwrap_or_default();
                    melanges.set(Some(l));
                });
                return;
            }
            Cible::Melange(id) => c.commander(Commande::AppliquerMelange(id)),
            Cible::Editeur(cmd) => c.commander(cmd),
            Cible::Clients(cmd) => {
                c.aller(Route::Clients(None));
                crate::util::dans(100, move || c.commander(cmd));
            }
            Cible::NouveauDevis => {
                c.aller(Route::Editeur(Source::Nouveau(TypeDocument::Devis, None)))
            }
            Cible::NouvelleFacture => {
                c.aller(Route::Editeur(Source::Nouveau(TypeDocument::Facture, None)))
            }
            Cible::NouveauClient => c.aller(Route::Clients(Some(None))),
            Cible::Aller(r) => c.aller(r),
            Cible::Section(s, id) => {
                c.aller(Route::Parametres(s));
                crate::util::dans(300, move || crate::util::focus_id(id.to_string()));
            }
            Cible::ActualiserPa => {
                leptos::task::spawn_local(async move {
                    match appeler::<()>("actualiser_pa", serde_json::json!({})).await {
                        Ok(()) => c.toast("Actualisation demandée à la plateforme."),
                        Err(m) => c.toast(m),
                    }
                    // La pompe travaille en tâche de fond : on recharge un peu plus tard.
                    crate::util::dans(2000, move || c.actualiser());
                });
            }
            Cible::Client(cl) => c.aller(Route::Clients(Some(Some(cl)))),
            Cible::Document(id) => c.aller(Route::Editeur(Source::Id(id))),
        }
        c.palette.set(false);
    };

    let touche = move |ev: web_sys::KeyboardEvent| {
        let n = entrees.with(|l| l.len());
        match ev.key().as_str() {
            "ArrowDown" if n > 0 => {
                ev.prevent_default();
                choix.update(|i| *i = (*i + 1) % n);
            }
            "ArrowUp" if n > 0 => {
                ev.prevent_default();
                choix.update(|i| *i = (*i + n - 1) % n);
            }
            "Enter" => {
                ev.prevent_default();
                ev.stop_propagation();
                if let Some(en) = entrees.with(|l| l.get(choix.get_untracked()).cloned()) {
                    executer(en.cible);
                }
            }
            _ => {}
        }
    };
    // Garde l'option sélectionnée visible.
    Effect::new(move |_| {
        let i = choix.get();
        crate::util::dans(0, move || {
            if let Some(el) =
                crate::util::document_html().and_then(|d| d.get_element_by_id(&format!("opt-{i}")))
            {
                el.scroll_into_view();
            }
        });
    });
    view! {
        <Modal titre="Palette de commandes" palette=true on_fermer=Callback::new(move |()| {
            if melanges.get_untracked().is_some() { melanges.set(None); requete.set(String::new()); } else { fermer.run(()) }
        })>
            <input class="palette-champ" role="combobox" aria-expanded="true" aria-controls="palette-liste"
                aria-autocomplete="list" data-autofocus
                aria-activedescendant=move || format!("opt-{}", choix.get())
                placeholder=move || if melanges.get().is_some() { "Choisir un Mélange…" } else { "Tapez une commande, un client, un document…" }
                prop:value=move || requete.get()
                on:input=move |ev| { requete.set(valeur_evt(&ev)); choix.set(0); chercher(); }
                on:keydown=touche />
            <ul id="palette-liste" role="listbox" class="palette-liste" aria-label="Résultats">
                {move || {
                    let liste = entrees.get();
                    if liste.is_empty() {
                        return view! { <li class="palette-vide" role="presentation">"Aucun résultat."</li> }.into_any();
                    }
                    let mut dernier = "";
                    let mut sortie = vec![];
                    for (i, en) in liste.into_iter().enumerate() {
                        if en.groupe != dernier {
                            dernier = en.groupe;
                            if !dernier.is_empty() {
                                sortie.push(view! { <li role="presentation" class="palette-groupe">{dernier}</li> }.into_any());
                            }
                        }
                        let cible = en.cible.clone();
                        sortie.push(view! {
                            <li id=format!("opt-{i}") role="option" class="palette-option"
                                aria-selected=move || (choix.get() == i).to_string()
                                class:actif=move || choix.get() == i
                                on:mousemove=move |_| choix.set(i)
                                on:click=move |_| executer(cible.clone())>
                                <span>{en.libelle}</span><kbd>{en.raccourci}</kbd>
                            </li>
                        }.into_any());
                    }
                    sortie.into_any()
                }}
            </ul>
        </Modal>
    }
}
