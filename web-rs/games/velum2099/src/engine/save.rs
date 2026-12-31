//! The campaign's save (`story/StorySave.ts`), under the key and names React reads and writes.

use std::collections::BTreeMap;
use std::fmt;

use kit::json::Raw;
use serde::de::Visitor;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub const SAVE_KEY: &str = "velum2099_story_save_v1";
pub const BEST_KEY: &str = "neurodrive_best_credits";

/// What a choice stored: `true` or `"sell"`.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Flag(bool),
    Word(String),
    Number(f64),
}

impl Val {
    /// From a table, where a flag is written `true`.
    pub fn of(written: &str) -> Self {
        match written.trim_matches('"') {
            "true" => Self::Flag(true),
            "false" => Self::Flag(false),
            word => Self::Word(word.to_owned()),
        }
    }
}

impl Serialize for Val {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Flag(flag) => to.serialize_bool(*flag),
            Self::Word(word) => to.serialize_str(word),
            Self::Number(n) => to.serialize_f64(*n),
        }
    }
}

impl<'de> Deserialize<'de> for Val {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any;
        impl Visitor<'_> for Any {
            type Value = Val;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a flag, a word or a number")
            }
            fn visit_bool<E>(self, flag: bool) -> Result<Val, E> {
                Ok(Val::Flag(flag))
            }
            fn visit_str<E>(self, word: &str) -> Result<Val, E> {
                Ok(Val::Word(word.to_owned()))
            }
            fn visit_u64<E>(self, n: u64) -> Result<Val, E> {
                Ok(Val::Number(n as f64))
            }
            fn visit_i64<E>(self, n: i64) -> Result<Val, E> {
                Ok(Val::Number(n as f64))
            }
            fn visit_f64<E>(self, n: f64) -> Result<Val, E> {
                Ok(Val::Number(n))
            }
        }
        from.deserialize_any(Any)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FactionRep {
    pub static_saints: i32,
    pub morrow_syn: i32,
    pub redline_choir: i32,
    pub police_grid: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Data {
    pub version: i32,
    pub started_at: f64,
    pub updated_at: f64,
    pub current_act: i32,
    pub current_mission_id: Option<String>,
    pub completed_mission_ids: Vec<String>,
    pub unlocked_mission_ids: Vec<String>,
    pub credits_earned_story: i64,
    pub evidence_fragments: Vec<String>,
    pub vela_integrity: i32,
    pub neurodrive_alert: i32,
    pub faction_rep: FactionRep,
    pub choices: BTreeMap<String, Val>,
    pub endings_unlocked: Vec<String>,
    pub unlocked_palettes: Vec<String>,
    pub unlocked_skins: Vec<String>,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            version: 1,
            started_at: 0.0,
            updated_at: 0.0,
            current_act: 1,
            current_mission_id: None,
            completed_mission_ids: Vec::new(),
            unlocked_mission_ids: Vec::new(),
            credits_earned_story: 0,
            evidence_fragments: Vec::new(),
            vela_integrity: 30,
            neurodrive_alert: 10,
            faction_rep: FactionRep::default(),
            choices: BTreeMap::new(),
            endings_unlocked: Vec::new(),
            unlocked_palettes: Vec::new(),
            unlocked_skins: Vec::new(),
        }
    }
}

/// Each field of a stored save by itself: one that cannot be read is the fresh one, and the rest stay.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    version: Option<Raw>,
    started_at: Option<Raw>,
    updated_at: Option<Raw>,
    current_act: Option<Raw>,
    current_mission_id: Option<Raw>,
    completed_mission_ids: Option<Raw>,
    unlocked_mission_ids: Option<Raw>,
    credits_earned_story: Option<Raw>,
    evidence_fragments: Option<Raw>,
    vela_integrity: Option<Raw>,
    neurodrive_alert: Option<Raw>,
    faction_rep: Option<Raw>,
    choices: Option<Raw>,
    endings_unlocked: Option<Raw>,
    unlocked_palettes: Option<Raw>,
    unlocked_skins: Option<Raw>,
}

fn take<T: serde::de::DeserializeOwned>(into: &mut T, from: Option<Raw>) {
    if let Some(value) = from.and_then(|raw| kit::json::read(&raw.0)) {
        *into = value;
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Save {
    pub data: Data,
    /// A campaign has been begun.
    pub exists: bool,
    /// To be written.
    #[serde(skip)]
    pub dirty: bool,
}

impl Save {
    pub fn load(text: Option<&str>) -> Self {
        let Some(s) = text.and_then(kit::json::read::<Stored>) else { return Self::default() };
        let mut d = Data::default();
        take(&mut d.version, s.version);
        take(&mut d.started_at, s.started_at);
        take(&mut d.updated_at, s.updated_at);
        take(&mut d.current_act, s.current_act);
        take(&mut d.current_mission_id, s.current_mission_id);
        take(&mut d.completed_mission_ids, s.completed_mission_ids);
        take(&mut d.unlocked_mission_ids, s.unlocked_mission_ids);
        take(&mut d.credits_earned_story, s.credits_earned_story);
        take(&mut d.evidence_fragments, s.evidence_fragments);
        take(&mut d.vela_integrity, s.vela_integrity);
        take(&mut d.neurodrive_alert, s.neurodrive_alert);
        take(&mut d.faction_rep, s.faction_rep);
        // `kit::json` does not guess at what a value is, so each is asked in turn.
        let mut choices: BTreeMap<String, Raw> = BTreeMap::new();
        take(&mut choices, s.choices);
        for (key, raw) in choices {
            let value = kit::json::read(&raw.0)
                .map(Val::Flag)
                .or_else(|| kit::json::read(&raw.0).map(Val::Word))
                .or_else(|| kit::json::read(&raw.0).map(Val::Number));
            d.choices.extend(value.map(|v| (key, v)));
        }
        take(&mut d.endings_unlocked, s.endings_unlocked);
        take(&mut d.unlocked_palettes, s.unlocked_palettes);
        take(&mut d.unlocked_skins, s.unlocked_skins);
        Self { data: d, exists: true, dirty: false }
    }

    pub fn start_new(&mut self, first: &str) {
        self.data = Data::default();
        self.data.current_mission_id = Some(first.to_owned());
        add(&mut self.data.unlocked_mission_ids, first);
        self.exists = true;
        self.dirty = true;
    }

    pub fn is_completed(&self, id: &str) -> bool {
        self.data.completed_mission_ids.iter().any(|m| m == id)
    }
    pub fn is_unlocked(&self, id: &str) -> bool {
        self.data.unlocked_mission_ids.iter().any(|m| m == id)
    }
    pub fn flag(&self, key: &str) -> bool {
        self.data.choices.get(key) == Some(&Val::Flag(true))
    }

    pub fn set_current(&mut self, id: &str, act: i32) {
        if self.is_completed(id) {
            return;
        }
        self.data.current_mission_id = Some(id.to_owned());
        self.data.current_act = act;
        self.dirty = true;
    }
    pub fn add_evidence(&mut self, id: &str) {
        add(&mut self.data.evidence_fragments, id);
    }
    pub fn add_credits(&mut self, n: i64) {
        self.data.credits_earned_story = (self.data.credits_earned_story + n).max(0);
    }
    pub fn adjust_vela(&mut self, delta: i32) {
        self.data.vela_integrity = (self.data.vela_integrity + delta).clamp(0, 100);
    }
    pub fn adjust_alert(&mut self, delta: i32) {
        self.data.neurodrive_alert = (self.data.neurodrive_alert + delta).clamp(0, 100);
    }
    pub fn adjust_reps(&mut self, by: &super::tables::Reps) {
        let r = &mut self.data.faction_rep;
        for (value, delta) in [
            (&mut r.static_saints, by.static_saints),
            (&mut r.morrow_syn, by.morrow_syn),
            (&mut r.redline_choir, by.redline_choir),
            (&mut r.police_grid, by.police_grid),
        ] {
            *value = (*value + delta).clamp(-100, 100);
        }
    }
    pub fn unlock_palette(&mut self, name: &str) {
        add(&mut self.data.unlocked_palettes, name);
    }
    pub fn unlock_skin(&mut self, name: &str) {
        add(&mut self.data.unlocked_skins, name);
    }
    pub fn unlock_ending(&mut self, id: &str) {
        add(&mut self.data.endings_unlocked, id);
    }

    pub fn complete_mission(&mut self, id: &str, next: &[&str]) {
        add(&mut self.data.completed_mission_ids, id);
        for n in next {
            add(&mut self.data.unlocked_mission_ids, n);
        }
        if let Some(first) = next.first()
            && !self.is_completed(first)
        {
            self.data.current_mission_id = Some((*first).to_owned());
        }
        self.dirty = true;
    }
}

fn add(list: &mut Vec<String>, id: &str) {
    if !id.is_empty() && !list.iter().any(|x| x == id) {
        list.push(id.to_owned());
    }
}
