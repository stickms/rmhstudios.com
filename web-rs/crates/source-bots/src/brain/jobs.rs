//! What a class is for, from `tf-bot-brain.ts`: a Medic's patient, an Engineer's buildings, a Sniper's lookout and a
//! Spy's victim. Each says whether it has taken the bot's hands, so that it does not fight besides.

use source_formats::math::{Vec3, js, vec3};
use source_sim::constants::*;

use super::bot::{D2R, MELEE, PRIMARY, SECONDARY, Target, TfBotBrain, Tick, apart, flat, normalize_yaw};
use super::fight::body_point;
use super::manager::SpotFor;
use super::objective::{Doing, bot_hash};
use super::view::{Building, BuildingKind, GunKind};

/// The kind of ammunition that metal is.
pub(super) const METAL: usize = 3;
/// Seconds a Sniper keeps to one place.
const SNIPER_RELOCATE: f64 = 40.0;
/// How much a Medic likes to heal each class: a Heavy first (CTFBotMedicHeal's choice).
const PATIENTS: [f64; 10] = [0.0, 3.0, 1.0, 6.0, 5.0, 2.0, 9.0, 4.0, 1.0, 4.0];

impl TfBotBrain {
    fn walk_to(&mut self, p: Vec3) {
        self.move_goal = p;
        self.job = Some(false);
    }
    fn stand(&mut self) {
        self.job = Some(true);
    }

    pub(super) fn medic(&mut self, t: &mut Tick, target: Option<Target>) -> bool {
        let now = t.now;
        let me = t.me;
        let Some(GunKind::Medigun(charge)) = t.gun(SECONDARY).map(|gun| gun.kind) else { return false };
        if now >= self.next_patient_at || self.patient.is_none() {
            self.next_patient_at = now + 1.0;
            self.patient = self.choose_patient(t);
        }
        let Some(who) = self.patient.and_then(|id| t.world.body(id)).filter(|who| who.alive) else {
            self.patient = None;
            return false;
        };
        let d = apart(who.origin, me.origin);
        // CTFBotMedicHeal::IsReadyToDeployUber.
        let in_need = me.health < me.max_health * 0.5 || who.health < who.max_health * 0.4;
        if charge >= 1.0 && me.heal_target == who.id && in_need && (target.is_some() || now - self.last_threat_at < 1.0)
        {
            self.cmd.buttons |= IN_ATTACK2;
            self.say(t, "Activate Charge!");
        }
        // With his patient far off, or well and an enemy near, he defends himself, and for a while: one who changes
        // weapons every tick never fires.
        if let Some(target) = target {
            if d > 700.0 || who.health >= who.max_health * 0.95 && flat(target.origin, me.origin) < 600.0 {
                self.medic_fight_until = now + 2.5;
            }
            if now < self.medic_fight_until && who.health > who.max_health * 0.6 {
                return false;
            }
        }
        if self.select(SECONDARY, t) {
            self.aim_at(now, body_point(&Target::player(&who)), true, 1.0);
            if d < 420.0 && (self.on_target(10.0) || me.heal_target == who.id) {
                self.cmd.buttons |= IN_ATTACK;
            }
        }
        if d > 180.0 {
            self.walk_to(who.origin);
        } else {
            self.stand();
        }
        self.supply = None;
        true
    }

    fn choose_patient(&self, t: &Tick) -> Option<i32> {
        let me = &t.me;
        let mut best = None;
        let mut best_score = f64::NEG_INFINITY;
        for who in (1..=MAX_PLAYERS as i32).filter_map(|id| t.world.body(id)) {
            if !who.alive || who.id == me.id || who.team != me.team {
                continue;
            }
            if matches!(who.class, TF_CLASS_MEDIC | TF_CLASS_SNIPER) || who.class == TF_CLASS_SPY && who.stealthed {
                continue;
            }
            let d = flat(who.origin, me.origin);
            if d > 2000.0 {
                continue;
            }
            let others = t.world.medics_on(who.id, me.id) as f64;
            let likes = usize::try_from(who.class).ok().and_then(|class| PATIENTS.get(class)).copied().unwrap_or(0.0);
            let mut score = likes * 100.0 - d * 0.15 + (1.0 - who.health / who.max_health) * 300.0 - others * 400.0;
            if self.patient == Some(who.id) {
                score += 150.0;
            }
            if score > best_score {
                (best, best_score) = (Some(who.id), score);
            }
        }
        best
    }

    pub(super) fn engineer(&mut self, t: &mut Tick, target: Option<Target>) -> bool {
        let me = t.me;
        let sentry = t.own(BuildingKind::Sentry);
        let dispenser = t.own(BuildingKind::Dispenser);
        let metal = t.ammo(METAL);
        if let Some(target) = target
            && (sentry.is_none() || flat(target.origin, me.origin) < 500.0)
        {
            if t.has_builder_in_hand() {
                self.select(PRIMARY, t);
            }
            // A Sentry Gun that goes up beside him is the better defence.
            if !sentry.is_some_and(|gun| gun.building && flat(gun.origin, me.origin) < 70.0) {
                return false;
            }
        }
        if self.supply.is_some() {
            return false;
        }
        let Some(mesh) = t.mgr.mesh() else { return false };
        let goal = self.goal;
        let spots = if matches!(goal.doing, Doing::Nothing | Doing::Roam) {
            None
        } else {
            Some(t.mgr.spots(SpotFor::Sentry, goal.pos, me.team, goal.point, goal.label))
        };
        if let Some(work) = needs_work(sentry, dispenser, metal) {
            return self.whack(t, work);
        }

        let want = match (sentry, dispenser) {
            (None, _) if metal >= 130 => Some(BuildingKind::Sentry),
            (Some(_), None) if metal >= 100 => Some(BuildingKind::Dispenser),
            (Some(_), Some(_)) if metal >= 50 && t.own(BuildingKind::TeleporterExit).is_none() => {
                Some(BuildingKind::TeleporterExit)
            }
            // The entrance when he comes by where he spawned.
            (Some(_), _) if metal >= 50 && t.own(BuildingKind::TeleporterEntrance).is_none() => {
                let near = flat(t.mgr.spawn_center(me.team), me.origin) < 700.0 && !me.in_respawn_room;
                near.then_some(BuildingKind::TeleporterEntrance)
            }
            _ => None,
        };
        let Some(want) = want else {
            if sentry.is_none() && metal < 130 {
                self.supply = self.nearest_supply(t, false, true);
            }
            return false;
        };
        let object = |kind| if kind == BuildingKind::TeleporterEntrance { BuildingKind::TeleporterExit } else { kind };
        if self.build_what.map(object) != Some(object(want)) {
            self.build_fail = 0;
            self.build_spot = None;
        }
        self.build_what = Some(want);

        // Each time it cannot be built there, at another place.
        let fails = self.build_fail;
        let place = match (want, sentry) {
            (BuildingKind::Sentry, _) => spots.filter(|all| !all.is_empty()).and_then(|all| {
                let first = || (bot_hash(me.id, 31) * all.len().min(4) as f64).floor() as usize;
                let spot = *self.build_spot.get_or_insert_with(first);
                all.get((spot + fails) % all.len()).map(|a| mesh.center(*a))
            }),
            (BuildingKind::TeleporterEntrance, _) | (_, None) => None,
            (_, Some(gun)) => {
                let x = if fails.is_multiple_of(2) { 70.0 } else { -70.0 };
                let y = if fails.is_multiple_of(3) { 50.0 } else { -50.0 };
                Some(vec3(gun.origin.x + x, gun.origin.y + y, gun.origin.z))
            }
        };
        if let Some(place) = place {
            let d = flat(place, me.origin);
            if d > 50.0 && (want == BuildingKind::Sentry || d >= 110.0) {
                if t.has_builder_in_hand() && self.placing_since < 0.0 {
                    self.select(MELEE, t);
                }
                self.walk_to(place);
                if target.is_none() {
                    self.look_at(vec3(place.x, place.y, place.z + 40.0));
                }
                self.aims = target.is_none();
                return true;
            }
        }
        self.place(t, want);
        true
    }

    fn place(&mut self, t: &mut Tick, what: BuildingKind) {
        self.stand();
        let now = t.now;
        let Some(tool) = t.world.builder(t.me.id).filter(|tool| tool.active) else {
            t.world.build(t.me.id, what);
            t.look_again();
            self.placing_since = now;
            return;
        };
        if tool.can_place {
            self.cmd.buttons |= IN_ATTACK;
            self.placing_since = -1.0;
        } else if now - self.placing_since > 0.6 {
            // Around, until there is room before him.
            self.want_yaw = normalize_yaw(self.yaw + 40.0);
            self.want_pitch = 15.0;
            self.aims = true;
            if now - self.placing_since > 3.0 {
                self.build_fail += 1;
                self.placing_since = now;
                self.select(MELEE, t);
            }
        }
    }

    /// Goes to a building and hits it with the wrench.
    fn whack(&mut self, t: &Tick, it: Building) -> bool {
        let p = it.origin;
        if flat(p, t.me.origin) > 62.0 {
            self.walk_to(p);
            self.look_at(vec3(p.x, p.y, p.z + 20.0));
            self.aims = true;
            return true;
        }
        self.stand();
        if self.select(MELEE, t) {
            self.aim_at(t.now, vec3(p.x, p.y, p.z + 16.0), true, 1.0);
            if self.on_target(20.0) {
                self.cmd.buttons |= IN_ATTACK;
            }
        }
        true
    }

    pub(super) fn sniper(&mut self, t: &mut Tick, target: Option<Target>) -> bool {
        let me = t.me;
        let Some(GunKind::Sniper { zoomed, .. }) = t.gun(PRIMARY).map(|gun| gun.kind) else { return false };
        if let Some(target) = target {
            if flat(target.origin, me.origin) < 500.0 {
                return false;
            }
            self.fight(t, target);
            self.stand();
            return true;
        }
        let goal = self.goal;
        if self.supply.is_some() || matches!(goal.doing, Doing::Nothing | Doing::Roam) {
            return false;
        }
        let Some(mesh) = t.mgr.mesh() else { return false };
        let spots = t.mgr.spots(SpotFor::Sniper, goal.pos, me.team, goal.point, goal.label);
        if spots.is_empty() {
            return false;
        }
        let mut spot = self.sniper_spot.unwrap_or_else(|| {
            self.sniper_move_at = t.now + SNIPER_RELOCATE;
            (bot_hash(me.id, 41) * spots.len().min(5) as f64).floor() as usize
        });
        // To the next one now and then, and when he is shot at.
        if t.now > self.sniper_move_at || me.last_damage_time > t.now - 0.2 {
            spot += 1;
            self.sniper_move_at = t.now + SNIPER_RELOCATE + self.rng.random_float(0.0, 20.0);
        }
        self.sniper_spot = Some(spot);
        let place = mesh.center(spots[spot % spots.len()]);
        self.select(PRIMARY, t);
        if flat(place, me.origin) > 60.0 {
            if zoomed {
                self.cmd.buttons |= IN_ATTACK2;
            }
            self.walk_to(place);
            return true;
        }
        self.stand();
        let watched = self.recent_enemy(t, 3.0).map_or(goal.pos, |(_, last)| last);
        self.look_at(vec3(watched.x, watched.y, watched.z + 60.0));
        self.aims = true;
        if !zoomed && me.active_slot == PRIMARY && t.world.tick_count() & 15 == 0 {
            self.cmd.buttons |= IN_ATTACK2;
        }
        true
    }

    pub(super) fn spy(&mut self, t: &mut Tick, target: Option<Target>) -> bool {
        const FACES: [i32; 8] = [
            TF_CLASS_SCOUT,
            TF_CLASS_SOLDIER,
            TF_CLASS_PYRO,
            TF_CLASS_DEMOMAN,
            TF_CLASS_HEAVYWEAPONS,
            TF_CLASS_MEDIC,
            TF_CLASS_ENGINEER,
            TF_CLASS_SNIPER,
        ];
        let now = t.now;
        let cloaked = t.me.stealthed;
        if !t.me.disguised && !t.me.disguising && !cloaked && now - t.me.last_damage_time > 2.0 {
            let at = usize::try_from(self.rng.random_int(0, FACES.len() as i32 - 1)).unwrap_or(0);
            t.world.disguise(t.me.id, FACES[at % FACES.len()], enemy_team(t.me.team));
            t.look_again();
        }
        let me = t.me;
        if let Some(gun) = self.sentry_in_sight(t).filter(|gun| !gun.sapped && !cloaked) {
            let d = flat(gun.origin, me.origin);
            if d < 110.0 {
                if !t.has_builder_in_hand() {
                    t.world.build(me.id, BuildingKind::Sapper);
                    t.look_again();
                }
                self.aim_at(now, vec3(gun.origin.x, gun.origin.y, gun.origin.z + 20.0), true, 1.0);
                if self.on_target(15.0) {
                    self.cmd.buttons |= IN_ATTACK;
                }
            }
            if d < 900.0 {
                self.walk_to(gun.origin);
                return true;
            }
        }
        // The nearest enemy he knows of, for as long as he knows where.
        let forgotten =
            |id: i32| self.known(id).is_none_or(|k| now - js::max(f64::from(k.seen_at), f64::from(k.heard_at)) > 6.0);
        let old = self.spy_target.and_then(|id| t.world.body(id));
        let mut victim = old.filter(|who| who.alive && !forgotten(who.id));
        if victim.is_none() {
            self.spy_target = self.recent_enemy(t, 6.0).map(|(id, _)| id);
            victim = self.spy_target.and_then(|id| t.world.body(id));
        }
        let ticks = t.world.tick_count();
        let Some(victim) = victim else {
            if cloaked && ticks & 31 == 0 {
                self.cmd.buttons |= IN_ATTACK2;
            }
            return false;
        };
        let (vx, vy) = (victim.origin.x - me.origin.x, victim.origin.y - me.origin.y);
        let d = js::hypot(&[vx, vy]);
        let facing = victim.yaw * D2R;
        let (fx, fy) = (js::cos(facing), js::sin(facing));
        // He is behind who looks away from him.
        let behind = (vx * fx + vy * fy) / (if d == 0.0 { 1.0 } else { d }) > 0.3;
        // He comes unseen when he is shot at, and shows himself when he is there.
        let hides = !cloaked && d > 300.0 && d < 1200.0 && me.cloak_meter > 60.0 && me.last_damage_time > now - 1.0;
        if hides || cloaked && d < 260.0 && ticks & 7 == 0 {
            self.cmd.buttons |= IN_ATTACK2;
        }
        let back = vec3(victim.origin.x - fx * 50.0, victim.origin.y - fy * 50.0, victim.origin.z);
        self.walk_to(if d > 70.0 && d < 220.0 { back } else { victim.origin });
        let visible = self.known(victim.id).is_some_and(|k| k.visible);
        let is_target = target.is_some_and(|target| target.player == Some(victim.id));
        if d < 140.0 && !cloaked {
            if self.select(MELEE, t) {
                self.aim_at(now, body_point(&Target::player(&victim)), true, 1.0);
                if d < 75.0 && (behind || visible || is_target) {
                    self.fire();
                }
            }
        } else if is_target && !cloaked && d < 500.0 && !behind && visible && me.last_damage_time > now - 1.5 {
            // Found out: the revolver.
            return false;
        } else if !cloaked {
            self.look_at(vec3(victim.origin.x, victim.origin.y, victim.origin.z + 50.0));
            self.aims = true;
        }
        true
    }
}

/// The building to hit with the wrench: not up yet, sapped, damaged, or a Sentry Gun of a lower level.
fn needs_work(sentry: Option<Building>, dispenser: Option<Building>, metal: i32) -> Option<Building> {
    let needs = |o: &Building| {
        let upgrades = o.kind == BuildingKind::Sentry && o.level < 3 && metal >= 200;
        !o.placing && !o.carried && (o.building || o.sapped || o.health < o.max_health && metal > 0 || upgrades)
    };
    sentry.filter(needs).or_else(|| dispenser.filter(needs))
}
