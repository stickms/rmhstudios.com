//! `sprites/sprite-animator.ts`, and `renderer.ts`'s `updatePlayerAnimation`, `updateEnemyAnimation`, `updateSummonAnimation`
//! (the sim step calls them; they only touch `anim_state`). Sheets are named, not held: the renderer finds the image.

use kit::data::Text;

use super::input::get_movement_vector;
use super::types::{EnemyEntity, GameWorld, SummonEntity};

/// `ANIM_SPEED`: seconds a frame.
const FRAME_DURATION: f64 = 0.15;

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

impl AnimKind {
    /// Indices into the 4 by 4 sheet.
    pub fn frames(self) -> &'static [u32] {
        match self {
            Self::Idle => &[0],
            Self::WalkDown => &[0, 4, 8, 12],
            Self::WalkUp => &[1, 5, 9, 13],
            Self::WalkSide => &[3, 7, 11, 15],
        }
    }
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
    AnimationState { sheet, kind, current_frame: 0, elapsed: 0.0, finished: false }
}

/// Every animation loops.
pub fn update_animation(state: &mut AnimationState, dt: f64) {
    if state.finished {
        return;
    }
    state.elapsed += dt;
    while state.elapsed >= FRAME_DURATION {
        state.elapsed -= FRAME_DURATION;
        state.current_frame += 1;
        if state.current_frame >= state.kind.frames().len() {
            state.current_frame = 0;
        }
    }
}

pub fn get_current_frame_index(state: &AnimationState) -> u32 {
    state.kind.frames().get(state.current_frame).copied().unwrap_or(0)
}

/// The kind, and whether it is mirrored.
pub fn pick_directional_anim(vx: f64, vy: f64, is_moving: bool) -> (AnimKind, bool) {
    if !is_moving {
        (AnimKind::Idle, false)
    } else if vx.abs() > vy.abs() {
        (AnimKind::WalkSide, vx < 0.0)
    } else if vy > 0.0 {
        (AnimKind::WalkDown, false)
    } else {
        (AnimKind::WalkUp, false)
    }
}

fn advance(slot: &mut Option<AnimationState>, sheet: SheetId, kind: AnimKind, dt: f64) {
    let state = match slot {
        Some(state) if state.sheet == sheet && state.kind == kind => state,
        _ => slot.insert(create_anim_state(sheet, kind)),
    };
    update_animation(state, dt);
}

pub fn update_player_animation(world: &mut GameWorld, dt: f64) {
    let (dx, dy) = get_movement_vector(&world.input_state);
    let is_moving = dx.abs() > 0.1 || dy.abs() > 0.1;
    let player = &mut world.player;
    let (kind, _) = pick_directional_anim(player.facing_x, player.facing_y, is_moving);
    advance(&mut player.anim_state, SheetId::Player(world.class_id), kind, dt);
}

pub fn update_enemy_animation(enemy: &mut EnemyEntity, dt: f64) {
    let sheet = match enemy.boss_id {
        Some(boss) if enemy.is_boss && !boss.is_empty() => SheetId::Boss(boss),
        _ => SheetId::Enemy(enemy.def_id),
    };
    let (vx, vy) = (enemy.last_move_vx, enemy.last_move_vy);
    let is_moving = (vx.abs() > 0.1 || vy.abs() > 0.1) && &*enemy.ai_state != "idle";
    let (kind, _) = pick_directional_anim(vx, vy, is_moving);
    advance(&mut enemy.anim_state, sheet, kind, dt);
}

pub fn update_summon_animation(summon: &mut SummonEntity, vx: f64, vy: f64, dt: f64) {
    let is_moving = vx.abs() > 0.1 || vy.abs() > 0.1;
    let (kind, _) = pick_directional_anim(vx, vy, is_moving);
    advance(&mut summon.anim_state, SheetId::Summon, kind, dt);
}
