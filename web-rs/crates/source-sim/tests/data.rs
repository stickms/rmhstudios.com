//! The data tables and formulas (`data/data.test.ts`, and `traces/data.ts` for the numbers).

mod support;

use source_sim::Vec3;
use source_sim::game::damage_info::{CRIT_FULL, CRIT_MINI, CRIT_NONE};
use source_sim::game::data::*;
use source_sim::game::movement::{ALL_CLASSES, CLASS_EYE_HEIGHT, CLASS_MAX_HEALTH, CLASS_MAX_SPEED};
use support::*;

#[test]
fn formulas_are_the_typescripts() {
    for (i, c) in list(&fixture("data")).iter().enumerate() {
        let n = |k: &str| num(&c[k]);
        let input = &c["input"];
        let v = |k: &str| num(&input[k]);
        let got = [
            apply_distance_and_crit(&DistanceModInput {
                damage: v("damage"),
                distance: v("distance"),
                damage_type: v("damageType") as u32,
                weapon_id: v("weaponId") as i32,
                crit: [CRIT_NONE, CRIT_MINI, CRIT_FULL][v("crit") as usize],
                optimal_distance: input["optimal"].as_f64(),
                random01: None,
            }),
            radius_damage_at(v("damage"), n("radius"), v("distance") / 8.0, v("damageType") as u32),
            table_damage_force(Vec3::new(48.0, 48.0, n("z")), v("damage"), 9.0),
            table_fall_damage(n("fallSpeed"), n("hp"), n("roll")),
            crit_chance_multiplier(v("distance") / 2.0),
            rapid_fire_crit_start_chance(n("roll") * 5.0),
            simple_spline_remap_val_clamped(n("roll"), 0.2, 0.8, -5.0, 9.0),
            medic_regen_per_tick(n("since"), n("roll") > 0.5),
            max_buffed_health(n("hp")),
            building_max_health(n("base"), n("level") as i32),
        ];
        assert_eq!(got.to_vec(), nums(&c["out"]), "case {i}");
    }
}

#[test]
fn the_tables_load_and_agree() {
    assert_eq!(CLASS_DATA.len(), 9);
    for cls in ALL_CLASSES {
        let c = &CLASS_DATA[&cls];
        let i = cls as usize;
        assert_eq!(
            (c.max_speed, c.max_health, c.view_offset_z),
            (CLASS_MAX_SPEED[i], CLASS_MAX_HEALTH[i], CLASS_EYE_HEIGHT[i])
        );
        for &defindex in c.default_loadout.values() {
            assert!(STOCK_ITEMS.contains_key(&defindex) || STOCK_WEAPONS.contains_key(&defindex), "{defindex}");
        }
    }
    for weapon in STOCK_WEAPONS.values() {
        for entry in weapon.per_class.values() {
            let script = &WEAPON_SCRIPTS[&entry.script_name];
            assert_eq!(TF_WEAPON_IDS[&script.weapon_id_name], script.weapon_id);
            assert!(PROJECTILE_TYPES.contains(&script.primary.projectile.as_str()));
        }
    }
    assert!(UNLOCK_WEAPON_SCRIPTS.values().all(|s| s.base.as_deref().is_some_and(|b| WEAPON_SCRIPTS.contains_key(b))));
    assert_eq!(OBJECT_INFO.len(), 4);
    assert!(!UPGRADEABLE_STOCK_ALIASES.is_empty());
    assert!(find_tf2_map("ctf_2fort").is_some() && find_tf2_map("itemtest").is_none());
    assert!(find_tf2_local_map("itemtest").is_some());
    assert_eq!(weapon_script_for(18, "soldier").map(|s| s.script_name.as_str()), Some("tf_weapon_rocketlauncher"));
}
