//! `sim/weapons/{gun,revolver,launchers}.ts`: CTFWeaponBaseGun's fire flow and what it fires, the revolver, and
//! the Stickybomb Launcher. Arrows, flares, jars and energy shots belong to unlocks that are not written.

use super::super::conditions::tf_cond;
use super::super::damage_info::DMG_CRITICAL;
use super::super::damage_info::DMG_USE_HITLOCATIONS;
use super::super::data::{
    PROJECTILE_TYPES, bullets, grenade_launcher, projectile_offsets, rocket, stickybomb, syringe,
};
use super::super::entity::collision_group;
use super::super::hitscan::{FireBullets, Headshot, fire_bullets};
use super::super::projectiles::{self, Launch};
use super::super::v::{angle_vectors, js, remap_clamped, vector_angles};
use super::super::weapon::TF_RELOAD_START;
use super::super::world::{EntityFilter, World};
use super::tf::*;
use super::{Cx, Kind, minigun, sniper, spy};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind};
use crate::game::projectiles_arrow::ArrowExtra;
use crate::random::{UniformRandomStream, hash_seed};
use crate::types::{TraceResult, UserCmd};

/// GetProjectileFireSetup's default aim distance.
const FIRE_SETUP_END_DIST: f64 = 2000.0;
const STICKY_CHARGE_SOUND: &str = "Weapon_StickyBombLauncher.ChargeUp";

pub fn eye_position(w: &World, id: i32) -> Vec3 {
    let origin = w.entity(id).map_or(Vec3::ZERO, |e| e.origin);
    let height = w.tf_player(id).map_or(0.0, |p| p.mv.view_offset_z);
    Vec3::new(origin.x, origin.y, origin.z + height)
}

fn eye_angles(w: &World, id: i32) -> Vec3 {
    w.tf_player(id).map_or(Vec3::ZERO, |p| p.eye_angles)
}

fn along(from: Vec3, dir: Vec3, d: f64) -> Vec3 {
    Vec3::new(from.x + dir.x * d, from.y + dir.y * d, from.z + dir.z * d)
}

fn offset(eye: Vec3, angles: Vec3, f: f64, r: f64, u: f64) -> Vec3 {
    let (fwd, right, up) = angle_vectors(angles);
    Vec3::new(
        eye.x + fwd.x * f + right.x * r + up.x * u,
        eye.y + fwd.y * f + right.y * r + up.y * u,
        eye.z + fwd.z * f + right.z * r + up.z * u,
    )
}

/// The trace filter that passes `id` and what it owns.
fn own_filter(id: i32, ignore_team: i32) -> EntityFilter {
    EntityFilter { pass: Some(id), group: collision_group::NONE, ignore_team, ignore_players: false }
}

fn trace(
    w: &World,
    id: i32,
    start: Vec3,
    end: Vec3,
    mins_maxs: Option<f64>,
    mask: u32,
    ignore_team: i32,
) -> TraceResult {
    let filter = own_filter(id, ignore_team);
    let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    let mut tr = TraceResult::default();
    let h = mins_maxs.unwrap_or(0.0);
    w.trace_hull(start, end, Vec3::new(-h, -h, -h), Vec3::new(h, h, h), mask, Some(&hit), &mut tr);
    tr
}

/// The launch point (eye + offset along the view axes) and the angles that send a projectile at what the
/// crosshair is on within 2000 units.
fn fire_setup(cx: &Cx, f: f64, r: f64, u: f64, hit_teammates: bool) -> (Vec3, Vec3) {
    let (w, id) = (&*cx.w, cx.id);
    let angles = eye_angles(w, id);
    let (fwd, _, _) = angle_vectors(angles);
    let eye = eye_position(w, id);
    let end = along(eye, fwd, FIRE_SETUP_END_DIST);
    let ignore = if hit_teammates { 0 } else { cx.team() };
    let tr = trace(w, id, eye, end, None, MASK_SOLID, ignore);
    let src = offset(eye, angles, f, r, u);
    let target = if tr.fraction > 0.1 { tr.end_pos } else { end };
    (src, vector_angles(Vec3::new(target.x - src.x, target.y - src.y, target.z - src.z)))
}

pub(super) fn fire_delay(cx: &mut Cx) -> f64 {
    let mut delay = cx.x().stats.fire_delay;
    let reduced = cx.hook("mult_postfiredelay_with_reduced_health", 1.0);
    if reduced != 1.0 {
        let ratio = cx.w.entity(cx.id).map_or(1.0, |e| e.health / js::max(1.0, e.max_health));
        delay *= remap_clamped(ratio, 0.2, 0.9, reduced, 1.0);
    }
    let class =
        if cx.has_cond(tf_cond::BLASTJUMPING) { "rocketjump_attackrate_bonus" } else { "mul_nonrocketjump_attackrate" };
    cx.hook(class, delay)
}

/// CTFWeaponBaseGun::PrimaryAttack.
pub fn primary(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    let x = cx.x();
    if (x.uses_clip() && x.clip <= 0.0) || x.next_primary_attack > t {
        return;
    }
    if !cx.can_attack() {
        return;
    }
    let delay = fire_delay(cx);
    cx.calc_crit(cmd);
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        spy::remove_invisibility(p, t);
    }
    cx.x().tf.weapon_mode = TF_WEAPON_PRIMARY_MODE;
    cx.send_anim(act::VM_PRIMARYATTACK);
    fire_projectile(cx, cmd);
    let idle = cx.idle_time();
    let x = cx.x();
    x.next_primary_attack = t + delay;
    x.time_weapon_idle = t + js::max(delay, idle);
    if x.stats.reloads_singly {
        x.reload_mode = TF_RELOAD_START;
    }
    if js::to_int32(cx.hook("keep_disguise_on_attack", 0.0)) == 0 {
        remove_disguise(cx);
    }
    on_attack(cx);
}

pub(super) fn remove_disguise(cx: &mut Cx) {
    let team = cx.team();
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        spy::remove_disguise(p, team);
    }
}

/// The energy buff marks its own attacker for death.
pub fn on_attack(cx: &mut Cx) {
    let Some(p) = cx.w.tf_player_mut(cx.id) else { return };
    if !p.cond.has(tf_cond::ENERGY_BUFF) {
        return;
    }
    let t = p.hook_player("mod_mark_attacker_for_death", 1.0);
    if t > 1.0 {
        p.cond.add(tf_cond::MARKEDFORDEATH_SILENT, t, crate::types::NO_ENTITY);
    }
}

fn projectile_type(cx: &mut Cx) -> &'static str {
    let over = js::to_int32(cx.hook("override_projectile_type", 0.0));
    if let Some(&name) = usize::try_from(over).ok().filter(|&i| i > 0).and_then(|i| PROJECTILE_TYPES.get(i)) {
        return name;
    }
    cx.script().map_or("none", |s| s.primary.projectile.as_str())
}

/// CTFWeaponBaseGun::FireProjectile; the id of what was launched.
pub(super) fn fire_projectile(cx: &mut Cx, cmd: &UserCmd) -> Option<i32> {
    let launched = match projectile_type(cx) {
        "projectile_bullet" => {
            fire_bullet(cx, cmd);
            None
        }
        "projectile_rocket" => fire_rocket(cx),
        "projectile_flare" => fire_flare(cx),
        "projectile_jar"
        | "projectile_festive_urine"
        | "projectfile_breadmonster_jarate"
        | "projectile_jar_milk"
        | "projectfile_breadmonster_madmilk"
        | "projectile_cleaver"
        | "projectile_jar_gas" => {
            super::unlock::fire_jar(cx);
            None
        }
        "projectile_syringe" => fire_nail(cx, cmd),
        "projectile_energy_ball" => fire_energy(cx, false),
        "projectile_energy_ring" => fire_energy(cx, true),
        name @ ("projectile_arrow"
        | "projectile_healing_bolt"
        | "projectile_building_repair_bolt"
        | "projectile_festive_arrow"
        | "projectile_festive_healing_bolt") => fire_arrow(cx, name),
        "projectile_pipe" | "projectile_pipe_remote" | "projectile_pipe_remote_practice" | "projectile_cannonball" => {
            fire_pipe(cx)
        }
        _ => None,
    };
    cx.animate(PLAYERANIMEVENT_ATTACK_PRIMARY);
    let ammo = cx.x().stats.ammo_per_shot;
    // The charged shot spends the whole charge.
    if cx.kind() == Kind::ParticleCannon && cx.x().tf.charged_shot {
        cx.x().clip = 0.0;
    } else if cx.kind() != Kind::MechanicalArm {
        // The Short Circuit has paid its metal already.
        cx.consume_ammo(ammo);
    }
    // What a hit gave back (add_onhit_addammo) is paid with the shot.
    let back = cx.x().tf.ammo_to_add;
    if back > 0.0 && !cx.x().uses_clip() {
        let kind = cx.x().stats.ammo_type;
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            p.give_ammo(back, kind);
        }
        cx.x().tf.ammo_to_add = 0.0;
    }
    let t = cx.now();
    cx.x().last_fire_time = t;
    muzzle_flash(cx);
    punch_angles(cx, cmd);
    launched
}

fn shoot_sound(cx: &mut Cx) {
    // The minigun's firing is its loop.
    if cx.kind() == Kind::Minigun {
        return;
    }
    let crit = cx.x().tf.current_attack_is_crit;
    cx.weapon_sound(if crit { "burst" } else { "single_shot" });
}

fn crit_type(cx: &mut Cx) -> i32 {
    if cx.x().tf.current_attack_is_crit { 2 } else { 0 }
}

fn fire_bullet(cx: &mut Cx, cmd: &UserCmd) {
    shoot_sound(cx);
    let src = eye_position(cx.w, cx.id);
    let eye = eye_angles(cx.w, cx.id);
    let punch = cx.player().map_or(Vec3::ZERO, |p| p.mv.punch_angle);
    let angles = Vec3::new(eye.x + punch.x, eye.y + punch.y, eye.z + punch.z);
    let tracers = cx.script().is_some_and(|s| s.tracer_effect.as_deref().is_some_and(|e| !e.is_empty()));
    let t = cx.now();
    let crit = crit_type(cx);
    let mut spread = cx.x().stats.spread;
    let mut headshot = Headshot::None;
    let mut damage = cx.x().stats.damage;
    let kind = cx.kind();
    if kind == Kind::Minigun {
        spread = minigun::spread(cx, spread);
        damage = minigun::damage(cx, damage);
    }
    if kind == Kind::Sniper {
        damage = sniper::damage(cx);
        if sniper::can_headshot(cx) {
            headshot = Headshot::Any;
        }
    }
    let unzoomed = kind == Kind::Sniper && !cx.has_cond(tf_cond::ZOOMED);
    let every = if kind == Kind::Minigun { 1 } else { bullets::TRACER_FREQUENCY as i32 };
    let revolver = cx.kind() == Kind::Revolver;
    let ambassador = revolver && js::to_int32(cx.hook("set_weapon_mode", 0.0)) == 1;
    if ambassador {
        // The first shot after a second is perfectly accurate.
        spread = remap_clamped(t - cx.x().tf.last_accuracy_check, 1.0, 0.5, 0.0, spread);
    }
    let id = cx.id;
    let x = cx.x();
    let mut damage_type = x.stats.damage_type | if x.tf.current_attack_is_crit { DMG_CRITICAL } else { 0 };
    if revolver {
        if x.tf.accurate_shot {
            damage_type |= DMG_USE_HITLOCATIONS;
            headshot = Headshot::Ambassador;
        } else {
            damage_type &= !DMG_USE_HITLOCATIONS;
        }
    }
    if unzoomed {
        damage_type &= !DMG_USE_HITLOCATIONS;
    }
    let shot = FireBullets {
        attacker: id,
        weapon_id: x.stats.weapon_id,
        defindex: x.stats.defindex,
        kill_icon: x.stats.kill_icon.clone(),
        src,
        angles,
        spread,
        bullets_per_shot: js::max(1.0, x.stats.bullets_per_shot),
        damage,
        damage_type,
        custom_kill: 0,
        crit_type: crit,
        seed: cmd.random_seed & bullets::SEED_MASK as i32,
        range: x.stats.range,
        last_fire_time: Some(x.last_fire_time),
        first_shot_spread_scale: 0.0,
        tracer_freq: if tracers { every } else { 0 },
        cmd_tick: Some(i64::from(cmd.tick_count)),
        headshot,
    };
    fire_bullets(cx.w, cx.rules, &shot);
}

fn launch(cx: &mut Cx, classname: &str, origin: Vec3, angles: Vec3, velocity: Vec3, extra: Launch) -> Option<i32> {
    let crit_type = crit_type(cx);
    let damage = cx.x().stats.damage;
    let launch = Launch { owner: cx.id, slot: cx.slot, origin, angles, velocity, damage, crit_type, ..extra };
    projectiles::spawn(cx.w, cx.rules, classname, &launch)
}

fn velocity_along(angles: Vec3, speed: f64) -> Vec3 {
    let (fwd, _, _) = angle_vectors(angles);
    Vec3::new(fwd.x * speed, fwd.y * speed, fwd.z * speed)
}

/// Launched from the offset point traced back to the eye.
fn fire_rocket(cx: &mut Cx) -> Option<i32> {
    shoot_sound(cx);
    use projectile_offsets::rocket as off;
    let ducking = cx.player().is_some_and(|p| p.mv.flags & FL_DUCKING != 0);
    let (src, angles) = fire_setup(cx, off::FORWARD, off::RIGHT, if ducking { off::DUCK_UP } else { off::UP }, false);
    let eye = eye_position(cx.w, cx.id);
    let back = trace(cx.w, cx.id, eye, src, None, MASK_SOLID_BRUSHONLY, 0);
    let speed = cx.hook("mult_projectile_speed", rocket::SPEED);
    let velocity = velocity_along(angles, speed);
    launch(cx, "tf_projectile_rocket", back.end_pos, angles, velocity, Launch::default())
}

/// CTFWeaponBaseGun::FireArrow: from (23.5, −8, −3) at the crosshair.
fn fire_arrow(cx: &mut Cx, name: &str) -> Option<i32> {
    shoot_sound(cx);
    let (src, mut angles) = fire_setup(cx, 23.5, -8.0, -3.0, false);
    let bow = cx.kind() == Kind::Bow;
    if bow {
        super::bow::adjust_angles(cx, &mut angles);
    }
    let bolt = matches!(cx.x().stats.classname.as_str(), "tf_weapon_crossbow" | "tf_weapon_shotgun_building_rescue");
    let (speed, gravity, damage) = if bow {
        (super::bow::speed(cx), super::bow::gravity(cx), super::bow::damage(cx))
    } else {
        let damage = cx.x().stats.damage;
        if bolt {
            (super::bow::bolt_speed(), super::bow::bolt_gravity(), damage)
        } else {
            let scripted = cx.script().map_or(0.0, |s| s.primary.projectile_speed);
            let speed = cx.hook("mult_projectile_speed", if scripted == 0.0 { 2400.0 } else { scripted });
            (speed, 0.2, damage)
        }
    };
    let velocity = velocity_along(angles, speed);
    let arrow_type = PROJECTILE_TYPES.iter().position(|&n| n == name).map_or(0, |i| i as i32);
    let penetrate = js::to_int32(cx.hook("projectile_penetration", 0.0)) == 1;
    let arrow = ArrowExtra { arrow_type, gravity, penetrate, alight: bow && cx.x().tf.arrow_alight, damage_type: 0 };
    let classname =
        if arrow_type == 11 || arrow_type == 23 { "tf_projectile_healing_bolt" } else { "tf_projectile_arrow" };
    let crit_type = crit_type(cx);
    let launch = Launch {
        owner: cx.id,
        slot: cx.slot,
        origin: src,
        angles,
        velocity,
        damage,
        crit_type,
        arrow,
        ..Default::default()
    };
    projectiles::spawn(cx.w, cx.rules, classname, &launch)
}

/// CTFWeaponBaseGun::FireEnergyBall: from (23.5, −8, −3), traced back to the eye.
fn fire_energy(cx: &mut Cx, ring: bool) -> Option<i32> {
    let charged = cx.kind() == Kind::ParticleCannon && cx.x().tf.charged_shot;
    // The Cow Mangler has no crit sound of its own.
    if cx.kind() == Kind::ParticleCannon {
        cx.weapon_sound(if charged { "special2" } else { "single_shot" });
    } else {
        shoot_sound(cx);
    }
    let ducking = cx.player().is_some_and(|p| p.mv.flags & FL_DUCKING != 0);
    let (mut src, angles) = fire_setup(cx, 23.5, -8.0, if ducking { 8.0 } else { -3.0 }, false);
    // The Pomson's muzzle is lower.
    if cx.x().stats.classname == "tf_weapon_drg_pomson" {
        src.z -= 13.0;
    }
    let eye = eye_position(cx.w, cx.id);
    let back = trace(cx.w, cx.id, eye, src, None, MASK_SOLID_BRUSHONLY, 0);
    let speed = match cx.kind() {
        Kind::Raygun => 1200.0,
        Kind::ParticleCannon => 1100.0,
        _ => cx.hook("mult_projectile_speed", 1100.0),
    };
    let velocity = velocity_along(angles, speed);
    let classname = if ring { "tf_projectile_energy_ring" } else { "tf_projectile_energy_ball" };
    let extra = Launch { charged, afterburn: if ring { 0.0 } else { 6.0 }, ..Default::default() };
    launch(cx, classname, back.end_pos, angles, velocity, extra)
}

/// CTFWeaponBaseGun::FireFlare.
fn fire_flare(cx: &mut Cx) -> Option<i32> {
    shoot_sound(cx);
    use projectile_offsets::rocket as off;
    let ducking = cx.player().is_some_and(|p| p.mv.flags & FL_DUCKING != 0);
    let (src, angles) = fire_setup(cx, off::FORWARD, off::RIGHT, if ducking { off::DUCK_UP } else { off::UP }, false);
    let speed = cx.hook("mult_projectile_speed", FLARE_SPEED);
    let velocity = velocity_along(angles, speed);
    let id = launch(cx, "tf_projectile_flare", src, angles, velocity, Launch::default())?;
    if js::to_int32(cx.hook("set_weapon_mode", 0.0)) == 1 {
        cx.x().tf.pipebombs.push(id);
    }
    Some(id)
}

const FLARE_SPEED: f64 = 2000.0;

/// The thrown jar, gas can or cleaver.
pub(super) fn toss_jar(cx: &mut Cx) {
    if !cx.w.options.is_server {
        return;
    }
    let angles = eye_angles(cx.w, cx.id);
    let (fwd, right, up) = angle_vectors(angles);
    let eye = eye_position(cx.w, cx.id);
    let src = eye + fwd * 16.0 + right * 8.0 - up * 6.0;
    let tr = trace(cx.w, cx.id, eye, src, Some(8.0), MASK_SOLID_BRUSHONLY, 0);
    if tr.start_solid {
        return;
    }
    let classname = match projectile_type(cx) {
        "projectile_jar_milk" | "projectfile_breadmonster_madmilk" => "tf_projectile_jar_milk",
        "projectile_cleaver" => "tf_projectile_cleaver",
        "projectile_jar_gas" => "tf_projectile_jar_gas",
        _ => "tf_projectile_jar",
    };
    let velocity = if classname == "tf_projectile_cleaver" {
        let mut dir = fwd * 10.0 + up;
        dir.normalize();
        dir * 3000.0
    } else {
        let speed = if classname == "tf_projectile_jar_gas" { 2000.0 } else { 1000.0 };
        let rr = cx.w.random.random_float(-10.0, 10.0);
        let ru = cx.w.random.random_float(-10.0, 10.0);
        fwd * speed + up * 200.0 + right * rr + up * ru
    };
    if classname == "tf_projectile_jar_gas" {
        super::unlock::spend_gas(cx);
    }
    launch(cx, classname, tr.end_pos, angles, velocity, Launch::default());
}

/// Syringes: ±1.5° of random pitch and yaw.
fn fire_nail(cx: &mut Cx, cmd: &UserCmd) -> Option<i32> {
    shoot_sound(cx);
    use projectile_offsets::syringe as off;
    let (src, mut angles) = fire_setup(cx, off::FORWARD, off::RIGHT, off::UP, true);
    let mut rng = UniformRandomStream::new(hash_seed(cmd.random_seed ^ 0x4e41_494c));
    let spread = syringe::SPREAD_DEGREES;
    angles.x += rng.random_float(-spread, spread);
    angles.y += rng.random_float(-spread, spread);
    let velocity = velocity_along(angles, syringe::SPEED);
    launch(cx, "tf_projectile_syringe", src, angles, velocity, Launch::default())
}

/// Launch speed for pipes; a sticky's grows with its charge.
fn pipe_speed(cx: &mut Cx) -> f64 {
    if cx.kind() == Kind::Sticky {
        let held = cx.now() - cx.x().tf.charge_begin_time;
        return remap_clamped(
            held,
            0.0,
            stickybomb::MAX_CHARGE_TIME,
            stickybomb::MIN_CHARGE_SPEED,
            stickybomb::MAX_CHARGE_SPEED,
        );
    }
    cx.hook("mult_projectile_speed", grenade_launcher::SPEED)
}

/// From the shoot position + (16, 8, −6) hull-traced back to the eye, along the aim + 200 up + ±10 random.
pub(super) fn fire_pipe(cx: &mut Cx) -> Option<i32> {
    shoot_sound(cx);
    if !cx.w.options.is_server {
        return None;
    }
    use projectile_offsets::pipe as off;
    let angles = eye_angles(cx.w, cx.id);
    let (fwd, right, up) = angle_vectors(angles);
    let eye = eye_position(cx.w, cx.id);
    let src = offset(eye, angles, off::FORWARD, off::RIGHT, off::UP);
    let back = trace(cx.w, cx.id, eye, src, Some(off::TRACE_HALF_EXTENT), MASK_SOLID_BRUSHONLY, 0);
    if back.start_solid {
        return None;
    }
    let speed = pipe_speed(cx);
    let r = grenade_launcher::RANDOM_SPEED;
    let rr = cx.w.random.random_float(-r, r);
    let ru = cx.w.random.random_float(-r, r);
    let lift = grenade_launcher::UP_SPEED;
    let part = |f: f64, u: f64, rt: f64| f * speed + u * lift + rt * rr + u * ru;
    let velocity = Vec3::new(part(fwd.x, up.x, right.x), part(fwd.y, up.y, right.y), part(fwd.z, up.z, right.z));
    let range = grenade_launcher::SPIN_YRANGE as i32;
    let spin_y = f64::from(cx.w.random.random_int(-range, range));
    let base_radius = cx.script().map_or(0.0, |s| s.damage_radius);
    let radius = cx.hook("mult_explosion_radius", base_radius);
    let remote = matches!(projectile_type(cx), "projectile_pipe_remote" | "projectile_pipe_remote_practice");
    let ball = cx.kind() == Kind::Cannon;
    let classname = if ball {
        "tf_projectile_cannonball"
    } else if remote {
        "tf_projectile_pipe_remote"
    } else {
        "tf_projectile_pipe"
    };
    let fuse = (ball && cx.x().tf.detonate_time > 0.0).then(|| super::cannon::fuse_left(cx));
    let extra = Launch { radius, spin_x: grenade_launcher::SPIN_X, spin_y, fuse, ..Launch::default() };
    launch(cx, classname, back.end_pos, angles, velocity, extra)
}

pub(super) fn muzzle_flash(cx: &mut Cx) {
    let Some(system) = cx.script().and_then(|s| s.muzzle_flash_particle.clone()).filter(|s| !s.is_empty()) else {
        return;
    };
    let mut effect = EffectEvent {
        kind: EffectKind::MuzzleFlash,
        pos: eye_position(cx.w, cx.id),
        entity: Some(cx.id),
        attachment: Some("muzzle".into()),
        system: Some(system),
        ..Default::default()
    };
    effect.recipients.not_to = (!cx.is_bot()).then_some(cx.id);
    cx.w.emit_effect(effect);
}

/// Pitch kicks by RandomInt(p − 1, p + 1).
fn punch_angles(cx: &mut Cx, cmd: &UserCmd) {
    let p = cx.script().map_or(0.0, |s| s.primary.punch_angle);
    if p <= 0.0 {
        return;
    }
    let mut rng = UniformRandomStream::new(hash_seed(cmd.random_seed ^ 0x5055_4e43));
    let kick = f64::from(rng.random_int(p as i32 - 1, p as i32 + 1));
    if let Some(player) = cx.w.tf_player_mut(cx.id) {
        player.mv.punch_angle.x -= kick;
    }
}

// ── The revolver ────────────────────────────────────────────────────────────

pub fn revolver_primary(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    let ambassador = js::to_int32(cx.hook("set_weapon_mode", 0.0)) == 1;
    let x = cx.x();
    x.tf.accurate_shot = ambassador && t - x.tf.last_accuracy_check > 1.0;
    let before = x.last_fire_time;
    primary(cx, cmd);
    let x = cx.x();
    if x.last_fire_time != before {
        x.tf.last_accuracy_check = t;
    }
}

// ── The Stickybomb Launcher ─────────────────────────────────────────────────

/// Start or continue charging.
pub fn sticky_primary(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    let x = cx.x();
    if x.clip <= 0.0 || x.next_primary_attack > t {
        return;
    }
    if !cx.can_attack() {
        cx.x().tf.charge_begin_time = 0.0;
        return;
    }
    let begun = cx.x().tf.charge_begin_time;
    if begun <= 0.0 {
        cx.x().tf.charge_begin_time = t;
        cx.send_anim(act::VM_PULLBACK);
        cx.sound(STICKY_CHARGE_SOUND, crate::events::CHAN_AUTO);
    } else if t - begun >= stickybomb::MAX_CHARGE_TIME {
        sticky_launch(cx, cmd);
    }
}

/// Release, or the four second limit, launches.
pub fn sticky_release(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    let released = cx.released(cmd, IN_ATTACK);
    let x = cx.x();
    let begun = x.tf.charge_begin_time;
    if begun <= 0.0 {
        return;
    }
    let let_go = x.clip > 0.0 && cmd.buttons & IN_ATTACK == 0 && released;
    if let_go || t - begun >= stickybomb::MAX_CHARGE_TIME {
        sticky_launch(cx, cmd);
    }
}

pub fn sticky_launch(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    cx.x().tf.wants_to_shoot = false;
    cx.calc_crit(cmd);
    cx.send_anim(act::VM_PRIMARYATTACK);
    // Keep at most eight out; the oldest goes first.
    if let Some(sticky) = fire_projectile(cx, cmd)
        && projectiles::is_sticky(cx.w, sticky)
    {
        if cx.x().tf.pipebombs.len() >= stickybomb::MAX_ACTIVE as usize {
            let oldest = cx.x().tf.pipebombs.remove(0);
            projectiles::set_timer(cx.w, oldest, t);
        }
        let x = cx.x();
        x.tf.pipebombs.push(sticky);
        x.tf.pipebomb_count = x.tf.pipebombs.len() as f64;
    }
    cx.stop_sound(STICKY_CHARGE_SOUND);
    let idle = cx.idle_time();
    let x = cx.x();
    x.next_primary_attack = t + x.stats.fire_delay;
    x.tf.last_deny_sound_time = t;
    x.time_weapon_idle = t + js::max(x.stats.fire_delay, idle);
    x.reload_mode = TF_RELOAD_START;
    x.tf.charge_begin_time = 0.0;
    remove_disguise(cx);
}

/// Detonate, or deny while some are not armed.
pub fn sticky_class_skill(cx: &mut Cx) {
    if !cx.can_attack() || cx.x().tf.pipebomb_count <= 0.0 {
        return;
    }
    let t = cx.now();
    if sticky_detonate(cx, false) {
        if cx.x().tf.last_deny_sound_time <= t {
            cx.x().tf.last_deny_sound_time = t + 1.0;
            cx.weapon_sound("special2");
        }
    } else {
        cx.weapon_sound("special3");
    }
}

/// DetonateRemotePipebombs: true when some were not armed yet.
fn sticky_detonate(cx: &mut Cx, fizzle: bool) -> bool {
    let mut failed = false;
    let mut i = cx.x().tf.pipebombs.len();
    while i > 0 {
        i -= 1;
        // A detonation takes stickies off the list.
        let Some(&sticky) = cx.x().tf.pipebombs.get(i) else { continue };
        if cx.w.entity(sticky).is_none() {
            continue;
        }
        if !fizzle && !projectiles::is_armed(cx.w, sticky) {
            failed = true;
            continue;
        }
        projectiles::detonate(cx.w, cx.rules, sticky, fizzle);
    }
    failed
}

pub fn sticky_fizzle(cx: &mut Cx) {
    sticky_detonate(cx, true);
    cx.x().tf.charge_begin_time = 0.0;
}

pub fn sticky_holster(cx: &mut Cx) {
    if cx.x().tf.charge_begin_time > 0.0 {
        cx.stop_sound(STICKY_CHARGE_SOUND);
    }
    cx.x().tf.charge_begin_time = 0.0;
}
