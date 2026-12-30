//! `engine/enemy-navigation.ts`. Its module state is `NavState` (`SimRuntime::nav`).
//!
//! The TypeScript keeps the search's scores in `Float32Array`s and reads them back rounded, so these are `f32` too and
//! every comparison is made in `f64`, as there.

use std::collections::{HashMap, HashSet};
use std::f64::consts::SQRT_2;

use super::obstacle_avoidance::avoid_obstacles;
use super::spatial_hash::SpatialHash;
use super::tile_generator::{DestructibleProp, PROP_COLLISION_OFFSET_Y};
use super::types::EnemyEntity;

const NAV_CELL_SIZE: f64 = 32.0;
const NAV_HALF_CELLS: i32 = 18; // 37x37 local grid
const NAV_GRID_SIZE: i32 = NAV_HALF_CELLS * 2 + 1;
const NAV_REPATH_INTERVAL: f64 = 0.25;
const NAV_TARGET_SHIFT: f64 = 40.0;
const NAV_MAX_TARGET_DISTANCE: f64 = 420.0;
const NAV_WAYPOINT_REACH: f64 = 14.0;
const NAV_MAX_EXPANSIONS: u32 = 1200;
const NAV_CELL_COUNT: usize = (NAV_GRID_SIZE * NAV_GRID_SIZE) as usize;
const NAV_HEAP_CAPACITY: usize = NAV_CELL_COUNT * DIRS.len() + 1;

/// (dx, dy, cost)
const DIRS: [(i32, i32, f64); 8] = [
    (1, 0, 1.0),
    (-1, 0, 1.0),
    (0, 1, 1.0),
    (0, -1, 1.0),
    (1, 1, SQRT_2),
    (1, -1, SQRT_2),
    (-1, 1, SQRT_2),
    (-1, -1, SQRT_2),
];

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct ObstacleBox {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

#[derive(Clone, Debug)]
pub struct EnemyNavState {
    pub path: Vec<Point>,
    pub next_index: usize,
    pub repath_timer: f64,
    pub target_x: f64,
    pub target_y: f64,
}

/// The search's buffers, sized at the first search. A cell counts in a search only when its stamp is that search's.
#[derive(Clone, Debug, Default)]
struct Scratch {
    blocked: Vec<bool>,
    g_score: Vec<f32>,
    came_from: Vec<i32>,
    h_score: Vec<f32>,
    seen: Vec<u32>,
    closed: Vec<u32>,
    h_stamp: Vec<u32>,
    /// A binary min-heap of (f, cell).
    heap: Vec<(f32, i32)>,
}

impl Scratch {
    fn ready(&mut self) {
        if self.blocked.len() == NAV_CELL_COUNT {
            return;
        }
        self.blocked = vec![false; NAV_CELL_COUNT];
        self.g_score = vec![0.0; NAV_CELL_COUNT];
        self.came_from = vec![0; NAV_CELL_COUNT];
        self.h_score = vec![0.0; NAV_CELL_COUNT];
        self.seen = vec![0; NAV_CELL_COUNT];
        self.closed = vec![0; NAV_CELL_COUNT];
        self.h_stamp = vec![0; NAV_CELL_COUNT];
    }

    fn push(&mut self, f: f64, cell: i32) {
        if self.heap.len() >= NAV_HEAP_CAPACITY {
            return;
        }
        let mut i = self.heap.len();
        self.heap.push((0.0, 0));
        while i > 0 {
            let parent = (i - 1) >> 1;
            if f64::from(self.heap[parent].0) <= f {
                break;
            }
            self.heap[i] = self.heap[parent];
            i = parent;
        }
        self.heap[i] = (f as f32, cell);
    }

    /// The cell of the lowest f.
    fn pop(&mut self) -> Option<i32> {
        let top = self.heap.first()?.1;
        let last = self.heap.pop()?;
        let size = self.heap.len();
        if size > 0 {
            let f = last.0;
            let mut i = 0;
            loop {
                let left = i * 2 + 1;
                if left >= size {
                    break;
                }
                let right = left + 1;
                let child = if right < size && self.heap[right].0 < self.heap[left].0 { right } else { left };
                if self.heap[child].0 >= f {
                    break;
                }
                self.heap[i] = self.heap[child];
                i = child;
            }
            self.heap[i] = last;
        }
        Some(top)
    }

    /// The goal's distance from a cell: exact when first asked, then as the `f32` kept.
    fn heuristic(&mut self, idx: i32, goal: (i32, i32), generation: u32) -> f64 {
        let at = idx as usize;
        if self.h_stamp[at] == generation {
            return f64::from(self.h_score[at]);
        }
        let h = octile_heuristic(idx % NAV_GRID_SIZE, idx / NAV_GRID_SIZE, goal.0, goal.1);
        self.h_score[at] = h as f32;
        self.h_stamp[at] = generation;
        h
    }
}

/// `default()` is `resetEnemyNavigation()`.
#[derive(Clone, Debug, Default)]
pub struct NavState {
    pub by_enemy: HashMap<u32, EnemyNavState>,
    pub generation: u32,
    scratch: Scratch,
}

fn cell_index(gx: i32, gy: i32) -> i32 {
    gy * NAV_GRID_SIZE + gx
}

fn octile_heuristic(x0: i32, y0: i32, x1: i32, y1: i32) -> f64 {
    let dx = f64::from((x1 - x0).abs());
    let dy = f64::from((y1 - y0).abs());
    let d_min = dx.min(dy);
    let d_max = dx.max(dy);
    d_min * SQRT_2 + (d_max - d_min)
}

/// `clamp(v, 0, NAV_GRID_SIZE - 1)` of a whole number.
fn clamp_cell(v: f64) -> i32 {
    v.clamp(0.0, f64::from(NAV_GRID_SIZE - 1)) as i32
}

fn segment_intersects_aabb(
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    boxed: &ObstacleBox,
    inflate_x: f64,
    inflate_y: f64,
) -> bool {
    let min_x = boxed.min_x - inflate_x;
    let max_x = boxed.max_x + inflate_x;
    let min_y = boxed.min_y - inflate_y;
    let max_y = boxed.max_y + inflate_y;

    // Starting inside an inflated obstacle is let through, so the enemy can steer out.
    if ax >= min_x && ax <= max_x && ay >= min_y && ay <= max_y {
        return false;
    }

    let dx = bx - ax;
    let dy = by - ay;
    let mut t_min = 0.0_f64;
    let mut t_max = 1.0_f64;

    if dx.abs() < 1e-6 {
        if ax < min_x || ax > max_x {
            return false;
        }
    } else {
        let inv_dx = 1.0 / dx;
        let mut t1 = (min_x - ax) * inv_dx;
        let mut t2 = (max_x - ax) * inv_dx;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        t_min = t_min.max(t1);
        t_max = t_max.min(t2);
        if t_min > t_max {
            return false;
        }
    }

    if dy.abs() < 1e-6 {
        if ay < min_y || ay > max_y {
            return false;
        }
    } else {
        let inv_dy = 1.0 / dy;
        let mut t1 = (min_y - ay) * inv_dy;
        let mut t2 = (max_y - ay) * inv_dy;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        t_min = t_min.max(t1);
        t_max = t_max.min(t2);
        if t_min > t_max {
            return false;
        }
    }

    true
}

fn has_line_of_sight(from: (f64, f64), to: (f64, f64), boxes: &[ObstacleBox], inflate_x: f64, inflate_y: f64) -> bool {
    !boxes.iter().any(|b| segment_intersects_aabb(from.0, from.1, to.0, to.1, b, inflate_x, inflate_y))
}

fn collect_obstacle_boxes(prop_hash: &SpatialHash<DestructibleProp>, x: f64, y: f64, radius: f64) -> Vec<ObstacleBox> {
    prop_hash
        .query(x, y, radius)
        .iter()
        .filter(|prop| !prop.destroyed)
        .map(|prop| {
            let box_cy = prop.y + PROP_COLLISION_OFFSET_Y;
            ObstacleBox {
                min_x: prop.x - prop.half_w,
                max_x: prop.x + prop.half_w,
                min_y: box_cy - prop.half_h,
                max_y: box_cy + prop.half_h,
            }
        })
        .collect()
}

fn find_nearest_open_cell(start_gx: i32, start_gy: i32, blocked: &[bool]) -> Option<i32> {
    let open = |idx: i32| !blocked[idx as usize];
    let start_idx = cell_index(start_gx, start_gy);
    if open(start_idx) {
        return Some(start_idx);
    }

    for radius in 1..=6 {
        let min_gx = (start_gx - radius).clamp(0, NAV_GRID_SIZE - 1);
        let max_gx = (start_gx + radius).clamp(0, NAV_GRID_SIZE - 1);
        let min_gy = (start_gy - radius).clamp(0, NAV_GRID_SIZE - 1);
        let max_gy = (start_gy + radius).clamp(0, NAV_GRID_SIZE - 1);

        for gx in min_gx..=max_gx {
            let top = cell_index(gx, min_gy);
            if open(top) {
                return Some(top);
            }
            let bottom = cell_index(gx, max_gy);
            if open(bottom) {
                return Some(bottom);
            }
        }
        for gy in min_gy + 1..max_gy {
            let left = cell_index(min_gx, gy);
            if open(left) {
                return Some(left);
            }
            let right = cell_index(max_gx, gy);
            if open(right) {
                return Some(right);
            }
        }
    }

    None
}

/// Marks the obstacles in the grid around the enemy; gives the grid's first cell.
fn build_blocked_grid(
    blocked: &mut [bool],
    enemy: (f64, f64),
    half_w: f64,
    half_h: f64,
    boxes: &[ObstacleBox],
) -> (f64, f64) {
    blocked.fill(false);
    let origin_cell_x = (enemy.0 / NAV_CELL_SIZE).floor() - f64::from(NAV_HALF_CELLS);
    let origin_cell_y = (enemy.1 / NAV_CELL_SIZE).floor() - f64::from(NAV_HALF_CELLS);
    let world_min_x = origin_cell_x * NAV_CELL_SIZE;
    let world_min_y = origin_cell_y * NAV_CELL_SIZE;

    for b in boxes {
        let min_gx = clamp_cell(((b.min_x - half_w - world_min_x) / NAV_CELL_SIZE).floor());
        let max_gx = clamp_cell(((b.max_x + half_w - world_min_x) / NAV_CELL_SIZE).floor());
        let min_gy = clamp_cell(((b.min_y - half_h - world_min_y) / NAV_CELL_SIZE).floor());
        let max_gy = clamp_cell(((b.max_y + half_h - world_min_y) / NAV_CELL_SIZE).floor());

        for gy in min_gy..=max_gy {
            for gx in min_gx..=max_gx {
                blocked[cell_index(gx, gy) as usize] = true;
            }
        }
    }

    (origin_cell_x, origin_cell_y)
}

fn reconstruct_path(came_from: &[i32], start_idx: i32, goal_idx: i32, origin: (f64, f64)) -> Vec<Point> {
    let mut path = Vec::new();
    let mut current = goal_idx;
    let mut guard = 0;

    while current != start_idx && current != -1 && guard < NAV_CELL_COUNT {
        let gx = current % NAV_GRID_SIZE;
        let gy = current / NAV_GRID_SIZE;
        path.push(Point {
            x: (origin.0 + f64::from(gx) + 0.5) * NAV_CELL_SIZE,
            y: (origin.1 + f64::from(gy) + 0.5) * NAV_CELL_SIZE,
        });
        current = came_from[current as usize];
        guard += 1;
    }

    path.reverse();
    path
}

/// A* on the grid around the enemy. Public for the tests of the search (`__buildLocalPathForTests`).
pub fn build_local_path(
    nav: &mut NavState,
    enemy: (f64, f64),
    target: (f64, f64),
    half_w: f64,
    half_h: f64,
    boxes: &[ObstacleBox],
) -> Vec<Point> {
    let s = &mut nav.scratch;
    s.ready();
    let origin = build_blocked_grid(&mut s.blocked, enemy, half_w, half_h, boxes);

    let start_gx = clamp_cell((enemy.0 / NAV_CELL_SIZE).floor() - origin.0);
    let start_gy = clamp_cell((enemy.1 / NAV_CELL_SIZE).floor() - origin.1);
    let goal_gx = clamp_cell((target.0 / NAV_CELL_SIZE).floor() - origin.0);
    let goal_gy = clamp_cell((target.1 / NAV_CELL_SIZE).floor() - origin.1);

    let (Some(start_idx), Some(goal_idx)) =
        (find_nearest_open_cell(start_gx, start_gy, &s.blocked), find_nearest_open_cell(goal_gx, goal_gy, &s.blocked))
    else {
        return Vec::new();
    };

    nav.generation += 1;
    let generation = nav.generation;
    s.heap.clear();

    let goal = (goal_idx % NAV_GRID_SIZE, goal_idx / NAV_GRID_SIZE);

    s.g_score[start_idx as usize] = 0.0;
    s.came_from[start_idx as usize] = -1;
    s.seen[start_idx as usize] = generation;
    let h = s.heuristic(start_idx, goal, generation);
    s.push(h, start_idx);

    let mut expansions = 0;
    let mut reached = None;
    let mut best_idx = start_idx;
    let mut best_heuristic = f64::INFINITY;

    while expansions < NAV_MAX_EXPANSIONS {
        let Some(current) = s.pop() else { break };
        // A cell improved after it was queued is there more than once: only the first counts.
        if s.closed[current as usize] == generation {
            continue;
        }
        s.closed[current as usize] = generation;
        expansions += 1;

        if current == goal_idx {
            reached = Some(current);
            break;
        }

        let cx = current % NAV_GRID_SIZE;
        let cy = current / NAV_GRID_SIZE;
        let h_current = s.heuristic(current, goal, generation);
        if h_current < best_heuristic {
            best_heuristic = h_current;
            best_idx = current;
        }

        let current_g = f64::from(s.g_score[current as usize]);

        for (dx, dy, cost) in DIRS {
            let nx = cx + dx;
            let ny = cy + dy;
            if !(0..NAV_GRID_SIZE).contains(&nx) || !(0..NAV_GRID_SIZE).contains(&ny) {
                continue;
            }

            let n_idx = cell_index(nx, ny);
            let n = n_idx as usize;
            if s.blocked[n] || s.closed[n] == generation {
                continue;
            }

            // No corner clipping through diagonal gaps.
            if dx != 0
                && dy != 0
                && (s.blocked[cell_index(cx + dx, cy) as usize] || s.blocked[cell_index(cx, cy + dy) as usize])
            {
                continue;
            }

            let tentative_g = current_g + cost;
            if s.seen[n] == generation && tentative_g >= f64::from(s.g_score[n]) {
                continue;
            }

            s.seen[n] = generation;
            s.came_from[n] = current;
            s.g_score[n] = tentative_g as f32;
            let h = s.heuristic(n_idx, goal, generation);
            s.push(tentative_g + h, n_idx);
        }
    }

    let final_idx = reached.unwrap_or(best_idx);
    if final_idx == start_idx {
        return Vec::new();
    }
    reconstruct_path(&s.came_from, start_idx, final_idx, origin)
}

/// Forgets the paths of enemies that are gone.
pub fn begin_enemy_navigation_frame(nav: &mut NavState, enemies: &[EnemyEntity]) {
    if nav.by_enemy.is_empty() {
        return;
    }
    let alive: HashSet<u32> = enemies.iter().map(|e| e.id).collect();
    nav.by_enemy.retain(|id, _| alive.contains(id));
}

/// (vx, vy)
pub fn compute_path_velocity(
    nav: &mut NavState,
    enemy: &EnemyEntity,
    target_x: f64,
    target_y: f64,
    speed: f64,
    delta: f64,
    prop_hash: &SpatialHash<DestructibleProp>,
) -> (f64, f64) {
    if speed <= 0.01 {
        return (0.0, 0.0);
    }

    let to_target_x = target_x - enemy.x;
    let to_target_y = target_y - enemy.y;
    let dist_to_target = (to_target_x * to_target_x + to_target_y * to_target_y).sqrt();
    if dist_to_target < 0.001 {
        return (0.0, 0.0);
    }

    let half_w = enemy.radius;
    let half_h = enemy.radius;
    let here = (enemy.x, enemy.y);

    let local_query_radius = f64::from(NAV_HALF_CELLS) * NAV_CELL_SIZE + NAV_CELL_SIZE;
    let local_boxes = collect_obstacle_boxes(prop_hash, enemy.x, enemy.y, local_query_radius);

    let direct_vx = (to_target_x / dist_to_target) * speed;
    let direct_vy = (to_target_y / dist_to_target) * speed;

    if local_boxes.is_empty() || has_line_of_sight(here, (target_x, target_y), &local_boxes, half_w, half_h) {
        nav.by_enemy.remove(&enemy.id);
        return avoid_obstacles(enemy.x, enemy.y, enemy.radius, direct_vx, direct_vy, speed, prop_hash);
    }

    let mut nav_target_x = target_x;
    let mut nav_target_y = target_y;
    if dist_to_target > NAV_MAX_TARGET_DISTANCE {
        let inv_dist = 1.0 / dist_to_target;
        nav_target_x = enemy.x + to_target_x * inv_dist * NAV_MAX_TARGET_DISTANCE;
        nav_target_y = enemy.y + to_target_y * inv_dist * NAV_MAX_TARGET_DISTANCE;
    }

    let mut state = nav.by_enemy.remove(&enemy.id).unwrap_or(EnemyNavState {
        path: Vec::new(),
        next_index: 0,
        repath_timer: 0.0,
        target_x: nav_target_x,
        target_y: nav_target_y,
    });
    state.repath_timer -= delta;

    let dx_target = nav_target_x - state.target_x;
    let dy_target = nav_target_y - state.target_y;
    let target_shift = (dx_target * dx_target + dy_target * dy_target).sqrt();

    let mut should_repath = state.path.is_empty()
        || state.next_index >= state.path.len()
        || state.repath_timer <= 0.0
        || target_shift > NAV_TARGET_SHIFT;

    if !should_repath
        && let Some(wp) = state.path.get(state.next_index)
        && !has_line_of_sight(here, (wp.x, wp.y), &local_boxes, half_w, half_h)
    {
        should_repath = true;
    }

    if should_repath {
        state.path = build_local_path(nav, here, (nav_target_x, nav_target_y), half_w, half_h, &local_boxes);
        state.next_index = 0;
        state.repath_timer = NAV_REPATH_INTERVAL;
        state.target_x = nav_target_x;
        state.target_y = nav_target_y;
    }

    while let Some(wp) = state.path.get(state.next_index) {
        let dx = wp.x - enemy.x;
        let dy = wp.y - enemy.y;
        if dx * dx + dy * dy <= NAV_WAYPOINT_REACH * NAV_WAYPOINT_REACH {
            state.next_index += 1;
            continue;
        }
        break;
    }

    let waypoint = state.path.get(state.next_index).copied();
    nav.by_enemy.insert(enemy.id, state);

    let Some(waypoint) = waypoint else {
        return avoid_obstacles(enemy.x, enemy.y, enemy.radius, direct_vx, direct_vy, speed, prop_hash);
    };

    let to_waypoint_x = waypoint.x - enemy.x;
    let to_waypoint_y = waypoint.y - enemy.y;
    let dist_to_waypoint = (to_waypoint_x * to_waypoint_x + to_waypoint_y * to_waypoint_y).sqrt();
    if dist_to_waypoint < 0.001 {
        return (0.0, 0.0);
    }

    let nav_vx = (to_waypoint_x / dist_to_waypoint) * speed;
    let nav_vy = (to_waypoint_y / dist_to_waypoint) * speed;
    avoid_obstacles(enemy.x, enemy.y, enemy.radius, nav_vx, nav_vy, speed, prop_hash)
}
