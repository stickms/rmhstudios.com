//! The layers beside the ladder: the garden, the choir, the exchange, the Book of Hours, the manna, the Sinners and the
//! Bowl (`minigames/`, `bowling.ts`). Each draws from the dice in the order the TypeScript does.

use super::data::{WORLD, good, manna_kind, prayer, saint, seed, soil};
use super::math::pow;
use super::state::{Bowl, Choir, Exchange, Extra, Garden, Hours, Line, Lines, Manna, Plot, Sinner, State};

/// `Math.random`.
pub type Dice<'a> = &'a mut dyn FnMut() -> f64;

/// `Math.min`: what is no number stays no number.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// `Math.max`.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// `Math.round`.
pub fn round(x: f64) -> f64 {
    let down = x.floor();
    if x - down >= 0.5 { down + 1.0 } else { down }
}

// ── The garden ──────────────────────────────────────────────────────────────────────────────────────────────────────

pub const GARDEN_COLS: usize = 6;
pub const GARDEN_ROWS: usize = 6;
pub const GARDEN_SIZE: usize = GARDEN_COLS * GARDEN_ROWS;
pub const GARDEN_BEAT_MS: f64 = 5_000.0;
pub const WITHER_GRACE: f64 = 6.0 * 3600.0;
pub const WITHER_SPAN: f64 = 24.0 * 3600.0;
pub const WITHER_FLOOR: f64 = 0.5;

/// The beds that are open at a Grove level, in the order the set has them.
pub fn unlocked_plots(grove: f64) -> Vec<usize> {
    let span = min(6.0, 1.0 + max(1.0, grove));
    let start = ((6.0 - span) / 2.0).floor();
    let mut open = Vec::new();
    let mut r = start;
    while r < start + span {
        let mut c = start;
        while c < start + span {
            open.push((r * 6.0 + c) as usize);
            c += 1.0;
        }
        r += 1.0;
    }
    open
}

pub fn empty_plot() -> Plot {
    Plot { seed: None, growth: 0.0, age: 0.0, extra: Extra::default() }
}

pub fn create_garden() -> Garden {
    Garden {
        unlocked: false,
        plots: vec![empty_plot(); GARDEN_SIZE],
        known: vec!["wheat".into(), "vine".into()],
        selected: Some("wheat".into()),
        carry: 0.0,
        soil: "dirt".into(),
        soil_cooldown: 0.0,
        extra: Extra::default(),
    }
}

/// The eight beds that touch this one, wrapping nowhere.
pub fn neighbours_of(index: usize) -> impl Iterator<Item = usize> {
    let row = (index / GARDEN_COLS) as i32;
    let col = (index % GARDEN_COLS) as i32;
    (-1..=1).flat_map(move |dr| (-1..=1).map(move |dc| (dr, dc))).filter_map(move |(dr, dc)| {
        let (r, c) = (row + dr, col + dc);
        ((dr, dc) != (0, 0) && (0..GARDEN_ROWS as i32).contains(&r) && (0..GARDEN_COLS as i32).contains(&c))
            .then(|| r as usize * GARDEN_COLS + c as usize)
    })
}

/// How fresh a ripe plant still is, 1 down to half.
pub fn freshness(plot: &Plot, in_soil: &str) -> f64 {
    let Some(def) = plot.seed.as_deref().and_then(seed) else { return 1.0 };
    if plot.growth < 100.0 || in_soil == "glass" {
        return 1.0;
    }
    let overdue = plot.age - def.tick_seconds - WITHER_GRACE;
    if overdue <= 0.0 {
        return 1.0;
    }
    max(WITHER_FLOOR, 1.0 - (overdue / WITHER_SPAN) * (1.0 - WITHER_FLOOR))
}

fn has_pair(parents: &[&str], pair: &[kit::data::Text]) -> bool {
    let [a, b] = pair else { return false };
    if a == b {
        return parents.iter().filter(|p| **p == a.0).count() >= 2;
    }
    parents.contains(&a.0) && parents.contains(&b.0)
}

/// Grows the garden by `delta_ms`, and gives the seeds it has not known before.
pub fn advance_garden(garden: &mut Garden, delta_ms: f64, grove: f64, random: Dice) -> Vec<&'static str> {
    let mut discovered = Vec::new();
    if !garden.unlocked {
        return discovered;
    }
    let total = garden.carry + delta_ms;
    let beats = (total / GARDEN_BEAT_MS).floor();
    let carry = total - beats * GARDEN_BEAT_MS;
    if beats <= 0.0 {
        garden.carry = carry;
        return discovered;
    }
    let soil = soil(&garden.soil);
    let mut open = [false; GARDEN_SIZE];
    for i in unlocked_plots(grove) {
        if let Some(bed) = open.get_mut(i) {
            *bed = true;
        }
    }
    let is_open = |i: usize| open.get(i).copied().unwrap_or(false);
    let mut known: Vec<String> = Vec::new();
    for id in &garden.known {
        if !known.contains(id) {
            known.push(id.clone());
        }
    }
    let simulated = min(beats, 60.0);
    let scale = beats / simulated;
    let plots = &mut garden.plots;
    let mut beat = 0.0;
    while beat < simulated {
        beat += 1.0;
        for (i, plot) in plots.iter_mut().enumerate() {
            let Some(def) = plot.seed.as_deref().and_then(seed) else { continue };
            if !is_open(i) {
                continue;
            }
            let per_beat = (GARDEN_BEAT_MS / 1000.0 / def.tick_seconds) * 100.0 * soil.speed * scale;
            plot.growth = min(100.0, plot.growth + per_beat);
            if plot.growth > 99.999 {
                plot.growth = 100.0;
            }
            plot.age += (GARDEN_BEAT_MS / 1000.0) * scale;
        }
        for i in 0..plots.len() {
            if plots[i].seed.is_some() || !is_open(i) {
                continue;
            }
            let mut parents = [""; 8];
            let mut n = 0;
            for near in neighbours_of(i) {
                let Some(plot) = plots.get(near) else { continue };
                if let Some(id) = &plot.seed
                    && plot.growth >= 100.0
                {
                    parents[n] = id.as_str();
                    n += 1;
                }
            }
            if n < 2 {
                continue;
            }
            let mut grown = None;
            'seeds: for candidate in &WORLD.seeds {
                let Some(rules) = candidate.crossbreed else { continue };
                for rule in &rules {
                    if !has_pair(&parents[..n], &rule.from) {
                        continue;
                    }
                    let chance = rule.chance * soil.fertility * 0.05 * scale;
                    if random() < chance {
                        grown = Some(candidate.id.0);
                        break 'seeds;
                    }
                }
            }
            if let Some(id) = grown {
                plots[i].seed = Some(id.to_owned());
                plots[i].growth = 0.0;
                plots[i].age = 0.0;
                if !known.iter().any(|had| had == id) {
                    known.push(id.to_owned());
                    discovered.push(id);
                }
            }
        }
        if random() < 0.004 * soil.fertility * scale {
            let empties: Vec<usize> = (0..plots.len()).filter(|&i| is_open(i) && plots[i].seed.is_none()).collect();
            let at = (random() * empties.len() as f64).floor() as usize;
            if let Some(&target) = empties.get(at) {
                plots[target] = Plot { seed: Some("thorn".into()), ..empty_plot() };
            }
        }
    }
    garden.carry = carry;
    garden.known = known;
    garden.soil_cooldown = max(0.0, garden.soil_cooldown - (delta_ms - carry));
    discovered
}

#[derive(Clone, Copy, Debug)]
pub struct GardenEffects {
    pub jps_multiplier: f64,
    pub touch_multiplier: f64,
    pub halo_frequency: f64,
    pub manna_speed: f64,
    pub sinner_yield: f64,
}

/// What the grown plants do to the temple.
pub fn garden_effects(garden: &Garden) -> GardenEffects {
    let mut out = GardenEffects {
        jps_multiplier: 1.0,
        touch_multiplier: 1.0,
        halo_frequency: 1.0,
        manna_speed: 1.0,
        sinner_yield: 1.0,
    };
    if !garden.unlocked {
        return out;
    }
    for plot in &garden.plots {
        if plot.growth < 100.0 {
            continue;
        }
        let Some(effect) = plot.seed.as_deref().and_then(seed).and_then(|def| def.effect.as_ref()) else { continue };
        out.jps_multiplier *= effect.jps_multiplier.unwrap_or(1.0);
        out.touch_multiplier *= effect.touch_multiplier.unwrap_or(1.0);
        out.halo_frequency *= effect.halo_frequency.unwrap_or(1.0);
        out.manna_speed *= effect.manna_speed.unwrap_or(1.0);
        out.sinner_yield *= effect.sinner_yield.unwrap_or(1.0);
    }
    out
}

pub fn harvest_value(plot: &Plot, jps: f64, in_soil: &str) -> f64 {
    let Some(def) = plot.seed.as_deref().and_then(seed) else { return 0.0 };
    let ripeness = min(1.0, plot.growth / 100.0);
    def.yield_seconds * jps * ripeness * ripeness * soil(in_soil).harvest * freshness(plot, in_soil)
}

pub fn sow_cost(id: &str, jps: f64) -> f64 {
    seed(id).map_or(f64::NAN, |def| def.cost_seconds * jps)
}

// ── The choir ───────────────────────────────────────────────────────────────────────────────────────────────────────

pub fn create_choir() -> Choir {
    Choir { unlocked: false, stalls: vec![None, None, None], cooldown: 0.0, swaps: 0.0, extra: Extra::default() }
}

pub fn swap_cooldown(swaps: f64) -> f64 {
    min(3_600.0, 60.0 * pow(1.4, min(swaps, 12.0)))
}

#[derive(Clone, Copy, Debug)]
pub struct ChoirEffects {
    pub jps_multiplier: f64,
    pub touch_multiplier: f64,
    pub halo_frequency: f64,
    pub halo_potency: f64,
    pub manna_speed: f64,
    pub sinner_yield: f64,
    pub garden_speed: f64,
    pub grace_gain: f64,
}

pub fn choir_effects(choir: &Choir, run_playtime: f64) -> ChoirEffects {
    let mut out = ChoirEffects {
        jps_multiplier: 1.0,
        touch_multiplier: 1.0,
        halo_frequency: 1.0,
        halo_potency: 1.0,
        manna_speed: 1.0,
        sinner_yield: 1.0,
        garden_speed: 1.0,
        grace_gain: 1.0,
    };
    if !choir.unlocked {
        return out;
    }
    for (stall, id) in choir.stalls.iter().enumerate().take(3) {
        let Some(def) = id.as_deref().and_then(saint) else { continue };
        if def.id.0 == "augustine" && run_playtime < 7_200.0 {
            continue;
        }
        let (Some(&share), Some(effect)) = (WORLD.stall_share.0.get(stall), def.effects.0.get(stall)) else {
            continue;
        };
        let scaled = |m: Option<f64>, into: &mut f64| {
            if let Some(m) = m {
                *into *= 1.0 + (m - 1.0) * share;
            }
        };
        scaled(effect.jps_multiplier, &mut out.jps_multiplier);
        scaled(effect.jps_penalty, &mut out.jps_multiplier);
        scaled(effect.touch_multiplier, &mut out.touch_multiplier);
        scaled(effect.halo_frequency, &mut out.halo_frequency);
        scaled(effect.halo_potency, &mut out.halo_potency);
        scaled(effect.manna_speed, &mut out.manna_speed);
        scaled(effect.sinner_yield, &mut out.sinner_yield);
        scaled(effect.garden_speed, &mut out.garden_speed);
        scaled(effect.grace_gain, &mut out.grace_gain);
    }
    out
}

// ── The exchange ────────────────────────────────────────────────────────────────────────────────────────────────────

pub const EXCHANGE_BEAT_MS: f64 = 60_000.0;
pub const HISTORY: usize = 32;

pub fn create_exchange() -> Exchange {
    let goods = WORLD
        .goods
        .0
        .iter()
        .map(|g| {
            let line = Line {
                price: g.base_price,
                held: 0.0,
                drift: 0.0,
                history: vec![g.base_price; HISTORY],
                extra: Extra::default(),
            };
            (g.id.0.to_owned(), line)
        })
        .collect();
    Exchange {
        unlocked: false,
        goods: Lines(goods),
        carry: 0.0,
        ledger: 0.0,
        lifetime_profit: 0.0,
        focus: "incense".into(),
        extra: Extra::default(),
    }
}

pub fn warehouse_for(almshouse: f64, source_level: f64) -> f64 {
    10.0 * (1.0 + almshouse) * (1.0 + source_level)
}

/// The floor and the ceiling a price wanders between.
pub fn price_band(id: &str, almshouse: f64) -> (f64, f64) {
    (1.0, good(id).map_or(f64::NAN, |g| g.base_price) * 2.0 + almshouse * 10.0)
}

pub fn advance_exchange(exchange: &mut Exchange, delta_ms: f64, almshouse: f64, random: Dice) {
    if !exchange.unlocked {
        return;
    }
    let total = exchange.carry + delta_ms;
    let beats = (total / EXCHANGE_BEAT_MS).floor();
    exchange.carry = total - beats * EXCHANGE_BEAT_MS;
    if beats <= 0.0 {
        return;
    }
    let simulated = min(beats, 120.0);
    let volatility = (beats / simulated).sqrt();
    for def in &WORLD.goods {
        let Some(line) = exchange.goods.get_mut(def.id.0) else { continue };
        let (low, high) = price_band(def.id.0, almshouse);
        let mut i = 0.0;
        while i < simulated {
            i += 1.0;
            line.drift = line.drift * 0.97 + (random() - 0.5) * 0.6;
            let shock = (random() - 0.5) * 2.0 * volatility;
            let pull = (def.base_price - line.price) * 0.004;
            line.price = line.price + line.drift * volatility + shock + pull;
            if random() < 0.004 {
                line.price *= if random() < 0.5 { 0.55 } else { 1.7 };
                line.drift = (random() - 0.5) * 2.0;
            }
            line.price = max(low, min(high, line.price));
            line.history.push(round(line.price * 100.0) / 100.0);
        }
        let over = line.history.len().saturating_sub(HISTORY);
        line.history.drain(..over);
        line.price = round(line.price * 100.0) / 100.0;
    }
}

/// What one point of price is worth in joy.
pub fn unit_value(jps: f64) -> f64 {
    max(1.0, jps * 10.0)
}

pub fn desk_value(exchange: &Exchange, jps: f64) -> f64 {
    let mut total = exchange.ledger;
    for def in &WORLD.goods {
        if let Some(line) = exchange.goods.get(def.id.0) {
            total += line.held * line.price * unit_value(jps);
        }
    }
    total
}

pub fn trend_of(line: &Line) -> f64 {
    let first = line.history.first().copied().unwrap_or(line.price);
    if first <= 0.0 { 0.0 } else { ((line.price - first) / first) * 100.0 }
}

// ── The Book of Hours ───────────────────────────────────────────────────────────────────────────────────────────────

pub const HOURS_BEAT_MS: f64 = 5_000.0;

pub fn create_hours() -> Hours {
    Hours {
        unlocked: false,
        mana: 0.0,
        max_mana: 100.0,
        carry: 0.0,
        said: 0.0,
        backfired: 0.0,
        last: None,
        extra: Extra::default(),
    }
}

pub fn max_mana_for(scriptorium: f64, said: f64) -> f64 {
    (100.0 + scriptorium * 20.0 + pow(said, 0.75) * 3.0).floor()
}

pub fn refill_seconds(max_mana: f64) -> f64 {
    max(600.0, max_mana * 30.0)
}

pub fn prayer_cost(id: &str, max_mana: f64) -> f64 {
    prayer(id).map_or(f64::NAN, |def| (def.cost_flat + def.cost_share * max_mana).ceil())
}

pub fn backfire_chance(id: &str, said: f64, rapture: f64) -> f64 {
    let base = prayer(id).map_or(f64::NAN, |def| def.backfire);
    let practice = min(0.6, said / 500.0);
    let unrest = 1.0 + rapture * 0.25;
    max(0.02, base * (1.0 - practice) * unrest)
}

pub fn advance_hours(hours: &mut Hours, delta_ms: f64, scriptorium: f64) {
    if !hours.unlocked {
        return;
    }
    let total = hours.carry + delta_ms;
    let beats = (total / HOURS_BEAT_MS).floor();
    hours.carry = total - beats * HOURS_BEAT_MS;
    if beats <= 0.0 {
        return;
    }
    let most = max_mana_for(scriptorium, hours.said);
    let per_beat = (most / refill_seconds(most)) * (HOURS_BEAT_MS / 1000.0);
    hours.max_mana = most;
    hours.mana = min(most, hours.mana + per_beat * beats);
}

// ── Manna ───────────────────────────────────────────────────────────────────────────────────────────────────────────

pub const MANNA_RIPEN_MS: f64 = 20.0 * 60.0 * 60.0 * 1000.0;

pub fn create_manna() -> Manna {
    Manna { held: 0.0, gathered: 0.0, ripening: 0.0, kind: "plain".into(), revealed: false, extra: Extra::default() }
}

pub fn roll_manna_kind(random: Dice) -> &'static str {
    let total = WORLD.manna.0.iter().fold(0.0, |sum, k| sum + k.weight);
    let mut roll = random() * total;
    for kind in &WORLD.manna {
        roll -= kind.weight;
        if roll <= 0.0 {
            return kind.id.0;
        }
    }
    "plain"
}

pub fn ripen_duration(kind: &str, speed: f64) -> f64 {
    (MANNA_RIPEN_MS * manna_kind(kind).duration) / max(0.1, speed)
}

/// Gives how many ripened.
pub fn advance_manna(manna: &mut Manna, delta_ms: f64, speed: f64, random: Dice) -> f64 {
    if delta_ms <= 0.0 {
        return 0.0;
    }
    let mut remaining = delta_ms;
    let mut ripened = 0.0;
    for _ in 0..500 {
        let needed = ripen_duration(&manna.kind, speed) - manna.ripening;
        if remaining < needed {
            manna.ripening += remaining;
            break;
        }
        remaining -= needed;
        let loaves = manna_kind(&manna.kind).loaves;
        manna.held += loaves;
        manna.gathered += loaves;
        ripened += loaves;
        manna.ripening = 0.0;
        manna.kind = roll_manna_kind(&mut *random).to_owned();
    }
    manna.revealed = manna.revealed || manna.gathered > 0.0;
    ripened
}

pub fn level_cost(level: f64) -> f64 {
    level + 1.0
}

pub fn level_multiplier(level: f64) -> f64 {
    1.0 + level * 0.01
}

// ── Sinners ─────────────────────────────────────────────────────────────────────────────────────────────────────────

pub const SINNER_APPETITE: f64 = 0.05;
pub const SINNER_BASE_YIELD: f64 = 1.1;
pub const PENITENT_YIELD: f64 = 3.0;
pub const PENITENT_CHANCE: f64 = 0.04;
pub const SINNER_CAP: [f64; 4] = [0.0, 4.0, 8.0, 12.0];
pub const SINNER_SPAWN_SECONDS: [f64; 4] = [f64::INFINITY, 120.0, 75.0, 45.0];
pub const ARRIVAL_SECONDS: f64 = 15.0;

/// `table[Math.min(rapture, 3)] ?? other`: a stage that is no whole number has nothing.
fn at_stage(table: &[f64; 4], rapture: f64, other: f64) -> f64 {
    let stage = min(rapture, 3.0);
    if stage.fract() == 0.0 && (0.0..=3.0).contains(&stage) { table[stage as usize] } else { other }
}

/// Feeds and gathers the Sinners, and gives the joy diverted. `jps` is the rate before they take theirs.
pub fn advance_sinners(state: &mut State, seconds: f64, jps: f64, appetite: f64, random: Dice) -> f64 {
    let rapture = state.rapture;
    if rapture <= 0.0 && state.sinners.is_empty() {
        return 0.0;
    }
    let cap = at_stage(&SINNER_CAP, rapture, 0.0);
    let mut swallowed = 0.0;
    for sinner in &mut state.sinners {
        let arrival = min(1.0, sinner.arrival + seconds / ARRIVAL_SECONDS);
        let share = SINNER_APPETITE * appetite * arrival;
        let drank = jps * share * seconds;
        swallowed += if sinner.penitent { 0.0 } else { drank };
        sinner.arrival = arrival;
        sinner.swallowed += drank;
    }
    if rapture > 0.0 && (state.sinners.len() as f64) < cap {
        let per_second = 1.0 / at_stage(&SINNER_SPAWN_SECONDS, rapture, f64::INFINITY);
        let expected = per_second * seconds;
        let mut spawns = expected.floor();
        if random() < expected - spawns {
            spawns += 1.0;
        }
        spawns = min(spawns, cap - state.sinners.len() as f64);
        let mut i = 0.0;
        while i < spawns {
            i += 1.0;
            let angle = (state.sinners.len() as f64 * 137.5) % 360.0;
            let id = state.next_id();
            let penitent = random() < PENITENT_CHANCE;
            state.sinners.push(Sinner { id, swallowed: 0.0, arrival: 0.0, angle, penitent, extra: Extra::default() });
        }
    }
    swallowed
}

/// What striking it hands back.
pub fn sinner_payout(sinner: &Sinner, yield_multiplier: f64) -> f64 {
    let base = if sinner.penitent { PENITENT_YIELD } else { SINNER_BASE_YIELD };
    sinner.swallowed * base * yield_multiplier
}

pub fn sinner_drain(sinners: &[Sinner], appetite: f64) -> f64 {
    let mut drain = 0.0;
    for sinner in sinners.iter().filter(|s| !s.penitent) {
        drain += SINNER_APPETITE * appetite * sinner.arrival;
    }
    min(0.95, drain)
}

// ── The Bowl ────────────────────────────────────────────────────────────────────────────────────────────────────────

pub const BOWL_PINS: f64 = 10.0;
pub const BOWL_BALLS: u32 = 2;
pub const BOWL_BOOST_SECONDS: f64 = 3600.0;
pub const BOWL_COOLDOWN_SECONDS: f64 = 24.0 * 3600.0;
pub const BOWL_MAX_MULTIPLIER: f64 = 4.0;
pub const BOWL_UNLOCK_LIFETIME_JOY: f64 = 10_000.0;

pub fn create_bowl() -> Bowl {
    Bowl {
        cooldown: 0.0,
        remaining: 0.0,
        multiplier: 1.0,
        frames: 0.0,
        best_pins: 0.0,
        strikes: 0.0,
        last_pins: 0.0,
        revealed: false,
        extra: Extra::default(),
    }
}

/// What a frame of `pins` is worth, as a multiplier of the rate.
pub fn bowl_multiplier(pins: f64) -> f64 {
    let share = max(0.0, min(1.0, pins / BOWL_PINS));
    1.0 + (BOWL_MAX_MULTIPLIER - 1.0) * share
}

/// The ball's size as a share of the lane's width.
pub fn bowl_ball_radius(globes: f64) -> f64 {
    let extra = max(0.0, min(globes - 1.0, 7.0));
    0.105 + extra * 0.007
}

/// Counts down the lane's two clocks.
pub fn advance_bowl(bowl: &mut Bowl, seconds: f64) {
    if seconds <= 0.0 || seconds.is_nan() {
        return;
    }
    let cooldown = max(0.0, bowl.cooldown - seconds);
    let remaining = max(0.0, bowl.remaining - seconds);
    if cooldown == bowl.cooldown && remaining == bowl.remaining {
        return;
    }
    bowl.cooldown = cooldown;
    bowl.remaining = remaining;
    if remaining <= 0.0 {
        bowl.multiplier = 1.0;
    }
}

pub fn finish_frame(bowl: &mut Bowl, pins: f64, first_ball: f64) {
    let knocked = max(0.0, min(BOWL_PINS, round(pins)));
    bowl.revealed = true;
    bowl.frames += 1.0;
    bowl.last_pins = knocked;
    bowl.best_pins = max(bowl.best_pins, knocked);
    bowl.strikes += if first_ball >= BOWL_PINS { 1.0 } else { 0.0 };
    bowl.cooldown = BOWL_COOLDOWN_SECONDS;
    bowl.remaining = if knocked > 0.0 { BOWL_BOOST_SECONDS } else { 0.0 };
    bowl.multiplier = if knocked > 0.0 { bowl_multiplier(knocked) } else { 1.0 };
}
