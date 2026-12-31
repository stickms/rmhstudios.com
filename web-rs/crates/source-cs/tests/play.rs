//! Movement, shots, grenades and the map's entities, as `movement.test.ts`, `combat.test.ts`, `grenades.test.ts` and
//! `data.test.ts` have them.

mod support;

use source_cs::constants::*;
use source_cs::data::{Category, WeaponTable};
use source_cs::entities::{BombTarget, BuyZone, CsTeamSpawn};
use source_cs::movement::CS_MOVE_PARAMS;
use source_cs::weapons::grenades::{
    AREA_ENTITY, Blast, CsArea, PROJECTILE_ENTITY, flash_players, radius_damage, smoke_blocks_line,
};
use source_cs::world::{CsMode, CsWorld, CsWorldInit, bomb_radius};
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::constants::*;
use source_sim::game::rules::GR_STATE_RND_RUNNING;
use source_sim::game::testworld::{BoxWorld, room_brushes};
use source_sim::game::v::{js, length_2d};
use source_sim::game::weapon::{SLOT_MELEE, SLOT_PDA, SLOT_PDA2, SLOT_PRIMARY};
use source_sim::game::world::Map;
use source_sim::net::event_codec::Value;
use source_sim::types::UserCmd;
use support::*;

fn live(walls: Vec<source_sim::game::testworld::Brush>) -> (Match, i32, i32) {
    let mut m = Match::with(CsMode::De, walls, |s| s.freeze_time = 0.0);
    let (t, ct) = (m.join(CS_TEAM_T), m.join(CS_TEAM_CT));
    m.until_state(GR_STATE_RND_RUNNING);
    (m, t, ct)
}

fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() < by, "{a} is not {b}");
}

/// Runs from the west end; the speed it settles at.
fn run(m: &mut Match, p: i32, buttons: u32) -> f64 {
    let z = m.origin(p).z;
    m.put(p, Vec3::new(-1200.0, 300.0, z), 0.0);
    let cmd = UserCmd { forward_move: 450.0, buttons: IN_FORWARD | buttons, ..Default::default() };
    m.until_with(200, |_| false, |_| vec![(p, cmd)]);
    length_2d(m.w.entity(p).unwrap().velocity)
}

#[test]
fn each_weapon_has_its_speed() {
    let (mut m, p, _) = live(Vec::new());
    m.arm(p, "weapon_ak47");
    near(run(&mut m, p, 0), 215.0, 0.5);
    m.arm(p, "weapon_awp");
    near(run(&mut m, p, 0), 200.0, 0.5);
    m.tick(&[(p, UserCmd { buttons: IN_ATTACK2, ..Default::default() })]);
    near(run(&mut m, p, 0), 100.0, 0.5);
    m.tick(&[(p, UserCmd { weapon_select: 3, ..Default::default() })]);
    near(run(&mut m, p, 0), 250.0, 0.5);
    near(run(&mut m, p, IN_SPEED), 250.0 * CS_WALK_SPEED_FRACTION, 0.5);
    near(run(&mut m, p, IN_DUCK), 250.0 * CS_DUCK_SPEED_FRACTION, 0.5);
}

/// The height of a jump made now.
fn jump(m: &mut Match, p: i32) -> f64 {
    let ground = m.origin(p).z;
    m.tick(&[(p, UserCmd { buttons: IN_JUMP, ..Default::default() })]);
    let mut apex = ground;
    for i in 0..90 {
        if i > 5 && m.p(p).on_ground() {
            break;
        }
        m.tick(&[]);
        apex = js::max(apex, m.origin(p).z);
    }
    apex - ground
}

#[test]
fn a_jump_is_57_units_and_tires() {
    let (mut m, p, _) = live(Vec::new());
    m.run(120);
    let fresh = jump(&mut m, p);
    assert!(fresh > CS_JUMP_HEIGHT - 3.0 && fresh < CS_JUMP_HEIGHT + 0.5, "{fresh}");
    assert!(m.p(p).stamina > 0.0);
    assert!(jump(&mut m, p) < fresh - 2.0);
    m.run(120);
    assert_eq!(m.p(p).stamina, 0.0);
    near(jump(&mut m, p), fresh, 0.5);
}

#[test]
fn a_bunny_hop_is_capped() {
    let (mut m, p, _) = live(Vec::new());
    m.run(30);
    m.w.entity_mut(p).unwrap().velocity = Vec3::new(600.0, 0.0, 0.0);
    m.tick(&[(p, UserCmd { buttons: IN_JUMP, weapon_select: 3, ..Default::default() })]);
    assert!(length_2d(m.w.entity(p).unwrap().velocity) <= 250.0 * CS_BUNNYJUMP_MAX_SPEED_FACTOR + 1.0);
    assert_eq!((CS_MOVE_PARAMS.hull_max.z, CS_MOVE_PARAMS.duck_hull_max.z), (72.0, 54.0));
}

/// A shot at someone 200 units off, `rise` above the eyes; the health left.
fn duel(walls: Vec<source_sim::game::testworld::Brush>, rise: f64) -> (Match, i32) {
    let (mut m, s, v) = live(walls);
    m.arm(s, "weapon_ak47");
    m.put(s, Vec3::new(-900.0, 300.0, 0.03125), 0.0);
    m.put(v, Vec3::new(-700.0, 300.0, 0.03125), 180.0);
    m.run(2);
    m.w.drain_events();
    let pitch = -js::atan2(rise, 200.0) * 180.0 / std::f64::consts::PI;
    m.tick(&[(s, UserCmd { buttons: IN_ATTACK, view_angles: Vec3::new(pitch, 0.0, 0.0), ..Default::default() })]);
    (m, v)
}

#[test]
fn a_shot_to_the_head_kills() {
    let (mut m, v) = duel(Vec::new(), 3.0);
    assert!(!m.w.is_alive(v));
    let deaths = m.events("death");
    assert_eq!(deaths.len(), 1);
    assert_eq!(deaths[0].get("customKill"), Some(&Value::Num(1.0)));
}

#[test]
fn a_bullet_goes_through_wood_and_not_through_concrete() {
    let hurt = |material: &str, thick: f64| {
        let w = wall([-810.0, 200.0, 0.0], [-810.0 + thick, 400.0, 128.0], material);
        let (m, v) = duel(vec![w], -18.0);
        100.0 - m.health(v)
    };
    let wood = hurt("wood/door", 8.0);
    assert!(wood > 0.0 && wood < 36.0, "{wood}");
    assert_eq!(hurt("concrete/wall", 64.0), 0.0);
}

fn blast(m: &mut Match, at: Vec3, by: i32) {
    let b = Blast {
        src: at,
        damage: 99.0,
        radius: 350.0,
        attacker: by,
        weapon_def_index: 44,
        kill_icon: "hegrenade",
        damage_type: 64,
    };
    m.w.with_rules(|w, rules| radius_damage(w, rules, &b));
}

#[test]
fn a_blast_falls_off_and_stops_at_walls() {
    let (mut m, t, ct) = live(Vec::new());
    m.put(ct, Vec3::new(-800.0, 300.0, 0.03125), 0.0);
    let mut hit = |away: f64| {
        m.w.entity_mut(ct).unwrap().health = 100.0;
        blast(&mut m, Vec3::new(-800.0 - away, 300.0, 30.0), t);
        100.0 - m.health(ct)
    };
    let (close, mid, far) = (hit(20.0), hit(150.0), hit(300.0));
    assert!(close > 80.0 && mid < close && far < mid);
    assert_eq!(hit(400.0), 0.0);
    // The crate in the middle covers who stands behind it.
    m.put(ct, Vec3::new(120.0, 0.0, 0.03125), 0.0);
    m.w.entity_mut(ct).unwrap().health = 100.0;
    blast(&mut m, Vec3::new(-120.0, 0.0, 30.0), t);
    assert_eq!(m.health(ct), 100.0);
}

fn area(m: &mut Match, kind: i32, radius: f64, seconds: f64, at: Vec3, owner: i32) -> i32 {
    let now = m.w.curtime;
    let area = Box::new(CsArea::new(kind, radius, now, now + seconds));
    m.w.with_rules(|w, rules| {
        w.spawn_entity_class(rules, AREA_ENTITY, area, |e| {
            e.origin = at;
            e.owner = owner;
        })
    })
}

#[test]
fn a_flash_blinds_who_looks_and_smoke_stops_it() {
    let (mut m, t, ct) = live(Vec::new());
    m.put(t, Vec3::new(-800.0, 300.0, 0.03125), 0.0);
    m.put(ct, Vec3::new(-800.0, 500.0, 0.03125), 180.0);
    let at = Vec3::new(-600.0, 300.0, 64.0);
    flash_players(&mut m.w, at);
    assert!(m.p(t).flash_duration > 4.0);
    assert!(m.p(ct).flash_duration > 0.0 && m.p(ct).flash_duration < m.p(t).flash_duration);
    m.p_mut(t).flash_duration = 0.0;
    area(&mut m, AREA_SMOKE, 100.0, 18.0, Vec3::new(-700.0, 300.0, 0.0), -1);
    flash_players(&mut m.w, at);
    assert_eq!(m.p(t).flash_duration, 0.0);
}

/// Pulls the pin, holds, lets go; the grenade.
fn throw(m: &mut Match, p: i32, buttons: u32, pitch: f64) -> i32 {
    let cmd = |buttons, weapon_select| UserCmd {
        buttons,
        weapon_select,
        view_angles: Vec3::new(pitch, 0.0, 0.0),
        ..Default::default()
    };
    m.tick(&[(p, cmd(0, SLOT_PDA + 1))]);
    m.until_with(80, |_| false, |_| vec![(p, cmd(buttons, 0))]);
    m.tick(&[(p, cmd(0, 0))]);
    let flying = m.w.find_by_classname(PROJECTILE_ENTITY);
    assert_eq!(flying.len(), 1);
    flying[0]
}

#[test]
fn a_smoke_blooms_where_it_rests_and_blocks_sight() {
    let (mut m, t, _) = live(Vec::new());
    m.give(t, "weapon_smokegrenade").unwrap();
    m.put(t, Vec3::new(-900.0, 0.0, 0.03125), 0.0);
    let g = throw(&mut m, t, IN_ATTACK, -10.0);
    assert!(m.w.entity(g).unwrap().velocity.x > 400.0);
    m.until(66 * 8, |m| !m.w.find_by_classname(AREA_ENTITY).is_empty()).expect("it blooms");
    let smoke = m.w.find_by_classname(AREA_ENTITY)[0];
    let c = m.origin(smoke);
    let line = |dy: f64| {
        let at = |dx: f64| Vec3::new(c.x + dx, c.y + dy, c.z + 40.0);
        smoke_blocks_line(&m.w, at(-400.0), at(400.0))
    };
    assert!(line(0.0) && !line(600.0));
    let born = m.w.curtime;
    m.until(66 * 30, |m| m.w.entity(smoke).is_none()).expect("it goes");
    near(m.w.curtime - born, SMOKE_DURATION, 0.6);
}

#[test]
fn a_lob_is_slower_than_a_throw() {
    let speed = |buttons: u32| {
        let (mut m, t, _) = live(Vec::new());
        m.give(t, "weapon_hegrenade").unwrap();
        m.put(t, Vec3::new(-900.0, 0.0, 0.03125), 0.0);
        let g = throw(&mut m, t, buttons, 0.0);
        m.w.entity(g).unwrap().velocity.length()
    };
    let (full, medium, lob) = (speed(IN_ATTACK), speed(IN_ATTACK | IN_ATTACK2), speed(IN_ATTACK2));
    assert!(full > medium && medium > lob, "{full} {medium} {lob}");
}

#[test]
fn a_fire_burns_until_a_smoke_lands_on_it() {
    let (mut m, t, ct) = live(Vec::new());
    m.put(ct, Vec3::new(600.0, 300.0, 0.03125), 0.0);
    let fire = area(&mut m, AREA_FIRE, 150.0, INFERNO_FLAME_LIFETIME, Vec3::new(600.0, 300.0, 0.0), t);
    m.run(67);
    let burnt = 100.0 - m.health(ct);
    assert!((30.0..=50.0).contains(&burnt), "{burnt}");
    area(&mut m, AREA_SMOKE, 144.0, 18.0, Vec3::new(620.0, 300.0, 0.0), t);
    m.run(4);
    assert!(m.w.entity(fire).is_none());
}

#[test]
fn a_pouch_holds_four() {
    let (mut m, t, _) = live(Vec::new());
    assert!(m.give(t, "weapon_flashbang").is_some());
    assert!(m.give(t, "weapon_flashbang").is_some());
    assert!(m.give(t, "weapon_flashbang").is_none());
    assert!(m.give(t, "weapon_molotov").is_some());
    assert!(m.give(t, "weapon_incgrenade").is_none());
    assert!(m.give(t, "weapon_hegrenade").is_some());
    assert!(m.give(t, "weapon_decoy").is_none());
    assert_eq!(m.p(t).weapons[SLOT_PDA as usize].as_ref().unwrap().pouch().unwrap().total(), 4);
}

// ── Data and the map ─────────────────────────────────────────────────────

#[test]
fn the_item_document_is_read() {
    let t = weapon_table();
    let ak = t.get("ak47").unwrap();
    assert_eq!((ak.category, ak.slot, ak.team), (Category::Rifle, SLOT_PRIMARY, CS_TEAM_T));
    assert_eq!((ak.price, ak.damage, ak.clip_size, ak.max_speed), (2700.0, 36.0, 30, 215.0));
    assert_eq!((ak.reload_time, ak.recoil_seed), (2.43, 223.0));
    assert_eq!(t.get("knife").unwrap().slot, SLOT_MELEE);
    assert_eq!(t.get("c4").unwrap().slot, SLOT_PDA2);
    assert!(t.get("nova").unwrap().reloads_singly);
    assert!(t.get("awp").unwrap().inaccuracy_alt.stand < t.get("awp").unwrap().inaccuracy.stand);
    assert_eq!(t.gear["item_assaultsuit"].price, 1000.0);
    // Attribute by attribute: the item, its old script, a default.
    let old = r#"{"items":{"weapon_test":{"defindex":999,"visuals":{"weapon_type":"Pistol"},
        "attributes":{"damage":{"value":"42"}}}},
        "scripts":{"weapon_test":{"maxplayerspeed":"230","weaponprice":"500","clip_size":"15"}}}"#;
    let w = WeaponTable::from_json(old).unwrap().get("test").unwrap().clone();
    assert_eq!((w.damage, w.max_speed, w.price, w.clip_size, w.kill_award), (42.0, 230.0, 500.0, 15, 300.0));
    assert!(WeaponTable::from_json("{}").is_err());
}

#[test]
fn the_maps_entities_are_counter_strikes() {
    let entity = |props: &[(&str, &str)]| BspEntity {
        props: props.iter().map(|p| (p.0.to_string(), p.1.to_string())).collect(),
    };
    let zone = [("mins", "-64 -64 0"), ("maxs", "64 64 64")];
    let mut buy = vec![("classname", "func_buyzone"), ("TeamNum", "3")];
    buy.extend(zone);
    let mut site = vec![("classname", "func_bomb_target")];
    site.extend(zone);
    let w = CsWorld::new(CsWorldInit {
        map: Map::Still(Box::new(BoxWorld::new(room_brushes(1024.0, 512.0, 64.0)))),
        entities: vec![
            entity(&[("classname", "worldspawn")]),
            entity(&[("classname", "info_player_terrorist")]),
            entity(&[("classname", "info_player_counterterrorist")]),
            entity(&[("classname", "info_map_parameters"), ("bombradius", "650")]),
            entity(&buy),
            entity(&site),
        ],
        mode: CsMode::De,
        weapons: weapon_table(),
        settings: &|_| {},
        options: Default::default(),
    });
    let one = |class: &str| w.find_by_classname(class)[0];
    for (class, team) in [("info_player_terrorist", CS_TEAM_T), ("info_player_counterterrorist", CS_TEAM_CT)] {
        assert!(w.class::<CsTeamSpawn>(one(class)).is_some());
        assert_eq!(w.entity(one(class)).unwrap().team, team);
    }
    assert!(w.class::<BuyZone>(one("func_buyzone")).is_some());
    assert!(w.class::<BombTarget>(one("func_bomb_target")).is_some());
    assert_eq!(bomb_radius(&w), 650.0);
    assert_eq!(w.find_by_classname("cs_gamerules").len(), 1);
}
