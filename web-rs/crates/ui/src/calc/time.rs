//! Days, the hours a poll asks about and who can make which of them (`lib/schedule/slots.ts`,
//! `lib/schedule/availability.ts`). The server draws with these and the browser redraws with them.

use crate::dates::Moment;

pub const DAY: i64 = 86_400_000;

/// Days since 1970 of a `YYYY-MM-DD` key.
pub fn day_of(key: &str) -> Option<i64> {
    let at = [key.get(..10)?, "T00:00:00Z"].concat();
    Moment::read(&at).map(|m| m.ms().div_euclid(DAY))
}

/// The key of a day.
pub fn key_of(day: i64) -> String {
    Moment::from_ms(day * DAY).iso()[..10].to_owned()
}

/// 0 is Sunday, as `Date#getUTCDay`.
pub fn weekday(day: i64) -> usize {
    (day + 4).rem_euclid(7) as usize
}

/// The day of the month.
pub fn date_of(day: i64) -> u32 {
    key_of(day)[8..].parse().unwrap_or(1)
}

pub fn two(n: i64) -> String {
    let text = n.to_string();
    if n < 10 { ["0", &text].concat() } else { text }
}

/// `HH:MM` of a number of minutes from midnight.
pub fn clock(minutes: i64) -> String {
    [two(minutes / 60 % 24), two(minutes % 60)].join(":")
}

/// The minutes of an `HH:MM`.
pub fn minutes_of(clock: &str) -> Option<i64> {
    let (h, m) = clock.split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.get(..2)?.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// One person's answers, a character a slot: `0` no, `1` yes, `2` if need be.
pub struct Answered<'a> {
    pub answers: &'a [u8],
    pub required: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub yes: u32,
    pub maybe: u32,
    pub all_required: bool,
}

impl Slot {
    /// Twice the score, so that it stays whole: a maybe is half a yes.
    pub fn doubled(self) -> u32 {
        self.yes * 2 + self.maybe
    }
}

pub fn score(slots: usize, people: &[Answered]) -> Vec<Slot> {
    (0..slots)
        .map(|at| {
            let mut slot = Slot { yes: 0, maybe: 0, all_required: true };
            for person in people {
                match person.answers.get(at) {
                    Some(b'1') => slot.yes += 1,
                    Some(b'2') => slot.maybe += 1,
                    _ => slot.all_required &= !person.required,
                }
            }
            slot
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// The first slot, and the one past the last.
    pub from: usize,
    pub to: usize,
    /// Twice the score at the weakest slot.
    pub doubled: u32,
    pub maybe: u32,
}

/// The best runs of slots that follow each other (`bestRuns`). `starts` are the slots' minutes and `step` their length.
pub fn runs(scored: &[Slot], starts: &[i64], step: i64, limit: usize) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut open: Option<Run> = None;
    for (at, slot) in scored.iter().enumerate() {
        if !slot.all_required || slot.doubled() < 2 {
            out.extend(open.take());
            continue;
        }
        // A day's last slot and the next day's first do not follow each other.
        if open.is_some() && starts.get(at).zip(starts.get(at - 1)).is_some_and(|(now, before)| now - before != step) {
            out.extend(open.take());
        }
        match &mut open {
            Some(run) => {
                run.to = at + 1;
                run.doubled = run.doubled.min(slot.doubled());
                run.maybe = run.maybe.max(slot.maybe);
            }
            None => open = Some(Run { from: at, to: at + 1, doubled: slot.doubled(), maybe: slot.maybe }),
        }
    }
    out.extend(open.take());
    out.sort_by(|a, b| b.doubled.cmp(&a.doubled).then(a.maybe.cmp(&b.maybe)).then(a.from.cmp(&b.from)));
    out.truncate(limit);
    out
}

/// A score as `Number` writes it: `3`, `2.5`.
pub fn said(doubled: u32) -> String {
    let whole = (doubled / 2).to_string();
    if doubled.is_multiple_of(2) { whole } else { [whole.as_str(), ".5"].concat() }
}

/// Whether a lobby code is one a link can carry (`sanitizeLobbyCode`).
pub fn lobby_code(code: &str) -> bool {
    let code = code.as_bytes();
    (3..=32).contains(&code.len())
        && code[0].is_ascii_alphanumeric()
        && code.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
}

/// Where a game night's game is joined (`joinHref`).
pub fn join(game: &str, href: &str, code: Option<&str>) -> String {
    let Some(code) = code.filter(|c| !c.is_empty()) else { return href.to_owned() };
    match game {
        "rmhbox" => [href, "/", code].concat(),
        "altair" => [href, "/multiplayer/", code].concat(),
        _ => [href, if href.contains('?') { "&" } else { "?" }, "lobby=", code].concat(),
    }
}

/// The days and hours a new poll would ask about, as the grid it will be: the script draws it again as they change.
pub fn sketch(days: i64, from: i64, to: i64, step: i64) -> String {
    let rows = ((to - from) * 60 / step.max(30)).clamp(0, 48);
    let mut out =
        [r#"<div class="mt-sketch" aria-hidden="true" data-sketch style="--n:"#, &days.to_string(), "\">"].concat();
    for row in 0..rows {
        for day in 0..days {
            // Lit as a poll fills: more agree towards the evening and the end of the week.
            let lit = (row * 3 + day * 5) % 11;
            out += &["<i style=\"--h:", &(lit * 7).to_string(), "%\"></i>"].concat();
        }
    }
    out + "</div>"
}

/// The week as seven tall days, Monday first, lit where office hours are open. `windows` are a weekday (0 Sunday) and
/// its minutes; `names` are the weekdays from Sunday.
pub fn week(windows: &[(i64, i64, i64)], names: &[String]) -> String {
    let mut out = String::new();
    for day in [1i64, 2, 3, 4, 5, 6, 0] {
        let mut mine: Vec<(i64, i64)> =
            windows.iter().filter(|w| w.0 == day && w.2 > w.1).map(|w| (w.1, w.2)).collect();
        mine.sort_unstable();
        let name = names.get(day as usize).map(|n| crate::calc::html::esc(n)).unwrap_or_default();
        out += &["<li", if mine.is_empty() { "" } else { " data-on" }, "><b><bdi>", &name, "</bdi></b><div>"].concat();
        for (from, to) in mine {
            let percent = |m: i64| ((m as f64 / 14.4) * 100.0).round() / 100.0;
            out += &[
                "<span style=\"top:",
                &percent(from).to_string(),
                "%;height:",
                &percent(to - from).to_string(),
                "%\"><bdi>",
                &clock(from),
                "–",
                &clock(to % 1440),
                "</bdi></span>",
            ]
            .concat();
        }
        out += "</div></li>";
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_clocks() {
        let day = day_of("2026-12-30").unwrap();
        assert_eq!((weekday(day), date_of(day), key_of(day + 2).as_str()), (3, 30, "2027-01-01"));
        assert_eq!((clock(1200), minutes_of("20:00"), minutes_of("24:00")), ("20:00".to_owned(), Some(1200), None));
    }

    #[test]
    fn the_best_run_stops_at_the_night_and_wants_everybody_required() {
        let people =
            [Answered { answers: b"1112110", required: true }, Answered { answers: b"0112100", required: false }];
        let starts = [0, 60, 120, 180, 1440, 1500, 1560];
        let scored = score(7, &people);
        assert!(!scored[6].all_required);
        let found = runs(&scored, &starts, 60, 5);
        // A run is scored by its weakest slot, so day one is a single run of one, after day two's for its maybes.
        assert_eq!(found, [Run { from: 4, to: 6, doubled: 2, maybe: 0 }, Run { from: 0, to: 4, doubled: 2, maybe: 2 }]);
        assert_eq!(said(5), "2.5");
    }

    #[test]
    fn a_lobby_has_its_own_address() {
        assert_eq!(join("rmhbox", "/rmhbox", Some("AB12")), "/rmhbox/AB12");
        assert_eq!(join("x", "/x", Some("AB12")), "/x?lobby=AB12");
        assert!(lobby_code("AB12") && !lobby_code("a b"));
    }
}
