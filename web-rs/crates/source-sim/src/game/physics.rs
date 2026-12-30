//! `sim/physics.ts`: tossed and flying entities (PhysicsToss and the ResolveFlyCollision answers), brush
//! movers (PhysicsPushMove) and the state every projectile shares.

use super::entity::*;
use super::rules::GameRules;
use super::world::{EntityFilter, World};
use crate::Vec3;
use crate::collision::{CollisionWorld, TraceFilter};
use crate::constants::*;
use crate::net::schema::NET_PROJECTILE;
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
use std::any::Any;

pub const MOVECOLLIDE_DEFAULT: i32 = 0;
pub const MOVECOLLIDE_FLY_BOUNCE: i32 = 1;
pub const MOVECOLLIDE_FLY_CUSTOM: i32 = 2;
pub const MOVECOLLIDE_FLY_SLIDE: i32 = 3;

pub fn is_toss_move_type(move_type: i32) -> bool {
    move_type == MOVETYPE_FLY || move_type == MOVETYPE_FLYGRAVITY
}

/// PhysicsClipVelocity.
pub fn clip_velocity(v: Vec3, normal: Vec3, overbounce: f64) -> Vec3 {
    const STOP_EPSILON: f64 = 0.1;
    let backoff = (v.x * normal.x + v.y * normal.y + v.z * normal.z) * overbounce;
    let stop = |c: f64| if c > -STOP_EPSILON && c < STOP_EPSILON { 0.0 } else { c };
    Vec3::new(
        stop(v.x - normal.x * backoff),
        stop(v.y - normal.y * backoff),
        stop(v.z - normal.z * backoff),
    )
}

/// Clamps to sv_maxvelocity and drops what is not finite.
pub fn check_velocity(v: &mut Vec3) {
    let fix = |c: f64| {
        if !c.is_finite() {
            0.0
        } else if c > SV_MAXVELOCITY {
            SV_MAXVELOCITY
        } else if c < -SV_MAXVELOCITY {
            -SV_MAXVELOCITY
        } else {
            c
        }
    };
    *v = Vec3::new(fix(v.x), fix(v.y), fix(v.z));
}

/// One tick of a flying entity.
pub fn physics_toss(world: &mut World, rules: &mut GameRules, id: i32, dt: f64) {
    let gravity = world.gravity;
    let Some(e) = world.entity(id) else { return };
    if e.flags & FL_ONGROUND != 0 && e.ground_entity != NO_ENTITY {
        // Resting: fall again if the ground went away.
        let gone = e.ground_entity != WORLD_ENTITY && world.entity(e.ground_entity).is_none();
        let still = e.velocity == Vec3::ZERO;
        if gone {
            if let Some(e) = world.entity_mut(id) {
                e.flags &= !FL_ONGROUND;
                e.ground_entity = NO_ENTITY;
            }
        } else if still {
            return;
        }
    }
    let Some(e) = world.entity_mut(id) else { return };
    check_velocity(&mut e.velocity);
    let v = e.velocity;
    let mut step = Vec3::new((v.x + e.base_velocity.x) * dt, (v.y + e.base_velocity.y) * dt, 0.0);
    if e.move_type == MOVETYPE_FLYGRAVITY && e.flags & FL_ONGROUND == 0 {
        let scale = if e.gravity == 0.0 || e.gravity.is_nan() { 1.0 } else { e.gravity };
        let new_z = v.z - scale * gravity * dt;
        step.z = ((v.z + new_z) * 0.5 + e.base_velocity.z) * dt;
        e.velocity.z = new_z;
    } else {
        step.z = (v.z + e.base_velocity.z) * dt;
    }

    let tr = push_entity(world, rules, id, step);
    let Some(e) = world.entity(id) else { return };
    if (tr.fraction == 1.0 && !tr.start_solid) || e.move_type == MOVETYPE_NONE {
        return;
    }
    match e.move_collide {
        MOVECOLLIDE_FLY_BOUNCE => resolve_fly_collision_bounce(world, rules, id, &tr, dt),
        MOVECOLLIDE_FLY_CUSTOM => world.resolve_fly_custom(rules, id, &tr, dt),
        // Slide along walls, stop on the ground.
        _ => resolve_fly_collision_slide(world, id, &tr),
    }
}

/// PhysicsPushEntity: moves an entity, stopping at the first thing it hits, and runs both touches.
pub fn push_entity(world: &mut World, rules: &mut GameRules, id: i32, step: Vec3) -> TraceResult {
    let mut out = TraceResult::default();
    let Some(e) = world.entity(id) else { return out };
    let end = e.origin + step;
    let (origin, mins, maxs) = (e.origin, e.mins, e.maxs);
    let filter = EntityFilter { pass: Some(id), group: e.collision_group, ..EntityFilter::default() };
    let mask = world.solid_mask(id);
    {
        let hit = |other: i32, mask: u32| world.should_hit(&filter, other, mask);
        world.trace_hull(origin, end, mins, maxs, mask, Some(&hit as TraceFilter), &mut out);
    }
    if !out.all_solid
        && let Some(e) = world.entity_mut(id)
    {
        e.origin = out.end_pos;
    }
    if out.fraction < 1.0 || out.start_solid {
        let other = if out.entity == WORLD_ENTITY || out.entity == NO_ENTITY { WORLD_ENTITY } else { out.entity };
        if world.entity(other).is_some() {
            world.physics_impact(rules, id, other, &out);
        }
    }
    out
}

fn land(e: &mut EntityCore, tr: &TraceResult) {
    e.flags |= FL_ONGROUND;
    e.ground_entity = if tr.entity == NO_ENTITY { WORLD_ENTITY } else { tr.entity };
    e.velocity = Vec3::ZERO;
}

pub fn resolve_fly_collision_bounce(world: &mut World, rules: &mut GameRules, id: i32, tr: &TraceResult, dt: f64) {
    let Some(e) = world.entity_mut(id) else { return };
    let mut elasticity = e.elasticity;
    if elasticity > 0.9 {
        elasticity = 0.9;
    }
    if elasticity < 0.0 {
        elasticity = 0.0;
    }
    let c = clip_velocity(e.velocity, tr.plane.normal, 2.0);
    let v = Vec3::new(c.x * elasticity, c.y * elasticity, c.z * elasticity);
    let t = v + e.base_velocity;
    let speed_sqr = t.x * t.x + t.y * t.y + t.z * t.z;
    e.velocity = v;
    if tr.plane.normal.z > 0.7 {
        if speed_sqr < 30.0 * 30.0 {
            land(e, tr);
        } else {
            // The rest of the tick sliding along the ground.
            let remain = (1.0 - tr.fraction) * dt;
            push_entity(world, rules, id, Vec3::new(t.x * remain, t.y * remain, t.z * remain));
        }
    }
}

pub fn resolve_fly_collision_slide(world: &mut World, id: i32, tr: &TraceResult) {
    let Some(e) = world.entity_mut(id) else { return };
    e.velocity = clip_velocity(e.velocity, tr.plane.normal, 1.0);
    let v = e.velocity;
    if tr.plane.normal.z > 0.7 && v.x * v.x + v.y * v.y + v.z * v.z < 30.0 * 30.0 {
        land(e, tr);
    }
}

/// PhysicsPushMove: moves a brush mover, carrying riders and shoving what is in the way. If something
/// cannot be moved out, everything goes back and false is returned (with the blocker).
pub fn push_move(
    world: &mut World,
    pusher: i32,
    new_origin: Vec3,
    new_angles: Vec3,
    unblockable_by_player: bool,
) -> Result<(), i32> {
    let Some(p) = world.entity(pusher) else { return Ok(()) };
    let (old_origin, old_angles, solid) = (p.origin, p.angles, p.is_solid());
    let d = new_origin - old_origin;
    if d == Vec3::ZERO && new_angles == old_angles {
        return Ok(());
    }
    let place = |world: &mut World, origin, angles| {
        if let Some(p) = world.entity_mut(pusher) {
            p.origin = origin;
            p.angles = angles;
        }
        world.sync_brush_model(pusher);
    };
    place(world, new_origin, new_angles);

    let mut pushed: Vec<(i32, Vec3)> = Vec::new();
    let mut blocked_by = None;
    for id in world.ids() {
        if blocked_by.is_some() || id == pusher {
            continue;
        }
        let is_player = world.is_player(id);
        let Some(e) = world.entity(id) else { continue };
        if e.move_type != MOVETYPE_WALK && e.move_type != MOVETYPE_FLYGRAVITY {
            continue;
        }
        if (!e.is_solid() && !is_player) || e.parent != NO_ENTITY || (is_player && !world.is_alive(id)) {
            continue;
        }
        let riding = e.ground_entity == pusher;
        let overlapping = solid && world.box_touches_brush_entity(pusher, e.origin + e.mins, e.origin + e.maxs);
        if !riding && !overlapping {
            continue;
        }
        pushed.push((id, e.origin));
        let end = e.origin + d;
        let (mins, maxs, group) = (e.mins, e.maxs, e.collision_group);
        if let Some(e) = world.entity_mut(id) {
            // Riders keep their footing; a shoved player loses it.
            if is_player && !riding {
                e.flags &= !FL_ONGROUND;
                e.ground_entity = NO_ENTITY;
            }
            e.origin = end;
        }
        let filter = EntityFilter { pass: Some(id), group, ..EntityFilter::default() };
        let mut tr = TraceResult::default();
        {
            let hit = |other: i32, mask: u32| world.should_hit(&filter, other, mask);
            world.trace_hull(end, end, mins, maxs, MASK_PLAYERSOLID, Some(&hit as TraceFilter), &mut tr);
        }
        if tr.start_solid && !(unblockable_by_player && is_player) {
            blocked_by = Some(id);
        } else if is_player {
            world.on_player_pushed(id);
        }
    }

    if let Some(blocker) = blocked_by {
        for (id, origin) in pushed {
            if let Some(e) = world.entity_mut(id) {
                e.origin = origin;
            }
        }
        place(world, old_origin, old_angles);
        return Err(blocker);
    }
    Ok(())
}

/// What a projectile carries (CBaseProjectile and CTFBaseRocket's shared state).
#[derive(Clone, Debug)]
pub struct ProjectileState {
    /// Damage at the centre or on a direct hit.
    pub damage: f64,
    pub crit_type: i32,
    pub launcher_def_index: i32,
    pub weapon_id: i32,
    pub kill_icon: String,
    /// Times airblasted.
    pub deflected: u32,
    /// Who last deflected it, and gets the kill.
    pub deflected_by: i32,
    /// The entity hit directly: full damage, no fall-off.
    pub enemy: i32,
    /// The client picks model and trail by this.
    pub kind: i32,
    /// Seconds before it removes itself (0 never).
    pub lifetime: f64,
    pub collide_with_teammates: bool,
    /// The last impact, while `touch` runs.
    pub impact: TraceResult,
}

impl Default for ProjectileState {
    fn default() -> Self {
        Self {
            damage: 0.0,
            crit_type: 0,
            launcher_def_index: -1,
            weapon_id: 0,
            kill_icon: String::new(),
            deflected: 0,
            deflected_by: NO_ENTITY,
            enemy: NO_ENTITY,
            kind: 0,
            lifetime: 0.0,
            collide_with_teammates: false,
            impact: TraceResult::default(),
        }
    }
}

impl ProjectileState {
    /// How a new projectile entity starts.
    pub fn init(core: &mut EntityCore) {
        core.solid = SOLID_BBOX;
        core.solid_flags = FSOLID_NOT_SOLID | FSOLID_TRIGGER;
        core.collision_group = collision_group::TF_ROCKETS;
        core.move_type = MOVETYPE_FLY;
        core.move_collide = MOVECOLLIDE_FLY_CUSTOM;
    }

    /// Enemies' team contents only, unless it collides with its own.
    pub fn solid_mask(&self, team: i32) -> u32 {
        let mut teams = CONTENTS_REDTEAM | CONTENTS_BLUETEAM;
        if !self.collide_with_teammates {
            if team == TF_TEAM_RED {
                teams = CONTENTS_BLUETEAM;
            } else if team == TF_TEAM_BLUE {
                teams = CONTENTS_REDTEAM;
            }
        }
        MASK_SOLID | teams
    }

    pub fn spawn(&self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let now = world.curtime;
        if let Some(e) = world.entity_mut(id) {
            e.spawn_time = now;
            if self.lifetime > 0.0 {
                e.next_think = now + self.lifetime;
            }
        }
    }

    /// The projectile's own networked fields, over the base's.
    pub fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        let n = NetValue::Num;
        match name {
            "vx" => n(core.velocity.x),
            "vy" => n(core.velocity.y),
            "vz" => n(core.velocity.z),
            "critical" => n(f64::from(self.crit_type)),
            "kind" => n(f64::from(self.kind)),
            "spawnTime" => n(core.spawn_time),
            _ => base_net_field(core, name),
        }
    }
}

/// A projectile with no behaviour of its own: it goes where it hits.
#[derive(Debug, Default)]
pub struct BaseProjectile {
    pub state: ProjectileState,
}

impl Class for BaseProjectile {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(world, rules, id);
    }
    /// The lifetime is over.
    fn think(&mut self, world: &mut World, _: &mut GameRules, id: i32) {
        world.remove(id);
    }
    fn solid_mask(&self, core: &EntityCore) -> u32 {
        self.state.solid_mask(core.team)
    }
    fn impact(&mut self, tr: &TraceResult, other: Option<i32>) {
        self.state.impact = tr.clone();
        if let Some(player) = other {
            self.state.enemy = player;
        }
    }
    fn touch(&mut self, world: &mut World, _: &mut GameRules, id: i32, _other: i32) {
        world.remove(id);
    }
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PROJECTILE)
    }
    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.state.net_field(core, name)
    }
}
