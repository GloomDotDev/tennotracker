//! Searching every daily and weekly section at once.

use crate::{Item, Leaving, Place, State, Tab, View_, groups, is_skipped, key, period, pledge, row};
use leptos::{html, prelude::*};

/// Smaller steps and the task each hangs under, so that a step is never found without it.
const STEPS: [(&str, &str); 2] = [("tau-incursions", "incursions"), ("descendia-sp", "descendia")];

const ICON: &str = r#"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="7" cy="7" r="4.6"/><path d="m10.5 10.5 3.3 3.3"/></svg>"#;

/// Whether every word typed is in the task's name or its section's. Case and apostrophes do not matter.
fn matches(query: &str, name: &str, section: &str) -> bool {
    let plain = |t: &str| t.to_lowercase().replace(['\'', '’'], "");
    let (query, text) = (plain(query), plain(&format!("{name} {section}")));
    let mut words = query.split_whitespace().peekable();
    words.peek().is_some() && words.all(|w| text.contains(w))
}

/// The matching dailies and weeklies, by section. Sections hidden as a whole need `show_hidden`; a task
/// hidden on its own is kept, and its row does the hiding.
fn find(s: &State, query: &str, show_hidden: bool) -> Vec<View_> {
    let mut out = groups(s);
    out.retain(|g| g.tab != Tab::Other);
    for g in &mut out {
        // Starred tasks are in sight under Priority even when their section is hidden.
        let off = !show_hidden && s.hidden_sections.contains(&key(g));
        let mut found: Vec<String> =
            g.items.iter().filter(|i| matches(query, &i.name, g.title)).map(|i| i.id.clone()).collect();
        for (step, under) in STEPS {
            if found.iter().any(|id| id == step) {
                found.push(under.to_string());
            }
        }
        g.items.retain(|i| found.contains(&i.id) && !pledge::unpledged(s, &i.id) && (!off || s.starred.contains(&i.id)));
    }
    out.retain(|g| !g.items.is_empty());
    out
}

/// (listed, left out as hidden) for a search.
fn count(s: &State, query: &str, show_hidden: bool) -> (usize, usize) {
    let all: usize = find(s, query, true).iter().map(|g| g.items.len()).sum();
    let listed = find(s, query, show_hidden)
        .iter()
        .flat_map(|g| &g.items)
        .filter(|i| show_hidden || !s.hidden.contains(&i.id))
        .count();
    (listed, all - listed)
}

/// Whether a syndicate that is not pledged, so never listed, has a matching name.
fn unlisted(s: &State, query: &str) -> bool {
    groups(s).iter().flat_map(|g| &g.items).any(|i| pledge::unpledged(s, &i.id) && matches(query, &i.name, ""))
}

/// The box above the list. Escape or the cross empties it.
pub fn field(query: RwSignal<String>) -> impl IntoView {
    let input = NodeRef::<html::Input>::new();
    view! {
        <div class="search" role="search">
            <span class="magnify" inner_html=ICON></span>
            <input type="search" node_ref=input aria-label="Search daily and weekly tasks"
                placeholder="Search dailies and weeklies" autocomplete="off" enterkeyhint="search"
                prop:value=query
                on:input:target=move |ev| query.set(ev.target().value())
                on:keydown=move |ev| match ev.key().as_str() {
                    "Escape" => query.set(String::new()),
                    // Puts a phone's keyboard away, to see the results.
                    "Enter" => { if let Some(i) = input.get_untracked() { let _ = i.blur(); } }
                    _ => {}
                } />
            {move || query.with(|q| !q.is_empty()).then(|| view! {
                <button type="button" aria-label="Clear search" on:click=move |_| {
                    query.set(String::new());
                    if let Some(i) = input.get_untracked() { let _ = i.focus(); }
                }>"×"</button>
            })}
        </div>
    }
}

/// What the board shows while something is typed.
pub fn page(
    query: RwSignal<String>,
    state: RwSignal<State>,
    now: RwSignal<i64>,
    show_hidden: RwSignal<bool>,
    leaving: Leaving,
) -> impl IntoView {
    let found = Memo::new(move |_| state.with(|s| query.with(|q| find(s, q, show_hidden.get()))));
    // Done or skipped, and past any fade: these are listed underneath.
    let put_away = move |s: &State, i: &Item, t: i64| {
        !leaving.with(|l| l.contains_key(&i.id)) && (s.done.get(&i.id) == Some(&period(i.reset, t)) || is_skipped(s, i, t))
    };
    let below = Memo::new(move |_| {
        let t = now.get();
        state.with(|s| {
            let mut out = found.get();
            for g in &mut out {
                g.items.retain(|i| put_away(s, i, t) && (show_hidden.get() || !s.hidden.contains(&i.id)));
            }
            out.retain(|g| !g.items.is_empty());
            out
        })
    });
    let open = move || {
        found.get().into_iter().map(|g| {
            let (daily, r) = (g.tab == Tab::Daily, g.reset);
            let heading = format!("{:?}: {}", g.tab, g.title);
            let items = g.items.clone();
            // The heading goes away once no row under it is showing.
            let empty = move || {
                let t = now.get();
                state.with(|s| items.iter().all(|i| put_away(s, i, t) || (s.hidden.contains(&i.id) && !show_hidden.get())))
            };
            let rows = g.items.into_iter()
                .map(|i| row(i, r, daily, Place::Search, state, now, show_hidden, leaving))
                .collect_view();
            view! { <h3 style:display=move || if empty() { "none" } else { "" }>{heading}</h3><ul>{rows}</ul> }
        })
        .collect_view()
    };
    let finished = move || {
        let v = below.get();
        (!v.is_empty()).then(|| {
            let mut rows = Vec::new();
            for g in v {
                for i in g.items {
                    rows.push(row(i, g.reset, g.tab == Tab::Daily, Place::Done, state, now, show_hidden, leaving));
                }
            }
            view! { <h3>"Done or Skipped"</h3><ul>{rows}</ul> }
        })
    };
    let counts = Memo::new(move |_| state.with(|s| query.with(|q| count(s, q, show_hidden.get()))));
    let summary = move || {
        let typed = query.with(|q| q.trim().to_string());
        match counts.get().0 {
            0 => format!("No tasks match “{typed}”."),
            1 => format!("1 task matches “{typed}”."),
            n => format!("{n} tasks match “{typed}”."),
        }
    };
    let note = move || match counts.get() {
        (_, 1) => Some("1 hidden task also matches. Tick Show Hidden to see it.".to_string()),
        (_, n) if n > 1 => Some(format!("{n} hidden tasks also match. Tick Show Hidden to see them.")),
        (0, _) if state.with(|s| query.with(|q| unlisted(s, q))) => {
            Some("Only your pledged syndicates are searched.".to_string())
        }
        _ => None,
    };
    view! {
        <header class="boardhead">
            <div class="titleline"><h2>"Search Results"</h2></div>
            <p><span role="status">{summary}</span></p>
        </header>
        {open}
        {finished}
        {move || note().map(|n| view! { <p class="empty">{n}</p> })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fresh;

    fn ids(s: &State, query: &str, show_hidden: bool) -> Vec<String> {
        find(s, query, show_hidden).into_iter().flat_map(|g| g.items).map(|i| i.id).collect()
    }

    #[test]
    fn words_are_looked_for_in_the_name_and_section() {
        assert!(matches("  CRAFT ", "Daily Crafting", "General"));
        assert!(matches("kuva teshin", "Teshin Kuva", "Weekly Kuva Trades"));
        assert!(matches("kiteer", "Check Baro Ki'Teer's Stock", ""));
        assert!(matches("vendors", "Acrithis", "Daily Vendors"));
        assert!(!matches("teshin ostron", "Teshin Kuva", "Weekly Kuva Trades"));
        assert!(!matches("   ", "Teshin Kuva", "Weekly Kuva Trades"));
    }

    #[test]
    fn a_search_covers_dailies_and_weeklies_as_listed() {
        let mut s = fresh();
        // Both halves, including the ones added by hand; nothing from "Other".
        s.custom.push(("custom-1".into(), "Feed the kubrow".into(), true));
        assert_eq!(ids(&s, "kubrow", false), ["custom-1"]);
        assert!(ids(&s, "baro", true).is_empty());
        // A smaller step brings the task it hangs under.
        assert_eq!(ids(&s, "tau", false), ["incursions", "tau-incursions"]);
        // Syndicates are only found once pledged, and then only those two.
        assert!(ids(&s, "red veil", false).is_empty() && unlisted(&s, "red veil"));
        pledge::choose(&mut s, "st-veil");
        assert_eq!(ids(&s, "red veil", false), ["st-veil"]);
        assert!(!unlisted(&s, "red veil"));
        // A hidden task is counted but not listed; a hidden section is left out altogether.
        s.hidden.insert("custom-1".into());
        assert_eq!(count(&s, "kubrow", false), (0, 1));
        assert_eq!(count(&s, "kubrow", true), (1, 0));
        s.hidden_sections.insert("Weekly/My Tasks".into());
        assert!(ids(&s, "kubrow", false).is_empty());
        assert_eq!(count(&s, "kubrow", false), (0, 1));
    }
}
