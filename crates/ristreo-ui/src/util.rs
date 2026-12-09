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

/// « Nom lisible » d'une clé de règle : « mention.F-12.siret » devient « Mention F-12 siret ».
/// Libellé lisible d'une clé de règle datée ; clé humanisée si elle n'est pas connue.
pub fn libelle_cle(cle: &str) -> String {
    let connu = match cle {
        "conservation.duree_ans" => "Durée de conservation des pièces (ans)",
        "delai.paiement.defaut_jours" => "Délai de paiement par défaut (jours)",
        "delai.paiement.max_jours" => "Délai de paiement maximal (jours)",
        "delai.paiement.max_fin_de_mois_jours" => "Délai maximal « fin de mois » (jours)",
        "devis.particulier.prix_ttc" => "Prix TTC sur les devis aux particuliers",
        "franchise.alerte_pourcentage" => "Franchise : alerte à partir de (% du seuil)",
        "franchise.mixte.total_sur_seuil_biens" => {
            "Franchise mixte : total comparé au seuil des biens"
        }
        "franchise.seuil_base.biens" => "Franchise : seuil de base, ventes de biens (€)",
        "franchise.seuil_base.services" => "Franchise : seuil de base, services (€)",
        "franchise.seuil_majore.biens" => "Franchise : seuil majoré, ventes de biens (€)",
        "franchise.seuil_majore.services" => "Franchise : seuil majoré, services (€)",
        "franchise.seuil_base.report_annees" => {
            "Franchise : TVA due après le seuil de base (années)"
        }
        "alerte.franchise.base_depassee" => "Alerte : seuil de base de la franchise dépassé",
        "alerte.franchise.majore_depasse" => "Alerte : seuil majoré de la franchise dépassé",
        "libelle.acompte" => "Libellé de la ligne d'acompte",
        "libelle.situation" => "Libellé de la ligne de situation",
        "libelle.deduction" => "Libellé de la déduction d'une facture précédente",
        "mention.avoir" => "Mention : facture d'origine de l'avoir",
        "mention.avenant" => "Mention : devis modifié par l'avenant",
        "mention.mediateur" => "Mention : médiateur de la consommation",
        "mention.garantie_conformite" => "Mention : garantie légale de conformité",
        "montant.indemnite_recouvrement" => "Indemnité forfaitaire de recouvrement (€)",
        "numerotation.serie_par_annee" => "Numérotation : une série par année",
        "taux.interet_legal.particuliers" => "Taux d'intérêt légal, particuliers (%)",
        "taux.interet_legal.professionnels" => "Taux d'intérêt légal, professionnels (%)",
        "taux.penalites_bce_plus_10" => "Taux des pénalités de retard (%)",
        "tva.taux.metropole" => "Taux de TVA en métropole (%)",
        "tva.taux.travaux_reduits" => "Taux de TVA réduits des travaux (%)",
        _ => "",
    };
    if !connu.is_empty() {
        return connu.to_string();
    }
    let parties: Vec<&str> = cle.split('.').collect();
    let humain = |t: &str| t.replace('_', " ");
    match parties.as_slice() {
        ["mention", "tva", cas] => format!("Mention TVA : {}", humain(cas)),
        ["mention", reste @ ..] => format!("Mention {}", reste.join(" ").replace('_', " ")),
        ["tva", cas, "categorie"] => format!("Catégorie de TVA (Factur-X) : {}", humain(cas)),
        ["tva", cas, "vatex"] => format!("Motif d'exonération VATEX : {}", humain(cas)),
        _ => {
            let t = cle.replace(['.', '_'], " ");
            let mut c = t.chars();
            c.next()
                .map(|p| p.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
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
    fn libelles_de_regles_lisibles() {
        assert_eq!(
            libelle_cle("conservation.duree_ans"),
            "Durée de conservation des pièces (ans)"
        );
        assert_eq!(libelle_cle("mention.F-33"), "Mention F-33");
        assert_eq!(
            libelle_cle("tva.export.vatex"),
            "Motif d'exonération VATEX : export"
        );
        assert_eq!(
            libelle_cle("seuil.F-16.omission_ht"),
            "Seuil F-16 omission ht"
        );
    }

    #[test]
    fn filtre_insensible_aux_accents() {
        assert_eq!(norm("Café DÉMO"), "cafe demo");
    }
}
