//! The page's own helpers for putting the tracker on the home screen: `window.tennoApp`, set up in index.html.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// "installed", "button" (the browser offers it), "apple" or "menu".
    #[wasm_bindgen(js_namespace = tennoApp, js_name = install, catch)]
    pub fn install_state() -> Result<String, JsValue>;
    #[wasm_bindgen(js_namespace = tennoApp, js_name = prompt, catch)]
    pub fn prompt_install() -> Result<(), JsValue>;
}
