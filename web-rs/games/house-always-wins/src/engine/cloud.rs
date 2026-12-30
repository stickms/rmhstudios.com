//! `lib/house-always-wins/cloud.ts`: what a copy of the run is, which of two is kept, and where it is stored. The
//! requests are the page's (`ui/sync.rs`); everything that decides is here.

use std::collections::BTreeMap;

use kit::json::{Loose, Raw};
use serde::{Deserialize, Serialize};

use super::ng::{Meta, RULES, Slot};
use super::save::{Abilities, Run, VERSION};

pub const GAME: &str = "house-always-wins";
pub const PATH: &str = "/api/game-saves/house-always-wins";
/// The three keys the run lives in, and the owner's stamp beside the classic one.
pub const MAIN_KEY: &str = "haw-save-v2";
pub const NGPLUS_KEY: &str = "haw-ngplus-v1";
pub const META_KEY: &str = "haw-meta-v1";
pub const STAMP_KEY: &str = "haw-save-v2::meta";
/// On a room change the account is written at most this often.
pub const ROOM_SYNC_MS: f64 = 120_000.0;
/// `MAX_SAVE_BYTES` of `lib/game-saves/registry.ts`.
pub const MOST_BYTES: usize = 500_000;

pub fn slot_key(slot: Slot) -> &'static str {
    if slot == Slot::NgPlus { NGPLUS_KEY } else { MAIN_KEY }
}

/// A slot as zustand's `persist` writes it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Envelope {
    pub state: Run,
    pub version: f64,
}

impl Envelope {
    pub fn of(run: &Run) -> Self {
        Self { state: run.clone(), version: VERSION }
    }
}

/// The row on the account.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Save {
    pub main: Option<Envelope>,
    pub ngplus: Option<Envelope>,
    pub meta: Option<Meta>,
    /// Milliseconds since 1970 when it was last written; 0 when unknown.
    pub saved_at: f64,
    /// How often "New run" threw a run away. It only goes up.
    pub resets: f64,
}

/// Every field there and of its kind, or no envelope.
pub fn parse_envelope(text: &str) -> Option<Envelope> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct State {
        debt: f64,
        chips: f64,
        keys: f64,
        deaths: f64,
        abilities: BTreeMap<String, bool>,
        flags: BTreeMap<String, bool>,
        visited_rooms: BTreeMap<String, bool>,
        intro_seen: bool,
        checkpoint_room: String,
        checkpoint_id: String,
    }
    #[derive(Deserialize)]
    struct Whole {
        state: State,
        version: f64,
    }
    let whole: Whole = kit::json::read(text)?;
    let s = whole.state;
    let count = |n: f64| n.is_finite() && n >= 0.0;
    if whole.version != VERSION || ![s.debt, s.chips, s.keys, s.deaths].into_iter().all(count) {
        return None;
    }
    let has = |id: &str| s.abilities.get(id) == Some(&true);
    let abilities = Abilities { double_jump: has("doubleJump"), dash: has("dash"), wall_grip: has("wallGrip") };
    Some(Envelope {
        state: Run {
            debt: s.debt,
            chips: s.chips,
            keys: s.keys,
            abilities,
            flags: s.flags,
            intro_seen: s.intro_seen,
            checkpoint_room: s.checkpoint_room,
            checkpoint_id: s.checkpoint_id,
            deaths: s.deaths,
            visited_rooms: s.visited_rooms,
        },
        version: VERSION,
    })
}

/// The New Game+ record, all of it, or none.
pub fn parse_meta(text: &str) -> Option<Meta> {
    #[derive(Deserialize)]
    struct Whole {
        cleared: bool,
        slot: String,
        seed: f64,
        rule: String,
        cycles: f64,
    }
    let m: Whole = kit::json::read(text)?;
    let slot = [Slot::Main, Slot::NgPlus].into_iter().find(|slot| slot.word() == m.slot)?;
    let rule = RULES.into_iter().find(|rule| rule.word() == m.rule)?;
    let whole = |n: f64| n.fract() == 0.0;
    (whole(m.seed) && whole(m.cycles) && m.cycles >= 0.0).then_some(Meta {
        cleared: m.cleared,
        slot,
        seed: m.seed,
        rule,
        cycles: m.cycles,
    })
}

fn resets_of(value: Option<Loose>) -> f64 {
    value.and_then(|v| v.number).filter(|n| n.fract() == 0.0 && *n > 0.0).unwrap_or(0.0)
}

/// A stored payload read back. A section that is there must be valid: one broken slot makes the whole copy unusable.
pub fn parse_save(text: &str) -> Option<Save> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", default)]
    #[derive(Default)]
    struct Whole {
        main: Option<Raw>,
        ngplus: Option<Raw>,
        meta: Option<Raw>,
        saved_at: Option<Loose>,
        resets: Option<Loose>,
    }
    let raw: Whole = kit::json::read(text)?;
    // A `null` is none of it.
    let there = |part: Option<Raw>| part.filter(|raw| raw.0 != "null");
    let section = |part: Option<Raw>| match there(part) {
        None => Some(None),
        Some(raw) => parse_envelope(&raw.0).map(Some),
    };
    let main = section(raw.main)?;
    let ngplus = section(raw.ngplus)?;
    let meta = match there(raw.meta) {
        None => None,
        Some(raw) => Some(parse_meta(&raw.0)?),
    };
    if main.is_none() && ngplus.is_none() {
        return None;
    }
    let saved_at = raw.saved_at.and_then(|v| v.number).filter(|n| *n > 0.0).unwrap_or(0.0);
    Some(Save { main, ngplus, meta, saved_at, resets: resets_of(raw.resets) })
}

fn abilities(run: &Run) -> f64 {
    let a = run.abilities;
    f64::from(u8::from(a.double_jump) + u8::from(a.dash) + u8::from(a.wall_grip))
}

fn rooms(run: &Run) -> f64 {
    run.visited_rooms.values().filter(|&&seen| seen).count() as f64
}

/// What only goes up, over both slots: rooms, keys, abilities, NG+ cycles and resets.
pub fn monotonic(save: &Save) -> [f64; 5] {
    let mut counters = [0.0, 0.0, 0.0, save.meta.map_or(0.0, |m| m.cycles), save.resets];
    for slot in [&save.main, &save.ngplus].into_iter().flatten() {
        counters[0] += rooms(&slot.state);
        counters[1] += slot.state.keys;
        counters[2] += abilities(&slot.state);
    }
    counters
}

pub struct Figures {
    pub slot: Slot,
    pub rooms: f64,
    pub chips: f64,
    pub debt: f64,
    pub keys: f64,
    pub abilities: f64,
    pub cycles: f64,
    pub saved_at: f64,
}

/// What the conflict dialog says about a run.
pub fn figures(save: &Save) -> Figures {
    let on_ng = save.meta.is_some_and(|m| m.slot == Slot::NgPlus) && save.ngplus.is_some();
    let state = if on_ng {
        &save.ngplus
    } else if save.main.is_some() {
        &save.main
    } else {
        &save.ngplus
    };
    let state = state.as_ref().map(|envelope| &envelope.state);
    Figures {
        slot: if on_ng { Slot::NgPlus } else { Slot::Main },
        rooms: state.map_or(0.0, rooms),
        chips: state.map_or(0.0, |s| s.chips),
        debt: state.map_or(0.0, |s| s.debt),
        keys: state.map_or(0.0, |s| s.keys),
        abilities: state.map_or(0.0, abilities),
        cycles: save.meta.map_or(0.0, |m| m.cycles),
        saved_at: save.saved_at,
    }
}

/// The same run, whenever it was written.
pub fn same_run(a: &Save, b: &Save) -> bool {
    a.main == b.main && a.ngplus == b.ngplus && a.meta == b.meta && a.resets == b.resets
}

#[derive(Debug, PartialEq)]
pub enum Choice {
    None,
    Local,
    Cloud,
    /// Each is ahead on something: the player says.
    Conflict,
}

/// `chooseSave` of `lib/game-saves/conflict.ts`.
pub fn choose(local: Option<&Save>, cloud: Option<&Save>) -> Choice {
    let (local, cloud) = match (local, cloud) {
        (None, None) => return Choice::None,
        (None, Some(_)) => return Choice::Cloud,
        (Some(_), None) => return Choice::Local,
        (Some(local), Some(cloud)) => (local, cloud),
    };
    let (a, b) = (monotonic(local), monotonic(cloud));
    let dominates = |a: [f64; 5], b: [f64; 5]| a.iter().zip(b).all(|(&a, b)| a >= b);
    match (dominates(a, b), dominates(b, a)) {
        (true, true) if local.saved_at >= cloud.saved_at => Choice::Local,
        (true, true) => Choice::Cloud,
        (true, false) => Choice::Local,
        (false, true) => Choice::Cloud,
        (false, false) => Choice::Conflict,
    }
}

/// Whose the run in the keys is, when it last moved, and its resets.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Stamp {
    pub owner: Option<String>,
    pub at: f64,
    pub resets: f64,
}

impl Stamp {
    pub fn read(text: Option<&str>) -> Option<Self> {
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Any {
            owner: Option<Raw>,
            at: Option<Loose>,
            resets: Option<Loose>,
        }
        let any: Any = kit::json::read(text?)?;
        Some(Self {
            owner: any.owner.and_then(|raw| kit::json::read(&raw.0)),
            at: any.at.and_then(|v| v.number).unwrap_or(0.0),
            resets: resets_of(any.resets),
        })
    }
}

/// The four keys as this device holds them. A write goes here and to storage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub main: Option<String>,
    pub ngplus: Option<String>,
    pub meta: Option<String>,
    pub stamp: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Local {
    None,
    Corrupt,
    /// Another account's: neither offered nor sent.
    Foreign,
    Run(Box<Save>),
}

impl Device {
    pub fn slot(&self, slot: Slot) -> Option<&str> {
        if slot == Slot::NgPlus { self.ngplus.as_deref() } else { self.main.as_deref() }
    }

    /// `readLocalRun`.
    pub fn run(&self, identity: Option<&str>) -> Local {
        let stamp = Stamp::read(self.stamp.as_deref());
        if let (Some(owner), Some(me)) = (stamp.as_ref().and_then(|s| s.owner.as_deref()), identity)
            && !owner.is_empty()
            && owner != me
        {
            return Local::Foreign;
        }
        let slot = |text: &Option<String>| match text {
            None => Some(None),
            Some(text) => parse_envelope(text).map(Some),
        };
        let (Some(main), Some(ngplus)) = (slot(&self.main), slot(&self.ngplus)) else { return Local::Corrupt };
        if main.is_none() && ngplus.is_none() {
            return Local::None;
        }
        // A record that cannot be read never refuses the slots.
        Local::Run(Box::new(Save {
            main,
            ngplus,
            meta: self.meta.as_deref().and_then(parse_meta),
            saved_at: stamp.as_ref().map_or(0.0, |s| s.at),
            resets: stamp.map_or(0.0, |s| s.resets),
        }))
    }
}

/// The state the store begins with: what the slot holds, merged over the initial one field by field, as zustand does.
/// Another version, or what is no envelope, is the initial state.
pub fn hydrate(text: Option<&str>) -> Run {
    #[derive(Deserialize)]
    struct Kept {
        state: Raw,
        version: f64,
    }
    let Some(kept) = text.and_then(kit::json::read::<Kept>).filter(|kept| kept.version == VERSION) else {
        return Run::default();
    };
    if let Some(run) = kit::json::read::<Run>(&kept.state.0) {
        return run;
    }
    // A field of another kind: the others still count.
    let fields: BTreeMap<String, Raw> = kit::json::read(&kept.state.0).unwrap_or_default();
    let text = |name: &str| fields.get(name).map(|raw| raw.0.as_str());
    let base = Run::default();
    let number = |name: &str| text(name).and_then(kit::json::read::<f64>).unwrap_or(0.0);
    let flags = |name: &str| text(name).and_then(kit::json::read).unwrap_or_default();
    let word = |name: &str, or: String| text(name).and_then(kit::json::read).unwrap_or(or);
    Run {
        debt: number("debt"),
        chips: number("chips"),
        keys: number("keys"),
        deaths: number("deaths"),
        abilities: text("abilities").and_then(kit::json::read).unwrap_or_default(),
        flags: flags("flags"),
        visited_rooms: flags("visitedRooms"),
        intro_seen: text("introSeen").and_then(kit::json::read).unwrap_or(false),
        checkpoint_room: word("checkpointRoom", base.checkpoint_room),
        checkpoint_id: word("checkpointId", base.checkpoint_id),
    }
}
