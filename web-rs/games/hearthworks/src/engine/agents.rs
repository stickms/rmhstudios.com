//! What customers and farmhands share (`world/agents.ts`). The one who is moving is taken out of the world's list
//! while it moves, so "the others" are everyone still in it.

use std::collections::BTreeSet;

use super::math::{atan2, round};
use super::nav::{Blocker, PathOptions, PathResult, Status, find_path, step_mover, walkable};
use super::types::{Mover, Tile, World};

pub const SEARCHES_PER_TICK: i64 = 6;
pub const YIELD_TICKS: i64 = 30;
pub const STUCK_GIVE_UP_TICKS: i64 = 300;

/// Route searches left this tick.
pub struct Budget {
    pub searches: i64,
}

pub fn new_budget() -> Budget {
    Budget { searches: SEARCHES_PER_TICK }
}

pub fn movers(w: &World) -> impl Iterator<Item = &Mover> {
    w.npcs.iter().map(|n| &n.mover).chain(w.workers.iter().map(|k| &k.mover))
}

/// Where someone stands and, mid-step, the tile they step onto.
pub fn occupies(a: &Mover, x: i64, z: i64) -> bool {
    if a.from_x == x && a.from_z == z {
        return true;
    }
    a.leg > 0 && a.path.first().is_some_and(|next| next.x == x && next.z == z)
}

pub fn agent_on_tile(w: &World, x: i64, z: i64) -> bool {
    movers(w).any(|a| occupies(a, x, z) || (round(a.x) == x as f64 && round(a.z) == z as f64))
}

/// Tiles to plan around: where the others stand still and where they are headed.
pub fn static_blockers(w: &World, also_occupied: bool) -> BTreeSet<i64> {
    let n = w.size;
    let mut set = BTreeSet::new();
    for a in movers(w) {
        match a.path.last() {
            Some(end) => set.insert(end.z * n + end.x),
            None => set.insert(a.from_z * n + a.from_x),
        };
        if also_occupied {
            set.insert(a.from_z * n + a.from_x);
            if a.leg > 0
                && let Some(next) = a.path.first()
            {
                set.insert(next.z * n + next.x);
            }
        }
    }
    set
}

/// Point someone at a freshly found route.
pub fn assign_route(m: &mut Mover, from: (i64, i64), r: PathResult, to: (i64, i64), within: i64) {
    m.path = r.steps;
    m.leg = 0;
    (m.from_x, m.from_z) = from;
    (m.goal_x, m.goal_z) = (Some(to.0), Some(to.1));
    m.stop_within = within;
    if m.path.is_empty() {
        m.goal_x = None;
        m.goal_z = None;
    }
}

/// Search for a route from where they stand and set off along it. Costs one search.
pub fn route_to(w: &World, a: &mut Mover, to: (i64, i64), opts: &PathOptions, budget: &mut Budget) -> bool {
    budget.searches -= 1;
    let here = (round(a.x) as i64, round(a.z) as i64);
    let Some(r) = find_path(w, here, to, opts) else { return false };
    assign_route(a, here, r, to, opts.stop_within);
    true
}

pub fn face_toward(m: &mut Mover, x: f64, z: f64) {
    if x == m.x && z == m.z {
        return;
    }
    m.yaw = atan2(x - m.x, z - m.z);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Walk {
    Moved(Status),
    Yield,
}

impl Walk {
    pub fn arrived(self) -> bool {
        matches!(self, Walk::Moved(Status::Arrived | Status::Idle))
    }
    pub fn blocked(self) -> bool {
        self == Walk::Moved(Status::Blocked)
    }
}

/// Take one tick's worth of the route. `w` holds everyone else.
pub fn walk(w: &World, a: &mut Mover, stuck: &mut i64, budget: &mut Budget) -> Walk {
    let Some(&next) = a.path.first() else { return Walk::Moved(Status::Idle) };
    if a.leg == 0 && movers(w).any(|other| occupies(other, next.x, next.z)) {
        *stuck += 1;
        if *stuck % YIELD_TICKS == 0
            && let (Some(gx), Some(gz)) = (a.goal_x, a.goal_z)
            && budget.searches > 0
        {
            let set = static_blockers(w, true);
            let blocked = |x: i64, z: i64| set.contains(&(z * w.size + x));
            let opts = PathOptions { stop_within: a.stop_within, blocked: Some(&blocked), ..PathOptions::default() };
            route_to(w, a, (gx, gz), &opts, budget);
        }
        return Walk::Yield;
    }
    *stuck = 0;
    Walk::Moved(step_mover(w, a, None))
}

const DOOR_ORDER: [(i64, i64); 8] = [(0, 1), (1, 0), (-1, 0), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];

/// An open tile beside a building, the south side first.
pub fn door_tile(w: &World, x: i64, z: i64, blocked: Blocker) -> Option<Tile> {
    DOOR_ORDER
        .iter()
        .find(|(dx, dz)| walkable(w, x + dx, z + dz, blocked))
        .map(|(dx, dz)| Tile { x: x + dx, z: z + dz })
}
