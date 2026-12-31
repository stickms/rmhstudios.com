//! `ai/scripted.ts`: what drives actors (scripted.cpp, ai_goal_actbusy.cpp, ai_goal_police.cpp,
//! ai_scripted_conditions, monstermaker.cpp).
//!
//! scripted_sequence: the actor goes to the script's place, idles until BeginSequence, then plays entry,
//! action and post-idle; the action's model events come out as OnScriptEventNN.

use super::actor::{self, Done, actor, is_actor};
use crate::entities::base::{Ent, Input, Kind, float, state};
use crate::math::{hypot2, hypot3, js_number_to_string};
use crate::world::SpWorld;
use source_formats::keyvalues::BspEntity;
use source_formats::math::{Vec3, js};
use source_sim::game::io::{QueuedEvent, Target};
use source_sim::game::text::atoi;

const SCRIPT_EVENT_FIREEVENT: i32 = 1003;
const SCRIPT_EVENT_FIRE_INPUT: i32 = 1100;

/// The living actor a script names, by name and then by class.
fn find_actor(w: &SpWorld, name: &str, caller: Ent, activator: Option<Ent>) -> Option<Ent> {
    if name.is_empty() {
        return None;
    }
    let able = |&e: &Ent| is_actor(w, e) && !actor(w, e).dead;
    let named = w.all_by_name(name, Some(caller), activator, Some(caller)).into_iter().find(able);
    named.or_else(|| w.all_by_classname(name).into_iter().find(able))
}

/// `m_fMoveTo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MoveMode {
    No,
    /// 3, a custom move, is walked too.
    #[default]
    Walk,
    Run,
    Instant,
    Turn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    None,
    Moving,
    /// Waiting at the mark.
    Idle,
    Playing,
    Post,
    Done,
}

#[derive(Clone, Debug, Default)]
pub struct ScriptedSequence {
    actor: Option<Ent>,
    pub phase: Phase,
    /// What waits for the actor's arrival: nothing, or the sequence, with who asked for it.
    then_play: Option<Option<Ent>>,
    mark_yaw: f64,
    /// Whose sequence plays, and who asked for it.
    playing: Option<(Ent, Option<Ent>)>,
    ended: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ActBusyQueue(Vec<Ent>);

#[derive(Clone, Debug, Default)]
pub struct GoalPolice {
    knock_out: bool,
    warnings: u32,
    next_warn: f64,
}

#[derive(Clone, Debug)]
pub struct ScriptConditions {
    disabled: bool,
    since: f64,
}

impl Default for ScriptConditions {
    fn default() -> Self {
        ScriptConditions { disabled: true, since: -1.0 }
    }
}

#[derive(Clone, Debug)]
pub struct NpcMaker {
    disabled: bool,
    max_count: f64,
    max_live: f64,
    spawned: f64,
    children: Vec<Ent>,
}

impl Default for NpcMaker {
    fn default() -> Self {
        NpcMaker { disabled: true, max_count: 1.0, max_live: 1.0, spawned: 0.0, children: Vec::new() }
    }
}

pub(crate) fn spawn(w: &mut SpWorld, e: Ent) {
    w.base_spawn(e);
    let now = w.curtime;
    let ent = &mut w[e];
    let start_disabled = ent.kv_bool("StartDisabled", true);
    let num = |k: &str, d: f64| ent.core.kv_number(k, d);
    match &mut ent.kind {
        Kind::AiGoalPolice(g) => {
            g.knock_out = ent.core.spawnflags & 2 != 0;
            ent.set_think(Some(check_police), now + 0.5);
        }
        Kind::AiScriptConditions(c) => {
            c.disabled = start_disabled;
            ent.set_think(Some(check_conditions), now + 0.2);
        }
        Kind::NpcMaker(m) => {
            m.disabled = start_disabled;
            m.max_count = num("MaxNPCCount", 1.0);
            m.max_live = num("MaxLiveChildren", 1.0);
            let every = num("SpawnFrequency", -1.0);
            if every > 0.0 {
                ent.set_think(Some(make_on_time), now + every);
            }
        }
        _ => {}
    }
}

pub(crate) fn activate(w: &mut SpWorld, e: Ent) {
    if w[e].spawnflags & 16 != 0 {
        let at = w.curtime + 0.1;
        w[e].set_think(Some(|w, e| begin(w, e, None)), at);
    }
}

/// An actor arrived where `done` sent it, or gave up on the way.
pub(super) fn arrived(w: &mut SpWorld, a: Ent, done: Done, ok: bool) {
    match done {
        Done::Script { script, mode } => {
            if !ok {
                let (o, yaw) = (w[script].origin, state!(w, script, ScriptedSequence).mark_yaw);
                actor::teleport_to(w, a, o, yaw);
            }
            at_mark(w, script, a, mode);
        }
        Done::Schedule(s) => w.fire(s, if ok { "OnSucceed" } else { "OnFail" }, Some(a)),
        Done::Busy { goal, hint } => started_busy(w, goal, hint, a),
        Done::LeftQueue(q) => w.fire(q, "OnNPCLeftQueue", Some(a)),
        Done::Nothing | Done::Remove => {}
    }
}

// ─── scripted_sequence ───

fn resolve_actor(w: &mut SpWorld, e: Ent, activator: Option<Ent>) -> Option<Ent> {
    let known = state!(w, e, ScriptedSequence).actor.filter(|&a| !w[a].removed && !actor(w, a).dead);
    let found = known.or_else(|| find_actor(w, w[e].kv_string("m_iszEntity", ""), e, activator));
    state!(w, e, ScriptedSequence).actor = found;
    found
}

/// Brings the actor to the mark; `then_play` is who asked for the sequence that follows.
fn move_to_position(w: &mut SpWorld, e: Ent, activator: Option<Ent>, then_play: Option<Option<Ent>>) {
    let Some(a) = resolve_actor(w, e, activator) else {
        return w.fire(e, "OnCancelFailedSequence", activator);
    };
    state!(w, a, Actor).scripted += 1;
    let mode = match w[e].kv_number("m_fMoveTo", 1.0) {
        0.0 => MoveMode::No,
        2.0 => MoveMode::Run,
        4.0 => MoveMode::Instant,
        5.0 => MoveMode::Turn,
        _ => MoveMode::Walk,
    };
    let (o, yaw) = (w[e].origin, w[e].angles.y);
    let s = state!(w, e, ScriptedSequence);
    s.mark_yaw = yaw;
    s.then_play = then_play;
    let from = w[a].origin;
    if matches!(mode, MoveMode::No | MoveMode::Turn) || hypot2(from.x - o.x, from.y - o.y) < 4.0 {
        at_mark(w, e, a, mode);
    } else if mode == MoveMode::Instant {
        actor::teleport_to(w, a, o, yaw);
        at_mark(w, e, a, mode);
    } else {
        state!(w, e, ScriptedSequence).phase = Phase::Moving;
        actor::move_to(w, a, o, mode == MoveMode::Run, Done::Script { script: e, mode }, Some(yaw));
    }
}

fn at_mark(w: &mut SpWorld, e: Ent, a: Ent, mode: MoveMode) {
    let s = state!(w, e, ScriptedSequence);
    let (yaw, then) = (s.mark_yaw, s.then_play.take());
    s.phase = Phase::Idle;
    if mode != MoveMode::No {
        state!(w, a, Actor).ideal_yaw = Some(yaw);
    }
    let idle = w[e].kv_str("m_iszIdle");
    if !idle.is_empty() {
        w.play_sequence(a, &idle, 1.0, true);
    }
    if let Some(activator) = then {
        play(w, e, activator);
    }
}

fn begin(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    let s = state!(w, e, ScriptedSequence);
    match s.phase {
        Phase::None | Phase::Done => {
            s.ended = false;
            move_to_position(w, e, activator, Some(activator));
        }
        Phase::Idle | Phase::Post => play(w, e, activator),
        // An actor on its way for MoveToPosition only waits there.
        Phase::Moving | Phase::Playing => {}
    }
}

fn play(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    let s = state!(w, e, ScriptedSequence);
    let Some(a) = s.actor else { return };
    s.phase = Phase::Playing;
    s.playing = Some((a, activator));
    let now = w.curtime;
    let entry = w[e].kv_str("m_iszEntry");
    let mut at = now;
    if !entry.is_empty() {
        at += w.play_sequence(a, &entry, 1.0, false);
    }
    w[e].set_think(Some(play_action), js::max(at, now));
}

fn play_action(w: &mut SpWorld, e: Ent) {
    let Some((a, activator)) = state!(w, e, ScriptedSequence).playing else { return };
    w.fire(e, "OnBeginSequence", activator);
    let looped = w[e].kv_bool("m_bLoopActionSequence", false);
    let action = w[e].kv_str("m_iszPlay");
    let mut d = 0.0;
    if !action.is_empty() {
        d = w.play_sequence(a, &action, 1.0, looped);
        schedule_events(w, e, &action, d);
    }
    if !looped {
        let at = w.curtime + js::max(d, 0.1);
        w[e].set_think(Some(end_sequence), at);
    }
}

/// The action's model events, each at its time.
fn schedule_events(w: &mut SpWorld, e: Ent, sequence: &str, duration: f64) {
    let Some(a) = state!(w, e, ScriptedSequence).actor else { return };
    let Some(seq) = w.find_sequence(a, sequence) else { return };
    let now = w.curtime;
    for ev in seq.events {
        let at = now + ev.cycle * duration;
        let (to, input, value, caller) =
            if ev.event == SCRIPT_EVENT_FIREEVENT || ev.name.to_uppercase() == "SCRIPT_EVENT_FIREEVENT" {
                let n = atoi(&ev.options);
                let n = if n == 0.0 { 1.0 } else { n };
                (e, "FireScriptEvent".to_owned(), js_number_to_string(n), e)
            } else if ev.event == SCRIPT_EVENT_FIRE_INPUT {
                (a, ev.options, String::new(), a)
            } else {
                continue;
            };
        w.queue.insert(QueuedEvent {
            fire_time: now + (at - now),
            target: Target::Entity(to),
            input,
            value,
            activator: Some(a),
            caller: Some(caller),
        });
    }
}

/// Free for good, or to begin again (flag 4).
fn resting(w: &SpWorld, e: Ent) -> Phase {
    if w[e].spawnflags & 4 != 0 { Phase::None } else { Phase::Done }
}

fn end_sequence(w: &mut SpWorld, e: Ent) {
    let s = state!(w, e, ScriptedSequence);
    if s.ended {
        return;
    }
    s.ended = true;
    s.phase = Phase::Post;
    let who = s.actor;
    if let Some(a) = who {
        let post = w[e].kv_str("m_iszPostIdle");
        if post.is_empty() {
            actor::play_activity(w, a, "ACT_IDLE");
        } else {
            w.play_sequence(a, &post, 1.0, true);
        }
        release(w, a);
    }
    w.fire(e, "OnEndSequence", who);
    let next = w[e].kv_str("m_iszNextScript");
    if !next.is_empty() {
        for n in w.all_by_name(&next, None, None, None) {
            if matches!(w[n].kind, Kind::ScriptedSequence(_)) {
                begin(w, n, who);
            }
        }
    }
    state!(w, e, ScriptedSequence).phase = resting(w, e);
}

fn release(w: &mut SpWorld, a: Ent) {
    let a = state!(w, a, Actor);
    a.scripted = (a.scripted - 1).max(0);
}

fn cancel(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    let s = state!(w, e, ScriptedSequence);
    if matches!(s.phase, Phase::None | Phase::Done) {
        return;
    }
    let who = s.actor;
    w[e].set_think(None, -1.0);
    if let Some(a) = who {
        state!(w, a, Actor).goal = None;
        release(w, a);
        actor::play_activity(w, a, "ACT_IDLE");
    }
    state!(w, e, ScriptedSequence).phase = resting(w, e);
    w.fire(e, "OnCancelSequence", activator);
}

// ─── Schedules, busy hints, queues ───

/// aiscripted_schedule's StartSchedule: 1 and 4 walk to the goal, 2, 5 and 6 run.
fn start_schedule(w: &mut SpWorld, e: Ent, i: &Input) {
    let a = find_actor(w, w[e].kv_string("m_iszEntity", ""), e, i.activator);
    let goal = w.find_for(e, w[e].kv_string("goalent", ""), i.activator, i.caller);
    if let (Some(a), Some(goal)) = (a, goal) {
        let run = [2.0, 5.0, 6.0].contains(&w[e].kv_number("schedule", 1.0));
        let to = w[goal].origin;
        actor::move_to(w, a, to, run, Done::Schedule(e), None);
    }
}

fn started_busy(w: &mut SpWorld, goal: Ent, hint: Ent, a: Ent) {
    let yaw = w[hint].angles.y;
    state!(w, a, Actor).ideal_yaw = Some(yaw);
    w.fire(goal, "OnNPCStartedBusy", Some(a));
    w.fire(hint, "OnNPCStartedUsing", Some(a));
}

fn nearest_hint(w: &SpWorld, e: Ent, a: Ent) -> Option<Ent> {
    let range = w[e].kv_number("busysearchrange", 2048.0);
    let mut best = None;
    let mut nearest = f64::INFINITY;
    for h in w.entities() {
        if w[h].classname != "info_node_hint" {
            continue;
        }
        let d = hypot2(w[h].origin.x - w[a].origin.x, w[h].origin.y - w[a].origin.y);
        if d < nearest && d < range {
            nearest = d;
            best = Some(h);
        }
    }
    best
}

fn send_to_hint(w: &mut SpWorld, e: Ent, a: Ent, hint: Option<Ent>, teleport: bool) {
    let Some(hint) = hint.or_else(|| nearest_hint(w, e, a)) else { return };
    let (o, yaw) = (w[hint].origin, w[hint].angles.y);
    if teleport {
        actor::teleport_to(w, a, o, yaw);
        started_busy(w, e, hint, a);
    } else {
        actor::move_to(w, a, o, false, Done::Busy { goal: e, hint }, Some(yaw));
    }
}

/// `value.split(/\s+/)[n]`: the first is "" when the value begins with a space.
fn js_word(value: &str, n: usize) -> &str {
    let skip = usize::from(value.starts_with(char::is_whitespace));
    if n < skip { "" } else { value.split_whitespace().nth(n - skip).unwrap_or("") }
}

fn input_busy(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let word = |n: usize| js_word(i.value, n);
    match i.name {
        "activate" => {
            if let Some(a) = find_actor(w, w[e].kv_string("actor", ""), e, i.activator) {
                send_to_hint(w, e, a, None, false);
            }
        }
        "forcenpctoactbusy" => {
            let hint = if word(1).is_empty() { None } else { w.find_by_name(word(1)) };
            if let Some(a) = find_actor(w, word(0), e, i.activator) {
                send_to_hint(w, e, a, hint, word(2).eq_ignore_ascii_case("teleport"));
            }
        }
        "forcethisnpctoactbusy" => {
            if let Some(a) = find_actor(w, i.value, e, i.activator) {
                send_to_hint(w, e, a, None, false);
            }
        }
        "forcethisnpctoleave" => {
            if let Some(a) = find_actor(w, i.value, e, i.activator) {
                w.fire(e, "OnNPCLeft", Some(a));
                w.fire(e, "OnNPCFinishedBusy", Some(a));
            }
        }
        "deactivate" | "setbusysearchrange" => {}
        _ => return w.base_input(e, i),
    }
    true
}

/// Everyone to the node of their number.
fn place_queue(w: &mut SpWorld, e: Ent) {
    let nodes: Vec<Ent> = (1..=20)
        .map(|n| w[e].kv_str(&format!("node{n:02}")))
        .filter(|n| !n.is_empty())
        .filter_map(|n| w.find_by_name(&n))
        .collect();
    let queue = state!(w, e, AiGoalActBusyQueue).0.clone();
    for (a, n) in queue.into_iter().zip(nodes) {
        let (o, yaw) = (w[n].origin, w[n].angles.y);
        actor::move_to(w, a, o, false, Done::Nothing, Some(yaw));
    }
}

fn enqueue(w: &mut SpWorld, e: Ent, a: Ent) {
    let q = &mut state!(w, e, AiGoalActBusyQueue).0;
    if !q.contains(&a) {
        q.push(a);
    }
}

fn input_queue(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    match i.name {
        "activate" => {
            let name = w[e].kv_str("actor");
            for a in w.all_by_name(&name, None, None, None) {
                if is_actor(w, a) {
                    enqueue(w, e, a);
                }
            }
            place_queue(w, e);
        }
        "forcenpctoactbusy" | "forcethisnpctoactbusy" => {
            if let Some(a) = find_actor(w, js_word(i.value, 0), e, i.activator) {
                enqueue(w, e, a);
            }
            place_queue(w, e);
        }
        "movequeueup" => {
            let q = &mut state!(w, e, AiGoalActBusyQueue).0;
            if !q.is_empty() {
                let first = q.remove(0);
                w.fire(e, "OnNPCStartedLeavingQueue", Some(first));
                let goal = w[e].kv_str("leaving_goal");
                match w.find_by_name(&goal) {
                    Some(leave) => {
                        let to = w[leave].origin;
                        actor::move_to(w, first, to, false, Done::LeftQueue(e), None);
                    }
                    None => w.fire(e, "OnNPCLeftQueue", Some(first)),
                }
            }
            place_queue(w, e);
        }
        "forcethisnpctoleave" => {
            if let Some(a) = find_actor(w, i.value, e, i.activator) {
                state!(w, e, AiGoalActBusyQueue).0.retain(|&q| q != a);
                w.fire(e, "OnNPCLeftQueue", Some(a));
                place_queue(w, e);
            }
        }
        "playerstartedblocking" | "playerstoppedblocking" => {}
        _ => return w.base_input(e, i),
    }
    true
}

// ─── The guarded place, conditions ───

/// CAI_PoliceGoal: a player inside the radius is warned three times, then knocked out if that is allowed.
fn check_police(w: &mut SpWorld, e: Ent) {
    let now = w.curtime;
    w[e].set_think(Some(check_police), now + 0.2);
    if w.p().dead {
        return;
    }
    let r = w[e].kv_number("policeradius", 512.0);
    let target = w[e].kv_string("policetarget", "");
    let c = if target.is_empty() { None } else { w.find_by_name(target) }.unwrap_or(e);
    let (p, c) = (w[w.player].origin, w[c].origin);
    let d = hypot2(p.x - c.x, p.y - c.y);
    let g = state!(w, e, AiGoalPolice);
    if d > r {
        if d > r * 1.5 {
            g.warnings = 0;
        }
        return;
    }
    if now < g.next_warn {
        return;
    }
    g.next_warn = now + 2.0;
    g.warnings += 1;
    let output = match g.warnings {
        1 => "OnFirstWarning",
        2 => "OnSecondWarning",
        3 => "OnLastWarning",
        _ if g.knock_out => {
            g.warnings = 0;
            "OnKnockOut"
        }
        _ => return,
    };
    w.fire(e, output, Some(w.player));
}

/// The player near the actor and near the target for RequiredTime.
fn check_conditions(w: &mut SpWorld, e: Ent) {
    let now = w.curtime;
    w[e].set_think(Some(check_conditions), now + 0.1);
    if state!(w, e, AiScriptConditions).disabled {
        return;
    }
    let p: Vec3 = w[w.player].origin;
    let near = |name: &str, within: &str| {
        let name = w[e].kv_string(name, "");
        let who = if name.is_empty() { None } else { w.find_by_name(name) };
        let within = w[e].kv_number(within, 0.0);
        who.is_none_or(|t| within <= 0.0 || hypot3(p - w[t].origin) <= within)
    };
    let ok = near("Actor", "PlayerActorProximity") && near("Target", "PlayerTargetProximity");
    let required = w[e].kv_number("RequiredTime", 0.0);
    let c = state!(w, e, AiScriptConditions);
    if !ok {
        c.since = -1.0;
        return;
    }
    if c.since < 0.0 {
        c.since = now;
    }
    if now - c.since >= required {
        *c = ScriptConditions::default();
        w.fire(e, "OnConditionsSatisfied", Some(w.player));
    }
}

// ─── npc_maker ───

fn make_on_time(w: &mut SpWorld, e: Ent) {
    let every = w[e].kv_number("SpawnFrequency", -1.0);
    if !state!(w, e, NpcMaker).disabled {
        make(w, e);
    }
    if every > 0.0 {
        let at = w.curtime + every;
        w[e].set_think(Some(make_on_time), at);
    }
}

fn spawn_point(w: &mut SpWorld, e: Ent) -> (Vec3, f64) {
    let group = w[e].kv_str("DestinationGroup");
    let dests = if group.is_empty() { Vec::new() } else { w.all_by_name(&group, None, None, None) };
    let mut at = e;
    if !dests.is_empty() {
        at = dests[(w.random() * dests.len() as f64).floor() as usize % dests.len()];
    }
    (w[at].origin, w[at].angles.y)
}

fn make(w: &mut SpWorld, e: Ent) {
    let mut children = std::mem::take(&mut state!(w, e, NpcMaker).children);
    children.retain(|&c| !w[c].removed && !matches!(&w[c].kind, Kind::Actor(a) if a.dead));
    let live = children.len() as f64;
    let m = state!(w, e, NpcMaker);
    m.children = children;
    if (m.max_count >= 0.0 && m.spawned >= m.max_count) || live >= m.max_live {
        return;
    }
    let (pos, yaw) = spawn_point(w, e);
    let name = w[e].kv_str("NPCTargetname");
    let made = if w[e].classname == "npc_template_maker" {
        let template = w[e].kv_str("TemplateName").to_lowercase();
        let Some(kv) = w.templates.get(&template).cloned() else { return };
        let own = |k: &str| matches!(k.to_lowercase().as_str(), "origin" | "angles" | "spawnflags");
        let mut props: Vec<(String, String)> = kv.props.iter().filter(|(k, _)| !own(k)).cloned().collect();
        let n = js_number_to_string;
        let flags = js::to_int32(atoi(kv.get("spawnflags").unwrap_or("0"))) & !2048;
        props.push(("origin".into(), format!("{} {} {}", n(pos.x), n(pos.y), n(pos.z))));
        props.push(("angles".into(), format!("0 {} 0", n(yaw))));
        props.push(("spawnflags".into(), flags.to_string()));
        if !name.is_empty() {
            props.push(("targetname".into(), name));
        }
        w.spawn_entity(kv.classname(), Some(BspEntity { props }), |_, _| {})
    } else {
        let class = w[e].kv_string("NPCType", "npc_citizen").to_owned();
        w.spawn_entity(&class, None, |w, c| {
            w[c].origin = pos;
            w[c].angles.y = yaw;
            if !name.is_empty() {
                w[c].set_targetname(&name);
            }
        })
    };
    let m = state!(w, e, NpcMaker);
    m.spawned += 1.0;
    m.children.push(made);
    let all = m.max_count >= 0.0 && m.spawned >= m.max_count;
    w.fire(e, "OnSpawnNPC", Some(made));
    if all {
        w.fire(e, "OnAllSpawned", Some(made));
    }
}

fn input_maker(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let v = float(i.value);
    let every = w[e].kv_number("SpawnFrequency", -1.0);
    let m = state!(w, e, NpcMaker);
    match i.name {
        "spawn" => make(w, e),
        "enable" => {
            m.disabled = false;
            if every > 0.0 {
                make(w, e);
            }
        }
        "disable" => m.disabled = true,
        "toggle" => m.disabled = !m.disabled,
        "addmaxchildren" => m.max_count += v,
        "setmaxchildren" => m.max_count = v,
        "setmaxlivechildren" => m.max_live = v,
        "setspawnfrequency" => {}
        _ => return w.base_input(e, i),
    }
    true
}

pub(crate) fn input(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    match (&mut w[e].kind, i.name) {
        (Kind::ScriptedSequence(_), "beginsequence") => begin(w, e, i.activator),
        (Kind::ScriptedSequence(s), "movetoposition") => {
            if matches!(s.phase, Phase::None | Phase::Done) {
                move_to_position(w, e, i.activator, None);
            }
        }
        (Kind::ScriptedSequence(_), "cancelsequence") => cancel(w, e, i.activator),
        (Kind::ScriptedSequence(_), "firescriptevent") => {
            let n = atoi(i.value);
            let n = js::max(1.0, js::min(8.0, if n == 0.0 { 1.0 } else { n }));
            w.fire(e, &format!("OnScriptEvent0{n}"), i.activator);
        }
        (Kind::ScriptedSequence(_), "scriptplayerdeath") => {}
        (Kind::AiScriptedSchedule, "startschedule") => start_schedule(w, e, i),
        (Kind::AiScriptedSchedule, "stopschedule") => {
            if let Some(a) = find_actor(w, w[e].kv_string("m_iszEntity", ""), e, i.activator) {
                actor::stop_moving(w, a, false);
            }
        }
        (Kind::AiGoalActBusy, _) => return input_busy(w, e, i),
        (Kind::AiGoalActBusyQueue(_), _) => return input_queue(w, e, i),
        (Kind::AiGoalPolice(g), "enableknockout") => g.knock_out = true,
        (Kind::AiGoalPolice(g), "disableknockout") => g.knock_out = false,
        (Kind::AiGoalPolice(_), "activate" | "deactivate") => {}
        (Kind::AiScriptConditions(c), "enable") => c.disabled = false,
        (Kind::AiScriptConditions(c), "disable") => c.disabled = true,
        (Kind::NpcMaker(_), _) => return input_maker(w, e, i),
        _ => return w.base_input(e, i),
    }
    true
}
