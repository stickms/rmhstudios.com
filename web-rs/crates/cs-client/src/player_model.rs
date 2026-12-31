//! `client/player-model.ts`: a player drawn with the team's published model and the game's own layered animation.
//!
//! The main sequence is the blend of walking, running and crouching, its direction by `move_yaw`; one gesture slot has
//! the weapon's aim, steered by `body_pitch`; another plays shots, reloads and jumps. The dead take the pose for where
//! they were hit and go limp. The weapon is its world model, merged into the hand.

use source_cs::constants::{CS_TEAM_CT, CS_TEAM_T};
use source_cs::data::{Category, WeaponInfo, WeaponTable};
use source_cs::player::{PLAYERANIMEVENT_ATTACK_PRIMARY, PLAYERANIMEVENT_ATTACK_SECONDARY, PLAYERANIMEVENT_RELOAD};
use source_formats::model::SequenceDesc;
use source_render::entities::animator::{Animator, SequenceOptions};
use source_render::entities::common::{EntityState, LightProbe};
use source_render::entities::context::Context;
use source_render::entities::corpse::{Corpse, CorpseOptions, Push};
use source_render::entities::draw::DrawList;
use source_render::entities::math::Mat4;
use source_render::entities::model_asset::Peek;
use source_render::entities::model_instance::ModelInstance;
use source_render::entities::player_renderer::DeathNotice;
use source_render::entities::renderer::EntityRenderable;
use source_sim::Vec3;
use source_sim::events::EffectEvent;
use source_sim::game::damage_info::is_headshot;
use source_sim::game::player::PLAYERANIMEVENT_JUMP;
use source_sim::game::rules::LIFE_ALIVE;
use std::sync::Arc;

/// Each team's model: the classic factions' first.
pub fn model_of(team: i32) -> Option<&'static str> {
    match team {
        CS_TEAM_T => Some("models/player/custom_player/legacy/tm_phoenix.mdl"),
        CS_TEAM_CT => Some("models/player/custom_player/legacy/ctm_sas.mdl"),
        _ => None,
    }
}

/// The set of animations of a kind of weapon: `rifle_aim`, `rifle_fire`…
fn prefix_of(category: Category) -> &'static str {
    match category {
        Category::Smg => "smg",
        Category::Rifle => "rifle",
        Category::Sniper => "sniper",
        Category::Shotgun => "shotgun",
        Category::MachineGun => "heavy",
        Category::Knife => "knife",
        Category::Grenade => "grenade",
        Category::C4 => "c4",
        _ => "pistol",
    }
}

/// Units a second: from the first the walk is whole and the run begins, at the second the run is whole.
const WALK_SPEED: f64 = 130.0;
const RUN_SPEED: f64 = 250.0;
/// Seconds that a body lies, and fades.
const CORPSE_TIME: f64 = 10.0;
const CORPSE_FADE: f64 = 1.0;
const MAX_CORPSES: usize = 2;
const AIM_SLOT: usize = 0;
const ACTION_SLOT: usize = 1;
const WEAPON_TAG: u32 = 1;

/// a - b in degrees, from -180 to 180.
fn angle_diff(a: f64, b: f64) -> f64 {
    ((a - b) % 360.0 + 540.0) % 360.0 - 180.0
}

#[derive(Clone, Copy, Default)]
struct Blend {
    crouch: f64,
    walk: f64,
    run: f64,
}

pub struct CsPlayer {
    items: Option<Arc<WeaponTable>>,
    inst: Option<ModelInstance>,
    model: &'static str,
    weapon_model: String,
    probe: LightProbe,
    crouch: f64,
    walk: f64,
    run: f64,
    /// How far the step is, by the way gone.
    move_cycle: f64,
    last_event: Option<i32>,
    aim: String,
    dead: bool,
    corpses: Vec<Corpse>,
    /// The kill and the bullet's push, until there is a body for them.
    headshot: bool,
    push: Option<Push>,
    velocity: Vec3,
    origin: Vec3,
    yaw: f64,
}

impl CsPlayer {
    pub fn new(items: Option<Arc<WeaponTable>>) -> Self {
        Self {
            items,
            inst: None,
            model: "",
            weapon_model: String::new(),
            probe: LightProbe::default(),
            crouch: 0.0,
            walk: 0.0,
            run: 0.0,
            move_cycle: 0.0,
            last_event: None,
            aim: String::new(),
            dead: false,
            corpses: Vec::new(),
            headshot: false,
            push: None,
            velocity: Vec3::default(),
            origin: Vec3::default(),
            yaw: 0.0,
        }
    }

    /// Whether the model is there, and moves.
    fn ensure(&mut self, model: &'static str, ctx: &mut Context) -> bool {
        if model != self.model || self.inst.is_none() {
            let Peek::Ready(asset) = ctx.models.peek(model) else { return false };
            self.corpses.clear();
            self.weapon_model.clear();
            self.inst = Some(ModelInstance::new(asset, true));
            self.model = model;
            self.aim.clear();
        }
        self.inst.as_ref().is_some_and(|inst| inst.animator.is_some())
    }

    /// The body becomes a corpse. The weapon has fallen by itself.
    fn die(&mut self) {
        let inst = self.inst.take();
        self.weapon_model.clear();
        self.model = "";
        self.aim.clear();
        let (headshot, push) = (std::mem::take(&mut self.headshot), self.push.take());
        let Some(mut inst) = inst.filter(|inst| inst.visible) else { return };
        inst.detach(WEAPON_TAG);
        if let Some(a) = &mut inst.animator {
            a.clear_gestures(true);
        }
        let how = CorpseOptions {
            origin: self.origin,
            yaw: self.yaw,
            velocity: self.velocity,
            lifetime: CORPSE_TIME,
            fade: CORPSE_FADE,
        };
        let mut corpse = Corpse::new(inst, how);
        pose_for(&mut corpse, self.crouch > 0.5, headshot, push.as_ref().map(|push| push.force), self.yaw);
        if let Some(push) = push {
            corpse.set_push(push);
        }
        self.corpses.push(corpse);
        if self.corpses.len() > MAX_CORPSES {
            self.corpses.remove(0);
        }
    }

    /// The weapon's world model in the hand.
    fn hold(&mut self, model: &str, ctx: &mut Context) {
        let Some(inst) = &mut self.inst else { return };
        if model != self.weapon_model {
            let asset = match if model.is_empty() { Peek::Absent } else { ctx.models.peek(model) } {
                Peek::Ready(asset) => Some(asset),
                Peek::Absent if model.is_empty() => None,
                _ => {
                    if let Some(weapon) = inst.child_mut(WEAPON_TAG) {
                        weapon.visible = false;
                    }
                    return;
                }
            };
            inst.detach(WEAPON_TAG);
            model.clone_into(&mut self.weapon_model);
            if let Some(asset) = asset {
                let mut weapon = ModelInstance::new(asset, false);
                (weapon.shares_look, weapon.tag) = (true, WEAPON_TAG);
                inst.attach(weapon);
            }
        }
        if let Some(weapon) = inst.child_mut(WEAPON_TAG) {
            weapon.visible = !model.is_empty();
        }
    }

    fn animate(&mut self, s: &EntityState, info: Option<&WeaponInfo>, dt: f64) {
        let Some(a) = self.inst.as_mut().and_then(|inst| inst.animator.as_mut()) else { return };
        let set = a.set().clone();
        let prefix = info.map_or("pistol", |info| prefix_of(info.category));
        let k = (dt * 10.0).min(1.0);
        let (vx, vy) = (self.velocity.x, self.velocity.y);
        let speed = vx.hypot(vy);
        self.crouch += (f64::from(u8::from(s.flag("ducked"))) - self.crouch) * k;
        self.walk += ((speed / WALK_SPEED).min(1.0) - self.walk) * k;
        self.run += (((speed - WALK_SPEED) / (RUN_SPEED - WALK_SPEED)).clamp(0.0, 1.0) - self.run) * k;
        let (crouch, walk, run) = (self.crouch, self.walk, self.run);
        let own = matches!(prefix, "knife" | "grenade" | "c4").then(|| set.seq(&["move_", prefix].concat())).flatten();
        let step = own.or_else(|| set.seq("move"));
        let is_main = |a: &Animator| a.main.as_ref().zip(step).is_some_and(|(main, step)| Arc::ptr_eq(&main.seq, step));
        if !is_main(a) {
            a.set_sequence(step, SequenceOptions::default());
        }
        let towards = if speed > 1.0 { angle_diff(vy.atan2(vx).to_degrees(), self.yaw) } else { 0.0 };
        a.set_pose_param("move_yaw", towards);
        let blend = Blend { crouch, walk: (1.0 - crouch) * walk * (1.0 - run), run: (1.0 - crouch) * run };
        a.set_pose_param("move_blend_crouch", blend.crouch);
        a.set_pose_param("move_blend_walk", blend.walk);
        a.set_pose_param("move_blend_run", blend.run);
        // The blend does not loop by itself: its layers take its cycle, which goes by the way gone, so that the feet
        // keep to the ground.
        if let Some(step) = step
            && is_main(a)
        {
            self.move_cycle = (self.move_cycle + dt * cycle_rate(a, step, speed, blend)) % 1.0;
            if let Some(main) = &mut a.main {
                (main.rate, main.cycle) = (0.0, self.move_cycle);
            }
        }
        let moving = (walk + run).min(1.0);
        for (name, value) in [
            ("speed", speed),
            ("stand", 1.0 - crouch),
            ("body_yaw", 0.0),
            ("body_pitch", -s.num("eyePitch")),
            ("aim_blend_stand_idle", (1.0 - crouch) * (1.0 - moving)),
            ("aim_blend_stand_walk", (1.0 - crouch) * walk * (1.0 - run)),
            ("aim_blend_stand_run", (1.0 - crouch) * run),
            ("aim_blend_crouch_idle", crouch * (1.0 - moving)),
            ("aim_blend_crouch_walk", crouch * moving),
        ] {
            a.set_pose_param(name, value);
        }
        let aim = [prefix, "_aim"].concat();
        if aim != self.aim {
            a.restart_gesture(AIM_SLOT, set.seq(&aim), &aim, false, 1.0);
            self.aim = aim;
        }
        // What the player began to do.
        let event = s.num("animEventSeq") as i32;
        let before = self.last_event.replace(event);
        if before.is_none_or(|before| before == event) {
            return;
        }
        let names = event_names(s.num("animEvent") as i32, prefix, crouch > 0.5, speed > 1.0);
        if let Some(seq) = names.iter().find_map(|name| set.seq(name)) {
            a.restart_gesture(ACTION_SLOT, Some(seq), "", true, 1.0);
        }
    }

    fn drawn(&self) -> Option<&ModelInstance> {
        self.inst.as_ref().filter(|inst| inst.visible)
    }
}

/// The sequences that show an event, the likeliest first.
fn event_names(event: i32, prefix: &str, crouched: bool, moves: bool) -> Vec<String> {
    let (crouch, moving) = (if crouched { "_crouch" } else { "" }, if moves { "_moving" } else { "" });
    let name = |parts: &[&str]| parts.concat();
    match event {
        PLAYERANIMEVENT_ATTACK_PRIMARY => {
            let mut all =
                vec![name(&[prefix, "_fire", crouch]), name(&[prefix, "_fire"]), name(&[prefix, "_fire", moving])];
            if prefix == "knife" {
                all.insert(0, name(&["knife_fire_frontswing_a", moving]));
            }
            all
        }
        PLAYERANIMEVENT_ATTACK_SECONDARY => vec![
            name(&[prefix, "_fire_alt", crouch]),
            name(&[prefix, "_fire_alt"]),
            name(&["knife_fire_front", moving]),
        ],
        PLAYERANIMEVENT_RELOAD => {
            let mut all = vec![
                name(&[prefix, "_reload", crouch, moving]),
                name(&[prefix, "_reload", crouch]),
                name(&[prefix, "_reload"]),
            ];
            if prefix == "shotgun" {
                all.insert(0, name(&["shotgun_reload_start", crouch]));
            }
            all
        }
        PLAYERANIMEVENT_JUMP => vec![name(&["jump", moving])],
        _ => Vec::new(),
    }
}

/// Cycles a second of the movement at a speed: the way that one cycle of each layer goes, by the layers' weights.
fn cycle_rate(a: &Animator, step: &SequenceDesc, speed: f64, blend: Blend) -> f64 {
    if speed < 1.0 {
        return 0.0;
    }
    let (mut way, mut total) = (0.0, 0.0);
    for layer in &step.layers {
        let weight = match layer.pose.as_deref() {
            Some("move_blend_crouch") => blend.crouch,
            Some("move_blend_walk") => blend.walk,
            Some("move_blend_run") => blend.run,
            _ => 0.0,
        };
        let Some(seq) = a.set().seq(&layer.seq).filter(|_| weight > 0.0) else { continue };
        let fps = if seq.fps == 0.0 { 30.0 } else { seq.fps };
        let one = a.ground_speed(seq) * ((seq.frames - 1.0).max(1.0) / fps);
        if one > 1.0 {
            way += one * weight;
            total += weight;
        }
    }
    if total > 0.0 && way > 0.0 { speed / (way / total) } else { 0.0 }
}

/// The death for where the shot went in, turned to where it came from.
fn pose_for(corpse: &mut Corpse, crouched: bool, headshot: bool, force: Option<Vec3>, yaw: f64) {
    let Some(a) = &mut corpse.inst.animator else { return };
    let act = ["ACT_DIE_", if crouched { "CROUCH" } else { "STAND" }, if headshot { "_HEADSHOT" } else { "" }];
    let roll = a.random.next_f64();
    let set = a.set().clone();
    let Some(seq) = set
        .select_weighted_sequence(&act.concat(), roll)
        .or_else(|| set.select_weighted_sequence("ACT_DIE_STAND", roll))
    else {
        return;
    };
    if let Some(force) = force.filter(|force| force.x.hypot(force.y) > 1e-3) {
        a.set_pose_param("death_yaw", angle_diff((-force.y).atan2(-force.x).to_degrees(), yaw));
    }
    corpse.play_death(seq);
}

impl EntityRenderable for CsPlayer {
    fn update(&mut self, s: &EntityState, ctx: &mut Context) {
        let team = s.num("team") as i32;
        self.corpses.retain_mut(|corpse| corpse.update(ctx));
        if s.num("lifeState") as i32 != LIFE_ALIVE {
            if !self.dead {
                self.die();
            }
            self.dead = true;
            return;
        }
        if std::mem::take(&mut self.dead) {
            self.last_event = Some(s.num("animEventSeq") as i32);
            // The old body goes at once, so that nobody takes it for the player.
            self.corpses.iter_mut().for_each(Corpse::fade_soon);
        }
        let visible = !(s.id == ctx.local_player && ctx.first_person);
        let ready = model_of(team).is_some_and(|model| self.ensure(model, ctx));
        if let Some(inst) = &mut self.inst {
            inst.visible = ready && visible;
        }
        if !ready || !visible {
            return;
        }
        self.origin = s.origin();
        self.yaw = s.num("eyeYaw");
        self.velocity = Vec3::new(s.num("vx"), s.num("vy"), s.num("vz"));
        let info = self.items.as_ref().and_then(|items| items.get(s.str("weaponName"))).cloned();
        self.animate(s, info.as_deref(), ctx.dt);
        self.hold(info.as_ref().map_or("", |info| &info.world_model), ctx);
        if let Some(inst) = &mut self.inst {
            inst.place(self.origin, Vec3::new(0.0, self.yaw, 0.0), 1.0);
            self.probe.update(ctx.world, ctx.time, &mut inst.look, self.origin, 40.0, false);
            inst.animate(ctx.dt);
            inst.update_matrices();
        }
    }

    /// The weapon's muzzle, else the model's own point, else where it stands.
    fn attachment(&self, name: &str) -> Option<Mat4> {
        let inst = self.drawn()?;
        let found = match name {
            "" => None,
            "muzzle" => {
                let weapon = inst.children.iter().find(|(_, child)| child.tag == WEAPON_TAG && child.visible);
                weapon.and_then(|(_, weapon)| weapon.attachment_matrix("muzzle_flash"))
            }
            name => inst.attachment_matrix(name),
        };
        Some(found.unwrap_or(inst.root))
    }

    fn draw(&self, list: &mut dyn DrawList) {
        if let Some(inst) = self.drawn() {
            inst.draw(list, false);
        }
        for corpse in &self.corpses {
            corpse.draw(list);
        }
    }

    fn dispose(&mut self, _: &mut Context) {}

    fn on_death(&mut self, death: &DeathNotice, _: &mut Context) {
        self.headshot = is_headshot(death.custom_kill);
        if self.headshot
            && let Some(corpse) = self.corpses.last_mut().filter(|corpse| corpse.age < 0.15 && corpse.animating())
        {
            pose_for(corpse, self.crouch > 0.5, true, self.push.as_ref().map(|push| push.force), self.yaw);
        }
    }

    /// The bullet's push, without the way that the player went.
    fn on_ragdoll(&mut self, ev: &EffectEvent) {
        let Some(force) = ev.force else { return };
        let push = Push { force: force - self.velocity, at: ev.start };
        match self.corpses.last_mut().filter(|corpse| corpse.age < 0.5) {
            Some(corpse) => {
                if corpse.animating() {
                    pose_for(corpse, self.crouch > 0.5, self.headshot, Some(push.force), self.yaw);
                }
                corpse.set_push(push);
            }
            None => self.push = Some(push),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_is_shown_by_the_nearest_sequence() {
        assert_eq!(event_names(PLAYERANIMEVENT_JUMP, "rifle", false, true), ["jump_moving"]);
        let reload = event_names(PLAYERANIMEVENT_RELOAD, "shotgun", true, false);
        assert_eq!(reload[..2], ["shotgun_reload_start_crouch", "shotgun_reload_crouch"]);
        assert_eq!(event_names(PLAYERANIMEVENT_ATTACK_PRIMARY, "knife", false, false)[0], "knife_fire_frontswing_a");
        assert!(event_names(99, "rifle", false, false).is_empty());
    }

    #[test]
    fn a_difference_goes_the_short_way() {
        assert_eq!((angle_diff(170.0, -170.0), angle_diff(-170.0, 170.0)), (-20.0, 20.0));
    }
}
