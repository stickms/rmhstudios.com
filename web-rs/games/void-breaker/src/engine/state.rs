//! What a run is made of (`engine/types.ts`).

use super::tables::EnemyKind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Menu,
    Countdown,
    Playing,
    WaveBreak,
    Paused,
    GameOver,
    Upgrade,
}

impl Phase {
    pub fn word(self) -> &'static str {
        match self {
            Self::Menu => "menu",
            Self::Countdown => "countdown",
            Self::Playing => "playing",
            Self::WaveBreak => "waveBreak",
            Self::Paused => "paused",
            Self::GameOver => "gameOver",
            Self::Upgrade => "upgrade",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Player {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub speed: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub invincible_until: f64,
    pub fire_timer: f64,
    pub fire_rate: f64,
    pub aim_angle: f64,
    /// Can go below zero: a save taken up again keeps its count and not its shards.
    pub shards: i32,
    pub detonate_cooldown: f64,
    pub dash_cooldown: f64,
    pub dash_active: bool,
    pub dash_timer: f64,
    pub dash_vx: f64,
    pub dash_vy: f64,
    pub focus_cooldown: f64,
    pub focus_active: bool,
    pub focus_timer: f64,
    pub hit_flash_until: f64,
    pub recoil: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DashState {
    #[default]
    Idle,
    Charging,
    Dashing,
    Cooldown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anim {
    Spawning,
    #[default]
    Alive,
    Dying,
}

#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub id: u32,
    pub active: bool,
    pub kind: EnemyKind,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub speed: f64,
    pub vx: f64,
    pub vy: f64,
    pub angle: f64,
    pub value: f64,
    pub color: &'static str,
    pub dash_timer: f64,
    pub dash_state: DashState,
    pub dash_target_x: f64,
    pub dash_target_y: f64,
    pub orbit_angle: f64,
    pub orbit_fire_timer: f64,
    pub shard_count: u32,
    pub is_boss: bool,
    pub boss_attack_timer: f64,
    pub boss_summon_timer: f64,
    pub boss_phase: u8,
    pub tentacle_angle: f64,
    pub tentacle_timer: f64,
    pub telegraph_timer: f64,
    pub is_elite: bool,
    pub special_timer: f64,
    pub special_active: bool,
    pub special_angle: f64,
    pub hit_flash_until: f64,
    pub anim: Anim,
    pub anim_timer: f64,
}

impl Enemy {
    pub fn empty(id: u32) -> Self {
        Self {
            id,
            active: false,
            kind: EnemyKind::Drifter,
            x: 0.0,
            y: 0.0,
            radius: 0.0,
            hp: 0.0,
            max_hp: 0.0,
            speed: 0.0,
            vx: 0.0,
            vy: 0.0,
            angle: 0.0,
            value: 0.0,
            color: "",
            dash_timer: 0.0,
            dash_state: DashState::Idle,
            dash_target_x: 0.0,
            dash_target_y: 0.0,
            orbit_angle: 0.0,
            orbit_fire_timer: 0.0,
            shard_count: 1,
            is_boss: false,
            boss_attack_timer: 0.0,
            boss_summon_timer: 0.0,
            boss_phase: 1,
            tentacle_angle: 0.0,
            tentacle_timer: 0.0,
            telegraph_timer: 0.0,
            is_elite: false,
            special_timer: 0.0,
            special_active: false,
            special_angle: 0.0,
            hit_flash_until: 0.0,
            anim: Anim::Alive,
            anim_timer: 0.0,
        }
    }

    pub fn alive(&self) -> bool {
        self.anim == Anim::Alive
    }

    /// Alive, and not phased out.
    pub fn hittable(&self) -> bool {
        self.active && self.alive() && !(self.is_boss && self.special_active)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Projectile {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub radius: f64,
    pub damage: f64,
    pub is_player: bool,
    pub life: f64,
    pub pierce: f64,
    pub last_hit_id: i64,
    pub fuse: f64,
    pub blast_radius: f64,
    pub bounces: f64,
    pub chains: f64,
    pub explode_on_hit: bool,
    pub explode_radius: f64,
    pub homing: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Shard {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub collected: bool,
    pub orbit_angle: f64,
    pub orbit_speed: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Particle {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub life: f64,
    pub max_life: f64,
    pub color: &'static str,
    pub size: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Heart {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub lifetime: f64,
    pub max_lifetime: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Shockwave {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub max_radius: f64,
    pub life: f64,
    pub max_life: f64,
    pub color: &'static str,
    pub width: f64,
}

#[derive(Clone, Debug)]
pub struct Popup {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub life: f64,
    pub max_life: f64,
    pub color: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub mouse_x: f64,
    pub mouse_y: f64,
    pub detonate: bool,
    pub dash: bool,
    pub focus: bool,
    pub pause: bool,
    pub void_pulse: bool,
    pub phase_shift: bool,
    pub reflect_shield: bool,
    pub ally_synergy: bool,
}
