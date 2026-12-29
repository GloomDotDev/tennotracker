mod alerts;
mod app;
mod heat;
mod icons;
mod pledge;
mod live;
mod menu;
mod reset;
mod search;
mod stats;
mod tasks;

use leptos::prelude::*;
use reset::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use wasm_bindgen::{JsCast, closure::Closure};
use tasks::*;

const STORAGE_KEY: &str = "tennotracker-v1";
/// Where a save that cannot be read is put aside, so that starting fresh does not destroy it.
const DAMAGED_KEY: &str = "tennotracker-v1-damaged";

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// Task id -> reset period in which it was checked off.
    done: BTreeMap<String, i64>,
    hidden: BTreeSet<String>,
    /// Tasks starred to the top of the page, under Priority.
    starred: BTreeSet<String>,
    /// Sections hidden as a whole, as "Tab/Title".
    hidden_sections: BTreeSet<String>,
    /// Task id -> reset period it was skipped for. Skipped tasks count neither way.
    skipped: BTreeMap<String, i64>,
    /// (id, name, weekly)
    custom: Vec<(String, String, bool)>,
    /// UTC day number -> what was done that day.
    history: BTreeMap<i64, stats::Day>,
    /// Weekly reset number -> what was done that week.
    weeks: BTreeMap<i64, stats::Day>,
    /// Chosen highlight as (hue in degrees, chroma in thousandths). `None` is the default.
    accent: Option<(u16, u16)>,
    /// The syndicate pledged to and its ally. Empty until chosen.
    pledged: BTreeSet<String>,
    /// Which of the two is the pledge itself. `None` in an older save that listed two without saying.
    pledged_to: Option<String>,
    /// Set once history from before the pledge choice has been cleared of syndicates.
    pledges_upgraded: bool,
    /// The first-time pledge menu was put off with "Not Pledged Yet".
    pledge_later: bool,
    /// The star background turned off.
    stars_off: bool,
    /// Interface animations turned off.
    still: bool,
    /// Colour turned on. Off, the default, is pure black and white; the chosen colour is kept for later.
    tinted: bool,
    /// Alerts already looked at, by the feed's id.
    seen_alerts: BTreeSet<String>,
    hidden_alerts: BTreeSet<String>,
    done_alerts: BTreeSet<String>,
    /// When "Check Now" was last pressed, saved so that reloading does not reset the wait.
    pressed_check: i64,
}

/// How long a ticked task takes to fade before it moves to Completed.
const FADE: Duration = Duration::from_secs(5);
/// How long rows take to glide into a space left behind; matches the script in index.html.
const GLIDE: Duration = Duration::from_millis(300);
const COMPLETED: &str = "Completed";
/// The event sent once a change of light or dark has finished drawing.
const LOOKED: &str = "tenno-looked";
const ALERTS: &str = "Alerts";
/// Baro's stock can only be checked while he is in a relay.
const BARO_TASK: &str = "v-baro";
/// The shortest time, in milliseconds, that "Check Now" shows it is working.
const CHECK_SHOWS: i64 = 900;
const REFRESH_ICON: &str = r#"<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9"/><path d="M12.5 1.5v3h-3"/></svg>"#;

/// Tooltip for the skip button: a skip lasts until that task's own reset.
fn skip_label(r: Reset) -> &'static str {
    match r {
        Reset::Weekly => "Skip for this week",
        Reset::Daily | Reset::Sortie => "Skip for today",
        _ => "Skip until it resets",
    }
}

/// Shown in settings and at the foot of the page; the number comes from Cargo.toml.
const VERSION: &str = concat!("Version ", env!("CARGO_PKG_VERSION"));

const SWAP_ICON: &str = r#"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2.5 5.5h11M10.5 2.5l3 3-3 3M13.5 10.5h-11M5.5 7.5l-3 3 3 3"/></svg>"#;

const STAR_ICON: &str = r#"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" aria-hidden="true"><path d="m8 1.8 1.9 3.9 4.3.6-3.1 3 .7 4.3L8 11.6l-3.8 2 .7-4.3-3.1-3 4.3-.6z"/></svg>"#;

const SKIP_ICON: &str = r#"<svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true"><path d="M2 3.5 8 8 2 12.5zM8 3.5 14 8 8 12.5z"/></svg>"#;

fn eye_icon() -> impl IntoView {
    view! { <span class="icon-in" inner_html=r#"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" aria-hidden="true"><path d="M1.5 8s2.4-4.2 6.5-4.2S14.5 8 14.5 8 12.1 12.2 8 12.2 1.5 8 1.5 8z"/><circle cx="8" cy="8" r="1.8"/><path d="M2.5 13.5 13.5 2.5"/></svg>"#></span> }
}

fn cross_icon() -> impl IntoView {
    view! { <span class="icon-in">"×"</span> }
}

/// Task id -> when it was ticked, for rows that are still fading.
type Leaving = RwSignal<BTreeMap<String, i64>>;

/// Rows on their way out after a hide or skip: when it was pressed, and whether it was a skip.
/// Nothing changes until `FADE` is up, so Undo only has to forget the row.
#[derive(Clone, Copy)]
struct Pending(RwSignal<BTreeMap<String, (i64, bool)>>);

impl Pending {
    fn get(self, key: &str) -> Option<(i64, bool)> {
        self.0.with(|p| p.get(key).copied())
    }

    fn undo(self, key: &str) {
        self.0.update(|p| {
            p.remove(key);
        });
    }

    fn defer(self, key: String, skip: bool, act: impl FnOnce() + 'static) {
        let n = now_ms();
        self.0.update(|p| {
            p.insert(key.clone(), (n, skip));
        });
        set_timeout(
            move || {
                if self.0.with_untracked(|p| p.get(&key).map(|v| v.0)) == Some(n) {
                    act();
                    self.undo(&key);
                }
            },
            FADE,
        );
    }
}

/// The Undo button a row shows while it is on its way out.
fn undo_button(pending: Pending, key: String) -> impl IntoView {
    move || {
        pending.get(&key).map(|_| {
            let key = key.clone();
            view! { <button type="button" class="act undo" on:click=move |_| pending.undo(&key)>"Undo"</button> }
        })
    }
}

/// When a row's hide, skip or fade began. It only changes when one starts or ends.
fn began(pending: Pending, leaving: Leaving, waiting: String, fading: String) -> Memo<Option<i64>> {
    Memo::new(move |_| pending.get(&waiting).map(|p| p.0).or_else(|| leaving.with(|l| l.get(&fading).copied())))
}

/// A negative animation delay, so that a list rebuilt part-way through carries on rather than starting over.
fn delay(began: Option<i64>) -> String {
    began.map_or_else(String::new, |t| format!("{}ms", (t - now_ms()).min(0)))
}

fn is_skipped(s: &State, i: &Item, now: i64) -> bool {
    s.skipped.get(&i.id) == Some(&period(i.reset, now))
}

/// A section is hidden when asked for, or once every task in it is.
fn section_off(s: &State, g: &View_) -> bool {
    if g.title == "Daily Standing" {
        return false;
    }
    s.hidden_sections.contains(&key(g)) || (!g.items.is_empty() && g.items.iter().all(|i| s.hidden.contains(&i.id)))
}

/// Every task that is out of sight, on its own or with its section. None of these count.
/// A starred task stays in sight under Priority when only its section is hidden.
fn hidden_ids(s: &State) -> BTreeSet<String> {
    let mut out = s.hidden.clone();
    for g in groups(s).into_iter().filter(|g| s.hidden_sections.contains(&key(g))) {
        out.extend(g.items.into_iter().map(|i| i.id).filter(|id| !s.starred.contains(id)));
    }
    out
}

/// Starred and not hidden: listed under Priority instead of in its section.
fn is_priority(s: &State, id: &str) -> bool {
    s.starred.contains(id) && !s.hidden.contains(id) && !pledge::unpledged(s, id)
}

/// The starred tasks, under the section each came from.
fn priority(s: &State) -> Vec<View_> {
    let mut out = groups(s);
    for g in &mut out {
        g.items.retain(|i| is_priority(s, &i.id));
    }
    out.retain(|g| !g.items.is_empty());
    out
}

/// (done, total) over the starred tasks that are not skipped.
fn priority_tally(s: &State, now: i64) -> (usize, usize) {
    priority(s)
        .iter()
        .flat_map(|g| &g.items)
        .filter(|i| !is_skipped(s, i, now))
        .fold((0, 0), |(d, t), i| (d + (s.done.get(&i.id) == Some(&period(i.reset, now))) as usize, t + 1))
}

/// Stars a task, or takes the star off. Starring a hidden task brings it back.
fn toggle_star(s: &mut State, id: &str) {
    if is_priority(s, id) {
        s.starred.remove(id);
    } else {
        s.hidden.remove(id);
        s.starred.insert(id.to_string());
    }
}

/// Where a row is being shown.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// Its own section, from which it goes once ticked, skipped or starred.
    Section,
    /// A search's open results.
    Search,
    /// Under Completed, or the done half of a search.
    Done,
    /// The starred list at the top, where it stays whatever happens. Holds its section's name.
    Priority(&'static str),
}

fn toggle_section(s: &mut State, g: &View_) {
    // Daily Standing holds the pledged syndicates, so it cannot be hidden as a whole.
    if g.title == "Daily Standing" {
        return;
    }
    if section_off(s, g) {
        s.hidden_sections.remove(&key(g));
        // With every task hidden the section would stay away, so bring the tasks back too.
        if section_off(s, g) {
            for i in &g.items {
                s.hidden.remove(&i.id);
            }
        }
    } else {
        s.hidden_sections.insert(key(g));
    }
}

/// Skipped, unhidden tasks under the list they came from.
fn skipped(s: &State, now: i64) -> Vec<View_> {
    let hidden = hidden_ids(s);
    let mut out = groups(s);
    for g in &mut out {
        g.items.retain(|i| !hidden.contains(&i.id) && !pledge::unpledged(s, &i.id) && is_skipped(s, i, now));
    }
    out.retain(|g| !g.items.is_empty());
    out
}

/// Finished, unhidden tasks under the list they came from.
fn completed(s: &State, leaving: &BTreeMap<String, i64>, now: i64) -> Vec<View_> {
    let hidden = hidden_ids(s);
    let mut out = groups(s);
    for g in &mut out {
        g.items.retain(|i| {
            !hidden.contains(&i.id) && !pledge::unpledged(s, &i.id) && !leaving.contains_key(&i.id) && s.done.get(&i.id) == Some(&period(i.reset, now))
        });
    }
    out.retain(|g| !g.items.is_empty());
    out
}

#[derive(Clone, PartialEq)]
struct Item {
    id: String,
    name: String,
    custom: bool,
    reset: Reset,
}

#[derive(Clone, PartialEq)]
struct View_ {
    tab: Tab,
    title: &'static str,
    reset: Reset,
    items: Vec<Item>,
}

fn groups(s: &State) -> Vec<View_> {
    let mut out: Vec<View_> = GROUPS
        .iter()
        .map(|g| View_ {
            tab: g.tab,
            title: g.title,
            reset: g.reset,
            items: g
                .tasks
                .iter()
                .map(|&(id, name)| Item { id: id.into(), name: name.into(), custom: false, reset: reset_of(id, g.reset) })
                .collect(),
        })
        .collect();
    for (weekly, tab, reset) in [(false, Tab::Daily, Reset::Daily), (true, Tab::Weekly, Reset::Weekly)] {
        let items: Vec<_> = s
            .custom
            .iter()
            .filter(|c| c.2 == weekly)
            .map(|c| Item { id: c.0.clone(), name: c.1.clone(), custom: true, reset })
            .collect();
        if !items.is_empty() {
            out.push(View_ { tab, title: "My Tasks", reset, items });
        }
    }
    out
}

fn now_ms() -> i64 {
    js_sys::Date::now() as i64
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// A save with nothing in it, and nothing left to upgrade.
fn fresh() -> State {
    State { pledges_upgraded: true, ..State::default() }
}

/// What a save holds, or `None` when it cannot be read.
fn read_save(raw: &str) -> Option<State> {
    // Only an object is a save: a list would otherwise be read as one with everything left out.
    if !raw.trim_start().starts_with('{') {
        return None;
    }
    let mut s: State = serde_json::from_str(raw).ok()?;
    pledge::upgrade(&mut s);
    Some(s)
}

/// The saved state, a save that could not be read, and whether it is safe to write over what is stored.
fn load() -> (State, Option<String>, bool) {
    let store = storage();
    let read = |key: &str| store.as_ref().and_then(|s| s.get_item(key).ok().flatten()).filter(|v| !v.trim().is_empty());
    let Some(raw) = read(STORAGE_KEY) else { return (fresh(), read(DAMAGED_KEY), true) };
    match read_save(&raw) {
        Some(s) => (s, read(DAMAGED_KEY), true),
        None => {
            let copied = store.as_ref().is_some_and(|s| s.set_item(DAMAGED_KEY, &raw).is_ok());
            (fresh(), Some(raw), copied)
        }
    }
}

/// Trouble with the browser's storage, shared by the notices and Settings.
#[derive(Clone, Copy)]
struct Health {
    /// A save that could not be read, kept until the player discards it.
    damaged: RwSignal<Option<String>>,
    /// Off while that save has nowhere else to go, so that nothing is written over it.
    writable: RwSignal<bool>,
    /// The latest change did not reach storage.
    unsaved: RwSignal<bool>,
}

/// Says so when saved data could not be read, or a change could not be saved.
fn notices(health: Health, state: RwSignal<State>, theme: RwSignal<menu::Theme>) -> impl IntoView {
    let Health { damaged, writable, unsaved } = health;
    let sure = RwSignal::new(false);
    view! {
        {move || unsaved.get().then(|| view! {
            <div class="notice" role="alert">
                <p>"Your latest changes could not be saved: this browser's storage is full or blocked. Export your settings to keep them."</p>
                <div class="row">
                    <a class="act" href=move || menu::export_url(state, theme) download="tenno-tracker-settings.json">"Export Settings"</a>
                </div>
            </div>
        })}
        {move || damaged.get().map(|raw| view! {
            <div class="notice" role="alert">
                <p>{move || if writable.get() {
                    "Your saved data could not be read, so the tracker has started fresh. The old data is kept until you discard it."
                } else {
                    "Your saved data could not be read, and there is no room to keep a copy. Nothing new is saved until you start over, so download it first."
                }}</p>
                <div class="row">
                    <a class="act" download="tenno-tracker-old-data.json"
                        href=format!("data:application/json;charset=utf-8,{}", String::from(js_sys::encode_uri_component(&raw)))>"Download Old Data"</a>
                    <button type="button" class="act danger" on:click=move |_| {
                        if !sure.get_untracked() {
                            sure.set(true);
                            return;
                        }
                        sure.set(false);
                        if let Some(s) = storage() {
                            let _ = s.remove_item(DAMAGED_KEY);
                        }
                        damaged.set(None);
                        writable.set(true);
                    }>{move || match (sure.get(), writable.get()) {
                        (true, _) => "Confirm: Discard It",
                        (false, true) => "Discard Old Data",
                        (false, false) => "Start Over",
                    }}</button>
                </div>
            </div>
        })}
    }
}

fn key(g: &View_) -> String {
    format!("{:?}/{}", g.tab, g.title)
}

/// (done, total) over the tasks of a group that are neither hidden nor skipped.
fn tally(g: &View_, s: &State, now: i64) -> (usize, usize) {
    let off = s.hidden_sections.contains(&key(g));
    let shown = g.items.iter().filter(|i| {
        (!off || s.starred.contains(&i.id)) && !s.hidden.contains(&i.id) && !pledge::unpledged(s, &i.id) && !is_skipped(s, i, now)
    });
    shown.fold((0, 0), |(d, t), i| (d + (s.done.get(&i.id) == Some(&period(i.reset, now))) as usize, t + 1))
}

/// Today's dailies as the lists show them: (done, total). A tick that carries over midnight, such as a
/// Sortie's, still counts until that task resets.
fn dailies(s: &State, now: i64) -> (usize, usize) {
    groups(s)
        .iter()
        .filter(|g| g.tab == Tab::Daily)
        .map(|g| tally(g, s, now))
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}

/// The weeklies on the list in `week`, leaving out hidden and skipped ones, and which are ticked.
fn week_record(s: &State, week: i64) -> stats::Day {
    let hidden = hidden_ids(s);
    let mut record = stats::Day::default();
    for i in groups(s).into_iter().filter(|g| g.tab == Tab::Weekly).flat_map(|g| g.items) {
        if hidden.contains(&i.id) || s.skipped.get(&i.id) == Some(&week) {
            continue;
        }
        if s.done.get(&i.id) == Some(&week) {
            record.done.insert(i.id.clone());
        }
        record.shown.insert(i.id);
    }
    record
}

/// When the current countdown for `r` ends: the live time if there is one, else the built-in clock.
fn ends_at(r: Reset, n: i64) -> i64 {
    let live = live::get();
    let time = match r {
        Reset::Sortie => live.sortie,
        Reset::Weekly => live.weekly,
        Reset::Baro => live.baro.map(|b| if n < b.arrives { b.arrives } else { b.leaves }),
        _ => None,
    };
    time.filter(|&t| t > n)
        .or_else(|| if r == Reset::Baro { baro_leaves(n) } else { None })
        .unwrap_or_else(|| next_reset(r, n))
}

fn baro_here(n: i64) -> bool {
    match live::get().baro {
        Some(b) if n < b.leaves => n >= b.arrives,
        _ => baro_leaves(n).is_some(),
    }
}

/// The countdown for the side bar, which has no room for Baro's relay or, days out, the minutes.
/// How often a task on a clock of its own comes round.
fn every(r: Reset) -> Option<&'static str> {
    match r {
        Reset::EightHour => Some("Restocks every 8 hours"),
        Reset::Tenet | Reset::Coda => Some("Restocks every 4 days"),
        _ => None,
    }
}

fn short_timer(r: Reset, n: i64) -> String {
    if r != Reset::Baro {
        return timer(r, n);
    }
    let left = countdown(ends_at(r, n) - n);
    let left = match left.split_once("h ") {
        Some((days, _)) if days.contains('d') => format!("{days}h"),
        _ => left,
    };
    format!("{} {left}", if baro_here(n) { "Leaves in" } else { "Arrives in" })
}

fn timer(r: Reset, n: i64) -> String {
    let left = countdown(ends_at(r, n) - n);
    if r != Reset::Baro {
        return format!("Resets in {left}");
    }
    let relay = live::get().baro.filter(|b| n < b.leaves).map(|b| b.relay);
    match (baro_here(n), relay) {
        (true, Some(relay)) => format!("At {relay}, leaves in {left}"),
        (true, None) => format!("Baro is here for {left}"),
        (false, Some(relay)) => format!("Arrives at {relay} in {left}"),
        (false, None) => format!("Baro arrives in {left}"),
    }
}

/// The browser tab icon cannot see the page's colors, so it gets a copy of the logo with the tint written in.
fn tint_tab_icon(accent: Option<(u16, u16)>, mono: bool) {
    // The same three tints as --accent in style.css.
    let color = match accent {
        _ if mono => "#606060".to_string(),
        Some((hue, chroma)) => format!("oklch(0.5 {} {hue})", chroma.min(200) as f64 / 1000.0),
        None => "#5d4f8c".to_string(),
    };
    let svg = include_str!("../assets/logo.svg").replace("var(--accent, #606060)", &color);
    let link = web_sys::window().and_then(|w| w.document()).and_then(|d| d.query_selector("link[rel=icon]").ok().flatten());
    if let Some(link) = link {
        let data = String::from(js_sys::encode_uri_component(&svg));
        let _ = link.set_attribute("href", &format!("data:image/svg+xml,{data}"));
    }
}

/// Says that a change of look is complete. The theme control waits for this before it folds away.
fn settled() {
    if let (Some(window), Ok(event)) = (web_sys::window(), web_sys::Event::new(LOOKED)) {
        let _ = window.dispatch_event(&event);
    }
}

/// Makes a change of look as a cross-fade where the browser can, and at once where it cannot.
fn crossfade(change: impl FnOnce() + 'static) {
    // Only where it can be seen: a page that is not being drawn would leave the change waiting.
    let document = web_sys::window().and_then(|w| w.document()).filter(|d| !d.hidden());
    let start = document
        .as_ref()
        .and_then(|d| js_sys::Reflect::get(d, &"startViewTransition".into()).ok())
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok());
    match (start, document) {
        (Some(start), Some(document)) => {
            let Ok(fade) = start.call1(&document, &Closure::once_into_js(change)) else { return };
            let stuck = fade.clone();
            set_timeout(
                move || {
                    let skip = js_sys::Reflect::get(&stuck, &"skipTransition".into()).ok();
                    if let Some(skip) = skip.and_then(|f| f.dyn_into::<js_sys::Function>().ok()) {
                        let _ = skip.call0(&stuck);
                    }
                },
                Duration::from_millis(2500),
            );
            // A fade cut short by the next one turns its promises down. That is expected, so they are heard out.
            for name in ["ready", "finished", "updateCallbackDone"] {
                if let Ok(Ok(promise)) = js_sys::Reflect::get(&fade, &name.into()).map(|p| p.dyn_into::<js_sys::Promise>()) {
                    wasm_bindgen_futures::spawn_local(async move {
                        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
                        if name == "finished" {
                            settled();
                        }
                    });
                }
            }
        }
        _ => {
            change();
            settled();
        }
    }
}

/// Twinkling stars behind the page. Fixed seed, so the sky is the same on every visit.
fn sky() -> impl IntoView {
    let mut seed: u32 = 0x7E22_0517;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % 10_000) as f64 / 10_000.0
    };
    // Far to near: how many, size from and up to, dimmest from and by how much, seconds per twinkle from and by.
    let layers = [("far", 120, 1.0, 0.4, 0.05, 0.2, 4.5, 5.0), ("mid", 46, 1.5, 0.7, 0.12, 0.25, 3.0, 4.0), ("near", 14, 2.4, 1.0, 0.3, 0.3, 2.5, 3.0)];
    let layers = layers.map(|(depth, count, small, more, low, spread, quick, slow)| {
        let stars = (0..count)
            .map(|_| {
                let (x, y) = (next() * 100.0, next() * 100.0);
                let size = small + next() * more;
                let time = quick + next() * slow;
                let delay = next() * time;
                let low = low + next() * spread;
                let style = format!("left:{x:.2}%;top:{y:.2}%;width:{size:.1}px;height:{size:.1}px;--low:{low:.2};animation-duration:{time:.1}s;animation-delay:-{delay:.1}s");
                view! { <i style=style></i> }
            })
            .collect_view();
        view! { <div class=format!("layer {depth}")>{stars}</div> }
    });
    view! { <div class="sky" aria-hidden="true">{layers.into_iter().collect_view()}</div> }
}

#[component]
fn App() -> impl IntoView {
    let (loaded, damaged, writable) = load();
    let state = RwSignal::new(loaded);
    let health = Health { damaged: RwSignal::new(damaged), writable: RwSignal::new(writable), unsaved: RwSignal::new(false) };
    provide_context(health);
    let now = RwSignal::new(now_ms());
    let show_hidden = RwSignal::new(false);
    provide_context(Pending(RwSignal::new(BTreeMap::new())));
    let swapping = pledge::Swapping(RwSignal::new(None));
    provide_context(swapping);
    let leaving: Leaving = RwSignal::new(BTreeMap::new());
    let theme = RwSignal::new(menu::Theme::parse(
        storage().and_then(|s| s.get_item(menu::THEME_KEY).ok().flatten()).as_deref(),
    ));
    let system = web_sys::window().and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten());
    let system_dark = RwSignal::new(system.as_ref().is_none_or(|q| q.matches()));
    if let Some(query) = system {
        // Follow the browser if it switches while the page is open.
        let q = query.clone();
        let changed = Closure::<dyn Fn()>::new(move || system_dark.set(q.matches()));
        query.set_onchange(Some(changed.as_ref().unchecked_ref()));
        changed.forget();
    }
    // Set when another tab chose the look: that is taken up at once, with no fade.
    let elsewhere = StoredValue::new(false);
    Effect::new(move |_| {
        let choice = theme.get();
        let followed = elsewhere.get_value();
        elsewhere.set_value(false);
        if let Some(s) = storage() {
            let _ = s.set_item(menu::THEME_KEY, choice.name());
        }
        let shown = if choice.is_light(system_dark.get()) { "light" } else { "dark" };
        if let Some(root) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element())
            && root.get_attribute("data-theme").as_deref() != Some(shown)
        {
            let set = move || {
                let _ = root.set_attribute("data-theme", shown);
            };
            if followed || state.with_untracked(|s| s.still) {
                set();
                settled();
            } else {
                crossfade(set);
            }
        } else {
            settled();
        }
    });
    Effect::new(move |_| {
        let (stars_off, still) = state.with(|s| (s.stars_off, s.still));
        if let Some(root) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element()) {
            let _ = root.toggle_attribute_with_force("data-nostars", stars_off);
            let _ = root.toggle_attribute_with_force("data-still", still);
        }
    });
    Effect::new(move |_| {
        let (accent, mono) = state.with(|s| (s.accent, !s.tinted));
        if let Some(root) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element()) {
            let _ = if mono { root.set_attribute("data-mono", "") } else { root.remove_attribute("data-mono") };
            tint_tab_icon(accent, mono);
            match accent {
                Some((hue, chroma)) => {
                    let style = format!("--hi-h:{hue};--hi-c:{}", chroma.min(200) as f64 / 1000.0);
                    let _ = root.set_attribute("style", &style);
                    let _ = root.set_attribute("data-accent", "");
                }
                None => {
                    let _ = root.remove_attribute("style");
                    let _ = root.remove_attribute("data-accent");
                }
            }
        }
    });
    let selected = RwSignal::new(String::from("Daily/General"));
    // What is typed in the search box. While there is something, the board shows the matches.
    let query = RwSignal::new(String::new());
    let searching = Memo::new(move |_| query.with(|q| !q.trim().is_empty()));
    // An open swap menu does not follow to another section and back.
    Effect::new(move |_| {
        selected.track();
        swapping.0.set(None);
    });
    set_interval(move || now.set(now_ms()), Duration::from_secs(1));
    live::refresh();
    set_interval(live::refresh, Duration::from_secs(300));
    // A tab left in the background is throttled: catch up at once on coming back to it.
    window_event_listener(leptos::ev::Custom::<leptos::ev::Event>::new("visibilitychange"), move |_| {
        if web_sys::window().and_then(|w| w.document()).is_some_and(|d| !d.hidden()) {
            now.set(now_ms());
            if now_ms() - live::get().tried > 120_000 {
                live::refresh();
            }
        }
    });
    Effect::new(move |_| {
        if !health.writable.get() {
            return;
        }
        if let Ok(raw) = state.with(serde_json::to_string) {
            let saved = storage().is_some_and(|s| s.set_item(STORAGE_KEY, &raw).is_ok());
            if health.unsaved.get_untracked() == saved {
                health.unsaved.set(!saved);
            }
        }
    });
    // Another tab saved something: take it up, so that this one does not write its older copy over it.
    window_event_listener(leptos::ev::storage, move |ev| match ev.key().as_deref() {
        Some(STORAGE_KEY) => {
            if let Some(s) = ev.new_value().and_then(|raw| read_save(&raw)) {
                now.set(now_ms());
                state.set(s);
            }
        }
        Some(menu::THEME_KEY) => {
            elsewhere.set_value(true);
            theme.set(menu::Theme::parse(ev.new_value().as_deref()));
        }
        Some(DAMAGED_KEY) => health.damaged.set(ev.new_value()),
        _ => {}
    });

    // A tick or skip from Baro's last visit is dropped once he has gone, so the task stays on show.
    Effect::new(move |_| {
        if !baro_here(now.get())
            && state.with_untracked(|s| s.done.contains_key(BARO_TASK) || s.skipped.contains_key(BARO_TASK))
        {
            state.update(|s| {
                s.done.remove(BARO_TASK);
                s.skipped.remove(BARO_TASK);
            });
        }
    });

    // Record which dailies are on today's list, for the average.
    let today = Memo::new(move |_| now.get().div_euclid(MS_DAY));
    Effect::new(move |_| {
        let day = today.get();
        let shown: BTreeSet<String> = state.with(|s| {
            let hidden = hidden_ids(s);
            groups(s)
                .iter()
                .filter(|g| g.tab == Tab::Daily)
                .flat_map(|g| &g.items)
                .filter(|i| !hidden.contains(&i.id) && !pledge::unpledged(s, &i.id) && !is_skipped(s, i, now_ms()))
                .map(|i| i.id.clone())
                .collect()
        });
        let record = state.with(|s| {
            let mut record = s.history.get(&day).cloned().unwrap_or_default();
            record.shown = shown;
            pledge::settle(s, &mut record, pledge::today(day * MS_DAY));
            record
        });
        if state.with_untracked(|s| s.history.get(&day) != Some(&record)) {
            state.update(|s| {
                s.history.insert(day, record);
            });
        }
    });

    // The same for weeklies, by week. A tick lasts until the reset, so both halves are read from the state.
    let this_week = Memo::new(move |_| period(Reset::Weekly, now.get()));
    Effect::new(move |_| {
        let week = this_week.get();
        let record = state.with(|s| week_record(s, week));
        if state.with_untracked(|s| s.weeks.get(&week) != Some(&record)) {
            state.update(|s| {
                s.weeks.insert(week, record);
            });
        }
    });

    // Memos, so that ticking a box does not rebuild the list and lose keyboard focus.
    // The sections on show: hidden ones only come back with "Show Hidden".
    let listed = Memo::new(move |_| {
        state.with(|s| groups(s).into_iter().filter(|g| show_hidden.get() || !section_off(s, g)).collect::<Vec<_>>())
    });
    let current = Memo::new(move |_| {
        listed.with(|v| v.iter().find(|g| key(g) == selected.get()).or_else(|| v.first()).cloned())
    });

    let finished = Memo::new(move |_| state.with(|s| leaving.with(|l| completed(s, l, now.get()))));
    // Starred tasks are listed once, under Priority, so the lists under Completed leave them out.
    let unstarred = move |list: Vec<View_>| {
        state.with(|s| {
            let mut list = list;
            for g in &mut list {
                g.items.retain(|i| !is_priority(s, &i.id));
            }
            list.retain(|g| !g.items.is_empty());
            list
        })
    };
    let finished_below = Memo::new(move |_| unstarred(finished.get()));
    let skipped_now = Memo::new(move |_| state.with(|s| skipped(s, now.get())));
    let passed = Memo::new(move |_| unstarred(skipped_now.get()));
    // Every starred task, on show or not. One that is hidden stays in the page, so what is under it can glide up.
    let starred = Memo::new(move |_| {
        state.with(|s| {
            let mut out = Vec::new();
            for g in groups(s) {
                let (daily, r, title) = (g.tab == Tab::Daily, g.reset, g.title);
                out.extend(g.items.into_iter().filter(|i| s.starred.contains(&i.id)).map(|i| (i, r, daily, title)));
            }
            out
        })
    });
    let any_starred = Memo::new(move |_| state.with(|s| !priority(s).is_empty()));
    let pinned = move || {
        (!searching.get()).then(|| {
            let count = move || {
                let (d, t) = state.with(|s| priority_tally(s, now.get()));
                format!("{d} of {t} done")
            };
            view! {
                <div class="pinned" style:display=move || if any_starred.get() { "" } else { "none" }>
                    <div class="pinhead"><h2>"Priority"</h2><span>{count}</span></div>
                    <ul>
                        <For
                            each=move || starred.get()
                            key=|(i, _, daily, _)| (i.id.clone(), i.name.clone(), *daily)
                            children=move |(i, r, daily, title)| row(i, r, daily, Place::Priority(title), state, now, show_hidden, leaving)
                        />
                    </ul>
                </div>
            }
        })
    };

    let name = RwSignal::new(String::new());
    let weekly = RwSignal::new(false);
    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let n = name.get_untracked().trim().to_string();
        if n.is_empty() {
            return;
        }
        let w = weekly.get_untracked();
        state.update(|s| {
            s.custom.push((format!("custom-{}", now_ms()), n, w));
            // A new task should be seen, even if its section had been hidden.
            s.hidden_sections.remove(if w { "Weekly/My Tasks" } else { "Daily/My Tasks" });
        });
        selected.set(if w { "Weekly/My Tasks" } else { "Daily/My Tasks" }.into());
        query.set(String::new());
        name.set(String::new());
    };

    let nav = move || {
        [(Tab::Daily, "Daily", "daily"), (Tab::Weekly, "Weekly", "weekly"), (Tab::Other, "Other", "other")]
            .into_iter()
            .map(|(tab, heading, kind)| {
                let links: Vec<_> = listed.get().into_iter().filter(|g| g.tab == tab).collect();
                (!links.is_empty()).then(|| {
                    let links = links.into_iter().map(|g| nav_link(g, state, now, selected, current, query)).collect_view();
                    view! { <div class=format!("navgroup {kind}")><h2>{heading}</h2>{links}</div> }
                })
            })
            .collect_view()
    };
    // What the feed holds right now, without the ones that have run out.
    let alerts = Memo::new(move |_| {
        let t = now.get();
        live::get().alerts.map(|v| v.into_iter().filter(|a| a.ends > t).collect::<Vec<_>>())
    });
    // Ticked alerts, for as long as the feed still lists them.
    let ticked = Memo::new(move |_| {
        alerts.with(|v| state.with(|s| leaving.with(|l| {
            v.iter().flatten()
                .filter(|a| s.done_alerts.contains(&a.id) && !s.hidden_alerts.contains(&a.id) && !l.contains_key(&alert_key(&a.id)))
                .cloned()
                .collect::<Vec<_>>()
        })))
    });
    let total = move || finished.with(|v| v.iter().map(|g| g.items.len()).sum::<usize>()) + ticked.with(Vec::len);
    let unseen = Memo::new(move |_| {
        alerts.with(|v| state.with(|s| v.iter().flatten().filter(|a| !s.seen_alerts.contains(&a.id) && !s.hidden_alerts.contains(&a.id) && !s.done_alerts.contains(&a.id)).count()))
    });
    // Looking at the page is what marks alerts as seen; ids that have gone are dropped.
    Effect::new(move |_| {
        if selected.get() != ALERTS {
            return;
        }
        if let Some(ids) = alerts.get().map(|v| v.into_iter().map(|a| a.id).collect::<BTreeSet<_>>())
            && state.with_untracked(|s| s.seen_alerts != ids)
        {
            state.update(|s| s.seen_alerts = ids);
        }
    });
    let board = move || {
        if searching.get() {
            return search::page(query, state, now, show_hidden, leaving, alerts).into_any();
        }
        if selected.get() == ALERTS {
            return alerts_page(alerts, state, now, show_hidden, leaving).into_any();
        }
        if selected.get() != COMPLETED {
            return match current.get() {
                Some(g) => group(g, state, now, show_hidden, leaving).into_any(),
                None => view! { <p class="empty">"Every section is hidden. Tick Show Hidden to bring one back."</p> }.into_any(),
            };
        }
        let sections = finished_below
            .get()
            .into_iter()
            .map(|g| {
                let daily = g.tab == Tab::Daily;
                let rows = g.items.into_iter()
                    .map(|i| row(i, g.reset, daily, Place::Done, state, now, show_hidden, leaving))
                    .collect_view();
                view! { <h3>{format!("{:?}: {}", g.tab, g.title)}</h3><ul>{rows}</ul> }
            })
            .collect_view();
        let passed_sections = passed
            .get()
            .into_iter()
            .map(|g| {
                let daily = g.tab == Tab::Daily;
                let rows = g.items.into_iter()
                    .map(|i| row(i, g.reset, daily, Place::Done, state, now, show_hidden, leaving))
                    .collect_view();
                view! { <h3>{format!("Skipped, {:?}: {}", g.tab, g.title)}</h3><ul>{rows}</ul> }
            })
            .collect_view();
        let alert_section = move || {
            let done = ticked.get();
            (!done.is_empty()).then(|| {
                let current: Vec<String> = alerts.with_untracked(|v| v.iter().flatten().map(|a| a.id.clone()).collect());
                let cards = done.into_iter()
                    .map(|a| alert_card(a, true, current.clone(), state, now, show_hidden, leaving))
                    .collect_view();
                view! { <h3>{ALERTS}</h3><ul>{cards}</ul> }
            })
        };
        view! {
            <header class="boardhead">
                <div class="titleline"><h2>{COMPLETED}</h2></div>
                <p><span>{move || if total() == 0 { "Nothing completed yet." } else { "Untick something to put it back." }}</span></p>
            </header>
            {sections}
            {alert_section}
            {passed_sections}
        }
        .into_any()
    };

    view! {
        {sky()}
        <main>
            <div class="layout">
                <nav aria-label="Task lists" class:searching=move || searching.get()>
                    // Phones only: the sheet behind the menu, which slides up with it.
                    <div class="plate" aria-hidden="true"></div>
                    <h1><span class="logo" inner_html=include_str!("../assets/logo.svg")></span>"Tenno Tracker"</h1>
                    // On phones this is the part that slides open above the bar.
                    <div class="drawer"><div class="menubody">
                    {nav}
                    <div class="navgroup extra">
                        <button class:active=move || selected.get() == ALERTS class:news=move || { unseen.get() > 0 }
                            on:click=move |_| { query.set(String::new()); selected.set(ALERTS.into()) }>
                            <span class="title">{ALERTS}</span>
                            <span class="left">{move || match (unseen.get(), alerts.with(|v| state.with(|s| v.as_ref().map(|v| v.iter().filter(|a| !s.hidden_alerts.contains(&a.id) && !s.done_alerts.contains(&a.id)).count())))) {
                                (0, Some(n)) => n.to_string(),
                                (0, None) => "–".to_string(),
                                (n, _) => format!("{n} new"),
                            }}</span>
                        </button>
                        <button class:active=move || selected.get() == COMPLETED
                            on:click=move |_| { query.set(String::new()); selected.set(COMPLETED.into()) }>
                            <span class="title">{COMPLETED}</span>
                            <span class="left">{total}</span>
                        </button>
                    </div>
                    </div></div>
                    // Phones only: the collapsed bar. index.html opens and closes the menu above it.
                    <div class="dock">
                        <button type="button" data-step="-1" aria-label="Previous section" inner_html=icons::LEFT></button>
                        <button type="button" class="sheet" class:news=move || { unseen.get() > 0 } aria-expanded="false">
                            <span class="now">{move || match selected.get() {
                                _ if searching.get() => "Search".to_string(),
                                s if s == ALERTS || s == COMPLETED => s,
                                _ => current.get().map_or_else(|| "Menu".to_string(), |g| g.title.to_string()),
                            }}</span>
                            <span class="hint">"All sections"</span>
                        </button>
                        <button type="button" data-step="1" aria-label="Next section" inner_html=icons::RIGHT></button>
                    </div>
                </nav>
                <div class="content">
                    <div class="bar">
                        // Shown on phones, where the menu moves to the bottom of the screen.
                        <h1 class="brand"><span class="logo" inner_html=include_str!("../assets/logo.svg")></span><span class="word">"Tenno Tracker"</span></h1>
                        <menu::Summary state now />
                        <menu::Controls state theme />
                    </div>
                    {notices(health, state, theme)}
                    {search::field(query)}
                    // Outside the board, so that it stays put while sections swipe past underneath.
                    {pinned}
                    <div class="board">
                    {board}
                    </div>
                    <div class="tools">
                        <label><input type="checkbox"
                            on:change:target=move |ev| show_hidden.set(ev.target().checked()) />" Show Hidden"</label>
                    </div>
                    <form class="add" on:submit=add>
                        <input type="text" aria-label="New task" placeholder="Add your own task" maxlength="100" prop:value=name
                            on:input:target=move |ev| name.set(ev.target().value()) />
                        {how_often(weekly)}
                        <button type="submit">"Add Task"</button>
                    </form>
                </div>
            </div>
            <footer class="version">{VERSION}</footer>
        </main>
    }
}

/// Daily or Weekly for a new task: a button that opens a small glass menu.
fn how_often(weekly: RwSignal<bool>) -> impl IntoView {
    let open = RwSignal::new(false);
    let name = |w: bool| if w { "Weekly" } else { "Daily" };
    // On the window, as Safari leaves a tapped button without the focus.
    window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.key() == "Escape" {
            open.set(false);
        }
    });
    view! {
        <div class="picker">
            <button type="button" class="pick" aria-label=move || format!("How often: {}", name(weekly.get()))
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|o| *o = !*o)>
                {move || name(weekly.get())}
                <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 6.5 5 3.5l3 3"/></svg>
            </button>
            <Show when=move || open.get()>
                // Catches a click anywhere else and closes the menu.
                <div class="catch" on:click=move |_| open.set(false)></div>
                <div class="choices" role="group" aria-label="How often">
                    {[false, true].map(|w| view! {
                        <button type="button" aria-pressed=move || (weekly.get() == w).to_string()
                            on:click=move |_| { weekly.set(w); open.set(false); }>{name(w)}</button>
                    })}
                </div>
            </Show>
        </div>
    }
}

/// The live alerts, with a button to ask again.
fn alerts_page(
    alerts: Memo<Option<Vec<alerts::Alert>>>,
    state: RwSignal<State>,
    now: RwSignal<i64>,
    show_hidden: RwSignal<bool>,
    leaving: Leaving,
) -> impl IntoView {
    let busy = RwSignal::new(false);
    let wait = move || state.with(|s| alerts::wait_left(s.pressed_check, now.get()));
    let check = move |_| {
        let began = now_ms();
        if busy.get_untracked() || state.with_untracked(|s| alerts::wait_left(s.pressed_check, began)) > 0 {
            return;
        }
        busy.set(true);
        state.update(|s| s.pressed_check = began);
        wasm_bindgen_futures::spawn_local(async move {
            live::check_alerts().await;
            // Redraw at once, and let the animation be seen even when the answer is instant.
            now.try_set(now_ms());
            let rest = (CHECK_SHOWS - (now_ms() - began)).max(0);
            set_timeout(move || { busy.try_set(false); }, Duration::from_millis(rest as u64));
        });
    };
    let status = move || {
        let t = now.get();
        let live = live::get();
        let ago = live.checked.map(|c| match (t - c).max(0) / 60_000 {
            0 => "just now".to_string(),
            1 => "1 minute ago".to_string(),
            n if n < 60 => format!("{n} minutes ago"),
            n if n < 120 => "1 hour ago".to_string(),
            n => format!("{} hours ago", n / 60),
        });
        match (busy.get(), live.failed, ago) {
            (true, _, _) => "Checking…".to_string(),
            (_, true, Some(ago)) => format!("The alert service could not be reached. Showing alerts from {ago}."),
            (_, true, None) => "The alert service could not be reached.".to_string(),
            (_, false, Some(ago)) if live.backup => format!("From the backup feed. Game data from {ago}; newer alerts may be missing."),
            (_, false, Some(ago)) => format!("Checked {ago}"),
            (_, false, None) => "Checking…".to_string(),
        }
    };
    let list = move || {
        alerts.get().map(|v| {
            if v.is_empty() {
                return view! { <p class="empty">"No alerts are running right now."</p> }.into_any();
            }
            let ids: Vec<String> = v.iter().map(|a| a.id.clone()).collect();
            let current = ids.clone();
            let (ids2, ids3) = (ids.clone(), ids.clone());
            let all_hidden = move || !show_hidden.get() && state.with(|s| ids.iter().all(|id| s.hidden_alerts.contains(id)));
            // Nothing on show, and at least one of them because it was ticked.
            let all_done = move || state.with(|s| leaving.with(|l| {
                let ticked = |id: &String| s.done_alerts.contains(id) && !l.contains_key(&alert_key(id));
                ids2.iter().any(ticked) && ids3.iter().all(|id| ticked(id) || (!show_hidden.get() && s.hidden_alerts.contains(id)))
            }));
            let cards = v.into_iter()
                .map(|a| alert_card(a, false, current.clone(), state, now, show_hidden, leaving))
                .collect_view();
            view! {
                <ul>{cards}</ul>
                {move || if all_done() {
                    Some(view! { <p class="empty">"Nothing left here. Ticked alerts are under Completed."</p> })
                } else {
                    all_hidden().then(|| view! { <p class="empty">"Every alert is hidden. Tick Show Hidden to see them."</p> })
                }}
            }.into_any()
        })
    };
    view! {
        <header class="boardhead">
            <div class="titleline"><h2>{ALERTS}</h2></div>
            <p>
                <span role="status">{status}</span>
                <button type="button" class="act check" class:busy=move || busy.get() disabled=move || { busy.get() || wait() > 0 } on:click=check>
                    <span class="spin" inner_html=REFRESH_ICON></span>
                    {move || match (busy.get(), wait()) {
                        (true, _) => "Checking…".to_string(),
                        (false, 0) => "Check Now".to_string(),
                        (false, n) => format!("Wait {n}s"),
                    }}
                </button>
            </p>
        </header>
        <div class="feed" class:busy=move || busy.get()>{list}</div>
    }
}

fn alert_key(id: &str) -> String {
    format!("alert:{id}")
}

/// One alert, with a box to tick it off and a button to hide it, like a task.
fn alert_card(
    a: alerts::Alert,
    in_completed: bool,
    current: Vec<String>,
    state: RwSignal<State>,
    now: RwSignal<i64>,
    show_hidden: RwSignal<bool>,
    leaving: Leaving,
) -> impl IntoView {
    let ends = a.ends;
    let (id, id2, id3) = (a.id.clone(), a.id.clone(), a.id.clone());
    let fading = alert_key(&a.id);
    let (fading2, fading3) = (fading.clone(), fading.clone());
    let hidden = Memo::new(move |_| state.with(|s| s.hidden_alerts.contains(&id)));
    let done = Memo::new(move |_| state.with(|s| s.done_alerts.contains(&id2)));
    let label = format!("alert: {} {}", a.title, a.reward);
    let current2 = current.clone();
    let pending = expect_context::<Pending>();
    let tick = move |_| {
        let n = now_ms();
        let key = fading3.clone();
        pending.undo(&key);
        state.update(|s| {
            if !s.done_alerts.remove(&id3) {
                // Alerts that have ended are forgotten, so the saved list stays short.
                s.done_alerts.retain(|d| current.contains(d));
                s.done_alerts.insert(id3.clone());
            }
        });
        if state.with_untracked(|s| s.done_alerts.contains(&id3)) {
            leaving.update(|l| { l.insert(key.clone(), n); });
            set_timeout(move || leaving.update(|l| if l.get(&key) == Some(&n) { l.remove(&key); }), FADE);
        } else {
            leaving.update(|l| { l.remove(&key); });
        }
    };
    let key = alert_key(&a.id);
    let (key2, key4) = (key.clone(), key.clone());
    let since = began(pending, leaving, key.clone(), key.clone());
    let id4 = a.id;
    let toggle = move |_| {
        // Unhiding is immediate; hiding waits, so it can be undone.
        if state.with_untracked(|s| s.hidden_alerts.contains(&id4)) {
            state.update(|s| {
                s.hidden_alerts.remove(&id4);
            });
            return;
        }
        let (id, current) = (id4.clone(), current2.clone());
        pending.defer(key.clone(), false, move || {
            state.update(|s| {
                s.hidden_alerts.retain(|h| current.contains(h));
                s.hidden_alerts.insert(id);
            })
        });
    };
    view! {
        <li class="alert" class:fizzle=move || pending.get(&key2).is_some() class:gift=a.gift class:done=move || done.get() class:faded=move || hidden.get()
            class:leaving=move || !in_completed && leaving.with(|l| l.contains_key(&fading))
            style:--since=move || delay(since.get())
            style:display=move || {
                let gone = !in_completed && done.get() && !leaving.with(|l| l.contains_key(&fading2));
                if gone || (hidden.get() && !show_hidden.get()) { "none" } else { "" }
            }>
            <label>
                <input type="checkbox" prop:checked=move || done.get() on:change=tick />
                <span class="text">
                    <span class="name">{a.title}</span>
                    <span class="reward">{a.reward}</span>
                    <span class="until">{a.details}</span>
                    <span class="until">{move || format!("Ends in {}", countdown(ends - now.get()))}</span>
                </span>
            </label>
            <div class="ticks">
                <button type="button" class="tick" on:click=toggle
                    aria-label=move || format!("{} {label}", if hidden.get() { "Unhide" } else { "Hide" })
                    title=move || if hidden.get() { "Unhide" } else { "Hide alert" }>{eye_icon()}</button>
            </div>
            {undo_button(pending, key4)}
        </li>
    }
}

fn nav_link(
    g: View_,
    state: RwSignal<State>,
    now: RwSignal<i64>,
    selected: RwSignal<String>,
    current: Memo<Option<View_>>,
    query: RwSignal<String>,
) -> impl IntoView {
    let k = key(&g);
    let (k2, title, r) = (k.clone(), g.title, g.reset);
    let off = g.clone();
    let counts = Memo::new(move |_| state.with(|s| tally(&g, s, now.get())));
    view! {
        <button
            class:active=move || ![COMPLETED, ALERTS].contains(&selected.get().as_str()) && current.with(|c| c.as_ref().is_some_and(|c| key(c) == k2))
            class:complete=move || { let (d, t) = counts.get(); t > 0 && d == t }
            class:faded=move || state.with(|s| section_off(s, &off))
            class:wide={r == Reset::Baro}
            on:click=move |_| { query.set(String::new()); selected.set(k.clone()) }
        >
            <span class="title">{title}<small>{move || {
                let text = if title == ROTATING { "Every 4 days".to_string() } else { short_timer(r, now.get()) };
                match text.strip_prefix("Resets in ") {
                    Some(left) => view! { <span class="pre">"Resets in "</span>{left.to_string()} }.into_any(),
                    None => text.into_any(),
                }
            }}</small></span>
            <span class="left">{move || {
                let (d, t) = counts.get();
                match (t > 0 && d == t, r) {
                    (true, _) => "✓".to_string(),
                    // Baro is a visit to make rather than a tally: his entry shows only the countdown until ticked.
                    (false, Reset::Baro) => String::new(),
                    (false, _) => format!("{} left", t - d),
                }
            }}</span>
        </button>
    }
}

#[allow(clippy::too_many_arguments)]
fn row(
    item: Item,
    r: Reset,
    daily: bool,
    place: Place,
    state: RwSignal<State>,
    now: RwSignal<i64>,
    show_hidden: RwSignal<bool>,
    leaving: Leaving,
) -> impl IntoView {
            let Item { id, name, custom, reset: own } = item;
            let in_completed = place == Place::Done;
            let pinned = match place {
                Place::Priority(section) => Some(section),
                _ => None,
            };
            // A smaller step under the task before it. Tau incursions hang from the Steel Path ones;
            // the Steel Path Descendia takes the normal one's place once that is no longer on show.
            let is_tau = id == "tau-incursions";
            let is_step = id == "descendia-sp";
            // Whether the task above is still on the list.
            let above = move |first: &str| state.with(|s| {
                // It has to be in the same list: nothing leaves Priority, and a starred one has left its section.
                if pinned.is_some() {
                    return is_priority(s, first);
                }
                if place == Place::Section && is_priority(s, first) {
                    return false;
                }
                let due = period(r, now.get());
                let ticked = s.done.get(first) == Some(&due) && !leaving.with(|l| l.contains_key(first));
                let away = s.skipped.get(first) == Some(&due) || (s.hidden.contains(first) && !show_hidden.get());
                !ticked && !away
            });
            let tied = move || is_tau && !in_completed && above("incursions");
            let sub = move || tied() || (is_tau && in_completed) || (is_step && !in_completed && above("descendia"));
            // When the Steel Path task goes, the tau one swoops up into its place.
            let risen = RwSignal::new(false);
            Effect::new(move |was: Option<bool>| {
                let is = tied();
                if was == Some(true) && !is {
                    risen.set(true);
                    set_timeout(move || { let _ = risen.try_set(false); }, Duration::from_millis(900));
                }
                is
            });
            let is_baro = id == BARO_TASK;
            let syndicate = pledge::is_syndicate(&id);
            let can_swap = syndicate && !in_completed;
            let swapping = expect_context::<pledge::Swapping>();
            let (swap_id, swap_open, swap_name) = (id.clone(), id.clone(), name.clone());
            let (ally_id, ally_id2) = (id.clone(), id.clone());
            let swapping_this = move || swapping.0.with(|o| o.as_deref() == Some(swap_open.as_str()));
            let other = id.clone();
            let locked = move || is_baro && !baro_here(now.get());
            let f2 = id.clone();
            let g = id.clone();
            let skip_item = Item { id: id.clone(), name: String::new(), custom, reset: own };
            let (hide_name, skip_name, star_name) = (name.clone(), name.clone(), name.clone());
            let (star_id, star_id2, star_id3, pin_id) = (id.clone(), id.clone(), id.clone(), id.clone());
            let starred = move || state.with(|s| is_priority(s, &star_id));
            let passed = move || state.with(|s| is_skipped(s, &skip_item, now.get()));
            let (passed_row, passed_label, passed_title) = (passed.clone(), passed.clone(), passed.clone());
            let id_for_time = id.clone();
            let (a, b, c, d, e, f) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id);
            let done = move || state.with(|s| s.done.get(&a) == Some(&period(own, now.get())));
            let hidden = move || state.with(|s| s.hidden.contains(&b));
            let hidden_btn = hidden.clone();
            let hidden_class = hidden.clone();
            let hidden_class2 = hidden.clone();
            let done_btn = done.clone();
            let pending = expect_context::<Pending>();
            let since = began(pending, leaving, id_for_time.clone(), id_for_time.clone());
            // A removed custom task leaves the page a moment before it leaves the list, so the rows under it can glide up.
            let removed = RwSignal::new(false);
            // A Priority row stays on show, so once it has faded or shaken away it fades back in.
            let back = RwSignal::new(false);
            if pinned.is_some() {
                let (task, passed) = (id_for_time.clone(), passed.clone());
                Effect::new(move |was: Option<(bool, bool)>| {
                    let is = (leaving.with(|l| l.contains_key(&task)), passed());
                    let ticked = || state.with_untracked(|s| s.done.get(&task) == Some(&period(own, now.get_untracked())));
                    if was.is_some_and(|(fading, skipped)| (fading && !is.0 && ticked()) || (!skipped && is.1)) {
                        back.set(true);
                        set_timeout(move || { let _ = back.try_set(false); }, GLIDE);
                    }
                    is
                });
            }
            // Whether a tick sends this row into the one above, settled when it is ticked: only if that one is staying.
            let merging = RwSignal::new(false);
            let toggle = move |_| {
                let n = now_ms();
                let p = period(own, n);
                // Ticking a row that is on its way out keeps it: the hide or skip is called off.
                pending.undo(&c);
                if is_tau && !in_completed && pinned.is_none() {
                    let above = "incursions";
                    let due = period(r, n);
                    let staying = state.with_untracked(|s| {
                        s.done.get(above) != Some(&due) && s.skipped.get(above) != Some(&due) && (!s.hidden.contains(above) || show_hidden.get_untracked())
                    }) && pending.0.with_untracked(|p| !p.contains_key(above));
                    merging.set(staying);
                }
                if state.with_untracked(|s| s.done.get(&c) != Some(&p)) {
                    leaving.update(|l| { l.insert(c.clone(), n); });
                }
                state.update(|s| {
                    s.skipped.remove(&c);
                    if daily {
                        let day = s.history.entry(n.div_euclid(MS_DAY)).or_default();
                        if s.done.get(&c) == Some(&p) {
                            day.done.remove(&c);
                        } else {
                            day.done.insert(c.clone());
                        }
                    }
                    if s.done.get(&c) == Some(&p) {
                        s.done.remove(&c);
                    } else {
                        s.done.insert(c.clone(), p);
                    }
                });
                if state.with_untracked(|s| s.done.get(&c) == Some(&p)) {
                    let id = c.clone();
                    leaving.update(|l| { l.insert(id.clone(), n); });
                    set_timeout(move || leaving.update(|l| if l.get(&id) == Some(&n) { l.remove(&id); }), FADE);
                } else {
                    leaving.update(|l| { l.remove(&c); });
                }
            };
            let key = d.clone();
            let (key2, key3, key4, key5, key6) = (key.clone(), key.clone(), key.clone(), key.clone(), key.clone());
            // Hiding, removing and skipping wait out their animation, so they can be undone.
            let hide = move |_| {
                if !custom && state.with_untracked(|s| s.hidden.contains(&e)) {
                    state.update(|s| {
                        s.hidden.remove(&e);
                    });
                    return;
                }
                let (d, e) = (d.clone(), e.clone());
                pending.defer(key.clone(), false, move || {
                    if custom {
                        removed.try_set(true);
                        set_timeout(
                            move || {
                                state.update(|s| {
                                    s.custom.retain(|t| t.0 != d);
                                    s.done.remove(&d);
                                    s.starred.remove(&d);
                                })
                            },
                            GLIDE,
                        );
                    } else {
                        state.update(|s| {
                            s.hidden.insert(e);
                        });
                    }
                });
            };
            let skip = move |_| {
                let p = period(own, now_ms());
                if state.with_untracked(|s| s.skipped.get(&g) == Some(&p)) {
                    state.update(|s| {
                        s.skipped.remove(&g);
                    });
                    return;
                }
                let g = g.clone();
                pending.defer(key2.clone(), true, move || {
                    state.update(|s| {
                        s.skipped.insert(g, p);
                    })
                });
            };
            let star = move |_| {
                pending.undo(&key5);
                state.update(|s| toggle_star(s, &star_id2));
            };
            let skipped_here = {
                let passed = passed_title.clone();
                move || pinned.is_some() && passed()
            };
            let skipped_class = skipped_here.clone();
            view! {
                <li class:fizzle=move || pending.get(&key3).is_some_and(|p| !p.1)
                    class:slide=move || pending.get(&key4).is_some_and(|p| p.1)
                    class:done=done.clone() class:faded=hidden_class class:passed=skipped_class class:sub=sub class:tied=tied class:merging=move || merging.get() class:risen=move || risen.get() class:locked=locked class:swapping=swapping_this class:back=move || back.get()
                    title=move || locked().then_some("Available when Baro Ki'Teer is in a relay")
                    style:--since=move || delay(since.get())
                    class:leaving=move || !in_completed && leaving.with(|l| l.contains_key(&f))
                    style:display={
                    let done = done.clone();
                    let id_ = f2.clone();
                    move || {
                        // Priority keeps its rows: ticked and skipped ones stay, marked as such.
                        let away = || match place {
                            Place::Done => false,
                            Place::Priority(_) => !state.with(|s| is_priority(s, &id_)),
                            Place::Section | Place::Search => {
                                (done() && !leaving.with(|l| l.contains_key(&id_)))
                                    || passed_row()
                                    || (hidden() && !show_hidden.get())
                                    || state.with(|s| pledge::unpledged(s, &other) || place == Place::Section && is_priority(s, &id_))
                            }
                        };
                        if removed.get() || away() { "none" } else { "" }
                    }
                }>
                    <label>
                        <input type="checkbox" prop:checked=done.clone() disabled=locked on:change=toggle />
                        <span class="text">
                            <span class="name">{name}</span>
                            // Away from its section, a row says where it is from and when it resets.
                            {pinned.filter(|_| pin_id != BARO_TASK).map(|section| view! { <span class="from">{section}</span> })}
                            {(own != r || pinned.is_some()).then(|| view! {
                                <span class="until" class:own={every(own).is_some()} title=every(own)>{move || timer(own, now.get()).replacen("Resets in ", "", 1)}</span>
                            })}
                            {pinned.map(|_| view! { <span class="from" style:display=move || if skipped_here() { "" } else { "none" }>"Skipped"</span> })}
                            {syndicate.then(|| view! {
                                <span class="until" style:display=move || if state.with(|s| pledge::is_ally(s, &ally_id)) { "" } else { "none" }>"Ally"</span>
                            })}
                        </span>
                    </label>
                    <div class="ticks">
                        // Starring works on a locked row too: it says what matters, not what is done.
                        <button type="button" class="tick star" on:click=star
                            aria-pressed=move || starred().to_string()
                            aria-label=format!("Priority: {star_name}")
                            title=move || if state.with(|s| is_priority(s, &star_id3)) { "Remove from Priority" } else { "Add to Priority" }
                            inner_html=STAR_ICON></button>
                        <button class="tick" on:click=hide disabled=locked style:display=move || if syndicate { "none" } else { "" }
                            aria-label={move || format!("{} {hide_name}", if custom { "Remove" } else if hidden_btn() { "Unhide" } else { "Hide" })}
                            title=move || if custom { "Remove" } else if hidden_class2() { "Unhide" } else { "Hide task" }>
                            {if custom { cross_icon().into_any() } else { eye_icon().into_any() }}
                        </button>
                        {can_swap.then(|| {
                            let (id, done, name, ally_id) = (swap_id.clone(), done.clone(), swap_name.clone(), ally_id2.clone());
                            view! {
                                // The ally follows the pledge, so only the pledge can be swapped.
                                <button class="tick" style:display=move || if done() || state.with(|s| pledge::is_ally(s, &ally_id)) { "none" } else { "" }
                                    aria-label=format!("Swap {name} for another") title="Swap pledge"
                                    on:click=move |_| swapping.0.update(|o| {
                                        *o = if o.as_deref() == Some(id.as_str()) { None } else { Some(id.clone()) };
                                    })
                                    inner_html=SWAP_ICON></button>
                            }
                        })}
                        {move || (!done_btn()).then(|| {
                            let (label, title, skip_name, skip) = (passed_label.clone(), passed_title.clone(), skip_name.clone(), skip.clone());
                            view! {
                                <button class="tick" on:click=skip disabled=locked
                                    aria-label=move || if label() { format!("Stop skipping {skip_name}") } else { format!("{}: {skip_name}", skip_label(own)) }
                                    title=move || if title() { "Stop skipping" } else { skip_label(own) }
                                    inner_html=SKIP_ICON></button>
                            }
                        })}
                    </div>
                    {undo_button(pending, key6)}
                    {can_swap.then(|| pledge::swap_menu(state, swap_id, swap_name, swapping))}
                </li>
            }
}

fn group(
    g: View_,
    state: RwSignal<State>,
    now: RwSignal<i64>,
    show_hidden: RwSignal<bool>,
    leaving: Leaving,
) -> impl IntoView {
    let daily = g.tab == Tab::Daily;
    let r = g.reset;
    let summary = g.clone();
    let rest = g.clone();
    let (away, away2, toggled) = (g.clone(), g.clone(), g.clone());
    let off = move || state.with(|s| section_off(s, &away));
    let all_done = move || {
        let (d, t) = state.with(|s| tally(&rest, s, now.get()));
        d == t
            && !state.with(|s| s.hidden_sections.contains(&key(&rest)))
            && !rest.items.iter().any(|i| leaving.with(|l| l.contains_key(&i.id)) && !state.with(|s| is_priority(s, &i.id)))
    };
    // Whether there is nothing to list here only because what is left has been starred away.
    let listing = g.clone();
    let all_starred = move || {
        let t = now.get();
        state.with(|s| {
            let mut starred = false;
            let empty = listing.items.iter().all(|i| {
                starred |= is_priority(s, &i.id);
                is_priority(s, &i.id)
                    || pledge::unpledged(s, &i.id)
                    || is_skipped(s, i, t)
                    || (s.hidden.contains(&i.id) && !show_hidden.get())
                    || (s.done.get(&i.id) == Some(&period(i.reset, t)) && !leaving.with(|l| l.contains_key(&i.id)))
            });
            empty && starred
        })
    };
    // Daily Standing holds the pledged syndicates, so it cannot be hidden as a whole.
    let fixed = g.title == "Daily Standing";
    let setup = move || fixed && state.with(pledge::setting_up);
    // Daily Standing is shown in two parts, each under its own small heading.
    let parts: Vec<(Option<&str>, Vec<Item>)> = if g.title == "Daily Standing" {
        let (pledge, other) = g.items.into_iter().partition(|i| PLEDGE.contains(&i.id.as_str()));
        vec![(Some("Pledge Syndicates"), pledge), (Some("Other Standing"), other)]
    } else {
        vec![(None, g.items)]
    };
    let pending = expect_context::<Pending>();
    let section = StoredValue::new(format!("section:{}", key(&toggled)));
    let going = move || pending.get(&section.get_value()).is_some();
    let since = began(pending, leaving, section.get_value(), section.get_value());
    let hide_section = move |_| {
        let k = section.get_value();
        if pending.0.with_untracked(|p| p.contains_key(&k)) {
            pending.undo(&k);
        } else if state.with_untracked(|s| section_off(s, &toggled)) {
            state.update(|s| toggle_section(s, &toggled));
        } else {
            let g = toggled.clone();
            pending.defer(k, false, move || state.update(|s| if !section_off(s, &g) { toggle_section(s, &g) }));
        }
    };
    let lists = parts
        .into_iter()
        .map(|(heading, items)| {
            let ids: Vec<String> = items.iter().map(|i| i.id.clone()).collect();
            // The heading goes away once no row under it is showing.
            let empty = move || state.with(|s| ids.iter().all(|id| {
                let done = s.done.get(id) == Some(&period(r, now.get())) && !leaving.with(|l| l.contains_key(id));
                done || is_priority(s, id) || pledge::unpledged(s, id) || s.skipped.get(id) == Some(&period(r, now.get())) || (s.hidden.contains(id) && !show_hidden.get())
            }));
            let heading = heading.map(|h| view! { <h3 style:display=move || if empty() { "none" } else { "" }>{h}</h3> });
            let rows = items.into_iter().map(|i| row(i, r, daily, Place::Section, state, now, show_hidden, leaving)).collect_view();
            view! { {heading}<ul>{rows}</ul> }
        })
        .collect_view();
    view! {
        <header class="boardhead">
            <div class="titleline">
                <h2>{g.title}</h2>
                <span>{move || if g.title == ROTATING { "Every 4 days".to_string() } else { timer(r, now.get()) }}</span>
            </div>
            <p style:display=move || if setup() { "none" } else { "" }>
                <span>{move || {
                    let (d, t) = state.with(|s| tally(&summary, s, now.get()));
                    if state.with(|s| section_off(s, &away2)) { "Hidden section".to_string() } else { format!("{d} of {t} done") }
                }}</span>
                <button type="button" class="act" style:display=if fixed { "none" } else { "" } on:click=hide_section>
                    {move || if going() { "Undo" } else if off() { "Unhide Section" } else { "Hide Section" }}
                </button>
            </p>
        </header>
        {fixed.then(|| view! { <pledge::Picker state /> })}
        <div class="lists" class:going=going style:--since=move || delay(since.get()) style:display=move || if setup() { "none" } else { "" }>{lists}</div>
        {move || (!setup()).then(|| {
            if all_done() {
                Some(view! { <p class="empty">"Nothing left here. Finished and skipped tasks are under Completed."</p> })
            } else {
                all_starred().then(|| view! { <p class="empty">"The rest of this section is under Priority, above."</p> })
            }
        })}
    }
}

#[cfg(test)]
mod section_tests {
    use super::*;

    #[test]
    fn the_side_bar_timer_is_short() {
        let arrives = ends_at(Reset::Baro, 20_816 * MS_DAY);
        let away = arrives - (3 * MS_DAY + 4 * MS_HOUR + 300_000);
        assert_eq!(short_timer(Reset::Baro, away), "Arrives in 3d 04h");
        assert_eq!(short_timer(Reset::Baro, arrives - 300_000), "Arrives in 00h 05m 00s");
        assert_eq!(short_timer(Reset::Baro, arrives + MS_HOUR), "Leaves in 1d 23h");
    }

    #[test]
    fn only_a_whole_save_is_read() {
        for bad in ["", "{", "nonsense", "[]", "null", "{\"done\":7}"] {
            assert!(read_save(bad).is_none(), "{bad}");
        }
        let mut s = fresh();
        s.hidden.insert("login".into());
        let back = read_save(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.hidden, s.hidden);
        // Reading and writing again changes nothing, so two tabs do not keep answering each other.
        assert_eq!(serde_json::to_string(&back).unwrap(), serde_json::to_string(&s).unwrap());
    }

    #[test]
    fn a_sortie_done_last_evening_still_counts_today() {
        let day = 20_815 * MS_DAY;
        let mut s = fresh();
        let (none, total) = dailies(&s, day);
        assert!(none == 0 && total > 0);
        s.done.insert("sortie".into(), period(Reset::Sortie, day - 4 * MS_HOUR));
        assert_eq!(dailies(&s, day + MS_HOUR), (1, total));
        assert_eq!(dailies(&s, day + 18 * MS_HOUR), (0, total));
    }

    #[test]
    fn the_week_record_leaves_out_hidden_tasks() {
        let mut s = State::default();
        s.done.insert("maroo".into(), 5);
        s.done.insert("clan".into(), 5);
        s.hidden.insert("clan".into());
        let r = week_record(&s, 5);
        assert!(r.done.contains("maroo") && r.shown.contains("maroo"));
        assert!(!r.done.contains("clan") && !r.shown.contains("clan"));
        // Ticks from an earlier week do not carry into the next.
        assert!(week_record(&s, 6).done.is_empty());
    }

    #[test]
    fn only_pledged_syndicates_show_and_count() {
        let mut s = State::default();
        // Until a choice is confirmed, none of the six is listed or counted.
        assert!(pledge::unpledged(&s, "st-suda") && !pledge::unpledged(&s, "login"));
        s.pledged = ["st-suda", "st-hexis"].map(String::from).into();
        assert!(!pledge::unpledged(&s, "st-suda") && pledge::unpledged(&s, "st-loka"));

        // Today's record takes the ticks of the chosen two only.
        s.done = BTreeMap::from([("st-suda".into(), 9), ("st-loka".into(), 9), ("st-hexis".into(), 8)]);
        let mut record = stats::Day::default();
        record.done.extend(["st-loka".into(), "sortie".into()]);
        pledge::settle(&s, &mut record, 9);
        assert_eq!(record.done, ["sortie", "st-suda"].map(String::from).into());
    }

    #[test]
    fn only_allies_can_be_pledged_together() {
        let ids = |v: &[&str]| v.iter().map(|i| i.to_string()).collect::<BTreeSet<_>>();
        let loaded = |v: &[&str], to: Option<&str>| {
            let mut s = fresh();
            s.pledged = ids(v);
            s.pledged_to = to.map(String::from);
            s.pledge_later = true;
            pledge::upgrade(&mut s);
            s
        };
        for pair in [["st-meridian", "st-veil"], ["st-hexis", "st-suda"], ["st-perrin", "st-loka"]] {
            let s = loaded(&pair, None);
            assert_eq!((s.pledged, s.pledged_to), (ids(&pair), None));
        }
        // One saved alone is the pledge, and gains its ally.
        let s = loaded(&["st-loka"], None);
        assert_eq!((s.pledged, s.pledged_to.as_deref()), (ids(&["st-loka", "st-perrin"]), Some("st-loka")));
        // A pair that is not allied is cleared, and the menu comes back to ask again.
        let s = loaded(&["st-hexis", "st-veil"], Some("st-veil"));
        assert!(s.pledged.is_empty() && s.pledged_to.is_none() && pledge::setting_up(&s));
        assert!(loaded(&["st-hexis", "st-suda"], Some("st-veil")).pledged_to.is_none());
        // Every syndicate has exactly one ally.
        for a in PLEDGE {
            assert_eq!(PLEDGE.iter().filter(|&&b| pledge::allied(a, b)).count(), 1, "{a}");
        }
    }

    #[test]
    fn pledging_to_one_brings_its_ally() {
        let mut s = fresh();
        pledge::choose(&mut s, "st-hexis");
        assert_eq!(s.pledged, ["st-hexis", "st-suda"].map(String::from).into());
        assert!(pledge::is_ally(&s, "st-suda") && !pledge::is_ally(&s, "st-hexis") && !pledge::is_ally(&s, "st-veil"));
        // Turning to the ally keeps the same two, the other way round.
        pledge::choose(&mut s, "st-suda");
        assert!(pledge::is_ally(&s, "st-hexis") && !pledge::is_ally(&s, "st-suda") && s.pledged.len() == 2);
    }

    #[test]
    fn older_saves_keep_their_figures_and_lose_syndicate_hiding() {
        let ids = |v: &[&str]| v.iter().map(|i| i.to_string()).collect::<BTreeSet<_>>();
        let mut s = State::default();
        s.hidden = ids(&["st-loka", "login"]);
        s.hidden_sections = ids(&["Daily/Daily Standing"]);
        s.history.insert(9, stats::Day { done: ids(&["st-suda", "sortie"]), shown: ids(&["st-suda", "sortie"]) });
        pledge::upgrade(&mut s);
        assert_eq!(s.hidden, ids(&["login"]));
        assert!(s.hidden_sections.is_empty());
        assert_eq!(s.history[&9], stats::Day { done: ids(&["sortie"]), shown: ids(&["sortie"]) });
        // Only once: later syndicate ticks are part of the history.
        s.history.insert(10, stats::Day { done: ids(&["st-suda"]), shown: ids(&["st-suda"]) });
        pledge::upgrade(&mut s);
        assert_eq!(s.history[&10].done, ids(&["st-suda"]));
    }

    #[test]
    fn a_new_or_reset_save_keeps_its_syndicate_ticks() {
        let mut s = fresh();
        let day = stats::Day { done: ["st-suda".to_string()].into(), shown: ["st-suda".to_string()].into() };
        s.history.insert(9, day.clone());
        pledge::upgrade(&mut s);
        assert_eq!(s.history[&9], day);
    }

    #[test]
    fn syndicates_and_their_section_cannot_be_hidden() {
        let mut s = fresh();
        s.hidden.insert("st-veil".into());
        s.hidden_sections.insert("Daily/Daily Standing".into());
        s.pledged = ["st-suda", "st-hexis", "st-veil", "nonsense"].map(String::from).into();
        pledge::upgrade(&mut s);
        assert!(s.hidden.is_empty() && s.hidden_sections.is_empty());
        assert!(s.pledged.len() == 2 && s.pledged.iter().all(|id| pledge::is_syndicate(id)));
        let g = groups(&s).into_iter().find(|g| g.title == "Daily Standing").unwrap();
        toggle_section(&mut s, &g);
        assert!(s.hidden_sections.is_empty());
    }

    #[test]
    fn a_section_hides_by_choice_or_when_emptied() {
        let mut s = State::default();
        let g = groups(&s).remove(0);
        assert!(!section_off(&s, &g));

        toggle_section(&mut s, &g);
        assert!(section_off(&s, &g));
        assert!(g.items.iter().all(|i| hidden_ids(&s).contains(&i.id)));
        assert_eq!(tally(&g, &s, 0), (0, 0));
        toggle_section(&mut s, &g);
        assert!(!section_off(&s, &g) && hidden_ids(&s).is_empty());

        s.hidden.extend(g.items.iter().map(|i| i.id.clone()));
        assert!(section_off(&s, &g));
        toggle_section(&mut s, &g);
        assert!(!section_off(&s, &g) && s.hidden.is_empty());
    }
}

fn main() {
    leptos::mount::mount_to_body(App);
}
