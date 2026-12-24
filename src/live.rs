//! Live times from the community world-state API (api.warframestat.us, PC).
//! Everything here is optional: if a request fails, the built-in clocks are used.

use crate::alerts::{self, Alert};
use serde::Deserialize;
use std::cell::RefCell;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

const API: &str = "https://api.warframestat.us/pc";

#[derive(Deserialize)]
struct Event {
    activation: String,
    expiry: String,
    #[serde(default)]
    location: String,
}

#[derive(Clone, Default)]
pub struct Baro {
    pub arrives: i64,
    pub leaves: i64,
    pub relay: String,
}

#[derive(Clone, Default)]
pub struct Live {
    pub baro: Option<Baro>,
    pub sortie: Option<i64>,
    pub weekly: Option<i64>,
    /// `None` until the feed has answered.
    pub alerts: Option<Vec<Alert>>,
    /// When the feed last answered, and whether the latest try failed.
    pub checked: Option<i64>,
    pub failed: bool,
}

thread_local! {
    static LIVE: RefCell<Live> = RefCell::default();
}

/// The latest answer. The countdowns redraw every second, so they pick up changes.
pub fn get() -> Live {
    LIVE.with(|l| l.borrow().clone())
}

async fn text(path: &str) -> Option<String> {
    let window = web_sys::window()?;
    // Skip the browser's cache, so that asking again really asks the feed.
    let fresh = web_sys::RequestInit::new();
    fresh.set_cache(web_sys::RequestCache::NoStore);
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str_and_init(&format!("{API}/{path}"), &fresh))
        .await
        .ok()?
        .dyn_into()
        .ok()?;
    if !response.ok() {
        return None;
    }
    JsFuture::from(response.text().ok()?).await.ok()?.as_string()
}

async fn fetch(path: &str) -> Option<Event> {
    serde_json::from_str(&text(path).await?).ok()
}

/// Asks the feed for alerts and records how it went.
pub async fn check_alerts() {
    let found = text("alerts?language=en").await.and_then(|t| alerts::parse(&t, millis));
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        l.failed = found.is_none();
        if let Some(a) = found {
            l.alerts = Some(a);
            l.checked = Some(js_sys::Date::now() as i64);
        }
    });
}

fn millis(iso: &str) -> i64 {
    js_sys::Date::parse(iso) as i64
}

pub fn refresh() {
    wasm_bindgen_futures::spawn_local(check_alerts());
    wasm_bindgen_futures::spawn_local(async {
        if let Some(e) = fetch("voidTrader").await {
            let baro = Baro { arrives: millis(&e.activation), leaves: millis(&e.expiry), relay: e.location };
            LIVE.with(|l| l.borrow_mut().baro = Some(baro));
        }
        if let Some(e) = fetch("sortie").await {
            LIVE.with(|l| l.borrow_mut().sortie = Some(millis(&e.expiry)));
        }
        if let Some(e) = fetch("archonHunt").await {
            LIVE.with(|l| l.borrow_mut().weekly = Some(millis(&e.expiry)));
        }
    });
}
