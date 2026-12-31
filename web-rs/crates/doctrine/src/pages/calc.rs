//! What the React pages compute for display (`engine/{constants,reputation,divisiveness}.ts`). Nothing here is kept
//! or decides anything: scores, XP and clearance are the server's.

pub struct Rank {
    pub name: &'static str,
    pub min_xp: i64,
    pub badge: &'static str,
}

pub const RANKS: [Rank; 7] = [
    Rank { name: "Recruit", min_xp: 0, badge: "\u{1f518}" },
    Rank { name: "Analyst", min_xp: 100, badge: "\u{1f4ca}" },
    Rank { name: "Field Agent", min_xp: 500, badge: "\u{1f575}\u{fe0f}" },
    Rank { name: "Case Officer", min_xp: 1500, badge: "\u{1f4c1}" },
    Rank { name: "Station Chief", min_xp: 5000, badge: "\u{1f3db}\u{fe0f}" },
    Rank { name: "Director", min_xp: 15000, badge: "\u{2b50}" },
    Rank { name: "Shadow Ops", min_xp: 50000, badge: "\u{1f311}" },
];

fn rank_index(xp: i64) -> usize {
    RANKS.iter().rposition(|rank| xp >= rank.min_xp).unwrap_or(0)
}

pub fn rank(xp: i64) -> &'static Rank {
    &RANKS[rank_index(xp)]
}

/// The rank after this one, and how much of the way to it `xp` is (0 to 1).
pub fn progress(xp: i64) -> (Option<&'static Rank>, f64) {
    let at = rank_index(xp);
    match RANKS.get(at + 1) {
        Some(next) => {
            let from = RANKS[at].min_xp;
            (Some(next), ((xp - from) as f64 / (next.min_xp - from) as f64).min(1.0))
        }
        None => (None, 1.0),
    }
}

/// The reactions in the order they are offered: fire, based, mid, cringe, trash, tung.
pub type Reactions = [u32; 6];

pub const REACTION_KEYS: [&str; 6] = ["fire", "based", "mid", "cringe", "trash", "tung"];

/// `aggregateReactions`.
pub fn aggregate<'a>(given: impl IntoIterator<Item = &'a str>) -> Reactions {
    let mut counts = [0; 6];
    for reaction in given {
        if let Some(at) = REACTION_KEYS.iter().position(|key| reaction.eq_ignore_ascii_case(key)) {
            counts[at] += 1;
        }
    }
    counts
}

/// `calculateDivisiveness`.
pub fn divisiveness(counts: Reactions) -> u32 {
    let total: u32 = counts.iter().sum();
    if total < 10 {
        return 0;
    }
    let [fire, based, mid, cringe, trash, tung] = counts.map(f64::from);
    let (positive, negative) = (fire + based, cringe + trash);
    let sides = if positive + negative > 0.0 { positive + negative } else { 1.0 };
    let polarization = 1.0 - (positive - negative).abs() / sides;
    let total = f64::from(total);
    let chaos = tung / total;
    let engagement = 1.0 - mid / total;
    ((polarization * 0.5 + chaos * 0.3 + engagement * 0.2) * 100.0).round() as u32
}

/// `1,234,567`, as `Intl` writes it in English. The browser writes it again in the reader's language.
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_and_progress() {
        assert_eq!(rank(0).name, "Recruit");
        assert_eq!(rank(99).name, "Recruit");
        assert_eq!(rank(100).name, "Analyst");
        assert_eq!(rank(60_000).name, "Shadow Ops");
        let (next, share) = progress(300);
        assert_eq!(next.map(|r| r.name), Some("Field Agent"));
        assert!((share - 0.5).abs() < 1e-9);
        assert!(progress(50_000).0.is_none());
    }

    #[test]
    fn divisiveness_as_typescript() {
        // calculateDivisiveness over the same counts.
        assert_eq!(divisiveness([1, 1, 1, 1, 1, 1]), 0);
        assert_eq!(divisiveness([5, 0, 0, 5, 0, 0]), 70);
        assert_eq!(divisiveness([10, 0, 0, 0, 0, 0]), 20);
        assert_eq!(divisiveness([3, 2, 4, 1, 1, 5]), 53);
        assert_eq!(aggregate(["FIRE", "TUNG", "nope"]), [1, 0, 0, 0, 0, 1]);
    }

    #[test]
    fn groups_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(1234567), "1,234,567");
        assert_eq!(grouped(-1500), "-1,500");
    }
}
