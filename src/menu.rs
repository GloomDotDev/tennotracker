//! Top-right controls (theme, settings) and the consistency summary.

use crate::icons::*;
use crate::reset::*;
use crate::{STORAGE_KEY, State, app, groups, stats, storage, tally};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

pub const THEME_KEY: &str = "tennotracker-appearance";

/// The user's choice. `Auto` follows the browser's colour scheme.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Theme {
    Light,
    #[default]
    Auto,
    Dark,
}

impl Theme {
    pub fn name(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Auto => "auto",
            Theme::Dark => "dark",
        }
    }

    /// Anything missing or unknown means `Auto`.
    pub fn parse(s: Option<&str>) -> Theme {
        match s {
            Some("light") => Theme::Light,
            Some("dark") => Theme::Dark,
            _ => Theme::Auto,
        }
    }

    pub fn is_light(self, system_dark: bool) -> bool {
        match self {
            Theme::Light => true,
            Theme::Auto => !system_dark,
            Theme::Dark => false,
        }
    }
}

/// Writes `state` to storage, reporting whether it fitted. A refused write leaves the old copy.
fn can_save(state: &State) -> bool {
    match (storage(), serde_json::to_string(state)) {
        (Some(s), Ok(raw)) => s.set_item(STORAGE_KEY, &raw).is_ok(),
        // With no storage at all, nothing is saved either way, so let the import through.
        _ => true,
    }
}

/// A link that downloads everything saved, as a file.
pub fn export_url(state: RwSignal<State>, theme: RwSignal<Theme>) -> String {
    let json = state.with(|s| write_backup(s, theme.get()));
    format!("data:application/json;charset=utf-8,{}", String::from(js_sys::encode_uri_component(&json)))
}

struct Backup {
    state: State,
    theme: Theme,
}

// Not `#[serde(flatten)]`: that cannot read back the history's numeric keys.
fn write_backup(state: &State, theme: Theme) -> String {
    let mut value = serde_json::to_value(state).unwrap_or_default();
    value["theme"] = theme.name().into();
    value.to_string()
}

fn parse_backup(text: &str) -> Option<Backup> {
    // Every field has a default, so insist on the ones any export contains.
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    value.get("done")?;
    value.get("hidden")?;
    let theme = Theme::parse(value.get("theme").and_then(|t| t.as_str()));
    let mut state: State = serde_json::from_value(value).ok()?;
    crate::pledge::upgrade(&mut state);
    Some(Backup { state, theme })
}

#[component]
pub fn Summary(state: RwSignal<State>, now: RwSignal<i64>) -> impl IntoView {
    let figures = Memo::new(move |_| {
        let n = now.get();
        state.with(|s| {
            let sum = stats::summary(&s.history, &crate::hidden_ids(s), n.div_euclid(MS_DAY));
            let (done, total) = groups(s)
                .iter()
                .filter(|g| g.tab == crate::Tab::Weekly)
                .map(|g| tally(g, s, n))
                .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            // Today's share is what the lists show, so a tick that carries over midnight stays counted.
            let (today_done, today_total) = crate::dailies(s, n);
            let week = crate::period(crate::Reset::Weekly, n);
            let weekly = stats::average(&s.weeks, &crate::hidden_ids(s), week, 8);
            [
                format!("{}%", stats::percent(today_done, today_total)),
                format!("{}%", stats::percent(done, total)),
                format!("{} {}", sum.streak, if sum.streak == 1 { "day" } else { "days" }),
                format!("{} of last 7", sum.active),
                sum.average.map_or("No data yet".into(), |a| format!("{a}%")),
                weekly.map_or("No data yet".into(), |a| format!("{a}%")),
            ]
        })
    });
    let trends = RwSignal::new(false);
    // Which history the box shows. Streak and active days are counted from the dailies.
    let weekly = RwSignal::new(false);
    // The tiles are built once, so that the clock ticking does not take focus off them.
    let tiles = ["Dailies Today", "Weeklies This Week", "Current Streak", "Active Days", "Daily Average", "Weekly Average"];
    view! {
        <div class="summary" role="group" aria-label="Your consistency">
            {tiles.into_iter().enumerate().map(|(n, name)| view! {
                <div role="button" tabindex="0" aria-haspopup="dialog" title="Show trends" class:lead={n < 2}
                    style:--done=move || (n < 2).then(|| figures.with(|f| f[n].clone()))
                    on:click=move |_| { weekly.set(name.starts_with("Week")); trends.set(true); }
                    on:keydown=move |ev| if ev.key() == "Enter" || ev.key() == " " { ev.prevent_default(); weekly.set(name.starts_with("Week")); trends.set(true); }>
                    <span class="k">{name}</span>
                    <span class="v">{move || figures.with(|f| f[n].clone())}</span>
                </div>
            }).collect_view()}
        </div>
        <crate::heat::Heatmap state now open=trends weekly />
    }
}

/// How long the open theme control waits after the pointer leaves it.
const LINGER: std::time::Duration = std::time::Duration::from_millis(1500);
/// How long Settings takes to shrink away; matches `.panel` in the stylesheet.
const SHUTTING: std::time::Duration = std::time::Duration::from_millis(220);
/// The longest the fold waits for the colours.
const COLOURS: std::time::Duration = std::time::Duration::from_millis(1000);

/// Width of the colour wheel in pixels; matches `.wheel` in the stylesheet.
const WHEEL: f64 = 150.0;

/// Angle picks the hue, distance from the middle picks how strong it is.
fn wheel_color(x: f64, y: f64) -> (u16, u16) {
    let (dx, dy) = (x - WHEEL / 2.0, y - WHEEL / 2.0);
    let hue = (dx.atan2(-dy).to_degrees() + 360.0).round() as u16 % 360;
    let chroma = ((dx.hypot(dy) / (WHEEL / 2.0)).min(1.0) * 170.0).round() as u16;
    (hue, chroma)
}

/// Where a colour sits on the wheel; the reverse of `wheel_color`.
fn wheel_spot((hue, chroma): (u16, u16)) -> (f64, f64) {
    let angle = f64::from(hue).to_radians();
    let out = (f64::from(chroma) / 170.0).min(1.0) * (WHEEL / 2.0);
    (WHEEL / 2.0 + out * angle.sin(), WHEEL / 2.0 - out * angle.cos())
}

/// The default highlight, as near as the wheel can say it.
const DEFAULT_SPOT: (u16, u16) = (295, 90);

/// The colour under the pointer. It may be past the rim, where the strength is as high as it goes.
fn aim(wheel: NodeRef<leptos::html::Div>, ev: &web_sys::PointerEvent) -> Option<(u16, u16)> {
    let at = wheel.get_untracked()?.get_bounding_client_rect();
    let across = |p: i32, from: f64, size: f64| (f64::from(p) - from) * WHEEL / size;
    (at.width() > 0.0).then(|| wheel_color(across(ev.client_x(), at.left(), at.width()), across(ev.client_y(), at.top(), at.height())))
}

/// The pages of Settings: the main list, and one for each thing in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Home,
    Color,
    Effects,
    Tasks,
    Memory,
    App,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Home => "Settings",
            Page::Color => "Highlight Color",
            Page::Effects => "Effects",
            Page::Tasks => "Show or Hide Tasks",
            Page::Memory => "Memory",
            Page::App => "App",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Page::Home => GEAR,
            Page::Color => DROP,
            Page::Effects => SPARK,
            Page::Tasks => LIST,
            Page::Memory => SAVE,
            Page::App => PHONE,
        }
    }

    fn id(self) -> String {
        format!("{self:?}").to_lowercase()
    }
}

/// The line under each entry in the main list: how that page is set now.
fn said(state: RwSignal<State>, page: Page) -> String {
    state.with(|s| match page {
        Page::Color if !s.tinted => "Black and white".to_string(),
        Page::Color if s.accent.is_none() => "Default purple".to_string(),
        Page::Color => "Your own color".to_string(),
        Page::Effects => {
            let on = |off: bool| if off { "off" } else { "on" };
            format!("Stars {}, animations {}", on(s.stars_off), on(s.still))
        }
        Page::Tasks => match showing(s) {
            (shown, all) if shown == all => "Everything is showing".to_string(),
            (shown, all) => format!("{shown} of {all} showing"),
        },
        Page::Memory => "Export, import or reset".to_string(),
        Page::App => "Home screen and offline use".to_string(),
        Page::Home => String::new(),
    })
}

/// How many tasks are on show, of all that could be. The pledge syndicates are never hidden, so are left out.
fn showing(s: &State) -> (usize, usize) {
    let hidden = crate::hidden_ids(s);
    let all = groups(s).into_iter().flat_map(|g| g.items).filter(|i| !crate::pledge::is_syndicate(&i.id));
    all.fold((0, 0), |(shown, total), i| (shown + usize::from(!hidden.contains(&i.id)), total + 1))
}

/// The picture on each entry in the main list. Two of them show the setting itself.
fn art(state: RwSignal<State>, page: Page) -> impl IntoView {
    match page {
        // Filled with the colour in use, by the stylesheet.
        Page::Color => view! { <span class="art swatch" aria-hidden="true"></span> }.into_any(),
        Page::Effects => view! { <span class="art sample-sky" aria-hidden="true"><i></i><i></i><i></i></span> }.into_any(),
        Page::Tasks => view! {
            <span class="art meter" aria-hidden="true" style:--shown=move || {
                let (shown, all) = state.with(showing);
                format!("{}%", stats::percent(shown, all))
            }><b>{move || state.with(showing).0}</b></span>
        }
        .into_any(),
        _ => view! { <span class="art ico" aria-hidden="true" inner_html=page.icon()></span> }.into_any(),
    }
}

/// Puts the keyboard on the first element that matches, once it has been drawn.
fn focus_soon(selector: String) {
    request_animation_frame(move || {
        let found = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.query_selector(&selector).ok().flatten())
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
        if let Some(element) = found {
            // Without scrolling to it: Settings may still be part-way to its new height, and would lurch.
            // It is brought into view once that is done, where it needs to be.
            let still = web_sys::FocusOptions::new();
            still.set_prevent_scroll(true);
            let _ = element.focus_with_options(&still);
        }
    });
}

/// Settings: putting the tracker on the home screen.
fn install(how: RwSignal<String>) -> impl IntoView {
    view! {
        <p>{move || how.with(|h| match h.as_str() {
            "installed" => "Installed. It opens without a connection too.",
            "button" => "Add Tenno Tracker to your home screen. It opens without a connection too.",
            "apple" => "To install on iPhone or iPad, open this page in Safari, tap Share, then Add to Home Screen. It opens without a connection too.",
            _ => "To install, choose Install or Add to Home Screen in your browser's menu. The tracker opens without a connection too.",
        })}</p>
        {move || how.with(|h| h == "button").then(|| view! {
            <div class="row"><button type="button" class="act" on:click=|_| { let _ = app::prompt_install(); }>"Install App"</button></div>
        })}
    }
}

#[component]
pub fn Controls(state: RwSignal<State>, theme: RwSignal<Theme>) -> impl IntoView {
    let open = RwSignal::new(false);
    let page = RwSignal::new(Page::Home);
    let confirm = RwSignal::new(false);
    let message = RwSignal::new("");
    let themes_open = RwSignal::new(false);
    // The dimming behind Settings stays until it has faded, so that it leaves with the panel.
    let dimmed = RwSignal::new(false);
    Effect::new(move |_| {
        if open.get() {
            if !dimmed.get_untracked() {
                dimmed.set(true);
            }
        } else if dimmed.get_untracked() {
            set_timeout(move || if open.try_get_untracked() == Some(false) { let _ = dimmed.try_set(false); }, SHUTTING);
        }
    });
    // The colour being dragged, on the wheel or a slider. Only Settings wears it until it is let go:
    // recolouring and saving the whole page at every movement is what made the wheel stutter.
    let draft = RwSignal::new(None::<(u16, u16)>);
    let wheel = NodeRef::<leptos::html::Div>::new();
    let chosen = move || draft.get().or_else(|| state.with(|s| s.accent));
    let held = move || draft.get_untracked().or_else(|| state.with_untracked(|s| s.accent));
    let let_go = move || {
        if let Some(c) = draft.get_untracked() {
            draft.set(None);
            state.update(|s| s.accent = Some(c));
        }
    };
    // The page can be left from the keyboard while the colour is still held.
    Effect::new(move |_| {
        if !open.get() || page.get() != Page::Color {
            let_go();
        }
    });
    // What an import replaced, so that it can be put back.
    let replaced = StoredValue::new(None::<(State, Theme)>);
    let undoable = RwSignal::new(false);
    let health = expect_context::<crate::Health>();
    let themes = NodeRef::<leptos::html::Div>::new();
    let gear = NodeRef::<leptos::html::Button>::new();
    // Asked again whenever Settings opens, or the page says something has changed.
    let installing = RwSignal::new(String::new());
    let ask = move || installing.set(app::install_state().unwrap_or_default());
    window_event_listener(leptos::ev::Custom::<leptos::ev::Event>::new("tenno-app"), move |_| ask());
    Effect::new(move |_| {
        open.track();
        ask();
    });
    // A press anywhere else closes the theme control. Safari gives tapped buttons no focus, so
    // losing it cannot be relied on.
    window_event_listener(leptos::ev::pointerdown, move |ev| {
        if themes_open.get_untracked() && themes.get_untracked().is_some_and(|el| !ev.composed_path().includes(&el, 0)) {
            themes_open.set(false);
        }
    });
    window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.key() != "Escape" {
            return;
        }
        themes_open.set(false);
        // On a page within Settings, Escape steps back to the list first.
        if open.get_untracked() && page.get_untracked() != Page::Home {
            let from = page.get_untracked().id();
            page.set(Page::Home);
            focus_soon(format!(".setrow[data-to={from}]"));
            return;
        }
        if open.get_untracked() {
            open.set(false);
            if let Some(b) = gear.get_untracked() {
                let _ = b.focus();
            }
        }
    });
    // The pending close after the pointer leaves, so that coming back cancels it.
    let closing = StoredValue::new(None::<TimeoutHandle>);
    // The fold that follows choosing a look. It happens when the colours have finished changing, and the
    // timer is only there in case that word never comes.
    let folding = StoredValue::new(None::<TimeoutHandle>);
    window_event_listener(leptos::ev::Custom::<leptos::ev::Event>::new(crate::LOOKED), move |_| {
        if let Some(pending) = folding.get_value() {
            pending.clear();
            folding.set_value(None);
            themes_open.set(false);
        }
    });
    let keep_open = move || {
        if let Some(t) = closing.get_value() {
            t.clear();
        }
        closing.set_value(None);
    };
    let reset = move |_| {
        if !confirm.get_untracked() {
            confirm.set(true);
            return;
        }
        // Only our own keys: other sites on the same github.io address share this storage.
        theme.set(Theme::Auto);
        state.set(crate::fresh());
        if let Some(s) = storage() {
            let _ = s.remove_item(THEME_KEY);
            let _ = s.remove_item(crate::DAMAGED_KEY);
        }
        health.damaged.set(None);
        health.writable.set(true);
        confirm.set(false);
        undoable.set(false);
        message.set("All saved data was reset.");
    };
    let tasks = move || {
        // Rebuild only when the set of tasks changes, so switches keep keyboard focus.
        let list = Memo::new(move |_| state.with(groups));
        move || list.get().into_iter().map(|g| {
            let title = format!("{:?}: {}", g.tab, g.title);
            // The pledge syndicates, and the section that holds them, are never hidden, so they get no switch.
            let head = if g.title == "Daily Standing" {
                view! { <span>{title}</span> }.into_any()
            } else {
                let (a, b) = (g.clone(), g.clone());
                view! {
                    <label>
                        <input type="checkbox" role="switch"
                            prop:checked=move || state.with(|s| !crate::section_off(s, &a))
                            on:change=move |_| state.update(|s| crate::toggle_section(s, &b)) />
                        <span>{title}</span>
                    </label>
                }
                .into_any()
            };
            view! {
            <fieldset>
                <legend>{head}</legend>
                {g.items.into_iter().filter(|i| !crate::pledge::is_syndicate(&i.id)).map(|i| {
                    let (a, b) = (i.id.clone(), i.id);
                    view! {
                        <label>
                            <input type="checkbox" role="switch"
                                prop:checked=move || state.with(|s| !s.hidden.contains(&a))
                                on:change:target=move |ev| {
                                    let show = ev.target().checked();
                                    state.update(|s| if show { s.hidden.remove(&b); } else { s.hidden.insert(b.clone()); });
                                } />
                            <span>{i.name}</span>
                        </label>
                    }
                }).collect_view()}
            </fieldset>
            }
        }).collect_view()
    };
    let listing = Memo::new(move |_| dimmed.get() && page.get() == Page::Tasks);
    view! {
        <div class="controls">
            <div class="themes" node_ref=themes class:open=move || themes_open.get() role="group" aria-label="Appearance"
                on:mouseenter=move |_| keep_open()
                on:mouseleave=move |_| {
                    keep_open();
                    let close = move || { let _ = themes_open.try_set(false); };
                    closing.set_value(set_timeout_with_handle(close, LINGER).ok());
                }
                on:focusout=move |ev| {
                    // Collapse once focus has left the whole control.
                    let next = ev.related_target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
                    let inside = ev.current_target()
                        .and_then(|t| t.dyn_into::<web_sys::Node>().ok())
                        .is_some_and(|group| group.contains(next.as_ref()));
                    if !inside { themes_open.set(false); }
                }>
                {[(Theme::Light, SUN, "Light"), (Theme::Auto, "Auto", "Auto, follows your browser"), (Theme::Dark, MOON, "Dark")]
                    .map(|(t, face, label)| view! {
                        <button aria-label=label title=label aria-pressed=move || (theme.get() == t).to_string()
                            aria-expanded=move || (theme.get() == t).then(|| themes_open.get().to_string())
                            on:click=move |_| {
                                if let Some(pending) = folding.get_value() {
                                    pending.clear();
                                    folding.set_value(None);
                                }
                                if !themes_open.get_untracked() {
                                    themes_open.set(true);
                                    return;
                                }
                                if theme.get_untracked() == t {
                                    themes_open.set(false);
                                    return;
                                }
                                // The colours fade across with the control still open, and only then does it
                                // fold away. Both at once showed two copies of it over each other.
                                let fold = move || { let _ = themes_open.try_set(false); };
                                folding.set_value(set_timeout_with_handle(fold, COLOURS).ok());
                                theme.set(t);
                            } inner_html=face></button>
                    })
                    .collect_view()}
            </div>
            <button class="icon" node_ref=gear aria-label="Settings" aria-expanded=move || open.get().to_string()
                on:click=move |_| {
                    open.update(|o| *o = !*o);
                    // Always opens at the list.
                    if open.get_untracked() {
                        page.set(Page::Home);
                    }
                    confirm.set(false); message.set(""); undoable.set(false);
                }
                inner_html=GEAR></button>
            // Catches a click anywhere else, so it closes Settings and does nothing more.
            {move || dimmed.get().then(|| view! { <div class="catch dim" class:on=move || open.get() on:click=move |_| open.set(false)></div> })}
            // Always in the page, so that it can shrink away as well as pop out.
            <div class="panel" class:open=move || open.get() class:home=move || page.get() == Page::Home role="dialog" aria-label="Settings"
                class:tuning=move || draft.get().is_some()
                style=("--hi-h", move || draft.get().map(|c| c.0.to_string()))
                style=("--hi-c", move || draft.get().map(|c| (f64::from(c.1.min(200)) / 1000.0).to_string()))>
                <header class="sethead">
                    <button type="button" class="back" aria-label="Back to Settings" inner_html=LEFT
                        style:visibility=move || if page.get() == Page::Home { "hidden" } else { "" }
                        on:click=move |_| {
                            let from = page.get_untracked().id();
                            page.set(Page::Home);
                            confirm.set(false);
                            focus_soon(format!(".setrow[data-to={from}]"));
                        }></button>
                    <h2>
                        <span class="emblem" aria-hidden="true" inner_html=move || match page.get() {
                            Page::Home => include_str!("../assets/logo.svg"),
                            other => other.icon(),
                        }></span>
                        <span>{move || page.get().title()}</span>
                    </h2>
                    <button type="button" class="back shut" aria-label="Close Settings" on:click=move |_| open.set(false)>"×"</button>
                </header>
                <div class="setpage home" style:display=move || if page.get() == Page::Home { "" } else { "none" }>
                    {[("Look", &[Page::Color, Page::Effects][..]), ("Tracker", &[Page::Tasks][..]), ("Data and app", &[Page::Memory, Page::App][..])]
                        .map(|(kind, pages)| view! {
                            <div class="setgroup" role="group" aria-label=kind>
                                <h3>{kind}</h3>
                                <div class="settiles">
                                    {pages.iter().map(|&to| view! {
                                        <button type="button" class="setrow" class:wide={pages.len() == 1} data-to=to.id()
                                            on:click=move |_| { page.set(to); message.set(""); focus_soon(".sethead .back".to_string()); }>
                                            {art(state, to)}
                                            <span class="lab"><span>{to.title()}</span><small>{move || said(state, to)}</small></span>
                                            <span class="go" inner_html=RIGHT></span>
                                        </button>
                                    }).collect_view()}
                                </div>
                            </div>
                        })}
                    <footer class="about">
                        <p>{crate::VERSION}</p>
                        <p>"Not affiliated with Digital Extremes. All rights reserved."</p>
                    </footer>
                </div>
                <div class="setpage" data-page="color" style:display=move || if page.get() == Page::Color { "" } else { "none" }>
                    <label class="mono">
                        <input type="checkbox" role="switch"
                            prop:checked=move || state.with(|s| !s.tinted)
                            on:change:target=move |ev| { let on = ev.target().checked(); state.update(|s| s.tinted = !on); } />
                        <span>"Black and White"</span>
                    </label>
                    <p style:display=move || if state.with(|s| s.tinted) { "none" } else { "" }>"Switch this off to choose a highlight color."</p>
                    <div class="colors" style:display=move || if state.with(|s| !s.tinted) { "none" } else { "" }>
                        <div class="wheel" aria-hidden="true" node_ref=wheel
                            on:pointerdown=move |ev| if ev.button() == 0 {
                                // Held on to, so that the drag carries on past the rim.
                                if let Some(el) = wheel.get_untracked() {
                                    let _ = el.set_pointer_capture(ev.pointer_id());
                                }
                                if let Some(c) = aim(wheel, &ev) {
                                    draft.set(Some(c));
                                }
                            }
                            on:pointermove=move |ev| if ev.buttons() == 1 && draft.get_untracked().is_some()
                                && let Some(c) = aim(wheel, &ev)
                            {
                                draft.set(Some(c));
                            }
                            on:pointerup=move |_| let_go()
                            on:pointercancel=move |_| let_go()
                            on:lostpointercapture=move |_| let_go()>
                            // The chosen colour, where it sits.
                            <span class="spot"
                                style:left=move || format!("{:.1}px", wheel_spot(chosen().unwrap_or(DEFAULT_SPOT)).0)
                                style:top=move || format!("{:.1}px", wheel_spot(chosen().unwrap_or(DEFAULT_SPOT)).1)
                                style:background=move || {
                                    let (hue, chroma) = chosen().unwrap_or(DEFAULT_SPOT);
                                    format!("oklch(0.5 {} {hue})", f64::from(chroma.min(200)) / 1000.0)
                                }></span>
                        </div>
                        <label class="hue">"Hue"
                            <input type="range" min="0" max="359"
                                prop:value=move || chosen().map_or(295, |a| a.0).to_string()
                                on:input:target=move |ev| if let Ok(h) = ev.target().value().parse() {
                                    draft.set(Some((h, held().map_or(90, |a| a.1))));
                                }
                                on:change=move |_| let_go()
                                on:pointerup=move |_| let_go()
                                on:pointercancel=move |_| let_go() />
                        </label>
                        <label class="strength">"Strength"
                            <input type="range" min="0" max="170"
                                prop:value=move || chosen().map_or(90, |a| a.1).to_string()
                                on:input:target=move |ev| if let Ok(c) = ev.target().value().parse() {
                                    draft.set(Some((held().map_or(295, |a| a.0), c)));
                                }
                                on:change=move |_| let_go()
                                on:pointerup=move |_| let_go()
                                on:pointercancel=move |_| let_go() />
                        </label>
                        <button class="act" on:click=move |_| { draft.set(None); state.update(|s| s.accent = None); }>"Use Default Color"</button>
                    </div>
                    <div class="preview" aria-hidden="true">
                        <span class="box"></span>
                        <span class="words">"How a task looks"</span>
                        <span class="dot" inner_html=crate::STAR_ICON></span>
                        <span class="dot" inner_html=crate::SKIP_ICON></span>
                    </div>
                </div>
                <div class="setpage" data-page="effects" style:display=move || if page.get() == Page::Effects { "" } else { "none" }>
                    <div class="effects">
                        <label class="mono">
                            <input type="checkbox" role="switch"
                                prop:checked=move || state.with(|s| !s.stars_off)
                                on:change:target=move |ev| { let on = ev.target().checked(); state.update(|s| s.stars_off = !on); } />
                            <span>"Twinkling Stars"</span>
                        </label>
                        <label class="mono">
                            <input type="checkbox" role="switch"
                                prop:checked=move || state.with(|s| !s.still)
                                on:change:target=move |ev| { let on = ev.target().checked(); state.update(|s| s.still = !on); } />
                            <span>"Animations"</span>
                        </label>
                    </div>
                </div>
                <div class="setpage" data-page="tasks" style:display=move || if page.get() == Page::Tasks { "" } else { "none" }>
                    <p>"Switch off anything you do not want to see or be counted."</p>
                    // Made only while it is on show: a switch for every task is the slowest thing here.
                    {move || listing.get().then(tasks)}
                </div>
                <div class="setpage" data-page="memory" style:display=move || if page.get() == Page::Memory { "" } else { "none" }>
                    <p>"Your ticks, hidden tasks, custom tasks and history are saved in this browser only."</p>
                    <div class="row">
                        <a class="act" href=move || export_url(state, theme) download="tenno-tracker-settings.json">"Export Settings"</a>
                        <label class="act">"Import Settings"
                            <input type="file" accept=".json,application/json" class="file"
                                on:change:target=move |ev| {
                                    let input = ev.target();
                                    let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
                                    input.set_value("");
                                    wasm_bindgen_futures::spawn_local(async move {
                                        let text = JsFuture::from(file.text()).await.ok().and_then(|t| t.as_string());
                                        match text.as_deref().and_then(parse_backup) {
                                            // Save first: a file too big for the browser must not look imported.
                                            Some(b) if !can_save(&b.state) => {
                                                message.set("That file is too large for this browser to save. Nothing changed.");
                                            }
                                            Some(b) => {
                                                replaced.set_value(Some((state.get_untracked(), theme.get_untracked())));
                                                undoable.set(true);
                                                health.writable.set(true);
                                                state.set(b.state);
                                                theme.set(b.theme);
                                                message.set("Settings imported.");
                                            }
                                            None => message.set("That file is not a Tenno Tracker export. Nothing changed."),
                                        }
                                    });
                                } />
                        </label>
                        <button class="act danger" on:click=reset>
                            {move || if confirm.get() { "Confirm: Erase Everything" } else { "Reset All Saved Data" }}
                        </button>
                    </div>
                    <p role="status">{message}</p>
                    {move || undoable.get().then(|| view! {
                        <div class="row">
                            <button type="button" class="act" on:click=move |_| {
                                if let Some((s, t)) = replaced.get_value() {
                                    state.set(s);
                                    theme.set(t);
                                    message.set("Import undone.");
                                }
                                undoable.set(false);
                            }>"Undo Import"</button>
                        </div>
                    })}
                </div>
                <div class="setpage" data-page="app" style:display=move || if page.get() == Page::App { "" } else { "none" }>
                    {install(installing)}
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_sits_where_the_wheel_was_pressed() {
        for (x, y) in [(75.0, 10.0), (140.0, 75.0), (40.0, 120.0), (75.0, 75.0)] {
            let (mx, my) = wheel_spot(wheel_color(x, y));
            assert!((mx - x).abs() < 1.0 && (my - y).abs() < 1.0, "{x},{y} -> {mx},{my}");
        }
    }

    #[test]
    fn export_reads_back() {
        let mut state = State::default();
        state.hidden.insert("sortie".into());
        state.history.entry(20_810).or_default().shown.insert("sortie".into());
        let b = parse_backup(&write_backup(&state, Theme::Light)).expect("own export");
        assert!(b.theme == Theme::Light && b.state.hidden.contains("sortie"));
        assert!(b.state.history[&20_810].shown.contains("sortie"));
        assert!(parse_backup("{}").is_none());
    }

    #[test]
    fn automatic_follows_the_browser() {
        assert_eq!(Theme::parse(None), Theme::Auto);
        assert!(!Theme::Auto.is_light(true) && Theme::Auto.is_light(false));
        assert!(Theme::Light.is_light(true) && !Theme::Dark.is_light(false));
    }

    #[test]
    fn wheel_points() {
        assert_eq!(wheel_color(75.0, 0.0), (0, 170));
        assert_eq!(wheel_color(150.0, 75.0), (90, 170));
        assert_eq!(wheel_color(75.0, 75.0).1, 0);
    }
}
