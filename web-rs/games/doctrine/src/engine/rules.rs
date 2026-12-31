use serde::{Deserialize, Serialize};

use super::tables::*;
use kit::data::{List, Map, Text};

pub static FACTS: Facts = kit::table!("facts");
pub static ICONS: Icons = kit::table!("icons");

/// `getRank`: the highest rank the XP reaches.
pub fn rank(xp: i64) -> &'static Rank {
    let ranks = FACTS.ranks.0;
    ranks.iter().rev().find(|rank| xp >= rank.min_xp).unwrap_or(&ranks[0])
}

/// The rank after that one, and how far the bar is, from 0 to 1 (`xp-bar.tsx`).
pub fn progress(xp: i64) -> (Option<&'static Rank>, f64) {
    let ranks = FACTS.ranks.0;
    let here = rank(xp);
    let next = ranks.iter().position(|r| r.name == here.name).and_then(|at| ranks.get(at + 1));
    let done = next.map_or(100.0, |next| (xp - here.min_xp) as f64 / (next.min_xp - here.min_xp) as f64 * 100.0);
    (next, done.min(100.0) / 100.0)
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Reactions {
    pub fire: i64,
    pub based: i64,
    pub mid: i64,
    pub cringe: i64,
    pub trash: i64,
    pub tung: i64,
}

impl Reactions {
    /// `aggregateReactions`: one for each name it knows.
    pub fn of<'a>(names: impl Iterator<Item = &'a str>) -> Self {
        let mut all = Self::default();
        for name in names {
            match name.to_ascii_lowercase().as_str() {
                "fire" => all.fire += 1,
                "based" => all.based += 1,
                "mid" => all.mid += 1,
                "cringe" => all.cringe += 1,
                "trash" => all.trash += 1,
                "tung" => all.tung += 1,
                _ => {}
            }
        }
        all
    }

    /// `calculateDivisiveness`, 0 to 100.
    pub fn divisiveness(&self) -> i64 {
        let total = self.fire + self.based + self.mid + self.cringe + self.trash + self.tung;
        if total < FACTS.divisive.min_reactions {
            return 0;
        }
        let positive = (self.fire + self.based) as f64;
        let negative = (self.cringe + self.trash) as f64;
        let sides = if positive + negative == 0.0 { 1.0 } else { positive + negative };
        let polarization = 1.0 - (positive - negative).abs() / sides;
        let chaos = self.tung as f64 / total as f64;
        let engagement = 1.0 - self.mid as f64 / total as f64;
        i64::from(kit::js::round((polarization * 0.5 + chaos * 0.3 + engagement * 0.2) * 100.0))
    }
}

/// The badge's colour (`useDoctrineDivisiveness`).
pub fn divisive_color(di: i64) -> &'static str {
    if di >= FACTS.divisive.boost {
        "var(--color-reaction-fire, #F97316)"
    } else if di >= 50 {
        "var(--color-warning, #EAB308)"
    } else if di >= FACTS.divisive.suppress {
        "var(--color-text-secondary, #A1A1AA)"
    } else {
        "var(--color-text-muted, #52525B)"
    }
}

/// `labelKeyFor`: anything unknown is "Other".
pub fn label_key(action: &str) -> &'static str {
    FACTS.labels.0.iter().find(|(had, _)| had.0 == action).map_or("action-other", |(_, key)| key.0)
}

/// `useDoctrineCountdown`: hours, minutes and seconds left, or None when the time has come.
pub fn countdown(target: f64, now: f64) -> Option<(i64, i64, i64)> {
    let left = target - now;
    if left <= 0.0 || !left.is_finite() {
        return None;
    }
    let total = (left / 1000.0).floor() as i64;
    Some((total / 3600, total % 3600 / 60, total % 60))
}

fn two(n: i64) -> String {
    let text = n.to_string();
    if text.len() < 2 { ["0", &text].concat() } else { text }
}

/// As the countdown is written: hours only when there are some.
pub fn clock((hours, minutes, seconds): (i64, i64, i64)) -> String {
    let rest = [two(minutes), two(seconds)].join(":");
    if hours > 0 { [two(hours), rest].join(":") } else { rest }
}

/// `n.toFixed(1)` for a number that is not negative: the nearest tenth of the exact value, a half going up.
pub fn fixed1(x: f64) -> String {
    let bits = x.max(0.0).to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1 << 52) - 1);
    let mantissa = u128::from(if exponent == 0 { fraction } else { fraction | (1 << 52) });
    let shift = 1075 - exponent.max(1);
    let tenths = if shift <= 0 {
        (mantissa << (-shift).min(60)) * 10
    } else if shift >= 120 {
        0
    } else {
        let ten = mantissa * 10;
        let rest = ten & ((1u128 << shift) - 1);
        (ten >> shift) + u128::from(rest >= 1u128 << (shift - 1))
    };
    let tenths = tenths as u64;
    [(tenths / 10).to_string(), (tenths % 10).to_string()].join(".")
}

// ── Days ────────────────────────────────────────────────────────────────────────────────────────────────────────────

/// Days since 1970 of a date (Howard Hinnant's `days_from_civil`).
pub fn days_of(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The date of such a day.
pub fn date_of(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    (era * 400 + year + i64::from(month <= 2), month, day)
}

/// `YYYY-MM-DD`.
pub fn day_key(days: i64) -> String {
    let (year, month, day) = date_of(days);
    [year.to_string(), two(month), two(day)].join("-")
}

/// The UTC day a moment is in: `new Date(ms).toISOString().slice(0, 10)`.
pub fn utc_day(ms: f64) -> String {
    day_key((ms / 86_400_000.0).floor() as i64)
}

/// Milliseconds since 1970 of an ISO instant as the server writes it. None for anything else.
pub fn instant(iso: &str) -> Option<f64> {
    let number = |from: usize, to: usize| iso.get(from..to)?.parse::<i64>().ok();
    let day = days_of(number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let seconds =
        if iso.len() > 10 { number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19).unwrap_or(0) } else { 0 };
    let millis = if iso.as_bytes().get(19) == Some(&b'.') { number(20, 23).unwrap_or(0) } else { 0 };
    Some(((day * 86_400 + seconds) * 1000 + millis) as f64)
}

/// A square of the profile's heatmap.
#[derive(Debug, PartialEq, Serialize)]
pub struct Cell {
    pub date: String,
    pub count: i64,
    /// 0 for none, then 1 to 4 by its share of the busiest day.
    pub level: u8,
}

/// The `weeks * 7` days that end `today`, oldest first, with what was done on each (`activity-heatmap.tsx`).
pub fn heatmap(count: impl Fn(&str) -> i64, today: i64, weeks: i64) -> Vec<Cell> {
    let mut cells: Vec<Cell> = (0..weeks * 7)
        .rev()
        .map(|back| {
            let date = day_key(today - back);
            Cell { count: count(&date), date, level: 0 }
        })
        .collect();
    let most = cells.iter().map(|cell| cell.count).max().unwrap_or(0).max(1) as f64;
    for cell in &mut cells {
        let share = cell.count as f64 / most;
        cell.level = match cell.count {
            0 => 0,
            _ if share > 0.75 => 4,
            _ if share > 0.5 => 3,
            _ if share > 0.25 => 2,
            _ => 1,
        };
    }
    cells
}

/// What "Share Result" puts on the clipboard (`result-card.tsx`).
pub fn share_text(mode: &str, correct: bool, score: i64, time_ms: f64, difficulty: usize, date: &str) -> String {
    let mark = if correct { "✅" } else { "❌" };
    let time = fixed1(time_ms / 1000.0);
    let stars = "★".repeat(difficulty);
    [
        "RMH Strategies — ",
        &mode.to_ascii_uppercase(),
        "\n",
        mark,
        " Score: ",
        &score.to_string(),
        " | Time: ",
        &time,
        "s | Difficulty: ",
        &stars,
        "\n",
        date,
        "\nrmhstudios.com/strategies/puzzles",
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenths_are_script_s() {
        let said = [1.25, 1.35, 1.45, 0.05, 2.0, 1234.55, 0.0].map(fixed1);
        assert_eq!(said, ["1.3", "1.4", "1.4", "0.1", "2.0", "1234.5", "0.0"]);
    }

    #[test]
    fn days_go_there_and_back() {
        for days in [-1, 0, 365, 19_723, 20_817, 60_000] {
            let (y, m, d) = date_of(days);
            assert_eq!(days_of(y, m, d), days);
        }
        assert_eq!(utc_day(instant("2026-12-30T23:59:59.999Z").unwrap_or(0.0)), "2026-12-30");
    }
}
