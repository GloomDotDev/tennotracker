//! The built-in task list. To change it, edit the tables below.
//! Within each group, tasks you unlock later come lower, with related ones kept together. Each row is (id, name). Ids are what progress is saved under, so keep them stable.

use crate::reset::Reset;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Daily,
    Weekly,
    Other,
}

pub struct Group {
    pub tab: Tab,
    pub title: &'static str,
    pub reset: Reset,
    pub tasks: &'static [(&'static str, &'static str)],
}

/// The six syndicates a player can pledge to (and spending their standing), listed apart within Daily Standing.
pub const PLEDGE: [&str; 7] = ["st-meridian", "st-hexis", "st-suda", "st-perrin", "st-veil", "st-loka", "st-spend"];

pub const GROUPS: &[Group] = &[
    Group {
        tab: Tab::Daily,
        title: "General",
        reset: Reset::Daily,
        tasks: &[
            ("login", "Daily Tribute"),
            ("first-win", "Daily Mission Completion"),
            ("foundry", "Daily Crafting"),
            ("nw-daily", "Nightwave Daily Act"),
            ("focus", "Daily Focus Cap"),
            ("incursions", "Steel Path Incursions"),
            ("tau-incursions", "Tau Steel Path Incursions"),
            ("kim", "KIM Chats and Gifts"),
        ],
    },
    Group {
        tab: Tab::Daily,
        title: "Sorties and Alerts",
        reset: Reset::Sortie,
        tasks: &[
            ("syn-alerts", "Syndicate Alerts"),
            ("sortie", "Sortie"),
        ],
    },
    Group {
        tab: Tab::Daily,
        title: "Daily Standing",
        reset: Reset::Daily,
        tasks: &[
            ("st-meridian", "Steel Meridian"),
            ("st-hexis", "Arbiters of Hexis"),
            ("st-suda", "Cephalon Suda"),
            ("st-perrin", "The Perrin Sequence"),
            ("st-veil", "Red Veil"),
            ("st-loka", "New Loka"),
            ("st-spend", "Spend Maxed Standing"),
            ("st-ostron", "Ostron"),
            ("st-simaris", "Cephalon Simaris"),
            ("st-solaris", "Solaris United"),
            ("st-ventkids", "Ventkids"),
            ("st-quills", "The Quills"),
            ("st-voxsolaris", "Vox Solaris"),
            ("st-entrati", "Entrati"),
            ("st-necraloid", "Necraloid"),
            ("st-holdfasts", "The Holdfasts"),
            ("st-cavia", "Cavia"),
            ("st-hex", "The Hex"),
            ("st-fornax", "Fornax Alliance"),
            ("st-glaive", "The Cleaving Glaive"),
        ],
    },
    Group {
        tab: Tab::Daily,
        title: "Daily Vendors",
        reset: Reset::Daily,
        tasks: &[
            ("v-ticker", "Ticker: Crew for Hire"),
            ("v-grandmother", "Grandmother: Mend the Family"),
            ("v-grandmother-tokens", "Grandmother: Family Tokens"),
            ("v-acrithis-d", "Acrithis: Daily Offer"),
            ("v-yonta", "Yonta: Voidplumes"),
            ("v-loid", "Loid: Voca"),
            ("v-marie", "Marie: Offerings"),
            ("v-lyon", "Lyon: Furniture"),
        ],
    },
    Group {
        tab: Tab::Weekly,
        title: "Weekly Missions",
        reset: Reset::Weekly,
        tasks: &[
            ("nw-weekly", "Nightwave Weekly Acts"),
            ("maroo", "Ayatan Treasure Hunt"),
            ("clem", "Help Clem"),
            ("clan", "Clan Weekly Initiative"),
            ("circuit", "The Circuit: Warframe Track"),
            ("circuit-sp", "The Circuit: Steel Path Track"),
            ("helminth", "Helminth Invigoration"),
            ("archon", "Archon Hunt"),
            ("kahl", "Kahl's Garrison: Break Narmer"),
            ("netracells", "Netracells"),
            ("eda-elite", "Elite Deep Archimedea"),
            ("eda", "Deep Archimedea"),
            ("eta-elite", "Elite Temporal Archimedea"),
            ("eta", "Temporal Archimedea"),
            ("descendia", "The Descendia"),
            ("descendia-sp", "The Descendia: Steel Path"),
            ("cryobells", "Collect 3 Cryobells"),
            ("icebind", "The Icebind"),
            ("calendar", "1999 Calendar"),
            ("eximus", "Oops! All Eximus!"),
        ],
    },
    Group {
        tab: Tab::Weekly,
        title: "Weekly Vendors",
        reset: Reset::Weekly,
        tasks: &[
            ("v-nightwave", "Nightwave Cred Offerings"),
            ("v-palladino", "Palladino: Weekly Stock"),
            ("v-acrithis-w", "Acrithis: Weekly Wares"),
            ("v-teshin", "Teshin: Steel Path Honors"),
            ("v-cavalero", "Cavalero: Incarnon Market"),
            ("v-bird3", "Bird 3: Archon Shard"),
            ("v-kaya", "Kaya: Weekly Arcane"),
            ("v-catulast", "Catulast: Aya Bundles"),
            ("v-natahgasa", "Natahgasa: Weekly Resources"),
        ],
    },
    Group {
        tab: Tab::Weekly,
        title: "Weekly Kuva Trades",
        reset: Reset::Weekly,
        tasks: &[
            ("k-palladino", "Palladino Kuva"),
            ("k-zorba", "Zorba Kuva"),
            ("k-acrithis", "Acrithis Kuva"),
            ("k-teshin", "Teshin Kuva"),
            ("k-nightcap", "Nightcap Kuva"),
            ("k-yonta", "Yonta Kuva"),
            ("k-melica", "Melica Kuva"),
            ("k-flare", "Flare Kuva"),
            ("k-hunhow", "Hunhow Kuva"),
            ("k-natahgasa", "Natahgasa Kuva"),
        ],
    },
    Group {
        tab: Tab::Other,
        title: "Check Baro Ki'Teer's Stock",
        reset: Reset::Baro,
        tasks: &[
            ("v-baro", "Check Baro Ki'Teer's Stock"),
        ],
    },
    Group {
        tab: Tab::Other,
        title: ROTATING,
        reset: Reset::Daily,
        tasks: &[
            ("v-tenet", "Ergo Glast: Tenet Weapons"),
            ("v-coda", "Eleanor: Coda Weapons"),
        ],
    },
];

/// Its tasks each run on their own clock, so the list has no countdown of its own.
pub const ROTATING: &str = "Weapon Shops";

/// Tasks that run on a different clock from the rest of their group.
pub fn reset_of(id: &str, group: Reset) -> Reset {
    match id {
        "sortie" | "syn-alerts" => Reset::Sortie,
        "v-grandmother-tokens" | "v-yonta" | "v-loid" => Reset::EightHour,
        "v-tenet" => Reset::Tenet,
        "v-coda" => Reset::Coda,
        _ => group,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = GROUPS.iter().flat_map(|g| g.tasks.iter().map(|t| t.0)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
