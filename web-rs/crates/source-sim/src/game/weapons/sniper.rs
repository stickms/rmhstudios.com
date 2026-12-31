//! `sim/weapons/sniper-rifle.ts` (CTFSniperRifle) and its laser dot.

use super::super::conditions::{PERMANENT_CONDITION, tf_cond};
use super::super::data::sniper_rifle;
use super::super::entity::{Class, EntityCore, base_net_field, collision_group};
use super::super::v::{angle_vectors, js, vector_angles};
use super::super::world::EntityFilter;
use super::Cx;
use super::gun::{self, eye_position};
use super::tf::*;
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult, UserCmd};
use std::any::Any;

/// The record `env_sniperdot` sends, registered by the game.
const NET_SNIPERDOT: u32 = 64;
const SNIPER_UNZOOM_DELAY: f64 = 0.5;
const SNIPER_REZOOM_DELAY: f64 = 0.9;
/// The zoom animation's lockout.
const TOGGLE_ZOOM_SECONDARY: f64 = 1.2;
const MAX_TRACE_LENGTH: f64 = 1.732050807569 * 32768.0;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct SniperDot {
    pub charge_start_time: f64,
}

impl Class for SniperDot {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_SNIPERDOT)
    }
    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "chargeStartTime" => NetValue::Num(self.charge_start_time),
            _ => base_net_field(core, name),
        }
    }
}

fn zoomed(cx: &Cx) -> bool {
    cx.has_cond(tf_cond::ZOOMED)
}

/// CanFireCriticalShot( true ): only a headshot, zoomed long enough.
pub fn can_headshot(cx: &mut Cx) -> bool {
    if cx.crit_boosted() {
        return true;
    }
    zoomed(cx) && cx.now() - cx.x().tf.zoomed_at >= sniper_rifle::NO_CRIT_AFTER_ZOOM
}

pub fn damage(cx: &mut Cx) -> f64 {
    js::max(cx.x().tf.charged_damage, sniper_rifle::MIN_DAMAGE)
}

/// `tfItemPostFrame`, the rifle's whole own.
pub fn item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    let buttons = cmd.buttons;
    let x = cx.x();
    if x.in_attack && buttons & IN_ATTACK == 0 {
        x.in_attack = false;
    }
    if !cx.can_attack() {
        if zoomed(cx) {
            toggle_zoom(cx);
        }
        return;
    }
    handle_zooms(cx, cmd);
    if cx.x().tf.dot.is_some() {
        update_dot(cx);
    }
    if cx.player().is_some_and(|p| p.mv.jumping) {
        if zoomed(cx) {
            toggle_zoom(cx);
        }
        let x = cx.x();
        x.tf.charged_damage = 0.0;
        x.tf.rezoom_after_shot = false;
        x.tf.rezoom_time = -1.0;
    } else if cx.x().next_secondary_attack <= t {
        if cx.has_cond(tf_cond::AIMING) && !cx.x().tf.rezoom_after_shot {
            let base = cx.hook("mult_sniper_charge_per_sec", sniper_rifle::CHARGE_PER_SECOND);
            let rate = js::min(js::max(base, 0.0), 2.0 * sniper_rifle::CHARGE_PER_SECOND);
            let x = cx.x();
            x.tf.charged_damage = js::min(x.tf.charged_damage + TICK_INTERVAL * rate, sniper_rifle::MAX_DAMAGE);
        } else {
            let x = cx.x();
            x.tf.charged_damage = js::max(0.0, x.tf.charged_damage - TICK_INTERVAL * sniper_rifle::UNCHARGE_PER_SECOND);
        }
    }
    if buttons & IN_ATTACK != 0 {
        fire(cx, cmd);
    }
    if buttons & (IN_ATTACK | IN_ATTACK2) == 0 && !cx.x().in_reload {
        base_weapon_idle(cx, cmd);
    }
}

fn reset_timers(cx: &mut Cx) {
    let x = cx.x();
    x.tf.unzoom_time = -1.0;
    x.tf.rezoom_time = -1.0;
    x.tf.rezoom_after_shot = false;
}

fn handle_zooms(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    if cx.has_cond(tf_cond::TAUNTING) {
        if cx.has_cond(tf_cond::AIMING) {
            toggle_zoom(cx);
        }
        reset_timers(cx);
    }
    let x = cx.x();
    if x.tf.unzoom_time > 0.0 && t > x.tf.unzoom_time {
        if x.tf.rezoom_after_shot {
            zoom_out(cx);
            let x = cx.x();
            x.tf.rezoom_time = t + SNIPER_REZOOM_DELAY;
            x.tf.rezoom_after_shot = false;
        } else {
            zoom_out(cx);
        }
        cx.x().tf.unzoom_time = -1.0;
    }
    let x = cx.x();
    if x.tf.rezoom_time > 0.0 && t > x.tf.rezoom_time {
        zoom_in(cx);
        cx.x().tf.rezoom_time = -1.0;
    }
    let x = cx.x();
    if cmd.buttons & IN_ATTACK2 != 0 && x.next_secondary_attack <= t {
        if x.tf.rezoom_time > 0.0 || x.tf.unzoom_time > 0.0 {
            x.next_secondary_attack = x.tf.rezoom_time + sniper_rifle::ZOOM_TIME;
            x.tf.rezoom_time = -1.0;
        } else {
            zoom(cx);
        }
    }
}

fn zoom(cx: &mut Cx) {
    if cx.player().is_some_and(|p| p.mv.jumping) && !zoomed(cx) {
        return;
    }
    toggle_zoom(cx);
    let t = cx.now();
    let x = cx.x();
    x.next_primary_attack = js::max(x.next_primary_attack, t + sniper_rifle::ZOOM_FIRE_DELAY);
    x.next_secondary_attack = t + sniper_rifle::ZOOM_TIME;
}

fn toggle_zoom(cx: &mut Cx) {
    if zoomed(cx) {
        zoom_out(cx);
    } else {
        zoom_in(cx);
    }
    let t = cx.now();
    cx.x().next_secondary_attack = t + TOGGLE_ZOOM_SECONDARY;
}

fn zoom_in(cx: &mut Cx) {
    if cx.reserve() <= 0.0 {
        return;
    }
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.cond.add(tf_cond::ZOOMED, PERMANENT_CONDITION, NO_ENTITY);
        p.cond.add(tf_cond::AIMING, PERMANENT_CONDITION, NO_ENTITY);
    }
    cx.x().tf.zoomed_at = cx.now();
    create_dot(cx);
}

pub(super) fn zoom_out(cx: &mut Cx) {
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.cond.remove(tf_cond::ZOOMED);
        p.cond.remove(tf_cond::AIMING);
    }
    destroy_dot(cx);
    reset_timers(cx);
    cx.x().tf.charged_damage = 0.0;
}

fn fire(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    if cx.reserve() <= 0.0 {
        fire_on_empty(cx);
        return;
    }
    if cx.x().next_primary_attack > t {
        return;
    }
    gun::primary(cx, cmd);
    cx.x().in_attack = true;
    if zoomed(cx) {
        let more = cx.reserve() > 0.0;
        let x = cx.x();
        x.tf.unzoom_time = t + SNIPER_UNZOOM_DELAY;
        x.tf.rezoom_after_shot = more;
    } else {
        let x = cx.x();
        x.next_secondary_attack = t + x.stats.fire_delay;
    }
    cx.x().tf.charged_damage = 0.0;
    if let Some(dot) = cx.x().tf.dot
        && let Some(d) = cx.w.class_mut::<SniperDot>(dot)
    {
        d.charge_start_time = t;
    }
}

fn create_dot(cx: &mut Cx) {
    if cx.x().tf.dot.is_some() || !cx.w.options.is_server {
        return;
    }
    let (id, team, t) = (cx.id, cx.team(), cx.now());
    let dot = cx.w.spawn_entity(cx.rules, "env_sniperdot", |e| {
        e.owner = id;
        e.team = team;
        e.model = "sniperdot".into();
    });
    if let Some(d) = cx.w.class_mut::<SniperDot>(dot) {
        d.charge_start_time = t;
    }
    cx.x().tf.dot = Some(dot);
    update_dot(cx);
}

fn destroy_dot(cx: &mut Cx) {
    if let Some(dot) = cx.x().tf.dot.take() {
        cx.w.remove(dot);
    }
}

fn update_dot(cx: &mut Cx) {
    let Some(dot) = cx.x().tf.dot else { return };
    let (w, id) = (&*cx.w, cx.id);
    let (fwd, _, _) = angle_vectors(w.tf_player(id).map_or(Vec3::ZERO, |p| p.eye_angles));
    let start = eye_position(w, id);
    let end = Vec3::new(
        start.x + fwd.x * MAX_TRACE_LENGTH,
        start.y + fwd.y * MAX_TRACE_LENGTH,
        start.z + fwd.z * MAX_TRACE_LENGTH,
    );
    let filter = EntityFilter { pass: Some(id), group: collision_group::NONE, ignore_team: 0, ignore_players: false };
    let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    let mut tr = TraceResult::default();
    w.trace_line(start, end, MASK_SHOT & !CONTENTS_WINDOW, Some(&hit), &mut tr);
    if let Some(e) = cx.w.entity_mut(dot) {
        e.origin = tr.end_pos;
        e.angles = vector_angles(tr.plane.normal);
    }
}

pub fn holster(cx: &mut Cx) {
    destroy_dot(cx);
    if zoomed(cx) {
        zoom_out(cx);
    }
    cx.x().tf.charged_damage = 0.0;
    reset_timers(cx);
}

pub fn owner_died(cx: &mut Cx) {
    destroy_dot(cx);
    cx.x().tf.charged_damage = 0.0;
    reset_timers(cx);
}

pub fn refilled(cx: &mut Cx) {
    if zoomed(cx) {
        zoom_out(cx);
    }
    cx.x().tf.charged_damage = 0.0;
    reset_timers(cx);
}
