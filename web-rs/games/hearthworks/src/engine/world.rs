//! Building a world from a seed, the commands, and the tick (`world/world.ts`, `world/systems.ts`).

use std::collections::BTreeMap;

use kit::data::Text;

use super::actions::{self, WAGE, WAGE_INTERVAL_TICKS};
use super::agents::{Budget, agent_on_tile, new_budget};
use super::city::{recompute_city, tick_city};
use super::city_cells::*;
use super::city_commands;
use super::crime::{self, MAX_HP, new_arms};
use super::customers::tick_customers;
use super::farmhands::tick_farmhand;
use super::helpers::*;
use super::ids::*;
use super::math::{fbm, hypot, round};
use super::police::tick_crime;
use super::types::*;

const MACHINE_EVERY_TICKS: i64 = 20;
const MACHINE_RADIUS: f64 = 2.0;
const DEFAULT_SKIN: SkinId = SkinId::Citizen;

/// Same seed and size → the same world.
pub fn create_world(seed: f64, size: f64) -> World {
    let n = (size.floor() as i64).clamp(MIN_WORLD_SIZE, MAX_WORLD_SIZE);
    // `seed >>> 0`.
    let s32 = if seed.is_finite() { (seed.trunc().rem_euclid(4_294_967_296.0)) as u32 } else { 0 };
    let seed = i64::from(s32);
    let mid = (n - 1) as f64 / 2.0;
    let mut height = Vec::new();
    let mut terrain = Vec::new();
    let forest_seed = i64::from(s32 ^ 0x9e37_79b9);
    for z in 0..n {
        for x in 0..n {
            let edge = x == 0 || z == 0 || x == n - 1 || z == n - 1;
            // Lumpy noise, pulled to the sea only near the rim.
            let dx = (x as f64 - mid) / mid;
            let dz = (z as f64 - mid) / mid;
            let d = hypot(dx, dz);
            let shore = 1.0 - ((d - 0.62) / 0.4).clamp(0.0, 1.0);
            let ridges = (fbm(i64::from(s32 as i32 ^ 0x7f4a), x as f64 / 9.0, z as f64 / 9.0, 2) - 0.5).abs() * 2.0;
            let mut e = fbm(seed, x as f64 / 5.5, z as f64 / 5.5, 4) * 0.82 + (1.0 - ridges) * 0.18;
            e = e * 0.94 * (shore * shore * (3.0 - 2.0 * shore)) + 0.06 * shore;
            // The starting meadow is flat grass and blends into the noise.
            let dm = (x - n / 2).abs().max((z - n / 2).abs());
            let level0 = round(e * (MAX_LEVEL as f64 + 2.2));
            let blend = if dm <= 3 {
                1.0
            } else if dm <= 6 {
                1.0 - (dm - 3) as f64 / 3.0
            } else {
                0.0
            };
            let mut level = round(level0 * (1.0 - blend) + MEADOW_LEVEL as f64 * blend) as i64;
            level = level.clamp(0, MAX_LEVEL);
            if edge {
                level = 0;
            }
            let kind = if level <= WATER_LEVEL {
                TerrainKind::Water
            } else if level == WATER_LEVEL + 1 && dm > 3 {
                TerrainKind::Sand
            } else if level >= MAX_LEVEL && dm > 6 {
                TerrainKind::Rock
            } else if fbm(forest_seed, x as f64 / 3.2, z as f64 / 3.2, 2) > 0.62 && dm > 3 {
                TerrainKind::Forest
            } else {
                TerrainKind::Grass
            };
            height.push(level);
            terrain.push(kind);
        }
    }
    World {
        version: 3,
        seed,
        size: n,
        tick: 0,
        acc_ms: 0.0,
        rng: seed,
        next_id: 1,
        terrain,
        height,
        buildings: Vec::new(),
        crops: Vec::new(),
        players: BTreeMap::new(),
        officers: Vec::new(),
        foraged: BTreeMap::new(),
        npcs: Vec::new(),
        workers: Vec::new(),
        city: create_city(n),
    }
}

fn give(p: &mut Player, item: ItemId, qty: i64) {
    *p.inventory.entry(item).or_insert(0) += qty;
}

fn join(w: &mut World, id: &str, ev: &mut Vec<Event>) {
    if w.players.contains_key(id) {
        return;
    }
    let mid = (w.size / 2) as f64;
    w.players.insert(
        id.to_owned(),
        Player {
            id: id.to_owned(),
            x: mid,
            z: mid,
            money: START_MONEY,
            inventory: Items::new(),
            skin: DEFAULT_SKIN,
            owned_skins: vec![DEFAULT_SKIN],
            hp: MAX_HP,
            heat: 0,
            arms: new_arms(),
        },
    );
    ev.push(Event::Joined { player_id: id.to_owned() });
}

fn move_to(w: &mut World, id: &str, x: f64, z: f64) -> Refused {
    if !x.is_finite() || !z.is_finite() {
        return Some("out-of-bounds");
    }
    let Some(t) = spot(w, x.floor(), z.floor()) else { return Some("out-of-bounds") };
    if w.terrain[index(w, t.x, t.z)] == TerrainKind::Water {
        return Some("bad-terrain");
    }
    if let Some(p) = w.players.get_mut(id) {
        p.x = x;
        p.z = z;
    }
    None
}

fn place(w: &mut World, id: &str, kind: &str, (x, z): (f64, f64), rot: Option<f64>, ev: &mut Vec<Event>) -> Refused {
    let Some(kind) = BuildingId::of(kind) else { return Some("nothing-there") };
    // Roads belong to the city layer; `place road` is a one-tile alias.
    if kind == BuildingId::Road {
        return city_commands::place_road(w, id, (x, z), (None, None), ev);
    }
    let Some(t) = spot(w, x, z) else { return Some("out-of-bounds") };
    let i = index(w, t.x, t.z);
    if w.terrain[i] != TerrainKind::Grass {
        return Some("bad-terrain");
    }
    if building_at(w, t.x, t.z).is_some() {
        return Some("occupied");
    }
    let cell = w.city.cells[i];
    if cell_road(cell) || cell_utility(cell).is_some() || cell_level(cell) > 0 {
        return Some("occupied");
    }
    // Never wall someone in.
    let solid = matches!(kind, BuildingId::Cottage | BuildingId::Stall | BuildingId::Kitchen | BuildingId::Harvester);
    if solid && (player_on(w, t.x, t.z) || agent_on_tile(w, t.x, t.z)) {
        return Some("occupied");
    }
    let cost = kind.def().cost;
    let p = w.players.get_mut(id)?;
    if p.money < cost {
        return Some("cannot-afford");
    }
    p.money -= cost;
    let rot = rot.unwrap_or(0.0);
    let rot = if [0.0, 1.0, 2.0, 3.0].contains(&rot) { rot as i64 } else { 0 };
    let building = Building { id: w.next_id, kind, x: t.x, z: t.z, rot, storage: None };
    w.next_id += 1;
    ev.push(Event::Placed { building: Box::new(building.clone()) });
    w.buildings.push(building);
    w.city.cells[i] = 0;
    w.city.dirty = true;
    None
}

fn remove(w: &mut World, id: &str, x: f64, z: f64, ev: &mut Vec<Event>) -> Refused {
    let Some(t) = spot(w, x, z) else { return Some("out-of-bounds") };
    let Some(at) = building_at(w, t.x, t.z) else { return Some("nothing-there") };
    let b = w.buildings.remove(at);
    let refund = b.kind.def().cost / 2;
    w.players.get_mut(id)?.money += refund;
    w.crops.retain(|c| !(c.x == b.x && c.z == b.z));
    w.city.dirty = true;
    ev.push(Event::Removed { building_id: b.id, refund });
    None
}

fn plant(w: &mut World, id: &str, crop: &str, x: f64, z: f64, ev: &mut Vec<Event>) -> Refused {
    let Some(kind) = CropId::of(crop) else { return Some("nothing-there") };
    let Some(t) = spot(w, x, z) else { return Some("out-of-bounds") };
    if building_at(w, t.x, t.z).is_none_or(|at| w.buildings[at].kind != BuildingId::Plot) {
        return Some("no-plot");
    }
    if w.crops.iter().any(|c| c.x == t.x && c.z == t.z) {
        return Some("occupied");
    }
    let price = kind.def().seed_price;
    let p = w.players.get_mut(id)?;
    if p.money < price {
        return Some("cannot-afford");
    }
    p.money -= price;
    let crop = Crop { id: w.next_id, kind, x: t.x, z: t.z, planted_tick: w.tick };
    w.next_id += 1;
    w.crops.push(crop);
    ev.push(Event::Planted { crop });
    None
}

fn harvest(w: &mut World, id: &str, x: f64, z: f64, ev: &mut Vec<Event>) -> Refused {
    let Some(crop) = w.crops.iter().find(|c| c.x as f64 == x && c.z as f64 == z).copied() else {
        return Some("nothing-there");
    };
    let def = crop.kind.def();
    if !crop_ripe(w.tick, &crop) {
        return Some("not-ripe");
    }
    w.crops.retain(|c| c.id != crop.id);
    let p = w.players.get_mut(id)?;
    give(p, def.yields(), def.yield_qty);
    ev.push(Event::Harvested { player_id: id.to_owned(), item: def.yields(), qty: def.yield_qty });
    None
}

fn cook(w: &mut World, id: &str, recipe: &str, ev: &mut Vec<Event>) -> Refused {
    let Some(recipe) = super::data::recipe(recipe) else { return Some("unknown-recipe") };
    if !w.buildings.iter().any(|b| b.kind == BuildingId::Kitchen) {
        return Some("no-kitchen");
    }
    let p = w.players.get_mut(id)?;
    let inputs = || recipe.inputs.iter().filter_map(|(item, need)| ItemId::of(item.0).map(|item| (item, *need)));
    if inputs().any(|(item, need)| p.inventory.get(&item).copied().unwrap_or(0) < need) {
        return Some("missing-ingredients");
    }
    for (item, need) in inputs() {
        *p.inventory.entry(item).or_insert(0) -= need;
    }
    let output = ItemId::of(recipe.output.0)?;
    give(p, output, recipe.output_qty);
    ev.push(Event::Cooked { player_id: id.to_owned(), item: output, qty: recipe.output_qty });
    None
}

fn sell(w: &mut World, id: &str, item: &str, qty: f64, ev: &mut Vec<Event>) -> Refused {
    let Some((item, qty)) = ItemId::of(item).zip(whole(qty).filter(|&q| q > 0)) else { return Some("bad-amount") };
    if item.def().contraband {
        return Some("contraband");
    }
    if !w.buildings.iter().any(|b| b.kind == BuildingId::Stall) {
        return Some("no-stall");
    }
    let p = w.players.get_mut(id)?;
    let had = p.inventory.get(&item).copied().unwrap_or(0);
    if had < qty {
        return Some("missing-ingredients");
    }
    p.inventory.insert(item, had - qty);
    let earned = item.def().price * qty;
    p.money += earned;
    ev.push(Event::Sold { player_id: id.to_owned(), item, qty, earned });
    None
}

fn apply(w: &mut World, cmd: &Command, ev: &mut Vec<Event>) {
    use Command as C;
    let (kind, id) = cmd.head();
    if let C::Join { .. } = cmd {
        return join(w, id, ev);
    }
    let tick = w.tick;
    let refuse = |ev: &mut Vec<Event>, why: &'static str| {
        ev.push(Event::Rejected { command: Text(kind), player_id: id.to_owned(), reason: Text(why) });
    };
    let Some(p) = w.players.get_mut(id) else { return refuse(ev, "unknown-player") };
    // A downed player is out of action.
    if let Some(why) = crime::gate(tick, p, kind) {
        if why != "silent" {
            refuse(ev, why);
        }
        return;
    }
    let why = match cmd {
        C::Join { .. } => None,
        C::Move { x, z, .. } => move_to(w, id, *x, *z),
        C::Place { kind, x, z, rot, .. } => place(w, id, kind, (*x, *z), *rot, ev),
        C::Remove { x, z, .. } => remove(w, id, *x, *z, ev),
        C::Plant { crop, x, z, .. } => plant(w, id, crop, *x, *z, ev),
        C::Harvest { x, z, .. } => harvest(w, id, *x, *z, ev),
        C::Cook { recipe, .. } => cook(w, id, recipe, ev),
        C::Sell { item, qty, .. } => sell(w, id, item, *qty, ev),
        C::Forage { x, z, .. } => actions::forage(w, id, *x, *z, ev),
        C::Serve { npc_id, .. } => actions::serve(w, id, *npc_id, ev),
        C::Collect { x, z, .. } => actions::collect(w, id, *x, *z, ev),
        C::Hire { x, z, .. } => actions::hire(w, id, *x, *z, ev),
        C::Fire { worker_id, .. } => actions::fire(w, id, *worker_id, ev),
        C::Hustle { item, qty, .. } => crime::hustle(p, item, *qty, ev),
        C::BuyWeapon { weapon, .. } => crime::buy_weapon(p, weapon, ev),
        C::Equip { weapon, .. } => crime::equip(tick, p, weapon.as_deref(), ev),
        C::Shoot { x, z, .. } => crime::shoot(w, id, *x, *z, ev),
        C::Reload { .. } => crime::reload(tick, p, ev),
        C::PlaceRoad { x, z, x2, z2, .. } => city_commands::place_road(w, id, (*x, *z), (*x2, *z2), ev),
        C::RemoveRoad { x, z, x2, z2, .. } => city_commands::remove_road(w, id, (*x, *z), (*x2, *z2), ev),
        C::Zone { zone, x, z, x2, z2, .. } => city_commands::zone(w, id, *zone, (*x, *z), (*x2, *z2), ev),
        C::Unzone { x, z, x2, z2, .. } => city_commands::unzone(w, id, (*x, *z), (*x2, *z2), ev),
        C::PlaceUtility { kind, x, z, .. } => city_commands::place_utility(w, id, kind, *x, *z, ev),
        C::RemoveUtility { x, z, .. } => city_commands::remove_utility(w, id, *x, *z, ev),
        C::ClaimMilestone { id: milestone, .. } => city_commands::claim_milestone(w, id, milestone, ev),
        C::SetTaxRate { rate, .. } => city_commands::set_tax_rate(w, id, *rate, ev),
        C::BuySkin { skin, .. } => buy_skin(p, skin, ev),
        C::SetSkin { skin, .. } => set_skin(p, skin, ev),
    };
    if let Some(why) = why
        && why != "silent"
    {
        refuse(ev, why);
    }
}

fn buy_skin(p: &mut Player, skin: &str, ev: &mut Vec<Event>) -> Refused {
    let Some(skin) = SkinId::of(skin) else { return Some("unknown-skin") };
    if p.owned_skins.contains(&skin) {
        return Some("already-owned");
    }
    let price = skin.def().price;
    if p.money < price {
        return Some("cannot-afford");
    }
    p.money -= price;
    p.owned_skins.push(skin);
    ev.push(Event::SkinBought { player_id: p.id.clone(), skin, price });
    None
}

fn set_skin(p: &mut Player, skin: &str, ev: &mut Vec<Event>) -> Refused {
    let Some(skin) = SkinId::of(skin) else { return Some("unknown-skin") };
    if !p.owned_skins.contains(&skin) {
        return Some("not-owned");
    }
    p.skin = skin;
    ev.push(Event::SkinChanged { player_id: p.id.clone(), skin });
    None
}

fn tick_machines(w: &mut World) {
    for at in 0..w.buildings.len() {
        let m = &w.buildings[at];
        if m.kind != BuildingId::Harvester {
            continue;
        }
        // On the town's power it works twice as often.
        let powered = w.city.flags.get(index(w, m.x, m.z)).is_some_and(|f| f & FLAG_POWERED != 0);
        let every = if powered { MACHINE_EVERY_TICKS / 2 } else { MACHINE_EVERY_TICKS };
        if w.tick % every != 0 {
            continue;
        }
        let (mx, mz, tick) = (m.x as f64, m.z as f64, w.tick);
        let taken: Vec<Crop> = w
            .crops
            .iter()
            .filter(|c| tile_distance(c.x as f64, c.z as f64, mx, mz) <= MACHINE_RADIUS && crop_ripe(tick, c))
            .copied()
            .collect();
        for c in taken {
            let def = c.kind.def();
            *w.buildings[at].storage.get_or_insert_default().entry(def.yields()).or_insert(0) += def.yield_qty;
            w.crops.retain(|o| o.id != c.id);
        }
    }
}

fn tick_workers(w: &mut World, ev: &mut Vec<Event>, budget: &mut Budget) {
    let ids: Vec<i64> = w.workers.iter().map(|k| k.id).collect();
    for id in ids {
        let Some(at) = w.workers.iter().position(|k| k.id == id) else { continue };
        let mut k = w.workers.remove(at);
        let tick = w.tick;
        let Some(owner) = w.players.get_mut(&k.owner_id) else {
            w.workers.insert(at, k);
            continue;
        };
        if tick >= k.next_wage_tick {
            k.next_wage_tick = tick + WAGE_INTERVAL_TICKS;
            if owner.money < WAGE {
                ev.push(Event::WorkerQuit { worker_id: k.id, reason: Text("unpaid") });
                continue;
            }
            owner.money -= WAGE;
        }
        tick_farmhand(w, &mut k, budget);
        w.workers.insert(at, k);
    }
}

fn tick_systems(w: &mut World, ev: &mut Vec<Event>) {
    // One allowance of route searches for everyone this tick.
    let mut budget = new_budget();
    tick_city(w, ev);
    tick_customers(w, ev, &mut budget);
    tick_machines(w);
    tick_workers(w, ev, &mut budget);
}

/// Apply the commands in order, then run as many whole ticks as `dt_ms` allows.
pub fn step_world(w: &mut World, dt_ms: f64, cmds: &[Command]) -> Vec<Event> {
    let mut ev = Vec::new();
    for cmd in cmds {
        apply(w, cmd, &mut ev);
    }
    if w.city.dirty {
        recompute_city(w);
    }
    w.acc_ms += if dt_ms.is_finite() && dt_ms > 0.0 { dt_ms } else { 0.0 };
    while w.acc_ms >= TICK_MS {
        w.acc_ms -= TICK_MS;
        w.tick += 1;
        tick_systems(w, &mut ev);
        tick_crime(w, &mut ev);
        for crop in &w.crops {
            let def = crop.kind.def();
            let elapsed = (w.tick - crop.planted_tick) * TICK_MS as i64;
            if elapsed > 0 && elapsed % def.stage_ms == 0 && elapsed / def.stage_ms <= def.stages {
                ev.push(Event::CropGrew { crop_id: crop.id, stage: elapsed / def.stage_ms });
            }
        }
    }
    ev
}
