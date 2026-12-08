//! Interface de Ristréo (Leptos, rendu client). Coquille du J0.

use leptos::prelude::*;
use leptos::task::spawn_local;
use ristreo_domaine::Totaux;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// `invoke` de Tauri, exposé par `app.withGlobalTauri`.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(commande: &str, arguments: JsValue) -> Result<JsValue, JsValue>;
}

async fn calculer_totaux_demo() -> Result<Totaux, String> {
    let valeur = invoke("calculer_totaux_demo", JsValue::NULL)
        .await
        .map_err(|e| format!("{e:?}"))?;
    serde_wasm_bindgen::from_value(valeur).map_err(|e| e.to_string())
}

/// « 796,20 € ».
fn euros(montant: impl ToString) -> String {
    format!("{}\u{a0}€", montant.to_string().replace('.', ","))
}

#[component]
fn App() -> impl IntoView {
    let (totaux, set_totaux) = signal(None::<Result<Totaux, String>>);
    spawn_local(async move { set_totaux.set(Some(calculer_totaux_demo().await)) });

    view! {
        <main>
            <picture>
                <source srcset="ristreo-horizontal-blanc-transparent.svg" media="(prefers-color-scheme: dark)" />
                <img class="logo" src="ristreo-horizontal-principal-transparent.svg" alt="Ristréo" />
            </picture>
            <h1>"Devis et factures, serrés et prêts."</h1>
            <p>"Total TTC de la facture de démonstration, calculé par le domaine :"</p>
            <p class="total" aria-live="polite">
                {move || match totaux.get() {
                    None => "Calcul…".to_string(),
                    Some(Ok(t)) => euros(t.total_ttc),
                    Some(Err(e)) => format!("Calcul impossible : {e}"),
                }}
            </p>
        </main>
    }
}

fn main() {
    leptos::mount::mount_to_body(App);
}
