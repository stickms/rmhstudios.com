//! `weapons/gun.ts`: every firearm. The item's numbers decide the cycle, the clip, the reload (whole, or shell by
//! shell), the accuracy, the spray and the scope. The host and a predicting client run the same: the shot's offsets
//! come from the command's seed.

use super::bullets::fire_bullets;
use super::{After, CsWeapon, Kind, owner_sound, weapon_sound};
use crate::combat::{self, AccuracyState, MAX_PELLETS};
use crate::constants::*;
use crate::player::{self, cs_player, cs_player_mut};
use source_sim::Vec3;
use source_sim::constants::*;
use source_sim::events::{EffectEvent, EffectKind};
use source_sim::game::rules::GameRules;
use source_sim::game::v::{js, length_2d};
use source_sim::game::world::World;
use source_sim::random::UniformRandomStream;
use source_sim::types::UserCmd;

/// The last shot, for effects and the crosshair.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct GunState {
    pub last_shot_dirs: [Vec3; MAX_PELLETS],
    pub last_inaccuracy: f64,
}

/// What the next shot's inaccuracy would be. Just after scoping in, the scoped accuracy blends in over the zoom time.
pub fn current_inaccuracy(x: &CsWeapon, w: &World, id: i32) -> f64 {
    let (Some(p), Some(e)) = (cs_player(w, id), w.entity(id)) else { return 0.0 };
    let state = AccuracyState {
        on_ground: p.on_ground(),
        ducked: p.mv.ducked,
        speed: length_2d(e.velocity),
        weapon_speed: x.max_speed(),
        zoomed: x.zoom_level > 0,
        penalty: x.accuracy_penalty,
    };
    let v = combat::inaccuracy(&x.info, &state);
    if x.zoom_level <= 0 {
        return v;
    }
    let settle = x.info.zoom_time[x.zoom_level.min(2) as usize];
    let since = w.curtime - x.zoom_changed_at;
    if settle <= 0.0 || since >= settle {
        return v;
    }
    let unscoped = combat::inaccuracy(&x.info, &AccuracyState { zoomed: false, ..state });
    unscoped + (v - unscoped) * js::max(0.0, since / settle)
}

pub(super) fn frame(x: &mut CsWeapon, w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd) -> After {
    let Some(ducked) = cs_player(w, id).map(|p| p.mv.ducked) else { return After::Nothing };
    let t = w.curtime;
    let info = x.info.clone();

    // The penalty decays; after a cycle without a shot the spray goes back toward its start.
    x.accuracy_penalty = combat::recover_penalty(x.accuracy_penalty, &info, ducked, TICK_INTERVAL);
    if t - x.last_fire_time > info.cycle_time * 1.5 && x.recoil_index > 0.0 {
        let rec = js::max(0.05, if ducked { info.recovery_crouch } else { info.recovery_stand });
        x.recoil_index = js::max(0.0, x.recoil_index - (TICK_INTERVAL / rec) * 4.0);
    }

    if x.in_reload && !info.reloads_singly && t >= x.next_primary_attack {
        let take = (info.clip_size - x.clip).min(x.reserve);
        x.clip += take;
        x.reserve -= take;
        x.in_reload = false;
    }
    if info.reloads_singly && x.reload_mode != RELOAD_IDLE {
        reload_shell(x, cmd, t);
    }

    // The bolt is home: scope in again.
    if x.resume_zoom > 0 && t >= x.next_primary_attack {
        x.zoom_level = x.resume_zoom;
        x.resume_zoom = 0;
        x.zoom_changed_at = t;
    }

    let held = |bits: u32| cmd.buttons & bits != 0;
    if !held(IN_ATTACK) {
        x.fired = false;
    }

    if held(IN_ATTACK2) && info.zoom_levels > 0 && t >= x.next_secondary_attack && !x.in_reload {
        x.zoom_level = (x.zoom_level + 1) % (info.zoom_levels + 1);
        x.resume_zoom = 0;
        x.zoom_changed_at = t;
        x.next_secondary_attack = t + ZOOM_TOGGLE_DELAY;
        x.set_activity(VM_SECONDARY);
        owner_sound(w, id, "Default.Zoom", 0);
    }

    if held(IN_ATTACK)
        && t >= x.next_primary_attack
        && (!x.fired || info.full_auto)
        && !player::cannot_attack(w, rules, id)
    {
        if x.clip <= 0 {
            if x.reserve > 0 {
                start_reload(x, w, id, t);
            } else {
                x.next_primary_attack = t + DRY_FIRE_DELAY;
                x.fired = true;
                weapon_sound(w, id, "Weapon.DryFire");
            }
        } else {
            if info.reloads_singly {
                x.reload_mode = RELOAD_IDLE;
            }
            shoot(x, w, rules, id, cmd, t);
        }
    } else if held(IN_RELOAD)
        && !x.in_reload
        && x.reload_mode == RELOAD_IDLE
        && x.clip < info.clip_size
        && x.reserve > 0
        && t >= x.next_primary_attack
    {
        start_reload(x, w, id, t);
    } else if !held(IN_ATTACK | IN_ATTACK2 | IN_RELOAD)
        && !x.in_reload
        && t >= x.time_weapon_idle
        && x.vm_activity != VM_IDLE
    {
        x.set_activity(VM_IDLE);
        x.time_weapon_idle = t + 5.0;
    }
    After::Nothing
}

fn shoot(x: &mut CsWeapon, w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd, t: f64) {
    let info = x.info.clone();
    let zoomed = x.zoom_level > 0;
    let inaccuracy = current_inaccuracy(x, w, id);
    let spread = if zoomed { info.spread_alt } else { info.spread };
    let pellets = MAX_PELLETS.min(info.bullets as usize);
    let mut stream = UniformRandomStream::new(cmd.random_seed);
    let offsets = combat::shot_offsets(&mut stream, inaccuracy, spread, pellets);

    // The view and the aim punch, of which the view shows less.
    let Some(punch) = cs_player(w, id).map(|p| p.aim_punch) else { return };
    let angles = Vec3::new(
        cmd.view_angles.x + punch.x * WEAPON_RECOIL_SCALE,
        cmd.view_angles.y + punch.y * WEAPON_RECOIL_SCALE,
        0.0,
    );
    let eye = player::eye_position(w, id);
    let dirs = fire_bullets(w, rules, id, &info, eye, angles, &offsets[..pellets], i64::from(cmd.tick_count));
    if let Kind::Gun(g) = &mut x.kind {
        g.last_inaccuracy = inaccuracy;
        g.last_shot_dirs[..pellets].copy_from_slice(&dirs[..pellets]);
    }

    x.clip -= 1;
    x.last_fire_time = t;
    x.fired = true;
    x.next_primary_attack = t + if zoomed { info.cycle_time_alt } else { info.cycle_time };
    x.next_secondary_attack = js::max(x.next_secondary_attack, t + 0.1);
    x.time_weapon_idle = t + 2.0;
    x.accuracy_penalty += combat::inaccuracy_table(&info, zoomed).fire;
    if let Some(p) = cs_player_mut(w, id) {
        p.aim_punch.kick(combat::recoil_table(&info, zoomed), x.recoil_index);
        p.on_fired_weapon();
        p.do_animation_event(player::PLAYERANIMEVENT_ATTACK_PRIMARY);
    }
    x.recoil_index += 1.0;
    if zoomed && info.cycle_time >= BOLT_ACTION_CYCLE {
        x.resume_zoom = x.zoom_level;
        x.zoom_level = 0;
    }
    x.set_activity(VM_FIRE);
    weapon_sound(w, id, &info.shot_sound);
    if w.options.is_server {
        let bot = cs_player(w, id).is_some_and(|p| p.is_bot);
        let mut effect = EffectEvent {
            kind: EffectKind::MuzzleFlash,
            pos: eye,
            entity: Some(id),
            attachment: Some("muzzle_flash".into()),
            ..Default::default()
        };
        effect.recipients.not_to = (!bot).then_some(id);
        w.emit_effect(effect);
        player::make_noise(w, id, 1800.0);
    }
}

fn start_reload(x: &mut CsWeapon, w: &mut World, id: i32, t: f64) {
    let info = x.info.clone();
    x.zoom_level = 0;
    x.resume_zoom = 0;
    if info.reloads_singly {
        x.reload_mode = RELOAD_START;
        x.time_weapon_idle = t + SHELL_RELOAD_START;
    } else {
        x.in_reload = true;
        x.next_primary_attack = t + info.reload_time;
        x.next_secondary_attack = t + info.reload_time;
        x.time_weapon_idle = t + info.reload_time;
    }
    x.set_activity(VM_RELOAD);
    if let Some(p) = cs_player_mut(w, id) {
        p.do_animation_event(player::PLAYERANIMEVENT_RELOAD);
    }
    let name = info.shot_sound.split('.').next().filter(|s| !s.is_empty()).unwrap_or("Weapon");
    weapon_sound(w, id, &format!("{name}.Reload"));
}

fn reload_shell(x: &mut CsWeapon, cmd: &UserCmd, t: f64) {
    if x.time_weapon_idle > t {
        return;
    }
    if x.clip >= x.info.clip_size || x.reserve <= 0 || (cmd.buttons & IN_ATTACK != 0 && x.clip > 0) {
        x.reload_mode = RELOAD_IDLE;
        x.set_activity(VM_IDLE);
        return;
    }
    if x.reload_mode == RELOAD_START {
        x.reload_mode = RELOAD_SHELLS;
    } else {
        x.clip += 1;
        x.reserve -= 1;
    }
    x.time_weapon_idle = t + x.info.reload_time;
    x.next_primary_attack = js::max(x.next_primary_attack, t);
}
