//! Top-right controls (theme, settings) and the consistency summary.

use crate::notify::{Kind, TOLD_KEY};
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
                format!("{} {}", sum.streak, if sum.streak == 1 { "day" } else { "days" }),
                format!("{} of last 7", sum.active),
                format!("{}%", stats::percent(today_done, today_total)),
                sum.average.map_or("No data yet".into(), |a| format!("{a}%")),
                format!("{}%", stats::percent(done, total)),
                weekly.map_or("No data yet".into(), |a| format!("{a}%")),
            ]
        })
    });
    let trends = RwSignal::new(false);
    // Which history the box shows. Streak and active days are counted from the dailies.
    let weekly = RwSignal::new(false);
    // The tiles are built once, so that the clock ticking does not take focus off them.
    let tiles = ["Current Streak", "Active Days", "Dailies Today", "Daily Average", "Weeklies This Week", "Weekly Average"];
    view! {
        <div class="summary" role="group" aria-label="Your consistency">
            {tiles.into_iter().enumerate().map(|(n, name)| view! {
                <div role="button" tabindex="0" aria-haspopup="dialog" title="Show trends"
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

/// Width of the colour wheel in pixels; matches `.wheel` in the stylesheet.
const WHEEL: f64 = 150.0;

/// Angle picks the hue, distance from the middle picks how strong it is.
fn wheel_color(x: f64, y: f64) -> (u16, u16) {
    let (dx, dy) = (x - WHEEL / 2.0, y - WHEEL / 2.0);
    let hue = (dx.atan2(-dy).to_degrees() + 360.0).round() as u16 % 360;
    let chroma = ((dx.hypot(dy) / (WHEEL / 2.0)).min(1.0) * 170.0).round() as u16;
    (hue, chroma)
}

fn pick(state: RwSignal<State>, x: i32, y: i32) {
    state.update(|s| s.accent = Some(wheel_color(x as f64, y as f64)));
}

/// What the browser allows, and what has been set up on this device.
#[derive(Clone, PartialEq)]
struct Device {
    install: String,
    notices: String,
    coded: Option<String>,
}

fn device() -> Device {
    Device {
        install: app::install_state().unwrap_or_default(),
        notices: app::notice_state().unwrap_or_default(),
        coded: app::coded().ok().flatten(),
    }
}

/// The kinds of notice switched on, as a setup code carries them.
fn kinds(s: &State) -> String {
    Kind::ALL.iter().filter(|&&k| s.wants(k)).map(|k| k.name()).collect::<Vec<_>>().join(",")
}

/// Waits for one of the page's helpers, giving its answer as text, or `None` if it failed.
async fn answer(call: Result<js_sys::Promise, wasm_bindgen::JsValue>) -> Option<String> {
    let value = JsFuture::from(call.ok()?).await.ok()?;
    Some(value.as_string().unwrap_or_default())
}

/// Settings: a switch for each kind of notice, and the code for getting them with the tracker closed.
fn notifications(state: RwSignal<State>, device: RwSignal<Device>) -> impl IntoView {
    let allowed = move || device.with(|d| d.notices == "on");
    let code = RwSignal::new(None::<String>);
    let note = RwSignal::new("");
    let making = RwSignal::new(false);
    let ask = move |_| {
        // Start from a clean look, so that nothing old is announced the moment they are turned on.
        if let Some(s) = storage() {
            let _ = s.remove_item(TOLD_KEY);
        }
        let _ = app::allow();
    };
    let make = move |_| {
        if making.get_untracked() {
            return;
        }
        making.set(true);
        note.set("");
        let wanted = state.with_untracked(kinds);
        wasm_bindgen_futures::spawn_local(async move {
            let made = answer(app::code(&wanted)).await;
            if made.is_none() {
                note.try_set("Could not make a code. This browser or connection does not allow push.");
            }
            code.try_set(made);
            making.try_set(false);
            device.try_set(self::device());
        });
    };
    let copy = move |_| {
        let Some(text) = code.get_untracked() else { return };
        // Asked for straight from the press: some browsers allow the clipboard at no other time.
        let call = app::copy(&text);
        wasm_bindgen_futures::spawn_local(async move {
            note.try_set(if answer(call).await.is_some() { "Copied." } else { "Could not copy. Select the code and copy it yourself." });
        });
    };
    let switch = move |label: &'static str, kind: Kind| {
        view! {
            <label class="mono">
                <input type="checkbox" role="switch" disabled=move || !allowed()
                    prop:checked=move || state.with(|s| s.wants(kind))
                    on:change:target=move |ev| {
                        let off = !ev.target().checked();
                        state.update(|s| match kind {
                            Kind::Reset => s.quiet_resets = off,
                            Kind::Baro => s.quiet_baro = off,
                            Kind::Alerts => s.quiet_alerts = off,
                        });
                    } />
                <span>{label}</span>
            </label>
        }
    };
    let changed = move || {
        device.with(|d| d.coded.as_ref().is_some_and(|c| *c != state.with(kinds)))
    };
    view! {
        <h2 class="apart">"Notifications"</h2>
        <p>{move || device.with(|d| match d.notices.as_str() {
            "on" => "Sent while Tenno Tracker is open or running in the background.",
            "ask" => "Get a notice for resets, Baro Ki'Teer and new alerts.",
            "blocked" => "Notifications are blocked for this site. Allow them in your browser's settings for the site.",
            "home" => "On iPhone and iPad, add Tenno Tracker to your home screen first, then open it from there.",
            _ => "This browser can't show notifications.",
        })}</p>
        {move || device.with(|d| d.notices == "ask").then(|| view! {
            <div class="row"><button type="button" class="act" on:click=ask>"Turn On Notifications"</button></div>
        })}
        <div class="effects">
            {switch("Daily and Weekly Resets", Kind::Reset)}
            {switch("Baro Ki'Teer", Kind::Baro)}
            {switch("New Alerts", Kind::Alerts)}
        </div>
        <details class="dropdown" style:display=move || if allowed() { "" } else { "none" }>
            <summary>"While the Tracker Is Closed"</summary>
            <p>"A scheduled GitHub job can send these with the tracker closed. Only the owner of the site's repository can set it up."</p>
            <div class="row">
                <button type="button" class="act" on:click=make>{move || if making.get() { "Making…" } else { "Make Setup Code" }}</button>
            </div>
            {move || code.get().map(|c| view! {
                <textarea readonly rows="4" aria-label="Setup code" spellcheck="false" prop:value=c></textarea>
                <div class="row"><button type="button" class="act" on:click=copy>"Copy Code"</button></div>
                <p>"On GitHub, open the repository's Settings, then Secrets and variables, then Actions. Add a repository secret named PUSH_DEVICE_1 and paste the code. Use PUSH_DEVICE_2 or PUSH_DEVICE_3 for other devices."</p>
                <p>"Treat the code like a password."</p>
            })}
            <p role="status">{note}</p>
            <p>{move || changed().then_some("These switches have changed since this device's code was made. Make it again and replace the secret.")}</p>
        </details>
    }
}

/// Settings: putting the tracker on the home screen.
fn install(device: RwSignal<Device>) -> impl IntoView {
    view! {
        <h2 class="apart">"App"</h2>
        <p>{move || device.with(|d| match d.install.as_str() {
            "installed" => "Installed. It opens without a connection too.",
            "button" => "Add Tenno Tracker to your home screen. It opens without a connection too.",
            "apple" => "To install on iPhone or iPad, open this page in Safari, tap Share, then Add to Home Screen. It opens without a connection too.",
            _ => "To install, choose Install or Add to Home Screen in your browser's menu. The tracker opens without a connection too.",
        })}</p>
        {move || device.with(|d| d.install == "button").then(|| view! {
            <div class="row"><button type="button" class="act" on:click=|_| { let _ = app::prompt_install(); }>"Install App"</button></div>
        })}
    }
}

#[component]
pub fn Controls(state: RwSignal<State>, theme: RwSignal<Theme>) -> impl IntoView {
    let open = RwSignal::new(false);
    let confirm = RwSignal::new(false);
    let message = RwSignal::new("");
    let themes_open = RwSignal::new(false);
    // What an import replaced, so that it can be put back.
    let replaced = StoredValue::new(None::<(State, Theme)>);
    let undoable = RwSignal::new(false);
    let health = expect_context::<crate::Health>();
    let themes = NodeRef::<leptos::html::Div>::new();
    let gear = NodeRef::<leptos::html::Button>::new();
    // Asked again whenever Settings opens, or the page says something has changed.
    let this_device = RwSignal::new(device());
    window_event_listener(leptos::ev::Custom::<leptos::ev::Event>::new("tenno-app"), move |_| this_device.set(device()));
    Effect::new(move |_| {
        if open.get() {
            this_device.set(device());
        }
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
        if open.get_untracked() {
            open.set(false);
            if let Some(b) = gear.get_untracked() {
                let _ = b.focus();
            }
        }
    });
    // The pending close after the pointer leaves, so that coming back cancels it.
    let closing = StoredValue::new(None::<TimeoutHandle>);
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
            let _ = s.remove_item(TOLD_KEY);
        }
        // The setup code and its subscription go too.
        let _ = app::forget();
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
                {[(Theme::Light, "☀", "Light"), (Theme::Auto, "Auto", "Auto, follows your browser"), (Theme::Dark, "☾", "Dark")]
                    .map(|(t, face, label)| view! {
                        <button aria-label=label title=label aria-pressed=move || (theme.get() == t).to_string()
                            aria-expanded=move || (theme.get() == t).then(|| themes_open.get().to_string())
                            on:click=move |_| {
                                if themes_open.get_untracked() {
                                    theme.set(t);
                                }
                                themes_open.update(|o| *o = !*o);
                            }>{face}</button>
                    })
                    .collect_view()}
            </div>
            <button class="icon" node_ref=gear aria-label="Settings" aria-expanded=move || open.get().to_string()
                on:click=move |_| { open.update(|o| *o = !*o); confirm.set(false); message.set(""); undoable.set(false); }>"⚙"</button>
            // Catches a click anywhere else, so it closes Settings and does nothing more.
            {move || open.get().then(|| view! { <div class="catch" on:click=move |_| open.set(false)></div> })}
            // Always in the page, so that it can shrink away as well as pop out.
            <div class="panel" class:open=move || open.get() role="dialog" aria-label="Settings">
                    <h2>"Memory"</h2>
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
                    <h2>"Highlight Color"</h2>
                    <label class="mono">
                        <input type="checkbox" role="switch"
                            prop:checked=move || state.with(|s| !s.tinted)
                            on:change:target=move |ev| { let on = ev.target().checked(); state.update(|s| s.tinted = !on); } />
                        <span>"Black and White"</span>
                    </label>
                    <div class="colors" style:display=move || if state.with(|s| !s.tinted) { "none" } else { "" }>
                        <div class="wheel" aria-hidden="true"
                            on:pointerdown=move |ev| pick(state, ev.offset_x(), ev.offset_y())
                            on:pointermove=move |ev| if ev.buttons() == 1 { pick(state, ev.offset_x(), ev.offset_y()) }></div>
                        <label>"Hue"
                            <input type="range" min="0" max="359"
                                prop:value=move || state.with(|s| s.accent.map_or(295, |a| a.0)).to_string()
                                on:input:target=move |ev| if let Ok(h) = ev.target().value().parse() {
                                    state.update(|s| s.accent = Some((h, s.accent.map_or(90, |a| a.1))));
                                } />
                        </label>
                        <label>"Strength"
                            <input type="range" min="0" max="170"
                                prop:value=move || state.with(|s| s.accent.map_or(90, |a| a.1)).to_string()
                                on:input:target=move |ev| if let Ok(c) = ev.target().value().parse() {
                                    state.update(|s| s.accent = Some((s.accent.map_or(295, |a| a.0), c)));
                                } />
                        </label>
                        <button class="act" on:click=move |_| state.update(|s| s.accent = None)>"Use Default Color"</button>
                    </div>
                    <h2>"Effects"</h2>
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
                    {notifications(state, this_device)}
                    {install(this_device)}
                    <details class="dropdown">
                        <summary>"Show or Hide Tasks"</summary>
                        {tasks()}
                    </details>
                    <footer class="about">
                        <p>{crate::VERSION}</p>
                        <p>"Not affiliated with Digital Extremes. All rights reserved."</p>
                    </footer>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
