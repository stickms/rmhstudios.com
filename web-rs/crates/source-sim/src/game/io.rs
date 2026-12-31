//! `sim/io.ts`: outputs and the event queue (CBaseEntityOutput, CEventQueue). Every output goes through
//! the queue, due at curtime + delay, first in first out within a time. Name lookup is the world's.

use super::entity::Handle;
use super::text::{atof, atoi};
use source_formats::keyvalues::parse_entity_output;
use std::collections::VecDeque;

/// One connection of an output.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OutputAction {
    pub target: String,
    pub input: String,
    /// "" passes the output's own value.
    pub parameter: String,
    pub delay: f64,
    /// −1 = always.
    pub times_to_fire: i64,
}

fn times(n: f64) -> i64 {
    if n.is_finite() && n != 0.0 { n as i64 } else { -1 }
}

/// "target,input,param,delay,times".
pub fn parse_output_action(value: &str) -> OutputAction {
    let p = parse_entity_output(value);
    OutputAction {
        target: p.target,
        input: p.input,
        parameter: p.parameter,
        delay: p.delay,
        times_to_fire: times(p.times_to_fire),
    }
}

/// AddOutput's colon form, "OnTrigger target:input:param:delay:times": the output and the connection.
pub fn parse_add_output(value: &str) -> Option<(&str, OutputAction)> {
    let sp = value.find(' ').filter(|&i| i > 0)?;
    let output = value[..sp].trim();
    let parts: Vec<&str> = value[sp + 1..].trim().split(':').collect();
    if parts.len() < 2 {
        return None;
    }
    let part = |i: usize| parts.get(i).copied().unwrap_or("");
    let fires = match parts.get(4) {
        Some(v) if !v.is_empty() => times(atoi(v)),
        _ => -1,
    };
    let action = OutputAction {
        target: part(0).into(),
        input: part(1).into(),
        parameter: part(2).into(),
        delay: atof(part(3)),
        times_to_fire: fires,
    };
    Some((output, action))
}

/// A named output on an entity.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct EntityOutput {
    pub name: String,
    pub actions: Vec<OutputAction>,
}

impl EntityOutput {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_owned(), actions: Vec::new() }
    }

    /// FireOutput: queues every connection; finite ones count down and go when spent.
    pub fn fire(
        &mut self,
        queue: &mut EventQueue,
        now: f64,
        activator: Option<Handle>,
        caller: Option<Handle>,
        value: &str,
        extra_delay: f64,
    ) {
        self.actions.retain_mut(|a| {
            let (value, delay) =
                if a.parameter.is_empty() { (value, a.delay + extra_delay) } else { (a.parameter.as_str(), a.delay) };
            queue.insert(QueuedEvent {
                fire_time: now + delay,
                target: Target::Name(a.target.clone()),
                input: a.input.clone(),
                value: value.to_owned(),
                activator,
                caller,
            });
            if a.times_to_fire != -1 {
                a.times_to_fire -= 1;
                return a.times_to_fire > 0;
            }
            true
        });
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Target {
    /// A name, a procedural name, a wildcard or a classname.
    Name(String),
    Entity(Handle),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct QueuedEvent {
    pub fire_time: f64,
    pub target: Target,
    pub input: String,
    pub value: String,
    pub activator: Option<Handle>,
    pub caller: Option<Handle>,
}

/// Bounds a runaway chain of events with no delay.
pub const MAX_EVENTS_PER_SERVICE: usize = 4096;

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct EventQueue {
    /// Sorted by time, first in first out within one.
    queue: VecDeque<QueuedEvent>,
}

impl EventQueue {
    pub fn insert(&mut self, event: QueuedEvent) {
        let at = self.queue.partition_point(|e| e.fire_time <= event.fire_time);
        self.queue.insert(at, event);
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// The next event due by `now`.
    pub fn pop_due(&mut self, now: f64) -> Option<QueuedEvent> {
        if self.queue.front()?.fire_time <= now + 1e-9 { self.queue.pop_front() } else { None }
    }

    /// Drops pending events `caller` sent.
    pub fn cancel_from(&mut self, caller: Handle) {
        self.queue.retain(|e| e.caller != Some(caller));
    }

    /// Drops pending `input` events aimed at `entity` directly.
    pub fn cancel_on(&mut self, entity: Handle, input: &str) {
        self.queue.retain(|e| !(e.target == Target::Entity(entity) && e.input.eq_ignore_ascii_case(input)));
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }
}
