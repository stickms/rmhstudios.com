//! TF2 players in third person (render/entities/player-renderer.ts): the class body animated from the networked
//! record, the held weapon bone-merged, team and über skins, the cloak, disguises, cosmetics, crit glow, burning, and
//! death (gibs on an explosive death, else the kill's death animation and then a ragdoll).

use super::animator::AnimSet;
use super::common::{EntityState, LightProbe, model_lod, num, team_glow};
use super::context::{Context, FxCommand};
use super::corpse::{Corpse, CorpseOptions, Push};
use super::draw::DrawList;
use super::game::{HeldItem, WeaponLook};
use super::loadout_models::{ItemInstance, PlayerOutfit, WEAPON_ATTACHMENT};
use super::math::Mat4;
use super::model_asset::{ModelAsset, Peek};
use super::model_instance::ModelInstance;
use super::player_anim_state::{PlayerAnimInput, TfPlayerAnimState, angle_normalize};
use super::renderer::EntityRenderable;
use super::viewmodel::{set_sheen, turn_barrel};
use crate::particles::FxPlacement;
use source_formats::math::{Vec3, js};
use source_sim::events::EffectEvent;
use std::sync::Arc;

/// Seconds a body lies, then fades over `CORPSE_FADE` (sooner when the player respawns).
pub const CORPSE_TIME: f64 = 10.0;
pub const CORPSE_FADE: f64 = 1.0;
/// Cloak fade in and out (tf_spy_invis_time, tf_spy_invis_unstealth_time).
pub const CLOAK_IN_TIME: f64 = 1.0;
pub const CLOAK_OUT_TIME: f64 = 2.0;

const WEAPON_ROLE_FALLBACK: [&str; 3] = ["PRIMARY", "SECONDARY", "MELEE"];
/// Max barrel spin (rad/s) and its approach.
const MINIGUN_SPIN: f64 = 20.0;
const MINIGUN_ACCEL: f64 = 0.1 * 60.0;
/// Bodies kept per player.
const MAX_CORPSES: usize = 2;
const WEAPON_TAG: u32 = 1;

const EF_NODRAW: u32 = 0x20;
const FL_INWATER: u32 = 1 << 9;
const LIFE_ALIVE: i32 = 0;
const TF_TEAM_RED: i32 = 2;
const TF_TEAM_BLUE: i32 = 3;
const TF_CLASS_DEMOMAN: i32 = 4;
const DMG_BURN: u32 = 1 << 3;
const TF_DEATH_FEIGN_DEATH: u32 = 0x20;
pub const TF_DMG_CUSTOM_HEADSHOT: i32 = 1;
pub const TF_DMG_CUSTOM_BACKSTAB: i32 = 2;
pub const TF_DMG_CUSTOM_BURNING: i32 = 3;
pub const TF_DMG_CUSTOM_BURNING_FLARE: i32 = 8;
pub const TF_DMG_CUSTOM_BURNING_ARROW: i32 = 17;
pub const TF_DMG_CUSTOM_DECAPITATION: i32 = 20;
pub const TF_DMG_CUSTOM_HEADSHOT_DECAPITATION: i32 = 51;

// ETFCond.
const COND_AIMING: u32 = 0;
const COND_DISGUISED: u32 = 3;
const COND_STEALTHED: u32 = 4;
const COND_INVULNERABLE: u32 = 5;
const COND_INVULNERABLE_WEARINGOFF: u32 = 8;
const COND_STEALTHED_BLINK: u32 = 9;
const COND_CRITBOOSTED: u32 = 11;
const COND_BURNING: u32 = 22;
const COND_CRITBOOSTED_FIRST_BLOOD: u32 = 37;
const COND_CRITBOOSTED_ON_KILL: u32 = 40;

/// What a kill notice says that a body needs.
#[derive(Clone, Copy, Debug, Default)]
pub struct DeathNotice {
    pub victim: i32,
    pub attacker: i32,
    pub victim_class: i32,
    pub custom_kill: i32,
    pub damage_type: u32,
    pub death_flags: u32,
    pub gib: bool,
    pub crit: bool,
    pub burning: bool,
}

/// Base activity fallbacks when a model lacks the translated one and the base.
fn act_fallback(base: &str) -> Option<&'static str> {
    Some(match base {
        "ACT_MP_DEPLOYED" => "ACT_MP_RUN",
        "ACT_MP_DEPLOYED_IDLE" | "ACT_MP_SWIM" | "ACT_MP_AIRWALK" | "ACT_MP_CROUCH_IDLE" | "ACT_MP_RUN" => {
            "ACT_MP_STAND_IDLE"
        }
        "ACT_MP_CROUCH_DEPLOYED" | "ACT_MP_DOUBLEJUMP_CROUCH" => "ACT_MP_CROUCHWALK",
        "ACT_MP_CROUCH_DEPLOYED_IDLE" | "ACT_MP_CROUCHWALK" => "ACT_MP_CROUCH_IDLE",
        "ACT_MP_SWIM_DEPLOYED" => "ACT_MP_SWIM",
        "ACT_MP_JUMP_START" | "ACT_MP_JUMP_FLOAT" | "ACT_MP_JUMP" | "ACT_MP_FALLING_STOMP" => "ACT_MP_AIRWALK",
        _ => return None,
    })
}

/// A class model's short name (`models/player/scout.mdl` to `scout`).
pub fn class_short_name(model: &str) -> &str {
    model
        .split_once("models/player/")
        .and_then(|(_, rest)| rest.strip_suffix(".mdl"))
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or("scout")
}

/// The class's death animation for a kill (GetSequenceForDeath), or `None` for a ragdoll at once. Only on the ground.
pub fn tf2_death_sequence(death: &DeathNotice, on_ground: bool) -> Option<&'static str> {
    if !on_ground {
        return None;
    }
    match death.custom_kill {
        TF_DMG_CUSTOM_HEADSHOT | TF_DMG_CUSTOM_HEADSHOT_DECAPITATION | TF_DMG_CUSTOM_DECAPITATION => {
            Some("primary_death_headshot")
        }
        TF_DMG_CUSTOM_BACKSTAB => Some("primary_death_backstab"),
        TF_DMG_CUSTOM_BURNING | TF_DMG_CUSTOM_BURNING_FLARE | TF_DMG_CUSTOM_BURNING_ARROW => {
            Some("primary_death_burning")
        }
        _ => (death.damage_type & DMG_BURN != 0).then_some("primary_death_burning"),
    }
}

/// What the viewer sees of a player.
struct Appearance {
    cls: i32,
    team: i32,
    weapon: Option<WeaponLook>,
    held: Option<HeldItem>,
    /// The replicated items, unless a disguise wears the stock look.
    items: Option<String>,
    tint: bool,
}

struct CorpseEntry {
    corpse: Corpse,
    /// Its death was chosen from the kill notice.
    decided: bool,
    /// Death animations play only on the ground.
    on_ground: bool,
}

#[derive(Default)]
pub struct PlayerRenderable {
    pub id: i32,
    inst: Option<ModelInstance>,
    weapon_model: String,
    item: Option<ItemInstance>,
    outfit: PlayerOutfit,
    model: String,
    class_name: String,
    anim: TfPlayerAnimState,
    probe: LightProbe,
    last_event_seq: Option<i32>,
    last_life: Option<i32>,
    invis: f64,
    barrel_angle: f64,
    barrel_speed: f64,
    corpses: Vec<CorpseEntry>,
    pending_death: Option<DeathNotice>,
    pending_push: Option<Push>,
    velocity: Vec3,
    on_ground: bool,
    origin: Vec3,
    yaw: f64,
    visible: bool,
    burn_key: String,
    weapon_fx: String,
    eye_fx: Vec<String>,
    eye_system: String,
    /// Footsteps since the last take, by side.
    pub footsteps: Vec<String>,
}

fn appearance(s: &EntityState, ctx: &Context) -> Appearance {
    let real = s.num("cls") as i32;
    let team = s.num("team") as i32;
    let disguised = s.in_cond(COND_DISGUISED) && s.num("disguiseClass") > 0.0;
    if disguised && ctx.local_team != team {
        let cls = s.num("disguiseClass") as i32;
        let dteam = Some(s.num("disguiseTeam") as i32).filter(|&t| t != 0).unwrap_or(team);
        // The disguise holds the target's weapon of the slot the spy has out (GetDisguiseWeapon).
        let slot = (s.num("activeSlot") as i32).clamp(0, 2) as usize;
        let weapon = ctx
            .data
            .class_weapon(cls, slot)
            .or_else(|| ctx.data.class_weapon(cls, 0))
            .and_then(|d| ctx.data.weapon_look(d, cls));
        return Appearance { cls, team: dteam, weapon, held: None, items: None, tint: false };
    }
    let def = num(&s.fields, "activeWeapon", -1.0) as i32;
    let items = s.str("items").to_owned();
    let streak = (ctx.kill_streak)(s.id);
    Appearance {
        cls: real,
        team,
        weapon: ctx.data.weapon_look(def, real),
        held: ctx.data.held_item(&items, def, real, team, streak),
        items: Some(items),
        tint: disguised,
    }
}

impl PlayerRenderable {
    pub fn new(id: i32) -> Self {
        PlayerRenderable { id, on_ground: true, ..Default::default() }
    }

    fn replace_body(&mut self, asset: Arc<ModelAsset>) {
        self.outfit.forget();
        self.item = None;
        self.weapon_model.clear();
        let mut inst = ModelInstance::new(asset, true);
        if let Some(a) = &mut inst.animator {
            a.collect_events = true;
        }
        self.inst = Some(inst);
        self.last_event_seq = None;
    }

    /// The held weapon: a loadout model when there is one, else the stock c_model.
    fn update_weapon(&mut self, look: &Appearance, ctx: &mut Context) {
        let Some(inst) = &mut self.inst else { return };
        let part = look.held.as_ref().and_then(|h| h.part.as_deref()).and_then(|n| ctx.loadout.ready(n));
        let paint = look.held.as_ref().and_then(|h| h.paint);
        let festive = look.held.as_ref().is_some_and(|h| h.festive);
        if let Some(part) = part {
            let key = format!("loadout:{}", part.name);
            if key != self.weapon_model {
                inst.detach(WEAPON_TAG);
                self.item = ItemInstance::attach_to(part, inst, WEAPON_TAG);
                self.weapon_model = key;
            }
            if let Some(item) = &self.item
                && let Some(child) = inst.child_mut(WEAPON_TAG)
            {
                item.dress(child, paint, festive, look.team);
            }
        } else {
            let model = look.weapon.as_ref().and_then(|w| w.world_model.clone()).unwrap_or_default();
            let key = if model.is_empty() { String::new() } else { format!("game:{model}") };
            if key != self.weapon_model {
                let asset = match model.as_str() {
                    "" => None,
                    m => match ctx.models.peek(m) {
                        Peek::Loading => return, // keep the old one
                        Peek::Absent => None,
                        Peek::Ready(a) => Some(a),
                    },
                };
                inst.detach(WEAPON_TAG);
                self.item = None;
                self.weapon_model = key;
                if let Some(asset) = asset {
                    let mut weapon = ModelInstance::new(asset, false);
                    weapon.shares_look = true;
                    weapon.tag = WEAPON_TAG;
                    inst.attach(weapon);
                }
            }
            if let Some(w) = inst.child_mut(WEAPON_TAG) {
                w.set_skin(i32::from(look.team == TF_TEAM_BLUE));
            }
        }
        if let Some(w) = inst.child_mut(WEAPON_TAG) {
            set_sheen(w, look.held.as_ref().and_then(|h| h.sheen), ctx.time);
        }
    }

    /// The weapon's unusual effect and, on a streak, the killstreaker at the eyes.
    fn update_item_effects(&mut self, held: Option<&HeldItem>, cls: i32, ctx: &mut Context) {
        let Some(inst) = &self.inst else { return };
        let system = held.and_then(|h| h.unusual.clone());
        let on_weapon =
            inst.children.iter().any(|(_, c)| c.tag == WEAPON_TAG && c.asset.attachments.contains_key("unusual_0"));
        let key = system.as_ref().filter(|_| on_weapon).map_or(String::new(), |s| format!("wfx:{}:{s}", self.id));
        if key != self.weapon_fx {
            if !self.weapon_fx.is_empty() {
                ctx.fx.stop(&self.weapon_fx);
            }
            self.weapon_fx = key.clone();
        }
        if let Some(system) = system.filter(|_| !key.is_empty()) {
            let place = FxPlacement {
                entity: Some(self.id),
                schema_prefix: Some(WEAPON_ATTACHMENT.to_owned()),
                ..Default::default()
            };
            ctx.fx.loop_(&key, &system, place);
        }
        let streaker = held.and_then(|h| h.streaker.as_ref());
        let eyes = streaker.map_or("", |s| s.0.as_str());
        if eyes != self.eye_system {
            for k in self.eye_fx.drain(..) {
                ctx.fx.stop(&k);
            }
            self.eye_system = eyes.to_owned();
        }
        let Some((system, c)) = streaker else { return };
        // The Demoman has one eye (the other is under his patch).
        let sides: &[&str] = if cls == TF_CLASS_DEMOMAN { &["eyeglow_r"] } else { &["eyeglow_r", "eyeglow_l"] };
        self.eye_fx.clear();
        for side in sides {
            if !inst.asset.attachments.contains_key(*side) {
                continue;
            }
            let key = format!("ks:{}:{side}", self.id);
            let colour = Vec3 { x: c[0].into(), y: c[1].into(), z: c[2].into() };
            let place = FxPlacement {
                entity: Some(self.id),
                attachment: Some((*side).to_owned()),
                cps: vec![(9, colour)],
                ..Default::default()
            };
            ctx.fx.loop_(&key, system, place);
            self.eye_fx.push(key);
        }
    }

    fn stop_item_effects(&mut self, ctx: &mut Context) {
        if !self.weapon_fx.is_empty() {
            ctx.fx.stop(&std::mem::take(&mut self.weapon_fx));
        }
        for k in self.eye_fx.drain(..) {
            ctx.fx.stop(&k);
        }
        self.eye_system.clear();
    }

    fn start_burning(&mut self, team: i32, ctx: &mut Context) {
        let key = format!("burn:{}", self.id);
        if self.burn_key == key {
            return;
        }
        self.burn_key = key;
        let system = if team == TF_TEAM_BLUE { "burningplayer_blue" } else { "burningplayer_red" };
        ctx.fx.loop_(&self.burn_key, system, FxPlacement { entity: Some(self.id), ..Default::default() });
    }

    fn stop_burning(&mut self, ctx: &mut Context) {
        if !self.burn_key.is_empty() {
            ctx.fx.stop(&std::mem::take(&mut self.burn_key));
        }
    }

    fn hide(&mut self) {
        self.visible = false;
        if let Some(i) = &mut self.inst {
            i.visible = false;
        }
    }

    fn animate(&mut self, s: &EntityState, weapon: Option<&WeaponLook>, ctx: &mut Context) {
        let Some(inst) = &mut self.inst else { return };
        let set = inst.animator.as_ref().map(|a| a.set().clone());
        let role = weapon.map_or("PRIMARY", |w| w.role.as_str());
        // playerAnimSuffix.
        let mut suffix = if role == "PRIMARY2" { "PRIMARY" } else { role };
        if let Some(set) = &set
            && !set.has_activity(&format!("ACT_MP_STAND_{suffix}"))
        {
            suffix = fallback_suffix(set);
        }
        let is_minigun = weapon.is_some_and(|w| w.is_minigun);
        let flags = s.num("flags") as u32;
        let on_ground = s.flag("onGround");
        let water_level = match s.fields.contains_key("mv_waterLevel") {
            true => s.num("mv_waterLevel") as i32,
            false if flags & FL_INWATER != 0 => {
                if on_ground {
                    1
                } else {
                    2
                }
            }
            false => 0,
        };
        let in_cond = |c: u32| s.in_cond(c);
        let has_activity = |a: &str| set.as_ref().is_some_and(|set| set.has_activity(a));
        let inp = PlayerAnimInput {
            time: ctx.time,
            dt: ctx.dt,
            vx: s.num("vx"),
            vy: s.num("vy"),
            vz: s.num("vz"),
            on_ground,
            ducked: s.flag("ducked"),
            water_level,
            eye_yaw: num(&s.fields, "eyeYaw", s.num("yaw")),
            eye_pitch: num(&s.fields, "eyePitch", s.num("pitch")),
            in_cond: &in_cond,
            suffix,
            is_minigun,
            is_sniper_rifle: weapon.is_some_and(|w| w.is_sniper_rifle),
            has_activity: &has_activity,
        };
        // Gesture events (PlayerAnimEvent_t and a change counter).
        let event_seq = num(&s.fields, "animEventSeq", -1.0) as i32;
        if self.last_event_seq.is_some_and(|last| last >= 0 && last != event_seq) {
            self.anim.do_animation_event(s.num("animEvent") as i32, &inp);
        }
        self.last_event_seq = Some(event_seq);
        let entity_yaw = num(&s.fields, "yaw", inp.eye_yaw);
        let mut render_yaw = inp.eye_yaw;
        let anim = &mut self.anim;
        if let (Some(animator), Some(set)) = (inst.animator.as_mut(), set.as_ref()) {
            let mut ground_speed = |x: f64, y: f64| {
                let Some(seq) = animator.main.as_ref().map(|m| m.seq.clone()) else { return 0.0 };
                let (px, py) = (animator.pose_param("move_x"), animator.pose_param("move_y"));
                animator.set_pose_param("move_x", x);
                animator.set_pose_param("move_y", y);
                let v = animator.ground_speed(&seq);
                animator.set_pose_param("move_x", px);
                animator.set_pose_param("move_y", py);
                v
            };
            render_yaw = anim.update(&inp, entity_yaw, &mut ground_speed);
            if let Some(act) = pick_activity(anim, &inp) {
                animator.set_activity(&act, false);
            }
            if anim.restart_main {
                animator.restart_main();
                anim.restart_main = false;
            }
            for g in std::mem::take(&mut anim.gestures) {
                if g.if_not_playing && animator.is_gesture_playing(g.slot, &g.activity) {
                    continue;
                }
                let roll = animator.random.next_f64();
                if let Some(seq) = set.select_weighted_sequence(&g.activity, roll) {
                    animator.restart_gesture(g.slot, Some(seq), &g.activity, g.auto_kill, 1.0);
                }
            }
            animator.set_pose_param("move_x", anim.move_x);
            animator.set_pose_param("move_y", anim.move_y);
            animator.set_pose_param("body_yaw", anim.body_yaw);
            animator.set_pose_param("body_pitch", anim.body_pitch);
        }
        self.yaw = render_yaw;
        inst.place(self.origin, Vec3 { x: 0.0, y: render_yaw, z: 0.0 }, 1.0);
        if let Some(a) = &mut inst.animator {
            a.lod = model_lod(self.origin, ctx.camera, ctx.visible);
        }
        inst.animate(ctx.dt);
        if let Some(a) = &mut inst.animator {
            // Footsteps.
            for (ev, _) in a.events.drain(..) {
                if ev.event == 7001.0 {
                    self.footsteps.push(ev.options.unwrap_or_default());
                }
            }
        }
        // Minigun barrel (UpdateBarrelMovement).
        let target = if is_minigun && s.in_cond(COND_AIMING) { MINIGUN_SPIN } else { 0.0 };
        self.barrel_speed = if self.barrel_speed < target {
            (self.barrel_speed + MINIGUN_ACCEL * ctx.dt).min(target)
        } else {
            (self.barrel_speed - MINIGUN_ACCEL * ctx.dt).max(target)
        };
        self.barrel_angle += self.barrel_speed * ctx.dt;
        if let Some(w) = inst.child_mut(WEAPON_TAG) {
            turn_barrel(w, self.barrel_angle);
        }
        inst.update_matrices();
    }

    fn corpse_options(&self) -> CorpseOptions {
        CorpseOptions {
            origin: self.origin,
            yaw: self.yaw,
            velocity: self.velocity,
            lifetime: CORPSE_TIME,
            fade: CORPSE_FADE,
        }
    }

    fn die(&mut self, ctx: &mut Context) {
        self.stop_burning(ctx);
        self.stop_item_effects(ctx);
        if !self.visible {
            return;
        }
        let Some(mut inst) = self.inst.take() else { return };
        // TF2 drops the weapon (the ammo pack shows it); the cosmetics stop with the body's effects.
        inst.detach(WEAPON_TAG);
        self.item = None;
        self.outfit.stop_effects(&mut ctx.fx);
        self.outfit.set_visible(&mut inst, false);
        self.outfit.forget();
        if let Some(a) = &mut inst.animator {
            // Gestures blend out under the death sequence; the body animates at full detail.
            a.clear_gestures(true);
            a.lod = 0;
            a.set_pose_param("body_yaw", 0.0);
        }
        let corpse = Corpse::new(inst, self.corpse_options());
        self.corpses.push(CorpseEntry { corpse, decided: false, on_ground: self.on_ground });
        // The live body is built again on respawn.
        self.model.clear();
        self.weapon_model.clear();
        if let Some(death) = self.pending_death.take() {
            self.apply_death(&death, ctx);
        }
        if let Some(push) = self.pending_push.take()
            && let Some(c) = self.corpses.last_mut()
        {
            c.corpse.set_push(push);
        }
        self.trim_corpses();
    }

    fn trim_corpses(&mut self) {
        while self.corpses.len() > MAX_CORPSES {
            self.corpses.remove(0);
        }
    }

    /// The death the kill calls for, on the newest body. A decapitated body loses its head.
    fn apply_death(&mut self, death: &DeathNotice, ctx: &mut Context) {
        let origin = self.origin;
        let class = self.class_name.clone();
        let Some(entry) = self.corpses.last_mut() else { return };
        entry.decided = true;
        let c = &mut entry.corpse;
        let at = c.ragdoll.as_ref().map_or(origin, |r| r.centre());
        if death.gib {
            ctx.fx.0.push(FxCommand::Gibs { class, origin: at, crit: death.crit });
            c.remove();
            return;
        }
        let seq = tf2_death_sequence(death, entry.on_ground)
            .and_then(|name| c.inst.animator.as_ref()?.set().seq(name).cloned());
        if let Some(seq) = seq {
            c.play_death(&seq);
        }
        if matches!(death.custom_kill, TF_DMG_CUSTOM_DECAPITATION | TF_DMG_CUSTOM_HEADSHOT_DECAPITATION)
            && let Some(head) = c.inst.bone("bip_head")
        {
            c.inst.hide_bone(head);
        }
        if death.burning || death.custom_kill == TF_DMG_CUSTOM_BURNING {
            ctx.fx.one_shot("burningplayer_corpse", FxPlacement { pos: Some(at), ..Default::default() });
        }
    }

    /// A Dead Ringer body: a copy of the Spy's pose that ragdolls while he stays, cloaked.
    fn feign_body(&mut self, death: &DeathNotice, ctx: &mut Context) {
        let Some(live) = self.inst.as_ref().filter(|_| self.visible) else { return };
        let mut copy = ModelInstance::new(live.asset.clone(), true);
        copy.pos.clone_from(&live.pos);
        copy.quat.clone_from(&live.quat);
        copy.set_skin(live.skin() as i32);
        copy.root = live.root;
        copy.update_matrices();
        let corpse = Corpse::new(copy, self.corpse_options());
        self.corpses.push(CorpseEntry { corpse, decided: false, on_ground: self.on_ground });
        self.apply_death(&DeathNotice { gib: false, ..*death }, ctx);
        self.trim_corpses();
    }

    pub fn instance(&self) -> Option<&ModelInstance> {
        self.inst.as_ref()
    }

    pub fn corpses(&self) -> impl Iterator<Item = &Corpse> {
        self.corpses.iter().map(|c| &c.corpse)
    }

    pub fn render_yaw(&self) -> f64 {
        angle_normalize(self.yaw)
    }
}

fn fallback_suffix(set: &AnimSet) -> &'static str {
    WEAPON_ROLE_FALLBACK.into_iter().find(|r| set.has_activity(&format!("ACT_MP_STAND_{r}"))).unwrap_or("")
}

fn pick_activity(anim: &TfPlayerAnimState, inp: &PlayerAnimInput) -> Option<String> {
    let has = inp.has_activity;
    if has(&anim.translated_main) {
        return Some(anim.translated_main.clone());
    }
    if has(&anim.main_activity) {
        return Some(anim.main_activity.clone());
    }
    let mut base = anim.main_activity.as_str();
    for _ in 0..4 {
        base = act_fallback(base)?;
        let t = anim.translate(base, inp);
        if has(&t) {
            return Some(t);
        }
    }
    None
}

impl EntityRenderable for PlayerRenderable {
    fn update(&mut self, s: &EntityState, ctx: &mut Context) {
        let life = s.num("lifeState") as i32;
        self.origin = s.origin();
        let look = appearance(s, ctx);
        let model = ctx.data.class_model(look.cls).unwrap_or_default();
        // Death: the current body goes to a corpse.
        if self.last_life == Some(LIFE_ALIVE) && life != LIFE_ALIVE {
            self.die(ctx);
        }
        if life == LIFE_ALIVE && self.last_life != Some(LIFE_ALIVE) {
            self.anim.reset(s.num("eyeYaw"));
            self.invis = if s.in_cond(COND_STEALTHED) { 1.0 } else { 0.0 };
            // Respawned: the old body goes at once, so nobody takes it for them.
            if self.last_life.is_some() {
                for c in &mut self.corpses {
                    c.corpse.fade_soon();
                }
            }
        }
        if life == LIFE_ALIVE {
            self.velocity = Vec3 { x: s.num("vx"), y: s.num("vy"), z: s.num("vz") };
            self.on_ground = s.flag("onGround");
        }
        self.last_life = Some(life);
        self.corpses.retain_mut(|c| c.corpse.update(ctx));
        let hidden = life != LIFE_ALIVE
            || (ctx.first_person && ctx.local_player == self.id)
            || s.num("effects") as u32 & EF_NODRAW != 0;
        if model.is_empty() {
            return self.hide();
        }
        if model != self.model || self.inst.is_none() {
            let Some(asset) = ctx.models.ready(&model) else { return self.hide() };
            self.replace_body(asset);
            self.class_name = class_short_name(&model).to_owned();
            self.model = model;
        }
        if hidden {
            self.hide();
            self.stop_burning(ctx);
            self.stop_item_effects(ctx);
            self.outfit.stop_effects(&mut ctx.fx);
            return;
        }
        self.visible = true;
        self.update_weapon(&look, ctx);
        let Some(inst) = &mut self.inst else { return };
        inst.visible = true;
        if let Some(items) = &look.items {
            let cosmetics = ctx.data.cosmetics(items, look.cls, look.team);
            let groups = self.outfit.update(self.id, inst, cosmetics, look.team, ctx);
            inst.set_bodygroups(groups);
        }
        // Skin: team, and 2 more while invulnerable (C_TFPlayer::GetSkin).
        let wearing_off = s.in_cond(COND_INVULNERABLE_WEARINGOFF);
        let uber = s.in_cond(COND_INVULNERABLE) || wearing_off;
        let flicker = wearing_off && (ctx.time * 10.0).floor() % 2.0 == 0.0;
        let team_skin = i32::from(look.team == TF_TEAM_BLUE);
        inst.set_skin(team_skin + if uber && !flicker { 2 } else { 0 });
        // Cloak fade (InvisibilityThink).
        let blink = s.in_cond(COND_STEALTHED_BLINK);
        let stealthed = s.in_cond(COND_STEALTHED) || blink;
        let target = if blink {
            0.4
        } else if stealthed {
            1.0
        } else {
            0.0
        };
        self.invis = if self.invis < target {
            target.min(self.invis + ctx.dt / CLOAK_IN_TIME)
        } else {
            target.max(self.invis - ctx.dt / CLOAK_OUT_TIME)
        };
        inst.look.cloak = self.invis as f32;
        inst.visible = self.invis < 0.999;
        if self.invis >= 0.5 {
            self.outfit.set_visible(inst, false);
        }
        // Disguise-kit tint for the spy's own side; crit glow.
        inst.look.tint = if look.tint { [0.8, 0.8, 0.85] } else { [1.0; 3] };
        let crit = s.in_cond(COND_CRITBOOSTED)
            || s.in_cond(COND_CRITBOOSTED_FIRST_BLOOD)
            || s.in_cond(COND_CRITBOOSTED_ON_KILL);
        inst.look.glow = if crit {
            let k = (0.6 + 0.2 * js::sin(ctx.time * 8.0)) as f32;
            team_glow(look.team).or_else(|| team_glow(TF_TEAM_RED)).unwrap_or_default().map(|c| c * k)
        } else {
            [0.0; 3]
        };
        self.probe.update(ctx.world, ctx.time, &mut inst.look, self.origin, 40.0, false);
        self.animate(s, look.weapon.as_ref(), ctx);
        let held = look.held.as_ref().filter(|_| self.invis < 0.5);
        self.update_item_effects(held, look.cls, ctx);
        if s.in_cond(COND_BURNING) {
            self.start_burning(look.team, ctx);
        } else {
            self.stop_burning(ctx);
        }
    }

    fn attachment(&self, name: &str) -> Option<Mat4> {
        let inst = self.inst.as_ref().filter(|_| self.visible)?;
        match name.strip_prefix(WEAPON_ATTACHMENT) {
            Some(rest) => inst.children.iter().find(|(_, c)| c.tag == WEAPON_TAG)?.1.attachment_matrix(rest),
            None => inst.attachment_matrix(name),
        }
    }

    fn draw(&self, list: &mut dyn DrawList) {
        if let Some(inst) = self.inst.as_ref().filter(|_| self.visible) {
            inst.draw(list, false);
        }
        for c in &self.corpses {
            c.corpse.draw(list);
        }
    }

    fn dispose(&mut self, ctx: &mut Context) {
        self.stop_burning(ctx);
        self.stop_item_effects(ctx);
        self.outfit.stop_effects(&mut ctx.fx);
        self.inst = None;
        self.corpses.clear();
    }

    fn on_death(&mut self, death: &DeathNotice, ctx: &mut Context) {
        // The Dead Ringer: a body drops while the Spy lives on.
        if death.death_flags & TF_DEATH_FEIGN_DEATH != 0 {
            self.feign_body(death, ctx);
            return;
        }
        self.pending_death = Some(*death);
        if self.corpses.last().is_some_and(|c| c.corpse.age < 0.25 && !c.decided) {
            self.apply_death(death, ctx);
        }
    }

    fn on_ragdoll(&mut self, ev: &EffectEvent) {
        let Some(force) = ev.force else { return };
        let force = Vec3 { x: force.x - self.velocity.x, y: force.y - self.velocity.y, z: force.z - self.velocity.z };
        let push = Push { force, at: ev.start };
        match self.corpses.last_mut().filter(|c| c.corpse.age < 0.5) {
            Some(c) => c.corpse.set_push(push),
            None => self.pending_push = Some(push),
        }
    }

    fn take_footsteps(&mut self) -> Vec<String> {
        std::mem::take(&mut self.footsteps)
    }
}
