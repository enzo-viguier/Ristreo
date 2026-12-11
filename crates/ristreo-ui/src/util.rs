//! Aides : texte, montants saisis, focus, minuteries, stockage local.

use std::time::Duration;

use chrono::NaiveDate;
use leptos::prelude::*;
use rust_decimal::Decimal;
use wasm_bindgen::JsCast;

/// Minuscules sans accents, pour les filtres.
pub fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Saisie d'un nombre : virgule ou point ; `None` si vide ou invalide.
pub fn decimal(s: &str) -> Option<Decimal> {
    s.trim().replace([',', '\u{a0}', ' '], ".").parse().ok()
}

/// Texte d'un `Decimal` pour un champ de saisie (virgule française).
pub fn saisie(d: Decimal) -> String {
    d.normalize().to_string().replace('.', ",")
}

pub fn saisie_opt(d: Option<Decimal>) -> String {
    d.map(saisie).unwrap_or_default()
}

/// « 08/12/2026 ».
pub fn date_fr(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

/// Texte saisi, `None` s'il est vide. Le texte n'est pas rogné : appelé à chaque frappe, un
/// `trim` effacerait l'espace qu'on vient de taper.
pub fn vide_en_none(s: String) -> Option<String> {
    (!s.trim().is_empty()).then_some(s)
}

pub fn fenetre() -> Option<web_sys::Window> {
    web_sys::window()
}

pub fn document_html() -> Option<web_sys::Document> {
    fenetre().and_then(|w| w.document())
}

/// Donne le focus à l'élément d'identifiant `id` après le prochain rendu.
pub fn focus_id(id: String) {
    request_animation_frame(move || {
        if let Some(el) = document_html()
            .and_then(|d| d.get_element_by_id(&id))
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = el.focus();
            if let Ok(champ) = el.dyn_into::<web_sys::HtmlInputElement>() {
                champ.select();
            }
        }
    });
}

/// Focus sur le premier élément correspondant au sélecteur CSS.
pub fn focus_sel(selecteur: &'static str) {
    request_animation_frame(move || {
        if let Some(el) = document_html()
            .and_then(|d| d.query_selector(selecteur).ok().flatten())
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = el.focus();
        }
    });
}

pub fn element_actif() -> Option<web_sys::HtmlElement> {
    document_html()
        .and_then(|d| d.active_element())
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
}

/// Le focus est dans un champ de saisie (les raccourcis à une touche sont alors ignorés).
pub fn en_saisie() -> bool {
    element_actif().is_some_and(|e| {
        matches!(e.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT") || e.is_content_editable()
    })
}

/// Ctrl, ou Cmd sous macOS.
pub fn mod_actif(e: &web_sys::KeyboardEvent) -> bool {
    e.ctrl_key() || e.meta_key()
}

pub fn dans(ms: u64, f: impl FnOnce() + 'static) {
    set_timeout(f, Duration::from_millis(ms));
}

/// Écouteur sur la fenêtre, retiré quand l'écran qui l'a posé disparaît. Un écouteur jamais
/// retiré lit ensuite des signaux détruits : panic au premier mouvement de souris ou à la première touche.
pub fn ecouter_fenetre<E>(evenement: E, f: impl Fn(E::EventType) + 'static)
where
    E: leptos::ev::EventDescriptor + 'static,
    E::EventType: wasm_bindgen::JsCast,
{
    let poignee = window_event_listener(evenement, f);
    on_cleanup(move || poignee.remove());
}

/// Fonction « anti-rebond » : seul le dernier appel d'une série s'exécute, `ms` plus tard.
pub fn anti_rebond(ms: u64, f: impl Fn() + Clone + 'static) -> impl Fn() + Clone + 'static {
    let generation = StoredValue::new(0u64);
    move || {
        generation.update_value(|g| *g += 1);
        let moi = generation.get_value();
        let f = f.clone();
        dans(ms, move || {
            // `None` : l'écran a été quitté entre-temps.
            if generation.try_get_value() == Some(moi) {
                f();
            }
        });
    }
}

fn stockage() -> Option<web_sys::Storage> {
    fenetre().and_then(|w| w.local_storage().ok().flatten())
}

pub fn pref_lire(cle: &str) -> Option<String> {
    stockage().and_then(|s| s.get_item(cle).ok().flatten())
}

pub fn pref_ecrire(cle: &str, valeur: &str) {
    if let Some(s) = stockage() {
        let _ = s.set_item(cle, valeur);
    }
}

/// Valeur d'un champ ou d'un `<select>` depuis un évènement.
pub fn valeur_evt(e: &web_sys::Event) -> String {
    let Some(cible) = e.target() else {
        return String::new();
    };
    if let Some(i) = cible.dyn_ref::<web_sys::HtmlInputElement>() {
        i.value()
    } else if let Some(t) = cible.dyn_ref::<web_sys::HtmlTextAreaElement>() {
        t.value()
    } else if let Some(s) = cible.dyn_ref::<web_sys::HtmlSelectElement>() {
        s.value()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saisie_decimale_virgule_ou_point() {
        assert_eq!(decimal("12,50"), Some(Decimal::new(1250, 2)));
        assert_eq!(decimal("3.5"), Some(Decimal::new(35, 1)));
        assert_eq!(decimal(""), None);
        assert_eq!(saisie(Decimal::new(1250, 2)), "12,5");
    }

    #[test]
    fn saisie_garde_les_espaces_en_cours_de_frappe() {
        assert_eq!(vide_en_none("30 ".into()), Some("30 ".into()));
        assert_eq!(vide_en_none("  ".into()), None);
    }

    #[test]
    fn filtre_insensible_aux_accents() {
        assert_eq!(norm("Café DÉMO"), "cafe demo");
    }
}
