//! What to announce, and when: a daily or weekly reset, Baro Ki'Teer's arrival, a new alert.
//! Plain Rust, unit tested. push/send.py does the same from GitHub, with the same tags, so that a device
//! that gets both shows each notice once.

use crate::alerts::Alert;
use crate::reset::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Where this device remembers what it has been told. Not part of the save, so it is never exported.
pub const TOLD_KEY: &str = "tennotracker-told";
/// A reset noticed later than this is old news.
const FRESH: i64 = MS_HOUR;
/// More new alerts than this at once are announced together.
const APART: usize = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Reset,
    Baro,
    Alerts,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Reset, Kind::Baro, Kind::Alerts];

    /// The name used in a setup code.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Reset => "reset",
            Kind::Baro => "baro",
            Kind::Alerts => "alerts",
        }
    }
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    started: bool,
    day: i64,
    week: i64,
    baro: Option<i64>,
    /// Ids of alerts announced, or already there at the first look. `None` until the feed has answered.
    alerts: Option<Vec<String>>,
}

#[derive(Debug, PartialEq)]
pub struct Notice {
    pub kind: Kind,
    pub title: String,
    pub body: String,
    /// The same thing always has the same tag.
    pub tag: String,
}

fn left(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000;
    let (d, h, m) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

/// What there is to announce at `now`, noting it in `told`. The first look only takes note, so that turning
/// notifications on does not set off a burst. `baro` is his relay and leaving time while he is in one, and
/// `seen` holds alerts the player has already looked at, ticked or hidden.
pub fn due(told: &mut Told, now: i64, baro: Option<(&str, i64)>, alerts: Option<&[Alert]>, seen: &BTreeSet<&str>) -> Vec<Notice> {
    let day = now.div_euclid(MS_DAY);
    let week = period(Reset::Weekly, now);
    let started = told.started;
    let mut out = Vec::new();
    if started && day > told.day && now.rem_euclid(MS_DAY) < FRESH {
        let (title, body) = if week > told.week {
            ("Weekly reset", "Your dailies and weeklies have reset.")
        } else {
            ("Dailies have reset", "A new day of tasks is ready.")
        };
        out.push(Notice { kind: Kind::Reset, title: title.into(), body: body.into(), tag: format!("reset:{day}") });
    }
    if let Some((relay, leaves)) = baro {
        let visit = baro_visit(now);
        if started && told.baro != Some(visit) {
            let place = if relay.is_empty() { String::new() } else { format!("At {relay}. ") };
            out.push(Notice {
                kind: Kind::Baro,
                title: "Baro Ki'Teer has arrived".into(),
                body: format!("{place}Leaves in {}.", left(leaves - now)),
                tag: format!("baro:{visit}"),
            });
        }
        told.baro = Some(visit);
    }
    if let Some(alerts) = alerts {
        if let Some(known) = &told.alerts {
            let new: Vec<&Alert> = alerts
                .iter()
                .filter(|a| a.ends > now && !known.contains(&a.id) && !seen.contains(a.id.as_str()))
                .collect();
            if new.len() > APART {
                let rewards: Vec<&str> = new.iter().map(|a| a.reward.as_str()).filter(|r| !r.is_empty()).collect();
                out.push(Notice {
                    kind: Kind::Alerts,
                    title: format!("{} new alerts", new.len()),
                    body: rewards.join(", ").chars().take(160).collect(),
                    tag: format!("alerts:{}", new[0].id),
                });
            } else {
                for a in new {
                    let end = format!("Ends in {}.", left(a.ends - now));
                    let body = if a.reward.is_empty() { end } else { format!("{}. {end}", a.reward) };
                    out.push(Notice { kind: Kind::Alerts, title: a.title.clone(), body, tag: format!("alert:{}", a.id) });
                }
            }
        }
        // Ids stay after their alert drops out of the feed, in case it comes back.
        let mut ids: Vec<String> = alerts.iter().map(|a| a.id.clone()).collect();
        let older: Vec<String> = told.alerts.take().unwrap_or_default().into_iter().filter(|id| !ids.contains(id)).collect();
        ids.extend(older);
        ids.truncate(200);
        told.alerts = Some(ids);
    }
    (told.started, told.day, told.week) = (true, day, week);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Monday 2026-12-28 00:00 UTC.
    const MONDAY: i64 = 20_815 * MS_DAY;

    fn alert(id: &str, ends: i64) -> Alert {
        Alert { id: id.into(), title: format!("Alert {id}"), reward: format!("Reward {id}"), details: String::new(), ends, gift: false }
    }

    fn tags(n: &[Notice]) -> Vec<&str> {
        n.iter().map(|n| n.tag.as_str()).collect()
    }

    #[test]
    fn the_first_look_only_takes_note() {
        let mut told = Told::default();
        let none = BTreeSet::new();
        assert!(due(&mut told, MONDAY + 1000, Some(("Larunda", MONDAY + MS_DAY)), Some(&[alert("a", MONDAY + MS_DAY)]), &none).is_empty());
        // Nothing has changed a minute later.
        assert!(due(&mut told, MONDAY + 61_000, Some(("Larunda", MONDAY + MS_DAY)), Some(&[alert("a", MONDAY + MS_DAY)]), &none).is_empty());
    }

    #[test]
    fn resets_are_told_once_and_only_while_fresh() {
        let none = BTreeSet::new();
        let mut told = Told::default();
        due(&mut told, MONDAY - 60_000, None, None, &none);
        let got = due(&mut told, MONDAY + 1000, None, None, &none);
        assert_eq!((got[0].title.as_str(), tags(&got)), ("Weekly reset", vec!["reset:20815"]));
        assert!(due(&mut told, MONDAY + 2000, None, None, &none).is_empty());
        let got = due(&mut told, MONDAY + MS_DAY + 60_000, None, None, &none);
        assert_eq!(got[0].title, "Dailies have reset");
        // Opened again hours after the next one: too late to be worth saying, and not said later either.
        assert!(due(&mut told, MONDAY + 2 * MS_DAY + 2 * MS_HOUR, None, None, &none).is_empty());
        assert!(due(&mut told, MONDAY + 2 * MS_DAY + 3 * MS_HOUR, None, None, &none).is_empty());
    }

    #[test]
    fn baro_is_told_once_a_visit() {
        let none = BTreeSet::new();
        let mut told = Told::default();
        // Before he comes, then twice while he is here, then the visit after.
        let friday = MONDAY + 11 * MS_DAY + 14 * MS_HOUR;
        assert!(due(&mut told, friday - MS_HOUR, None, None, &none).is_empty());
        let got = due(&mut told, friday + 1000, Some(("Kronia Relay", friday + 2 * MS_DAY)), None, &none);
        let visit = baro_visit(friday);
        assert_eq!(tags(&got), [format!("baro:{visit}")]);
        assert_eq!(got[0].body, "At Kronia Relay. Leaves in 1d 23h.");
        assert!(due(&mut told, friday + MS_DAY, Some(("Kronia Relay", friday + 2 * MS_DAY)), None, &none).is_empty());
        let next = friday + 14 * MS_DAY;
        assert_eq!(tags(&due(&mut told, next + 1000, Some(("", next + 2 * MS_DAY)), None, &none)), [format!("baro:{}", visit + 1)]);
    }

    #[test]
    fn new_alerts_are_told_and_many_together() {
        let end = MONDAY + 2 * MS_DAY;
        let none = BTreeSet::new();
        let mut told = Told::default();
        let now = MONDAY + 5 * MS_HOUR;
        // The feed has not answered yet, and its first answer is only noted.
        assert!(due(&mut told, now, None, None, &none).is_empty());
        assert!(due(&mut told, now, None, Some(&[alert("a", end)]), &none).is_empty());
        let got = due(&mut told, now, None, Some(&[alert("a", end), alert("b", end)]), &none);
        assert_eq!(tags(&got), ["alert:b"]);
        assert_eq!(got[0].body, "Reward b. Ends in 1d 19h.");
        // Gone and back again is not new, and nor is one that was seen on the Alerts page or has ended.
        due(&mut told, now, None, Some(&[]), &none);
        let seen = BTreeSet::from(["c"]);
        assert!(due(&mut told, now, None, Some(&[alert("b", end), alert("c", end), alert("d", now)]), &seen).is_empty());
        let many: Vec<Alert> = ["e", "f", "g", "h"].iter().map(|id| alert(id, end)).collect();
        let got = due(&mut told, now, None, Some(&many), &none);
        assert_eq!((got.len(), got[0].title.as_str(), got[0].tag.as_str()), (1, "4 new alerts", "alerts:e"));
    }
}
