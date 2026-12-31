//! Laying roads, painting zones, placing utilities, claiming milestones, the tax rate (`world/city-commands.ts`).

use kit::data::Text;

use super::agents::agent_on_tile;
use super::city::{utility_unlocked, zone_unlocked};
use super::city_cells::*;
use super::helpers::{building_at, in_bounds, index, player_on, spot, whole};
use super::ids::*;
use super::types::*;

pub const ROAD_COST: i64 = 3;
pub const ROAD_REFUND: i64 = 1;
pub const ROAD_RUN_MAX: f64 = 48.0;
pub const ZONE_BRUSH_MAX: f64 = 256.0;
pub const MIN_TAX_RATE: i64 = 0;
pub const MAX_TAX_RATE: i64 = 20;

/// Why a tile cannot take something new.
fn blocked_reason(w: &World, x: f64, z: f64) -> Result<Tile, &'static str> {
    let t = spot(w, x, z).ok_or("out-of-bounds")?;
    let terrain = w.terrain[index(w, t.x, t.z)];
    if terrain != TerrainKind::Grass && terrain != TerrainKind::Sand {
        return Err("bad-terrain");
    }
    if building_at(w, t.x, t.z).is_some() {
        return Err("occupied");
    }
    Ok(t)
}

/// The tiles of a straight run.
fn run_tiles(x: f64, z: f64, x2: Option<f64>, z2: Option<f64>) -> Result<Vec<(f64, f64)>, &'static str> {
    let (x2, z2) = match (x2, z2) {
        (None, None) => return Ok(vec![(x, z)]),
        (Some(x2), Some(z2)) => (x2, z2),
        _ => return Err("bad-shape"),
    };
    if x != x2 && z != z2 {
        return Err("bad-shape");
    }
    let len = (x2 - x).abs().max((z2 - z).abs()) + 1.0;
    if !len.is_finite() || len > ROAD_RUN_MAX {
        return Err("bad-amount");
    }
    let sign = |d: f64| {
        if d > 0.0 {
            1.0
        } else if d < 0.0 {
            -1.0
        } else {
            0.0
        }
    };
    let (sx, sz) = (sign(x2 - x), sign(z2 - z));
    Ok((0..len as i64).map(|k| (x + sx * k as f64, z + sz * k as f64)).collect())
}

/// The tiles of a rectangular brush stroke, corners in any order.
fn rect_tiles(x: f64, z: f64, x2: Option<f64>, z2: Option<f64>) -> Result<Vec<(i64, i64)>, &'static str> {
    let (x, z, x2, z2) = (whole(x), whole(z), whole(x2.unwrap_or(x)), whole(z2.unwrap_or(z)));
    let (Some(x), Some(z), Some(x2), Some(z2)) = (x, z, x2, z2) else { return Err("out-of-bounds") };
    let (x0, x1, z0, z1) = (x.min(x2), x.max(x2), z.min(z2), z.max(z2));
    if ((x1 as f64 - x0 as f64) + 1.0) * ((z1 as f64 - z0 as f64) + 1.0) > ZONE_BRUSH_MAX {
        return Err("bad-amount");
    }
    Ok((z0..=z1).flat_map(|z| (x0..=x1).map(move |x| (x, z))).collect())
}

fn player<'a>(w: &'a mut World, id: &str) -> Option<&'a mut Player> {
    w.players.get_mut(id)
}

/// Lay road along a run; it stops at the first tile that cannot take one.
pub fn place_road(
    w: &mut World,
    id: &str,
    (x, z): (f64, f64),
    (x2, z2): (Option<f64>, Option<f64>),
    ev: &mut Vec<Event>,
) -> Refused {
    let tiles = match run_tiles(x, z, x2, z2) {
        Ok(tiles) => tiles,
        Err(why) => return Some(why),
    };
    let mut placed = 0;
    let mut fail = None;
    for (x, z) in tiles {
        let t = match blocked_reason(w, x, z) {
            Ok(t) => t,
            Err(why) => {
                fail = Some(why);
                break;
            }
        };
        let i = index(w, t.x, t.z);
        let cell = w.city.cells[i];
        if cell_road(cell) {
            continue;
        }
        if cell_level(cell) > 0 || cell_utility(cell).is_some() {
            fail = Some("occupied");
            break;
        }
        let p = player(w, id)?;
        if p.money < ROAD_COST {
            fail = Some("cannot-afford");
            break;
        }
        p.money -= ROAD_COST;
        w.city.cells[i] = CELL_ROAD;
        w.city.road_count += 1;
        placed += 1;
    }
    if placed == 0 {
        return fail;
    }
    w.city.dirty = true;
    ev.push(Event::RoadsLaid { player_id: id.to_owned(), count: placed, cost: placed * ROAD_COST });
    None
}

pub fn remove_road(
    w: &mut World,
    id: &str,
    (x, z): (f64, f64),
    (x2, z2): (Option<f64>, Option<f64>),
    ev: &mut Vec<Event>,
) -> Refused {
    let tiles = match run_tiles(x, z, x2, z2) {
        Ok(tiles) => tiles,
        Err(why) => return Some(why),
    };
    let mut removed = 0;
    for (x, z) in tiles {
        let Some(t) = spot(w, x, z) else {
            if removed == 0 {
                return Some("out-of-bounds");
            }
            break;
        };
        let i = index(w, t.x, t.z);
        if !cell_road(w.city.cells[i]) {
            continue;
        }
        w.city.cells[i] = 0;
        w.city.road_count -= 1;
        player(w, id)?.money += ROAD_REFUND;
        removed += 1;
    }
    if removed == 0 {
        return Some("nothing-there");
    }
    w.city.dirty = true;
    ev.push(Event::RoadsRemoved { player_id: id.to_owned(), count: removed, refund: removed * ROAD_REFUND });
    None
}

/// Paint a zone over open grass; painting stops when the money does.
pub fn zone(
    w: &mut World,
    id: &str,
    zone: ZoneId,
    (x, z): (f64, f64),
    (x2, z2): (Option<f64>, Option<f64>),
    ev: &mut Vec<Event>,
) -> Refused {
    if !zone_unlocked(w, zone) {
        return Some("locked");
    }
    let tiles = match rect_tiles(x, z, x2, z2) {
        Ok(tiles) => tiles,
        Err(why) => return Some(why),
    };
    let cost = zone.def().cost;
    let mut painted = 0;
    let mut fail = None;
    for (x, z) in tiles {
        if !in_bounds(w, x, z) {
            fail = fail.or(Some("out-of-bounds"));
            continue;
        }
        let i = index(w, x, z);
        if w.terrain[i] != TerrainKind::Grass {
            fail = fail.or(Some("bad-terrain"));
            continue;
        }
        let cell = w.city.cells[i];
        if building_at(w, x, z).is_some()
            || cell_road(cell)
            || cell_utility(cell).is_some()
            || cell_level(cell) > 0
            || cell_zone(cell) == Some(zone)
        {
            fail = fail.or(Some("occupied"));
            continue;
        }
        let p = player(w, id)?;
        if p.money < cost {
            fail = fail.or(Some("cannot-afford"));
            break;
        }
        p.money -= cost;
        w.city.cells[i] = zone_cell(zone);
        painted += 1;
    }
    if painted == 0 {
        return fail.or(Some("nothing-there"));
    }
    w.city.dirty = true;
    ev.push(Event::Zoned { player_id: id.to_owned(), zone, count: painted, cost: painted * cost });
    None
}

/// Clear zoning. An empty zone is refunded half; a developed lot is torn down for nothing.
pub fn unzone(
    w: &mut World,
    id: &str,
    (x, z): (f64, f64),
    (x2, z2): (Option<f64>, Option<f64>),
    ev: &mut Vec<Event>,
) -> Refused {
    let tiles = match rect_tiles(x, z, x2, z2) {
        Ok(tiles) => tiles,
        Err(why) => return Some(why),
    };
    let mut cleared = 0;
    for (x, z) in tiles {
        if !in_bounds(w, x, z) {
            continue;
        }
        let i = index(w, x, z);
        let Some(zoned) = cell_zone(w.city.cells[i]) else { continue };
        if cell_level(w.city.cells[i]) == 0 {
            player(w, id)?.money += zoned.def().cost / 2;
        }
        w.city.cells[i] = 0;
        cleared += 1;
    }
    if cleared == 0 {
        return Some("nothing-there");
    }
    w.city.dirty = true;
    ev.push(Event::Unzoned { player_id: id.to_owned(), count: cleared });
    None
}

pub fn place_utility(w: &mut World, id: &str, kind: &str, x: f64, z: f64, ev: &mut Vec<Event>) -> Refused {
    let Some(kind) = UtilityId::of(kind) else { return Some("nothing-there") };
    let def = kind.def();
    if !utility_unlocked(w, kind) {
        return Some("locked");
    }
    let t = match blocked_reason(w, x, z) {
        Ok(t) => t,
        Err(why) => return Some(why),
    };
    let i = index(w, t.x, t.z);
    let cell = w.city.cells[i];
    if cell_road(cell) || cell_utility(cell).is_some() || cell_level(cell) > 0 {
        return Some("occupied");
    }
    if player_on(w, t.x, t.z) || agent_on_tile(w, t.x, t.z) {
        return Some("occupied");
    }
    if def.needs_shore
        && ![(0, -1), (1, 0), (0, 1), (-1, 0)].iter().any(|(dx, dz)| {
            in_bounds(w, t.x + dx, t.z + dz) && w.terrain[index(w, t.x + dx, t.z + dz)] == TerrainKind::Water
        })
    {
        return Some("no-shore");
    }
    let p = player(w, id)?;
    if p.money < def.cost {
        return Some("cannot-afford");
    }
    p.money -= def.cost;
    w.city.cells[i] = utility_cell(kind);
    w.city.dirty = true;
    ev.push(Event::UtilityPlaced { player_id: id.to_owned(), kind, x: t.x, z: t.z });
    None
}

pub fn remove_utility(w: &mut World, id: &str, x: f64, z: f64, ev: &mut Vec<Event>) -> Refused {
    let Some(t) = spot(w, x, z) else { return Some("out-of-bounds") };
    let i = index(w, t.x, t.z);
    let Some(kind) = cell_utility(w.city.cells[i]) else { return Some("nothing-there") };
    player(w, id)?.money += kind.def().cost / 2;
    w.city.cells[i] = 0;
    w.city.dirty = true;
    ev.push(Event::UtilityRemoved { player_id: id.to_owned(), x: t.x, z: t.z });
    None
}

/// The first player to claim a reached milestone gets its reward.
pub fn claim_milestone(w: &mut World, id: &str, milestone: &str, ev: &mut Vec<Event>) -> Refused {
    let Some(def) = super::data::milestone(milestone) else { return Some("unknown-milestone") };
    if !w.city.reached.iter().any(|m| m == def.id.0) {
        return Some("not-reached");
    }
    if w.city.claimed.iter().any(|m| m == def.id.0) {
        return Some("already-claimed");
    }
    w.city.claimed.push(def.id.0.to_owned());
    let p = player(w, id)?;
    p.money += def.reward;
    let mut skin = None;
    if let Some(reward) = def.reward_skin.and_then(|s| SkinId::of(s.0))
        && !p.owned_skins.contains(&reward)
    {
        p.owned_skins.push(reward);
        skin = Some(reward);
    }
    ev.push(Event::MilestoneClaimed { player_id: id.to_owned(), id: Text(def.id.0), reward: def.reward, skin });
    None
}

/// The rate is the town's: any player may change it.
pub fn set_tax_rate(w: &mut World, id: &str, rate: f64, ev: &mut Vec<Event>) -> Refused {
    let Some(rate) = whole(rate).filter(|r| (MIN_TAX_RATE..=MAX_TAX_RATE).contains(r)) else {
        return Some("bad-amount");
    };
    let from = w.city.tax_rate;
    if rate == from {
        return None;
    }
    w.city.tax_rate = rate;
    w.city.dirty = true;
    ev.push(Event::TaxRateSet { player_id: id.to_owned(), rate, from });
    None
}
