//! Reset clocks. All times are Unix milliseconds (UTC). Plain Rust, unit tested natively.

pub const MS_HOUR: i64 = 3_600_000;
pub const MS_DAY: i64 = 24 * MS_HOUR;

/// Baro Ki'Teer's arrival on Friday 2026-12-25, as a day number since 1970-01-01.
const BARO_ANCHOR_DAY: i64 = 20_812;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reset {
    /// Every day at 00:00 UTC.
    Daily,
    /// Every day at noon US Eastern (16:00 UTC in daylight time, 17:00 otherwise).
    Sortie,
    /// 04:00, 12:00 and 20:00 UTC (Grandmother, Yonta and Loid restocks).
    EightHour,
    /// Monday 00:00 UTC.
    Weekly,
    /// Every second Friday at 09:00 US Eastern; Baro stays 48 hours.
    Baro,
    /// Every 4 days at 00:00 UTC (Ergo Glast's Tenet weapons).
    Tenet,
    /// Every 4 days at 00:00 UTC, two days apart from Tenet (Eleanor's Coda weapons).
    Coda,
}

/// Days since 1970-01-01 for a calendar date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn year_of(day: i64) -> i64 {
    let mut y = 1970 + day.div_euclid(366);
    while days_from_civil(y + 1, 1, 1) <= day {
        y += 1;
    }
    y
}

/// Day number of the `n`th Sunday of a month.
fn nth_sunday(y: i64, m: i64, n: i64) -> i64 {
    let first = days_from_civil(y, m, 1);
    // Day 0 was a Thursday, so (day + 4) % 7 == 0 means Sunday.
    first + (7 - (first + 4).rem_euclid(7)) % 7 + 7 * (n - 1)
}

/// UTC timestamp of `hour`:00 US Eastern on `day` (only valid for hours after the 2 a.m. switch).
fn eastern(day: i64, hour: i64) -> i64 {
    let y = year_of(day);
    let dst = day >= nth_sunday(y, 3, 2) && day < nth_sunday(y, 11, 1);
    day * MS_DAY + (hour + if dst { 4 } else { 5 }) * MS_HOUR
}

/// Start of period number `id`.
fn start(r: Reset, id: i64) -> i64 {
    match r {
        Reset::Daily => id * MS_DAY,
        Reset::Sortie => eastern(id, 12),
        Reset::EightHour => (8 * id + 4) * MS_HOUR,
        // Day 4 (1970-01-05) was a Monday.
        Reset::Weekly => (7 * id + 4) * MS_DAY,
        Reset::Baro => eastern(BARO_ANCHOR_DAY + 14 * id, 9),
        Reset::Tenet => 4 * id * MS_DAY,
        Reset::Coda => (4 * id + 1) * MS_DAY,
    }
}

/// Number of the reset period containing `now`.
pub fn period(r: Reset, now: i64) -> i64 {
    let day = now.div_euclid(MS_DAY);
    let mut id = match r {
        Reset::Daily | Reset::Sortie => day,
        Reset::EightHour => (now.div_euclid(MS_HOUR) - 4).div_euclid(8),
        Reset::Weekly => (day - 4).div_euclid(7),
        Reset::Baro => (day - BARO_ANCHOR_DAY).div_euclid(14),
        Reset::Tenet => day.div_euclid(4),
        Reset::Coda => (day - 1).div_euclid(4),
    };
    while start(r, id) > now {
        id -= 1;
    }
    while start(r, id + 1) <= now {
        id += 1;
    }
    id
}

pub fn next_reset(r: Reset, now: i64) -> i64 {
    start(r, period(r, now) + 1)
}

/// Which of Baro's visits `now` belongs to, counting each as the fortnight around it, so that an arrival
/// shifted by a few days keeps its number.
pub fn baro_visit(now: i64) -> i64 {
    (now.div_euclid(MS_DAY) - BARO_ANCHOR_DAY + 7).div_euclid(14)
}

/// If Baro is in a relay at `now`, the time he leaves.
pub fn baro_leaves(now: i64) -> Option<i64> {
    let leaves = start(Reset::Baro, period(Reset::Baro, now)) + 2 * MS_DAY;
    (now < leaves).then_some(leaves)
}

pub fn countdown(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    let (d, h, m, s) = (s / 86_400, s / 3600 % 24, s / 60 % 60, s % 60);
    if d > 0 {
        format!("{d}d {h:02}h {m:02}m")
    } else {
        format!("{h:02}h {m:02}m {s:02}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i64, m: i64, d: i64, h: i64) -> i64 {
        days_from_civil(y, m, d) * MS_DAY + h * MS_HOUR
    }

    #[test]
    fn daily_and_weekly() {
        let wed = at(2026, 12, 23, 12);
        assert_eq!(next_reset(Reset::Daily, wed), at(2026, 12, 24, 0));
        assert_eq!(next_reset(Reset::Weekly, wed), at(2026, 12, 28, 0));
        assert_eq!(next_reset(Reset::Weekly, at(2026, 12, 28, 0)), at(2027, 1, 4, 0));
    }

    #[test]
    fn sortie_follows_daylight_time() {
        assert_eq!(next_reset(Reset::Sortie, at(2026, 12, 23, 12)), at(2026, 12, 23, 17));
        assert_eq!(next_reset(Reset::Sortie, at(2026, 7, 1, 12)), at(2026, 7, 1, 16));
        // US daylight time: 2027-03-14 to 2027-11-07.
        assert_eq!(next_reset(Reset::Sortie, at(2027, 3, 13, 18)), at(2027, 3, 14, 16));
        assert_eq!(next_reset(Reset::Sortie, at(2027, 11, 6, 17)), at(2027, 11, 7, 17));
    }

    #[test]
    fn eight_hour_restocks() {
        assert_eq!(next_reset(Reset::EightHour, at(2026, 12, 23, 13)), at(2026, 12, 23, 20));
        assert_eq!(next_reset(Reset::EightHour, at(2026, 12, 23, 2)), at(2026, 12, 23, 4));
        assert_eq!(next_reset(Reset::EightHour, at(2026, 12, 23, 20)), at(2026, 12, 24, 4));
    }

    #[test]
    fn baro_visits() {
        assert_eq!(BARO_ANCHOR_DAY, days_from_civil(2026, 12, 25));
        assert_eq!(next_reset(Reset::Baro, at(2026, 12, 23, 0)), at(2026, 12, 25, 14));
        assert_eq!(baro_leaves(at(2026, 12, 26, 0)), Some(at(2026, 12, 27, 14)));
        assert_eq!(baro_leaves(at(2026, 12, 28, 0)), None);
        assert_eq!(next_reset(Reset::Baro, at(2026, 12, 26, 0)), at(2027, 1, 8, 14));
    }

    #[test]
    fn countdown_format() {
        assert_eq!(countdown(3 * MS_DAY + 4 * MS_HOUR + 720_000), "3d 04h 12m");
        assert_eq!(countdown(-1), "00h 00m 00s");
    }

    #[test]
    fn weapon_shops_rotate_every_four_days() {
        let now = at(2026, 12, 24, 12);
        assert_eq!(next_reset(Reset::Tenet, now), at(2026, 12, 25, 0));
        assert_eq!(next_reset(Reset::Coda, now), at(2026, 12, 26, 0));
        assert_eq!(next_reset(Reset::Coda, at(2026, 12, 26, 0)), at(2026, 12, 30, 0));
    }
}
