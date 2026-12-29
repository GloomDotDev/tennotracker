//! Live times from the community world-state API (api.warframestat.us, PC).
//! If it fails, a copy that a scheduled job keeps on the "feed" branch is read instead
//! (see .github/workflows/feed.yml). If that fails too, the built-in clocks are used.

use crate::alerts::{self, Alert};
use leptos::prelude::set_timeout;
use serde::Deserialize;
use std::cell::RefCell;
use std::time::Duration;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

const API: &str = "https://api.warframestat.us/pc";
const BACKUP: &str = "https://raw.githubusercontent.com/GloomDotDev/tennotracker/feed/feed.json";
/// How long a service may take to answer before it is given up on.
const PATIENCE: Duration = Duration::from_secs(8);
/// The copy's source updates about once a day. Older than this, something has stopped.
const BACKUP_MAX_AGE: i64 = 36 * 3_600_000;

#[derive(Deserialize)]
struct Event {
    activation: String,
    expiry: String,
    #[serde(default)]
    location: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Copy {
    updated: String,
    alerts: serde_json::Value,
    sortie: Option<serde_json::Value>,
    archon_hunt: Option<serde_json::Value>,
    void_trader: Option<serde_json::Value>,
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
    /// Whether the alerts on show came from the backup copy.
    pub backup: bool,
    /// When the feed was last asked.
    pub tried: i64,
}

thread_local! {
    static LIVE: RefCell<Live> = RefCell::default();
}

/// The latest answer. The countdowns redraw every second, so they pick up changes.
pub fn get() -> Live {
    LIVE.with(|l| l.borrow().clone())
}

async fn text(url: &str) -> Option<String> {
    let window = web_sys::window()?;
    // Skip the browser's cache, so that asking again really asks the feed.
    let fresh = web_sys::RequestInit::new();
    fresh.set_cache(web_sys::RequestCache::NoStore);
    let give_up = web_sys::AbortController::new().ok()?;
    fresh.set_signal(Some(&give_up.signal()));
    // Aborting a request that has finished does nothing, so the timer is left to run out.
    set_timeout(move || give_up.abort(), PATIENCE);
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str_and_init(url, &fresh))
        .await
        .ok()?
        .dyn_into()
        .ok()?;
    if !response.ok() {
        return None;
    }
    JsFuture::from(response.text().ok()?).await.ok()?.as_string()
}

/// The backup copy, if it can be read and is recent.
async fn backup() -> Option<Copy> {
    let copy: Copy = serde_json::from_str(&text(BACKUP).await?).ok()?;
    (js_sys::Date::now() as i64 - millis(&copy.updated) < BACKUP_MAX_AGE).then_some(copy)
}

/// One part of the live answer, or else the same part of the backup.
async fn event(path: &str, copy: &mut Option<Option<Copy>>, part: fn(&Copy) -> &Option<serde_json::Value>) -> Option<Event> {
    let live = text(&format!("{API}/{path}")).await.and_then(|t| serde_json::from_str(&t).ok());
    if live.is_some() {
        return live;
    }
    // Only ask for the backup once, however many parts are missing.
    if copy.is_none() {
        *copy = Some(backup().await);
    }
    let value = part(copy.as_ref()?.as_ref()?).clone()?;
    serde_json::from_value(value).ok()
}

/// Asks for alerts and records how it went.
pub async fn check_alerts() {
    LIVE.with(|l| l.borrow_mut().tried = js_sys::Date::now() as i64);
    let read = |t: &str| alerts::parse(t, millis);
    let mut found = text(&format!("{API}/alerts?language=en")).await.and_then(|t| read(&t)).map(|a| (a, js_sys::Date::now() as i64, false));
    if found.is_none() {
        found = backup().await.and_then(|c| Some((read(&c.alerts.to_string())?, millis(&c.updated), true)));
    }
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        l.failed = found.is_none();
        if let Some((alerts, at, from_backup)) = found {
            l.alerts = Some(alerts);
            l.checked = Some(at);
            l.backup = from_backup;
        }
    });
}

fn millis(iso: &str) -> i64 {
    js_sys::Date::parse(iso) as i64
}

pub fn refresh() {
    wasm_bindgen_futures::spawn_local(check_alerts());
    wasm_bindgen_futures::spawn_local(async {
        let mut copy = None;
        if let Some(e) = event("voidTrader", &mut copy, |c| &c.void_trader).await {
            let baro = Baro { arrives: millis(&e.activation), leaves: millis(&e.expiry), relay: e.location };
            LIVE.with(|l| l.borrow_mut().baro = Some(baro));
        }
        if let Some(e) = event("sortie", &mut copy, |c| &c.sortie).await {
            LIVE.with(|l| l.borrow_mut().sortie = Some(millis(&e.expiry)));
        }
        if let Some(e) = event("archonHunt", &mut copy, |c| &c.archon_hunt).await {
            LIVE.with(|l| l.borrow_mut().weekly = Some(millis(&e.expiry)));
        }
    });
}
