//! Foraging, serving customers, collecting from machines, hiring (`world/actions.ts`).

use kit::data::Text;

use super::agents::{door_tile, new_budget, static_blockers};
use super::city_cells::{cell_at, cell_level, cell_zone};
use super::customers::send_home;
use super::farmhands::new_farmhand;
use super::helpers::{building_at, index, spot, tile_distance};
use super::ids::*;
use super::math::draw;
use super::types::*;

pub const REACH: f64 = 2.0;
pub const SERVE_REACH: f64 = 3.0;
pub const FORAGE_COOLDOWN_TICKS: i64 = 600;
pub const CUSTOMER_PREMIUM: f64 = 1.5;
pub const FOOT_TRAFFIC_BONUS: f64 = 0.05;
pub const FOOT_TRAFFIC_MAX: f64 = 0.3;
pub const HOME_LOT_HIRE_LEVEL: i64 = 2;
pub const HIRE_COST: i64 = 100;
pub const WORKERS_PER_COTTAGE: usize = 2;
pub const WAGE: i64 = 6;
pub const WAGE_INTERVAL_TICKS: i64 = 1200;

pub fn customer_premium(w: &World) -> f64 {
    CUSTOMER_PREMIUM + f64::min(FOOT_TRAFFIC_MAX, w.city.stats.markets as f64 * FOOT_TRAFFIC_BONUS)
}

fn give(p: &mut Player, item: ItemId, qty: i64) {
    *p.inventory.entry(item).or_insert(0) += qty;
}

pub fn forage(w: &mut World, id: &str, x: f64, z: f64, ev: &mut Vec<Event>) -> Refused {
    let Some(t) = spot(w, x, z) else { return Some("out-of-bounds") };
    let i = index(w, t.x, t.z);
    if w.terrain[i] != TerrainKind::Forest {
        return Some("nothing-there");
    }
    let p = w.players.get_mut(id)?;
    if tile_distance(p.x, p.z, x, z) > REACH {
        return Some("too-far");
    }
    let key = i.to_string();
    if w.foraged.get(&key).copied().unwrap_or(0) > w.tick {
        return Some("depleted");
    }
    let roll = draw(&mut w.rng);
    let item = if roll < 0.5 {
        ItemId::Berries
    } else if roll < 0.8 {
        ItemId::Herbs
    } else {
        ItemId::Mushroom
    };
    let qty = 1 + (draw(&mut w.rng) * 2.0).floor() as i64;
    give(p, item, qty);
    w.foraged.insert(key, w.tick + FORAGE_COOLDOWN_TICKS);
    ev.push(Event::Foraged { player_id: id.to_owned(), item, qty });
    None
}

pub fn serve(w: &mut World, id: &str, npc_id: i64, ev: &mut Vec<Event>) -> Refused {
    let Some(at) = w.npcs.iter().position(|n| n.id == npc_id) else { return Some("no-such-npc") };
    let npc = &w.npcs[at];
    if npc.mode == CustomerMode::Leaving {
        return Some("no-such-npc");
    }
    let premium = customer_premium(w);
    let p = w.players.get_mut(id)?;
    if tile_distance(p.x, p.z, npc.mover.x, npc.mover.z) > SERVE_REACH {
        return Some("too-far");
    }
    let (want, qty) = (npc.want, npc.qty);
    let had = p.inventory.get(&want).copied().unwrap_or(0);
    if had < qty {
        return Some("missing-ingredients");
    }
    p.inventory.insert(want, had - qty);
    let earned = ((want.def().price * qty) as f64 * premium).floor() as i64;
    p.money += earned;
    ev.push(Event::Served { player_id: id.to_owned(), npc_id, item: want, qty, earned });
    // Happy, they walk back the way they came; if they cannot, they are simply gone.
    let mut npc = w.npcs.remove(at);
    let went = send_home(w, &mut npc, ev, &mut new_budget());
    if went {
        w.npcs.insert(at, npc);
    } else {
        w.npcs.retain(|n| n.id != npc_id);
    }
    None
}

pub fn collect(w: &mut World, id: &str, x: f64, z: f64, ev: &mut Vec<Event>) -> Refused {
    let Some(t) = spot(w, x, z) else { return Some("out-of-bounds") };
    let Some(at) = building_at(w, t.x, t.z).filter(|&at| w.buildings[at].kind == BuildingId::Harvester) else {
        return Some("nothing-there");
    };
    let p = w.players.get_mut(id)?;
    let b = &mut w.buildings[at];
    if tile_distance(p.x, p.z, b.x as f64, b.z as f64) > SERVE_REACH {
        return Some("too-far");
    }
    let items = b.storage.clone().unwrap_or_default();
    if items.values().all(|&n| n == 0) {
        return Some("depleted");
    }
    for (&item, &n) in &items {
        if n != 0 {
            give(p, item, n);
        }
    }
    b.storage = Some(Items::new());
    ev.push(Event::Collected { player_id: id.to_owned(), items });
    None
}

pub fn hire(w: &mut World, id: &str, x: f64, z: f64, ev: &mut Vec<Event>) -> Refused {
    let Some(home) = spot(w, x, z) else { return Some("out-of-bounds") };
    // Hired people live in a cottage, or in a grown home lot.
    let cottage = building_at(w, home.x, home.z).is_some_and(|at| w.buildings[at].kind == BuildingId::Cottage);
    let cell = cell_at(w, home.x, home.z);
    let lot = cell_zone(cell) == Some(ZoneId::Homes) && cell_level(cell) >= HOME_LOT_HIRE_LEVEL;
    if !cottage && !lot {
        return Some("no-cottage");
    }
    if w.workers.iter().filter(|k| k.home_x == home.x && k.home_z == home.z).count() >= WORKERS_PER_COTTAGE {
        return Some("too-many-workers");
    }
    if w.players.get(id)?.money < HIRE_COST {
        return Some("cannot-afford");
    }
    let set = static_blockers(w, false);
    let size = w.size;
    let blocked = |x: i64, z: i64| set.contains(&(z * size + x));
    let Some(door) = door_tile(w, home.x, home.z, Some(&blocked)) else { return Some("occupied") };
    w.players.get_mut(id)?.money -= HIRE_COST;
    let number = w.next_id;
    w.next_id += 1;
    let worker = new_farmhand(number, id, home, door, w.tick, WAGE_INTERVAL_TICKS);
    ev.push(Event::Hired { worker: Box::new(worker.clone()) });
    w.workers.push(worker);
    None
}

pub fn fire(w: &mut World, id: &str, worker: i64, ev: &mut Vec<Event>) -> Refused {
    // The TypeScript looks at the first of that number only.
    if w.workers.iter().find(|k| k.id == worker).is_none_or(|k| k.owner_id != id) {
        return Some("nothing-there");
    }
    w.workers.retain(|x| x.id != worker);
    ev.push(Event::WorkerQuit { worker_id: worker, reason: Text("fired") });
    None
}
