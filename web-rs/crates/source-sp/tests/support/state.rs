//! `traces/state.ts`: a world's whole state as text.

use serde_json::{Map, Value, json};
use source_formats::math::Vec3;
use source_sp::entities::base::Ent;
use source_sp::math::js_number_to_string as n;
use source_sp::physics::{BodyId, PhysicsWorld};
use source_sp::world::SpWorld;
use source_sp::world::events::SpEvent;
use std::fmt::Write;

fn v3(v: Vec3) -> String {
    format!("{},{},{}", n(v.x), n(v.y), n(v.z))
}

fn b(v: bool) -> u8 {
    u8::from(v)
}

/// JSON with its keys sorted.
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<_> = o.keys().collect();
            keys.sort();
            let all: Vec<_> = keys.iter().map(|k| format!("{k}:{}", canonical(&o[*k]))).collect();
            format!("{{{}}}", all.join(","))
        }
        Value::Number(x) => n(x.as_f64().unwrap()),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
    }
}

fn point(v: Vec3) -> Value {
    json!({ "x": v.x, "y": v.y, "z": v.z })
}

/// An event as the TypeScript's object. What it leaves undefined is left out.
pub fn event_json(e: &SpEvent) -> Value {
    let mut m = Map::new();
    let kind = match e {
        SpEvent::Sound(s) => {
            m.insert("name".into(), json!(s.name));
            let mut opt = |k: &str, v: Option<Value>| {
                if let Some(v) = v {
                    m.insert(k.into(), v);
                }
            };
            opt("entity", s.entity.map(Value::from));
            opt("pos", s.pos.map(point));
            opt("volume", s.volume.map(Value::from));
            opt("pitch", s.pitch.map(Value::from));
            opt("loop", s.looped.map(Value::from));
            opt("stop", s.stop.map(Value::from));
            opt("radius", s.radius.map(Value::from));
            opt("fade", s.fade.map(Value::from));
            opt("setVolume", s.set_volume.map(Value::from));
            "sound"
        }
        SpEvent::Caption { token, text, duration, entity } => {
            m = object(json!({ "token": token, "text": text, "duration": duration }));
            if let Some(e) = entity {
                m.insert("entity".into(), json!(e));
            }
            "caption"
        }
        SpEvent::Fade { color, duration, hold, fade_in, modulate, stay_out } => {
            m = object(json!({ "color": color, "duration": duration, "hold": hold, "fadeIn": fade_in,
                "modulate": modulate, "stayOut": stay_out }));
            "fade"
        }
        SpEvent::Shake { pos, amplitude, frequency, duration, radius, stop, global } => {
            m = object(json!({ "pos": point(*pos), "amplitude": amplitude, "frequency": frequency,
                "duration": duration, "radius": radius, "stop": stop, "global": global }));
            "shake"
        }
        SpEvent::Message { message, entity } => {
            m = object(json!({ "message": message, "entity": entity }));
            "message"
        }
        SpEvent::GameText(t) => {
            m = object(json!({ "text": t.text, "x": t.x, "y": t.y, "color": t.color, "color2": t.color2,
                "effect": t.effect, "fadeIn": t.fade_in, "fadeOut": t.fade_out, "hold": t.hold,
                "fxTime": t.fx_time, "channel": t.channel }));
            "gametext"
        }
        SpEvent::HudHint { message, show } => {
            m = object(json!({ "message": message, "show": show }));
            "hudhint"
        }
        SpEvent::ChangeLevel { map, landmark, transition } => {
            m = object(json!({ "map": map, "landmark": landmark, "transition": transition }));
            "changelevel"
        }
        SpEvent::Autosave { dangerous } => {
            m.insert("dangerous".into(), json!(dangerous));
            "autosave"
        }
        SpEvent::Death => "death",
        SpEvent::Reload { from_checkpoint } => {
            m.insert("fromCheckpoint".into(), json!(from_checkpoint));
            "reload"
        }
        SpEvent::Zoom { fov, rate } => {
            m = object(json!({ "fov": fov, "rate": rate }));
            "zoom"
        }
        SpEvent::Credits { mode } => {
            m.insert("mode".into(), json!(mode.id()));
            "credits"
        }
        SpEvent::ClientCommand { command } => {
            m.insert("command".into(), json!(command));
            "clientcommand"
        }
        SpEvent::Teleport { entity } => {
            m.insert("entity".into(), json!(entity));
            "teleport"
        }
        SpEvent::Pickup { entity, item } => {
            m = object(json!({ "entity": entity, "item": item }));
            "pickup"
        }
        SpEvent::Effect { kind, pos, normal, entity, magnitude } => {
            m = object(json!({ "kind": kind.id(), "pos": point(*pos) }));
            if let Some(v) = normal {
                m.insert("normal".into(), point(*v));
            }
            if let Some(v) = entity {
                m.insert("entity".into(), json!(v));
            }
            if let Some(v) = magnitude {
                m.insert("magnitude".into(), json!(v));
            }
            "effect"
        }
    };
    m.insert("type".into(), json!(kind));
    Value::Object(m)
}

fn object(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => unreachable!(),
    }
}

fn body(w: &PhysicsWorld, id: BodyId) -> String {
    let q = w.quat(id);
    let b_ = &w[id];
    format!(
        "{}/{},{},{},{}/{}/{}/{}{}/{}/{}",
        v3(w.origin(id)),
        n(q.x),
        n(q.y),
        n(q.z),
        n(q.w),
        v3(w.velocity(id)),
        v3(w.angular_velocity(id)),
        b(w.is_sleeping(id)),
        b(b_.held),
        b_.membership,
        b_.filter
    )
}

fn id(e: Option<Ent>) -> String {
    e.map_or_else(|| "-".into(), |e| e.id.to_string())
}

pub fn state_text(w: &SpWorld, events: &[SpEvent]) -> String {
    let mut out = String::new();
    let p = w.p();
    let m = &p.mv;
    let gun = p.portalgun.map_or_else(
        || "-".into(),
        |g| format!("{}{}{}", b(g.can_fire1), b(g.can_fire2), n(g.next_fire)),
    );
    write!(
        out,
        "# {} {}\nplayer {} {} {} {} {} {} {} {} {} {}{}{}{}{} {} {} {} {} {} {gun}",
        w.tick_count,
        n(w.curtime),
        v3(m.origin),
        v3(m.velocity),
        v3(p.eye_angles),
        n(m.view_offset_z),
        v3(m.punch_angle),
        m.flags,
        m.ground_entity,
        m.move_type,
        n(m.max_speed),
        b(m.ducked),
        b(p.dead),
        b(p.has_suit),
        b(p.sprinting),
        b(p.flashlight),
        n(p.armor),
        n(p.suit_power),
        p.held.map_or(-1, |h| h.id),
        p.frozen_by,
        p.ladder.map_or(-1, |l| l.id),
    )
    .unwrap();
    for e in w.entities() {
        let x = &w[e];
        let anim = x.anim.as_ref().map_or_else(
            || "-".into(),
            |a| {
                format!(
                    "{}/{}/{}/{}/{}/{}",
                    a.sequence,
                    n(a.start_time),
                    n(a.rate),
                    b(a.looped),
                    n(a.duration),
                    n(w.anim_cycle(e))
                )
            },
        );
        let phys = w.body_of(e.id).filter(|&b| !w.physics[b].removed);
        let phys = phys.map_or_else(|| "-".into(), |b| body(&w.physics, b));
        let extra = x.extra.clone().map_or(Value::Null, Value::Object);
        write!(
            out,
            "\n{} {} \"{}\" {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {anim} {phys} {}",
            e.id,
            x.classname,
            x.targetname(),
            v3(x.origin),
            v3(x.angles),
            v3(x.velocity),
            v3(x.mins),
            v3(x.maxs),
            n(x.health),
            x.take_damage,
            x.effects,
            x.solid,
            x.solid_flags,
            b(w.is_solid(e)),
            n(x.skin),
            n(x.body),
            n(x.render_alpha),
            x.render_color,
            n(x.next_think),
            x.parent,
            x.spawnflags,
            b(x.visual_on),
            x.model,
            canonical(&extra)
        )
        .unwrap();
    }
    for s in w.portal_states() {
        let s = json!({ "id": s.id, "which": s.which, "linkage": s.linkage, "open": s.open, "linked": s.linked,
            "origin": point(s.origin), "angles": point(s.angles), "forward": point(s.forward), "up": point(s.up),
            "fromGun": s.from_gun });
        write!(out, "\nportal {}", canonical(&s)).unwrap();
    }
    let mut queue = w.queue.clone();
    while let Some(q) = queue.pop_due(f64::INFINITY) {
        use source_sim::game::io::Target;
        let target = match q.target {
            Target::Name(t) => t,
            Target::Entity(e) => format!("#{}", e.id),
        };
        let (a, c) = (id(q.activator), id(q.caller));
        write!(out, "\nqueue {} {target} {} \"{}\" {a} {c}", n(q.fire_time), q.input, q.value).unwrap();
    }
    for (k, v) in &w.globals {
        write!(out, "\nglobal {k} {}", n(*v)).unwrap();
    }
    write!(out, "\nview {} \"{}\"", id(w.view_control), w.soundscape).unwrap();
    for e in events {
        write!(out, "\nevent {}", canonical(&event_json(e))).unwrap();
    }
    out
}

/// FNV-1a over the bytes.
pub fn hash_text(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5, |h, c| (h ^ u32::from(c)).wrapping_mul(0x0100_0193))
}
