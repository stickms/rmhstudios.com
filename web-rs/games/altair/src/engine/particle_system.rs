//! `engine/particle-system.ts`. The draws are from the sim's stream, as in the TypeScript.
// The negated comparisons keep what the TypeScript does with NaN.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::borrow::Cow;
use std::f64::consts::PI;

use super::dmath::{dcos, dsin, jround};
use super::types::{GameWorld, ParticleEntity};

const MAX_PARTICLES: usize = 300;

pub fn update_particles(particles: &mut Vec<ParticleEntity>, delta: f64) {
    particles.retain_mut(|p| {
        p.x += p.vx * delta;
        p.y += p.vy * delta;
        p.life -= delta;

        if p.text.as_deref().is_none_or(str::is_empty) {
            p.vy += 40.0 * delta; // gravity
            p.vx *= 1.0 - 2.0 * delta; // drag
        } else {
            p.vy *= 1.0 - 3.0 * delta;
        }

        !(p.life <= 0.0)
    });
}

pub fn spawn_damage_number(world: &mut GameWorld, x: f64, y: f64, amount: f64, is_crit: bool) {
    if world.particles.len() >= MAX_PARTICLES {
        return;
    }
    let rounded = jround(amount);
    let p = ParticleEntity {
        id: world.create_id(),
        x: x + (world.rng.rand() - 0.5) * 10.0,
        y: y - 10.0,
        vx: (world.rng.rand() - 0.5) * 30.0,
        vy: -60.0 - world.rng.rand() * 20.0,
        life: 0.8,
        max_life: 0.8,
        color: Cow::Borrowed(if is_crit { "#ffdd00" } else { "#ffffff" }),
        radius: 0.0,
        // `-0` is written "0".
        text: Some(if rounded == 0.0 { "0".to_string() } else { rounded.to_string() }),
        font_size: Some(if is_crit { 18.0 } else { 14.0 }),
    };
    world.particles.push(p);
}

/// The TypeScript's default `count` is 8.
pub fn spawn_death_burst(world: &mut GameWorld, x: f64, y: f64, color: &str, count: u32) {
    if world.particles.len() >= MAX_PARTICLES {
        return;
    }
    for i in 0..count {
        let angle = (PI * 2.0 * f64::from(i)) / f64::from(count) + (world.rng.rand() - 0.5) * 0.5;
        let speed = 60.0 + world.rng.rand() * 80.0;
        let p = ParticleEntity {
            id: world.create_id(),
            x,
            y,
            vx: dcos(angle) * speed,
            vy: dsin(angle) * speed,
            life: 0.4 + world.rng.rand() * 0.3,
            max_life: 0.7,
            color: Cow::Owned(color.to_string()),
            radius: 2.0 + world.rng.rand() * 2.0,
            ..Default::default()
        };
        world.particles.push(p);
    }
}

pub fn spawn_hit_flash(world: &mut GameWorld, x: f64, y: f64) {
    if world.particles.len() >= MAX_PARTICLES {
        return;
    }
    for _ in 0..3 {
        let angle = world.rng.rand() * PI * 2.0;
        let speed = 20.0 + world.rng.rand() * 40.0;
        let p = ParticleEntity {
            id: world.create_id(),
            x,
            y,
            vx: dcos(angle) * speed,
            vy: dsin(angle) * speed,
            life: 0.15,
            max_life: 0.15,
            color: Cow::Borrowed("#ffffff"),
            radius: 2.0 + world.rng.rand(),
            ..Default::default()
        };
        world.particles.push(p);
    }
}

pub fn spawn_xp_collect(world: &mut GameWorld, x: f64, y: f64) {
    for _ in 0..4 {
        let angle = world.rng.rand() * PI * 2.0;
        let speed = 30.0 + world.rng.rand() * 30.0;
        let p = ParticleEntity {
            id: world.create_id(),
            x,
            y,
            vx: dcos(angle) * speed,
            vy: dsin(angle) * speed - 20.0,
            life: 0.3 + world.rng.rand() * 0.2,
            max_life: 0.5,
            color: Cow::Borrowed("#44ff88"),
            radius: 1.5 + world.rng.rand(),
            ..Default::default()
        };
        world.particles.push(p);
    }
}

/// A ring of particles and a word above it: what the level-up and the evolution share.
struct Celebration {
    colors: [&'static str; 4],
    count: u32,
    speed: (f64, f64),
    life: (f64, f64),
    max_life: f64,
    radius: (f64, f64),
    word: &'static str,
    word_vy: f64,
    word_life: f64,
    word_color: &'static str,
    font_size: f64,
}

fn celebrate(world: &mut GameWorld, x: f64, y: f64, c: Celebration) {
    for i in 0..c.count {
        let angle = (PI * 2.0 * f64::from(i)) / f64::from(c.count);
        let speed = c.speed.0 + world.rng.rand() * c.speed.1;
        let p = ParticleEntity {
            id: world.create_id(),
            x,
            y,
            vx: dcos(angle) * speed,
            vy: dsin(angle) * speed,
            life: c.life.0 + world.rng.rand() * c.life.1,
            max_life: c.max_life,
            color: Cow::Borrowed(c.colors[i as usize % c.colors.len()]),
            radius: c.radius.0 + world.rng.rand() * c.radius.1,
            ..Default::default()
        };
        world.particles.push(p);
    }

    let text = ParticleEntity {
        id: world.create_id(),
        x,
        y: y - 20.0,
        vx: 0.0,
        vy: c.word_vy,
        life: c.word_life,
        max_life: c.word_life,
        color: Cow::Borrowed(c.word_color),
        radius: 0.0,
        text: Some(c.word.to_string()),
        font_size: Some(c.font_size),
    };
    world.particles.push(text);
}

pub fn spawn_level_up(world: &mut GameWorld, x: f64, y: f64) {
    celebrate(
        world,
        x,
        y,
        Celebration {
            colors: ["#ffdd00", "#ffaa00", "#ffffff", "#88ddff"],
            count: 16,
            speed: (100.0, 60.0),
            life: (0.6, 0.4),
            max_life: 1.0,
            radius: (2.5, 2.0),
            word: "LEVEL UP!",
            word_vy: -40.0,
            word_life: 1.2,
            word_color: "#ffdd00",
            font_size: 22.0,
        },
    );
}

pub fn spawn_evolution(world: &mut GameWorld, x: f64, y: f64) {
    celebrate(
        world,
        x,
        y,
        Celebration {
            colors: ["#dd44ff", "#8844ff", "#ffffff", "#ff44dd"],
            count: 24,
            speed: (120.0, 80.0),
            life: (0.8, 0.5),
            max_life: 1.3,
            radius: (3.0, 3.0),
            word: "EVOLVED!",
            word_vy: -35.0,
            word_life: 1.5,
            word_color: "#dd44ff",
            font_size: 24.0,
        },
    );
}
