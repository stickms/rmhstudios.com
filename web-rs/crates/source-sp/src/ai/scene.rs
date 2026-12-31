//! `ai/scene.ts`: logic_choreographed_scene (CSceneEntity) playing a compiled VCD of scenes.image. Its clock
//! runs from Start, and events fire as it passes them: speech with captions, sequences, walks, looks, map
//! triggers, loops. Actors are found as the SDK finds them: !player, !self, !targetN, name, class.

use super::actor::{self, Done, is_actor};
use crate::entities::base::{Ent, Input, Kind, float, state};
use crate::formats::captions::strip_caption_tags;
use crate::formats::scene_image::{VcdEvent, VcdScene, vcd_event};
use crate::world::SpWorld;
use crate::world::events::{SoundEvent, SpEvent};
use source_formats::math::js;
use source_sim::game::text::atoi;
use std::collections::HashMap;
use std::sync::Arc;

/// What ends when an event of the scene does.
#[derive(Clone, Copy, Debug)]
enum Later {
    /// The actor's sequence.
    SequenceDone(Ent),
    /// The actor looks away, if it still looks there.
    LookAway(Ent, Option<Ent>),
}

#[derive(Clone, Debug, Default)]
pub struct Scene {
    scene: Option<Arc<VcdScene>>,
    pub playing: bool,
    pub paused: bool,
    /// Seconds.
    pub time: f64,
    next: usize,
    loops_left: HashMap<usize, i32>,
    /// What was said, in order.
    pub spoken: Vec<String>,
    pending: Vec<(f64, Later)>,
}

fn file(w: &SpWorld, e: Ent) -> String {
    w[e].kv_str("SceneFile").replace('\\', "/").to_lowercase()
}

fn start(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    let s = state!(w, e, ChoreographedScene);
    if s.playing {
        s.paused = false;
        return;
    }
    let scene = w.assets.scene(&file(w, e));
    let missing = scene.is_none();
    let s = state!(w, e, ChoreographedScene);
    s.scene = scene;
    s.playing = true;
    s.paused = false;
    s.time = 0.0;
    s.next = 0;
    s.loops_left.clear();
    w.fire(e, "OnStart", activator);
    if missing {
        // The map's logic goes on without it.
        let at = w.curtime + 0.1;
        w[e].set_think(Some(finish), at);
    }
}

fn finish(w: &mut SpWorld, e: Ent) {
    end(w, e, "OnCompletion", Some(e));
}

fn end(w: &mut SpWorld, e: Ent, output: &str, activator: Option<Ent>) {
    let s = state!(w, e, ChoreographedScene);
    if s.playing {
        s.playing = false;
        s.paused = false;
        w.fire(e, output, activator);
    }
}

/// FindNamedActor and FindNamedTarget.
fn resolve(w: &SpWorld, e: Ent, name: &str) -> Option<Ent> {
    let lc = name.to_lowercase();
    match lc.as_str() {
        "" => return None,
        "!player" => return Some(w.player),
        "!self" => return Some(e),
        _ => {}
    }
    if let Some([d @ b'0'..=b'9']) = lc.strip_prefix("!target").map(str::as_bytes) {
        let t = w[e].kv_str(&format!("target{}", char::from(*d)));
        return if t.is_empty() { None } else { w.find_for(e, &t, None, None) };
    }
    w.find_for(e, name, None, None).or_else(|| w.all_by_classname(&lc).first().copied())
}

pub(crate) fn simulate(w: &mut SpWorld, e: Ent) {
    let tick = w.tick();
    let s = state!(w, e, ChoreographedScene);
    if !s.playing || s.paused {
        return;
    }
    let Some(scene) = s.scene.clone() else { return };
    s.time += tick;
    loop {
        let s = state!(w, e, ChoreographedScene);
        let index = s.next;
        let Some(ev) = scene.events.get(index).filter(|ev| ev.start <= s.time + 1e-6) else { break };
        s.next += 1;
        if !run_event(w, e, &scene, ev, index) {
            return;
        }
    }
    let s = state!(w, e, ChoreographedScene);
    if s.time >= scene.duration && s.next >= scene.events.len() {
        finish(w, e);
    }
}

fn later(w: &mut SpWorld, e: Ent, delay: f64, what: Later) {
    let at = w.curtime + delay;
    let s = state!(w, e, ChoreographedScene);
    s.pending.push((at, what));
    let at = soonest(s);
    w[e].ctx_fn = Some(run_pending);
    w[e].set_context_think(at);
}

fn soonest(s: &Scene) -> f64 {
    s.pending.iter().fold(f64::INFINITY, |m, (at, _)| js::min(m, *at))
}

fn run_pending(w: &mut SpWorld, e: Ent) {
    let now = w.curtime + 1e-6;
    let s = state!(w, e, ChoreographedScene);
    let (due, left): (Vec<_>, Vec<_>) = std::mem::take(&mut s.pending).into_iter().partition(|(at, _)| *at <= now);
    s.pending = left;
    for (_, what) in due {
        match what {
            Later::SequenceDone(a) => {
                let s = state!(w, a, Actor);
                s.scripted = (s.scripted - 1).max(0);
                if s.goal.is_none() {
                    actor::play_activity(w, a, "ACT_IDLE");
                }
            }
            Later::LookAway(a, target) => {
                let s = state!(w, a, Actor);
                if s.face_target == target {
                    s.face_target = None;
                }
            }
        }
    }
    let s = state!(w, e, ChoreographedScene);
    if !s.pending.is_empty() {
        let at = soonest(s);
        w[e].set_context_think(at);
    }
}

fn or(v: f64, fallback: f64) -> f64 {
    if v == 0.0 { fallback } else { v }
}

/// False when the event ended the scene or took it back.
fn run_event(w: &mut SpWorld, e: Ent, scene: &VcdScene, ev: &VcdEvent, index: usize) -> bool {
    let who = resolve(w, e, &ev.actor);
    let actor = who.filter(|&a| is_actor(w, a));
    let span = if ev.end > ev.start { ev.end - ev.start } else { 0.0 };
    match ev.kind {
        vcd_event::SPEAK => {
            let name = ev.param1.clone();
            let entity = who.map(|a| a.id);
            w.emit_sound(SoundEvent { name: name.clone(), entity, ..SoundEvent::default() });
            let token = if ev.cc_token.is_empty() { &name } else { &ev.cc_token };
            if let Some(raw) = w.assets.caption(token) {
                let text = strip_caption_tags(&raw);
                w.emit(SpEvent::Caption { token: token.clone(), text, duration: or(span, 3.0), entity });
            }
            let until = w.curtime + span;
            if let Some(a) = actor {
                state!(w, a, Actor).speaking_until = until;
            }
            state!(w, e, ChoreographedScene).spoken.push(name);
        }
        vcd_event::SEQUENCE | vcd_event::GESTURE => {
            let Some(who) = who.filter(|&a| w[a].is_sp && !ev.param1.is_empty()) else { return true };
            w.play_sequence(who, &ev.param1, 1.0, false);
            if let Some(a) = actor.filter(|_| ev.kind == vcd_event::SEQUENCE) {
                state!(w, a, Actor).scripted += 1;
                later(w, e, or(span, 1.0), Later::SequenceDone(a));
            }
        }
        vcd_event::MOVETO => {
            if let (Some(a), Some(t)) = (actor, resolve(w, e, &ev.param1)) {
                let to = w[t].origin;
                actor::move_to(w, a, to, ev.param2.eq_ignore_ascii_case("run"), Done::Nothing, None);
            }
        }
        vcd_event::FACE | vcd_event::LOOKAT => {
            let target = resolve(w, e, &ev.param1);
            if let Some(a) = actor {
                state!(w, a, Actor).face_target = target;
                later(w, e, or(span, 1.0), Later::LookAway(a, target));
            }
        }
        vcd_event::FIRETRIGGER => {
            let n = or(atoi(&ev.param1), 1.0);
            w.fire(e, &format!("OnTrigger{n}"), Some(e));
        }
        vcd_event::LOOP => {
            let s = state!(w, e, ChoreographedScene);
            let left = s.loops_left.get(&index).copied().unwrap_or(ev.loop_count);
            if left == 0 {
                return true;
            }
            s.loops_left.insert(index, if left > 0 { left - 1 } else { -1 });
            let to = float(&ev.param1);
            s.time = to;
            s.next = scene.events.iter().position(|e| e.start >= to - 1e-6).unwrap_or(scene.events.len());
            return false;
        }
        vcd_event::STOPPOINT => {
            finish(w, e);
            return false;
        }
        _ => {}
    }
    true
}

pub(crate) fn input(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    match i.name {
        "start" => start(w, e, i.activator),
        "pause" | "resume" => {
            let s = state!(w, e, ChoreographedScene);
            if s.playing {
                s.paused = i.name == "pause";
            }
        }
        "cancel" => end(w, e, "OnCanceled", i.activator),
        "reload" => {
            let scene = w.assets.scene(&file(w, e));
            state!(w, e, ChoreographedScene).scene = scene;
        }
        "stopwaitingforactor" | "interjectresponse" => {}
        _ => {
            let target = i.name.strip_prefix("settarget").map(str::as_bytes);
            let Some([d @ b'0'..=b'9']) = target else { return w.base_input(e, i) };
            w[e].set_kv(&format!("target{}", char::from(*d)), i.value);
        }
    }
    true
}

impl SpWorld {
    /// What a scene's actors have said so far.
    pub fn spoken(&self, e: Ent) -> &[String] {
        match &self[e].kind {
            Kind::ChoreographedScene(s) => &s.spoken,
            _ => &[],
        }
    }
}
