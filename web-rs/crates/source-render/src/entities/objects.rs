//! The entities drawn from one model (render/entities/objects.ts): props and pickups, projectiles and their trails,
//! buildings, the flag, and point particle systems.

use super::animator::{AnimSet, Seq, SequenceOptions, cycle_rate};
use super::common::{EntityState, LightProbe, model_lod, num, str_field};
use super::context::Context;
use super::draw::DrawList;
use super::math::{Mat4, position, three_to_src};
use super::model_asset::Peek;
use super::model_instance::ModelInstance;
use super::ragdoll::{Ragdoll, RagdollOptions};
use super::renderer::EntityRenderable;
use crate::particles::FxPlacement;
use source_formats::math::Vec3;

/// EF_NODRAW.
pub const EF_NODRAW: u32 = 0x20;
/// Seconds an NPC's ragdoll lies before fading, and the fade.
pub const NPC_RAGDOLL_TIME: f64 = 15.0;
pub const RAGDOLL_FADE_TIME: f64 = 1.5;
const TF_TEAM_RED: i32 = 2;
const TF_TEAM_BLUE: i32 = 3;

// TF_FLAGINFO_*.
pub const FLAG_HOME: i32 = 0;
pub const FLAG_STOLEN: i32 = 1;
pub const FLAG_DROPPED: i32 = 2;

fn team_skin(team: f64) -> i32 {
    i32::from(team as i32 == TF_TEAM_BLUE)
}
fn team_name(team: f64) -> &'static str {
    if team as i32 == TF_TEAM_BLUE { "blue" } else { "red" }
}

/// The trail a projectile model carries (CreateTrails).
pub fn projectile_trail(model: &str, team: i32, critical: bool) -> Option<String> {
    let m = model.to_lowercase();
    let t = team_name(team.into());
    Some(if m.contains("w_rocket") {
        if critical { format!("critical_rocket_{t}") } else { "rockettrail".to_owned() }
    } else if m.contains("sentry3_rockets") {
        "sentry_rocket".to_owned()
    } else if m.contains("stickybomb") {
        if critical { format!("critical_grenade_{t}") } else { format!("stickybombtrail_{t}") }
    } else if m.contains("grenade") {
        if critical { format!("critical_pipe_{t}") } else { format!("pipebombtrail_{t}") }
    } else if m.contains("syringe") {
        format!("nailtrails_medic_{t}{}", if critical { "_crit" } else { "" })
    } else {
        return None;
    })
}

/// The model's idle: ACT_IDLE, a sequence named idle, else the first.
fn default_sequence(set: &AnimSet) -> Option<&Seq> {
    let mut first = None;
    for s in &set.sequences {
        if s.hidden || s.delta {
            continue;
        }
        first.get_or_insert(s);
        if s.activity.as_deref() == Some("ACT_IDLE") || s.name.to_lowercase().starts_with("idle") {
            return Some(s);
        }
    }
    first
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelKind {
    Plain,
    Pickup,
    Projectile,
    /// "sentrygun", "dispenser", "teleporter", "sapper" or "object".
    Building(String),
    Flag,
}

/// Any entity drawn from one model.
pub struct ModelRenderable {
    pub id: i32,
    pub kind: ModelKind,
    inst: Option<ModelInstance>,
    model: String,
    probe: LightProbe,
    origin: Vec3,
    angles: Vec3,
    sequence: String,
    /// The `animStart` the playing sequence was started for.
    anim_start: f64,
    visible: bool,
    ragdoll: Option<Ragdoll>,
    ragdoll_failed: bool,
    ragdoll_age: f64,
    trail: String,
    last_fire: Option<i32>,
    last_rocket: Option<i32>,
    smoke: String,
    fx_keys: Vec<String>,
}

impl ModelRenderable {
    pub fn new(id: i32, kind: ModelKind) -> Self {
        ModelRenderable {
            id,
            kind,
            inst: None,
            model: String::new(),
            probe: LightProbe::default(),
            origin: Vec3::default(),
            angles: Vec3::default(),
            sequence: String::new(),
            anim_start: 0.0,
            visible: false,
            ragdoll: None,
            ragdoll_failed: false,
            ragdoll_age: 0.0,
            trail: String::new(),
            last_fire: None,
            last_rocket: None,
            smoke: String::new(),
            fx_keys: Vec::new(),
        }
    }

    pub fn instance(&self) -> Option<&ModelInstance> {
        self.inst.as_ref()
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    fn light_height(&self) -> f64 {
        match self.kind {
            ModelKind::Projectile => 0.0,
            ModelKind::Pickup => 8.0,
            ModelKind::Building(_) => 24.0,
            _ => 16.0,
        }
    }

    fn model_of(&self, s: &EntityState) -> String {
        let model = str_field(&s.fields, "model");
        if model.is_empty() && self.kind == ModelKind::Flag {
            return "models/flag/briefcase.mdl".to_owned();
        }
        model.to_owned()
    }

    fn skin_of(&self, s: &EntityState) -> i32 {
        let skin = s.num("skin") as i32;
        match self.kind {
            ModelKind::Projectile if skin == 0 => team_skin(s.num("team")),
            ModelKind::Building(_) => team_skin(s.num("team")),
            ModelKind::Flag => match s.num("team") as i32 {
                TF_TEAM_RED => 0,
                TF_TEAM_BLUE => 1,
                _ => 2,
            },
            _ => skin,
        }
    }

    fn hide(&mut self) {
        self.visible = false;
        if let Some(i) = &mut self.inst {
            i.visible = false;
        }
    }

    /// Makes the instance of the model the state names; false when there is none to draw.
    fn ensure(&mut self, s: &EntityState, ctx: &mut Context) -> bool {
        let model = self.model_of(s);
        if !model.to_lowercase().ends_with(".mdl") {
            self.hide();
            return false;
        }
        if model != self.model || self.inst.is_none() {
            match ctx.models.peek(&model) {
                Peek::Ready(asset) => {
                    self.ragdoll = None;
                    self.ragdoll_failed = false;
                    self.inst = Some(ModelInstance::new(asset, true));
                    self.model = model;
                    self.sequence.clear();
                }
                other => {
                    if matches!(other, Peek::Absent) {
                        self.model = model;
                        self.inst = None;
                    }
                    self.hide();
                    return false;
                }
            }
        }
        true
    }

    fn is_hidden(s: &EntityState) -> bool {
        s.num("effects") as u32 & EF_NODRAW != 0
            || s.flag("hidden")
            || (s.fields.contains_key("visible") && !s.flag("visible"))
            || (s.num("renderMode") != 0.0 && s.fields.contains_key("renderAlpha") && s.num("renderAlpha") == 0.0)
    }

    fn update_ragdoll(&mut self, s: &EntityState, ctx: &mut Context, alpha: f64, scale: f64) -> bool {
        let Some(inst) = &mut self.inst else { return false };
        if self.ragdoll.is_none() {
            if self.ragdoll_failed {
                return false;
            }
            inst.place(self.origin, self.angles, scale);
            inst.update_matrices();
            // HL2's NPCs fall by its gravity.
            let opts = RagdollOptions { gravity: ctx.gravity, velocity: Vec3::default() };
            self.ragdoll = Ragdoll::new(inst, opts, &|_| None);
            let Some(r) = &mut self.ragdoll else {
                self.ragdoll_failed = true;
                return false;
            };
            self.ragdoll_age = 0.0;
            let force = Vec3 { x: s.num("ragdollFx"), y: s.num("ragdollFy"), z: s.num("ragdollFz") };
            let at = Vec3 { x: s.num("ragdollAx"), y: s.num("ragdollAy"), z: s.num("ragdollAz") };
            r.push(force, Some(at), None);
        }
        self.ragdoll_age += ctx.dt;
        let fade = if self.ragdoll_age > NPC_RAGDOLL_TIME {
            1.0 - (self.ragdoll_age - NPC_RAGDOLL_TIME) / RAGDOLL_FADE_TIME
        } else {
            1.0
        };
        if fade <= 0.0 {
            self.ragdoll = None;
            self.ragdoll_failed = true;
            self.hide();
            return true;
        }
        inst.look.alpha = (alpha * fade) as f32;
        if let Some(r) = &mut self.ragdoll {
            r.update(inst, ctx.world, ctx.dt);
            self.probe.update(ctx.world, ctx.time, &mut inst.look, r.centre(), 8.0, false);
        }
        true
    }

    /// Plays the state's `sequence` on its clock.
    fn animate(&mut self, s: &EntityState, ctx: &mut Context) {
        let Some(inst) = &mut self.inst else { return };
        let Some(a) = &mut inst.animator else { return };
        let set = a.set().clone();
        let name = s.str("sequence");
        let mut seq = None;
        if !name.is_empty() {
            seq = set.seq(name).cloned().or_else(|| {
                let roll = a.random.next_f64();
                set.select_weighted_sequence(name, roll).cloned()
            });
        }
        let Some(seq) = seq
            .or_else(|| a.main.as_ref().map(|m| m.seq.clone()))
            .or_else(|| default_sequence(&set).cloned())
        else {
            return;
        };
        a.lod = model_lod(self.origin, ctx.camera, ctx.visible);
        let timed = s.fields.contains_key("animStart");
        let start = if timed { s.num("animStart") } else { 0.0 };
        let rate = num(&s.fields, "playbackRate", 1.0);
        let mut cycle = 0.0;
        if timed {
            let c = (ctx.time - start) * cycle_rate(&seq) * rate;
            cycle = if seq.looping { c - c.floor() } else { c.clamp(0.0, 1.0) };
        }
        if seq.name != self.sequence || (timed && start != self.anim_start) {
            let opts = SequenceOptions {
                restart: true,
                fade: !self.sequence.is_empty(),
                cycle,
                rate: if timed { rate } else { 1.0 },
            };
            a.set_sequence(Some(&seq), opts);
            self.sequence = seq.name.clone();
            self.anim_start = start;
        } else if timed && a.main.is_some() {
            if let Some(m) = &mut a.main {
                m.rate = rate;
            }
            a.sync_cycle(cycle);
        }
        // Autoplay and realtime sequences follow the render clock.
        if timed {
            a.time = ctx.time - ctx.dt;
        }
        inst.animate(ctx.dt);
    }

    fn animate_building(&mut self, s: &EntityState, kind: &str, ctx: &mut Context) {
        let id = self.id;
        let angles_yaw = self.angles.y;
        let Some(inst) = &mut self.inst else { return };
        let ModelInstance { animator, look, pos, quat, .. } = inst;
        let Some(a) = animator else { return };
        let set = a.set().clone();
        let weighted = |a: &mut super::animator::Animator, act: &str| {
            let roll = a.random.next_f64();
            set.select_weighted_sequence(act, roll).cloned()
        };
        // Placement blueprints: translucent, tinted by validity.
        look.tint = [1.0; 3];
        look.alpha = 1.0;
        if s.flag("placing") {
            let ok = !s.fields.contains_key("placementOk") || s.flag("placementOk");
            look.tint = if ok { [0.7, 1.4, 0.8] } else { [1.4, 0.5, 0.5] };
            look.alpha = 0.6;
        }
        if s.flag("building") || s.flag("upgrading") {
            // The build sequence at the progress (CBaseObject sets the cycle).
            let upgrading = s.flag("upgrading");
            let seq = set
                .seq("upgrade")
                .filter(|_| upgrading)
                .cloned()
                .or_else(|| weighted(a, "ACT_OBJ_ASSEMBLING"))
                .or_else(|| set.seq("build").or_else(|| set.seq("upgrade")).cloned());
            if let Some(seq) = seq {
                a.set_sequence(Some(&seq), SequenceOptions { fade: false, ..Default::default() });
                let progress = s.num(if upgrading { "upgradeProgress" } else { "buildProgress" });
                if let Some(m) = &mut a.main {
                    m.cycle = progress.clamp(0.0, 1.0);
                }
            }
            a.advance(0.0);
            a.time = ctx.time;
            a.evaluate(pos, quat);
            return;
        }
        let running = weighted(a, "ACT_OBJ_RUNNING")
            .or_else(|| set.seq("idle").cloned())
            .or_else(|| weighted(a, "ACT_OBJ_PLACING"));
        if let Some(running) = running
            && a.main.as_ref().is_none_or(|m| m.seq.name != running.name)
        {
            a.set_sequence(Some(&running), SequenceOptions { fade: false, ..Default::default() });
        }
        if kind == "sentrygun" {
            a.set_pose_param("aim_yaw", s.num("aimYaw"));
            a.set_pose_param("aim_pitch", s.num("aimPitch"));
            let fire = s.num("fireSeq") as i32;
            if self.last_fire.is_some_and(|l| l >= 0 && l != fire) {
                let seq = weighted(a, "ACT_RANGE_ATTACK1");
                a.restart_gesture(0, seq.as_ref(), "ACT_RANGE_ATTACK1", true, 1.0);
                let level = num(&s.fields, "level", 1.0);
                let (system, at) = match (level <= 1.0, s.num("muzzle") != 0.0) {
                    (true, _) => ("muzzle_sentry", "muzzle"),
                    (false, true) => ("muzzle_sentry2", "muzzle_r"),
                    (false, false) => ("muzzle_sentry2", "muzzle_l"),
                };
                let place =
                    FxPlacement { entity: Some(id), attachment: Some(at.to_owned()), ..Default::default() };
                ctx.fx.one_shot(system, place);
            }
            self.last_fire = Some(fire);
            let rocket = s.num("rocketSeq") as i32;
            if self.last_rocket.is_some_and(|l| l >= 0 && l != rocket) {
                let seq = weighted(a, "ACT_RANGE_ATTACK2");
                a.restart_gesture(1, seq.as_ref(), "ACT_RANGE_ATTACK2", true, 1.0);
                let place =
                    FxPlacement { entity: Some(id), attachment: Some("rocket".to_owned()), ..Default::default() };
                ctx.fx.one_shot("rocketbackblast", place);
            }
            self.last_rocket = Some(rocket);
        }
        if kind == "teleporter" {
            // The arms spin while charged.
            a.playback_rate = if num(&s.fields, "matchId", -1.0) >= 0.0 { 0.5 + s.num("charge") } else { 0.0 };
            a.set_pose_param("direction", s.num("yaw") - angles_yaw);
        }
        inst.animate(ctx.dt);
    }

    fn update_model(&mut self, s: &EntityState, ctx: &mut Context) {
        if !self.ensure(s, ctx) {
            return;
        }
        if Self::is_hidden(s) {
            self.hide();
            return;
        }
        self.visible = true;
        self.origin = s.origin();
        self.angles = s.angles();
        let skin = self.skin_of(s);
        let alpha = if s.num("renderMode") != 0.0 && s.fields.contains_key("renderAlpha") {
            s.num("renderAlpha") / 255.0
        } else {
            1.0
        };
        let scale = Some(s.num("modelScale")).filter(|v| *v != 0.0).unwrap_or(1.0);
        let Some(inst) = &mut self.inst else { return };
        inst.visible = true;
        inst.set_skin(skin);
        inst.set_body(s.num("body") as u32);
        inst.look.alpha = alpha as f32;
        if s.flag("ragdoll") && self.update_ragdoll(s, ctx, alpha, scale) {
            return;
        }
        let Some(inst) = &mut self.inst else { return };
        inst.place(self.origin, self.angles, scale);
        match self.kind.clone() {
            ModelKind::Building(kind) => self.animate_building(s, &kind, ctx),
            _ => self.animate(s, ctx),
        }
        let height = self.light_height();
        let Some(inst) = &mut self.inst else { return };
        self.probe.update(ctx.world, ctx.time, &mut inst.look, self.origin, height, false);
        inst.update_matrices();
    }

    fn update_projectile(&mut self, s: &EntityState, ctx: &mut Context) {
        let trail = projectile_trail(&self.model_of(s), s.num("team") as i32, s.num("critical") > 0.0);
        if let Some(trail) = trail
            && self.visible
            && self.trail != trail
        {
            let place = FxPlacement {
                entity: Some(self.id),
                attachment: Some("trail".to_owned()),
                ..Default::default()
            };
            ctx.fx.loop_(&format!("trail:{}", self.id), &trail, place);
            self.trail = trail;
        }
    }

    fn update_building_effects(&mut self, s: &EntityState, kind: &str, ctx: &mut Context) {
        let built = self.visible && !s.flag("building") && !s.flag("placing") && !s.flag("carried");
        // Damage smoke by health (UpdateDamageEffects).
        let frac = s.num("health") / s.num("maxHealth").max(1.0);
        let stage = if !built || frac >= 0.66 {
            0
        } else if frac >= 0.5 {
            1
        } else if frac >= 0.33 {
            2
        } else if frac >= 0.2 {
            3
        } else {
            4
        };
        let prefix = match kind {
            "sentrygun" => "sentrydamage_",
            "dispenser" => "dispenserdamage_",
            _ => "",
        };
        let smoke = if stage != 0 && !prefix.is_empty() { format!("{prefix}{stage}") } else { String::new() };
        let place = |attachment: &str| FxPlacement {
            entity: Some(self.id),
            attachment: Some(attachment.to_owned()),
            pos: Some(self.origin),
            ..Default::default()
        };
        if smoke != self.smoke {
            let key = format!("smoke:{}", self.id);
            ctx.fx.stop(&key);
            if !smoke.is_empty() {
                ctx.fx.loop_(&key, &smoke, place("sentrydamage"));
            }
            self.smoke = smoke;
        }
        // Teleporter: the team glow while linked, the sparkle when charged.
        if kind == "teleporter" {
            let team = team_name(s.num("team"));
            let mut want: Vec<(String, String)> = Vec::new();
            if built && num(&s.fields, "matchId", -1.0) >= 0.0 {
                let exit = self.model.contains("exit") || s.num("objectMode") == 1.0;
                let end = if exit { "exit" } else { "entrance" };
                want.push((format!("tele:{}", self.id), format!("teleporter_{team}_{end}")));
                if s.num("charge") >= 1.0 {
                    want.push((format!("tele2:{}", self.id), format!("teleporter_{team}_charged")));
                }
                if num(&s.fields, "level", 1.0) > 1.0 {
                    want.push((format!("tele3:{}", self.id), format!("teleporter_arms_circle_{team}")));
                }
            }
            for k in self.fx_keys.iter().filter(|k| !want.iter().any(|w| &w.0 == *k)) {
                ctx.fx.stop(k);
            }
            for (key, system) in &want {
                ctx.fx.loop_(key, system, place("centre_attach"));
            }
            self.fx_keys = want.into_iter().map(|w| w.0).collect();
        }
    }

    /// Carried: on the carrier's `flag` attachment; hidden from the carrier in first person.
    fn update_flag(&mut self, s: &EntityState, ctx: &mut Context) {
        let status = s.num("status") as i32;
        let carrier = num(&s.fields, "carrier", -1.0) as i32;
        if s.flag("disabled") {
            self.hide();
            return;
        }
        if status == FLAG_STOLEN && carrier > 0 {
            if !self.ensure(s, ctx) {
                return;
            }
            let at = (ctx.attachment)(carrier, "flag");
            let Some(at) = at.filter(|_| !(ctx.first_person && carrier == ctx.local_player)) else {
                self.hide();
                return;
            };
            self.visible = true;
            self.origin = three_to_src(position(&at));
            let skin = self.skin_of(s);
            if let Some(inst) = &mut self.inst {
                inst.visible = true;
                inst.set_skin(skin);
                inst.root = at;
                self.probe.update(ctx.world, ctx.time, &mut inst.look, self.origin, 0.0, false);
                inst.animate(ctx.dt);
                inst.update_matrices();
            }
        } else {
            self.update_model(s, ctx);
        }
        let want = if status == FLAG_STOLEN && self.visible {
            match s.str("trailEffect") {
                "" => format!("player_intel_trail_{}", team_name(s.num("team"))),
                name => name.to_owned(),
            }
        } else {
            String::new()
        };
        if want != self.trail {
            let key = format!("flag:{}", self.id);
            ctx.fx.stop(&key);
            if !want.is_empty() {
                ctx.fx.loop_(&key, &want, FxPlacement { entity: Some(self.id), ..Default::default() });
            }
            self.trail = want;
        }
    }
}

impl EntityRenderable for ModelRenderable {
    fn update(&mut self, s: &EntityState, ctx: &mut Context) {
        match self.kind.clone() {
            ModelKind::Flag => self.update_flag(s, ctx),
            ModelKind::Projectile => {
                self.update_model(s, ctx);
                self.update_projectile(s, ctx);
            }
            ModelKind::Building(kind) => {
                self.update_model(s, ctx);
                self.update_building_effects(s, &kind, ctx);
            }
            _ => self.update_model(s, ctx),
        }
    }

    fn attachment(&self, name: &str) -> Option<Mat4> {
        let inst = self.inst.as_ref().filter(|_| self.visible)?;
        Some(Some(name).filter(|n| !n.is_empty()).and_then(|n| inst.attachment_matrix(n)).unwrap_or(inst.root))
    }

    fn draw(&self, list: &mut dyn DrawList) {
        if let Some(inst) = self.inst.as_ref().filter(|_| self.visible) {
            inst.draw(list, false);
        }
    }

    fn dispose(&mut self, ctx: &mut Context) {
        // Trails stop emitting and fade out on their own.
        for k in self.fx_keys.drain(..) {
            ctx.fx.stop(&k);
        }
        for prefix in ["trail", "smoke", "flag"] {
            ctx.fx.stop(&format!("{prefix}:{}", self.id));
        }
        self.inst = None;
        self.ragdoll = None;
    }
}

/// info_particle_system.
pub struct FxEntityRenderable {
    pub id: i32,
    playing: String,
}

impl FxEntityRenderable {
    pub fn new(id: i32) -> Self {
        FxEntityRenderable { id, playing: String::new() }
    }
}

impl EntityRenderable for FxEntityRenderable {
    fn update(&mut self, s: &EntityState, ctx: &mut Context) {
        let name = s.str("name");
        let on = s.str("kind") == "info_particle_system" && s.flag("active");
        let want = if on { name } else { "" };
        if want == self.playing {
            return;
        }
        let key = format!("fx:{}", self.id);
        ctx.fx.stop(&key);
        if !want.is_empty() {
            ctx.fx.loop_(&key, want, FxPlacement { pos: Some(s.origin()), ..Default::default() });
        }
        self.playing = want.to_owned();
    }

    fn attachment(&self, _name: &str) -> Option<Mat4> {
        None
    }

    fn draw(&self, _list: &mut dyn DrawList) {}

    fn dispose(&mut self, ctx: &mut Context) {
        ctx.fx.stop(&format!("fx:{}", self.id));
    }
}
