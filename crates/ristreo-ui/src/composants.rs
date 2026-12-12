//! Composants communs : champs, états (chargement, erreur, vide), dialogues, toasts, indicateur.

use leptos::prelude::*;
use ristreo_domaine::{Statut, TypeDocument};
use wasm_bindgen::JsCast;

use crate::etat::{Indicateur, Modif, ctx};
use crate::util::{element_actif, norm, valeur_evt};

/// Fourni par un écran dont tous les champs sont en lecture seule (document émis).
#[derive(Clone, Copy)]
pub struct LectureSeule(pub Signal<bool>);

fn ro() -> impl Fn() -> bool + Copy {
    let c = use_context::<LectureSeule>();
    move || c.is_some_and(|c| c.0.get())
}

fn notifier() {
    if let Some(m) = use_context::<Modif>() {
        m.0.update(|n| *n += 1);
    }
}

fn identifiant(id: Option<String>, label: &str) -> String {
    id.unwrap_or_else(|| {
        format!(
            "f-{}",
            norm(label).replace(|c: char| !c.is_alphanumeric(), "-")
        )
    })
}

/// Champ texte lié à une partie de `etat` ; chaque saisie incrémente le compteur `Modif`.
#[component]
pub fn Champ<T>(
    #[prop(into)] label: String,
    etat: RwSignal<T>,
    lire: fn(&T) -> String,
    ecrire: fn(&mut T, String),
    #[prop(optional, into)] id: Option<String>,
    #[prop(optional)] requis: bool,
    #[prop(optional)] type_: Option<&'static str>,
    #[prop(optional)] multiligne: bool,
    #[prop(optional, into)] aide: Option<String>,
    #[prop(optional, into)] erreur: Option<Signal<Option<String>>>,
) -> impl IntoView
where
    T: Send + Sync + 'static,
{
    let id = identifiant(id, &label);
    let lecture = ro();
    let id_aide = format!("{id}-aide");
    let a_aide = aide.is_some() || erreur.is_some();
    // Dernière frappe : (valeur relue après écriture, texte tapé). Tant que la valeur relue n'a pas
    // changé ailleurs, on garde le texte tapé : relire « 12, » donnerait « 12 » et mangerait la virgule.
    let frappe = StoredValue::new(None::<(String, String)>);
    let saisie = move |e: web_sys::Event| {
        let v = valeur_evt(&e);
        etat.update(|t| ecrire(t, v.clone()));
        frappe.set_value(Some((etat.with_untracked(lire), v)));
        notifier();
    };
    let valeur = move || texte_affiche(etat.with(lire), frappe.get_value());
    let champ = if multiligne {
        view! {
            <textarea id=id.clone() rows="3" readonly=lecture aria-required=requis.then_some("true")
                aria-describedby=a_aide.then(|| id_aide.clone())
                prop:value=valeur on:input=saisie></textarea>
        }
        .into_any()
    } else {
        view! {
            <input id=id.clone() readonly=lecture type=type_.unwrap_or("text") aria-required=requis.then_some("true")
                aria-describedby=a_aide.then(|| id_aide.clone())
                aria-invalid=move || erreur.is_some_and(|e| e.get().is_some()).then_some("true")
                prop:value=valeur on:input=saisie />
        }
        .into_any()
    };
    view! {
        <div class="champ">
            <label for=id>{label}{requis.then(|| view! { <span class="requis" aria-hidden="true">" *"</span> })}</label>
            {champ}
            <div id=id_aide class="aide">
                {aide}
                {move || erreur.and_then(|e| e.get()).map(|m| view! { <span class="erreur-champ">{m}</span> })}
            </div>
        </div>
    }
}

/// Texte à afficher : la frappe en cours si la valeur relue est celle qu'elle a produite.
fn texte_affiche(relu: String, frappe: Option<(String, String)>) -> String {
    match frappe {
        Some((apres, tape)) if apres == relu => tape,
        _ => relu,
    }
}

#[component]
pub fn Case<T>(
    #[prop(into)] label: String,
    etat: RwSignal<T>,
    lire: fn(&T) -> bool,
    ecrire: fn(&mut T, bool),
    #[prop(optional, into)] aide: Option<String>,
) -> impl IntoView
where
    T: Send + Sync + 'static,
{
    let id = identifiant(None, &label);
    let lecture = ro();
    view! {
        <div class="champ case">
            <label>
                <input type="checkbox" id=id disabled=lecture prop:checked=move || etat.with(lire)
                    on:change=move |e| {
                        let v = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
                            .is_some_and(|i| i.checked());
                        etat.update(|t| ecrire(t, v));
                        notifier();
                    } />
                <span>{label}</span>
            </label>
            {aide.map(|a| view! { <div class="aide">{a}</div> })}
        </div>
    }
}

/// Liste déroulante : `options` = (valeur, libellé).
#[component]
pub fn Choix<T>(
    #[prop(into)] label: String,
    etat: RwSignal<T>,
    lire: fn(&T) -> String,
    ecrire: fn(&mut T, String),
    options: Vec<(String, String)>,
    #[prop(optional, into)] id: Option<String>,
    #[prop(optional, into)] aide: Option<String>,
) -> impl IntoView
where
    T: Send + Sync + 'static,
{
    let id = identifiant(id, &label);
    let lecture = ro();
    view! {
        <div class="champ">
            <label for=id.clone()>{label}</label>
            <select id=id disabled=lecture prop:value=move || etat.with(lire)
                on:change=move |e| {
                    let v = valeur_evt(&e);
                    etat.update(|t| ecrire(t, v));
                    notifier();
                }>
                {options.into_iter().map(|(v, l)| {
                    let v2 = v.clone();
                    view! { <option value=v selected=move || etat.with(lire) == v2>{l}</option> }
                }).collect_view()}
            </select>
            {aide.map(|a| view! { <div class="aide">{a}</div> })}
        </div>
    }
}

/// Squelette de chargement : n'apparaît qu'après 150 ms (délai CSS).
#[component]
pub fn Squelette() -> impl IntoView {
    view! {
        <div class="squelette" aria-hidden="true">
            <div></div><div></div><div></div><div></div><div></div>
        </div>
    }
}

/// Bandeau d'erreur : message de la commande + « Réessayer ».
#[component]
pub fn Bandeau(erreur: RwSignal<Option<String>>, reessayer: Callback<()>) -> impl IntoView {
    view! {
        {move || erreur.get().map(|m| view! {
            <div class="bandeau-erreur" role="alert">
                <span>{m}</span>
                <button class="btn" on:click=move |_| { erreur.set(None); reessayer.run(()) }>"Réessayer"</button>
            </div>
        })}
    }
}

/// Écran vide : une phrase et une action principale avec son raccourci.
#[component]
pub fn Vide(
    #[prop(into)] texte: String,
    #[prop(optional, into)] action: Option<String>,
    #[prop(optional)] sur_action: Option<Callback<()>>,
) -> impl IntoView {
    view! {
        <div class="vide">
            <p>{texte}</p>
            {action.zip(sur_action).map(|(a, f)| view! {
                <button class="btn principal" on:click=move |_| f.run(())>{a}</button>
            })}
        </div>
    }
}

/// Message d'en-tête d'écran : une phrase, le reste derrière « En savoir plus ».
#[component]
pub fn Intro(
    #[prop(into)] phrase: Signal<String>,
    #[prop(optional, into)] detail: Option<String>,
) -> impl IntoView {
    view! {
        <div class="intro-ecran">
            <p class="doux">{phrase}</p>
            {detail.map(|d| view! {
                <details class="en-savoir"><summary>"En savoir plus"</summary><p class="doux">{d}</p></details>
            })}
        </div>
    }
}

#[component]
pub fn TitreEcran(
    #[prop(into)] titre: String,
    /// Titre de section dans une page qui a déjà son `h1` (Paramètres).
    #[prop(optional)]
    sous: bool,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let h = if sous {
        view! { <h2 id="titre-section" tabindex="-1">{titre}</h2> }.into_any()
    } else {
        view! { <h1 tabindex="-1" id="titre-ecran">{titre}</h1> }.into_any()
    };
    view! {
        <header class="entete-ecran">
            {h}
            <div class="entete-actions">{children.map(|c| c())}</div>
        </header>
    }
}

#[component]
pub fn IndicateurSauvegarde() -> impl IntoView {
    let c = ctx();
    view! {
        <div class="indicateur" role="status">
            {move || match c.indicateur.get() {
                Indicateur::Rien => view! { <span></span> }.into_any(),
                Indicateur::EnCours => view! { <span>"Enregistrement…"</span> }.into_any(),
                Indicateur::Ok => view! { <span class="ok">"Enregistré"</span> }.into_any(),
                Indicateur::Echec(m) => view! {
                    <span class="echec" title=m>"Non enregistré — "
                        <button class="lien" on:click=move |_| c.reessai.update(|n| *n += 1)>"Réessayer"</button>
                    </span>
                }.into_any(),
            }}
        </div>
    }
}

#[component]
pub fn Toasts() -> impl IntoView {
    let c = ctx();
    view! {
        <div class="toasts" role="status"
            on:mouseenter=move |_| c.toasts_pause.set(true)
            on:mouseleave=move |_| c.toasts_pause.set(false)
            on:focusin=move |_| c.toasts_pause.set(true)
            on:focusout=move |_| c.toasts_pause.set(false)>
            <For each=move || c.toasts.get() key=|t| t.id let:t>
                <div class="toast">
                    <span class="toast-texte">{t.texte.clone()}</span>
                    {t.action.clone().map(|(l, f)| view! {
                        <button class="lien" on:click=move |_| { let _ = f.try_run(()); c.retirer_toast(t.id) }>{l}</button>
                    })}
                    <button class="lien" aria-label="Fermer la notification" on:click=move |_| c.retirer_toast(t.id)>"×"</button>
                </div>
            </For>
        </div>
    }
}

/// Dialogue modal : focus piégé, Échap annule, Entrée active `.confirmer`, focus rendu à la fermeture.
/// À l'ouverture, le focus va au premier élément actif (`[data-autofocus]`, `.confirmer`, puis
/// champ ou bouton) ; s'il n'y en a pas encore (contenu en chargement), au dialogue lui-même, pour
/// qu'Échap le ferme toujours.
#[component]
pub fn Modal(
    #[prop(into)] titre: Signal<String>,
    #[prop(optional)] alerte: bool,
    #[prop(optional)] palette: bool,
    on_fermer: Callback<()>,
    children: Children,
) -> impl IntoView {
    let racine = NodeRef::<leptos::html::Div>::new();
    let precedent = StoredValue::new_local(element_actif());
    Effect::new(move |_| {
        if let Some(r) = racine.get() {
            let cible = [
                "[data-autofocus]:not([disabled])",
                ".confirmer:not([disabled])",
                "input:not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled])",
            ]
            .into_iter()
            .find_map(|sel| r.query_selector(sel).ok().flatten())
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
            let racine: &web_sys::HtmlElement = &r;
            let _ = cible.as_ref().unwrap_or(racine).focus();
        }
    });
    on_cleanup(move || {
        if let Some(Some(el)) = precedent.try_get_value() {
            let _ = el.focus();
        }
    });
    let touche = move |e: web_sys::KeyboardEvent| match e.key().as_str() {
        "Escape" => {
            e.stop_propagation();
            e.prevent_default();
            on_fermer.run(());
        }
        "Enter" if !e.shift_key() => {
            let cible = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok());
            // Entrée sur un bouton, un lien, une zone de texte, une case ou un radio garde son sens propre.
            let sur_bouton_ou_zone = cible.as_ref().is_some_and(|c| {
                matches!(c.tag_name().as_str(), "BUTTON" | "TEXTAREA" | "A")
                    || c.dyn_ref::<web_sys::HtmlInputElement>()
                        .is_some_and(|i| matches!(i.type_().as_str(), "checkbox" | "radio"))
            });
            if !sur_bouton_ou_zone
                && let Some(b) = racine
                    .get()
                    .and_then(|r| r.query_selector(".confirmer").ok().flatten())
                    .and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok())
            {
                e.prevent_default();
                b.click();
            }
        }
        "Tab" => {
            let Some(r) = racine.get() else { return };
            let Ok(liste) = r.query_selector_all(
                    "button:not([disabled]), input:not([disabled]), select, textarea, a[href], [tabindex='0']",
                ) else {
                    return;
                };
            let n = liste.length();
            if n == 0 {
                return;
            }
            let au = |i: u32| {
                liste
                    .item(i)
                    .and_then(|x| x.dyn_into::<web_sys::HtmlElement>().ok())
            };
            let actif = element_actif();
            let (premier, dernier) = (au(0), au(n - 1));
            if e.shift_key() && actif == premier {
                e.prevent_default();
                if let Some(d) = dernier {
                    let _ = d.focus();
                }
            } else if !e.shift_key() && actif == dernier {
                e.prevent_default();
                if let Some(p) = premier {
                    let _ = p.focus();
                }
            }
        }
        _ => {}
    };
    let titre_aria = move || titre.get();
    view! {
        // Un clic sur le voile ne sort pas le focus du dialogue (Échap et Tab y restent actifs).
        <div class=if palette { "voile haut" } else { "voile" }
            on:mousedown=|e: web_sys::MouseEvent| if e.target() == e.current_target() { e.prevent_default() }>
            <div class=if palette { "dialogue palette" } else { "dialogue" } node_ref=racine tabindex="-1"
                role=if alerte { "alertdialog" } else { "dialog" }
                aria-modal="true" aria-label=titre_aria on:keydown=touche>
                <h2 class=if palette { "sr-only" } else { "" }>{move || titre.get()}</h2>
                {children()}
            </div>
        </div>
    }
}

/// Libellé d'un statut, le même partout (éditeur, liste, fiche client). Un devis validé garde le
/// statut stocké `Envoye` (verrouillé, DEVIS §9) : il n'est dit « Envoyé » qu'avec un envoi noté
/// au journal (`envoye_le`).
pub fn libelle_statut(
    t: TypeDocument,
    s: Statut,
    expire: bool,
    envoye_le: Option<chrono::NaiveDate>,
) -> String {
    match (t, s) {
        (TypeDocument::Devis, Statut::Envoye) if expire => "Expiré".into(),
        (TypeDocument::Devis, Statut::Envoye) => match envoye_le {
            Some(d) => format!("Envoyé le {}", crate::util::date_fr(d)),
            None => A_ENVOYER.into(),
        },
        (TypeDocument::Avoir, Statut::Validee) => "Validé".into(),
        (TypeDocument::Avoir, Statut::Payee) => "Remboursé".into(),
        (_, Statut::Brouillon) => "Brouillon".into(),
        (_, Statut::Envoye) => "Envoyé".into(),
        (_, Statut::Accepte) => "Accepté".into(),
        (_, Statut::Refuse) => "Refusé".into(),
        (_, Statut::Validee) => "Validée".into(),
        (_, Statut::Payee) => "Payée".into(),
    }
}

pub const A_ENVOYER: &str = "Validé — à envoyer";

#[component]
pub fn Pastille(#[prop(into)] texte: Signal<String>) -> impl IntoView {
    let classe = move || match texte.get().as_str() {
        "Brouillon" | A_ENVOYER => "pastille neutre",
        "Accepté" | "Payée" | "Remboursé" => "pastille succes",
        "Annulée par avoir" => "pastille neutre",
        "Refusé" | "Expiré" => "pastille erreur",
        _ => "pastille accent",
    };
    view! { <span class=classe>{move || texte.get()}</span> }
}

#[cfg(test)]
mod tests {
    use super::{A_ENVOYER, libelle_statut, texte_affiche};
    use ristreo_domaine::{Statut, TypeDocument};

    #[test]
    fn dev9_devis_valide_dit_envoye_seulement_apres_un_envoi() {
        let jour = chrono::NaiveDate::from_ymd_opt(2026, 12, 12);
        let devis =
            |envoye, expire| libelle_statut(TypeDocument::Devis, Statut::Envoye, expire, envoye);
        assert_eq!(devis(None, false), A_ENVOYER);
        assert!(!devis(None, false).contains("Envoyé"));
        assert_eq!(devis(jour, false), "Envoyé le 12/12/2026");
        // La validité dépassée prime, envoyé ou non.
        assert_eq!(devis(None, true), "Expiré");
        assert_eq!(devis(jour, true), "Expiré");
        // Les autres statuts ne dépendent pas des envois.
        assert_eq!(
            libelle_statut(TypeDocument::Facture, Statut::Validee, false, None),
            "Validée"
        );
        assert_eq!(
            libelle_statut(TypeDocument::Devis, Statut::Accepte, false, None),
            "Accepté"
        );
    }

    #[test]
    fn la_virgule_tapee_reste_affichee() {
        // « 12, » est enregistré comme 12 : on garde le texte tapé.
        assert_eq!(
            texte_affiche("12".into(), Some(("12".into(), "12,".into()))),
            "12,"
        );
        // Valeur changée ailleurs (chargement, Mélange) : on affiche la valeur enregistrée.
        assert_eq!(
            texte_affiche("30".into(), Some(("12".into(), "12,".into()))),
            "30"
        );
        assert_eq!(texte_affiche("30".into(), None), "30");
    }
}
