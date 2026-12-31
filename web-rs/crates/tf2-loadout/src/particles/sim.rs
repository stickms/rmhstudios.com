//! An effect as it plays: its systems, their particles and the control points they hang on.

use std::rc::Rc;

use super::acts::{Act, Constraint, Driver, Force, Initializer, Now, On, remapped};
use super::bundle::{Bundle, Definition, Params, Value};
use super::stage::Stage;
use crate::math::{Quat, V3, v3};

/// Seconds of one step, whatever the screen does.
const STEP: f64 = 1.0 / 60.0;
/// Particles of one effect, all systems together, and of one system.
const MOST: f64 = 16000.0;
const MOST_OF_ONE: f64 = 4000.0;
/// Systems of one effect, and how deep one is under another.
const MOST_SYSTEMS: usize = 1024;
const DEEPEST: usize = 64;

/// A place an effect hangs on, in the game's space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ControlPoint {
    pub position: V3,
    pub rotation: Quat,
    /// Where it was a step ago.
    pub previous: V3,
    pub previous_rotation: Quat,
}

impl ControlPoint {
    fn keep(&mut self) {
        (self.previous, self.previous_rotation) = (self.position, self.rotation);
    }
}

/// What a particle was born with. Those that are not kept are put back to it at every step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct First {
    pub color: V3,
    pub radius: f64,
    pub alpha: f64,
    pub roll: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Particle {
    /// It draws its random numbers by this.
    pub id: i64,
    /// Seconds of its system's time.
    pub born: f64,
    pub age: f64,
    pub life: f64,
    /// In the game's units.
    pub radius: f64,
    pub alpha: f64,
    pub alpha2: f64,
    /// Radians.
    pub roll: f64,
    pub yaw: f64,
    pub roll_speed: f64,
    pub sequence: f64,
    pub sequence2: f64,
    /// Seconds of its way a trail is long.
    pub trail: f64,
    /// The part of the model it is on, and where on it.
    pub hitbox: Option<u32>,
    pub on_hitbox: V3,
    pub on_path: f64,
    pub dead: bool,
    pub position: V3,
    pub previous: V3,
    pub velocity: V3,
    /// sRGB, 0 to 1.
    pub color: V3,
    pub first: First,
}

impl Particle {
    /// A number from 0 to 1, always the same of a channel.
    pub fn random(&self, channel: i32) -> f64 {
        let id = self.id.wrapping_add(1) as i32;
        let mut h = id.wrapping_mul(0x9e37_79b1_u32 as i32) as u32
            ^ channel.wrapping_add(1).wrapping_mul(0x85eb_ca6b_u32 as i32) as u32;
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        f64::from(h ^ (h >> 15)) / 4_294_967_296.0
    }
}

#[derive(Debug)]
enum Rate {
    /// All at once: the most, and the least or below 0 for always the most. The last is a part of a point that sizes
    /// it.
    Once(f64, f64, Option<(i32, usize)>),
    Steady(f64),
    /// Between two, as noise goes: the time's offset and scale, and whether it is folded and turned over.
    Noise {
        min: f64,
        max: f64,
        offset: f64,
        scale: f64,
        fold: bool,
        invert: bool,
    },
}

#[derive(Debug)]
struct Emitter {
    rate: Rate,
    start: f64,
    /// 0 is no end.
    length: f64,
    by_parent: bool,
}

impl Emitter {
    fn new(function: &str, o: &Params) -> Self {
        let rate = match function {
            "emit_instantaneously" => {
                let point = o.index("emission count scale control point", -1);
                let part = o.n("emission count scale control point field") as usize;
                let scale = (point >= 0).then_some((point, part));
                Rate::Once(o.number("num_to_emit", 100.0), o.number("num_to_emit_minimum", -1.0), scale)
            }
            "emit noise" => Rate::Noise {
                min: o.n("emission minimum"),
                max: o.number("emission maximum", 100.0),
                offset: o.n("time coordinate offset"),
                scale: o.number("time noise coordinate scale", 1.0),
                fold: o.yes("absolute value"),
                invert: o.yes("invert absolute value"),
            },
            _ => Rate::Steady(o.number("emission_rate", 100.0)),
        };
        Self {
            rate,
            start: o.n("emission_start_time"),
            length: o.n("emission_duration"),
            by_parent: o.yes("use parent particles for emission scaling"),
        }
    }
}

/// What a system is told to do, read once.
#[derive(Debug, Default)]
struct Plan {
    capacity: f64,
    initial: f64,
    group: f64,
    /// Particles die with their lives. Without an operator that says so they stay.
    decays: bool,
    newborn: Particle,
    emitters: Vec<Emitter>,
    initializers: Vec<Initializer>,
    acts: Vec<Act>,
    drivers: Vec<Driver>,
    forces: Vec<Force>,
    constraints: Vec<Constraint>,
}

impl Plan {
    fn new(definition: &Definition, bundle: &Bundle, unknown: &mut Vec<String>) -> Self {
        let mut miss = |name: &str| {
            if !unknown.iter().any(|had| had == name) {
                unknown.push(name.to_owned());
            }
        };
        let o = &definition.options;
        let color = match o.0.get("color") {
            Some(Value::List(all)) => all.as_slice(),
            _ => &[],
        };
        // A list that is there and is too short has parts that are no numbers.
        let part = |i: usize| if color.is_empty() { 1.0 } else { color.get(i).map_or(f64::NAN, |v| v / 255.0) };
        let mut plan = Self {
            capacity: o.number("max_particles", 1000.0).clamp(1.0, MOST_OF_ONE),
            initial: o.n("initial_particles"),
            group: o.n("group id"),
            newborn: Particle {
                life: 1.0,
                radius: o.number("radius", 5.0),
                alpha: color.get(3).map_or(1.0, |v| v / 255.0),
                alpha2: 1.0,
                roll: o.n("rotation"),
                roll_speed: o.n("rotation_speed"),
                sequence: o.n("sequence_number"),
                sequence2: o.n("sequence_number 1"),
                trail: 0.1,
                color: v3(part(0), part(1), part(2)),
                ..Particle::default()
            },
            ..Self::default()
        };
        let material = definition.material.as_deref().and_then(|name| bundle.materials.get(name));
        for (at, op) in definition.initializers.iter().enumerate() {
            match Initializer::new(op, at, material) {
                Some(one) => plan.initializers.push(one),
                None => miss(&op.function),
            }
        }
        plan.initializers.sort_by_key(Initializer::is_last);
        for (at, op) in definition.operators.iter().enumerate() {
            plan.decays |= matches!(op.function.as_str(), "lifespan decay" | "alpha fade and decay");
            if let Some(act) = Act::new(op, at) {
                plan.acts.push(act);
            } else if let Some(driver) = Driver::new(op) {
                plan.drivers.push(driver);
            } else {
                miss(&op.function);
            }
        }
        for op in &definition.forces {
            match Force::new(op) {
                Some(one) => plan.forces.push(one),
                None => miss(&op.function),
            }
        }
        for op in &definition.constraints {
            match Constraint::new(op) {
                Some(one) => plan.constraints.push(one),
                None => miss(&op.function),
            }
        }
        for op in &definition.emitters {
            if !matches!(op.function.as_str(), "emit_continuously" | "emit_instantaneously" | "emit noise") {
                miss(&op.function);
            }
            plan.emitters.push(Emitter::new(&op.function, &op.params));
        }
        for op in &definition.renderers {
            if super::draw::Shape::of(&op.function).is_none() {
                miss(&op.function);
            }
        }
        plan
    }
}

/// One system of an effect. A system that is used twice is there twice.
#[derive(Clone, Debug)]
pub struct System {
    /// Its name in the bundle.
    pub name: String,
    /// Its place among the effect's systems, which has those above before those under them.
    pub parent: Option<usize>,
    pub particles: Vec<Particle>,
    /// Seconds. It starts this long after its parent.
    pub time: f64,
    delay: f64,
    /// How many it has made.
    pub emitted: u64,
    /// The mean speed of its particles at this step.
    pub average: V3,
    plan: Rc<Plan>,
    seed: f64,
    /// For each emitter: how much of a particle it has made, or how many times it has gone off.
    made: Vec<f64>,
    started: bool,
    ran: bool,
    /// Points it set itself, and those its parent gave it.
    own: Vec<(i32, ControlPoint)>,
    given: Vec<(i32, ControlPoint)>,
}

/// Where a point was found, for one that others may move meanwhile.
#[derive(Clone, Copy)]
enum Place {
    Own(usize, usize),
    Given(usize, usize),
    World(usize),
}

/// Why a bundle cannot be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unplayable {
    /// A system is under itself, or there are too many.
    Endless,
    Missing(String),
}

#[derive(Clone, Debug)]
pub struct Simulation {
    pub systems: Vec<System>,
    /// Where the player stands, in the game's space. It is the floor too.
    pub player: V3,
    /// Operators the bundle names and nothing here does.
    pub unknown: Vec<String>,
    pub time: f64,
    pub dt: f64,
    points: Vec<(i32, ControlPoint)>,
    remaining: f64,
    left: f64,
    /// Seconds after which those that go off once go off again. 0 is never.
    again: f64,
    stopped: bool,
}

fn found(all: &[(i32, ControlPoint)], index: i32) -> Option<usize> {
    all.iter().position(|(had, _)| *had == index)
}

impl Simulation {
    pub fn new(bundle: &Bundle) -> Result<Self, Unplayable> {
        let again = bundle.said("refire_time").and_then(super::bundle::number).unwrap_or(0.0).max(0.0);
        let mut out = Self {
            systems: Vec::new(),
            player: V3::ZERO,
            unknown: Vec::new(),
            time: 0.0,
            dt: STEP,
            points: vec![(0, ControlPoint::default())],
            remaining: MOST,
            left: 0.0,
            again,
            stopped: false,
        };
        out.make(bundle, &bundle.system, None, 0.0, &mut Vec::new())?;
        Ok(out)
    }

    fn make<'a>(
        &mut self,
        bundle: &'a Bundle,
        name: &'a str,
        parent: Option<usize>,
        delay: f64,
        above: &mut Vec<&'a str>,
    ) -> Result<(), Unplayable> {
        let at = self.systems.len();
        if above.contains(&name) || above.len() >= DEEPEST || at >= MOST_SYSTEMS {
            return Err(Unplayable::Endless);
        }
        let definition = bundle.systems.get(name).ok_or_else(|| Unplayable::Missing(name.to_owned()))?;
        let plan = Rc::new(Plan::new(definition, bundle, &mut self.unknown));
        self.systems.push(System {
            name: name.to_owned(),
            parent,
            particles: Vec::new(),
            time: 0.0 - delay,
            delay,
            emitted: 0,
            average: V3::ZERO,
            seed: at as f64 * 104_729.0 + bundle.id,
            made: vec![0.0; plan.emitters.len()],
            plan,
            started: false,
            ran: false,
            own: Vec::new(),
            given: Vec::new(),
        });
        above.push(name);
        for child in &definition.children {
            self.make(bundle, &child.system, Some(at), child.delay, above)?;
        }
        above.pop();
        Ok(())
    }

    // ── Points ──────────────────────────────────────────────────────────────────────────────────────────────────────

    /// A control point of the whole effect, made if it is not there. Move it before [`advance`](Self::advance), which
    /// moves it there step by step; `previous` is where it was.
    pub fn point(&mut self, index: i32) -> &mut ControlPoint {
        let at = found(&self.points, index).unwrap_or_else(|| {
            self.points.push((index, ControlPoint::default()));
            self.points.len() - 1
        });
        &mut self.points[at].1
    }

    /// Point 0, which is always there.
    pub fn first_point(&self) -> &ControlPoint {
        self.at(Place::World(0))
    }

    /// As if every point had always been where it is.
    pub fn settle(&mut self) {
        self.points.iter_mut().for_each(|(_, point)| point.keep());
    }

    fn place(&self, system: usize, index: i32) -> Place {
        let mut next = Some(system);
        while let Some(at) = next {
            let system = &self.systems[at];
            if let Some(i) = found(&system.own, index) {
                return Place::Own(at, i);
            }
            if let Some(i) = found(&system.given, index) {
                return Place::Given(at, i);
            }
            next = system.parent;
        }
        Place::World(found(&self.points, index).unwrap_or(0))
    }

    fn at(&self, place: Place) -> &ControlPoint {
        match place {
            Place::Own(system, i) => &self.systems[system].own[i].1,
            Place::Given(system, i) => &self.systems[system].given[i].1,
            Place::World(i) => &self.points[i].1,
        }
    }

    /// A control point as a system sees it: its own, one it was given, its parent's, the effect's, and point 0 when
    /// there is none.
    pub fn point_of(&self, system: usize, index: i32) -> &ControlPoint {
        self.at(self.place(system, index))
    }

    fn set_point(&mut self, system: usize, index: i32, position: V3) {
        let own = &mut self.systems[system].own;
        match found(own, index) {
            Some(at) => own[at].1.position = position,
            None => own.push((index, ControlPoint { position, previous: position, ..ControlPoint::default() })),
        }
    }

    // ── Steps ───────────────────────────────────────────────────────────────────────────────────────────────────────

    /// Goes on by `dt` seconds, a tenth at most, in steps of a sixtieth. What is less than one waits for the next time.
    pub fn advance(&mut self, dt: f64, stage: &dyn Stage) {
        self.left += dt.clamp(0.0, 0.1);
        let steps = ((self.left + 1e-9) * 60.0).floor();
        if steps < 1.0 {
            return;
        }
        // A point that moves is moved a part of its way at each step. All of it at each would drag what is locked to it
        // several times too far.
        let targets: Vec<ControlPoint> = self.points.iter().map(|(_, point)| *point).collect();
        let mut step = 0.0;
        while self.left + 1e-9 >= STEP {
            step += 1.0;
            let part = step / steps;
            for ((_, point), to) in self.points.iter_mut().zip(&targets) {
                point.position = to.previous.lerp(to.position, part);
                point.rotation = to.previous_rotation.slerp(to.rotation, part);
            }
            for at in 0..self.systems.len() {
                // One that has not started has nothing under it that has.
                let above = self.systems[at].parent.is_none_or(|parent| self.systems[parent].ran);
                self.systems[at].ran = above && self.step(at, stage);
            }
            self.left -= STEP;
            self.time += STEP;
            self.settle();
        }
    }

    /// Runs it ahead so that it opens as it looks once it has gone on for a while. `go_on` is asked now and then, and
    /// may stop it on a slow machine: the effect then opens with less in it.
    pub fn warm_up(&mut self, seconds: f64, stage: &dyn Stage, mut go_on: impl FnMut() -> bool) {
        let mut at = 0u32;
        while f64::from(at) < seconds * 60.0 {
            self.advance(STEP, stage);
            if at & 7 == 0 && !go_on() {
                break;
            }
            at += 1;
        }
    }

    /// How long that is: the longest any particle lives, from when the last system starts, from 1.5 to 8 seconds.
    /// Someone who meets a hat's effect in the game sees it settled, and one that opens empty looks sparse for seconds.
    pub fn steady_seconds(&self) -> f64 {
        let mut most: f64 = 0.0;
        for at in 0..self.systems.len() {
            let mut start = 0.0;
            let mut next = Some(at);
            while let Some(system) = next.map(|at| &self.systems[at]) {
                start += system.delay;
                next = system.parent;
            }
            let life = self.systems[at].plan.initializers.iter().filter_map(Initializer::most_life);
            most = most.max(start + life.fold(0.0, f64::max));
        }
        most.clamp(1.5, 8.0)
    }

    fn step(&mut self, at: usize, stage: &dyn Stage) -> bool {
        let plan = self.systems[at].plan.clone();
        let system = &mut self.systems[at];
        let before = system.time;
        system.time += self.dt;
        if system.time < 0.0 {
            return false;
        }
        system.own.iter_mut().for_each(|(_, point)| point.keep());
        for driver in &plan.drivers {
            self.drive(at, driver);
        }
        if !std::mem::replace(&mut self.systems[at].started, true) {
            self.spawn(at, &plan, plan.initial, 0.0, stage);
        }
        if !self.stopped {
            self.emit(at, &plan, before, stage);
        }
        // They are taken out for as long as they move: nothing that moves one asks for the others.
        let mut particles = std::mem::take(&mut self.systems[at].particles);
        let sum = particles.iter().fold(V3::ZERO, |sum, p| sum + p.velocity);
        self.systems[at].average = sum.over((particles.len() as f64).max(1.0));
        let on = On { sim: self, system: at, stage };
        let time = self.systems[at].time;
        let acts: Vec<(&Act, Now)> = plan.acts.iter().filter_map(|act| Some((act, act.now(&on)?))).collect();
        for p in &mut particles {
            p.previous = p.position;
            p.age = (time - p.born).max(0.0);
            (p.radius, p.alpha, p.alpha2, p.color) = (p.first.radius, p.first.alpha, 1.0, p.first.color);
            for force in &plan.forces {
                force.act(&on, p);
            }
            for (act, now) in &acts {
                act.act(&on, p, now);
            }
            for constraint in &plan.constraints {
                constraint.act(&on, p);
            }
            p.dead |= plan.decays && p.age >= p.life;
        }
        self.systems[at].particles = particles;
        for driver in &plan.drivers {
            self.drive_children(at, driver);
        }
        let particles = &mut self.systems[at].particles;
        let had = particles.len();
        particles.retain(|p| !p.dead && p.position.dot(p.position).is_finite());
        self.remaining += (had - particles.len()) as f64;
        true
    }

    fn spawn(&mut self, at: usize, plan: &Plan, count: f64, born: f64, stage: &dyn Stage) {
        let room = plan.capacity - self.systems[at].particles.len() as f64;
        let count = count.min(room).min(self.remaining).floor() as u32;
        for _ in 0..count {
            let number = self.systems[at].emitted;
            let place = self.point_of(at, 0).position;
            let mut p = plan.newborn.clone();
            p.id = (self.systems[at].seed as i64).wrapping_add(number as i64);
            (p.born, p.position) = (born, place);
            let on = On { sim: self, system: at, stage };
            for initializer in &plan.initializers {
                initializer.act(&on, &mut p, number);
            }
            p.previous = p.position;
            p.first = First { color: p.color, radius: p.radius, alpha: p.alpha, roll: p.roll };
            let system = &mut self.systems[at];
            system.particles.push(p);
            system.emitted += 1;
            self.remaining -= 1.0;
        }
    }

    fn emit(&mut self, at: usize, plan: &Plan, before: f64, stage: &dyn Stage) {
        for (i, emitter) in plan.emitters.iter().enumerate() {
            let system = &self.systems[at];
            let time = system.time;
            let round = if self.again > 0.0 { ((time + 1e-8) / self.again).floor() } else { 0.0 };
            let start = emitter.start + round * self.again;
            let end = if emitter.length > 0.0 { start + emitter.length } else { f64::INFINITY };
            if time < start || before >= end {
                continue;
            }
            let rate = match &emitter.rate {
                Rate::Once(max, min, scale) => {
                    if system.made[i] >= round + 1.0 {
                        continue;
                    }
                    let any = ((system.seed * 17.3 + i as f64 * 13.1).sin() + 1.0) / 2.0;
                    let mut count = if *min < 0.0 { *max } else { min + any * (max - min + 1.0) }.floor();
                    if let Some((point, part)) = scale {
                        count *= self.point_of(at, *point).position.part(*part);
                    }
                    self.spawn(at, plan, count.max(0.0), start, stage);
                    self.systems[at].made[i] = round + 1.0;
                    continue;
                }
                Rate::Steady(rate) => *rate,
                Rate::Noise { min, max, offset, scale, fold, invert } => {
                    let t = (time + offset) * scale;
                    let mut noise = (t * 1.7 + (t * 0.7).sin()).sin();
                    if *fold {
                        noise = noise.abs();
                    }
                    if *invert {
                        noise = 1.0 - noise;
                    }
                    min + (noise + 1.0) * 0.5 * (max - min)
                }
            };
            let parents = || system.parent.map_or(0, |parent| self.systems[parent].particles.len());
            let rate = if emitter.by_parent { rate * parents() as f64 } else { rate };
            let active = (time.min(end) - start.max(before)).max(0.0);
            let made = system.made[i] + rate.max(0.0) * active;
            let count = (made + 1e-8).floor();
            self.systems[at].made[i] = made - count;
            self.spawn(at, plan, count, time, stage);
        }
    }

    fn drive(&mut self, at: usize, driver: &Driver) {
        match driver {
            Driver::Set { from, places, world } => {
                let from = self.place(at, *from);
                for (index, place) in places {
                    let place = if *world {
                        *place
                    } else {
                        self.point_of(at, 0).rotation.turn(*place) + self.at(from).position
                    };
                    self.set_point(at, *index, place);
                }
            }
            Driver::ToPlayer(index, offset) => self.set_point(at, *index, *offset + self.player),
            Driver::ToMiddle(index, offset) => {
                let all = &self.systems[at].particles;
                let sum = all.iter().fold(V3::ZERO, |sum, p| sum + p.position);
                self.set_point(at, *index, sum.over((all.len() as f64).max(1.0)) + *offset);
            }
            Driver::Speed { of, low, high, point, part, min, max } => {
                let of = self.point_of(at, *of);
                let speed = of.position.distance(of.previous) / self.dt;
                let mut place = self.point_of(at, *point).position;
                if let Some(part) = place.part_mut(*part) {
                    *part = remapped(speed, [*low, *high], [*min, *max]);
                }
                self.set_point(at, *point, place);
            }
            Driver::Children { .. } => {}
        }
    }

    fn drive_children(&mut self, at: usize, driver: &Driver) {
        let Driver::Children { first, count, skip, group, turn } = driver else { return };
        let base = self.point_of(at, 0).rotation;
        let (above, under) = self.systems.split_at_mut(at + 1);
        let particles = above[at].particles.iter().skip(*skip);
        let particles: Vec<&Particle> = particles.take(count.ceil().max(0.0) as usize).collect();
        for child in under.iter_mut().filter(|child| child.parent == Some(at) && child.plan.group == *group) {
            for (index, p) in (*first..).zip(&particles) {
                let place = found(&child.given, index).unwrap_or_else(|| {
                    let rotation = base;
                    let new = ControlPoint {
                        position: p.position,
                        previous: p.position,
                        rotation,
                        previous_rotation: rotation,
                    };
                    child.given.push((index, new));
                    child.given.len() - 1
                });
                let point = &mut child.given[place].1;
                point.keep();
                point.position = p.position;
                if *turn && p.velocity.dot(p.velocity) > 0.0 {
                    point.rotation = Quat::between(V3::X, p.velocity.normal());
                }
            }
        }
    }

    // ── For one that is used over and over ──────────────────────────────────────────────────────────────────────────

    /// No more particles come but those a system starts with. What is there goes on.
    pub fn stop(&mut self) {
        self.stopped = true;
    }

    /// Particles alive.
    pub fn live(&self) -> usize {
        self.systems.iter().map(|system| system.particles.len()).sum()
    }

    /// Whether every emitter is one that ends, and has.
    pub fn ended(&self) -> bool {
        self.systems.iter().all(|system| {
            system.plan.emitters.iter().all(|emitter| {
                let past = emitter.length > 0.0 && system.time > emitter.start + emitter.length;
                past || matches!(emitter.rate, Rate::Once(..))
            })
        })
    }

    /// Back to its start, with its points where they are.
    pub fn reset(&mut self) {
        for system in &mut self.systems {
            system.particles.clear();
            system.time = 0.0 - system.delay;
            system.started = false;
            system.made.fill(0.0);
        }
        (self.time, self.left, self.remaining, self.stopped) = (0.0, 0.0, MOST, false);
    }
}
