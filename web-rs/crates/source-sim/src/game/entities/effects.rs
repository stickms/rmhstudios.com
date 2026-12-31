//! `sim/entities/effects.ts` but its props: what a map has to see and hear that changes nothing in the game. They take
//! the map's inputs and say to the renderer and the sound what they need, in a record or an event. Classes that only
//! the renderer or the map compiler knows are [`Inert`], so that nothing a map sends goes unknown.

use crate::Vec3;
use crate::events::{CHAN_STATIC, EffectEvent, EffectKind, Recipients, SimEvent, SoundEvent};
use crate::game::entity::*;
use crate::game::rules::GameRules;
use crate::game::text::{atof, atoi};
use crate::game::v::js;
use crate::game::world::{Factory, World};
use crate::net::snapshot::NetValue;
use std::any::Any;

// `entities/net.ts`.
const NET_AMBIENT: u32 = 198;
const NET_FX: u32 = 199;
const NET_OBSERVER_POINT: u32 = 201;
const NET_FOG: u32 = 202;

const SF_AMBIENT_SOUND_EVERYWHERE: u32 = 1;
const SF_AMBIENT_SOUND_START_SILENT: u32 = 16;
const SF_AMBIENT_SOUND_NOT_LOOPING: u32 = 32;
const SF_SPARK_START_ON: u32 = 64;
const SF_SHAKE_EVERYONE: u32 = 1;
const SF_FADE_ONLYONE: u32 = 4;

pub const FACTORIES: [(&str, Factory); 44] = [
    ("ambient_generic", || Box::<AmbientGeneric>::default()),
    ("info_particle_system", || Box::<PointEffect>::default()),
    ("env_sprite", || Box::<PointEffect>::default()),
    ("env_glow", || Box::<PointEffect>::default()),
    ("env_lightglow", || Box::<PointEffect>::default()),
    ("point_spotlight", || Box::<PointEffect>::default()),
    ("env_spark", || Box::<PointEffect>::default()),
    ("env_smokestack", || Box::<PointEffect>::default()),
    ("env_steam", || Box::<PointEffect>::default()),
    ("env_shake", || Box::<EnvShake>::default()),
    ("env_fade", || Box::<EnvFade>::default()),
    ("info_observer_point", || Box::<ObserverPoint>::default()),
    ("env_fog_controller", || Box::<FogController>::default()),
    ("info_null", || Box::<InfoNull>::default()),
    ("env_tonemap_controller", || Box::<Inert>::default()),
    ("env_soundscape", || Box::<Inert>::default()),
    ("env_soundscape_proxy", || Box::<Inert>::default()),
    ("env_soundscape_triggerable", || Box::<Inert>::default()),
    ("env_sun", || Box::<Inert>::default()),
    ("color_correction", || Box::<Inert>::default()),
    ("shadow_control", || Box::<Inert>::default()),
    ("sky_camera", || Box::<Inert>::default()),
    ("water_lod_control", || Box::<Inert>::default()),
    ("light", || Box::<Inert>::default()),
    ("light_spot", || Box::<Inert>::default()),
    ("light_environment", || Box::<Inert>::default()),
    ("light_dynamic", || Box::<Inert>::default()),
    ("keyframe_rope", || Box::<Inert>::default()),
    ("move_rope", || Box::<Inert>::default()),
    ("infodecal", || Box::<Inert>::default()),
    ("info_overlay", || Box::<Inert>::default()),
    ("point_devshot_camera", || Box::<Inert>::default()),
    ("game_intro_viewpoint", || Box::<Inert>::default()),
    ("info_intermission", || Box::<Inert>::default()),
    ("info_player_start", || Box::<Inert>::default()),
    ("info_landmark", || Box::<Inert>::default()),
    ("path_corner", || Box::<Inert>::default()),
    ("phys_constraint", || Box::<Inert>::default()),
    ("phys_ballsocket", || Box::<Inert>::default()),
    ("phys_hinge", || Box::<Inert>::default()),
    ("env_wind", || Box::<Inert>::default()),
    ("env_cubemap", || Box::<Inert>::default()),
    ("func_ladder", || Box::<Inert>::default()),
    ("env_detail_controller", || Box::<Inert>::default()),
];

macro_rules! any {
    () => {
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    };
}

fn n(v: f64) -> NetValue {
    NetValue::Num(v)
}

fn text(v: &str) -> NetValue {
    NetValue::Str(v.into())
}

// ── ambient_generic ──────────────────────────────────────────────────────

/// soundlevel_t from an ambient_generic's radius (ComputeSoundlevel): 40 dB at `radius` units.
fn soundlevel_for_radius(radius: f64, everywhere: bool) -> f64 {
    if radius.is_nan() || radius <= 0.0 || everywhere {
        return 0.0;
    }
    (40.0 + 20.0 * (radius / 36.0).log10()).trunc()
}

/// A raw wave: it has no script to give it a level.
fn is_wave(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [".wav", ".mp3", ".ogg"].iter().any(|e| name.ends_with(e))
}

/// CAmbientGeneric. Its record is for who joins while its sound loops.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct AmbientGeneric {
    pub sound: String,
    /// 0 to 10.
    pub volume: f64,
    pub pitch: f64,
    pub radius: f64,
    pub playing: bool,
    pub started_at: f64,
    source_name: String,
    /// The entity it comes from, or −1 for its own place.
    source: i32,
}

impl Default for AmbientGeneric {
    fn default() -> Self {
        Self {
            sound: String::new(),
            volume: 10.0,
            pitch: 100.0,
            radius: 1250.0,
            playing: false,
            started_at: 0.0,
            source_name: String::new(),
            source: -1,
        }
    }
}

impl AmbientGeneric {
    fn emit(&self, w: &mut World, id: i32, stop: bool) {
        if !w.options.is_server {
            return;
        }
        let Some(e) = w.entity(id) else { return };
        let everywhere = e.has_spawn_flags(SF_AMBIENT_SOUND_EVERYWHERE);
        let sound = SoundEvent {
            name: self.sound.clone(),
            entity: match (self.source >= 0, everywhere) {
                (true, _) => self.source,
                (_, true) => 0,
                _ => id,
            },
            pos: (!everywhere).then_some(e.origin),
            volume: Some(js::max(0.0, js::min(1.0, self.volume / 10.0))),
            pitch: Some(self.pitch),
            channel: CHAN_STATIC,
            stop,
            soundlevel: (!stop && is_wave(&self.sound)).then(|| soundlevel_for_radius(self.radius, everywhere)),
            ..Default::default()
        };
        w.events.push(SimEvent::Sound(sound));
    }

    fn play(&mut self, w: &mut World, id: i32) {
        if self.sound.is_empty() {
            return;
        }
        self.emit(w, id, false);
        self.playing = w.entity(id).is_some_and(|e| !e.has_spawn_flags(SF_AMBIENT_SOUND_NOT_LOOPING));
        self.started_at = w.curtime;
    }

    fn stop(&mut self, w: &mut World, id: i32) {
        if self.playing {
            self.emit(w, id, true);
            self.playing = false;
        }
    }
}

impl Class for AmbientGeneric {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "message" => value.clone_into(&mut self.sound),
            "health" => self.volume = atof(value),
            "pitch" => self.pitch = atof(value),
            "radius" => self.radius = atof(value),
            "sourceentityname" => value.clone_into(&mut self.source_name),
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn activate(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_activate(rules, id);
        if !self.source_name.is_empty() {
            self.source = w.find_by_name(&self.source_name, None, None, None).first().copied().unwrap_or(-1);
        }
        // A looped sound that does not start silent starts with the map.
        let quiet = SF_AMBIENT_SOUND_NOT_LOOPING | SF_AMBIENT_SOUND_START_SILENT;
        if w.entity(id).is_some_and(|e| !e.has_spawn_flags(quiet)) {
            self.play(w, id);
        }
    }

    fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "playsound" | "fadein" => self.play(w, id),
            "stopsound" | "fadeout" => self.stop(w, id),
            "togglesound" if self.playing => self.stop(w, id),
            "togglesound" => self.play(w, id),
            "volume" => {
                self.volume = js::max(0.0, js::min(10.0, atof(input.value)));
                if self.volume == 0.0 {
                    self.stop(w, id);
                }
            }
            "pitch" => self.pitch = js::max(1.0, js::min(255.0, atof(input.value))),
            _ => return w.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, core: &EntityCore) -> Option<u32> {
        (!core.has_spawn_flags(SF_AMBIENT_SOUND_NOT_LOOPING) && !self.sound.is_empty()).then_some(NET_AMBIENT)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "sound" => text(&self.sound),
            "playing" => NetValue::Bool(self.playing),
            "looped" => NetValue::Bool(!core.has_spawn_flags(SF_AMBIENT_SOUND_NOT_LOOPING)),
            "everywhere" => NetValue::Bool(core.has_spawn_flags(SF_AMBIENT_SOUND_EVERYWHERE)),
            "volume" => n(self.volume / 10.0),
            "pitch" => n(self.pitch),
            "radius" => n(self.radius),
            "source" => n(f64::from(self.source)),
            "startedAt" => n(self.started_at),
            _ => base_net_field(core, name),
        }
    }
}

// ── Point effects ────────────────────────────────────────────────────────

/// Particle systems, sprites, glows, spotlights, sparks and smoke. One without a name or a parent never changes, and
/// the renderer builds it from the entity lump.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct PointEffect {
    pub active: bool,
    pub started_at: f64,
    /// The particle system, or the sprite's material.
    pub name: String,
    /// Numbers of the class: a sprite's scale and frame rate, a spotlight's length and width, a glow's sizes.
    pub p: [f64; 4],
}

impl PointEffect {
    fn set_active(&mut self, on: bool, now: f64) {
        if on && !self.active {
            self.started_at = now;
        }
        self.active = on;
    }
}

impl Class for PointEffect {
    any!();

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_spawn(rules, id);
        let now = w.curtime;
        let Some(e) = w.entity_mut(id) else { return };
        match e.classname.as_str() {
            "info_particle_system" => {
                self.name = e.kv_string("effect_name", "").to_owned();
                self.active = e.kv_bool("start_active", false);
            }
            "env_sprite" | "env_glow" => {
                self.name = std::mem::take(&mut e.model);
                self.p[0] = e.kv_number("scale", 1.0);
                self.p[1] = e.kv_number("framerate", 10.0);
                self.active = e.has_spawn_flags(1) || e.targetname().is_empty();
            }
            "env_lightglow" => {
                self.p = [
                    e.kv_number("VerticalGlowSize", 30.0),
                    e.kv_number("HorizontalGlowSize", 30.0),
                    e.kv_number("MinDist", 500.0),
                    e.kv_number("MaxDist", 2000.0),
                ];
                self.active = true;
            }
            "point_spotlight" => {
                self.p[0] = e.kv_number("spotlightlength", 500.0);
                self.p[1] = e.kv_number("spotlightwidth", 50.0);
                self.active = e.has_spawn_flags(1);
            }
            "env_spark" => {
                self.p[0] = e.kv_number("MaxDelay", 0.0);
                self.p[1] = e.kv_number("Magnitude", 1.0);
                self.p[2] = e.kv_number("TrailLength", 1.0);
                self.active = e.has_spawn_flags(SF_SPARK_START_ON);
            }
            _ => self.active = !e.kv_bool("StartDisabled", false),
        }
        if self.active {
            self.started_at = now;
        }
    }

    fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let now = w.curtime;
        match input.name {
            "start" | "showsprite" | "lighton" | "startspark" | "turnon" | "enable" => self.set_active(true, now),
            "stop" | "hidesprite" | "lightoff" | "stopspark" | "turnoff" | "disable" | "destroyimmediately" => {
                self.set_active(false, now);
            }
            "togglesprite" | "togglespark" | "toggle" => self.set_active(!self.active, now),
            "sparkonce" => {
                let Some(pos) = w.entity(id).map(|e| e.origin) else { return true };
                w.emit_effect(EffectEvent {
                    kind: EffectKind::Spark,
                    pos,
                    entity: Some(id),
                    value: Some(self.p[1]),
                    ..Default::default()
                });
            }
            "setscale" => self.p[0] = atof(input.value),
            _ => return w.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, core: &EntityCore) -> Option<u32> {
        (!core.targetname().is_empty() || !core.parent_name.is_empty()).then_some(NET_FX)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "kind" => text(&core.classname),
            "name" => text(&self.name),
            "active" => NetValue::Bool(self.active),
            "startedAt" => n(self.started_at),
            "p0" => n(self.p[0]),
            "p1" => n(self.p[1]),
            "p2" => n(self.p[2]),
            "p3" => n(self.p[3]),
            _ => base_net_field(core, name),
        }
    }
}

// ── env_shake, env_fade ──────────────────────────────────────────────────

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct EnvShake;

impl Class for EnvShake {
    any!();

    fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        if !matches!(input.name, "startshake" | "stopshake" | "amplitude" | "frequency") {
            return w.base_accept_input(rules, id, input);
        }
        let Some(e) = w.entity(id) else { return true };
        let stop = input.name == "stopshake";
        let shake = EffectEvent {
            kind: EffectKind::Shake,
            pos: e.origin,
            value: Some(if stop { 0.0 } else { e.kv_number("amplitude", 4.0) }),
            force: Some(Vec3::new(
                e.kv_number("frequency", 2.5),
                if stop { 0.0 } else { e.kv_number("duration", 1.0) },
                if e.has_spawn_flags(SF_SHAKE_EVERYONE) { 0.0 } else { e.kv_number("radius", 500.0) },
            )),
            ..Default::default()
        };
        w.emit_effect(shake);
        true
    }
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct EnvFade;

impl Class for EnvFade {
    any!();

    fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        if input.name != "fade" {
            return w.base_accept_input(rules, id, input);
        }
        let Some(e) = w.entity(id) else { return true };
        let c = e.render_color;
        let part = |shift: u32| f64::from((c >> shift) & 255) / 255.0;
        let player = input.activator.map(|h| h.id).filter(|&i| w.is_player(i));
        let fade = EffectEvent {
            recipients: Recipients { to: player.filter(|_| e.has_spawn_flags(SF_FADE_ONLYONE)), ..Default::default() },
            kind: EffectKind::Fade,
            pos: Vec3::ZERO,
            value: Some(e.kv_number("duration", 2.0)),
            normal: Some(Vec3::new(part(16), part(8), part(0))),
            angles: Some(Vec3::new(e.kv_number("holdtime", 0.0), e.render_alpha, f64::from(e.spawnflags))),
            ..Default::default()
        };
        w.emit_effect(fade);
        true
    }
}

// ── info_observer_point ──────────────────────────────────────────────────

/// A camera for spectators.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ObserverPoint {
    pub disabled: bool,
    pub fov: f64,
    pub default_welcome: bool,
    pub match_summary: bool,
}

impl Class for ObserverPoint {
    any!();

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_spawn(rules, id);
        let Some(e) = w.entity(id) else { return };
        self.disabled = e.kv_bool("StartDisabled", false);
        self.fov = e.kv_number("fov", 0.0);
        self.default_welcome = e.kv_bool("defaultwelcome", false);
        self.match_summary = e.kv_bool("match_summary", false);
    }

    fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "enable" => self.disabled = false,
            "disable" => self.disabled = true,
            // It rides its parent; the client puts it on the attachment.
            "setparentattachment" | "setparentattachmentmaintainoffset" => {}
            _ => return w.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_OBSERVER_POINT)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "disabled" => NetValue::Bool(self.disabled),
            "fov" => n(self.fov),
            "defaultWelcome" => NetValue::Bool(self.default_welcome),
            "matchSummary" => NetValue::Bool(self.match_summary),
            _ => base_net_field(core, name),
        }
    }
}

// ── env_fog_controller ───────────────────────────────────────────────────

/// "r g b" as 0xrrggbb.
fn parse_rgb(v: &str) -> u32 {
    let mut parts = v.split_whitespace().map(|p| (atoi(p) as i64 & 255) as u32);
    let mut next = || parts.next().unwrap_or(0);
    (next() << 16) | (next() << 8) | next()
}

/// The client picks a player's fog from these.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct FogController {
    pub enabled: bool,
    pub start: f64,
    pub end: f64,
    pub max_density: f64,
    pub color: u32,
    pub color2: u32,
    pub far_z: f64,
}

impl Class for FogController {
    any!();

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_spawn(rules, id);
        let Some(e) = w.entity(id) else { return };
        self.enabled = e.kv_bool("fogenable", true);
        self.start = e.kv_number("fogstart", 0.0);
        self.end = e.kv_number("fogend", 0.0);
        self.max_density = e.kv_number("fogmaxdensity", 1.0);
        self.color = parse_rgb(e.kv_string("fogcolor", "0 0 0"));
        self.color2 = parse_rgb(e.kv_string("fogcolor2", "0 0 0"));
        self.far_z = e.kv_number("farz", -1.0);
    }

    fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "turnon" => self.enabled = true,
            "turnoff" => self.enabled = false,
            "setstartdist" => self.start = atof(input.value),
            "setenddist" => self.end = atof(input.value),
            "setmaxdensity" => self.max_density = atof(input.value),
            "setcolor" => self.color = parse_rgb(input.value),
            "setcolorsecondary" => self.color2 = parse_rgb(input.value),
            "setfarz" => self.far_z = atof(input.value),
            _ => return w.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_FOG)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "name" => text(core.targetname()),
            "enabled" => NetValue::Bool(self.enabled),
            "start" => n(self.start),
            "end" => n(self.end),
            "maxDensity" => n(self.max_density),
            "color" => n(f64::from(self.color)),
            "color2" => n(f64::from(self.color2)),
            "farZ" => n(self.far_z),
            _ => n(0.0),
        }
    }
}

// ── The rest ─────────────────────────────────────────────────────────────

/// No behaviour in the game: it takes every input, and what only the renderer heeds is let go.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Inert {
    pub disabled: bool,
}

impl Class for Inert {
    any!();

    fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        if !w.base_accept_input(rules, id, input) {
            match input.name {
                "enable" | "turnon" => self.disabled = false,
                "disable" | "turnoff" => self.disabled = true,
                _ => {}
            }
        }
        true
    }
}

/// info_null: gone as soon as it is there.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct InfoNull;

impl Class for InfoNull {
    any!();

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_spawn(rules, id);
        w.remove(id);
    }
}
