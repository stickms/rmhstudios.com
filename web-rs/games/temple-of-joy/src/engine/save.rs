//! Saving, loading, the old game's saves, and which of two saves stands (`persistence.ts`, `lib/game-saves`).
//!
//! What React wrote is read, and what this writes React reads. A value of the wrong kind, which only a hand can put
//! there, is read as if it were not there.

use serde::Serialize;

use super::minigames::{
    BOWL_BOOST_SECONDS, BOWL_COOLDOWN_SECONDS, BOWL_MAX_MULTIPLIER, BOWL_PINS, GARDEN_SIZE, create_bowl, create_choir,
    create_exchange, create_garden, create_hours, create_manna, empty_plot, max, min,
};
use super::numbers::{fmt, fmt_count, format_duration, js_num, to_fixed};
use super::rules::{MAX_GLOBES, grace_earned};
use super::state::*;
use super::val::{Val, parse};

/// The key in the browser's storage. Unchanged since version 2.
pub const LOCAL_KEY: &str = "temple_of_joy_save_v2";
/// Whose the local copy is, and when it was written: `{ "owner": …, "at": … }`.
pub const META_KEY: &str = "temple_of_joy_save_v2::meta";
/// The account's copy: GET gives `{ "saveData": … }`, POST takes it, DELETE empties it.
pub const ENDPOINT: &str = "/api/temple-of-joy/save";
pub const SAVE_VERSION: u32 = 3;
/// How often it saves while the player is there.
pub const AUTOSAVE_INTERVAL_MS: u32 = 30_000;
/// Saves once this long after the last press or key.
pub const IDLE_SAVE_MS: u32 = 15_000;
/// The account is not written more often than this.
pub const MIN_SERVER_GAP_MS: f64 = 10_000.0;

/// A save, in the order `stateToSave` writes it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveData<'a> {
    version: u32,
    joy: f64,
    run_joy: f64,
    lifetime_joy: f64,
    peak_joy: f64,
    sources: &'a Counts,
    source_levels: &'a Counts,
    source_earnings: &'a Counts,
    globes: f64,
    globes_bought: f64,
    bowl: &'a Bowl,
    blessings: &'a [String],
    trophies: &'a [String],
    grace: f64,
    grace_spent: f64,
    grace_earned: f64,
    legacy: &'a [String],
    ascensions: f64,
    keepsakes: &'a [String],
    manna: &'a Manna,
    total_touches: f64,
    halos_caught: f64,
    halo_streak: f64,
    rapture: f64,
    sinners: &'a [Sinner],
    sinners_struck: f64,
    sinner_harvest: f64,
    buffs: &'a [Buff],
    garden: &'a Garden,
    choir: &'a Choir,
    exchange: &'a Exchange,
    hours: &'a Hours,
    last_saved: f64,
    playtime: f64,
    run_playtime: f64,
    theme: &'a str,
    number_format: &'a str,
    sound_enabled: bool,
    music_volume: f64,
    sfx_volume: f64,
    steward_enabled: bool,
    confirm_ascend: bool,
    reduced_flourish: bool,
    buy_qty: BuyQty,
}

impl State {
    /// `stateToSave`, as its JSON.
    pub fn save_text(&self, at: f64) -> String {
        let s = self;
        let save = SaveData {
            version: SAVE_VERSION,
            joy: s.joy,
            run_joy: s.run_joy,
            lifetime_joy: s.lifetime_joy,
            peak_joy: s.peak_joy,
            sources: &s.sources,
            source_levels: &s.source_levels,
            source_earnings: &s.source_earnings,
            globes: s.globes,
            globes_bought: s.globes_bought,
            bowl: &s.bowl,
            blessings: &s.blessings,
            trophies: &s.trophies,
            grace: s.grace,
            grace_spent: s.grace_spent,
            grace_earned: s.grace_earned,
            legacy: &s.legacy,
            ascensions: s.ascensions,
            keepsakes: &s.keepsakes,
            manna: &s.manna,
            total_touches: s.total_touches,
            halos_caught: s.halos_caught,
            halo_streak: s.halo_streak,
            rapture: s.rapture,
            sinners: &s.sinners,
            sinners_struck: s.sinners_struck,
            sinner_harvest: s.sinner_harvest,
            buffs: &s.buffs,
            garden: &s.garden,
            choir: &s.choir,
            exchange: &s.exchange,
            hours: &s.hours,
            last_saved: at,
            playtime: s.playtime,
            run_playtime: s.run_playtime,
            theme: &s.theme,
            number_format: &s.number_format,
            sound_enabled: s.sound_enabled,
            music_volume: s.music_volume,
            sfx_volume: s.sfx_volume,
            steward_enabled: s.steward_enabled,
            confirm_ascend: s.confirm_ascend,
            reduced_flourish: s.reduced_flourish,
            buy_qty: s.buy_qty,
        };
        kit::json::write(&save).unwrap_or_default()
    }

    /// `saveToState`: takes a version 2 or 3 save over this state. What a save does not hold stays.
    pub fn save_to_state(&mut self, save: &Val, now: f64) {
        let num = |name: &str| Val::num(save.get(name));
        let base = State::new(now);
        self.joy = num("joy");
        self.run_joy = num("runJoy");
        self.lifetime_joy = num("lifetimeJoy");
        self.peak_joy = num("peakJoy");
        self.sources = counts(save.get("sources"));
        self.source_levels = counts(save.get("sourceLevels"));
        self.source_earnings = counts(save.get("sourceEarnings"));
        // A version 2 save has no globes: the one every temple starts with.
        let globes = num("globes").floor();
        self.globes = max(1.0, min(MAX_GLOBES, if globes == 0.0 { 1.0 } else { globes }));
        self.globes_bought = max(0.0, num("globesBought").floor());
        self.bowl = revive_bowl(save.get("bowl"));
        self.blessings = set(save.get("blessings"));
        self.trophies = set(save.get("trophies"));
        self.grace = num("grace");
        self.grace_spent = num("graceSpent");
        self.grace_earned = num("graceEarned");
        self.legacy = set(save.get("legacy"));
        self.ascensions = num("ascensions");
        self.keepsakes = strings(save.get("keepsakes"));
        self.manna = revive_manna(save.get("manna"));
        self.total_touches = num("totalTouches");
        self.halos_caught = num("halosCaught");
        self.halo_streak = num("haloStreak");
        self.rapture = max(0.0, min(3.0, num("rapture")));
        self.sinners = revive_sinners(save.get("sinners"));
        for i in 0..self.sinners.len() {
            self.reserve_id(self.sinners[i].id);
        }
        self.sinners_struck = num("sinnersStruck");
        self.sinner_harvest = num("sinnerHarvest");
        self.buffs = revive_buffs(save.get("buffs"));
        self.garden = revive_garden(save.get("garden"));
        self.choir = revive_choir(save.get("choir"));
        self.exchange = revive_exchange(save.get("exchange"));
        self.hours = revive_hours(save.get("hours"));
        self.last_saved = match num("lastSaved") {
            0.0 => now,
            at => at,
        };
        self.playtime = num("playtime");
        self.run_playtime = num("runPlaytime");
        self.theme = text(save.get("theme"), &base.theme);
        self.number_format = text(save.get("numberFormat"), &base.number_format);
        self.sound_enabled = flag(save.get("soundEnabled"), true);
        self.music_volume = clamp01(save.get("musicVolume"), base.music_volume);
        self.sfx_volume = clamp01(save.get("sfxVolume"), base.sfx_volume);
        self.steward_enabled = flag(save.get("stewardEnabled"), false);
        self.confirm_ascend = flag(save.get("confirmAscend"), true);
        self.reduced_flourish = flag(save.get("reducedFlourish"), false);
        self.buy_qty = save.get("buyQty").and_then(BuyQty::of).unwrap_or_default();
    }

    /// `migrateV1`: the old game's time, as Grace on the new curve.
    fn migrate_v1(&mut self, old: &Val) {
        let num = |name: &str| Val::num(old.get(name));
        let equivalent = num("lifetimeHappiness") / 1_000.0;
        let grace = max(grace_earned(equivalent), num("prestigeCount") * 2.0 + num("ascensionCount") * 25.0);
        self.grace = grace;
        self.grace_earned = grace;
        self.ascensions = num("prestigeCount");
        self.playtime = num("totalPlaytime");
        self.total_touches = num("totalClicks");
        let is = |name: &str, what: &str| old.get(name).and_then(Val::string) == Some(what);
        self.theme = if is("theme", "light") { "dawn" } else { "vespers" }.into();
        self.number_format = if is("numberFormat", "scientific") { "scientific" } else { "named" }.into();
        self.sound_enabled = flag(old.get("soundEnabled"), true);
        self.music_volume = clamp01(old.get("musicVolume"), 0.35);
        self.sfx_volume = clamp01(old.get("sfxVolume"), 0.5);
    }

    /// `readSave`: takes whatever a save is over this state. False, and nothing changed, for what is none.
    pub fn read_save(&mut self, raw: &Val, now: f64) -> bool {
        match kind_of(raw) {
            Some(Kind::Current) => self.save_to_state(raw, now),
            Some(Kind::First) => self.migrate_v1(raw),
            None => return false,
        }
        true
    }

    /// `exportSave`: the save as a code to copy.
    pub fn export_code(&self, now: f64) -> String {
        base64(self.save_text(now).as_bytes())
    }

    /// `importSave`, taken over this state.
    pub fn import(&mut self, code: &str, now: f64) -> bool {
        let read = unbase64(code.trim()).and_then(|bytes| String::from_utf8(bytes).ok()).and_then(|t| parse(&t));
        read.is_some_and(|raw| self.read_save(&raw, now))
    }
}

enum Kind {
    /// Version 2 or 3.
    Current,
    First,
}

fn kind_of(raw: &Val) -> Option<Kind> {
    if matches!(raw.get("version").and_then(Val::number), Some(v) if v == 2.0 || v == 3.0) {
        // A version alone is no temple.
        let arrays = ["blessings", "trophies", "legacy", "keepsakes", "buffs", "sinners"];
        let temple = raw.get("joy").and_then(Val::number).is_some()
            && matches!(raw.get("sources"), Some(Val::Obj(_)))
            && arrays.iter().all(|k| matches!(raw.get(k), None | Some(Val::Arr(_))));
        return temple.then_some(Kind::Current);
    }
    matches!(raw.get("lifetimeHappiness"), Some(Val::Num(_))).then_some(Kind::First)
}

/// What the cloud save makes of a stored payload (`templeSave.parse`): a current save as it is, the old game's as a
/// current one, anything else nothing.
pub fn parse_save(text: &str, now: f64) -> Option<Val> {
    let raw = parse(text)?;
    match kind_of(&raw)? {
        Kind::Current => Some(raw),
        Kind::First => {
            let mut state = State::new(now);
            state.migrate_v1(&raw);
            parse(&state.save_text(now))
        }
    }
}

// ── Reading the parts ───────────────────────────────────────────────────────────────────────────────────────────────

fn text(value: Option<&Val>, other: &str) -> String {
    value.and_then(Val::string).unwrap_or(other).to_owned()
}

fn flag(value: Option<&Val>, other: bool) -> bool {
    match value {
        Some(Val::Bool(b)) => *b,
        _ => other,
    }
}

fn clamp01(value: Option<&Val>, missing: f64) -> f64 {
    let v = match value {
        None | Some(Val::Null) => missing,
        value => Val::num(value),
    };
    max(0.0, min(1.0, v))
}

/// A field a spread leaves at `other` when it is not there.
fn number(of: &Val, name: &str, other: f64) -> f64 {
    match of.get(name) {
        None => other,
        value => Val::num(value),
    }
}

fn counts(value: Option<&Val>) -> Counts {
    let mut out = Counts::default();
    for (id, n) in value.map_or(&[][..], Val::pairs) {
        out.set(id, Val::num(Some(n)));
    }
    out
}

fn strings(value: Option<&Val>) -> Vec<String> {
    value.map_or(&[][..], Val::items).iter().filter_map(Val::string).map(str::to_owned).collect()
}

/// `new Set(list)`.
fn set(value: Option<&Val>) -> Vec<String> {
    let mut all = strings(value);
    let mut seen = std::collections::BTreeSet::new();
    all.retain(|id| seen.insert(id.clone()));
    all
}

fn object(value: Option<&Val>) -> Option<&Val> {
    value.filter(|v| matches!(v, Val::Obj(_)))
}

/// Both clocks are held to their ceilings: a save is a text a player can edit.
fn revive_bowl(saved: Option<&Val>) -> Bowl {
    let base = create_bowl();
    let Some(s) = object(saved) else { return base };
    let num = |name: &str| Val::num(s.get(name));
    let remaining = max(0.0, min(BOWL_BOOST_SECONDS, num("remaining")));
    let multiplier = match num("multiplier") {
        0.0 => 1.0,
        m => m,
    };
    let pins = |name: &str| max(0.0, min(BOWL_PINS, num(name).floor()));
    Bowl {
        cooldown: max(0.0, min(BOWL_COOLDOWN_SECONDS, num("cooldown"))),
        remaining,
        multiplier: if remaining > 0.0 { max(1.0, min(BOWL_MAX_MULTIPLIER, multiplier)) } else { 1.0 },
        frames: max(0.0, num("frames").floor()),
        best_pins: pins("bestPins"),
        strikes: max(0.0, num("strikes").floor()),
        last_pins: pins("lastPins"),
        revealed: match s.get("revealed") {
            None | Some(Val::Null) => false,
            Some(Val::Bool(b)) => *b,
            Some(Val::Num(n)) => *n != 0.0,
            Some(Val::Str(t)) => !t.is_empty(),
            Some(_) => true,
        },
        extra: s.others(&[
            "cooldown",
            "remaining",
            "multiplier",
            "frames",
            "bestPins",
            "strikes",
            "lastPins",
            "revealed",
        ]),
    }
}

fn revive_manna(saved: Option<&Val>) -> Manna {
    let base = create_manna();
    let Some(s) = object(saved) else { return base };
    Manna {
        held: number(s, "held", base.held),
        gathered: number(s, "gathered", base.gathered),
        ripening: number(s, "ripening", base.ripening),
        kind: text(s.get("kind"), &base.kind),
        revealed: flag(s.get("revealed"), base.revealed),
        extra: s.others(&["held", "gathered", "ripening", "kind", "revealed"]),
    }
}

fn revive_sinners(saved: Option<&Val>) -> Vec<Sinner> {
    saved
        .map_or(&[][..], Val::items)
        .iter()
        .filter(|s| matches!(s, Val::Obj(_)))
        .map(|s| Sinner {
            id: Val::num(s.get("id")),
            swallowed: Val::num(s.get("swallowed")),
            arrival: Val::num(s.get("arrival")),
            angle: Val::num(s.get("angle")),
            penitent: flag(s.get("penitent"), false),
            extra: s.others(&["id", "swallowed", "arrival", "angle", "penitent"]),
        })
        .collect()
}

fn revive_buffs(saved: Option<&Val>) -> Vec<Buff> {
    saved
        .map_or(&[][..], Val::items)
        .iter()
        .filter(|b| matches!(b, Val::Obj(_)))
        .map(|b| Buff {
            id: text(b.get("id"), ""),
            name: text(b.get("name"), ""),
            icon: text(b.get("icon"), ""),
            jps_multiplier: number(b, "jpsMultiplier", 1.0),
            touch_multiplier: number(b, "touchMultiplier", 1.0),
            remaining: Val::num(b.get("remaining")),
            duration: Val::num(b.get("duration")),
            extra: b.others(&["id", "name", "icon", "jpsMultiplier", "touchMultiplier", "remaining", "duration"]),
        })
        .collect()
}

/// A text that may be `null`, and is `other` when it is not there.
fn nullable(of: &Val, name: &str, other: Option<String>) -> Option<String> {
    match of.get(name) {
        None => other,
        Some(value) => value.string().map(str::to_owned),
    }
}

/// An older garden may have fewer beds: it is brought up to the full 36.
fn revive_garden(saved: Option<&Val>) -> Garden {
    let base = create_garden();
    let Some(s) = object(saved) else { return base };
    let mut plots = base.plots;
    for (bed, plot) in plots.iter_mut().zip(s.get("plots").map_or(&[][..], Val::items).iter().take(GARDEN_SIZE)) {
        if matches!(plot, Val::Obj(_)) {
            let empty = empty_plot();
            *bed = Plot {
                seed: nullable(plot, "seed", empty.seed),
                growth: number(plot, "growth", empty.growth),
                age: number(plot, "age", empty.age),
                extra: plot.others(&["seed", "growth", "age"]),
            };
        }
    }
    Garden {
        unlocked: flag(s.get("unlocked"), base.unlocked),
        plots,
        known: match s.get("known") {
            Some(Val::Arr(_)) => strings(s.get("known")),
            _ => base.known,
        },
        selected: nullable(s, "selected", base.selected),
        carry: number(s, "carry", base.carry),
        soil: text(s.get("soil"), &base.soil),
        soil_cooldown: number(s, "soilCooldown", base.soil_cooldown),
        extra: s.others(&["unlocked", "plots", "known", "selected", "carry", "soil", "soilCooldown"]),
    }
}

fn revive_choir(saved: Option<&Val>) -> Choir {
    let base = create_choir();
    let Some(s) = object(saved) else { return base };
    Choir {
        unlocked: flag(s.get("unlocked"), base.unlocked),
        stalls: match s.get("stalls") {
            Some(Val::Arr(all)) => all.iter().map(|v| v.string().map(str::to_owned)).collect(),
            _ => base.stalls,
        },
        cooldown: number(s, "cooldown", base.cooldown),
        swaps: number(s, "swaps", base.swaps),
        extra: s.others(&["unlocked", "stalls", "cooldown", "swaps"]),
    }
}

/// A line the save has replaces the new one whole; a good it has not stays new.
fn revive_exchange(saved: Option<&Val>) -> Exchange {
    let base = create_exchange();
    let Some(s) = object(saved) else { return base };
    let mut goods = base.goods;
    for (id, line) in s.get("goods").map_or(&[][..], Val::pairs) {
        let line = Line {
            price: Val::num(line.get("price")),
            held: Val::num(line.get("held")),
            drift: Val::num(line.get("drift")),
            history: line.get("history").map_or(&[][..], Val::items).iter().map(|v| Val::num(Some(v))).collect(),
            extra: line.others(&["price", "held", "drift", "history"]),
        };
        match goods.get_mut(id) {
            Some(had) => *had = line,
            None => goods.0.push((id.clone(), line)),
        }
    }
    Exchange {
        unlocked: flag(s.get("unlocked"), base.unlocked),
        goods,
        carry: number(s, "carry", base.carry),
        ledger: number(s, "ledger", base.ledger),
        lifetime_profit: number(s, "lifetimeProfit", base.lifetime_profit),
        focus: text(s.get("focus"), &base.focus),
        extra: s.others(&["unlocked", "goods", "carry", "ledger", "lifetimeProfit", "focus"]),
    }
}

fn revive_hours(saved: Option<&Val>) -> Hours {
    let base = create_hours();
    let Some(s) = object(saved) else { return base };
    Hours {
        unlocked: flag(s.get("unlocked"), base.unlocked),
        mana: number(s, "mana", base.mana),
        max_mana: number(s, "maxMana", base.max_mana),
        carry: number(s, "carry", base.carry),
        said: number(s, "said", base.said),
        backfired: number(s, "backfired", base.backfired),
        last: object(s.get("last")).map(|l| LastPrayer {
            prayer: text(l.get("prayer"), ""),
            outcome: text(l.get("outcome"), ""),
            good: flag(l.get("good"), false),
        }),
        extra: s.others(&["unlocked", "mana", "maxMana", "carry", "said", "backfired", "last"]),
    }
}

// ── Two saves ───────────────────────────────────────────────────────────────────────────────────────────────────────

/// The counters an honest temple only adds to.
pub fn counters(save: &Val) -> [f64; 11] {
    let num = |name: &str| Val::num(save.get(name));
    let levels = save.get("sourceLevels").map_or(&[][..], Val::pairs);
    [
        num("lifetimeJoy"),
        num("playtime"),
        num("totalTouches"),
        num("ascensions"),
        num("graceEarned"),
        num("graceSpent"),
        num("halosCaught"),
        num("sinnersStruck"),
        Val::num(save.get("manna").and_then(|m| m.get("gathered"))),
        save.get("trophies").map_or(0.0, |t| t.items().len() as f64),
        levels.iter().fold(0.0, |sum, (_, n)| sum + Val::num(Some(n))),
    ]
}

/// Which of the two copies is played, or that the player must say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    None,
    Local,
    Cloud,
    Conflict,
}

/// `chooseSave` of `lib/game-saves/conflict.ts`, on two saves `parse_save` gave. `meta_at` is when the local copy's
/// note says it was written, which stands in for a save without a time of its own.
pub fn choose(local: Option<&Val>, cloud: Option<&Val>, meta_at: f64) -> Choice {
    let (l, c) = match (local, cloud) {
        (None, None) => return Choice::None,
        (None, Some(_)) => return Choice::Cloud,
        (Some(_), None) => return Choice::Local,
        (Some(l), Some(c)) => (l, c),
    };
    let (a, b) = (counters(l), counters(c));
    let local_ahead = a.iter().zip(&b).all(|(a, b)| a >= b);
    let cloud_ahead = b.iter().zip(&a).all(|(b, a)| b >= a);
    let at = |save: &Val| match Val::num(save.get("lastSaved")) {
        own if own > 0.0 => own,
        _ => meta_at,
    };
    match (local_ahead, cloud_ahead) {
        (true, true) if at(l) >= at(c) => Choice::Local,
        (true, true) => Choice::Cloud,
        (true, false) => Choice::Local,
        (false, true) => Choice::Cloud,
        (false, false) => Choice::Conflict,
    }
}

/// Whether the local copy may be read by `identity`: a guest's is anyone's, another account's is nobody else's.
pub fn local_is_mine(owner: Option<&str>, identity: Option<&str>) -> bool {
    match (owner, identity) {
        (Some(owner), Some(identity)) => owner.is_empty() || identity.is_empty() || owner == identity,
        _ => true,
    }
}

/// The figures a player picks a save by. The words around them are the screen's (`save-summary-joy`, "{{joy}} joy, all
/// time"; `time-in-temple`; `sources-owned`; `ascensions`; `trophies-earned`).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub saved_at: f64,
    pub joy: String,
    pub time: String,
    pub sources: String,
    pub ascensions: String,
    pub trophies: String,
}

pub fn summarize(save: &Val) -> Summary {
    let num = |name: &str| Val::num(save.get(name));
    let format = save.get("numberFormat").and_then(Val::string).unwrap_or("named");
    let sources = save.get("sources").map_or(&[][..], Val::pairs);
    Summary {
        saved_at: num("lastSaved"),
        joy: fmt(num("lifetimeJoy"), format),
        time: format_duration(num("playtime")),
        sources: fmt_count(sources.iter().fold(0.0, |sum, (_, n)| sum + Val::num(Some(n)))),
        ascensions: js_num(num("ascensions")),
        trophies: js_num(save.get("trophies").map_or(0.0, |t| t.items().len() as f64)),
    }
}

// ── The code a player copies ────────────────────────────────────────────────────────────────────────────────────────

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `btoa`.
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// `atob`: spaces are passed over, and the padding may be left off.
pub fn unbase64(code: &str) -> Option<Vec<u8>> {
    let mut all: Vec<u8> = code.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if all.len().is_multiple_of(4) {
        for _ in 0..2 {
            if all.last() == Some(&b'=') {
                all.pop();
            }
        }
    }
    if all.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(all.len() / 4 * 3);
    let (mut n, mut bits) = (0u32, 0);
    for b in all {
        n = (n << 6 | ABC.iter().position(|a| *a == b)? as u32) & 0x00ff_ffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    Some(out)
}

// ── The board ───────────────────────────────────────────────────────────────────────────────────────────────────────

/// The efficiency board's score back to a figure: 10 to this power an hour (`efficiency.ts`).
pub fn exponent_of(score: f64) -> String {
    to_fixed(score / 100.0, 2)
}
