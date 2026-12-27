//! Which of the six syndicates the player is pledged to. Only those show in Daily Standing and count.

use crate::reset::{Reset, period};
use crate::{State, stats, tasks::PLEDGE};
use leptos::prelude::*;

const MOST: usize = 2;
const NAMES: [&str; 6] = ["Steel Meridian", "Arbiters of Hexis", "Cephalon Suda", "The Perrin Sequence", "Red Veil", "New Loka"];
/// The allied pairs, in menu order, as listed by Warframe's support site. The game takes one pledge and its
/// ally earns half as much, so choosing one here brings the other with it.
const ALLIES: [[&str; 2]; 3] = [["st-meridian", "st-veil"], ["st-hexis", "st-suda"], ["st-perrin", "st-loka"]];

pub fn allied(a: &str, b: &str) -> bool {
    a != b && ALLIES.iter().any(|pair| pair.contains(&a) && pair.contains(&b))
}

fn ally(id: &str) -> Option<&'static str> {
    PLEDGE.iter().copied().find(|&other| allied(id, other))
}

/// Pledging to one brings its ally with it.
pub fn choose(s: &mut State, id: &str) {
    let Some(other) = ally(id) else { return };
    s.pledged = [id, other].map(String::from).into();
    s.pledged_to = Some(id.to_string());
}

/// A row that is there only as the ally of the pledge.
pub fn is_ally(s: &State, id: &str) -> bool {
    s.pledged_to.as_deref().is_some_and(|to| to != id) && s.pledged.contains(id)
}

fn named(id: &str) -> &'static str {
    PLEDGE.iter().position(|&p| p == id).map_or("", |i| NAMES[i])
}

pub fn is_syndicate(id: &str) -> bool {
    PLEDGE.contains(&id)
}

/// A syndicate that is not part of the confirmed pledge: it is neither listed nor counted.
pub fn unpledged(s: &State, id: &str) -> bool {
    is_syndicate(id) && !s.pledged.contains(id)
}

/// The first visit, before a pledge is chosen or put off: the menu is all Daily Standing shows.
pub fn setting_up(s: &State) -> bool {
    s.pledged.is_empty() && !s.pledge_later
}

/// The pledged row whose swap menu is open. Shared, so that only one is.
#[derive(Clone, Copy)]
pub struct Swapping(pub RwSignal<Option<String>>);

/// Brings today's record into line with the choice. Earlier days keep what they had then.
pub fn settle(s: &State, record: &mut stats::Day, day: i64) {
    for &id in &PLEDGE {
        record.done.remove(id);
        if s.pledged.contains(id) && s.done.get(id) == Some(&day) {
            record.done.insert(id.to_string());
        }
    }
}

/// Puts a loaded or imported save in order.
pub fn upgrade(s: &mut State) {
    // The six cannot be hidden, singly or with their section, and no more than two can be pledged.
    s.hidden.retain(|id| !is_syndicate(id));
    s.hidden_sections.remove("Daily/Daily Standing");
    s.pledged.retain(|id| is_syndicate(id));
    while s.pledged.len() > MOST {
        s.pledged.pop_last();
    }
    // A saved pair that is not allied is cleared, so that the menu asks again.
    let mut held = s.pledged.iter();
    if matches!((held.next(), held.next()), (Some(a), Some(b)) if !allied(a, b)) {
        s.pledged.clear();
        s.pledge_later = false;
    }
    if s.pledged_to.as_ref().is_some_and(|id| !s.pledged.contains(id)) {
        s.pledged_to = None;
    }
    // One saved alone is the pledge, and its ally joins it.
    if s.pledged.len() == 1
        && let Some(only) = s.pledged.first().cloned()
    {
        choose(s, &only);
    }
    // Once, for saves from before the choice existed: the syndicates never counted then.
    if s.pledges_upgraded {
        return;
    }
    for record in s.history.values_mut() {
        record.done.retain(|id| !is_syndicate(id));
        record.shown.retain(|id| !is_syndicate(id));
    }
    s.pledges_upgraded = true;
}

/// The menu for choosing the pledge: large the first time, compact to change it later.
#[component]
pub fn Picker(state: RwSignal<State>) -> impl IntoView {
    // The draft is only a proposal: a confirmed pledge stays in force until Confirm.
    let switching = RwSignal::new(false);
    let draft = RwSignal::new(None::<String>);
    let unset = Memo::new(move |_| state.with(|s| s.pledged.is_empty()));
    let setup = Memo::new(move |_| state.with(setting_up));
    let open = move || switching.get() || setup.get();
    let close = move || {
        switching.set(false);
        draft.set(None);
    };
    // This menu and a row's swap list are never open together.
    let swapping = expect_context::<Swapping>();
    Effect::new(move |_| {
        if swapping.0.with(Option::is_some) {
            close();
        }
    });
    let choices = ALLIES
        .iter()
        .map(|pair| {
            let buttons = pair
                .iter()
                .map(|&id| {
                    let on = move || draft.with(|d| d.as_deref() == Some(id));
                    // The ally of the one picked is marked, as it comes too.
                    let along = move || draft.with(|d| d.as_deref().is_some_and(|picked| allied(picked, id)));
                    view! {
                        <button type="button" class="act" class:along=along aria-pressed=move || on().to_string()
                            on:click=move |_| draft.update(|d| *d = (d.as_deref() != Some(id)).then(|| id.to_string()))>
                            {named(id)}
                        </button>
                    }
                })
                .collect_view();
            view! { <div class="pair">{buttons}</div> }
        })
        .collect_view();
    view! {
        <div class="fold" style:display=move || if open() { "" } else { "none" }><div>
        <div class="pledge" class:setup=move || unset.get() role="group" aria-label="Syndicate pledge">
            {move || unset.get().then(|| view! { <h3>"Select Faction Pledge"</h3> })}
            <p>{move || if unset.get() { "Pick the syndicate you're pledged to." } else { "Which syndicate are you pledged to?" }}</p>
            <div class="choose">
                {choices}
                <p class="brings" aria-live="polite">{move || draft.with(|d| match d.as_deref().and_then(ally) {
                    Some(other) => format!("{}, its ally, is added too.", named(other)),
                    None => "Its ally is added for you.".to_string(),
                })}</p>
                <div class="decide">
                    <button type="button" class="act go" disabled=move || draft.with(Option::is_none)
                        on:click=move |_| {
                            // Anything already ticked today counts for the new choice.
                            if let Some(id) = draft.get_untracked() {
                                state.update(|s| choose(s, &id));
                            }
                            close();
                        }>"Confirm"</button>
                    <button type="button" class="act" style:display=move || if switching.get() { "" } else { "none" }
                        on:click=move |_| close()>"Cancel"</button>
                    <button type="button" class="act quiet" style:display=move || if setup.get() && !switching.get() { "" } else { "none" }
                        on:click=move |_| {
                            close();
                            state.update(|s| s.pledge_later = true);
                        }>"Not Pledged Yet"</button>
                </div>
            </div>
        </div>
        </div></div>
        <button type="button" class="act change" style:display=move || if open() { "none" } else { "" }
            on:click=move |_| {
                swapping.0.set(None);
                draft.set(state.with_untracked(|s| s.pledged_to.clone()));
                switching.set(true);
            }>{move || if unset.get() { "Select Faction Pledge" } else { "Change Pledge" }}</button>
    }
}

/// Under the pledged row: pledge to another instead. The current pledge is greyed out.
pub fn swap_menu(state: RwSignal<State>, id: String, name: String, swapping: Swapping) -> impl IntoView {
    move || {
        swapping.0.with(|open| open.as_deref() == Some(id.as_str())).then(|| {
            let choices = ALLIES
                .iter()
                .flatten()
                .map(|&other| {
                    view! {
                        <button type="button" class="act" disabled=move || state.with(|s| s.pledged_to.as_deref() == Some(other))
                            on:click=move |_| {
                                state.update(|s| choose(s, other));
                                swapping.0.set(None);
                            }>{named(other)}</button>
                    }
                })
                .collect_view();
            view! {
                <div class="swap fold" role="group" aria-label=format!("Swap {name} for")><div><div class="inside">
                    <p>{format!("Swap {name} for")}</p>
                    <div class="choose">
                        {choices}
                        <div class="decide">
                            <button type="button" class="act go" on:click=move |_| swapping.0.set(None)>"Cancel"</button>
                        </div>
                    </div>
                </div></div></div>
            }
        })
    }
}

/// Today, as the reset period a daily tick is filed under.
pub fn today(now: i64) -> i64 {
    period(Reset::Daily, now)
}
