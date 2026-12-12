//! Clients : liste à gauche, fiche à droite, historique des documents.

use leptos::prelude::*;
use ristreo_domaine::{
    Adresse, AdresseClient, Client, EntreeAnnuaire, FiltreDocuments, ResumeDocument, TypeClient,
    TypeDocument, UsageAdresse,
};
use wasm_bindgen::JsCast;

use crate::api::appeler;
use crate::composants::{Bandeau, Champ, Squelette, TitreEcran, Vide};
use crate::ecrans::documents::TableDocuments;
use crate::ecrans::import_clients::DialogueImport;
use crate::etat::{Commande, Modif, Route, Source, autosave, ctx};
use crate::util::{anti_rebond, dans, focus_id, valeur_evt, vide_en_none};

fn usage_cle(u: UsageAdresse) -> &'static str {
    match u {
        UsageAdresse::Facturation => "facturation",
        UsageAdresse::Livraison => "livraison",
        UsageAdresse::Execution => "execution",
    }
}

fn usage_depuis(c: &str) -> UsageAdresse {
    match c {
        "livraison" => UsageAdresse::Livraison,
        "execution" => UsageAdresse::Execution,
        _ => UsageAdresse::Facturation,
    }
}

fn type_cle(t: TypeClient) -> &'static str {
    match t {
        TypeClient::Professionnel => "professionnel",
        TypeClient::Particulier => "particulier",
        TypeClient::Public => "public",
        TypeClient::Association => "association",
    }
}

/// Fiche client (sans enregistrement : le parent décide). Les saisies incrémentent `Modif`.
#[component]
pub fn FicheClient(
    client: RwSignal<Client>,
    #[prop(optional)] erreur_nom: Option<Signal<Option<String>>>,
) -> impl IntoView {
    let modif = use_context::<Modif>();
    let notifier = move || {
        if let Some(m) = modif {
            m.0.update(|n| *n += 1);
        }
    };
    let pas_particulier =
        Memo::new(move |_| client.with(|c| c.type_client != TypeClient::Particulier));
    let aide_siren = Memo::new(move |_| {
        client.with(|c| c.type_client == TypeClient::Professionnel && c.pays() == "FR")
    });
    let sans_facturation = Memo::new(move |_| {
        client.with(|c| {
            !c.adresses
                .iter()
                .any(|a| a.usage == UsageAdresse::Facturation)
        })
    });
    // Annuaire de la plateforme : rien n'est écrit avant « Utiliser cette adresse ».
    let c = ctx();
    let resultats = RwSignal::new(None::<Result<Vec<EntreeAnnuaire>, String>>);
    let annuaire_occupe = RwSignal::new(false);
    let raison_annuaire = move || {
        if client.with(|c| c.siren.as_deref().is_none_or(|s| s.trim().is_empty())) {
            Some("Renseignez d'abord le SIREN")
        } else if c.pa.get().is_some_and(|p| !p.config.configuree()) {
            Some("Choisissez une plateforme dans Paramètres")
        } else {
            None
        }
    };
    let fermer_annuaire = move || {
        resultats.set(None);
        focus_id("client-adresse-electronique".into());
    };
    let chercher_annuaire = move |_| {
        let Some(siren) = client.with_untracked(|c| c.siren.clone()) else {
            return;
        };
        if raison_annuaire().is_some() || annuaire_occupe.get_untracked() {
            return;
        }
        annuaire_occupe.set(true);
        leptos::task::spawn_local(async move {
            let r = appeler::<Vec<EntreeAnnuaire>>("annuaire", serde_json::json!({"siren": siren}))
                .await;
            let _ = resultats.try_set(Some(r));
            let _ = annuaire_occupe.try_set(false);
            crate::util::focus_sel("[data-annuaire-premier]");
        });
    };
    let types = [
        (TypeClient::Professionnel, "Professionnel"),
        (TypeClient::Particulier, "Particulier"),
        (TypeClient::Public, "Secteur public"),
        (TypeClient::Association, "Association"),
    ];
    let champ_adresse = move |i: usize,
                              label: &'static str,
                              lire: fn(&Adresse) -> String,
                              ecrire: fn(&mut Adresse, String)| {
        view! {
            <div class="champ">
                <label for=format!("adr-{i}-{label}")>{label}</label>
                <input id=format!("adr-{i}-{label}")
                    prop:value=move || client.with(|c| c.adresses.get(i).map(|a| lire(&a.adresse)).unwrap_or_default())
                    on:input=move |ev| {
                        let v = valeur_evt(&ev);
                        client.update(|c| if let Some(a) = c.adresses.get_mut(i) { ecrire(&mut a.adresse, v) });
                        notifier();
                    } />
            </div>
        }
    };
    view! {
        <div class="fiche-client">
            <fieldset class="choix-radio-groupe">
                <legend>"Type de client"</legend>
                <div class="choix-radio">
                    {types.into_iter().map(|(t, l)| view! {
                        <label>
                            <input type="radio" name="type-client" prop:checked=move || client.with(|c| c.type_client == t)
                                on:change=move |_| { client.update(|c| c.type_client = t); notifier(); } />
                            {l}
                        </label>
                    }).collect_view()}
                </div>
            </fieldset>
            <Champ label="Nom" etat=client id="client-nom" requis=true
                lire=|c: &Client| c.nom.clone() ecrire=|c: &mut Client, v: String| c.nom = v
                erreur=erreur_nom.unwrap_or_else(|| Signal::derive(|| None)) />
            {move || pas_particulier.get().then(|| view! {
                <div class="rangee">
                    <Champ label="SIREN" etat=client
                        lire=|c: &Client| c.siren.clone().unwrap_or_default()
                        ecrire=|c: &mut Client, v: String| c.siren = vide_en_none(v)
                        aide=if aide_siren.get_untracked() { "Le SIREN sera demandé sur les factures à partir de la date d'entrée en vigueur." } else { "" } />
                    <Champ label="N° de TVA" etat=client
                        lire=|c: &Client| c.num_tva.clone().unwrap_or_default()
                        ecrire=|c: &mut Client, v: String| c.num_tva = vide_en_none(v) />
                </div>
            })}
            <fieldset>
                <legend>"Adresses"</legend>
                {move || sans_facturation.get()
                    .then(|| view! { <p class="aide">"L'adresse de facturation sera demandée pour facturer."</p> })}
                <For each=move || 0..client.with(|c| c.adresses.len()) key=|i| *i let:i>
                    <div class="adresse-ligne">
                        <div class="champ">
                            <label for=format!("adr-{i}-usage")>"Usage"</label>
                            <select id=format!("adr-{i}-usage") on:change=move |ev| {
                                let u = usage_depuis(&valeur_evt(&ev));
                                client.update(|c| if let Some(a) = c.adresses.get_mut(i) { a.usage = u });
                                notifier();
                            }>
                                {[(UsageAdresse::Facturation, "Facturation"), (UsageAdresse::Livraison, "Livraison"), (UsageAdresse::Execution, "Lieu des travaux")]
                                    .into_iter().map(|(u, l)| view! {
                                        <option value=usage_cle(u) selected=move || client.with(|c| c.adresses.get(i).is_some_and(|a| a.usage == u))>{l}</option>
                                    }).collect_view()}
                            </select>
                        </div>
                        {champ_adresse(i, "Adresse", |a| a.ligne.clone(), |a, v| a.ligne = v)}
                        {champ_adresse(i, "Code postal", |a| a.code_postal.clone(), |a, v| a.code_postal = v)}
                        {champ_adresse(i, "Ville", |a| a.ville.clone(), |a, v| a.ville = v)}
                        <div class="champ"><button class="btn petit" on:click=move |_| {
                            client.update(|c| { if i < c.adresses.len() { c.adresses.remove(i); } });
                            notifier();
                        }>"Retirer"</button></div>
                    </div>
                </For>
                <button class="btn" on:click=move |_| {
                    let usage = if client.with(|c| c.adresses.is_empty()) { UsageAdresse::Facturation } else { UsageAdresse::Livraison };
                    client.update(|c| c.adresses.push(AdresseClient { usage, adresse: Adresse { pays: "FR".into(), ..Adresse::default() } }));
                    notifier();
                    focus_id(format!("adr-{}-Adresse", client.with_untracked(|c| c.adresses.len()) - 1));
                }>"Ajouter une adresse"</button>
            </fieldset>
            <div class="rangee">
                <Champ label="E-mail" etat=client type_="email"
                    lire=|c: &Client| c.email.clone().unwrap_or_default()
                    ecrire=|c: &mut Client, v: String| c.email = vide_en_none(v) />
                <Champ label="Téléphone" etat=client type_="tel"
                    lire=|c: &Client| c.telephone.clone().unwrap_or_default()
                    ecrire=|c: &mut Client, v: String| c.telephone = vide_en_none(v) />
            </div>
            <div class="ligne-champ">
                <Champ label="Adresse de facturation électronique" etat=client aide="Facultative aujourd'hui."
                    id="client-adresse-electronique"
                    lire=|c: &Client| c.adresse_electronique.clone().unwrap_or_default()
                    ecrire=|c: &mut Client, v: String| c.adresse_electronique = vide_en_none(v) />
                <button class="btn" aria-busy=move || annuaire_occupe.get().to_string()
                    aria-disabled=move || raison_annuaire().is_some().then_some("true")
                    aria-describedby="annuaire-raison" on:click=chercher_annuaire>
                    {move || if annuaire_occupe.get() { "Recherche…" } else { "Chercher dans l'annuaire" }}
                </button>
            </div>
            <p id="annuaire-raison" class="aide">{move || raison_annuaire()}</p>
            {move || resultats.get().map(|r| view! {
                <section class="resultats-annuaire" role="region" aria-label="Résultats de l'annuaire"
                    on:keydown=move |e: web_sys::KeyboardEvent| if e.key() == "Escape" {
                        e.stop_propagation();
                        fermer_annuaire();
                    }>
                    {match r {
                        Err(m) => view! { <p class="erreur-champ" role="alert">{m}</p> }.into_any(),
                        Ok(l) if l.is_empty() => view! { <p>"Aucune adresse trouvée pour ce SIREN."</p> }.into_any(),
                        Ok(l) => {
                            let actuelle = client.with(|c| c.adresse_electronique.clone());
                            view! {
                                <ul>
                                    {l.into_iter().enumerate().map(|(i, e)| {
                                        let adr = e.adresse_electronique.clone();
                                        let remplace = actuelle.clone().filter(|a| !a.is_empty() && *a != e.adresse_electronique);
                                        view! {
                                            <li>
                                                <span>
                                                    <strong>{e.adresse_electronique.clone()}</strong>
                                                    {e.libelle.clone().map(|l| format!(" · {l}"))}
                                                    {e.siret.clone().map(|s| format!(" · SIRET {s}"))}
                                                    {remplace.map(|a| view! { <br /><span class="doux">{format!("Remplacera : {a}")}</span> })}
                                                </span>
                                                <button class="btn petit" data-annuaire-premier=(i == 0).then_some("")
                                                    on:click=move |_| {
                                                        client.update(|c| c.adresse_electronique = Some(adr.clone()));
                                                        notifier();
                                                        fermer_annuaire();
                                                    }>"Utiliser cette adresse"</button>
                                            </li>
                                        }
                                    }).collect_view()}
                                </ul>
                            }.into_any()
                        }
                    }}
                    <button class="btn petit" on:click=move |_| fermer_annuaire()>"Fermer"</button>
                </section>
            })}
            <Champ label="Notes" etat=client multiligne=true
                lire=|c: &Client| c.notes.clone().unwrap_or_default()
                ecrire=|c: &mut Client, v: String| c.notes = vide_en_none(v) />
        </div>
    }
}

#[component]
pub fn Clients(ouvrir: Option<Option<Client>>) -> impl IntoView {
    let c = ctx();
    let recherche = RwSignal::new(String::new());
    let liste = RwSignal::new(None::<Vec<Client>>);
    let erreur = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);
    let courant = RwSignal::new(Client::default());
    let ouvert = RwSignal::new(false);
    let erreur_nom = RwSignal::new(None::<String>);
    let historique = RwSignal::new(Vec::<ResumeDocument>::new());
    let modif = RwSignal::new(0u64);
    provide_context(Modif(modif));
    let dialogue_import = RwSignal::new(false);
    let exporter = move || {
        leptos::task::spawn_local(async move {
            match appeler::<String>("exporter_clients", serde_json::json!({})).await {
                Ok(chemin) => c.toast(format!("Clients exportés dans {chemin}")),
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    // Commandes de la palette.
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
            Commande::ExporterClients => exporter(),
            Commande::ImporterClients => dialogue_import.set(true),
            _ => {}
        }
    });

    let charger = move || {
        let q = recherche.get_untracked();
        leptos::task::spawn_local(async move {
            match appeler::<Vec<Client>>("chercher_clients", serde_json::json!({"recherche": q}))
                .await
            {
                Ok(l) => {
                    let _ = liste.try_set(Some(l));
                    let _ = erreur.try_set(None);
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    Effect::new(move |_| {
        version.track();
        charger();
    });
    let differe = anti_rebond(150, charger);

    let charger_historique = move |id: uuid::Uuid| {
        if id.is_nil() {
            historique.set(vec![]);
            return;
        }
        leptos::task::spawn_local(async move {
            let f = FiltreDocuments {
                client_id: Some(id),
                ..Default::default()
            };
            if let Ok(l) =
                appeler::<Vec<ResumeDocument>>("documents", serde_json::json!({"filtre": f})).await
            {
                let _ = historique.try_set(l);
            }
        });
    };
    // Fiche telle qu'ouverte ou dernièrement enregistrée : rien à écrire si elle n'a pas changé.
    let reference = StoredValue::new(Client::default());
    let afficher = move |cl: Client, focus: bool| {
        reference.set_value(cl.clone());
        charger_historique(cl.id);
        c.client_fiche.set((!cl.id.is_nil()).then(|| cl.clone()));
        erreur_nom.set(None);
        courant.set(cl);
        ouvert.set(true);
        if focus {
            focus_id("client-nom".into());
        }
    };
    // Changement de fiche : l'enregistrement en attente part d'abord.
    let ouvrir_fiche = move |cl: Client| {
        c.flush.update(|n| *n += 1);
        dans(0, move || afficher(cl, true));
    };
    on_cleanup(move || {
        let _ = c.client_fiche.try_set(None);
    });
    match ouvrir {
        Some(Some(cl)) => afficher(cl, true),
        Some(None) => afficher(Client::default(), true),
        None => {}
    }

    autosave(c, modif, move || async move {
        let cl = courant.get_untracked();
        if cl.nom.trim().is_empty() {
            erreur_nom.set(Some("Le client doit avoir un nom.".into()));
            return Ok(false);
        }
        erreur_nom.set(None);
        if reference.try_get_value().as_ref() == Some(&cl) {
            return Ok(false);
        }
        let r: Client = appeler("enregistrer_client", serde_json::json!({"client": cl})).await?;
        let nouveau = cl.id.is_nil();
        let _ = courant.try_update(|x| x.id = r.id);
        reference.try_set_value(Client { id: r.id, ..cl });
        if nouveau {
            let _ = c.client_fiche.try_set(Some(r));
            let _ = version.try_update(|v| *v += 1);
        } else {
            let _ = version.try_update(|v| *v += 1);
        }
        Ok(true)
    });

    let nouveau_nom = move |nom: String| {
        ouvrir_fiche(Client {
            nom,
            ..Client::default()
        });
    };
    let touche_recherche = move |ev: web_sys::KeyboardEvent| match ev.key().as_str() {
        "ArrowDown" => {
            ev.prevent_default();
            crate::util::focus_sel(".liste-lat button");
        }
        "Enter" => {
            ev.prevent_default();
            let q = recherche.get_untracked().trim().to_string();
            match liste.get_untracked().and_then(|l| l.into_iter().next()) {
                Some(cl) => ouvrir_fiche(cl),
                None if !q.is_empty() => nouveau_nom(q),
                None => {}
            }
        }
        _ => {}
    };
    let touche_liste = move |ev: web_sys::KeyboardEvent, cl: Client| {
        let voisin = |suivant: bool| {
            let cible = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
            let li = cible.and_then(|e| e.parent_element());
            let v = li
                .and_then(|e| {
                    if suivant {
                        e.next_element_sibling()
                    } else {
                        e.previous_element_sibling()
                    }
                })
                .and_then(|e| e.query_selector("button").ok().flatten())
                .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
            if let Some(h) = v {
                ev.prevent_default();
                let _ = h.focus();
            }
        };
        match ev.key().as_str() {
            "ArrowDown" => voisin(true),
            "ArrowUp" => voisin(false),
            "Enter" => {
                ev.prevent_default();
                ouvrir_fiche(cl);
            }
            _ => {}
        }
    };
    let devis_pour_client = move |_| {
        let cl = courant.get_untracked();
        c.aller(Route::Editeur(Source::Nouveau(
            TypeDocument::Devis,
            Some(Box::new(cl)),
        )));
    };

    view! {
        <TitreEcran titre="Clients">
            <button class="btn" on:click=move |_| exporter()>"Exporter"</button>
            <button class="btn" on:click=move |_| dialogue_import.set(true)>"Importer…"</button>
            <button class="btn principal" on:click=move |_| ouvrir_fiche(Client::default())>
                "Nouveau client " <kbd>"Alt+N"</kbd>
            </button>
        </TitreEcran>
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        {move || dialogue_import.get().then(|| view! {
            <DialogueImport fermer=Callback::new(move |()| dialogue_import.set(false))
                fait=Callback::new(move |()| { dialogue_import.set(false); version.update(|v| *v += 1); }) />
        })}
        <div class="deux-col">
            <div>
                <input type="search" data-recherche aria-label="Rechercher un client" placeholder="Nom, SIREN ou ville (/)"
                    prop:value=move || recherche.get()
                    on:input=move |ev| { recherche.set(valeur_evt(&ev)); differe(); }
                    on:keydown=touche_recherche />
                {move || match liste.get() {
                    None if erreur.get().is_none() => view! { <Squelette /> }.into_any(),
                    None => ().into_any(),
                    Some(l) if l.is_empty() => {
                        let q = recherche.get().trim().to_string();
                        if q.is_empty() {
                            view! { <Vide texte="Aucun client. Alt+N pour en créer un." /> }.into_any()
                        } else {
                            let q2 = q.clone();
                            view! {
                                <div class="vide">
                                    <p>{format!("Aucun client pour « {q} »")}</p>
                                    <button class="btn principal" on:click=move |_| nouveau_nom(q2.clone())>
                                        {format!("Créer « {q} » ")}<kbd>"Entrée"</kbd>
                                    </button>
                                </div>
                            }.into_any()
                        }
                    }
                    Some(l) => view! {
                        <ul class="liste-lat" aria-label="Clients">
                            {l.into_iter().map(|cl| {
                                let (id, nom) = (cl.id, cl.nom.clone());
                                let ville = cl.adresse_facturation().map(|a| a.ville.clone()).unwrap_or_default();
                                let type_ = type_cle(cl.type_client);
                                let cl2 = cl.clone();
                                let cl3 = cl.clone();
                                view! {
                                    <li><button aria-current=move || (courant.with(|x| x.id == id) && ouvert.get()).then_some("true")
                                        on:click=move |_| ouvrir_fiche(cl2.clone())
                                        on:keydown=move |ev| touche_liste(ev, cl3.clone())>
                                        <span>{nom}</span><span class="doux">{format!("{type_} · {ville}")}</span>
                                    </button></li>
                                }
                            }).collect_view()}
                        </ul>
                    }.into_any(),
                }}
            </div>
            <div class="fiche"
                on:keydown=move |ev| if ev.key() == "Escape" {
                    ev.stop_propagation();
                    crate::util::focus_sel("[data-recherche]");
                }>
                {move || if !ouvert.get() {
                    view! { <p class="doux">"Choisissez un client dans la liste, ou créez-en un."</p> }.into_any()
                } else {
                    view! {
                        <h2>{move || courant.with(|c| if c.nom.is_empty() { "Nouveau client".to_string() } else { c.nom.clone() })}</h2>
                        <FicheClient client=courant erreur_nom=Signal::derive(move || erreur_nom.get()) />
                        <h3>"Historique"</h3>
                        {move || courant.with(|c| c.id.is_nil()).then(|| view! { <p class="aide">"L'historique apparaît après le premier enregistrement."</p> })}
                        <p><button class="btn" on:click=devis_pour_client>"Nouveau devis pour ce client"</button></p>
                        {move || {
                            let h = historique.get();
                            (!h.is_empty()).then(|| view! { <TableDocuments lignes=h /> })
                        }}
                    }.into_any()
                }}
            </div>
        </div>
    }
}
