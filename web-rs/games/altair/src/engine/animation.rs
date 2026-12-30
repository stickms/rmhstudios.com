//! `sprites/sprite-animator.ts`, and `renderer.ts`'s `updatePlayerAnimation`, `updateEnemyAnimation`, `updateSummonAnimation`
//! (the sim step calls them; they only touch `anim_state`). Sheets are named, not held: the renderer finds the image.

use kit::data::Text;

use super::types::{EnemyEntity, GameWorld, SummonEntity};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetId {
    Player(Text),
    Enemy(Text),
    Boss(Text),
    Summon,
}

/// `EntitySpriteSet`'s four (frames and frame time follow from it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnimKind {
    #[default]
    Idle,
    WalkDown,
    WalkUp,
    WalkSide,
}

#[derive(Clone, Copy, Debug)]
pub struct AnimationState {
    pub sheet: SheetId,
    pub kind: AnimKind,
    pub current_frame: usize,
    pub elapsed: f64,
    pub finished: bool,
}

pub fn create_anim_state(sheet: SheetId, kind: AnimKind) -> AnimationState {
    todo!()
}
pub fn update_animation(state: &mut AnimationState, dt: f64) {
    todo!()
}
pub fn get_current_frame_index(state: &AnimationState) -> u32 {
    todo!()
}
/// The kind, and whether it is mirrored (check the TypeScript's return).
pub fn pick_directional_anim(vx: f64, vy: f64, is_moving: bool) -> (AnimKind, bool) {
    todo!()
}
pub fn update_player_animation(world: &mut GameWorld, dt: f64) {
    todo!()
}
pub fn update_enemy_animation(enemy: &mut EnemyEntity, dt: f64) {
    todo!()
}
pub fn update_summon_animation(summon: &mut SummonEntity, vx: f64, vy: f64, dt: f64) {
    todo!()
}
