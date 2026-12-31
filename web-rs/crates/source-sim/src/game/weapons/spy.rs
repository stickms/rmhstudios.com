//! `sim/weapons/spy-state.ts`: what a Spy keeps (the watch and the kit are not written), and
//! `sim/weapons/crits.ts`: the damage-fed crit multiplier. Both are kept on the player.

use super::super::conditions::tf_cond;
use super::super::data::{crit, invis_watch, remap_val_clamped};
use super::super::player::Player;
use super::super::v::js;
use crate::constants::TICK_INTERVAL;
use crate::types::NO_ENTITY;

/// CTFPlayer::RemoveInvisibility: an attack fades the cloak at half the unstealth time.
const REMOVE_INVIS_FADE_SCALE: f64 = 0.5;
const DISGUISE_WEAROFF_TIME: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default)]
pub struct SpyState {
    pub invis_change_complete_time: f64,
    pub stealth_no_attack_expire: f64,
    pub stealth_next_change_time: f64,
    pub disguise_complete_time: f64,
    pub disguise_weapon: i32,
}

#[derive(Debug, Default)]
pub struct CritTracker {
    /// (tick, damage dealt by then), a ring as long as the window.
    samples: Vec<(i64, f64)>,
    last_tick: i64,
    pub crit_mult_byte: f64,
}

fn ring() -> i64 {
    (crit::crit_mod::MAX_TIME / TICK_INTERVAL).ceil() as i64 + 2
}

impl CritTracker {
    pub fn update(&mut self, tick: i64, is_server: bool, damage: f64) {
        if tick == self.last_tick && !self.samples.is_empty() {
            return;
        }
        self.last_tick = tick;
        if !is_server {
            return;
        }
        let ring = ring();
        if self.samples.is_empty() {
            self.samples = vec![(-1, 0.0); ring as usize];
        }
        self.samples[(tick % ring) as usize] = (tick, damage);
        let recent = self.sample_at(tick - js::round(crit::crit_mod::MIN_TIME / TICK_INTERVAL) as i64);
        let old = self.sample_at(tick - js::round(crit::crit_mod::MAX_TIME / TICK_INTERVAL) as i64);
        let dealt = if recent < 0.0 { 0.0 } else { js::max(0.0, recent - js::max(0.0, old)) };
        self.crit_mult_byte = remap_val_clamped(dealt, 0.0, crit::crit_mod::DAMAGE, 0.0, 255.0).floor();
    }

    pub fn mult(&self) -> f64 {
        remap_val_clamped(self.crit_mult_byte, 0.0, 255.0, 1.0, 4.0)
    }

    /// The sample of a tick, or of the nearest older one of the few before it.
    fn sample_at(&self, tick: i64) -> f64 {
        if tick < 0 {
            return -1.0;
        }
        let ring = ring();
        (0..8)
            .map(|i| tick - i)
            .take_while(|&t| t >= 0)
            .find_map(|t| {
                let s = self.samples[(t % ring) as usize];
                (s.0 == t).then_some(s.1)
            })
            .unwrap_or(-1.0)
    }
}

pub fn cloak_blocks_attack(p: &Player, curtime: f64) -> bool {
    p.cond.has(tf_cond::STEALTHED) || p.spy.stealth_no_attack_expire > curtime
}

pub fn remove_invisibility(p: &mut Player, curtime: f64) {
    if !p.cond.has(tf_cond::STEALTHED) {
        return;
    }
    p.cond.remove(tf_cond::STEALTHED);
    let fade = REMOVE_INVIS_FADE_SCALE * invis_watch::UNSTEALTH_TIME;
    // FadeInvis: very short fades don't block attacking.
    if fade >= 0.15 {
        p.spy.stealth_no_attack_expire = curtime + invis_watch::NO_ATTACK_AFTER_UNCLOAK * REMOVE_INVIS_FADE_SCALE;
    }
    p.spy.invis_change_complete_time = curtime + fade;
}

pub fn remove_disguise(p: &mut Player, team: i32) {
    if !p.cond.has(tf_cond::DISGUISED) && !p.cond.has(tf_cond::DISGUISING) {
        return;
    }
    if p.disguise_team != team {
        p.cond.remove(tf_cond::TELEPORTED);
    }
    p.cond.remove(tf_cond::DISGUISED);
    p.cond.remove(tf_cond::DISGUISING);
    p.cond.add(tf_cond::DISGUISE_WEARINGOFF, DISGUISE_WEAROFF_TIME, NO_ENTITY);
    p.disguise_team = 0;
    p.disguise_class = 0;
    p.disguise_target = 0;
    p.spy.disguise_complete_time = 0.0;
    p.spy.disguise_weapon = -1;
}
