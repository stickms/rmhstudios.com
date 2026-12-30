//! `engine/boss-system.ts`.

use kit::data::Text;

use super::types::{EnemyEntity, GameWorld, ProjectileEntity, Rec};

/// The TypeScript's `entity` is the object that is also in `world.enemies`. Here the list holds it and this names it.
/// Whoever takes that enemy out of the list (corpses, despawning) moves it into `detached`; the TypeScript goes on
/// reading the object.
#[derive(Clone, Debug, Default)]
pub struct BossState {
    pub boss_id: Text,
    pub entity_id: u32,
    pub detached: Option<Box<EnemyEntity>>,
    pub def_index: usize,
    pub current_phase: usize,
    pub attack_timers: Rec,
    pub phase_state: Rec,
    pub death_march_active: bool,
    pub consume_active: bool,
    pub swoop_active: bool,
    pub teleport_fading: bool,
    pub staggered: bool,
    pub orbit_angle: Option<f64>,
    pub soul_storm_angle: Option<f64>,
    pub hp_snapshot: f64,
    pub damage_taken_this_second: f64,
    pub damage_window_timer: f64,
    pub time_since_spawn: f64,
    pub enraged: bool,
}

impl BossState {
    pub fn entity<'a>(&'a self, world: &'a GameWorld) -> Option<&'a EnemyEntity> {
        world.enemies.iter().find(|e| e.id == self.entity_id).or(self.detached.as_deref())
    }
    pub fn entity_mut<'a>(&'a mut self, world: &'a mut GameWorld) -> Option<&'a mut EnemyEntity> {
        match world.enemies.iter_mut().find(|e| e.id == self.entity_id) {
            Some(e) => Some(e),
            None => self.detached.as_deref_mut(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BossSpawned {
    pub boss_id: Text,
    pub name: Text,
    pub title: Text,
    pub color: Text,
    pub max_hp: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct MinionSpawn {
    pub def_id: Text,
    pub x: f64,
    pub y: f64,
    pub hp_mul: f64,
}

#[derive(Clone, Debug, Default)]
pub struct BossSystemEvents {
    pub boss_spawned: Option<BossSpawned>,
    pub boss_defeated: Option<Text>,
    /// phase, name
    pub boss_phase_changed: Option<(f64, Text)>,
    pub boss_projectiles: Vec<ProjectileEntity>,
    pub boss_spawn_enemies: Vec<MinionSpawn>,
    /// 0 is falsy in the TypeScript: test `Some(x) if x != 0.0`.
    pub screen_shake: Option<f64>,
    pub weapons_disabled: Option<f64>,
    /// force_x, force_y
    pub player_pull: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug)]
pub enum Phylactery {
    Inner,
    Middle,
    Outer,
}

#[derive(Clone, Copy, Debug)]
pub struct PhylacteryPosition {
    pub x: f64,
    pub y: f64,
    pub hp: f64,
}

pub fn seal_arena_for_boss(world: &mut GameWorld) {
    todo!()
}
/// Does not push the entity: the caller does (`sim_step::step_world_post`), so it is returned beside the state.
pub fn spawn_boss(world: &mut GameWorld, boss_id: &str) -> Option<(BossState, EnemyEntity)> {
    todo!()
}
pub fn update_boss(world: &mut GameWorld, state: &mut BossState, delta: f64) -> BossSystemEvents {
    todo!()
}
pub fn process_crimson_countess_damage(state: &mut BossState, damage: f64) -> f64 {
    todo!()
}
pub fn process_elder_lich_damage(state: &mut BossState, damage: f64) -> f64 {
    todo!()
}
pub fn damage_phylactery(state: &mut BossState, phylactery: Phylactery, damage: f64) -> bool {
    todo!()
}
pub fn process_terminus_damage(state: &mut BossState, damage: f64, weapon_id: Option<&str>) -> f64 {
    todo!()
}
pub fn set_terminus_adaptive_resistance(state: &mut BossState, weapon_id: &str) {
    todo!()
}
pub fn process_boss_damage(state: &mut BossState, damage: f64, weapon_id: Option<&str>) -> f64 {
    todo!()
}
/// The TypeScript writes the entity's hp in these two, so they take the world.
pub fn snapshot_boss_hp(state: &mut BossState, world: &GameWorld) {
    todo!()
}
pub fn enforce_boss_dps_cap(state: &mut BossState, world: &mut GameWorld, delta: f64) {
    todo!()
}
/// inner, middle, outer
pub fn get_phylactery_positions(state: &BossState, world: &GameWorld) -> Option<[PhylacteryPosition; 3]> {
    todo!()
}
