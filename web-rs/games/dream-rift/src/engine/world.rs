//! The world: bullets, shots, items, enemies, effects, the ships and the boss, stepped one fixed frame at a time
//! (`engine/sim/world.ts`, function for function).

use super::data::{self, CharId, Color, Shape, SpellCard, Variant};
use super::math::{atan2, clamp, cos, hypot, sin, PI, TAU};
use super::patterns::{self, Ctx};
use super::pool::{Keep, Pool};
use super::rng::Rng;
use super::tables::{Archetype, DifficultyMul, ItemDrop};
use super::{PLAYFIELD_H, PLAYFIELD_W, POWER_MAX};
use kit::data::Text;

const BOMB_DURATION: i32 = 150;
const BOMB_INVULN: i32 = 120;
const DEATHBOMB_FRAMES: i32 = 8;
const INVULN_RESPAWN: i32 = 180;
const ITEM_ATTRACT_RADIUS: f64 = 64.0;
const ITEM_COLLECT_RADIUS: f64 = 14.0;
const GRAZE_SCORE: f64 = 300.0;
const PLAYER_MARGIN: f64 = 8.0;
const POC_LINE_Y: f64 = 120.0;
const POINT_ITEM_BASE: f64 = 12000.0;
const RESPAWN_FRAMES: i32 = 30;

#[derive(Clone, Debug)]
pub struct Bullet {
    pub x: f64,
    pub y: f64,
    pub prev_x: f64,
    pub prev_y: f64,
    pub vx: f64,
    pub vy: f64,
    pub speed: f64,
    pub angle: f64,
    pub accel: f64,
    pub angular_vel: f64,
    pub min_speed: f64,
    pub max_speed: f64,
    pub radius: f64,
    pub draw_radius: f64,
    pub shape: Shape,
    pub color: Color,
    pub age: i32,
    pub ttl: i32,
    pub grazed_mask: u8,
    pub spin: f64,
    pub dying: i32,
}

impl Default for Bullet {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            prev_x: 0.0,
            prev_y: 0.0,
            vx: 0.0,
            vy: 0.0,
            speed: 0.0,
            angle: 0.0,
            accel: 0.0,
            angular_vel: 0.0,
            min_speed: 0.0,
            max_speed: 99.0,
            radius: 3.0,
            draw_radius: 6.0,
            shape: Shape::Orb,
            color: Color::Red,
            age: 0,
            ttl: -1,
            grazed_mask: 0,
            spin: 0.0,
            dying: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind {
    Amulet,
    Star,
    Wave,
    Lance,
}

impl ShotKind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Amulet => "amulet",
            Self::Star => "star",
            Self::Wave => "wave",
            Self::Lance => "lance",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub x: f64,
    pub y: f64,
    pub prev_x: f64,
    pub prev_y: f64,
    pub vx: f64,
    pub vy: f64,
    pub damage: f64,
    pub radius: f64,
    pub owner_slot: usize,
    pub kind: ShotKind,
    pub color: Color,
    pub homing: bool,
    pub target_id: i32,
    pub age: i32,
    pub pierce: i32,
}

impl Default for Shot {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            prev_x: 0.0,
            prev_y: 0.0,
            vx: 0.0,
            vy: 0.0,
            damage: 0.0,
            radius: 4.0,
            owner_slot: 0,
            kind: ShotKind::Amulet,
            color: Color::Red,
            homing: false,
            target_id: -1,
            age: 0,
            pierce: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemKind {
    #[default]
    Power,
    Point,
    Life,
    Bomb,
}

impl ItemKind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Power => "power",
            Self::Point => "point",
            Self::Life => "life",
            Self::Bomb => "bomb",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub x: f64,
    pub y: f64,
    pub prev_x: f64,
    pub prev_y: f64,
    pub vx: f64,
    pub vy: f64,
    pub kind: ItemKind,
    pub age: i32,
    pub attracted: bool,
    pub value: f64,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub id: i32,
    pub x: f64,
    pub y: f64,
    pub prev_x: f64,
    pub prev_y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub radius: f64,
    pub variant: Variant,
    pub color: Color,
    pub age: i32,
    pub lifetime: f64,
    pub enter_x: f64,
    pub enter_y: f64,
    pub hold_frames: f64,
    pub exit_dir: f64,
    pub speed: f64,
    pub pattern: &'static str,
    pub drops: ItemDrop,
    pub dead: bool,
    pub hit_flash: i32,
}

impl Default for Enemy {
    fn default() -> Self {
        Self {
            id: 0,
            x: 0.0,
            y: 0.0,
            prev_x: 0.0,
            prev_y: 0.0,
            hp: 10.0,
            max_hp: 10.0,
            radius: 12.0,
            variant: Variant::Sprite,
            color: Color::Red,
            age: 0,
            lifetime: 600.0,
            enter_x: 0.0,
            enter_y: 0.0,
            hold_frames: 120.0,
            exit_dir: -PI / 2.0,
            speed: 1.2,
            pattern: "none",
            drops: ItemDrop { power: 0, point: 0, life: 0, bomb: 0 },
            dead: false,
            hit_flash: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectKind {
    #[default]
    Spark,
    Death,
    Graze,
    Spell,
    Pop,
}

impl EffectKind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Spark => "spark",
            Self::Death => "death",
            Self::Graze => "graze",
            Self::Spell => "spell",
            Self::Pop => "pop",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Effect {
    pub x: f64,
    pub y: f64,
    pub prev_x: f64,
    pub prev_y: f64,
    pub vx: f64,
    pub vy: f64,
    pub age: i32,
    pub ttl: f64,
    pub kind: EffectKind,
    pub color: Text,
    pub size: f64,
}

impl Default for Effect {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            prev_x: 0.0,
            prev_y: 0.0,
            vx: 0.0,
            vy: 0.0,
            age: 0,
            ttl: 30.0,
            kind: EffectKind::Spark,
            color: Text("#fff"),
            size: 4.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Boss {
    pub x: f64,
    pub y: f64,
    pub prev_x: f64,
    pub prev_y: f64,
    pub target_x: f64,
    pub target_y: f64,
    pub hp: f64,
    pub phase_max_hp: f64,
    pub phase_index: usize,
    pub phase_start_frame: i64,
    pub time_left_frames: f64,
    pub theme_index: usize,
    pub cards: &'static [SpellCard],
    pub defeated: bool,
    pub intro_frames: i32,
    pub move_timer: i32,
    pub hit_flash: i32,
    pub name: &'static str,
}

impl Boss {
    pub fn card(&self) -> Option<&'static SpellCard> {
        self.cards.get(self.phase_index)
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    pub slot: usize,
    pub user_id: String,
    pub name: String,
    pub char_id: CharId,
    pub joined: bool,
    pub x: f64,
    pub y: f64,
    pub lives: f64,
    pub bombs: f64,
    pub power: f64,
    pub graze: u32,
    pub score: f64,
    pub point_items: u32,
    pub hitbox_r: f64,
    pub invuln: i32,
    pub deathbomb_window: i32,
    pub bomb_active: i32,
    pub dead: bool,
    pub respawn_timer: i32,
    pub focus: bool,
    pub firing: bool,
    pub shot_cd: f64,
    pub is_local: bool,
    pub render_x: f64,
    pub render_y: f64,
    pub prev_render_x: f64,
    pub prev_render_y: f64,
    pub move_dir: f64,
    pub deaths: u32,
    pub spells_captured: u32,
    pub anim_time: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub shot: bool,
    pub bomb: bool,
    pub focus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Graze,
    EnemyKilled,
    PlayerDeath,
    Bomb,
    ItemCollect,
    Extend,
    BossHit,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub slot: usize,
}

#[derive(Default)]
pub struct StepResult {
    pub events: Vec<Event>,
    pub local_boss_damage: f64,
    pub local_died: bool,
    pub local_bombed: bool,
}

pub struct World {
    /// Assist (no timed input). Never set in a shared simulation.
    pub assist_graze_radius: f64,
    pub assist_deathbomb_frames: i32,
    pub bullets: Pool<Bullet>,
    pub shots: Pool<Shot>,
    pub items: Pool<Item>,
    pub enemies: Pool<Enemy>,
    pub effects: Pool<Effect>,
    pub players: Vec<Player>,
    pub boss: Option<Boss>,
    pub rng: Rng,
    pub frame: i64,
    pub diff: DifficultyMul,
    pub local_slot: usize,
    pub theme_colors: &'static [Color],
    pub boss_vulnerable: bool,
    /// Only the host picks where the boss goes next.
    pub is_host_boss: bool,
    inputs: [Option<Input>; 4],
}

const FIRST_COLORS: [Color; 4] = [Color::Red, Color::Orange, Color::Yellow, Color::White];

/// Adds an effect to a pool that is not the world's own field at the moment.
#[allow(clippy::too_many_arguments)]
pub fn effect(
    effects: &mut Pool<Effect>,
    kind: EffectKind,
    x: f64,
    y: f64,
    color: &'static str,
    size: f64,
    ttl: f64,
    vx: f64,
    vy: f64,
) {
    let Some(e) = effects.acquire() else { return };
    *e = Effect { x, y, prev_x: x, prev_y: y, vx, vy, age: 0, ttl, kind, color: Text(color), size };
}

fn item(items: &mut Pool<Item>, rng: &mut Rng, kind: ItemKind, x: f64, y: f64) {
    let Some(it) = items.acquire() else { return };
    let vx = (rng.next() * 2.0 - 1.0) * 0.6;
    let value = if kind == ItemKind::Point { POINT_ITEM_BASE } else { 1.0 };
    *it = Item { x, y, prev_x: x, prev_y: y, vx, vy: -1.8, kind, age: 0, attracted: false, value };
}

impl World {
    pub fn new(diff: DifficultyMul, seed: u32) -> Self {
        Self {
            assist_graze_radius: 0.0,
            assist_deathbomb_frames: 0,
            bullets: Pool::new(4096),
            shots: Pool::new(512),
            items: Pool::new(512),
            enemies: Pool::new(128),
            effects: Pool::new(512),
            players: Vec::new(),
            boss: None,
            rng: Rng::new(seed),
            frame: 0,
            diff,
            local_slot: 0,
            theme_colors: &FIRST_COLORS,
            boss_vulnerable: true,
            is_host_boss: true,
            inputs: [None; 4],
        }
    }

    pub fn player(&self, slot: usize) -> Option<&Player> {
        // The ships are kept by their place in the roster, which the hub fills by slot.
        self.players.get(slot)
    }

    pub fn set_local_input(&mut self, slot: usize, input: Input) {
        if let Some(at) = self.inputs.get_mut(slot) {
            *at = Some(input);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_remote_state(
        &mut self,
        slot: usize,
        x: f64,
        y: f64,
        firing: bool,
        focus: bool,
        lives: f64,
        bombs: f64,
        dead: bool,
    ) {
        let Some(p) = self.players.get_mut(slot).filter(|p| !p.is_local) else { return };
        (p.x, p.y, p.firing, p.focus, p.lives, p.bombs, p.dead) = (x, y, firing, focus, lives, bombs, dead);
    }

    pub fn spawn_enemy(&mut self, def: Enemy) {
        let Some(e) = self.enemies.acquire() else { return };
        *e = Enemy { age: 0, dead: false, hit_flash: 0, max_hp: def.hp, prev_x: def.x, prev_y: def.y, ..def };
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_effect(
        &mut self,
        kind: EffectKind,
        x: f64,
        y: f64,
        color: &'static str,
        size: f64,
        ttl: f64,
        vx: f64,
        vy: f64,
    ) {
        effect(&mut self.effects, kind, x, y, color, size, ttl, vx, vy);
    }

    pub fn clear_all_bullets(&mut self, to_items: bool) {
        let Self { bullets, items, effects, rng, .. } = self;
        bullets.each(|b| {
            if to_items && rng.next() < 0.25 {
                item(items, rng, ItemKind::Point, b.x, b.y);
            }
            effect(effects, EffectKind::Pop, b.x, b.y, "#ffffff", 3.0, 12.0, 0.0, 0.0);
            Keep::Release
        });
    }

    fn nearest_player(&self, x: f64, y: f64) -> (f64, f64) {
        let mut best = (PLAYFIELD_W / 2.0, PLAYFIELD_H - 40.0);
        let mut near = f64::INFINITY;
        for p in &self.players {
            if !p.joined || p.dead {
                continue;
            }
            let d = (p.x - x) * (p.x - x) + (p.y - y) * (p.y - y);
            if d < near {
                near = d;
                best = (p.x, p.y);
            }
        }
        best
    }

    pub fn nearest_enemy_id(&self, x: f64, y: f64) -> i32 {
        let mut id = -1;
        let mut near = f64::INFINITY;
        for e in self.enemies.iter() {
            if e.dead {
                continue;
            }
            let d = (e.x - x) * (e.x - x) + (e.y - y) * (e.y - y);
            if d < near {
                near = d;
                id = e.id;
            }
        }
        if let Some(boss) = self.boss.as_ref().filter(|b| b.intro_frames <= 0) {
            let d = (boss.x - x) * (boss.x - x) + (boss.y - y) * (boss.y - y);
            if d < near {
                id = -2;
            }
        }
        id
    }

    pub fn step(&mut self) -> StepResult {
        self.frame += 1;
        let mut result = StepResult::default();
        self.snapshot_prev();
        self.update_bullets();
        self.update_players(&mut result);
        result.local_boss_damage = self.update_shots(&mut result.events);
        self.update_enemies(&mut result.events);
        self.update_boss();
        self.update_items(&mut result.events);
        self.update_effects();
        result
    }

    /// Only the particles move, the rest of the field holds still: the end of a run.
    pub fn cosmetic_tick(&mut self) {
        self.effects.each(|e| {
            (e.prev_x, e.prev_y) = (e.x, e.y);
            Keep::Yes
        });
        self.update_effects();
    }

    fn snapshot_prev(&mut self) {
        self.bullets.each(|b| {
            (b.prev_x, b.prev_y) = (b.x, b.y);
            Keep::Yes
        });
        self.shots.each(|s| {
            (s.prev_x, s.prev_y) = (s.x, s.y);
            Keep::Yes
        });
        self.items.each(|i| {
            (i.prev_x, i.prev_y) = (i.x, i.y);
            Keep::Yes
        });
        self.enemies.each(|e| {
            (e.prev_x, e.prev_y) = (e.x, e.y);
            Keep::Yes
        });
        self.effects.each(|e| {
            (e.prev_x, e.prev_y) = (e.x, e.y);
            Keep::Yes
        });
        for p in &mut self.players {
            (p.prev_render_x, p.prev_render_y) = (p.render_x, p.render_y);
        }
        if let Some(b) = &mut self.boss {
            (b.prev_x, b.prev_y) = (b.x, b.y);
        }
    }

    fn update_bullets(&mut self) {
        self.bullets.each(|b| {
            b.age += 1;
            if b.dying > 0 {
                b.dying += 1;
                return if b.dying > 10 { Keep::Release } else { Keep::Yes };
            }
            if b.angular_vel != 0.0 || b.accel != 0.0 {
                b.angle += b.angular_vel;
                b.speed += b.accel;
                if b.speed < b.min_speed {
                    b.speed = b.min_speed;
                } else if b.speed > b.max_speed {
                    b.speed = b.max_speed;
                }
                b.vx = cos(b.angle) * b.speed;
                b.vy = sin(b.angle) * b.speed;
            }
            b.x += b.vx;
            b.y += b.vy;
            b.spin += 0.15;
            let m = 24.0;
            let gone = b.x < -m
                || b.x > PLAYFIELD_W + m
                || b.y < -m
                || b.y > PLAYFIELD_H + m
                || (b.ttl > 0 && b.age > b.ttl);
            if gone { Keep::Release } else { Keep::Yes }
        });
    }

    fn update_players(&mut self, result: &mut StepResult) {
        for i in 0..self.players.len() {
            let p = &mut self.players[i];
            if !p.joined {
                continue;
            }
            p.anim_time += 1;
            if p.invuln > 0 {
                p.invuln -= 1;
            }
            if p.deathbomb_window > 0 {
                p.deathbomb_window -= 1;
            }
            if p.bomb_active > 0 {
                p.bomb_active -= 1;
            }
            if p.shot_cd > 0.0 {
                p.shot_cd -= 1.0;
            }
            if p.dead {
                p.respawn_timer -= 1;
                if p.is_local && p.respawn_timer <= 0 && p.lives > 0.0 {
                    p.dead = false;
                    p.invuln = INVULN_RESPAWN;
                    p.x = PLAYFIELD_W / 2.0;
                    p.y = PLAYFIELD_H - 56.0;
                    p.power = (p.power - 16.0).max(0.0);
                }
                continue;
            }
            if p.is_local {
                self.control_local(i, result);
            } else {
                let p = &mut self.players[i];
                p.render_x += (p.x - p.render_x) * 0.4;
                p.render_y += (p.y - p.render_y) * 0.4;
                p.move_dir = if p.x - p.render_x > 0.4 {
                    1.0
                } else if p.x - p.render_x < -0.4 {
                    -1.0
                } else {
                    0.0
                };
                self.try_fire(i);
            }
        }
        let local = self.local_slot;
        if self.players.get(local).is_some_and(|p| p.joined && !p.dead && p.is_local) {
            self.check_local_hits(local, result);
        }
    }

    fn control_local(&mut self, i: usize, result: &mut StepResult) {
        let slot = self.players[i].slot;
        let input = self.inputs.get(slot).copied().flatten();
        let p = &mut self.players[i];
        let st = data::stats(p.char_id);
        let inp = input.unwrap_or_default();
        p.focus = inp.focus;
        let speed = if p.focus { st.focus_speed } else { st.speed };
        let mut dx = 0.0f64;
        let mut dy = 0.0f64;
        if inp.left {
            dx -= 1.0;
        }
        if inp.right {
            dx += 1.0;
        }
        if inp.up {
            dy -= 1.0;
        }
        if inp.down {
            dy += 1.0;
        }
        if dx != 0.0 && dy != 0.0 {
            let inv = std::f64::consts::FRAC_1_SQRT_2;
            dx *= inv;
            dy *= inv;
        }
        p.x = clamp(p.x + dx * speed, PLAYER_MARGIN, PLAYFIELD_W - PLAYER_MARGIN);
        p.y = clamp(p.y + dy * speed, PLAYER_MARGIN, PLAYFIELD_H - PLAYER_MARGIN);
        p.render_x = p.x;
        p.render_y = p.y;
        p.move_dir = if dx > 0.0 {
            1.0
        } else if dx < 0.0 {
            -1.0
        } else {
            0.0
        };
        p.hitbox_r = st.hitbox_r;
        if inp.bomb && p.bombs > 0.0 && p.bomb_active <= 0 {
            p.bombs -= 1.0;
            p.bomb_active = BOMB_DURATION;
            p.invuln = p.invuln.max(BOMB_INVULN);
            let (x, y) = (p.x, p.y);
            self.clear_all_bullets(true);
            self.spawn_effect(EffectKind::Spell, x, y, "#ffffff", 60.0, 40.0, 0.0, 0.0);
            result.events.push(Event { kind: EventKind::Bomb, slot });
            result.local_bombed = true;
        }
        self.players[i].firing = inp.shot;
        self.try_fire(i);
    }

    fn try_fire(&mut self, i: usize) {
        let p = &mut self.players[i];
        if !p.firing || p.shot_cd > 0.0 {
            return;
        }
        let st = data::stats(p.char_id);
        p.shot_cd = st.shot_cooldown;
        let power_level = p.power / POWER_MAX;
        let dmg = st.damage_low + (st.damage_high - st.damage_low) * power_level;
        let tier = if p.power >= 96.0 {
            3
        } else if p.power >= 64.0 {
            2
        } else if p.power >= 32.0 {
            1
        } else {
            0
        };
        self.spawn_player_shots(i, dmg, tier);
    }

    /// False when there is no room for another.
    fn emit(&mut self, shot: Shot) -> bool {
        let Some(at) = self.shots.acquire() else { return false };
        *at = Shot { prev_x: shot.x, prev_y: shot.y, ..shot };
        true
    }

    fn spawn_player_shots(&mut self, i: usize, dmg: f64, tier: i32) {
        let p = &self.players[i];
        let (sx, sy, focus, owner) = (p.x, p.y - 12.0, p.focus, p.slot);
        let cfg = data::character(p.char_id);
        let base = Shot { x: sx, y: sy, damage: dmg, owner_slot: owner, color: cfg.shot_color, ..Shot::default() };
        match cfg.archetype {
            Archetype::Homing => {
                let n = 1 + tier;
                for i in 0..n {
                    let at = f64::from(i) - f64::from(n - 1) / 2.0;
                    let off = at * if focus { 4.0 } else { 9.0 };
                    let shot = Shot {
                        x: sx + off,
                        vx: if focus { 0.0 } else { at * 0.6 },
                        vy: -9.0,
                        radius: 6.0,
                        kind: ShotKind::Amulet,
                        homing: !focus,
                        target_id: self.nearest_enemy_id(sx, sy),
                        ..base.clone()
                    };
                    if !self.emit(shot) {
                        break;
                    }
                }
            }
            Archetype::Focused => {
                let n = if focus { 1 } else { 1 + tier };
                for i in 0..n {
                    let off = (f64::from(i) - f64::from(n - 1) / 2.0) * 7.0;
                    let shot = Shot {
                        x: sx + off,
                        vy: -11.0,
                        damage: dmg * if focus { 1.6 } else { 1.0 },
                        radius: 7.0,
                        kind: ShotKind::Star,
                        pierce: if focus { 2 } else { 0 },
                        ..base.clone()
                    };
                    if !self.emit(shot) {
                        break;
                    }
                }
            }
            Archetype::Spread => {
                let n = 2 + tier * 2;
                let spread = if focus { 0.12 } else { 0.5 };
                for i in 0..n {
                    let turn = if n > 1 { -spread / 2.0 + (spread * f64::from(i)) / f64::from(n - 1) } else { 0.0 };
                    let a = -PI / 2.0 + turn;
                    let shot = Shot {
                        vx: cos(a) * 10.0,
                        vy: sin(a) * 10.0,
                        damage: dmg * 0.8,
                        radius: 5.0,
                        kind: ShotKind::Wave,
                        ..base.clone()
                    };
                    if !self.emit(shot) {
                        break;
                    }
                }
            }
            Archetype::Piercing => {
                let n = 1 + tier;
                for i in 0..n {
                    let off = (f64::from(i) - f64::from(n - 1) / 2.0) * if focus { 5.0 } else { 11.0 };
                    let shot = Shot {
                        x: sx + off,
                        vy: -10.0,
                        radius: 6.0,
                        kind: ShotKind::Lance,
                        pierce: 1 + tier,
                        ..base.clone()
                    };
                    if !self.emit(shot) {
                        break;
                    }
                }
            }
        }
    }

    fn check_local_hits(&mut self, at: usize, result: &mut StepResult) {
        let gr = self.diff.graze_radius.max(self.assist_graze_radius);
        let p = &self.players[at];
        let invuln = p.invuln > 0 || p.bomb_active > 0;
        let mut k = self.bullets.len();
        while k > 0 {
            k -= 1;
            let i = self.bullets.index(k);
            let p = &mut self.players[at];
            let b = self.bullets.at_mut(i);
            if b.dying > 0 {
                continue;
            }
            let dx = b.x - p.x;
            let dy = b.y - p.y;
            let near = b.radius + p.hitbox_r + gr;
            if dx > near || dx < -near || dy > near || dy < -near {
                continue;
            }
            let d2 = dx * dx + dy * dy;
            let hit = b.radius + p.hitbox_r;
            if !invuln && d2 <= hit * hit {
                if p.deathbomb_window <= 0 {
                    p.deathbomb_window = DEATHBOMB_FRAMES.max(self.assist_deathbomb_frames);
                }
                self.kill_local(at, result);
                continue;
            }
            if d2 <= near * near && b.grazed_mask & (1 << p.slot) == 0 {
                b.grazed_mask |= 1 << p.slot;
                p.graze += 1;
                p.score += GRAZE_SCORE;
                let slot = p.slot;
                let (x, y) = (b.x, b.y);
                self.spawn_effect(EffectKind::Graze, x, y, "#ffffff", 4.0, 14.0, 0.0, 0.0);
                result.events.push(Event { kind: EventKind::Graze, slot });
            }
        }
    }

    fn kill_local(&mut self, at: usize, result: &mut StepResult) {
        let p = &mut self.players[at];
        if p.dead || p.invuln > 0 {
            return;
        }
        p.dead = true;
        p.deaths += 1;
        p.lives -= 1.0;
        p.respawn_timer = RESPAWN_FRAMES;
        p.power = (p.power - 16.0).max(0.0);
        let (x, y, slot) = (p.x, p.y, p.slot);
        self.spawn_effect(EffectKind::Death, x, y, "#ff5577", 40.0, 36.0, 0.0, 0.0);
        for _ in 0..4 {
            let at = x + (self.rng.next() * 2.0 - 1.0) * 20.0;
            item(&mut self.items, &mut self.rng, ItemKind::Power, at, y - 10.0);
        }
        result.events.push(Event { kind: EventKind::PlayerDeath, slot });
        result.local_died = true;
    }

    fn update_shots(&mut self, events: &mut Vec<Event>) -> f64 {
        let mut damage = 0.0;
        let Self { shots, enemies, effects, boss, boss_vulnerable, local_slot, .. } = self;
        shots.each(|s| {
            s.age += 1;
            if s.homing && s.target_id != -1 {
                let target = if s.target_id == -2
                    && let Some(b) = boss
                {
                    Some((b.x, b.y))
                } else {
                    let mut found = None;
                    for e in enemies.iter() {
                        if e.id == s.target_id && !e.dead {
                            found = Some((e.x, e.y));
                        }
                    }
                    found
                };
                if let Some((tx, ty)) = target {
                    let a = atan2(ty - s.y, tx - s.x);
                    let ca = atan2(s.vy, s.vx);
                    let na = ca + clamp(ang_diff(a, ca), -0.18, 0.18);
                    let sp = hypot(s.vx, s.vy);
                    s.vx = cos(na) * sp;
                    s.vy = sin(na) * sp;
                }
            }
            s.x += s.vx;
            s.y += s.vy;
            if s.x < -20.0 || s.x > PLAYFIELD_W + 20.0 || s.y < -20.0 || s.y > PLAYFIELD_H + 20.0 {
                return Keep::Release;
            }
            let mut consumed = false;
            enemies.each(|e| {
                if consumed || e.dead {
                    return Keep::Yes;
                }
                let dx = e.x - s.x;
                let dy = e.y - s.y;
                let r = e.radius + s.radius;
                if dx * dx + dy * dy <= r * r {
                    e.hp -= s.damage;
                    e.hit_flash = 4;
                    effect(effects, EffectKind::Spark, s.x, s.y, "#ffffff", 3.0, 8.0, 0.0, 0.0);
                    if s.pierce > 0 {
                        s.pierce -= 1;
                    } else {
                        consumed = true;
                    }
                }
                Keep::Yes
            });
            if consumed {
                return Keep::Release;
            }
            if let Some(boss) = boss
                && boss.intro_frames <= 0
                && *boss_vulnerable
            {
                let dx = boss.x - s.x;
                let dy = boss.y - s.y;
                let r = 22.0 + s.radius;
                if dx * dx + dy * dy <= r * r {
                    boss.hit_flash = 3;
                    effect(effects, EffectKind::Spark, s.x, s.y, "#ffffff", 3.0, 8.0, 0.0, 0.0);
                    if s.owner_slot == *local_slot {
                        damage += s.damage;
                        events.push(Event { kind: EventKind::BossHit, slot: s.owner_slot });
                    }
                    if s.pierce > 0 {
                        s.pierce -= 1;
                    } else {
                        return Keep::Release;
                    }
                }
            }
            Keep::Yes
        });
        damage
    }

    fn update_enemies(&mut self, events: &mut Vec<Event>) {
        let mut k = self.enemies.len();
        while k > 0 {
            k -= 1;
            let i = self.enemies.index(k);
            let e = self.enemies.at_mut(i);
            e.age += 1;
            if e.hit_flash > 0 {
                e.hit_flash -= 1;
            }
            let age = f64::from(e.age);
            if e.age < 60 {
                e.x += (e.enter_x - e.x) * 0.06;
                e.y += (e.enter_y - e.y) * 0.06;
            } else if age > e.hold_frames {
                e.x += cos(e.exit_dir) * e.speed;
                e.y += sin(e.exit_dir) * e.speed;
            }
            if e.age >= 30 && age < e.hold_frames + 30.0 {
                let (x, y, pattern, t) = (e.x, e.y, e.pattern, i64::from(e.age - 30));
                self.run_pattern(pattern, x, y, t);
            }
            let e = self.enemies.at_mut(i);
            if e.hp <= 0.0 && !e.dead {
                e.dead = true;
                let dead = e.clone();
                self.on_enemy_killed(&dead, events);
                self.enemies.release(i);
                continue;
            }
            if e.x < -40.0 || e.x > PLAYFIELD_W + 40.0 || e.y > PLAYFIELD_H + 40.0 || f64::from(e.age) > e.lifetime {
                self.enemies.release(i);
            }
        }
    }

    fn on_enemy_killed(&mut self, e: &Enemy, events: &mut Vec<Event>) {
        self.spawn_effect(EffectKind::Pop, e.x, e.y, "#ffffff", 14.0, 20.0, 0.0, 0.0);
        for (kind, count, spread) in [
            (ItemKind::Power, e.drops.power, true),
            (ItemKind::Point, e.drops.point, true),
            (ItemKind::Life, e.drops.life, false),
            (ItemKind::Bomb, e.drops.bomb, false),
        ] {
            for _ in 0..count {
                let x = if spread { e.x + self.rng.spread(10.0) } else { e.x };
                item(&mut self.items, &mut self.rng, kind, x, e.y);
            }
        }
        let local = self.local_slot;
        if let Some(p) = self.players.get_mut(local) {
            p.score += 1000.0 + e.max_hp * 20.0;
        }
        events.push(Event { kind: EventKind::EnemyKilled, slot: local });
    }

    fn update_boss(&mut self) {
        let Some(b) = &mut self.boss else { return };
        if b.hit_flash > 0 {
            b.hit_flash -= 1;
        }
        if b.intro_frames > 0 {
            b.intro_frames -= 1;
            b.x += (PLAYFIELD_W / 2.0 - b.x) * 0.05;
            b.y += (110.0 - b.y) * 0.05;
            return;
        }
        if b.defeated {
            return;
        }
        if self.is_host_boss {
            b.move_timer -= 1;
            if b.move_timer <= 0 {
                b.move_timer = 90 + (self.rng.next() * 90.0).floor() as i32;
                b.target_x = self.rng.range(80.0, PLAYFIELD_W - 80.0);
                b.target_y = self.rng.range(70.0, 150.0);
            }
        }
        b.x += (b.target_x - b.x) * 0.02;
        b.y += (b.target_y - b.y) * 0.02;
        if b.time_left_frames > 0.0 {
            b.time_left_frames -= 1.0;
        }
        if let Some(card) = b.card() {
            let t = self.frame - b.phase_start_frame;
            let (x, y) = (b.x, b.y);
            if t >= 0 {
                self.run_pattern(card.pattern.0, x, y, t);
            }
        }
    }

    fn run_pattern(&mut self, id: &str, x: f64, y: f64, t: i64) {
        let target = self.nearest_player(x, y);
        let mut ctx = Ctx {
            t,
            x,
            y,
            target,
            diff: self.diff,
            theme: self.theme_colors,
            rng: &mut self.rng,
            bullets: &mut self.bullets,
        };
        patterns::run(id, &mut ctx);
    }

    fn update_items(&mut self, events: &mut Vec<Event>) {
        let local = self.local_slot;
        let auto = self.players.get(local).is_some_and(|p| !p.dead && p.y < POC_LINE_Y);
        let Self { items, players, effects, .. } = self;
        let mut lp = players.get_mut(local);
        items.each(|it| {
            it.age += 1;
            if let Some(lp) = &mut lp
                && lp.joined
                && !lp.dead
            {
                let dx = lp.x - it.x;
                let dy = lp.y - it.y;
                let d2 = dx * dx + dy * dy;
                if auto || it.attracted || d2 < ITEM_ATTRACT_RADIUS * ITEM_ATTRACT_RADIUS {
                    it.attracted = true;
                    let mut d = d2.sqrt();
                    if d == 0.0 {
                        d = 1.0;
                    }
                    it.vx += (dx / d) * 0.9;
                    it.vy += (dy / d) * 0.9;
                    it.vx *= 0.8;
                    it.vy *= 0.8;
                }
                if d2 < ITEM_COLLECT_RADIUS * ITEM_COLLECT_RADIUS {
                    collect(it, lp, effects, events);
                    return Keep::Release;
                }
            }
            it.vy += 0.05;
            if it.vy > 2.4 {
                it.vy = 2.4;
            }
            it.x += it.vx;
            it.y += it.vy;
            if it.y > PLAYFIELD_H + 30.0 { Keep::Release } else { Keep::Yes }
        });
    }

    fn update_effects(&mut self) {
        self.effects.each(|e| {
            e.age += 1;
            e.x += e.vx;
            e.y += e.vy;
            e.vx *= 0.92;
            e.vy *= 0.92;
            if f64::from(e.age) > e.ttl { Keep::Release } else { Keep::Yes }
        });
    }
}

fn collect(it: &Item, p: &mut Player, effects: &mut Pool<Effect>, events: &mut Vec<Event>) {
    match it.kind {
        ItemKind::Power => {
            p.power = (p.power + 1.0).min(POWER_MAX);
            p.score += 10.0;
        }
        ItemKind::Point => {
            p.point_items += 1;
            p.score += it.value;
        }
        ItemKind::Life => {
            p.lives = (p.lives + 1.0).min(8.0);
            events.push(Event { kind: EventKind::Extend, slot: p.slot });
        }
        ItemKind::Bomb => p.bombs = (p.bombs + 1.0).min(8.0),
    }
    effect(effects, EffectKind::Graze, it.x, it.y, "#ffe9a0", 4.0, 12.0, 0.0, 0.0);
    events.push(Event { kind: EventKind::ItemCollect, slot: p.slot });
}

fn ang_diff(a: f64, b: f64) -> f64 {
    let mut d = a - b;
    while d > PI {
        d -= TAU;
    }
    while d < -PI {
        d += TAU;
    }
    d
}
