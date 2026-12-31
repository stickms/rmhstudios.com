//! `entities/logic.ts`: map logic (logicauto.cpp, logicrelay.cpp, logicentities.cpp, globalstate, templates.cpp),
//! logic_relay as the shared engine has it, and paths.

use super::base::{Ent, Input, Kind, float, state};
use crate::math::{js_number_to_string, js_to_fixed, mat_from_angles, mat_mul_vec};
use crate::world::events::SpEvent;
use crate::world::{LoadType, SpWorld};
use source_formats::keyvalues::{BspEntity, js_parse_float};
use source_formats::math::{Vec3, angle_vectors, js};
use source_sim::game::io::{QueuedEvent, Target};

/// logic_relay's flags.
const SF_REMOVE_ON_FIRE: u32 = 0x1;
const SF_ALLOW_FAST_RETRIGGER: u32 = 0x2;

#[derive(Clone, Debug, Default)]
pub struct Timer {
    pub disabled: bool,
    pub refire_time: f64,
    pub use_random: bool,
    pub lower: f64,
    pub upper: f64,
    pub oscillator_high: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MathCounter {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub hit_min: bool,
    pub hit_max: bool,
    pub disabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PathTrack {
    pub next_name: String,
    pub alt_name: String,
    pub use_alt: bool,
    pub disabled: bool,
    pub prev: Option<Ent>,
}

/// A number as an output carries it: six digits after the point at most.
fn fmt(n: f64) -> String {
    if n.fract() == 0.0 { js_number_to_string(n) } else { js_number_to_string(js_parse_float(&js_to_fixed(n, 6))) }
}

pub(super) fn spawn(w: &mut SpWorld, e: Ent) {
    w.base_spawn(e);
    let ent = &mut w[e];
    let flags = ent.spawnflags;
    let num = |k: &str| ent.core.kv_number(k, 0.0);
    let disabled = ent.core.kv_bool("StartDisabled", false);
    match &mut ent.kind {
        Kind::LogicRelay { disabled: d, .. } => *d = disabled,
        Kind::LogicTimer(t) => {
            t.disabled = disabled;
            t.use_random = ent.core.kv_bool("UseRandomTime", false);
            t.lower = num("LowerRandomBound");
            t.upper = num("UpperRandomBound");
            t.refire_time = if t.use_random { 0.0 } else { js::max(0.01, num("RefireTime")) };
            if !disabled {
                arm(w, e);
            }
        }
        Kind::LogicBranch(v) => *v = ent.core.kv_bool("InitialValue", false),
        Kind::MathCounter(c) => {
            c.min = num("min");
            c.max = num("max");
            c.value = num("startvalue");
            c.disabled = disabled;
            if c.min != 0.0 || c.max != 0.0 {
                c.value = js::min(js::max(c.value, c.min), c.max);
            }
        }
        Kind::EnvGlobal(name) => {
            *name = ent.core.kv_string("globalstate", "").to_lowercase();
            if !name.is_empty() && flags & 1 != 0 {
                let (name, v) = (name.clone(), num("initialstate"));
                w.globals.entry(name).or_insert(v);
            }
        }
        Kind::PathCorner(next) => *next = ent.core.kv_string("target", "").into(),
        Kind::PathTrack(t) => {
            t.next_name = ent.core.kv_string("target", "").into();
            t.alt_name = ent.core.kv_string("altpath", "").into();
            t.disabled = flags & 1 != 0;
        }
        _ => {}
    }
}

pub(super) fn activate(w: &mut SpWorld, e: Ent) {
    let now = w.curtime;
    match &w[e].kind {
        Kind::LogicAuto => w[e].set_think(Some(auto_think), now + 0.2),
        Kind::LogicRelay { .. } if w[e].connected("OnSpawn") => w[e].set_think(Some(relay_spawn_think), now + 0.01),
        Kind::PathTrack(t) => {
            let next = t.next_name.clone();
            if let Some(n) = track_named(w, &next) {
                state!(w, n, PathTrack).prev = Some(e);
            }
        }
        _ => {}
    }
}

// ─── logic_auto, logic_relay ───

/// CLogicAuto::Think: the load type's output, then OnMapSpawn.
fn auto_think(w: &mut SpWorld, e: Ent) {
    let g = w[e].kv_str("globalstate").to_lowercase();
    if !g.is_empty() && w.globals.get(&g) != Some(&1.0) {
        return;
    }
    let output = match w.load_type {
        LoadType::Transition => "OnMapTransition",
        LoadType::New => "OnNewGame",
        LoadType::Load => "OnLoadGame",
    };
    w.fire(e, output, None);
    w.fire(e, "OnMapSpawn", None);
    if w[e].spawnflags & 1 != 0 {
        w.remove(e);
    }
}

fn relay_spawn_think(w: &mut SpWorld, e: Ent) {
    w.fire(e, "OnSpawn", Some(e));
    if w[e].spawnflags & SF_REMOVE_ON_FIRE != 0 {
        w.remove(e);
    }
}

/// CLogicRelay::InputTrigger.
fn relay_trigger(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    let mut max_delay = 0.0;
    for a in w[e].output("OnTrigger").iter().flat_map(|o| &o.actions) {
        max_delay = js::max(max_delay, a.delay);
    }
    w.fire(e, "OnTrigger", activator);
    let f = w[e].spawnflags;
    if f & SF_REMOVE_ON_FIRE != 0 {
        w.remove(e);
    } else if f & SF_ALLOW_FAST_RETRIGGER == 0 {
        if let Kind::LogicRelay { wait_for_refire, .. } = &mut w[e].kind {
            *wait_for_refire = true;
        }
        let fire_time = w.curtime + (max_delay + 0.001);
        w.queue.insert(QueuedEvent {
            fire_time,
            target: Target::Entity(e),
            input: "EnableRefire".into(),
            value: String::new(),
            activator: Some(e),
            caller: Some(e),
        });
    }
}

// ─── logic_timer ───

fn arm(w: &mut SpWorld, e: Ent) {
    let t = state!(w, e, LogicTimer).clone();
    let next = if t.use_random { w.random_float(t.lower, t.upper) } else { t.refire_time };
    let at = w.curtime + js::max(0.015, next);
    w[e].set_think(Some(timer_fire), at);
}

fn timer_fire(w: &mut SpWorld, e: Ent) {
    let oscillates = w[e].spawnflags & 1 != 0;
    let t = state!(w, e, LogicTimer);
    if t.disabled {
        return;
    }
    let mut output = "OnTimer";
    if oscillates {
        output = if t.oscillator_high { "OnTimerLow" } else { "OnTimerHigh" };
        t.oscillator_high = !t.oscillator_high;
    }
    w.fire(e, output, Some(e));
    arm(w, e);
}

fn input_timer(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let v = float(i.value);
    let (now, next) = (w.curtime, w[e].next_think);
    let t = state!(w, e, LogicTimer);
    let was_disabled = t.disabled;
    match i.name {
        "enable" | "toggle" if was_disabled => {
            t.disabled = false;
            arm(w, e);
        }
        "enable" => {}
        "disable" | "toggle" => {
            t.disabled = true;
            w[e].set_think(None, -1.0);
        }
        "refiretime" => {
            t.refire_time = js::max(0.01, v);
            if !was_disabled {
                arm(w, e);
            }
        }
        "resettimer" => {
            if !was_disabled {
                arm(w, e);
            }
        }
        "firetimer" => {
            w.fire(e, "OnTimer", i.activator.or(Some(e)));
            if !was_disabled {
                arm(w, e);
            }
        }
        "lowerrandombound" => t.lower = v,
        "upperrandombound" => t.upper = v,
        "addtotimer" => {
            if next >= 0.0 {
                w[e].set_think(Some(timer_fire), next + v);
            }
        }
        "subtractfromtimer" => {
            if next >= 0.0 {
                w[e].set_think(Some(timer_fire), js::max(now, next - v));
            }
        }
        _ => return w.base_input(e, i),
    }
    true
}

// ─── logic_case, math_counter ───

fn cases(w: &SpWorld, e: Ent) -> Vec<(usize, String)> {
    (1..=16).map(|i| (i, w[e].kv_str(&format!("Case{i:02}")))).filter(|(_, v)| !v.is_empty()).collect()
}

fn input_case(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let fire = |w: &mut SpWorld, c: usize| w.fire(e, &format!("OnCase{c:02}"), i.activator);
    let pick = |w: &mut SpWorld, n: usize| ((w.random() * n as f64).floor() as usize).min(n - 1);
    match i.name {
        "invalue" => {
            let n = js_parse_float(i.value);
            let hit = cases(w, e).into_iter().find(|(_, c)| c == i.value || (n.is_finite() && js_parse_float(c) == n));
            match hit {
                Some((c, _)) => fire(w, c),
                None => w.fire_value(e, "OnDefault", i.activator, i.value),
            }
        }
        "pickrandom" => {
            let cs = cases(w, e);
            if !cs.is_empty() {
                let c = pick(w, cs.len());
                fire(w, cs[c].0);
            }
        }
        "pickrandomshuffle" => {
            if state!(w, e, LogicCase).is_empty() {
                *state!(w, e, LogicCase) = cases(w, e).into_iter().map(|(c, _)| c).collect();
            }
            let left = state!(w, e, LogicCase).len();
            if left > 0 {
                let k = pick(w, left);
                let c = state!(w, e, LogicCase).remove(k);
                fire(w, c);
            }
        }
        _ => return w.base_input(e, i),
    }
    true
}

/// CMathCounter::UpdateOutValue.
fn update_counter(w: &mut SpWorld, e: Ent, v: f64, activator: Option<Ent>, tell: bool) {
    let c = state!(w, e, MathCounter);
    let mut nv = v;
    let (mut hit_max, mut hit_min) = (false, false);
    if c.min != 0.0 || c.max != 0.0 {
        if nv >= c.max {
            nv = c.max;
            hit_max = !std::mem::replace(&mut c.hit_max, true);
        } else {
            c.hit_max = false;
        }
        if nv <= c.min {
            nv = c.min;
            hit_min = !std::mem::replace(&mut c.hit_min, true);
        } else {
            c.hit_min = false;
        }
    }
    c.value = nv;
    if hit_max {
        w.fire(e, "OnHitMax", activator);
    }
    if hit_min {
        w.fire(e, "OnHitMin", activator);
    }
    if tell {
        w.fire_value(e, "OutValue", activator, &fmt(nv));
    }
}

fn input_counter(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let v = float(i.value);
    let c = state!(w, e, MathCounter);
    if c.disabled && i.name != "enable" && i.name != "kill" {
        return true;
    }
    let value = match i.name {
        "add" => c.value + v,
        "subtract" => c.value - v,
        "multiply" => c.value * v,
        "divide" if v == 0.0 => return true,
        "divide" => c.value / v,
        "setvalue" | "setvaluenofire" => v,
        "sethitmax" => {
            c.max = v;
            if c.max < c.min {
                c.min = c.max;
            }
            c.value
        }
        "sethitmin" => {
            c.min = v;
            if c.max < c.min {
                c.max = c.min;
            }
            c.value
        }
        "getvalue" => {
            let text = fmt(c.value);
            w.fire_value(e, "OnGetValue", i.activator, &text);
            return true;
        }
        "enable" | "disable" => {
            c.disabled = i.name == "disable";
            return true;
        }
        _ => return w.base_input(e, i),
    };
    update_counter(w, e, value, i.activator, i.name != "setvaluenofire");
    true
}

fn remap(w: &mut SpWorld, e: Ent, i: &Input) {
    let v = float(i.value);
    let k = |k: &str, d: f64| w[e].kv_number(k, d);
    let (in1, in2, out1, out2) = (k("in1", 0.0), k("in2", 1.0), k("out1", 0.0), k("out2", 1.0));
    let f = w[e].spawnflags;
    if f & 1 != 0 && (v < js::min(in1, in2) || v > js::max(in1, in2)) {
        return;
    }
    let mut t = if in2 != in1 { (v - in1) / (in2 - in1) } else { 0.0 };
    if f & 2 != 0 {
        t = js::min(1.0, js::max(0.0, t));
    }
    w.fire_value(e, "OutValue", i.activator, &fmt(out1 + (out2 - out1) * t));
}

// ─── env_global, logic_autosave ───

fn input_global(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let name = state!(w, e, EnvGlobal).clone();
    let counter = format!("{name}#counter");
    let count = w.globals.get(&counter).copied().unwrap_or(0.0);
    let (key, v) = match i.name {
        "turnon" => (name, 1.0),
        "turnoff" => (name, 0.0),
        "toggle" => {
            let on = w.globals.get(&name) == Some(&1.0);
            (name, if on { 0.0 } else { 1.0 })
        }
        "remove" => (name, 2.0),
        "setcounter" => (counter, float(i.value)),
        "addtocounter" => (counter, count + float(i.value)),
        "getcounter" => {
            w.fire_value(e, "OutCounter", i.activator, &fmt(count));
            return true;
        }
        _ => return w.base_input(e, i),
    };
    w.globals.insert(key, v);
    true
}

fn save_if_healthy(w: &mut SpWorld, e: Ent) {
    let least = w[e].kv_number("MinimumHitPoints", 0.0);
    if w.alive(w.player) && w[w.player].health > least {
        w.save_checkpoint(true);
    }
}

// ─── Templates ───

/// The keys of a template's entities, one set each.
fn template_kvs(w: &SpWorld, e: Ent) -> Vec<BspEntity> {
    let mut names: Vec<String> = Vec::new();
    for i in 1..=16 {
        let n = w[e].kv_str(&format!("Template{i:02}")).to_lowercase();
        if !n.is_empty() && !names.contains(&n) {
            names.push(n);
        }
    }
    names.iter().filter_map(|n| w.template_lists.get(n)).flatten().cloned().collect()
}

/// CPointTemplate::CreateInstance: copies of its entities, with names of their own unless it is to keep them. They
/// keep their places about the template, turned by `angles`, around `origin`.
fn create_instance(w: &mut SpWorld, e: Ent, place: Option<(Vec3, Vec3)>) -> Vec<Ent> {
    let kvs = template_kvs(w, e);
    let preserve = w[e].spawnflags & 2 != 0;
    w.template_instance += 1;
    let suffix = format!("&{:04}", w.template_instance);
    let names: Vec<String> =
        kvs.iter().map(|k| k.get("targetname").unwrap_or("").to_lowercase()).filter(|n| !n.is_empty()).collect();
    let local = |n: &str| names.contains(&n.to_lowercase());
    let own = w[e].origin;
    let xyz = |x: f64, y: f64, z: f64| {
        format!("{} {} {}", js_number_to_string(x), js_number_to_string(y), js_number_to_string(z))
    };
    let mut created = Vec::new();
    for kv in &kvs {
        let mut props = Vec::with_capacity(kv.props.len());
        for (k, v) in &kv.props {
            let lk = k.to_lowercase();
            let mut val = v.clone();
            if !preserve {
                if matches!(lk.as_str(), "targetname" | "parentname" | "target") && local(v) {
                    val.push_str(&suffix);
                } else if (lk.starts_with("on") || lk.starts_with("out")) && v.contains([',', '\x1b']) {
                    let sep = if v.contains('\x1b') { '\x1b' } else { ',' };
                    let (first, rest) = v.split_once(sep).expect("it has one");
                    if local(first) {
                        val = format!("{first}{suffix}{sep}{rest}");
                    }
                }
            }
            if let Some((origin, angles)) = place {
                if lk == "origin" {
                    let p = BspEntity { props: vec![("origin".into(), v.clone())] }.origin();
                    let off = mat_mul_vec(&mat_from_angles(angles), p - own);
                    val = xyz(origin.x + off.x, origin.y + off.y, origin.z + off.z);
                } else if lk == "angles" {
                    let a = BspEntity { props: vec![("angles".into(), v.clone())] }.angles();
                    val = xyz(a.x + angles.x, a.y + angles.y, a.z + angles.z);
                }
            }
            props.push((k.clone(), val));
        }
        created.push(w.spawn_entity(kv.classname(), Some(BspEntity { props }), |_, _| {}));
    }
    for &c in &created {
        w.fire(e, "OnEntitySpawned", Some(c));
    }
    created
}

/// CEnvEntityMaker: its point_template's entities, at its own place or another's.
fn make_entities(w: &mut SpWorld, e: Ent, i: &Input) {
    let name = w[e].kv_str("EntityTemplate");
    let Some(t) = w.find_by_name(&name).filter(|&t| matches!(w[t].kind, Kind::PointTemplate)) else {
        return w.fire(e, "OnEntityFailedSpawn", i.activator);
    };
    let mut origin = w[e].origin;
    if i.name != "forcespawn"
        && !i.value.is_empty()
        && let Some(target) = w.find_for(e, i.value, i.activator, i.caller)
    {
        origin = w[target].origin;
    }
    let created = create_instance(w, t, Some((origin, w[e].angles)));
    let speed = w[e].kv_number("PostSpawnSpeed", 0.0);
    if speed > 0.0 {
        let dir = w[e].kv.as_ref().and_then(|kv| kv.get_vec3("PostSpawnDirection")).unwrap_or_default();
        let v = angle_vectors(dir).forward * speed;
        for c in &created {
            if let Some(b) = w.body_of(c.id) {
                w.physics.set_velocity(b, v, true);
            }
        }
    }
    for c in created {
        w.fire(e, "OnEntitySpawned", Some(c));
    }
}

// ─── Paths ───

fn track_named(w: &SpWorld, name: &str) -> Option<Ent> {
    if name.is_empty() {
        return None;
    }
    w.find_by_name(name).filter(|&t| matches!(w[t].kind, Kind::PathTrack(_)))
}

impl SpWorld {
    /// The entity after a path_corner, whatever it is.
    pub(crate) fn path_corner_next(&self, e: Ent) -> Option<Ent> {
        match &self[e].kind {
            Kind::PathCorner(next) if !next.is_empty() => self.find_by_name(next),
            _ => None,
        }
    }

    /// CPathTrack::GetNext: the other path when it is switched, none past a disabled node.
    pub(crate) fn path_track_next(&self, e: Ent) -> Option<Ent> {
        let Kind::PathTrack(t) = &self[e].kind else { return None };
        if t.disabled {
            return None;
        }
        track_named(self, if t.use_alt && !t.alt_name.is_empty() { &t.alt_name } else { &t.next_name })
    }

    pub(crate) fn path_track_previous(&self, e: Ent) -> Option<Ent> {
        let Kind::PathTrack(t) = &self[e].kind else { return None };
        if let Some(p) = t.prev.filter(|&p| !self[p].removed) {
            return Some(p).filter(|&p| matches!(&self[p].kind, Kind::PathTrack(t) if !t.disabled));
        }
        self.entities().into_iter().find(|&o| self.path_track_next(o) == Some(e))
    }
}

fn input_track(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let t = state!(w, e, PathTrack);
    match i.name {
        "enablepath" => t.disabled = false,
        "disablepath" => t.disabled = true,
        "togglepath" => t.disabled = !t.disabled,
        "enablealternatepath" => t.use_alt = true,
        "disablealternatepath" => t.use_alt = false,
        "togglealternatepath" => t.use_alt = !t.use_alt,
        "inpass" => w.fire(e, "OnPass", i.activator),
        _ => return w.base_input(e, i),
    }
    true
}

pub(super) fn input(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    match &mut w[e].kind {
        Kind::LogicTimer(_) => return input_timer(w, e, i),
        Kind::LogicCase(_) => return input_case(w, e, i),
        Kind::MathCounter(_) => return input_counter(w, e, i),
        Kind::EnvGlobal(_) => return input_global(w, e, i),
        Kind::PathTrack(_) => return input_track(w, e, i),
        Kind::LogicRelay { disabled, wait_for_refire } => match i.name {
            "trigger" => {
                if !*disabled && !*wait_for_refire {
                    relay_trigger(w, e, i.activator);
                }
            }
            "enable" => *disabled = false,
            "disable" => *disabled = true,
            "toggle" => *disabled = !*disabled,
            "enablerefire" => *wait_for_refire = false,
            "cancelpending" => {
                *wait_for_refire = false;
                w.queue.cancel_from(e);
            }
            _ => return w.base_input(e, i),
        },
        Kind::LogicBranch(value) => {
            match i.name {
                "setvalue" | "setvaluetest" => *value = float(i.value) != 0.0,
                "toggle" | "toggletest" => *value = !*value,
                "test" => {}
                _ => return w.base_input(e, i),
            }
            let output = if *value { "OnTrue" } else { "OnFalse" };
            if i.name.ends_with("test") {
                w.fire(e, output, i.activator);
            }
        }
        Kind::MathRemap if i.name == "invalue" => remap(w, e, i),
        Kind::LogicAutosave => match i.name {
            "save" => w.save_checkpoint(false),
            "savedangerous" => {
                // At once, or after a delay if the player is still healthy then.
                let delay = float(i.value);
                if delay <= 0.0 {
                    if w[w.player].health > w[e].kv_number("MinimumHitPoints", 0.0) {
                        w.save_checkpoint(true);
                    }
                } else {
                    let at = w.curtime + delay;
                    w[e].set_think(Some(save_if_healthy), at);
                }
            }
            "setminhitpointsthreshold" => {}
            _ => return w.base_input(e, i),
        },
        Kind::PointTemplate if i.name == "forcespawn" => {
            create_instance(w, e, None);
        }
        Kind::EnvEntityMaker
            if matches!(i.name, "forcespawn" | "forcespawnattarget" | "forcespawnatentityorigin") =>
        {
            make_entities(w, e, i);
        }
        Kind::PointTeleport if i.name == "teleport" => {
            let name = w[e].kv_str("target");
            let (o, a) = (w[e].origin, w[e].angles);
            for t in w.all_by_name(&name, Some(e), i.activator, i.caller) {
                w.teleport_entity(t, o, Some(a), Some(Vec3::ZERO));
                if t == w.player {
                    w.portals.reset_player_tracking();
                }
            }
        }
        Kind::PointClientCommand if i.name == "command" => {
            w.emit(SpEvent::ClientCommand { command: i.value.into() });
        }
        Kind::InertLogic => {
            if !w.base_input(e, i) && i.name == "fireevent" && w[e].classname == "logic_achievement" {
                w.fire(e, "OnFired", i.activator);
            }
        }
        Kind::PathCorner(next) if i.name == "setnextpathcorner" => i.value.clone_into(next),
        _ => return w.base_input(e, i),
    }
    true
}
