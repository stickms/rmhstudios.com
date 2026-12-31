//! The city layer's simulation (`world/city.ts`): roads, power and water, people, happiness, growth, the day's books,
//! town events and milestones.

use std::collections::BTreeMap;

use kit::data::Text;

use super::agents::agent_on_tile;
use super::city_cells::*;
use super::data::{EVENTS, MILESTONES, Milestone};
use super::helpers::{chebyshev, player_on};
use super::ids::*;
use super::math::{hash01, round};
use super::types::*;

pub const COTTAGE_HOUSING: i64 = 4;
pub const STALL_JOBS: i64 = 2;
pub const STALL_SERVES: i64 = 6;
pub const KITCHEN_JOBS: i64 = 3;
pub const HARVESTER_POWER: i64 = 2;
pub const ROAD_UPKEEP: f64 = 0.2;
pub const MAX_LOT_LEVEL: i64 = 3;
pub const WORKFORCE_RATIO: f64 = 0.58;
pub const POPULATION_TICKS: i64 = 400;
pub const MOVE_IN_MIN: i64 = 1;
pub const MOVE_IN_CAP: i64 = 12;
pub const MOVE_IN_SHARE: f64 = 0.12;
pub const MOVE_OUT_SHARE: f64 = 0.2;
pub const UNPOWERED_JOBS: f64 = 0.3;
pub const UNPOWERED_HOUSING: f64 = 0.5;
pub const UNWATERED_HOUSING: f64 = 0.6;
pub const BASE_HAPPINESS: f64 = 50.0;
pub const PARK_RADIUS: i64 = 3;
pub const SHOP_RADIUS: i64 = 5;
pub const WORKSHOP_RADIUS: i64 = 3;
pub const TAX_PER_RESIDENT: f64 = 1.5;
pub const TAX_HAPPINESS_PER_POINT: f64 = 0.8;
pub const TAX_DESIRABILITY_PER_POINT: f64 = 0.03;
pub const EVENT_MIN_POPULATION: i64 = 20;
pub const EVENT_MIN_DAY: i64 = 3;
pub const EVENT_CHANCE: f64 = 0.15;
pub const EVENT_SALT_START: i64 = -1;
pub const EVENT_SALT_PICK: i64 = -2;
pub const CITY_REFRESH_TICKS: i64 = 20;
pub const GROWTH_TICKS: i64 = 200;
pub const DAY_TICKS: i64 = 1200;
pub const GROWTH_PER_STEP: i64 = 1;
pub const GROWTH_SCALE_LOTS: i64 = 12;
pub const SPROUT_CHANCE: f64 = 0.4;
pub const LEVEL_UP_CHANCE: f64 = 0.25;
pub const SPROUT_DEMAND_FLOOR: f64 = 0.12;
/// Opened by a milestone; all else is there from the start.
pub const UNLOCK_IDS: [&str; 3] = ["zone:workshop", "utility:pump", "utility:waterwheel"];

const DIRS4: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// What the event in progress does: (happiness, power, water, trade, tax).
fn effects(c: &City) -> (f64, f64, f64, f64, f64) {
    match c.event {
        Some(event) => {
            let e = event.id.def();
            (e.happiness, e.power, e.water, e.trade, e.tax)
        }
        None => (0.0, 1.0, 1.0, 1.0, 1.0),
    }
}

/// Today's event draw, if any: a function of the seed, the day, and the town.
pub fn draw_city_event(w: &World, day: i64) -> Option<CityEventId> {
    let s = &w.city.stats;
    if day < EVENT_MIN_DAY || w.city.population < EVENT_MIN_POPULATION {
        return None;
    }
    if hash01(w.seed, EVENT_SALT_START, day) >= EVENT_CHANCE {
        return None;
    }
    let able: Vec<CityEventId> = CityEventId::ALL
        .iter()
        .copied()
        .filter(|id| match EVENTS.0[id.index()].needs.map(|need| need.0) {
            None => true,
            Some("power") => s.power_supply > 0,
            Some(_) => s.water_supply > 0,
        })
        .collect();
    let total: f64 = able.iter().map(|id| id.def().weight).sum();
    if total <= 0.0 {
        return None;
    }
    let mut roll = hash01(w.seed, EVENT_SALT_PICK, day) * total;
    for &id in &able {
        roll -= id.def().weight;
        if roll < 0.0 {
            return Some(id);
        }
    }
    able.last().copied()
}

/// What its neighbours make a tile worth.
fn land_value_at(w: &World, x: i64, z: i64) -> i64 {
    let n = w.size;
    let c = &w.city;
    let (mut parks, mut shops, mut works, mut coast) = (0, 0, 0, 0);
    for dz in -SHOP_RADIUS..=SHOP_RADIUS {
        for dx in -SHOP_RADIUS..=SHOP_RADIUS {
            let (tx, tz) = (x + dx, z + dz);
            if tx < 0 || tz < 0 || tx >= n || tz >= n {
                continue;
            }
            let d = dx.abs().max(dz.abs());
            let i = (tz * n + tx) as usize;
            if d <= 2 && w.terrain[i] == TerrainKind::Water {
                coast = 1;
            }
            let cell = c.cells[i];
            if cell_level(cell) > 0 && cell_zone(cell) == Some(ZoneId::Market) {
                shops += 1;
            }
            if d <= WORKSHOP_RADIUS && cell_level(cell) > 0 && cell_zone(cell) == Some(ZoneId::Workshop) {
                works += 1;
            }
        }
    }
    for b in &w.buildings {
        let d = chebyshev(b.x, b.z, x, z);
        if b.kind == BuildingId::Park && d <= PARK_RADIUS {
            parks += 1;
        }
        if b.kind == BuildingId::Stall && d <= SHOP_RADIUS {
            shops += 1;
        }
    }
    let f = c.flags[(z * n + x) as usize];
    40 + parks.min(2) * 10 + shops.min(2) * 5 + coast * 8
        - works.min(2) * 12
        - if f & FLAG_POWERED != 0 { 0 } else { 15 }
        - if f & FLAG_WATERED != 0 { 0 } else { 10 }
}

struct Lot {
    i: usize,
    x: i64,
    z: i64,
    zone: ZoneId,
    level: i64,
    fed: Vec<usize>,
}
struct Producer {
    i: usize,
    kind: UtilityId,
    supply: i64,
    /// Road steps from the feeding road tile (-1: out of reach).
    dist: Vec<i16>,
}
struct Consumer {
    i: usize,
    power: i64,
    water: i64,
}
/// What a site needs, the producers in reach as (distance, producer), and the site.
type Wanting = (i64, Vec<(i16, usize)>, usize);
struct Home {
    x: i64,
    z: i64,
    housing: i64,
}

fn beside(n: i64, x: i64, z: i64) -> impl Iterator<Item = (i64, i64, usize)> {
    DIRS4.iter().filter_map(move |(dx, dz)| {
        let (nx, nz) = (x + dx, z + dz);
        (nx >= 0 && nz >= 0 && nx < n && nz < n).then(|| (nx, nz, (nz * n + nx) as usize))
    })
}

/// Rebuild everything derived from the cells and buildings.
pub fn recompute_city(w: &mut World) {
    let n = w.size;
    let tiles = (n * n) as usize;
    let at = |x: i64, z: i64| (z * n + x) as usize;
    let mut flags = std::mem::take(&mut w.city.flags);
    flags.fill(0);
    let c = &w.city;
    let cells = &c.cells;

    // 1. The road network that reaches the green.
    let (fx_happiness, fx_power, fx_water, fx_trade, fx_tax) = effects(c);
    let hub = n / 2;
    let mut road_dist = vec![-1_i16; tiles];
    let mut queue = Vec::new();
    let mut roads = 0;
    for (i, &cell) in cells.iter().enumerate() {
        if !cell_road(cell) {
            continue;
        }
        roads += 1;
        if chebyshev(i as i64 % n, i as i64 / n, hub, hub) <= 1 {
            road_dist[i] = 0;
            queue.push(i);
        }
    }
    let mut head = 0;
    let mut connected_roads = 0;
    while head < queue.len() {
        let i = queue[head];
        head += 1;
        flags[i] |= FLAG_CONNECTED;
        connected_roads += 1;
        let (x, z) = (i as i64 % n, i as i64 / n);
        for (nx, nz, j) in beside(n, x, z) {
            if road_dist[j] >= 0 || !road_link(w, x, z, nx, nz) {
                continue;
            }
            road_dist[j] = road_dist[i].saturating_add(1);
            queue.push(j);
        }
    }
    let feeders = |x: i64, z: i64| -> Vec<usize> {
        beside(n, x, z).filter(|&(_, _, j)| road_dist[j] >= 0).map(|(_, _, j)| j).collect()
    };

    // 2. Sites: lots, producers, and the buildings the city counts.
    let mut lots: Vec<Lot> = Vec::new();
    let mut producers: Vec<Producer> = Vec::new();
    let mut homes: Vec<Home> = Vec::new();
    let (mut housing, mut jobs, mut serves, mut home_lots, mut markets) = (0, 0, 0, 0, 0);
    let (mut workshops, mut level3, mut parks, mut trade) = (0, 0, 0, 0.0);
    let mut utility_upkeep = 0.0;

    for (i, &cell) in cells.iter().enumerate() {
        let (x, z) = (i as i64 % n, i as i64 / n);
        if let Some(util) = cell_utility(cell) {
            let def = util.def();
            utility_upkeep += def.upkeep;
            let fed = feeders(x, z);
            if !fed.is_empty() {
                flags[i] |= FLAG_CONNECTED;
                let mut dist = vec![-1_i16; tiles];
                let mut q = Vec::new();
                for f in fed {
                    dist[f] = 0;
                    q.push(f);
                }
                let mut h = 0;
                while h < q.len() {
                    let k = q[h];
                    h += 1;
                    if i64::from(dist[k]) >= def.reach {
                        continue;
                    }
                    let (kx, kz) = (k as i64 % n, k as i64 / n);
                    for (nx, nz, j) in beside(n, kx, kz) {
                        if dist[j] >= 0 || road_dist[j] < 0 || !road_link(w, kx, kz, nx, nz) {
                            continue;
                        }
                        dist[j] = dist[k] + 1;
                        q.push(j);
                    }
                }
                // A storm or a dry spell cuts what a producer gives, in whole units.
                let cut = if def.supplies.0 == "power" { fx_power } else { fx_water };
                let supply = if cut == 1.0 { def.supply } else { (def.supply as f64 * cut).floor() as i64 };
                producers.push(Producer { i, kind: util, supply, dist });
            }
        }
        if let Some(zone) = cell_zone(cell) {
            let fed = feeders(x, z);
            if !fed.is_empty() {
                flags[i] |= FLAG_CONNECTED;
            }
            let level = cell_level(cell);
            if level > 0 {
                lots.push(Lot { i, x, z, zone, level, fed });
            }
        }
    }

    let mut consumers: Vec<Consumer> = lots
        .iter()
        .map(|l| {
            let def = l.zone.def();
            let level = (l.level - 1) as usize;
            Consumer { i: l.i, power: def.power[level], water: def.water[level] }
        })
        .collect();
    let mut fed_of: BTreeMap<usize, Vec<usize>> = lots.iter().map(|l| (l.i, l.fed.clone())).collect();
    for b in &w.buildings {
        let fed = feeders(b.x, b.z);
        let bi = at(b.x, b.z);
        if fed.is_empty() {
            continue;
        }
        flags[bi] |= FLAG_CONNECTED;
        if b.kind == BuildingId::Harvester {
            consumers.push(Consumer { i: bi, power: HARVESTER_POWER, water: 0 });
            fed_of.insert(bi, fed);
        }
    }

    // 3. Power and water: the nearest producer with room to spare serves each site, nearest sites first.
    let mut supplied = [0, 0];
    let mut demanded = [0, 0];
    for (kind, (word, bit)) in [("power", FLAG_POWERED), ("water", FLAG_WATERED)].into_iter().enumerate() {
        let ps: Vec<&Producer> = producers.iter().filter(|p| p.kind.def().supplies.0 == word).collect();
        let mut left: BTreeMap<usize, i64> = ps.iter().map(|p| (p.i, p.supply)).collect();
        supplied[kind] = ps.iter().map(|p| p.supply).sum();
        // (need, the producers in reach as (distance, producer), site)
        let mut options: Vec<Wanting> = consumers
            .iter()
            .map(|s| {
                let need = if kind == 0 { s.power } else { s.water };
                let mut opts = Vec::new();
                for p in &ps {
                    let best = fed_of.get(&s.i).into_iter().flatten().map(|&f| p.dist[f]).filter(|&d| d >= 0).min();
                    if let Some(d) = best {
                        opts.push((d, p.i));
                    }
                }
                opts.sort_unstable();
                (need, opts, s.i)
            })
            .collect();
        let nearest = |o: &Wanting| o.1.first().map_or(1_000_000_000, |&(d, _)| i64::from(d));
        options.sort_by(|a, b| nearest(a).cmp(&nearest(b)).then(a.2.cmp(&b.2)));
        for (need, opts, site) in &options {
            demanded[kind] += need;
            if *need <= 0 {
                flags[*site] |= bit;
                continue;
            }
            let Some(&(_, p)) = opts.iter().find(|(_, p)| left.get(p).copied().unwrap_or(0) >= *need) else {
                continue;
            };
            *left.entry(p).or_insert(0) -= need;
            flags[*site] |= bit;
        }
    }
    let mut served = [0, 0];
    for s in &consumers {
        if flags[s.i] & FLAG_POWERED != 0 {
            served[0] += s.power;
        }
        if flags[s.i] & FLAG_WATERED != 0 {
            served[1] += s.water;
        }
    }

    // 4. People, jobs and money.
    for l in &lots {
        let def = l.zone.def();
        let level = (l.level - 1) as usize;
        let f = flags[l.i];
        let connected = f & FLAG_CONNECTED != 0;
        let powered = f & FLAG_POWERED != 0;
        let watered = f & FLAG_WATERED != 0;
        if l.level == MAX_LOT_LEVEL {
            level3 += 1;
        }
        if l.zone == ZoneId::Homes {
            home_lots += 1;
            let h = if connected {
                (def.housing[level]
                    * (if powered { 1.0 } else { UNPOWERED_HOUSING })
                    * (if watered { 1.0 } else { UNWATERED_HOUSING }))
                .floor() as i64
            } else {
                0
            };
            housing += h;
            homes.push(Home { x: l.x, z: l.z, housing: h });
        } else if connected {
            if l.zone == ZoneId::Market {
                markets += 1;
            } else {
                workshops += 1;
            }
            let share = if powered { 1.0 } else { UNPOWERED_JOBS };
            jobs += (def.jobs[level] * share).floor() as i64;
            serves += (def.serves[level] * share).floor() as i64;
            if powered {
                trade += def.trade[level];
            }
        }
    }
    for b in &w.buildings {
        let connected = flags[at(b.x, b.z)] & FLAG_CONNECTED != 0;
        if b.kind == BuildingId::Park {
            parks += 1;
        }
        if !connected {
            continue;
        }
        match b.kind {
            BuildingId::Cottage => {
                housing += COTTAGE_HOUSING;
                homes.push(Home { x: b.x, z: b.z, housing: COTTAGE_HOUSING });
            }
            BuildingId::Stall => {
                jobs += STALL_JOBS;
                serves += STALL_SERVES;
            }
            BuildingId::Kitchen => jobs += KITCHEN_JOBS,
            _ => {}
        }
    }

    let pop = c.population;
    let workforce = (pop as f64 * WORKFORCE_RATIO).floor() as i64;
    let cover = |kind: usize| {
        if demanded[kind] > 0 { round((100 * served[kind]) as f64 / demanded[kind] as f64) as i64 } else { 100 }
    };
    let (power_cover, water_cover) = (cover(0), cover(1));

    // Happiness: parks and shops in reach are good, workshops next door are not, nor dark, dry or jobless streets.
    let total_housing: i64 = homes.iter().map(|h| h.housing).sum();
    let (mut near_park, mut near_shop, mut near_workshop) = (0, 0, 0);
    if total_housing > 0 {
        let of = |kind| w.buildings.iter().filter(move |b| b.kind == kind).map(|b| (b.x, b.z));
        let park_tiles: Vec<(i64, i64)> = of(BuildingId::Park).collect();
        let mut shop_tiles: Vec<(i64, i64)> = of(BuildingId::Stall).collect();
        let mut work_tiles = Vec::new();
        for l in &lots {
            if l.zone == ZoneId::Market {
                shop_tiles.push((l.x, l.z));
            }
            if l.zone == ZoneId::Workshop {
                work_tiles.push((l.x, l.z));
            }
        }
        for h in &homes {
            let near = |tiles: &[(i64, i64)], r| tiles.iter().any(|&(x, z)| chebyshev(x, z, h.x, h.z) <= r);
            if near(&park_tiles, PARK_RADIUS) {
                near_park += h.housing;
            }
            if near(&shop_tiles, SHOP_RADIUS) {
                near_shop += h.housing;
            }
            if near(&work_tiles, WORKSHOP_RADIUS) {
                near_workshop += h.housing;
            }
        }
    }
    let share = |v: i64| if total_housing > 0 { v as f64 / total_housing as f64 } else { 0.0 };
    let unemployment = if workforce > 0 { clamp01(1.0 - jobs as f64 / workforce as f64) } else { 0.0 };
    let tax_happiness = (DEFAULT_TAX_RATE - c.tax_rate) as f64 * TAX_HAPPINESS_PER_POINT;
    let happiness = round(
        (BASE_HAPPINESS + 14.0 * share(near_park) + 8.0 * share(near_shop)
            - 14.0 * share(near_workshop)
            - (100 - power_cover) as f64 * 0.12
            - (100 - water_cover) as f64 * 0.1
            - 12.0 * unemployment
            + tax_happiness
            + fx_happiness)
            .clamp(0.0, 100.0),
    ) as i64;

    // Demand: how much each zone wants to grow.
    let job_gap =
        if workforce > 0 || jobs > 0 { (jobs - workforce) as f64 / 8.max(jobs).max(workforce) as f64 } else { 0.0 };
    let slack = 0.max(housing - pop - 6);
    let vacancy_penalty = if housing > 0 { clamp01(slack as f64 / 6.max(housing) as f64) * 0.7 } else { 0.0 };
    let demand_homes = clamp01(0.5 + 0.55 * job_gap + 0.3 * ((happiness - 50) as f64 / 50.0) - vacancy_penalty);
    let demand_market = if pop < 2 { 0.0 } else { clamp01((pop - serves) as f64 / 10.max(pop) as f64 + 0.2) };
    let demand_workshop =
        if pop < 4 { 0.0 } else { clamp01(0.35 + 0.8 * ((workforce - jobs) as f64 / 8.max(workforce) as f64)) };

    let tax = round(
        pop as f64
            * TAX_PER_RESIDENT
            * (0.6 + 0.4 * (happiness as f64 / 100.0))
            * (c.tax_rate as f64 / DEFAULT_TAX_RATE as f64)
            * fx_tax,
    ) as i64;
    let trade_today = round(trade * fx_trade) as i64;
    let upkeep = round(roads as f64 * ROAD_UPKEEP + utility_upkeep) as i64;

    let stats = Stats {
        population: pop,
        housing,
        jobs,
        workforce,
        home_lots,
        markets,
        workshops,
        parks,
        level3,
        roads,
        connected_roads,
        power_supply: supplied[0],
        power_demand: demanded[0],
        water_supply: supplied[1],
        water_demand: demanded[1],
        power_cover,
        water_cover,
        happiness,
        demand_homes: round(demand_homes * 100.0) as i64,
        demand_market: round(demand_market * 100.0) as i64,
        demand_workshop: round(demand_workshop * 100.0) as i64,
        tax,
        trade: trade_today,
        upkeep,
        net: tax + trade_today - upkeep,
    };
    w.city.flags = flags;
    w.city.stats = stats;
    w.city.dirty = false;
}

/// The numbers milestones are measured against.
pub fn metric(w: &World, id: &str) -> i64 {
    let s = &w.city.stats;
    match id {
        "population" => w.city.population,
        "powerCover" => s.power_cover,
        "waterCover" => s.water_cover,
        "happiness" => s.happiness,
        "markets" => s.markets,
        "workshops" => s.workshops,
        "parks" => s.parks,
        "jobs" => s.jobs,
        "level3" => s.level3,
        "net" => s.net,
        "roads" => s.connected_roads,
        _ => 0,
    }
}

fn reached(w: &World, id: &str) -> bool {
    w.city.reached.iter().any(|m| m == id)
}

/// 0-1: how close a milestone is.
pub fn milestone_progress(w: &World, def: &Milestone) -> f64 {
    if reached(w, def.id.0) {
        return 1.0;
    }
    def.needs.iter().map(|r| clamp01(metric(w, r.metric.0) as f64 / r.min)).fold(f64::INFINITY, f64::min)
}

fn unlocked(w: &World, id: &str) -> bool {
    !UNLOCK_IDS.contains(&id) || MILESTONES.0.iter().any(|d| d.unlocks.iter().any(|u| u.0 == id) && reached(w, d.id.0))
}
pub fn zone_unlocked(w: &World, zone: ZoneId) -> bool {
    unlocked(w, &["zone:", zone.word()].concat())
}
pub fn utility_unlocked(w: &World, kind: UtilityId) -> bool {
    unlocked(w, &["utility:", kind.word()].concat())
}

/// The next small thing worth doing, for the HUD's hint.
pub fn next_step(w: &World) -> &'static str {
    let s = &w.city.stats;
    let c = &w.city;
    if s.connected_roads < 4 {
        return "road";
    }
    let zoned = |zone| c.cells.iter().any(|&v| cell_zone(v) == Some(zone));
    if !zoned(ZoneId::Homes) {
        return "zone-homes";
    }
    let has = |kind: &str| c.cells.iter().any(|&v| cell_utility(v).is_some_and(|u| u.def().supplies.0 == kind));
    if !has("power") {
        return "power";
    }
    if !has("water") {
        return "water";
    }
    if s.markets == 0 && !zoned(ZoneId::Market) {
        return "zone-market";
    }
    if c.reached.len() < MILESTONES.0.len() { "milestone" } else { "grow" }
}

fn grow_lots(w: &mut World, ev: &mut Vec<Event>) -> bool {
    let n = w.size;
    let step = w.tick / GROWTH_TICKS;
    let c = &w.city;
    let s = &c.stats;
    let demand = [s.demand_homes as f64 / 100.0, s.demand_market as f64 / 100.0, s.demand_workshop as f64 / 100.0];
    let mut picks: Vec<(f64, usize)> = Vec::new();
    for (i, &cell) in c.cells.iter().enumerate() {
        let Some(zone) = cell_zone(cell) else { continue };
        if cell_road(cell) || c.flags[i] & FLAG_CONNECTED == 0 {
            continue;
        }
        let level = cell_level(cell);
        if level >= MAX_LOT_LEVEL {
            continue;
        }
        let (x, z) = (i as i64 % n, i as i64 / n);
        let demand = demand[zone.index()];
        let p = if level == 0 {
            if demand < SPROUT_DEMAND_FLOOR {
                continue;
            }
            SPROUT_CHANCE * demand
        } else {
            let f = c.flags[i];
            if f & FLAG_POWERED == 0 || f & FLAG_WATERED == 0 || s.happiness < 45 {
                continue;
            }
            if (land_value_at(w, x, z) as f64) < zone.def().land_value_for[(level - 1) as usize] {
                continue;
            }
            LEVEL_UP_CHANCE * (0.5 + demand / 2.0)
        };
        let score = hash01(w.seed, i as i64, step);
        if score >= p {
            continue;
        }
        // Never build under someone's feet.
        if agent_on_tile(w, x, z) || player_on(w, x, z) {
            continue;
        }
        picks.push((score, i));
    }
    picks.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let developed = s.home_lots + s.markets + s.workshops;
    picks.truncate((GROWTH_PER_STEP + developed / GROWTH_SCALE_LOTS).max(0) as usize);
    for &(_, i) in &picks {
        let cell = w.city.cells[i];
        w.city.cells[i] = cell + (1 << 3);
        if let Some(zone) = cell_zone(cell) {
            ev.push(Event::LotGrew { x: i as i64 % n, z: i as i64 / n, zone, level: cell_level(cell) + 1 });
        }
    }
    !picks.is_empty()
}

fn move_people(w: &mut World) {
    let c = &mut w.city;
    let s = &c.stats;
    let before = c.population;
    let job_factor = if s.workforce <= 0 { 1.0 } else { clamp01(s.jobs as f64 / s.workforce as f64) };
    let desirability = (0.45
        + 0.3 * clamp01((s.happiness - 30) as f64 / 70.0)
        + 0.25 * job_factor
        + (DEFAULT_TAX_RATE - c.tax_rate) as f64 * TAX_DESIRABILITY_PER_POINT)
        .clamp(0.15, 1.0);
    let target = (s.housing as f64 * desirability).floor() as i64;
    if c.population < target {
        let gap = target - c.population;
        c.population += MOVE_IN_CAP.min(MOVE_IN_MIN.max(round(gap as f64 * MOVE_IN_SHARE) as i64));
    } else if c.population > target + 1 {
        c.population -= ((c.population - target) as f64 * MOVE_OUT_SHARE).ceil() as i64;
    }
    c.population = 0.max(c.population.min(s.housing.max(0)));
    // While an event lasts nobody leaves.
    if c.event.is_some() {
        c.population = c.population.max(before);
    }
    c.peak_population = c.peak_population.max(c.population);
}

/// Close the day's books: the net is shared evenly between the players.
fn settle_day(w: &mut World, ev: &mut Vec<Event>) {
    w.city.day += 1;
    let net = w.city.stats.net;
    let count = w.players.len() as i64;
    if count > 0 && net != 0 {
        if net > 0 {
            let share = net / count;
            let mut rem = net - share * count;
            for p in w.players.values_mut() {
                p.money += share + i64::from(rem > 0);
                if rem > 0 {
                    rem -= 1;
                }
            }
        } else {
            let share = (-net + count - 1) / count;
            for p in w.players.values_mut() {
                p.money -= p.money.min(share);
            }
        }
    }
    ev.push(Event::CityDay { day: w.city.day, net, population: w.city.population });
    advance_event(w, ev);
}

fn advance_event(w: &mut World, ev: &mut Vec<Event>) {
    let day = w.city.day;
    if let Some(event) = &mut w.city.event {
        event.days_left -= 1;
        if event.days_left > 0 {
            return;
        }
        ev.push(Event::CityEventEnded { id: event.id, day });
        w.city.event = None;
        recompute_city(w);
        return;
    }
    let Some(id) = draw_city_event(w, day) else { return };
    let days = id.def().days;
    w.city.event = Some(ActiveEvent { id, since: day, days_left: days });
    ev.push(Event::CityEventStarted { id, day, days });
    recompute_city(w);
}

fn check_milestones(w: &mut World, ev: &mut Vec<Event>) {
    // Measured once, before any is added.
    for def in MILESTONES.0 {
        if reached(w, def.id.0) || !def.needs.iter().all(|r| metric(w, r.metric.0) as f64 >= r.min) {
            continue;
        }
        w.city.reached.push(def.id.0.to_owned());
        ev.push(Event::MilestoneReached { id: Text(def.id.0) });
    }
}

/// One tick of the city.
pub fn tick_city(w: &mut World, ev: &mut Vec<Event>) {
    if w.city.dirty {
        recompute_city(w);
    }
    if w.tick % GROWTH_TICKS == 0 && grow_lots(w, ev) {
        recompute_city(w);
    }
    if w.tick % POPULATION_TICKS == 0 {
        let before = w.city.population;
        move_people(w);
        if w.city.population != before {
            recompute_city(w);
        }
    }
    if w.tick % DAY_TICKS == 0 {
        settle_day(w, ev);
    }
    if w.tick % CITY_REFRESH_TICKS == 0 {
        check_milestones(w, ev);
    }
}
