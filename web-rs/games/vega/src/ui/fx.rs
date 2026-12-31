//! What is drawn besides the run itself: tracers, rings, drops, stains, the leak's edge and the sweep
//! (`Renderer.ingest` and `Renderer.update`). No page in it.

use crate::engine::data::{LOOKS, TowerType};
use crate::engine::grid::Point;
use crate::engine::rules::Assist;
use crate::engine::sim::Event;

pub const STAIN_LIFE: f64 = 9.0;
const MOST: usize = 220;

pub enum Kind {
    Tracer { from: Point, to: Point, color: &'static str, width: f64 },
    Arc { points: Vec<Point> },
    Ring { at: Point, r0: f64, r1: f64, color: &'static str, dash: bool },
    Drops { at: Point, color: &'static str, seeds: Vec<f64>, big: bool },
    Text { at: Point, text: String, color: &'static str },
}

pub struct Effect {
    pub kind: Kind,
    pub age: f64,
    pub life: f64,
}

pub struct Stain {
    pub at: Point,
    pub r: f64,
    pub color: &'static str,
    pub age: f64,
    pub seed: f64,
}

pub struct Effects {
    pub fx: Vec<Effect>,
    pub stains: Vec<Stain>,
    pub leak_glow: f64,
    leak_cooldown: f64,
    /// Below 0: none.
    pub sweep: f64,
    seed: i64,
    pub assist: Assist,
}

impl Effects {
    pub fn new(assist: Assist) -> Self {
        Self { fx: Vec::new(), stains: Vec::new(), leak_glow: 0.0, leak_cooldown: 0.0, sweep: -1.0, seed: 1, assist }
    }

    /// Jitter for effects alone.
    fn rand(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
        self.seed as f64 / f64::from(0x7fff_ffff)
    }

    fn seeds(&mut self, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.rand()).collect()
    }

    fn push(&mut self, kind: Kind, life: f64) {
        self.fx.push(Effect { kind, age: 0.0, life });
        if self.fx.len() > MOST {
            self.fx.remove(0);
        }
    }

    /// Turns the simulation's events into effects.
    pub fn ingest(&mut self, events: &[Event], still: bool) {
        let p = &LOOKS.palette;
        let patient = LOOKS.specimens[crate::engine::data::EnemyType::Patient as usize].look.body.0;
        for event in events {
            match event {
                Event::Fire { tower, from, to, .. } => {
                    let from = *from;
                    let tracer = |to: Point, color, width| Kind::Tracer { from, to, color, width };
                    if self.assist.calm {
                        // No muzzle flash: one thin, dim line shows where the shot went.
                        if let Some(&to) = to.first() {
                            self.push(tracer(to, p.mint_dim.0, 1.0), 0.1);
                        }
                    } else if *tower == TowerType::Defibrillator {
                        let mut points = vec![from];
                        let mut before = from;
                        for &next in to {
                            let x = (before.x + next.x) / 2.0 + (self.rand() - 0.5) * 22.0;
                            let y = (before.y + next.y) / 2.0 + (self.rand() - 0.5) * 22.0;
                            points.push(Point { x, y });
                            points.push(next);
                            before = next;
                        }
                        self.push(Kind::Arc { points }, 0.16);
                    } else if *tower == TowerType::Lobotomizer {
                        if let Some(&to) = to.first() {
                            self.push(tracer(to, p.white.0, 2.5), 0.18);
                        }
                    } else if *tower == TowerType::Synapse {
                        for &to in to {
                            self.push(tracer(to, p.mint.0, 1.5), 0.1);
                        }
                    }
                }
                &Event::Splash { x, y, r } => {
                    let at = Point { x, y };
                    self.push(Kind::Ring { at, r0: r * 0.3, r1: r, color: p.chemical.0, dash: false }, 0.3);
                    if !still {
                        let seeds = self.seeds(6);
                        self.push(Kind::Drops { at, color: p.chemical.0, seeds, big: false }, 0.3);
                    }
                }
                &Event::Kill { enemy, x, y, boss, bounty, .. } => {
                    let look = &LOOKS.specimens[enemy as usize].look;
                    let at = Point { x, y };
                    let seeds = self.seeds(if boss {
                        16
                    } else if still {
                        4
                    } else {
                        8
                    });
                    self.push(Kind::Drops { at, color: look.body.0, seeds, big: boss }, if boss { 0.36 } else { 0.28 });
                    if !self.assist.calm {
                        let seed = self.rand() * 1000.0;
                        let r = look.r * if boss { 1.8 } else { 1.3 };
                        self.stains.push(Stain { at, r, color: p.blood_dark.0, age: 0.0, seed });
                        if self.stains.len() > 90 {
                            self.stains.remove(0);
                        }
                    }
                    if boss || bounty >= 12.0 {
                        let text = ["+", &(bounty as i64).to_string()].concat();
                        self.push(Kind::Text { at: Point { x, y: y - 14.0 }, text, color: p.mint.0 }, 0.36);
                    }
                }
                &Event::Leak { x, y, .. } => {
                    if self.leak_cooldown <= 0.0 && !self.assist.calm {
                        self.leak_glow = 1.0;
                        self.leak_cooldown = 1.0;
                    }
                    let at = Point { x, y };
                    self.push(Kind::Ring { at, r0: 6.0, r1: 40.0, color: p.blood.0, dash: false }, 0.34);
                }
                &Event::Sever { x, y, r } => {
                    let at = Point { x, y };
                    self.push(Kind::Ring { at, r0: r * 0.4, r1: r, color: p.blood.0, dash: true }, 0.34);
                }
                &Event::Heal { x, y, r } => {
                    let at = Point { x, y };
                    self.push(Kind::Ring { at, r0: 8.0, r1: r, color: p.mint_dim.0, dash: true }, 0.3);
                }
                &Event::Brood { x, y } | &Event::Shed { x, y } => {
                    let seeds = self.seeds(10);
                    self.push(Kind::Drops { at: Point { x, y }, color: patient, seeds, big: true }, 0.3);
                }
                Event::WaveClear { .. } => self.sweep = 0.0,
                Event::WaveStart { .. } | Event::Victory | Event::Over { .. } => {}
            }
        }
    }

    pub fn update(&mut self, dt: f64) {
        self.fx.retain_mut(|f| {
            f.age += dt;
            f.age < f.life
        });
        self.stains.retain_mut(|s| {
            s.age += dt;
            s.age < STAIN_LIFE
        });
        if self.leak_glow > 0.0 {
            self.leak_glow = f64::max(0.0, self.leak_glow - dt / 0.6);
        }
        if self.leak_cooldown > 0.0 {
            self.leak_cooldown -= dt;
        }
        if self.sweep >= 0.0 {
            self.sweep += dt / 0.34;
            if self.sweep > 1.0 {
                self.sweep = -1.0;
            }
        }
    }
}
