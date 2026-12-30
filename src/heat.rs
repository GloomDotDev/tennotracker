//! Heatmaps of the daily and weekly history, opened from the counters at the top.

use crate::reset::{MS_DAY, Reset, period};
use crate::{State, hidden_ids, stats};
use leptos::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use wasm_bindgen::JsCast;

/// The daily calendar covers this many days, ending today.
const PAST: i64 = 30;
const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];

#[derive(Clone, Copy, PartialEq)]
enum Show {
    Rate,
    Activity,
}

/// One day or one week. `tally` is `None` when there is nothing to report: before tracking began, or still to come.
#[derive(Clone, PartialEq)]
struct Cell {
    /// The day, or a week's Monday, as a day number since 1970-01-01.
    day: i64,
    /// (ticked, on the list)
    tally: Option<(usize, usize)>,
    future: bool,
}

/// Year, month (0 to 11) and day of the month of a day number.
fn civil(day: i64) -> (i64, usize, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = ((mp + 2) % 12) as usize;
    (era * 400 + yoe + i64::from(month < 2), month, doy - (153 * mp + 2) / 5 + 1)
}

/// Months counted from year 0, so that stepping back and forth is plain arithmetic.
fn month_of(day: i64) -> i64 {
    let (y, m, _) = civil(day);
    y * 12 + m as i64
}

/// The Monday on or before `day`. Day 4 (5 January 1970) was a Monday.
fn monday(day: i64) -> i64 {
    day - (day - 4).rem_euclid(7)
}

/// The first and last day of a month.
fn month_bounds(month: i64) -> (i64, i64) {
    // Start near the month's beginning, then step to it.
    let mut first = (month - 1970 * 12) * 30_437 / 1000;
    while month_of(first) >= month {
        first -= 1;
    }
    while month_of(first) < month {
        first += 1;
    }
    let mut last = first + 27;
    while month_of(last + 1) == month {
        last += 1;
    }
    (first, last)
}

fn date(day: i64) -> String {
    let (_, m, d) = civil(day);
    format!("{d} {}", &MONTHS[m][..3])
}

/// What happened in one period since tracking began. A period never opened has nothing ticked.
fn tally(history: &BTreeMap<i64, stats::Day>, hidden: &BTreeSet<String>, at: i64, now: i64) -> Option<(usize, usize)> {
    let first = *history.keys().next()?;
    if at < first || at > now {
        return None;
    }
    let Some(record) = history.get(&at) else { return Some((0, 0)) };
    let shown: Vec<_> = record.shown.iter().filter(|id| !hidden.contains(*id)).collect();
    Some((shown.iter().filter(|id| record.done.contains(**id)).count(), shown.len()))
}

/// Shade 0 to 4: the share done, or the ticks against the busiest one on show.
fn level(show: Show, (done, total): (usize, usize), most: usize) -> usize {
    let of = if show == Show::Rate { total } else { most };
    if done == 0 || of == 0 { 0 } else { (done * 4).div_ceil(of).min(4) }
}

/// The past month, oldest first. The calendar places the first one under its weekday.
fn days(s: &State, now: i64) -> Vec<Cell> {
    let hidden = hidden_ids(s);
    let today = now.div_euclid(MS_DAY);
    (today - PAST + 1..=today)
        .map(|day| {
            let kept = tally(&s.history, &hidden, day, today);
            // Today is read from the lists, as the counter at the top is, so the two agree.
            let tally = kept.map(|t| if day == today { crate::dailies(s, now) } else { t });
            Cell { day, tally, future: false }
        })
        .collect()
}

/// Every week that has a day in `month`, one for each row of its calendar.
fn weeks(s: &State, month: i64, this_week: i64) -> Vec<Cell> {
    let hidden = hidden_ids(s);
    let (first, last) = month_bounds(month);
    (monday(first)..=last)
        .step_by(7)
        .map(|day| {
            let week = (day - 4).div_euclid(7);
            Cell { day, tally: tally(&s.weeks, &hidden, week, this_week), future: week > this_week }
        })
        .collect()
}

/// The most ticked in any one week so far, so that months are shaded on the same scale.
fn busiest_week(s: &State) -> usize {
    let hidden = hidden_ids(s);
    s.weeks.values().map(|w| w.done.iter().filter(|id| !hidden.contains(*id)).count()).max().unwrap_or(0)
}

fn percent((done, total): (usize, usize)) -> usize {
    stats::percent(done, total)
}

fn describe(c: &Cell, weekly: bool) -> String {
    let when = if weekly { format!("Week of {}", date(c.day)) } else { date(c.day) };
    match c.tally {
        None => format!("{when}: no data"),
        Some((_, 0)) => format!("{when}: nothing recorded"),
        Some(t @ (done, total)) => format!("{when}: {done} of {total} done ({}%)", percent(t)),
    }
}

fn shade(c: &Cell, show: Show, most: usize) -> String {
    c.tally.map_or("none".to_string(), |t| format!("l{}", level(show, t, most)))
}

fn weekday_names() -> impl IntoView {
    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map(|d| view! { <span class="weekday">{d}</span> })
}

/// A month calendar of the past 30 days.
fn day_calendar(cells: Vec<Cell>, show: Show, picked: RwSignal<String>) -> impl IntoView {
    let most = cells.iter().filter_map(|c| c.tally).map(|t| t.0).max().unwrap_or(0);
    let lead = cells.first().map_or(0, |c| c.day - monday(c.day));
    let squares = cells
        .into_iter()
        .map(|c| {
            let text = describe(&c, false);
            let class = format!("cell {}", shade(&c, show, most));
            let (tip, label, hover) = (text.clone(), text.clone(), text.clone());
            view! {
                <button type="button" class=class title=tip aria-label=label
                    on:click=move |_| picked.set(text.clone())
                    on:mouseenter=move |_| picked.set(hover.clone())>{civil(c.day).2}</button>
            }
        })
        .collect_view();
    view! {
        {weekday_names()}
        {(0..lead).map(|_| view! { <span></span> }).collect_view()}
        {squares}
    }
}

/// One month's calendar with each week shaded as a whole.
fn week_calendar(cells: Vec<Cell>, month: i64, most: usize, show: Show, picked: RwSignal<String>) -> impl IntoView {
    let rows = cells
        .into_iter()
        .map(|c| {
            let dates = (c.day..c.day + 7)
                .map(|d| view! { <span class:outside={month_of(d) != month}>{civil(d).2}</span> })
                .collect_view();
            let figure = match c.tally {
                Some(t @ (done, total)) if total > 0 => {
                    if show == Show::Rate { format!("{}%", percent(t)) } else { done.to_string() }
                }
                _ => String::new(),
            };
            let inside = view! { {dates}<span class="figure">{figure}</span> };
            if c.future {
                return view! { <div class="week future">{inside}</div> }.into_any();
            }
            let text = describe(&c, true);
            let class = format!("week cell {}", shade(&c, show, most));
            let (tip, label, hover) = (text.clone(), text.clone(), text.clone());
            view! {
                <button type="button" class=class title=tip aria-label=label
                    on:click=move |_| picked.set(text.clone())
                    on:mouseenter=move |_| picked.set(hover.clone())>{inside}</button>
            }
            .into_any()
        })
        .collect_view();
    view! {
        <div class="week names">{weekday_names()}<span class="weekday">{if show == Show::Rate { "Rate" } else { "Ticked" }}</span></div>
        {rows}
    }
}

fn focused() -> Option<web_sys::Element> {
    web_sys::window()?.document()?.active_element()
}

/// Moves to the next button in the box, going round at the ends, so focus cannot wander behind it.
fn step_focus(inside: &web_sys::HtmlElement, backwards: bool) {
    let Ok(found) = inside.query_selector_all("button:not(:disabled)") else { return };
    // The calendar not on show is left out.
    let shown: Vec<web_sys::HtmlElement> = (0..found.length())
        .filter_map(|i| found.get(i)?.dyn_into::<web_sys::HtmlElement>().ok())
        .filter(|e| e.offset_parent().is_some())
        .collect();
    let n = shown.len();
    if n == 0 {
        return;
    }
    let at = focused().and_then(|f| shown.iter().position(|e| e.is_same_node(Some(&f))));
    let next = match at {
        Some(i) => (i + if backwards { n - 1 } else { 1 }) % n,
        None => if backwards { n - 1 } else { 0 },
    };
    let _ = shown[next].focus();
}

fn title(weekly: bool) -> &'static str {
    if weekly { "Weekly Trends" } else { "Daily Trends" }
}

#[component]
pub fn Heatmap(state: RwSignal<State>, now: RwSignal<i64>, open: RwSignal<bool>, weekly: RwSignal<bool>) -> impl IntoView {
    let show = RwSignal::new(Show::Rate);
    let picked = RwSignal::new(String::new());
    // How many months before this one the weekly calendar is showing.
    let back = RwSignal::new(0i64);
    let close_button = NodeRef::<leptos::html::Button>::new();
    // Redraw when the day changes or something is ticked, not every second.
    let today = Memo::new(move |_| now.get().div_euclid(MS_DAY));
    let day_cells = Memo::new(move |_| {
        today.track();
        state.with(|s| days(s, now.get_untracked()))
    });
    let month = Memo::new(move |_| month_of(today.get()) - back.get());
    let week_cells = Memo::new(move |_| {
        let this_week = period(Reset::Weekly, now.get_untracked());
        // Read the day too, so that a new week shows up when it starts.
        today.track();
        state.with(|s| weeks(s, month.get(), this_week))
    });
    // The earliest month with anything saved: there is nothing to page to before it.
    let oldest = Memo::new(move |_| {
        state.with(|s| s.weeks.keys().next().map(|w| month_of(w * 7 + 4)))
            .unwrap_or_else(|| month_of(today.get()))
    });
    let dialog = NodeRef::<leptos::html::Div>::new();
    // What had the keyboard before the box opened, to hand it back afterwards.
    let opener = StoredValue::new_local(None::<web_sys::HtmlElement>);
    Effect::new(move |was: Option<bool>| {
        let is = open.get();
        if is {
            if was != Some(true) {
                opener.set_value(focused().and_then(|e| e.dyn_into().ok()));
            }
            picked.set(String::new());
            back.set(0);
            if let Some(b) = close_button.get() {
                // After the box has become visible, or it cannot take focus.
                request_animation_frame(move || { let _ = b.focus(); });
            }
        } else if was == Some(true)
            && let Some(e) = opener.get_value()
        {
            let _ = e.focus();
        }
        is
    });
    // Listened for on the window, so they work wherever the focus has got to.
    window_event_listener(leptos::ev::keydown, move |ev| {
        if !open.get_untracked() {
            return;
        }
        match ev.key().as_str() {
            "Escape" => open.set(false),
            "Tab" => {
                ev.prevent_default();
                if let Some(d) = dialog.get_untracked() {
                    step_focus(&d, ev.shift_key());
                }
            }
            _ => {}
        }
    });
    let choice = move |value: Show, label: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (show.get() == value).to_string()
                on:click=move |_| show.set(value)>{label}</button>
        }
    };
    let step = move |by: i64| {
        back.update(|b| *b += by);
        picked.set(String::new());
    };
    view! {
        <div class="shade" class:open=move || open.get() on:click=move |_| open.set(false)>
            <div class="trends" node_ref=dialog role="dialog" aria-modal="true" aria-label=move || title(weekly.get()) on:click=|ev| ev.stop_propagation()>
                <div class="trendhead">
                    <h2>{move || title(weekly.get())}</h2>
                    <button type="button" class="back shut" node_ref=close_button aria-label="Close" on:click=move |_| open.set(false)>"×"</button>
                </div>
                <div class="switch" role="group" aria-label="What the shading shows">
                    {choice(Show::Rate, "Completion Rate")}
                    {choice(Show::Activity, "Activity")}
                </div>
                // Both stay in the page; only the one that was asked for shows.
                <div style:display=move || if weekly.get() { "none" } else { "" }>
                    <p class="span">{move || format!("{} to {}", date(today.get() - PAST + 1), date(today.get()))}</p>
                    <div class="days">{move || day_calendar(day_cells.get(), show.get(), picked)}</div>
                </div>
                <div style:display=move || if weekly.get() { "" } else { "none" }>
                    <div class="pager">
                        <button type="button" class="act" aria-label="Previous month"
                            prop:disabled=move || month.get() <= oldest.get() on:click=move |_| step(1)>"‹"</button>
                        <p class="span" aria-live="polite">{move || {
                            let m = month.get();
                            format!("{} {}", MONTHS[m.rem_euclid(12) as usize], m.div_euclid(12))
                        }}</p>
                        <button type="button" class="act" aria-label="Next month"
                            prop:disabled=move || back.get() == 0 on:click=move |_| step(-1)>"›"</button>
                    </div>
                    <div class="weeks">{move || week_calendar(week_cells.get(), month.get(), state.with(busiest_week), show.get(), picked)}</div>
                </div>
                <div class="key" aria-hidden="true">
                    <span>{move || if show.get() == Show::Rate { "0%" } else { "Fewer ticks" }}</span>
                    {(0..5).map(|l| view! { <span class=format!("cell l{l}")></span> }).collect_view()}
                    <span>{move || if show.get() == Show::Rate { "100%" } else { "More" }}</span>
                </div>
                <p role="status">{move || {
                    let text = picked.get();
                    if !text.is_empty() {
                        return text;
                    }
                    let resets = if weekly.get() { "Weeks reset Mondays at 00:00 UTC." } else { "Days reset at 00:00 UTC." };
                    format!("Select a square for its details. {resets}")
                }}</p>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_months() {
        assert_eq!((date(0), date(20_812), date(20_819)), ("1 Jan".into(), "25 Dec".into(), "1 Jan".into()));
        assert_eq!(civil(20_819), (2027, 0, 1));
        // February of a leap year, and a year's last month.
        let feb = month_of(21_215);
        assert_eq!((feb.rem_euclid(12), month_bounds(feb).1 - month_bounds(feb).0 + 1), (1, 29));
        for m in 2020 * 12..2040 * 12 {
            let (first, last) = month_bounds(m);
            assert_eq!((civil(first).2, month_of(first), month_of(last), month_of(last + 1)), (1, m, m, m + 1));
        }
    }

    #[test]
    fn calendars() {
        let past = days(&State::default(), 20_813 * MS_DAY);
        assert_eq!((past.len(), past[0].day, past[29].day), (30, 20_784, 20_813));
        // December 2026 starts on a Tuesday and takes five rows; the week of 28 December is still to come on the 26th.
        let rows = weeks(&State::default(), 2026 * 12 + 11, (20_813 - 4) / 7);
        assert_eq!(rows.len(), 5);
        assert!(rows.iter().all(|c| (c.day - 4) % 7 == 0));
        assert_eq!(rows.iter().filter(|c| c.future).count(), 1);
    }

    #[test]
    fn squares_count_what_the_averages_count() {
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        let history = BTreeMap::from([(10, stats::Day { done: ids(&["a", "b"]), shown: ids(&["a", "b", "c", "d"]) })]);
        let none = BTreeSet::new();
        assert_eq!(tally(&history, &none, 10, 12), Some((2, 4)));
        assert_eq!(tally(&history, &ids(&["a"]), 10, 12), Some((1, 3)));
        assert_eq!(tally(&history, &none, 11, 12), Some((0, 0)));
        assert_eq!(tally(&history, &none, 9, 12), None);
        assert_eq!(tally(&history, &none, 13, 12), None);
    }

    #[test]
    fn shades() {
        assert_eq!(level(Show::Rate, (0, 4), 9), 0);
        assert_eq!(level(Show::Rate, (1, 4), 9), 1);
        assert_eq!(level(Show::Rate, (4, 4), 9), 4);
        assert_eq!(level(Show::Activity, (9, 20), 9), 4);
        assert_eq!(level(Show::Activity, (1, 1), 9), 1);
        assert_eq!(level(Show::Activity, (0, 0), 0), 0);
    }
}
