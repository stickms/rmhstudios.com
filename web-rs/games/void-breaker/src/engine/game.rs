//! The engine (`engine/game.ts`): the run, its waves and the player. The enemies are in `enemies.rs`, what hits what
//! in `combat.rs`.

use kit::js::mulberry32;

use super::abilities::Abilities;
use super::ally::Ally;
use super::assist::Flags;
use super::consts::*;
use super::data::{self, map_for_wave};
use super::dialogue::Dialogue;
use super::jsmath::{atan2, clamp, cos, norm, round, sin};
use super::map::{self, Obstacle};
use super::meta::{Bonuses, Modifiers};
use super::state::*;
use super::tables::{CharacterDef, FireMode, MapDef, UpgradeId, WeaponDef, WeaponId};
use super::upgrades::{self, Choice, Stacks, Stats};

/// A sound a step asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sfx {
    pub name: &'static str,
    pub pitch: Option<f64>,
    pub gain: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    pub id: UpgradeId,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunStats {
    pub score: f64,
    pub wave: i32,
    pub enemies_killed: f64,
    pub shards_collected: f64,
    pub max_multiplier: f64,
    pub time_survived_ms: f64,
    pub detonations: f64,
    pub bosses_killed: f64,
    pub boss_rush: bool,
    pub victory: bool,
    pub max_combo: u32,
    pub focus_used: f64,
    /// The most taken first.
    pub upgrades: Vec<Build>,
}

/// Where the next search of each pool begins.
#[derive(Clone, Copy, Default)]
pub(super) struct Cursors {
    pub projectiles: usize,
    pub shards: usize,
    pub particles: usize,
    pub hearts: usize,
}

/// The first free slot at or after `from`, around once (`engine/pool.ts`).
pub(super) fn claim<T>(pool: &[T], from: &mut usize, free: impl Fn(&T) -> bool) -> Option<usize> {
    let n = pool.len();
    for k in 0..n {
        let index = (*from + k) % n;
        if free(&pool[index]) {
            *from = (index + 1) % n;
            return Some(index);
        }
    }
    None
}

#[derive(Clone)]
pub struct Game {
    pub state: Phase,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    pub shards: Vec<Shard>,
    pub particles: Vec<Particle>,
    pub hearts: Vec<Heart>,
    pub popups: Vec<Popup>,
    pub shockwaves: Vec<Shockwave>,
    pub(super) cursors: Cursors,

    pub wave: i32,
    pub wave_break_timer: f64,
    pub wave_enemies_alive: i32,
    pub countdown_timer: f64,
    pub elapsed_ms: f64,

    pub score: f64,
    pub shard_multiplier: f64,
    pub combo_count: u32,
    pub combo_timer: f64,
    pub combo_multiplier: f64,
    pub surge_multiplier: f64,
    pub(super) surge_peak: f64,
    pub(super) surge_timer: f64,
    pub max_multiplier: f64,
    pub max_combo: u32,
    pub enemies_killed: f64,
    pub shards_collected: f64,
    pub detonations: f64,
    pub bosses_killed: f64,
    /// Every wave is a boss wave. Set before `start`.
    pub boss_rush: bool,
    pub victory: bool,
    pub focus_used: f64,

    pub shake_x: f64,
    pub shake_y: f64,
    pub trauma: f64,
    pub slow_mo_timer: f64,
    pub arena_phase: f64,
    pub wing_level: usize,

    pub stats: Stats,
    pub stacks: Stacks,
    pub pending_upgrades: Vec<Choice>,
    pub upgrade_is_boss_reward: bool,
    pub meta_bonuses: Option<Bonuses>,
    pub character: Option<&'static CharacterDef>,
    pub weapon: &'static WeaponDef,
    pub orbitals: Vec<(f64, f64)>,
    pub(super) orbital_phase: f64,
    pub modifiers: Modifiers,

    pub sfx: Vec<Sfx>,
    pub hit_stop_timer: f64,
    pub(super) heartbeat_timer: f64,

    pub dialogue: Dialogue,
    pub wave_start_count: i32,
    pub wave_killed_count: i32,

    pub ally: Ally,
    pub abilities: Abilities,
    pub map: &'static MapDef,
    pub obstacles: Vec<Obstacle>,
    pub arena_shrink: f64,
    pub controls_inverted: bool,
    pub(super) invert_timer: f64,
    pub(super) invert_cooldown: f64,
    pub boss_name: &'static str,

    pub(super) next_id: u32,
    pub(super) shot_count: u64,
    pub(super) prev: Input,
    pub assist: Flags,
    /// `Math.random`, seeded: a run can be played again.
    pub rng: i32,
}

impl Game {
    pub fn new(seed: i32) -> Self {
        Self {
            state: Phase::Menu,
            player: Player::default(),
            enemies: (0..MAX_ENEMIES).map(|i| Enemy::empty(i as u32)).collect(),
            projectiles: vec![
                Projectile { is_player: true, last_hit_id: -1, ..Projectile::default() };
                MAX_PROJECTILES
            ],
            shards: vec![Shard::default(); MAX_SHARDS_POOL],
            particles: vec![Particle::default(); MAX_PARTICLES],
            hearts: vec![Heart { max_lifetime: HEART_PICKUP_LIFETIME, ..Heart::default() }; MAX_HEART_PICKUPS],
            popups: Vec::new(),
            shockwaves: Vec::new(),
            cursors: Cursors::default(),
            wave: 0,
            wave_break_timer: 0.0,
            wave_enemies_alive: 0,
            countdown_timer: 0.0,
            elapsed_ms: 0.0,
            score: 0.0,
            shard_multiplier: 1.0,
            combo_count: 0,
            combo_timer: 0.0,
            combo_multiplier: 1.0,
            surge_multiplier: 1.0,
            surge_peak: 1.0,
            surge_timer: 0.0,
            max_multiplier: 1.0,
            max_combo: 0,
            enemies_killed: 0.0,
            shards_collected: 0.0,
            detonations: 0.0,
            bosses_killed: 0.0,
            boss_rush: false,
            victory: false,
            focus_used: 0.0,
            shake_x: 0.0,
            shake_y: 0.0,
            trauma: 0.0,
            slow_mo_timer: 0.0,
            arena_phase: 0.0,
            wing_level: 0,
            stats: Stats::default(),
            stacks: Stacks::default(),
            pending_upgrades: Vec::new(),
            upgrade_is_boss_reward: false,
            meta_bonuses: None,
            character: None,
            weapon: data::weapon(WeaponId::Pulse),
            orbitals: Vec::new(),
            orbital_phase: 0.0,
            modifiers: Modifiers::default(),
            sfx: Vec::new(),
            hit_stop_timer: 0.0,
            heartbeat_timer: 0.0,
            dialogue: Dialogue::default(),
            wave_start_count: 0,
            wave_killed_count: 0,
            ally: Ally::default(),
            abilities: Abilities::new(),
            map: map_for_wave(1),
            obstacles: Vec::new(),
            arena_shrink: 0.0,
            controls_inverted: false,
            invert_timer: 0.0,
            invert_cooldown: 0.0,
            boss_name: "",
            next_id: 0,
            shot_count: 0,
            prev: Input::default(),
            assist: Flags::default(),
            rng: seed,
        }
    }

    pub(super) fn random(&mut self) -> f64 {
        mulberry32(&mut self.rng)
    }

    /// `startGame`.
    pub fn start(&mut self) {
        self.player = Player {
            x: ARENA_HW,
            y: ARENA_HH,
            radius: PLAYER_RADIUS,
            speed: PLAYER_SPEED,
            hp: PLAYER_HP,
            max_hp: PLAYER_HP,
            fire_rate: self.weapon.base_fire_interval,
            ..Player::default()
        };
        self.enemies.iter_mut().for_each(|e| e.active = false);
        self.projectiles.iter_mut().for_each(|p| p.active = false);
        for s in &mut self.shards {
            s.active = false;
            s.collected = false;
        }
        self.particles.iter_mut().for_each(|p| p.active = false);
        self.hearts.iter_mut().for_each(|h| h.active = false);
        self.popups.clear();
        self.shockwaves.clear();

        self.wave = 0;
        self.wave_break_timer = 0.0;
        self.wave_enemies_alive = 0;
        self.elapsed_ms = 0.0;
        self.score = 0.0;
        self.shard_multiplier = 1.0;
        self.combo_count = 0;
        self.combo_timer = 0.0;
        self.combo_multiplier = 1.0;
        self.surge_multiplier = 1.0;
        self.surge_peak = 1.0;
        self.surge_timer = 0.0;
        self.max_multiplier = 1.0;
        self.max_combo = 0;
        self.enemies_killed = 0.0;
        self.shards_collected = 0.0;
        self.detonations = 0.0;
        self.bosses_killed = 0.0;
        self.victory = false;
        self.focus_used = 0.0;
        self.next_id = 0;
        self.shot_count = 0;
        self.orbitals.clear();
        self.orbital_phase = 0.0;
        self.shake_x = 0.0;
        self.shake_y = 0.0;
        self.trauma = 0.0;
        self.slow_mo_timer = 0.0;
        self.hit_stop_timer = 0.0;
        self.heartbeat_timer = 0.0;
        self.sfx.clear();
        self.stats = Stats::default();
        self.stacks = Stacks::default();
        self.pending_upgrades.clear();
        self.upgrade_is_boss_reward = false;
        self.arena_phase = 0.0;
        self.wing_level = 0;
        // The four abilities that came later keep what was held, as there.
        self.prev.pause = false;
        self.prev.detonate = false;
        self.prev.dash = false;
        self.prev.focus = false;
        self.dialogue.reset();
        self.wave_start_count = 0;
        self.wave_killed_count = 0;
        self.ally = Ally::default();
        self.abilities = Abilities::new();
        self.map = map_for_wave(1);
        self.obstacles = map::build(self.map);
        self.arena_shrink = 0.0;
        self.controls_inverted = false;
        self.invert_timer = 0.0;
        self.invert_cooldown = 0.0;
        self.boss_name = "";

        let mut max_hp = PLAYER_HP;
        let mut start_shards = 0;
        if let Some(c) = self.character {
            max_hp += c.max_hp_delta;
            self.stats.damage_bonus += c.damage_bonus;
            self.stats.move_speed_mult *= c.move_speed_mult;
            self.stats.fire_rate_mult *= c.fire_rate_mult;
            self.stats.dash_cooldown_mult *= c.dash_cooldown_mult;
            start_shards += c.start_shards;
        }
        if let Some(mb) = self.meta_bonuses {
            max_hp += mb.bonus_max_hp;
            self.stats.damage_bonus += mb.damage_bonus;
            self.stats.move_speed_mult *= mb.move_speed_mult;
            self.stats.fire_rate_mult *= mb.fire_rate_mult;
            start_shards += mb.start_shards;
        }
        max_hp += self.modifiers.max_hp_delta;
        self.stats.damage_bonus += self.modifiers.damage_bonus;
        self.player.max_hp = max_hp.max(1.0);
        self.player.hp = self.player.max_hp;
        let mut i = 0;
        while i < start_shards && self.player.shards < MAX_SHARDS {
            let Some(at) = claim(&self.shards, &mut self.cursors.shards, |s| !s.active) else { break };
            let orbit_angle = self.random() * std::f64::consts::PI * 2.0;
            let orbit_speed = 2.0 + self.random() * 2.0;
            let (x, y) = (self.player.x, self.player.y);
            let s = &mut self.shards[at];
            s.active = true;
            s.collected = true;
            s.orbit_angle = orbit_angle;
            s.orbit_speed = orbit_speed;
            s.x = x;
            s.y = y;
            self.player.shards += 1;
            i += 1;
        }
        self.countdown_timer = COUNTDOWN_S;
        self.state = Phase::Countdown;
    }

    pub fn resume(&mut self) {
        if self.state == Phase::Paused {
            self.state = if self.wave_break_timer > 0.0 { Phase::WaveBreak } else { Phase::Playing };
            self.prev.pause = true;
        }
    }

    /// Pauses a running wave. False if there is none.
    pub fn pause(&mut self) -> bool {
        if !matches!(self.state, Phase::Playing | Phase::WaveBreak) {
            return false;
        }
        self.state = Phase::Paused;
        true
    }

    /// Save & Quit: nothing runs on behind the menu.
    pub fn quit_to_menu(&mut self) {
        self.state = Phase::Menu;
    }

    pub fn total_multiplier(&self) -> f64 {
        self.shard_multiplier * self.combo_multiplier * self.surge_multiplier
    }

    pub fn run_stats(&self) -> RunStats {
        let mut upgrades: Vec<Build> =
            self.stacks.0.iter().filter(|(_, n)| *n > 0).map(|&(id, count)| Build { id, count }).collect();
        kit::js::sort_few(&mut upgrades, |b| u32::MAX - b.count);
        RunStats {
            score: round(self.score),
            wave: self.wave,
            enemies_killed: self.enemies_killed,
            shards_collected: self.shards_collected,
            max_multiplier: round(self.max_multiplier * 10.0) / 10.0,
            time_survived_ms: round(self.elapsed_ms),
            detonations: self.detonations,
            bosses_killed: self.bosses_killed,
            boss_rush: self.boss_rush,
            victory: self.victory,
            max_combo: self.max_combo,
            focus_used: self.focus_used,
            upgrades,
        }
    }

    /// With no timed input, the countdown, the breather and a line on screen wait for the player.
    pub fn awaiting_continue(&self) -> bool {
        self.assist.untimed
            && (matches!(self.state, Phase::Countdown | Phase::WaveBreak) || self.dialogue.active.is_some())
    }

    pub fn assist_continue(&mut self) {
        if !self.assist.untimed {
            return;
        }
        if self.dialogue.active.is_some() {
            self.dialogue.dismiss();
        } else if self.state == Phase::Countdown {
            self.countdown_timer = 0.0;
        } else if self.state == Phase::WaveBreak {
            self.wave_break_timer = 0.0;
        }
    }

    pub fn update(&mut self, dt: f64, input: &Input) {
        let dt = dt.min(0.05) * self.assist.clock_scale;

        // Hit-stop: a freeze of a few frames on a big hit.
        if self.hit_stop_timer > 0.0 && matches!(self.state, Phase::Playing | Phase::WaveBreak) {
            self.hit_stop_timer -= dt;
            self.prev.pause = input.pause;
            return;
        }

        self.arena_phase += dt;

        if self.state == Phase::Countdown {
            if !self.assist.untimed {
                self.countdown_timer -= dt;
            }
            if self.countdown_timer <= 0.0 {
                self.state = Phase::Playing;
                self.next_wave();
            }
            return;
        }

        if matches!(self.state, Phase::Playing | Phase::WaveBreak) {
            if input.pause && !self.prev.pause {
                self.state = Phase::Paused;
                self.prev.pause = input.pause;
                return;
            }
            self.prev.pause = input.pause;

            self.elapsed_ms += dt * 1000.0;

            // The world slows as a boss dies.
            let mut slow = 1.0;
            if self.slow_mo_timer > 0.0 {
                self.slow_mo_timer = (self.slow_mo_timer - dt).max(0.0);
                slow = 0.35;
            }

            let world_dt = (if self.player.focus_active { dt * FOCUS_WORLD_SLOW } else { dt }) * slow;
            let player_dt = (if self.player.focus_active { dt * FOCUS_PLAYER_SLOW } else { dt }) * slow;

            self.update_player(player_dt, dt, input);
            self.update_projectiles(world_dt);
            self.update_enemies(world_dt);
            self.update_shards(player_dt);
            self.update_orbitals(world_dt);
            self.check_player_hits();
            self.check_enemy_proj_hits();
            self.check_contact();
            self.update_combo(dt);
            self.update_surge(dt);
            self.update_hearts(world_dt);
            self.update_particles(dt);
            self.update_popups(dt);
            self.update_shockwaves(dt);
            self.update_shake(dt);
            self.dialogue.update(dt, self.assist.untimed);
            self.dialogue.check_triggers(self.wave, self.wave_killed_count, self.wave_start_count);
            self.abilities.update(dt);

            if self.state == Phase::Playing && self.player.hp <= 1.0 && self.player.hp > 0.0 {
                self.heartbeat_timer -= dt;
                if self.heartbeat_timer <= 0.0 {
                    self.heartbeat_timer = 0.95;
                    self.sound("heartbeat");
                }
            } else {
                self.heartbeat_timer = 0.0;
            }

            if self.controls_inverted {
                self.invert_timer -= dt;
                if self.invert_timer <= 0.0 {
                    self.controls_inverted = false;
                    self.invert_cooldown = 12.0;
                    self.popup("REALITY RESTORED".into(), self.player.x, self.player.y - 40.0, 1.0, "#0066ff");
                }
            }
            if self.invert_cooldown > 0.0 {
                self.invert_cooldown -= dt;
            }

            self.update_ally(dt);
            self.check_hazard_contact();

            if self.assist.triggers(input.detonate, self.prev.detonate)
                && self.player.shards >= DET_MIN_SHARDS
                && self.player.detonate_cooldown <= 0.0
            {
                self.detonate();
            }
            self.prev.detonate = input.detonate;

            if self.assist.triggers(input.dash, self.prev.dash)
                && !self.player.dash_active
                && self.player.dash_cooldown <= 0.0
            {
                self.start_dash();
            }
            self.prev.dash = input.dash;

            if self.assist.triggers(input.focus, self.prev.focus)
                && !self.player.focus_active
                && self.player.focus_cooldown <= 0.0
            {
                self.start_focus();
            }
            self.prev.focus = input.focus;

            if self.assist.triggers(input.void_pulse, self.prev.void_pulse) {
                self.try_void_pulse();
            }
            self.prev.void_pulse = input.void_pulse;
            if self.assist.triggers(input.phase_shift, self.prev.phase_shift) {
                self.try_phase_shift();
            }
            self.prev.phase_shift = input.phase_shift;
            if self.assist.triggers(input.reflect_shield, self.prev.reflect_shield) {
                self.try_reflect_shield();
            }
            self.prev.reflect_shield = input.reflect_shield;
            if self.assist.triggers(input.ally_synergy, self.prev.ally_synergy) {
                self.try_ally_synergy();
            }
            self.prev.ally_synergy = input.ally_synergy;

            self.wing_level = 0;
            for i in (0..WING_LEVELS.len()).rev() {
                if self.player.shards >= WING_LEVELS[i] {
                    self.wing_level = i;
                    break;
                }
            }

            if self.state == Phase::WaveBreak {
                if !self.assist.untimed {
                    self.wave_break_timer -= dt;
                }
                if self.wave_break_timer <= 0.0 {
                    self.next_wave();
                    self.state = Phase::Playing;
                }
            }

            if self.state == Phase::Playing && self.wave_enemies_alive <= 0 {
                let bonus = f64::from(self.wave) * WAVE_BONUS_PER;
                self.score += bonus;
                if self.wave >= MAX_WAVE {
                    self.sound("waveClear");
                    self.victory = true;
                    self.state = Phase::GameOver;
                    return;
                }
                self.sound("waveClear");
                let text = ["WAVE ", &self.wave.to_string(), " CLEAR! +", &(bonus as i64).to_string()].concat();
                self.popup(text, self.player.x, self.player.y - 40.0, 2.0, "#ff6644");
                self.offer_upgrades(self.wave % BOSS_WAVE_INTERVAL == 0);
            }
        }

        if self.state == Phase::Paused {
            if input.pause && !self.prev.pause {
                self.resume();
            }
            self.prev.pause = input.pause;
        }
    }

    fn update_player(&mut self, player_dt: f64, raw_dt: f64, input: &Input) {
        if self.player.recoil > 0.0 {
            self.player.recoil = (self.player.recoil - raw_dt * 6.0).max(0.0);
        }
        if self.player.focus_active {
            self.player.focus_timer -= raw_dt;
            if self.player.focus_timer <= 0.0 {
                self.player.focus_active = false;
                self.player.focus_cooldown = FOCUS_COOLDOWN * self.stats.focus_cooldown_mult;
            }
        }
        if self.player.focus_cooldown > 0.0 {
            self.player.focus_cooldown -= raw_dt;
        }

        if self.player.dash_active {
            self.player.dash_timer -= raw_dt;
            self.player.x += self.player.dash_vx * raw_dt;
            self.player.y += self.player.dash_vy * raw_dt;
            self.spawn_particles(self.player.x, self.player.y, "#ff8844", 2, 40.0);
            if self.player.dash_timer <= 0.0 {
                self.player.dash_active = false;
                self.player.dash_cooldown = DASH_COOLDOWN * self.stats.dash_cooldown_mult;
            }
        } else {
            let (mut mx, mut my) = (0.0_f64, 0.0_f64);
            if input.up {
                my -= 1.0;
            }
            if input.down {
                my += 1.0;
            }
            if input.left {
                mx -= 1.0;
            }
            if input.right {
                mx += 1.0;
            }
            if self.controls_inverted {
                mx = -mx;
                my = -my;
            }
            if mx != 0.0 || my != 0.0 {
                let (nx, ny) = norm(mx, my);
                let speed = self.player.speed * self.stats.move_speed_mult;
                self.player.x += nx * speed * player_dt;
                self.player.y += ny * speed * player_dt;
            }
        }

        if self.player.dash_cooldown > 0.0 {
            self.player.dash_cooldown -= raw_dt;
        }

        if !self.obstacles.is_empty() {
            (self.player.x, self.player.y) =
                map::resolve(self.player.x, self.player.y, self.player.radius, &self.obstacles);
        }
        let p = &mut self.player;
        p.x = clamp(p.x, p.radius, ARENA_W - p.radius);
        p.y = clamp(p.y, p.radius, ARENA_H - p.radius);
        p.aim_angle = atan2(input.mouse_y - p.y, input.mouse_x - p.x);
        p.fire_timer -= player_dt;
        if p.detonate_cooldown > 0.0 {
            p.detonate_cooldown -= raw_dt;
        }
        if p.fire_timer <= 0.0 && self.state == Phase::Playing && !p.dash_active {
            p.fire_timer = p.fire_rate * self.stats.fire_rate_mult;
            self.fire_player();
        }
        self.shard_multiplier = 1.0 + f64::from(self.player.shards) * SHARD_MULT_PER;
        self.max_multiplier = self.max_multiplier.max(self.total_multiplier());
    }

    fn start_dash(&mut self) {
        let (c, s) = (cos(self.player.aim_angle), sin(self.player.aim_angle));
        let p = &mut self.player;
        p.dash_active = true;
        p.dash_timer = DASH_DURATION;
        p.dash_vx = c * DASH_SPEED;
        p.dash_vy = s * DASH_SPEED;
        p.invincible_until = p.invincible_until.max(self.elapsed_ms + DASH_DURATION * 1000.0);
        self.sound("dash");
    }

    fn start_focus(&mut self) {
        self.player.focus_active = true;
        self.player.focus_timer = FOCUS_DURATION;
        self.focus_used += 1.0;
        self.sound("focus");
        self.popup("F O C U S".into(), self.player.x, self.player.y - 30.0, 1.0, "#44ddff");
    }

    fn fire_player(&mut self) {
        let p = self.player;
        let s = self.stats;
        let w = self.weapon;
        let f = &w.fire;
        let count = (f64::from(f.pellets.unwrap_or(1)) + (s.projectile_count - 1.0)).max(1.0) as u32;
        let speed = w.base_proj_speed * s.proj_speed_mult;
        let mut damage = w.base_damage + s.damage_bonus;
        let mut empowered = false;
        if s.overcharge_every > 0.0 {
            self.shot_count += 1;
            if self.shot_count.is_multiple_of(s.overcharge_every as u64) {
                empowered = true;
                damage = round(damage * s.crit_mult.max(2.0));
            }
        }
        let step = f.spread.unwrap_or(0.12);
        let base = p.aim_angle - f64::from(count - 1) * step * 0.5;
        let lob = f.mode == FireMode::Lob;
        for i in 0..count {
            let Some(at) = claim(&self.projectiles, &mut self.cursors.projectiles, |p| !p.active) else { break };
            let a = base + f64::from(i) * step;
            let (c, sn) = (cos(a), sin(a));
            let slot = &mut self.projectiles[at];
            slot.active = true;
            slot.x = p.x + c * (p.radius + 4.0);
            slot.y = p.y + sn * (p.radius + 4.0);
            slot.vx = c * speed;
            slot.vy = sn * speed;
            slot.radius = w.base_proj_radius;
            slot.damage = damage;
            slot.is_player = true;
            slot.life = w.base_proj_life;
            slot.pierce = f64::from(f.pierce.unwrap_or(0)) + s.pierce;
            slot.last_hit_id = -1;
            slot.fuse = if lob { f.fuse.unwrap_or(1.1) } else { 0.0 };
            slot.blast_radius = if lob { f.blast_radius.unwrap_or(90.0) } else { 0.0 };
            slot.bounces = s.bounce_count;
            slot.chains = f64::from(f.chains.unwrap_or(0)) + s.chain_count;
            slot.explode_on_hit = s.explode_on_hit;
            slot.explode_radius = s.explode_radius;
            slot.homing = s.homing_turn;
        }
        if empowered {
            self.popup("OVERCHARGE".into(), p.x, p.y - 26.0, 0.5, "#ffe066");
        }
        self.player.recoil = 1.0;
    }

    fn update_surge(&mut self, dt: f64) {
        if self.surge_timer > 0.0 {
            self.surge_timer -= dt;
            let f = (self.surge_timer / SURGE_DURATION).max(0.0);
            self.surge_multiplier = 1.0 + (self.surge_peak - 1.0) * f;
            if self.surge_timer <= 0.0 {
                self.surge_multiplier = 1.0;
                self.surge_peak = 1.0;
            }
        }
    }

    fn update_combo(&mut self, dt: f64) {
        if self.combo_count > 0 {
            if !self.assist.untimed {
                self.combo_timer += dt;
            }
            if self.combo_timer >= COMBO_WINDOW {
                self.combo_count = 0;
                self.combo_timer = 0.0;
                self.combo_multiplier = 1.0;
            }
        }
    }

    pub(super) fn register_kill(&mut self) {
        self.combo_count += 1;
        self.combo_timer = 0.0;
        self.combo_multiplier = (1.0 + f64::from(self.combo_count) * COMBO_MULT_PER).min(COMBO_MAX_MULT);
        self.max_combo = self.max_combo.max(self.combo_count);
        if self.player.focus_cooldown > 0.0 {
            self.player.focus_cooldown -= FOCUS_COMBO_REDUCE;
        }
    }

    pub(super) fn next_wave(&mut self) {
        self.wave =
            if self.boss_rush { (self.wave / BOSS_WAVE_INTERVAL + 1) * BOSS_WAVE_INTERVAL } else { self.wave + 1 };
        self.wave_killed_count = 0;

        let unlocked = self.abilities.check_unlocks(self.wave);
        if !unlocked.is_empty() {
            self.sound("unlock");
        }
        for cfg in unlocked {
            let text = ["ABILITY UNLOCKED: ", &cfg.name, " [", &cfg.keybind, "]"].concat();
            self.popup(text, self.player.x, self.player.y - 50.0, 3.5, "#00f5ff");
        }

        if self.wave == 15 && !self.ally.active {
            self.ally.spawn(self.player.x - 80.0, self.player.y);
            self.popup("LIN JOINS YOU".into(), self.player.x, self.player.y - 70.0, 3.0, "#00ff88");
        }

        let map_now = map_for_wave(self.wave);
        if map_now.id != self.map.id {
            self.map = map_now;
            self.obstacles = map::build(map_now);
        }

        if self.wave % BOSS_WAVE_INTERVAL == 0 {
            self.spawn_boss();
            return;
        }
        self.spawn_wave();
    }

    fn offer_upgrades(&mut self, boss_reward: bool) {
        self.hit_stop_timer = 0.0;
        let choices = upgrades::roll(&self.stacks, 3, boss_reward, &mut self.rng);
        if choices.is_empty() {
            self.state = Phase::WaveBreak;
            self.wave_break_timer = WAVE_BREAK_S;
            return;
        }
        self.pending_upgrades = choices;
        self.upgrade_is_boss_reward = boss_reward;
        self.state = Phase::Upgrade;
    }

    pub fn apply_upgrade(&mut self, id: UpgradeId) {
        if self.state != Phase::Upgrade || !self.pending_upgrades.iter().any(|c| c.id == id) {
            return;
        }
        self.stats.apply(id);
        self.stacks.set(id, self.stacks.of(id) + 1);
        if id == UpgradeId::Vitality {
            self.player.max_hp = PLAYER_HP + self.stats.max_hp_bonus;
            self.player.hp = self.player.max_hp;
        }
        self.pending_upgrades.clear();
        self.upgrade_is_boss_reward = false;
        self.sound("unlock");
        self.state = Phase::WaveBreak;
        self.wave_break_timer = WAVE_BREAK_S;
    }

    pub(super) fn spawn_particles(&mut self, x: f64, y: f64, color: &'static str, count: u32, range: f64) {
        for _ in 0..count {
            let Some(at) = claim(&self.particles, &mut self.cursors.particles, |p| !p.active) else { break };
            let a = self.random() * std::f64::consts::PI * 2.0;
            let speed = range * 0.4 + self.random() * range * 0.6;
            let life = 0.3 + self.random() * 0.4;
            let size = 2.0 + self.random() * 4.0;
            self.particles[at] = Particle {
                active: true,
                x,
                y,
                vx: cos(a) * speed,
                vy: sin(a) * speed,
                life,
                max_life: life,
                color,
                size,
            };
        }
    }

    fn update_particles(&mut self, dt: f64) {
        for p in self.particles.iter_mut().filter(|p| p.active) {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vx *= 0.96;
            p.vy *= 0.96;
            p.life -= dt;
            if p.life <= 0.0 {
                p.active = false;
            }
        }
    }

    pub(super) fn popup(&mut self, text: String, x: f64, y: f64, life: f64, color: &'static str) {
        self.popups.push(Popup { text, x, y, life, max_life: life, color });
    }

    fn update_popups(&mut self, dt: f64) {
        for p in &mut self.popups {
            p.life -= dt;
            p.y -= 30.0 * dt;
        }
        self.popups.retain(|p| p.life > 0.0);
    }

    pub(super) fn shockwave(&mut self, x: f64, y: f64, max_radius: f64, color: &'static str, width: f64) {
        if self.shockwaves.len() > 24 {
            return;
        }
        self.shockwaves.push(Shockwave { x, y, radius: 0.0, max_radius, life: 0.45, max_life: 0.45, color, width });
    }

    fn update_shockwaves(&mut self, dt: f64) {
        self.shockwaves.retain_mut(|s| {
            s.life -= dt;
            if s.life <= 0.0 {
                return false;
            }
            let t = 1.0 - s.life / s.max_life;
            s.radius = s.max_radius * (1.0 - (1.0 - t) * (1.0 - t));
            true
        });
    }

    pub(super) fn add_trauma(&mut self, amount: f64) {
        if self.assist.calm {
            return;
        }
        self.trauma = 0.0_f64.max(1.0_f64.min(self.trauma + amount));
    }

    pub(super) fn shake(&mut self, magnitude: f64) {
        self.add_trauma((magnitude / 16.0).min(1.0));
    }

    fn update_shake(&mut self, dt: f64) {
        self.trauma = (self.trauma - 1.25 * dt).max(0.0);
        let shake = self.trauma * self.trauma * 9.0;
        if shake > 0.001 {
            self.shake_x = (self.random() - 0.5) * 2.0 * shake;
            self.shake_y = (self.random() - 0.5) * 2.0 * shake;
        } else {
            self.shake_x = 0.0;
            self.shake_y = 0.0;
        }
    }

    fn push_sound(&mut self, sfx: Sfx) {
        if self.sfx.len() > 64 {
            return;
        }
        self.sfx.push(sfx);
    }

    pub(super) fn sound(&mut self, name: &'static str) {
        self.push_sound(Sfx { name, pitch: None, gain: None });
    }

    pub(super) fn sound_at(&mut self, name: &'static str, pitch: f64) {
        self.push_sound(Sfx { name, pitch: Some(pitch), gain: None });
    }

    pub(super) fn sound_gain(&mut self, name: &'static str, gain: f64) {
        self.push_sound(Sfx { name, pitch: None, gain: Some(gain) });
    }

    pub(super) fn hit_stop(&mut self, ms: f64) {
        if self.assist.calm {
            return;
        }
        let s = ms / 1000.0;
        if s > self.hit_stop_timer {
            self.hit_stop_timer = s.min(0.25);
        }
    }

    fn try_ally_synergy(&mut self) {
        if !self.ally.active || !self.abilities.try_ally_synergy() {
            return;
        }
        self.popup("ALLY SYNERGY!".into(), self.ally.x, self.ally.y - 40.0, 2.0, "#00ff88");
    }

    fn update_ally(&mut self, dt: f64) {
        let damage = if self.abilities.ally_synergy_active { ALLY_PROJ_DAMAGE * 2.0 } else { ALLY_PROJ_DAMAGE };
        let cursor = &mut self.cursors.projectiles;
        let downed = self.ally.update(
            dt,
            self.player.x,
            self.player.y,
            &self.enemies,
            &mut self.projectiles,
            &self.obstacles,
            &mut self.rng,
            |projectiles, x, y, angle| {
                let Some(at) = claim(projectiles, cursor, |p| !p.active) else { return };
                let proj = &mut projectiles[at];
                proj.active = true;
                proj.x = x;
                proj.y = y;
                proj.vx = cos(angle) * ALLY_PROJ_SPEED;
                proj.vy = sin(angle) * ALLY_PROJ_SPEED;
                proj.radius = 4.0;
                proj.damage = damage;
                proj.is_player = true;
                proj.life = 2.0;
                proj.pierce = 0.0;
                proj.last_hit_id = -1;
            },
        );
        if downed {
            self.popup("LIN IS DOWN!".into(), self.ally.x, self.ally.y - 30.0, 2.0, "#00ff88");
        }
    }
}
