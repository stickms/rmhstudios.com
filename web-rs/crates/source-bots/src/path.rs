//! `bots/path.ts`: the way over the mesh, and the keys that walk it.
//!
//! - [`NavBlocks`]: what a door or a switched brush blocks now, by team (CTFNavMesh::ComputeBlockedAreas).
//! - [`Pathfinder`]: A* over areas. The cost is distance, with more for jumps, drops, crouching, swimming and places
//!   where teammates died lately. The enemy's spawn rooms are closed. Where the goal cannot be reached, the way leads
//!   to the nearest place that can: a bot waits at a closed gate.
//! - [`PathFollower`]: steers through the portals between areas, jumps and crouches where it must, sees that it is
//!   stuck and looks for another way.
//!
//! The buffers are kept, so that following takes no memory.

use std::sync::Arc;

use source_formats::math::{Vec3, js, vec3};
use source_sim::collision::{CollisionWorld, MapWorld};
use source_sim::constants::{FL_ONGROUND, IN_DUCK, IN_JUMP, MASK_PLAYERSOLID, TF_TEAM_BLUE, TF_TEAM_RED};
use source_sim::types::{TraceResult, UserCmd};

use crate::nav::*;

/// What following a path needs of a world.
pub trait PathWorld {
    /// The world's clock, in seconds.
    fn curtime(&self) -> f64;
    fn tick_count(&self) -> i64;
    /// The map without its entities' boxes.
    fn map(&self) -> &dyn CollisionWorld;
    /// The map's brush models. None for a map that has none.
    fn brushes(&self) -> Option<&dyn MapWorld>;
}

/// Seconds until a door is looked at again.
const BLOCK_RECHECK: f64 = 1.0;

struct NavBlocks {
    checked_at: Vec<f32>,
    /// 1: blocked for RED. 2: for BLU.
    bits: Vec<u8>,
}

impl NavBlocks {
    fn is_blocked(&mut self, mesh: &NavMesh, world: &dyn PathWorld, area: usize, team: i32) -> bool {
        if mesh.attrs(area) & NAV_DOOR == 0 {
            return false;
        }
        let now = world.curtime();
        if now - f64::from(self.checked_at[area]) >= BLOCK_RECHECK {
            self.checked_at[area] = now as f32;
            self.bits[area] = blocked_for(mesh, world, area);
        }
        let bit = match team {
            TF_TEAM_RED => 1,
            TF_TEAM_BLUE => 2,
            _ => 3,
        };
        self.bits[area] & bit != 0
    }
}

/// A closed door or a brush that is there blocks everybody, and a door that opens for who comes near only the team that
/// its trigger keeps out.
fn blocked_for(mesh: &NavMesh, world: &dyn PathWorld, area: usize) -> u8 {
    let blocker = usize::try_from(mesh.data.blocker[area]).ok().and_then(|b| mesh.data.blockers.get(b));
    let (Some(door), Some(brushes)) = (blocker, world.brushes()) else { return 0 };
    if door.model == 0 || door.model >= brushes.model_count() || !brushes.is_model_solid(door.model) {
        return 0;
    }
    let z = f64::from(mesh.data.cz[area]);
    let at = |v: f32, by: f64| f64::from(v) + by;
    let mins = vec3(at(mesh.min_x[area], 2.0), at(mesh.min_y[area], 2.0), z + 20.0);
    let maxs = vec3(at(mesh.max_x[area], -2.0), at(mesh.max_y[area], -2.0), z + 70.0);
    if !brushes.box_touches_model(door.model, mins, maxs) {
        return 0;
    }
    if door.kind == BlockerKind::Brush || !door.trigger_controlled {
        return 3;
    }
    match door.owner_team {
        TF_TEAM_RED => 2,
        TF_TEAM_BLUE => 1,
        _ => 0,
    }
}

/// Seconds until remembered danger is a third of what it was.
const DANGER_DECAY: f64 = 20.0;
/// What one death costs a path, in units.
const DANGER_COST: f64 = 400.0;

/// Where each team was killed lately (CTFNavArea::m_danger).
pub struct DangerMap {
    /// By team.
    value: [Vec<f32>; 4],
    at: [Vec<f32>; 4],
}

impl DangerMap {
    fn new(areas: usize) -> Self {
        let none = || std::array::from_fn(|_| vec![0.0; areas]);
        Self { value: none(), at: none() }
    }
    pub fn add(&mut self, team: i32, area: usize, amount: f64, now: f64) {
        let Some(t) = usize::try_from(team).ok().filter(|t| *t < 4) else { return };
        let had = self.get(team, area, now);
        self.value[t][area] = js::min(10.0, had + amount) as f32;
        self.at[t][area] = now as f32;
    }
    pub fn get(&self, team: i32, area: usize, now: f64) -> f64 {
        let Some(t) = usize::try_from(team).ok().filter(|t| *t < 4) else { return 0.0 };
        let had = f64::from(self.value[t][area]);
        if had == 0.0 { 0.0 } else { had * libm::exp(-(now - f64::from(self.at[t][area])) / DANGER_DECAY) }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PathCost {
    pub team: i32,
    /// How much danger counts, 0 for not at all.
    pub danger_weight: f64,
    /// A place to keep away from: somebody was stuck there.
    pub avoid: Option<usize>,
    /// Areas to look at before the nearest found has to do.
    pub max_expansions: usize,
}

const JUMP_COST: f64 = 60.0;
const DROP_COST: f64 = 20.0;
/// And so much for each unit that a jump is higher than a step: a high one is the last resort.
const JUMP_RISE_COST: f64 = 6.0;

/// The areas from start to end, each with the connection into it.
#[derive(Clone, Debug, Default)]
pub struct NavPath {
    pub areas: Vec<usize>,
    /// That of the first is of no use.
    pub conns: Vec<usize>,
    pub reached_goal: bool,
}

pub struct Pathfinder {
    pub mesh: Arc<NavMesh>,
    pub danger: DangerMap,
    /// None is a pathfinder without a world: every door is open.
    blocks: Option<NavBlocks>,
    /// Of each connection, without danger.
    cost: Vec<f32>,
    g: Vec<f32>,
    /// The area and the connection each was come to by.
    parent: Vec<(i32, i32)>,
    /// The search that last saw it, and that was done with it.
    seen: Vec<u32>,
    closed: Vec<u32>,
    search: u32,
    heap: Vec<(f32, u32)>,
    /// Areas the last search looked at.
    pub last_expansions: usize,
}

impl Pathfinder {
    pub fn new(mesh: Arc<NavMesh>, with_doors: bool) -> Self {
        let n = mesh.len();
        let mut cost = Vec::with_capacity(mesh.data.conn_to.len());
        for a in 0..n {
            for c in mesh.connections(a) {
                let b = mesh.data.conn_to[c] as usize;
                let by = mesh.center(b) - mesh.center(a);
                let mut v = by.length();
                let at = mesh.attrs(b);
                if at & NAV_CROUCH != 0 {
                    v *= 1.6;
                }
                if at & NAV_DEEP_WATER != 0 {
                    v *= 2.0;
                } else if at & NAV_WATER != 0 {
                    v *= 1.2;
                }
                match mesh.data.conn_type[c] {
                    CONN_JUMP => v += JUMP_COST + js::max(0.0, by.z - 18.0) * JUMP_RISE_COST,
                    CONN_DROP => v += DROP_COST,
                    _ => {}
                }
                cost.push(v as f32);
            }
        }
        Self {
            danger: DangerMap::new(n),
            blocks: with_doors.then(|| NavBlocks { checked_at: vec![-1000.0; n], bits: vec![0; n] }),
            cost,
            g: vec![0.0; n],
            parent: vec![(-1, -1); n],
            seen: vec![0; n],
            closed: vec![0; n],
            search: 0,
            heap: Vec::new(),
            last_expansions: 0,
            mesh,
        }
    }

    /// Whether anyone of a team can go into an area at all.
    pub fn passable(&mut self, world: &dyn PathWorld, area: usize, team: i32) -> bool {
        let at = self.mesh.attrs(area);
        if team == TF_TEAM_RED && at & NAV_BLUE_SPAWN != 0 || team == TF_TEAM_BLUE && at & NAV_RED_SPAWN != 0 {
            return false;
        }
        !self.blocks.as_mut().is_some_and(|blocks| blocks.is_blocked(&self.mesh, world, area, team))
    }

    fn push(&mut self, f: f64, a: usize) {
        let heap = &mut self.heap;
        let mut i = heap.len();
        heap.push((0.0, 0));
        while i > 0 {
            let p = (i - 1) >> 1;
            // What is in the heap is rounded, and what comes is not.
            if f64::from(heap[p].0) <= f {
                break;
            }
            heap[i] = heap[p];
            i = p;
        }
        heap[i] = (f as f32, a as u32);
    }

    fn pop(&mut self) -> Option<usize> {
        let heap = &mut self.heap;
        let top = *heap.first()?;
        let last = heap.pop()?;
        let n = heap.len();
        if n > 0 {
            let mut i = 0;
            loop {
                let mut c = 2 * i + 1;
                if c >= n {
                    break;
                }
                if c + 1 < n && heap[c + 1].0 < heap[c].0 {
                    c += 1;
                }
                if heap[c].0 >= last.0 {
                    break;
                }
                heap[i] = heap[c];
                i = c;
            }
            heap[i] = last;
        }
        Some(top.1 as usize)
    }

    /// The way from one area to another, or to the nearest that can be reached. `to` is the place in the goal that is
    /// meant. Whether the goal was reached.
    pub fn find(
        &mut self,
        world: &dyn PathWorld,
        start: usize,
        goal: Option<usize>,
        to: Vec3,
        cost: PathCost,
        out: &mut NavPath,
    ) -> bool {
        let mesh = self.mesh.clone();
        self.search = self.search.wrapping_add(1).max(1);
        let s = self.search;
        self.heap.clear();
        self.g[start] = 0.0;
        self.parent[start] = (-1, -1);
        self.seen[start] = s;
        let now = if self.blocks.is_some() { world.curtime() } else { 0.0 };
        let left = |a: usize| (mesh.center(a) - to).length();
        let first = left(start);
        self.push(first, start);
        let (mut best, mut best_left) = (start, first);
        let mut expansions = 0;
        let mut reached = false;
        while let Some(a) = self.pop() {
            if self.closed[a] == s {
                continue;
            }
            self.closed[a] = s;
            if Some(a) == goal {
                (best, reached) = (a, true);
                break;
            }
            expansions += 1;
            if expansions > cost.max_expansions {
                break;
            }
            for c in mesh.connections(a) {
                let b = mesh.data.conn_to[c] as usize;
                if self.closed[b] == s || !self.passable(world, b, cost.team) {
                    continue;
                }
                let mut by = f64::from(self.cost[c]);
                if Some(b) == cost.avoid {
                    by += 3000.0;
                }
                if cost.danger_weight > 0.0 {
                    by += self.danger.get(cost.team, b, now) * DANGER_COST * cost.danger_weight;
                }
                let g = f64::from(self.g[a]) + by;
                if self.seen[b] == s && g >= f64::from(self.g[b]) {
                    continue;
                }
                self.seen[b] = s;
                self.g[b] = g as f32;
                self.parent[b] = (a as i32, c as i32);
                let h = left(b);
                if h < best_left {
                    (best, best_left) = (b, h);
                }
                self.push(g + h, b);
            }
        }
        self.last_expansions = expansions;
        out.areas.clear();
        out.conns.clear();
        let mut at = Some(best);
        while let Some(a) = at {
            let (from, by) = self.parent[a];
            out.areas.push(a);
            out.conns.push(usize::try_from(by).unwrap_or_default());
            at = usize::try_from(from).ok();
        }
        out.areas.reverse();
        out.conns.reverse();
        out.reached_goal = reached;
        reached
    }

    /// How far it is to walk from one area to another. None when nobody can.
    pub fn travel_distance(
        &mut self,
        world: &dyn PathWorld,
        start: usize,
        goal: usize,
        team: i32,
        max_expansions: usize,
    ) -> Option<f64> {
        if start == goal {
            return Some(0.0);
        }
        let to = self.mesh.center(goal);
        let cost = PathCost { team, danger_weight: 0.0, avoid: None, max_expansions };
        self.find(world, start, Some(goal), to, cost, &mut NavPath::default()).then(|| self.g[goal].into())
    }
}

/// What a follower wants for a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveIntent {
    /// Of length 1, or 0 for standing still.
    pub dir_x: f64,
    pub dir_y: f64,
    /// Of full speed.
    pub speed: f64,
    pub jump: bool,
    pub duck: bool,
    /// Where it goes: a bot may look there.
    pub look: Vec3,
}

/// Areas looked at for one path. A map has one to three thousand.
const MAX_EXPANSIONS: usize = 4000;
/// Seconds more until a goal that cannot be reached is tried again.
const UNREACHABLE_BACKOFF: f64 = 2.0;
/// Seconds beside the path until there is another.
const OFF_PATH_TIME: f64 = 0.8;
/// An area so narrow is walked along its middle.
const NARROW: f64 = 80.0;
/// How far ahead the wall is felt for, from what height, and how high.
const SLIDE_PROBE: f64 = 20.0;
const SLIDE_STEP: f64 = 18.0;
const SLIDE_HEIGHT: f64 = 36.0;
/// A wall so steep is slid along. Less steep, the floor rises.
const SLIDE_WALL_NZ: f64 = 0.7;
/// Less of a move than this is into the wall, and is left to who is stuck.
const SLIDE_MIN: f64 = 0.02;

/// So near is there.
pub const GOAL_TOLERANCE: f64 = 24.0;
/// Seconds without getting on until it counts as stuck, and seconds stuck until there is another path.
const STUCK_TIME: f64 = 1.2;
const STUCK_REPATH_TIME: f64 = 3.0;
/// Seconds that the path to a goal that moves is kept.
const MOVING_GOAL_REPATH: f64 = 0.75;

/// What the bots of a world share to find their paths.
pub struct FollowerHost {
    pub pathfinder: Pathfinder,
    /// Searches left for this tick, so that not all bots search at once. None is no limit.
    pub searches_left: Option<u32>,
}

impl FollowerHost {
    pub fn new(pathfinder: Pathfinder) -> Self {
        Self { pathfinder, searches_left: None }
    }
    fn take_search(&mut self) -> bool {
        match &mut self.searches_left {
            None => true,
            Some(0) => false,
            Some(left) => {
                *left -= 1;
                true
            }
        }
    }
}

/// Where a player is, for its follower.
#[derive(Clone, Copy, Debug, Default)]
pub struct Walker {
    pub pos: Vec3,
    /// FL_* of its movement.
    pub flags: u32,
    pub water_level: i32,
}

#[derive(Debug)]
pub struct PathFollower {
    pub path: NavPath,
    /// Where to go through each portal. The first is of no use.
    points: Vec<[f32; 3]>,
    /// The step of the path whose portal is next.
    pub index: usize,
    pub goal: Vec3,
    pub has_path: bool,
    /// When the path was found. Later than now for one that does not reach its goal.
    computed_at: f64,
    /// Seconds until there is another path though all is well. Bots have different ones.
    pub repath_interval: f64,
    /// Half the player's width: 24 in TF2, 16 in CS:GO.
    pub half_width: f64,
    team: i32,
    danger_weight: f64,
    avoid: Option<usize>,
    progress_pos: Vec3,
    progress_at: f64,
    stuck_since: f64,
    jump_held: bool,
    pub stuck_events: u32,
    pub repaths: u32,
    off_path_since: f64,
    escape_at: f64,
    escape: (f64, f64),
}

impl Default for PathFollower {
    fn default() -> Self {
        Self {
            path: NavPath::default(),
            points: Vec::new(),
            index: 1,
            goal: Vec3::ZERO,
            has_path: false,
            computed_at: -1000.0,
            repath_interval: 2.0,
            half_width: 24.0,
            team: 0,
            danger_weight: 1.0,
            avoid: None,
            progress_pos: Vec3::ZERO,
            progress_at: 0.0,
            stuck_since: -1.0,
            jump_held: false,
            stuck_events: 0,
            repaths: 0,
            off_path_since: -1.0,
            escape_at: 0.0,
            escape: (0.0, 0.0),
        }
    }
}

impl PathFollower {
    /// Says where to go, and finds the way when there is need to. Whether it leads there.
    pub fn set_goal(
        &mut self,
        host: &mut FollowerHost,
        world: &dyn PathWorld,
        from: Vec3,
        goal: Vec3,
        team: i32,
        danger_weight: f64,
    ) -> bool {
        let by = (goal - self.goal).length_sqr();
        let moved = by > 48.0 * 48.0;
        let age = world.curtime() - self.computed_at;
        let stale = age > self.repath_interval;
        if self.has_path && team == self.team {
            if !moved && !stale {
                return self.path.reached_goal;
            }
            // A goal that moves, as a patient or the cart: the old path will do for a while.
            if moved && !stale && age < MOVING_GOAL_REPATH && by < 600.0 * 600.0 {
                self.goal = goal;
                return self.path.reached_goal;
            }
            if !host.take_search() {
                return self.path.reached_goal;
            }
        }
        self.goal = goal;
        self.team = team;
        self.danger_weight = danger_weight;
        self.compute(host, world, from)
    }

    /// Forgets the path: it died, or has something else to do.
    pub fn clear(&mut self) {
        self.has_path = false;
        self.path.areas.clear();
        self.path.conns.clear();
        self.stuck_since = -1.0;
        self.avoid = None;
        self.computed_at = -1000.0;
        self.goal = vec3(1e9, 1e9, 1e9);
    }

    fn compute(&mut self, host: &mut FollowerHost, world: &dyn PathWorld, from: Vec3) -> bool {
        let pf = &mut host.pathfinder;
        let now = world.curtime();
        let start = pf.mesh.nearest_area(vec3(from.x, from.y, from.z + 4.0), 200.0);
        let goal = pf.mesh.nearest_area(vec3(self.goal.x, self.goal.y, self.goal.z + 4.0), 300.0);
        self.computed_at = now;
        self.repaths += 1;
        let Some(start) = start else {
            self.has_path = false;
            return false;
        };
        let cost = PathCost {
            team: self.team,
            danger_weight: self.danger_weight,
            avoid: self.avoid,
            max_expansions: MAX_EXPANSIONS,
        };
        let reached = pf.find(world, start, goal, self.goal, cost, &mut self.path);
        self.computed_at = if reached { now } else { now + UNREACHABLE_BACKOFF };
        self.place_points(&pf.mesh);
        self.index = 1;
        self.has_path = true;
        reached
    }

    /// Through each portal where it is nearest to what comes after, and not at its ends.
    fn place_points(&mut self, m: &NavMesh) {
        let p = &self.path;
        self.points.clear();
        self.points.push([0.0; 3]);
        for i in 1..p.areas.len() {
            let [ax, ay, bx, by, z] = m.portal(p.conns[i]);
            let (tx, ty) = match p.areas.get(i + 1) {
                Some(&next) => (m.cx[next].into(), m.cy[next].into()),
                None if p.reached_goal => (self.goal.x, self.goal.y),
                None => (m.cx[p.areas[i]].into(), m.cy[p.areas[i]].into()),
            };
            let (ex, ey) = (bx - ax, by - ay);
            let len2 = ex * ex + ey * ey;
            let mut t = 0.5;
            if len2 > 1.0 {
                t = ((tx - ax) * ex + (ty - ay) * ey) / len2;
                let margin = js::min(0.5, 20.0 / len2.sqrt());
                t = if t < margin {
                    margin
                } else if t > 1.0 - margin {
                    1.0 - margin
                } else {
                    t
                };
            }
            self.points.push([(ax + ex * t) as f32, (ay + ey * t) as f32, z as f32]);
        }
    }

    fn point(&self, i: usize) -> Vec3 {
        Vec3::from_f32(&self.points[i])
    }

    /// How far it still is, along the points.
    pub fn remaining_distance(&self, pos: Vec3) -> f64 {
        if !self.has_path {
            return f64::INFINITY;
        }
        let mut d = 0.0;
        let mut at = pos;
        for i in self.index..self.path.areas.len() {
            let to = self.point(i);
            d += js::hypot(&[to.x - at.x, to.y - at.y]);
            at = to;
        }
        d + js::hypot(&[self.goal.x - at.x, self.goal.y - at.y])
    }

    /// One tick of the way. None without a path: a goal has to be set.
    pub fn update(&mut self, host: &mut FollowerHost, world: &dyn PathWorld, who: Walker) -> Option<MoveIntent> {
        if !self.has_path {
            return None;
        }
        let m = host.pathfinder.mesh.clone();
        let pos = who.pos;
        let on_ground = who.flags & FL_ONGROUND != 0;
        let now = world.curtime();
        let here = m.area_within(vec3(pos.x, pos.y, pos.z + 4.0), 80.0, 40.0);

        self.advance(here, pos);
        if here.is_some() && on_ground && self.index < self.path.areas.len() {
            let near = self
                .path
                .areas
                .iter()
                .enumerate()
                .skip(self.index.saturating_sub(2))
                .take_while(|(k, _)| *k < self.index + 5);
            let near = near.map(|(_, a)| *a).any(|a| Some(a) == here);
            if near {
                self.off_path_since = -1.0;
            } else if self.off_path_since < 0.0 {
                self.off_path_since = now;
            }
            // Into the area beside it is no harm. Away from the path for a while is: a fall, or a push.
            if !near && now - self.off_path_since > OFF_PATH_TIME && now - self.computed_at > 0.5 {
                self.off_path_since = -1.0;
                self.compute(host, world, pos);
                return self.update(host, world, who);
            }
        }
        let end = self.path.areas.len();

        let mut out = MoveIntent::default();
        let mut to;
        let mut kind = CONN_WALK;
        if self.index < end {
            to = self.point(self.index);
            let c = self.path.conns[self.index];
            kind = m.data.conn_type[c];
            // Through the portal and not only to it: a little past it, away from the area it leads out of.
            let source = self.path.areas[self.index - 1];
            if js::hypot(&[to.x - pos.x, to.y - pos.y]) < 48.0 && here == Some(source) {
                let [ax, ay, bx, by, _] = m.portal(c);
                if (bx - ax).abs() <= (by - ay).abs() {
                    to.x += if to.x >= m.cx[source].into() { 28.0 } else { -28.0 };
                } else {
                    to.y += if to.y >= m.cy[source].into() { 28.0 } else { -28.0 };
                }
            }
        } else if self.path.reached_goal {
            to = self.goal;
        } else {
            to = m.center(self.path.areas[end - 1]);
        }
        // Ramps, beams and catwalks: along the middle until the far end.
        if let Some(a) = here {
            let w = f64::from(m.max_x[a]) - f64::from(m.min_x[a]);
            let h = f64::from(m.max_y[a]) - f64::from(m.min_y[a]);
            let (ax, ay) = ((to.x - pos.x).abs(), (to.y - pos.y).abs());
            if h <= NARROW && w > h * 2.0 && ax > 40.0 && ax > ay {
                to.y = m.cy[a].into();
            } else if w <= NARROW && h > w * 2.0 && ay > 40.0 && ay > ax {
                to.x = m.cx[a].into();
            }
        }
        out.look = vec3(to.x, to.y, to.z + 60.0);
        let (dx, dy) = (to.x - pos.x, to.y - pos.y);
        let dist = js::hypot(&[dx, dy]);
        if self.index >= end && dist < GOAL_TOLERANCE {
            self.progress_at = now;
            self.stuck_since = -1.0;
            return Some(out);
        }
        if dist > 0.01 {
            (out.dir_x, out.dir_y, out.speed) = (dx / dist, dy / dist, 1.0);
        }
        // On a prop or a ledge that the mesh does not know, right over where it should be: off the nearest edge.
        if here.is_none() && on_ground && dist < 48.0 && to.z < pos.z - 48.0 {
            if now >= self.escape_at {
                self.escape_at = now + 1.0;
                self.escape = self.find_edge(world, pos);
            }
            if self.escape != (0.0, 0.0) {
                (out.dir_x, out.dir_y, out.speed) = (self.escape.0, self.escape.1, 1.0);
            }
        }

        let rise = to.z - pos.z;
        // The straight way can touch a wall that the areas do not show: an area goes half a cell further than a player
        // fits, so that a strip beside a crate is really a line.
        if on_ground && out.speed > 0.0 && kind != CONN_JUMP && rise <= SLIDE_STEP {
            self.slide_along_walls(world.map(), pos, &mut out);
        }
        if on_ground && dist < 70.0 && (kind == CONN_JUMP || rise > 20.0) && rise > -40.0 {
            out.jump = true;
            self.jump_held = true;
        }
        if !on_ground {
            // The legs are drawn in on the way up to a higher ledge.
            if self.jump_held && pos.z < to.z + 8.0 {
                out.duck = true;
            } else {
                self.jump_held = false;
            }
        } else if !out.jump {
            self.jump_held = false;
        }
        let next = self.path.areas.get(self.index).copied();
        if [here, next].into_iter().flatten().any(|a| m.attrs(a) & NAV_CROUCH != 0) {
            out.duck = true;
        }
        if who.water_level >= 2 && to.z > pos.z - 10.0 {
            out.jump = true;
        }

        if (pos - self.progress_pos).length_sqr() > 40.0 * 40.0 {
            self.progress_pos = pos;
            self.progress_at = now;
            self.stuck_since = -1.0;
        } else if now - self.progress_at > STUCK_TIME {
            if self.stuck_since < 0.0 {
                self.stuck_since = now;
                self.stuck_events += 1;
            }
            // Hop, and turn from side to side.
            if on_ground && (world.tick_count() + i64::from(self.repaths & 7)) & 31 == 0 {
                out.jump = true;
            }
            let turn = js::sin(now * 3.0 + f64::from(self.repaths)) * 0.6;
            let (x, y) = (out.dir_x - out.dir_y * turn, out.dir_y + out.dir_x * turn);
            let len = js::hypot(&[x, y]);
            let len = if len == 0.0 { 1.0 } else { len };
            (out.dir_x, out.dir_y) = (x / len, y / len);
            if now - self.stuck_since > STUCK_REPATH_TIME {
                self.avoid = next;
                self.progress_at = now;
                self.stuck_since = -1.0;
                self.compute(host, world, pos);
            }
        }
        Some(out)
    }

    /// Past the portals that are behind: by the area it is in, and by how near it is.
    fn advance(&mut self, here: Option<usize>, pos: Vec3) {
        let end = self.path.areas.len();
        if let Some(here) = here {
            let ahead = self.index..end.min(self.index + 5);
            if let Some(k) = ahead.rev().find(|&k| self.path.areas[k] == here) {
                self.index = k + 1;
            }
        }
        while self.index < end {
            let by = self.point(self.index) - pos;
            if by.x * by.x + by.y * by.y >= 16.0 * 16.0 || by.z.abs() >= 40.0 {
                break;
            }
            self.index += 1;
        }
    }

    /// Turns a move into a wall along it, at full speed, to the side it leans to. Straight into it nothing changes.
    pub fn slide_along_walls(&self, map: &dyn CollisionWorld, pos: Vec3, out: &mut MoveIntent) {
        let w = self.half_width - 1.0;
        let a = vec3(pos.x, pos.y, pos.z + SLIDE_STEP);
        let b = vec3(pos.x + out.dir_x * SLIDE_PROBE, pos.y + out.dir_y * SLIDE_PROBE, a.z);
        let mut tr = TraceResult::default();
        map.trace_hull(a, b, vec3(-w, -w, 0.0), vec3(w, w, SLIDE_HEIGHT), MASK_PLAYERSOLID, None, &mut tr);
        let n = tr.plane.normal;
        let flat = js::hypot(&[n.x, n.y]);
        if tr.start_solid || tr.fraction >= 1.0 || n.z >= SLIDE_WALL_NZ || flat < 1e-3 {
            return;
        }
        let (nx, ny) = (n.x / flat, n.y / flat);
        let into = out.dir_x * nx + out.dir_y * ny;
        if into >= 0.0 {
            return;
        }
        let (sx, sy) = (out.dir_x - nx * into, out.dir_y - ny * into);
        let len = js::hypot(&[sx, sy]);
        if len >= SLIDE_MIN {
            (out.dir_x, out.dir_y) = (sx / len, sy / len);
        }
    }

    /// The first of eight directions in which the floor ends. (0, 0) for none.
    fn find_edge(&self, world: &dyn PathWorld, pos: Vec3) -> (f64, f64) {
        let map = world.map();
        let (mins, maxs) = (vec3(-24.0, -24.0, 0.0), vec3(24.0, 24.0, 62.0));
        let mut tr = TraceResult::default();
        for k in 0..8 {
            let angle = f64::from((self.repaths & 7) + k) * std::f64::consts::PI / 4.0;
            let (x, y) = (js::cos(angle), js::sin(angle));
            let from = vec3(pos.x, pos.y, pos.z + 2.0);
            let to = vec3(pos.x + x * 64.0, pos.y + y * 64.0, pos.z + 2.0);
            map.trace_hull(from, to, mins, maxs, MASK_PLAYERSOLID, None, &mut tr);
            if tr.start_solid || tr.fraction < 0.9 {
                continue;
            }
            let from = vec3(tr.end_pos.x, tr.end_pos.y, from.z);
            let down = vec3(from.x, from.y, pos.z - 40.0);
            map.trace_hull(from, down, mins, maxs, MASK_PLAYERSOLID, None, &mut tr);
            if tr.fraction >= 1.0 && !tr.start_solid {
                return (x, y);
            }
        }
        (0.0, 0.0)
    }

    /// Whether it is where it was to go.
    pub fn at_goal(&self, pos: Vec3, tolerance: f64) -> bool {
        let by = self.goal - pos;
        by.x * by.x + by.y * by.y < tolerance * tolerance && by.z.abs() < 72.0
    }
}

/// cl_forwardspeed and cl_sidespeed.
const MOVE_INPUT: f64 = 450.0;

impl MoveIntent {
    /// Into the keys of who looks at `yaw`.
    pub fn apply(&self, yaw: f64, cmd: &mut UserCmd) {
        let r = yaw * std::f64::consts::PI / 180.0;
        let (c, s) = (js::cos(r), js::sin(r));
        let speed = MOVE_INPUT * self.speed;
        cmd.forward_move = (self.dir_x * c + self.dir_y * s) * speed;
        cmd.side_move = (self.dir_x * s - self.dir_y * c) * speed;
        if self.jump {
            cmd.buttons |= IN_JUMP;
        }
        if self.duck {
            cmd.buttons |= IN_DUCK;
        }
    }
}
