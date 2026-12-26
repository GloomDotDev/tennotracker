//! Heatmaps of the daily and weekly history, opened from the counters at the top.

use crate::reset::{MS_DAY, Reset, period};
use crate::{State, hidden_ids, stats, uncounted};
use leptos::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// Calendar columns of days, and squares of weeks.
const DAY_WEEKS: i64 = 18;
const WEEKS: i64 = 26;
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

#[derive(Clone, Copy, PartialEq)]
enum Show {
    Rate,
    Activity,
}

/// One square. `None` means there is nothing to report: before tracking began, or still to come.
#[derive(Clone, PartialEq)]
struct Cell {
    /// First day of the square, as a day number since 1970-01-01.
    day: i64,
    /// (ticked, on the list)
    tally: Option<(usize, usize)>,
    future: bool,
}

/// Month (0 to 11) and day of the month of a day number.
fn month_day(day: i64) -> (usize, i64) {
    let z = day + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    (((mp + 2) % 12) as usize, doy - (153 * mp + 2) / 5 + 1)
}

fn date(day: i64) -> String {
    let (m, d) = month_day(day);
    format!("{d} {}", MONTHS[m])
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

/// Shade 0 to 4: the share done, or the ticks against the busiest square on show.
fn level(show: Show, (done, total): (usize, usize), most: usize) -> usize {
    let of = if show == Show::Rate { total } else { most };
    if done == 0 || of == 0 { 0 } else { (done * 4).div_ceil(of).min(4) }
}

/// Monday-first columns of days, ending with the week that holds `today`.
fn days(s: &State, today: i64) -> Vec<Cell> {
    let hidden = uncounted(s);
    // Day 4 (5 January 1970) was a Monday.
    let monday = today - (today - 4).rem_euclid(7);
    let start = monday - (DAY_WEEKS - 1) * 7;
    (start..start + DAY_WEEKS * 7)
        .map(|day| Cell { day, tally: tally(&s.history, &hidden, day, today), future: day > today })
        .collect()
}

fn weeks(s: &State, week: i64) -> Vec<Cell> {
    let hidden = hidden_ids(s);
    (week - WEEKS + 1..=week)
        .map(|w| Cell { day: w * 7 + 4, tally: tally(&s.weeks, &hidden, w, week), future: false })
        .collect()
}

fn describe(c: &Cell, weekly: bool) -> String {
    let when = if weekly { format!("Week of {}", date(c.day)) } else { date(c.day) };
    match c.tally {
        None => format!("{when}: no data"),
        Some((_, 0)) => format!("{when}: nothing recorded"),
        Some((done, total)) => format!("{when}: {done} of {total} done ({}%)", (done * 200 + total) / (total * 2)),
    }
}

fn squares(cells: Vec<Cell>, show: Show, weekly: bool, picked: RwSignal<String>) -> impl IntoView {
    let most = cells.iter().filter_map(|c| c.tally).map(|t| t.0).max().unwrap_or(0);
    cells
        .into_iter()
        .map(|c| {
            if c.future {
                return view! { <span class="cell future"></span> }.into_any();
            }
            let text = describe(&c, weekly);
            let class = c.tally.map_or("cell none".to_string(), |t| format!("cell l{}", level(show, t, most)));
            let (tip, label) = (text.clone(), text.clone());
            view! {
                <button type="button" class=class title=tip aria-label=label
                    on:click=move |_| picked.set(text.clone())
                    on:mouseenter={let text = describe(&c, weekly); move |_| picked.set(text.clone())}></button>
            }
            .into_any()
        })
        .collect_view()
}

fn title(weekly: bool) -> &'static str {
    if weekly { "Weekly Trends" } else { "Daily Trends" }
}

#[component]
pub fn Heatmap(state: RwSignal<State>, now: RwSignal<i64>, open: RwSignal<bool>, weekly: RwSignal<bool>) -> impl IntoView {
    let show = RwSignal::new(Show::Rate);
    let picked = RwSignal::new(String::new());
    let close_button = NodeRef::<leptos::html::Button>::new();
    // Redraw when the day changes or something is ticked, not every second.
    let day_cells = Memo::new(move |_| {
        let today = now.get().div_euclid(MS_DAY);
        state.with(|s| days(s, today))
    });
    let week_cells = Memo::new(move |_| {
        let week = period(Reset::Weekly, now.get());
        state.with(|s| weeks(s, week))
    });
    Effect::new(move |_| {
        if open.get() {
            picked.set(String::new());
            if let Some(b) = close_button.get() {
                // After the box has become visible, or it cannot take focus.
                request_animation_frame(move || { let _ = b.focus(); });
            }
        }
    });
    // Month names above the column in which each month starts.
    let months = move || {
        let mut last = 12;
        day_cells.with(|c| {
            c.chunks(7)
                .map(|week| {
                    let (m, _) = month_day(week[0].day);
                    let name = if m == last { "" } else { MONTHS[m] };
                    last = m;
                    view! { <span>{name}</span> }
                })
                .collect_view()
        })
    };
    let choice = move |value: Show, label: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (show.get() == value).to_string()
                on:click=move |_| show.set(value)>{label}</button>
        }
    };
    view! {
        <div class="shade" class:open=move || open.get() on:click=move |_| open.set(false)
            on:keydown=move |ev| if ev.key() == "Escape" { open.set(false) }>
            <div class="trends" role="dialog" aria-modal="true" aria-label=move || title(weekly.get()) on:click=|ev| ev.stop_propagation()>
                <div class="trendhead">
                    <h2>{move || title(weekly.get())}</h2>
                    <button type="button" class="act" node_ref=close_button on:click=move |_| open.set(false)>"Close"</button>
                </div>
                <div class="switch" role="group" aria-label="What the shading shows">
                    {choice(Show::Rate, "Completion Rate")}
                    {choice(Show::Activity, "Activity")}
                </div>
                // Both stay in the page; only the one that was asked for shows.
                <div class="calendar" style:display=move || if weekly.get() { "none" } else { "" }>
                    <div class="months" aria-hidden="true">{months}</div>
                    <div class="names" aria-hidden="true"><span>"Mon"</span><span></span><span>"Wed"</span><span></span><span>"Fri"</span><span></span><span></span></div>
                    <div class="days">{move || squares(day_cells.get(), show.get(), false, picked)}</div>
                </div>
                <div class="weeks" style:display=move || if weekly.get() { "" } else { "none" }>
                    {move || squares(week_cells.get(), show.get(), true, picked)}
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
    fn dates_and_weekdays() {
        assert_eq!(date(0), "1 Jan");
        assert_eq!(date(20_812), "25 Dec");
        assert_eq!(date(20_819), "1 Jan");
        let cells = days(&State::default(), 20_813);
        // Columns start on Monday, and Saturday's column runs on into Sunday.
        assert_eq!((cells.len(), (cells[0].day - 4) % 7), (126, 0));
        assert_eq!(cells.iter().filter(|c| c.future).count(), 1);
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
