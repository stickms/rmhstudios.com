//! `sim/weapons/cannon.ts`: the Loose Cannon, a mortar. +attack lights the fuse, releasing it fires.

use super::tf::{self, PLAYERANIMEVENT_ATTACK_PRIMARY, act};
use super::{Cx, gun, spy};
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind, Recipients, SoundEvent};
use crate::game::v::js;
use crate::game::weapon::{TF_RELOAD_START, Weapon};
use crate::types::UserCmd;

/// tf_double_donk_window.
const DOUBLE_DONK_WINDOW: f64 = 0.5;
const DONK_SLOTS: usize = 8;

fn mortar_time(cx: &mut Cx) -> f64 {
    cx.hook("grenade_launcher_mortar_mode", 0.0)
}

/// The fuse left, 0…the mortar's time.
pub(super) fn fuse_left(cx: &mut Cx) -> f64 {
    let m = mortar_time(cx);
    let due = cx.x().tf.detonate_time;
    if due <= 0.0 {
        return m;
    }
    js::min(js::max(due - cx.now(), 0.0), m)
}

pub(super) fn primary(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    let x = cx.x();
    if (x.clip <= 0.0 && x.clip != -1.0) || x.next_primary_attack > t {
        return;
    }
    if !cx.can_attack() {
        cx.x().tf.detonate_time = 0.0;
        return;
    }
    cx.x().tf.weapon_mode = tf::TF_WEAPON_PRIMARY_MODE;
    let mortar = mortar_time(cx);
    if mortar <= 0.0 {
        launch(cx, cmd);
    } else if cx.x().tf.detonate_time == 0.0 {
        cx.x().tf.detonate_time = t + mortar;
        cx.send_anim(act::VM_PULLBACK);
        let id = cx.id;
        let recipients = Recipients { not_to: (!cx.is_bot()).then_some(id), ..Default::default() };
        cx.w.emit_sound(SoundEvent {
            name: "Weapon_LooseCannon.Charge".into(),
            entity: id,
            recipients,
            ..Default::default()
        });
    }
}

fn launch(cx: &mut Cx, cmd: &UserCmd) {
    cx.calc_crit(cmd);
    cx.send_anim(act::VM_PRIMARYATTACK);
    cx.animate(PLAYERANIMEVENT_ATTACK_PRIMARY);
    let t = cx.now();
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        spy::remove_invisibility(p, t);
    }
    gun::fire_projectile(cx, cmd);
    let delay = gun::fire_delay(cx);
    let x = cx.x();
    x.next_primary_attack = t + delay;
    x.time_weapon_idle = x.next_primary_attack;
    if x.stats.reloads_singly {
        x.reload_mode = TF_RELOAD_START;
    }
    let id = cx.id;
    if let Some(pos) = cx.w.entity(id).map(|e| e.origin) {
        cx.w.emit_effect(EffectEvent {
            kind: EffectKind::Particle,
            system: Some("loose_cannon_bang".into()),
            pos,
            entity: Some(id),
            attachment: Some("muzzle".into()),
            ..Default::default()
        });
    }
    cx.x().tf.detonate_time = 0.0;
}

/// Release fires; the fuse running out misfires.
pub(super) fn item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    tf::tf_item_post_frame(cx, cmd);
    let t = cx.now();
    let due = cx.x().tf.detonate_time;
    if due <= 0.0 {
        return;
    }
    if due <= t || (cx.x().clip > 0.0 && cmd.buttons & IN_ATTACK == 0) {
        launch(cx, cmd);
    }
}

/// AddDonkVictim: the first slot run out, else the one closest to it.
pub(crate) fn add_donk(x: &mut Weapon, victim: i32, now: f64) {
    let donks = &mut x.tf.donks;
    donks.resize(DONK_SLOTS, (0, 0.0));
    let slot = donks.iter().position(|d| d.1 <= now).unwrap_or_else(|| {
        let mut best = 0;
        for i in 1..donks.len() {
            if donks[i].1 < donks[best].1 {
                best = i;
            }
        }
        best
    });
    donks[slot] = (victim, now + DOUBLE_DONK_WINDOW);
}

pub(crate) fn is_double_donk(x: &Weapon, victim: i32, now: f64) -> bool {
    x.tf.donks.iter().any(|d| now < d.1 && d.0 == victim)
}

pub(super) fn refilled(cx: &mut Cx) {
    let tf = &mut cx.x().tf;
    tf.detonate_time = 0.0;
    tf.donks.clear();
}
