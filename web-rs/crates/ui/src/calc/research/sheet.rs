//! The sheet's own behaviour with no page in it: the folded corner (`paper/corner.ts`) and the sheets held lately
//! (`paper/lately.ts`).

use serde::{Deserialize, Serialize};

const AWAY_AFTER: f64 = 24.0;
const AWAY_PAST: f64 = 160.0;
const BACK_AFTER: f64 = 8.0;

/// The corner steps aside while the page moves down, and returns when it moves up.
#[derive(Clone, Copy, Default)]
pub struct Corner {
    pub away: bool,
    /// The way the page last moved: -1 up, 1 down, 0 not yet.
    dir: i8,
    turn: f64,
    last: f64,
}

impl Corner {
    pub fn at(y: f64) -> Self {
        Corner { last: y, ..Corner::default() }
    }

    pub fn step(self, y: f64) -> Self {
        if y == self.last {
            return self;
        }
        let dir: i8 = if y > self.last { 1 } else { -1 };
        let turn = if dir == self.dir { self.turn } else { self.last };
        let away = if dir == 1 {
            self.away || (y > AWAY_PAST && y - turn > AWAY_AFTER)
        } else {
            self.away && !(turn - y >= BACK_AFTER || y <= 0.0)
        };
        Corner { away, dir, turn, last: y }
    }
}

/// The key in this browser; `lib/core/persist.ts` keeps it as `{"v":1,"d":[…]}`.
pub const LATELY_KEY: &str = "rr-lately";
pub const LATELY_MAX: usize = 6;

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Entry {
    pub href: String,
    pub kind: String,
    pub title: String,
    pub meta: String,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Kept {
    pub v: u32,
    pub d: Vec<Entry>,
}

/// Addresses kept: leaves under the microsite, never a result list or a redirect.
pub fn kept_href(href: &str) -> bool {
    let path = href.split(['?', '#']).next().unwrap_or_default();
    href.len() <= 300
        && path.starts_with("/rmh-research/")
        && !matches!(path, "/rmh-research/search" | "/rmh-research/archive" | "/rmh-research/credits")
}

fn clip(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

/// What of a stored list the page may use.
pub fn valid(list: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for e in list {
        if out.len() < LATELY_MAX
            && kept_href(&e.href)
            && !e.title.trim().is_empty()
            && !out.iter().any(|o| o.href == e.href)
        {
            out.push(Entry { kind: clip(&e.kind, 60), title: clip(&e.title, 240), meta: clip(&e.meta, 240), ..e });
        }
    }
    out
}

/// `list` with `entry` first.
pub fn with(list: Vec<Entry>, entry: Entry) -> Vec<Entry> {
    valid(std::iter::once(entry).chain(list).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corner_steps_aside_and_comes_back() {
        let down = Corner::at(0.0).step(100.0).step(200.0);
        assert!(down.away);
        assert!(!down.step(190.0).away);
        assert!(down.step(196.0).away);
    }

    #[test]
    fn a_sheet_held_again_moves_to_the_front() {
        let e = |href: &str| Entry { href: href.into(), kind: "Paper".into(), title: "T".into(), meta: String::new() };
        let list = with(vec![e("/rmh-research/paper/W1"), e("/rmh-research/paper/W2")], e("/rmh-research/paper/W2"));
        assert_eq!(
            list.iter().map(|e| e.href.as_str()).collect::<Vec<_>>(),
            ["/rmh-research/paper/W2", "/rmh-research/paper/W1"]
        );
        assert!(with(Vec::new(), e("/rmh-research/search?q=a")).is_empty());
    }
}
