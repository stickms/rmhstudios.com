//! The operators of the game's particle systems that TF2's cosmetics, taunts and weapons use. Each is read once, from
//! the names the game's files have, and then done for every particle at every step. All of it is in the game's space:
//! its own units, Z up.
//!
//! What a particle draws at random comes from its own number and a channel, so it is the same however long a step is
//! and whichever particles are gone. An operator's channel is its place in its list, 31 apart.

use std::f64::consts::{PI, TAU};

use super::bundle::{Material, Operator, Params};
use super::sim::{Particle, Simulation};
use super::stage::Stage;
use crate::math::{Quat, V3, clamp, lerp, v3};

const DEGREE: f64 = PI / 180.0;
const WHITE: V3 = v3(255.0, 255.0, 255.0);
/// The game has colours from 0 to 255.
const BYTE: f64 = 1.0 / 255.0;

fn unit(v: f64) -> f64 {
    clamp(v, 0.0, 1.0)
}
/// How far `v` is from `a` to `b`. With no way between them it is a step.
fn ramp(v: f64, a: f64, b: f64) -> f64 {
    if a == b { f64::from(u8::from(v >= b)) } else { unit((v - a) / (b - a)) }
}
fn smooth(v: f64) -> f64 {
    v * v * (3.0 - 2.0 * v)
}
fn bias(v: f64, by: f64) -> f64 {
    if by <= 0.0 {
        0.0
    } else if by >= 1.0 {
        1.0
    } else {
        v / ((1.0 / by - 2.0) * (1.0 - v) + 1.0)
    }
}
fn mix(a: V3, b: V3, t: V3) -> V3 {
    v3(lerp(a.x, b.x, t.x), lerp(a.y, b.y, t.y), lerp(a.z, b.z, t.z))
}

/// Between two numbers, more of them near the first the higher the power.
#[derive(Clone, Copy, Debug)]
struct Draw {
    min: f64,
    max: f64,
    power: f64,
}

impl Draw {
    fn new(o: &Params, [min, max, power]: [&str; 3], or: [f64; 2]) -> Self {
        Self { min: o.number(min, or[0]), max: o.number(max, or[1]), power: o.number(power, 1.0) }
    }
    fn of(&self, p: &Particle, channel: i32) -> f64 {
        let t = p.random(channel);
        lerp(self.min, self.max, if self.power == 1.0 { t } else { t.powf(self.power) })
    }
}

/// Between two corners, each part by itself.
#[derive(Clone, Copy, Debug)]
struct Within(V3, V3);

impl Within {
    fn new(o: &Params, min: &str, max: &str) -> Self {
        Self(o.v(min), o.v(max))
    }
    fn of(&self, p: &Particle, c: i32) -> V3 {
        mix(self.0, self.1, v3(p.random(c), p.random(c + 1), p.random(c + 2)))
    }
}

/// Any way, of length 1.
fn direction(p: &Particle, c: i32) -> V3 {
    let z = p.random(c) * 2.0 - 1.0;
    let (sin, cos) = (p.random(c + 1) * TAU).sin_cos();
    let r = (1.0 - z * z).max(0.0).sqrt();
    v3(r * cos, r * sin, z)
}

/// Noise that goes on without a jump, from -1 to 1.
pub fn noise(at: V3) -> f64 {
    let whole = at.map(f64::floor);
    let f = at - whole;
    let [ix, iy, iz] = whole.array().map(|v| v as i64 as i32);
    let fade = |v: f64| v * v * v * (v * (v * 6.0 - 15.0) + 10.0);
    let corner = |x: i32, y: i32, z: i32| {
        let mut h = ix.wrapping_add(x).wrapping_mul(73_856_093)
            ^ iy.wrapping_add(y).wrapping_mul(19_349_663)
            ^ iz.wrapping_add(z).wrapping_mul(83_492_791);
        h = (h ^ (h as u32 >> 13) as i32).wrapping_mul(0x85eb_ca6b_u32 as i32);
        let d = f - v3(x.into(), y.into(), z.into());
        let u = if h & 8 != 0 { d.x } else { d.y };
        let v = if h & 4 != 0 { d.y } else { d.z };
        (if h & 1 != 0 { -u } else { u }) + (if h & 2 != 0 { -v } else { v })
    };
    let row = |y: i32, z: i32| lerp(corner(0, y, z), corner(1, y, z), fade(f.x));
    let plane = |z: i32| lerp(row(0, z), row(1, z), fade(f.y));
    clamp(lerp(plane(0), plane(1), fade(f.z)), -1.0, 1.0)
}

/// Folds noise over at 0, and turns it upside down.
#[derive(Clone, Copy, Debug)]
struct Fold {
    fold: bool,
    invert: bool,
}

impl Fold {
    fn of(self, v: f64) -> f64 {
        let v = if self.fold { v.abs() } else { v };
        if self.invert { 1.0 - v } else { v }
    }
}

/// When noise is asked for, in its own time.
#[derive(Clone, Copy, Debug)]
struct Clock {
    offset: f64,
    scale: f64,
}

impl Clock {
    fn at(self, time: f64) -> f64 {
        (time + self.offset) * self.scale
    }
}

fn point(o: &Params) -> i32 {
    let either = |name: &str, or: i32| o.index(name, or);
    either("control_point_number", either("control point number", either("control point", 0)))
}

/// From one control point to another, in a bow.
#[derive(Clone, Copy, Debug)]
struct Path {
    from: i32,
    to: i32,
    bulge: f64,
}

impl Path {
    fn new(o: &Params) -> Self {
        Self {
            from: o.index("start control point number", 0),
            to: o.index("end control point number", 1),
            bulge: o.number("bulge", o.n("random bulge")),
        }
    }
    fn at(&self, on: &On, t: f64) -> V3 {
        let mut out = on.at(self.from).lerp(on.at(self.to), t);
        out.z += 4.0 * t * (1.0 - t) * self.bulge;
        out
    }
}

/// A particle system at work, and what is around it.
#[derive(Clone, Copy)]
pub struct On<'a> {
    pub sim: &'a Simulation,
    pub system: usize,
    pub stage: &'a dyn Stage,
}

impl On<'_> {
    fn at(&self, point: i32) -> V3 {
        self.sim.point_of(self.system, point).position
    }
    fn turn(&self, point: i32) -> Quat {
        self.sim.point_of(self.system, point).rotation
    }
    fn time(&self) -> f64 {
        self.sim.systems[self.system].time
    }
    fn dt(&self) -> f64 {
        self.sim.dt
    }
}

/// A number of a particle, by the number the game's files have for it.
fn scalar(p: &Particle, field: i32, first: bool) -> f64 {
    match field {
        1 => p.life,
        3 if first => p.first.radius,
        3 => p.radius,
        4 if first => p.first.roll,
        4 => p.roll,
        5 => p.roll_speed,
        7 if first => p.first.alpha,
        7 => p.alpha,
        8 => p.born,
        9 => p.sequence,
        10 => p.trail,
        12 => p.yaw,
        13 => p.sequence2,
        14 => p.hitbox.map_or(-1.0, f64::from),
        16 => p.alpha2,
        _ => 0.0,
    }
}

fn set_scalar(p: &mut Particle, field: i32, value: f64) {
    if !value.is_finite() {
        return;
    }
    match field {
        1 => p.life = value.max(0.001),
        3 => p.radius = value.max(0.0),
        4 => p.roll = value,
        5 => p.roll_speed = value,
        7 => p.alpha = unit(value),
        9 => p.sequence = value.floor(),
        10 => p.trail = value.max(0.0),
        12 => p.yaw = value,
        13 => p.sequence2 = value.floor(),
        16 => p.alpha2 = unit(value),
        _ => {}
    }
}

fn vector(p: &mut Particle, field: i32) -> Option<&mut V3> {
    match field {
        0 => Some(&mut p.position),
        2 => Some(&mut p.previous),
        6 => Some(&mut p.color),
        _ => None,
    }
}

// ── What a particle starts with ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
struct Tint {
    point: i32,
    min: V3,
    max: V3,
    amount: f64,
}

#[derive(Clone, Debug)]
struct Sphere {
    point: i32,
    distance: Draw,
    /// Keeps a part on one side of the middle: its sign, or 0.
    side: V3,
    bias: V3,
    bias_local: bool,
    speed: Draw,
    push: Within,
}

#[derive(Clone, Debug)]
struct Drift {
    point: i32,
    min: V3,
    max: V3,
    offset: V3,
    scale: f64,
    clock: Clock,
    fold: [Fold; 3],
    local: bool,
}

#[derive(Clone, Debug)]
enum Start {
    Life(Draw),
    Radius(Draw),
    Alpha(Draw),
    Color(V3, V3, Option<Tint>),
    Roll(f64, Draw),
    Yaw(f64, Draw),
    FlipYaw(f64),
    Spin(f64, Draw, bool),
    Sequence(Draw),
    Trail(Draw),
    Sphere(Box<Sphere>),
    Box(i32, Within),
    Offset {
        point: i32,
        by: Within,
        by_radius: bool,
        local: bool,
    },
    Warp(i32, Within),
    Velocity(i32, Within, Draw),
    Drift(Box<Drift>),
    /// As fast as a control point moves, so much of it.
    Carried(i32, f64),
    FromParent {
        any: bool,
        speed: f64,
    },
    OnModel(i32, f64),
    /// `turns` is how many particles there are from the start to the end, and whether it starts over there.
    OnPath {
        path: Path,
        turns: Option<(f64, bool)>,
        spread: f64,
    },
    /// As long as its sequence takes: the frames of each, at so many a second.
    LifeOfSequence(Vec<(f64, f64)>, f64),
    Remap(Remap),
}

/// An operator that is done once, as a particle is born.
#[derive(Clone, Debug)]
pub struct Initializer {
    start: Start,
    channel: i32,
}

impl Initializer {
    /// None for one that is not known.
    pub fn new(op: &Operator, place: usize, material: Option<&Material>) -> Option<Self> {
        let o = &op.params;
        let start = match op.function.as_str() {
            "lifetime random" => {
                Start::Life(Draw::new(o, ["lifetime_min", "lifetime_max", "lifetime_random_exponent"], [1.0, 1.0]))
            }
            "radius random" => {
                Start::Radius(Draw::new(o, ["radius_min", "radius_max", "radius_random_exponent"], [1.0, 1.0]))
            }
            "alpha random" => {
                Start::Alpha(Draw::new(o, ["alpha_min", "alpha_max", "alpha_random_exponent"], [255.0, 255.0]))
            }
            "color random" => {
                let min = o.vector("color1", WHITE);
                let tint = o.yes("tint_perc").then(|| Tint {
                    point: o.index("tint control point", 0),
                    min: o.v("tint clamp min") * BYTE,
                    max: o.vector("tint clamp max", WHITE) * BYTE,
                    amount: o.n("tint_perc"),
                });
                Start::Color(min, o.vector("color2", min), tint)
            }
            "rotation random" => {
                let names = ["rotation_offset_min", "rotation_offset_max", "rotation_random_exponent"];
                Start::Roll(o.n("rotation_initial"), Draw::new(o, names, [0.0, 360.0]))
            }
            "rotation yaw random" => {
                let names = ["yaw_offset_min", "yaw_offset_max", "yaw_random_exponent"];
                Start::Yaw(o.n("yaw_initial"), Draw::new(o, names, [0.0, 360.0]))
            }
            "rotation yaw flip random" => {
                let part = o.number("flip percentage", 0.5);
                Start::FlipYaw(if part > 1.0 { part / 100.0 } else { part })
            }
            "rotation speed random" => {
                let names =
                    ["rotation_speed_random_min", "rotation_speed_random_max", "rotation_speed_random_exponent"];
                Start::Spin(
                    o.n("rotation_speed_constant"),
                    Draw::new(o, names, [0.0, 0.0]),
                    o.yes("randomly_flip_direction"),
                )
            }
            "sequence random" => {
                Start::Sequence(Draw { min: o.n("sequence_min"), max: o.n("sequence_max") + 1.0, power: 1.0 })
            }
            "trail length random" => {
                Start::Trail(Draw::new(o, ["length_min", "length_max", "length_random_exponent"], [0.1, 0.1]))
            }
            "position within sphere random" => {
                let sign = |v: f64| {
                    if v > 0.0 {
                        1.0
                    } else if v < 0.0 {
                        -1.0
                    } else {
                        0.0
                    }
                };
                Start::Sphere(Box::new(Sphere {
                    point: point(o),
                    distance: Draw { min: o.n("distance_min"), max: o.n("distance_max"), power: 1.0 },
                    side: o.v("distance_bias_absolute_value").map(sign),
                    bias: o.vector("distance_bias", V3::ONE),
                    bias_local: o.yes("bias in local system"),
                    speed: Draw::new(o, ["speed_min", "speed_max", "speed_random_exponent"], [0.0, 0.0]),
                    push: push(o),
                }))
            }
            "position within box random" => Start::Box(point(o), Within::new(o, "min", "max")),
            "position modify offset random" => Start::Offset {
                point: point(o),
                by: Within::new(o, "offset min", "offset max"),
                by_radius: o.yes("offset proportional to radius 0/1"),
                local: o.yes("offset in local space 0/1"),
            },
            "position modify warp random" => {
                Start::Warp(point(o), Within(o.vector("warp min", V3::ONE), o.vector("warp max", V3::ONE)))
            }
            "velocity random" => {
                let speed = Draw { min: o.n("random_speed_min"), max: o.n("random_speed_max"), power: 1.0 };
                Start::Velocity(point(o), push(o), speed)
            }
            "velocity noise" => {
                let (fold, invert) = (o.v("absolute value").array(), o.v("invert abs value").array());
                Start::Drift(Box::new(Drift {
                    point: point(o),
                    min: o.v("output minimum"),
                    max: o.v("output maximum"),
                    offset: o.v("spatial coordinate offset"),
                    scale: o.number("spatial noise coordinate scale", 1.0),
                    clock: Clock {
                        offset: o.n("time coordinate offset"),
                        scale: o.number("time noise coordinate scale", 1.0),
                    },
                    fold: std::array::from_fn(|i| Fold { fold: fold[i] != 0.0, invert: invert[i] != 0.0 }),
                    local: o.yes("apply velocity in local space (0/1)"),
                }))
            }
            "velocity inherit from control point" => Start::Carried(point(o), o.number("velocity scale", 1.0)),
            "position from parent particles" => Start::FromParent {
                any: o.yes("random parent particle distribution"),
                speed: o.number("inherited velocity scale", 1.0),
            },
            "position on model random" => Start::OnModel(point(o), o.number("hitbox scale", 1.0)),
            name @ ("position along path random" | "position along path sequential") => Start::OnPath {
                path: Path::new(o),
                turns: name.ends_with("sequential").then(|| {
                    let count = o.number("particles to map from start to end", 100.0).max(1.0);
                    (count, o.yes("restart behavior (0 = bounce, 1 = loop )"))
                }),
                spread: o.n("maximum distance"),
            },
            "lifetime from sequence" => {
                let sheet = material.and_then(|material| material.textures.get("$basetexture"));
                let frames = sheet.into_iter().flat_map(|texture| &texture.sequences.0);
                Start::LifeOfSequence(
                    frames.map(|(number, sequence)| (*number, sequence.frames.len() as f64)).collect(),
                    o.number("frames per second", 30.0).max(0.001),
                )
            }
            "remap scalar to vector"
            | "remap control point to scalar"
            | "remap control point to vector"
            | "remap initial scalar"
            | "remap initial distance to control point to scalar"
            | "remap noise to scalar" => Start::Remap(Remap::new(op, true)),
            _ => return None,
        };
        Some(Self { start, channel: channel(place) })
    }

    /// Whether it wants what the others made.
    pub fn is_last(&self) -> bool {
        matches!(self.start, Start::LifeOfSequence(..))
    }

    /// The longest life it gives.
    pub fn most_life(&self) -> Option<f64> {
        match &self.start {
            Start::Life(draw) => Some(draw.max),
            _ => None,
        }
    }

    /// `number` is how many the system made before this one.
    pub fn act(&self, on: &On, p: &mut Particle, number: u64) {
        let c = self.channel;
        match &self.start {
            Start::Life(draw) => p.life = draw.of(p, c).max(0.001),
            Start::Radius(draw) => p.radius = draw.of(p, c),
            Start::Alpha(draw) => p.alpha = draw.of(p, c) / 255.0,
            Start::Color(min, max, tint) => {
                p.color = min.lerp(*max, p.random(c)) * BYTE;
                if let Some(Tint { point, min, max, amount }) = tint {
                    let own = on.at(*point) * BYTE;
                    let own = v3(clamp(own.x, min.x, max.x), clamp(own.y, min.y, max.y), clamp(own.z, min.z, max.z));
                    p.color = p.color.lerp(own, *amount);
                }
            }
            Start::Roll(first, draw) => p.roll = (first + draw.of(p, c)) * DEGREE,
            Start::Yaw(first, draw) => p.yaw = (first + draw.of(p, c)) * DEGREE,
            Start::FlipYaw(part) => p.yaw += if p.random(c) < *part { PI } else { 0.0 },
            Start::Spin(always, draw, flip) => {
                let speed = (always + draw.of(p, c)) * DEGREE;
                p.roll_speed = if *flip && p.random(c + 1) < 0.5 { -speed } else { speed };
            }
            Start::Sequence(draw) => p.sequence = draw.of(p, c).floor(),
            Start::Trail(draw) => p.trail = draw.of(p, c),
            Start::Sphere(sphere) => {
                let one = |v: f64, side: f64| if side == 0.0 { v } else { v.abs() * side };
                let (way, side) = (direction(p, c), sphere.side);
                let mut way = v3(one(way.x, side.x), one(way.y, side.y), one(way.z, side.z)) * sphere.bias;
                let turn = on.turn(sphere.point);
                if sphere.bias_local {
                    way = turn.turn(way);
                }
                p.position = on.at(sphere.point) + way * sphere.distance.of(p, c + 2);
                p.velocity += way.normal() * sphere.speed.of(p, c + 3);
                p.velocity += turn.turn(sphere.push.of(p, c + 4));
            }
            Start::Box(point, within) => p.position = on.at(*point) + on.turn(*point).turn(within.of(p, c)),
            Start::Offset { point, by, by_radius, local } => {
                let by = by.of(p, c) * if *by_radius { p.radius } else { 1.0 };
                p.position += if *local { on.turn(*point).turn(by) } else { by };
            }
            Start::Warp(point, by) => {
                let middle = on.at(*point);
                p.position = (p.position - middle) * by.of(p, c) + middle;
            }
            Start::Velocity(point, push, speed) => {
                let any = direction(p, c + 4) * speed.of(p, c + 6);
                p.velocity += on.turn(*point).turn(push.of(p, c));
                p.velocity += any;
            }
            Start::Drift(drift) => {
                let time = drift.clock.at(on.time());
                let at = p.position * drift.scale + drift.offset;
                // Three parts of one field, far from each other.
                let part = |i: usize| {
                    let n = noise(v3(at.x + time + i as f64 * 19.1, at.y, at.z));
                    (drift.fold[i].of(n) + 1.0) / 2.0
                };
                let by = mix(drift.min, drift.max, v3(part(0), part(1), part(2)));
                p.velocity += if drift.local { on.turn(drift.point).turn(by) } else { by };
            }
            Start::Carried(point, scale) => {
                let point = on.sim.point_of(on.system, *point);
                p.velocity += (point.position - point.previous) * (scale / on.dt());
            }
            Start::FromParent { any, speed } => {
                let parents = on.sim.systems[on.system].parent.map_or(&[][..], |at| &on.sim.systems[at].particles);
                let count = parents.len();
                let at = if *any {
                    (p.random(c) * count as f64) as usize
                } else {
                    number.checked_rem(count as u64).unwrap_or(0) as usize
                };
                if let Some(parent) = parents.get(at) {
                    p.position = parent.position;
                    p.velocity = parent.velocity * *speed;
                }
            }
            Start::OnModel(point, scale) => {
                let mut channel = c;
                let mut draw = || {
                    channel += 1;
                    p.random(channel - 1)
                };
                if let Some((position, hitbox)) = on.stage.sample(*point, &mut draw, *scale) {
                    p.position = position;
                    p.hitbox = hitbox.map(|(at, _)| at);
                    p.on_hitbox = hitbox.map_or(V3::ZERO, |(_, own)| own);
                }
            }
            Start::OnPath { path, turns, spread } => {
                p.on_path = match turns {
                    None => p.random(c),
                    Some((count, over)) => {
                        let value = number as f64 / (count - 1.0).max(1.0);
                        if *over { value % 1.0 } else { 1.0 - (value % 2.0 - 1.0).abs() }
                    }
                };
                p.position = path.at(on, p.on_path) + direction(p, c + 3) * (p.random(c + 5) * spread);
            }
            Start::LifeOfSequence(all, rate) => {
                if let Some((_, frames)) = all.iter().find(|(number, _)| *number == p.sequence) {
                    p.life = frames / rate;
                }
            }
            Start::Remap(remap) => remap.act(on, p),
        }
    }
}

fn push(o: &Params) -> Within {
    Within::new(o, "speed_in_local_coordinate_system_min", "speed_in_local_coordinate_system_max")
}

fn channel(place: usize) -> i32 {
    (place as i32).wrapping_mul(31)
}

// ── One number made of another ──────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
enum From {
    /// From the particle to a control point.
    Distance(i32),
    Between(i32, i32),
    /// A part of where a control point is.
    Point(i32, usize),
    /// All of it: its least, its most.
    Place(i32, V3, V3),
    Noise(f64, Clock, Fold),
    Field(i32),
}

#[derive(Clone, Debug)]
enum To {
    Scalar(f64, f64),
    /// In the space of a control point, if it says so.
    Vector(V3, V3, Option<i32>),
}

#[derive(Clone, Debug)]
struct Remap {
    /// Seconds of the system's time. Below 0 is no end.
    from_time: f64,
    to_time: f64,
    from: From,
    low: f64,
    high: f64,
    /// Does nothing outside of `low` and `high`.
    inside: bool,
    field: i32,
    to: To,
    /// Sizes what the particle has, and does not take its place.
    scales: bool,
    initial: bool,
}

impl Remap {
    fn new(op: &Operator, initial: bool) -> Self {
        let (o, name) = (&op.params, op.function.as_str());
        let to_vector = name.ends_with("vector");
        let (mut low, mut high) = (o.n("input minimum"), o.number("input maximum", 1.0));
        let mut inside = o.yes("only active within specified input range");
        let from = if name.contains("distance") {
            (low, high) = (o.n("distance minimum"), o.number("distance maximum", 1.0));
            inside |= o.yes("only active within specified distance");
            if name.contains("between two") {
                From::Between(o.index("starting control point", 0), o.index("ending control point", 1))
            } else {
                From::Distance(o.index("control point", 0))
            }
        } else if name.contains("control point") {
            let point = o.index("input control point number", 0);
            if to_vector {
                From::Place(point, o.v("input minimum"), o.vector("input maximum", V3::ONE))
            } else {
                From::Point(point, o.n("input field 0-2 x/y/z") as usize)
            }
        } else if name.contains("noise") {
            (low, high) = (-1.0, 1.0);
            let clock = Clock {
                offset: o.n("time coordinate offset"),
                scale: o.number("time noise coordinate scale", o.number("noise coordinate scale", 1.0)),
            };
            let fold = Fold { fold: o.yes("absolute value"), invert: o.yes("invert absolute value") };
            From::Noise(o.n("spatial noise coordinate scale"), clock, fold)
        } else {
            From::Field(o.index("input field", 8))
        };
        let to = if to_vector {
            let most = if matches!(from, From::Place(..)) { V3::ONE } else { V3::ZERO };
            let local = o.yes("use local system").then(|| point(o));
            To::Vector(o.v("output minimum"), o.vector("output maximum", most), local)
        } else {
            To::Scalar(o.n("output minimum"), o.number("output maximum", 1.0))
        };
        Self {
            from_time: o.number("emitter lifetime start time (seconds)", -1.0),
            to_time: o.number("emitter lifetime end time (seconds)", -1.0),
            from,
            low,
            high,
            inside,
            field: o.index("output field", 3),
            to,
            scales: o.yes("output is scalar of initial random range"),
            initial,
        }
    }

    fn act(&self, on: &On, p: &mut Particle) {
        let time = on.time();
        if self.from_time >= 0.0 && time < self.from_time || self.to_time >= 0.0 && time > self.to_time {
            return;
        }
        let input = match &self.from {
            From::Distance(point) => p.position.distance(on.at(*point)),
            From::Between(a, b) => on.at(*a).distance(on.at(*b)),
            From::Point(point, part) => on.at(*point).part(*part),
            From::Place(point, low, high) => {
                let To::Vector(min, max, _) = &self.to else { return };
                let at = on.at(*point);
                let t = v3(ramp(at.x, low.x, high.x), ramp(at.y, low.y, high.y), ramp(at.z, low.z, high.z));
                let made = mix(*min, *max, t);
                if let Some(field) = vector(p, self.field) {
                    *field = if self.scales { *field * made } else { made };
                }
                return;
            }
            From::Noise(scale, clock, fold) => {
                let at = p.position * *scale;
                fold.of(noise(v3(at.x + clock.at(time), at.y, at.z)))
            }
            From::Field(field) => scalar(p, *field, false),
        };
        if self.inside && (input < self.low.min(self.high) || input > self.low.max(self.high)) {
            return;
        }
        let t = ramp(input, self.low, self.high);
        match &self.to {
            To::Vector(min, max, local) => {
                let mut made = min.lerp(*max, t);
                if let Some(point) = local {
                    made = on.turn(*point).turn(made);
                    if self.field == 0 {
                        made += on.at(*point);
                    }
                }
                if let Some(field) = vector(p, self.field) {
                    *field = made;
                }
            }
            To::Scalar(min, max) => {
                let by = if self.scales { scalar(p, self.field, !self.initial) } else { 1.0 };
                set_scalar(p, self.field, lerp(*min, *max, t) * by);
            }
        }
    }
}

// ── What is done at every step ──────────────────────────────────────────────────────────────────────────────────────

/// How strong an operator is over the system's time: it may come and go once, and come and go over and over.
#[derive(Clone, Copy, Debug)]
struct Strength {
    fade_in: [f64; 2],
    fade_out: [f64; 2],
    period: f64,
}

impl Strength {
    fn new(o: &Params) -> Self {
        Self {
            fade_in: [o.n("operator start fadein"), o.n("operator end fadein")],
            fade_out: [o.n("operator start fadeout"), o.n("operator end fadeout")],
            period: o.n("operator fade oscillate"),
        }
    }
    fn at(&self, time: f64) -> f64 {
        let mut out = 1.0;
        if let [a, b] = self.fade_in
            && b > a
        {
            out *= ramp(time, a, b);
        }
        if let [a, b] = self.fade_out
            && b > a
        {
            out *= 1.0 - ramp(time, a, b);
        }
        if self.period > 0.0 {
            out *= ((time * PI * 2.0 / self.period).cos() + 1.0) / 2.0;
        }
        out
    }
}

/// What of a wave there is in a part.
#[derive(Clone, Debug)]
struct Wave {
    scalar: bool,
    field: i32,
    /// In parts of the particle's life, and not in seconds.
    by_life: bool,
    ends_by_life: bool,
    start: Draw,
    end: Draw,
    rate: Within,
    speed: Within,
    times: f64,
    phase: f64,
}

#[derive(Clone, Debug)]
enum Step {
    Nothing,
    Basic { gravity: V3, drag: f64 },
    Lock { point: i32, start: Draw, end: Draw, turn: bool },
    OnBone(f64, f64),
    Around { point: i32, axis: V3, local: bool, rate: f64 },
    MaxSpeed(f64),
    Dampen { point: i32, range: f64, scale: f64 },
    Match { way: f64, speed: f64 },
    Radius { from: f64, to: f64, ease: bool, bias: f64, start: f64, end: f64 },
    Color { from: f64, to: f64, ease: bool, color: V3 },
    FadeIn { draw: Draw, by_life: bool, ease: bool, power: f64 },
    FadeOut { draw: Draw, by_life: bool, ease: bool, bias: f64 },
    FadeDecay { fade_in: [f64; 2], fade_out: [f64; 2], start: f64, end: f64 },
    Spin,
    Turn { yaw: bool, stop: f64, speed: f64, least: f64 },
    AlongSpeed(f64),
    AlongPoint(i32, f64),
    Wave(Box<Wave>),
    OnPath(Path),
    CullPlane { point: i32, normal: V3, offset: f64 },
    CullModel { outside: bool },
    Remap(Remap),
}

/// An operator that is done for each particle at every step.
#[derive(Clone, Debug)]
pub struct Act {
    step: Step,
    channel: i32,
    strength: Strength,
}

/// What is the same for all particles at one step.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    strength: f64,
    dt: f64,
    slowed: f64,
}

impl Act {
    /// None for one that is not known.
    pub fn new(op: &Operator, place: usize) -> Option<Self> {
        let o = &op.params;
        let step = match op.function.as_str() {
            // It only says that particles die with their lives, which the system looks for by its name.
            "lifespan decay" => Step::Nothing,
            "movement basic" => Step::Basic { gravity: o.v("gravity"), drag: o.n("drag") },
            "movement lock to control point" => {
                let names = |a, b, c| Draw::new(o, [a, b, c], [1.0, 1.0]);
                Step::Lock {
                    point: point(o),
                    start: names("start_fadeout_min", "start_fadeout_max", "start_fadeout_exponent"),
                    end: names("end_fadeout_min", "end_fadeout_max", "end_fadeout_exponent"),
                    turn: o.yes("lock rotation"),
                }
            }
            "movement lock to bone" => Step::OnBone(o.n("lifetime fade start"), o.number("lifetime fade end", 1.0)),
            "movement rotate particle around axis" => Step::Around {
                point: o.index("control point", 0),
                axis: o.vector("rotation axis", V3::Z).normal(),
                local: o.yes("use local space"),
                rate: o.n("rotation rate") * DEGREE,
            },
            "movement max velocity" => Step::MaxSpeed(o.number("maximum velocity", 100.0).max(0.0)),
            "movement dampen relative to control point" => Step::Dampen {
                point: point(o),
                range: o.number("falloff range", 100.0),
                scale: o.number("dampen scale", 1.0),
            },
            "movement match particle velocities" => Step::Match {
                way: o.number("direction matching strength", 1.0),
                speed: o.number("speed matching strength", 1.0),
            },
            "radius scale" => Step::Radius {
                from: o.n("start_time"),
                to: o.number("end_time", 1.0),
                ease: o.yes("ease_in_and_out"),
                bias: o.number("scale_bias", 0.5),
                start: o.number("radius_start_scale", 1.0),
                end: o.number("radius_end_scale", 1.0),
            },
            "color fade" => Step::Color {
                from: o.n("fade_start_time"),
                to: o.number("fade_end_time", 1.0),
                ease: o.yes("ease_in_and_out"),
                color: o.vector("color_fade", WHITE) * BYTE,
            },
            "alpha fade in random" => Step::FadeIn {
                draw: Draw::new(o, ["fade in time min", "fade in time max", "fade in time exponent"], [0.25, 0.25]),
                by_life: o.number("proportional 0/1", 1.0) != 0.0,
                ease: o.yes("ease in and out"),
                power: o.n("fade in curve exponent"),
            },
            "alpha fade out random" => Step::FadeOut {
                draw: Draw::new(o, ["fade out time min", "fade out time max", "fade out time exponent"], [0.25, 0.25]),
                by_life: o.number("proportional 0/1", 1.0) != 0.0,
                ease: o.yes("ease in and out"),
                bias: o.number("fade bias", 0.5),
            },
            "alpha fade and decay" => Step::FadeDecay {
                fade_in: [o.n("start_fade_in_time"), o.number("end_fade_in_time", 0.25)],
                fade_out: [o.number("start_fade_out_time", 0.75), o.number("end_fade_out_time", 1.0)],
                start: o.n("start_alpha"),
                end: o.n("end_alpha"),
            },
            "rotation basic" => Step::Spin,
            "rotation spin roll" => Step::Turn {
                yaw: false,
                stop: o.n("spin_stop_time"),
                speed: o.n("spin_rate_degrees") * DEGREE,
                least: o.n("spin_rate_min") * DEGREE,
            },
            "rotation spin yaw" => Step::Turn {
                yaw: true,
                stop: o.n("yaw_stop_time"),
                speed: o.n("yaw_rate_degrees") * DEGREE,
                least: o.n("yaw_rate_min") * DEGREE,
            },
            "rotation orient to 2d direction" => Step::AlongSpeed(o.n("rotation offset") * DEGREE),
            "rotation orient relative to cp" => {
                Step::AlongPoint(o.index("control point", 0), o.n("rotation offset") * DEGREE)
            }
            name @ ("oscillate scalar" | "oscillate vector") => {
                let scalar = name.ends_with("scalar");
                // One number is the first of three.
                let range = |min: &str, max: &str, or: f64| {
                    let or = V3::ONE * or;
                    if scalar {
                        Within(V3::X * o.number(min, or.x), V3::X * o.number(max, or.x))
                    } else {
                        Within(o.vector(min, or), o.vector(max, or))
                    }
                };
                Step::Wave(Box::new(Wave {
                    scalar,
                    field: o.index("oscillation field", if scalar { 3 } else { 0 }),
                    by_life: o.number("proportional 0/1", 1.0) != 0.0,
                    ends_by_life: o.number("start/end proportional", 1.0) != 0.0,
                    start: Draw { min: o.n("start time min"), max: o.n("start time max"), power: 1.0 },
                    end: Draw { min: o.number("end time min", 1.0), max: o.number("end time max", 1.0), power: 1.0 },
                    rate: range("oscillation rate min", "oscillation rate max", 0.0),
                    speed: range("oscillation frequency min", "oscillation frequency max", 1.0),
                    times: o.number("oscillation multiplier", 2.0),
                    phase: o.number("oscillation start phase", 0.5) * PI,
                }))
            }
            "movement lock to saved position along path" | "movement maintain position along path" => {
                Step::OnPath(Path::new(o))
            }
            "cull when crossing plane" => Step::CullPlane {
                point: o.index("control point for point on plane", 0),
                normal: o.vector("plane normal", V3::Z).normal(),
                offset: o.n("cull plane offset"),
            },
            "cull relative to model" => Step::CullModel { outside: o.yes("cull outside instead of inside") },
            "remap distance to control point to scalar"
            | "remap distance to control point to vector"
            | "remap distance between two control points to scalar"
            | "remap scalar"
            | "noise scalar" => Step::Remap(Remap::new(op, false)),
            _ => return None,
        };
        Some(Self { step, channel: channel(place), strength: Strength::new(o) })
    }

    /// None when it does nothing now.
    pub fn now(&self, on: &On) -> Option<Now> {
        let strength = self.strength.at(on.time());
        let dt = on.dt() * strength;
        let slowed = match self.step {
            Step::Basic { drag, .. } => unit(1.0 - drag).powf(30.0 * dt),
            _ => 1.0,
        };
        (dt > 0.0).then_some(Now { strength, dt, slowed })
    }

    pub fn act(&self, on: &On, p: &mut Particle, &Now { strength, dt, slowed }: &Now) {
        let c = self.channel;
        let (age, life) = (p.age, p.life.max(0.001));
        let t = age / life;
        match &self.step {
            Step::Nothing => {}
            Step::Basic { gravity, .. } => {
                p.velocity = (p.velocity + *gravity * dt) * slowed;
                p.position += p.velocity * dt;
            }
            Step::Lock { point, start, end, turn } => {
                let (start, end) = (start.of(p, c), end.of(p, c + 1));
                let weight = strength * if t <= start { 1.0 } else { 1.0 - ramp(t, start, end) };
                let point = on.sim.point_of(on.system, *point);
                if *turn {
                    let by = point.rotation * point.previous_rotation.back();
                    p.position = p.position.lerp(by.turn(p.position - point.previous) + point.position, weight);
                } else {
                    p.position += (point.position - point.previous) * weight;
                }
            }
            Step::OnBone(from, to) => {
                if let Some(at) = p.hitbox.and_then(|hitbox| on.stage.place(hitbox, p.on_hitbox)) {
                    p.position = p.position.lerp(at, (1.0 - ramp(t, *from, *to)) * strength);
                }
            }
            Step::Around { point, axis, local, rate } => {
                let point = on.sim.point_of(on.system, *point);
                let axis = if *local { point.rotation.turn(*axis) } else { *axis };
                p.position = Quat::axis(axis, rate * dt).turn(p.position - point.position) + point.position;
            }
            Step::MaxSpeed(most) => {
                let speed = p.velocity.length();
                p.velocity = p.velocity.normal() * clamp(speed, 0.0, *most);
            }
            Step::Dampen { point, range, scale } => {
                let weight = 1.0 - ramp(p.position.distance(on.at(*point)), 0.0, *range);
                p.velocity = p.velocity * (1.0 - weight * scale * dt).max(0.0);
            }
            Step::Match { way, speed } => {
                let all = on.sim.systems[on.system].average;
                p.velocity = p.velocity.lerp(all, unit(way * dt));
                let length = p.velocity.length();
                if length != 0.0 {
                    p.velocity = p.velocity * (lerp(length, all.length(), unit(speed * dt)) / length);
                }
            }
            Step::Radius { from, to, ease, bias: by, start, end } => {
                let weight = ramp(t, *from, *to);
                let weight = bias(if *ease { smooth(weight) } else { weight }, *by);
                p.radius = p.first.radius * lerp(*start, *end, weight);
            }
            Step::Color { from, to, ease, color } => {
                let weight = ramp(t, *from, *to);
                p.color = p.first.color.lerp(*color, if *ease { smooth(weight) } else { weight } * strength);
            }
            Step::FadeIn { draw, by_life, ease, power } => {
                let weight = fade(draw.of(p, c) * if *by_life { life } else { 1.0 }, age, *ease);
                let weight = if *power > 0.0 { weight.powf(*power) } else { weight };
                p.alpha *= lerp(1.0, weight, strength);
            }
            Step::FadeOut { draw, by_life, ease, bias: by } => {
                let weight = fade(draw.of(p, c) * if *by_life { life } else { 1.0 }, life - age, *ease);
                p.alpha *= lerp(1.0, bias(weight, *by), strength);
            }
            Step::FadeDecay { fade_in: [in_from, in_to], fade_out: [out_from, out_to], start, end } => {
                if t < *in_to {
                    p.alpha = lerp(*start, p.first.alpha, ramp(t, *in_from, *in_to));
                }
                if t >= *out_from {
                    p.alpha = lerp(p.first.alpha, *end, ramp(t, *out_from, *out_to));
                }
                p.dead |= t >= *out_to;
            }
            Step::Spin => p.roll += p.roll_speed * dt,
            Step::Turn { yaw, stop, speed, least } => {
                let by = dt * if *stop > 0.0 { lerp(*speed, *least, ramp(t, 0.0, *stop)) } else { *speed };
                *if *yaw { &mut p.yaw } else { &mut p.roll } += by;
            }
            Step::AlongSpeed(offset) => p.roll = p.velocity.z.atan2(p.velocity.x) + offset,
            Step::AlongPoint(point, offset) => {
                let way = on.turn(*point).turn(V3::X);
                p.roll = way.z.atan2(way.x) + offset;
            }
            Step::Wave(wave) => wave.act(p, c, dt),
            Step::OnPath(path) => p.position = path.at(on, p.on_path),
            Step::CullPlane { point, normal, offset } => {
                p.dead |= (p.position - on.at(*point)).dot(*normal) > *offset;
            }
            Step::CullModel { outside } => {
                p.dead |= on.stage.inside(p.position).is_some_and(|inside| inside != *outside);
            }
            Step::Remap(remap) => remap.act(on, p),
        }
    }
}

/// How far a fade that takes `length` is, `at` seconds in it.
fn fade(length: f64, at: f64, ease: bool) -> f64 {
    let weight = if length <= 0.0 { 1.0 } else { unit(at / length) };
    if ease { smooth(weight) } else { weight }
}

impl Wave {
    fn act(&self, p: &mut Particle, c: i32, dt: f64) {
        let life = p.life.max(0.001);
        let ends = if self.ends_by_life { life } else { 1.0 };
        let (start, end) = (self.start.of(p, c + 10) * ends, self.end.of(p, c + 11) * ends);
        if p.age < start || p.age > end {
            return;
        }
        for i in 0..if self.scalar { 1 } else { 3 } {
            let draw = |range: &Within, c: i32| lerp(range.0.part(i), range.1.part(i), p.random(c + i as i32));
            let rate = draw(&self.rate, c);
            let speed = draw(&self.speed, c + 4) * PI * self.times / if self.by_life { life } else { 1.0 };
            // Some of what a particle has is put back to its first at every step. That gets all of the wave until now,
            // and the rest what was added in this step.
            let since = (p.age - start).max(0.0);
            let sum = if speed.abs() > 1e-9 {
                rate * (self.phase.cos() - (since * speed + self.phase).cos()) / speed
            } else {
                rate * self.phase.sin() * since
            };
            let step = rate * (p.age * speed + self.phase).sin() * dt;
            if self.scalar {
                let by = if matches!(self.field, 3 | 7 | 16) { sum } else { step };
                set_scalar(p, self.field, scalar(p, self.field, false) + by);
            } else if let Some(part) = vector(p, self.field).and_then(|field| field.part_mut(i)) {
                *part += if self.field == 6 { sum } else { step };
            }
        }
    }
}

// ── Forces ──────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
enum Pull {
    Random(Within),
    Towards { point: i32, amount: f64, power: f64 },
    Twist { axis: V3, local: bool, amount: f64 },
}

#[derive(Clone, Debug)]
pub struct Force {
    pull: Pull,
    strength: Strength,
}

impl Force {
    pub fn new(op: &Operator) -> Option<Self> {
        let o = &op.params;
        let pull = match op.function.as_str() {
            "random force" => Pull::Random(Within::new(o, "min force", "max force")),
            "pull towards control point" => {
                Pull::Towards { point: point(o), amount: o.n("amount of force"), power: o.n("falloff power") }
            }
            "twist around axis" => Pull::Twist {
                axis: o.vector("twist axis", V3::Z).normal(),
                local: o.yes("object local space axis 0/1"),
                amount: o.n("amount of force"),
            },
            _ => return None,
        };
        Some(Self { pull, strength: Strength::new(o) })
    }

    pub fn act(&self, on: &On, p: &mut Particle) {
        let dt = on.dt() * self.strength.at(on.time());
        match &self.pull {
            Pull::Random(within) => {
                let c = ((on.time() * 60.0).floor() + 500.0) as i32;
                p.velocity += within.of(p, c) * dt;
            }
            Pull::Towards { point, amount, power } => {
                let to = on.at(*point) - p.position;
                let far = to.length().max(0.001);
                p.velocity += to * (amount / far.powf(*power) * dt / far);
            }
            Pull::Twist { axis, local, amount } => {
                let point = on.sim.point_of(on.system, 0);
                let axis = if *local { point.rotation.turn(*axis) } else { *axis };
                p.velocity += (p.position - point.position).cross(axis).normal() * (amount * dt);
            }
        }
    }
}

// ── What holds a particle ───────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Constraint {
    Distance { point: i32, offset: V3, min: f64, max: f64 },
    Path { from: i32, to: i32, min: f64, max: f64 },
    Plane { point: i32, normal: V3, normal_local: bool, at: V3, at_local: bool },
    Collision { radius: f64, brush_only: bool, kill: bool, bounce: f64, slide: f64 },
}

impl Constraint {
    pub fn new(op: &Operator) -> Option<Self> {
        let o = &op.params;
        Some(match op.function.as_str() {
            "constrain distance to control point" => Self::Distance {
                point: point(o),
                offset: o.v("offset of center"),
                min: o.n("minimum distance"),
                max: o.number("maximum distance", 100.0),
            },
            "constrain distance to path between two control points" => Self::Path {
                from: o.index("start control point number", 0),
                to: o.index("end control point number", 1),
                min: o.n("minimum distance"),
                max: o.n("maximum distance"),
            },
            "prevent passing through a plane" => Self::Plane {
                point: point(o),
                normal: o.vector("plane normal", V3::Z).normal(),
                normal_local: !o.yes("global normal"),
                at: o.v("plane point"),
                at_local: !o.yes("global origin"),
            },
            "collision via traces" => Self::Collision {
                radius: o.number("radius scale", 1.0),
                brush_only: o.number("brush only", 1.0) != 0.0,
                kill: o.yes("kill particle on collision"),
                bounce: o.n("amount of bounce"),
                slide: unit(o.n("amount of slide")),
            },
            _ => return None,
        })
    }

    pub fn act(&self, on: &On, p: &mut Particle) {
        // Out from `middle`, no nearer and no farther than this. In the very middle there is no way out.
        let hold = |at: V3, middle: V3, min: f64, max: f64| {
            let away = at - middle;
            let far = away.length();
            if far > 1e-9 { middle + away * (clamp(far, min, max) / far) } else { at }
        };
        match self {
            Self::Distance { point, offset, min, max } => {
                let middle = on.turn(*point).turn(*offset) + on.at(*point);
                p.position = hold(p.position, middle, *min, *max);
            }
            Self::Path { from, to, min, max } => {
                let from = on.at(*from);
                let way = on.at(*to) - from;
                let t = unit((p.position - from).dot(way) / way.dot(way).max(1e-9));
                p.position = hold(p.position, way * t + from, *min, *max);
            }
            Self::Plane { point, normal, normal_local, at, at_local } => {
                let point = on.sim.point_of(on.system, *point);
                let normal = if *normal_local { point.rotation.turn(*normal) } else { *normal };
                let at = if *at_local { *at + point.position } else { *at };
                let above = (p.position - at).dot(normal);
                if above < 0.0 {
                    p.position += normal * -above;
                }
            }
            Self::Collision { radius, brush_only, kill, bounce, slide } => {
                let hit = on.stage.trace(on.sim.player, p.previous, p.position, p.radius * radius, *brush_only);
                let Some(hit) = hit else { return };
                if *kill {
                    p.dead = true;
                    return;
                }
                p.position = hit.position;
                let into = p.velocity.dot(hit.normal);
                if into < 0.0 {
                    p.velocity += hit.normal * (-into * (1.0 + bounce));
                }
                p.velocity = p.velocity * (1.0 - slide * on.dt());
            }
        }
    }
}

// ── What moves control points ───────────────────────────────────────────────────────────────────────────────────────

/// An operator that is done once at a step for the whole system.
#[derive(Clone, Debug)]
pub enum Driver {
    /// Puts points where they are said to be, by the space of a point.
    Set {
        from: i32,
        places: Vec<(i32, V3)>,
        world: bool,
    },
    ToPlayer(i32, V3),
    /// To the middle of the particles.
    ToMiddle(i32, V3),
    /// A part of a point is how fast another moves.
    Speed {
        of: i32,
        low: f64,
        high: f64,
        point: i32,
        part: usize,
        min: f64,
        max: f64,
    },
    /// A point of each child system for each of the first particles. It is done after they have moved.
    Children {
        first: i32,
        count: f64,
        skip: usize,
        group: f64,
        turn: bool,
    },
}

impl Driver {
    pub fn new(op: &Operator) -> Option<Self> {
        let o = &op.params;
        Some(match op.function.as_str() {
            "set control point positions" => {
                let place = |start: &str| {
                    let id = o.index(&[start, " control point number"].concat(), -1);
                    (id >= 0).then(|| (id, o.v(&[start, " control point location"].concat())))
                };
                Self::Set {
                    from: o.index("control point to offset positions from", 0),
                    places: ["first", "second", "third", "fourth"].into_iter().filter_map(place).collect(),
                    world: o.yes("set positions in world space"),
                }
            }
            "set control point to player" => {
                Self::ToPlayer(o.index("control point number", 1), o.v("control point offset"))
            }
            "set control point to particles' center" => {
                Self::ToMiddle(o.index("control point number to set", 1), o.v("center offset"))
            }
            "remap cp speed to cp" => Self::Speed {
                of: o.index("input control point", 0),
                low: o.n("input minimum"),
                high: o.number("input maximum", 1.0),
                point: o.index("output control point", 1),
                part: o.n("output field 0-2 x/y/z") as usize,
                min: o.n("output minimum"),
                max: o.number("output maximum", 1.0),
            },
            "set child control points from particle positions" => Self::Children {
                first: o.index("first control point to set", 1),
                count: o.number("# of control points to set", 1.0),
                skip: o.n("first particle to copy") as usize,
                group: o.n("group id to affect"),
                turn: o.yes("set cp orientation for particles"),
            },
            _ => return None,
        })
    }
}

/// For [`Driver::Speed`]: a number from `low` to `high` as one from `min` to `max`.
pub fn remapped(v: f64, [low, high]: [f64; 2], [min, max]: [f64; 2]) -> f64 {
    lerp(min, max, ramp(v, low, high))
}
