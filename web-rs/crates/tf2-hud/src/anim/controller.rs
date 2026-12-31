//! Runs the events of a script. Time only moves when it is told, so the same calls always give the same values.
//!
//! The rules are those of the game's animation controller:
//! - an `Animate` begins at its time, from what the panel's variable is at that moment, and a new one on the same
//!   variable takes the place of the old;
//! - `RunEvent` starts another event, and `StopEvent` ends all that an event has waiting or moving. What it moved so
//!   far stays where it is;
//! - an event may run itself again and so go on for ever.

use std::collections::BTreeMap;
use std::rc::Rc;

use serde::Serialize;

use crate::anim::parse::{Act, Script, Step};
use crate::anim::{Curve, Rest};
use crate::js::{parse_float, round, same, trim, words};
use crate::scheme::Rgba;

/// How often the page moves the time on while something moves.
pub const TICK_MS: f64 = 33.0;
/// Commands carried out in one go. An event that runs itself again at once would never end.
const MOST_STEPS: usize = 5000;
/// Commands waiting, and values moving, at a time. The game's own HUD has 650 animations in all, and an event that
/// starts itself twice would fill the memory.
const MOST: usize = 2048;

/// What can be animated on a panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Alpha,
    Fg,
    Bg,
    X,
    Y,
    W,
    H,
    Shown,
}

/// A place or a size as a file writes it: `r120` is 120 from the end, `f20` is all but 20.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Side {
    /// `r`, `c`, `f` or nothing.
    pub prefix: &'static str,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Number(f64),
    Color(Rgba),
    Side(Side),
    Shown(bool),
}

/// What has been animated on one panel, by [`Channel`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look([Option<Value>; 8]);

impl Look {
    pub fn get(&self, channel: Channel) -> Option<Value> {
        self.0[channel as usize]
    }
}

/// By the panel's name in small letters.
pub type Looks = BTreeMap<String, Look>;

/// Whether that changed it.
fn put(looks: &mut Looks, panel: &str, channel: Channel, value: Value) -> bool {
    let value = Some(value);
    match looks.get_mut(panel) {
        Some(Look(look)) => std::mem::replace(&mut look[channel as usize], value) != value,
        None => {
            let mut look = Look::default();
            look.0[channel as usize] = value;
            looks.insert(panel.to_owned(), look);
            true
        }
    }
}

fn side(raw: Option<&str>) -> Option<Side> {
    let raw = trim(raw?);
    let prefix = match raw.bytes().next()? {
        b'r' | b'R' => "r",
        b'c' | b'C' => "c",
        b'f' | b'F' => "f",
        _ => "",
    };
    let number = &raw[prefix.len()..];
    let digits = number.strip_prefix('-').unwrap_or(number);
    let plain = digits.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && digits.bytes().filter(|b| *b == b'.').count() < 2
        && digits.ends_with(|c: char| c.is_ascii_digit());
    Some(Side { prefix, value: parse_float(number).filter(|_| plain)? })
}

/// What a variable of a script changes, and to what. Blur, PulseAmount, TextScan and the like cannot be seen here.
fn targets(variable: &str, target: &str, rest: Rest) -> [Option<(Channel, Value)>; 2] {
    let color = || rest.scheme.color(Some(target)).map(Value::Color);
    let parts = words(trim(target));
    let part = |at: usize| side(parts.get(at).copied()).map(Value::Side);
    let on = |channel, value: Option<Value>| value.map(|value| (channel, value));
    match variable.to_ascii_lowercase().as_str() {
        "alpha" => [on(Channel::Alpha, parse_float(target).map(Value::Number)), None],
        "fgcolor" | "textcolor" => [on(Channel::Fg, color()), None],
        "bgcolor" => [on(Channel::Bg, color()), None],
        "position" => [on(Channel::X, part(0)), on(Channel::Y, part(1))],
        "xpos" => [on(Channel::X, part(0)), None],
        "ypos" => [on(Channel::Y, part(0)), None],
        "size" => [on(Channel::W, part(0)), on(Channel::H, part(1))],
        "wide" => [on(Channel::W, part(0)), None],
        "tall" => [on(Channel::H, part(0)), None],
        _ => [None; 2],
    }
}

fn between(from: Value, to: Value, w: f64) -> Value {
    let mix = |a: f64, b: f64| a + (b - a) * w;
    match (from, to) {
        (Value::Number(a), Value::Number(b)) => Value::Number(mix(a, b)),
        (Value::Color(a), Value::Color(b)) => {
            let mix = |a, b| round(mix(a, b));
            Value::Color(Rgba { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: mix(a.a, b.a) })
        }
        (Value::Side(a), Value::Side(b)) if a.prefix == b.prefix => {
            Value::Side(Side { value: mix(a.value, b.value), ..b })
        }
        // Nothing lies between two that are measured from different sides: the second is taken half-way.
        (Value::Side(_), _) if w < 0.5 => from,
        _ => to,
    }
}

struct Waiting {
    at: f64,
    /// Of two at the same time the one that came first goes first.
    number: u64,
    event: usize,
    step: usize,
}

struct Moving {
    panel: String,
    channel: Channel,
    variable: String,
    from: Value,
    to: Value,
    curve: Curve,
    start: f64,
    duration: f64,
    event: usize,
    seed: f64,
}

#[derive(Default)]
pub struct Controller {
    script: Rc<Script>,
    waiting: Vec<Waiting>,
    moving: Vec<Moving>,
    looks: Looks,
    count: u64,
    seeds: f64,
}

impl Controller {
    pub fn new(script: Rc<Script>) -> Self {
        Self { script, ..Self::default() }
    }

    pub fn script(&self) -> &Script {
        &self.script
    }
    /// Another script begins afresh. The same again, as after an edit elsewhere, does not stop what runs.
    pub fn follow(&mut self, script: Rc<Script>) {
        if !Rc::ptr_eq(&self.script, &script) && self.script != script {
            *self = Self::new(script);
        }
    }

    /// Everything an animation has touched, as it is now.
    pub fn looks(&self) -> &Looks {
        &self.looks
    }
    /// Something waits or moves, so time still matters.
    pub fn busy(&self) -> bool {
        !self.waiting.is_empty() || !self.moving.is_empty()
    }

    /// Starts an event now and shows its first moment. False when the script has no such event.
    pub fn start(&mut self, name: &str, now: f64, rest: Rest) -> bool {
        self.advance(now, rest);
        let there = self.fire(name, now);
        if there {
            self.advance(now, rest);
        }
        there
    }

    /// Puts what an event does in the queue, for [`Controller::advance`] to do.
    pub fn fire(&mut self, name: &str, at: f64) -> bool {
        let Some(event) = self.script.find(name) else { return false };
        let steps = self.script.events().get(event).map_or(&[][..], |event| &event.steps);
        let room = MOST.saturating_sub(self.waiting.len());
        for (step, Step { start, .. }) in steps.iter().enumerate().take(room) {
            self.waiting.push(Waiting { at: at + start, number: self.count, event, step });
            self.count += 1;
        }
        true
    }

    /// Ends what an event has waiting or moving. What it moved stays where it is.
    pub fn stop(&mut self, name: &str) {
        if let Some(event) = self.script.find(name) {
            self.waiting.retain(|one| one.event != event);
            self.moving.retain(|one| one.event != event);
        }
    }

    /// Ends everything, and the HUD is again as its files say.
    pub fn reset(&mut self) {
        self.waiting.clear();
        self.moving.clear();
        self.looks.clear();
    }

    /// Moves the time to `now`, in seconds. Whether anything changed.
    pub fn advance(&mut self, now: f64, rest: Rest) -> bool {
        let script = Rc::clone(&self.script);
        let mut changed = false;
        for _ in 0..MOST_STEPS {
            let due = self.waiting.iter().enumerate().filter(|(_, one)| one.at <= now);
            let first = due.min_by(|(_, a), (_, b)| a.at.total_cmp(&b.at).then(a.number.cmp(&b.number)));
            let Some(next) = first.map(|(at, _)| at) else { break };
            let next = self.waiting.swap_remove(next);
            // What moves already is brought to this moment, for the command begins from there.
            changed |= self.glide(next.at);
            if let Some(step) = script.events().get(next.event).and_then(|event| event.steps.get(next.step)) {
                changed |= self.act(&step.act, next.at, next.event, rest);
            }
        }
        self.glide(now) || changed
    }

    fn act(&mut self, act: &Act, at: f64, event: usize, rest: Rest) -> bool {
        match act {
            Act::Animate { panel, variable, target, curve, duration } => {
                let panel = panel.to_lowercase();
                let mut changed = false;
                for (channel, to) in targets(variable, target, rest).into_iter().flatten() {
                    self.moving.retain(|one| one.channel != channel || one.panel != panel);
                    if *duration <= 0.0 {
                        changed |= put(&mut self.looks, &panel, channel, to);
                    } else if self.moving.len() < MOST {
                        let now = self.looks.get(&panel).and_then(|look| look.get(channel));
                        self.moving.push(Moving {
                            from: now.or_else(|| rest.value(&panel, channel)).unwrap_or(to),
                            panel: panel.clone(),
                            channel,
                            variable: variable.clone(),
                            to,
                            curve: *curve,
                            start: at,
                            duration: *duration,
                            event,
                            seed: self.seeds,
                        });
                        self.seeds += 1.0;
                    }
                }
                return changed;
            }
            Act::Run(name) => {
                self.fire(name, at);
            }
            Act::Stop(name) => self.stop(name),
            Act::StopAnimation { panel, variable } => {
                self.moving.retain(|one| !same(&one.panel, panel) || !same(&one.variable, variable));
            }
            Act::StopPanel(panel) => self.moving.retain(|one| !same(&one.panel, panel)),
            Act::Show { panel, on } => {
                return put(&mut self.looks, &panel.to_lowercase(), Channel::Shown, Value::Shown(*on));
            }
        }
        false
    }

    /// Brings what moves to the time `t`, and lets go of what has arrived.
    fn glide(&mut self, t: f64) -> bool {
        let looks = &mut self.looks;
        let mut changed = false;
        self.moving.retain(|one| {
            let gone = t - one.start;
            let part = gone / one.duration;
            let there = part >= 1.0;
            let value = if there {
                one.to
            } else {
                between(one.from, one.to, one.curve.weight(part, (gone * 60.0).floor(), one.seed))
            };
            changed |= put(looks, &one.panel, one.channel, value);
            !there
        });
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::panels;
    use crate::cond::PC;
    use crate::props::Reading;
    use crate::scheme::Scheme;

    fn run(text: &str, name: &str, times: &[f64]) -> Controller {
        let scheme = Scheme::default();
        let file = "p { Bar { xpos 10 } Glow { alpha 0 } }";
        let panels = panels(&["p"], &|path| (path == "p").then_some(file.into()), Reading { env: PC, minmode: false });
        let rest = Rest { panels: &panels, scheme: &scheme };
        let mut out = Controller::new(Rc::new(Script::read(text)));
        assert!(!out.fire("none", 0.0) && out.fire(name, 0.0));
        for t in times {
            out.advance(*t, rest);
        }
        out
    }
    fn alpha(of: &Controller) -> Option<Value> {
        of.looks().get("glow")?.get(Channel::Alpha)
    }

    #[test]
    fn a_second_animation_begins_where_the_first_is() {
        let text = "event E { Animate Glow Alpha 100 Linear 0 1 Animate Glow Alpha 0 Linear .5 .5 }";
        assert_eq!(alpha(&run(text, "e", &[0.75])), Some(Value::Number(25.0)));
        let end = run(text, "E", &[0.5, 0.6, 1.2]);
        assert_eq!((alpha(&end), end.busy()), (Some(Value::Number(0.0)), false));
    }

    #[test]
    fn a_script_cannot_hold_the_page_up_or_fill_its_memory() {
        let looping = run("event E { RunEvent E 0 }", "E", &[1.0]);
        assert!(looping.busy());
        let text = format!("event E {{ {} }}", "RunEvent E 0 ".repeat(5000));
        assert_eq!(run(&text, "E", &[0.0, 1.0]).waiting.len(), MOST);
        let text: String = (0..5000).map(|i| format!("Animate p{i} Alpha 1 Linear 0 9 ")).collect();
        assert!(run(&format!("event E {{ {text} }}"), "E", &[1.0]).moving.len() <= MOST);
    }

    #[test]
    fn the_same_script_again_stops_nothing() {
        let text = "event E { Animate Glow Alpha 100 Linear 0 1 }";
        let mut running = run(text, "E", &[0.5]);
        running.follow(Rc::new(Script::read(text)));
        assert!(running.busy());
        running.follow(Rc::new(Script::default()));
        assert!(!running.busy() && running.looks().is_empty());
    }
}
