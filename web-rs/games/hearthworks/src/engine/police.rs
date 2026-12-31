//! The police (`world/police.ts`): they come ashore, hunt, shoot or arrest, and lose interest.

use kit::data::Text;

use super::ballistics::{Target, resolve_shot, sight_line};
use super::crime::{WANTED_HEAT, arrest, damage_player, fighting_back, is_downed, tick_players};
use super::ids::{OfficerKind, OfficerMode, TerrainKind};
use super::math::{atan2, draw, round};
use super::nav::{PathOptions, move_between, new_mover, start_path, step_mover, stop, tile_blocked};
use super::types::*;

pub const MAX_OFFICERS: usize = 4;
pub const COMBINE_HEAT: i64 = 75;
pub const CALM_HEAT: i64 = 15;
pub const LOSE_DISTANCE: f64 = 12.0;
const SPAWN_LOOK_TICKS: i64 = 20;
const GATE_MIN_DISTANCE: i64 = 18;
const GATE_ATTEMPTS: i64 = 5;
const FAR_GATE_SHARE: f64 = 0.25;
const SPAWN_BURST: i64 = 1;
const PLANS_PER_TICK: i64 = 1;
const PLAN_EXPANSIONS: usize = 3500;
const REPLAN_TICKS: i64 = 10;
const REPLAN_DISTANCE: i64 = 2;
const PACE: i64 = 2;
pub const ARREST_TICKS: i64 = 15;
pub const ARREST_REACH: f64 = 1.5;
const FORM_UP_TICKS: i64 = 40;
const MAX_PLAN_FAILS: i64 = 12;
const LEAVE_PLAN_FAILS: i64 = 4;
const LEAVE_TIMEOUT_TICKS: i64 = 1200;
const FIRE_RANGE: f64 = 0.95;
const STAND_OFF: f64 = 0.55;

pub fn response_ticks(heat: i64) -> i64 {
    if heat >= 80 {
        100
    } else if heat >= 60 {
        120
    } else {
        160
    }
}

pub fn wanted_officers(heat: i64) -> i64 {
    [WANTED_HEAT, 60, 80, 95].iter().filter(|&&step| heat >= step).count() as i64
}

fn dist2(ax: f64, az: f64, bx: f64, bz: f64) -> f64 {
    (ax - bx) * (ax - bx) + (az - bz) * (az - bz)
}

const STEPS8: [(i64, i64); 12] =
    [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1), (0, -2), (2, 0), (0, 2), (-2, 0)];

/// Every tile from which the target can be walked to.
fn reaches_target(w: &World, tx: i64, tz: i64) -> Vec<bool> {
    let n = w.size;
    let mut seen = vec![false; (n * n) as usize];
    let start = tz.max(0).min(n - 1) * n + tx.max(0).min(n - 1);
    seen[start as usize] = true;
    let mut queue = vec![start];
    let mut head = 0;
    while head < queue.len() {
        let i = queue[head];
        head += 1;
        let (x, z) = (i % n, i / n);
        for (dx, dz) in STEPS8 {
            let (nx, nz) = (x + dx, z + dz);
            if nx < 0 || nz < 0 || nx >= n || nz >= n || seen[(nz * n + nx) as usize] {
                continue;
            }
            if move_between(w, nx, nz, x, z, None).is_none() {
                continue;
            }
            seen[(nz * n + nx) as usize] = true;
            queue.push(nz * n + nx);
        }
    }
    seen
}

/// Shore tiles far from the target: the farthest quarter of those that lead to it.
fn gate_candidates(w: &World, tx: i64, tz: i64) -> Vec<i64> {
    let n = w.size;
    let reach = reaches_target(w, tx, tz);
    let min_d = GATE_MIN_DISTANCE.min((n as f64 * 0.4).floor() as i64);
    let mut out: Vec<(i64, i64)> = Vec::new();
    for z in 0..n {
        for x in 0..n {
            let d = (x - tx).abs().max((z - tz).abs());
            if d < min_d || !reach[(z * n + x) as usize] || tile_blocked(w, x, z) {
                continue;
            }
            let mut shore = x == 0 || z == 0 || x == n - 1 || z == n - 1;
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx >= 0 && nz >= 0 && nx < n && nz < n && w.terrain[(nz * n + nx) as usize] == TerrainKind::Water
                    {
                        shore = true;
                    }
                }
            }
            if shore {
                out.push((z * n + x, d));
            }
        }
    }
    if out.is_empty() {
        return Vec::new();
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let keep = ((out.len() as f64 * FAR_GATE_SHARE).ceil() as usize).max(1);
    out.iter().take(keep).map(|c| c.0).collect()
}

/// Put an officer ashore at a gate, only if they can walk from there to the target.
pub fn place_officer(w: &mut World, kind: OfficerKind, gx: i64, gz: i64, target: &str, ev: &mut Vec<Event>) -> bool {
    let Some(p) = w.players.get(target) else { return false };
    let to = (p.x, p.z);
    let mut mover = new_mover(gx as f64, gz as f64);
    let opts = PathOptions { stop_within: 1, max_expansions: PLAN_EXPANSIONS, blocked: None };
    if !start_path(w, &mut mover, to, &opts) {
        return false;
    }
    let def = kind.def();
    let id = w.next_id;
    w.next_id += 1;
    let aim = mover.yaw;
    let officer = Officer {
        id,
        kind,
        hp: def.hp,
        weapon: def.gun(),
        mover,
        target: Some(target.to_owned()),
        mode: OfficerMode::Hunt,
        gate_x: gx,
        gate_z: gz,
        mag: def.gun().def().magazine,
        ready_at: w.tick + FORM_UP_TICKS,
        reload_done_at: 0,
        next_plan_tick: w.tick + REPLAN_TICKS,
        plan_fails: 0,
        arrest_at: 0,
        leave_since: 0,
        fired_tick: -1,
        aim,
    };
    ev.push(Event::OfficerSpawned { officer: Box::new(officer.clone()) });
    w.officers.push(officer);
    true
}

fn spawn_officer(w: &mut World, target: &str, ev: &mut Vec<Event>) -> bool {
    let Some(p) = w.players.get(target) else { return false };
    let (tx, tz, heat) = (round(p.x) as i64, round(p.z) as i64, p.heat);
    let candidates = gate_candidates(w, tx, tz);
    if candidates.is_empty() {
        return false;
    }
    let reinforcing = w.officers.iter().any(|o| o.mode == OfficerMode::Hunt && o.target.as_deref() == Some(target));
    let kind = if reinforcing && heat >= COMBINE_HEAT { OfficerKind::CombineSoldier } else { OfficerKind::Metrocop };
    for _ in 0..GATE_ATTEMPTS {
        let idx = candidates[(draw(&mut w.rng) * candidates.len() as f64).floor() as usize];
        let (gx, gz) = (idx % w.size, idx / w.size);
        if w.officers.iter().any(|o| round(o.mover.x) == gx as f64 && round(o.mover.z) == gz as f64) {
            continue;
        }
        if place_officer(w, kind, gx, gz, target, ev) {
            return true;
        }
    }
    false
}

fn try_spawn(w: &mut World, ev: &mut Vec<Event>) {
    let mut landed = 0;
    let ids: Vec<String> = w.players.keys().cloned().collect();
    for id in ids {
        let Some(p) = w.players.get(&id) else { continue };
        if is_downed(w.tick, p) || w.tick % response_ticks(p.heat) != 0 {
            continue;
        }
        let wanted = wanted_officers(p.heat);
        let have = w
            .officers
            .iter()
            .filter(|o| o.mode == OfficerMode::Hunt && o.target.as_deref() == Some(id.as_str()))
            .count() as i64;
        for _ in have..wanted {
            if w.officers.len() >= MAX_OFFICERS || landed >= SPAWN_BURST {
                return;
            }
            if !spawn_officer(w, &id, ev) {
                break;
            }
            landed += 1;
        }
    }
}

fn pick_target(w: &World, x: f64, z: f64) -> Option<String> {
    let mut best = None;
    let mut best_d = f64::INFINITY;
    for (id, p) in &w.players {
        if is_downed(w.tick, p) || p.heat < CALM_HEAT {
            continue;
        }
        let d = dist2(x, z, p.x, p.z);
        if d < best_d {
            best = Some(id.clone());
            best_d = d;
        }
    }
    best
}

/// Finish the step in progress, then stand still.
fn settle(m: &mut Mover) {
    if m.path.is_empty() {
        return;
    }
    if m.leg == 0 {
        stop(m);
    } else {
        m.path.truncate(1);
    }
}

/// Walk toward a goal, planning the route again now and then, only ever between tiles. `w` holds the other officers.
fn travel(w: &World, o: &mut Officer, goal: (f64, f64), stop_within: i64, plans: &mut i64) {
    let others: Vec<(f64, f64)> = w.officers.iter().map(|q| (round(q.mover.x), round(q.mover.z))).collect();
    let blocked = |x: i64, z: i64| others.iter().any(|&(ox, oz)| ox == x as f64 && oz == z as f64);
    let (gx, gz) = (round(goal.0) as i64, round(goal.1) as i64);
    let m = &mut o.mover;
    let stale = match (m.goal_x, m.goal_z) {
        (Some(x), Some(z)) => (x - gx).abs().max((z - gz).abs()) >= REPLAN_DISTANCE,
        _ => true,
    };
    if m.leg == 0 && (m.path.is_empty() || stale) && w.tick >= o.next_plan_tick && *plans < PLANS_PER_TICK {
        *plans += 1;
        o.next_plan_tick = w.tick + REPLAN_TICKS;
        let opts = PathOptions { stop_within, max_expansions: PLAN_EXPANSIONS, blocked: Some(&blocked) };
        o.plan_fails = if start_path(w, m, goal, &opts) { 0 } else { o.plan_fails + 1 };
    }
    for _ in 0..PACE {
        step_mover(w, m, Some(&blocked));
    }
}

fn begin_leaving(tick: i64, o: &mut Officer) {
    o.mode = OfficerMode::Leave;
    o.leave_since = tick;
    o.arrest_at = 0;
}

/// One tick of the officer at `at`, who is out of the list while they act.
fn step_officer(w: &mut World, at: usize, plans: &mut i64, ev: &mut Vec<Event>) {
    let mut o = w.officers.remove(at);
    let def = o.kind.def();
    let weapon = o.weapon;
    let gun = weapon.def();

    if o.reload_done_at > 0 && w.tick >= o.reload_done_at {
        o.mag = gun.magazine;
        o.reload_done_at = 0;
    }
    if o.reload_done_at == 0 && o.mag <= 0 {
        o.reload_done_at = w.tick + gun.reload_ticks;
    }

    let left = |w: &mut World, id: i64, ev: &mut Vec<Event>| {
        w.officers.retain(|q| q.id != id);
        ev.push(Event::OfficerLeft { officer_id: id });
    };
    if o.mode == OfficerMode::Leave {
        if w.tick - o.leave_since >= LEAVE_TIMEOUT_TICKS
            || (round(o.mover.x) - o.gate_x as f64).abs().max((round(o.mover.z) - o.gate_z as f64).abs()) <= 1.0
        {
            return left(w, o.id, ev);
        }
        let gate = (o.gate_x as f64, o.gate_z as f64);
        travel(w, &mut o, gate, 1, plans);
        // A drop cannot be climbed back: one with no way home radios for a pickup.
        if o.plan_fails >= LEAVE_PLAN_FAILS {
            return left(w, o.id, ev);
        }
        w.officers.insert(at, o);
        return;
    }

    let tick = w.tick;
    let mut target = o.target.clone().filter(|id| w.players.get(id).is_some_and(|p| !is_downed(tick, p)));
    if target.is_none() {
        target = pick_target(w, o.mover.x, o.mover.z);
        o.target.clone_from(&target);
    }
    let Some((target, p)) = target.and_then(|id| w.players.get(&id).map(|p| (id, p))) else {
        begin_leaving(tick, &mut o);
        w.officers.insert(at, o);
        return;
    };
    let (px, pz, heat) = (p.x, p.z, p.heat);
    let fighting = fighting_back(tick, p);
    let d2 = dist2(o.mover.x, o.mover.z, px, pz);
    if (heat < CALM_HEAT && d2 > LOSE_DISTANCE * LOSE_DISTANCE) || o.plan_fails >= MAX_PLAN_FAILS {
        begin_leaving(tick, &mut o);
        w.officers.insert(at, o);
        return;
    }

    let d = d2.sqrt();
    let los = sight_line(w, o.mover.x, o.mover.z, px, pz).clear;
    let pref = f64::max(2.5, gun.range * STAND_OFF);

    if fighting {
        // A firefight: hold at a stand-off distance with the target in sight, else close in.
        o.arrest_at = 0;
        let hold = los && d <= pref;
        if hold {
            settle(&mut o.mover);
        } else {
            let within = if los { (pref.floor() as i64).max(1) } else { 1 };
            travel(w, &mut o, (px, pz), within, plans);
        }
        let mut fired = false;
        let mut hits = Vec::new();
        if los && d <= gun.range * FIRE_RANGE && tick >= o.ready_at && o.reload_done_at == 0 && o.mag > 0 {
            fired = true;
            o.mag -= 1;
            o.ready_at = tick + round(gun.fire_ticks as f64 * def.fire_mul) as i64;
            o.fired_tick = tick;
            // A bullet meant for the wanted player never finds someone innocent in the line.
            let targets: Vec<Target<String>> = w
                .players
                .values()
                .filter(|q| !is_downed(tick, q) && (q.id == target || q.heat >= CALM_HEAT))
                .map(|q| Target { id: q.id.clone(), x: q.x, z: q.z })
                .collect();
            let from = (o.mover.x, o.mover.z);
            let r = resolve_shot(w, from, (px, pz), weapon, def.damage_mul, def.spread_mul, &targets);
            ev.push(Event::Shot {
                by: ShotBy { kind: Text("officer"), id: Shooter::Officer(o.id) },
                fx: from.0,
                fz: from.1,
                tx: r.end_x,
                tz: r.end_z,
                hit: !r.hits.is_empty(),
            });
            hits = r.hits;
        }
        o.aim = if hold || fired { atan2(px - o.mover.x, pz - o.mover.z) } else { o.mover.yaw };
        // Back in the list first: whoever downs their target stands down with the rest.
        let id = o.id;
        w.officers.insert(at, o);
        for (hit, damage) in hits {
            damage_player(w, &hit, damage, id, ev);
        }
        return;
    }

    // Not fighting back: close in and cuff them.
    let near = d <= ARREST_REACH;
    if near {
        settle(&mut o.mover);
    } else {
        travel(w, &mut o, (px, pz), 1, plans);
    }
    if !near {
        o.arrest_at = 0;
    } else if o.arrest_at == 0 {
        o.arrest_at = tick + ARREST_TICKS;
    } else if tick >= o.arrest_at {
        let id = o.id;
        w.officers.insert(at, o);
        arrest(w, &target, id, ev);
        return;
    }
    o.aim = if near { atan2(px - o.mover.x, pz - o.mover.z) } else { o.mover.yaw };
    w.officers.insert(at, o);
}

/// Everything the law does in one tick, after the players' own upkeep.
pub fn tick_crime(w: &mut World, ev: &mut Vec<Event>) {
    if w.tick % SPAWN_LOOK_TICKS == 0 {
        try_spawn(w, ev);
    }
    tick_players(w, ev);
    let mut plans = 0;
    let ids: Vec<i64> = w.officers.iter().map(|o| o.id).collect();
    for id in ids {
        if let Some(at) = w.officers.iter().position(|o| o.id == id) {
            step_officer(w, at, &mut plans, ev);
        }
    }
}
