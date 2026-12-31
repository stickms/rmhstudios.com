//! Everyone who moves (`ui/scene/People.tsx`, `Avatar.tsx`, `Combat.tsx`): the player, customers, farmhands, officers,
//! and the tracers of their shots.

use std::collections::BTreeMap;

use gl::{Id, Instance, Instances, Material, Node, Quat, Scene, Vec3, shape, turn, vec3};

use super::figure::{Figure, Limbs, Wardrobe};
use super::mesh::rgb;
use crate::engine::ids::*;
use crate::engine::nav::{mover_y, step_ticks, tile_top};
use crate::engine::types::{Event, Mover, TICK_MS, World};
use crate::play::avatar::locomotion_blend;
use crate::play::rig::Rig;
use crate::play::store::PLAYER;

const SHOTS: usize = 24;
const TRACER_MS: f64 = 130.0;
const FLASH_MS: f64 = 70.0;
const DYING_MS: f64 = 2600.0;
/// Muzzle height above the tile.
const MUZZLE_Y: f64 = 0.22;

/// Smoothing toward a target at `rate` a second.
fn ease(dt: f64, rate: f64) -> f64 {
    1.0 - (-rate * dt).exp()
}

fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

/// A customer or a farmhand between the rules' ticks.
struct Person {
    figure: Figure,
    ready: bool,
    tick: i64,
    before: [f64; 3],
    now: [f64; 3],
    yaw: f64,
    speed: f64,
    phase: f64,
    clock: f64,
    jump: f64,
    fall: f64,
    work: f64,
}

struct Officer {
    figure: Figure,
    flash: Id<Node>,
    phase: f64,
}

struct Shot {
    from: Vec3,
    to: Vec3,
    at: f64,
}

struct Avatar {
    figure: Figure,
    skin: SkinId,
    gun: Id<Node>,
    clock: f64,
    phase: f64,
    down: f64,
}

pub struct People {
    group: Id<Node>,
    wardrobe: Wardrobe,
    persons: BTreeMap<(bool, i64), Person>,
    officers: BTreeMap<i64, Officer>,
    /// Officers who were shot down, and when.
    fallen: Vec<(Figure, f64)>,
    avatar: Option<Avatar>,
    shots: Vec<Shot>,
    tracers: Id<Instances>,
    flashes: Id<Instances>,
}

impl People {
    pub fn new(scene: &mut Scene, root: Id<Node>) -> Self {
        let group = scene.add(root, Node::group());
        let cube = scene.geometry(shape::cuboid(1.0, 1.0, 1.0));
        let butter = scene.material(Material::basic(gl::hex(rgb("butter"))).clear(0.95).depth(false));
        let tracers = scene.instances(Instances::default());
        scene.add(group, Node::many(cube, butter, tracers).order(3));
        let ball = scene.geometry(shape::sphere(1.0, 8, 6));
        let cream = scene.material(Material::basic(gl::hex(rgb("cream"))).depth(false));
        let flashes = scene.instances(Instances::default());
        scene.add(group, Node::many(ball, cream, flashes).order(4));
        Self {
            group,
            wardrobe: Wardrobe::default(),
            persons: BTreeMap::new(),
            officers: BTreeMap::new(),
            fallen: Vec::new(),
            avatar: None,
            shots: Vec::new(),
            tracers,
            flashes,
        }
    }

    /// Another town: nobody of the old one stays.
    pub fn clear(&mut self, scene: &mut Scene) {
        for person in std::mem::take(&mut self.persons).into_values() {
            scene.remove(person.figure.root);
        }
        for officer in std::mem::take(&mut self.officers).into_values() {
            scene.remove(officer.figure.root);
        }
        for (figure, _) in self.fallen.drain(..) {
            scene.remove(figure.root);
        }
        self.shots.clear();
    }

    /// How many figures stand, the player's included.
    pub fn count(&self) -> usize {
        self.persons.len() + self.officers.len() + self.fallen.len() + usize::from(self.avatar.is_some())
    }

    /// What the rules said happened: shots, and officers who went down.
    pub fn told(&mut self, scene: &mut Scene, w: &World, events: &[Event], now: f64) {
        for event in events {
            match event {
                Event::Shot { fx, fz, tx, tz, .. } => {
                    if self.shots.len() >= SHOTS {
                        self.shots.remove(0);
                    }
                    let end = |x: f64, z: f64| vec3(x as f32, (tile_top(w, x, z) + MUZZLE_Y) as f32, z as f32);
                    self.shots.push(Shot { from: end(*fx, *fz), to: end(*tx, *tz), at: now });
                }
                Event::OfficerDown { officer_id, .. } => {
                    // Where it was last drawn, it lies for a while.
                    if let Some(officer) = self.officers.remove(officer_id) {
                        scene[officer.flash].visible = false;
                        self.fallen.push((officer.figure, now));
                        if self.fallen.len() > 6 {
                            let (figure, _) = self.fallen.remove(0);
                            scene.remove(figure.root);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    pub fn frame(&mut self, scene: &mut Scene, w: &World, rig: &Rig, dt_ms: f64, now: f64) {
        let dt = (dt_ms / 1000.0).clamp(0.0, 0.1);
        self.player(scene, w, rig, dt);
        self.walkers(scene, w, dt);
        self.force(scene, w, dt);
        self.effects(scene, now);
    }

    fn player(&mut self, scene: &mut Scene, w: &World, rig: &Rig, dt: f64) {
        let player = w.players.get(PLAYER);
        let skin = player.map_or(SkinId::Citizen, |p| p.skin);
        if self.avatar.as_ref().is_none_or(|had| had.skin != skin) {
            if let Some(had) = self.avatar.take() {
                scene.remove(had.figure.root);
            }
            let figure = self.wardrobe.figure(scene, self.group, skin);
            let gun = self.wardrobe.gun(scene, &figure);
            self.avatar = Some(Avatar { figure, skin, gun, clock: 0.0, phase: 0.0, down: 0.0 });
        }
        let Some(me) = &mut self.avatar else { return };
        let rt = &rig.runtime;
        let a = rt.avatar;
        me.clock += dt;
        let root = &mut scene[me.figure.root];
        root.at = vec3(a.x as f32, rt.avatar_y as f32, a.z as f32);
        root.rot = turn(0.0, a.yaw as f32, 0.0);
        let dead = player.is_some_and(|p| p.arms.downed_until > w.tick);
        me.down += (if dead { -std::f64::consts::FRAC_PI_2 } else { 0.0 } - me.down) * ease(dt, 6.0);
        scene[me.figure.tilt].rot = turn(me.down as f32, 0.0, 0.0);
        scene[me.gun].visible = player.is_some_and(|p| p.arms.equipped.is_some());
        let [idle, walk, run] = locomotion_blend(a.speed);
        // The gait goes with the ground covered, so that feet do not skate.
        me.phase += a.speed * dt * 6.2;
        let swing = (me.phase.sin() * (walk * 0.62 + run)) as f32;
        me.figure.set(
            scene,
            Limbs {
                arm_left: -swing * 0.9,
                arm_right: swing * 0.9,
                leg_left: swing,
                leg_right: -swing,
                bob: (me.phase.sin().abs() * 0.016 * (walk + run * 1.4)) as f32,
                breath: ((me.clock * 2.1).sin() * 0.012 * idle) as f32,
                lean: (run * 0.2 + walk * 0.05) as f32,
            },
        );
    }

    fn walkers(&mut self, scene: &mut Scene, w: &World, dt: f64) {
        let npcs = w.npcs.iter().map(|n| ((false, n.id), n.look, &n.mover, false));
        let hands = w.workers.iter().map(|k| ((true, k.id), SkinId::Worker, &k.mover, k.state == WorkerState::Working));
        let all: Vec<((bool, i64), SkinId, &Mover, bool)> = npcs.chain(hands).collect();
        let gone: Vec<(bool, i64)> =
            self.persons.keys().filter(|key| !all.iter().any(|(had, ..)| had == *key)).copied().collect();
        for key in gone {
            if let Some(person) = self.persons.remove(&key) {
                scene.remove(person.figure.root);
            }
        }
        let (wardrobe, group) = (&mut self.wardrobe, self.group);
        for (key, skin, agent, working) in all {
            let p = self.persons.entry(key).or_insert_with(|| Person {
                figure: wardrobe.figure(scene, group, skin),
                ready: false,
                tick: -1,
                before: [0.0; 3],
                now: [0.0; 3],
                yaw: 0.0,
                speed: 0.0,
                phase: 0.0,
                clock: 0.0,
                jump: 0.0,
                fall: 0.0,
                work: 0.0,
            });
            // Sampled once a tick, drawn between the last two.
            if w.tick != p.tick {
                let at = [agent.x, mover_y(w, agent), agent.z];
                // After a gap it snaps rather than glides across the map.
                p.before = if p.ready && w.tick - p.tick <= 1 { p.now } else { at };
                p.now = at;
                p.tick = w.tick;
            }
            if !p.ready {
                p.ready = true;
                p.yaw = agent.yaw;
            }
            let a = (w.acc_ms / TICK_MS).clamp(0.0, 1.0);
            let at: [f64; 3] = std::array::from_fn(|i| p.before[i] + (p.now[i] - p.before[i]) * a);
            p.yaw += wrap(agent.yaw - p.yaw) * ease(dt, 12.0);
            let root = &mut scene[p.figure.root];
            root.at = vec3(at[0] as f32, at[1] as f32, at[2] as f32);
            root.rot = turn(0.0, p.yaw as f32, 0.0);

            let step = agent.path.first().filter(|_| agent.leg > 0);
            let progress = step.map_or(0.0, |s| {
                agent.leg as f64 / step_ticks(s.kind, s.x - agent.from_x, s.z - agent.from_z, false) as f64
            });
            let kind = step.map(|s| s.kind);
            let jump = if kind == Some(MoveKind::Jump) { 1.0 } else { 0.0 };
            let fall = if kind == Some(MoveKind::Fall) && progress > 0.3 { 1.0 } else { 0.0 };
            p.jump += (jump - p.jump) * ease(dt, 16.0);
            p.fall += (fall - p.fall) * ease(dt, 16.0);
            p.work += (if working { 1.0 } else { 0.0 } - p.work) * ease(dt, 8.0);
            let covered = (p.now[0] - p.before[0]).hypot(p.now[2] - p.before[2]);
            let speed = if kind == Some(MoveKind::Walk) { covered / (TICK_MS / 1000.0) } else { 0.0 };
            p.speed += (speed - p.speed) * ease(dt, 10.0);
            p.clock += dt;
            p.phase += p.speed * dt * 6.2;

            let ground = 1.0 - (p.jump + p.fall).min(1.0);
            let [idle, walk, _] = locomotion_blend(p.speed);
            let swing = p.phase.sin() * 0.62 * walk * ground;
            let hack = (p.clock * 9.0).sin();
            // Legs stride, tuck in a jump, dangle in a fall. Arms counter-swing, fly up in a fall, chop at work.
            let tuck = -0.95 * p.jump - 0.2 * p.fall;
            let arm_air = if p.fall > p.jump { -2.6 + (p.clock * 14.0).sin() * 0.15 } else { -1.1 };
            let air = p.jump.max(p.fall);
            let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
            let walk_arm = -swing * 0.9;
            p.figure.set(
                scene,
                Limbs {
                    leg_left: (swing * (1.0 - p.work) + tuck) as f32,
                    leg_right: (-swing * (1.0 - p.work) + tuck * 0.6 + 0.25 * p.fall) as f32,
                    arm_left: mix(mix(walk_arm, arm_air, air), -0.7 + hack * 0.25, p.work) as f32,
                    arm_right: mix(
                        mix(-walk_arm, arm_air, air),
                        -0.9 + (p.clock * 9.0 + std::f64::consts::PI).sin() * 0.6,
                        p.work,
                    ) as f32,
                    bob: (p.phase.sin().abs() * 0.016 * walk * ground - p.work * (0.015 + 0.015 * (hack * 0.5 + 0.5)))
                        as f32,
                    breath: ((p.clock * 2.1).sin() * 0.012 * idle * ground) as f32,
                    lean: (walk * 0.05 + p.work * (0.3 + 0.12 * hack) - p.fall * 0.15) as f32,
                },
            );
        }
    }

    fn force(&mut self, scene: &mut Scene, w: &World, dt: f64) {
        let gone: Vec<i64> =
            self.officers.keys().filter(|id| !w.officers.iter().any(|o| o.id == **id)).copied().collect();
        for id in gone {
            if let Some(officer) = self.officers.remove(&id) {
                scene.remove(officer.figure.root);
            }
        }
        for o in &w.officers {
            let (wardrobe, group) = (&mut self.wardrobe, self.group);
            let officer = self.officers.entry(o.id).or_insert_with(|| {
                let skin = SkinId::of(o.kind.word()).unwrap_or(SkinId::Metrocop);
                let figure = wardrobe.figure(scene, group, skin);
                let gun = wardrobe.gun(scene, &figure);
                let ball = scene.geometry(shape::sphere(0.04, 8, 6));
                let paint = scene.material(Material::basic(gl::hex(rgb("butter"))));
                let flash = scene.add(gun, Node::mesh(ball, paint).at(0.0, 0.0, 0.17).hidden());
                Officer { figure, flash, phase: 0.0 }
            });
            let y = mover_y(w, &o.mover);
            let root = &mut scene[officer.figure.root];
            root.at = vec3(o.mover.x as f32, y as f32, o.mover.z as f32);
            root.rot = turn(0.0, o.aim as f32, 0.0);
            let walking = !o.mover.path.is_empty();
            officer.phase += if walking { dt * 9.0 } else { 0.0 };
            let swing = if walking { (officer.phase.sin() * 0.7) as f32 } else { 0.0 };
            officer.figure.set(scene, Limbs { leg_left: swing, leg_right: -swing, ..Limbs::default() });
            scene[officer.flash].visible = w.tick - o.fired_tick <= 1;
        }
    }

    fn effects(&mut self, scene: &mut Scene, now: f64) {
        self.fallen.retain(|(figure, at)| {
            let stays = now - at < DYING_MS;
            if stays {
                let t = ((now - at) / 400.0).min(1.0) as f32;
                scene[figure.tilt].rot = turn(-std::f32::consts::FRAC_PI_2 * t, 0.0, 0.0);
            } else {
                scene.remove(figure.root);
            }
            stays
        });
        self.shots.retain(|shot| now - shot.at <= TRACER_MS);
        let mut tracers = Vec::new();
        let mut flashes = Vec::new();
        for shot in &self.shots {
            let way = shot.to - shot.from;
            let len = way.length().max(0.001);
            let life = (1.0 - (now - shot.at) / TRACER_MS) as f32;
            let thick = 0.012 * life + 0.004;
            let look = Quat::from_rotation_arc(Vec3::Z, way / len);
            tracers.push(Instance::new(gl::place(shot.from + way * 0.5, look, vec3(thick, thick, len))));
            if now - shot.at < FLASH_MS {
                let f = (1.0 - (now - shot.at) / FLASH_MS) as f32 * 0.035;
                flashes.push(Instance::new(gl::place(shot.from, Quat::IDENTITY, Vec3::splat(f))));
            }
        }
        scene[self.tracers].0 = tracers;
        scene[self.flashes].0 = flashes;
    }
}
