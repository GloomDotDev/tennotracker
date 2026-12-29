//! Searching every section, and the live alerts, at once.

use crate::{Item, Leaving, Place, State, Tab, View_, alert_card, alert_key, alerts::Alert, groups, is_skipped, key, live, period, pledge, row};
use leptos::{html, prelude::*};

/// Smaller steps and the task each hangs under, so that a step is never found without it.
const STEPS: [(&str, &str); 2] = [("tau-incursions", "incursions"), ("descendia-sp", "descendia")];

const ICON: &str = r#"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="7" cy="7" r="4.6"/><path d="m10.5 10.5 3.3 3.3"/></svg>"#;

/// Short names players type for some tasks.
const ALSO: [(&str, &str); 3] = [("Deep Archimedea", "eda"), ("Temporal Archimedea", "eta"), ("Steel Path", "sp")];

/// Text as it is compared: lower case, without apostrophes, and with other punctuation as spaces.
fn plain(text: &str) -> String {
    text.to_lowercase().replace(['\'', '’'], "").replace(|c: char| !c.is_alphanumeric(), " ")
}

/// Whether two words differ by no more than one letter: changed, added, dropped, or two swapped.
fn near(a: &[char], b: &[char]) -> bool {
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[same..], &b[same..]);
    match (a, b) {
        ([], rest) | (rest, []) => rest.len() <= 1,
        ([_, x @ ..], [_, y @ ..]) => {
            x == y || a[1..] == *b || *a == b[1..] || (a.len() > 1 && b.len() > 1 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..])
        }
    }
}

/// Whether `word` is in `text`. One or two letters must start a word; longer ones may sit anywhere, and a
/// plural finds its singular. `loose` also forgives one wrong letter in a word of five or more.
fn has(text: &str, word: &str, loose: bool) -> bool {
    let letters: Vec<char> = word.chars().collect();
    if letters.len() < 3 {
        return text.split_whitespace().any(|t| t.starts_with(word));
    }
    if text.contains(word) || word.strip_suffix('s').is_some_and(|w| w.chars().count() > 2 && text.contains(w)) {
        return true;
    }
    loose && letters.len() >= 5 && text.split_whitespace().any(|t| {
        let t: Vec<char> = t.chars().collect();
        // Against the start of a longer word too, as the rest may not have been typed yet.
        (letters.len() - 1..=letters.len() + 1).any(|n| near(&letters, &t[..n.min(t.len())]))
    })
}

/// Whether every word typed is in the text. Case and apostrophes do not matter.
fn matches(query: &str, text: &str, loose: bool) -> bool {
    let (query, text) = (plain(query), plain(text));
    let mut words = query.split_whitespace().peekable();
    words.peek().is_some() && words.all(|w| has(&text, w, loose))
}

/// What a task can be found by: its name, its section's, and any short name.
fn about(name: &str, section: &str) -> String {
    let also: Vec<&str> = ALSO.iter().filter(|(full, _)| name.contains(full)).map(|(_, short)| *short).collect();
    format!("{name} {section} {}", also.join(" "))
}

/// The matching tasks, by section. Sections hidden as a whole need `show_hidden`; a task
/// hidden on its own is kept, and its row does the hiding.
fn find(s: &State, query: &str, show_hidden: bool, loose: bool) -> Vec<View_> {
    let mut out = groups(s);
    for g in &mut out {
        // Starred tasks are in sight under Priority even when their section is hidden.
        let off = !show_hidden && s.hidden_sections.contains(&key(g));
        let mut found: Vec<String> =
            g.items.iter().filter(|i| matches(query, &about(&i.name, g.title), loose)).map(|i| i.id.clone()).collect();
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

/// The live alerts that match, by what they are called, what they give and where they are.
fn find_alerts(list: &[Alert], query: &str, loose: bool) -> Vec<Alert> {
    let gift = |a: &Alert| if a.gift { "gift of the lotus gift from the lotus" } else { "" };
    list.iter()
        .filter(|a| matches(query, &format!("{} {} {} alert {}", a.title, a.reward, a.details, gift(a)), loose))
        .cloned()
        .collect()
}

/// Everything a query turns up. `loose` means nothing matched as typed, and these are close to it.
#[derive(Clone, PartialEq, Default)]
struct Hits {
    groups: Vec<View_>,
    alerts: Vec<Alert>,
    loose: bool,
}

fn search(s: &State, alerts: &[Alert], query: &str, show_hidden: bool) -> Hits {
    // Hidden matches count as matches: they are not a reason to guess at something else.
    let loose = find(s, query, true, false).is_empty() && find_alerts(alerts, query, false).is_empty();
    Hits { groups: find(s, query, show_hidden, loose), alerts: find_alerts(alerts, query, loose), loose }
}

/// (listed, left out as hidden) for the tasks and for the alerts.
fn count(s: &State, alerts: &[Alert], query: &str, show_hidden: bool) -> ((usize, usize), (usize, usize)) {
    let hits = search(s, alerts, query, show_hidden);
    let all: usize = find(s, query, true, hits.loose).iter().map(|g| g.items.len()).sum();
    let listed = hits.groups.iter().flat_map(|g| &g.items).filter(|i| show_hidden || !s.hidden.contains(&i.id)).count();
    let shown = hits.alerts.iter().filter(|a| show_hidden || !s.hidden_alerts.contains(&a.id)).count();
    ((listed, all - listed), (shown, hits.alerts.len() - shown))
}

/// "1 task", "3 alerts".
fn some(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// Whether a syndicate that is not pledged, so never listed, has a matching name.
fn unlisted(s: &State, query: &str) -> bool {
    groups(s).iter().flat_map(|g| &g.items).any(|i| pledge::unpledged(s, &i.id) && matches(query, &i.name, false))
}

/// The box above the list. Escape or the cross empties it.
pub fn field(query: RwSignal<String>) -> impl IntoView {
    let input = NodeRef::<html::Input>::new();
    view! {
        <div class="search" role="search">
            <span class="magnify" inner_html=ICON></span>
            <input type="search" node_ref=input aria-label="Search tasks and alerts"
                placeholder="Search tasks and alerts" autocomplete="off" enterkeyhint="search"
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
    alerts: Memo<Option<Vec<Alert>>>,
) -> impl IntoView {
    let hits = Memo::new(move |_| {
        alerts.with(|a| state.with(|s| query.with(|q| search(s, a.as_deref().unwrap_or_default(), q, show_hidden.get()))))
    });
    // Every alert in the feed, so that ticking one found here does not forget the others.
    let current = move || alerts.with_untracked(|a| a.iter().flatten().map(|a| a.id.clone()).collect::<Vec<_>>());
    // Ticked, and past the fade.
    let ticked = move |s: &State, id: &str| s.done_alerts.contains(id) && !leaving.with(|l| l.contains_key(&alert_key(id)));
    let found = Memo::new(move |_| hits.with(|h| h.groups.clone()));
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
    let open_alerts = move || {
        let list = hits.with(|h| h.alerts.clone());
        (!list.is_empty()).then(|| {
            let shown = list.clone();
            let empty = move || {
                state.with(|s| shown.iter().all(|a| ticked(s, &a.id) || (s.hidden_alerts.contains(&a.id) && !show_hidden.get())))
            };
            let cards = list.into_iter()
                .map(|a| alert_card(a, false, current(), state, now, show_hidden, leaving))
                .collect_view();
            view! { <h3 style:display=move || if empty() { "none" } else { "" }>"Alerts"</h3><ul>{cards}</ul> }
        })
    };
    let done_alerts = Memo::new(move |_| {
        state.with(|s| hits.with(|h| {
            h.alerts.iter()
                .filter(|a| ticked(s, &a.id) && (show_hidden.get() || !s.hidden_alerts.contains(&a.id)))
                .cloned()
                .collect::<Vec<_>>()
        }))
    });
    let finished = move || {
        let v = below.get();
        let done = done_alerts.get();
        (!v.is_empty() || !done.is_empty()).then(|| {
            let cards = done.into_iter()
                .map(|a| alert_card(a, true, current(), state, now, show_hidden, leaving))
                .collect_view();
            let mut rows = Vec::new();
            for g in v {
                for i in g.items {
                    rows.push(row(i, g.reset, g.tab == Tab::Daily, Place::Done, state, now, show_hidden, leaving));
                }
            }
            view! { <h3>"Done or Skipped"</h3><ul>{cards}{rows}</ul> }
        })
    };
    let counts = Memo::new(move |_| {
        alerts.with(|a| state.with(|s| query.with(|q| count(s, a.as_deref().unwrap_or_default(), q, show_hidden.get()))))
    });
    let summary = move || {
        let typed = query.with(|q| q.trim().to_string());
        let ((tasks, _), (found, _)) = counts.get();
        if tasks + found > 0 && hits.with(|h| h.loose) {
            return format!("No exact match for “{typed}”. Showing {}.", some(tasks + found, "close one"));
        }
        let verb = if tasks + found == 1 { "matches" } else { "match" };
        match (tasks, found) {
            (0, 0) if alerts.with(Option::is_some) => format!("No tasks or alerts match “{typed}”."),
            (0, 0) => format!("No tasks match “{typed}”."),
            (t, 0) => format!("{} {verb} “{typed}”.", some(t, "task")),
            (0, a) => format!("{} {verb} “{typed}”.", some(a, "alert")),
            (t, a) => format!("{} and {} match “{typed}”.", some(t, "task"), some(a, "alert")),
        }
    };
    let note = move || {
        let ((tasks, hidden_tasks), (found, hidden_alerts)) = counts.get();
        let hidden = hidden_tasks + hidden_alerts;
        if hidden > 0 {
            let what = match (hidden_tasks, hidden_alerts) {
                (_, 0) => "task",
                (0, _) => "alert",
                _ => "item",
            };
            let (verb, them) = if hidden == 1 { ("matches", "it") } else { ("match", "them") };
            return Some(format!("{} also {verb}. Tick Show Hidden to see {them}.", some(hidden, &format!("hidden {what}"))));
        }
        if tasks + found > 0 {
            return None;
        }
        if state.with(|s| query.with(|q| unlisted(s, q))) {
            return Some("Only your pledged syndicates are searched.".to_string());
        }
        (alerts.with(Option::is_none) && live::get().failed)
            .then(|| "Alerts were not searched: the alert service could not be reached.".to_string())
    };
    view! {
        <header class="boardhead">
            <div class="titleline"><h2>"Search Results"</h2></div>
            <p><span role="status">{summary}</span></p>
        </header>
        {open_alerts}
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
        search(s, &[], query, show_hidden).groups.into_iter().flat_map(|g| g.items).map(|i| i.id).collect()
    }

    fn alert(id: &str, title: &str, reward: &str, details: &str, gift: bool) -> Alert {
        Alert { id: id.into(), title: title.into(), reward: reward.into(), details: details.into(), ends: 0, gift }
    }

    #[test]
    fn words_are_looked_for_in_the_name_and_section() {
        let task = |q: &str, name: &str, section: &str| matches(q, &about(name, section), false);
        assert!(task("  CRAFT ", "Daily Crafting", "General"));
        assert!(task("kuva teshin", "Teshin Kuva", "Weekly Kuva Trades"));
        assert!(task("kiteer", "Check Baro Ki'Teer's Stock", ""));
        assert!(task("vendors", "Acrithis", "Daily Vendors"));
        assert!(task("sorties", "Sortie", ""));
        assert!(task("eda", "Elite Deep Archimedea", "") && task("sp", "Steel Path Incursions", ""));
        // One or two letters have to start a word.
        assert!(!task("ta", "Daily Tribute", "") && task("tr", "Daily Tribute", ""));
        assert!(!task("teshin ostron", "Teshin Kuva", "Weekly Kuva Trades"));
        assert!(!task("   ", "Teshin Kuva", "Weekly Kuva Trades"));
    }

    #[test]
    fn a_slip_of_one_letter_is_forgiven_only_when_nothing_matches_as_typed() {
        let s = fresh();
        for typo in ["archimedia", "archimeda", "archimdea", "acrhimedea"] {
            let hits = search(&s, &[], typo, false);
            assert!(hits.loose && !hits.groups.is_empty(), "{typo}");
        }
        assert!(!search(&s, &[], "archimedea", false).loose);
        assert!(ids(&s, "zzzzzz", false).is_empty());
        // Short words are taken as written.
        assert!(!matches("gilt", "Gift From The Lotus", true));
    }

    #[test]
    fn alerts_are_found_by_name_reward_and_place() {
        let list = [
            alert("a", "Gift From The Lotus", "Orokin Catalyst Blueprint", "Hydron (Sedna), Defense, Grineer", true),
            alert("b", "Alert", "3× Nitain Extract", "Cambria (Earth), Spy, Corpus", false),
            alert("c", "LotusGift", "Forma", "", true),
        ];
        let found = |q: &str| find_alerts(&list, q, false).into_iter().map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(found("gift"), ["a", "c"]);
        assert_eq!(found("gift of the lotus"), ["a", "c"]);
        assert_eq!(found("nitain"), ["b"]);
        assert_eq!(found("sedna catalyst"), ["a"]);
        assert_eq!(found("alerts"), ["a", "b", "c"]);
        assert!(found("kuva").is_empty());
        // They are counted apart from tasks, and hidden ones like hidden tasks.
        let mut s = fresh();
        assert_eq!(count(&s, &list, "gift", false), ((1, 0), (2, 0)));
        s.hidden_alerts.insert("a".into());
        assert_eq!(count(&s, &list, "catalyst", false), ((0, 0), (0, 1)));
    }

    #[test]
    fn a_search_covers_every_section_as_listed() {
        let mut s = fresh();
        s.custom.push(("custom-1".into(), "Feed the kubrow".into(), true));
        assert_eq!(ids(&s, "kubrow", false), ["custom-1"]);
        assert_eq!(ids(&s, "baro", false), ["v-baro"]);
        // A smaller step brings the task it hangs under.
        assert_eq!(ids(&s, "tau", false), ["incursions", "tau-incursions"]);
        // Syndicates are only found once pledged, and then only those two.
        assert!(ids(&s, "red veil", false).is_empty() && unlisted(&s, "red veil"));
        pledge::choose(&mut s, "st-veil");
        assert_eq!(ids(&s, "red veil", false), ["st-veil"]);
        assert!(!unlisted(&s, "red veil"));
        // A hidden task is counted but not listed; a hidden section is left out altogether.
        s.hidden.insert("custom-1".into());
        assert_eq!(count(&s, &[], "kubrow", false).0, (0, 1));
        assert_eq!(count(&s, &[], "kubrow", true).0, (1, 0));
        s.hidden_sections.insert("Weekly/My Tasks".into());
        assert!(ids(&s, "kubrow", false).is_empty());
        assert_eq!(count(&s, &[], "kubrow", false).0, (0, 1));
    }
}
