//! Hustling, guns, and what the law does about it to a player (`world/crime.ts`).

use std::collections::BTreeMap;

use kit::data::Text;

use super::ballistics::{Target, resolve_shot};
use super::helpers::whole;
use super::ids::*;
use super::types::*;

pub const MAX_HP: i64 = 100;
pub const HEAT_MAX: i64 = 100;
pub const HUSTLE_MARKUP: f64 = 1.6;
pub const HUSTLE_HEAT_DEAL: i64 = 2;
pub const HUSTLE_HEAT_PER_UNIT: i64 = 4;
pub const HUSTLE_HEAT_PER_UNIT_CONTRABAND: i64 = 7;
pub const WANTED_HEAT: i64 = 40;
pub const HEAT_DECAY_TICKS: i64 = 50;
pub const HIT_HEAT: i64 = 1;
pub const KILL_HEAT: i64 = 20;
pub const REGEN_DELAY: i64 = 60;
pub const REGEN_TICKS: i64 = 8;
pub const DOWNED_TICKS: i64 = 60;
pub const EQUIP_TICKS: i64 = 6;
pub const ARREST_FINE_PCT: f64 = 15.0;
pub const ARREST_FINE_PCT_PER_HEAT: f64 = 0.25;
pub const DOWNED_FINE_PCT: f64 = 10.0;
pub const DOWNED_FINE_PCT_PER_HEAT: f64 = 0.2;
pub const FINE_FLOOR: f64 = 30.0;
pub const FIGHT_MEMORY_TICKS: i64 = 200;

pub fn hustle_heat(item: ItemId, qty: i64) -> i64 {
    let per = if item.def().contraband { HUSTLE_HEAT_PER_UNIT_CONTRABAND } else { HUSTLE_HEAT_PER_UNIT };
    HUSTLE_HEAT_DEAL.saturating_add(per.saturating_mul(qty))
}

pub fn new_arms() -> Arms {
    Arms {
        equipped: None,
        guns: BTreeMap::new(),
        ready_at: 0,
        reload_done_at: 0,
        last_shot_tick: -1,
        last_hit_tick: -1,
        downed_until: 0,
    }
}

pub fn is_downed(tick: i64, p: &Player) -> bool {
    p.arms.downed_until > tick
}

/// Armed or having just fired: the police shoot rather than arrest.
pub fn fighting_back(tick: i64, p: &Player) -> bool {
    p.arms.equipped.is_some() || (p.arms.last_shot_tick >= 0 && tick - p.arms.last_shot_tick <= FIGHT_MEMORY_TICKS)
}

pub fn add_heat(p: &mut Player, n: i64) {
    p.heat = p.heat.saturating_add(n).clamp(0, HEAT_MAX);
}

/// Before every command: None to carry on.
pub fn gate(tick: i64, p: &Player, kind: &str) -> Refused {
    if !is_downed(tick, p) || !matches!(kind, "move" | "hustle" | "buyWeapon" | "equip" | "shoot" | "reload") {
        return None;
    }
    Some(if kind == "move" { "silent" } else { "downed" })
}

fn gun_of(p: &Player) -> Option<(WeaponId, Gun)> {
    let id = p.arms.equipped?;
    Some((id, *p.arms.guns.get(&id)?))
}

fn start_reload(tick: i64, p: &mut Player, ev: &mut Vec<Event>) -> Refused {
    let Some((id, state)) = gun_of(p) else { return Some("no-weapon") };
    if p.arms.reload_done_at > 0 || state.mag >= id.def().magazine {
        return Some("silent");
    }
    if state.reserve <= 0 {
        return Some("no-ammo");
    }
    p.arms.reload_done_at = tick + id.def().reload_ticks;
    ev.push(Event::Reloading { player_id: p.id.clone(), weapon: id });
    None
}

pub fn hustle(p: &mut Player, item: &str, qty: f64, ev: &mut Vec<Event>) -> Refused {
    let Some((item, qty)) = ItemId::of(item).zip(whole(qty).filter(|&q| q > 0)) else { return Some("bad-amount") };
    let had = p.inventory.get(&item).copied().unwrap_or(0);
    if had < qty {
        return Some("missing-ingredients");
    }
    p.inventory.insert(item, had - qty);
    let earned = ((item.def().price * qty) as f64 * HUSTLE_MARKUP).floor() as i64;
    p.money += earned;
    add_heat(p, hustle_heat(item, qty));
    ev.push(Event::Hustled { player_id: p.id.clone(), item, qty, earned, heat: p.heat });
    None
}

pub fn buy_weapon(p: &mut Player, weapon: &str, ev: &mut Vec<Event>) -> Refused {
    let Some(weapon) = WeaponId::of(weapon) else { return Some("unknown-weapon") };
    let def = weapon.def();
    if let Some(have) = p.arms.guns.get_mut(&weapon) {
        // Owned: buying again is a spare magazine.
        let cap = def.max_mags * def.magazine;
        if have.reserve >= cap {
            return Some("bad-amount");
        }
        if p.money < def.ammo_price {
            return Some("cannot-afford");
        }
        p.money -= def.ammo_price;
        have.reserve = cap.min(have.reserve + def.magazine);
        ev.push(Event::WeaponBought { player_id: p.id.clone(), weapon, price: def.ammo_price, restock: true });
        return None;
    }
    if p.money < def.price {
        return Some("cannot-afford");
    }
    p.money -= def.price;
    p.arms.guns.insert(weapon, Gun { mag: def.magazine, reserve: def.start_mags * def.magazine });
    ev.push(Event::WeaponBought { player_id: p.id.clone(), weapon, price: def.price, restock: false });
    None
}

pub fn equip(tick: i64, p: &mut Player, weapon: Option<&str>, ev: &mut Vec<Event>) -> Refused {
    let weapon = match weapon {
        None => None,
        Some(word) => match WeaponId::of(word).filter(|id| p.arms.guns.contains_key(id)) {
            Some(id) => Some(id),
            None => return Some("no-weapon"),
        },
    };
    p.arms.equipped = weapon;
    p.arms.reload_done_at = 0;
    p.arms.ready_at = p.arms.ready_at.max(tick + EQUIP_TICKS);
    ev.push(Event::Equipped { player_id: p.id.clone(), weapon });
    None
}

pub fn reload(tick: i64, p: &mut Player, ev: &mut Vec<Event>) -> Refused {
    start_reload(tick, p, ev)
}

pub fn shoot(w: &mut World, id: &str, x: f64, z: f64, ev: &mut Vec<Event>) -> Refused {
    let tick = w.tick;
    let p = w.players.get_mut(id)?;
    let Some((weapon, state)) = gun_of(p) else { return Some("no-weapon") };
    if !x.is_finite() || !z.is_finite() {
        return Some("bad-aim");
    }
    if p.arms.reload_done_at > 0 || tick < p.arms.ready_at {
        return Some("silent");
    }
    if state.mag <= 0 {
        return start_reload(tick, p, ev).or(Some("silent"));
    }
    if (x - p.x).abs() < 1e-6 && (z - p.z).abs() < 1e-6 {
        return Some("bad-aim");
    }
    if let Some(gun) = p.arms.guns.get_mut(&weapon) {
        gun.mag -= 1;
    }
    p.arms.ready_at = tick + weapon.def().fire_ticks;
    p.arms.last_shot_tick = tick;
    let from = (p.x, p.z);
    let targets: Vec<Target<i64>> =
        w.officers.iter().map(|o| Target { id: o.id, x: o.mover.x, z: o.mover.z }).collect();
    let r = resolve_shot(w, from, (x, z), weapon, 1.0, 1.0, &targets);
    for &(officer, damage) in &r.hits {
        damage_officer(w, officer, damage, id, ev);
    }
    ev.push(Event::Shot {
        by: ShotBy { kind: Text("player"), id: Shooter::Player(id.to_owned()) },
        fx: from.0,
        fz: from.1,
        tx: r.end_x,
        tz: r.end_z,
        hit: !r.hits.is_empty(),
    });
    None
}

/// A player's bullet found an officer.
pub fn damage_officer(w: &mut World, officer: i64, damage: i64, by_id: &str, ev: &mut Vec<Event>) {
    let Some(at) = w.officers.iter().position(|q| q.id == officer) else { return };
    let tick_target = w.players.contains_key(by_id);
    let o = &mut w.officers[at];
    o.hp -= damage;
    ev.push(Event::OfficerHit { officer_id: o.id, by: by_id.to_owned(), damage, hp: o.hp.max(0) });
    if let Some(by) = w.players.get_mut(by_id) {
        add_heat(by, HIT_HEAT);
    }
    // Whoever shot them is who they come for now.
    if tick_target && o.hp > 0 {
        o.target = Some(by_id.to_owned());
        o.mode = OfficerMode::Hunt;
        o.leave_since = 0;
    }
    if o.hp > 0 {
        return;
    }
    let (id, kind) = (o.id, o.kind);
    w.officers.remove(at);
    let drop = kind.def().drop;
    if let Some(by) = w.players.get_mut(by_id) {
        by.money += drop;
        add_heat(by, KILL_HEAT);
    }
    ev.push(Event::OfficerDown { officer_id: id, by: by_id.to_owned(), drop });
}

/// Everyone hunting this player gives up.
fn stand_down(w: &mut World, player: &str) {
    let tick = w.tick;
    for o in &mut w.officers {
        if o.target.as_deref() != Some(player) || o.mode == OfficerMode::Leave {
            continue;
        }
        o.mode = OfficerMode::Leave;
        o.leave_since = tick;
        o.arrest_at = 0;
    }
}

/// An officer's bullet found a player.
pub fn damage_player(w: &mut World, id: &str, damage: i64, officer: i64, ev: &mut Vec<Event>) {
    let tick = w.tick;
    let Some(p) = w.players.get_mut(id) else { return };
    if is_downed(tick, p) {
        return;
    }
    p.hp = (p.hp - damage).max(0);
    p.arms.last_hit_tick = tick;
    ev.push(Event::PlayerHit { player_id: p.id.clone(), officer_id: officer, damage, hp: p.hp });
    if p.hp > 0 {
        return;
    }
    p.arms.downed_until = tick + DOWNED_TICKS;
    p.arms.reload_done_at = 0;
    let pid = p.id.clone();
    stand_down(w, &pid);
    ev.push(Event::Downed { player_id: pid });
}

/// Take every contraband item carried.
fn confiscate(p: &mut Player) -> Items {
    let taken: Items =
        p.inventory.iter().filter(|(id, n)| **n != 0 && id.def().contraband).map(|(id, n)| (*id, *n)).collect();
    for id in taken.keys() {
        p.inventory.remove(id);
    }
    taken
}

/// A share of the money, never less than the floor, never more than you have, never negative.
fn fine_of(money: i64, pct: f64) -> i64 {
    f64::max(0.0, f64::min(money as f64, f64::max(FINE_FLOOR, ((money as f64 * pct) / 100.0).floor()))) as i64
}

pub fn arrest_fine(money: i64, heat: i64) -> i64 {
    fine_of(money, ARREST_FINE_PCT + ARREST_FINE_PCT_PER_HEAT * heat as f64)
}
pub fn downed_fine(money: i64, heat: i64) -> i64 {
    fine_of(money, DOWNED_FINE_PCT + DOWNED_FINE_PCT_PER_HEAT * heat as f64)
}

/// The cuffs go on.
pub fn arrest(w: &mut World, id: &str, officer: i64, ev: &mut Vec<Event>) {
    let Some(p) = w.players.get_mut(id) else { return };
    let fine = arrest_fine(p.money, p.heat);
    p.money -= fine;
    let confiscated = confiscate(p);
    p.heat = 0;
    let pid = p.id.clone();
    stand_down(w, &pid);
    ev.push(Event::Arrested { player_id: pid, officer_id: officer, fine, confiscated });
}

/// Wake at the meadow.
fn respawn(size: i64, p: &mut Player, ev: &mut Vec<Event>) {
    let mid = size / 2;
    let fine = downed_fine(p.money, p.heat);
    p.money -= fine;
    let confiscated = confiscate(p);
    p.x = mid as f64;
    p.z = mid as f64;
    p.hp = MAX_HP;
    p.heat = 0;
    p.arms.downed_until = 0;
    p.arms.reload_done_at = 0;
    p.arms.last_hit_tick = -1;
    ev.push(Event::Respawned { player_id: p.id.clone(), x: mid, z: mid, fine, confiscated });
}

/// Reloads finish, heat cools, health regrows, the downed get up.
pub fn tick_players(w: &mut World, ev: &mut Vec<Event>) {
    let (tick, size) = (w.tick, w.size);
    for p in w.players.values_mut() {
        if p.arms.downed_until > 0 {
            if tick >= p.arms.downed_until {
                respawn(size, p, ev);
            }
            continue;
        }
        if let Some((id, _)) = gun_of(p)
            && p.arms.reload_done_at > 0
            && tick >= p.arms.reload_done_at
        {
            if let Some(state) = p.arms.guns.get_mut(&id) {
                let moved = (id.def().magazine - state.mag).min(state.reserve);
                state.mag += moved;
                state.reserve -= moved;
            }
            p.arms.reload_done_at = 0;
            ev.push(Event::Reloaded { player_id: p.id.clone(), weapon: id });
        }
        if p.heat > 0 && tick % HEAT_DECAY_TICKS == 0 {
            p.heat = (p.heat - 1).max(0);
        }
        if p.hp < MAX_HP && tick - p.arms.last_hit_tick >= REGEN_DELAY && tick % REGEN_TICKS == 0 {
            p.hp += 1;
        }
    }
}
