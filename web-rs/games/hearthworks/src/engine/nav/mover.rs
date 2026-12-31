//! Moving along a planned path, one tick at a time.

use super::{Blocker, PathOptions, find_path, move_between};
use crate::engine::city_cells::road_link;
use crate::engine::ids::{MoveKind, TerrainKind};
use crate::engine::math::{atan2, hypot, round};
use crate::engine::types::{LEVEL_HEIGHT, Mover, WATER_LEVEL, World};

pub const TICKS_PER_TILE: f64 = 20.0;
const JUMP_TICKS: f64 = 14.0;
const FALL_TICKS: f64 = 12.0;
const ROAD_STEP_TIME: f64 = 0.65;

pub fn new_mover(x: f64, z: f64) -> Mover {
    Mover { x, z, from_x: round(x) as i64, from_z: round(z) as i64, ..Mover::default() }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Idle,
    Moving,
    Arrived,
    Blocked,
}

/// How many ticks a step takes.
pub fn step_ticks(kind: MoveKind, dx: i64, dz: i64, on_road: bool) -> i64 {
    let dist = hypot(dx as f64, dz as f64);
    if on_road && kind == MoveKind::Walk {
        return (round(TICKS_PER_TILE * dist * ROAD_STEP_TIME) as i64).max(1);
    }
    round(match kind {
        MoveKind::Jump => JUMP_TICKS * f64::max(1.0, dist * 0.8),
        MoveKind::Fall => FALL_TICKS + dist * 6.0,
        MoveKind::Walk => TICKS_PER_TILE * dist,
    }) as i64
}

/// Plan a journey. False (and stands still) when there is no way there.
pub fn start_path(w: &World, m: &mut Mover, to: (f64, f64), opts: &PathOptions) -> bool {
    let here = (round(m.x) as i64, round(m.z) as i64);
    let goal = (round(to.0) as i64, round(to.1) as i64);
    let Some(r) = find_path(w, here, goal, opts) else { return false };
    m.path = r.steps;
    m.leg = 0;
    (m.from_x, m.from_z) = here;
    (m.goal_x, m.goal_z) = (Some(goal.0), Some(goal.1));
    m.stop_within = opts.stop_within;
    true
}

pub fn stop(m: &mut Mover) {
    m.path.clear();
    m.leg = 0;
    m.goal_x = None;
    m.goal_z = None;
}

/// Advance one tick.
pub fn step_mover(w: &World, m: &mut Mover, blocked: Blocker) -> Status {
    let Some(&next) = m.path.first() else { return Status::Idle };
    if m.leg == 0 {
        // About to set off: is the step still allowed?
        let step = move_between(w, m.from_x, m.from_z, next.x, next.z, blocked);
        if step.is_none_or(|step| step.kind != next.kind) {
            let replanned = match (m.goal_x, m.goal_z) {
                (Some(gx), Some(gz)) => {
                    let opts = PathOptions { stop_within: m.stop_within, blocked, ..PathOptions::default() };
                    start_path(w, m, (gx as f64, gz as f64), &opts)
                }
                _ => false,
            };
            if !replanned {
                stop(m);
                return Status::Blocked;
            }
            if m.path.is_empty() {
                return Status::Arrived;
            }
            return step_mover(w, m, blocked);
        }
        m.yaw = atan2((next.x - m.from_x) as f64, (next.z - m.from_z) as f64);
    }
    let on_road = road_link(w, m.from_x, m.from_z, next.x, next.z);
    let dur = step_ticks(next.kind, next.x - m.from_x, next.z - m.from_z, on_road);
    m.leg += 1;
    let f = f64::min(1.0, m.leg as f64 / dur as f64);
    m.x = m.from_x as f64 + (next.x - m.from_x) as f64 * f;
    m.z = m.from_z as f64 + (next.z - m.from_z) as f64 * f;
    if m.leg >= dur {
        m.x = next.x as f64;
        m.z = next.z as f64;
        m.from_x = next.x;
        m.from_z = next.z;
        m.path.remove(0);
        m.leg = 0;
        if m.path.is_empty() {
            m.goal_x = None;
            m.goal_z = None;
            return Status::Arrived;
        }
    }
    Status::Moving
}

/// World-space height of a tile's top (`tileTop`).
pub fn tile_top(w: &World, x: f64, z: f64) -> f64 {
    let (tx, tz) = (round(x), round(z));
    let size = w.size as f64;
    if !(tx >= 0.0 && tz >= 0.0 && tx < size && tz < size) {
        return 0.0;
    }
    let i = (tz * size + tx) as usize;
    (if w.terrain[i] == TerrainKind::Water { WATER_LEVEL } else { w.height[i] }) as f64 * LEVEL_HEIGHT
}

/// The standing height of a mover mid-step: for the drawing, not the rules.
pub fn mover_y(w: &World, m: &Mover) -> f64 {
    let from_top = tile_top(w, m.from_x as f64, m.from_z as f64);
    let Some(step) = m.path.first() else { return tile_top(w, m.x, m.z) };
    let to_top = tile_top(w, step.x as f64, step.z as f64);
    let on_road = road_link(w, m.from_x, m.from_z, step.x, step.z);
    let dur = step_ticks(step.kind, step.x - m.from_x, step.z - m.from_z, on_road);
    let f = (m.leg as f64 / dur as f64).clamp(0.0, 1.0);
    let smooth = f * f * (3.0 - 2.0 * f);
    match step.kind {
        MoveKind::Jump => {
            from_top + (to_top - from_top) * smooth + libm::sin(std::f64::consts::PI * f) * (LEVEL_HEIGHT * 0.9)
        }
        MoveKind::Fall => {
            let drop = if f < 0.35 { 0.0 } else { ((f - 0.35) / 0.65) * ((f - 0.35) / 0.65) };
            from_top + (to_top - from_top) * drop
        }
        MoveKind::Walk => from_top + (to_top - from_top) * smooth,
    }
}
