//! The player's record (`NET_CS_PLAYER`), and a predicting client's way back from it.

use super::think::sync_from_move;
use super::*;
use crate::world::cs;
use source_sim::game::movement::MoveAttributes;
use source_sim::game::v::js;

/// The movement state by its `mv_*` names. `base_velocity` is the entity's.
macro_rules! move_fields {
    (num: $($n:literal $f:ident $t:ty),*; bool: $($b:literal $g:ident),*; vec: $($v:literal $h:ident),*;) => {
        fn move_field(m: &MoveState, name: &str) -> NetValue {
            if let Some((field, axis)) = name.split_once('_') {
                let v = match field {
                    $($v => m.$h,)*
                    _ => return NetValue::Num(0.0),
                };
                return NetValue::Num(v.get(axis_of(axis)));
            }
            match name {
                $($n => NetValue::Num(m.$f as f64),)*
                $($b => NetValue::Bool(m.$g),)*
                "surfaceName" => NetValue::Str(m.surface_name.as_deref().unwrap_or("").into()),
                _ => NetValue::Num(0.0),
            }
        }

        fn read_move_state(m: &mut MoveState, field: &dyn Fn(&str) -> NetValue) {
            $(m.$f = field(concat!("mv_", $n)).num() as $t;)*
            $(m.$g = field(concat!("mv_", $b)) == NetValue::Bool(true);)*
            $(
                m.$h = Vec3::new(
                    field(concat!("mv_", $v, "_x")).num(),
                    field(concat!("mv_", $v, "_y")).num(),
                    field(concat!("mv_", $v, "_z")).num(),
                );
            )*
            m.surface_name = match field("mv_surfaceName") {
                NetValue::Str(s) if !s.is_empty() => Some(s),
                _ => None,
            };
        }
    };
}

move_fields! {
    num: "moveType" move_type i32, "observerMode" observer_mode i32, "viewOffsetZ" view_offset_z f64,
        "flags" flags u32, "groundEntity" ground_entity i32, "fallVelocity" fall_velocity f64, "gravity" gravity f64,
        "surfaceFriction" surface_friction f64, "maxSpeed" max_speed f64, "oldButtons" old_buttons u32,
        "oldForwardMove" old_forward_move f64, "duckTime" duck_time f64, "duckTimer" duck_timer f64,
        "airDucked" air_ducked i32, "airDash" air_dash i32, "scoutHype" scout_hype f64, "waterLevel" water_level i32,
        "waterType" water_type u32, "waterJumpTime" water_jump_time f64, "swimSoundTime" swim_sound_time f64,
        "stepSoundTime" step_sound_time f64, "stepSkip" step_skip i32, "stuckLast" stuck_last usize, "conds" conds u32,
        "stunAmount" stun_amount f64, "stunLerpTarget" stun_lerp_target f64,
        "lastMovementStunChange" last_movement_stun_change f64;
    bool: "dead" dead, "ducked" ducked, "ducking" ducking, "jumping" jumping,
        "passingThroughEnemies" passing_through_enemies, "stunForwardOnly" stun_forward_only,
        "stunNeedsFadeOut" stun_needs_fade_out;
    vec: "baseVelocity" base_velocity, "punchAngle" punch_angle, "punchAngleVel" punch_angle_vel,
        "waterJumpVel" water_jump_vel;
}

fn axis_of(name: &str) -> usize {
    match name {
        "x" => 0,
        "y" => 1,
        _ => 2,
    }
}

pub(super) fn field(p: &CsPlayer, core: &EntityCore, name: &str) -> NetValue {
    let n = NetValue::Num;
    let int = |v: i32| NetValue::Num(f64::from(v));
    let b = NetValue::Bool;
    if let Some(rest) = name.strip_prefix("mv_") {
        return match rest.strip_prefix("baseVelocity_") {
            Some(axis) => n(core.base_velocity.get(axis_of(axis))),
            None => move_field(&p.mv, rest),
        };
    }
    let active = p.active_weapon();
    match name {
        "vx" => n(core.velocity.x),
        "vy" => n(core.velocity.y),
        "vz" => n(core.velocity.z),
        "eyePitch" => n(p.eye_angles.x),
        "eyeYaw" => n(p.eye_angles.y),
        "cls" => int(p.player_class),
        "lifeState" => int(p.life_state),
        "health" => n(js::max(-999.0, js::min(32767.0, core.health))),
        "armor" => n(js::max(0.0, js::min(255.0, p.armor))),
        "helmet" => b(p.helmet),
        "defuser" => b(p.defuser),
        "hasC4" => b(p.has_c4()),
        "flags" => n(f64::from(p.mv.flags)),
        "ducked" => b(p.mv.ducked),
        "onGround" => b(p.on_ground()),
        "activeWeapon" => int(active.map_or(-1, CsWeapon::defindex)),
        "activeSlot" => int(p.active_slot),
        "weaponName" => NetValue::Str(active.map_or_else(String::new, CsWeapon::classname).into()),
        "animEvent" => int(p.anim_event),
        "animEventSeq" => int(p.anim_event_seq),
        "observerMode" => int(p.observer_mode),
        "observerTarget" => int(p.observer_target),
        "zoomLevel" => int(active.map_or(0, |x| x.zoom_level)),
        "planting" => b(p.planting()),
        "defusing" => b(p.net.defusing),
        "spawnProtected" => b(p.net.spawn_protected),
        "money" => n(p.money),
        "stamina" => n(p.stamina),
        "velocityModifier" => n(p.velocity_modifier),
        "aimPunchX" => n(p.aim_punch.x),
        "aimPunchY" => n(p.aim_punch.y),
        "aimPunchVX" => n(p.aim_punch.vx),
        "aimPunchVY" => n(p.aim_punch.vy),
        "flashAt" => n(p.flash_at),
        "flashDuration" => n(p.flash_duration),
        "flashAlpha" => n(p.flash_alpha),
        "inBuyZone" => b(p.in_buy_zone_now),
        "lastSlot" => int(p.last_slot),
        "respawnAt" => n(p.respawn_at),
        "immuneUntil" => n(p.immune_until),
        _ => base_net_field(core, name),
    }
}

/// A record by its fields' names.
pub type Record<'a> = &'a dyn Fn(&str) -> NetValue;

/// A predicting client's player and weapons from the owner's records (`restoreCsPlayerFromRecords`): each weapon by
/// its defindex, made again when that changed.
pub fn restore(w: &mut World, id: i32, rec: Record, weapons: &[(usize, Record)]) {
    let table = cs(w).weapons.clone();
    let n = |k: &str| rec(k).num();
    let int = |k: &str| rec(k).num() as i32;
    let flag = |k: &str| rec(k) == NetValue::Bool(true);
    let Some(p) = cs_player_mut(w, id) else { return };
    p.player_class = int("cls");
    p.observer_mode = int("observerMode");
    p.eye_angles.x = n("eyePitch");
    p.eye_angles.y = n("eyeYaw");
    p.life_state = int("lifeState");
    p.armor = n("armor");
    p.helmet = flag("helmet");
    p.defuser = flag("defuser");
    p.money = n("money");
    p.stamina = n("stamina");
    p.velocity_modifier = n("velocityModifier");
    p.aim_punch = AimPunch { x: n("aimPunchX"), y: n("aimPunchY"), vx: n("aimPunchVX"), vy: n("aimPunchVY") };
    p.flash_at = n("flashAt");
    p.flash_duration = n("flashDuration");
    p.flash_alpha = n("flashAlpha");
    p.last_slot = int("lastSlot");
    p.immune_until = n("immuneUntil");
    let attrs: MoveAttributes = p.mv.attrs;
    read_move_state(&mut p.mv, rec);
    p.mv.attrs = attrs;
    let base_velocity = p.mv.base_velocity;

    let mut present = [false; WEAPON_SLOTS];
    for (slot, field) in weapons {
        let Some(at) = p.weapons.get_mut(*slot) else { continue };
        present[*slot] = true;
        let defindex = field("defindex").num() as i32;
        if at.as_ref().is_none_or(|x| x.defindex() != defindex) {
            // What the table does not have leaves the slot as it is.
            let Some(x) = table.by_defindex(defindex).and_then(|i| CsWeapon::from_info(&table, i)) else { continue };
            *at = Some(x);
        }
        if let Some(x) = at {
            x.read_net(field);
        }
    }
    for (x, present) in p.weapons.iter_mut().zip(present) {
        if !present {
            *x = None;
        }
    }
    let active = int("activeSlot");
    let held = usize::try_from(active).ok().and_then(|s| p.weapons.get(s)).is_some_and(Option::is_some);
    p.active_slot = if held { active } else { -1 };
    if let Some(e) = w.entity_mut(id) {
        e.team = int("team");
        e.origin = Vec3::new(n("ox"), n("oy"), n("oz"));
        e.velocity = Vec3::new(n("vx"), n("vy"), n("vz"));
        e.base_velocity = base_velocity;
        e.health = n("health");
    }
    sync_from_move(w, id);
}
