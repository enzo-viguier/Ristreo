//! Interface de Ristréo (Leptos, rendu client). Aucune logique métier : tout passe par les
//! commandes Tauri ; les types viennent de `ristreo-domaine`.

mod accent;
mod api;
mod app;
mod composants;
mod ecrans;
mod etat;
mod fiches;
mod pa;
mod palette;
mod util;

fn main() {
    // Les paniques (bogues) apparaissent dans la console de la webview.
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&info.to_string().into());
    }));
    leptos::mount::mount_to_body(app::App);
}
