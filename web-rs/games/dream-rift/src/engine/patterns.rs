//! The bullet patterns (`engine/sim/patterns.ts`): each is called once a frame while its emitter is active, and decides
//! what to fire from the frames since it began and the shared generator.

use super::PLAYFIELD_W;
use super::data::{self, Color, Shape};
use super::math::{PI, TAU, atan2, round, sin};
use super::pool::Pool;
use super::rng::Rng;
use super::tables::DifficultyMul;
use super::world::Bullet;

pub struct Ctx<'a> {
    pub t: i64,
    pub x: f64,
    pub y: f64,
    /// The nearest living player, for aimed fire.
    pub target: (f64, f64),
    pub diff: DifficultyMul,
    pub theme: &'a [Color],
    pub rng: &'a mut Rng,
    pub bullets: &'a mut Pool<Bullet>,
}

/// What one bullet is fired with; the rest is as the TypeScript defaults it.
#[derive(Clone, Copy)]
struct Fire {
    x: Option<f64>,
    y: Option<f64>,
    angle: f64,
    speed: f64,
    shape: Shape,
    color: Color,
    accel: f64,
    angular_vel: f64,
    min_speed: f64,
    max_speed: f64,
    spin: f64,
}

/// A shape in a colour, going `angle` at `speed`.
fn of(shape: Shape, color: Color, angle: f64, speed: f64) -> Fire {
    Fire {
        x: None,
        y: None,
        angle,
        speed,
        shape,
        color,
        accel: 0.0,
        angular_vel: 0.0,
        min_speed: 0.0,
        max_speed: 99.0,
        spin: 0.0,
    }
}

/// Collision radius is 62% of the drawn one: close grazes are survived.
fn hit_r(shape: Shape) -> f64 {
    (data::shape(shape).radius * 0.62).max(2.2)
}

impl Ctx<'_> {
    fn fire(&mut self, o: Fire) {
        let radius = hit_r(o.shape);
        let Some(b) = self.bullets.acquire() else { return };
        let mut speed = o.speed;
        if speed < o.min_speed {
            speed = o.min_speed;
        } else if speed > o.max_speed {
            speed = o.max_speed;
        }
        let (x, y) = (o.x.unwrap_or(self.x), o.y.unwrap_or(self.y));
        *b = Bullet {
            x,
            y,
            prev_x: x,
            prev_y: y,
            vx: super::math::cos(o.angle) * speed,
            vy: sin(o.angle) * speed,
            speed,
            angle: o.angle,
            accel: o.accel,
            angular_vel: o.angular_vel,
            min_speed: o.min_speed,
            max_speed: o.max_speed,
            radius,
            draw_radius: radius / 0.62,
            shape: o.shape,
            color: o.color,
            age: 0,
            ttl: -1,
            grazed_mask: 0,
            spin: o.spin,
            dying: 0,
        };
    }

    fn pick(&self, i: i64) -> Color {
        self.theme[i.rem_euclid(self.theme.len() as i64) as usize]
    }

    /// Aimed at the player, scattered a little on the lower difficulties.
    fn aim(&mut self) -> f64 {
        let at = atan2(self.target.1 - self.y, self.target.0 - self.x);
        at + self.rng.spread(self.diff.aim_error)
    }

    fn every(&self, base: f64, floor: f64) -> i64 {
        floor.max(round(base / self.diff.fire_rate)) as i64
    }

    fn on(&self, base: f64, floor: f64) -> bool {
        self.t % self.every(base, floor) == 0
    }

    /// Half way through the period that `on` marks.
    fn between(&self, base: f64, floor: f64, at: i64) -> bool {
        let every = self.every(base, floor);
        self.t % every == at % every
    }

    fn ring_count(&self, base: f64, max: f64) -> i32 {
        3.0f64.max(max.min(round(base * self.diff.bullet_count))) as i32
    }

    fn fan(&mut self, count: i32, center: f64, spread: f64, speed: f64, shape: Shape, color: Color) {
        if count <= 1 {
            return self.fire(of(shape, color, center, speed));
        }
        let start = center - spread / 2.0;
        let step = spread / f64::from(count - 1);
        for i in 0..count {
            self.fire(of(shape, color, start + step * f64::from(i), speed));
        }
    }

    fn ring(&mut self, count: i32, offset: f64, fire: Fire) {
        for i in 0..count {
            self.fire(Fire { angle: offset + (TAU / f64::from(count)) * f64::from(i), ..fire });
        }
    }
}

fn fan_count(base: f64, max: f64) -> i32 {
    1.0f64.max(max.min(round(base))) as i32
}

pub fn run(id: &str, c: &mut Ctx) {
    use Shape::{Amulet, Bubble, Knife, Kunai, Orb, OrbL, Pellet, Rice, Star};
    let speed = c.diff.bullet_speed;
    let t = c.t as f64;
    match id {
        "aimed3" => {
            if c.on(46.0, 18.0) {
                let (a, color) = (c.aim(), c.pick(0));
                c.fan(3, a, 0.35, 2.0 * speed, Pellet, color);
            }
        }
        "aimed5" => {
            if c.on(54.0, 22.0) {
                let count = fan_count(3.0 + 2.0 * c.diff.bullet_count, 9.0);
                let (a, color) = (c.aim(), c.pick(1));
                c.fan(count, a, 0.5, 2.2 * speed, Rice, color);
            }
        }
        "ring8" => {
            if c.on(70.0, 26.0) {
                let count = c.ring_count(8.0, 22.0);
                let offset = c.rng.next() * TAU;
                c.ring(count, offset, of(Orb, c.pick(0), 0.0, 1.7 * speed));
            }
        }
        "spreadDown" => {
            if c.on(40.0, 18.0) {
                let count = fan_count(4.0 * c.diff.bullet_count, 9.0);
                let a = PI / 2.0 + c.rng.spread(0.18);
                let color = c.pick(2);
                c.fan(count, a, 0.7, 1.9 * speed, Pellet, color);
            }
        }
        "spiralSmall" => {
            if c.on(6.0, 4.0) {
                let a = t * 0.4;
                let color = c.pick(0);
                c.fire(of(Pellet, color, a, 1.8 * speed));
                c.fire(of(Pellet, color, a + PI, 1.8 * speed));
            }
        }
        "nonspell-petals" => {
            if c.on(26.0, 14.0) {
                let count = c.ring_count(10.0, 26.0);
                let color = c.pick(c.t / 26);
                c.ring(count, (t * 0.05) % TAU, of(Orb, color, 0.0, 1.6 * speed));
            }
            if c.between(90.0, 48.0, 45) {
                let (a, color) = (c.aim(), c.pick(1));
                c.fan(5, a, 0.6, 2.4 * speed, Rice, color);
            }
        }
        "spell-spiralRose" => {
            if c.on(4.0, 3.0) {
                let base = t * 0.13;
                for a in 0..5 {
                    let angle = base + (TAU / 5.0) * f64::from(a);
                    let s = (1.5 + sin(t * 0.05) * 0.5) * speed;
                    c.fire(Fire { spin: 0.1, ..of(Orb, c.pick(a.into()), angle, s) });
                }
            }
        }
        "spell-fanBarrage" => {
            if c.on(60.0, 34.0) {
                let a = c.aim();
                for r in 0..4 {
                    let count = fan_count(5.0 + 2.0 * c.diff.bullet_count, 11.0);
                    let color = c.pick(r.into());
                    c.fan(count, a, 0.55, (1.6 + f64::from(r) * 0.3) * speed, Kunai, color);
                }
            }
            if c.on(12.0, 6.0) {
                let count = c.ring_count(16.0, 26.0);
                let offset = c.rng.next() * TAU;
                c.ring(count, offset, of(Pellet, c.pick(0), 0.0, 1.2 * speed));
            }
        }
        "spell-amuletRain" => {
            if c.on(8.0, 5.0) {
                let x = c.rng.range(20.0, PLAYFIELD_W - 20.0);
                let angle = PI / 2.0 + c.rng.spread(0.25);
                let fire = of(Amulet, c.pick(1), angle, 1.6 * speed);
                c.fire(Fire { x: Some(x), y: Some(0.0), spin: 0.05, ..fire });
            }
            if c.between(70.0, 40.0, 35) {
                let (a, color) = (c.aim(), c.pick(0));
                c.fan(7, a, 0.9, 2.2 * speed, Orb, color);
            }
        }
        "nonspell-tide" => {
            if c.on(20.0, 12.0) {
                let dir = if (t / 20.0) % 2.0 == 0.0 { 1.0 } else { -1.0 };
                let n = c.ring_count(9.0, 16.0);
                for i in 0..n {
                    let a = PI / 2.0 + dir * (-0.7 + (1.4 * f64::from(i)) / f64::from(n - 1));
                    c.fire(of(Orb, c.pick(0), a, 2.0 * speed));
                }
            }
        }
        "spell-bubbleStream" => {
            if c.on(18.0, 10.0) {
                let aimed = c.aim();
                let a = aimed + c.rng.spread(0.2);
                c.fire(of(Bubble, c.pick(2), a, 1.1 * speed));
            }
            if c.on(5.0, 4.0) {
                let count = c.ring_count(3.0, 6.0);
                c.ring(count, t * 0.21, of(Pellet, c.pick(1), 0.0, 1.7 * speed));
            }
        }
        "spell-whirlpool" => {
            if c.on(3.0, 3.0) {
                let a = t * 0.22;
                let first = c.pick(if c.t & 1 == 1 { 0 } else { 1 });
                c.fire(Fire { angular_vel: 0.012, ..of(Rice, first, a, 2.4 * speed) });
                c.fire(Fire { angular_vel: -0.012, ..of(Rice, c.pick(2), -a, 2.4 * speed) });
            }
        }
        "spell-crossWaves" => {
            if c.on(44.0, 26.0) {
                for q in 0..4 {
                    let count = fan_count(6.0 * c.diff.bullet_count, 11.0);
                    let center = (TAU / 4.0) * f64::from(q) + sin(t * 0.03);
                    let color = c.pick(q.into());
                    c.fan(count, center, 0.5, 1.9 * speed, Star, color);
                }
            }
        }
        "nonspell-starfall" => {
            if c.on(16.0, 10.0) {
                let n = c.ring_count(7.0, 12.0);
                for i in 0..n {
                    let x = (PLAYFIELD_W / f64::from(n)) * (f64::from(i) + 0.5) + c.rng.spread(8.0);
                    let fire = of(Star, c.pick(i.into()), PI / 2.0, 2.1 * speed);
                    c.fire(Fire { x: Some(x), y: Some(0.0), spin: 0.12, ..fire });
                }
            }
            if c.between(80.0, 46.0, 40) {
                let (a, color) = (c.aim(), c.pick(0));
                c.fan(5, a, 0.5, 2.6 * speed, Kunai, color);
            }
        }
        "spell-galaxySpiral" => {
            if c.on(3.0, 3.0) {
                let base = t * 0.09;
                for a in 0..4 {
                    let turn = (TAU / 4.0) * f64::from(a);
                    let orb = of(Orb, c.pick(a.into()), base + turn, 1.9 * speed);
                    c.fire(Fire { angular_vel: -0.006, ..orb });
                    let star = of(Star, c.pick(i64::from(a) + 1), -base + turn, 1.9 * speed);
                    c.fire(Fire { angular_vel: 0.006, ..star });
                }
            }
        }
        "spell-novaRings" => {
            let period = c.every(70.0, 44.0);
            if c.t % period == 0 {
                let count = c.ring_count(24.0, 30.0);
                let turns = t / period as f64;
                let color = c.pick(c.t / period);
                let fire = of(OrbL, color, 0.0, 2.4 * speed);
                c.ring(count, (turns * 0.2) % TAU, Fire { accel: -0.02, min_speed: 0.6, ..fire });
            }
            if c.on(10.0, 8.0) {
                let a = c.aim();
                c.fire(of(Pellet, c.pick(2), a, 3.0 * speed));
            }
        }
        "spell-voidLances" => {
            if c.on(50.0, 30.0) {
                let a = c.aim();
                for i in -3..=3 {
                    let fire = of(Knife, c.pick(0), a + f64::from(i) * 0.12, 1.0);
                    c.fire(Fire { accel: 0.07, max_speed: 4.2, ..fire });
                }
            }
            if c.on(9.0, 6.0) {
                let count = c.ring_count(12.0, 24.0);
                c.ring(count, t * 0.08, of(Orb, c.pick(1), 0.0, 1.4 * speed));
            }
        }
        "spell-finale" => {
            if c.on(4.0, 3.0) {
                let base = t * 0.11;
                for a in 0..6 {
                    let fire = of(Orb, c.pick(a.into()), base + (TAU / 6.0) * f64::from(a), 2.0 * speed);
                    c.fire(Fire { angular_vel: 0.004, ..fire });
                }
            }
            if c.on(36.0, 22.0) {
                let count = c.ring_count(20.0, 28.0);
                let offset = c.rng.next() * TAU;
                c.ring(count, offset, of(Star, c.pick(2), 0.0, 2.6 * speed));
            }
            if c.on(14.0, 10.0) {
                let a = c.aim();
                c.fire(of(Kunai, c.pick(0), a, 3.2 * speed));
            }
        }
        _ => {}
    }
}
