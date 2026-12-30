//! Rhyme Time (`lib/rmhbox/rhyme-time`, `server/rmhbox/minigames/rhyme-time/types.ts`): the wire types, what one word
//! is, and the judging of a rhyme against the word list.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::constants::{RT_MAX_WORD_LEN, RT_MIN_WORD_LEN};

/// A JavaScript object used as a map: its keys stay in the order they were put in, which the screens list them by.
#[derive(Clone, Debug, PartialEq)]
pub struct Ordered<T>(pub Vec<(String, T)>);

impl<T> Default for Ordered<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Ordered<T> {
    pub fn get(&self, key: &str) -> Option<&T> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut T> {
        self.0.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn set(&mut self, key: &str, value: T) {
        match self.get_mut(key) {
            Some(slot) => *slot = value,
            None => self.0.push((key.to_owned(), value)),
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &T)> {
        self.0.iter().map(|(k, v)| (k, v))
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<T: Serialize> Serialize for Ordered<T> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Ordered<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Entries<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Entries<T> {
            type Value = Ordered<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry::<String, T>()? {
                    entries.push(entry);
                }
                Ok(Ordered(entries))
            }
        }
        from.deserialize_map(Entries(PhantomData))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Phase {
    #[default]
    RoundStart,
    Input,
    Scoring,
    Intermission,
    /// Only the page's: the server never says it.
    GameOver,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootWord {
    pub word: String,
    #[serde(default)]
    pub syllable_count: i64,
    #[serde(default)]
    pub difficulty: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    pub word: String,
    pub timestamp: u64,
    pub is_valid: bool,
    pub is_multi_syllable: bool,
    /// `does_not_rhyme` or `not_in_dictionary`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalid_reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordBreakdown {
    pub word: String,
    pub is_valid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalid_reason: Option<String>,
    /// `common`, `uncommon`, `rare`, or null for a word that did not count.
    pub rarity: Option<String>,
    pub base_points: i64,
    pub multi_syllable_bonus: i64,
    pub speed_bonus: i64,
    pub total_points: i64,
    pub submitter_count: i64,
    pub is_multi_syllable: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRound {
    pub user_id: String,
    pub user_name: String,
    pub breakdown: Vec<WordBreakdown>,
    pub round_score: i64,
    pub valid_count: i64,
    pub invalid_count: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundResult {
    pub round_number: i64,
    pub root_word: RootWord,
    pub player_results: Ordered<PlayerRound>,
}

/// What JavaScript's `trim` takes off.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// The part of a submission that is scored: its last part between hyphens.
pub fn rhyme_key(word: &str) -> String {
    let word = js_trim(word).to_lowercase();
    word.rsplit('-').next().unwrap_or_default().to_owned()
}

/// `SubmitRhymeSchema`: trimmed and lower-cased, one word of letters joined by apostrophes or hyphens.
pub fn submitted_word(raw: &str) -> Option<String> {
    let word = js_trim(raw).to_lowercase();
    let length = word.encode_utf16().count() as i64;
    if !(RT_MIN_WORD_LEN..=RT_MAX_WORD_LEN).contains(&length) {
        return None;
    }
    let letters = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase());
    word.split(['\'', '-']).all(letters).then_some(word)
}

/// `rhymes.txt`: a line `word syllables rhyme[,rhyme]`, sorted by word, searched where it lies.
pub struct Words(pub Vec<u8>);

impl Words {
    fn look_up(&self, word: &str) -> Option<(i64, &str)> {
        let list = &self.0;
        let (mut low, mut high) = (0, list.len());
        while low < high {
            let middle = (low + high) / 2;
            let start = list[..middle].iter().rposition(|b| *b == b'\n').map_or(0, |at| at + 1);
            let end = list[middle..].iter().position(|b| *b == b'\n').map_or(list.len(), |at| middle + at);
            let line = std::str::from_utf8(&list[start..end]).unwrap_or_default();
            let mut fields = line.split(' ');
            let entry = fields.next().unwrap_or_default();
            if entry == word {
                let syllables = fields.next().and_then(|n| n.parse().ok()).unwrap_or(0);
                return Some((syllables, fields.next().unwrap_or_default()));
            }
            if entry < word {
                low = end + 1;
            } else {
                high = start;
            }
        }
        None
    }

    /// Syllables, counting each hyphenated part the list knows.
    pub fn syllables(&self, word: &str) -> i64 {
        word.split('-').map(|part| self.look_up(part).map_or(0, |(n, _)| n)).sum()
    }

    pub fn is_valid_rhyme(&self, word: &str, root: &str) -> bool {
        if word == root {
            return false;
        }
        let (Some((_, own)), Some((_, roots))) = (self.look_up(&rhyme_key(word)), self.look_up(&rhyme_key(root)))
        else {
            return false;
        };
        own.split(',').any(|rhyme| roots.split(',').any(|other| other == rhyme))
    }

    pub fn is_multi_syllable(&self, word: &str, root_syllables: i64) -> bool {
        self.syllables(word) > root_syllables
    }

    pub fn is_known(&self, word: &str) -> bool {
        self.look_up(&rhyme_key(word)).is_some()
    }
}
