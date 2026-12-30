//! `sim/weapon-api.ts`, `sim/loadout.ts`: the weapon base (CTFWeaponBase over CBaseCombatWeapon) and the
//! stock weapons' numbers. Every weapon is still the TypeScript's `StubWeapon`: it keeps the item's identity
//! and timers and fires a plain bullet. The real weapons are not written.
//!
//! A weapon lives in its owner's slot and the frame functions take (world, rules, owner, slot), so nothing
//! is ever taken out while code that might look for it runs.

use super::data::{self, STOCK_WEAPONS};
use super::hitscan::{FireBullets, fire_bullets};
use super::items::attributes::AttributeSet;
use super::player;
use super::rules::GameRules;
use super::v::js;
use super::world::World;
use crate::Vec3;
use crate::constants::*;
use crate::net::snapshot::NetValue;
use crate::types::UserCmd;

pub const SLOT_PRIMARY: i32 = 0;
pub const SLOT_SECONDARY: i32 = 1;
pub const SLOT_MELEE: i32 = 2;
pub const SLOT_PDA: i32 = 3;
pub const SLOT_PDA2: i32 = 4;
pub const SLOT_BUILDING: i32 = 5;
pub const WEAPON_SLOTS: usize = 6;

pub const TF_AMMO_DUMMY: usize = 0;
pub const TF_AMMO_PRIMARY: usize = 1;
pub const TF_AMMO_SECONDARY: usize = 2;
pub const TF_AMMO_METAL: usize = 3;
pub const TF_AMMO_GRENADES1: usize = 4;
pub const TF_AMMO_COUNT: usize = 7;

pub const TF_RELOAD_START: i32 = 0;
pub const TF_RELOADING: i32 = 1;
pub const TF_RELOADING_CONTINUE: i32 = 2;
pub const TF_RELOAD_FINISH: i32 = 3;

pub const TF_WEAPON_SWITCH_TIME: f64 = 0.5;

/// What a weapon is built from.
#[derive(Clone, Debug, PartialEq)]
pub struct WeaponStats {
    pub classname: String,
    pub defindex: i32,
    pub slot: i32,
    pub weapon_id: i32,
    pub ammo_type: usize,
    /// −1 for clipless weapons.
    pub max_clip: f64,
    pub ammo_per_shot: f64,
    pub damage: f64,
    pub bullets_per_shot: f64,
    pub spread: f64,
    pub range: f64,
    pub fire_delay: f64,
    pub time_idle: f64,
    pub reload_time: f64,
    pub reload_start_time: f64,
    pub reloads_singly: bool,
    pub damage_type: u32,
    pub kill_icon: String,
    pub world_model: String,
    pub view_model: String,
    pub deploy_time_mult: f64,
    pub speed_mod: f64,
}

#[derive(Clone, Debug)]
pub struct Weapon {
    pub stats: WeaponStats,
    pub clip: f64,
    pub next_primary_attack: f64,
    pub next_secondary_attack: f64,
    pub time_weapon_idle: f64,
    pub last_fire_time: f64,
    pub deployed_at: f64,
    pub reload_mode: i32,
    pub in_reload: bool,
    pub crit_shots: f64,
    in_attack: bool,
    in_attack2: bool,
    pub attributes: AttributeSet,
    pub provide_on_active: bool,
}

impl Weapon {
    pub fn new(stats: WeaponStats) -> Self {
        Self {
            clip: stats.max_clip,
            stats,
            next_primary_attack: 0.0,
            next_secondary_attack: 0.0,
            time_weapon_idle: 0.0,
            last_fire_time: 0.0,
            deployed_at: 0.0,
            reload_mode: TF_RELOAD_START,
            in_reload: false,
            crit_shots: 0.0,
            in_attack: false,
            in_attack2: false,
            attributes: AttributeSet::default(),
            provide_on_active: false,
        }
    }

    pub fn uses_clip(&self) -> bool {
        self.stats.max_clip >= 0.0
    }

    pub fn abort_reload(&mut self) {
        self.in_reload = false;
        self.reload_mode = TF_RELOAD_START;
    }

    pub fn refill(&mut self) {
        self.clip = self.stats.max_clip;
        self.abort_reload();
        self.next_primary_attack = 0.0;
        self.next_secondary_attack = 0.0;
    }

    pub fn on_owner_death(&mut self) {
        self.abort_reload();
    }

    pub fn can_deploy(&self) -> bool {
        true
    }

    fn reserve_ammo(&self, ammo: &[i32; TF_AMMO_COUNT]) -> f64 {
        if self.stats.ammo_type != TF_AMMO_DUMMY { f64::from(ammo[self.stats.ammo_type]) } else { 0.0 }
    }

    /// The NET_WEAPON record.
    pub fn net_field(&self, owner: i32, name: &str) -> NetValue {
        let n = NetValue::Num;
        match name {
            "defindex" => n(f64::from(self.stats.defindex)),
            "slot" => n(f64::from(self.stats.slot)),
            "owner" => n(f64::from(owner)),
            "clip" => n(self.clip),
            "nextPrimaryAttack" => n(self.next_primary_attack),
            "nextSecondaryAttack" => n(self.next_secondary_attack),
            "timeWeaponIdle" => n(self.time_weapon_idle),
            "reloadState" => n(f64::from(self.reload_mode)),
            "inReload" => NetValue::Bool(self.in_reload),
            "deployedAt" => n(self.deployed_at),
            "critShots" => n(self.crit_shots),
            "lastFireTime" => n(self.last_fire_time),
            _ => n(0.0),
        }
    }
}

const AMMO_NAMES: [&str; 6] = ["primary", "secondary", "metal", "grenades1", "grenades2", "grenades3"];

/// Reserve ammo caps by TF_AMMO_* for a class.
pub fn class_max_ammo(class_index: i32) -> [i32; TF_AMMO_COUNT] {
    let mut out = [0; TF_AMMO_COUNT];
    if let Some(c) = data::CLASS_DATA.get(&class_index) {
        for (i, name) in AMMO_NAMES.iter().enumerate() {
            out[i + 1] = c.max_ammo.get(*name).map_or(0, |&v| js::to_int32(v));
        }
    }
    out
}

/// The stock path of `weaponSpecFor`: `None` for anything but a stock weapon the class has.
pub fn stock_weapon_stats(defindex: i32, class_index: i32) -> Option<WeaponStats> {
    let name = CLASS_NAMES.get(usize::try_from(class_index).ok()?).filter(|_| class_index > 0)?;
    let item = STOCK_WEAPONS.get(&defindex)?;
    let script = data::weapon_script_for(defindex, name)?;
    let mode = &script.primary;
    let ammo_type = script
        .primary_ammo
        .as_deref()
        .and_then(|a| AMMO_NAMES.iter().position(|n| *n == a))
        .map_or(TF_AMMO_DUMMY, |i| i + 1);
    Some(WeaponStats {
        classname: script.script_name.clone(),
        defindex,
        slot: script.bucket,
        weapon_id: script.weapon_id,
        ammo_type,
        max_clip: script.clip_size,
        ammo_per_shot: mode.ammo_per_shot,
        damage: mode.damage,
        bullets_per_shot: mode.bullets_per_shot,
        spread: mode.spread,
        range: if mode.range == 0.0 { 8192.0 } else { mode.range },
        fire_delay: mode.time_fire_delay,
        time_idle: mode.time_idle,
        reload_time: mode.time_reload,
        reload_start_time: mode.time_reload_start,
        reloads_singly: script.reloads_singly,
        damage_type: script.damage_type,
        kill_icon: script.script_name.strip_prefix("tf_weapon_").unwrap_or(&script.script_name).to_string(),
        world_model: item.world_model.clone().unwrap_or_default(),
        view_model: item.view_model.clone().unwrap_or_default(),
        deploy_time_mult: 1.0,
        speed_mod: 1.0,
    })
}

// ── The frame logic, on the weapon in `slot` of player `id` ─────────────────

fn parts(w: &mut World, id: i32, slot: usize) -> Option<(&mut player::Player, usize)> {
    let p = w.tf_player_mut(id)?;
    p.weapons[slot].is_some().then_some((p, slot))
}

macro_rules! weapon {
    ($w:expr, $id:expr, $slot:expr) => {
        match $w.tf_player_mut($id).and_then(|p| p.weapons[$slot].as_mut()) {
            Some(x) => x,
            None => return,
        }
    };
}

/// SDK: flDeployTimeMultiplier.
fn deploy_time_multiplier(p: &player::Player, slot: usize, curtime: f64) -> f64 {
    let Some(this) = &p.weapons[slot] else { return 1.0 };
    let mut mult = p.hook_player("mult_deploy_time", this.stats.deploy_time_mult);
    let last = usize::try_from(p.last_slot).ok().filter(|&l| l != slot).and_then(|l| p.weapons[l].as_ref());
    if let Some(last) = last {
        if curtime - last.deployed_at > TF_WEAPON_SWITCH_TIME {
            mult = p.hook_weapon(last, false, "mult_switch_from_wep_deploy_time", mult);
        }
        if p.hook_weapon(last, false, "is_a_sword", 0.0) != 0.0 && this.attributes.apply("is_a_sword", 0.0) == 0.0 {
            mult *= 1.75;
        }
    }
    js::max(mult, 0.00001)
}

/// SDK: Deploy — the next attack waits for the draw.
pub fn deploy(w: &mut World, id: i32, slot: usize) {
    let t = w.curtime;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let delay = TF_WEAPON_SWITCH_TIME * deploy_time_multiplier(p, slot, t);
    let Some(x) = &mut p.weapons[slot] else { return };
    x.next_primary_attack = js::max(x.next_primary_attack, t + delay);
    x.next_secondary_attack = js::max(x.next_secondary_attack, t + delay);
    x.time_weapon_idle = t + delay;
    x.deployed_at = t;
    x.abort_reload();
}

/// SDK: ItemPostFrame, reduced to the stock flow.
pub fn item_post_frame(w: &mut World, rules: &mut GameRules, id: i32, slot: usize, cmd: &UserCmd) {
    let t = w.curtime;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let auto_reload = p.auto_reload;
    let ammo = p.ammo;
    let cannot_attack = player::cannot_attack(w, rules, id);
    let mut buttons = cmd.buttons;
    let x = weapon!(w, id, slot);
    let needs_reload = x.uses_clip() && x.clip < x.stats.max_clip && x.reserve_ammo(&ammo) > 0.0;
    if auto_reload && buttons & (IN_ATTACK | IN_ATTACK2) == 0 && needs_reload {
        buttons |= IN_RELOAD;
    }
    if x.in_attack && buttons & IN_ATTACK == 0 {
        x.in_attack = false;
    }
    if x.in_attack2 && buttons & IN_ATTACK2 == 0 {
        x.in_attack2 = false;
    }
    if x.in_reload && !x.stats.reloads_singly && x.next_primary_attack <= t {
        finish_reload(w, id, slot);
        weapon!(w, id, slot).in_reload = false;
    }

    // A finished reload has moved reserve ammo.
    let ammo = w.tf_player(id).map_or(ammo, |p| p.ammo);
    let x = weapon!(w, id, slot);
    if buttons & IN_ATTACK2 != 0 && x.next_secondary_attack <= t {
        x.next_secondary_attack = t + 0.5;
        x.in_attack2 = true;
    } else if buttons & IN_ATTACK != 0 && x.next_primary_attack <= t && !cannot_attack {
        if x.uses_clip() && x.clip < x.stats.ammo_per_shot && x.stats.ammo_type != TF_AMMO_DUMMY {
            if x.reserve_ammo(&ammo) > 0.0 {
                reload(w, id, slot);
            }
        } else {
            let can = x.stats.ammo_type == TF_AMMO_DUMMY
                || if x.uses_clip() {
                    x.clip >= x.stats.ammo_per_shot
                } else {
                    x.reserve_ammo(&ammo) >= x.stats.ammo_per_shot
                };
            if can {
                if x.stats.reloads_singly {
                    x.abort_reload();
                }
                primary_attack(w, rules, id, slot, cmd);
                weapon!(w, id, slot).in_attack = true;
            }
        }
    }

    let x = weapon!(w, id, slot);
    if buttons & IN_RELOAD != 0 && x.uses_clip() && !x.in_reload && !(buttons & IN_ATTACK != 0 && x.clip > 0.0) {
        reload(w, id, slot);
    }
    let x = weapon!(w, id, slot);
    if x.stats.reloads_singly && x.reload_mode != TF_RELOAD_START {
        reload_singly_frame(w, id, slot);
    }
}

/// `StubWeapon::primaryAttack`: ammo, a bullet, the timers.
fn primary_attack(w: &mut World, rules: &mut GameRules, id: i32, slot: usize, cmd: &UserCmd) {
    let t = w.curtime;
    let Some(core) = w.entity(id) else { return };
    let origin = core.origin;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let src = Vec3::new(origin.x, origin.y, origin.z + p.mv.view_offset_z);
    let angles = p.eye_angles;
    let Some(x) = &mut p.weapons[slot] else { return };
    if x.stats.ammo_type != TF_AMMO_DUMMY {
        if x.uses_clip() {
            x.clip = js::max(0.0, x.clip - x.stats.ammo_per_shot);
        } else {
            let a = &mut p.ammo[x.stats.ammo_type];
            *a = js::to_int32(js::max(0.0, f64::from(*a) - x.stats.ammo_per_shot));
        }
    }
    let shot = (x.stats.damage > 0.0).then(|| FireBullets {
        attacker: id,
        weapon_id: x.stats.weapon_id,
        defindex: x.stats.defindex,
        kill_icon: x.stats.kill_icon.clone(),
        src,
        angles,
        spread: x.stats.spread,
        bullets_per_shot: x.stats.bullets_per_shot,
        damage: x.stats.damage,
        damage_type: x.stats.damage_type,
        custom_kill: 0,
        crit_type: 0,
        seed: cmd.random_seed,
        range: x.stats.range,
        last_fire_time: Some(x.last_fire_time),
        first_shot_spread_scale: 0.0,
        tracer_freq: 2,
        cmd_tick: Some(i64::from(cmd.tick_count)),
    });
    if let Some(shot) = shot {
        fire_bullets(w, rules, &shot);
    }
    let Some(x) = w.tf_player_mut(id).and_then(|p| p.weapons[slot].as_mut()) else { return };
    x.last_fire_time = t;
    x.next_primary_attack = t + x.stats.fire_delay;
    x.time_weapon_idle = t + x.stats.time_idle;
}

fn reload(w: &mut World, id: i32, slot: usize) {
    let t = w.curtime;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let ammo = p.ammo;
    let Some(x) = &mut p.weapons[slot] else { return };
    if !x.uses_clip() || x.clip >= x.stats.max_clip || x.reserve_ammo(&ammo) <= 0.0 {
        return;
    }
    if x.stats.reloads_singly {
        if x.reload_mode == TF_RELOAD_START {
            reload_singly_frame(w, id, slot);
        }
        return;
    }
    if x.in_reload {
        return;
    }
    x.in_reload = true;
    x.next_primary_attack = t + x.stats.reload_time;
    x.next_secondary_attack = t + x.stats.reload_time;
    x.time_weapon_idle = t + x.stats.reload_time;
}

/// Moves reserve ammo into the clip.
fn finish_reload(w: &mut World, id: i32, slot: usize) {
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let Some(x) = &mut p.weapons[slot] else { return };
    let a = &mut p.ammo[x.stats.ammo_type];
    let take = js::min(x.stats.max_clip - x.clip, f64::from(*a));
    x.clip += take;
    *a = js::to_int32(f64::from(*a) - take);
}

/// SDK: ReloadSingly — start, shell after shell, finish.
fn reload_singly_frame(w: &mut World, id: i32, slot: usize) {
    let t = w.curtime;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let Some(x) = &mut p.weapons[slot] else { return };
    if x.next_primary_attack > t && x.reload_mode == TF_RELOAD_START {
        return;
    }
    match x.reload_mode {
        TF_RELOAD_START => {
            x.time_weapon_idle = t + x.stats.reload_start_time;
            x.reload_mode = TF_RELOADING;
        }
        TF_RELOADING => {
            if x.time_weapon_idle > t {
                return;
            }
            x.time_weapon_idle = t + x.stats.reload_time;
            x.reload_mode = TF_RELOADING_CONTINUE;
        }
        TF_RELOADING_CONTINUE => {
            if x.time_weapon_idle > t {
                return;
            }
            let a = &mut p.ammo[x.stats.ammo_type];
            if *a > 0 && x.clip < x.stats.max_clip {
                x.clip += 1.0;
                *a -= 1;
            }
            x.reload_mode = if x.clip == x.stats.max_clip || *a <= 0 { TF_RELOAD_FINISH } else { TF_RELOADING };
        }
        _ => x.reload_mode = TF_RELOAD_START,
    }
}
