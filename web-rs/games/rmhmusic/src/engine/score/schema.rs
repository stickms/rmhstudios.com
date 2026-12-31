//! `lib/rmhmusic/score/schema.ts`: the score document, one part, versioned. [`valid`] is the zod schema's caps.
//! Events are flat (no tagged enum): `kit::json` reads only what a type says it wants.

use serde::{Deserialize, Serialize};

pub const MAX_MEASURES: usize = 400;
pub const MAX_EVENTS_PER_MEASURE: usize = 64;
pub const MAX_HEADS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Letter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl Letter {
    pub const ALL: [Letter; 7] = [Self::C, Self::D, Self::E, Self::F, Self::G, Self::A, Self::B];

    /// Pitch class of the natural.
    pub fn pc(self) -> i32 {
        [0, 2, 4, 5, 7, 9, 11][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["C", "D", "E", "F", "G", "A", "B"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dur {
    #[serde(rename = "w")]
    Whole,
    #[serde(rename = "h")]
    Half,
    #[default]
    #[serde(rename = "q")]
    Quarter,
    #[serde(rename = "8")]
    Eighth,
    #[serde(rename = "16")]
    Sixteenth,
    #[serde(rename = "32")]
    ThirtySecond,
    #[serde(rename = "64")]
    SixtyFourth,
}

impl Dur {
    pub const ALL: [Dur; 7] =
        [Self::Whole, Self::Half, Self::Quarter, Self::Eighth, Self::Sixteenth, Self::ThirtySecond, Self::SixtyFourth];

    /// Quarter-note beats.
    pub fn beats(self) -> f64 {
        [4.0, 2.0, 1.0, 0.5, 0.25, 0.125, 0.0625][self as usize]
    }

    /// As it is written in the document.
    pub fn code(self) -> &'static str {
        ["w", "h", "q", "8", "16", "32", "64"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pitch {
    pub letter: Letter,
    pub alter: i32,
    pub octave: i32,
}

/// String 1 is the highest-sounding string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub string: i32,
    pub fret: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct NoteHead {
    pub pitch: Pitch,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<Tab>,
    /// Tied to the same pitch in the next note event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie_next: Option<bool>,
}

impl NoteHead {
    pub fn tied(&self) -> bool {
        self.tie_next == Some(true)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuplet {
    pub actual: i32,
    pub normal: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    #[serde(rename = "note")]
    Note,
    #[serde(rename = "rest")]
    Rest,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub kind: Kind,
    /// A rest has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heads: Vec<NoteHead>,
    pub dur: Dur,
    pub dots: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuplet: Option<Tuplet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chord: Option<String>,
}

impl Event {
    pub fn is_note(&self) -> bool {
        self.kind == Kind::Note
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Clef {
    Treble,
    Treble8,
    Bass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Display {
    Staff,
    Tab,
    Both,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Meta {
    /// Sharps (positive) or flats (negative).
    pub fifths: i32,
    pub beats: i32,
    pub beat_type: i32,
    pub bpm: i32,
    /// Quarter-note beats of an upbeat, or 0.
    pub pickup: f64,
    /// MIDI pitch of each open string, lowest first.
    pub tuning: Vec<i32>,
    pub capo: i32,
    pub clef: Clef,
    pub display: Display,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measure {
    pub events: Vec<Event>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreDoc {
    pub v: i32,
    pub meta: Meta,
    pub measures: Vec<Measure>,
}

fn valid_event(e: &Event) -> bool {
    let tuplet = e.tuplet.is_none_or(|t| (2..=13).contains(&t.actual) && (1..=13).contains(&t.normal));
    if !(0..=2).contains(&e.dots) || !tuplet {
        return false;
    }
    match e.kind {
        Kind::Rest => e.heads.is_empty() && e.chord.is_none(),
        Kind::Note => {
            (1..=MAX_HEADS).contains(&e.heads.len())
                && e.chord.as_ref().is_none_or(|c| c.encode_utf16().count() <= 16)
                && e.heads.iter().all(|h| {
                    (-1..=1).contains(&h.pitch.alter)
                        && (0..=8).contains(&h.pitch.octave)
                        && h.tab.is_none_or(|t| (1..=8).contains(&t.string) && (0..=30).contains(&t.fret))
                })
        }
    }
}

/// Whether `scoreDocSchema` would take it.
pub fn valid(doc: &ScoreDoc) -> bool {
    let m = &doc.meta;
    doc.v == 1
        && (-7..=7).contains(&m.fifths)
        && (1..=16).contains(&m.beats)
        && [2, 4, 8, 16].contains(&m.beat_type)
        && (20..=300).contains(&m.bpm)
        && (0.0..=16.0).contains(&m.pickup)
        && (4..=8).contains(&m.tuning.len())
        && m.tuning.iter().all(|n| (0..=127).contains(n))
        && (0..=12).contains(&m.capo)
        && (1..=MAX_MEASURES).contains(&doc.measures.len())
        && doc.measures.iter().all(|x| x.events.len() <= MAX_EVENTS_PER_MEASURE && x.events.iter().all(valid_event))
}
