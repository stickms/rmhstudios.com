//! CObjectTeleporter (`sim/buildings/teleporter.ts`): an entrance and an exit of one builder link, share their
//! upgrades and send whoever stands on the entrance.

use super::super::conditions::{PERMANENT_CONDITION, tf_cond};
use super::super::damage_info::{DMG_CRUSH, DamageInfo, TF_DMG_CUSTOM_TELEFRAG};
use super::super::data::teleporter;
use super::super::entity::*;
use super::super::rules::GameRules;
use super::super::weapon::TF_AMMO_METAL;
use super::super::world::World;
use super::*;
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, HudEvent, SimEvent};
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult};

pub const STATE_BUILDING: i32 = 0;
pub const STATE_IDLE: i32 = 1;
pub const STATE_READY: i32 = 2;
const STATE_SENDING: i32 = 3;
const STATE_RECEIVING: i32 = 4;
const STATE_RECEIVING_RELEASE: i32 = 5;
const STATE_RECHARGING: i32 = 6;
const STATE_UPGRADING: i32 = 7;

const THINK: f64 = 0.05;
const SEND_DELAY: f64 = 0.1;
const MAX_SEND_SPEED_SQR: f64 = 5.0 * 5.0;
const RESERVE_AFTER_TOUCH: f64 = 2.0;
const RESERVE_GRIEF_TIME: f64 = 3.0;
const TELEFRAG_EXPAND: f64 = 4.0;
const TELEFRAG_DAMAGE: f64 = 1000.0;

const MODEL_ENTRANCE_PLACEMENT: &str = "models/buildables/teleporter_blueprint_enter.mdl";
const MODEL_EXIT_PLACEMENT: &str = "models/buildables/teleporter_blueprint_exit.mdl";
const MODEL_BUILDING: &str = "models/buildables/teleporter.mdl";
const MODEL_LIGHT: &str = "models/buildables/teleporter_light.mdl";

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Teleporter {
    pub state: i32,
    pub last_state_change_time: f64,
    /// The state machine waits until then.
    pub my_next_think: f64,
    pub recharge_time: f64,
    pub recharge_duration: f64,
    pub times_used: u32,
    pub match_id: i32,
    pub teleporting_player: i32,
    pub reserved_for: i32,
    pub reserve_after_touch_until: f64,
    /// Whether the pad is touched.
    pad: bool,
}

impl Default for Teleporter {
    fn default() -> Self {
        Self {
            state: STATE_BUILDING,
            last_state_change_time: 0.0,
            my_next_think: 0.0,
            recharge_time: 0.0,
            recharge_duration: 0.0,
            times_used: 0,
            match_id: NO_ENTITY,
            teleporting_player: NO_ENTITY,
            reserved_for: NO_ENTITY,
            reserve_after_touch_until: 0.0,
            pad: false,
        }
    }
}

fn t(w: &mut World, id: i32) -> Option<&mut Teleporter> {
    match &mut w.building_mut(id)?.kind {
        Kind::Teleporter(t) => Some(t),
        _ => None,
    }
}

fn tele(w: &World, id: i32) -> Option<(&Obj, &Teleporter)> {
    let b = w.building(id)?;
    match &b.kind {
        Kind::Teleporter(t) => Some((&b.o, t)),
        _ => None,
    }
}

fn set_state(w: &mut World, id: i32, state: i32) {
    let now = w.curtime;
    if let Some(t) = t(w, id)
        && state != t.state
    {
        t.state = state;
        t.last_state_change_time = now;
    }
}

fn model(w: &mut World, id: i32, name: &str) {
    if let Some(e) = w.entity_mut(id) {
        e.model = name.into();
    }
}

pub(super) fn touches_box(w: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
    let Some(o) = w.entity(id) else { return false };
    tele(w, id).is_some_and(|(_, t)| t.pad)
        && mins.x < o.origin.x + o.maxs.x
        && maxs.x > o.origin.x + o.mins.x
        && mins.y < o.origin.y + o.maxs.y
        && maxs.y > o.origin.y + o.mins.y
        && mins.z <= o.origin.z + o.maxs.z + 2.0
        && maxs.z > o.origin.z + o.mins.z
}

pub(super) fn respawned(w: &mut World, id: i32) {
    let entrance = w.building(id).is_some_and(|b| b.o.object_mode == MODE_TELEPORTER_ENTRANCE);
    model(w, id, if entrance { MODEL_ENTRANCE_PLACEMENT } else { MODEL_EXIT_PLACEMENT });
}

/// A player fits standing on it.
pub(super) fn fits_a_player(w: &World, id: i32) -> bool {
    let Some(b) = w.building(id) else { return false };
    let o = b.o.build_origin;
    let pos = Vec3::new(o.x, o.y, o.z + teleporter::MAXS.z);
    let filter = brush_filter(w, id);
    let mut tr = TraceResult::default();
    w.trace_hull(pos, pos, VEC_HULL_MIN, VEC_HULL_MAX, MASK_SOLID | CONTENTS_PLAYERCLIP, Some(&filter), &mut tr);
    tr.fraction >= 1.0 && !tr.start_solid
}

pub(super) fn start_building(w: &mut World, id: i32) {
    set_state(w, id, STATE_BUILDING);
    model(w, id, MODEL_BUILDING);
}

pub(super) fn go_active(w: &mut World, id: i32) {
    model(w, id, MODEL_LIGHT);
    set_state(w, id, STATE_IDLE);
    let Some(t) = t(w, id) else { return };
    t.last_state_change_time = 0.0;
    t.my_next_think = 0.0;
    if !t.pad {
        t.pad = true;
        w.register_trigger(id);
    }
    if is_match_ready(w, id)
        && let Some(m) = matching(w, id)
        && let Some(max) = w.entity(m).map(|e| e.max_health)
    {
        update_max_health(w, id, max, false);
    }
    set_context_think_in(w, id, 0.1);
}

pub(super) fn start_upgrading(w: &mut World, id: i32) {
    let redeploy = w.building(id).is_some_and(|b| b.o.carry_deploy);
    if let Some(m) = matching(w, id)
        && !redeploy
        && w.building(m).is_some_and(|b| !b.o.carry_deploy)
        && let Some(max) = w.entity(id).map(|e| e.max_health)
    {
        update_max_health(w, m, max, false);
    }
    set_state(w, id, STATE_UPGRADING);
}

pub(super) fn finish_upgrading(w: &mut World, id: i32) {
    set_state(w, id, STATE_IDLE);
}

fn remove_pad(w: &mut World, id: i32, touching: bool) {
    if t(w, id).is_none_or(|t| !t.pad) {
        return;
    }
    if let Some(handle) = w.handle_of(id) {
        if touching {
            for e in w.take_links(handle) {
                end_touch(w, id, e.id);
            }
        }
        w.unregister_trigger(handle);
    }
    if let Some(t) = t(w, id) {
        t.pad = false;
    }
}

fn clear_teleporting_player(w: &mut World, id: i32) {
    let Some(player) = t(w, id).map(|t| std::mem::replace(&mut t.teleporting_player, NO_ENTITY)) else { return };
    if let Some(p) = w.tf_player_mut(player) {
        p.cond.remove(tf_cond::SELECTED_TO_TELEPORT);
    }
}

pub(super) fn made_carried(w: &mut World, id: i32) {
    remove_pad(w, id, true);
    clear_teleporting_player(w, id);
    if let Some(m) = matching(w, id) {
        clear_teleporting_player(w, m);
        if let Some(t) = t(w, m) {
            t.match_id = NO_ENTITY;
        }
    }
    if let Some(t) = t(w, id) {
        t.match_id = NO_ENTITY;
    }
    set_state(w, id, STATE_IDLE);
}

pub(super) fn removed(w: &mut World, id: i32) {
    if let Some(t) = t(w, id) {
        t.pad = false;
    }
    let partner = t(w, id).map_or(NO_ENTITY, |t| t.match_id);
    if w.entity(partner).is_some()
        && let Some(m) = t(w, partner)
        && m.match_id == id
    {
        m.match_id = NO_ENTITY;
    }
}

/// Keeps the health fraction.
fn update_max_health(w: &mut World, id: i32, max: f64, force: bool) {
    if w.building(id).is_none_or(|b| b.o.carry_deploy && !force) {
        return;
    }
    let Some(e) = w.entity_mut(id) else { return };
    let fraction = if e.max_health > 0.0 { e.health / e.max_health } else { 1.0 };
    e.max_health = max;
    set_health(w, id, max * fraction);
}

/// The partner drops back to level 1.
pub(super) fn exploding(w: &mut World, id: i32) {
    if let Some(m) = matching(w, id)
        && let Some(b) = w.building_mut(m)
    {
        b.o.highest_level = 1;
        b.o.level = 1;
        b.o.upgrade_metal = 0;
        let max = max_health_for_current_level(b);
        update_max_health(w, m, max, true);
        clear_teleporting_player(w, m);
    }
    clear_teleporting_player(w, id);
}

pub fn matching(w: &World, id: i32) -> Option<i32> {
    let m = tele(w, id)?.1.match_id;
    w.entity(m)?;
    tele(w, m).map(|_| m)
}

/// The builder's other end; the more upgraded of the two wins.
fn find_match(w: &mut World, id: i32) -> Option<i32> {
    let (builder, mode, level, metal) = {
        let (o, _) = tele(w, id)?;
        (o.builder, o.object_mode, o.level, o.upgrade_metal)
    };
    if builder == NO_ENTITY {
        return None;
    }
    let found = w.buildings.iter().copied().find(|&i| {
        if i == id || w.entity(i).is_none() {
            return false;
        }
        let Some((o, _)) = tele(w, i) else { return false };
        o.builder == builder
            && !o.placing
            && !o.carried
            && o.object_mode != mode
            && matching(w, i).is_none_or(|m| m == id)
    })?;
    let (o, _) = tele(w, found)?;
    if o.level > level || o.upgrade_metal > metal {
        copy_upgrade_state(w, found, id);
    } else {
        copy_upgrade_state(w, id, found);
    }
    if let Some(t) = t(w, found) {
        t.match_id = id;
    }
    Some(found)
}

fn copy_upgrade_state(w: &mut World, from: i32, to: i32) {
    let Some((o, _)) = tele(w, from) else { return };
    let state = (o.highest_level, o.level, o.upgrade_metal, o.upgrade_metal_required, o.upgrade_complete_time);
    let Some(b) = w.building_mut(to) else { return };
    (b.o.highest_level, b.o.level, b.o.upgrade_metal, b.o.upgrade_metal_required, b.o.upgrade_complete_time) = state;
}

pub(super) fn copy_to_match(w: &mut World, id: i32) {
    if let Some(m) = matching(w, id) {
        copy_upgrade_state(w, id, m);
    }
}

fn is_match_ready(w: &mut World, id: i32) -> bool {
    let m = match matching(w, id) {
        Some(m) => Some(m),
        None => {
            let m = find_match(w, id);
            if let Some(t) = t(w, id) {
                t.match_id = m.unwrap_or(NO_ENTITY);
            }
            m
        }
    };
    m.and_then(|m| tele(w, m))
        .is_some_and(|(o, t)| t.state != STATE_BUILDING && !o.building && !o.upgrading && !o.disabled)
}

/// Five health per metal, mirrored onto the other end.
pub(super) fn command_repair(w: &mut World, id: i32, player: i32, amount: f64, modifier: f64) -> f64 {
    let ratio = 5.0;
    let added = repair(w, id, player, amount, modifier, ratio);
    let m = matching(w, id);
    if added > 0.0 {
        if let Some(m) = m
            && let Some(e) = w.entity(m)
        {
            let health = e.max_health.min(e.health + added);
            set_health(w, m, health);
        }
        return added;
    }
    let Some(m) = m.filter(|&m| w.building(m).is_some_and(|b| !b.o.building)) else { return 0.0 };
    let Some((health, max_health)) = w.entity(m).map(|e| (e.health, e.max_health)) else { return 0.0 };
    let max = amount * modifier;
    let repair = max.min(max_health - health);
    let mut cost = (repair / ratio).ceil();
    let Some(p) = w.tf_player_mut(player) else { return 0.0 };
    if cost > f64::from(p.ammo[TF_AMMO_METAL]) {
        cost = f64::from(p.ammo[TF_AMMO_METAL]);
    }
    if cost > 0.0 {
        let add = cost * ratio;
        p.ammo[TF_AMMO_METAL] -= cost as i32;
        set_health(w, m, max_health.min(health + add));
        return add;
    }
    0.0
}

/// Teammates, and spies of either team.
fn can_be_teleported(w: &World, id: i32, player: i32) -> bool {
    let Some(p) = w.tf_player(player) else { return false };
    if !w.is_alive(player) || p.carried_flag != NO_ENTITY {
        return false;
    }
    let Some((o, _)) = tele(w, id) else { return false };
    let builder = w.tf_player(o.builder).map(|_| o.builder);
    if builder.is_none() && !o.map_placed {
        return false;
    }
    if p.player_class == TF_CLASS_SPY {
        return true;
    }
    let team = |i: i32| w.entity(i).map(|e| e.team);
    if builder.is_some_and(|b| team(b) != team(player)) {
        return false;
    }
    !(o.map_placed && team(id) != team(player))
}

pub(super) fn start_touch(w: &mut World, id: i32, other: i32) {
    if let Some(t) = t(w, id)
        && t.reserved_for == other
    {
        t.reserve_after_touch_until = 0.0;
    }
}

pub(super) fn end_touch(w: &mut World, id: i32, other: i32) {
    let until = w.curtime + RESERVE_AFTER_TOUCH;
    if let Some(t) = t(w, id)
        && t.reserved_for == other
    {
        t.reserve_after_touch_until = until;
    }
}

pub(super) fn touch(w: &mut World, id: i32, other: i32) {
    let Some((o, _)) = tele(w, id) else { return };
    let (disabled, building, carried, mode) = (o.disabled, o.building, o.carried, o.object_mode);
    let Some(flag) = w.tf_player(other).map(|p| p.carried_flag) else { return };
    if disabled || building || carried {
        return;
    }
    if !can_be_teleported(w, id, other) {
        if flag != NO_ENTITY {
            let mut hud = HudEvent { kind: "center", key: "#TF_NoTeleWithFlag".into(), ..Default::default() };
            hud.recipients.to = Some(other);
            w.events.push(SimEvent::Hud(hud));
        }
        if let Some(t) = t(w, id)
            && t.reserved_for == other
        {
            t.reserved_for = NO_ENTITY;
        }
        return;
    }
    if mode != MODE_TELEPORTER_ENTRANCE {
        return;
    }
    let now = w.curtime;
    let Some((_, me)) = tele(w, id) else { return };
    let reserved = me.reserved_for;
    let lapsed = me.reserve_after_touch_until != 0.0 && me.reserve_after_touch_until < now;
    if (reserved == NO_ENTITY || !can_be_teleported(w, id, reserved) || lapsed)
        && let Some(t) = t(w, id)
    {
        t.reserved_for = other;
        t.reserve_after_touch_until = 0.0;
    }
    let Some((_, me)) = tele(w, id) else { return };
    if me.reserved_for != other || me.state != STATE_READY {
        return;
    }
    let changed = me.last_state_change_time;
    let v = w.entity(other).map_or(Vec3::ZERO, |e| e.velocity);
    if v.x * v.x + v.y * v.y + v.z * v.z < MAX_SEND_SPEED_SQR {
        if matching(w, id).is_some() {
            send(w, id, other);
        }
    } else if now - changed > RESERVE_GRIEF_TIME
        && let Some(t) = t(w, id)
    {
        t.reserved_for = NO_ENTITY;
    }
}

/// The team colour of a teleport effect: a disguised spy shows the builder's.
fn red_effect(w: &World, id: i32, player: i32) -> bool {
    let builder = tele(w, id).map(|(o, _)| o.builder).filter(|&b| w.tf_player(b).is_some());
    let team = |i: i32| w.entity(i).map_or(0, |e| e.team);
    if let Some(p) = w.tf_player(player)
        && p.player_class == TF_CLASS_SPY
        && p.cond.has(tf_cond::DISGUISED)
        && let Some(b) = builder
        && team(player) != team(b)
    {
        return team(b) == TF_TEAM_RED;
    }
    team(player) == TF_TEAM_RED
}

fn send(w: &mut World, id: i32, player: i32) {
    if let Some(t) = t(w, id) {
        t.teleporting_player = player;
    }
    if let Some(p) = w.tf_player_mut(player) {
        p.cond.add(tf_cond::SELECTED_TO_TELEPORT, PERMANENT_CONDITION, NO_ENTITY);
    }
    let pos = w.entity(id).map_or(Vec3::ZERO, |e| e.origin);
    let red = red_effect(w, id, player);
    particle(w, if red { "teleported_red" } else { "teleported_blue" }, pos);
    w.emit_effect(EffectEvent {
        system: Some(if red { "player_sparkles_red" } else { "player_sparkles_blue" }.into()),
        pos,
        entity: Some(player),
        ..Default::default()
    });
    sound(w, "Building_Teleporter.Send", id);
    set_state(w, id, STATE_SENDING);
    let next = w.curtime + SEND_DELAY;
    if let Some(t) = t(w, id) {
        t.my_next_think = next;
        t.times_used += 1;
        t.reserved_for = NO_ENTITY;
    }
}

fn receive(w: &mut World, id: i32, player: i32) {
    if w.tf_player(player).is_none() {
        return;
    }
    if let Some(t) = t(w, id) {
        t.teleporting_player = player;
    }
    let pos = w.entity(id).map_or(Vec3::ZERO, |e| e.origin);
    let red = red_effect(w, id, player);
    particle(w, if red { "teleportedin_red" } else { "teleportedin_blue" }, pos);
    sound(w, "Building_Teleporter.Receive", id);
    set_state(w, id, STATE_RECEIVING);
    let next = w.curtime + teleporter::FADE_OUT_TIME;
    if let Some(t) = t(w, id) {
        t.my_next_think = next;
        t.times_used += 1;
    }
}

/// Telefrags and moves the player.
fn arrive(w: &mut World, rules: &mut GameRules, id: i32, player: i32) {
    if w.entity(id).is_none() || w.tf_player(player).is_none() || !w.is_alive(player) {
        return;
    }
    let Some(e) = w.entity(id) else { return };
    let (origin, angles) = (e.origin, e.angles);
    let pos = Vec3::new(origin.x, origin.y, origin.z + teleporter::MAXS.z + 1.0);
    let grow = Vec3::new(TELEFRAG_EXPAND, TELEFRAG_EXPAND, TELEFRAG_EXPAND);
    let mins = pos + VEC_HULL_MIN - grow;
    let maxs = pos + VEC_HULL_MAX + grow;
    let team = w.entity(player).map_or(0, |e| e.team);
    let mut victims = Vec::new();
    let mut clear = true;
    for i in w.ids() {
        let Some(e) = w.entity(i).filter(|_| i != id && i != player) else { continue };
        let overlaps = mins.x < e.origin.x + e.maxs.x
            && maxs.x > e.origin.x + e.mins.x
            && mins.y < e.origin.y + e.maxs.y
            && maxs.y > e.origin.y + e.mins.y
            && mins.z < e.origin.z + e.maxs.z
            && maxs.z > e.origin.z + e.mins.z;
        if !overlaps {
            continue;
        }
        if w.is_player(i) {
            if w.is_alive(i) && e.team != team {
                victims.push(i);
            }
            continue;
        }
        if w.is_base_object(i) || e.is_trigger() || !e.is_solid() || e.effects & EF_NODRAW != 0 {
            continue;
        }
        if e.classname.starts_with("tf_projectile") || e.classname == "tf_ammo_pack" {
            continue;
        }
        clear = false;
        break;
    }
    if !clear {
        detonate(w, rules, id);
        return;
    }
    for victim in victims {
        let info = DamageInfo {
            attacker: player,
            inflictor: player,
            damage: TELEFRAG_DAMAGE,
            damage_type: DMG_CRUSH,
            custom_kill: TF_DMG_CUSTOM_TELEFRAG,
            kill_icon: "telefrag".into(),
            position: super::super::player::eye_position(w, victim),
            ..Default::default()
        };
        w.apply_damage(rules, victim, &info);
    }
    w.teleport_entity(player, pos, Some(angles), Some(Vec3::ZERO));
}

pub(super) fn context_think(w: &mut World, rules: &mut GameRules, id: i32) {
    let Some(b) = w.building(id) else { return };
    if b.o.carried || b.o.placing || b.o.building {
        return;
    }
    let disabled = b.o.disabled;
    set_context_think_in(w, id, THINK);
    if disabled || !is_match_ready(w, id) {
        if tele(w, id).is_some_and(|(_, t)| t.state != STATE_IDLE && t.state != STATE_UPGRADING) {
            set_state(w, id, STATE_IDLE);
        }
        return;
    }
    let now = w.curtime;
    let Some((o, me)) = tele(w, id) else { return };
    let level = o.level.clamp(1, 3) as usize;
    let (state, next, player, recharge) = (me.state, me.my_next_think, me.teleporting_player, me.recharge_time);
    if next != 0.0 && next > now + 1e-9 {
        return;
    }
    let Some(other) = matching(w, id) else { return };
    match state {
        STATE_BUILDING | STATE_UPGRADING | STATE_READY => {}
        STATE_SENDING => {
            receive(w, other, player);
            if let Some(t) = t(w, id) {
                t.recharge_duration = teleporter::RECHARGE_TIME[level];
                t.recharge_time = now + teleporter::FADE_OUT_TIME + teleporter::FADE_IN_TIME + t.recharge_duration;
            }
            set_state(w, id, STATE_RECHARGING);
        }
        STATE_RECEIVING => {
            arrive(w, rules, id, player);
            if w.entity(id).is_none() {
                return;
            }
            set_state(w, id, STATE_RECEIVING_RELEASE);
            if let Some(t) = t(w, id) {
                t.my_next_think = now + teleporter::FADE_IN_TIME;
            }
        }
        STATE_RECEIVING_RELEASE => {
            let builder = tele(w, id).map_or(NO_ENTITY, |(o, _)| o.builder);
            if let Some(p) = w.tf_player_mut(player) {
                // The glow lasts 12 s.
                p.cond.add(tf_cond::TELEPORTED, teleporter::EFFECT_TIME, NO_ENTITY);
                p.cond.remove(tf_cond::SELECTED_TO_TELEPORT);
                if builder != player
                    && let Some(b) = w.tf_player_mut(builder)
                {
                    b.stats.teleports += 1.0;
                }
            }
            if let Some(t) = t(w, id) {
                t.teleporting_player = NO_ENTITY;
            }
            if let Some(t) = t(w, other) {
                t.teleporting_player = NO_ENTITY;
            }
            set_state(w, id, STATE_RECHARGING);
            if let Some(t) = t(w, id) {
                t.recharge_duration = teleporter::RECHARGE_TIME[level];
                t.recharge_time = now + t.recharge_duration;
                t.my_next_think = now + t.recharge_duration;
            }
        }
        STATE_RECHARGING => {
            if now > recharge {
                set_state(w, id, STATE_READY);
                sound(w, "Building_Teleporter.Ready", id);
            }
        }
        _ => {
            if is_match_ready(w, id) {
                set_state(w, id, STATE_READY);
                sound(w, "Building_Teleporter.Ready", id);
            }
        }
    }
}

pub(super) fn net_field(w: &World, t: &Teleporter, name: &str) -> Option<NetValue> {
    let n = |v: f64| Some(NetValue::Num(v));
    match name {
        "teleState" => n(f64::from(t.state)),
        "charge" => n(match t.state {
            STATE_READY => 1.0,
            STATE_RECHARGING if t.recharge_duration > 0.0 => {
                let left = t.recharge_time - w.curtime;
                (1.0 - left / t.recharge_duration).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }),
        "rechargeTime" => n(t.recharge_time),
        "rechargeDuration" => n(t.recharge_duration),
        "timesUsed" => n(f64::from(t.times_used)),
        "matchId" => n(f64::from(t.match_id)),
        "teleportingPlayer" => n(f64::from(t.teleporting_player)),
        _ => None,
    }
}
