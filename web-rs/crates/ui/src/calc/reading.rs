//! My reading's sums: the challenge's pace (`lib/reading/goal.ts`) and the words of a card to fill in
//! (`lib/study/highlight-cards.ts`).

#[derive(Debug, PartialEq)]
pub enum Pace {
    Done,
    Ahead(f64),
    Behind(f64),
    OnTrack,
}

/// `share`: how much of the year has gone.
pub fn pace(done: u32, target: u32, share: f64) -> Pace {
    if done >= target {
        return Pace::Done;
    }
    let tenth = |n: f64| (n * 10.0).round() / 10.0;
    let delta = tenth(f64::from(done) - tenth(f64::from(target) * share.clamp(0.0, 1.0)));
    // Within a third of a book, or about 2% of a page goal, counts as on track.
    let slack = (f64::from(target) * 0.02).max(0.5);
    if delta > slack {
        Pace::Ahead(delta)
    } else if delta < -slack {
        Pace::Behind(-delta)
    } else {
        Pace::OnTrack
    }
}

/// How much of `year` has gone at `now` (ms since 1970), and how many days are left in it.
pub fn year_gone(year: i64, now: f64) -> (f64, u32) {
    const DAY: f64 = 86_400_000.0;
    let start = |y: i64| {
        let p = y - 1;
        ((y - 1970) * 365 + (p / 4 - p / 100 + p / 400) - (1969 / 4 - 1969 / 100 + 1969 / 400)) as f64 * DAY
    };
    let (from, to) = (start(year), start(year + 1));
    let at = now.clamp(from, to);
    ((at - from) / (to - from), ((to - now) / DAY).ceil().max(0.0) as u32)
}

/// The most words one card may blank (`MAX_CLOZE_DELETIONS`).
pub const MAX_BLANKS: usize = 5;

/// The words of a passage, and whether each can be blanked.
pub fn words(passage: &str) -> impl Iterator<Item = (&str, bool)> {
    passage.split_whitespace().map(|word| (word, word.chars().any(char::is_alphanumeric)))
}

/// Braces in pairs and `::` are the card's own marks.
pub fn cloze_safe(passage: &str) -> bool {
    !passage.contains("{{") && !passage.contains("}}") && !passage.contains("::")
}

/// How long the card will be, as the browser counts: a blank adds `{{cN::` and `}}`.
pub fn card_length(passage: &str, blanks: usize) -> usize {
    passage.trim().encode_utf16().count() + 8 * blanks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pace_and_year() {
        assert_eq!(pace(12, 12, 0.1), Pace::Done);
        assert_eq!(pace(6, 12, 0.5), Pace::OnTrack);
        assert_eq!(pace(2, 12, 0.5), Pace::Behind(4.0));
        assert_eq!(pace(9, 12, 0.5), Pace::Ahead(3.0));
        // 2026-12-31T00:00:00Z.
        let (share, left) = year_gone(2026, 1_798_675_200_000.0);
        assert!(share > 0.99 && share < 1.0);
        assert_eq!(left, 1);
    }

    #[test]
    fn words_and_marks() {
        let found: Vec<_> = words("a — b.").collect();
        assert_eq!(found, [("a", true), ("—", false), ("b.", true)]);
        assert!(!cloze_safe("x::y"));
        assert_eq!(card_length(" ab ", 1), 10);
    }
}
