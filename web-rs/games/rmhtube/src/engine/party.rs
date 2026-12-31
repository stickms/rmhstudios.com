//! The watch-party extras' rules with no page in them (`lib/rmhtube/party.ts`, `bingo.ts`): predictions, bingo and the
//! key a video's notes are stored under. The hub's `PartyState` is read here. Held to the TypeScript by traces.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};

pub const BINGO_MIN_POOL: usize = 24;
pub const BINGO_MAX_POOL: usize = 100;
const SIZE: usize = 5;
const CELLS: usize = SIZE * SIZE;
const FREE: usize = CELLS / 2;

/// An object's entries in the order the hub wrote them: the leaderboard breaks ties by it, as `Object.entries` does.
#[derive(Clone, Debug, PartialEq)]
pub struct Entries<T>(pub Vec<(String, T)>);

impl<T> Default for Entries<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Entries<T> {
    pub fn get(&self, key: &str) -> Option<&T> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Entries<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Read<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Read<T> {
            type Value = Entries<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out = Vec::new();
                while let Some(entry) = map.next_entry::<String, T>()? {
                    out.push(entry);
                }
                Ok(Entries(out))
            }
        }
        from.deserialize_map(Read(PhantomData))
    }
}

#[derive(Clone, Debug, Default, serde::Deserialize, PartialEq)]
#[serde(default)]
pub struct Pick {
    /// `yes` or `no`.
    pub choice: String,
    pub points: f64,
}

#[derive(Clone, Debug, Default, serde::Deserialize, PartialEq)]
#[serde(default)]
pub struct Prediction {
    pub id: String,
    pub question: String,
    /// `open`, `resolved` or `cancelled`.
    pub status: String,
    pub outcome: Option<String>,
    pub picks: Entries<Pick>,
}

impl Prediction {
    /// The points on `yes` and on `no`.
    pub fn totals(&self) -> (f64, f64) {
        self.picks.0.iter().fold((0.0, 0.0), |(yes, no), (_, pick)| match pick.choice.as_str() {
            "yes" => (yes + pick.points, no),
            _ => (yes, no + pick.points),
        })
    }
}

#[derive(Clone, Debug, Default, serde::Deserialize, PartialEq)]
#[serde(default)]
pub struct Score {
    pub name: String,
    pub points: f64,
}

#[derive(Clone, Debug, Default, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Winner {
    pub user_id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, serde::Deserialize, PartialEq)]
#[serde(default)]
pub struct Bingo {
    pub pool: Vec<String>,
    pub seed: String,
    pub called: Vec<String>,
    pub winner: Option<Winner>,
}

#[derive(Clone, Debug, Default, serde::Deserialize, PartialEq)]
#[serde(default)]
pub struct PartyState {
    pub prediction: Option<Prediction>,
    pub points: Entries<Score>,
    pub bingo: Option<Bingo>,
}

impl PartyState {
    pub fn balance(&self, user: &str) -> f64 {
        self.points.get(user).map_or(0.0, |s| s.points)
    }

    /// Highest first; equals keep the hub's order.
    pub fn board(&self) -> Vec<&Score> {
        let mut board: Vec<&Score> = self.points.0.iter().map(|(_, score)| score).collect();
        for i in 1..board.len() {
            let mut at = i;
            while at > 0 && board[at - 1].points < board[at].points {
                board.swap(at - 1, at);
                at -= 1;
            }
        }
        board
    }

    /// Something to take part in: the launcher's dot.
    pub fn live(&self) -> bool {
        self.prediction.as_ref().is_some_and(|p| p.status == "open")
            || self.bingo.as_ref().is_some_and(|b| b.winner.is_none())
    }
}

/// `String.prototype.trim`: its idea of a blank differs from Rust's by two characters.
pub fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// Distinct, trimmed, non-empty pool entries.
pub fn normalize_pool<'a>(pool: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = std::collections::BTreeSet::new();
    pool.into_iter().map(trim).filter(|p| !p.is_empty() && seen.insert(*p)).collect()
}

/// The pool as typed: one square to a line.
pub fn parse_pool(text: &str) -> Vec<&str> {
    let mut pool = normalize_pool(text.split('\n'));
    pool.truncate(BINGO_MAX_POOL);
    pool
}

fn hash32(text: &str) -> u32 {
    text.encode_utf16().fold(2_166_136_261_u32, |h, unit| (h ^ u32::from(unit)).wrapping_mul(16_777_619))
}

/// Row by row; the centre is the free square. The card is a function of the pool, the room's seed and the member.
pub fn make_card<'a>(pool: &'a [String], seed: &str, user: &str) -> Option<Vec<Option<&'a str>>> {
    let mut items = normalize_pool(pool.iter().map(String::as_str));
    if items.len() < CELLS - 1 {
        return None;
    }
    let mut state = hash32(&[seed, ":", user].concat()) as i32;
    for i in (1..items.len()).rev() {
        let j = (kit::js::mulberry32(&mut state) * (i + 1) as f64).floor() as usize;
        items.swap(i, j);
    }
    let mut cells: Vec<Option<&str>> = items.into_iter().take(CELLS - 1).map(Some).collect();
    cells.insert(FREE, None);
    Some(cells)
}

/// Every line: five rows, five columns, two diagonals.
pub fn lines() -> impl Iterator<Item = [usize; SIZE]> {
    let row = |r: usize| std::array::from_fn(|c| r * SIZE + c);
    let column = |c: usize| std::array::from_fn(|r| r * SIZE + c);
    let diagonals: [[usize; SIZE]; 2] =
        [std::array::from_fn(|i| i * SIZE + i), std::array::from_fn(|i| i * SIZE + (SIZE - 1 - i))];
    (0..SIZE).map(row).chain((0..SIZE).map(column)).chain(diagonals)
}

/// The lines the host's calls complete; the free square always counts.
pub fn completed_lines(card: &[Option<&str>], called: &[String]) -> Vec<[usize; SIZE]> {
    let marked = |i: usize| card.get(i).is_some_and(|cell| cell.is_none_or(|v| called.iter().any(|c| c == v)));
    lines().filter(|line| line.iter().all(|&i| marked(i))).collect()
}

/// The key a video's comments and tracks are stored under: no fragment, at most 1024 units.
pub fn media_key(url: &str) -> String {
    let whole = trim(url).split('#').next().unwrap_or_default();
    let mut units = 0;
    whole
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= 1024
        })
        .collect()
}

/// `formatDuration` of `lib/rmhtube/utils.ts`.
pub fn duration(seconds: f64) -> String {
    if seconds < 0.0 {
        return "--:--".into();
    }
    let s = seconds.floor() as u64;
    let two = |n: u64| if n < 10 { format!("0{n}") } else { n.to_string() };
    match s / 3600 {
        0 => [&(s / 60).to_string(), ":", &two(s % 60)].concat(),
        h => [&h.to_string(), ":", &two(s % 3600 / 60), ":", &two(s % 60)].concat(),
    }
}

/// Join opens a quarter of an hour before the start (`canJoin` of `lib/rmhtube/parties.ts`).
pub fn can_join(start: f64, now: f64) -> bool {
    now >= start - 15.0 * 60_000.0
}
