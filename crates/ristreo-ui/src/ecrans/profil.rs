//! Assistant de premier lancement et Profil : le même formulaire, découpé en quatre sections.

use chrono::NaiveDate;
use leptos::prelude::*;
use ristreo_domaine::{
    Acompte, Adresse, Anomalie, Assurance, ChampPersonnalise, Document, Entreprise, FormeJuridique,
    Mediateur, PeriodeRegime, QualificationAcompte, RegimeTva, Taille, TypeDocument,
};
use wasm_bindgen::JsCast;

use crate::api::appeler;
use crate::composants::{Bandeau, Case, Champ, Choix, Modal, Squelette, TitreEcran};
use crate::etat::{Modif, Route, autosave, ctx};
use crate::util::{decimal, focus_id, focus_sel, saisie_opt, valeur_evt, vide_en_none};

/// Champ texte d'une `String` de l'entreprise.
macro_rules! ch {
    ($ent:expr, $label:expr, $e:ident => $place:expr $(; $($attr:tt)*)?) => {
        view! {
            <Champ label=$label etat=$ent
                lire=|$e: &Entreprise| $place.clone()
                ecrire=|$e: &mut Entreprise, v: String| $place = v
                $($($attr)*)? />
        }
    };
}

/// Champ texte d'un `Option<String>` de l'entreprise (vide = absent).
macro_rules! cho {
    ($ent:expr, $label:expr, $e:ident => $place:expr $(; $($attr:tt)*)?) => {
        view! {
            <Champ label=$label etat=$ent
                lire=|$e: &Entreprise| $place.clone().unwrap_or_default()
                ecrire=|$e: &mut Entreprise, v: String| $place = vide_en_none(v)
                $($($attr)*)? />
        }
    };
}

fn forme_cle(f: &FormeJuridique) -> &'static str {
    match f {
        FormeJuridique::MicroEntrepreneur => "micro",
        FormeJuridique::EiReel => "ei",
        FormeJuridique::Eurl => "eurl",
        FormeJuridique::Sarl => "sarl",
        FormeJuridique::Sas => "sas",
        FormeJuridique::Sasu => "sasu",
        FormeJuridique::Sa => "sa",
        FormeJuridique::Autre(_) => "autre",
    }
}

fn forme_depuis(cle: &str, ancienne: &FormeJuridique) -> FormeJuridique {
    match cle {
        "micro" => FormeJuridique::MicroEntrepreneur,
        "ei" => FormeJuridique::EiReel,
        "eurl" => FormeJuridique::Eurl,
        "sarl" => FormeJuridique::Sarl,
        "sas" => FormeJuridique::Sas,
        "sasu" => FormeJuridique::Sasu,
        "sa" => FormeJuridique::Sa,
        _ => match ancienne {
            FormeJuridique::Autre(t) => FormeJuridique::Autre(t.clone()),
            _ => FormeJuridique::Autre(String::new()),
        },
    }
}

fn regime_cle(r: RegimeTva) -> &'static str {
    match r {
        RegimeTva::Franchise => "franchise",
        RegimeTva::ReelNormal => "normal",
        RegimeTva::ReelSimplifie => "simplifie",
    }
}

fn regime_depuis(cle: &str) -> RegimeTva {
    match cle {
        "normal" => RegimeTva::ReelNormal,
        "simplifie" => RegimeTva::ReelSimplifie,
        _ => RegimeTva::Franchise,
    }
}

fn libelle_regime(r: RegimeTva) -> &'static str {
    match r {
        RegimeTva::Franchise => "Franchise en base",
        RegimeTva::ReelNormal => "Réel normal",
        RegimeTva::ReelSimplifie => "Réel simplifié",
    }
}

fn options_regime() -> Vec<(String, String)> {
    [
        RegimeTva::Franchise,
        RegimeTva::ReelNormal,
        RegimeTva::ReelSimplifie,
    ]
    .into_iter()
    .map(|r| (regime_cle(r).to_string(), libelle_regime(r).to_string()))
    .collect()
}

fn aide_regime(r: RegimeTva) -> &'static str {
    match r {
        RegimeTva::Franchise => "Vous ne facturez pas la TVA (petites entreprises).",
        RegimeTva::ReelNormal => "Vous facturez la TVA et la déclarez chaque mois.",
        RegimeTva::ReelSimplifie => {
            "Vous facturez la TVA et la déclarez une fois par an, avec des acomptes."
        }
    }
}

fn coche(ev: &web_sys::Event) -> bool {
    ev.target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        .is_some_and(|i| i.checked())
}

fn adresse_vide() -> Adresse {
    Adresse {
        pays: "FR".into(),
        ..Adresse::default()
    }
}

/// Entreprise vierge de l'assistant : pays par défaut France.
fn entreprise_vierge() -> Entreprise {
    Entreprise {
        adresse_siege: adresse_vide(),
        ..Entreprise::default()
    }
}

// --- Sections -----------------------------------------------------------------------------

#[component]
fn SectionEntreprise(
    ent: RwSignal<Entreprise>,
    surligne: RwSignal<bool>,
    /// Pré-remplissage sans forme sûre : le choix est vidé jusqu'à ce que l'utilisateur choisisse.
    forme_a_choisir: RwSignal<bool>,
    /// Le message « à choisir » est une erreur (après une tentative de continuer, ou dans Profil)
    /// plutôt qu'une aide neutre.
    insister: RwSignal<bool>,
) -> impl IntoView {
    let numero = RwSignal::new(String::new());
    let en_cours = RwSignal::new(false);
    let echec = RwSignal::new(None::<String>);
    let modif = use_context::<Modif>();
    let c = ctx();
    let prerempli = move |_| {
        let n: String = numero
            .get_untracked()
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        en_cours.set(true);
        echec.set(None);
        leptos::task::spawn_local(async move {
            match appeler::<Preremplissage>(
                "rechercher_entreprise",
                serde_json::json!({"numero": n}),
            )
            .await
            {
                Ok(Preremplissage {
                    entreprise: r,
                    forme_trouvee,
                }) => {
                    forme_a_choisir.set(!forme_trouvee);
                    ent.update(|e| {
                        e.denomination = r.denomination;
                        if forme_trouvee {
                            e.forme = r.forme;
                        }
                        e.adresse_siege = r.adresse_siege;
                        e.siren = r.siren;
                        e.siret = r.siret;
                        e.rcs_ville = r.rcs_ville.or(e.rcs_ville.take());
                        e.capital = r.capital.or(e.capital);
                        e.num_tva = r.num_tva.or(e.num_tva.take());
                        e.activite_batiment = e.activite_batiment || r.activite_batiment;
                    });
                    if let Some(m) = modif {
                        m.0.update(|n| *n += 1);
                    }
                    surligne.set(true);
                    crate::util::dans(2000, move || {
                        surligne.try_set(false);
                    });
                    c.toast("Champs pré-remplis : vérifiez-les, ils restent modifiables.");
                }
                Err(m) => echec.set(Some(format!("{m} Continuez en saisissant vous-même."))),
            }
            en_cours.set(false);
        });
    };
    let _ = &c;
    let autre = Memo::new(move |_| ent.with(|e| matches!(e.forme, FormeJuridique::Autre(_))));
    let societe = Memo::new(move |_| ent.with(|e| e.forme.est_societe()));
    let fact_diff = Memo::new(move |_| ent.with(|e| e.adresse_facturation.is_some()));
    view! {
        <fieldset class:surligne=move || surligne.get()>
            <legend>"Votre entreprise"</legend>
            <div class="champ">
                <label for="profil-siren">"SIREN ou SIRET"<span class="requis" aria-hidden="true">" *"</span></label>
                <div class="outils">
                    <input id="profil-siren" inputmode="numeric" aria-required="true"
                        aria-describedby="profil-siren-aide"
                        prop:value=move || ent.with(|e| e.siret.clone().or(e.siren.clone()).unwrap_or_default())
                        on:input=move |ev| {
                            let v = valeur_evt(&ev);
                            numero.set(v.clone());
                            let d: String = v.chars().filter(char::is_ascii_digit).collect();
                            ent.update(|e| {
                                if d.len() == 14 {
                                    e.siren = Some(d[..9].to_string());
                                    e.siret = Some(d);
                                } else {
                                    e.siret = None;
                                    e.siren = vide_en_none(d);
                                }
                            });
                            if let Some(m) = modif { m.0.update(|n| *n += 1); }
                        } />
                    <button class="btn" id="profil-prerempli" disabled=move || en_cours.get() aria-keyshortcuts="Alt+P"
                        on:click=prerempli>
                        {move || if en_cours.get() { "Recherche…" } else { "Pré-remplir" }}" "<kbd>"Alt+P"</kbd>
                    </button>
                </div>
                <div id="profil-siren-aide" class="aide">
                    {move || echec.get().map(|m| view! { <span class="erreur-champ" role="alert">{m}</span> })}
                </div>
            </div>
            <div class="champ">
                <label for="profil-forme">"Forme juridique"<span class="requis" aria-hidden="true">" *"</span></label>
                <select id="profil-forme" aria-required="true"
                    aria-invalid=move || (forme_a_choisir.get() && insister.get()).then_some("true")
                    aria-describedby="profil-forme-aide"
                    prop:value=move || if forme_a_choisir.get() { String::new() } else { ent.with(|e| forme_cle(&e.forme).to_string()) }
                    on:change=move |ev| {
                        let v = valeur_evt(&ev);
                        if v.is_empty() {
                            return;
                        }
                        ent.update(|e| e.forme = forme_depuis(&v, &e.forme));
                        forme_a_choisir.set(false);
                        if let Some(m) = modif { m.0.update(|n| *n += 1); }
                    }>
                    {move || forme_a_choisir.get().then(|| view! { <option value="" selected disabled>"À choisir…"</option> })}
                    {[("micro", "Micro-entrepreneur"), ("ei", "Entreprise individuelle au réel"), ("eurl", "EURL"),
                      ("sarl", "SARL"), ("sas", "SAS"), ("sasu", "SASU"), ("sa", "SA"), ("autre", "Autre")]
                        .into_iter().map(|(v, l)| view! {
                            <option value=v selected=move || !forme_a_choisir.get() && ent.with(|e| forme_cle(&e.forme) == v)>{l}</option>
                        }).collect_view()}
                </select>
                <div id="profil-forme-aide">
                    {move || match (forme_a_choisir.get(), insister.get()) {
                        (true, true) => view! { <div class="erreur-champ" role="alert">{FORME_A_CHOISIR}</div> }.into_any(),
                        (true, false) => view! { <div class="aide">{FORME_A_CHOISIR}</div> }.into_any(),
                        // Une EURL est une SARL et une SASU une SAS : l'INSEE ne les distingue plus.
                        _ if ent.with(|e| matches!(e.forme, FormeJuridique::Sarl | FormeJuridique::Sas)) =>
                            view! { <div class="aide">"Seul associé ? Choisissez EURL ou SASU."</div> }.into_any(),
                        _ => ().into_any(),
                    }}
                </div>
            </div>
            {move || autre.get().then(|| view! {
                <Champ label="Forme juridique (précisez)" etat=ent
                    lire=|e: &Entreprise| match &e.forme { FormeJuridique::Autre(t) => t.clone(), _ => String::new() }
                    ecrire=|e: &mut Entreprise, v: String| e.forme = FormeJuridique::Autre(v) />
            })}
            {ch!(ent, "Dénomination", e => e.denomination; id="profil-denomination" requis=true)}
            {ch!(ent, "Adresse du siège", e => e.adresse_siege.ligne; requis=true)}
            <div class="rangee">
                {ch!(ent, "Code postal", e => e.adresse_siege.code_postal; requis=true)}
                {ch!(ent, "Ville", e => e.adresse_siege.ville; requis=true)}
            </div>
            {move || societe.get().then(|| view! {
                <div class="rangee">
                    {cho!(ent, "Ville du RCS", e => e.rcs_ville; id="profil-rcs" requis=true)}
                    <Champ label="Capital social (€)" etat=ent id="profil-capital" requis=true
                        lire=|e: &Entreprise| saisie_opt(e.capital)
                        ecrire=|e: &mut Entreprise, v: String| e.capital = decimal(&v) />
                </div>
            })}
            <Case label="Adresse de facturation différente" etat=ent
                lire=|e: &Entreprise| e.adresse_facturation.is_some()
                ecrire=|e: &mut Entreprise, v: bool| e.adresse_facturation = v.then(adresse_vide) />
            {move || fact_diff.get().then(|| view! {
                <div class="rangee">
                    <Champ label="Adresse de facturation" etat=ent
                        lire=|e: &Entreprise| e.adresse_facturation.as_ref().map(|a| a.ligne.clone()).unwrap_or_default()
                        ecrire=|e: &mut Entreprise, v: String| if let Some(a) = e.adresse_facturation.as_mut() { a.ligne = v }/>
                    <Champ label="Code postal (facturation)" etat=ent
                        lire=|e: &Entreprise| e.adresse_facturation.as_ref().map(|a| a.code_postal.clone()).unwrap_or_default()
                        ecrire=|e: &mut Entreprise, v: String| if let Some(a) = e.adresse_facturation.as_mut() { a.code_postal = v }/>
                    <Champ label="Ville (facturation)" etat=ent
                        lire=|e: &Entreprise| e.adresse_facturation.as_ref().map(|a| a.ville.clone()).unwrap_or_default()
                        ecrire=|e: &mut Entreprise, v: String| if let Some(a) = e.adresse_facturation.as_mut() { a.ville = v }/>
                </div>
            })}
            <Case label="SIRET en cours d'attribution" etat=ent
                lire=|e: &Entreprise| e.siret_en_cours
                ecrire=|e: &mut Entreprise, v: bool| e.siret_en_cours = v />
        </fieldset>
    }
}

#[component]
fn SectionTva(ent: RwSignal<Entreprise>, periode_libre: bool) -> impl IntoView {
    let modif = use_context::<Modif>();
    let dialogue = RwSignal::new(false);
    let nv_regime = RwSignal::new("normal".to_string());
    let nv_date = RwSignal::new(String::new());
    let libre_m = Memo::new(move |_| periode_libre || ent.with(|e| e.regimes_tva.len() <= 1));
    let libre = move || libre_m.get();
    let ajouter = move |_| {
        if let Ok(depuis) = NaiveDate::parse_from_str(&nv_date.get_untracked(), "%Y-%m-%d") {
            let regime = regime_depuis(&nv_regime.get_untracked());
            ent.update(|e| e.regimes_tva.push(PeriodeRegime { regime, depuis }));
            if let Some(m) = modif {
                m.0.update(|n| *n += 1);
            }
            dialogue.set(false);
        }
    };
    view! {
        <fieldset>
            <legend>"TVA"</legend>
            {move || if libre() {
                view! {
                    <div class="rangee">
                        <Choix label="Régime de TVA" etat=ent id="profil-regime"
                            lire=|e: &Entreprise| e.regimes_tva.last().map(|p| regime_cle(p.regime)).unwrap_or("").to_string()
                            ecrire=|e: &mut Entreprise, v: String| {
                                let r = regime_depuis(&v);
                                match e.regimes_tva.last_mut() {
                                    Some(p) => p.regime = r,
                                    None => e.regimes_tva.push(PeriodeRegime { regime: r, depuis: NaiveDate::default() }),
                                }
                            }
                            options={let mut o = vec![(String::new(), "Choisir…".to_string())]; o.extend(options_regime()); o} />
                        <div class="champ">
                            <label for="profil-regime-date">"Depuis le"<span class="requis" aria-hidden="true">" *"</span></label>
                            <input id="profil-regime-date" type="date" aria-required="true"
                                prop:value=move || ent.with(|e| e.regimes_tva.last().filter(|p| p.depuis != NaiveDate::default())
                                    .map(|p| p.depuis.to_string()).unwrap_or_default())
                                on:input=move |ev| {
                                    if let Ok(d) = NaiveDate::parse_from_str(&valeur_evt(&ev), "%Y-%m-%d") {
                                        ent.update(|e| if let Some(p) = e.regimes_tva.last_mut() { p.depuis = d });
                                        if let Some(m) = modif { m.0.update(|n| *n += 1); }
                                    }
                                } />
                        </div>
                    </div>
                    <p class="aide">
                        {move || ent.with(|e| e.regimes_tva.last().map(|p| aide_regime(p.regime)).unwrap_or(
                            "Franchise en base, réel normal ou réel simplifié : choisissez celui de votre avis d'imposition."))}
                    </p>
                }.into_any()
            } else {
                view! {
                    <div class="champ">
                        <span id="profil-regime">"Historique des régimes"</span>
                        <ul>
                            {ent.with(|e| e.regimes_tva.iter().map(|p| view! {
                                <li>{libelle_regime(p.regime)}" depuis le "{crate::util::date_fr(p.depuis)}</li>
                            }).collect_view())}
                        </ul>
                        <p><button class="btn" on:click=move |_| dialogue.set(true)>"Changer de régime à partir du…"</button></p>
                    </div>
                }.into_any()
            }}
            <div class="rangee">
                {cho!(ent, "N° de TVA intracommunautaire", e => e.num_tva; id="profil-tva-num")}
            </div>
            <Case label="TVA sur les débits" etat=ent
                lire=|e: &Entreprise| e.option_debits
                ecrire=|e: &mut Entreprise, v: bool| e.option_debits = v
                aide="Si vous avez opté pour payer la TVA à la facturation." />
            <Choix label="Taille de l'entreprise" etat=ent
                lire=|e: &Entreprise| match e.taille { Taille::Micro => "micro", Taille::Pme => "pme", Taille::Eti => "eti", Taille::Ge => "ge" }.to_string()
                ecrire=|e: &mut Entreprise, v: String| e.taille = match v.as_str() { "pme" => Taille::Pme, "eti" => Taille::Eti, "ge" => Taille::Ge, _ => Taille::Micro }
                options=vec![("micro".into(), "Micro-entreprise".into()), ("pme".into(), "PME".into()),
                    ("eti".into(), "ETI".into()), ("ge".into(), "Grande entreprise".into())] />
        </fieldset>
        {move || dialogue.get().then(|| view! {
            <Modal titre="Changer de régime de TVA" on_fermer=Callback::new(move |()| dialogue.set(false))>
                <p class="aide">"Le régime actuel est conservé pour les documents antérieurs à cette date."</p>
                <div class="champ">
                    <label for="nv-regime">"Nouveau régime"</label>
                    <select id="nv-regime" data-autofocus on:change=move |ev| nv_regime.set(valeur_evt(&ev))>
                        {options_regime().into_iter().map(|(v, l)| view! { <option value=v.clone() selected=move || nv_regime.get() == v>{l}</option> }).collect_view()}
                    </select>
                </div>
                <div class="champ">
                    <label for="nv-date">"À partir du"</label>
                    <input id="nv-date" type="date" on:input=move |ev| nv_date.set(valeur_evt(&ev)) />
                </div>
                <div class="dialogue-actions">
                    <button class="btn" on:click=move |_| dialogue.set(false)>"Annuler"</button>
                    <button class="btn principal confirmer" disabled=move || nv_date.get().is_empty() on:click=ajouter>"Ajouter la période"</button>
                </div>
            </Modal>
        })}
    }
}

#[component]
fn SectionCoordonnees(ent: RwSignal<Entreprise>) -> impl IntoView {
    let c = ctx();
    let modif = use_context::<Modif>();
    let a_logo = RwSignal::new(false);
    let erreur_logo = RwSignal::new(None::<String>);
    let rafraichir = move || {
        leptos::task::spawn_local(async move {
            if let Ok(b) = appeler::<bool>("a_un_logo", serde_json::json!({})).await {
                a_logo.set(b);
            }
        });
    };
    rafraichir();
    let choisir = move |ev: web_sys::Event| {
        let Some(fichier) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
            .and_then(|i| i.files())
            .and_then(|f| f.get(0))
        else {
            return;
        };
        erreur_logo.set(None);
        leptos::task::spawn_local(async move {
            let lu = wasm_bindgen_futures::JsFuture::from(fichier.array_buffer()).await;
            let Ok(buf) = lu else {
                erreur_logo.set(Some(
                    "Impossible de lire ce fichier : choisissez un autre logo.".into(),
                ));
                return;
            };
            let octets = js_sys::Uint8Array::new(&buf).to_vec();
            let e = ent.get_untracked();
            // Le profil doit exister avant d'y rattacher un logo.
            let r = async {
                appeler::<()>(
                    "enregistrer_entreprise",
                    serde_json::json!({"entreprise": e}),
                )
                .await?;
                appeler::<()>("enregistrer_logo", serde_json::json!({"octets": octets})).await
            }
            .await;
            match r {
                Ok(()) => {
                    a_logo.set(true);
                    c.toast("Logo enregistré.");
                }
                Err(m) => erreur_logo.set(Some(m)),
            }
        });
    };
    let retirer = move |_| {
        leptos::task::spawn_local(async move {
            match appeler::<()>(
                "enregistrer_logo",
                serde_json::json!({"octets": serde_json::Value::Null}),
            )
            .await
            {
                Ok(()) => a_logo.set(false),
                Err(m) => erreur_logo.set(Some(m)),
            }
        });
    };
    let _ = modif;
    view! {
        <fieldset>
            <legend>"Coordonnées et paiement"</legend>
            <div class="rangee">
                {cho!(ent, "Téléphone", e => e.telephone; type_="tel")}
                {cho!(ent, "E-mail", e => e.email; type_="email")}
            </div>
            {cho!(ent, "IBAN", e => e.iban)}
            <div class="champ">
                <label for="profil-logo">"Logo (PNG ou JPEG)"</label>
                <input id="profil-logo" type="file" accept=".png,.jpg,.jpeg" aria-describedby="profil-logo-aide" on:change=choisir />
                <div id="profil-logo-aide" class="aide">
                    {move || a_logo.get().then(|| view! {
                        <span>"Un logo est enregistré. "<button class="lien" on:click=retirer>"Retirer"</button></span>
                    })}
                    {move || erreur_logo.get().map(|m| view! { <span class="erreur-champ" role="alert">{m}</span> })}
                </div>
            </div>
            {cho!(ent, "Conditions générales de vente (référence)", e => e.cgv; multiligne=true)}
        </fieldset>
    }
}

/// Conditions reprises sur chaque nouveau devis ; chaque devis peut ensuite les changer.
#[component]
fn SectionDevis(ent: RwSignal<Entreprise>) -> impl IntoView {
    let avec_acompte = Memo::new(move |_| ent.with(|e| e.devis_defaut.acompte.is_some()));
    view! {
        <fieldset>
            <legend>"Vos devis"</legend>
            <p class="aide">"Repris sur chaque nouveau devis. Vous pouvez les changer sur un devis sans modifier ces valeurs."</p>
            <div class="rangee">
                {cho!(ent, "Délai d'exécution", e => e.devis_defaut.delai_execution; aide="Ex. : « Le jour de l'événement », « Sous 15 jours »")}
                {cho!(ent, "Conditions de paiement", e => e.devis_defaut.conditions_paiement; aide="Ex. : « Solde le jour de la prestation, par virement »")}
                <Champ label="Prix du devis (€, vide = gratuit)" etat=ent
                    lire=|e: &Entreprise| saisie_opt(e.devis_defaut.prix_devis)
                    ecrire=|e: &mut Entreprise, v: String| e.devis_defaut.prix_devis = decimal(&v) />
            </div>
            <div class="rangee">
                <Choix label="Acompte ou arrhes" etat=ent
                    options=vec![("".into(), "Aucun".into()), ("acompte".into(), "Acompte".into()), ("arrhes".into(), "Arrhes".into())]
                    lire=|e: &Entreprise| match e.devis_defaut.acompte.as_ref().map(|a| a.qualification) {
                        Some(QualificationAcompte::Acompte) => "acompte".into(),
                        Some(QualificationAcompte::Arrhes) => "arrhes".into(),
                        None => String::new(),
                    }
                    ecrire=|e: &mut Entreprise, v: String| {
                        let qualification = match v.as_str() {
                            "acompte" => QualificationAcompte::Acompte,
                            "arrhes" => QualificationAcompte::Arrhes,
                            _ => { e.devis_defaut.acompte = None; return; }
                        };
                        let pourcentage = e.devis_defaut.acompte.as_ref().map_or(rust_decimal::Decimal::from(30), |a| a.pourcentage);
                        e.devis_defaut.acompte = Some(Acompte { pourcentage, qualification });
                    }
                    aide="Acompte : le client s'engage, vous aussi. Arrhes : chacun peut renoncer en perdant ou en rendant le double." />
                {move || avec_acompte.get().then(|| view! {
                    <Champ label="Pourcentage du total TTC" etat=ent
                        lire=|e: &Entreprise| e.devis_defaut.acompte.as_ref().map(|a| crate::util::saisie(a.pourcentage)).unwrap_or_default()
                        ecrire=|e: &mut Entreprise, v: String| if let (Some(a), Some(p)) = (e.devis_defaut.acompte.as_mut(), decimal(&v)) { a.pourcentage = p } />
                })}
            </div>
            {cho!(ent, "Conditions", e => e.devis_defaut.conditions; multiligne=true)}
        </fieldset>
    }
}

#[component]
fn SectionActivite(ent: RwSignal<Entreprise>) -> impl IntoView {
    let modif = use_context::<Modif>();
    let notifier = move || {
        if let Some(m) = modif {
            m.0.update(|n| *n += 1);
        }
    };
    macro_rules! assur {
        ($label:expr, $f:ident) => {
            view! { <Champ label=$label etat=ent
                lire=|e: &Entreprise| e.assurance.as_ref().map(|a| a.$f.clone()).unwrap_or_default()
                ecrire=|e: &mut Entreprise, v: String| e.assurance.get_or_insert_with(Assurance::default).$f = v /> }
        };
    }
    let batiment = Memo::new(move |_| ent.with(|e| e.activite_batiment));
    view! {
        <fieldset>
            <legend>"Votre activité"</legend>
            <Case label="Bâtiment, dépannage, réparation ou entretien" etat=ent
                lire=|e: &Entreprise| e.activite_batiment
                ecrire=|e: &mut Entreprise, v: bool| e.activite_batiment = v />
            {move || batiment.get().then(|| view! {
                <div class="rangee">
                    <Champ label="Taux horaire TTC (€)" etat=ent
                        lire=|e: &Entreprise| saisie_opt(e.taux_horaire_ttc)
                        ecrire=|e: &mut Entreprise, v: String| e.taux_horaire_ttc = decimal(&v) />
                    {cho!(ent, "Frais de déplacement", e => e.frais_deplacement)}
                </div>
                <div class="rangee">
                    {assur!("Assureur", assureur)}
                    {assur!("Coordonnées de l'assureur", coordonnees)}
                    {assur!("N° de contrat", contrat)}
                    {assur!("Zone couverte", zone)}
                </div>
            })}
            <div class="rangee">
                <Champ label="Médiateur de la consommation (nom)" etat=ent
                    lire=|e: &Entreprise| e.mediateur.as_ref().map(|m| m.nom.clone()).unwrap_or_default()
                    ecrire=|e: &mut Entreprise, v: String| e.mediateur.get_or_insert_with(Mediateur::default).nom = v />
                <Champ label="Médiateur (site)" etat=ent
                    lire=|e: &Entreprise| e.mediateur.as_ref().map(|m| m.site.clone()).unwrap_or_default()
                    ecrire=|e: &mut Entreprise, v: String| e.mediateur.get_or_insert_with(Mediateur::default).site = v />
            </div>
            {cho!(ent, "Profession réglementée (n°, ordre)", e => e.profession_reglementee)}
            <Case label="Entreprise en liquidation" etat=ent
                lire=|e: &Entreprise| e.en_liquidation
                ecrire=|e: &mut Entreprise, v: bool| e.en_liquidation = v />
            <h3>"Champs personnalisés"</h3>
            <For each=move || 0..ent.with(|e| e.champs_personnalises.len()) key=|i| *i let:i>
                <div class="rangee champ-perso">
                    <div class="champ">
                        <label for=format!("cp-l-{i}")>{format!("Libellé {}", i + 1)}</label>
                        <input id=format!("cp-l-{i}") prop:value=move || ent.with(|e| e.champs_personnalises.get(i).map(|c| c.libelle.clone()).unwrap_or_default())
                            on:input=move |ev| { let v = valeur_evt(&ev); ent.update(|e| if let Some(c) = e.champs_personnalises.get_mut(i) { c.libelle = v }); notifier(); } />
                    </div>
                    <div class="champ">
                        <label for=format!("cp-v-{i}")>{format!("Valeur {}", i + 1)}</label>
                        <input id=format!("cp-v-{i}") prop:value=move || ent.with(|e| e.champs_personnalises.get(i).map(|c| c.valeur.clone()).unwrap_or_default())
                            on:input=move |ev| { let v = valeur_evt(&ev); ent.update(|e| if let Some(c) = e.champs_personnalises.get_mut(i) { c.valeur = v }); notifier(); } />
                    </div>
                    <div class="champ case"><label>
                        <input type="checkbox" prop:checked=move || ent.with(|e| e.champs_personnalises.get(i).is_some_and(|c| c.sur_devis))
                            on:change=move |ev| { let v = coche(&ev); ent.update(|e| if let Some(c) = e.champs_personnalises.get_mut(i) { c.sur_devis = v }); notifier(); } />
                        <span>"Sur les devis"</span></label></div>
                    <div class="champ case"><label>
                        <input type="checkbox" prop:checked=move || ent.with(|e| e.champs_personnalises.get(i).is_some_and(|c| c.sur_factures))
                            on:change=move |ev| { let v = coche(&ev); ent.update(|e| if let Some(c) = e.champs_personnalises.get_mut(i) { c.sur_factures = v }); notifier(); } />
                        <span>"Sur les factures"</span></label></div>
                    <div class="champ"><button class="btn petit" on:click=move |_| {
                        ent.update(|e| { if i < e.champs_personnalises.len() { e.champs_personnalises.remove(i); } });
                        notifier();
                    }>"Retirer"</button></div>
                </div>
            </For>
            <button class="btn" on:click=move |_| {
                ent.update(|e| e.champs_personnalises.push(ChampPersonnalise::default()));
                notifier();
            }>"Ajouter un champ personnalisé"</button>
        </fieldset>
    }
}

// --- Écrans -------------------------------------------------------------------------------

/// Charge le profil, branche l'enregistrement automatique et fournit le compteur de modifications.
fn preparer(
    ent: RwSignal<Entreprise>,
    pret: RwSignal<bool>,
    erreur: RwSignal<Option<String>>,
    forme_a_choisir: RwSignal<bool>,
) -> impl Fn() + Clone + 'static {
    let c = ctx();
    let modif = RwSignal::new(0u64);
    provide_context(Modif(modif));
    // Profil tel que chargé ou dernièrement enregistré : rien à écrire s'il n'a pas changé.
    let reference = StoredValue::new(None::<Entreprise>);
    autosave(c, modif, move || async move {
        let e = ent.get_untracked();
        // Forme non déduite du SIREN : rien n'est enregistré tant qu'elle n'est pas choisie,
        // sinon l'ancienne forme (micro-entrepreneur par défaut) partirait avec le reste.
        if !a_enregistrer(
            &e,
            reference.get_value().as_ref(),
            forme_a_choisir.get_untracked(),
        ) {
            return Ok(false);
        }
        appeler::<()>(
            "enregistrer_entreprise",
            serde_json::json!({ "entreprise": e }),
        )
        .await?;
        reference.set_value(Some(e.clone()));
        c.entreprise.set(Some(e));
        Ok(true)
    });
    move || {
        leptos::task::spawn_local(async move {
            match appeler::<Option<Entreprise>>("lire_entreprise", serde_json::json!({})).await {
                Ok(e) => {
                    let e = e.unwrap_or_else(entreprise_vierge);
                    reference.set_value(Some(e.clone()));
                    ent.set(e);
                    erreur.set(None);
                    pret.set(true);
                }
                Err(m) => erreur.set(Some(m)),
            }
        });
    }
}

/// Étape de l'assistant et identifiant du champ pour une anomalie de profil.
fn cible_anomalie(id: &str) -> (u8, &'static str) {
    match id {
        "F-10" => (1, "profil-denomination"),
        "F-12" => (1, "profil-siren"),
        "F-13" => (1, "profil-rcs"),
        "F-14" => (1, "profil-capital"),
        "F-16" => (2, "profil-tva-num"),
        "F-19" => (4, "profil-activite"),
        _ => (4, "profil-activite"),
    }
}

/// Ce qui manque au profil, calculé par le domaine sur un document vide.
#[component]
fn Recap(on_aller: Callback<String>) -> impl IntoView {
    let c = ctx();
    let anomalies = RwSignal::new(Vec::<Anomalie>::new());
    let charger = move || {
        let doc = Document {
            type_document: TypeDocument::Facture,
            date_emission: c.aujourdhui.get_untracked(),
            ..Document::default()
        };
        leptos::task::spawn_local(async move {
            if let Ok(a) = appeler::<Vec<Anomalie>>(
                "controler_document",
                serde_json::json!({ "document": doc }),
            )
            .await
            {
                let _ = anomalies.try_set(
                    a.into_iter()
                        .filter(|x| {
                            matches!(
                                x.id.as_str(),
                                "F-10" | "F-12" | "F-13" | "F-14" | "F-16" | "F-19" | "D-04"
                            )
                        })
                        .collect(),
                );
            }
        });
    };
    Effect::new(move |_| {
        c.indicateur.track();
        charger();
    });
    view! {
        <section aria-labelledby="recap-titre">
            <h2 id="recap-titre">"Ce qu'il reste à compléter"</h2>
            {move || if anomalies.get().is_empty() {
                view! { <p class="succes-texte">"Rien ne manque : le profil est complet."</p> }.into_any()
            } else {
                view! {
                    <ul>
                        {anomalies.get().into_iter().map(|a| {
                            let id = a.id.clone();
                            view! {
                                <li><button class="lien" on:click=move |_| on_aller.run(id.clone())>{a.message.clone()}</button>
                                    " "<span class="cle">{a.id}</span></li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
        </section>
    }
}

#[component]
pub fn Profil() -> impl IntoView {
    let ent = RwSignal::new(Entreprise::default());
    let pret = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    let surligne = RwSignal::new(false);
    let forme_a_choisir = RwSignal::new(false);
    let charger = preparer(ent, pret, erreur, forme_a_choisir);
    charger();
    let c = ctx();
    let aller = Callback::new(move |id: String| focus_id(cible_anomalie(&id).1.to_string()));
    crate::util::ecouter_fenetre(leptos::ev::keydown, move |ev| {
        if ev.alt_key() && ev.key().eq_ignore_ascii_case("p") {
            ev.prevent_default();
            if let Some(b) = crate::util::document_html()
                .and_then(|d| d.get_element_by_id("profil-prerempli"))
                .and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok())
            {
                b.click();
            }
        }
    });
    let _ = c;
    view! {
        <TitreEcran titre="Profil de l'entreprise" sous=true />
        <Bandeau erreur reessayer=Callback::new(move |()| charger()) />
        {move || if !pret.get() {
            (erreur.get().is_none()).then(|| view! { <Squelette /> }).into_any()
        } else {
            view! {
                <Recap on_aller=aller />
                <div id="profil-activite"></div>
                <SectionEntreprise ent surligne forme_a_choisir insister=RwSignal::new(true) />
                <SectionTva ent periode_libre=false />
                <SectionCoordonnees ent />
                <SectionActivite ent />
                <SectionDevis ent />
                <crate::ecrans::apparence::SectionApparence ent />
            }.into_any()
        }}
    }
}

#[component]
pub fn Assistant() -> impl IntoView {
    let c = ctx();
    let ent = RwSignal::new(entreprise_vierge());
    let pret = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    let surligne = RwSignal::new(false);
    let etape = RwSignal::new(1u8);
    let forme_a_choisir = RwSignal::new(false);
    // « Continuer » essayé sans forme : le message devient une erreur.
    let insister = RwSignal::new(false);
    let charger = preparer(ent, pret, erreur, forme_a_choisir);
    charger();
    let suivant = move || {
        if let Some(champ) = etape_bloquee(etape.get_untracked(), forme_a_choisir.get_untracked()) {
            insister.set(true);
            focus_id(champ.into());
            return;
        }
        etape.update(|e| *e = (*e + 1).min(5));
        focus_etape();
    };
    let precedent = move || {
        etape.update(|e| *e = e.saturating_sub(1).max(1));
        focus_etape();
    };
    let terminer = move || {
        c.entreprise.set(Some(ent.get_untracked()));
        c.aller(Route::Documents);
    };
    let aller = Callback::new(move |id: String| {
        let (e, champ) = cible_anomalie(&id);
        etape.set(e);
        focus_id(champ.to_string());
    });
    crate::util::ecouter_fenetre(leptos::ev::keydown, move |ev| {
        if ev.alt_key() && ev.key().eq_ignore_ascii_case("p") && etape.get_untracked() == 1 {
            ev.prevent_default();
            if let Some(b) = crate::util::document_html()
                .and_then(|d| d.get_element_by_id("profil-prerempli"))
                .and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok())
            {
                b.click();
            }
        }
    });
    let touche = move |ev: web_sys::KeyboardEvent| {
        if ev.key() != "Enter" || etape.get_untracked() >= 5 {
            return;
        }
        let sur_champ = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
            .is_some_and(|i| !matches!(i.type_().as_str(), "checkbox" | "file" | "button"));
        if sur_champ && etape.get_untracked() < 4 {
            // Entrée dans un champ passe à l'étape suivante seulement depuis le dernier champ.
            let dernier = ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|el| {
                    el.closest("fieldset").ok().flatten().is_some_and(|f| {
                        f.query_selector_all("input:not([type=checkbox]):not([type=file])")
                            .ok()
                            .and_then(|l| l.item(l.length().saturating_sub(1)))
                            .is_some_and(|n| {
                                ev.target()
                                    .is_some_and(|t| t.dyn_ref::<web_sys::Node>() == Some(&n))
                            })
                    })
                });
            if dernier {
                ev.prevent_default();
                suivant();
            }
        }
    };
    view! {
        <header class="entete-ecran"><h1 id="titre-ecran" tabindex="-1">"Bienvenue dans Ristréo"</h1></header>
        <p class="doux">"Votre profil en deux minutes. Tout est modifiable plus tard dans Profil ; l'envoi des documents sera bloqué tant que ce profil est incomplet."</p>
        <Bandeau erreur reessayer=Callback::new(move |()| charger()) />
        {move || if !pret.get() {
            (erreur.get().is_none()).then(|| view! { <Squelette /> }).into_any()
        } else {
            view! {
                <p class="etapes" aria-live="polite">
                    {move || if etape.get() <= 4 { format!("Étape {} sur 4", etape.get()) } else { "Récapitulatif".to_string() }}
                </p>
                <div class="etape" on:keydown=touche>
                    {move || match etape.get() {
                        1 => view! { <SectionEntreprise ent surligne forme_a_choisir insister /> }.into_any(),
                        2 => view! { <SectionTva ent periode_libre=true /> }.into_any(),
                        3 => view! { <SectionCoordonnees ent /> }.into_any(),
                        4 => view! { <div id="profil-activite"></div><SectionActivite ent /> }.into_any(),
                        _ => view! { <Recap on_aller=aller /> }.into_any(),
                    }}
                </div>
                <div class="dialogue-actions assistant-actions">
                    {move || (etape.get() >= 2).then(|| view! {
                        <button class="btn" on:click=move |_| terminer()>"Terminer plus tard"</button>
                    })}
                    {move || (etape.get() > 1).then(|| view! {
                        <button class="btn" on:click=move |_| precedent()>"Précédent"</button>
                    })}
                    {move || if etape.get() < 5 {
                        view! { <button class="btn principal" on:click=move |_| suivant()>"Continuer"</button> }.into_any()
                    } else {
                        view! { <button class="btn principal" on:click=move |_| terminer()>"Commencer"</button> }.into_any()
                    }}
                </div>
            }.into_any()
        }}
    }
}

/// Réponse de la commande `rechercher_entreprise`.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preremplissage {
    entreprise: Entreprise,
    forme_trouvee: bool,
}

const FORME_A_CHOISIR: &str = "Choisissez votre forme juridique : le numéro SIREN ne suffit pas à la connaître. Elle détermine les mentions de vos devis et factures.";

/// Profil à écrire : changé depuis la référence, et pas de forme juridique encore à choisir.
fn a_enregistrer(e: &Entreprise, reference: Option<&Entreprise>, forme_a_choisir: bool) -> bool {
    !forme_a_choisir && reference != Some(e)
}

/// Assistant : champ qui empêche de quitter l'étape (son identifiant), ou `None`. Une forme
/// juridique non déduite du SIREN doit être choisie : elle décide des mentions (EI, capital, RCS).
fn etape_bloquee(etape: u8, forme_a_choisir: bool) -> Option<&'static str> {
    (etape == 1 && forme_a_choisir).then_some("profil-forme")
}

fn focus_etape() {
    focus_sel(".etape input, .etape select, .etape h2");
}

#[cfg(test)]
mod tests {
    use super::{a_enregistrer, etape_bloquee};
    use ristreo_domaine::{Entreprise, FormeJuridique};

    #[test]
    fn forme_a_choisir_rien_n_est_enregistre() {
        // Pré-remplissage sans forme : la forme par défaut (micro) ne doit pas partir.
        let vierge = Entreprise::default();
        let prerempli = Entreprise {
            denomination: "Société européenne".into(),
            ..Entreprise::default()
        };
        assert!(!a_enregistrer(&prerempli, Some(&vierge), true));
        assert!(a_enregistrer(&prerempli, Some(&vierge), false));
        // Rien de changé : rien à écrire.
        assert!(!a_enregistrer(&vierge, Some(&vierge), false));
        let sas = Entreprise {
            forme: FormeJuridique::Sas,
            ..prerempli
        };
        assert!(a_enregistrer(&sas, None, false));
    }

    #[test]
    fn assistant_refuse_d_avancer_sans_forme_juridique() {
        assert_eq!(etape_bloquee(1, true), Some("profil-forme"));
        assert_eq!(etape_bloquee(1, false), None);
        // Les étapes suivantes ne dépendent pas de la forme (on ne les atteint pas sans elle).
        assert_eq!(etape_bloquee(2, true), None);
    }
}
