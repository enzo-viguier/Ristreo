//! Règles datées, séries de numérotation, intégrité du journal.

use chrono::NaiveDate;
use leptos::prelude::*;
use ristreo_domaine::{Regle, Serie, Source};

use crate::api::appeler;
use crate::composants::{Bandeau, Modal, Squelette, TitreEcran};
use crate::etat::{Route, ctx};
use crate::fiches::{fiche, theme};
use crate::util::{date_fr, norm, valeur_evt};

const AIDE_C: &str =
    "Valeur non vérifiée : à confirmer avec un professionnel ou la source officielle";

fn en_vigueur(r: &Regle, jour: NaiveDate) -> bool {
    r.valide_du <= jour && r.valide_au.is_none_or(|f| f >= jour)
}

fn nom_serie(code: &str) -> String {
    match code {
        "F" => "Factures (F)".into(),
        "A" => "Avoirs (A) — utilisée à partir du J2".into(),
        "D" => "Devis (D)".into(),
        autre => format!("Série {autre}"),
    }
}

/// Conséquence d'une règle sans valeur (texte d'interface : ce que l'outil bloque).
fn consequence(cle: &str) -> &'static str {
    if cle.starts_with("taux.penalites_") {
        "vos factures à des professionnels ne pourront plus être validées"
    } else {
        "les documents qui l'utilisent ne pourront plus être validés"
    }
}

/// Ouvre une source officielle dans le navigateur (adresse vérifiée par l'application).
fn ouvrir_source(url: &'static str) {
    leptos::task::spawn_local(async move {
        let _ = appeler::<()>("ouvrir_source", serde_json::json!({ "url": url })).await;
    });
}

#[component]
fn LienSource(url: Option<&'static str>) -> impl IntoView {
    url.map(|u| {
        view! {
            <button class="lien" title=u on:click=move |_| ouvrir_source(u)>
                "Source officielle"<span aria-hidden="true">" ↗"</span>
            </button>
        }
    })
}

/// Ton de la ligne des règles à renouveler (écran Documents).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ton {
    /// Plus de 7 jours avant le changement : masquable jusqu'au lendemain.
    Neutre,
    /// 7 jours ou moins.
    Orange,
    /// Une valeur manque déjà : la facturation est bloquée.
    Rouge,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EtatLigne {
    pub ton: Ton,
    pub nombre: usize,
    /// Premier jour sans valeur (lendemain de la fin de validité la plus proche).
    pub date: NaiveDate,
    /// Jours restants avant `date` (négatif ou nul : déjà passée).
    pub jours: i64,
}

/// État de la ligne : aucune règle à renouveler, rien à afficher.
pub fn etat_ligne(liste: &[(String, NaiveDate)], jour: NaiveDate) -> Option<EtatLigne> {
    let lendemain = |fin: NaiveDate| fin.succ_opt().unwrap_or(fin);
    let bloquees: Vec<NaiveDate> = liste
        .iter()
        .filter(|(_, fin)| *fin < jour)
        .map(|(_, f)| lendemain(*f))
        .collect();
    let (nombre, date) = if bloquees.is_empty() {
        (liste.len(), liste.iter().map(|(_, f)| lendemain(*f)).min()?)
    } else {
        (bloquees.len(), *bloquees.iter().min()?)
    };
    let jours = (date - jour).num_days();
    let ton = if !bloquees.is_empty() {
        Ton::Rouge
    } else if jours <= 7 {
        Ton::Orange
    } else {
        Ton::Neutre
    };
    Some(EtatLigne {
        ton,
        nombre,
        date,
        jours,
    })
}

const MOIS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// « 1er janvier 2027 », « 15 mars 2027 ».
pub fn date_longue(d: NaiveDate) -> String {
    use chrono::Datelike;
    let jour = if d.day() == 1 {
        "1er".to_string()
    } else {
        d.day().to_string()
    };
    format!("{jour} {} {}", MOIS[d.month0() as usize], d.year())
}

/// « 1er janv. », « 15 mars » : badge de la barre latérale.
pub fn date_courte(d: NaiveDate) -> String {
    use chrono::Datelike;
    let mois = MOIS[d.month0() as usize];
    let mois = if mois.chars().count() > 5 {
        format!("{}.", mois.chars().take(4).collect::<String>())
    } else {
        mois.to_string()
    };
    let jour = if d.day() == 1 {
        "1er".to_string()
    } else {
        d.day().to_string()
    };
    format!("{jour} {mois}")
}

/// Date d'une règle `date.*` à `jour`, lue dans les règles chargées (aucune date en dur).
pub fn date_regle(regles: &[Regle], cle: &str, jour: NaiveDate) -> Option<NaiveDate> {
    ristreo_domaine::Regles::new(regles.to_vec())
        .date(cle, jour)
        .ok()
}

/// « depuis le 1er septembre 2026 » ou « à partir du 1er septembre 2027 », selon le jour.
pub fn depuis_ou_a_partir(date: NaiveDate, jour: NaiveDate) -> String {
    if date <= jour {
        format!("depuis le {}", date_longue(date))
    } else {
        format!("à partir du {}", date_longue(date))
    }
}

/// Phrase de la ligne. L'urgence est dans le texte, pas seulement dans la couleur.
pub fn texte_ligne(e: &EtatLigne) -> String {
    let (valeur, legale) = if e.nombre > 1 {
        ("valeurs", "légales")
    } else {
        ("valeur", "légale")
    };
    let date = date_longue(e.date);
    match e.ton {
        Ton::Rouge => {
            let verbe = if e.nombre > 1 { "manquent" } else { "manque" };
            format!(
                "Facturation bloquée : {} {valeur} {legale} {verbe} depuis le {date}.",
                e.nombre
            )
        }
        Ton::Orange | Ton::Neutre => {
            let verbe = if e.nombre > 1 { "changent" } else { "change" };
            let quand = match (e.ton, e.jours) {
                (Ton::Orange, 1) => format!("demain, le {date}"),
                (Ton::Orange, j) if j <= 0 => format!("aujourd'hui, le {date}"),
                (Ton::Orange, j) => format!("dans {j} jours, le {date}"),
                _ => format!("le {date}"),
            };
            format!("{} {valeur} {legale} {verbe} {quand}.", e.nombre)
        }
    }
}

/// Ligne masquée jusqu'au lendemain : seulement en ton neutre.
pub fn ligne_masquee(e: &EtatLigne, masquee_le: &str, jour: NaiveDate) -> bool {
    e.ton == Ton::Neutre && masquee_le == jour.to_string()
}

/// Ligne des règles à renouveler (écran Documents) : une phrase, le détail est dans Règles.
#[component]
pub fn BandeauRegles() -> impl IntoView {
    let c = ctx();
    move || {
        let jour = c.aujourdhui.get();
        let Some(e) = c.renouveler.with(|l| etat_ligne(l, jour)) else {
            return ().into_any();
        };
        if ligne_masquee(&e, &c.regles_masquees.get(), jour) {
            return ().into_any();
        }
        let classe = match e.ton {
            Ton::Neutre => "ligne-regles",
            Ton::Orange => "ligne-regles orange",
            Ton::Rouge => "ligne-regles bloque",
        };
        let maj = c.maj.get();
        let suite = match &maj {
            Some(m) if e.ton == Ton::Rouge => format!(
                " La version {} de Ristréo est disponible : ses nouveautés indiquent si elle les apporte.",
                m.version
            ),
            Some(m) => format!(" La version {} de Ristréo est disponible.", m.version),
            None => " Une mise à jour de Ristréo les apportera.".to_string(),
        };
        let masquer = move |_| {
            let j = c.aujourdhui.get_untracked().to_string();
            crate::util::pref_ecrire("ristreo.bandeau_regles", &j);
            c.regles_masquees.set(j);
            // La ligne disparaît avec le bouton : le focus va au titre de l'écran.
            crate::util::focus_id("titre-ecran".into());
        };
        view! {
            <p class=classe role=if e.ton == Ton::Rouge { "alert" } else { "status" }>
                <span>{texte_ligne(&e)}{suite}</span>
                <span class="actions">
                    {maj.is_some().then(|| view! {
                        <button class="btn petit" on:click=move |_| crate::mise_a_jour::montrer(c)>"Voir la mise à jour"</button>
                    })}
                    <button class="btn petit" on:click=move |_| c.aller(Route::Regles(None))>"Voir"</button>
                    {(e.ton == Ton::Neutre && maj.is_none()).then(|| view! {
                        <button class="lien" on:click=masquer>"Masquer jusqu'à demain"</button>
                    })}
                </span>
            </p>
        }.into_any()
    }
}

/// Détail des règles à renouveler (écran Règles) : une ligne par règle. Ces valeurs arrivent avec
/// les mises à jour de Ristréo ; la saisie manuelle reste possible si la mise à jour tarde.
/// Après la fin de validité, la facturation est bloquée (`role="alert"`).
#[component]
pub fn DetailRegles() -> impl IntoView {
    let c = ctx();
    move || {
        let liste = c.renouveler.get();
        if liste.is_empty() {
            return ().into_any();
        }
        let jour = c.aujourdhui.get();
        let lendemain = |fin: NaiveDate| fin.succ_opt().unwrap_or(fin);
        let bloque = liste.iter().any(|(_, fin)| *fin < jour);
        let echeance = liste
            .iter()
            .map(|(_, f)| lendemain(*f))
            .min()
            .unwrap_or(jour);
        let titre = if bloque {
            "Facturation bloquée : des valeurs légales manquent".to_string()
        } else {
            format!("Des valeurs légales changent le {}", date_fr(echeance))
        };
        view! {
            <section class="bandeau-regles" class:bloque=bloque role=bloque.then_some("alert") aria-label="Règles à renouveler">
                <h2>{titre}</h2>
                {match c.maj.get() {
                    Some(m) => view! {
                        <p>"Ces valeurs sont fixées par l'administration et changent régulièrement. "
                            <strong>{format!("La version {} de Ristréo est disponible", m.version)}</strong>
                            " : ses nouveautés indiquent si elle apporte ces valeurs. "
                            <button class="btn petit" on:click=move |_| crate::mise_a_jour::montrer(c)>"Voir la mise à jour"</button></p>
                    }.into_any(),
                    None => view! {
                        <p>"Ces valeurs sont fixées par l'administration et changent régulièrement. "
                            <strong>"Une mise à jour de Ristréo les apportera"</strong>
                            " : installez-la dès qu'elle vous est proposée. Si elle tarde, vous pouvez saisir la valeur vous-même depuis la source officielle."</p>
                    }.into_any(),
                }}
                <ul>
                    {liste.into_iter().map(|(cle, fin)| {
                        let l = lendemain(fin);
                        let f = fiche(&cle);
                        let detail = if fin < jour {
                            format!("plus de valeur depuis le {} : {}.", date_fr(l), consequence(&cle))
                        } else {
                            format!("sans nouvelle valeur au {}, {}.", date_fr(l), consequence(&cle))
                        };
                        view! {
                            <li>
                                <span><strong>{f.nom}</strong>" — "{detail}</span>
                                <span class="actions">
                                    <LienSource url=f.source />
                                    <button class="btn petit" on:click=move |_| c.aller(Route::Regles(Some((cle.clone(), l))))>
                                        "Saisir moi-même"
                                    </button>
                                </span>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            </section>
        }.into_any()
    }
}

/// Valeurs d'une clé : celle en vigueur (la plus récente commencée, à égalité la dernière
/// ajoutée, comme le domaine) et les autres périodes.
struct GroupeRegle {
    cle: String,
    actuelle: Option<Regle>,
    autres: Vec<Regle>,
}

fn grouper(regles: Vec<Regle>, jour: NaiveDate) -> Vec<GroupeRegle> {
    let mut groupes: Vec<GroupeRegle> = Vec::new();
    for r in regles {
        let i = match groupes.iter().position(|g| g.cle == r.cle) {
            Some(i) => i,
            None => {
                groupes.push(GroupeRegle {
                    cle: r.cle.clone(),
                    actuelle: None,
                    autres: vec![],
                });
                groupes.len() - 1
            }
        };
        let g = &mut groupes[i];
        let remplace = en_vigueur(&r, jour)
            && g.actuelle
                .as_ref()
                .is_none_or(|a| r.valide_du >= a.valide_du);
        if remplace {
            if let Some(a) = g.actuelle.replace(r) {
                g.autres.push(a);
            }
        } else {
            g.autres.push(r);
        }
    }
    for g in &mut groupes {
        g.autres.sort_by_key(|r| std::cmp::Reverse(r.valide_du));
    }
    groupes.sort_by(|a, b| {
        theme(&a.cle)
            .0
            .cmp(&theme(&b.cle).0)
            .then(fiche(&a.cle).nom.cmp(&fiche(&b.cle).nom))
    });
    groupes
}

fn periode(r: &Regle) -> String {
    match r.valide_au {
        Some(f) => format!("du {} au {}", date_fr(r.valide_du), date_fr(f)),
        None => format!("depuis le {}", date_fr(r.valide_du)),
    }
}

fn badge_source(s: &Source) -> AnyView {
    match s {
        Source::V => ().into_any(),
        Source::Utilisateur => {
            view! { <span class="badge-doux">"Saisie par vous"</span> }.into_any()
        }
        Source::C => {
            view! { <span class="badge-c" title=AIDE_C>"[C] À confirmer"</span> }.into_any()
        }
    }
}

/// Valeur telle qu'imprimée : `\n` des lots rendus en retours à la ligne.
fn valeur_lisible(v: &str) -> String {
    v.replace("\\n", "\n")
}

#[component]
pub fn Regles(ouvrir: Option<(String, NaiveDate)>) -> impl IntoView {
    let c = ctx();
    let regles = RwSignal::new(None::<Vec<Regle>>);
    let series = RwSignal::new(Vec::<Serie>::new());
    let erreur = RwSignal::new(None::<String>);
    let version = RwSignal::new(0u64);
    let recherche = RwSignal::new(String::new());
    let seulement_c = RwSignal::new(false);
    let avance = RwSignal::new(ouvrir.is_some());
    let ajout = RwSignal::new(ouvrir);
    let reprise = RwSignal::new(None::<String>);
    let integrite = RwSignal::new(None::<Result<usize, String>>);

    Effect::new(move |_| {
        version.track();
        leptos::task::spawn_local(async move {
            match appeler::<Vec<Regle>>("regles", serde_json::json!({})).await {
                Ok(l) => {
                    c.regles.set(l.clone());
                    let _ = regles.try_set(Some(l));
                    let _ = erreur.try_set(None);
                }
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
            if let Ok(s) = appeler::<Vec<Serie>>("series", serde_json::json!({})).await {
                let _ = series.try_set(s);
            }
        });
    });

    let groupes = move || {
        let q = norm(recherche.get().trim());
        let jour = c.aujourdhui.get();
        grouper(regles.get().unwrap_or_default(), jour)
            .into_iter()
            .filter(|g| {
                !seulement_c.get() || g.actuelle.as_ref().is_some_and(|r| r.source == Source::C)
            })
            .filter(|g| {
                let f = fiche(&g.cle);
                q.is_empty()
                    || norm(&g.cle).contains(&q)
                    || norm(&f.nom).contains(&q)
                    || norm(f.explication).contains(&q)
                    || g.actuelle
                        .as_ref()
                        .is_some_and(|r| norm(&r.valeur).contains(&q))
            })
            .collect::<Vec<_>>()
    };

    view! {
        <TitreEcran titre="Règles" />
        <DetailRegles />
        <p class="intro-regles">"Les valeurs légales que Ristréo applique à vos devis et factures : taux, seuils, mentions imprimées. "
            <strong>"Elles sont fournies et mises à jour avec Ristréo : vous n'avez rien à remplir."</strong>
            " Une valeur n'est jamais modifiée : une nouvelle valeur s'ajoute, avec sa date, et les documents déjà faits gardent l'ancienne."</p>
        <Bandeau erreur reessayer=Callback::new(move |()| version.update(|v| *v += 1)) />
        <div class="outils">
            <input type="search" data-recherche aria-label="Rechercher une règle" placeholder="Rechercher (/)"
                prop:value=move || recherche.get() on:input=move |ev| recherche.set(valeur_evt(&ev)) />
            <label class="inline"><input type="checkbox" prop:checked=move || seulement_c.get()
                on:change=move |ev| seulement_c.set(ev_coche(&ev)) />" Seulement à confirmer "
                <span class="badge-c" title=AIDE_C>"[C]"</span></label>
            <label class="inline"><input type="checkbox" prop:checked=move || avance.get()
                on:change=move |ev| avance.set(ev_coche(&ev)) />" Saisie manuelle (avancé)"</label>
        </div>
        {move || if regles.get().is_none() {
            erreur.get().is_none().then(|| view! { <Squelette /> }).into_any()
        } else {
            let jour = c.aujourdhui.get();
            let liste = groupes();
            if liste.is_empty() {
                return view! { <p class="doux">"Aucune règle ne correspond."</p> }.into_any();
            }
            let mut blocs = vec![];
            let mut dernier = usize::MAX;
            for g in liste {
                let (rang, nom_theme) = theme(&g.cle);
                if rang != dernier {
                    blocs.push(view! { <h2 class="regles-groupe">{nom_theme}</h2> }.into_any());
                    dernier = rang;
                }
                let f = fiche(&g.cle);
                let cle = g.cle.clone();
                let n_autres = g.autres.len();
                blocs.push(view! {
                    <article class="fiche-regle">
                        <div class="fiche-tete">
                            <h3>{f.nom}</h3>
                            {g.actuelle.as_ref().map(|r| badge_source(&r.source))}
                        </div>
                        {(!f.explication.is_empty()).then(|| view! { <p class="doux">{f.explication}</p> })}
                        {match &g.actuelle {
                            Some(r) => view! {
                                <div class="valeur-regle">{valeur_lisible(&r.valeur)}</div>
                                <p class="periode">{format!("En vigueur {}", periode(r))}</p>
                            }.into_any(),
                            None => view! { <p class="erreur-champ">"Aucune valeur en vigueur aujourd'hui."</p> }.into_any(),
                        }}
                        <div class="fiche-actions">
                            <LienSource url=f.source />
                            {move || avance.get().then(|| {
                                let cle = cle.clone();
                                view! {
                                    <span class="cle">{cle.clone()}</span>
                                    <button class="btn petit" on:click=move |_| ajout.set(Some((cle.clone(), jour)))>"Ajouter une valeur"</button>
                                }
                            })}
                        </div>
                        {(n_autres > 0).then(|| view! {
                            <details class="historique">
                                <summary>{format!("Autres périodes ({n_autres})")}</summary>
                                <ul>
                                    {g.autres.iter().map(|r| view! {
                                        <li><span class="periode">{periode(r)}</span>" : "{valeur_lisible(&r.valeur)}" "{badge_source(&r.source)}</li>
                                    }).collect_view()}
                                </ul>
                            </details>
                        })}
                    </article>
                }.into_any());
            }
            view! { <div class="liste-regles">{blocs}</div> }.into_any()
        }}
        <section>
            <h2 class="regles-groupe">"Numérotation"</h2>
            <table class="liste">
                <thead><tr><th scope="col">"Série"</th><th scope="col" class="num">"Prochain numéro"</th><th scope="col">"Dernier document"</th><th scope="col"><span class="sr-only">"Action"</span></th></tr></thead>
                <tbody>
                    {move || series.get().into_iter().map(|s| {
                        let code = s.code.clone();
                        view! {
                            <tr>
                                <td>{nom_serie(&s.code)}</td>
                                <td class="num">{s.prochain}</td>
                                <td>{s.derniere_date.map(date_fr).unwrap_or_else(|| "—".into())}</td>
                                <td>{if s.premier_fixe {
                                    view! { <span class="doux">"Premier numéro fixé"</span> }.into_any()
                                } else if s.derniere_date.is_none() {
                                    view! { <button class="btn petit" on:click=move |_| reprise.set(Some(code.clone()))>"Reprendre une numérotation existante"</button> }.into_any()
                                } else { ().into_any() }}</td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
        </section>
        <section class="pied">
            <button class="btn" on:click=move |_| {
                integrite.set(None);
                leptos::task::spawn_local(async move {
                    let r = appeler::<usize>("verifier_journal", serde_json::json!({})).await;
                    let _ = integrite.try_set(Some(r));
                });
            }>"Vérifier l'intégrité du journal"</button>
            {move || integrite.get().map(|r| match r {
                Ok(n) => view! { <p class="succes-texte" role="status">{format!("Journal intact : {n} entrées")}</p> }.into_any(),
                Err(m) => view! { <p class="erreur-champ" role="alert">{m}</p> }.into_any(),
            })}
        </section>
        {move || ajout.get().filter(|_| regles.with(|r| r.is_some())).map(|(cle, du)| view! { <DialogueRegle cle du fermer=Callback::new(move |()| ajout.set(None))
            fait=Callback::new(move |()| { ajout.set(None); version.update(|v| *v += 1); }) regles /> })}
        {move || reprise.get().map(|code| view! { <DialogueReprise code fermer=Callback::new(move |()| reprise.set(None))
            fait=Callback::new(move |()| { reprise.set(None); version.update(|v| *v += 1); }) /> })}
    }
}

pub fn ev_coche(ev: &web_sys::Event) -> bool {
    use wasm_bindgen::JsCast;
    ev.target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        .is_some_and(|i| i.checked())
}

#[component]
fn DialogueRegle(
    cle: String,
    du: NaiveDate,
    fermer: Callback<()>,
    fait: Callback<()>,
    regles: RwSignal<Option<Vec<Regle>>>,
) -> impl IntoView {
    let c = ctx();
    let jour = c.aujourdhui.get_untracked();
    let actuelle = grouper(regles.get_untracked().unwrap_or_default(), jour)
        .into_iter()
        .find(|g| g.cle == cle)
        .and_then(|g| g.actuelle)
        .map(|r| valeur_lisible(&r.valeur))
        .unwrap_or_else(|| "—".into());
    let f = fiche(&cle);
    let valeur = RwSignal::new(String::new());
    let du = RwSignal::new(du.to_string());
    let au = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let cle2 = cle.clone();
    let valider = move |_| {
        let Ok(valide_du) = NaiveDate::parse_from_str(&du.get_untracked(), "%Y-%m-%d") else {
            erreur.set(Some(
                "Indiquez la date à partir de laquelle la valeur s'applique.".into(),
            ));
            return;
        };
        let r = Regle {
            cle: cle2.clone(),
            valide_du,
            valide_au: NaiveDate::parse_from_str(&au.get_untracked(), "%Y-%m-%d").ok(),
            valeur: valeur.get_untracked(),
            source: Source::Utilisateur,
        };
        leptos::task::spawn_local(async move {
            match appeler::<()>("ajouter_regle", serde_json::json!({"regle": r})).await {
                Ok(()) => fait.run(()),
                Err(m) => {
                    let _ = erreur.try_set(Some(m));
                }
            }
        });
    };
    view! {
        <Modal titre="Saisir une nouvelle valeur" on_fermer=fermer>
            <p><strong>{f.nom}</strong>" "<span class="cle">{cle.clone()}</span></p>
            {(!f.explication.is_empty()).then(|| view! { <p class="doux">{f.explication}</p> })}
            <p class="aide">"Valeur actuelle : "<strong class="valeur-regle-inline">{actuelle}</strong>" "<LienSource url=f.source /></p>
            <div class="champ"><label for="rg-valeur">"Nouvelle valeur"<span class="requis" aria-hidden="true">" *"</span></label>
                <input id="rg-valeur" data-autofocus aria-required="true" aria-describedby="rg-valeur-aide" prop:value=move || valeur.get() on:input=move |ev| valeur.set(valeur_evt(&ev)) />
                <div id="rg-valeur-aide" class="aide">"Recopiez la valeur publiée, au même format que la valeur actuelle (ex. : 12.40 pour 12,40 %)."</div></div>
            <div class="rangee">
                <div class="champ"><label for="rg-du">"Valable à partir du"<span class="requis" aria-hidden="true">" *"</span></label>
                    <input id="rg-du" type="date" aria-required="true" prop:value=move || du.get() on:input=move |ev| du.set(valeur_evt(&ev)) /></div>
                <div class="champ"><label for="rg-au">"Jusqu'au (facultatif)"</label>
                    <input id="rg-au" type="date" prop:value=move || au.get() on:input=move |ev| au.set(valeur_evt(&ev)) /></div>
            </div>
            <p class="aide">"La valeur actuelle est conservée pour les documents antérieurs. Une mise à jour de Ristréo pourra apporter la valeur officielle à la place."</p>
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                <button class="btn principal confirmer" on:click=valider>"Ajouter"</button>
            </div>
        </Modal>
    }
}

#[component]
fn DialogueReprise(code: String, fermer: Callback<()>, fait: Callback<()>) -> impl IntoView {
    let premier = RwSignal::new("1".to_string());
    let erreur = RwSignal::new(None::<String>);
    let code2 = code.clone();
    let valider = move |_| match premier.get_untracked().trim().parse::<i64>() {
        Ok(p) if p >= 1 => {
            let code = code2.clone();
            leptos::task::spawn_local(async move {
                match appeler::<()>(
                    "definir_premier_numero",
                    serde_json::json!({"code": code, "premier": p}),
                )
                .await
                {
                    Ok(()) => fait.run(()),
                    Err(m) => {
                        let _ = erreur.try_set(Some(m));
                    }
                }
            });
        }
        _ => erreur.set(Some(
            "Indiquez un nombre entier supérieur ou égal à 1.".into(),
        )),
    };
    view! {
        <Modal titre="Reprendre une numérotation existante" alerte=true on_fermer=fermer>
            <p>{format!("Série : {}", nom_serie(&code))}</p>
            <div class="champ"><label for="rp-premier">"Premier numéro"</label>
                <input id="rp-premier" class="num" inputmode="numeric" data-autofocus prop:value=move || premier.get() on:input=move |ev| premier.set(valeur_evt(&ev)) /></div>
            <p class="aide"><strong>"Réglable une seule fois."</strong>" La séquence reste ensuite continue, sans trou."</p>
            {move || erreur.get().map(|m| view! { <p class="erreur-champ" role="alert">{m}</p> })}
            <div class="dialogue-actions">
                <button class="btn" on:click=move |_| fermer.run(())>"Annuler"</button>
                <button class="btn principal confirmer" on:click=valider>"Fixer ce premier numéro"</button>
            </div>
        </Modal>
    }
}

#[cfg(test)]
mod tests_ligne {
    use super::*;

    fn d(a: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, j).unwrap()
    }

    fn liste(n: usize, fin: NaiveDate) -> Vec<(String, NaiveDate)> {
        (0..n).map(|i| (format!("cle{i}"), fin)).collect()
    }

    #[test]
    fn tons_selon_l_echeance() {
        let fin = d(2026, 12, 31);
        let e = etat_ligne(&liste(3, fin), d(2026, 12, 12)).unwrap();
        assert_eq!(
            (e.ton, e.nombre, e.date, e.jours),
            (Ton::Neutre, 3, d(2027, 1, 1), 20)
        );
        assert_eq!(
            texte_ligne(&e),
            "3 valeurs légales changent le 1er janvier 2027."
        );
        let e = etat_ligne(&liste(3, fin), d(2026, 12, 25)).unwrap();
        assert_eq!(e.ton, Ton::Orange);
        assert_eq!(
            texte_ligne(&e),
            "3 valeurs légales changent dans 7 jours, le 1er janvier 2027."
        );
        let e = etat_ligne(&liste(1, fin), d(2026, 12, 31)).unwrap();
        assert_eq!(
            texte_ligne(&e),
            "1 valeur légale change demain, le 1er janvier 2027."
        );
        let e = etat_ligne(&liste(2, fin), d(2027, 1, 1)).unwrap();
        assert_eq!(e.ton, Ton::Rouge);
        assert_eq!(
            texte_ligne(&e),
            "Facturation bloquée : 2 valeurs légales manquent depuis le 1er janvier 2027."
        );
        assert!(etat_ligne(&[], d(2026, 12, 12)).is_none());
    }

    /// Seuil orange à 7 jours inclus, neutre à 8 jours, rouge le jour même du changement.
    #[test]
    fn ligne_8_jours_neutre_7_jours_orange_jour_du_changement_rouge() {
        let l = liste(1, d(2026, 12, 31)); // changement le 01/01/2027
        let e = etat_ligne(&l, d(2026, 12, 24)).unwrap();
        assert_eq!((e.ton, e.jours), (Ton::Neutre, 8));
        assert_eq!(
            texte_ligne(&e),
            "1 valeur légale change le 1er janvier 2027."
        );
        let e = etat_ligne(&l, d(2026, 12, 25)).unwrap();
        assert_eq!((e.ton, e.jours), (Ton::Orange, 7));
        assert_eq!(
            texte_ligne(&e),
            "1 valeur légale change dans 7 jours, le 1er janvier 2027."
        );
        // Dernier jour de validité : « demain » ; jour du changement : valeur manquante.
        let e = etat_ligne(&l, d(2026, 12, 31)).unwrap();
        assert_eq!((e.ton, e.jours), (Ton::Orange, 1));
        let e = etat_ligne(&l, d(2027, 1, 1)).unwrap();
        assert_eq!((e.ton, e.jours), (Ton::Rouge, 0));
        assert_eq!(
            texte_ligne(&e),
            "Facturation bloquée : 1 valeur légale manque depuis le 1er janvier 2027."
        );
    }

    #[test]
    fn rouge_compte_seulement_les_valeurs_qui_manquent() {
        let mut l = liste(1, d(2026, 12, 31));
        l.push(("autre".into(), d(2027, 6, 30)));
        let e = etat_ligne(&l, d(2027, 1, 2)).unwrap();
        assert_eq!((e.ton, e.nombre), (Ton::Rouge, 1));
    }

    #[test]
    fn masquage_d_un_jour_en_ton_neutre_seulement() {
        let l = liste(3, d(2026, 12, 31));
        let jour = d(2026, 12, 12);
        let e = etat_ligne(&l, jour).unwrap();
        assert!(ligne_masquee(&e, "2026-12-12", jour));
        assert!(!ligne_masquee(&e, "2026-12-11", jour));
        assert!(!ligne_masquee(&e, "", jour));
        let orange = etat_ligne(&l, d(2026, 12, 26)).unwrap();
        assert!(!ligne_masquee(&orange, "2026-12-26", d(2026, 12, 26)));
    }

    #[test]
    fn verbe_selon_la_date_du_jour() {
        let d1 = d(2026, 9, 1);
        assert_eq!(
            depuis_ou_a_partir(d1, d(2026, 9, 1)),
            "depuis le 1er septembre 2026"
        );
        assert_eq!(
            depuis_ou_a_partir(d1, d(2026, 8, 31)),
            "à partir du 1er septembre 2026"
        );
    }

    #[test]
    fn dates_en_toutes_lettres() {
        assert_eq!(date_longue(d(2027, 1, 1)), "1er janvier 2027");
        assert_eq!(date_longue(d(2027, 3, 15)), "15 mars 2027");
        assert_eq!(date_courte(d(2027, 1, 1)), "1er janv.");
        assert_eq!(date_courte(d(2027, 7, 1)), "1er juil.");
        assert_eq!(date_courte(d(2027, 5, 8)), "8 mai");
        assert_eq!(date_courte(d(2027, 2, 1)), "1er févr.");
    }
}
