//! What the browser keeps up to date while a page stays open, apart from the DOM.

/// `THEME_DERIVATION_VERSION` of `lib/themes/tokens.ts`: what a cached bought theme's colours were derived by.
pub const THEME_DERIVATION: u64 = 9;

/// The quiet hours as they are mirrored, "start,end" or "start,end,zone" in minutes of the day; None for no window.
pub fn quiet_hours(mirror: &str) -> Option<(u32, u32, Option<&str>)> {
    let mut parts = mirror.split(',');
    let (start, end) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    let zone = parts.next().filter(|z| !z.is_empty());
    (parts.next().is_none() && start != end).then_some((start, end, zone))
}

/// Whether the minute `now` of the day is inside the window, which may run past midnight.
pub fn within(start: u32, end: u32, now: u32) -> bool {
    if start < end { (start..end).contains(&now) } else { now >= start || now < end }
}

/// A shake: several changes of direction of hard acceleration inside a short while, which a bump or a walk is not
/// (`lib/access/shake.ts`). Times are in milliseconds.
#[derive(Default)]
pub struct Shake {
    last: f64,
    positive: bool,
    marks: Vec<f64>,
    quiet_until: f64,
}

impl Shake {
    /// One reading of the two axes; true when it completes a shake.
    pub fn feed(&mut self, x: f64, y: f64, now: f64) -> bool {
        let push = if x.abs() > y.abs() { x } else { y };
        if push.abs() < 18.0 || now < self.quiet_until {
            return false;
        }
        let positive = push > 0.0;
        if positive == self.positive && now - self.last < 120.0 {
            return false;
        }
        (self.positive, self.last) = (positive, now);
        self.marks.retain(|at| now - at < 900.0);
        self.marks.push(now);
        if self.marks.len() < 4 {
            return false;
        }
        self.marks.clear();
        self.quiet_until = now + 4000.0;
        true
    }
}

/// `Day`, `Night`, or the bought theme, from the root's `style-*` class (`editionOf` in `lib/feedback/inbox.ts`).
pub fn edition(class: &str) -> &str {
    match class.split_whitespace().find_map(|c| c.strip_prefix("style-")) {
        None | Some("default") => "Day",
        Some("graphite") => "Night",
        Some(theme) => theme.get(..40).unwrap_or(theme),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_reversals_are_a_shake_and_a_walk_is_not() {
        let mut shake = Shake::default();
        let feeds = [(20.0, 100.0), (-20.0, 200.0), (20.0, 300.0), (-20.0, 400.0)];
        let said: Vec<bool> = feeds.iter().map(|(x, at)| shake.feed(*x, 0.0, *at)).collect();
        assert_eq!(said, [false, false, false, true]);
        assert!(!shake.feed(20.0, 0.0, 500.0), "quiet afterwards");
        let mut walk = Shake::default();
        assert!((0..20).all(|step| !walk.feed(6.0, -9.0, f64::from(step) * 100.0)));
        assert_eq!(edition("a style-graphite"), "Night");
        assert_eq!(edition(""), "Day");
    }

    #[test]
    fn a_night_runs_past_midnight() {
        let (start, end, zone) = quiet_hours("1320,420,Europe/Paris").unwrap_or_default();
        assert_eq!(zone, Some("Europe/Paris"));
        assert!(within(start, end, 1400) && within(start, end, 0) && !within(start, end, 720));
        assert!(quiet_hours("5,5").is_none() && quiet_hours("").is_none());
    }

    #[test]
    fn the_theme_version_is_the_one_react_derives_by() {
        let tokens = include_str!("../../../../../lib/themes/tokens.ts");
        let line = ["THEME_DERIVATION_VERSION = ", &THEME_DERIVATION.to_string(), ";"].concat();
        assert!(tokens.contains(&line));
    }
}
