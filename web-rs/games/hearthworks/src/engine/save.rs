//! The save format (`engine/save/format.ts`, `city-schema.ts`, `crime-schema.ts`): "HWLD", a version byte, then the
//! world as JSON. It opens what the TypeScript opens, migrations included, and refuses what it refuses.
//!
//! Every object is read as its names and their texts (a name said twice is its last, as `JSON.parse` has it), and each
//! rule of the schema is asked of them here: nothing derived reads a save.

use std::collections::BTreeMap;

use kit::data::Text;
use kit::json::{self, Raw};
use serde::de::DeserializeOwned;

use super::city_cells::{DEFAULT_TAX_RATE, cell_utility, cell_zone, create_city, empty_stats};
use super::crime::new_arms;
use super::data::milestone;
use super::ids::*;
use super::types::*;

const MAGIC: [u8; 4] = *b"HWLD";
/// 2 added the city, 3 its tax rate and event. Older saves still open.
pub const SAVE_VERSION: u8 = 3;
const OLDEST_SAVE_VERSION: u8 = 1;
const MAX_SAVE_BYTES: usize = 8 * 1024 * 1024;
const MAX_SAFE: i64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SaveError {
    TooLarge,
    NotASave,
    Version(u8),
    Corrupted,
    Invalid,
}

impl SaveError {
    /// The TypeScript's words for it.
    pub fn message(self) -> String {
        match self {
            Self::TooLarge => "save is too large".to_owned(),
            Self::NotASave => "not a Hearthworks save".to_owned(),
            Self::Version(v) => format!("unsupported save version {v}"),
            Self::Corrupted => "save data is corrupted".to_owned(),
            Self::Invalid => "save data is invalid".to_owned(),
        }
    }
}

pub fn encode_world(world: &World) -> Option<Vec<u8>> {
    let body = json::write(world)?;
    let mut out = MAGIC.to_vec();
    out.push(SAVE_VERSION);
    out.extend_from_slice(body.as_bytes());
    Some(out)
}

pub fn decode_world(bytes: &[u8]) -> Result<World, SaveError> {
    if bytes.len() > MAX_SAVE_BYTES {
        return Err(SaveError::TooLarge);
    }
    if bytes.len() < MAGIC.len() + 2 || bytes[..4] != MAGIC {
        return Err(SaveError::NotASave);
    }
    let version = bytes[4];
    if !(OLDEST_SAVE_VERSION..=SAVE_VERSION).contains(&version) {
        return Err(SaveError::Version(version));
    }
    let text = String::from_utf8_lossy(&bytes[5..]);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if !is_json(text) {
        return Err(SaveError::Corrupted);
    }
    object(text).and_then(|w| world(w, version)).ok_or(SaveError::Invalid)
}

/// Whether `JSON.parse` would take it (the reader goes past what it does not need without looking).
fn is_json(text: &str) -> bool {
    let b = text.as_bytes();
    let mut at = 0;
    let mut open: Vec<u8> = Vec::new();
    let space = |at: &mut usize| {
        while matches!(b.get(*at), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            *at += 1;
        }
    };
    let string = |at: &mut usize| -> bool {
        if b.get(*at) != Some(&b'"') {
            return false;
        }
        *at += 1;
        while let Some(&c) = b.get(*at) {
            *at += 1;
            match c {
                b'"' => return true,
                b'\\' => match b.get(*at) {
                    Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => *at += 1,
                    Some(b'u') => {
                        if !b.get(*at + 1..*at + 5).is_some_and(|d| d.iter().all(u8::is_ascii_hexdigit)) {
                            return false;
                        }
                        *at += 5;
                    }
                    _ => return false,
                },
                0..0x20 => return false,
                _ => {}
            }
        }
        false
    };
    let digits = |at: &mut usize| {
        let from = *at;
        while b.get(*at).is_some_and(u8::is_ascii_digit) {
            *at += 1;
        }
        *at > from
    };
    let number = |at: &mut usize| -> bool {
        if b.get(*at) == Some(&b'-') {
            *at += 1;
        }
        if b.get(*at) == Some(&b'0') {
            *at += 1;
        } else if !digits(at) {
            return false;
        }
        if b.get(*at) == Some(&b'.') {
            *at += 1;
            if !digits(at) {
                return false;
            }
        }
        if matches!(b.get(*at), Some(b'e' | b'E')) {
            *at += 1;
            if matches!(b.get(*at), Some(b'+' | b'-')) {
                *at += 1;
            }
            if !digits(at) {
                return false;
            }
        }
        true
    };
    // `"name":`, before a value in an object.
    let name = |at: &mut usize| {
        space(at);
        if !string(at) {
            return false;
        }
        space(at);
        let colon = b.get(*at) == Some(&b':');
        *at += 1;
        colon
    };
    loop {
        // A value.
        space(&mut at);
        match b.get(at) {
            Some(&c @ (b'{' | b'[')) => {
                at += 1;
                space(&mut at);
                let close = if c == b'{' { b'}' } else { b']' };
                if b.get(at) == Some(&close) {
                    at += 1;
                } else {
                    open.push(close);
                    if c == b'{' && !name(&mut at) {
                        return false;
                    }
                    continue;
                }
            }
            Some(b'"') => {
                if !string(&mut at) {
                    return false;
                }
            }
            Some(b'-' | b'0'..=b'9') => {
                if !number(&mut at) {
                    return false;
                }
            }
            _ => match ["true", "false", "null"].iter().find(|w| b[at.min(b.len())..].starts_with(w.as_bytes())) {
                Some(word) => at += word.len(),
                None => return false,
            },
        }
        // What follows it: more of what is open, or its end.
        loop {
            space(&mut at);
            let Some(&close) = open.last() else { return at == b.len() };
            match b.get(at) {
                Some(&c) if c == close => {
                    open.pop();
                    at += 1;
                }
                Some(b',') => {
                    at += 1;
                    if close == b'}' && !name(&mut at) {
                        return false;
                    }
                    break;
                }
                _ => return false,
            }
        }
    }
}

type Object = BTreeMap<String, Raw>;

fn read<T: DeserializeOwned>(raw: &Raw) -> Option<T> {
    json::read(&raw.0)
}
fn object(text: &str) -> Option<Object> {
    json::read(text)
}
fn as_object(raw: &Raw) -> Option<Object> {
    read(raw)
}
fn as_array(raw: &Raw) -> Option<Vec<Raw>> {
    read(raw)
}
fn as_string(raw: &Raw) -> Option<String> {
    read(raw)
}
fn as_num(raw: &Raw) -> Option<f64> {
    // Nothing is written back as -0.
    read::<f64>(raw).map(|v| if v == 0.0 { 0.0 } else { v })
}
/// `z.number().int()`: whole, and no larger than script counts exactly.
fn as_int(raw: &Raw) -> Option<i64> {
    as_num(raw).filter(|v| v.fract() == 0.0 && v.abs() <= MAX_SAFE as f64).map(|v| v as i64)
}
fn is_null(raw: &Raw) -> bool {
    raw.0 == "null"
}

fn int(o: &Object, k: &str) -> Option<i64> {
    as_int(o.get(k)?)
}
fn within(o: &Object, k: &str, min: i64, max: i64) -> Option<i64> {
    int(o, k).filter(|v| (min..=max).contains(v))
}
fn count(o: &Object, k: &str) -> Option<i64> {
    within(o, k, 0, MAX_SAFE)
}
fn num(o: &Object, k: &str) -> Option<f64> {
    as_num(o.get(k)?)
}
fn string(o: &Object, k: &str) -> Option<String> {
    as_string(o.get(k)?)
}
fn array(o: &Object, k: &str) -> Option<Vec<Raw>> {
    as_array(o.get(k)?)
}

/// `.default(d)`: left out is `d`; anything else must be right, `null` included.
fn or<T>(o: &Object, k: &str, or: T, read: impl FnOnce(&Raw) -> Option<T>) -> Option<T> {
    match o.get(k) {
        None => Some(or),
        Some(raw) => read(raw),
    }
}
/// `.nullable()`: there, and either `null` or right.
fn nullable<T>(o: &Object, k: &str, read: impl FnOnce(&Raw) -> Option<T>) -> Option<Option<T>> {
    let raw = o.get(k)?;
    if is_null(raw) { Some(None) } else { read(raw).map(Some) }
}
/// `z.string().min(1).max(64)`, counted as script counts.
fn short_string(text: String) -> Option<String> {
    (1..=64).contains(&text.encode_utf16().count()).then_some(text)
}

fn all<T>(items: Vec<Raw>, most: usize, one: impl Fn(&Raw) -> Option<T>) -> Option<Vec<T>> {
    if items.len() > most {
        return None;
    }
    items.iter().map(one).collect()
}
fn word<T>(of: impl Fn(&str) -> Option<T>) -> impl Fn(&Raw) -> Option<T> {
    move |raw| of(&as_string(raw)?)
}

/// `z.partialRecord`: only known names.
fn record<K: Ord, V>(
    raw: &Raw,
    key: impl Fn(&str) -> Option<K>,
    value: impl Fn(&Raw) -> Option<V>,
) -> Option<BTreeMap<K, V>> {
    as_object(raw)?.iter().map(|(k, v)| Some((key(k)?, value(v)?))).collect()
}
fn as_count(raw: &Raw) -> Option<i64> {
    as_int(raw).filter(|&v| v >= 0)
}

/// Roads used to be buildings: they become road tiles of a city (`migrateToCity`). Buildings that are no roads are
/// left for the schema; a city that cannot take the tiles leaves everything as it was.
fn migrate_to_city(w: &mut Object) -> Option<()> {
    let Some(size) = int(w, "size").filter(|s| (1..=4096).contains(s)) else { return Some(()) };
    let (Some(buildings), Some(terrain)) = (array(w, "buildings"), array(w, "terrain")) else { return Some(()) };
    let road = |b: &Raw| as_object(b).filter(|b| string(b, "kind").as_deref() == Some("road"));
    let has_roads = buildings.iter().any(|b| road(b).is_some());
    if w.contains_key("city") && !has_roads {
        return Some(());
    }
    let mut city = match w.get("city").filter(|c| !is_null(c)) {
        Some(city) => as_object(city)?,
        None => object(&json::write(&create_city(size))?)?,
    };
    let Some(mut cells) = array(&city, "cells").filter(|c| c.len() as i64 == size * size) else { return Some(()) };
    let mut rest = Vec::new();
    let mut laid = 0;
    for b in &buildings {
        let Some(e) = road(b) else {
            rest.push(b.0.as_str());
            continue;
        };
        let (Some(x), Some(z)) = (int(&e, "x"), int(&e, "z")) else { continue };
        if x < 0 || z < 0 || x >= size || z >= size {
            continue;
        }
        let i = (z * size + x) as usize;
        let ground = terrain.get(i).and_then(as_string);
        if !matches!(ground.as_deref(), Some("grass" | "sand")) || cells[i].0 != "0" {
            continue;
        }
        cells[i] = Raw("1".to_owned());
        laid += 1;
    }
    let texts = |all: &[&str]| Raw(["[", &all.join(","), "]"].concat());
    if laid > 0 {
        // `roadCount++`, which counts `true` as 1 and `null` as 0.
        let had = match city.get("roadCount")?.0.as_str() {
            "true" => 1.0,
            "false" | "null" => 0.0,
            _ => num(&city, "roadCount")?,
        };
        city.insert("roadCount".to_owned(), Raw(json::write(&(had + f64::from(laid)))?));
    }
    city.insert("cells".to_owned(), texts(&cells.iter().map(|c| c.0.as_str()).collect::<Vec<_>>()));
    city.insert("dirty".to_owned(), Raw("true".to_owned()));
    let city = city.iter().map(|(k, v)| Some([json::write(k)?, v.0.clone()].join(":"))).collect::<Option<Vec<_>>>()?;
    w.insert("buildings".to_owned(), texts(&rest));
    w.insert("city".to_owned(), Raw(["{", &city.join(","), "}"].concat()));
    Some(())
}

fn building(raw: &Raw) -> Option<Building> {
    let o = as_object(raw)?;
    let storage = match o.get("storage") {
        None => None,
        Some(raw) => Some(record(raw, ItemId::of, as_count)?),
    };
    Some(Building {
        id: int(&o, "id")?,
        kind: BuildingId::of(&string(&o, "kind")?)?,
        x: int(&o, "x")?,
        z: int(&o, "z")?,
        rot: within(&o, "rot", 0, 3)?,
        storage,
    })
}

fn crop(raw: &Raw) -> Option<Crop> {
    let o = as_object(raw)?;
    Some(Crop {
        id: int(&o, "id")?,
        kind: CropId::of(&string(&o, "kind")?)?,
        x: int(&o, "x")?,
        z: int(&o, "z")?,
        planted_tick: int(&o, "plantedTick")?,
    })
}

fn path_step(raw: &Raw) -> Option<PathStep> {
    let o = as_object(raw)?;
    Some(PathStep { x: int(&o, "x")?, z: int(&o, "z")?, kind: MoveKind::of(&string(&o, "kind")?)? })
}

/// The walking of a customer or a farmhand; a save from before they walked has only x and z.
fn mover(o: &Object) -> Option<Mover> {
    let (x, z) = (num(o, "x")?, num(o, "z")?);
    let goal = |k: &str| match o.get(k) {
        None => Some(None),
        Some(_) => nullable(o, k, as_int),
    };
    Some(Mover {
        x,
        z,
        from_x: or(o, "fromX", super::math::round(x) as i64, as_int)?,
        from_z: or(o, "fromZ", super::math::round(z) as i64, as_int)?,
        path: or(o, "path", Vec::new(), |p| all(as_array(p)?, 2048, path_step))?,
        leg: or(o, "leg", 0, as_count)?,
        goal_x: goal("goalX")?,
        goal_z: goal("goalZ")?,
        stop_within: or(o, "stopWithin", 0, as_count)?,
        yaw: or(o, "yaw", 0.0, as_num)?,
    })
}

fn npc(raw: &Raw) -> Option<Npc> {
    let o = as_object(raw)?;
    let mover = mover(&o)?;
    let tx = super::math::round(mover.x) as i64;
    let tz = super::math::round(mover.z) as i64;
    (string(&o, "kind")? == "customer").then_some(())?;
    Some(Npc {
        id: int(&o, "id")?,
        kind: Text("customer"),
        want: ItemId::of(&string(&o, "want")?)?,
        qty: within(&o, "qty", 1, 99)?,
        patience: int(&o, "patience")?,
        look: SkinId::of(&string(&o, "look")?)?,
        mode: or(&o, "mode", CustomerMode::Waiting, word(CustomerMode::of))?,
        stall_id: or(&o, "stallId", 0, as_int)?,
        service_x: or(&o, "serviceX", tx, as_int)?,
        service_z: or(&o, "serviceZ", tz, as_int)?,
        gate_x: or(&o, "gateX", tx, as_int)?,
        gate_z: or(&o, "gateZ", tz, as_int)?,
        stuck: or(&o, "stuck", 0, as_int)?,
        mover,
    })
}

fn task(raw: &Raw) -> Option<Task> {
    let o = as_object(raw)?;
    Some(Task { kind: TaskKind::of(&string(&o, "kind")?)?, x: int(&o, "x")?, z: int(&o, "z")? })
}

fn avoid(raw: &Raw) -> Option<Avoid> {
    let o = as_object(raw)?;
    Some(Avoid { x: int(&o, "x")?, z: int(&o, "z")?, until: int(&o, "until")? })
}

fn worker(raw: &Raw) -> Option<Worker> {
    let o = as_object(raw)?;
    (string(&o, "role")? == "farmer").then_some(())?;
    Some(Worker {
        mover: mover(&o)?,
        id: int(&o, "id")?,
        owner_id: short_string(string(&o, "ownerId")?)?,
        role: Text("farmer"),
        home_x: int(&o, "homeX")?,
        home_z: int(&o, "homeZ")?,
        last_crop: nullable(&o, "lastCrop", word(CropId::of))?,
        next_act_tick: int(&o, "nextActTick")?,
        next_wage_tick: int(&o, "nextWageTick")?,
        state: or(&o, "state", WorkerState::Home, word(WorkerState::of))?,
        task: match o.get("task") {
            None => None,
            Some(_) => nullable(&o, "task", task)?,
        },
        work_left: or(&o, "workLeft", 0, as_int)?,
        stuck: or(&o, "stuck", 0, as_int)?,
        avoid: or(&o, "avoid", Vec::new(), |a| all(as_array(a)?, 32, avoid))?,
    })
}

fn officer(raw: &Raw) -> Option<Officer> {
    let o = as_object(raw)?;
    let m = as_object(o.get("mover")?)?;
    let walking = Mover {
        x: num(&m, "x")?,
        z: num(&m, "z")?,
        from_x: int(&m, "fromX")?,
        from_z: int(&m, "fromZ")?,
        path: all(array(&m, "path")?, 1024, path_step)?,
        leg: count(&m, "leg")?,
        goal_x: nullable(&m, "goalX", as_int)?,
        goal_z: nullable(&m, "goalZ", as_int)?,
        stop_within: count(&m, "stopWithin")?,
        yaw: num(&m, "yaw")?,
    };
    Some(Officer {
        id: int(&o, "id")?,
        kind: OfficerKind::of(&string(&o, "kind")?)?,
        hp: int(&o, "hp")?,
        weapon: WeaponId::of(&string(&o, "weapon")?)?,
        mover: walking,
        target: nullable(&o, "target", |t| short_string(as_string(t)?))?,
        mode: OfficerMode::of(&string(&o, "mode")?)?,
        gate_x: int(&o, "gateX")?,
        gate_z: int(&o, "gateZ")?,
        mag: count(&o, "mag")?,
        ready_at: int(&o, "readyAt")?,
        reload_done_at: int(&o, "reloadDoneAt")?,
        next_plan_tick: int(&o, "nextPlanTick")?,
        plan_fails: count(&o, "planFails")?,
        arrest_at: int(&o, "arrestAt")?,
        leave_since: int(&o, "leaveSince")?,
        fired_tick: int(&o, "firedTick")?,
        aim: num(&o, "aim")?,
    })
}

fn arms(raw: &Raw) -> Option<Arms> {
    let o = as_object(raw)?;
    let gun = |raw: &Raw| {
        let g = as_object(raw)?;
        Some(Gun { mag: count(&g, "mag")?, reserve: count(&g, "reserve")? })
    };
    Some(Arms {
        equipped: nullable(&o, "equipped", word(WeaponId::of))?,
        guns: record(o.get("guns")?, WeaponId::of, gun)?,
        ready_at: int(&o, "readyAt")?,
        reload_done_at: int(&o, "reloadDoneAt")?,
        last_shot_tick: int(&o, "lastShotTick")?,
        last_hit_tick: int(&o, "lastHitTick")?,
        downed_until: int(&o, "downedUntil")?,
    })
}

fn player(raw: &Raw) -> Option<Player> {
    let o = as_object(raw)?;
    let skin = word(SkinId::of);
    Some(Player {
        id: short_string(string(&o, "id")?)?,
        x: num(&o, "x")?,
        z: num(&o, "z")?,
        money: count(&o, "money")?,
        inventory: record(o.get("inventory")?, ItemId::of, as_count)?,
        skin: or(&o, "skin", SkinId::Citizen, &skin)?,
        owned_skins: or(&o, "ownedSkins", vec![SkinId::Citizen], |a| all(as_array(a)?, usize::MAX, &skin))?,
        hp: or(&o, "hp", 100, |v| as_int(v).filter(|v| (0..=1000).contains(v)))?,
        heat: or(&o, "heat", 0, |v| as_int(v).filter(|v| (0..=100).contains(v)))?,
        arms: or(&o, "arms", new_arms(), arms)?,
    })
}

fn stats(raw: &Raw) -> Option<Stats> {
    let o = as_object(raw)?;
    let n = |k: &str| or(&o, k, 0, as_count);
    let percent = |k: &str, d: i64| or(&o, k, d, |v| as_int(v).filter(|v| (0..=100).contains(v)));
    Some(Stats {
        population: n("population")?,
        housing: n("housing")?,
        jobs: n("jobs")?,
        workforce: n("workforce")?,
        home_lots: n("homeLots")?,
        markets: n("markets")?,
        workshops: n("workshops")?,
        parks: n("parks")?,
        level3: n("level3")?,
        roads: n("roads")?,
        connected_roads: n("connectedRoads")?,
        power_supply: n("powerSupply")?,
        power_demand: n("powerDemand")?,
        water_supply: n("waterSupply")?,
        water_demand: n("waterDemand")?,
        power_cover: percent("powerCover", 100)?,
        water_cover: percent("waterCover", 100)?,
        happiness: percent("happiness", 50)?,
        demand_homes: percent("demandHomes", 0)?,
        demand_market: percent("demandMarket", 0)?,
        demand_workshop: percent("demandWorkshop", 0)?,
        tax: n("tax")?,
        trade: n("trade")?,
        upkeep: n("upkeep")?,
        net: or(&o, "net", 0, as_int)?,
    })
}

fn event(raw: &Raw) -> Option<ActiveEvent> {
    let o = as_object(raw)?;
    let id = CityEventId::of(&string(&o, "id")?)?;
    let days_left = within(&o, "daysLeft", 1, id.def().days)?;
    Some(ActiveEvent { id, since: count(&o, "since")?, days_left })
}

fn city(raw: &Raw, version: u8) -> Option<City> {
    let mut o = as_object(raw)?;
    // Version 2 → 3 (`migrateCityToV3`).
    if version < 3 {
        o.entry("taxRate".to_owned()).or_insert_with(|| Raw(DEFAULT_TAX_RATE.to_string()));
        o.entry("event".to_owned()).or_insert_with(|| Raw("null".to_owned()));
    }
    let cell = |raw: &Raw| {
        let c = as_int(raw).filter(|c| (0..=255).contains(c))?;
        // Utility codes stop at the last utility, and a level needs a zone.
        let real = ((c >> 5) & 7 == 0 || cell_utility(c).is_some()) && ((c >> 3) & 3 == 0 || cell_zone(c).is_some());
        real.then_some(c)
    };
    let id = |raw: &Raw| as_string(raw).filter(|id| milestone(id).is_some());
    Some(City {
        cells: all(array(&o, "cells")?, usize::MAX, cell)?,
        flags: all(array(&o, "flags")?, usize::MAX, |f| as_int(f).filter(|f| (0..=7).contains(f)))?,
        road_count: count(&o, "roadCount")?,
        dirty: or(&o, "dirty", true, read::<bool>)?,
        population: count(&o, "population")?,
        peak_population: count(&o, "peakPopulation")?,
        day: count(&o, "day")?,
        reached: all(array(&o, "reached")?, 64, id)?,
        claimed: all(array(&o, "claimed")?, 64, id)?,
        tax_rate: within(&o, "taxRate", 0, 20)?,
        event: nullable(&o, "event", event)?,
        stats: or(&o, "stats", empty_stats(), stats)?,
    })
}

fn world(mut w: Object, version: u8) -> Option<World> {
    migrate_to_city(&mut w)?;
    within(&w, "version", 1, 3)?;
    let size = within(&w, "size", MIN_WORLD_SIZE, MAX_WORLD_SIZE)?;
    let terrain = all(array(&w, "terrain")?, usize::MAX, word(TerrainKind::of))?;
    let height = all(array(&w, "height")?, usize::MAX, |h| as_int(h).filter(|h| (0..=MAX_LEVEL).contains(h)))?;
    let city = match w.get("city") {
        None => create_city(size),
        Some(raw) => city(raw, version)?,
    };
    let tiles = (size * size) as usize;
    if terrain.len() != tiles || height.len() != tiles || city.cells.len() != tiles || city.flags.len() != tiles {
        return None;
    }
    let players = as_object(w.get("players")?)?
        .iter()
        .map(|(k, v)| Some((short_string(k.clone())?, player(v)?)))
        .collect::<Option<_>>()?;
    Some(World {
        version: 3,
        seed: count(&w, "seed")?,
        size,
        tick: count(&w, "tick")?,
        acc_ms: num(&w, "accMs").filter(|&v| v >= 0.0)?,
        rng: count(&w, "rng")?,
        next_id: within(&w, "nextId", 1, MAX_SAFE)?,
        terrain,
        height,
        buildings: all(array(&w, "buildings")?, usize::MAX, building)?,
        crops: all(array(&w, "crops")?, usize::MAX, crop)?,
        players,
        officers: or(&w, "officers", Vec::new(), |a| all(as_array(a)?, 16, officer))?,
        foraged: or(&w, "foraged", BTreeMap::new(), |r| record(r, |k| Some(k.to_owned()), as_int))?,
        npcs: or(&w, "npcs", Vec::new(), |a| all(as_array(a)?, usize::MAX, npc))?,
        workers: or(&w, "workers", Vec::new(), |a| all(as_array(a)?, usize::MAX, worker))?,
        city,
    })
}

#[cfg(test)]
mod tests {
    use super::is_json;

    #[test]
    fn only_json_is_json() {
        for good in ["{}", "[]", " { \"a\" : [1, -0.5e+2, true, null, \"\\u00e9\"] } ", "0", "\"\""] {
            assert!(is_json(good), "{good}");
        }
        for bad in ["", "{", "{a:1}", "[1,]", "{\"a\":1,}", "01", "1.", "+1", "\"\\x\"", "\"\n\"", "[1][", "nul"] {
            assert!(!is_json(bad), "{bad}");
        }
    }
}
