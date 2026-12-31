//! A predicting client's player from what the server says of it (`client/net/prediction.ts`,
//! `restorePlayerFromRecords`, and the weapons' `readNet`): the other way round of `net_field`.

use super::*;
use crate::game::items::schema;
use crate::game::weapon::Weapon;
use crate::game::weapons::Kind;

/// One field of a record by its name; a number that is not there is 0.
pub type Record<'a> = &'a dyn Fn(&str) -> NetValue;

fn num(of: Record, name: &str) -> f64 {
    if let NetValue::Num(n) = of(name) { n } else { 0.0 }
}
fn is(of: Record, name: &str) -> bool {
    of(name) == NetValue::Bool(true)
}

fn read_move(m: &mut MoveState, of: Record) {
    let n = |name: &str| num(of, name);
    let v = |name: &str| {
        let axis = |axis: &str| num(of, &[name, axis].concat());
        Vec3::new(axis("_x"), axis("_y"), axis("_z"))
    };
    m.base_velocity = v("mv_baseVelocity");
    m.punch_angle = v("mv_punchAngle");
    m.punch_angle_vel = v("mv_punchAngleVel");
    m.water_jump_vel = v("mv_waterJumpVel");
    m.move_type = n("mv_moveType") as i32;
    m.observer_mode = n("mv_observerMode") as i32;
    m.dead = is(of, "mv_dead");
    m.view_offset_z = n("mv_viewOffsetZ");
    m.flags = n("mv_flags") as u32;
    m.ground_entity = n("mv_groundEntity") as i32;
    m.fall_velocity = n("mv_fallVelocity");
    m.gravity = n("mv_gravity");
    m.surface_friction = n("mv_surfaceFriction");
    m.surface_name = match of("mv_surfaceName") {
        NetValue::Str(name) if !name.is_empty() => Some(name),
        _ => None,
    };
    m.max_speed = n("mv_maxSpeed");
    m.old_buttons = n("mv_oldButtons") as u32;
    m.old_forward_move = n("mv_oldForwardMove");
    m.ducked = is(of, "mv_ducked");
    m.ducking = is(of, "mv_ducking");
    m.duck_time = n("mv_duckTime");
    m.duck_timer = n("mv_duckTimer");
    m.air_ducked = n("mv_airDucked") as i32;
    m.air_dash = n("mv_airDash") as i32;
    m.jumping = is(of, "mv_jumping");
    m.scout_hype = n("mv_scoutHype");
    m.water_level = n("mv_waterLevel") as i32;
    m.water_type = n("mv_waterType") as u32;
    m.water_jump_time = n("mv_waterJumpTime");
    m.swim_sound_time = n("mv_swimSoundTime");
    m.step_sound_time = n("mv_stepSoundTime");
    m.step_skip = n("mv_stepSkip") as i32;
    m.stuck_last = n("mv_stuckLast") as usize;
    m.passing_through_enemies = is(of, "mv_passingThroughEnemies");
    m.conds = n("mv_conds") as u32;
    m.stun_amount = n("mv_stunAmount");
    m.stun_forward_only = is(of, "mv_stunForwardOnly");
    m.stun_lerp_target = n("mv_stunLerpTarget");
    m.last_movement_stun_change = n("mv_lastMovementStunChange");
    m.stun_needs_fade_out = is(of, "mv_stunNeedsFadeOut");
}

impl Weapon {
    /// `net_field`'s other way. What a kind keeps with its owner goes there.
    fn read_net(&mut self, of: Record, crit: &mut CritTracker, spy: &mut SpyState) {
        let n = |name: &str| num(of, name);
        self.clip = n("clip");
        self.next_primary_attack = n("nextPrimaryAttack");
        self.next_secondary_attack = n("nextSecondaryAttack");
        self.time_weapon_idle = n("timeWeaponIdle");
        self.reload_mode = n("reloadState") as i32;
        self.in_reload = is(of, "inReload");
        self.deployed_at = n("deployedAt");
        self.crit_shots = n("critShots");
        self.last_fire_time = n("lastFireTime");
        let s = &mut self.tf;
        let aux = [n("aux0"), n("aux1"), n("aux2"), n("aux3"), n("aux4")];
        if self.kind == Kind::Builder {
            s.object_type = aux[0] as i32;
            s.object_mode = aux[1] as i32;
            s.build_state = aux[2] as i32;
            s.object_being_built = aux[3] as i32;
        }
        if self.kind.is_base() {
            return;
        }
        s.vm_activity = n("vmActivity") as i32;
        s.vm_activity_seq = n("vmActivitySeq") as i32;
        s.next_attack = n("nextAttack");
        s.reload_prior_next_fire = n("reloadPriorNextFire");
        s.crit_bucket = n("critBucket");
        s.crit_checks = n("critChecks").max(1.0);
        s.crit_requests = n("critRequests");
        s.crit_time = n("critTime");
        s.last_crit_check_time = n("lastCritCheck");
        s.effect_bar_regen_time = n("effectBarRegenTime");
        crit.crit_mult_byte = n("critMult");

        let bits = |of: f64, bit: u32| of as u32 & bit != 0;
        match self.kind {
            Kind::Sticky => {
                s.charge_begin_time = aux[0];
                s.pipebomb_count = aux[1];
                s.last_deny_sound_time = aux[2];
                s.wants_to_shoot = aux[3] != 0.0;
            }
            Kind::ParticleCannon => (s.charge_begin_time, s.charged_shot) = (aux[0], aux[1] != 0.0),
            Kind::Manmelter => (s.charge_begin_time, s.last_extinguish_time) = (aux[0], aux[1]),
            Kind::Flare => s.charge_begin_time = aux[0],
            Kind::Bow => {
                s.charge_begin_time = aux[0];
                (s.no_fire, s.wants_to_shoot, s.arrow_alight) = (bits(aux[1], 1), bits(aux[1], 2), bits(aux[1], 4));
            }
            Kind::Cannon => s.detonate_time = aux[0],
            Kind::Jar => s.toss_time = aux[0],
            Kind::Lunchbox => {
                (s.taunt_attack_time, s.taunt_remove_time, s.broken) = (aux[0], aux[1], aux[2] != 0.0);
            }
            Kind::Buff | Kind::Parachute => {
                (s.horn_time, s.raise_time) = (aux[2], aux[3]);
            }
            Kind::Revolver => s.last_accuracy_check = aux[0],
            Kind::Flamethrower | Kind::DragonsFury => {
                s.weapon_state = aux[0] as i32;
                s.start_firing_time = aux[1];
                s.min_burst_time = aux[2];
                s.ammo_remainder = aux[3];
                s.next_attack_anim = aux[4];
                (s.crit_fire, s.fired_both) = (bits(n("aux5"), 1), bits(n("aux5"), 2));
                s.secondary_anim_time = n("aux6");
                s.reset_burst_effect = n("aux7");
                if self.kind == Kind::DragonsFury {
                    (s.pressure, s.recharge_scale) = (aux[1], aux[2]);
                }
            }
            Kind::Minigun => {
                s.weapon_state = aux[0] as i32;
                s.started_firing_at = aux[1];
                s.started_wind_up_at = aux[2];
                s.crit_shot = bits(aux[3], 1);
                s.weapon_mode = i32::from(bits(aux[3], 2));
            }
            Kind::Medigun => {
                s.charge_level = aux[0];
                (s.charge_release, s.healing) = (bits(aux[1], 1), bits(aux[1], 2));
                (s.holstered, s.ready_notified) = (bits(aux[1], 4), bits(aux[1], 8));
                s.heal_target = aux[2] as i32;
                s.next_target_check_time = aux[3];
                s.release_started_at = aux[4];
            }
            Kind::Sniper => {
                (s.charged_damage, s.unzoom_time, s.rezoom_time) = (aux[0], aux[1], aux[2]);
                (s.rezoom_after_shot, s.zoomed_at) = (aux[3] != 0.0, aux[4]);
            }
            Kind::InvisWatch => {
                spy.invis_change_complete_time = aux[0];
                spy.stealth_no_attack_expire = aux[1];
                spy.stealth_next_change_time = aux[2];
                spy.last_stealth_expose_time = aux[3];
                s.prev_health = aux[4];
            }
            Kind::DisguiseKit => {
                let pair = |of: f64| (of as i32 / 16, of as i32 % 16);
                (spy.desired_disguise_team, spy.desired_disguise_class) = pair(aux[0]);
                spy.disguise_complete_time = aux[1];
                spy.disguise_health = aux[2];
                spy.disguise_weapon = aux[3] as i32;
                spy.desired_disguise_target = aux[4] as i32;
                (spy.last_disguise_team, spy.last_disguise_class) = pair(n("aux5"));
            }
            kind if kind.is_melee() => {
                s.smack_time = aux[0];
                (s.current_attack_is_crit, s.connected) = (bits(aux[1], 1), bits(aux[1], 2));
                (s.weapon_mode, s.mini_crit) = (i32::from(bits(aux[1], 4)), bits(aux[1], 8));
                match kind {
                    Kind::Bottle => s.broken = aux[2] != 0.0,
                    Kind::Knife => (s.ready_to_backstab, s.backstab_victim) = (aux[2] != 0.0, aux[3] as i32),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// Sets the player to its records: its own as the owner sees it, and those of its weapons by slot.
pub fn restore(w: &mut World, id: i32, of: Record, weapons: &[(usize, Record)]) {
    let n = |name: &str| num(of, name);
    let class = n("cls") as i32;
    let items = if let NetValue::Str(items) = of("items") { items.to_string() } else { String::new() };
    let catalog = w.catalog.clone();
    let dressed = w.tf_player(id).is_some_and(|p| p.items == items);
    let wearing = (!dressed).then(|| schema::worn_attributes(&catalog, &items, class));
    let Some(p) = w.tf_player_mut(id) else { return };
    p.player_class = class;
    p.life_state = n("lifeState") as i32;
    p.observer_mode = n("observerMode") as i32;
    for (at, bits) in p.cond.bits.iter_mut().enumerate() {
        *bits = n(&format!("cond{at}")) as u32;
    }
    for (at, ammo) in p.ammo.iter_mut().enumerate().skip(1) {
        if let NetValue::Num(count) = of(&format!("ammo{at}")) {
            *ammo = count as i32;
        }
    }
    for (at, meter) in p.meters.iter_mut().enumerate() {
        *meter = n(&format!("meter{at}"));
    }
    p.blast_jump_state = n("blastJump") as u32;
    p.unlock.unpack(n("unlockState") as u32);
    if let Some(wearing) = wearing {
        (p.items, p.worn_attributes) = (items, wearing);
    }
    p.last_slot = n("lastSlot") as i32;
    p.eye_angles.x = n("eyePitch");
    p.eye_angles.y = n("eyeYaw");
    read_move(&mut p.mv, of);
    let base_velocity = p.mv.base_velocity;

    let mut present = [false; WEAPON_SLOTS];
    for (slot, of) in weapons {
        let Some(at) = p.weapons.get_mut(*slot) else { continue };
        present[*slot] = true;
        let defindex = num(*of, "defindex") as i32;
        if at.as_ref().is_none_or(|x| x.stats.defindex != defindex) {
            *at = Some(spawn::weapon_of(&catalog, defindex, class, *slot));
        }
        if let Some(x) = at {
            x.read_net(*of, &mut p.crit, &mut p.spy);
        }
    }
    for (x, present) in p.weapons.iter_mut().zip(present) {
        if !present {
            *x = None;
        }
    }
    let active = n("activeSlot") as i32;
    let held = usize::try_from(active).ok().and_then(|s| p.weapons.get(s)).is_some_and(Option::is_some);
    p.active_slot = if held { active } else { -1 };
    if let Some(e) = w.entity_mut(id) {
        e.team = n("team") as i32;
        e.origin = Vec3::new(n("ox"), n("oy"), n("oz"));
        e.velocity = Vec3::new(n("vx"), n("vy"), n("vz"));
        e.base_velocity = base_velocity;
        (e.health, e.max_health) = (n("health"), n("maxHealth"));
    }
    think::sync_from_move(w, id);
}
