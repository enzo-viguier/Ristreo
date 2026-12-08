//! Appels des commandes Tauri (`window.__TAURI__.core.invoke`).

use serde::{Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// `invoke` de Tauri, exposé par `app.withGlobalTauri`.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(commande: &str, arguments: JsValue) -> Result<JsValue, JsValue>;
}

fn erreur_js(e: JsValue) -> String {
    e.as_string().unwrap_or_else(|| {
        "Cette fonction n'est disponible que dans l'application Ristréo : relancez-la.".to_string()
    })
}

/// Appelle une commande ; l'erreur est déjà un message français (affiché tel quel).
pub async fn appeler<R: DeserializeOwned>(
    commande: &str,
    arguments: impl Serialize,
) -> Result<R, String> {
    let serialiseur = serde_wasm_bindgen::Serializer::json_compatible();
    let arguments = arguments
        .serialize(&serialiseur)
        .map_err(|e| e.to_string())?;
    let present = crate::util::fenetre()
        .and_then(|w| js_sys::Reflect::get(&w, &JsValue::from_str("__TAURI__")).ok())
        .is_some_and(|t| !t.is_undefined());
    if !present {
        return Err(erreur_js(JsValue::NULL));
    }
    let valeur = invoke(commande, arguments).await.map_err(erreur_js)?;
    serde_wasm_bindgen::from_value(valeur).map_err(|e| format!("Réponse inattendue : {e}"))
}
