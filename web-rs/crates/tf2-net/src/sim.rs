//! The local player as `source-sim` has it so far, for [`crate::predict`]: movement, conditions, ammunition and the
//! stock weapons. What a snapshot says is somebody else's word, so every number is made to fit before the simulation
//! sees it.
//!
//! Still the TypeScript's alone, and so not here: the attributes of worn items and the weapons beyond stock, what
//! unlocked weapons keep on the player, and what a predicting world says (the simulation drops the sounds and effects
//! of a world that is not a server's). [`Predicted`] has the place for each.

use source_sim::Vec3;
use source_sim::constants::{
    FL_DUCKING, FL_ONGROUND, TICK_INTERVAL, VEC_DUCK_HULL_MAX, VEC_DUCK_HULL_MIN, VEC_HULL_MAX, VEC_HULL_MIN,
};
use source_sim::game::player::run_command;
use source_sim::game::weapon::{WEAPON_SLOTS, Weapon, WeaponStats, stock_weapon_stats};
use source_sim::game::weapons::Kind;
use source_sim::game::world::World;
use source_sim::net::snapshot::{EntityState, NetValue};
use source_sim::types::UserCmd;

use crate::predict::Predicted;
use crate::snapshots::field;

/// A player in a world that is no server's.
pub struct SimPlayer {
    pub world: World,
    id: i32,
}

/// The fields of one record, whatever is in them.
struct Record<'a>(&'a EntityState);

impl Record<'_> {
    /// What is missing or no number is 0.
    fn num(&self, name: &str) -> f64 {
        match field(self.0, name) {
            Some(value @ NetValue::Num(_)) => value.num(),
            _ => 0.0,
        }
    }
    fn int(&self, name: &str) -> i32 {
        self.num(name) as i32
    }
    fn bits(&self, name: &str) -> u32 {
        self.num(name) as i64 as u32
    }
    fn flag(&self, name: &str) -> bool {
        field(self.0, name) == Some(&NetValue::Bool(true))
    }
    fn vec(&self, name: &str) -> Vec3 {
        let part = |axis: &str| self.num(&format!("{name}{axis}"));
        Vec3::new(part("x"), part("y"), part("z"))
    }
}

impl SimPlayer {
    /// Puts the player in the world. None when it is full.
    pub fn join(mut world: World, name: &str) -> Option<Self> {
        let id = world.add_player(name, false)?;
        Some(Self { world, id })
    }

    /// The player's entity in this world.
    pub fn id(&self) -> i32 {
        self.id
    }

    fn restore_player(&mut self, r: &Record<'_>) {
        let team = r.int("team").clamp(0, 3);
        let class = r.int("cls").clamp(0, 9);
        let (origin, velocity) = (r.vec("o"), r.vec("v"));
        let ducked = r.flag("mv_ducked");
        if let Some(e) = self.world.entity_mut(self.id) {
            e.team = team;
            e.health = r.num("health");
            e.max_health = r.num("maxHealth");
            e.origin = origin;
            e.velocity = velocity;
            e.base_velocity = r.vec("mv_baseVelocity_");
            let ground = FL_ONGROUND | FL_DUCKING;
            e.flags = (e.flags & !ground) | (r.bits("mv_flags") & ground);
            e.ground_entity = r.int("mv_groundEntity");
            (e.mins, e.maxs) =
                if ducked { (VEC_DUCK_HULL_MIN, VEC_DUCK_HULL_MAX) } else { (VEC_HULL_MIN, VEC_HULL_MAX) };
            e.angles.y = r.num("eyeYaw");
        }
        let Some(p) = self.world.tf_player_mut(self.id) else { return };
        p.player_class = class;
        p.life_state = r.int("lifeState");
        p.observer_mode = r.int("observerMode");
        for (i, name) in ["cond0", "cond1", "cond2", "cond3", "cond4"].iter().enumerate() {
            if let Some(bits) = p.cond.bits.get_mut(i) {
                *bits = r.bits(name);
            }
        }
        for (i, name) in ["ammo1", "ammo2", "ammo3", "ammo4", "ammo5", "ammo6"].iter().enumerate() {
            if let Some(ammo) = p.ammo.get_mut(i + 1) {
                *ammo = r.int(name).clamp(-1, 1 << 20);
            }
        }
        p.meters = ["meter0", "meter1", "meter2", "meter3"].map(|name| r.num(name));
        p.blast_jump_state = r.bits("blastJump");
        p.last_slot = r.int("lastSlot").clamp(-1, WEAPON_SLOTS as i32 - 1);
        p.eye_angles.x = r.num("eyePitch");
        p.eye_angles.y = r.num("eyeYaw");
        let m = &mut p.mv;
        m.team = team;
        m.origin = origin;
        m.velocity = velocity;
        m.base_velocity = r.vec("mv_baseVelocity_");
        m.move_type = r.int("mv_moveType");
        m.observer_mode = r.int("mv_observerMode");
        m.dead = r.flag("mv_dead");
        m.view_offset_z = r.num("mv_viewOffsetZ");
        m.punch_angle = r.vec("mv_punchAngle_");
        m.punch_angle_vel = r.vec("mv_punchAngleVel_");
        m.flags = r.bits("mv_flags");
        m.ground_entity = r.int("mv_groundEntity");
        m.fall_velocity = r.num("mv_fallVelocity");
        m.gravity = r.num("mv_gravity");
        m.surface_friction = r.num("mv_surfaceFriction");
        m.surface_name = match field(r.0, "mv_surfaceName") {
            Some(NetValue::Str(name)) if !name.is_empty() => Some(name.clone()),
            _ => None,
        };
        m.max_speed = r.num("mv_maxSpeed");
        m.old_buttons = r.bits("mv_oldButtons");
        m.old_forward_move = r.num("mv_oldForwardMove");
        m.ducked = ducked;
        m.ducking = r.flag("mv_ducking");
        m.duck_time = r.num("mv_duckTime");
        m.duck_timer = r.num("mv_duckTimer");
        m.air_ducked = r.int("mv_airDucked").clamp(0, 1 << 20);
        m.air_dash = r.int("mv_airDash").clamp(0, 1 << 20);
        m.jumping = r.flag("mv_jumping");
        m.scout_hype = r.num("mv_scoutHype");
        m.water_level = r.int("mv_waterLevel");
        m.water_type = r.bits("mv_waterType");
        m.water_jump_time = r.num("mv_waterJumpTime");
        m.water_jump_vel = r.vec("mv_waterJumpVel_");
        m.swim_sound_time = r.num("mv_swimSoundTime");
        m.step_sound_time = r.num("mv_stepSoundTime");
        m.step_skip = r.int("mv_stepSkip").clamp(0, 1 << 20);
        m.stuck_last = r.int("mv_stuckLast").clamp(0, 1 << 20) as usize;
        m.passing_through_enemies = r.flag("mv_passingThroughEnemies");
        m.conds = r.bits("mv_conds");
        m.stun_amount = r.num("mv_stunAmount");
        m.stun_forward_only = r.flag("mv_stunForwardOnly");
        m.stun_lerp_target = r.num("mv_stunLerpTarget");
        m.last_movement_stun_change = r.num("mv_lastMovementStunChange");
        m.stun_needs_fade_out = r.flag("mv_stunNeedsFadeOut");
    }

    fn restore_weapon(&mut self, slot: usize, r: &Record<'_>) {
        let Some(p) = self.world.tf_player_mut(self.id) else { return };
        let class = p.player_class;
        let Some(place) = p.weapons.get_mut(slot) else { return };
        let defindex = r.int("defindex");
        if place.as_ref().is_none_or(|w| w.stats.defindex != defindex) {
            let stats = stock_weapon_stats(defindex, class).unwrap_or_else(|| stand_in(defindex, slot));
            let mut weapon = Weapon::new(stats);
            weapon.refill();
            *place = Some(weapon);
        }
        let Some(w) = place else { return };
        w.clip = r.num("clip");
        w.next_primary_attack = r.num("nextPrimaryAttack");
        w.next_secondary_attack = r.num("nextSecondaryAttack");
        w.time_weapon_idle = r.num("timeWeaponIdle");
        w.reload_mode = r.int("reloadState");
        w.in_reload = r.flag("inReload");
        w.deployed_at = r.num("deployedAt");
        w.crit_shots = r.num("critShots");
        w.last_fire_time = r.num("lastFireTime");
        if w.kind == Kind::Stub {
            return;
        }
        let kind = w.kind;
        let aux: [f64; 8] = ["aux0", "aux1", "aux2", "aux3", "aux4", "aux5", "aux6", "aux7"].map(|name| r.num(name));
        let whole = |at: usize| aux[at] as i32;
        let bit = |at: usize, bit: i32| whole(at) & bit != 0;
        let s = &mut w.tf;
        s.vm_activity = r.int("vmActivity");
        s.vm_activity_seq = r.int("vmActivitySeq");
        s.next_attack = r.num("nextAttack");
        s.reload_prior_next_fire = r.num("reloadPriorNextFire");
        s.crit_bucket = r.num("critBucket");
        s.crit_checks = r.num("critChecks").max(1.0);
        s.crit_requests = r.num("critRequests");
        s.crit_time = r.num("critTime");
        s.last_crit_check_time = r.num("lastCritCheck");
        s.effect_bar_regen_time = r.num("effectBarRegenTime");
        match kind {
            Kind::Revolver => s.last_accuracy_check = aux[0],
            Kind::Sticky => {
                s.charge_begin_time = aux[0];
                s.pipebomb_count = aux[1];
                s.last_deny_sound_time = aux[2];
                s.wants_to_shoot = aux[3] != 0.0;
            }
            Kind::Minigun => {
                s.weapon_state = whole(0).clamp(0, 3);
                s.started_firing_at = aux[1];
                s.started_wind_up_at = aux[2];
                s.crit_shot = bit(3, 1);
                s.weapon_mode = i32::from(bit(3, 2));
            }
            Kind::Sniper => {
                s.charged_damage = aux[0];
                s.unzoom_time = aux[1];
                s.rezoom_time = aux[2];
                s.rezoom_after_shot = aux[3] != 0.0;
                s.zoomed_at = aux[4];
            }
            Kind::Medigun => {
                s.charge_level = aux[0];
                s.charge_release = bit(1, 1);
                s.healing = bit(1, 2);
                s.holstered = bit(1, 4);
                s.ready_notified = bit(1, 8);
                s.heal_target = whole(2);
                s.next_target_check_time = aux[3];
                s.release_started_at = aux[4];
            }
            Kind::Flamethrower => {
                s.weapon_state = whole(0).clamp(0, 3);
                s.start_firing_time = aux[1];
                s.min_burst_time = aux[2];
                s.ammo_remainder = aux[3];
                s.next_attack_anim = aux[4];
                s.crit_fire = bit(5, 1);
                s.fired_both = bit(5, 2);
                s.secondary_anim_time = aux[6];
                s.reset_burst_effect = aux[7];
            }
            Kind::InvisWatch => s.prev_health = aux[4],
            kind if kind.is_melee() => {
                s.smack_time = aux[0];
                s.current_attack_is_crit = bit(1, 1);
                s.connected = bit(1, 2);
                s.weapon_mode = i32::from(bit(1, 4));
                s.mini_crit = bit(1, 8);
                match kind {
                    Kind::Bottle => s.broken = aux[2] != 0.0,
                    Kind::Knife => {
                        s.ready_to_backstab = aux[2] != 0.0;
                        s.backstab_victim = whole(3);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        p.crit.crit_mult_byte = r.num("critMult");
        match kind {
            Kind::InvisWatch => {
                p.spy.invis_change_complete_time = aux[0];
                p.spy.stealth_no_attack_expire = aux[1];
                p.spy.stealth_next_change_time = aux[2];
                p.spy.last_stealth_expose_time = aux[3];
            }
            Kind::DisguiseKit => {
                // The team and the class in one number.
                let pair = |at: usize| (whole(at).div_euclid(16), whole(at).rem_euclid(16));
                (p.spy.desired_disguise_team, p.spy.desired_disguise_class) = pair(0);
                p.spy.disguise_complete_time = aux[1];
                p.spy.disguise_health = aux[2];
                p.spy.disguise_weapon = whole(3);
                p.spy.desired_disguise_target = whole(4);
                (p.spy.last_disguise_team, p.spy.last_disguise_class) = pair(5);
            }
            _ => {}
        }
    }
}

/// For a weapon that is not written: it is held, and does nothing of its own.
fn stand_in(defindex: i32, slot: usize) -> WeaponStats {
    WeaponStats {
        classname: "tf_weapon_stub".into(),
        defindex,
        slot: slot as i32,
        max_clip: -1.0,
        ammo_per_shot: 1.0,
        bullets_per_shot: 1.0,
        range: 8192.0,
        fire_delay: 0.5,
        time_idle: 1.0,
        reload_time: 1.0,
        deploy_time_mult: 1.0,
        speed_mod: 1.0,
        ..Default::default()
    }
}

impl Predicted for SimPlayer {
    type Event = ();

    fn origin(&self) -> Vec3 {
        self.world.entity(self.id).map_or(Vec3::ZERO, |e| e.origin)
    }

    fn run(&mut self, cmd: &UserCmd, tick: i64) -> Vec<()> {
        let (was, id) = ((self.world.tick_count, self.world.curtime), self.id);
        self.world.tick_count = tick;
        self.world.curtime = tick as f64 * TICK_INTERVAL;
        self.world.with_rules(|world, rules| run_command(world, rules, id, cmd));
        (self.world.tick_count, self.world.curtime) = was;
        Vec::new()
    }

    fn set_rules(&mut self, state: Option<i32>, winning_team: Option<i32>) {
        self.world.with_rules(|_, rules| {
            rules.state = state.unwrap_or(rules.state);
            rules.winning_team = winning_team.unwrap_or(rules.winning_team);
        });
    }

    fn restore(&mut self, player: &EntityState, weapons: &[(usize, &EntityState)]) {
        let r = Record(player);
        self.restore_player(&r);
        for (slot, record) in weapons {
            self.restore_weapon(*slot, &Record(record));
        }
        let Some(p) = self.world.tf_player_mut(self.id) else { return };
        for (slot, place) in p.weapons.iter_mut().enumerate() {
            if !weapons.iter().any(|(had, _)| *had == slot) {
                *place = None;
            }
        }
        let active = r.int("activeSlot");
        let there = usize::try_from(active).is_ok_and(|slot| p.weapons.get(slot).is_some_and(Option::is_some));
        p.active_slot = if there { active } else { -1 };
    }
}
