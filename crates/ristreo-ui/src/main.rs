//! Interface de Ristréo (Leptos, rendu client). Aucune logique métier : tout passe par les
//! commandes Tauri ; les types viennent de `ristreo-domaine`.

mod accent;
mod api;
mod app;
mod composants;
mod ecrans;
mod etat;
mod fiches;
mod mise_a_jour;
mod pa;
mod palette;
mod util;

#[cfg(test)]
mod garde_fous;

fn main() {
    // Une panique (bogue) fige l'interface : on l'écrit dans la console de la webview et on
    // propose de recharger la fenêtre plutôt que de laisser l'utilisateur bloqué.
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&info.to_string().into());
        afficher_plantage(&info.to_string());
    }));
    leptos::mount::mount_to_body(app::App);
}

/// Message posé directement dans la page, sans Leptos ni JavaScript en ligne (CSP) : le lien
/// recharge l'application ; les données sont en base, seule la saisie en cours peut manquer.
fn afficher_plantage(detail: &str) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if document.get_element_by_id("plantage").is_some() {
        return;
    }
    let (Ok(boite), Some(corps)) = (document.create_element("div"), document.body()) else {
        return;
    };
    boite.set_id("plantage");
    let _ = boite.set_attribute("role", "alert");
    let titre = document.create_element("p").ok();
    let lien = document.create_element("a").ok();
    let trace = document.create_element("pre").ok();
    if let (Some(titre), Some(lien), Some(trace)) = (titre, lien, trace) {
        titre.set_text_content(Some(
            "Ristréo a rencontré un problème d'affichage. Vos documents enregistrés ne sont pas perdus.",
        ));
        let _ = lien.set_attribute("href", "/");
        let _ = lien.set_attribute("class", "btn principal");
        lien.set_text_content(Some("Recharger la fenêtre"));
        trace.set_text_content(Some(detail));
        let _ = boite.append_child(&titre);
        let _ = boite.append_child(&lien);
        let _ = boite.append_child(&trace);
    }
    let _ = corps.append_child(&boite);
}
