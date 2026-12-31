//! Turns snapshots into a picture: interpolation, models, camera, light, particles, and what is heard.

use gl::{
    Camera, Clear, Fog, Frame, Id, Instance, Instances, Light, Material, Node, Quality, Quat, Scene, Tone, Vec3, View,
    hex, place, shape, turn, turn_yxz, vec2, vec3, vec4,
};
use kit::js::mulberry32;

use super::build::Kit;
use super::dust::{Dust, Grain};
use super::keelback::Keelback;
use super::models::{self, Dice, Outpost, ground};
use super::palette::{SALT, SAND};
use super::sand::{Bake, Now, Sand};
use super::sky::Sky;
use crate::engine::config::{LANTERN_GOAL, buoy, keelback, rake, squall};
use crate::engine::motion::{Body, Controls};
use crate::engine::terrain::{DEW, PILLARS, on_reef, smooth};
use crate::engine::world::{BREACH_SPAN, Diver, Keel, KeelIs, PADS, RakeIs, Snapshot, Squall, Stands, wrap};
use crate::ui::sound::Mix;

names! {
    /// A model in the field guide.
    Exhibit {
        Keelback = "keelback", Moth = "moth", Rake = "rake", Diver = "diver", Bloom = "bloom", Buoy = "buoy",
    }
}
use kit::names;

impl Exhibit {
    pub const ALL: [Self; 6] = [Self::Keelback, Self::Moth, Self::Rake, Self::Diver, Self::Bloom, Self::Buoy];
}

const LOW_SCREEN: f32 = 0.8;

/// Things by a name of their own: some dozens, for which a list is quicker and smaller than a map.
struct Few<K, V>(Vec<(K, V)>);

impl<K: PartialEq, V> Few<K, V> {
    fn get(&mut self, key: &K) -> Option<&mut V> {
        self.0.iter_mut().find(|had| had.0 == *key).map(|had| &mut had.1)
    }
    /// Takes out what is not wanted any more.
    fn part(&mut self, keep: impl Fn(&K) -> bool) -> Vec<V> {
        let mut gone = Vec::new();
        while let Some(i) = self.0.iter().position(|had| !keep(&had.0)) {
            gone.push(self.0.swap_remove(i).1);
        }
        gone
    }
}

struct Seen {
    model: models::Diver,
    x: f32,
    z: f32,
    speed: f32,
}

struct Ringing {
    root: Id<Node>,
    bell: Id<Node>,
    ring: f32,
}

/// The six models on their stand.
struct Gallery {
    root: Id<Node>,
    keel: Keelback,
    moth: models::Moth,
    rake: models::Rake,
    diver: models::Diver,
    bloom: Id<Node>,
    buoy: (Id<Node>, Id<Node>),
}

pub struct Stage {
    pub scene: Scene,
    pub frame: Frame,
    kit: Kit,
    world: Id<Node>,
    sky: Sky,
    sand: Sand,
    outpost: Outpost,
    keel: Keelback,
    moths: Vec<models::Moth>,
    rake: models::Rake,
    cable: Id<Node>,
    divers: Few<String, Seen>,
    /// By id: root and needles.
    blooms: Few<u32, (Id<Node>, Id<Node>)>,
    buoys: Few<u32, Ringing>,
    /// Drops of dew, and their size.
    dew: Vec<(Id<Node>, f32)>,
    dust: Dust,
    gallery: Gallery,
    pub exhibit: Option<Exhibit>,
    /// Reduced motion: no drifting title camera, no shake.
    pub still: bool,
    /// Width by height of the canvas, and its height in pixels.
    pub aspect: f32,
    pub pixels: f32,
    high: bool,
    dice: i32,
    time: f32,
    shake: f32,
    /// How deep in the squall this diver stands.
    pub inside: f32,
    lamp: f32,
    emit: f32,
    eye: Vec3,
    aim: Vec3,
    camera: Camera,
    breach_dust: f32,
    last_keel: KeelIs,
    /// Bells that rang in this frame, and how loud.
    pub bells: Vec<f64>,
    pub mix: Mix,
}

/// What the player does, as the picture needs it.
pub struct Mine<'a> {
    pub body: Body,
    pub controls: &'a Controls,
}

/// Two snapshots and how far the picture is between them.
pub struct Between<'a> {
    pub a: &'a Snapshot,
    pub b: &'a Snapshot,
    pub k: f64,
}

fn lerp(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

impl Stage {
    pub fn new(heights: &Bake, quality: Quality, still: bool, dice: i32) -> Self {
        let high = quality.post;
        let mut scene = Scene::new();
        let kit = Kit::new(&mut scene);
        let world = scene.add(None, Node::group());
        let sky = Sky::new(&mut scene, if high { 2048 } else { 1024 });
        let sand = Sand::new(&mut scene, heights, high);
        let keel = Keelback::new(&mut scene, &kit);
        let rake = models::Rake::new(&mut scene, &kit);
        let rope = shape::cylinder(0.05, 0.05, 1.0, 5).painted(Vec3::splat(0.12));
        let rope = scene.geometry(rope);
        let cable = scene.add(world, Node::mesh(rope, kit.solid).hidden());
        let dust = Dust::new(&mut scene);
        for node in [sky.root, sand.node, keel.root, rake.root, dust.node] {
            scene.put(node, world);
        }

        let pillar = scene.geometry(models::pillar());
        let all = PILLARS.iter().map(|p| {
            let (x, z, r) = (p.x as f32, p.z as f32, p.r as f32);
            let at = vec3(x, ground(x, z) - 1.2, z);
            Instance::new(place(at, Quat::from_rotation_y(p.spin as f32), vec3(r, p.h as f32 + 1.2, r)))
        });
        let all = scene.instances(Instances(all.collect()));
        scene.add(world, Node::many(pillar, kit.solid, all).solid());

        let outpost = Outpost::new(&mut scene, &kit, &PADS);
        scene.put(outpost.root, world);
        let moths: Vec<_> = (0..PADS.len()).map(|i| models::Moth::new(&mut scene, &kit, i)).collect();
        for moth in &moths {
            scene.put(moth.root, world);
        }
        let dew = DEW.iter().map(|&(x, z)| {
            let (root, drop) = models::dew(&mut scene, &kit);
            scene[root].at = vec3(x as f32, ground(x as f32, z as f32), z as f32);
            scene.put(root, world);
            (drop, 1.0)
        });
        let dew = dew.collect();
        let mut rand = Dice(23);
        for i in 0..13 {
            let a = i as f32 / 13.0 * 6.28 + rand.roll();
            let d = 125.0 + rand.roll() * 640.0;
            let (x, z) = (a.cos() * d, a.sin() * d);
            if on_reef(f64::from(x), f64::from(z)) {
                continue;
            }
            let wreck = models::wreck(&mut scene, &kit, i + 5, 22.0 + rand.roll() * 40.0);
            let y = ground(x, z) - 1.5 - rand.roll() * 2.0;
            let (rx, ry, rz) = ((rand.roll() - 0.5) * 0.25, rand.roll() * 6.28, (rand.roll() - 0.5) * 0.7);
            scene.add(world, wreck.at(x, y, z).turned(rx, ry, rz));
        }
        let gallery = Gallery::new(&mut scene, &kit);
        let camera = Camera::new(62.0, 0.1, 4200.0);
        Self {
            frame: Frame::of(View::new(world, camera)),
            scene,
            kit,
            world,
            sky,
            sand,
            outpost,
            keel,
            moths,
            rake,
            cable,
            divers: Few(Vec::new()),
            blooms: Few(Vec::new()),
            buoys: Few(Vec::new()),
            dew,
            dust,
            gallery,
            exhibit: None,
            still,
            aspect: 1.6,
            pixels: 800.0,
            high,
            dice,
            time: 0.0,
            shake: 0.0,
            inside: 0.0,
            lamp: 0.0,
            emit: 0.0,
            eye: vec3(60.0, 30.0, 60.0),
            aim: Vec3::ZERO,
            camera,
            breach_dust: 0.0,
            last_keel: KeelIs::Patrol,
            bells: Vec::new(),
            mix: Mix::default(),
        }
    }

    /// The device is too slow for it all: no bloom, no shadows of the dunes on each other.
    pub fn give_way(&mut self) {
        if self.high {
            self.high = false;
            self.sand.plain(&mut self.scene);
        }
    }

    pub fn reset(&mut self) {
        (self.inside, self.lamp) = (0.0, 0.0);
        for seen in self.divers.part(|_| false) {
            self.kit.discard(&mut self.scene, seen.model.root);
        }
        for (root, _) in self.blooms.part(|_| false) {
            self.kit.discard(&mut self.scene, root);
        }
        for buoy in self.buoys.part(|_| false) {
            self.kit.discard(&mut self.scene, buoy.root);
        }
    }

    fn roll(&mut self) -> f32 {
        mulberry32(&mut self.dice) as f32
    }

    /// From -half to half.
    fn off(&mut self, whole: f32) -> f32 {
        (self.roll() - 0.5) * whole
    }

    fn puff(&mut self, grain: Grain) {
        self.dust.spawn(&mut self.scene, grain);
    }

    fn compose(&mut self, root: Id<Node>, clear: Clear, fog: Fog) {
        self.frame = Frame::of(View::new(root, self.camera).clear(clear).fog(fog)).tone(Tone::Aces, 0.92);
        if self.high {
            // For salt, lamps and the sun.
            self.frame =
                std::mem::replace(&mut self.frame, Frame::of(View::new(root, self.camera))).bloom(0.42, 0.55, 1.25);
        }
    }

    // ── Field guide ─────────────────────────────────────────────────────────

    pub fn show(&mut self, dt: f32, id: Exhibit) {
        self.time += dt;
        let (t, scene, g) = (self.time, &mut self.scene, &mut self.gallery);
        for (which, root) in g.roots() {
            scene[root].visible = which == id;
        }
        let (far, up) = match id {
            Exhibit::Keelback => {
                g.keel.display(scene, t);
                (66.0, 5.0)
            }
            Exhibit::Moth => {
                g.moth.update(scene, dt, true, 0.25);
                scene[g.moth.root].at.y = 1.2 + (t * 1.4).sin() * 0.25;
                (17.0, 2.2)
            }
            Exhibit::Rake => {
                g.rake.update(scene, dt, true, 0.7);
                (16.0, 2.6)
            }
            Exhibit::Diver => {
                g.diver.update(scene, dt, 1.2, false, false, t);
                (4.2, 1.05)
            }
            Exhibit::Bloom => (13.0, 1.6),
            Exhibit::Buoy => {
                scene[g.buoy.1].rot = turn((t * 6.0).sin() * 0.35, 0.0, 0.0);
                (6.0, 1.2)
            }
        };
        self.kit.salt_glow(scene, 0.35, t);
        let a = if self.still { 0.7 } else { 0.7 + t * 0.28 };
        let wide = far * (1.25 / self.aspect).max(1.0);
        self.camera.fov = 42.0;
        // Leave room for the caption: aim below the model so it sits in the upper part of the screen.
        let eye = vec3(a.sin() * wide, up + far * 0.3, a.cos() * wide);
        self.camera = self.camera.look(eye, vec3(0.0, up - far * 0.07, 0.0));
        let deep = hex(0x1a_44_50);
        let root = self.gallery.root;
        self.compose(root, Clear::Color(deep), Fog::Linear { color: deep, near: 60.0, far: 190.0 });
    }

    // ── The expedition ──────────────────────────────────────────────────────

    pub fn draw(&mut self, at: &Between, me: Option<&Diver>, mine: &Mine, dt: f32) {
        self.time += dt;
        self.bells.clear();
        let Between { a, b, k } = *at;
        let t = lerp(a.t, b.t, k);
        let (body, now) = (mine.body, t as f32);
        let mix = |x: f64, y: f64| if (y - x).abs() > 30.0 { y } else { lerp(x, y, k) };
        let turned = |x: f64, y: f64| x + wrap(y - x) * k.min(1.0);

        // Moths. The one this player flies takes the local pose, so the stick feels immediate.
        for (i, m) in b.moths.iter().enumerate().take(self.moths.len()) {
            let from = a.moths.get(i).unwrap_or(m);
            let own = me.is_some_and(|me| me.st == Stands::Pilot && me.moth == i as i32);
            let (p, yaw, pitch, roll) = if own {
                ((body.x, body.y, body.z), body.yaw, body.pitch, body.roll)
            } else {
                let p = (mix(from.x, m.x), mix(from.y, m.y), mix(from.z, m.z));
                (p, turned(from.yaw, m.yaw), lerp(from.pitch, m.pitch, k), lerp(from.roll, m.roll, k))
            };
            let (x, y, z) = (p.0 as f32, p.1 as f32, p.2 as f32);
            let floor = ground(x, z);
            let root = self.moths[i].root;
            let node = &mut self.scene[root];
            node.at = vec3(x, y + 0.12, z);
            node.rot = turn_yxz(-pitch as f32, yaw as f32, roll as f32);
            let piloted = !m.pilot.is_empty();
            let flying = piloted && y > floor + 0.5;
            let (speed, climb) = if own {
                (body.speed, body.vy)
            } else {
                ((m.x - from.x).hypot(m.z - from.z) * 15.0, (m.y - from.y) * 15.0)
            };
            let effort =
                if flying && m.charge > 0.0 { (0.25 + speed / 90.0 + climb.max(0.0) / 22.0).min(1.0) } else { 0.0 };
            let slow = if self.still { dt * 0.4 } else { dt };
            self.moths[i].update(&mut self.scene, slow, piloted, effort as f32);
            if flying && y < floor + 13.0 && self.roll() < dt * 40.0 {
                let (sin, cos) = (self.roll() * 6.28).sin_cos();
                self.puff(Grain {
                    at: vec3(x + cos * 4.0, floor + 0.4, z + sin * 4.0),
                    speed: vec3(cos * 8.0, 1.4, sin * 8.0),
                    color: SAND,
                    size: 1.6,
                    life: 1.3,
                    alpha: 0.35,
                    glow: 0.0,
                    fall: 0.0,
                });
            }
        }

        self.draw_rake(at, now, dt);
        self.draw_divers(at, me, mine, dt, now);
        self.draw_things(b, &body, dt, now);

        // Keelback, wake and sinkhole.
        let (ka, kb) = (&a.keel, &b.keel);
        let mut keel = *kb;
        if ka.st == kb.st {
            (keel.x, keel.z) = (mix(ka.x, kb.x), mix(ka.z, kb.z));
            (keel.yaw, keel.t) = (turned(ka.yaw, kb.yaw), lerp(ka.t, kb.t, k));
        }
        self.keel.update(&mut self.scene, &keel, now);
        let near = (keel.x - body.x).hypot(keel.z - body.z) as f32;
        self.dig(&keel, near, dt);

        // Squall.
        let mut storm = b.squall;
        if storm.live && a.squall.live {
            storm.at = lerp(a.squall.at, storm.at, k);
        }
        let deep = if storm.live {
            1.0 - (body.x * storm.dx + body.z * storm.dz - storm.at).abs() / squall::HALF_WIDTH
        } else {
            0.0
        };
        self.inside = gl::lerp(self.inside, smooth(0.0, 0.35, deep) as f32, (dt * 1.6).min(1.0));
        if self.inside > 0.15 && !self.still {
            self.grit(&storm, dt);
        }

        let lit = f32::from(u8::from(b.total >= LANTERN_GOAL));
        self.lamp = gl::lerp(self.lamp, lit, (dt * 0.7).min(1.0));
        self.outpost.light(&mut self.scene, self.lamp);
        self.outpost.fill(&mut self.scene, (b.total / LANTERN_GOAL) as f32);

        let seat = self.seat(me, &body);
        self.move_camera(me, &body, mine.controls, seat, dt);
        let focus = if me.is_some() { seat } else { self.aim };
        self.sky.update(&mut self.scene, t, self.eye, focus, &storm, self.inside);
        let day = self.sky.day;
        let now = Now {
            foot: vec2(seat.x, seat.z),
            time: now,
            sun: self.sky.sun_dir,
            tint: self.sky.tint,
            squall: self.inside,
            day,
        };
        self.sand.update(&mut self.scene, self.eye, &now);
        self.kit.salt_glow(&mut self.scene, 1.0 - day, now.time);
        let light = self.sky.tint * (0.16 + 0.72 * day);
        self.dust.update(&mut self.scene, dt, self.pixels * 0.9, light);
        self.mix = Self::heard(b, me, &body, near, self.inside);
        self.compose(self.world, Clear::Black, self.sky.fog);
    }

    fn draw_rake(&mut self, Between { a, b, k }: &Between, t: f32, dt: f32) {
        let (ra, rb) = (&a.rake, &b.rake);
        let hook = b.moths.iter().position(|m| m.hook).filter(|i| rb.st == RakeIs::Slung && *i < self.moths.len());
        let carrier = hook.map(|i| (self.scene[self.moths[i].root].at, b.moths[i].yaw as f32));
        let mut length = None;
        let root = &mut self.scene[self.rake.root];
        root.visible = rb.st != RakeIs::Lost;
        if let Some((h, yaw)) = carrier {
            root.at = vec3(h.x, ground(h.x, h.z).max(h.y - 9.4), h.z);
            root.rot = turn((t * 1.7).sin() * 0.05, yaw, (t * 1.3).sin() * 0.06);
            length = Some((h, (h.y + 0.6 - (root.at.y + 6.8)).max(0.5)));
        } else {
            let mix = |x: f64, y: f64| if (y - x).abs() > 30.0 { y } else { lerp(x, y, *k) } as f32;
            root.at = vec3(mix(ra.x, rb.x), ground(rb.x as f32, rb.z as f32), mix(ra.z, rb.z));
            root.rot = turn(0.0, rb.yaw as f32, 0.0);
        }
        let r = root.at;
        let cable = &mut self.scene[self.cable];
        cable.visible = length.is_some();
        if let Some((h, length)) = length {
            cable.scale.y = length;
            cable.at = vec3(h.x, h.y + 0.8 - length / 2.0, h.z);
        }
        let raking = rb.st == RakeIs::Raking;
        self.rake.update(&mut self.scene, dt, raking, (rb.salt / rake::HOPPER) as f32);
        if raking && self.roll() < dt * 34.0 {
            let (fx, fz) = (rb.yaw as f32).sin_cos();
            let s = self.off(4.0);
            let speed = vec3(self.off(3.0) + fx * 2.0, 3.0 + self.roll() * 3.0, self.off(3.0) + fz * 2.0);
            self.puff(Grain {
                at: vec3(r.x + fx * 5.6 + fz * s, r.y + 1.0, r.z + fz * 5.6 - fx * s),
                speed,
                color: SAND,
                size: 1.8,
                life: 1.8,
                alpha: 0.5,
                glow: 0.0,
                fall: 0.0,
            });
            // Smoke of its stack.
            self.puff(Grain {
                at: vec3(r.x - 1.0 + fz * 1.3, r.y + 6.6, r.z - fz * 2.7),
                speed: vec3(0.8, 2.6, 0.4),
                color: 0x8a_7f_86,
                size: 1.0,
                life: 2.6,
                alpha: 0.3,
                glow: 0.0,
                fall: 0.0,
            });
        }
    }

    fn draw_divers(&mut self, Between { a, b, k }: &Between, me: Option<&Diver>, mine: &Mine, dt: f32, t: f32) {
        for d in &b.divers {
            let own = me.is_some_and(|me| me.id == d.id);
            if self.divers.get(&d.id).is_none() {
                let model = models::Diver::new(&mut self.scene, &self.kit, d.c as usize);
                self.divers.0.push((d.id.clone(), Seen { model, x: d.x as f32, z: d.z as f32, speed: 0.0 }));
            }
            let Some(seen) = self.divers.get(&d.id) else { continue };
            let root = seen.model.root;
            self.scene[root].visible = d.st != Stands::Down;
            if let (Stands::Pilot | Stands::Rider, Some(moth)) = (d.st, self.moths.get(d.moth as usize)) {
                let seat = moth.seats[usize::from(d.st == Stands::Rider)];
                if self.scene[root].parent() != Some(seat) {
                    self.scene.put(root, seat);
                }
                let node = &mut self.scene[root];
                (node.at, node.rot) = (Vec3::ZERO, Quat::IDENTITY);
                seen.model.update(&mut self.scene, dt, 0.0, false, true, t);
                continue;
            }
            if self.scene[root].parent() != Some(self.world) {
                self.scene.put(root, self.world);
            }
            let from = a.divers.iter().find(|had| had.id == d.id).unwrap_or(d);
            let jump = (d.x - from.x).hypot(d.z - from.z) > 12.0;
            let mix = |x: f64, y: f64| if jump { y } else { lerp(x, y, *k) } as f32;
            let (at, yaw) = if own {
                (vec3(mine.body.x as f32, mine.body.y as f32, mine.body.z as f32), mine.body.yaw)
            } else {
                let (x, z) = (mix(from.x, d.x), mix(from.z, d.z));
                (vec3(x, ground(x, z).max(mix(from.y, d.y)), z), from.yaw + wrap(d.yaw - from.yaw) * k)
            };
            let speed = if own { mine.body.speed as f32 } else { (at.x - seen.x).hypot(at.z - seen.z) / dt.max(1e-3) };
            seen.speed = gl::lerp(seen.speed, speed.min(12.0), (dt * 8.0).min(1.0));
            (seen.x, seen.z) = (at.x, at.z);
            let node = &mut self.scene[root];
            (node.at, node.rot) = (at, turn(0.0, yaw as f32, 0.0));
            let cut = if own { mine.controls.cut } else { d.cut };
            seen.model.update(&mut self.scene, dt, seen.speed, cut, false, t);
            let pace = seen.speed;
            if pace > 3.0 && self.roll() < dt * pace * 1.6 && at.y < ground(at.x, at.z) + 0.2 {
                let speed = vec3(self.off(1.4), 0.8, self.off(1.4));
                self.puff(Grain {
                    at: at + vec3(0.0, 0.12, 0.0),
                    speed,
                    color: SAND,
                    size: 0.55,
                    life: 0.9,
                    alpha: 0.4,
                    glow: 0.0,
                    fall: 0.0,
                });
            }
            if cut && self.roll() < dt * 60.0 {
                let (sin, cos) = (yaw as f32).sin_cos();
                let speed = vec3(self.off(3.0), 1.5 + self.roll() * 2.5, self.off(3.0));
                self.puff(Grain {
                    at: at + vec3(sin * 1.5, 1.0, cos * 1.5),
                    speed,
                    color: SALT,
                    size: 0.13,
                    life: 0.7,
                    alpha: 1.0,
                    glow: 2.6,
                    fall: 6.0,
                });
            }
        }
        for seen in self.divers.part(|id| b.divers.iter().any(|d| d.id == *id)) {
            self.kit.discard(&mut self.scene, seen.model.root);
        }
    }

    /// Blooms, buoys and dew.
    fn draw_things(&mut self, b: &Snapshot, body: &Body, dt: f32, t: f32) {
        for s in &b.blooms {
            let (x, z) = (s.x as f32, s.z as f32);
            if self.blooms.get(&s.id).is_none() {
                let made = models::bloom(&mut self.scene, &self.kit, s.id);
                let root = &mut self.scene[made.0];
                (root.at, root.rot) = (vec3(x, ground(x, z), z), turn(0.0, s.id as f32, 0.0));
                self.scene.put(made.0, self.world);
                self.blooms.0.push((s.id, made));
            }
            let Some(&mut (root, needles)) = self.blooms.get(&s.id) else { continue };
            let size = 0.75 + s.max as f32 / 260.0;
            self.scene[needles].scale = vec3(size, size * ((s.salt / s.max) as f32).max(0.12), size);
            if (x - self.eye.x).hypot(z - self.eye.z) < 130.0 && self.roll() < dt * 5.0 {
                let (sin, cos) = (self.roll() * 6.28).sin_cos();
                let r = self.roll() * 4.0;
                let y = self.scene[root].at.y;
                self.puff(Grain {
                    at: vec3(x + cos * r, y + 1.0, z + sin * r),
                    speed: vec3(0.0, 1.1, 0.0),
                    color: SALT,
                    size: 0.11,
                    life: 3.0,
                    alpha: 0.9,
                    glow: 2.2,
                    fall: 0.0,
                });
            }
        }
        for (root, _) in self.blooms.part(|id| b.blooms.iter().any(|s| s.id == *id)) {
            self.kit.discard(&mut self.scene, root);
        }
        for s in &b.buoys {
            let (x, z) = (s.x as f32, s.z as f32);
            if self.buoys.get(&s.id).is_none() {
                let (root, bell) = models::buoy(&mut self.scene, &self.kit);
                self.scene[root].at = vec3(x, ground(x, z), z);
                self.scene.put(root, self.world);
                self.buoys.0.push((s.id, Ringing { root, bell, ring: 0.0 }));
            }
            let Some(e) = self.buoys.get(&s.id) else { continue };
            let on = (s.left / 3.0).min((buoy::RINGS - s.left) * 2.0).min(1.0) as f32;
            self.scene[e.bell].rot = turn((t * 7.0).sin() * 0.5 * on, 0.0, 0.0);
            self.scene[e.root].rot = turn(0.0, 0.0, (t * 3.5).sin() * 0.09 * on);
            e.ring -= dt;
            if e.ring <= 0.0 && on > 0.2 {
                e.ring = 0.9;
                let d = (s.x - body.x).hypot(s.z - body.z) / 45.0;
                self.bells.push(0.3 / (1.0 + d * d));
            }
        }
        for buoy in self.buoys.part(|id| b.buoys.iter().any(|s| s.id == *id)) {
            self.kit.discard(&mut self.scene, buoy.root);
        }
        for (i, (drop, size)) in self.dew.iter_mut().enumerate() {
            let ripe = b.dew.get(i).is_some_and(|ripe| *ripe > 0);
            let want = if ripe { 1.0 + (t * 2.0 + i as f32).sin() * 0.06 } else { 0.001 };
            *size = gl::lerp(*size, want, (dt * 3.0).min(1.0));
            self.scene[*drop].scale = Vec3::splat(*size);
        }
    }

    /// The keelback's marks on the sand, and how the ground shakes.
    fn dig(&mut self, keel: &Keel, near: f32, dt: f32) {
        let (x, z, yaw, t) = (keel.x as f32, keel.z as f32, keel.yaw as f32, keel.t as f32);
        let power = match keel.st {
            KeelIs::Hunt => 1.0,
            KeelIs::Patrol => 0.35 + keel.anger as f32 * 0.6,
            KeelIs::Rest => 0.25,
            _ => 0.0,
        };
        self.sand.keel = vec4(x, z, yaw, gl::lerp(self.sand.keel.w, power, (dt * 2.0).min(1.0)));
        let bite = keelback::BITE as f32;
        let warned = t / keelback::WARN as f32;
        match keel.st {
            KeelIs::Warn => self.sand.pit = vec4(x, z, bite * (0.6 + 0.4 * warned), 1.0 + t * 2.0),
            KeelIs::Breach => self.sand.pit = vec4(x, z, bite, 6.0 * (1.0 - t / keelback::BREACH as f32)),
            _ => self.sand.pit.w = (self.sand.pit.w - dt * 2.0).max(0.0),
        }
        let (sin, cos) = yaw.sin_cos();
        if keel.st == KeelIs::Hunt && near < 260.0 && self.roll() < dt * 42.0 {
            let s = if self.roll() < 0.5 { -1.0 } else { 1.0 };
            let q = self.roll() * 14.0;
            let wide = s * (3.0 + q * 0.2);
            let (px, pz) = (x - sin * q + cos * wide, z - cos * q - sin * wide);
            self.puff(Grain {
                at: vec3(px, ground(px, pz) + 2.0, pz),
                speed: vec3(cos * s * 5.0, 3.4, -sin * s * 5.0),
                color: SAND,
                size: 2.6,
                life: 1.5,
                alpha: 0.5,
                glow: 0.0,
                fall: 0.0,
            });
        }
        if keel.st != self.last_keel {
            self.breach_dust = 0.0;
            self.last_keel = keel.st;
        }
        if keel.st == KeelIs::Breach {
            self.spray(keel, dt);
        }
        let tremor = match keel.st {
            KeelIs::Warn => 0.55,
            KeelIs::Breach => 0.9 * (1.0 - t / 3.0).max(0.0),
            KeelIs::Hunt => 0.16,
            _ => 0.0,
        };
        self.shake = gl::lerp(self.shake, tremor * (1.0 - near / 170.0).max(0.0), (dt * 6.0).min(1.0));
    }

    /// Sand thrown up where the body leaves the ground, then where it goes back in.
    fn spray(&mut self, k: &Keel, dt: f32) {
        let back = k.t > 1.9;
        if k.t >= 3.9 || k.t == 1.9 {
            return;
        }
        self.breach_dust += dt * 260.0;
        let (sin, cos) = (k.yaw as f32).sin_cos();
        let far = if back { BREACH_SPAN as f32 } else { 0.0 };
        let (x, z) = (k.x as f32 + sin * far, k.z as f32 + cos * far);
        let y = ground(x, z);
        while self.breach_dust > 1.0 {
            self.breach_dust -= 1.0;
            let (sin, cos) = (self.roll() * 6.28).sin_cos();
            // Two kinds of sand: a low skirt that rolls outward, and thin jets that climb and fall away from the hide.
            let jet = self.roll() < 0.45;
            let v = if jet { 3.0 + self.roll() * 6.0 } else { 10.0 + self.roll() * 14.0 };
            let r = 6.0 + self.roll() * 4.0;
            let up = if jet { 12.0 + self.roll() * 20.0 } else { 1.0 + self.roll() * 5.0 };
            let size = if jet { 1.0 + self.roll() * 1.6 } else { 2.5 + self.roll() * 3.0 };
            let at = vec3(x + cos * r, y + self.roll() * 1.5, z + sin * r);
            let life = 1.4 + self.roll() * 1.4;
            let (alpha, fall) = if jet { (0.6, 20.0) } else { (0.4, 5.0) };
            let speed = vec3(cos * v, up, sin * v);
            self.puff(Grain { at, speed, color: SAND, size, life, alpha, glow: 0.0, fall });
        }
    }

    /// The squall's sand flies past the eye.
    fn grit(&mut self, storm: &Squall, dt: f32) {
        let (dx, dz) = (storm.dx as f32, storm.dz as f32);
        self.emit += dt * 170.0 * self.inside;
        while self.emit > 1.0 {
            self.emit -= 1.0;
            let off = vec3(self.off(34.0) - dx * 12.0, self.off(34.0) * 0.35, self.off(34.0) - dz * 12.0);
            let size = 0.22 + self.roll() * 0.5;
            self.puff(Grain {
                at: self.eye + off,
                speed: vec3(dx * 34.0, -1.0, dz * 34.0),
                color: 0xf0_cd_b4,
                size,
                life: 0.8,
                alpha: 0.5,
                glow: 0.0,
                fall: 0.0,
            });
        }
    }

    /// Where the player is: the diver, or the moth they ride in.
    fn seat(&self, me: Option<&Diver>, body: &Body) -> Vec3 {
        let rider = me.filter(|me| me.st == Stands::Rider).and_then(|me| self.moths.get(me.moth as usize));
        match rider {
            Some(moth) => self.scene[moth.root].at,
            None => vec3(body.x as f32, body.y as f32, body.z as f32),
        }
    }

    fn move_camera(&mut self, me: Option<&Diver>, body: &Body, look: &Controls, seat: Vec3, dt: f32) {
        let tall = self.aspect < LOW_SCREEN;
        if let Some(me) = me {
            let flying = matches!(me.st, Stands::Pilot | Stands::Rider);
            let fast = if flying { (body.speed as f32 / 60.0).min(1.0) } else { 0.0 };
            let (far, lift, over) = if flying { (15.0 + fast * 4.0, 3.6, 0.0) } else { (5.6, 2.0, 0.75) };
            let ((sin, cos), (up, level)) = ((look.yaw as f32).sin_cos(), (look.pitch as f32).sin_cos());
            let mut want = vec3(
                seat.x - sin * level * far - cos * over,
                seat.y + lift - up * far,
                seat.z - cos * level * far + sin * over,
            );
            want.y = want.y.max(ground(want.x, want.z) + 0.6);
            let far_off = self.eye.distance(want) > 60.0;
            let k = if far_off { 1.0 } else { 1.0 - (-dt * if flying { 9.0 } else { 16.0 }).exp() };
            self.eye = self.eye.lerp(want, k);
            self.eye.y = self.eye.y.max(ground(self.eye.x, self.eye.z) + 0.5);
            self.aim = vec3(
                seat.x + sin * level * 14.0 - cos * over,
                seat.y + lift + up * 14.0,
                seat.z + cos * level * 14.0 + sin * over,
            );
            let fov = if flying { 64.0 + fast * 13.0 } else { 60.0 } + if tall { 14.0 } else { 0.0 };
            self.camera.fov = gl::lerp(self.camera.fov, fov, (dt * 4.0).min(1.0));
        } else {
            // Title shot: circle the outpost at dune height. The moon stands behind the masthead from here.
            let a = 0.72 + if self.still { 0.0 } else { (self.time * 0.05).sin() * 0.4 };
            let (x, z) = (a.sin() * 108.0, a.cos() * 108.0);
            self.eye = vec3(x, (ground(x, z) + 7.0).max(24.0), z);
            self.aim = vec3(0.0, if tall { 14.0 } else { 22.0 }, 0.0);
            self.camera.fov = if tall { 74.0 } else { 52.0 };
        }
        self.camera = self.camera.look(self.eye, self.aim);
        if self.shake > 0.01 && !self.still {
            let s = self.shake * 0.32;
            self.camera.at.y += (self.time * 47.0).sin() * s;
            self.camera.at.x += (self.time * 39.0 + 1.0).sin() * s * 0.7;
            self.camera.roll((self.time * 31.0).sin() * s * 0.03);
        }
    }

    fn heard(b: &Snapshot, me: Option<&Diver>, body: &Body, keel: f32, inside: f32) -> Mix {
        let song: f64 = b
            .blooms
            .iter()
            .map(|s| {
                let d = (s.x - body.x).hypot(s.z - body.z) / 16.0;
                0.16 / (1.0 + d * d)
            })
            .sum();
        let flying = me.is_some_and(|me| matches!(me.st, Stands::Pilot | Stands::Rider));
        let hunting = me.is_some() && matches!(b.keel.st, KeelIs::Hunt | KeelIs::Warn);
        let near = f64::from(keel) / 70.0;
        Mix {
            wind: 0.1 + f64::from(inside) * 0.7 + if flying { (body.speed / 170.0).min(0.3) } else { 0.0 },
            song: if me.is_some() { song.min(0.2) } else { 0.03 },
            rumble: if hunting { 0.85 / (1.0 + near * near) } else { 0.0 },
            wing: if flying && !body.ground { 0.5 } else { 0.0 },
            beat: 1.6 + body.speed / 26.0,
            cut: if me.is_some_and(|me| me.cut) { 0.12 } else { 0.0 },
        }
    }
}

impl Gallery {
    fn new(scene: &mut Scene, kit: &Kit) -> Self {
        let root = scene.add(None, Node::group());
        scene.add(root, Node::light(Light::sun(hex(0xff_d2_a6) * 3.6)).at(20.0, 34.0, 26.0));
        scene.add(root, Node::light(Light::sun(hex(0x7f_e8_d8) * 2.2)).at(-26.0, 18.0, -30.0));
        let fill = Light::Sky { sky: hex(0x9f_d8_e0) * 1.3, ground: hex(0x3a_55_60) * 1.3 };
        scene.add(root, Node::light(fill));
        let floor = scene.geometry(shape::circle(200.0, 48).turned(-std::f32::consts::FRAC_PI_2, 0.0, 0.0));
        let paint = scene.material(Material::standard(hex(0x2b_64_70)));
        scene.add(root, Node::mesh(floor, paint).at(0.0, -0.02, 0.0));
        let gallery = Self {
            root,
            keel: Keelback::new(scene, kit),
            moth: models::Moth::new(scene, kit, 0),
            rake: models::Rake::new(scene, kit),
            diver: models::Diver::new(scene, kit, 0),
            bloom: models::bloom(scene, kit, 4).0,
            buoy: models::buoy(scene, kit),
        };
        for (_, model) in gallery.roots() {
            scene.put(model, root);
        }
        gallery
    }

    fn roots(&self) -> [(Exhibit, Id<Node>); 6] {
        [
            (Exhibit::Keelback, self.keel.root),
            (Exhibit::Moth, self.moth.root),
            (Exhibit::Rake, self.rake.root),
            (Exhibit::Diver, self.diver.root),
            (Exhibit::Bloom, self.bloom),
            (Exhibit::Buoy, self.buoy.0),
        ]
    }
}
