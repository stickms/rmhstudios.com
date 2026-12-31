//! `weapons/grenades.ts`: the pouch, which carries every kind with a count each, the throw, the grenade in the air, and
//! what each does: a blast, a flash, a smoke that blocks sight and puts out fires, a fire, a decoy's shots.

use super::{After, CsWeapon, Kind};
use crate::constants::*;
use crate::data::{GRENADE_KINDS, GrenadeKind, WeaponInfo, WeaponTable};
use crate::entities::any_class;
use crate::math;
use crate::net_schema::{NET_CS_AREA, NET_CS_GRENADE};
use crate::player::{self, cs_player, cs_player_mut};
use crate::tables::TABLES;
use crate::world::cs;
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::constants::*;
use source_sim::events::{EffectEvent, EffectKind, SoundEvent};
use source_sim::game::damage_info::{DMG_BLAST, DMG_BURN, DMG_NEVERGIB, DamageInfo};
use source_sim::game::entity::*;
use source_sim::game::physics::{MOVECOLLIDE_FLY_CUSTOM, ProjectileState, clip_velocity, push_entity};
use source_sim::game::rules::GameRules;
use source_sim::game::v::{angle_vectors, js};
use source_sim::game::world::{EntityFilter, World};
use source_sim::net::snapshot::NetValue;
use source_sim::types::{NO_ENTITY, TraceResult, UserCmd, WORLD_ENTITY};
use std::any::Any;
use std::sync::Arc;

const GRENADE_MINS: Vec3 = Vec3::new(-2.0, -2.0, -2.0);
const GRENADE_MAXS: Vec3 = Vec3::new(2.0, 2.0, 2.0);
pub const PROJECTILE_ENTITY: &str = "cs_grenade_projectile";
pub const AREA_ENTITY: &str = "cs_area";
/// A decoy's area: its fake gunfire.
pub const AREA_DECOY: i32 = -1;

pub fn grenade_limit(k: GrenadeKind) -> i32 {
    if k == GrenadeKind::Flashbang { GRENADE_LIMIT_FLASHBANG } else { GRENADE_LIMIT_DEFAULT }
}

// ── The pouch ────────────────────────────────────────────────────────────

pub const THROW_IDLE: i32 = 0;
/// The pin is pulled; letting go throws.
pub const THROW_PIN: i32 = 1;
pub const THROW_DONE: i32 = 2;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pouch {
    /// By `GRENADE_KINDS`.
    pub counts: [u8; 6],
    pub selected: usize,
    pub throw_state: i32,
    /// 1 overhand, 0 a lob, a half for both buttons.
    pub throw_strength: f64,
    #[serde(skip, default = "crate::checkpoint::table")]
    table: Arc<WeaponTable>,
}

impl Pouch {
    pub(super) fn new(table: Arc<WeaponTable>, info: &WeaponInfo) -> Self {
        let selected = info.grenade.unwrap_or_default().index();
        Self { counts: [0; 6], selected, throw_state: THROW_IDLE, throw_strength: 1.0, table }
    }

    pub fn kind(&self) -> GrenadeKind {
        GRENADE_KINDS[self.selected]
    }

    /// The item of the kind out.
    pub fn kind_info(&self) -> Option<&Arc<WeaponInfo>> {
        self.table.get(&format!("weapon_{}", self.kind().name()))
    }

    pub fn total(&self) -> i32 {
        self.counts.iter().map(|&c| i32::from(c)).sum()
    }

    fn count(&self, k: GrenadeKind) -> i32 {
        i32::from(self.counts[k.index()])
    }

    /// Fire grenades share one place.
    pub fn can_carry(&self, k: GrenadeKind) -> bool {
        if self.total() >= GRENADE_LIMIT_TOTAL {
            return false;
        }
        if matches!(k, GrenadeKind::Molotov | GrenadeKind::Incendiary) {
            return self.count(GrenadeKind::Molotov) + self.count(GrenadeKind::Incendiary) < GRENADE_LIMIT_DEFAULT;
        }
        self.count(k) < grenade_limit(k)
    }

    pub fn add(&mut self, k: GrenadeKind) -> bool {
        if !self.can_carry(k) {
            return false;
        }
        self.counts[k.index()] += 1;
        if self.counts[self.selected] == 0 {
            self.selected = k.index();
        }
        true
    }

    pub fn select(&mut self, k: GrenadeKind) -> bool {
        if self.counts[k.index()] == 0 {
            return false;
        }
        self.selected = k.index();
        true
    }

    pub(super) fn idle(&mut self) {
        self.throw_state = THROW_IDLE;
    }

    pub(super) fn pin_pulled(&self) -> bool {
        self.throw_state == THROW_PIN
    }

    pub(super) fn net_field(&self, name: &str) -> f64 {
        match name {
            "selected" => self.selected as f64,
            "throwState" => f64::from(self.throw_state),
            "throwStrength" => self.throw_strength,
            _ => count_field(name).map_or(0.0, |i| f64::from(self.counts[i])),
        }
    }

    pub(super) fn read_net(&mut self, n: &dyn Fn(&str) -> f64) {
        for (i, c) in self.counts.iter_mut().enumerate() {
            *c = n(&format!("cnt{i}")) as u8;
        }
        self.selected = (n("selected") as usize).min(GRENADE_KINDS.len() - 1);
        self.throw_state = n("throwState") as i32;
        self.throw_strength = n("throwStrength");
    }
}

/// `cnt0` to `cnt5`.
fn count_field(name: &str) -> Option<usize> {
    name.strip_prefix("cnt")?.parse().ok().filter(|&i| i < 6)
}

/// `slot4` again: the next kind carried.
pub fn cycle(x: &mut CsWeapon, t: f64) {
    let Some(p) = x.pouch_mut() else { return };
    for n in 1..=p.counts.len() {
        let i = (p.selected + n) % p.counts.len();
        if p.counts[i] > 0 {
            p.selected = i;
            x.deploy(t);
            return;
        }
    }
}

pub(super) fn frame(x: &mut CsWeapon, w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd) -> After {
    let t = w.curtime;
    let held = cmd.buttons & (IN_ATTACK | IN_ATTACK2);
    let Kind::Grenades(p) = &mut x.kind else { return After::Nothing };
    match p.throw_state {
        THROW_DONE => {
            if t < x.next_primary_attack {
                return After::Nothing;
            }
            if p.counts[p.selected] == 0 {
                if p.total() == 0 {
                    return After::SwitchAway;
                }
                cycle(x, t);
            }
            if let Some(p) = x.pouch_mut() {
                p.idle();
            }
            x.set_activity(VM_DRAW);
        }
        THROW_IDLE => {
            let ready = t >= x.next_primary_attack && p.counts[p.selected] > 0;
            if held != 0 && ready && !player::cannot_attack(w, rules, id) {
                p.throw_state = THROW_PIN;
                x.set_activity(VM_PULLPIN);
            }
        }
        // The pin is out: the strength follows the buttons.
        _ if held == IN_ATTACK | IN_ATTACK2 => p.throw_strength = 0.5,
        _ if held != 0 => p.throw_strength = if held == IN_ATTACK { 1.0 } else { 0.0 },
        _ => throw(x, w, rules, id, cmd, t),
    }
    After::Nothing
}

fn throw(x: &mut CsWeapon, w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd, t: f64) {
    let info = x.shown().clone();
    let Some(p) = x.pouch_mut() else { return };
    let (kind, strength) = (p.kind(), p.throw_strength);
    p.counts[p.selected] = p.counts[p.selected].wrapping_sub(1);
    p.throw_state = THROW_DONE;
    x.next_primary_attack = t + GRENADE_REDRAW_DELAY;
    x.last_fire_time = t;
    x.set_activity(VM_THROW);
    if let Some(p) = cs_player_mut(w, id) {
        p.do_animation_event(player::PLAYERANIMEVENT_ATTACK_PRIMARY);
        p.on_fired_weapon();
    }
    if !w.options.is_server {
        return;
    }
    // Raised toward the horizon, faster with strength, and carried by the thrower's own motion.
    let pitch = cmd.view_angles.x;
    let angles = Vec3::new(pitch - (10.0 * (90.0 - pitch.abs())) / 90.0, cmd.view_angles.y, 0.0);
    let (fwd, _, _) = angle_vectors(angles);
    let speed = js::min(GRENADE_THROW_SPEED, (90.0 - angles.x) * 6.5) * (0.3 + 0.7 * strength);
    let mut src = player::eye_position(w, id);
    src.z += strength * 12.0 - 12.0;
    let ahead = Vec3::new(src.x + fwd.x * 16.0, src.y + fwd.y * 16.0, src.z + fwd.z * 16.0);
    let filter = EntityFilter { pass: Some(id), group: collision_group::NONE, ..Default::default() };
    let mut tr = TraceResult::default();
    let f = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    w.trace_hull(src, ahead, GRENADE_MINS, GRENADE_MAXS, MASK_SOLID, Some(&f), &mut tr);
    let Some((v, team)) = w.entity(id).map(|e| (e.velocity, e.team)) else { return };
    let grenade = GrenadeProjectile { kind, info: Some(info), ..Default::default() };
    w.spawn_entity_class(rules, PROJECTILE_ENTITY, Box::new(grenade), |e| {
        e.origin = tr.end_pos;
        e.velocity = Vec3::new(
            fwd.x * speed + v.x * GRENADE_THROWER_VELOCITY,
            fwd.y * speed + v.y * GRENADE_THROWER_VELOCITY,
            fwd.z * speed + v.z * GRENADE_THROWER_VELOCITY,
        );
        e.owner = id;
        e.team = team;
        e.model = TABLES.thrown_models.get(kind.name()).cloned().unwrap_or_default();
    });
    w.emit_sound(SoundEvent { name: "Grenade.Throw".into(), entity: id, ..Default::default() });
}

// ── In the air ───────────────────────────────────────────────────────────

fn sound_at(w: &mut World, name: &str, pos: Vec3) {
    w.emit_sound(SoundEvent { name: name.into(), pos: Some(pos), ..Default::default() });
}

fn effect_at(w: &mut World, kind: EffectKind, system: &str, pos: Vec3) {
    w.emit_effect(EffectEvent { kind, pos, system: Some(system.into()), ..Default::default() });
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct GrenadeProjectile {
    pub state: ProjectileState,
    pub kind: GrenadeKind,
    #[serde(with = "crate::checkpoint::optional_item")]
    pub info: Option<Arc<WeaponInfo>>,
    pub detonated: bool,
}

impl GrenadeProjectile {
    fn is_fire(&self) -> bool {
        matches!(self.kind, GrenadeKind::Molotov | GrenadeKind::Incendiary)
    }

    pub fn detonate(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        if self.detonated {
            return;
        }
        self.detonated = true;
        let Some((at, owner, team)) = w.entity(id).map(|e| (e.origin, e.owner, e.team)) else { return };
        match self.kind {
            GrenadeKind::He => {
                let info = self.info.as_deref();
                let damage = info.map_or(0.0, |i| i.damage);
                let range = info.map_or(0.0, |i| i.range);
                let blast = Blast {
                    src: at,
                    damage: if damage == 0.0 { 99.0 } else { damage },
                    radius: if range != 0.0 && range < 4000.0 { range } else { 350.0 },
                    attacker: owner,
                    weapon_def_index: info.map_or(-1, |i| i.defindex),
                    kill_icon: "hegrenade",
                    damage_type: DMG_BLAST,
                };
                radius_damage(w, rules, &blast);
                effect_at(w, EffectKind::Explosion, "explosion_hegrenade_basic", at);
                sound_at(w, "BaseGrenade.Explode", at);
            }
            GrenadeKind::Flashbang => {
                flash_players(w, at);
                effect_at(w, EffectKind::Particle, "explosion_flashbang", at);
                sound_at(w, "Flashbang.Explode", at);
            }
            GrenadeKind::Smoke => {
                spawn_area(w, rules, AREA_SMOKE, at, SMOKE_RADIUS, SMOKE_DURATION, owner, team);
                sound_at(w, "BaseSmokeEffect.Sound", at);
            }
            GrenadeKind::Molotov | GrenadeKind::Incendiary => {
                // The fire lies on the ground under the burst.
                let mut tr = TraceResult::default();
                w.trace_line_world_only(at, Vec3::new(at.x, at.y, at.z - 256.0), MASK_SOLID, &mut tr);
                let ground = Vec3::new(tr.end_pos.x, tr.end_pos.y, tr.end_pos.z + 1.0);
                if smoke_covers(w, ground, INFERNO_MAX_RANGE) {
                    sound_at(w, "Molotov.Extinguish", ground);
                } else {
                    let (r, life) = (INFERNO_MAX_RANGE, INFERNO_FLAME_LIFETIME);
                    spawn_area(w, rules, AREA_FIRE, ground, r, life, owner, team);
                    sound_at(w, "Inferno.Start", ground);
                }
            }
            GrenadeKind::Decoy => {
                spawn_area(w, rules, AREA_DECOY, at, 0.0, DECOY_DURATION, owner, team);
            }
        }
        w.remove(id);
    }
}

impl Class for GrenadeProjectile {
    any_class!();

    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        core.move_type = MOVETYPE_FLYGRAVITY;
        core.move_collide = MOVECOLLIDE_FLY_CUSTOM;
        core.collision_group = collision_group::PROJECTILE;
        core.gravity = GRENADE_GRAVITY;
        core.elasticity = GRENADE_ELASTICITY;
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(w, rules, id);
        self.state.kind = self.kind.index() as i32;
        let fuse = match self.kind {
            GrenadeKind::He | GrenadeKind::Flashbang => GRENADE_FUSE,
            GrenadeKind::Molotov | GrenadeKind::Incendiary => MOLOTOV_DETONATE_TIME,
            _ => GRENADE_REST_FUSE,
        };
        let t = w.curtime;
        if let Some(e) = w.entity_mut(id) {
            e.mins = GRENADE_MINS;
            e.maxs = GRENADE_MAXS;
            e.solid = SOLID_BBOX;
            e.next_think = t + fuse;
        }
    }

    /// The fuse. A smoke or a decoy waits until it lies still.
    fn think(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        if self.detonated {
            return;
        }
        let t = w.curtime;
        let Some(e) = w.entity_mut(id) else { return };
        if matches!(self.kind, GrenadeKind::Smoke | GrenadeKind::Decoy)
            && e.flags & FL_ONGROUND == 0
            && js::hypot(&[e.velocity.x, e.velocity.y, e.velocity.z]) > 10.0
        {
            e.next_think = t + 0.1;
            return;
        }
        self.detonate(w, rules, id);
    }

    /// Off the world and players alike.
    fn solid_mask(&self, _: &EntityCore) -> u32 {
        MASK_SOLID
    }

    fn impact(&mut self, tr: &TraceResult, player: Option<i32>) {
        self.state.impact = tr.clone();
        if let Some(p) = player {
            self.state.enemy = p;
        }
    }

    fn touch(&mut self, w: &mut World, rules: &mut GameRules, id: i32, _: i32) {
        if self.detonated {
            return;
        }
        // A fire grenade bursts on a floor, not on a wall.
        if self.is_fire() && self.state.impact.plane.normal.z > 0.7 {
            self.detonate(w, rules, id);
            return;
        }
        let Some((o, v)) = w.entity(id).map(|e| (e.origin, e.velocity)) else { return };
        if js::hypot(&[v.x, v.y, v.z]) > 60.0 {
            let own = self.info.as_ref().map_or("", |i| i.shot_sound.as_str());
            let name = if own.is_empty() { "HEGrenade.Bounce" } else { own }.to_string();
            sound_at(w, &name, o);
        }
    }

    /// The bounce, and what the engine leaves to us: it may slide on into something in the same tick, which touches us
    /// again, but the class is out of its slot while this runs, so the engine's own call for that finds nobody.
    fn resolve_fly_collision(&mut self, w: &mut World, rules: &mut GameRules, id: i32, tr: &TraceResult, dt: f64) {
        if self.detonated {
            return;
        }
        let Some(e) = w.entity_mut(id) else { return };
        let c = clip_velocity(e.velocity, tr.plane.normal, 2.0);
        let elasticity = e.elasticity.clamp(0.0, 0.9);
        e.velocity = Vec3::new(c.x * elasticity, c.y * elasticity, c.z * elasticity);
        let t = e.velocity + e.base_velocity;
        if tr.plane.normal.z <= 0.7 {
            return;
        }
        if t.x * t.x + t.y * t.y + t.z * t.z < 30.0 * 30.0 {
            e.flags |= FL_ONGROUND;
            e.ground_entity = if tr.entity == NO_ENTITY { WORLD_ENTITY } else { tr.entity };
            e.velocity = Vec3::ZERO;
            return;
        }
        // The rest of the tick along the ground.
        let remain = (1.0 - tr.fraction) * dt;
        let next = push_entity(w, rules, id, Vec3::new(t.x * remain, t.y * remain, t.z * remain));
        if next.fraction < 1.0 || next.start_solid {
            let other = if next.entity == NO_ENTITY { WORLD_ENTITY } else { next.entity };
            if w.entity(other).is_some() {
                self.impact(&next, w.is_player(other).then_some(other));
                self.touch(w, rules, id, other);
            }
        }
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_CS_GRENADE)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.state.net_field(core, name)
    }
}

// ── Smoke, fire, the decoy ───────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct CsArea {
    /// `AREA_SMOKE`, `AREA_FIRE` or `AREA_DECOY`.
    pub kind: i32,
    pub radius: f64,
    pub started_at: f64,
    pub ends_at: f64,
    next_damage_at: f64,
}

impl CsArea {
    pub fn new(kind: i32, radius: f64, started_at: f64, ends_at: f64) -> Self {
        Self { kind, radius, started_at, ends_at, next_damage_at: 0.0 }
    }

    /// Whether a point is in it, an upright cylinder at `origin`.
    pub fn contains(&self, origin: Vec3, p: Vec3) -> bool {
        let dz = p.z - origin.z;
        if dz < -AREA_HEIGHT * 0.5 || dz > AREA_HEIGHT {
            return false;
        }
        js::hypot(&[p.x - origin.x, p.y - origin.y]) <= self.radius
    }

    fn burn(&self, w: &mut World, rules: &mut GameRules, id: i32, origin: Vec3, owner: i32) {
        let defindex = cs(w).weapons.get("weapon_molotov").map_or(-1, |i| i.defindex);
        for p in 1..=MAX_PLAYERS as i32 {
            let Some(at) = w.entity(p).map(|e| e.origin) else { continue };
            if !w.is_alive(p) || !self.contains(origin, at) {
                continue;
            }
            let info = DamageInfo {
                attacker: owner,
                inflictor: id,
                weapon_def_index: defindex,
                weapon_id: defindex,
                kill_icon: "inferno".into(),
                damage: INFERNO_DAMAGE * INFERNO_TICK,
                damage_type: DMG_BURN | DMG_NEVERGIB,
                position: at,
                ..Default::default()
            };
            w.apply_damage(rules, p, &info);
        }
    }
}

impl Class for CsArea {
    any_class!();

    fn init(&mut self, core: &mut EntityCore) {
        core.solid = SOLID_NONE;
        core.solid_flags |= FSOLID_NOT_SOLID;
        core.take_damage = DAMAGE_NO;
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_spawn(rules, id);
        let now = w.curtime;
        if let Some(e) = w.entity_mut(id) {
            e.next_think = now;
            if self.kind < 0 {
                e.effects |= EF_NODRAW;
            }
        }
    }

    fn think(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        let t = w.curtime;
        let Some((origin, owner)) = w.entity(id).map(|e| (e.origin, e.owner)) else { return };
        if t >= self.ends_at {
            if self.kind < 0 {
                let blast = Blast {
                    src: origin,
                    damage: 5.0,
                    radius: 40.0,
                    attacker: owner,
                    weapon_def_index: cs(w).weapons.get("weapon_decoy").map_or(-1, |i| i.defindex),
                    kill_icon: "decoy",
                    damage_type: DMG_BLAST,
                };
                radius_damage(w, rules, &blast);
                sound_at(w, "Decoy.Explode", origin);
            }
            w.remove(id);
            return;
        }
        if self.kind == AREA_FIRE {
            if smoke_covers(w, origin, self.radius * 0.5) {
                sound_at(w, "Molotov.Extinguish", origin);
                w.remove(id);
                return;
            }
            if t >= self.next_damage_at {
                self.next_damage_at = t + INFERNO_TICK;
                self.burn(w, rules, id, origin, owner);
            }
        } else if self.kind < 0 && w.options.is_server && w.random.random_int(0, 9) == 0 {
            sound_at(w, "Decoy.Shot", origin);
        }
        if let Some(e) = w.entity_mut(id) {
            e.next_think = t + if self.kind == AREA_SMOKE { 0.5 } else { 0.05 };
        }
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_CS_AREA)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "kind" => NetValue::Num(if self.kind < 0 { 255.0 } else { f64::from(self.kind) }),
            "radius" => NetValue::Num(self.radius),
            "startedAt" => NetValue::Num(self.started_at),
            "endsAt" => NetValue::Num(self.ends_at),
            _ => base_net_field(core, name),
        }
    }
}

/// Every area of a kind: where it is, and how wide.
fn areas(w: &World, kind: i32) -> impl Iterator<Item = (i32, Vec3, f64)> + '_ {
    w.ids().into_iter().filter_map(move |i| {
        let a = w.class::<CsArea>(i).filter(|a| a.kind == kind)?;
        Some((i, w.entity(i)?.origin, a.radius))
    })
}

fn spawn_area(
    w: &mut World,
    rules: &mut GameRules,
    kind: i32,
    at: Vec3,
    radius: f64,
    duration: f64,
    owner: i32,
    team: i32,
) -> i32 {
    let now = w.curtime;
    let area = Box::new(CsArea::new(kind, radius, now, now + duration));
    let id = w.spawn_entity_class(rules, AREA_ENTITY, area, |e| {
        e.owner = owner;
        e.team = team;
        e.origin = at;
    });
    if kind == AREA_SMOKE {
        // A smoke that lands on a fire puts it out.
        let out: Vec<i32> = areas(w, AREA_FIRE)
            .filter(|&(_, o, r)| js::hypot(&[o.x - at.x, o.y - at.y]) < radius + r * 0.5)
            .map(|a| a.0)
            .collect();
        for fire in out {
            w.remove(fire);
        }
    }
    id
}

/// Whether a point is within `margin` of a smoke.
pub fn smoke_covers(w: &World, p: Vec3, margin: f64) -> bool {
    areas(w, AREA_SMOKE)
        .any(|(_, o, r)| js::hypot(&[p.x - o.x, p.y - o.y]) <= r + margin && (p.z - o.z).abs() < AREA_HEIGHT * 1.5)
}

/// Whether a smoke, taken as a ball, stands between two points.
pub fn smoke_blocks_line(w: &World, a: Vec3, b: Vec3) -> bool {
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let len2 = dx * dx + dy * dy + dz * dz;
    areas(w, AREA_SMOKE).any(|(_, c, r)| {
        let cz = c.z + 32.0;
        let tt = if len2 > 0.0 { ((c.x - a.x) * dx + (c.y - a.y) * dy + (cz - a.z) * dz) / len2 } else { 0.0 };
        let tt = tt.clamp(0.0, 1.0);
        let px = a.x + dx * tt - c.x;
        let py = a.y + dy * tt - c.y;
        let pz = a.z + dz * tt - cz;
        px * px + py * py + pz * pz < r * r
    })
}

// ── Blasts and flashes ───────────────────────────────────────────────────

pub struct Blast<'a> {
    pub src: Vec3,
    pub damage: f64,
    pub radius: f64,
    pub attacker: i32,
    pub weapon_def_index: i32,
    pub kill_icon: &'a str,
    pub damage_type: u32,
}

/// `csRadiusDamage`: everything in reach that the blast can see, falling off as a bell curve.
pub fn radius_damage(w: &mut World, rules: &mut GameRules, b: &Blast) {
    if !w.options.is_server || b.radius <= 0.0 {
        return;
    }
    let sigma = b.radius * HE_FALLOFF_SIGMA_FRACTION;
    for id in w.entities_in_sphere(b.src, b.radius) {
        let Some(spot) = w.entity(id).filter(|e| e.take_damage != DAMAGE_NO).map(EntityCore::world_space_center) else {
            continue;
        };
        // The body's centre in sight, else its eyes.
        let mut tr = TraceResult::default();
        let mut sees = |w: &World, at: Vec3| {
            w.trace_line_world_only(b.src, at, MASK_SOLID, &mut tr);
            tr.fraction >= 1.0 || tr.entity == id
        };
        if !sees(w, spot) && !(w.is_player(id) && sees(w, player::eye_position(w, id))) {
            continue;
        }
        let d = js::hypot(&[spot.x - b.src.x, spot.y - b.src.y, spot.z - b.src.z]);
        if d > b.radius {
            continue;
        }
        let damage = b.damage * math::exp(-(d * d) / (2.0 * sigma * sigma));
        if damage < 1.0 {
            continue;
        }
        let s = (js::min(damage, 100.0) * 4.0) / js::max(1.0, d);
        let info = DamageInfo {
            attacker: b.attacker,
            inflictor: b.attacker,
            weapon_def_index: b.weapon_def_index,
            weapon_id: b.weapon_def_index,
            kill_icon: b.kill_icon.into(),
            damage,
            base_damage: b.damage,
            damage_type: b.damage_type,
            position: b.src,
            force: Vec3::new((spot.x - b.src.x) * s, (spot.y - b.src.y) * s, (spot.z - b.src.z) * s),
            ..Default::default()
        };
        w.apply_damage(rules, id, &info);
    }
}

/// How much a flash blinds a viewer, 0 to 1: by distance, and by how far they look away.
pub fn flash_amount(eye: Vec3, forward: Vec3, at: Vec3) -> f64 {
    let (dx, dy, dz) = (at.x - eye.x, at.y - eye.y, at.z - eye.z);
    let d = js::hypot(&[dx, dy, dz]);
    if d >= FLASH_MAX_RANGE {
        return 0.0;
    }
    let distance =
        if d <= FLASH_FULL_RANGE { 1.0 } else { 1.0 - (d - FLASH_FULL_RANGE) / (FLASH_MAX_RANGE - FLASH_FULL_RANGE) };
    let dot = if d > 1e-3 { (forward.x * dx + forward.y * dy + forward.z * dz) / d } else { 1.0 };
    let angle = if dot >= 0.6 {
        1.0
    } else if dot >= -0.3 {
        0.4 + ((dot + 0.3) / 0.9) * 0.6
    } else {
        0.25
    };
    distance * angle
}

/// Blinds everyone who can see it, the thrower included.
pub fn flash_players(w: &mut World, at: Vec3) {
    let t = w.curtime;
    for id in 1..=MAX_PLAYERS as i32 {
        if !w.is_alive(id) {
            continue;
        }
        let Some(angles) = cs_player(w, id).map(|p| p.eye_angles) else { continue };
        let eye = player::eye_position(w, id);
        let mut tr = TraceResult::default();
        w.trace_line_world_only(at, eye, MASK_SOLID, &mut tr);
        if tr.fraction < 1.0 || smoke_blocks_line(w, at, eye) {
            continue;
        }
        let amount = flash_amount(eye, angle_vectors(angles).0, at);
        if amount <= 0.0 {
            continue;
        }
        let duration = FLASH_MAX_DURATION * amount;
        if let Some(p) = cs_player_mut(w, id)
            && duration > p.flash_at + p.flash_duration - t
        {
            p.flash_at = t;
            p.flash_duration = duration;
            p.flash_alpha = js::min(255.0, 255.0 * js::min(1.0, amount * 1.5));
        }
    }
}
