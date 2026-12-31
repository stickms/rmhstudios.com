//! One run on one map, stepped at a fixed rate (`Simulation.ts`, `EntityManager.ts`, `Entities.ts`), with no page and
//! no clock of its own. The order of every loop and sum is the TypeScript's: a list that grows while it is walked is
//! walked to its new end, as `for of` does.

use std::rc::Rc;

use kit::js::mulberry32;
use serde::{Deserialize, Serialize};

use super::data::{
    Attack, CELL, EnemyDef, EnemyType, MapId, RULES, STEP_S, TargetMode, Tier, TowerDef, TowerType, bounty_scale,
    enemy, hp_scale, hypot, map, tower,
};
use super::grid::{Grid, Point, centre};
use super::rules;
use super::wave::{Plan, Spawn, compose};

kit::names!(Phase { Build = "build", Wave = "wave", Victory = "victory", Over = "over" });

const CHAIN_HOP: f64 = 1.6 * CELL;
const CANISTER_FLIGHT: f64 = 0.45;

/// What a step reports, for effects, sounds and the log.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Event {
    Fire { tower: TowerType, from: Point, to: Vec<Point>, tier: usize },
    Splash { x: f64, y: f64, r: f64 },
    Kill { enemy: EnemyType, x: f64, y: f64, boss: bool, bounty: f64, wave: i32 },
    Leak { enemy: EnemyType, x: f64, y: f64, amount: f64, wave: i32 },
    Sever { x: f64, y: f64, r: f64 },
    Heal { x: f64, y: f64, r: f64 },
    Brood { x: f64, y: f64 },
    Shed { x: f64, y: f64 },
    WaveStart { wave: i32, early: bool, boss: Option<EnemyType> },
    WaveClear { wave: i32, score: f64, perfect: bool, serum: f64, income: f64 },
    Victory,
    Over { complete: bool },
}

/// A specimen walking a lane. Timers are seconds of simulation time.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Enemy {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub active: bool,
    pub r#type: EnemyType,
    pub lane: usize,
    /// The wave it belongs to (fragments and brood inherit it).
    pub wave: i32,
    pub max_health: f64,
    pub health: f64,
    pub shield: f64,
    pub max_shield: f64,
    /// Distance travelled along the lane, px.
    pub dist: f64,
    pub slow: f64,
    pub slow_timer: f64,
    pub burn_dps: f64,
    pub burn_timer: f64,
    pub stun_timer: f64,
    pub vulnerable: f64,
    pub revealed: bool,
    pub heal_timer: f64,
    pub healed_age: f64,
    pub burst_clock: f64,
    pub brood_level: u32,
    pub sever_timer: f64,
    pub shed: bool,
    pub hit_age: f64,
    /// So membranes do not wobble in lockstep.
    pub phase: f64,
}

impl Enemy {
    fn new(id: u32, kind: EnemyType, lane: usize, wave: i32, hp_mul: f64, phase: f64) -> Self {
        let def = enemy(kind);
        let max_health = (def.hp * hp_mul + 0.5).floor();
        let max_shield = (max_health * def.shield.unwrap_or(0.0) + 0.5).floor();
        Self {
            id,
            x: 0.0,
            y: 0.0,
            active: true,
            r#type: kind,
            lane,
            wave,
            max_health,
            health: max_health,
            shield: max_shield,
            max_shield,
            dist: 0.0,
            slow: 0.0,
            slow_timer: 0.0,
            burn_dps: 0.0,
            burn_timer: 0.0,
            stun_timer: 0.0,
            vulnerable: 0.0,
            revealed: false,
            heal_timer: 0.0,
            healed_age: 99.0,
            burst_clock: 0.0,
            brood_level: 0,
            sever_timer: 0.0,
            shed: false,
            hit_age: 99.0,
            phase,
        }
    }

    pub fn def(&self) -> &'static EnemyDef {
        enemy(self.r#type)
    }

    pub fn cloaked(&self) -> bool {
        self.def().cloaked == Some(true)
    }

    /// Current speed, px/s, after bursts, shedding, slows and stuns.
    pub fn speed_px(&self) -> f64 {
        if self.stun_timer > 0.0 {
            return 0.0;
        }
        let def = self.def();
        let mut s = def.speed * CELL;
        if let Some(b) = &def.burst {
            let fast = (self.burst_clock / b.period).floor() % 2.0 == 1.0;
            s *= if fast { (2.0 * b.ratio) / (1.0 + b.ratio) } else { 2.0 / (1.0 + b.ratio) };
        }
        if self.shed
            && let Some(shed) = &def.shed
        {
            s *= shed.speed_mul;
        }
        s * (1.0 - self.slow)
    }

    /// One hit. The HP actually removed, shield included.
    fn take(&mut self, amount: f64, pierce: bool, electric: bool) -> f64 {
        if !self.active || amount <= 0.0 {
            return 0.0;
        }
        let def = self.def();
        let mut dmg = amount * (1.0 + self.vulnerable);
        if !pierce && def.armor > 0.0 && !self.shed {
            dmg = f64::max(1.0, dmg - def.armor);
        }
        let mut dealt = 0.0;
        if self.shield > 0.0 {
            let mul = if electric { 3.0 } else { 1.0 };
            let absorbed = f64::min(self.shield, dmg * mul);
            self.shield -= absorbed;
            dealt += absorbed;
            dmg -= absorbed / mul;
        }
        if dmg > 0.0 {
            let hp = f64::min(self.health, dmg);
            self.health -= hp;
            dealt += hp;
        }
        self.hit_age = 0.0;
        if self.health <= 0.0 {
            self.active = false;
        }
        dealt
    }
}

/// An instrument on a bench.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tower {
    pub id: u32,
    pub r#type: TowerType,
    pub cx: i32,
    pub cy: i32,
    pub tier: usize,
    pub mode: TargetMode,
    pub cooldown: f64,
    pub invested: f64,
    pub dmg: f64,
    pub kills: f64,
    pub buff_damage: f64,
    pub buff_rate: f64,
    /// Severed by the Surgeon: no fire while above 0.
    pub stun_timer: f64,
    pub beam_target: Option<u32>,
    pub fired_age: f64,
    /// Where it points. For the drawing alone: two libraries' `atan2` need not agree.
    #[serde(skip, default = "up")]
    pub aim: f64,
}

fn up() -> f64 {
    -std::f64::consts::FRAC_PI_2
}

impl Tower {
    fn new(id: u32, cx: i32, cy: i32, kind: TowerType) -> Self {
        let def = tower(kind);
        Self {
            id,
            r#type: kind,
            cx,
            cy,
            tier: 0,
            mode: def.default_target,
            cooldown: 0.0,
            invested: def.tiers.0[0].cost,
            dmg: 0.0,
            kills: 0.0,
            buff_damage: 0.0,
            buff_rate: 0.0,
            stun_timer: 0.0,
            beam_target: None,
            fired_age: 99.0,
            aim: up(),
        }
    }

    pub fn def(&self) -> &'static TowerDef {
        tower(self.r#type)
    }

    pub fn stats(&self) -> &'static Tier {
        &self.def().tiers.0[self.tier]
    }

    pub fn at(&self) -> Point {
        centre(self.cx, self.cy)
    }

    pub fn range_px(&self) -> f64 {
        self.stats().range * CELL
    }

    pub fn upgrade_cost(&self) -> Option<f64> {
        self.def().tiers.0.get(self.tier + 1).map(|t| t.cost)
    }

    pub fn sell_value(&self) -> f64 {
        (self.invested * RULES.sell_refund).floor()
    }
}

/// A centrifuge canister in flight.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Projectile {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub from: Point,
    pub target: Point,
    pub duration: f64,
    pub age: f64,
    pub tower: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Stats {
    pub kills: i64,
    pub bosses_killed: i64,
    pub leaks: i64,
    pub integrity_lost: f64,
    pub early_calls: i64,
    pub perfect_waves: i64,
    pub biobank_income: f64,
    pub towers_built: i64,
    pub types_built: Vec<TowerType>,
    pub max_tier: usize,
    pub serum_earned: f64,
}

/// One wave on the board: its plan and how far through spawning it is.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActiveWave {
    pub plan: Plan,
    pub clock: f64,
    pub next: usize,
    pub leaked: f64,
    pub early: bool,
}

impl ActiveWave {
    pub fn done(&self) -> bool {
        self.next >= self.plan.spawns.len()
    }
}

fn yes() -> bool {
    true
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sim {
    pub map: MapId,
    pub seed: i64,
    pub phase: Phase,
    /// Highest wave started.
    pub wave: i32,
    /// Highest wave cleared.
    pub cleared: i32,
    pub serum: f64,
    pub integrity: f64,
    pub score: f64,
    pub victory_shown: bool,
    /// Simulation time, seconds.
    pub time: f64,
    pub stats: Stats,
    pub active: Vec<ActiveWave>,
    pub towers: Vec<Tower>,
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    /// Since the last drain, oldest first.
    pub events: Vec<Event>,
    /// Sold instruments that a canister or a last hit still belongs to.
    #[serde(skip)]
    gone: Vec<Tower>,
    /// `(specimen, instrument)`: whose kill it would be.
    #[serde(skip)]
    last_hit: Vec<(u32, u32)>,
    #[serde(skip, default = "yes")]
    buffs_dirty: bool,
    /// The next id, once one was given.
    #[serde(skip)]
    ids: u32,
    /// The wobbles' generator, once it was drawn from.
    #[serde(skip)]
    dice: Option<i32>,
    #[serde(skip)]
    grid: Option<Rc<Grid>>,
}

/// A build-phase snapshot (`RunSave`): everything needed to resume a run between waves.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSave {
    pub v: u32,
    pub map: MapId,
    pub seed: i64,
    pub wave: i32,
    #[serde(default)]
    pub serum: f64,
    #[serde(default)]
    pub integrity: f64,
    #[serde(default)]
    pub score: f64,
    #[serde(default)]
    pub victory_shown: bool,
    #[serde(default)]
    pub elapsed_ms: f64,
    #[serde(default)]
    pub stats: Stats,
    pub towers: Vec<SavedTower>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedTower {
    /// A string: one the game no longer has is passed over.
    pub r#type: String,
    pub cx: i32,
    pub cy: i32,
    #[serde(default)]
    pub tier: f64,
    pub mode: TargetMode,
    #[serde(default)]
    pub invested: f64,
    #[serde(default)]
    pub dmg: f64,
    #[serde(default)]
    pub kills: f64,
}

/// Why an act was refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    Funds,
    Blocked,
    Phase,
    Max,
    Missing,
}

/// One act: the engine's single door for the traces.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Act {
    Place {
        r#type: TowerType,
        cx: i32,
        cy: i32,
    },
    Upgrade(u32),
    Sell(u32),
    Mode {
        id: u32,
        mode: TargetMode,
    },
    Start,
    Overtime,
    /// So many fixed steps.
    Step(u32),
    /// Saved and restored, as a closed page does.
    Resume,
}

impl Sim {
    pub fn new(map_id: MapId, seed: i64) -> Self {
        Self {
            map: map_id,
            seed,
            phase: Phase::Build,
            wave: 0,
            cleared: 0,
            serum: RULES.economy.start_serum,
            integrity: RULES.economy.start_integrity,
            score: 0.0,
            victory_shown: false,
            time: 0.0,
            stats: Stats::default(),
            active: Vec::new(),
            towers: Vec::new(),
            enemies: Vec::new(),
            projectiles: Vec::new(),
            events: Vec::new(),
            gone: Vec::new(),
            last_hit: Vec::new(),
            buffs_dirty: true,
            ids: 0,
            dice: None,
            grid: Some(Rc::new(Grid::new(map_id))),
        }
    }

    pub fn grid(&mut self) -> Rc<Grid> {
        let map = self.map;
        self.grid.get_or_insert_with(|| Rc::new(Grid::new(map))).clone()
    }

    /// The board, for what only looks. A run made by `new` or `restore` has it.
    pub fn board(&self) -> Option<&Grid> {
        self.grid.as_deref()
    }

    pub fn drain(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn next_id(&mut self) -> u32 {
        if self.ids == 0 {
            self.ids = 1 + self.towers.iter().map(|t| t.id).chain(self.enemies.iter().map(|e| e.id)).max().unwrap_or(0);
        }
        self.ids += 1;
        self.ids - 1
    }

    fn wobble(&mut self) -> f64 {
        let seed = self.seed;
        let dice = self.dice.get_or_insert((seed ^ 0x5eed) as i32);
        mulberry32(dice) * std::f64::consts::PI * 2.0
    }

    pub fn hp_for(&self, wave: i32) -> f64 {
        hp_scale(wave) * map(self.map).hp
    }

    /// The plan of the next wave.
    pub fn next_plan(&self) -> Plan {
        compose(self.wave + 1, self.board().map_or(1, |g| g.lanes.len()), self.seed)
    }

    pub fn tower(&self, id: u32) -> Option<&Tower> {
        self.towers.iter().find(|t| t.id == id)
    }

    pub fn tower_at(&self, cx: i32, cy: i32) -> Option<&Tower> {
        self.towers.iter().find(|t| t.cx == cx && t.cy == cy)
    }

    pub fn can_build(&self, cx: i32, cy: i32) -> bool {
        self.board().is_some_and(|g| g.kind(cx, cy) == Some(super::grid::CellKind::Bench))
            && self.tower_at(cx, cy).is_none()
    }

    pub fn place(&mut self, kind: TowerType, cx: i32, cy: i32) -> Result<(), Refused> {
        if self.phase == Phase::Over {
            return Err(Refused::Phase);
        }
        let cost = tower(kind).tiers.0[0].cost;
        if self.serum < cost {
            return Err(Refused::Funds);
        }
        self.grid();
        if !self.can_build(cx, cy) {
            return Err(Refused::Blocked);
        }
        self.serum -= cost;
        let id = self.next_id();
        self.towers.push(Tower::new(id, cx, cy, kind));
        self.buffs_dirty = true;
        self.stats.towers_built += 1;
        if !self.stats.types_built.contains(&kind) {
            self.stats.types_built.push(kind);
        }
        Ok(())
    }

    pub fn upgrade(&mut self, id: u32) -> Result<(), Refused> {
        if self.phase == Phase::Over {
            return Err(Refused::Phase);
        }
        let serum = self.serum;
        let Some(t) = self.towers.iter_mut().find(|t| t.id == id) else { return Err(Refused::Missing) };
        let Some(cost) = t.upgrade_cost() else { return Err(Refused::Max) };
        if serum < cost {
            return Err(Refused::Funds);
        }
        t.tier += 1;
        t.invested += cost;
        let tier = t.tier;
        self.serum -= cost;
        self.stats.max_tier = self.stats.max_tier.max(tier);
        self.buffs_dirty = true;
        Ok(())
    }

    pub fn sell(&mut self, id: u32) -> Result<(), Refused> {
        if self.phase == Phase::Over {
            return Err(Refused::Phase);
        }
        let Some(at) = self.towers.iter().position(|t| t.id == id) else { return Err(Refused::Missing) };
        let sold = self.towers.remove(at);
        self.serum += sold.sell_value();
        self.gone.push(sold);
        self.buffs_dirty = true;
        Ok(())
    }

    pub fn set_mode(&mut self, id: u32, mode: TargetMode) -> bool {
        self.towers.iter_mut().find(|t| t.id == id).map(|t| t.mode = mode).is_some()
    }

    /// Always in build; during a wave once the newest has finished spawning.
    pub fn can_start(&self) -> bool {
        match self.phase {
            Phase::Build => true,
            Phase::Wave => self.active.last().is_some_and(ActiveWave::done) && self.active.len() < 2,
            _ => false,
        }
    }

    pub fn start_wave(&mut self) -> bool {
        if !self.can_start() {
            return false;
        }
        let early = self.phase == Phase::Wave;
        self.wave += 1;
        let lanes = self.grid().lanes.len();
        let plan = compose(self.wave, lanes, self.seed);
        let boss = plan.boss;
        self.active.push(ActiveWave { plan, clock: 0.0, next: 0, leaked: 0.0, early });
        self.phase = Phase::Wave;
        if early {
            self.stats.early_calls += 1;
            self.earn(RULES.economy.early_base + RULES.economy.early_per_wave * f64::from(self.wave));
        }
        self.events.push(Event::WaveStart { wave: self.wave, early, boss });
        true
    }

    /// After the victory screen: into overtime.
    pub fn continue_overtime(&mut self) -> bool {
        if self.phase != Phase::Victory {
            return false;
        }
        self.phase = if self.active.is_empty() { Phase::Build } else { Phase::Wave };
        true
    }

    fn earn(&mut self, n: f64) {
        self.serum += n;
        self.stats.serum_earned += n;
    }

    // ── Stepping ─────────────────────────────────────────────────────────────

    /// One fixed step.
    pub fn step(&mut self) {
        if self.phase != Phase::Wave {
            return;
        }
        let dt = STEP_S;
        self.time += dt;
        let grid = self.grid();

        for w in 0..self.active.len() {
            let wave = &mut self.active[w];
            wave.clock += dt;
            let number = wave.plan.wave;
            let mut due: Vec<Spawn> = Vec::new();
            while wave.next < wave.plan.spawns.len() && wave.plan.spawns[wave.next].at <= wave.clock {
                due.push(wave.plan.spawns[wave.next]);
                wave.next += 1;
            }
            for s in due {
                let phase = self.wobble();
                let hp = self.hp_for(number);
                let id = self.next_id();
                let mut e = Enemy::new(id, s.r#type, s.lane, number, hp, phase);
                let p = grid.lanes[s.lane].position(0.0);
                (e.x, e.y) = (p.x, p.y);
                self.enemies.push(e);
            }
        }

        if self.buffs_dirty {
            self.recompute_buffs();
        }
        self.apply_fields();
        self.update_enemies(dt, &grid);
        self.update_towers(dt, &grid);
        self.update_projectiles(dt, &grid);
        self.collect_dead(&grid);

        if self.integrity <= 0.0 {
            self.integrity = 0.0;
            self.phase = Phase::Over;
            self.events.push(Event::Over { complete: false });
            return;
        }

        // Clear finished waves, oldest first.
        let mut w = 0;
        while w < self.active.len() {
            let number = self.active[w].plan.wave;
            if !self.active[w].done() || self.enemies.iter().any(|e| e.active && e.wave == number) {
                w += 1;
                continue;
            }
            let done = self.active.remove(w);
            self.clear_wave(&done);
            if self.phase != Phase::Wave {
                return;
            }
        }
        if self.active.is_empty() {
            self.phase = Phase::Build;
        }
    }

    fn clear_wave(&mut self, w: &ActiveWave) {
        let wave = w.plan.wave;
        let perfect = w.leaked == 0.0;
        if perfect {
            self.stats.perfect_waves += 1;
        }
        let points = rules::wave_score(wave, self.map, perfect, w.early);
        self.score += points;
        self.cleared = self.cleared.max(wave);
        let income = self.towers.iter().fold(0.0, |sum, t| sum + t.stats().income.unwrap_or(0.0));
        self.stats.biobank_income += income;
        let serum = RULES.economy.clear_base + RULES.economy.clear_per_wave * f64::from(wave);
        self.earn(serum + income);
        self.events.push(Event::WaveClear { wave, score: points, perfect, serum, income });
        // Nothing is in flight that was a sold instrument's once the board is clear.
        if self.enemies.is_empty() && self.projectiles.is_empty() {
            self.gone.clear();
        }

        if wave == RULES.waves.goal && !self.victory_shown {
            self.victory_shown = true;
            self.score += rules::containment_bonus(self.integrity, self.map);
            self.phase = Phase::Victory;
            self.events.push(Event::Victory);
        }
        if wave >= RULES.waves.cap {
            self.phase = Phase::Over;
            self.events.push(Event::Over { complete: true });
        }
    }

    // ── Echo auras ───────────────────────────────────────────────────────────

    fn recompute_buffs(&mut self) {
        self.buffs_dirty = false;
        for t in &mut self.towers {
            (t.buff_damage, t.buff_rate) = (0.0, 0.0);
        }
        for echo in 0..self.towers.len() {
            if self.towers[echo].def().attack != Attack::Support {
                continue;
            }
            let s = self.towers[echo].stats();
            let (at, range) = (self.towers[echo].at(), self.towers[echo].range_px());
            for t in &mut self.towers {
                if matches!(t.def().attack, Attack::Support | Attack::Income) {
                    continue;
                }
                let p = t.at();
                if hypot(p.x - at.x, p.y - at.y) <= range {
                    // Echoes do not stack: the strongest one in reach applies.
                    t.buff_damage = f64::max(t.buff_damage, s.buff_damage.unwrap_or(0.0));
                    t.buff_rate = f64::max(t.buff_rate, s.buff_rate.unwrap_or(0.0));
                }
            }
        }
    }

    // ── Fields: slow, vulnerability, reveals ─────────────────────────────────

    fn apply_fields(&mut self) {
        for e in &mut self.enemies {
            e.revealed = false;
            e.vulnerable = 0.0;
            if e.slow_timer <= 0.0 {
                e.slow = 0.0;
            }
        }
        for t in &self.towers {
            let s = t.stats();
            let field = t.def().attack == Attack::Aura;
            let reveal = s.reveal == Some(true);
            if !field && !reveal {
                continue;
            }
            let (at, r) = (t.at(), t.range_px());
            for e in &mut self.enemies {
                if !e.active || hypot(e.x - at.x, e.y - at.y) > r {
                    continue;
                }
                if reveal {
                    e.revealed = true;
                }
                if field && t.stun_timer <= 0.0 {
                    e.slow = f64::max(e.slow, s.slow.unwrap_or(0.0));
                    e.vulnerable = f64::max(e.vulnerable, s.vulnerable.unwrap_or(0.0));
                }
            }
        }
    }

    // ── Specimens ────────────────────────────────────────────────────────────

    fn update_enemies(&mut self, dt: f64, grid: &Grid) {
        let mut i = 0;
        while i < self.enemies.len() {
            self.update_enemy(i, dt, grid);
            i += 1;
        }
    }

    fn update_enemy(&mut self, i: usize, dt: f64, grid: &Grid) {
        let e = &mut self.enemies[i];
        if !e.active {
            return;
        }
        let def = e.def();
        e.hit_age += dt;
        e.burst_clock += dt;
        if e.slow_timer > 0.0 {
            e.slow_timer -= dt;
        }
        if e.stun_timer > 0.0 {
            e.stun_timer -= dt;
        }

        if e.burn_timer > 0.0 {
            e.burn_timer -= dt;
            let amount = e.burn_dps * dt;
            self.damage(None, i, amount, true, false, grid);
            if !self.enemies[i].active {
                return;
            }
        } else if let Some(regen) = def.regen {
            e.health = f64::min(e.max_health, e.health + e.max_health * regen * dt);
        }

        let e = &mut self.enemies[i];
        e.healed_age += dt;
        if let Some(heal) = &def.heal {
            e.heal_timer += dt;
            if e.heal_timer >= heal.every {
                e.heal_timer = 0.0;
                let (x, y) = (e.x, e.y);
                let r = heal.radius * CELL;
                for (j, o) in self.enemies.iter_mut().enumerate() {
                    // Heals do not stack: at most one dose per interval, whoever gives it.
                    if o.active && j != i && o.healed_age >= heal.every && hypot(o.x - x, o.y - y) <= r {
                        o.health = f64::min(o.max_health, o.health + o.max_health * heal.pct);
                        o.healed_age = 0.0;
                    }
                }
                self.events.push(Event::Heal { x, y, r });
            }
        }

        let e = &mut self.enemies[i];
        if let Some(sever) = &def.sever {
            e.sever_timer += dt;
            if e.sever_timer >= sever.every {
                e.sever_timer = 0.0;
                let (x, y) = (e.x, e.y);
                let r = sever.radius * CELL;
                for t in &mut self.towers {
                    let at = t.at();
                    if hypot(at.x - x, at.y - y) <= r {
                        t.stun_timer = sever.time;
                    }
                }
                self.events.push(Event::Sever { x, y, r });
            }
        }

        let e = &mut self.enemies[i];
        let lane = &grid.lanes[e.lane];
        e.dist += e.speed_px() * dt;
        let p = lane.position(e.dist);
        (e.x, e.y) = (p.x, p.y);
        if e.dist >= lane.length {
            e.active = false;
            e.health = f64::max(e.health, 1.0); // a leak is not a kill
            let (kind, x, y, amount, wave) = (e.r#type, e.x, e.y, def.leak, e.wave);
            self.stats.leaks += 1;
            self.stats.integrity_lost += f64::min(self.integrity, amount);
            self.integrity -= amount;
            if let Some(w) = self.active.iter_mut().find(|a| a.plan.wave == wave) {
                w.leaked += amount;
            }
            self.events.push(Event::Leak { enemy: kind, x, y, amount, wave });
        }
    }

    // ── Instruments ──────────────────────────────────────────────────────────

    fn targetable(e: &Enemy) -> bool {
        e.active && e.dist > CELL * 0.5 && (!e.cloaked() || e.revealed)
    }

    fn pick(&self, t: &Tower, n: usize) -> Vec<usize> {
        let (at, r) = (t.at(), t.range_px());
        let mut found: Vec<usize> = (0..self.enemies.len())
            .filter(|&i| {
                let e = &self.enemies[i];
                Self::targetable(e) && hypot(e.x - at.x, e.y - at.y) <= r
            })
            .collect();
        if found.len() <= 1 {
            return found;
        }
        // Whether `a` goes after `b`. A stable sort, and few enough to insert one by one.
        let after = |a: usize, b: usize| {
            let (a, b) = (&self.enemies[a], &self.enemies[b]);
            match t.mode {
                TargetMode::Strong => {
                    let health = b.health + b.shield - (a.health + a.shield);
                    if health != 0.0 { health > 0.0 } else { b.dist - a.dist > 0.0 }
                }
                TargetMode::Last => a.dist - b.dist > 0.0,
                TargetMode::First => b.dist - a.dist > 0.0,
            }
        };
        for i in 1..found.len() {
            let mut j = i;
            while j > 0 && after(found[j - 1], found[j]) {
                found.swap(j - 1, j);
                j -= 1;
            }
        }
        found.truncate(n);
        found
    }

    fn update_towers(&mut self, dt: f64, grid: &Grid) {
        for i in 0..self.towers.len() {
            let t = &mut self.towers[i];
            t.fired_age += dt;
            if t.stun_timer > 0.0 {
                t.stun_timer -= dt;
                t.beam_target = None;
                continue;
            }
            let s = t.stats();
            let dmg_mul = 1.0 + t.buff_damage;
            let id = t.id;
            match t.def().attack {
                Attack::Aura => {
                    let (at, r) = (t.at(), t.range_px());
                    let mut j = 0;
                    while j < self.enemies.len() {
                        let e = &self.enemies[j];
                        if e.active && hypot(e.x - at.x, e.y - at.y) <= r {
                            self.damage(Some(id), j, s.damage * dmg_mul * dt, true, false, grid);
                        }
                        j += 1;
                    }
                }
                Attack::Beam => {
                    let t = &self.towers[i];
                    let (at, range) = (t.at(), t.range_px());
                    let held = t.beam_target.and_then(|id| self.enemies.iter().position(|e| e.id == id)).filter(|&j| {
                        let e = &self.enemies[j];
                        Self::targetable(e) && hypot(e.x - at.x, e.y - at.y) <= range
                    });
                    let target = held.or_else(|| self.pick(t, 1).first().copied());
                    self.towers[i].beam_target = target.map(|j| self.enemies[j].id);
                    if let Some(j) = target {
                        let e = &self.enemies[j];
                        self.towers[i].aim = (e.y - at.y).atan2(e.x - at.x);
                        self.damage(Some(id), j, s.damage * dmg_mul * dt, true, false, grid);
                        let e = &mut self.enemies[j];
                        let burning = if e.burn_timer > 0.0 { e.burn_dps } else { 0.0 };
                        e.burn_dps = f64::max(burning, s.burn_dps.unwrap_or(0.0) * dmg_mul);
                        e.burn_timer = s.burn_time.unwrap_or(0.0);
                    }
                }
                Attack::Pulse | Attack::Precision | Attack::Chain | Attack::Splash => {
                    let t = &mut self.towers[i];
                    t.cooldown -= dt * (1.0 + t.buff_rate);
                    if t.cooldown > 0.0 {
                        continue;
                    }
                    let fired = self.fire(i, dmg_mul, grid);
                    let t = &mut self.towers[i];
                    if fired {
                        t.cooldown = s.interval;
                        t.fired_age = 0.0;
                    } else {
                        t.cooldown = 0.0;
                    }
                }
                Attack::Support | Attack::Income => {}
            }
        }
    }

    fn fire(&mut self, i: usize, dmg_mul: f64, grid: &Grid) -> bool {
        let t = &self.towers[i];
        let (s, def, id, from, kind, tier) = (t.stats(), t.def(), t.id, t.at(), t.r#type, t.tier);
        let point = |e: &Enemy| Point { x: e.x, y: e.y };
        match def.attack {
            Attack::Pulse | Attack::Precision => {
                let targets = self.pick(t, s.targets.unwrap_or(1) as usize);
                let Some(&first) = targets.first() else { return false };
                for &j in &targets {
                    self.damage(Some(id), j, s.damage * dmg_mul, def.pierce == Some(true), false, grid);
                    let e = &self.enemies[j];
                    if let Some(below) = s.execute
                        && e.active
                        && e.def().boss != Some(true)
                        && e.health / e.max_health < below
                    {
                        let all = e.health + e.shield;
                        self.damage(Some(id), j, all, true, false, grid);
                    }
                }
                let e = &self.enemies[first];
                self.towers[i].aim = (e.y - from.y).atan2(e.x - from.x);
                let to = targets.iter().map(|&j| point(&self.enemies[j])).collect();
                self.events.push(Event::Fire { tower: kind, from, to, tier });
                true
            }
            Attack::Chain => {
                let Some(&first) = self.pick(t, 1).first() else { return false };
                let mut hit = vec![first];
                let mut path = vec![point(&self.enemies[first])];
                let mut current = first;
                for _ in 0..s.chains.unwrap_or(0) {
                    let c = &self.enemies[current];
                    let mut best = None;
                    let mut best_d = CHAIN_HOP;
                    for (j, e) in self.enemies.iter().enumerate() {
                        if !Self::targetable(e) || hit.contains(&j) {
                            continue;
                        }
                        let d = hypot(e.x - c.x, e.y - c.y);
                        if d <= best_d {
                            best_d = d;
                            best = Some(j);
                        }
                    }
                    let Some(best) = best else { break };
                    hit.push(best);
                    path.push(point(&self.enemies[best]));
                    current = best;
                }
                for &j in &hit {
                    self.damage(Some(id), j, s.damage * dmg_mul, false, true, grid);
                    let e = &mut self.enemies[j];
                    if let Some(stun) = s.stun
                        && e.active
                        && e.def().boss != Some(true)
                    {
                        e.stun_timer = f64::max(e.stun_timer, stun);
                    }
                }
                let e = &self.enemies[first];
                self.towers[i].aim = (e.y - from.y).atan2(e.x - from.x);
                self.events.push(Event::Fire { tower: kind, from, to: path, tier });
                true
            }
            Attack::Splash => {
                // Splash also lands on cloaked specimens it cannot aim at: it aims at what it can see.
                let Some(&target) = self.pick(t, 1).first() else { return false };
                // Lead the target by the canister's flight along its lane.
                let e = &self.enemies[target];
                let lead = grid.lanes[e.lane].position(e.dist + e.speed_px() * CANISTER_FLIGHT);
                let shot = self.next_id();
                self.projectiles.push(Projectile {
                    id: shot,
                    x: from.x,
                    y: from.y,
                    from,
                    target: lead,
                    duration: CANISTER_FLIGHT,
                    age: 0.0,
                    tower: id,
                });
                self.towers[i].aim = (lead.y - from.y).atan2(lead.x - from.x);
                self.events.push(Event::Fire { tower: kind, from, to: vec![lead], tier });
                true
            }
            _ => false,
        }
    }

    /// An instrument, on the board or sold since.
    fn owner(&mut self, id: u32) -> Option<&mut Tower> {
        self.towers.iter_mut().chain(&mut self.gone).find(|t| t.id == id)
    }

    fn update_projectiles(&mut self, dt: f64, grid: &Grid) {
        let mut flying = std::mem::take(&mut self.projectiles);
        flying.retain_mut(|p| {
            p.age += dt;
            let k = f64::min(1.0, p.age / p.duration);
            p.x = p.from.x + (p.target.x - p.from.x) * k;
            p.y = p.from.y + (p.target.y - p.from.y) * k;
            if k < 1.0 {
                return true;
            }
            let Some(t) = self.owner(p.tower) else { return false };
            let (s, buff) = (t.stats(), t.buff_damage);
            let r = s.splash.unwrap_or(1.0) * CELL;
            let dmg = s.damage * (1.0 + buff);
            let mut j = 0;
            while j < self.enemies.len() {
                let e = &self.enemies[j];
                if e.active && e.dist > 0.0 && hypot(e.x - p.x, e.y - p.y) <= r {
                    self.damage(Some(p.tower), j, dmg, false, false, grid);
                    let e = &mut self.enemies[j];
                    if let Some(slow) = s.slow
                        && e.active
                    {
                        e.slow = f64::max(e.slow, slow);
                        e.slow_timer = f64::max(e.slow_timer, s.slow_time.unwrap_or(1.0));
                    }
                }
                j += 1;
            }
            self.events.push(Event::Splash { x: p.x, y: p.y, r });
            false
        });
        self.projectiles = flying;
    }

    // ── Damage, death, splitting ─────────────────────────────────────────────

    fn damage(&mut self, by: Option<u32>, i: usize, amount: f64, pierce: bool, electric: bool, grid: &Grid) {
        let dealt = self.enemies[i].take(amount, pierce, electric);
        if let Some(by) = by {
            if let Some(t) = self.owner(by) {
                t.dmg += dealt;
            }
            let id = self.enemies[i].id;
            match self.last_hit.iter_mut().find(|(e, _)| *e == id) {
                Some(had) => had.1 = by,
                None => self.last_hit.push((id, by)),
            }
        }
        let def = self.enemies[i].def();
        if let Some(brood) = &def.brood
            && self.enemies[i].active
        {
            let e = &self.enemies[i];
            let lost = 1.0 - e.health / e.max_health;
            let max = (1.0 / brood.every + 0.5).floor() as u32 - 1;
            while self.enemies[i].brood_level < max && lost >= f64::from(self.enemies[i].brood_level + 1) * brood.every
            {
                self.enemies[i].brood_level += 1;
                for n in 0..brood.count {
                    self.spawn_child(i, brood.is, n, grid);
                }
                let e = &self.enemies[i];
                self.events.push(Event::Brood { x: e.x, y: e.y });
            }
        }
        let e = &mut self.enemies[i];
        if def.shed.is_some() && e.active && !e.shed && e.health < e.max_health / 2.0 {
            e.shed = true;
            e.shield = 0.0;
            let (x, y) = (e.x, e.y);
            self.events.push(Event::Shed { x, y });
        }
    }

    fn spawn_child(&mut self, parent: usize, kind: EnemyType, n: u32, grid: &Grid) {
        let (lane, wave, dist) = {
            let p = &self.enemies[parent];
            (p.lane, p.wave, p.dist)
        };
        let hp = self.hp_for(wave);
        let phase = self.wobble();
        let id = self.next_id();
        let mut child = Enemy::new(id, kind, lane, wave, hp, phase);
        child.dist = f64::max(0.0, dist - 8.0 - f64::from(n) * 10.0);
        let p = grid.lanes[lane].position(child.dist);
        (child.x, child.y) = (p.x, p.y);
        self.enemies.push(child);
    }

    fn collect_dead(&mut self, grid: &Grid) {
        let dead: Vec<usize> =
            (0..self.enemies.len()).filter(|&i| !self.enemies[i].active && self.enemies[i].health <= 0.0).collect();
        for i in dead {
            let e = &self.enemies[i];
            let (id, def, kind, x, y, wave) = (e.id, e.def(), e.r#type, e.x, e.y, e.wave);
            let bounty = (def.bounty * bounty_scale(wave) + 0.5).floor();
            let boss = def.boss == Some(true);
            if let Some(&(_, killer)) = self.last_hit.iter().find(|(e, _)| *e == id)
                && let Some(t) = self.owner(killer)
            {
                t.kills += 1.0;
            }
            self.stats.kills += 1;
            if boss {
                self.stats.bosses_killed += 1;
            }
            self.earn(bounty);
            self.events.push(Event::Kill { enemy: kind, x, y, boss, bounty, wave });
            if let Some(split) = &def.split {
                for n in 0..split.count {
                    self.spawn_child(i, split.is, n, grid);
                }
            }
            self.enemies[i].health = 1.0; // done with
        }
        let enemies = &self.enemies;
        self.last_hit.retain(|(id, _)| enemies.iter().any(|e| e.id == *id && e.active));
        self.enemies.retain(|e| e.active);
    }

    // ── Save and restore (build phase only) ──────────────────────────────────

    pub fn save(&self, elapsed_ms: f64) -> Option<RunSave> {
        (self.phase == Phase::Build).then(|| RunSave {
            v: 1,
            map: self.map,
            seed: self.seed,
            wave: self.wave,
            serum: self.serum,
            integrity: self.integrity,
            score: self.score,
            victory_shown: self.victory_shown,
            elapsed_ms,
            stats: self.stats.clone(),
            towers: self
                .towers
                .iter()
                .map(|t| SavedTower {
                    r#type: t.r#type.word().into(),
                    cx: t.cx,
                    cy: t.cy,
                    tier: t.tier as f64,
                    mode: t.mode,
                    invested: t.invested,
                    dmg: t.dmg,
                    kills: t.kills,
                })
                .collect(),
        })
    }

    pub fn restore(save: &RunSave) -> Self {
        let mut sim = Self::new(save.map, save.seed);
        sim.wave = save.wave;
        sim.cleared = save.wave;
        sim.serum = save.serum;
        sim.integrity = save.integrity;
        sim.score = save.score;
        sim.victory_shown = save.victory_shown;
        sim.stats = save.stats.clone();
        for s in &save.towers {
            let Some(kind) = super::data::TOWERS.into_iter().find(|t| t.word() == s.r#type) else { continue };
            if !sim.can_build(s.cx, s.cy) {
                continue;
            }
            let id = sim.next_id();
            let mut t = Tower::new(id, s.cx, s.cy, kind);
            t.tier = (s.tier as i32).clamp(0, 2) as usize;
            t.mode = s.mode;
            t.invested = s.invested;
            t.dmg = s.dmg;
            t.kills = s.kills;
            sim.towers.push(t);
        }
        sim
    }

    /// The state after an act, or None when it is refused. Its events are the act's own.
    pub fn after(&self, act: &Act) -> Option<Self> {
        let mut sim = self.clone();
        sim.events.clear();
        sim.grid();
        let done = match *act {
            Act::Place { r#type, cx, cy } => sim.place(r#type, cx, cy).is_ok(),
            Act::Upgrade(id) => sim.upgrade(id).is_ok(),
            Act::Sell(id) => sim.sell(id).is_ok(),
            Act::Mode { id, mode } => sim.set_mode(id, mode),
            Act::Start => sim.start_wave(),
            Act::Overtime => sim.continue_overtime(),
            Act::Step(n) => {
                let running = sim.phase == Phase::Wave;
                for _ in 0..n {
                    sim.step();
                }
                running
            }
            Act::Resume => match sim.save(0.0) {
                Some(save) => {
                    sim = Self::restore(&save);
                    true
                }
                None => false,
            },
        };
        done.then_some(sim)
    }
}
