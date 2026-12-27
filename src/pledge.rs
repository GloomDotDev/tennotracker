//! Which of the six syndicates the player is pledged to. Only those show in Daily Standing and count.

use crate::reset::{Reset, period};
use crate::{State, stats, tasks::PLEDGE};
use leptos::prelude::*;
use std::collections::BTreeSet;

const MOST: usize = 2;
const NAMES: [&str; 6] = ["Steel Meridian", "Arbiters of Hexis", "Cephalon Suda", "The Perrin Sequence", "Red Veil", "New Loka"];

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
    let draft = RwSignal::new(BTreeSet::<String>::new());
    let unset = Memo::new(move |_| state.with(|s| s.pledged.is_empty()));
    let setup = Memo::new(move |_| state.with(setting_up));
    let open = move || switching.get() || setup.get();
    let close = move || {
        switching.set(false);
        draft.set(BTreeSet::new());
    };
    // This menu and a row's swap list are never open together.
    let swapping = expect_context::<Swapping>();
    Effect::new(move |_| {
        if swapping.0.with(Option::is_some) {
            close();
        }
    });
    let choices = PLEDGE
        .iter()
        .zip(NAMES)
        .map(|(&id, name)| {
            let on = move || draft.with(|d| d.contains(id));
            view! {
                <button type="button" class="act" aria-pressed=move || on().to_string()
                    disabled=move || { !on() && draft.with(|d| d.len()) >= MOST }
                    on:click=move |_| draft.update(|d| {
                        if !d.remove(id) && d.len() < MOST {
                            d.insert(id.to_string());
                        }
                    })>{name}</button>
            }
        })
        .collect_view();
    view! {
        <div class="fold" style:display=move || if open() { "" } else { "none" }><div>
        <div class="pledge" class:setup=move || unset.get() role="group" aria-label="Syndicate pledge">
            {move || unset.get().then(|| view! { <h3>"Select Faction Pledge"</h3> })}
            <p>{move || if unset.get() { "Choose up to two, then confirm." } else { "Which syndicates are you pledged to? Choose up to two, then confirm." }}</p>
            <div class="choose">
                {choices}
                <div class="decide">
                    <button type="button" class="act go" disabled=move || draft.with(BTreeSet::is_empty)
                        on:click=move |_| {
                            // Anything already ticked today counts for the new choice.
                            state.update(|s| s.pledged = draft.get_untracked());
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
                draft.set(state.with_untracked(|s| s.pledged.clone()));
                switching.set(true);
            }>{move || if unset.get() { "Select Faction Pledge" } else { "Change Pledge" }}</button>
    }
}

/// Under a pledged row: trade that one syndicate for another. The ones already pledged are greyed out.
pub fn swap_menu(state: RwSignal<State>, id: String, name: String, swapping: Swapping) -> impl IntoView {
    move || {
        swapping.0.with(|open| open.as_deref() == Some(id.as_str())).then(|| {
            let choices = PLEDGE
                .iter()
                .zip(NAMES)
                .map(|(&other, label)| {
                    let old = id.clone();
                    view! {
                        <button type="button" class="act" disabled=move || state.with(|s| s.pledged.contains(other))
                            on:click=move |_| {
                                state.update(|s| {
                                    s.pledged.remove(&old);
                                    s.pledged.insert(other.to_string());
                                });
                                swapping.0.set(None);
                            }>{label}</button>
                    }
                })
                .collect_view();
            view! {
                <div class="swap fold" role="group" aria-label=format!("Swap {name} for")><div><div class="inside">
                    <p>{format!("Swap {name} for")}</p>
                    <div class="choose">
                        {choices}
                        <button type="button" class="act go" on:click=move |_| swapping.0.set(None)>"Cancel"</button>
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
