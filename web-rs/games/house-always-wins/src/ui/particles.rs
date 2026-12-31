//! `sprites/effects.ts`: the engine says where a burst is, this scatters it. Only for the eye.

use crate::engine::Event;

/// The size, the colour and the whole life are the drawing's (`draw.rs`), which only a browser has.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    vx: f64,
    vy: f64,
    pub life: f64,
    pub max: f64,
    pub size: f64,
    pub color: String,
    gravity: f64,
}

const CAP: usize = 260;

#[derive(Default)]
pub struct Particles(pub Vec<Particle>);

impl Particles {
    fn add(&mut self, particle: Particle) {
        if self.0.len() >= CAP {
            self.0.remove(0);
        }
        self.0.push(particle);
    }

    pub fn event(&mut self, event: &Event, random: &mut dyn FnMut() -> f64) {
        let n = event.n.as_deref().unwrap_or_default();
        let color = event.c.clone().unwrap_or_default();
        match (event.k.as_str(), n) {
            ("burst", &[x, y, count, speed, gravity, life, size]) => {
                for _ in 0..count as usize {
                    let a = random() * std::f64::consts::TAU;
                    let s = speed * (0.3 + random() * 0.7);
                    let color = color.clone();
                    let (vx, vy) = (a.cos() * s, a.sin() * s);
                    self.add(Particle { x, y, vx, vy, life, max: life, size, color, gravity });
                }
            }
            ("trail", &[x, y]) => {
                let x = x + (random() - 0.5) * 4.0;
                let y = y + (random() - 0.5) * 4.0;
                let (vx, vy) = ((random() - 0.5) * 10.0, (random() - 0.5) * 10.0);
                self.add(Particle { x, y, vx, vy, life: 0.28, max: 0.28, size: 2.0, color, gravity: 0.0 });
            }
            ("dust", &[x, y, way]) if random() < 0.3 => {
                let vx = way * (20.0 + random() * 30.0);
                let vy = -random() * 20.0;
                let color = "#5a5048".to_owned();
                self.add(Particle { x, y, vx, vy, life: 0.3, max: 0.3, size: 1.0, color, gravity: 120.0 });
            }
            _ => {}
        }
    }

    pub fn update(&mut self, dt: f64) {
        self.0.retain_mut(|p| {
            p.life -= dt;
            if p.life <= 0.0 {
                return false;
            }
            p.vy += p.gravity * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            true
        });
    }
}
