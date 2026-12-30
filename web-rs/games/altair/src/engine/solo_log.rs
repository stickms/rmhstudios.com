//! `solo/solo-log.ts`. A log goes to the server as `kit::json::write` of [`SoloLog`], which writes a whole `f64` as a
//! whole number, as `JSON.stringify` does.

use kit::json::{self, Raw};
use serde::{Deserialize, Serialize};

use super::data;
use super::dmath::jround;
use super::run_log::{MAX_LOG_NUMBERS, MAX_RUN_STEPS};
use super::types::Rec;

pub const SOLO_LOG_VERSION: f64 = 1.0;
pub const SEV_INPUT: f64 = 0.0;
pub const SEV_PICK: f64 = 1.0;
pub const SEV_REROLL: f64 = 2.0;
pub const SEV_BANISH: f64 = 3.0;
pub const SEV_VIEWPORT: f64 = 4.0;
pub const MIN_VIEWPORT: f64 = 200.0;
pub const MAX_VIEWPORT: f64 = 6144.0;
pub const KEY_UP: u32 = 1;
pub const KEY_DOWN: u32 = 2;
pub const KEY_LEFT: u32 = 4;
pub const KEY_RIGHT: u32 = 8;

/// `META_STAT_KEYS`.
pub fn meta_stat_keys() -> &'static [&'static str] {
    &[
        "armor",
        "hpRegen",
        "maxHpPercent",
        "mightPercent",
        "moveSpeedPercent",
        "pickupRange",
        "growthPercent",
        "luckPercent",
        "pierce",
        "attackSpeedPercent",
    ]
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoloLoadout {
    pub rerolls: f64,
    pub banishes: f64,
    pub revival: f64,
    pub extra_choice: bool,
    pub catalyst_affinity: f64,
    pub greed: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<Rec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heat: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoloEnd {
    Dead,
    Victory,
    Quit,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoloLog {
    pub v: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sim: Option<f64>,
    pub seed: f64,
    pub class_id: String,
    pub double_time: bool,
    pub loadout: SoloLoadout,
    pub vw: f64,
    pub vh: f64,
    pub steps: f64,
    pub end: SoloEnd,
    pub ev: Vec<f64>,
}

#[derive(Clone, Copy, Debug)]
pub enum SoloEventKind {
    Input { mdx: f64, mdy: f64, keys: u32 },
    Pick { choice: usize },
    Reroll,
    Banish { index: usize },
    Viewport { w: f64, h: f64 },
}

#[derive(Clone, Copy, Debug)]
pub struct SoloEvent {
    pub tick: u32,
    pub kind: SoloEventKind,
}

/// A stick component as the log stores it (and the sim uses it). No `-0`: JSON has none.
pub fn quantise_stick(v: f64) -> f64 {
    jround(v * 100.0).clamp(-100.0, 100.0) + 0.0
}

pub fn clamp_viewport(n: f64) -> f64 {
    let n = jround(n);
    let n = if n == 0.0 || n.is_nan() { MIN_VIEWPORT } else { n };
    n.clamp(MIN_VIEWPORT, MAX_VIEWPORT)
}

#[derive(Clone, Debug, Default)]
pub struct SoloRecorder {
    pub ev: Vec<f64>,
    pub overflow: bool,
    pub last_tick: u32,
    pub last_vw: f64,
    pub last_vh: f64,
    /// The last input written.
    pub last_input: Option<(f64, f64, u32)>,
}

impl SoloRecorder {
    pub fn new(vw: f64, vh: f64) -> Self {
        Self { last_vw: vw, last_vh: vh, ..Self::default() }
    }

    fn push(&mut self, tick: u32, rest: &[f64]) {
        if self.overflow {
            return;
        }
        if self.ev.len() + rest.len() + 1 > MAX_LOG_NUMBERS {
            self.overflow = true;
            return;
        }
        self.ev.push(f64::from(tick) - f64::from(self.last_tick));
        self.ev.extend_from_slice(rest);
        self.last_tick = tick;
    }

    /// Repeats are not logged. The input before the first is (0, 0, none).
    pub fn input(&mut self, tick: u32, mdx: f64, mdy: f64, keys: u32) {
        if (mdx, mdy, keys) == self.last_input.unwrap_or((0.0, 0.0, 0)) {
            return;
        }
        self.last_input = Some((mdx, mdy, keys));
        self.push(tick, &[SEV_INPUT, mdx, mdy, f64::from(keys)]);
    }
    pub fn pick(&mut self, tick: u32, choice: usize) {
        self.push(tick, &[SEV_PICK, choice as f64]);
    }
    pub fn reroll(&mut self, tick: u32) {
        self.push(tick, &[SEV_REROLL]);
    }
    pub fn banish(&mut self, tick: u32, index: usize) {
        self.push(tick, &[SEV_BANISH, index as f64]);
    }
    pub fn viewport(&mut self, tick: u32, w: f64, h: f64) {
        if w == self.last_vw && h == self.last_vh {
            return;
        }
        self.last_vw = w;
        self.last_vh = h;
        self.push(tick, &[SEV_VIEWPORT, w, h]);
    }
}

// ---- Decoding and checking ----------------------------------------------------

/// The fields of an object, the last of a name winning.
struct Object(Vec<(String, Raw)>);

impl<'de> Deserialize<'de> for Object {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> serde::de::Visitor<'de> for All {
            type Value = Object;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(self, mut map: M) -> Result<Object, M::Error> {
                let mut all: Vec<(String, Raw)> = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, Raw>()? {
                    match all.iter_mut().find(|(had, _)| *had == key) {
                        Some(slot) => slot.1 = value,
                        None => all.push((key, value)),
                    }
                }
                Ok(Object(all))
            }
        }
        from.deserialize_map(All)
    }
}

impl Object {
    fn read(text: &str) -> Option<Self> {
        json::read(text)
    }
    fn get<T: serde::de::DeserializeOwned>(&self, name: &str) -> Option<T> {
        self.0.iter().find(|(had, _)| had == name).and_then(|(_, raw)| json::read(&raw.0))
    }
    fn has(&self, name: &str) -> bool {
        self.0.iter().any(|(had, _)| had == name)
    }
    fn int(&self, name: &str) -> Option<f64> {
        self.get::<f64>(name).filter(|v| v.fract() == 0.0)
    }
    /// A whole number from 0 to `max`.
    fn level(&self, name: &str, max: f64) -> Option<f64> {
        self.int(name).filter(|v| *v >= 0.0 && *v <= max)
    }
}

/// `checkLoadout`.
fn check_loadout(text: &Object) -> Option<SoloLoadout> {
    let stats = if text.has("stats") {
        let mut stats = Rec::default();
        for (key, raw) in text.get::<Object>("stats")?.0 {
            let key = meta_stat_keys().iter().copied().find(|had| *had == key)?;
            let value = json::read::<f64>(&raw.0).filter(|v| *v >= 0.0 && *v <= 1000.0)?;
            stats.set(key, value);
        }
        Some(stats)
    } else {
        None
    };
    Some(SoloLoadout {
        rerolls: text.level("rerolls", 20.0)?,
        banishes: text.level("banishes", 20.0)?,
        revival: text.level("revival", 10.0)?,
        extra_choice: text.get("extraChoice")?,
        catalyst_affinity: text.level("catalystAffinity", 20.0)?,
        greed: text.level("greed", 20.0)?,
        stats,
        heat: if text.has("heat") { Some(text.level("heat", data::WAVES.heat_max)?) } else { None },
    })
}

/// `checkSoloLog`, from the JSON. Err is the TypeScript's reason.
pub fn check_solo_log(raw: &str) -> Result<(SoloLog, Vec<SoloEvent>), &'static str> {
    let log = Object::read(raw).ok_or("log is not an object")?;
    if log.get::<f64>("v") != Some(SOLO_LOG_VERSION) {
        return Err("unsupported log version");
    }
    let sim = if log.has("sim") {
        Some(log.int("sim").filter(|v| *v >= 1.0 && *v <= 1_000_000.0).ok_or("bad sim version")?)
    } else {
        None
    };
    let seed = log.int("seed").filter(|v| *v >= 0.0 && *v < 4_294_967_296.0).ok_or("bad seed")?;
    let class_id: String = log
        .get("classId")
        .filter(|id: &String| !id.is_empty() && id.encode_utf16().count() <= 64)
        .ok_or("bad class")?;
    let double_time: bool = log.get("doubleTime").ok_or("bad doubleTime")?;
    let loadout = log.get::<Object>("loadout").and_then(|l| check_loadout(&l)).ok_or("bad loadout")?;
    let side = |name: &str| log.int(name).filter(|v| *v >= MIN_VIEWPORT && *v <= MAX_VIEWPORT);
    let (vw, vh) = side("vw").zip(side("vh")).ok_or("bad viewport")?;
    let steps = log
        .int("steps")
        .filter(|v| *v >= 1.0 && *v <= f64::from(MAX_RUN_STEPS))
        .ok_or("run length out of bounds")?;
    let end: SoloEnd = log.get("end").ok_or("bad end")?;
    let items: Vec<Raw> =
        log.get::<Vec<Raw>>("ev").filter(|ev| ev.len() <= MAX_LOG_NUMBERS).ok_or("event log too long")?;
    let ev: Vec<Option<f64>> = items.iter().map(|raw| json::read::<f64>(&raw.0)).collect();
    let int = |i: usize| ev.get(i).copied().flatten().filter(|v| v.fract() == 0.0);

    let mut events = Vec::new();
    let mut tick = 0.0;
    let mut i = 0;
    while i < ev.len() {
        let (Some(dt), Some(kind)) = (int(i).filter(|v| *v >= 0.0), int(i + 1)) else { return Err("malformed event") };
        tick += dt;
        if tick > steps {
            return Err("event after the end of the run");
        }
        let (kind, length) = if kind == SEV_INPUT {
            let (Some(mdx), Some(mdy), Some(keys)) =
                (int(i + 2), int(i + 3), int(i + 4).filter(|k| *k >= 0.0 && *k <= 15.0))
            else {
                return Err("bad input event");
            };
            if mdx.abs() > 100.0 || mdy.abs() > 100.0 || mdx * mdx + mdy * mdy > 10_200.0 {
                return Err("input outside the unit circle");
            }
            (SoloEventKind::Input { mdx: mdx + 0.0, mdy: mdy + 0.0, keys: keys as u32 }, 5)
        } else if kind == SEV_PICK {
            let choice = int(i + 2).filter(|c| *c >= 0.0 && *c <= 7.0).ok_or("bad pick event")?;
            (SoloEventKind::Pick { choice: choice as usize }, 3)
        } else if kind == SEV_REROLL {
            (SoloEventKind::Reroll, 2)
        } else if kind == SEV_BANISH {
            let index = int(i + 2).filter(|c| *c >= 0.0 && *c <= 7.0).ok_or("bad banish event")?;
            (SoloEventKind::Banish { index: index as usize }, 3)
        } else if kind == SEV_VIEWPORT {
            let fits = |i| int(i).filter(|v| *v >= MIN_VIEWPORT && *v <= MAX_VIEWPORT);
            let (w, h) = fits(i + 2).zip(fits(i + 3)).ok_or("bad viewport event")?;
            (SoloEventKind::Viewport { w, h }, 4)
        } else {
            return Err("unknown event type");
        };
        events.push(SoloEvent { tick: tick as u32, kind });
        i += length;
    }
    if i != ev.len() {
        return Err("truncated event");
    }
    let ev = ev.into_iter().map(|v| v.unwrap_or(0.0)).collect();
    let log =
        SoloLog { v: SOLO_LOG_VERSION, sim, seed, class_id, double_time, loadout, vw, vh, steps, end, ev };
    Ok((log, events))
}
