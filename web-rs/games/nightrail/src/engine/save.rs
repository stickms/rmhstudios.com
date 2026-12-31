//! The unlocked lines (`cloud.ts`): one sorted array on this device (`nightrail.unlocks`) and the same in the account.
//! Lines are opened and never closed, so two copies are their union and nothing is ever asked.

use kit::json::{self, Raw};
use serde::{Deserialize, Serialize};

pub const KEY: &str = "nightrail.unlocks";
/// Whose copy it is, and when it was written.
pub const META_KEY: &str = "nightrail.unlocks::meta";
pub const ENDPOINT: &str = "/api/game-saves/nightrail";

/// The lines open, one bit each. The first always is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unlocks(u8);

impl Default for Unlocks {
    fn default() -> Self {
        Self(1)
    }
}

impl Unlocks {
    pub fn has(self, id: u8) -> bool {
        (1..=5).contains(&id) && self.0 & (1 << (id - 1)) != 0
    }

    pub fn open(&mut self, id: u8) {
        if (1..=5).contains(&id) {
            self.0 |= 1 << (id - 1);
        }
    }

    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Sorted, as it is stored.
    pub fn list(self) -> Vec<u8> {
        (1..=5).filter(|id| self.has(*id)).collect()
    }

    /// `normaliseUnlocks`: only real lines, whatever else was in it; what is no list is the first line.
    pub fn parse(raw: &str) -> Option<Self> {
        // What is no JSON at all reads as nothing kept.
        json::read::<Raw>(raw)?;
        let mut open = Self::default();
        for value in json::read::<Vec<Raw>>(raw).unwrap_or_default() {
            if let Some(n) = json::read::<f64>(&value.0)
                && n.fract() == 0.0
                && (1.0..=5.0).contains(&n)
            {
                open.open(n as u8);
            }
        }
        Some(open)
    }

    pub fn written(self) -> String {
        let all: Vec<String> = self.list().iter().map(u8::to_string).collect();
        ["[", &all.join(","), "]"].concat()
    }
}

#[derive(Deserialize)]
struct Meta {
    #[serde(default)]
    owner: Option<Raw>,
}

/// This device's copy, as this reader may see it: another member's is not theirs.
pub fn read_local(kept: Option<&str>, meta: Option<&str>, identity: Option<&str>) -> Option<Unlocks> {
    let owner: Option<String> =
        meta.and_then(json::read::<Meta>).and_then(|meta| meta.owner).and_then(|raw| json::read(&raw.0));
    if let (Some(owner), Some(identity)) = (owner.filter(|owner| !owner.is_empty()), identity)
        && owner != identity
    {
        return None;
    }
    Unlocks::parse(kept?)
}

/// What `::meta` holds.
pub fn meta(identity: Option<&str>, at: f64) -> String {
    let owner = identity.and_then(json::write).unwrap_or_else(|| "null".into());
    ["{\"owner\":", &owner, ",\"at\":", &(at as i64).to_string(), "}"].concat()
}

/// The account's row, as the last answer left it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Row {
    /// Never read, or the read failed: nothing may be written over it.
    #[default]
    Unknown,
    /// The account has no row.
    Empty,
    /// Saved at this time.
    At(String),
}

/// An answer's time, if it is one.
fn time(raw: Option<Raw>) -> Option<String> {
    let text: String = json::read(&raw?.0)?;
    let b = text.as_bytes();
    let digits = |from: usize, to: usize| b.get(from..to).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    (digits(0, 4) && digits(5, 7) && digits(8, 10) && b.get(10) == Some(&b'T') && digits(11, 13)).then_some(text)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Read {
    #[serde(default)]
    save_data: Option<Raw>,
    #[serde(default)]
    updated_at: Option<Raw>,
}

/// What `GET` said: the row, and what is in it. A refusal leaves the row unknown.
pub fn read_cloud(ok: bool, text: &str) -> (Row, Option<Unlocks>) {
    let Some(read) = json::read::<Read>(text).filter(|_| ok) else { return (Row::Unknown, None) };
    match read.save_data.filter(|data| data.0 != "null") {
        None => (Row::Empty, None),
        Some(data) => (time(read.updated_at).map_or(Row::Unknown, Row::At), Unlocks::parse(&data.0)),
    }
}

/// A write as the route reads it. `expectedUpdatedAt` is `null` for "there was no row", never left out: the server
/// refuses it unless the row is still the one this device saw.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Body {
    save_data: Vec<u8>,
    expected_updated_at: Option<String>,
}

/// None when this device has not seen the row, and so may not write over it.
pub fn write_body(save: Unlocks, row: &Row) -> Option<Body> {
    let expected_updated_at = match row {
        Row::Unknown => return None,
        Row::Empty => None,
        Row::At(at) => Some(at.clone()),
    };
    Some(Body { save_data: save.list(), expected_updated_at })
}

/// The row after an accepted write.
pub fn written_row(text: &str) -> Row {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Written {
        #[serde(default)]
        updated_at: Option<Raw>,
    }
    json::read::<Written>(text).and_then(|w| time(w.updated_at)).map_or(Row::Unknown, Row::At)
}
