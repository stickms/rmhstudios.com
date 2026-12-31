//! Farmhands live at a cottage and keep its fields.

use kit::data::Text;

use super::agents::*;
use super::helpers::{crop_ripe, tile_distance};
use super::ids::{BuildingId, TaskKind, WorkerState};
use super::math::round;
use super::nav::{PathOptions, PathResult, find_path, new_mover, octile};
use super::types::*;

pub const WORK_RADIUS: f64 = 5.0;
pub const WORK_INTERVAL_TICKS: i64 = 100;
pub const WORK_TICKS: i64 = 20;
const AVOID_TICKS: i64 = 600;
const MAX_JOB_SEARCHES: i64 = 5;
const JOB_SEARCH_EXPANSIONS: usize = 1500;

/// A freshly hired farmhand, at the cottage door.
pub fn new_farmhand(id: i64, owner: &str, home: Tile, door: Tile, tick: i64, wage_every: i64) -> Worker {
    Worker {
        mover: new_mover(door.x as f64, door.z as f64),
        id,
        owner_id: owner.to_owned(),
        role: Text("farmer"),
        home_x: home.x,
        home_z: home.z,
        last_crop: None,
        next_act_tick: tick + 40,
        next_wage_tick: tick + wage_every,
        state: WorkerState::Home,
        task: None,
        work_left: 0,
        stuck: 0,
        avoid: Vec::new(),
    }
}

fn crop_at(w: &World, x: i64, z: i64) -> Option<&Crop> {
    w.crops.iter().find(|c| c.x == x && c.z == z)
}

fn money(w: &World, owner: &str) -> i64 {
    w.players.get(owner).map_or(0, |p| p.money)
}

fn distance(k: &Worker, x: i64, z: i64) -> f64 {
    tile_distance(k.mover.x, k.mover.z, x as f64, z as f64)
}

fn task_still_valid(w: &World, k: &Worker, t: Task) -> bool {
    if distance(k, t.x, t.z) > 1.0 {
        return false;
    }
    if t.kind == TaskKind::Harvest {
        return crop_at(w, t.x, t.z).is_some_and(|c| crop_ripe(w.tick, c));
    }
    let Some(last) = k.last_crop else { return false };
    w.buildings.iter().any(|b| b.kind == BuildingId::Plot && b.x == t.x && b.z == t.z)
        && crop_at(w, t.x, t.z).is_none()
        && money(w, &k.owner_id) >= last.def().seed_price
}

fn avoid_spot(tick: i64, k: &mut Worker, x: i64, z: i64) {
    if k.avoid.iter().any(|a| a.x == x && a.z == z) {
        return;
    }
    k.avoid.push(Avoid { x, z, until: tick + AVOID_TICKS });
    if k.avoid.len() > 12 {
        k.avoid.remove(0);
    }
}

/// The cheapest reachable of `spots`, nearest first by the crow's flight.
#[allow(clippy::explicit_counter_loop)]
fn nearest_by_route(w: &World, k: &mut Worker, spots: &[Tile], budget: &mut Budget) -> Option<(Tile, PathResult)> {
    let here = (round(k.mover.x) as i64, round(k.mover.z) as i64);
    let set = static_blockers(w, false);
    let size = w.size;
    let blocked = |x: i64, z: i64| set.contains(&(z * size + x));
    let mut ordered: Vec<(f64, Tile)> = spots.iter().map(|s| (octile(s.x - here.0, s.z - here.1), *s)).collect();
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.z.cmp(&b.1.z)).then(a.1.x.cmp(&b.1.x)));
    let mut best: Option<(Tile, PathResult)> = None;
    let mut searches = 0;
    for (d, s) in ordered {
        if best.as_ref().is_some_and(|(_, route)| d >= route.cost) || searches >= MAX_JOB_SEARCHES {
            break;
        }
        if budget.searches <= 0 {
            break;
        }
        searches += 1;
        budget.searches -= 1;
        let opts = PathOptions { stop_within: 1, blocked: Some(&blocked), max_expansions: JOB_SEARCH_EXPANSIONS };
        let Some(route) = find_path(w, here, (s.x, s.z), &opts) else {
            avoid_spot(w.tick, k, s.x, s.z);
            continue;
        };
        if best.as_ref().is_none_or(|(_, had)| route.cost < had.cost) {
            best = Some((s, route));
        }
    }
    best
}

fn start_working(k: &mut Worker, task: Task) {
    k.state = WorkerState::Working;
    k.work_left = WORK_TICKS;
    k.mover.path.clear();
    k.mover.leg = 0;
    k.mover.goal_x = None;
    k.mover.goal_z = None;
    k.stuck = 0;
    face_toward(&mut k.mover, task.x as f64, task.z as f64);
}

fn go_home(w: &World, k: &mut Worker, budget: &mut Budget) {
    k.task = None;
    if distance(k, k.home_x, k.home_z) <= 1.0 && k.mover.path.is_empty() {
        k.state = WorkerState::Home;
        return;
    }
    if budget.searches > 0 {
        let set = static_blockers(w, false);
        let blocked = |x: i64, z: i64| set.contains(&(z * w.size + x));
        let opts = PathOptions { stop_within: 1, blocked: Some(&blocked), ..PathOptions::default() };
        if route_to(w, &mut k.mover, (k.home_x, k.home_z), &opts, budget) {
            k.state = WorkerState::ToHome;
            return;
        }
    }
    // No way home right now: stand and try again later.
    k.mover.path.clear();
    k.mover.leg = 0;
    k.mover.goal_x = None;
    k.mover.goal_z = None;
    k.state = WorkerState::Home;
}

/// Look for work and set off for it. True if a job was taken.
fn seek_work(w: &World, k: &mut Worker, budget: &mut Budget) -> bool {
    if budget.searches <= 0 {
        return false;
    }
    let tick = w.tick;
    k.avoid.retain(|a| a.until > tick);
    let free = |k: &Worker, kind: TaskKind, x: i64, z: i64| {
        tile_distance(x as f64, z as f64, k.home_x as f64, k.home_z as f64) <= WORK_RADIUS
            && !k.avoid.iter().any(|a| a.x == x && a.z == z)
            && !w.workers.iter().any(|o| o.task == Some(Task { kind, x, z }))
    };

    let mut kind = TaskKind::Harvest;
    let ripe: Vec<Tile> = w
        .crops
        .iter()
        .filter(|c| crop_ripe(tick, c) && free(k, TaskKind::Harvest, c.x, c.z))
        .map(|c| Tile { x: c.x, z: c.z })
        .collect();
    let mut found = nearest_by_route(w, k, &ripe, budget);
    if found.is_none() && k.last_crop.is_some_and(|last| money(w, &k.owner_id) >= last.def().seed_price) {
        kind = TaskKind::Plant;
        let plots: Vec<Tile> = w
            .buildings
            .iter()
            .filter(|b| {
                b.kind == BuildingId::Plot && crop_at(w, b.x, b.z).is_none() && free(k, TaskKind::Plant, b.x, b.z)
            })
            .map(|b| Tile { x: b.x, z: b.z })
            .collect();
        found = nearest_by_route(w, k, &plots, budget);
    }
    let Some((spot, route)) = found else {
        k.next_act_tick = if budget.searches <= 0 { tick + 1 } else { tick + WORK_INTERVAL_TICKS };
        if k.state != WorkerState::ToHome {
            go_home(w, k, budget);
        }
        return false;
    };
    let task = Task { kind, x: spot.x, z: spot.z };
    k.task = Some(task);
    let here = (round(k.mover.x) as i64, round(k.mover.z) as i64);
    let steps = route.steps.len();
    assign_route(&mut k.mover, here, route, (spot.x, spot.z), 1);
    if steps == 0 {
        start_working(k, task);
    } else {
        k.state = WorkerState::ToWork;
    }
    true
}

fn finish_job(w: &mut World, k: &mut Worker, budget: &mut Budget) {
    let t = k.task.take();
    if let Some(t) = t
        && task_still_valid(w, k, t)
    {
        if t.kind == TaskKind::Harvest {
            if let Some(c) = crop_at(w, t.x, t.z).copied() {
                let def = c.kind.def();
                if let Some(owner) = w.players.get_mut(&k.owner_id) {
                    *owner.inventory.entry(def.yields()).or_insert(0) += def.yield_qty;
                }
                w.crops.retain(|o| o.id != c.id);
                k.last_crop = Some(c.kind);
            }
        } else if let Some(last) = k.last_crop {
            if let Some(owner) = w.players.get_mut(&k.owner_id) {
                owner.money -= last.def().seed_price;
            }
            let id = w.next_id;
            w.next_id += 1;
            w.crops.push(Crop { id, kind: last, x: t.x, z: t.z, planted_tick: w.tick });
        }
    }
    k.state = WorkerState::Home;
    k.next_act_tick = w.tick;
    seek_work(w, k, budget);
}

fn give_up(k: &mut Worker) {
    k.mover.path.clear();
    k.mover.leg = 0;
    k.stuck = 0;
    k.state = WorkerState::Home;
}

/// One tick of one farmhand. `w` holds everyone else; wages are the caller's business.
pub fn tick_farmhand(w: &mut World, k: &mut Worker, budget: &mut Budget) {
    match k.state {
        WorkerState::Home => {
            if !k.mover.path.is_empty() {
                k.state = WorkerState::ToHome;
            } else if w.tick >= k.next_act_tick {
                seek_work(w, k, budget);
            }
        }
        WorkerState::ToWork => {
            let status = walk(w, &mut k.mover, &mut k.stuck, budget);
            let Some(task) = k.task else { return go_home(w, k, budget) };
            if status.arrived() {
                if task_still_valid(w, k, task) {
                    start_working(k, task);
                } else {
                    // Someone beat them to it.
                    k.task = None;
                    k.state = WorkerState::Home;
                    k.next_act_tick = w.tick;
                    seek_work(w, k, budget);
                }
            } else if status.blocked() || (status == Walk::Yield && k.stuck >= STUCK_GIVE_UP_TICKS) {
                avoid_spot(w.tick, k, task.x, task.z);
                give_up(k);
                k.next_act_tick = w.tick + 1;
                k.task = None;
            }
        }
        WorkerState::Working => {
            k.work_left -= 1;
            if k.work_left <= 0 {
                finish_job(w, k, budget);
            }
        }
        WorkerState::ToHome => {
            if k.mover.leg == 0 && w.tick >= k.next_act_tick && seek_work(w, k, budget) {
                return;
            }
            let status = walk(w, &mut k.mover, &mut k.stuck, budget);
            if status.arrived() {
                k.state = WorkerState::Home;
                k.stuck = 0;
                face_toward(&mut k.mover, k.home_x as f64, k.home_z as f64);
            } else if status.blocked() || (status == Walk::Yield && k.stuck >= STUCK_GIVE_UP_TICKS) {
                give_up(k);
                k.mover.goal_x = None;
                k.mover.goal_z = None;
                k.next_act_tick = w.tick + WORK_INTERVAL_TICKS;
            }
        }
    }
}
