//! `portal/entities.ts`: prop_portal, the gun on the floor, func_portal_detector, the volumes that refuse or
//! bump portals, and energy balls. The fizzler is a trigger (`entities/triggers.rs`).

use super::math::PortalFrame;
use crate::constants::DMG_DISSOLVE;
use crate::entities::base::{Ent, Input, Kind, extra, state};
use crate::entities::brush;
use crate::player::Portalgun;
use crate::world::SpWorld;
use crate::world::convex_trace::Sweep;
use crate::world::events::{EffectKind, SoundEvent, SpEvent};
use source_formats::keyvalues::js_number;
use source_formats::math::{Vec3, angle_vectors, js, vec3};
use source_sim::constants::MASK_SOLID;
use source_sim::game::entity::{MOVETYPE_VPHYSICS, SOLID_NONE};
use source_sim::game::text::atoi;
use source_sim::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};

#[derive(Clone, Debug, Default)]
pub struct PropPortal {
    /// 0 blue, 1 orange (PortalTwo).
    pub which: usize,
    pub linkage: f64,
    pub activated: bool,
    pub frame: PortalFrame,
    pub from_gun: bool,
    /// curtime at which it last opened: the newest of a colour leads somewhere.
    pub opened_at: f64,
    start_open: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Detector {
    pub disabled: bool,
    /// The ids of the portals inside.
    touching: Vec<i32>,
}

#[derive(Clone, Debug)]
pub struct EnergyBall {
    pub radius: f64,
    pub die_at: f64,
    pub min_life_after_portal: f64,
    pub launcher: Option<Ent>,
}

impl Default for EnergyBall {
    fn default() -> Self {
        EnergyBall { radius: 12.0, die_at: 0.0, min_life_after_portal: 6.0, launcher: None }
    }
}

#[derive(Clone, Debug)]
pub struct BallLauncher {
    pub disabled: bool,
    pub balls: Vec<Ent>,
}

impl Default for BallLauncher {
    fn default() -> Self {
        BallLauncher { disabled: true, balls: Vec::new() }
    }
}

pub(crate) fn spawn(w: &mut SpWorld, e: Ent) {
    if w[e].model.is_empty() {
        match w[e].kind {
            Kind::WeaponPortalgun => w[e].model = "models/weapons/w_portalgun.mdl".into(),
            Kind::EnergyBall(_) => w[e].model = "models/effects/combineball.mdl".into(),
            _ => {}
        }
    }
    w.base_spawn(e);
    let ent = &mut w[e];
    let flags = ent.spawnflags;
    let start_disabled = ent.kv_bool("StartDisabled", false);
    match &mut ent.kind {
        Kind::PropPortal(p) => {
            if ent.core.kv.is_some() {
                p.which = usize::from(ent.core.kv_bool("PortalTwo", false));
                p.linkage = ent.core.kv_number("LinkageGroupID", 0.0);
                p.start_open = ent.core.kv_bool("Activated", false);
            }
            p.frame = PortalFrame::from_angles(ent.core.origin, ent.core.angles);
            ent.extra = Some(extra! { kind: "prop_portal" });
            w.portals.register(e);
        }
        Kind::WeaponPortalgun => {
            ent.solid = SOLID_NONE;
            ent.mins = vec3(-16.0, -16.0, -16.0);
            ent.maxs = vec3(16.0, 16.0, 16.0);
            w.register_trigger(e);
        }
        Kind::PortalDetector(d) => {
            d.disabled = start_disabled;
            w.set_brush_solid(e, false);
        }
        Kind::NoPortalVolume(inactive) => {
            *inactive = flags & 1 != 0;
            let bumper = ent.classname == "func_portal_bumper";
            w.set_brush_solid(e, false);
            w.portals.register_volume(e, bumper);
        }
        Kind::EnergyBall(b) => {
            let radius = b.radius;
            ent.move_type = MOVETYPE_VPHYSICS;
            ent.solid = SOLID_NONE;
            ent.extra = Some(extra! { kind: "prop_energy_ball", radius: radius });
            set_radius(w, e, radius);
        }
        Kind::BallLauncher(l) => l.disabled = flags & 4096 != 0 || start_disabled,
        _ => {}
    }
}

pub(crate) fn activate(w: &mut SpWorld, e: Ent) {
    match &w[e].kind {
        Kind::PropPortal(p) if p.start_open => w.open_portal(e),
        Kind::BallLauncher(l) if !l.disabled => {
            let at = w.curtime + 0.1;
            w[e].set_think(Some(refill), at);
        }
        _ => {}
    }
}

pub(crate) fn on_remove(w: &mut SpWorld, e: Ent) {
    match &mut w[e].kind {
        Kind::PropPortal(p) => {
            p.activated = false;
            w.unregister_portal(e);
        }
        Kind::EnergyBall(b) => {
            if let Some(l) = b.launcher {
                ball_gone(w, l, e);
            }
        }
        _ => {}
    }
}

/// Moves the rectangle.
pub(crate) fn place(w: &mut SpWorld, e: Ent, origin: Vec3, angles: Vec3) {
    w[e].origin = origin;
    w[e].angles = angles;
    let p = state!(w, e, PropPortal);
    p.frame = PortalFrame::from_angles(origin, angles);
    if p.activated {
        w.refresh_portals();
    }
}

// ─── The gun ───

/// The gun on the floor is a touch volume; one mounted on a mechanism is not given yet.
pub(crate) fn touch_gun(w: &mut SpWorld, e: Ent, other: Ent) {
    if w[e].parent == NO_ENTITY || w[e].kv_string("parentname", "").is_empty() {
        give_gun(w, e, other);
    }
}

/// The player takes it; an upgrade keeps what the player had.
pub(crate) fn give_gun(w: &mut SpWorld, e: Ent, other: Ent) {
    let p = w.player;
    if other != p || w[e].removed {
        return;
    }
    let c1 = w[e].kv_bool("CanFirePortal1", true);
    let c2 = w[e].kv_bool("CanFirePortal2", false);
    let had = w.p().portalgun.unwrap_or_default();
    w.p_mut().portalgun = Some(Portalgun {
        can_fire1: had.can_fire1 || c1,
        can_fire2: had.can_fire2 || c2,
        next_fire: had.next_fire,
    });
    w.emit(SpEvent::Pickup { entity: e.id, item: "weapon_portalgun" });
    let name = "Weapon_Portalgun.powerup".into();
    w.emit_sound(SoundEvent { name, entity: Some(p.id), ..SoundEvent::default() });
    w.fire(e, "OnPlayerPickup", Some(p));
    w.remove(e);
}

/// FirePortal1 and 2: a shot from the gun entity itself.
fn fire_from(w: &mut SpWorld, e: Ent, which: usize) {
    let o = w[e].origin;
    let end = o.ma(8192.0, angle_vectors(w[e].angles).forward);
    let filter = |id: i32, _: u32| id != e.id && w.entity(id).is_some_and(|t| w[t].bsp_model > 0);
    let t = w.trace_through_portals(o, end, 0x1 | 0x2 | 0x8 | 0x4000, Some(&filter));
    w.place_portal(which, 0.0, &t.trace, t.dir);
}

// ─── func_portal_detector ───

fn detect(w: &mut SpWorld, e: Ent) {
    let Detector { disabled, touching } = state!(w, e, PortalDetector).clone();
    if disabled {
        return;
    }
    let linkage = w[e].kv_number("LinkageGroupID", 0.0);
    let now = w.portals_in(e, linkage);
    let which = |w: &SpWorld, p: Ent| match &w[p].kind {
        Kind::PropPortal(s) => s.which,
        _ => 1,
    };
    let both = now.len() == 2 && which(w, now[0]) != which(w, now[1]);
    for &p in &now {
        if touching.contains(&p.id) {
            continue;
        }
        w.fire(e, "OnStartTouchPortal", Some(p));
        w.fire(e, ["OnStartTouchPortal1", "OnStartTouchPortal2"][which(w, p)], Some(p));
        if w.portals.is_linked(p) {
            w.fire(e, "OnStartTouchLinkedPortal", Some(p));
        }
        if both {
            w.fire(e, "OnStartTouchBothLinkedPortals", Some(p));
        }
    }
    for id in touching {
        if now.iter().any(|p| p.id == id) {
            continue;
        }
        let p = w.entity(id);
        w.fire(e, "OnEndTouchPortal", p);
        if let Some(p) = p {
            w.fire(e, ["OnEndTouchPortal1", "OnEndTouchPortal2"][which(w, p)], Some(p));
        }
    }
    state!(w, e, PortalDetector).touching = now.iter().map(|p| p.id).collect();
}

// ─── Energy balls ───

pub(crate) fn set_radius(w: &mut SpWorld, e: Ent, r: f64) {
    state!(w, e, EnergyBall).radius = r;
    let ent = &mut w[e];
    ent.mins = vec3(-r, -r, -r);
    ent.maxs = vec3(r, r, r);
    if let Some(x) = &mut ent.extra {
        x.insert("radius".into(), r.into());
    }
}

/// What a ball bounces off: not the player, not another ball, not a func_brush that lets it through.
fn blocks_ball(w: &SpWorld, ball: Ent, id: i32) -> bool {
    if id == ball.id || id == w.player.id {
        return false;
    }
    let Some(e) = w.entity(id) else { return true };
    match &w[e].kind {
        Kind::Brush(b) if matches!(b.class, brush::BrushClass::Func { .. }) => {
            brush::blocks_class(w, e, "prop_energy_ball")
        }
        _ => w[e].classname != "prop_energy_ball",
    }
}

fn fly(w: &mut SpWorld, e: Ent) {
    let ball = state!(w, e, EnergyBall).clone();
    if w.curtime >= ball.die_at {
        return explode(w, e);
    }
    // Traces use a smaller box, so that it slips into corners as a sphere does.
    let t = ball.radius * 0.5;
    let mut remaining = w.tick();
    let mut guard = 0;
    while remaining > 1e-6 && guard < 4 {
        guard += 1;
        let start = w[e].origin;
        let end = start.ma(remaining, w[e].velocity);
        let s = Sweep { start, end, mins: vec3(-t, -t, -t), maxs: vec3(t, t, t) };
        let mut tr = TraceResult::default();
        w.trace(&s, MASK_SOLID, Some(&|id, _| blocks_ball(w, e, id)), &mut tr);
        let cross = w.portal_crossing(start, end).filter(|(_, at)| *at <= tr.fraction + 0.02);
        if let Some((ps, at)) = cross {
            let (portal, partner, through) = (ps.portal, ps.partner, ps.transform);
            w[e].origin = through.point(start.lerp(end, at));
            w[e].velocity = through.vector(w[e].velocity);
            let least = w.curtime + ball.min_life_after_portal;
            let b = state!(w, e, EnergyBall);
            b.die_at = js::max(b.die_at, least);
            w.fire(portal, "OnEntityTeleportFromMe", Some(e));
            w.fire(partner, "OnEntityTeleportToMe", Some(e));
            remaining *= 1.0 - at;
            continue;
        }
        if tr.fraction >= 1.0 || tr.start_solid {
            w[e].origin = end;
            break;
        }
        let (at, n) = (tr.end_pos, tr.plane.normal);
        w[e].origin = at;
        let v = &mut w[e].velocity;
        let vn = v.x * n.x + v.y * n.y + v.z * n.z;
        v.x -= 2.0 * vn * n.x;
        v.y -= 2.0 * vn * n.y;
        v.z -= 2.0 * vn * n.z;
        w.emit(SpEvent::Effect {
            kind: EffectKind::EnergyBallBounce,
            pos: at,
            normal: Some(n),
            entity: Some(e.id),
            magnitude: None,
        });
        w.emit_sound(SoundEvent { name: "EnergyBall.Impact".into(), pos: Some(at), ..SoundEvent::default() });
        if tr.entity != WORLD_ENTITY
            && tr.entity > 0
            && let Some(b) = w.body_of(tr.entity)
        {
            w.physics.apply_impulse_at(b, vec3(-n.x * 200.0, -n.y * 200.0, -n.z * 200.0), at);
        }
        remaining *= 1.0 - tr.fraction;
    }
    // The player dies of its touch.
    let p = w.player;
    if w.p().dead {
        return;
    }
    let (o, r, p_ent) = (w[e].origin, ball.radius, &w[p]);
    let (lo, hi) = (p_ent.origin + p_ent.mins, p_ent.origin + p_ent.maxs);
    let hits = o.x + r > lo.x && o.x - r < hi.x && o.y + r > lo.y && o.y - r < hi.y && o.z + r > lo.z && o.z - r < hi.z;
    if hits {
        w.damage(p, 1000.0, DMG_DISSOLVE, Some(e), Some(e));
        explode(w, e);
    }
}

fn explode(w: &mut SpWorld, e: Ent) {
    if w[e].removed {
        return;
    }
    let pos = w[e].origin;
    let kind = EffectKind::EnergyBallExplode;
    w.emit(SpEvent::Effect { kind, pos, normal: None, entity: Some(e.id), magnitude: None });
    w.emit_sound(SoundEvent { name: "EnergyBall.Explosion".into(), pos: Some(pos), ..SoundEvent::default() });
    w.remove(e);
}

fn refill(w: &mut SpWorld, e: Ent) {
    let l = state!(w, e, BallLauncher);
    let (disabled, balls) = (l.disabled, l.balls.len());
    if !disabled && (balls as f64) < js::max(1.0, w[e].kv_number("ballcount", 1.0)) {
        launch(w, e);
    }
}

pub(crate) fn launch(w: &mut SpWorld, e: Ent) -> Ent {
    let f = angle_vectors(w[e].angles).forward;
    let lo = w[e].kv_number("minspeed", 200.0);
    let hi = w[e].kv_number("maxspeed", lo);
    let speed = lo + (hi - lo) * w.random();
    let origin = w[e].origin;
    let ball = w.spawn_entity("prop_energy_ball", None, |w, b| w[b].origin = origin);
    let radius = w[e].kv_number("ballradius", 12.0);
    set_radius(w, ball, radius);
    w[ball].velocity = f * speed;
    let life = w[e].kv_number("BallLifetime", 0.0);
    let die_at = w.curtime + if life == 0.0 { 1e9 } else { life };
    let min_life_after_portal = w[e].kv_number("MinLifeAfterPortal", 6.0);
    let b = state!(w, ball, EnergyBall);
    b.die_at = die_at;
    b.min_life_after_portal = min_life_after_portal;
    b.launcher = Some(e);
    state!(w, e, BallLauncher).balls.push(ball);
    w.fire(e, "OnPostSpawnBall", Some(ball));
    w.emit_sound(SoundEvent { name: "EnergyBall.Launch".into(), pos: Some(origin), ..SoundEvent::default() });
    ball
}

fn ball_gone(w: &mut SpWorld, launcher: Ent, ball: Ent) {
    let l = state!(w, launcher, BallLauncher);
    l.balls.retain(|&b| b != ball);
    if !l.disabled {
        let at = w.curtime + w[launcher].kv_number("ballrespawntime", 2.0);
        w[launcher].set_think(Some(refill), at);
    }
}

pub(crate) fn simulate(w: &mut SpWorld, e: Ent) {
    match w[e].kind {
        Kind::PortalDetector(_) => detect(w, e),
        Kind::EnergyBall(_) => fly(w, e),
        _ => {}
    }
}

pub(crate) fn input(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    match (&mut w[e].kind, i.name) {
        (Kind::PropPortal(_), "setactivatedstate") => {
            if atoi(i.value) != 0.0 {
                let frame = PortalFrame::from_angles(w[e].origin, w[e].angles);
                state!(w, e, PropPortal).frame = frame;
                w.open_portal(e);
            } else {
                w.close_portal(e, false);
            }
        }
        (Kind::PropPortal(_), "fizzle") => w.close_portal(e, true),
        (Kind::PropPortal(_), "newlocation") => {
            let p: Vec<f64> = i.value.split_whitespace().map(js_number).collect();
            if let [x, y, z, pitch, yaw, roll, ..] = p[..] {
                place(w, e, vec3(x, y, z), vec3(pitch, yaw, roll));
            }
        }
        (Kind::PropPortal(p), "setlinkagegroupid") => {
            p.linkage = atoi(i.value);
            w.refresh_portals();
        }
        (Kind::WeaponPortalgun, "fireportal1") => fire_from(w, e, 0),
        (Kind::WeaponPortalgun, "fireportal2") => fire_from(w, e, 1),
        (Kind::WeaponPortalgun, "chargeportal1") => w[e].set_extra("charging", 1.into()),
        (Kind::WeaponPortalgun, "chargeportal2") => w[e].set_extra("charging", 2.into()),
        (Kind::PortalDetector(d), "enable") => d.disabled = false,
        (Kind::PortalDetector(d), "disable") => *d = Detector { disabled: true, touching: Vec::new() },
        (Kind::NoPortalVolume(inactive), "activate") => *inactive = false,
        (Kind::NoPortalVolume(inactive), "deactivate") => *inactive = true,
        (Kind::NoPortalVolume(inactive), "toggle") => *inactive = !*inactive,
        (Kind::EnergyBall(_), "explode") => explode(w, e),
        (Kind::BallLauncher(l), "enable") => {
            if l.disabled {
                l.disabled = false;
                let at = w.curtime + 0.05;
                w[e].set_think(Some(refill), at);
            }
        }
        (Kind::BallLauncher(l), "disable") => l.disabled = true,
        (Kind::BallLauncher(_), "launchball") => {
            launch(w, e);
        }
        _ => return w.base_input(e, i),
    }
    true
}
