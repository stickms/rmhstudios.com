//! CObjectDispenser (`sim/buildings/dispenser.ts`): heals the teammates in its box and hands out ammo and metal.

use super::super::conditions::tf_cond;
use super::super::data::dispenser;
use super::super::entity::*;
use super::super::weapon::{TF_AMMO_METAL, TF_AMMO_PRIMARY, TF_AMMO_SECONDARY};
use super::super::world::{EntityFilter, World};
use super::*;
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind, SimEvent, SoundEvent};
use crate::net::snapshot::NetValue;
use crate::types::TraceResult;

const DISPENSE_THINK: f64 = 0.1;
const MASK_DISPENSER: u32 = MASK_BLOCKLOS | CONTENTS_WINDOW;
const STATE_IDLE: i32 = 0;
const STATE_UPGRADING: i32 = 1;

const MODEL_PLACEMENT: &str = "models/buildables/dispenser_blueprint.mdl";
const MODEL_BUILDING: [&str; 4] = [
    "",
    "models/buildables/dispenser.mdl",
    "models/buildables/dispenser_lvl2.mdl",
    "models/buildables/dispenser_lvl3.mdl",
];
const MODEL_FINISHED: [&str; 4] = [
    "",
    "models/buildables/dispenser_light.mdl",
    "models/buildables/dispenser_lvl2_light.mdl",
    "models/buildables/dispenser_lvl3_light.mdl",
];

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Dispenser {
    pub metal: i32,
    pub state: i32,
    pub next_ammo_dispense: f64,
    /// `None` until it goes active.
    next_refill: Option<f64>,
    /// Who is in the box, and who is healed, in order.
    pub touching: Vec<i32>,
    pub healing: Vec<i32>,
    /// The touch box's centre, while there is one.
    trigger: Option<Vec3>,
}

fn d(w: &mut World, id: i32) -> Option<&mut Dispenser> {
    match &mut w.building_mut(id)?.kind {
        Kind::Dispenser(d) => Some(d),
        _ => None,
    }
}

fn level(w: &World, id: i32) -> usize {
    w.building(id).map_or(1, |b| b.o.level.clamp(1, 3) as usize)
}

fn model(w: &mut World, id: i32, name: &str) {
    if let Some(e) = w.entity_mut(id) {
        e.model = name.into();
    }
}

pub(super) fn touches_box(d: &Dispenser, mins: Vec3, maxs: Vec3) -> bool {
    let Some(c) = d.trigger else { return false };
    let r = dispenser::RADIUS;
    mins.x < c.x + r && maxs.x > c.x - r && mins.y < c.y + r && maxs.y > c.y - r && mins.z < c.z + r && maxs.z > c.z - r
}

pub(super) fn respawned(w: &mut World, id: i32) {
    model(w, id, MODEL_PLACEMENT);
    if let Some(d) = d(w, id) {
        d.state = STATE_IDLE;
    }
}

pub(super) fn start_building(w: &mut World, id: i32) {
    model(w, id, MODEL_BUILDING[1]);
}

pub(super) fn go_active(w: &mut World, id: i32) {
    let now = w.curtime;
    let redeploy = w.building(id).is_some_and(|b| b.o.carry_deploy);
    let center = w.entity(id).map_or(Vec3::ZERO, EntityCore::world_space_center);
    model(w, id, MODEL_FINISHED[1]);
    let Some(d) = d(w, id) else { return };
    if !redeploy {
        d.metal = dispenser::START_METAL as i32;
    }
    d.next_refill = Some(now + dispenser::GENERATE_FIRST_DELAY);
    d.next_ammo_dispense = now + 0.5;
    if d.trigger.is_none() {
        d.trigger = Some(center);
        w.register_trigger(id);
    }
    sound(w, "Building_Dispenser.Idle", id);
    set_context_think_in(w, id, DISPENSE_THINK);
}

fn remove_trigger(w: &mut World, id: i32) {
    if d(w, id).is_none_or(|d| d.trigger.is_none()) {
        return;
    }
    let Some(handle) = w.handle_of(id) else { return };
    for e in w.take_links(handle) {
        end_touch(w, id, e.id);
    }
    w.unregister_trigger(handle);
    if let Some(d) = d(w, id) {
        d.trigger = None;
    }
}

pub(super) fn start_upgrading(w: &mut World, id: i32) {
    let l = level(w, id);
    model(w, id, MODEL_BUILDING[l]);
    reset_healing_targets(w, id);
    if let Some(d) = d(w, id) {
        d.state = STATE_UPGRADING;
    }
}

pub(super) fn finish_upgrading(w: &mut World, id: i32) {
    if let Some(d) = d(w, id) {
        d.state = STATE_IDLE;
    }
    let l = level(w, id);
    if l > 1 {
        model(w, id, MODEL_FINISHED[l]);
    }
}

fn stop_hum(w: &mut World, id: i32) {
    w.events.push(SimEvent::Sound(SoundEvent {
        name: "Building_Dispenser.Idle".into(),
        entity: id,
        stop: true,
        ..Default::default()
    }));
}

pub(super) fn made_carried(w: &mut World, id: i32) {
    remove_trigger(w, id);
    reset_healing_targets(w, id);
    if let Some(d) = d(w, id) {
        d.touching.clear();
    }
    stop_hum(w, id);
}

pub(super) fn removed(w: &mut World, id: i32) {
    reset_healing_targets(w, id);
    if let Some(d) = d(w, id) {
        d.trigger = None;
    }
    // The idle hum loops: a destroyed dispenser must not leave it behind.
    if w.options.is_server {
        stop_hum(w, id);
    }
}

/// Sees it, alive, its team (or disguised as it).
fn could_heal(w: &World, id: i32, target: i32) -> bool {
    let Some(p) = w.tf_player(target) else { return false };
    if !w.is_alive(target) {
        return false;
    }
    let (Some(me), Some(them)) = (w.entity(id), w.entity(target)) else { return false };
    let eye = super::super::player::eye_position(w, target);
    let center = me.world_space_center();
    let f = EntityFilter { pass: Some(target), ignore_players: true, ..Default::default() };
    let filter = |o: i32, mask: u32| w.should_hit(&f, o, mask);
    let mut tr = TraceResult::default();
    w.trace_line(eye, center, MASK_DISPENSER, Some(&filter), &mut tr);
    if tr.fraction < 1.0 && tr.entity != id {
        return false;
    }
    let mut team = them.team;
    if team != me.team && p.cond.has(tf_cond::DISGUISED) {
        team = p.disguise_team;
    }
    team == me.team
}

fn is_healing(w: &mut World, id: i32, other: i32) -> bool {
    d(w, id).is_some_and(|d| d.healing.contains(&other))
}

fn beam(w: &mut World, id: i32, system: &str, other: i32) {
    let Some(pos) = w.entity(id).map(EntityCore::world_space_center) else { return };
    w.emit_effect(EffectEvent {
        kind: EffectKind::Beam,
        system: Some(system.into()),
        pos,
        entity: Some(id),
        value: Some(f64::from(other)),
        ..Default::default()
    });
}

fn start_healing(w: &mut World, id: i32, other: i32) {
    if w.building(id).is_none_or(|b| b.o.carried) || w.tf_player(other).is_none() {
        return;
    }
    let rate = dispenser::HEAL_RATE[level(w, id)];
    let red = w.entity(id).is_some_and(|e| e.team == TF_TEAM_RED);
    if let Some(d) = d(w, id) {
        d.healing.push(other);
    }
    if let Some(p) = w.tf_player_mut(other) {
        p.add_healer(id, rate, 1.0, true);
    }
    beam(w, id, if red { "dispenser_heal_red" } else { "dispenser_heal_blue" }, other);
}

fn stop_healing(w: &mut World, id: i32, other: i32) {
    let Some(d) = d(w, id) else { return };
    let Some(i) = d.healing.iter().position(|&h| h == other) else { return };
    d.healing.remove(i);
    if let Some(p) = w.tf_player_mut(other) {
        p.remove_healer(id);
    }
    if w.entity(id).is_some() {
        beam(w, id, "dispenser_heal_stop", other);
    }
}

pub(super) fn reset_healing_targets(w: &mut World, id: i32) {
    let healing = d(w, id).map_or_else(Vec::new, |d| d.healing.clone());
    for &other in healing.iter().rev() {
        stop_healing(w, id, other);
    }
}

pub(super) fn start_touch(w: &mut World, id: i32, other: i32) {
    if let Some(d) = d(w, id)
        && !d.touching.contains(&other)
    {
        d.touching.push(other);
    }
    let usable = w.building(id).is_some_and(|b| !b.o.building && !b.o.disabled);
    if usable && could_heal(w, id, other) && !is_healing(w, id, other) {
        start_healing(w, id, other);
    }
}

pub(super) fn end_touch(w: &mut World, id: i32, other: i32) {
    if let Some(d) = d(w, id)
        && let Some(i) = d.touching.iter().position(|&t| t == other)
    {
        d.touching.remove(i);
    }
    stop_healing(w, id, other);
}

fn dispense_ammo(w: &mut World, id: i32, player: i32) -> bool {
    let l = level(w, id);
    let rate = dispenser::AMMO_RATE[l];
    let stored = d(w, id).map_or(0, |d| d.metal);
    let give = dispenser::METAL_PER_DISPENSE + (l as f64 - 1.0) * dispenser::METAL_PER_DISPENSE_PER_LEVEL;
    let Some(p) = w.tf_player_mut(player) else { return false };
    let mut total = 0;
    total += p.give_ammo((f64::from(p.max_ammo[TF_AMMO_PRIMARY]) * rate).trunc(), TF_AMMO_PRIMARY);
    total += p.give_ammo((f64::from(p.max_ammo[TF_AMMO_SECONDARY]) * rate).trunc(), TF_AMMO_SECONDARY);
    let got = p.give_ammo(f64::from(stored).min(give), TF_AMMO_METAL);
    total += got;
    if let Some(d) = d(w, id) {
        d.metal -= got;
    }
    if total > 0 {
        let mut s = SoundEvent { name: "BaseCombatCharacter.AmmoPickup".into(), entity: player, ..Default::default() };
        s.recipients.to = Some(player);
        w.emit_sound(s);
        return true;
    }
    false
}

fn refill(w: &mut World, id: i32) {
    let next = w.curtime + dispenser::GENERATE_INTERVAL;
    let l = level(w, id) as f64;
    let disabled = w.building(id).is_some_and(|b| b.o.disabled);
    let Some(d) = d(w, id) else { return };
    d.next_refill = Some(next);
    if disabled {
        return;
    }
    let max = dispenser::MAX_METAL as i32;
    if d.metal < max {
        let add = (dispenser::GENERATE_METAL + (l - 1.0) * dispenser::GENERATE_METAL_PER_LEVEL) as i32;
        d.metal = (d.metal + add).min(max);
        sound(w, "Building_Dispenser.GenerateMetal", id);
    }
}

pub(super) fn context_think(w: &mut World, id: i32) {
    let Some(b) = w.building(id) else { return };
    if b.o.carried || b.o.placing || b.o.building {
        return;
    }
    set_context_think_in(w, id, DISPENSE_THINK);
    let now = w.curtime;
    if d(w, id).and_then(|d| d.next_refill).is_some_and(|t| now >= t - 1e-9) {
        refill(w, id);
    }
    if w.building(id).is_some_and(|b| b.o.disabled) {
        reset_healing_targets(w, id);
        return;
    }
    let center = w.entity(id).map_or(Vec3::ZERO, EntityCore::world_space_center);
    let Some(state) = d(w, id) else { return };
    if state.trigger.is_some() {
        state.trigger = Some(center);
    }
    let trigger = state.trigger;
    let dispense = state.next_ammo_dispense <= now + 1e-9;
    let mut received = false;
    let radius2 = if trigger.is_some() { dispenser::RADIUS * dispenser::RADIUS } else { 0.0 };
    let double_radius2 = 4.0 * radius2 * 3.0;
    let mut i = state.touching.len();
    while i > 0 {
        i -= 1;
        let Some(&other) = d(w, id).and_then(|d| d.touching.get(i)) else { continue };
        let drop = match w.entity(other) {
            None => true,
            Some(e) => trigger.is_some_and(|c| {
                let p = e.world_space_center();
                let (dx, dy, dz) = (p.x - c.x, p.y - c.y, p.z - c.z);
                !w.is_alive(other) || dx * dx + dy * dy + dz * dz > double_radius2
            }),
        };
        if drop {
            if let Some(d) = d(w, id) {
                d.touching.remove(i);
            }
            stop_healing(w, id, other);
            continue;
        }
        let healing = is_healing(w, id, other);
        let valid = could_heal(w, id, other);
        if healing && !valid {
            stop_healing(w, id, other);
        } else if !healing && valid {
            start_healing(w, id, other);
        }
        if dispense && valid && dispense_ammo(w, id, other) {
            received = true;
        }
    }
    if dispense && let Some(d) = d(w, id) {
        d.next_ammo_dispense = now + if received { dispenser::AMMO_INTERVAL } else { 0.1 };
    }
}

pub(super) fn net_field(d: &Dispenser, name: &str) -> Option<NetValue> {
    let n = |v: i32| Some(NetValue::Num(f64::from(v)));
    match name {
        "dispenserState" => n(d.state),
        "metal" => n(d.metal),
        "healTargets" => {
            let mask = d.healing.iter().filter(|&&i| (1..=32).contains(&i)).fold(0u32, |m, &i| m | 1 << (i - 1));
            Some(NetValue::Num(f64::from(mask)))
        }
        _ => None,
    }
}
