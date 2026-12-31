//! `sim/triggers.ts`: the trigger brushes, the filters and TF's respawn room, resupply and no-build volumes.

use super::conditions::tf_cond;
use super::damage_info::{DamageInfo, TF_DMG_CUSTOM_TRIGGER_HURT};
use super::entity::*;
use super::player::{self, TF_REGENERATE_NEXT_USE_TIME};
use super::rules::{GR_STATE_TEAM_WIN, GameRules};
use super::text::atoi;
use super::v::{angle_vectors, js};
use super::world::{Factory, World};
use crate::Vec3;
use crate::constants::*;
use crate::events::{Recipients, SoundEvent};
use crate::types::NO_ENTITY;
use source_formats::keyvalues::js_parse_float;
use std::any::Any;

pub const SF_TRIGGER_ALLOW_CLIENTS: u32 = 0x01;
pub const SF_TRIGGER_ALLOW_NPCS: u32 = 0x02;
pub const SF_TRIGGER_ALLOW_PHYSICS: u32 = 0x08;
pub const SF_TRIGGER_ONLY_CLIENTS_IN_VEHICLES: u32 = 0x20;
pub const SF_TRIGGER_ALLOW_ALL: u32 = 0x40;
pub const SF_TRIG_PUSH_ONCE: u32 = 0x80;
pub const SF_TRIG_TOUCH_DEBRIS: u32 = 0x400;
pub const SF_TRIGGER_DISALLOW_BOTS: u32 = 0x1000;
pub const SF_TELEPORT_PRESERVE_ANGLES: u32 = 0x20;
const DAMAGEMODEL_DOUBLE_FORGIVENESS: f64 = 1.0;
const TRIGGER_HURT_FORGIVE_TIME: f64 = 3.0;

macro_rules! any {
    () => {
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    };
}

fn kv_string(world: &World, id: i32, key: &str) -> String {
    world.entity(id).map_or_else(String::new, |e| e.kv_string(key, "").to_owned())
}

fn kv_number(world: &World, id: i32, key: &str, fallback: f64) -> f64 {
    world.entity(id).map_or(fallback, |e| e.kv_number(key, fallback))
}

fn kv_bool(world: &World, id: i32, key: &str, fallback: bool) -> bool {
    world.entity(id).map_or(fallback, |e| e.kv_bool(key, fallback))
}

fn has_flag(world: &World, id: i32, flag: u32) -> bool {
    world.entity(id).is_some_and(|e| e.has_spawn_flags(flag))
}

fn handle(world: &World, id: i32) -> Option<Handle> {
    world.entity(id).map(EntityCore::handle)
}

fn first_named(world: &World, name: &str) -> Option<i32> {
    world.find_by_name(name, None, None, None).first().copied()
}

fn set_team(world: &mut World, id: i32, team: i32) {
    if let Some(e) = world.entity_mut(id) {
        e.team = team;
    }
}

// ── Filters ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FilterKind {
    /// CBaseFilter alone passes everything.
    Name,
    Class,
    Team,
    TfTeam,
    Multi,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Filter {
    pub kind: FilterKind,
    pub negated: bool,
    control_point: String,
    filters: Vec<Handle>,
    filter_type: f64,
}

impl Filter {
    fn new(kind: FilterKind) -> Self {
        Self { kind, negated: false, control_point: String::new(), filters: Vec::new(), filter_type: 0.0 }
    }
}

impl World {
    /// Whether the filter `filter` passes `entity` for `caller`; `true` when there is no such filter.
    pub fn passes_filter(&self, rules: &GameRules, filter: i32, caller: Option<i32>, entity: i32) -> bool {
        self.with_volume(filter, |c| c.passes_filter(self, rules, filter, caller, entity)).flatten().unwrap_or(true)
    }
}

impl Class for Filter {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        self.negated = kv_bool(world, id, "Negated", false);
        if self.kind == FilterKind::TfTeam {
            self.control_point = kv_string(world, id, "controlpoint");
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        if self.kind != FilterKind::Multi {
            return;
        }
        self.filter_type = kv_number(world, id, "FilterType", 0.0);
        self.filters.clear();
        for i in 1..=10 {
            let name = kv_string(world, id, &format!("Filter{i:02}"));
            if name.is_empty() {
                continue;
            }
            if let Some(f) = first_named(world, &name)
                && f != id
                && world.with_volume(f, |c| c.is_filter()).unwrap_or(false)
                && let Some(h) = handle(world, f)
            {
                self.filters.push(h);
            }
        }
    }

    fn is_filter(&self) -> bool {
        true
    }

    fn passes_filter(
        &self,
        world: &World,
        rules: &GameRules,
        id: i32,
        caller: Option<i32>,
        entity: i32,
    ) -> Option<bool> {
        let other = world.entity(entity)?;
        let me = world.entity(id)?;
        // The winners pass every team filter in the bonus round.
        if self.kind == FilterKind::TfTeam && rules.state == GR_STATE_TEAM_WIN && rules.winning_team == other.team {
            return Some(!self.negated);
        }
        let pass = match self.kind {
            FilterKind::Name => {
                let name = me.kv_string("filtername", "").to_lowercase();
                match name.strip_suffix('*') {
                    Some(prefix) => other.targetname_lower().starts_with(prefix),
                    None => other.targetname_lower() == name,
                }
            }
            FilterKind::Class => other.classname == me.kv_string("filterclass", "").to_lowercase(),
            FilterKind::Team => f64::from(other.team) == me.kv_number("filterteam", 0.0),
            FilterKind::TfTeam => other.team == me.team,
            FilterKind::Multi => {
                let passes =
                    |f: &Handle| world.get(*f).is_none_or(|_| world.passes_filter(rules, f.id, caller, entity));
                if self.filters.is_empty() {
                    true
                } else if self.filter_type == 0.0 {
                    self.filters.iter().all(passes)
                } else {
                    self.filters.iter().any(passes)
                }
            }
        };
        Some(pass != self.negated)
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "testactivator" => {
                if let Some(a) = input.activator.filter(|&h| world.get(h).is_some()) {
                    let caller = input.caller.and_then(|h| world.get(h)).map(|e| e.id);
                    let pass = self.passes_filter(world, rules, id, caller, a.id).unwrap_or(true);
                    world.fire_output(id, if pass { "OnPass" } else { "OnFail" }, Some(a), "", 0.0);
                }
                true
            }
            "roundactivate" if self.kind == FilterKind::TfTeam => {
                if !self.control_point.is_empty()
                    && let Some(team) =
                        first_named(world, &self.control_point).and_then(|cp| world.entity(cp)).map(|e| e.team)
                {
                    set_team(world, id, team);
                }
                true
            }
            "roundspawn" if self.kind == FilterKind::TfTeam => true,
            _ => world.base_accept_input(rules, id, input),
        }
    }
}

// ── Base trigger ─────────────────────────────────────────────────────────

/// CBaseTrigger's state and behaviour, held by every trigger class.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct TriggerBase {
    pub disabled: bool,
    filter_name: String,
    pub filter: Option<Handle>,
    /// Who passed the filters and is touching, in touch order.
    pub touching: Vec<Handle>,
}

impl TriggerBase {
    pub fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.solid = SOLID_BSP;
            e.solid_flags |= FSOLID_TRIGGER | FSOLID_NOT_SOLID;
        }
        self.disabled = kv_bool(world, id, "StartDisabled", false);
        self.filter_name = kv_string(world, id, "filtername");
        world.set_brush_solid(id, false);
        world.register_trigger(id);
    }

    pub fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        if !self.filter_name.is_empty() {
            self.filter = first_named(world, &self.filter_name)
                .filter(|&f| world.with_volume(f, |c| c.is_filter()).unwrap_or(false))
                .and_then(|f| handle(world, f));
        }
    }

    /// PassesTriggerFilters. With no rules (an entity removed while they run) a filter passes.
    pub fn passes(&self, world: &World, rules: Option<&GameRules>, id: i32, other: i32) -> bool {
        let (Some(me), Some(e)) = (world.entity(id), world.entity(other)) else { return false };
        let player = world.tf_player(other);
        let allowed = me.has_spawn_flags(SF_TRIGGER_ALLOW_ALL)
            || (me.has_spawn_flags(SF_TRIGGER_ALLOW_CLIENTS) && player.is_some())
            || (me.has_spawn_flags(SF_TRIGGER_ALLOW_PHYSICS) && player.is_none() && e.move_type != MOVETYPE_PUSH)
            || (me.has_spawn_flags(SF_TRIGGER_ALLOW_NPCS) && world.is_base_object(other));
        if !allowed {
            return false;
        }
        if let Some(p) = player
            && (!world.is_alive(other)
                || me.has_spawn_flags(SF_TRIGGER_ONLY_CLIENTS_IN_VEHICLES)
                || (me.has_spawn_flags(SF_TRIGGER_DISALLOW_BOTS) && p.is_bot))
        {
            return false;
        }
        match (self.filter.filter(|&h| world.get(h).is_some()), rules) {
            (Some(f), Some(rules)) => world.passes_filter(rules, f.id, Some(id), other),
            _ => true,
        }
    }

    pub fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) -> bool {
        if !self.passes(world, Some(rules), id, other) {
            return false;
        }
        let Some(h) = handle(world, other) else { return false };
        let added = !self.touching.contains(&h);
        if added {
            self.touching.push(h);
        }
        world.fire_output(id, "OnStartTouch", Some(h), "", 0.0);
        let all = added && self.touching.len() == 1;
        if all {
            world.fire_output(id, "OnStartTouchAll", Some(h), "", 0.0);
        }
        all
    }

    /// Whether that was the last one.
    pub fn end_touch(&mut self, world: &mut World, id: i32, other: i32) -> bool {
        // A removed entity's handle is the one in the list.
        let Some(i) = self.touching.iter().position(|h| h.id == other) else { return false };
        let h = self.touching.remove(i);
        world.fire_output(id, "OnEndTouch", Some(h), "", 0.0);
        // Drop dead and removed touchers, like the SDK's sweep.
        self.touching.retain(|&e| world.get(e).is_some() && (world.tf_player(e.id).is_none() || world.is_alive(e.id)));
        if !self.touching.is_empty() {
            return false;
        }
        world.fire_output(id, "OnEndTouchAll", Some(h), "", 0.0);
        true
    }

    pub fn wants(&self, world: &World, id: i32, other: i32) -> bool {
        world.tf_player(other).is_some()
            || has_flag(
                world,
                id,
                SF_TRIGGER_ALLOW_ALL | SF_TRIGGER_ALLOW_NPCS | SF_TRIGGER_ALLOW_PHYSICS | SF_TRIG_TOUCH_DEBRIS,
            )
    }
}

/// The trigger classes: the base with one behaviour.
pub trait Trigger: Any + Send {
    fn base(&mut self) -> &mut TriggerBase;

    /// EndAllTouches, for a class that is running.
    fn end_all(&mut self, world: &mut World, rules: &mut GameRules, id: i32)
    where
        Self: Class,
    {
        let Some(h) = handle(world, id) else { return };
        for e in world.take_links(h) {
            Class::end_touch(self, world, Some(rules), id, e.id);
        }
    }

    /// The inputs every trigger takes.
    fn trigger_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool
    where
        Self: Class,
    {
        let activator = input.activator.filter(|&h| world.get(h).is_some());
        let disabled = self.base().disabled;
        let wanted = match input.name {
            "enable" => Some(false),
            "disable" => Some(true),
            "toggle" => Some(!disabled),
            _ => None,
        };
        if let Some(wanted) = wanted {
            if wanted != disabled {
                self.base().disabled = wanted;
                if wanted {
                    self.end_all(world, rules, id);
                } else if let Some(h) = handle(world, id) {
                    world.reset_trigger_touches(h);
                }
            }
            return true;
        }
        match input.name {
            // A volume ends its touches as it goes; `World::remove` cannot reach a running class.
            "kill" | "killhierarchy" => {
                self.end_all(world, rules, id);
                world.base_accept_input(rules, id, input)
            }
            "touchtest" => {
                let out = if self.base().touching.is_empty() { "OnNotTouching" } else { "OnTouching" };
                world.fire_output(id, out, activator, "", 0.0);
                true
            }
            "starttouch" => {
                if let Some(a) = activator {
                    Class::start_touch(self, world, rules, id, a.id);
                }
                true
            }
            "endtouch" => {
                if let Some(a) = activator {
                    Class::end_touch(self, world, Some(rules), id, a.id);
                }
                true
            }
            _ => world.base_accept_input(rules, id, input),
        }
    }
}

/// The parts of [`Class`] every trigger shares.
macro_rules! trigger_volume {
    () => {
        fn is_trigger_class(&self) -> bool {
            true
        }
        fn touch_disabled(&self) -> bool {
            self.base.disabled
        }
        fn touches_box(&self, world: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
            world.box_touches_brush_entity(id, mins, maxs)
        }
    };
}

macro_rules! trigger_base {
    ($t:ty) => {
        impl Trigger for $t {
            fn base(&mut self) -> &mut TriggerBase {
                &mut self.base
            }
        }
    };
}

// ── trigger_multiple / trigger_once ──────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct TriggerMultiple {
    pub base: TriggerBase,
    pub once: bool,
    pub wait: f64,
    ready_at: f64,
    spent: bool,
}
trigger_base!(TriggerMultiple);

impl Class for TriggerMultiple {
    any!();
    trigger_volume!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        let w = kv_number(world, id, "wait", 0.0);
        self.wait = if self.once {
            -1.0
        } else if w == 0.0 {
            0.2
        } else {
            w
        };
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
    }

    fn wants_toucher(&self, world: &World, id: i32, other: i32) -> bool {
        self.base.wants(world, id, other)
    }

    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.base.start_touch(world, rules, id, other);
    }

    fn end_touch(&mut self, world: &mut World, _: Option<&mut GameRules>, id: i32, other: i32) {
        self.base.end_touch(world, id, other);
    }

    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.base.disabled || self.spent || !self.base.passes(world, Some(rules), id, other) {
            return;
        }
        let t = world.curtime;
        if self.ready_at > t {
            return;
        }
        world.fire_output(id, "OnTrigger", handle(world, other), "", 0.0);
        if self.wait > 0.0 {
            self.ready_at = t + self.wait;
        } else {
            // trigger_once: stop touching and go shortly after.
            self.spent = true;
            if let Some(e) = world.entity_mut(id) {
                e.next_think = t + 0.1;
            }
        }
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        if self.spent {
            self.end_all(world, rules, id);
            world.remove(id);
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        self.trigger_input(world, rules, id, input)
    }
}

// ── trigger_hurt ─────────────────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct TriggerHurt {
    pub base: TriggerBase,
    pub damage: f64,
    original_damage: f64,
    damage_cap: f64,
    damage_type: u32,
    damage_model: f64,
    dmg_reset_time: f64,
    hurt_this_pass: Vec<Handle>,
    /// The hurt think is set.
    thinking: bool,
}
trigger_base!(TriggerHurt);

impl TriggerHurt {
    fn hurt(&mut self, world: &mut World, rules: Option<&mut GameRules>, id: i32, other: i32, amount: f64) -> bool {
        let Some((take, h)) = world.entity(other).map(|e| (e.take_damage, e.handle())) else { return false };
        if take == DAMAGE_NO || !self.base.passes(world, rules.as_deref(), id, other) {
            return false;
        }
        if amount < 0.0 {
            world.take_health(other, -amount, self.damage_type & DMG_IGNORE_MAXHEALTH_BIT != 0);
        } else if let Some(rules) = rules {
            let center = world.entity(id).map_or(Vec3::ZERO, EntityCore::world_space_center);
            let position = world.entity(other).map_or(Vec3::ZERO, |e| {
                let mut p = Vec3::ZERO;
                for a in 0..3 {
                    p.set(
                        a,
                        js::min(
                            js::max(center.get(a), e.origin.get(a) + e.mins.get(a)),
                            e.origin.get(a) + e.maxs.get(a),
                        ),
                    );
                }
                p
            });
            let info = DamageInfo {
                attacker: id,
                inflictor: id,
                damage: amount,
                base_damage: amount,
                damage_for_force: 0.0,
                damage_type: self.damage_type,
                custom_kill: TF_DMG_CUSTOM_TRIGGER_HURT,
                kill_icon: "trigger_hurt".into(),
                position,
                ..DamageInfo::default()
            };
            world.apply_damage(rules, other, &info);
        }
        let out = if world.tf_player(other).is_some() { "OnHurtPlayer" } else { "OnHurt" };
        world.fire_output(id, out, Some(h), "", 0.0);
        self.hurt_this_pass.push(h);
        true
    }

    fn hurt_all(&mut self, world: &mut World, rules: &mut GameRules, id: i32, dt: f64) -> usize {
        let mut count = 0;
        self.hurt_this_pass.clear();
        let Some(me) = handle(world, id) else { return 0 };
        for e in world.trigger_links(me) {
            if world.get(e).is_some() && self.hurt(world, Some(rules), id, e.id, self.damage * dt) {
                count += 1;
            }
        }
        if self.damage_model == DAMAGEMODEL_DOUBLE_FORGIVENESS {
            if count == 0 {
                if world.curtime > self.dmg_reset_time {
                    self.damage = self.original_damage;
                }
            } else {
                self.damage = js::min(self.damage * 2.0, self.damage_cap);
                self.dmg_reset_time = world.curtime + TRIGGER_HURT_FORGIVE_TIME;
            }
        }
        count
    }
}

/// DMG_IGNORE_MAXHEALTH.
const DMG_IGNORE_MAXHEALTH_BIT: u32 = super::damage_info::DMG_IGNORE_MAXHEALTH;

impl Class for TriggerHurt {
    any!();
    trigger_volume!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        self.damage = kv_number(world, id, "damage", 10.0);
        self.original_damage = self.damage;
        self.damage_cap = kv_number(world, id, "damagecap", 20.0);
        self.damage_type = js::to_int32(kv_number(world, id, "damagetype", 0.0)) as u32;
        self.damage_model = kv_number(world, id, "damagemodel", 0.0);
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
    }

    fn wants_toucher(&self, world: &World, id: i32, other: i32) -> bool {
        self.base.wants(world, id, other)
    }

    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.base.start_touch(world, rules, id, other);
    }

    fn end_touch(&mut self, world: &mut World, rules: Option<&mut GameRules>, id: i32, other: i32) {
        // Anyone who leaves without having been hurt takes half a second's worth now.
        if self.base.passes(world, rules.as_deref(), id, other) && !self.hurt_this_pass.iter().any(|h| h.id == other) {
            self.hurt(world, rules, id, other, self.damage * 0.5);
        }
        self.base.end_touch(world, id, other);
    }

    fn touch(&mut self, world: &mut World, _: &mut GameRules, id: i32, _: i32) {
        if self.base.disabled || self.thinking {
            return;
        }
        self.thinking = true;
        let now = world.curtime;
        if let Some(e) = world.entity_mut(id) {
            e.next_think = now;
        }
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        if !self.thinking {
            return;
        }
        let hurt = self.hurt_all(world, rules, id, 0.5);
        self.thinking = hurt > 0;
        let at = if hurt > 0 { world.curtime + 0.5 } else { -1.0 };
        if let Some(e) = world.entity_mut(id) {
            e.next_think = at;
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        if input.name == "setdamage" {
            let v = js_parse_float(input.value);
            self.damage = if v.is_nan() { 0.0 } else { v };
            return true;
        }
        self.trigger_input(world, rules, id, input)
    }
}

// ── trigger_push ─────────────────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct TriggerPush {
    pub base: TriggerBase,
    push_dir: Vec3,
    speed: f64,
}
trigger_base!(TriggerPush);

impl Class for TriggerPush {
    any!();
    trigger_volume!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        let a = world.entity(id).and_then(|e| e.kv.as_ref()?.get_vec3("pushdir")).unwrap_or(Vec3::ZERO);
        self.push_dir = angle_vectors(a).0;
        let s = kv_number(world, id, "speed", 0.0);
        self.speed = if s == 0.0 { 100.0 } else { s };
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
    }

    fn wants_toucher(&self, world: &World, id: i32, other: i32) -> bool {
        self.base.wants(world, id, other)
    }

    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.base.start_touch(world, rules, id, other);
    }

    fn end_touch(&mut self, world: &mut World, _: Option<&mut GameRules>, id: i32, other: i32) {
        self.base.end_touch(world, id, other);
    }

    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.base.disabled {
            return;
        }
        let player = world.tf_player(other).is_some();
        let Some(e) = world.entity(other) else { return };
        let move_type = world.tf_player(other).map_or(e.move_type, |p| p.mv.move_type);
        if move_type == MOVETYPE_PUSH || move_type == MOVETYPE_NONE || (!e.is_solid() && !player) {
            return;
        }
        if !self.base.passes(world, Some(rules), id, other) || e.parent != NO_ENTITY {
            return;
        }
        let (flags, base) = (e.flags, e.base_velocity);
        let mut p = self.push_dir * self.speed;
        if has_flag(world, id, SF_TRIG_PUSH_ONCE) {
            if let Some(e) = world.entity_mut(other) {
                e.velocity += p;
            }
            if p.z > 0.0 {
                world.clear_ground(other);
            }
            self.end_all(world, rules, id);
            world.remove(id);
            return;
        }
        if flags & FL_BASEVELOCITY != 0 {
            p += base;
        }
        if p.z > 0.0 && world.is_on_ground(other) {
            world.clear_ground(other);
            if let Some(e) = world.entity_mut(other) {
                e.origin.z += 1.0;
            }
        }
        if let Some(e) = world.entity_mut(other) {
            e.base_velocity = p;
            e.flags |= FL_BASEVELOCITY;
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        self.trigger_input(world, rules, id, input)
    }
}

// ── trigger_teleport ─────────────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct TriggerTeleport {
    pub base: TriggerBase,
}
trigger_base!(TriggerTeleport);

impl Class for TriggerTeleport {
    any!();
    trigger_volume!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
    }

    fn wants_toucher(&self, world: &World, id: i32, other: i32) -> bool {
        self.base.wants(world, id, other)
    }

    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.base.start_touch(world, rules, id, other);
    }

    fn end_touch(&mut self, world: &mut World, _: Option<&mut GameRules>, id: i32, other: i32) {
        self.base.end_touch(world, id, other);
    }

    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.base.disabled || !self.base.passes(world, Some(rules), id, other) {
            return;
        }
        let find = |world: &World, name: String| {
            let who = handle(world, other);
            (!name.is_empty()).then(|| world.find_by_name(&name, Some(id), who, who).first().copied()).flatten()
        };
        let target = find(world, kv_string(world, id, "target"));
        let Some((to, angles)) = target.and_then(|t| world.entity(t)).map(|t| (t.origin, t.angles)) else { return };
        let landmark = find(world, kv_string(world, id, "landmark")).and_then(|l| world.entity(l)).map(|l| l.origin);
        let mut d = to;
        if let Some(l) = landmark
            && let Some(e) = world.entity(other)
        {
            d += e.origin - l;
        }
        let keep = landmark.is_some() || has_flag(world, id, SF_TELEPORT_PRESERVE_ANGLES);
        world.teleport_entity(other, d, (!keep).then_some(angles), None);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        self.trigger_input(world, rules, id, input)
    }
}

// ── func_respawnroom ─────────────────────────────────────────────────────

#[derive(serde::Serialize, serde::Deserialize)]
pub struct FuncRespawnRoom {
    pub base: TriggerBase,
    pub active: bool,
    original_team: i32,
    pub visualizers: Vec<Handle>,
}
trigger_base!(FuncRespawnRoom);

impl Default for FuncRespawnRoom {
    fn default() -> Self {
        Self { base: TriggerBase::default(), active: true, original_team: 0, visualizers: Vec::new() }
    }
}

impl FuncRespawnRoom {
    fn set_active(&mut self, world: &mut World, rules: &mut GameRules, id: i32, active: bool) {
        if self.active == active {
            return;
        }
        self.end_all(world, rules, id);
        self.active = active;
        for v in self.visualizers.clone() {
            if world.get(v).is_some() {
                world.with_class::<RespawnRoomVisualizer, _>(v.id, |c, w| c.set_active(w, v.id, active));
            }
        }
        if let Some(h) = handle(world, id) {
            world.reset_trigger_touches(h);
        }
    }

    fn change_team(&mut self, world: &mut World, rules: &mut GameRules, id: i32, team: i32) {
        self.end_all(world, rules, id);
        set_team(world, id, team);
        for v in self.visualizers.clone() {
            if world.get(v).is_some() {
                world.with_class::<RespawnRoomVisualizer, _>(v.id, |c, w| c.change_team(w, v.id, team));
            }
        }
        if let Some(h) = handle(world, id) {
            world.reset_trigger_touches(h);
        }
    }

    /// The counts a player keeps of the rooms it is in.
    fn count(&self, world: &mut World, id: i32, other: i32, delta: i32) {
        let team = world.entity(id).map_or(0, |e| e.team);
        let theirs = world.entity(other).map_or(0, |e| e.team);
        let own = self.active && (team == TEAM_UNASSIGNED || team == theirs);
        if let Some(p) = world.tf_player_mut(other) {
            p.respawn_touch_count = (p.respawn_touch_count + delta).max(0);
            if own {
                p.own_respawn_room_count = (p.own_respawn_room_count + delta).max(0);
            }
        }
    }
}

impl Class for FuncRespawnRoom {
    any!();
    trigger_volume!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        // Every player counts, whatever the spawnflags.
        if let Some(e) = world.entity_mut(id) {
            e.spawnflags |= SF_TRIGGER_ALLOW_ALL;
            e.collision_group = collision_group::TF_RESPAWNROOMS;
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
        self.original_team = world.entity(id).map_or(0, |e| e.team);
    }

    fn wants_toucher(&self, world: &World, _: i32, other: i32) -> bool {
        world.tf_player(other).is_some()
    }

    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if world.tf_player(other).is_some() && !self.base.touching.iter().any(|h| h.id == other) {
            self.count(world, id, other, 1);
        }
        self.base.start_touch(world, rules, id, other);
    }

    fn end_touch(&mut self, world: &mut World, _: Option<&mut GameRules>, id: i32, other: i32) {
        if world.tf_player(other).is_some() && self.base.touching.iter().any(|h| h.id == other) {
            self.count(world, id, other, -1);
        }
        self.base.end_touch(world, id, other);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "setactive" => self.set_active(world, rules, id, true),
            "setinactive" => self.set_active(world, rules, id, false),
            "toggleactive" => self.set_active(world, rules, id, !self.active),
            "setteam" | "setteamnum" => self.change_team(world, rules, id, atoi(input.value) as i32),
            "roundactivate" => {
                // Unassigned rooms take the team of a spawn inside.
                if self.original_team == TEAM_UNASSIGNED {
                    let team = world
                        .find_by_classname("info_player_teamspawn")
                        .into_iter()
                        .find_map(|s| {
                            let e = world.entity(s)?;
                            let disabled = world.class::<super::spawn::TeamSpawn>(s).is_some_and(|c| c.disabled);
                            (e.team > 1 && !disabled && world.point_in_brush_entity(id, e.origin)).then_some(e.team)
                        })
                        .unwrap_or(TEAM_UNASSIGNED);
                    self.change_team(world, rules, id, team);
                }
            }
            _ => return self.trigger_input(world, rules, id, input),
        }
        true
    }
}

// ── func_respawnroomvisualizer ───────────────────────────────────────────

/// The wall at a spawn room door, solid to the enemies of the room's team.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct RespawnRoomVisualizer {
    pub room: Option<Handle>,
    solid_to_enemies: bool,
    pub active: bool,
    /// The entity's team, mirrored for the collision rules.
    team: i32,
}

impl Default for RespawnRoomVisualizer {
    fn default() -> Self {
        Self { room: None, solid_to_enemies: true, active: true, team: 0 }
    }
}

impl RespawnRoomVisualizer {
    fn update_contents(&mut self, world: &mut World, id: i32) {
        let Some(e) = world.entity(id) else { return };
        self.team = e.team;
        if e.bsp_model <= 0 {
            return;
        }
        let solid = self.active && self.solid_to_enemies && (e.team == TF_TEAM_RED || e.team == TF_TEAM_BLUE);
        let contents = if !solid {
            0
        } else if e.team == TF_TEAM_BLUE {
            CONTENTS_BLUETEAM
        } else {
            CONTENTS_REDTEAM
        };
        world.set_brush_contents(id, Some(contents));
        world.set_brush_solid(id, solid);
    }

    fn set_active(&mut self, world: &mut World, id: i32, active: bool) {
        self.active = active;
        self.update_contents(world, id);
    }

    fn change_team(&mut self, world: &mut World, id: i32, team: i32) {
        set_team(world, id, team);
        self.update_contents(world, id);
    }

    fn link_room(&mut self, world: &mut World, id: i32) {
        let name = kv_string(world, id, "respawnroomname");
        let found = (!name.is_empty()).then(|| first_named(world, &name)).flatten();
        let Some(r) = found.filter(|&r| world.class::<FuncRespawnRoom>(r).is_some()) else { return };
        let (Some(me), Some(room)) = (handle(world, id), handle(world, r)) else { return };
        let team = world.entity(r).map_or(0, |e| e.team);
        self.room = Some(room);
        if let Some(c) = world.class_mut::<FuncRespawnRoom>(r)
            && !c.visualizers.contains(&me)
        {
            c.visualizers.push(me);
        }
        self.change_team(world, id, team);
    }
}

impl Class for RespawnRoomVisualizer {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.solid = SOLID_BSP;
            e.collision_group = collision_group::TF_RESPAWNROOMS;
        }
        self.solid_to_enemies = kv_bool(world, id, "solid_to_enemies", true);
        self.update_contents(world, id);
        if kv_bool(world, id, "StartDisabled", false)
            && let Some(e) = world.entity_mut(id)
        {
            e.effects |= EF_NODRAW;
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        self.link_room(world, id);
    }

    /// Only player movement, only enemies (through the mask). The bonus round opens it in `should_hit`.
    fn should_collide(&self, group: i32, mask: u32) -> bool {
        if self.team == TEAM_UNASSIGNED || !self.active || !self.solid_to_enemies {
            return false;
        }
        if group != collision_group::PLAYER_MOVEMENT {
            return false;
        }
        match self.team {
            TF_TEAM_BLUE => mask & CONTENTS_BLUETEAM != 0,
            TF_TEAM_RED => mask & CONTENTS_REDTEAM != 0,
            _ => true,
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "roundactivate" => self.link_room(world, id),
            "setsolid" => {
                self.solid_to_enemies = atoi(input.value) != 0.0;
                self.update_contents(world, id);
            }
            "setteam" | "setteamnum" => self.change_team(world, id, atoi(input.value) as i32),
            "enable" | "turnon" | "disable" | "turnoff" | "toggle" => {
                if let Some(e) = world.entity_mut(id) {
                    match input.name {
                        "enable" | "turnon" => e.effects &= !EF_NODRAW,
                        "toggle" => e.effects ^= EF_NODRAW,
                        _ => e.effects |= EF_NODRAW,
                    }
                }
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

// ── func_regenerate ──────────────────────────────────────────────────────

/// The resupply cabinet's volume.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct FuncRegenerate {
    pub base: TriggerBase,
    associated_model: Option<Handle>,
}
trigger_base!(FuncRegenerate);

impl Class for FuncRegenerate {
    any!();
    trigger_volume!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.spawnflags |= SF_TRIGGER_ALLOW_CLIENTS;
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
        let name = kv_string(world, id, "associatedmodel");
        self.associated_model =
            (!name.is_empty()).then(|| first_named(world, &name)).flatten().and_then(|m| handle(world, m));
    }

    fn wants_toucher(&self, world: &World, id: i32, other: i32) -> bool {
        self.base.wants(world, id, other)
    }

    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.base.start_touch(world, rules, id, other);
    }

    fn end_touch(&mut self, world: &mut World, _: Option<&mut GameRules>, id: i32, other: i32) {
        self.base.end_touch(world, id, other);
    }

    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.base.disabled || !world.is_alive(other) {
            return;
        }
        let now = world.curtime;
        let team = world.entity(other).map_or(0, |e| e.team);
        let Some(p) = world.tf_player(other) else { return };
        if p.next_regen_time > now || p.cond.has(tf_cond::TAUNTING) {
            return;
        }
        let mine = world.entity(id).map_or(0, |e| e.team);
        if rules.state != GR_STATE_TEAM_WIN {
            if mine != 0 && team != mine {
                return;
            }
        } else if rules.winning_team != team {
            return;
        }
        if rules.in_stalemate() {
            return;
        }
        player::regenerate(world, rules, other, true);
        if let Some(p) = world.tf_player_mut(other) {
            p.next_regen_time = now + TF_REGENERATE_NEXT_USE_TIME;
        }
        world.emit_sound(SoundEvent {
            name: "Regenerate.Touch".into(),
            entity: other,
            recipients: Recipients { to: Some(other), ..Recipients::default() },
            ..SoundEvent::default()
        });
        if let Some(m) = self.associated_model.filter(|&m| world.get(m).is_some()) {
            let me = handle(world, id);
            world.accept_input(rules, m.id, "SetAnimation", "open", me, me);
            world.add_event_to(m.id, "SetAnimation", "close", TF_REGENERATE_NEXT_USE_TIME - 1.0, me);
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        self.trigger_input(world, rules, id, input)
    }
}

// ── func_nobuild ─────────────────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct FuncNoBuild {
    pub base: TriggerBase,
    pub allow_sentry: bool,
    pub allow_dispenser: bool,
    pub allow_teleporters: bool,
}
trigger_base!(FuncNoBuild);

impl FuncNoBuild {
    /// PreventsBuildOf (OBJ_*: 0 dispenser, 1 teleporter, 2 sentry).
    pub fn prevents_build_of(&self, object_type: i32) -> bool {
        match object_type {
            2 => !self.allow_sentry,
            0 => !self.allow_dispenser,
            1 => !self.allow_teleporters,
            _ => true,
        }
    }
}

impl Class for FuncNoBuild {
    any!();
    trigger_volume!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        self.allow_sentry = kv_bool(world, id, "AllowSentry", false);
        self.allow_dispenser = kv_bool(world, id, "AllowDispenser", false);
        self.allow_teleporters = kv_bool(world, id, "AllowTeleporters", false);
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
    }

    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.base.start_touch(world, rules, id, other);
    }

    fn end_touch(&mut self, world: &mut World, _: Option<&mut GameRules>, id: i32, other: i32) {
        self.base.end_touch(world, id, other);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let active = match input.name {
            "setactive" => true,
            "setinactive" => false,
            "toggleactive" => self.base.disabled,
            _ => return self.trigger_input(world, rules, id, input),
        };
        self.base.disabled = !active;
        if active && kv_bool(world, id, "DestroyBuildings", false) {
            destroy_buildings_inside(world, rules, id);
        }
        true
    }
}

/// The team's buildings (every team's, for a neutral brush) standing in a no-build brush blow up.
fn destroy_buildings_inside(world: &mut World, rules: &mut GameRules, id: i32) {
    let deny = world.entity(id).map_or(0, |e| e.team);
    let doomed: Vec<i32> = world
        .ids()
        .into_iter()
        .filter(|&i| {
            let Some(e) = world.entity(i).filter(|_| world.is_base_object(i)) else { return false };
            (deny == 0 || deny == e.team)
                && (world.point_in_brush_entity(id, e.origin)
                    || world.point_in_brush_entity(id, e.world_space_center()))
        })
        .collect();
    for i in doomed {
        crate::game::buildings::detonate(world, rules, i);
    }
}

impl World {
    /// PointInRespawnRoom: inside an active func_respawnroom (of the target's team, when there is a target).
    pub fn point_in_respawn_room(&self, target: Option<i32>, p: Vec3) -> bool {
        let team = target.and_then(|t| self.entity(t)).map(|e| e.team);
        self.find_by_classname("func_respawnroom").into_iter().any(|r| {
            self.class::<FuncRespawnRoom>(r).is_some_and(|c| c.active)
                && self.point_in_brush_entity(r, p)
                && self.entity(r).is_some_and(|e| team.is_none_or(|t| e.team == 0 || e.team == t))
        })
    }

    /// Whether a func_nobuild at `p` forbids this object type.
    pub fn in_no_build_zone(&self, p: Vec3, object_type: i32, team: i32) -> bool {
        self.find_by_classname("func_nobuild").into_iter().any(|n| {
            let Some(c) = self.class::<FuncNoBuild>(n) else { return false };
            let theirs = self.entity(n).map_or(0, |e| e.team);
            !c.base.disabled
                && !(theirs != 0 && team != 0 && theirs != team)
                && self.point_in_brush_entity(n, p)
                && c.prevents_build_of(object_type)
        })
    }
}

pub const FACTORIES: [(&str, Factory); 14] = [
    ("filter_activator_name", || Box::new(Filter::new(FilterKind::Name))),
    ("filter_activator_class", || Box::new(Filter::new(FilterKind::Class))),
    ("filter_activator_team", || Box::new(Filter::new(FilterKind::Team))),
    ("filter_activator_tfteam", || Box::new(Filter::new(FilterKind::TfTeam))),
    ("filter_multi", || Box::new(Filter::new(FilterKind::Multi))),
    ("trigger_multiple", || Box::<TriggerMultiple>::default()),
    ("trigger_once", || Box::new(TriggerMultiple { once: true, ..TriggerMultiple::default() })),
    ("trigger_hurt", || Box::<TriggerHurt>::default()),
    ("trigger_push", || Box::<TriggerPush>::default()),
    ("trigger_teleport", || Box::<TriggerTeleport>::default()),
    ("func_respawnroom", || Box::<FuncRespawnRoom>::default()),
    ("func_respawnroomvisualizer", || Box::<RespawnRoomVisualizer>::default()),
    ("func_regenerate", || Box::<FuncRegenerate>::default()),
    ("func_nobuild", || Box::<FuncNoBuild>::default()),
];
