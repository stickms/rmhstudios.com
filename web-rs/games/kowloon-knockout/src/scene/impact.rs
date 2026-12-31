//! What a hit, a block and a knockout do to the picture (`render/{impact,impactEvents,impactFxPlan}.ts`,
//! `render/particles/burst.ts`, `arena/{ImpactDirector,ImpactFx,Fx}.tsx`). The rules never hear of it.

use std::collections::BTreeMap;

use gl::{Blend, Id, Instance, Instances, Material, Node, Quat, Scene, Side, Vec3, Vec4, hex, place, shape, vec3};

use super::color;
use crate::engine::world::Event;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Hit,
    Block,
    Ko,
}

#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub kind: Kind,
    pub victim: u8,
    pub attacker: Option<u8>,
    pub power: f32,
    pub at: Vec3,
    /// On the ground, from who threw it to who took it.
    pub dir: (f32, f32),
    /// The thrower's colour.
    pub color: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub trauma: f32,
    pub hit_stop: f64,
    pub slow: f32,
    pub slow_for: f64,
    pub recoil: f32,
    pub squash: f32,
    pub flash: f32,
    pub ring_size: f32,
    pub ring_life: f32,
    pub sparks: usize,
    pub fov_kick: f32,
}

/// Damage as 0 to 1 of weight.
pub fn weight(power: f32) -> f32 {
    ((power - 3.0) / 25.0).clamp(0.0, 1.0)
}

pub fn profile(kind: Kind, power: f32) -> Profile {
    let p = weight(power);
    let l = |a: f32, b: f32| gl::lerp(a, b, p);
    match kind {
        Kind::Ko => Profile {
            trauma: 1.0,
            hit_stop: 150.0,
            slow: 0.28,
            slow_for: 650.0,
            recoil: 0.7,
            squash: 0.2,
            flash: 1.0,
            ring_size: 5.0,
            ring_life: 0.85,
            sparks: 64,
            fov_kick: 4.5,
        },
        Kind::Block => Profile {
            trauma: l(0.2, 0.34),
            hit_stop: f64::from(l(55.0, 85.0)),
            slow: 1.0,
            slow_for: 0.0,
            recoil: l(0.07, 0.15),
            squash: l(0.03, 0.06),
            flash: 0.5,
            ring_size: l(0.9, 1.5),
            ring_life: 0.3,
            sparks: l(18.0, 30.0).round() as usize,
            fov_kick: l(0.5, 1.1),
        },
        Kind::Hit => Profile {
            trauma: l(0.3, 0.8),
            hit_stop: f64::from(l(50.0, 135.0)),
            slow: 1.0,
            slow_for: 0.0,
            recoil: l(0.14, 0.42),
            squash: l(0.06, 0.16),
            flash: l(0.55, 1.0),
            ring_size: l(1.3, 3.1),
            ring_life: l(0.32, 0.5),
            sparks: l(14.0, 38.0).round() as usize,
            fov_kick: l(0.8, 3.0),
        },
    }
}

/// Camera offset (x, y, roll) for `trauma` at `t` seconds.
pub fn shake(trauma: f32, t: f32) -> (f32, f32, f32) {
    let amp = trauma.clamp(0.0, 1.0).powi(2);
    if amp == 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let wobble =
        |a: f32, b: f32, c: f32| ((t * a).sin() + (t * b + 1.7).sin() * 0.6 + (t * c + 4.1).sin() * 0.35) / 1.95;
    (
        wobble(23.0, 37.0, 59.0) * 0.55 * amp,
        wobble(29.0, 43.0, 67.0) * 0.44 * amp,
        wobble(19.0, 31.0, 53.0) * 0.045 * amp,
    )
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Reaction {
    pub offset: (f32, f32),
    pub squash: f32,
    pub flash: f32,
    pub kind: Kind,
    pub lean: f32,
    pub dir_x: f32,
    pub dir_z: f32,
    speed: (f32, f32),
    squashing: f32,
    leaning: f32,
}

const SPRING: f32 = 260.0;
const DAMPING: f32 = 21.0;

/// One bus for a stage: hits are told to it; the camera, the fighters and the effects read it.
#[derive(Default)]
pub struct Bus {
    pub trauma: f32,
    pub fov_kick: f32,
    reactions: BTreeMap<u8, Reaction>,
    /// Frozen until, by seat.
    stops: BTreeMap<u8, f64>,
    slow_from: f64,
    slow_until: f64,
    slow: f32,
    clock: f32,
}

impl Bus {
    /// At `now` in milliseconds.
    pub fn emit(&mut self, e: &Impact, now: f64) -> Profile {
        let prof = profile(e.kind, e.power);
        self.trauma = (self.trauma.max(prof.trauma) + prof.trauma * 0.25).min(1.0);
        self.fov_kick = self.fov_kick.max(prof.fov_kick);
        let r = self.reactions.entry(e.victim).or_insert_with(|| Reaction { dir_z: 1.0, ..Reaction::default() });
        let len = e.dir.0.hypot(e.dir.1);
        let len = if len == 0.0 { 1.0 } else { len };
        (r.dir_x, r.dir_z) = (e.dir.0 / len, e.dir.1 / len);
        let v = prof.recoil * SPRING.sqrt() * 1.5;
        r.speed.0 += r.dir_x * v;
        r.speed.1 += r.dir_z * v;
        r.squashing += prof.squash * SPRING.sqrt() * 1.6;
        r.leaning += prof.recoil * 3.2;
        r.flash = r.flash.max(prof.flash);
        r.kind = e.kind;
        let until = now + prof.hit_stop;
        for seat in [Some(e.victim), e.attacker].into_iter().flatten() {
            let had = self.stops.entry(seat).or_insert(0.0);
            *had = had.max(until);
        }
        if prof.slow_for > 0.0 {
            (self.slow_from, self.slow_until, self.slow) = (until, until + prof.slow_for, prof.slow);
        }
        prof
    }

    /// With motion still a blow is a few sparks, and nothing else.
    pub fn calm(&self, e: &Impact) -> Profile {
        let full = profile(e.kind, e.power);
        Profile {
            trauma: 0.0,
            hit_stop: 0.0,
            slow: 1.0,
            slow_for: 0.0,
            recoil: 0.0,
            squash: 0.0,
            flash: 0.0,
            ring_size: 0.0,
            ring_life: 0.0,
            fov_kick: 0.0,
            sparks: full.sparks.min(8),
        }
    }

    /// `dt` seconds. Each fighter's springs run on its own time.
    pub fn step(&mut self, dt: f32, now: f64) {
        let dt = dt.clamp(0.0, 0.05);
        self.clock += dt;
        self.trauma = (self.trauma - 1.15 * dt).max(0.0);
        self.fov_kick *= (-9.0 * dt).exp();
        if self.fov_kick < 0.01 {
            self.fov_kick = 0.0;
        }
        let scales: Vec<(u8, f32)> = self.reactions.keys().map(|seat| (*seat, self.time_scale(*seat, now))).collect();
        for (seat, scale) in scales {
            let Some(r) = self.reactions.get_mut(&seat) else { continue };
            let d = dt * scale;
            let spring = |x: &mut f32, v: &mut f32| {
                *v += (-SPRING * *x - DAMPING * *v) * d;
                *x += *v * d;
            };
            spring(&mut r.offset.0, &mut r.speed.0);
            spring(&mut r.offset.1, &mut r.speed.1);
            spring(&mut r.squash, &mut r.squashing);
            spring(&mut r.lean, &mut r.leaning);
            r.flash = (r.flash - 7.0 * d * r.flash.max(0.3)).max(0.0);
            if r.flash < 0.004 {
                r.flash = 0.0;
            }
        }
    }

    pub fn shaken(&self) -> (f32, f32, f32) {
        shake(self.trauma, self.clock)
    }

    pub fn reaction(&self, seat: u8) -> Reaction {
        self.reactions.get(&seat).copied().unwrap_or(Reaction { dir_z: 1.0, ..Reaction::default() })
    }

    /// How fast a seat's animation runs: nearly 0 in a hit's freeze, eased out over its last 30 ms.
    pub fn time_scale(&self, seat: u8, now: f64) -> f32 {
        let mut s = 1.0;
        if let Some(until) = self.stops.get(&seat).filter(|until| now < **until) {
            let left = (until - now) as f32;
            s = if left > 30.0 { 0.03 } else { 0.03 + 0.97 * (1.0 - left / 30.0) };
        }
        s * self.slow_at(now)
    }

    /// The knockout's slow motion alone.
    pub fn slow_at(&self, now: f64) -> f32 {
        if now < self.slow_from || now >= self.slow_until {
            return 1.0;
        }
        let ramp = ((now - self.slow_from).min(self.slow_until - now).min(120.0) / 120.0) as f32;
        1.0 - (1.0 - self.slow) * ramp * ramp * (3.0 - 2.0 * ramp)
    }
}

/// The impact a sim event stands for. `fighters`: (seat, x, z, alive) as they are drawn now.
pub fn impact_of(event: &Event, fighters: &[(u8, f32, f32, bool)]) -> Option<Impact> {
    let by = |seat: u8| fighters.iter().find(|f| f.0 == seat);
    let nearest = |seat: u8, x: f32, z: f32| {
        let others = fighters.iter().filter(|f| f.0 != seat && f.3);
        others.min_by(|a, b| (a.1 - x).hypot(a.2 - z).total_cmp(&(b.1 - x).hypot(b.2 - z)))
    };
    let way = |from: Option<&(u8, f32, f32, bool)>, x: f32, z: f32| {
        let Some(from) = from else { return (0.0, 1.0) };
        let (dx, dz) = (x - from.1, z - from.2);
        let len = dx.hypot(dz);
        if len < 1e-6 { (0.0, 1.0) } else { (dx / len, dz / len) }
    };
    Some(match event {
        Event::Hit { seat, target_seat, x, y, z, color: paint, power } => {
            let at = vec3(*x as f32, *y as f32, *z as f32);
            let victim = by(*target_seat);
            Impact {
                kind: Kind::Hit,
                victim: *target_seat,
                attacker: Some(*seat),
                power: *power as f32,
                at,
                dir: way(by(*seat), victim.map_or(at.x, |f| f.1), victim.map_or(at.z, |f| f.2)),
                color: Some(color(paint)),
            }
        }
        Event::Block { seat, x, y, z } => {
            let at = vec3(*x as f32, *y as f32, *z as f32);
            let from = nearest(*seat, at.x, at.z);
            let attacker = from.map(|f| f.0);
            let dir = way(from, at.x, at.z);
            Impact { kind: Kind::Block, victim: *seat, attacker, power: 9.0, at, dir, color: None }
        }
        Event::Ko { seat, x, z } => {
            let at = vec3(*x as f32, 1.1, *z as f32);
            let from = nearest(*seat, at.x, at.z);
            let attacker = from.map(|f| f.0);
            let dir = way(from, at.x, at.z);
            Impact { kind: Kind::Ko, victim: *seat, attacker, power: 34.0, at, dir, color: None }
        }
        Event::Combo { .. } => return None,
    })
}

// ---- What an impact draws -------------------------------------------------------------------------------------------

const BLOCK_COLOR: u32 = 0xbfe9ff;
const KO_COLOR: u32 = 0xffcc00;
const KO_SPARK: u32 = 0xfff2b0;

pub struct Volley {
    pub count: usize,
    pub speed: (f32, f32),
    pub spread: f32,
    pub up: f32,
    pub life: (f32, f32),
    pub color: u32,
}

#[derive(Default)]
pub struct Plan {
    /// (on the ground, size, life, colour).
    pub rings: Vec<(bool, f32, f32, u32)>,
    /// (size, life, colour).
    pub flash: Option<(f32, f32, u32)>,
    pub sparks: Vec<Volley>,
}

pub fn plan(e: &Impact, prof: &Profile, budget: usize, lite: bool) -> Plan {
    let w = weight(e.power);
    let mut plan = Plan::default();
    let take = prof.sparks.min(budget);
    let ringed = prof.ring_size > 0.0;
    match e.kind {
        Kind::Ko => {
            if ringed {
                plan.rings.push((true, prof.ring_size, prof.ring_life, KO_COLOR));
                if !lite {
                    plan.rings.push((false, prof.ring_size * 0.5, prof.ring_life * 0.45, KO_SPARK));
                }
            }
            plan.flash = (prof.flash > 0.0).then_some((0.5, 0.16, KO_SPARK));
            plan.sparks.push(Volley {
                count: take,
                speed: (4.0, 11.0),
                spread: 1.0,
                up: 0.5,
                life: (0.45, 0.9),
                color: KO_SPARK,
            });
        }
        Kind::Block => {
            if ringed {
                plan.rings.push((false, prof.ring_size, prof.ring_life, BLOCK_COLOR));
            }
            plan.flash = (prof.flash > 0.0).then_some((0.14 + 0.08 * w, 0.09, BLOCK_COLOR));
            let speed = (4.5 + 2.0 * w, 9.0 + 3.0 * w);
            plan.sparks.push(Volley {
                count: take,
                speed,
                spread: 0.28,
                up: 0.25,
                life: (0.18, 0.34),
                color: BLOCK_COLOR,
            });
        }
        Kind::Hit => {
            let paint = e.color.unwrap_or(KO_COLOR);
            if ringed {
                plan.rings.push((true, prof.ring_size, prof.ring_life, paint));
                if !lite {
                    plan.rings.push((false, prof.ring_size * 0.42, 0.2 + 0.08 * w, 0xffffff));
                }
            }
            plan.flash = (prof.flash > 0.0).then_some((0.16 + 0.22 * w, 0.12, 0xfff6e0));
            let hot = (take as f32 * 0.25).round() as usize;
            let speed = (3.2 + 2.0 * w, 7.0 + 5.0 * w);
            plan.sparks.push(Volley {
                count: take - hot,
                speed,
                spread: 0.55,
                up: 0.35,
                life: (0.28, 0.55),
                color: paint,
            });
            if hot > 0 {
                let speed = (5.0 + 3.0 * w, 10.0 + 5.0 * w);
                plan.sparks.push(Volley { count: hot, speed, spread: 0.4, up: 0.3, life: (0.2, 0.4), color: 0xffffff });
            }
        }
    }
    plan
}

fn spark_velocity(volley: &Volley, dir: (f32, f32), r: [f32; 3]) -> Vec3 {
    let speed = gl::lerp(volley.speed.0, volley.speed.1, r[0]);
    let len = dir.0.hypot(dir.1);
    let len = if len == 0.0 { 1.0 } else { len };
    let az = r[1] * std::f32::consts::TAU;
    let el = (r[2] * 2.0 - 1.0) * std::f32::consts::FRAC_PI_2;
    let v = vec3(dir.0 / len, volley.up, dir.1 / len)
        + vec3(az.cos() * el.cos(), el.sin(), az.sin() * el.cos()) * volley.spread;
    v.normalize_or(Vec3::Y) * speed
}

#[derive(Clone, Copy)]
struct Ring {
    kind: usize,
    age: f32,
    life: f32,
    size: f32,
    at: Vec3,
    color: Vec3,
}

#[derive(Clone, Copy)]
struct Spark {
    age: f32,
    life: f32,
    at: Vec3,
    speed: Vec3,
    color: Vec3,
    thick: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Burst {
    Debris,
    Smoke,
}

#[derive(Clone, Copy)]
struct Bit {
    kind: Burst,
    life: f32,
    most: f32,
    size: f32,
    at: Vec3,
    speed: Vec3,
    color: Vec3,
}

/// The pools of rings, flashes, sparks, debris and smoke.
pub struct Effects {
    /// Ground rings, contact rings, flashes, sparks, debris and smoke.
    many: [Id<Instances>; 5],
    rings: Vec<Ring>,
    sparks: Vec<Spark>,
    bits: Vec<Bit>,
    pub spark_cap: usize,
    pub bit_cap: usize,
    pub lite: bool,
    dice: i32,
}

impl Effects {
    pub fn new(scene: &mut Scene, parent: Id<Node>, spark_cap: usize, bit_cap: usize, lite: bool) -> Self {
        let shapes = [
            shape::ring(0.93, 1.0, 64),
            shape::ring(0.9, 1.0, 56),
            shape::sphere(1.0, 12, 8),
            shape::cuboid(1.0, 1.0, 1.0),
            shape::ball(1.0, 0),
        ];
        let many = shapes.map(|shape| {
            let geometry = scene.geometry(shape);
            let mut paint = Material::basic(Vec3::ONE).blend(Blend::Add).depth(false).side(Side::Both);
            paint.toned = false;
            let paint = scene.material(paint);
            let instances = scene.instances(Instances::default());
            scene.add(parent, Node::many(geometry, paint, instances).order(5));
            instances
        });
        Self { many, rings: Vec::new(), sparks: Vec::new(), bits: Vec::new(), spark_cap, bit_cap, lite, dice: 7 }
    }

    fn random(&mut self) -> f32 {
        kit::js::mulberry32(&mut self.dice) as f32
    }

    pub fn alive(&self) -> bool {
        !(self.rings.is_empty() && self.sparks.is_empty() && self.bits.is_empty())
    }

    /// A blow lands. `prof` from `emit`, or `calm`.
    pub fn show(&mut self, e: &Impact, prof: &Profile) {
        let plan = plan(e, prof, self.spark_cap.saturating_sub(self.sparks.len()), self.lite);
        let cap = if self.lite { 4 } else { 8 };
        for (ground, size, life, paint) in plan.rings {
            let kind = usize::from(!ground);
            if self.rings.iter().filter(|r| r.kind == kind).count() < cap {
                let at = vec3(e.at.x, if ground { 0.04 } else { e.at.y }, e.at.z);
                self.rings.push(Ring { kind, age: 0.0, life, size, at, color: hex(paint) });
            }
        }
        if let Some((size, life, paint)) = plan.flash
            && self.rings.iter().filter(|r| r.kind == 2).count() < (cap / 2).max(2)
        {
            self.rings.push(Ring { kind: 2, age: 0.0, life, size, at: e.at, color: hex(paint) });
        }
        for volley in plan.sparks {
            for _ in 0..volley.count {
                if self.sparks.len() >= self.spark_cap {
                    break;
                }
                let r = [self.random(), self.random(), self.random()];
                let speed = spark_velocity(&volley, e.dir, r);
                let life = gl::lerp(volley.life.0, volley.life.1, self.random());
                let thick = 0.01 + self.random() * 0.012;
                self.sparks.push(Spark { age: 0.0, life, at: e.at, speed, color: hex(volley.color), thick });
            }
        }
        // Debris and a wisp of smoke: not for a calm blow, and none for a block.
        if prof.ring_size <= 0.0 {
            return;
        }
        match e.kind {
            Kind::Hit => {
                let count = (3 + (e.power * 0.5).round() as usize).min(10);
                self.burst(count, Burst::Debris, e.at, hex(e.color.unwrap_or(KO_COLOR)), 2.5);
                self.burst(1, Burst::Smoke, e.at, hex(0x3a3a44), 0.8);
            }
            Kind::Ko => {
                let at = vec3(e.at.x, 1.1, e.at.z);
                self.burst(28, Burst::Debris, at, hex(KO_COLOR), 4.0);
                self.burst(8, Burst::Smoke, at, hex(0x5a5a66), 1.2);
            }
            Kind::Block => {}
        }
    }

    fn burst(&mut self, count: usize, kind: Burst, at: Vec3, color: Vec3, power: f32) {
        let smoke = kind == Burst::Smoke;
        for _ in 0..count {
            if self.bits.len() >= self.bit_cap {
                return;
            }
            let a = self.random() * std::f32::consts::TAU;
            let up = self.random() * 0.8 + 0.2;
            let spd = if smoke { 0.6 } else { 1.5 } + self.random() * power;
            let most = if smoke { 0.9 + self.random() * 0.6 } else { 0.6 + self.random() * 0.5 };
            let size = if smoke { 0.22 + self.random() * 0.16 } else { 0.1 + self.random() * 0.12 };
            let speed = vec3(a.cos(), up, a.sin()) * spd;
            self.bits.push(Bit { kind, life: most, most, size, at, speed, color });
        }
    }

    /// `dt` seconds, already slowed. `eye`: how the camera is turned.
    pub fn step(&mut self, scene: &mut Scene, dt: f32, eye: Quat) {
        let flat = gl::turn(-std::f32::consts::FRAC_PI_2, 0.0, 0.0);
        let instance = |at: Vec3, rot: Quat, scale: Vec3, color: Vec3| {
            let mut one = Instance::new(place(at, rot, scale));
            one.color = Vec4::from((color, 1.0));
            one
        };
        let mut drawn: [Vec<Instance>; 5] = Default::default();
        self.rings.retain_mut(|r| {
            r.age += dt;
            if r.age >= r.life {
                return false;
            }
            let u = (r.age / r.life).clamp(0.0, 1.0);
            let (radius, fade) = if r.kind == 2 {
                (r.size * (0.35 + 0.65 * u.sqrt()), (1.0 - u).powi(2))
            } else {
                (r.size * (1.0 - (1.0 - u).powi(3)), (1.0 - u).powf(1.6))
            };
            let rot = if r.kind == 0 { flat } else { eye };
            drawn[r.kind].push(instance(r.at, rot, Vec3::splat(radius.max(0.001)), r.color * fade));
            true
        });
        self.sparks.retain_mut(|s| {
            s.age += dt;
            if s.age >= s.life {
                return false;
            }
            s.speed.y -= 7.0 * dt;
            s.at += s.speed * dt;
            if s.at.y < 0.03 {
                s.at.y = 0.03;
                s.speed *= vec3(0.7, -0.35, 0.7);
            }
            let speed = s.speed.length();
            let fade = 1.0 - s.age / s.life;
            let rot = if speed > 1e-6 { Quat::from_rotation_arc(Vec3::Z, s.speed / speed) } else { Quat::IDENTITY };
            // A faster spark draws a longer streak.
            let long = (speed * 0.04).clamp(0.04, 0.55) * (0.4 + 0.6 * fade);
            drawn[3].push(instance(s.at, rot, vec3(s.thick, s.thick, long), s.color * fade));
            true
        });
        self.bits.retain_mut(|b| {
            b.life -= dt;
            if b.life <= 0.0 {
                return false;
            }
            let smoke = b.kind == Burst::Smoke;
            if smoke {
                b.speed.y += 1.2 * dt;
                b.speed *= 0.92_f32.powf(dt * 60.0);
                b.size += 0.3 * dt;
            } else {
                b.speed.y -= 9.0 * dt;
            }
            b.at += b.speed * dt;
            if !smoke && b.at.y < 0.05 {
                b.at.y = 0.05;
                b.speed *= vec3(0.6, -0.4, 0.6);
            }
            let size = if smoke { b.size } else { b.size * b.life / b.most };
            drawn[4].push(instance(b.at, Quat::IDENTITY, Vec3::splat(size), b.color));
            true
        });
        for (many, drawn) in self.many.into_iter().zip(drawn) {
            if !(drawn.is_empty() && scene[many].0.is_empty()) {
                scene[many].0 = drawn;
            }
        }
    }
}
