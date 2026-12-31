//! Customers walk in from the shore (or from their own front doors) to a stall, wait, and walk back.

use std::collections::BTreeSet;

use super::agents::*;
use super::city_cells::{FLAG_CONNECTED, cell_level, cell_zone};
use super::helpers::tile_distance;
use super::ids::{BuildingId, CustomerMode, ItemId, SkinId, ZoneId};
use super::math::{draw, round};
use super::nav::{PathOptions, find_path, nearest_walkable, new_mover};
use super::types::*;

pub const CUSTOMER_EVERY_TICKS: i64 = 200;
pub const CUSTOMER_PATIENCE_TICKS: i64 = 1200;
pub const MIN_GATE_DISTANCE: f64 = 8.0;
const MIN_HOME_DISTANCE: f64 = 3.0;
const RESIDENT_EVERY_MIN: i64 = 100;
const RESIDENT_CAP_BONUS: i64 = 4;
const RESIDENT_HALF_SHARE: f64 = 12.0;
const SPAWN_ATTEMPTS: i64 = 3;
const MAX_ROUTE_COST: f64 = 90.0;
const CUSTOMER_LOOKS: [SkinId; 3] = [SkinId::Citizen, SkinId::Worker, SkinId::Rebel];

/// Customers prefer what is worth cooking.
fn pick_want(w: &mut World) -> ItemId {
    let items: Vec<ItemId> =
        ItemId::ALL.iter().copied().filter(|i| i.def().price >= 5 && !i.def().contraband).collect();
    let total: i64 = items.iter().map(|i| i.def().price).sum();
    let mut roll = draw(&mut w.rng) * total as f64;
    for &i in &items {
        roll -= i.def().price as f64;
        if roll <= 0.0 {
            return i;
        }
    }
    items.last().copied().unwrap_or(ItemId::Wheat)
}

/// A random open tile on the shore.
fn pick_gate(w: &mut World, stall: Tile) -> Option<Tile> {
    let n = w.size;
    let side = (draw(&mut w.rng) * 4.0).floor() as i64;
    let t = 1 + (draw(&mut w.rng) * (n - 2) as f64).floor() as i64;
    let (px, pz) = match side {
        0 => (t, 1),
        1 => (n - 2, t),
        2 => (t, n - 2),
        _ => (1, t),
    };
    let gate = nearest_walkable(w, px as f64, pz as f64, None, 10)?;
    (tile_distance(gate.x as f64, gate.z as f64, stall.x as f64, stall.z as f64) >= MIN_GATE_DISTANCE).then_some(gate)
}

/// The home lots on the road network.
fn home_gates(w: &World) -> Vec<Tile> {
    if w.city.population <= 0 {
        return Vec::new();
    }
    let n = w.size;
    w.city
        .cells
        .iter()
        .enumerate()
        .filter(|&(i, &cell)| {
            cell_zone(cell) == Some(ZoneId::Homes) && cell_level(cell) != 0 && w.city.flags[i] & FLAG_CONNECTED != 0
        })
        .map(|(i, _)| Tile { x: i as i64 % n, z: i as i64 / n })
        .collect()
}

fn pick_home_gate(w: &mut World, homes: &[Tile], stall: Tile) -> Option<Tile> {
    let home = homes[(draw(&mut w.rng) * homes.len() as f64).floor() as usize];
    let gate = nearest_walkable(w, home.x as f64, home.z as f64, None, 2)?;
    (tile_distance(gate.x as f64, gate.z as f64, stall.x as f64, stall.z as f64) >= MIN_HOME_DISTANCE).then_some(gate)
}

/// A bigger town keeps more customers about, and sends them more often.
fn rhythm(w: &World) -> (i64, i64) {
    let pop = w.city.population;
    (RESIDENT_EVERY_MIN.max(CUSTOMER_EVERY_TICKS - pop * 3), RESIDENT_CAP_BONUS.min(pop.div_euclid(8)))
}

/// Send a customer back to their gate. False if there is no way: they are gone.
pub fn send_home(w: &World, n: &mut Npc, ev: &mut Vec<Event>, budget: &mut Budget) -> bool {
    if n.mode != CustomerMode::Leaving {
        ev.push(Event::CustomerLeaving { npc_id: n.id });
    }
    n.mode = CustomerMode::Leaving;
    n.stuck = 0;
    n.mover.path.clear();
    n.mover.leg = 0;
    n.mover.goal_x = None;
    n.mover.goal_z = None;
    let gate = (n.gate_x, n.gate_z);
    if route_to(w, &mut n.mover, gate, &PathOptions::default(), budget)
        || route_to(w, &mut n.mover, gate, &PathOptions { stop_within: 2, ..PathOptions::default() }, budget)
    {
        return true;
    }
    ev.push(Event::CustomerLeft { npc_id: n.id });
    false
}

/// One tick of one customer. False when they are gone.
fn tick_customer(w: &World, n: &mut Npc, ev: &mut Vec<Event>, budget: &mut Budget) -> bool {
    if n.mode != CustomerMode::Leaving {
        if !w.buildings.iter().any(|b| b.id == n.stall_id && b.kind == BuildingId::Stall) {
            return send_home(w, n, ev, budget);
        }
        if n.mode == CustomerMode::Waiting {
            n.patience -= 1;
            if n.patience <= 0 {
                return send_home(w, n, ev, budget);
            }
        }
    }
    let status = walk(w, &mut n.mover, &mut n.stuck, budget);
    let stuck_for_good = status == Walk::Yield && n.stuck >= STUCK_GIVE_UP_TICKS;
    if n.mode == CustomerMode::Leaving {
        if status.arrived() || status.blocked() || stuck_for_good {
            ev.push(Event::CustomerLeft { npc_id: n.id });
            return false;
        }
        return true;
    }
    if n.mode == CustomerMode::Arriving {
        if status.arrived() {
            n.mode = CustomerMode::Waiting;
            n.service_x = round(n.mover.x) as i64;
            n.service_z = round(n.mover.z) as i64;
            if let Some(stall) = w.buildings.iter().find(|b| b.id == n.stall_id) {
                face_toward(&mut n.mover, stall.x as f64, stall.z as f64);
            }
        } else if status.blocked() || stuck_for_good {
            return send_home(w, n, ev, budget);
        }
    }
    true
}

pub fn tick_customers(w: &mut World, ev: &mut Vec<Event>, budget: &mut Budget) {
    let mut gone = BTreeSet::new();
    for at in 0..w.npcs.len() {
        let mut n = w.npcs.remove(at);
        if !tick_customer(w, &mut n, ev, budget) {
            gone.insert(n.id);
        }
        w.npcs.insert(at, n);
    }
    if !gone.is_empty() {
        w.npcs.retain(|n| !gone.contains(&n.id));
    }

    let (every, bonus) = rhythm(w);
    if w.tick % every != 0 {
        return;
    }
    let stalls: Vec<(i64, Tile)> =
        w.buildings.iter().filter(|b| b.kind == BuildingId::Stall).map(|b| (b.id, Tile { x: b.x, z: b.z })).collect();
    let active = w.npcs.iter().filter(|n| n.mode != CustomerMode::Leaving).count() as i64;
    if stalls.is_empty() || active >= (1 + stalls.len() as i64 * 2).min(4) + bonus {
        return;
    }
    let (stall_id, stall) = stalls[(draw(&mut w.rng) * stalls.len() as f64).floor() as usize];
    let homes = home_gates(w);
    let resident = !homes.is_empty()
        && draw(&mut w.rng) < w.city.population as f64 / (w.city.population as f64 + RESIDENT_HALF_SHARE);
    let mut attempt = 0;
    while attempt < SPAWN_ATTEMPTS && budget.searches > 0 {
        attempt += 1;
        let gate = if resident { pick_home_gate(w, &homes, stall) } else { pick_gate(w, stall) };
        let Some(gate) = gate else { continue };
        budget.searches -= 1;
        let set = static_blockers(w, false);
        let size = w.size;
        let blocked = |x: i64, z: i64| set.contains(&(z * size + x));
        let opts = PathOptions { stop_within: 1, blocked: Some(&blocked), ..PathOptions::default() };
        let Some(route) = find_path(w, (gate.x, gate.z), (stall.x, stall.z), &opts) else { continue };
        let Some(&end) = route.steps.last() else { continue };
        if route.cost > MAX_ROUTE_COST {
            continue;
        }
        let id = w.next_id;
        w.next_id += 1;
        let want = pick_want(w);
        let qty = 1 + (draw(&mut w.rng) * 3.0).floor() as i64;
        let look = CUSTOMER_LOOKS[(draw(&mut w.rng) * CUSTOMER_LOOKS.len() as f64).floor() as usize];
        let mut npc = Npc {
            mover: new_mover(gate.x as f64, gate.z as f64),
            id,
            kind: kit::data::Text("customer"),
            want,
            qty,
            patience: CUSTOMER_PATIENCE_TICKS,
            look,
            mode: CustomerMode::Arriving,
            stall_id,
            service_x: end.x,
            service_z: end.z,
            gate_x: gate.x,
            gate_z: gate.z,
            stuck: 0,
        };
        assign_route(&mut npc.mover, (gate.x, gate.z), route, (stall.x, stall.z), 1);
        face_toward(&mut npc.mover, end.x as f64, end.z as f64);
        ev.push(Event::CustomerArrived { npc: Box::new(npc.clone()) });
        w.npcs.push(npc);
        return;
    }
}
