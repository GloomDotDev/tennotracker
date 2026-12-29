//! Consistency figures from the daily history. Plain Rust, unit tested.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One UTC day or one week: the tasks ticked, and the ones that were on the list.
/// Ids, not counts, so that hiding a task also takes it out of past days.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub done: BTreeSet<String>,
    pub shown: BTreeSet<String>,
}

impl Day {
    fn active(&self, hidden: &BTreeSet<String>) -> bool {
        self.done.iter().any(|id| !hidden.contains(id))
    }

    /// Share done, or `None` when every task of that day is now hidden.
    pub fn rate(&self, hidden: &BTreeSet<String>) -> Option<f64> {
        let counted = || self.shown.iter().filter(|id| !hidden.contains(*id));
        let total = counted().count();
        (total > 0).then(|| counted().filter(|id| self.done.contains(*id)).count() as f64 / total as f64)
    }
}

/// `done` out of `total` as a whole percentage, rounded to the nearest. Nothing out of nothing is 0.
pub fn percent(done: usize, total: usize) -> usize {
    (done * 200 + total) / (total * 2).max(1)
}

/// Mean share done, in percent, over up to `window` earlier periods (days or weeks) since tracking
/// began. A task only counts in the periods where it was on the list, so bringing a hidden task
/// back does not mark it as missed for the time it was away.
pub fn average(history: &BTreeMap<i64, Day>, hidden: &BTreeSet<String>, now: i64, window: i64) -> Option<u32> {
    let first = *history.keys().next()?;
    // The current period is still in progress, so it only counts when there is nothing else.
    let start = first.max(now - window).min(now);
    let end = if start < now { now - 1 } else { now };
    // A period that was never opened counts as zero.
    let rates: Vec<f64> = (start..=end)
        .filter_map(|p| history.get(&p).map_or(Some(0.0), |x| x.rate(hidden)))
        .collect();
    (!rates.is_empty()).then(|| (rates.iter().sum::<f64>() * 100.0 / rates.len() as f64).round() as u32)
}

pub struct Summary {
    /// Days in a row with at least one daily ticked (today may still be empty).
    pub streak: usize,
    /// Days out of the last seven with at least one daily ticked.
    pub active: usize,
    /// Mean share of dailies done, in percent, over up to 30 earlier days since tracking began.
    pub average: Option<u32>,
}

pub fn summary(history: &BTreeMap<i64, Day>, hidden: &BTreeSet<String>, today: i64) -> Summary {
    let active_on = |d: i64| history.get(&d).is_some_and(|x| x.active(hidden));
    let mut day = if active_on(today) { today } else { today - 1 };
    let mut streak = 0;
    while active_on(day) {
        streak += 1;
        day -= 1;
    }
    let active = (today - 6..=today).filter(|&d| active_on(d)).count();
    let average = average(history, hidden, today, 30);
    Summary { streak, active, average }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(r: std::ops::Range<usize>) -> BTreeSet<String> {
        r.map(|i| i.to_string()).collect()
    }

    fn day(done: usize, total: usize) -> Day {
        Day { done: ids(0..done), shown: ids(0..total) }
    }

    #[test]
    fn streak_and_average() {
        let h = BTreeMap::from([(7, day(4, 4)), (9, day(2, 4)), (10, day(1, 4)), (11, day(0, 4))]);
        let s = summary(&h, &BTreeSet::new(), 11);
        assert_eq!((s.streak, s.active), (2, 3));
        // Days 7 to 10, with the missed day 8 counted as zero: (100 + 0 + 50 + 25) / 4.
        assert_eq!(s.average, Some(44));
    }

    #[test]
    fn hidden_tasks_do_not_count() {
        let h = BTreeMap::from([(9, day(1, 4)), (10, day(2, 4))]);
        // Task 0 was the only tick on day 9, so hiding it breaks that day's streak.
        let s = summary(&h, &ids(0..1), 11);
        assert_eq!((s.streak, s.active), (1, 1));
        // Day 9: 0 of 3. Day 10: 1 of 3.
        assert_eq!(s.average, Some(17));
        assert_eq!(summary(&h, &ids(0..4), 11).average, None);
    }

    #[test]
    fn a_task_brought_back_is_not_missed_for_the_time_it_was_away() {
        // Task 3 was on the list for week 1, then hidden for weeks 2 and 3, and is now back.
        let h = BTreeMap::from([(1, day(4, 4)), (2, day(3, 3)), (3, day(3, 3))]);
        assert_eq!(average(&h, &BTreeSet::new(), 4, 8), Some(100));
    }

    #[test]
    fn percentages_round_to_the_nearest() {
        assert_eq!((percent(0, 0), percent(1, 3), percent(2, 3), percent(1, 200), percent(5, 5)), (0, 33, 67, 1, 100));
    }

    #[test]
    fn empty_and_first_day() {
        let none = BTreeSet::new();
        assert_eq!(summary(&BTreeMap::new(), &none, 5).average, None);
        assert_eq!(summary(&BTreeMap::from([(5, day(1, 2))]), &none, 5).average, Some(50));
    }
}
