//! The whole state (`types.ts`), with the names the TypeScript has, and what a new temple begins with (`store.ts`).

use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::data::SOURCES;
pub use super::val::{Extra, Val};

/// A number for each source: by its place in the ladder, and whatever else a save names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    pub all: [f64; 24],
    pub others: Vec<(String, f64)>,
}

/// A source's place in the ladder.
pub fn source_index(id: &str) -> Option<usize> {
    SOURCES.iter().position(|source| source.id.0 == id)
}

impl Counts {
    pub fn of(&self, id: &str) -> f64 {
        match source_index(id) {
            Some(i) => self.all[i],
            None => self.others.iter().find(|(had, _)| had == id).map_or(0.0, |(_, n)| *n),
        }
    }
    pub fn set(&mut self, id: &str, n: f64) {
        match source_index(id) {
            Some(i) => self.all[i] = n,
            None => match self.others.iter_mut().find(|(had, _)| had == id) {
                Some(had) => had.1 = n,
                None => self.others.push((id.to_owned(), n)),
            },
        }
    }
    pub fn values(&self) -> impl Iterator<Item = f64> {
        self.all.iter().copied().chain(self.others.iter().map(|(_, n)| *n))
    }
    pub fn total(&self) -> f64 {
        self.values().fold(0.0, |sum, n| sum + n)
    }
}

impl Serialize for Counts {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(None)?;
        for (source, n) in SOURCES.iter().zip(&self.all) {
            map.serialize_entry(source.id.0, n)?;
        }
        for (id, n) in &self.others {
            map.serialize_entry(id, n)?;
        }
        map.end()
    }
}

/// How many copies a press buys: 1, 10, 100 or `'max'`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BuyQty {
    #[default]
    One,
    Ten,
    Hundred,
    Max,
}

impl BuyQty {
    pub fn of(value: &Val) -> Option<Self> {
        match value {
            Val::Num(n) if *n == 1.0 => Some(Self::One),
            Val::Num(n) if *n == 10.0 => Some(Self::Ten),
            Val::Num(n) if *n == 100.0 => Some(Self::Hundred),
            Val::Str(s) if s == "max" => Some(Self::Max),
            _ => None,
        }
    }
}

impl Serialize for BuyQty {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::One => to.serialize_u32(1),
            Self::Ten => to.serialize_u32(10),
            Self::Hundred => to.serialize_u32(100),
            Self::Max => to.serialize_str("max"),
        }
    }
}

impl<'de> Deserialize<'de> for BuyQty {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = kit::json::Raw::deserialize(from)?;
        super::val::parse(&raw.0).as_ref().and_then(Self::of).ok_or_else(|| serde::de::Error::custom("no quantity"))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bowl {
    pub cooldown: f64,
    pub remaining: f64,
    pub multiplier: f64,
    pub frames: f64,
    pub best_pins: f64,
    pub strikes: f64,
    pub last_pins: f64,
    pub revealed: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Manna {
    pub held: f64,
    pub gathered: f64,
    pub ripening: f64,
    pub kind: String,
    pub revealed: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Plot {
    pub seed: Option<String>,
    pub growth: f64,
    pub age: f64,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Garden {
    pub unlocked: bool,
    pub plots: Vec<Plot>,
    pub known: Vec<String>,
    pub selected: Option<String>,
    pub carry: f64,
    pub soil: String,
    pub soil_cooldown: f64,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choir {
    pub unlocked: bool,
    pub stalls: Vec<Option<String>>,
    pub cooldown: f64,
    pub swaps: f64,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub price: f64,
    pub held: f64,
    pub drift: f64,
    pub history: Vec<f64>,
    #[serde(flatten)]
    pub extra: Extra,
}

/// The market's lines by good, in the order they are written.
#[derive(Clone, Debug, PartialEq)]
pub struct Lines(pub Vec<(String, Line)>);

impl Lines {
    pub fn get(&self, good: &str) -> Option<&Line> {
        self.0.iter().find(|(id, _)| id == good).map(|(_, line)| line)
    }
    pub fn get_mut(&mut self, good: &str) -> Option<&mut Line> {
        self.0.iter_mut().find(|(id, _)| id == good).map(|(_, line)| line)
    }
}

impl Serialize for Lines {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(None)?;
        for (id, line) in &self.0 {
            map.serialize_entry(id, line)?;
        }
        map.end()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exchange {
    pub unlocked: bool,
    pub goods: Lines,
    pub carry: f64,
    pub ledger: f64,
    pub lifetime_profit: f64,
    pub focus: String,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LastPrayer {
    pub prayer: String,
    pub outcome: String,
    pub good: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hours {
    pub unlocked: bool,
    pub mana: f64,
    pub max_mana: f64,
    pub carry: f64,
    pub said: f64,
    pub backfired: f64,
    pub last: Option<LastPrayer>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Halo {
    pub id: f64,
    /// `gilded`, `sable` or `seraphic`.
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub life: f64,
    pub max_life: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Buff {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub jps_multiplier: f64,
    pub touch_multiplier: f64,
    pub remaining: f64,
    pub duration: f64,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sinner {
    pub id: f64,
    pub swallowed: f64,
    pub arrival: f64,
    pub angle: f64,
    pub penitent: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Notice {
    pub id: f64,
    pub at: f64,
    pub icon: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// `gift`, `trophy` or `warn`.
    pub kind: String,
}

/// The report of what happened while the temple was shut.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vigil {
    pub seconds: f64,
    pub joy: f64,
    pub sinner_joy: f64,
    pub manna: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counted: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub efficiency: Option<f64>,
    pub pending: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub joy: f64,
    pub run_joy: f64,
    pub lifetime_joy: f64,
    pub peak_joy: f64,
    pub sources: Counts,
    pub source_levels: Counts,
    pub source_earnings: Counts,
    pub globes: f64,
    pub globes_bought: f64,
    pub bowl: Bowl,
    /// A set, in the order things came into it.
    pub blessings: Vec<String>,
    /// A set.
    pub trophies: Vec<String>,
    pub grace: f64,
    pub grace_spent: f64,
    pub grace_earned: f64,
    /// A set.
    pub legacy: Vec<String>,
    pub ascensions: f64,
    pub keepsakes: Vec<String>,
    pub manna: Manna,
    pub total_touches: f64,
    pub recent_touches: Vec<f64>,
    pub touches_at_open: f64,
    pub halos: Vec<Halo>,
    pub halo_timer: f64,
    pub halos_caught: f64,
    pub buffs: Vec<Buff>,
    pub halo_streak: f64,
    pub rapture: f64,
    pub sinners: Vec<Sinner>,
    pub sinners_struck: f64,
    pub sinner_harvest: f64,
    pub garden: Garden,
    pub choir: Choir,
    pub exchange: Exchange,
    pub hours: Hours,
    pub last_tick: f64,
    pub last_saved: f64,
    pub opened_at: f64,
    pub playtime: f64,
    pub run_playtime: f64,
    pub vigil: Vigil,
    /// `dawn` or `vespers`.
    pub theme: String,
    /// `named` or `scientific`.
    pub number_format: String,
    pub sound_enabled: bool,
    pub music_volume: f64,
    pub sfx_volume: f64,
    pub steward_enabled: bool,
    pub steward_timer: f64,
    pub confirm_ascend: bool,
    pub reduced_flourish: bool,
    pub tab: String,
    pub blessing_filter: String,
    pub buy_qty: BuyQty,
    pub level_mode: bool,
    pub show_ascend_dialog: bool,
    pub show_vigil_dialog: bool,
    pub show_manna_dialog: bool,
    pub show_reset_dialog: bool,
    pub show_bowl: bool,
    pub initialized: bool,
    pub notices: Vec<Notice>,
    /// The next id a halo, a Sinner or a notice gets (`ids.ts`). One for the page, not for the save.
    #[serde(skip)]
    pub next_id: f64,
    /// Time gathered toward the next look at the trophies (`tick.ts`).
    #[serde(skip)]
    pub audit_carry: f64,
}

impl State {
    pub fn next_id(&mut self) -> f64 {
        let id = self.next_id;
        self.next_id += 1.0;
        id
    }

    /// Never gives `id` again.
    pub fn reserve_id(&mut self, id: f64) {
        if id.is_finite() && id >= self.next_id {
            self.next_id = id.floor() + 1.0;
        }
    }

    /// `createInitialState()`.
    pub fn new(now: f64) -> Self {
        Self {
            joy: 0.0,
            run_joy: 0.0,
            lifetime_joy: 0.0,
            peak_joy: 0.0,
            sources: Counts::default(),
            source_levels: Counts::default(),
            source_earnings: Counts::default(),
            globes: 1.0,
            globes_bought: 0.0,
            bowl: super::minigames::create_bowl(),
            blessings: Vec::new(),
            trophies: Vec::new(),
            grace: 0.0,
            grace_spent: 0.0,
            grace_earned: 0.0,
            legacy: Vec::new(),
            ascensions: 0.0,
            keepsakes: Vec::new(),
            manna: super::minigames::create_manna(),
            total_touches: 0.0,
            recent_touches: Vec::new(),
            touches_at_open: 0.0,
            halos: Vec::new(),
            halo_timer: 90.0,
            halos_caught: 0.0,
            buffs: Vec::new(),
            halo_streak: 0.0,
            rapture: 0.0,
            sinners: Vec::new(),
            sinners_struck: 0.0,
            sinner_harvest: 0.0,
            garden: super::minigames::create_garden(),
            choir: super::minigames::create_choir(),
            exchange: super::minigames::create_exchange(),
            hours: super::minigames::create_hours(),
            last_tick: now,
            last_saved: now,
            opened_at: now,
            playtime: 0.0,
            run_playtime: 0.0,
            vigil: Vigil::default(),
            theme: "dawn".into(),
            number_format: "named".into(),
            sound_enabled: true,
            music_volume: 0.35,
            sfx_volume: 0.5,
            steward_enabled: false,
            steward_timer: 5.0,
            confirm_ascend: true,
            reduced_flourish: false,
            tab: "temple".into(),
            blessing_filter: "all".into(),
            buy_qty: BuyQty::One,
            level_mode: false,
            show_ascend_dialog: false,
            show_vigil_dialog: false,
            show_manna_dialog: false,
            show_reset_dialog: false,
            show_bowl: false,
            initialized: false,
            notices: Vec::new(),
            next_id: 1.0,
            audit_carry: 0.0,
        }
    }

    pub fn has_blessing(&self, id: &str) -> bool {
        self.blessings.iter().any(|had| had == id)
    }
    pub fn has_trophy(&self, id: &str) -> bool {
        self.trophies.iter().any(|had| had == id)
    }
    pub fn has_legacy(&self, id: &str) -> bool {
        self.legacy.iter().any(|had| had == id)
    }

    /// Adds to the set.
    pub fn add_trophy(&mut self, id: &str) {
        if !self.has_trophy(id) {
            self.trophies.push(id.to_owned());
        }
    }

    pub fn notice(&mut self, now: f64, icon: &str, title: &str, body: Option<&str>, kind: &str) {
        let id = self.next_id();
        self.notices.push(Notice {
            id,
            at: now,
            icon: icon.into(),
            title: title.into(),
            body: body.map(str::to_owned),
            kind: kind.into(),
        });
    }
}
