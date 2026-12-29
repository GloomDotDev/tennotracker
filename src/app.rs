//! The page's own helpers for installing and for notifications: `window.tennoApp`, set up in index.html.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// "installed", "button" (the browser offers it), "apple" or "menu".
    #[wasm_bindgen(js_namespace = tennoApp, js_name = install, catch)]
    pub fn install_state() -> Result<String, JsValue>;
    #[wasm_bindgen(js_namespace = tennoApp, js_name = prompt, catch)]
    pub fn prompt_install() -> Result<(), JsValue>;
    /// "on", "ask", "blocked", "home" (the home screen first) or "none".
    #[wasm_bindgen(js_namespace = tennoApp, js_name = notices, catch)]
    pub fn notice_state() -> Result<String, JsValue>;
    #[wasm_bindgen(js_namespace = tennoApp, catch)]
    pub fn allow() -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = tennoApp, catch)]
    pub fn notify(title: &str, body: &str, tag: &str) -> Result<js_sys::Promise, JsValue>;
    /// The setup code for the GitHub job, for these kinds of notice (comma separated).
    #[wasm_bindgen(js_namespace = tennoApp, catch)]
    pub fn code(kinds: &str) -> Result<js_sys::Promise, JsValue>;
    /// The kinds in the last code made on this device.
    #[wasm_bindgen(js_namespace = tennoApp, catch)]
    pub fn coded() -> Result<Option<String>, JsValue>;
    #[wasm_bindgen(js_namespace = tennoApp, catch)]
    pub fn copy(text: &str) -> Result<js_sys::Promise, JsValue>;
    #[wasm_bindgen(js_namespace = tennoApp, catch)]
    pub fn forget() -> Result<js_sys::Promise, JsValue>;
}
