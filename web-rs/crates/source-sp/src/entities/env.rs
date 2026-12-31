//! `entities/env.ts`: sound, HUD and visual entities. The simulation keeps their state and turns inputs into
//! events; the host draws and plays.

use super::base::{Ent, Input, Kind, extra, float, float_or, js_words, kv_or, state};
use crate::math::hypot3;
use crate::physics::BodyKind;
use crate::world::SpWorld;
use crate::world::events::{Color4, CreditsMode, EffectKind, GameTextEvent, SoundEvent, SpEvent};
use serde_json::json;
use source_formats::keyvalues::js_number;
use source_formats::math::{Vec3, angle_vectors, js, vec3};
use source_sim::collision::CollisionWorld;
use source_sim::constants::MASK_SOLID_BRUSHONLY;
use source_sim::game::text::atoi;
use source_sim::types::TraceResult;

#[derive(Clone, Debug)]
pub struct Ambient {
    pub playing: bool,
    /// 0 to 10.
    pub volume: f64,
    pub pitch: f64,
    pub sound: String,
    pub radius: f64,
    source_name: String,
}

impl Default for Ambient {
    fn default() -> Self {
        Ambient {
            playing: false,
            volume: 10.0,
            pitch: 100.0,
            sound: String::new(),
            radius: 1250.0,
            source_name: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ViewControl {
    pub active: bool,
    target: Option<Ent>,
}

/// "r g b [a]"; what is missing is 255.
fn color4(s: &str) -> Color4 {
    let mut p = s.split_whitespace().map(atoi);
    std::array::from_fn(|_| p.next().unwrap_or(255.0))
}

pub(super) fn spawn(w: &mut SpWorld, e: Ent) {
    w.base_spawn(e);
    let now = w.curtime;
    match &w[e].kind {
        Kind::AmbientGeneric(_) => {
            let ent = &w[e];
            let a = Ambient {
                playing: false,
                sound: ent.kv_str("message"),
                volume: ent.kv_number("health", 10.0),
                pitch: ent.kv_number("pitch", 100.0),
                radius: ent.kv_number("radius", 1250.0),
                source_name: ent.kv_str("SourceEntityName"),
            };
            // Flag 16 starts silent; any other looping sound plays.
            let plays = ent.spawnflags & 16 == 0 && looped(w, e) && !a.sound.is_empty();
            w[e].kind = Kind::AmbientGeneric(a);
            if plays {
                w[e].set_think(Some(play), now + 0.1);
            }
        }
        Kind::EnvSoundscape(_) => {
            w[e].kind = Kind::EnvSoundscape(w[e].kv_bool("StartDisabled", false));
            w[e].set_think(Some(check_soundscape), now + 0.1 + f64::from(e.id % 10) * 0.015);
        }
        Kind::VisualToggle => spawn_visual(w, e),
        Kind::PointViewControl(_) => {
            w[e].extra = Some(extra! { kind: "point_viewcontrol", active: false, attachment: "" });
        }
        Kind::ScriptIntro => {
            w[e].extra = Some(extra! {
                kind: "script_intro", active: false, fov: 0, blendMode: 0, fade: [0, 0, 0, 0], camera: -1,
            });
        }
        _ => {}
    }
}

// ─── ambient_generic, env_soundscape ───

fn looped(w: &SpWorld, e: Ent) -> bool {
    w[e].spawnflags & 32 == 0
}

fn source(w: &SpWorld, e: Ent, name: &str) -> i32 {
    if name.is_empty() { None } else { w.find_by_name(name) }.map_or(e.id, |s| s.id)
}

fn play(w: &mut SpWorld, e: Ent) {
    let looped = looped(w, e);
    let a = state!(w, e, AmbientGeneric);
    if a.sound.is_empty() || (a.playing && looped) {
        return;
    }
    a.playing = looped;
    let a = a.clone();
    let everywhere = w[e].spawnflags & 1 != 0;
    w.emit_sound(SoundEvent {
        entity: Some(source(w, e, &a.source_name)),
        name: a.sound,
        pos: (!everywhere).then_some(w[e].origin),
        volume: Some(a.volume / 10.0),
        pitch: Some(a.pitch),
        looped: Some(looped),
        radius: Some(if everywhere { 0.0 } else { a.radius }),
        ..SoundEvent::default()
    });
}

fn stop(w: &mut SpWorld, e: Ent, fade: f64) {
    let looped = looped(w, e);
    let a = state!(w, e, AmbientGeneric);
    if !a.playing && !looped {
        return;
    }
    a.playing = false;
    let a = a.clone();
    w.emit_sound(SoundEvent {
        entity: Some(source(w, e, &a.source_name)),
        name: a.sound,
        stop: Some(true),
        fade: Some(fade),
        ..SoundEvent::default()
    });
}

fn input_ambient(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let playing = state!(w, e, AmbientGeneric).playing;
    match i.name {
        "playsound" => {
            if playing && looped(w, e) {
                stop(w, e, 0.0);
            }
            play(w, e);
        }
        "stopsound" => stop(w, e, 0.0),
        "togglesound" if playing => stop(w, e, 0.0),
        "togglesound" | "fadein" => play(w, e),
        "volume" => {
            let a = state!(w, e, AmbientGeneric);
            a.volume = float(i.value);
            if a.volume <= 0.0 {
                stop(w, e, 0.0);
            } else {
                let a = a.clone();
                w.emit(SpEvent::Sound(SoundEvent {
                    entity: Some(source(w, e, &a.source_name)),
                    name: a.sound,
                    set_volume: Some(a.volume),
                    ..SoundEvent::default()
                }));
            }
        }
        "fadeout" => stop(w, e, float(i.value)),
        "pitch" => state!(w, e, AmbientGeneric).pitch = float_or(i.value, 100.0),
        _ => return w.base_input(e, i),
    }
    true
}

/// The nearest enabled soundscape in range and in view of the player plays.
fn check_soundscape(w: &mut SpWorld, e: Ent) {
    let next = w.curtime + 0.5;
    w[e].set_think(Some(check_soundscape), next);
    if *state!(w, e, EnvSoundscape) {
        return;
    }
    let r = w[e].kv_number("radius", 128.0);
    let eye = w.eye_position();
    let o = w[e].origin;
    if r > 0.0 && hypot3(eye - o) > r {
        return;
    }
    let mut tr = TraceResult::default();
    w.map.trace_line(o, eye, MASK_SOLID_BRUSHONLY, None, &mut tr);
    if tr.fraction < 1.0 {
        return;
    }
    w.soundscape = w[e].kv_str("soundscape");
}

// ─── Visual toggles ───

fn spawn_visual(w: &mut SpWorld, e: Ent) {
    let ent = &mut w[e];
    let f = ent.spawnflags;
    let named = !ent.targetname().is_empty();
    let off = ent.kv_bool("StartDisabled", false)
        || match ent.classname.as_str() {
            "env_sprite" | "env_beam" => f & 1 == 0 && named,
            "light" | "light_spot" => f & 1 != 0,
            "env_spark" => f & 64 == 0,
            "point_spotlight" => f & 1 == 0,
            "info_particle_system" => !ent.kv_bool("start_active", false),
            _ => false,
        };
    ent.visual_on = !off;
    ent.extra = Some(extra! { kind: ent.core.classname, on: !off });
    if ent.classname == "env_spark" && !off {
        spark_later(w, e);
    }
}

fn spark(w: &mut SpWorld, e: Ent, magnitude: Option<f64>) {
    let pos = w[e].origin;
    w.emit(SpEvent::Effect { kind: EffectKind::Spark, pos, normal: None, entity: Some(e.id), magnitude });
}

fn spark_later(w: &mut SpWorld, e: Ent) {
    let delay = kv_or(&w[e], "MaxDelay", 1.0);
    let at = w.curtime + 0.1 + w.random() * delay;
    w[e].set_think(Some(spark_think), at);
}

fn spark_think(w: &mut SpWorld, e: Ent) {
    if !w[e].visual_on {
        return;
    }
    let magnitude = w[e].kv_number("Magnitude", 1.0);
    spark(w, e, Some(magnitude));
    let pos = Some(w[e].origin);
    w.emit_sound(SoundEvent { name: "DoSpark".into(), pos, ..SoundEvent::default() });
    spark_later(w, e);
}

fn set_on(w: &mut SpWorld, e: Ent, on: bool) {
    w[e].visual_on = on;
    if let Some(x) = &mut w[e].extra {
        x.insert("on".into(), on.into());
    }
    if on && w[e].classname == "env_spark" {
        spark_later(w, e);
    }
}

fn input_visual(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    match i.name {
        "toggle" | "togglesprite" => {
            let on = !w[e].visual_on;
            set_on(w, e, on);
        }
        "sparkonce" => spark(w, e, None),
        "turnon"
        | "showsprite"
        | "enable"
        | "start"
        | "lighton"
        | "seton"
        | "setonandturnothersoff"
        | "startspark"
        | "startcharge"
        | "activate"
        | "startdischarge"
        | "start_effect" => {
            set_on(w, e, true);
            if i.name == "setonandturnothersoff" {
                for o in w.entities() {
                    let same = matches!(w[o].kind, Kind::VisualToggle) && w[o].classname == w[e].classname;
                    if o != e && same && !w[o].removed {
                        set_on(w, o, false);
                    }
                }
            }
        }
        "turnoff" | "hidesprite" | "disable" | "stop" | "lightoff" | "setoff" | "stopspark" | "stop_effect"
        | "deactivate" | "stopdischarge" => set_on(w, e, false),
        _ => {
            if w.base_input(e, i) {
                return true;
            }
            // Inputs that carry a value: kept for the renderer.
            let mut index = json!(0);
            let texture = matches!(i.name, "settextureindex" | "incrementtextureindex");
            if let Some(x) = &mut w[e].extra {
                if texture {
                    let was = x.get("textureIndex").and_then(serde_json::Value::as_f64).unwrap_or(0.0);
                    index = json!(if i.name == "settextureindex" { atoi(i.value) } else { was + 1.0 });
                    x.insert("textureIndex".into(), index.clone());
                } else {
                    x.insert(i.name.into(), i.value.into());
                }
            }
            // env_texturetoggle turns its brushes' texture frame.
            if texture && w[e].classname == "env_texturetoggle" {
                let target = w[e].kv_str("target");
                for t in w.all_by_name(&target, None, None, None) {
                    w[t].set_extra("textureFrame", index.clone());
                }
            }
        }
    }
    true
}

// ─── point_viewcontrol, script_intro ───

/// The player's camera (flags 4 freezes the player, 8 holds for ever).
fn enable_view(w: &mut SpWorld, e: Ent) {
    if let Some(other) = w.view_control.filter(|&o| o != e) {
        disable_view(w, other);
    }
    w.view_control = Some(e);
    let f = w[e].spawnflags;
    if f & 4 != 0 {
        w.p_mut().frozen_by += 1;
    }
    let name = w[e].kv_str("target");
    let target = if name.is_empty() { None } else { w.find_by_name(&name) };
    w[e].kind = Kind::PointViewControl(ViewControl { active: true, target });
    let attachment = w[e].kv_str("targetattachment");
    w[e].extra = Some(extra! {
        kind: "point_viewcontrol", active: true, attachment: attachment, target: target.map_or(-1, |t| t.id),
    });
    let hold = w[e].kv_number("wait", 10.0);
    if f & 8 == 0 {
        let at = w.curtime + hold;
        w[e].set_think(Some(disable_view), at);
    } else {
        let at = w.curtime + w.tick();
        w[e].set_think(Some(follow_view), at);
    }
}

fn follow_view(w: &mut SpWorld, e: Ent) {
    let v = state!(w, e, PointViewControl);
    if !v.active {
        return;
    }
    if let Some(t) = v.target.filter(|&t| !w[t].removed) {
        let (o, t) = (w[e].origin, &w[t]);
        let head = if t.maxs.z > 0.0 { t.maxs.z * 0.9 } else { 0.0 };
        let f = vec3(t.origin.x - o.x, t.origin.y - o.y, t.origin.z + head - o.z);
        let len = hypot3(f);
        if len > 1.0 {
            w[e].angles.x = (-libm::asin(f.z / len) * 180.0) / std::f64::consts::PI;
            w[e].angles.y = (js::atan2(f.y, f.x) * 180.0) / std::f64::consts::PI;
        }
    }
    let at = w.curtime + w.tick();
    w[e].set_think(Some(follow_view), at);
}

pub(super) fn disable_view(w: &mut SpWorld, e: Ent) {
    let v = state!(w, e, PointViewControl);
    if !v.active {
        return;
    }
    v.active = false;
    if w.view_control == Some(e) {
        w.view_control = None;
    }
    if w[e].spawnflags & 4 != 0 {
        w.p_mut().frozen_by = (w.p().frozen_by - 1).max(0);
    }
    if let Some(x) = &mut w[e].extra {
        x.insert("active".into(), false.into());
    }
    w[e].set_think(None, -1.0);
}

fn input_intro(w: &mut SpWorld, e: Ent, i: &Input) {
    let (key, value) = match i.name {
        "activate" => ("active", json!(true)),
        "deactivate" => ("active", json!(false)),
        "setcameraviewentity" => ("camera", json!(w.find_by_name(i.value).map_or(-1, |c| c.id))),
        "setblendmode" | "setnextblendmode" => ("blendMode", json!(atoi(i.value))),
        "setfov" | "setnextfov" => ("fov", json!(float(i.value))),
        "fadeto" => ("fade", js_words(i.value).map(js_number).collect()),
        _ => {
            if w.base_input(e, i) {
                return;
            }
            (i.name, i.value.into())
        }
    };
    w[e].set_extra(key, value);
}

// ─── Pushes ───

/// CPhysExplosion: pushes what is loose in a radius.
fn explode(w: &mut SpWorld, e: Ent, i: &Input) {
    let mag = w[e].kv_number("magnitude", 100.0);
    let r = w[e].kv_number("radius", 0.0);
    let radius = if r == 0.0 { mag * 2.5 } else { r };
    let c = w[e].origin;
    for b in w.physics.live().to_vec() {
        if w.physics[b].kind != BodyKind::Dynamic {
            continue;
        }
        let d = w.physics.center(b) - c;
        let dist = hypot3(d);
        if dist > radius || dist < 1e-3 {
            continue;
        }
        let f = (mag * (1.0 - dist / radius)) / dist;
        w.physics.apply_impulse(b, vec3(d.x * f * 4.0, d.y * f * 4.0, d.z * f * 4.0 + mag));
    }
    w.emit(SpEvent::Effect {
        kind: EffectKind::PhysExplosion,
        pos: c,
        normal: None,
        entity: None,
        magnitude: Some(mag),
    });
    w.fire(e, "OnPushedPlayer", i.activator);
}

/// CPhysImpact: one push along its angles.
fn impact(w: &mut SpWorld, e: Ent) {
    let dist = w[e].kv_number("distance", 1024.0);
    let mag = w[e].kv_number("magnitude", 100.0);
    let o = w[e].origin;
    let f = angle_vectors(w[e].angles).forward;
    let mut tr = TraceResult::default();
    w.trace_line(o, o.ma(dist, f), 0x1 | 0x4000, None, &mut tr);
    if let Some(b) = Some(tr.entity).filter(|&id| id > 0).and_then(|id| w.body_of(id)) {
        let push: Vec3 = vec3(f.x * mag * 10.0, f.y * mag * 10.0, f.z * mag * 10.0);
        w.physics.apply_impulse_at(b, push, tr.end_pos);
    }
}

// ─── Inputs ───

pub(super) fn input(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let num = |k: &str, d: f64| w[e].kv_number(k, d);
    let f = w[e].spawnflags;
    match (&w[e].kind, i.name) {
        (Kind::AmbientGeneric(_), _) => return input_ambient(w, e, i),
        (Kind::VisualToggle, _) => return input_visual(w, e, i),
        (Kind::ScriptIntro, _) => input_intro(w, e, i),
        (Kind::EnvSoundscape(_), "enable") => *state!(w, e, EnvSoundscape) = false,
        (Kind::EnvSoundscape(_), "disable") => *state!(w, e, EnvSoundscape) = true,
        (Kind::EnvSoundscape(off), "togglesoundscape") => w[e].kind = Kind::EnvSoundscape(!*off),
        (Kind::PointViewControl(_), "enable") => enable_view(w, e),
        (Kind::PointViewControl(_), "disable") => disable_view(w, e),
        (Kind::EnvPhysExplosion, "explode") => explode(w, e, i),
        (Kind::EnvPhysImpact, "impact") => impact(w, e),
        (Kind::EnvFade, "fade") => {
            let mut color = color4(w[e].kv_string("rendercolor", "0 0 0"));
            color[3] = num("renderamt", 255.0);
            let fade = SpEvent::Fade {
                color,
                duration: num("duration", 2.0),
                hold: num("holdtime", 0.0),
                fade_in: f & 1 != 0,
                modulate: f & 2 != 0,
                stay_out: f & 8 != 0,
            };
            w.emit(fade);
            w.fire(e, "OnBeginFade", i.activator);
        }
        (Kind::EnvShake, "startshake" | "stopshake" | "amplitude" | "frequency") => {
            let own = |name: &str, d: f64| if i.name == name { float(i.value) } else { num(name, d) };
            let shake = SpEvent::Shake {
                pos: w[e].origin,
                amplitude: own("amplitude", 4.0),
                frequency: own("frequency", 2.5),
                duration: num("duration", 1.0),
                radius: num("radius", 500.0),
                stop: i.name == "stopshake",
                global: f & 1 != 0,
            };
            w.emit(shake);
        }
        (Kind::EnvMessage, "showmessage") => {
            w.emit(SpEvent::Message { message: w[e].kv_str("message"), entity: e.id });
            let name = w[e].kv_str("messagesound");
            w.emit_sound(SoundEvent { name, entity: Some(e.id), ..SoundEvent::default() });
            w.fire(e, "OnShowMessage", i.activator);
        }
        (Kind::GameText, "display") => {
            let text = GameTextEvent {
                text: w[e].kv_str("message").replace("\\n", "\n"),
                x: num("x", -1.0),
                y: num("y", -1.0),
                color: color4(w[e].kv_string("color", "255 255 255")),
                color2: color4(w[e].kv_string("color2", "255 255 255")),
                effect: num("effect", 0.0),
                fade_in: num("fadein", 1.5),
                fade_out: num("fadeout", 0.5),
                hold: num("holdtime", 1.2),
                fx_time: num("fxtime", 0.25),
                channel: num("channel", 1.0),
            };
            w.emit(SpEvent::GameText(Box::new(text)));
        }
        (Kind::GameText, "settext") => w[e].set_kv("message", i.value),
        (Kind::EnvHudHint, "showhudhint" | "hidehudhint") => {
            w.emit(SpEvent::HudHint { message: w[e].kv_str("message"), show: i.name == "showhudhint" });
        }
        (Kind::EnvZoom, "zoom") => w.emit(SpEvent::Zoom { fov: num("FOV", 75.0), rate: num("Rate", 1.0) }),
        (Kind::EnvZoom, "unzoom") => w.emit(SpEvent::Zoom { fov: 0.0, rate: num("Rate", 1.0) }),
        (Kind::EnvCredits, "showlogo") => w.emit(SpEvent::Credits { mode: CreditsMode::Logo }),
        (Kind::EnvCredits, "rollcredits") => w.emit(SpEvent::Credits { mode: CreditsMode::Roll }),
        (Kind::EnvCredits, "rolloutrocredits") => w.emit(SpEvent::Credits { mode: CreditsMode::Outro }),
        _ => return w.base_input(e, i),
    }
    true
}
