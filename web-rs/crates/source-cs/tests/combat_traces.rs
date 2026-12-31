//! What stands alone, against the TypeScript (`traces/combat.ts`): the same generator draws the arguments of both, and
//! every thousand answers leave a hash.

mod support;

use serde_json::Value as Json;
use source_cs::combat::{self, AccuracyState, AimPunch};
use source_cs::data::{WeaponInfo, WeaponTable};
use source_cs::economy::{self, BuyContext, BuyItem};
use source_cs::weapons::{bullets::shot_direction, grenades::flash_amount, knife::is_behind};
use source_cs::{constants::*, math, movement};
use source_sim::Vec3;
use source_sim::game::v::js;
use source_sim::random::UniformRandomStream;
use std::sync::{Arc, LazyLock};
use support::*;

static RECORDED: LazyLock<Json> = LazyLock::new(|| fixture("combat"));
const HITGROUPS: [i32; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 10];

fn blocks(name: &str, seed: u32, mut answer: impl FnMut(&mut Rng) -> Vec<f64>) {
    let mut r = Rng::new(seed);
    let recorded = nums(&RECORDED[name]);
    assert!(recorded.len() >= 60);
    for (at, want) in recorded.iter().enumerate() {
        let mut h = SEED;
        for _ in 0..1000 {
            h = hash_from(&answer(&mut r), h);
        }
        assert_eq!(f64::from(h), *want, "{name}: one of the thousand from {}", at * 1000);
    }
}

fn info_hash(w: &WeaponInfo) -> f64 {
    let grenade = w.grenade.map_or("", |g| g.name());
    let names = [&w.name, &w.short, w.category.name(), &w.view_model, &w.world_model, &w.shot_sound, grenade];
    let mut n: Vec<f64> = names.iter().map(|s| hash_string(s)).collect();
    let flag = |b: bool| f64::from(u8::from(b));
    n.extend([f64::from(w.defindex), f64::from(w.slot), w.price, w.kill_award, f64::from(w.team), w.damage, w.range]);
    n.extend([w.range_modifier, f64::from(w.bullets), w.penetration, w.armor_ratio, w.cycle_time, w.cycle_time_alt]);
    n.extend([flag(w.full_auto), f64::from(w.clip_size), f64::from(w.reserve_max), w.max_speed, w.max_speed_alt]);
    n.extend([w.spread, w.spread_alt]);
    for i in [&w.inaccuracy, &w.inaccuracy_alt] {
        n.extend([i.stand, i.crouch, i.moving, i.jump, i.land, i.ladder, i.fire]);
    }
    n.extend([w.recovery_stand, w.recovery_crouch]);
    for r in [&w.recoil, &w.recoil_alt] {
        n.extend([r.angle, r.angle_variance, r.magnitude, r.magnitude_variance]);
    }
    n.extend([w.recoil_seed, f64::from(w.zoom_levels)]);
    n.extend(w.zoom_fov);
    n.extend(w.zoom_time);
    n.extend([w.flinch_large, w.flinch_small, w.tracer_frequency, w.reload_time, flag(w.reloads_singly)]);
    n.extend([w.deploy_time, flag(w.has_silencer)]);
    n.extend(w.recoil_tables.iter().flat_map(|t| t.iter().map(|&v| f64::from(v))));
    hash(&n)
}

fn table_hash(t: &WeaponTable) -> f64 {
    let mut n: Vec<f64> = t.weapons.iter().map(|w| info_hash(w)).collect();
    for d in 0..1000 {
        if let Some(w) = t.by_defindex(d) {
            n.extend([f64::from(d), hash_string(&w.name)]);
        }
    }
    let mut gear: Vec<_> = t.gear.iter().collect();
    gear.sort_by_key(|g| g.0);
    n.extend(gear.iter().flat_map(|(name, g)| [hash_string(name), g.price, f64::from(g.team)]));
    hash(&n)
}

#[test]
fn weapon_data() {
    assert_eq!(table_hash(&weapon_table()), num(&RECORDED["weapons"]));
    for (i, d) in list(&RECORDED["documents"]).iter().enumerate() {
        let text = d[0].as_str().unwrap();
        assert_eq!(table_hash(&WeaponTable::from_json(text).unwrap()), num(&d[1]), "document {i}: {text}");
    }
}

#[test]
fn math_is_nodes() {
    blocks("math", 1, |r| {
        let mut out = vec![
            math::exp(r.float(-40.0, 40.0)),
            math::exp(r.float(-1.0, 1.0)),
            math::exp(-r.float(0.0, 800.0)),
            math::pow(r.float(0.0, 1.2), r.float(0.0, 20.0)),
            math::pow(r.float(0.0, 100.0), r.float(-5.0, 5.0)),
        ];
        let mut wide = || r.float(-1.0, 1.0) * 2f64.powi(r.int(-70, 70));
        let (y, x) = (wide(), wide());
        out.push(js::atan2(y, x));
        out.push(js::atan2(r.float(-3000.0, 3000.0), r.float(-3000.0, 3000.0)));
        out
    });
}

fn weapons() -> (Arc<WeaponTable>, Vec<Arc<WeaponInfo>>) {
    let table = weapon_table();
    let infos = table.weapons.clone();
    (table, infos)
}

#[test]
fn armour_and_range() {
    let (_, infos) = weapons();
    blocks("armor", 2, |r| {
        let (damage, group) = (r.float(0.0, 400.0), r.pick(&HITGROUPS));
        let some = r.num(0, 100);
        let armor = r.pick(&[0.0, some, 100.0]);
        let helmet = r.chance(0.5);
        let o = combat::apply_armor(damage, group, armor, helmet, r.float(0.2, 2.5));
        let w = r.pick(&infos);
        let multiplier = combat::hit_group_multiplier(r.pick(&HITGROUPS));
        let far = combat::range_damage(w.damage, w.range_modifier, r.float(0.0, 8192.0));
        vec![o.health, o.armor, multiplier, far]
    });
}

#[test]
fn accuracy_and_shots() {
    let (_, infos) = weapons();
    blocks("accuracy", 3, |r| {
        let w = r.pick(&infos);
        let zoomed = r.chance(0.4);
        let s = AccuracyState {
            on_ground: r.chance(0.8),
            ducked: r.chance(0.3),
            speed: r.float(0.0, 350.0),
            weapon_speed: r.pick(&[0.0, w.max_speed, w.max_speed_alt]),
            zoomed,
            penalty: r.float(0.0, 60.0),
        };
        let inaccuracy = combat::inaccuracy(&w, &s);
        let pellets = r.int(1, 9) as usize;
        let mut stream = UniformRandomStream::new(r.int(0, 1 << 30));
        let offsets = combat::shot_offsets(&mut stream, inaccuracy, w.spread, pellets);
        let angles = Vec3::new(r.float(-89.0, 89.0), r.float(-180.0, 180.0), 0.0);
        let d = shot_direction(angles, offsets[0]);
        let mut out = vec![inaccuracy, combat::recover_penalty(s.penalty, &w, s.ducked, r.pick(&[0.015, 0.1]))];
        out.extend(offsets.iter().flatten());
        out.extend([d.x, d.y, d.z]);
        out
    });
}

#[test]
fn recoil() {
    let (_, infos) = weapons();
    blocks("recoil", 4, |r| {
        let w = r.pick(&infos);
        let mut punch = AimPunch {
            x: r.float(-20.0, 5.0),
            y: r.float(-10.0, 10.0),
            vx: r.float(-60.0, 5.0),
            vy: r.float(-30.0, 30.0),
        };
        if r.chance(0.2) {
            (punch.vx, punch.vy) = (0.0, 0.0);
        }
        let zoomed = r.chance(0.5);
        punch.kick(combat::recoil_table(&w, zoomed), r.float(-1.0, 200.0));
        let mut out = Vec::new();
        for _ in 0..4 {
            punch.decay(0.015);
            out.extend([punch.x, punch.y, punch.vx, punch.vy]);
        }
        out
    });
}

#[test]
fn through_walls() {
    const MATERIALS: [&str; 13] = [
        "wood/crate",
        "Glass/WINDOW",
        "metal/door",
        "concrete/wall",
        "plaster/wall",
        "dirt/ground",
        "",
        "metal/grate",
        "cs_dust/sand_brick",
        "vent",
        "unknown",
        "nature/rock",
        "props/carpet",
    ];
    blocks("walls", 5, |r| {
        let m = r.pick(&MATERIALS);
        let power = r.pick(&[0.0, 0.5, 1.0, 2.0, 2.5]);
        let depth = combat::penetration_depth(power, m);
        let left = combat::damage_after_penetration(r.float(0.0, 120.0), r.float(0.0, 80.0), depth);
        vec![combat::material_penetration(m), depth, f64::from(combat::max_penetrations(power)), left]
    });
}

#[test]
fn stamina_and_speed() {
    blocks("movement", 6, |r| {
        let s = r.float(0.0, 100.0);
        let land = movement::stamina_after_land(s, r.float(-100.0, 1200.0));
        let (weapon, walking) = (r.float(0.0, 400.0), r.chance(0.5));
        let speed = movement::max_speed(weapon, walking, r.float(-0.2, 1.2), s);
        vec![
            movement::stamina_scale(s),
            movement::stamina_after_jump(s, CS_JUMP_IMPULSE),
            land,
            movement::stamina_recover(s, 0.015),
            speed,
            movement::fall_damage(r.float(0.0, 1500.0)),
        ]
    });
}

#[test]
fn money_and_buying() {
    let (table, infos) = weapons();
    let mut names: Vec<String> = infos.iter().map(|w| w.short.clone()).collect();
    names.extend(infos.iter().map(|w| w.name.clone()));
    let more = [
        "vest",
        "Kevlar",
        "vesthelm",
        "assaultsuit",
        "defuser",
        "defusekit",
        "m4a4",
        "usp",
        "p2000",
        "incendiary",
        " smoke ",
        "flash",
        "HE",
        "nonsense",
        "item_kevlar",
        "item_defuser",
        "",
    ];
    names.extend(more.map(String::from));
    let or_none = |f: fn(&WeaponInfo) -> &String| -> Vec<String> {
        std::iter::once(String::new()).chain(infos.iter().map(|w| f(w).clone())).collect()
    };
    let (long, short) = (or_none(|w| &w.name), or_none(|w| &w.short));
    blocks("money", 7, |r| {
        let team = r.pick(&[2, 3]);
        let reason = r.pick(&[1, 7, 8, 9, 10, 12, 0]);
        let streak = r.num(-1, 9);
        let alive = r.chance(0.5);
        let planted = r.chance(0.5);
        let carried = r.pick(&long);
        let full = r.pick(&short);
        let cx = BuyContext {
            alive: r.chance(0.9),
            team,
            money: r.num(0, 6000),
            in_buy_zone: r.chance(0.9),
            buy_time: r.chance(0.9),
            free: r.chance(0.1),
            armor: r.pick(&[0.0, 50.0, 100.0]),
            helmet: r.chance(0.5),
            defuser: r.chance(0.5),
            slot_weapon: &|_| carried.clone(),
            can_carry: &|kind| kind != full,
        };
        let bought = match economy::check_buy(&table, &r.pick(&names), &cx) {
            Ok((item, price)) => {
                let (kind, name, helmet) = match &item {
                    BuyItem::Weapon(w) => ("weapon", w.name.as_str(), false),
                    BuyItem::Armor { helmet } => ("armor", "", *helmet),
                    BuyItem::Defuser => ("defuser", "", false),
                };
                vec![1.0, price, hash_string(kind), hash_string(name), f64::from(u8::from(helmet))]
            }
            Err(why) => vec![0.0, hash_string(&why)],
        };
        let mut out = vec![
            economy::loss_bonus(streak),
            economy::win_reward(reason),
            economy::loss_reward(team, streak, reason, alive, planted),
            economy::kill_reward(&table, r.int(-1, 60)),
        ];
        out.extend(bought);
        out
    });
}

#[test]
fn flashes_and_backs() {
    let at = |r: &mut Rng| Vec3::new(r.float(-900.0, 900.0), r.float(-900.0, 900.0), r.float(0.0, 200.0));
    blocks("looks", 8, |r| {
        let v = at(r);
        let len = js::hypot(&[v.x, v.y, v.z]);
        let f = Vec3::new(v.x / len, v.y / len, v.z / len);
        let flash = flash_amount(at(r), f, at(r));
        let (a, b) = (at(r), at(r));
        vec![flash, f64::from(u8::from(is_behind(a, b, r.float(-180.0, 180.0))))]
    });
}
