//! Alerts from the live feed (Gift of the Lotus and the like). Parsing and wording only.

use serde::Deserialize;

/// The game runs a handful at once. Far more than this means a broken feed, which must not stall the page.
pub const MOST: usize = 50;

/// How long "Check Now" stays off after being pressed.
pub const COOLDOWN: i64 = 30_000;

/// Whole seconds until it can be pressed again. A time in the future (a changed clock) is ignored.
pub fn wait_left(pressed: i64, now: i64) -> i64 {
    // The page's clock ticks once a second, so it can sit slightly behind the press.
    let since = now - pressed;
    if !(-1000..COOLDOWN).contains(&since) {
        return 0;
    }
    (COOLDOWN - since.max(0) + 999) / 1000
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Counted {
    count: u32,
    #[serde(rename = "type")]
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Reward {
    items: Vec<String>,
    counted_items: Vec<Counted>,
    credits: u32,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Mission {
    description: String,
    node: String,
    #[serde(rename = "type")]
    kind: String,
    faction: String,
    reward: Option<Reward>,
    min_enemy_level: u32,
    max_enemy_level: u32,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Raw {
    id: String,
    expiry: String,
    tag: String,
    mission: Mission,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    pub id: String,
    pub title: String,
    pub reward: String,
    /// Node, mission type, faction and enemy levels, whichever the feed gives.
    pub details: String,
    pub ends: i64,
    pub gift: bool,
}

/// Reads the feed. An entry that cannot be read is left out; `None` means the whole answer is unusable.
/// `millis` turns the feed's timestamps into Unix milliseconds.
pub fn parse(json: &str, millis: impl Fn(&str) -> i64) -> Option<Vec<Alert>> {
    let list: Vec<serde_json::Value> = serde_json::from_str(json).ok()?;
    let mut out: Vec<Alert> = list
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Raw>(v).ok())
        .filter(|a| !a.id.is_empty())
        .map(|a| {
            let m = a.mission;
            let r = m.reward.unwrap_or_default();
            let mut parts = r.items;
            parts.extend(r.counted_items.into_iter().map(|c| match c.count {
                0 | 1 => c.name,
                n => format!("{n}× {}", c.name),
            }));
            if r.credits > 0 {
                parts.push(format!("{} credits", r.credits));
            }
            let gift = [&m.description, &a.tag].iter().any(|t| {
                let t = t.to_lowercase();
                t.contains("gift") && t.contains("lotus")
            });
            let title = [m.description, a.tag].into_iter().find(|t| !t.is_empty()).unwrap_or_else(|| "Alert".into());
            let mut details: Vec<String> = [m.node, m.kind, m.faction].into_iter().filter(|t| !t.is_empty()).collect();
            if m.max_enemy_level > 0 {
                details.push(format!("Level {}–{}", m.min_enemy_level, m.max_enemy_level));
            }
            Alert { id: a.id, title, reward: parts.join(", "), details: details.join(", "), ends: millis(&a.expiry), gift }
        })
        .collect();
    // Gifts first, then whatever runs out soonest.
    out.sort_by_key(|a| (!a.gift, a.ends));
    out.truncate(MOST);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_now_cools_down_for_thirty_seconds() {
        assert_eq!(wait_left(0, 1_000_000), 0);
        assert_eq!(wait_left(1_000_000, 1_000_000), 30);
        assert_eq!(wait_left(1_000_000, 999_400), 30);
        assert_eq!(wait_left(1_000_000, 1_029_001), 1);
        assert_eq!(wait_left(1_000_000, 1_030_000), 0);
        assert_eq!(wait_left(9_000_000, 1_000_000), 0);
    }

    #[test]
    fn a_flood_of_alerts_is_cut_short() {
        let json = format!("[{}]", (0..20_000).map(|i| format!(r#"{{"id":"{i}","expiry":"{i}"}}"#)).collect::<Vec<_>>().join(","));
        let got = parse(&json, |s| s.parse().unwrap()).unwrap();
        assert_eq!((got.len(), got[0].id.as_str()), (MOST, "0"));
    }

    #[test]
    fn reads_the_feed_with_gifts_first() {
        let json = r#"[
          {"id":"a","expiry":"5","mission":{"description":"Plain","node":"Hydron (Sedna)","reward":{"credits":8000}}},
          {"id":"b","expiry":"9","mission":{"description":"Gift From The Lotus","type":"Survival","faction":"Grineer",
            "minEnemyLevel":10,"maxEnemyLevel":20,"reward":{"items":["Forma"],"countedItems":[{"count":3,"type":"Nitain"}]}}},
          {"nonsense":true}, 7
        ]"#;
        let got = parse(json, |s| s.parse().unwrap()).unwrap();
        assert_eq!(got.len(), 2);
        assert!(got[0].gift && got[0].reward == "Forma, 3× Nitain");
        assert_eq!(got[0].details, "Survival, Grineer, Level 10–20");
        assert_eq!((got[1].reward.as_str(), got[1].ends), ("8000 credits", 5));
        assert_eq!(parse("not json", |_| 0), None);
    }
}
