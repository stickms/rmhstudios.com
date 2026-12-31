//! The fighting half of `tf-bot-brain.ts`: which weapon for what distance, where to aim with it, and when to fire.

use source_formats::math::{Vec3, js, vec3};
use source_sim::constants::*;

use super::bot::{D2R, MELEE, PRIMARY, R2D, SECONDARY, Target, TfBotBrain, Tick, apart, flat};
use super::objective::Doing;
use super::view::GunKind;

const ROCKET_SPEED: f64 = 1100.0;
const PIPE_SPEED: f64 = 1200.0;
const PIPE_UP: f64 = 200.0;
/// What a pipe falls by at the default sv_gravity: its scale is 0.4.
const PIPE_GRAVITY: f64 = 320.0;
const SYRINGE_SPEED: f64 = 1000.0;

/// The middle of a target. A little high, for one that is far away.
pub(super) fn body_point(target: &Target) -> Vec3 {
    let height = match (target.player, target.ducked) {
        (None, _) => 24.0,
        (Some(_), true) => 30.0,
        (Some(_), false) => 44.0,
    };
    vec3(target.origin.x, target.origin.y, target.origin.z + height)
}

fn head_point(target: &Target) -> Vec3 {
    match target.player {
        Some(_) => vec3(target.origin.x, target.origin.y, target.origin.z + target.view_offset - 2.0),
        None => body_point(target),
    }
}

/// The weapon a class takes for a target so far away.
fn choose_slot(class: i32, d: f64, primary: bool, clip: f64, secondary: bool, melee: bool) -> i32 {
    let or_melee = |ok: bool, slot: i32| if ok { slot } else { MELEE };
    let second = or_melee(secondary, SECONDARY);
    let first = if primary { PRIMARY } else { second };
    let slot = match class {
        TF_CLASS_SCOUT if d > 650.0 && secondary => SECONDARY,
        TF_CLASS_SCOUT | TF_CLASS_HEAVYWEAPONS => first,
        TF_CLASS_SOLDIER if primary && (clip > 0.0 || d > 400.0) => PRIMARY,
        TF_CLASS_SOLDIER if d < 110.0 && !primary => MELEE,
        TF_CLASS_SOLDIER => second,
        TF_CLASS_PYRO if d < 380.0 && primary => PRIMARY,
        TF_CLASS_PYRO if secondary => SECONDARY,
        TF_CLASS_PYRO => or_melee(primary, PRIMARY),
        TF_CLASS_DEMOMAN if d < 100.0 && melee => MELEE,
        TF_CLASS_DEMOMAN if primary && d < 1600.0 => PRIMARY,
        TF_CLASS_DEMOMAN => second,
        TF_CLASS_ENGINEER if d < 80.0 => MELEE,
        TF_CLASS_ENGINEER if primary && d < 900.0 => PRIMARY,
        TF_CLASS_ENGINEER => second,
        TF_CLASS_MEDIC if d < 90.0 => MELEE,
        TF_CLASS_MEDIC => or_melee(primary, PRIMARY),
        TF_CLASS_SNIPER if d < 90.0 => MELEE,
        TF_CLASS_SNIPER if d < 500.0 && secondary => SECONDARY,
        TF_CLASS_SNIPER => or_melee(primary, PRIMARY),
        TF_CLASS_SPY if d < 100.0 => MELEE,
        TF_CLASS_SPY => or_melee(primary, PRIMARY),
        _ if d < 90.0 && melee => MELEE,
        _ => PRIMARY,
    };
    if primary || secondary { slot } else { MELEE }
}

impl TfBotBrain {
    /// Asks for a weapon. Whether it is in its hands.
    pub(super) fn select(&mut self, slot: i32, t: &Tick) -> bool {
        if t.me.active_slot == slot {
            return true;
        }
        if t.gun(slot).is_some_and(|gun| gun.can_deploy) {
            self.cmd.weapon_select = slot + 1;
        }
        false
    }

    pub(super) fn fire(&mut self) {
        self.cmd.buttons |= IN_ATTACK;
        self.stats.shots += 1;
    }

    /// Where a target will be when what flies so fast is there, as far as the bot can tell.
    fn lead_point(&self, target: &Target, speed: f64, feet: bool) -> Vec3 {
        let mut out = body_point(target);
        if feet && target.player.is_some() && target.on_ground {
            out.z = target.origin.z + 6.0;
        }
        let (v, lead) = (target.velocity, self.skill.lead);
        let mut time = 0.0;
        for _ in 0..2 {
            let x = out.x + v.x * time - self.eye.x;
            let y = out.y + v.y * time - self.eye.y;
            time = vec3(x, y, out.z - self.eye.z).length() / speed;
        }
        out.x += v.x * time * lead;
        out.y += v.y * time * lead;
        if !feet {
            out.z += v.z * time * lead * 0.5;
        }
        out
    }

    /// How many degrees up a grenade has to go to come down so far away and so high.
    fn pipe_elevation(&self, d: f64, h: f64) -> f64 {
        let mut best = 10.0;
        let mut best_err = f64::INFINITY;
        let mut deg = -15.0;
        while deg <= 60.0 {
            let r = deg * D2R;
            let vh = PIPE_SPEED * js::cos(r) - PIPE_UP * js::sin(r);
            let vz = PIPE_SPEED * js::sin(r) + PIPE_UP * js::cos(r);
            if vh > 1.0 {
                let time = d / vh;
                let z = vz * time - 0.5 * PIPE_GRAVITY * self.gravity_scale * time * time;
                let err = (z - h).abs();
                if err < best_err {
                    (best, best_err) = (deg, err);
                }
            }
            deg += 1.5;
        }
        best
    }

    pub(super) fn fight(&mut self, t: &mut Tick, target: Target) {
        let class = t.me.class;
        let d = apart(target.origin, t.me.origin);
        let guns = [PRIMARY, SECONDARY, MELEE].map(|slot| t.gun(slot));
        let [first, second] = [guns[0], guns[1]].map(|gun| t.has_ammo(gun));
        let clip = guns[0].map_or(0.0, |gun| gun.clip);
        let slot = choose_slot(class, d, first, clip, second, guns[2].is_some());
        let ready = self.select(slot, t);

        let within = |size: f64| js::atan2(size, d) * R2D;
        let mut tolerance = js::max(1.5, within(22.0)) + 1.0;
        let at = match class {
            TF_CLASS_SOLDIER if slot == PRIMARY => {
                tolerance = js::max(3.0, within(60.0));
                // At the feet, unless they are over its own.
                self.lead_point(&target, ROCKET_SPEED, d > 180.0 && target.origin.z <= t.me.origin.z + 40.0)
            }
            TF_CLASS_DEMOMAN if slot == PRIMARY => {
                tolerance = js::max(3.0, within(50.0));
                let to = self.lead_point(&target, PIPE_SPEED, true);
                self.lob(to, 1.0)
            }
            TF_CLASS_MEDIC if slot == PRIMARY => {
                tolerance = 4.0;
                let mut to = self.lead_point(&target, SYRINGE_SPEED, false);
                to.z += ((d * d) / (SYRINGE_SPEED * SYRINGE_SPEED)) * 0.5 * 240.0;
                to
            }
            TF_CLASS_PYRO if slot == PRIMARY => {
                tolerance = 12.0;
                body_point(&target)
            }
            TF_CLASS_SNIPER if slot == PRIMARY => head_point(&target),
            _ => {
                if slot == MELEE {
                    tolerance = 25.0;
                }
                body_point(&target)
            }
        };
        self.aim_at(t.now, at, false, 1.0);
        if !ready {
            return;
        }

        let in_range = d < match slot {
            MELEE => 110.0,
            PRIMARY if class == TF_CLASS_PYRO => 420.0,
            _ => 2600.0,
        };
        if class == TF_CLASS_HEAVYWEAPONS && slot == PRIMARY {
            // The barrel turns for as long as there is somebody.
            self.cmd.buttons |= IN_ATTACK2;
            tolerance = js::max(tolerance, 4.0);
        }
        if class == TF_CLASS_SNIPER && slot == PRIMARY {
            self.snipe(t, &target, d);
        } else if in_range && self.on_target(tolerance) {
            self.fire();
        }
    }

    /// Where to look for a grenade to come down on a place.
    fn lob(&self, to: Vec3, farther: f64) -> Vec3 {
        let d = flat(to, self.eye);
        let up = self.pipe_elevation(d * farther, to.z - self.eye.z);
        vec3(to.x, to.y, self.eye.z + js::tan(up * D2R) * d)
    }

    fn snipe(&mut self, t: &Tick, target: &Target, d: f64) {
        let Some(GunKind::Sniper { zoomed, charged_damage }) = t.gun(PRIMARY).map(|gun| gun.kind) else { return };
        if !zoomed {
            if t.world.tick_count() & 7 == 0 {
                self.cmd.buttons |= IN_ATTACK2;
            }
            return;
        }
        let full = charged_damage >= 150.0 * self.skill.sniper_charge;
        let head = self.skill.level >= 1;
        let at = if head { head_point(target) } else { body_point(target) };
        self.aim_at(t.now, at, false, 0.35);
        let tolerance = js::max(0.6, js::atan2(if head { 6.0 } else { 14.0 }, d) * R2D);
        if (full || d < 900.0) && self.on_target(tolerance) {
            self.fire();
        }
    }

    /// Without anybody to shoot at: its main weapon in hand, and loaded.
    pub(super) fn idle_weapon(&mut self, t: &Tick) {
        let me = &t.me;
        if matches!(me.class, TF_CLASS_MEDIC | TF_CLASS_ENGINEER | TF_CLASS_SPY) {
            return;
        }
        let calm = t.now - self.last_threat_at;
        if me.active_slot != PRIMARY && calm > 1.0 && t.has_ammo(t.gun(PRIMARY)) {
            self.select(PRIMARY, t);
            return;
        }
        let in_hand = t.world.active_gun(me.id);
        if in_hand.is_some_and(|w| w.max_clip > 0.0 && w.clip < w.max_clip && t.ammo(w.ammo_type) > 0) && calm > 1.5 {
            self.cmd.buttons |= IN_RELOAD;
        }
        // A Heavy spins up for an enemy who was close a moment ago.
        if me.class == TF_CLASS_HEAVYWEAPONS
            && me.active_slot == PRIMARY
            && self.recent_enemy(t, 1.5).is_some_and(|(_, last)| flat(last, me.origin) < 1200.0)
        {
            self.cmd.buttons |= IN_ATTACK2;
        }
    }

    /// A Pyro blows back the rocket or pipe that comes at him.
    pub(super) fn airblast(&mut self, t: &Tick) {
        let me = &t.me;
        if me.active_slot != PRIMARY || (t.world.tick_count() + i64::from(me.id)) % 2 != 0 {
            return;
        }
        if t.gun(PRIMARY).is_none_or(|gun| t.ammo(gun.ammo_type) < 20) {
            return;
        }
        let eye = self.eye;
        let mut best = None;
        let mut best_d = 260.0;
        for shot in t.world.shots().into_iter().filter(|shot| shot.team != me.team) {
            let by = vec3(eye.x - shot.origin.x, eye.y - shot.origin.y, eye.z - 20.0 - shot.origin.z);
            let d = by.length();
            // One that flies by is no danger, unless it is this close.
            if d > best_d || shot.velocity.dot(by) <= 0.0 && d > 90.0 {
                continue;
            }
            (best, best_d) = (Some(shot), d);
        }
        let Some(shot) = best else { return };
        let sees = match self.reflects.get(&shot.id) {
            Some(had) => *had,
            None => {
                let sees = self.rng.random_float(0.0, 1.0) < self.skill.airblast;
                self.reflects.insert(shot.id, sees);
                if self.reflects.len() > 64 {
                    self.reflects.clear();
                }
                sees
            }
        };
        if !sees {
            return;
        }
        self.snap = self.skill.level >= 2;
        self.aim_at(t.now, shot.origin, true, 1.0);
        if self.on_target(30.0) || self.snap {
            self.cmd.buttons |= IN_ATTACK2;
        }
    }

    /// A Demoman sets off his bombs under an enemy, and lays some around what he defends.
    pub(super) fn lay_stickies(&mut self, t: &Tick, fights: bool) {
        let me = &t.me;
        if t.gun(SECONDARY).is_none_or(|gun| gun.kind != GunKind::Stickybombs) {
            return;
        }
        let bombs = t.world.stickies(me.id).unwrap_or_default();
        if !bombs.is_empty() {
            let enemies: Vec<Vec3> = (1..=MAX_PLAYERS as i32)
                .filter_map(|id| t.world.body(id))
                .filter(|who| who.alive && who.team != me.team)
                .map(|who| who.origin)
                .collect();
            let on = |bomb: &Vec3, p: &Vec3| {
                let by = vec3(p.x - bomb.x, p.y - bomb.y, p.z + 30.0 - bomb.z);
                by.length_sqr() < 110.0 * 110.0
            };
            if bombs.iter().any(|bomb| enemies.iter().any(|p| on(bomb, p))) {
                self.cmd.buttons |= IN_ATTACK2;
                return;
            }
        }
        let goal = self.goal;
        let holds = goal.doing == Doing::Defend || goal.doing == Doing::Capture && goal.label == "hold point";
        if fights || !holds {
            self.sticky_charging = 0;
            return;
        }
        if bombs.len() >= 4 || t.now - self.sticky_trap_at < 1.2 {
            return;
        }
        let d = flat(goal.pos, me.origin);
        if !(60.0..=700.0).contains(&d) || !self.select(SECONDARY, t) {
            return;
        }
        let x = goal.pos.x + self.rng.random_float(-60.0, 60.0);
        let y = goal.pos.y + self.rng.random_float(-60.0, 60.0);
        let at = self.lob(vec3(x, y, goal.pos.z + 10.0), 1.2);
        self.aim_at(t.now, at, true, 1.0);
        if self.sticky_charging == 0 && self.on_target(4.0) {
            self.sticky_charging = 1;
        }
        if self.sticky_charging > 0 {
            self.sticky_charging += 1;
            if self.sticky_charging < 6 {
                self.cmd.buttons |= IN_ATTACK;
            } else {
                self.sticky_charging = 0;
                self.sticky_trap_at = t.now;
            }
        }
    }
}
