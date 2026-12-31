//! The menus' own choreography (`render/{menuDuel,previewLoop,menuMatchup,menuQuality}.ts`, `menu/menuShake.ts`):
//! no rules and no dice, the same time is always the same picture.

use super::SCENE;
use super::impact::{Impact, Kind, shake};
use crate::engine::fighter::State;
use crate::engine::{Class, DEFAULT_MODEL, Punch};
use crate::net::session::Drawn;

fn punch(word: &str) -> Punch {
    match word {
        "cross" => Punch::Cross,
        "hook" => Punch::Hook,
        "uppercut" => Punch::Uppercut,
        _ => Punch::Jab,
    }
}

/// A fighter of a script: nothing of the rules but what is drawn.
pub fn actor(seat: u8, class: Class, model: &'static str) -> Drawn {
    Drawn {
        seat,
        team: seat,
        class,
        model,
        local: false,
        x: 0.0,
        z: 0.0,
        yaw: 0.0,
        state: State::Idle,
        punch: None,
        punch_frame: 0,
        state_frame: 0,
        progress: 0.0,
        hit_flash: 0,
        alive: true,
    }
}

// ---- The duel -------------------------------------------------------------------------------------------------------

const HOME_X: f64 = 0.8;
const LUNGE: f64 = 0.28;
const WINDUP: f64 = 0.35;
const PUNCH_TIME: f64 = 0.55;
const HIT_AT: f64 = WINDUP + PUNCH_TIME * 0.5;

pub fn period() -> f64 {
    SCENE.duel.iter().map(|beat| beat.length).sum()
}

fn eased(v: f64) -> f64 {
    let c = v.clamp(0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub state: State,
    pub punch: Option<Punch>,
    pub progress: f64,
    pub flash: f64,
    pub alive: bool,
}

impl Pose {
    pub fn onto(&self, drawn: &mut Drawn) {
        (drawn.x, drawn.z, drawn.yaw, drawn.state) = (self.x, self.z, self.yaw, self.state);
        (drawn.punch, drawn.progress, drawn.alive) = (self.punch, self.progress, self.alive);
        drawn.hit_flash = self.flash.round() as i32;
    }
}

fn beat_at(t: f64) -> [Pose; 2] {
    let mut u = t.rem_euclid(period());
    let mut beat = None;
    for had in SCENE.duel {
        if u < had.length {
            beat = Some(had);
            break;
        }
        u -= had.length;
    }
    let mut frames = [0.0, 1.0].map(|i| Pose {
        x: if i == 0.0 { -HOME_X } else { HOME_X },
        z: 0.0,
        yaw: i * std::f64::consts::PI,
        state: State::Idle,
        punch: None,
        progress: 0.0,
        flash: 0.0,
        alive: true,
    });
    let Some(beat) = beat else { return frames };
    let a = usize::from(beat.attacker.min(1));
    let d = 1 - a;
    // Where each stands at rest, and which way it faces.
    let side = |i: usize| if i == 0 { (-HOME_X, 1.0) } else { (HOME_X, -1.0) };
    // The attacker steps in, throws and steps back.
    let step = eased(u / WINDUP) - eased((u - (WINDUP + PUNCH_TIME + 0.15)) / 0.35);
    frames[a].x = side(a).0 + side(a).1 * LUNGE * step;
    if u < WINDUP {
        frames[a].state = State::Walking;
    } else if u < WINDUP + PUNCH_TIME {
        frames[a].state = State::Punching;
        frames[a].punch = Some(punch(&beat.punch));
        frames[a].progress = (u - WINDUP) / PUNCH_TIME;
    } else if u < WINDUP + PUNCH_TIME + 0.5 {
        frames[a].state = State::Walking;
    }
    // The other guards, takes it, or goes down.
    let since = u - HIT_AT;
    let (home, way) = side(d);
    let other = &mut frames[d];
    match beat.reaction.0 {
        "block" => {
            if u > WINDUP * 0.6 && u < WINDUP + PUNCH_TIME + 0.2 {
                other.state = State::Blocking;
            }
            if since > 0.0 && since < 0.2 {
                other.x = home + way * -0.04;
            }
        }
        "hit" => {
            if (0.0..0.5).contains(&since) {
                other.state = State::Hit;
                other.progress = since / 0.5;
                other.flash = 8.0 * (1.0 - (since / 0.25).clamp(0.0, 1.0));
                other.x = home - way * 0.12 * eased(since / 0.2);
            } else if since >= 0.5 {
                other.x = home - way * 0.12 * (1.0 - eased((since - 0.5) / 0.4));
            }
        }
        _ if since >= 0.0 => {
            other.state = State::KnockedOut;
            other.progress = since.clamp(0.0, 1.0);
            other.flash = 8.0 * (1.0 - (since / 0.25).clamp(0.0, 1.0));
            other.alive = false;
            other.x = home - way * 0.2 * eased(since / 0.6);
        }
        _ => {}
    }
    frames
}

/// The footwork under the blows: in and out on a slow tide, and round in depth.
fn footwork(t: f64, who: usize) -> (f64, f64) {
    let w = std::f64::consts::TAU / period();
    let (way, phase, turn) = if who == 0 { (1.0, 0.0, 0.0) } else { (-1.0, 1.9, 0.8) };
    let tide = 0.22 * (w * 5.0 * t + phase).sin() + 0.07 * (w * 11.0 * t + who as f64).sin();
    (way * tide, way * 0.3 * (w * 3.0 * t + turn).sin())
}

fn places(t: f64) -> [(f64, f64); 2] {
    let frames = beat_at(t);
    [0, 1].map(|who| {
        let (dx, dz) = footwork(t, who);
        (frames[who].x + dx, dz)
    })
}

/// The two fighters at `t` seconds: the first on the left.
pub fn duel_at(t: f64) -> [Pose; 2] {
    let mut frames = beat_at(t);
    let (now, before, after) = (places(t), places(t - 0.05), places(t + 0.05));
    for i in 0..2 {
        (frames[i].x, frames[i].z) = now[i];
        let speed = (after[i].0 - before[i].0).hypot(after[i].1 - before[i].1) / 0.1;
        if frames[i].state == State::Idle && speed > 0.28 {
            frames[i].state = State::Walking;
        }
    }
    for i in 0..2 {
        frames[i].yaw = (now[1 - i].1 - now[i].1).atan2(now[1 - i].0 - now[i].0);
    }
    frames
}

/// The blows that land in (`from`, `to`], in seconds of the loop: (kind, attacker, power, where, way).
pub fn duel_impacts(from: f64, to: f64) -> Vec<Impact> {
    let mut out = Vec::new();
    if to <= from {
        return out;
    }
    let period = period();
    for lap in (from / period).floor() as i64..=(to / period).floor() as i64 {
        let mut start = 0.0;
        for beat in SCENE.duel {
            let at = lap as f64 * period + start + HIT_AT;
            if at > from && at <= to {
                let frames = duel_at(start + HIT_AT);
                let attacker = beat.attacker.min(1);
                let (a, v) = (frames[usize::from(attacker)], frames[usize::from(1 - attacker)]);
                let (dx, dz) = (v.x - a.x, v.z - a.z);
                let len = dx.hypot(dz).max(1e-9);
                let (kind, power) = match beat.reaction.0 {
                    "block" => (Kind::Block, 9.0),
                    "ko" => (Kind::Ko, 34.0),
                    _ => (
                        Kind::Hit,
                        match punch(&beat.punch) {
                            Punch::Jab => 6.0,
                            Punch::Cross => 10.0,
                            Punch::Hook => 14.0,
                            Punch::Uppercut => 20.0,
                        },
                    ),
                };
                out.push(Impact {
                    kind,
                    victim: 1 - attacker,
                    attacker: Some(attacker),
                    power,
                    at: gl::vec3(v.x as f32, 1.15, v.z as f32),
                    dir: ((dx / len) as f32, (dz / len) as f32),
                    color: (kind == Kind::Hit).then_some(SEAT_COLORS[usize::from(attacker)].0),
                });
            }
            start += beat.length;
        }
    }
    out
}

/// The two seats' colours: (colour, accent).
pub const SEAT_COLORS: [(u32, u32); 2] = [(0xff2e88, 0xff8cc4), (0x46e6ff, 0xc8f8ff)];

/// How far back the menu's camera stands so that both fit.
pub fn camera_distance(aspect: f32, fov: f32, half_width: f32) -> f32 {
    (half_width / ((fov.to_radians() / 2.0).tan() * aspect.max(0.2))).max(3.6)
}

// ---- The preview ----------------------------------------------------------------------------------------------------

/// The choosing screen's routine at `t` seconds.
pub fn preview_at(t: f64) -> Pose {
    let yaw = -0.5 + 0.45 * (t * 0.45).sin();
    let mut pose =
        Pose { x: 0.0, z: 0.0, yaw, state: State::Idle, punch: None, progress: 0.0, flash: 0.0, alive: true };
    let mut u = t.rem_euclid(SCENE.preview.iter().map(|s| s.length).sum());
    for segment in SCENE.preview {
        if u < segment.length {
            pose.state = match segment.state.0 {
                "punching" => State::Punching,
                "walking" => State::Walking,
                "blocking" => State::Blocking,
                _ => State::Idle,
            };
            pose.punch = segment.punch.map(|word| punch(&word));
            if pose.state == State::Walking {
                let along = 0.32 * (std::f64::consts::PI * u / segment.length).sin();
                (pose.x, pose.z) = (yaw.cos() * along, yaw.sin() * along);
            }
            if pose.state == State::Punching {
                pose.progress = u / segment.length;
            }
            break;
        }
        u -= segment.length;
    }
    pose
}

// ---- Who fights, and how well ---------------------------------------------------------------------------------------

pub fn pick_matchup(
    available: &[&'static str],
    round: usize,
    previous: Option<[&'static str; 2]>,
) -> [&'static str; 2] {
    let own: &'static str = &crate::engine::model(DEFAULT_MODEL).id;
    let source: Vec<&'static str> = available.iter().copied().filter(|id| *id != own).collect();
    let n = source.len();
    match n {
        0 => return [own, own],
        1 => return [source[0], own],
        _ => {}
    }
    let stride = ((n as f64 * 0.618).round() as usize).max(1);
    let mut i = (round * stride) % n;
    let mut j = (i + (n / 2).max(1) + round % 3) % n;
    if j == i {
        j = (i + 1) % n;
    }
    if previous == Some([source[i], source[j]]) {
        i = (i + 1) % n;
        j = if (j + 1) % n == i { (j + 2) % n } else { (j + 1) % n };
    }
    [source[i], source[j]]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Smooth,
    Pixel,
    Off,
}

#[derive(Clone, Copy, Debug)]
pub struct Quality {
    pub mode: Mode,
    pub dpr: f64,
    pub antialias: bool,
    pub fps: f64,
    pub lights: u8,
}

/// `resolveMenuQuality`: `setting` the menu fighters' choice, `preset` the graphics choice.
pub fn menu_quality(setting: &str, preset: &str, mobile: bool, ratio: f64) -> Quality {
    let weak = mobile || preset == "low";
    let mode = match setting {
        "off" => Mode::Off,
        "smooth" => Mode::Smooth,
        "pixel" => Mode::Pixel,
        _ if weak || preset == "medium" => Mode::Pixel,
        _ => Mode::Smooth,
    };
    let lights = if weak { 2 } else { 3 };
    match mode {
        Mode::Off => Quality { mode, dpr: 0.5, antialias: false, fps: 30.0, lights: 1 },
        Mode::Pixel => {
            let (dpr, fps) = if weak { (0.4, 24.0) } else { (0.5, 30.0) };
            Quality { mode, dpr, antialias: false, fps, lights }
        }
        Mode::Smooth => {
            let dpr = ratio.clamp(1.0, if weak { 1.0 } else { 1.5 });
            Quality { mode, dpr, antialias: true, fps: 30.0, lights }
        }
    }
}

// ---- The street's shake ---------------------------------------------------------------------------------------------

#[derive(Default)]
pub struct Shake {
    trauma: f32,
    at: f64,
}

impl Shake {
    fn left(&self, now: f64) -> f32 {
        (self.trauma - (1.15 * (now - self.at).max(0.0) / 1000.0) as f32).max(0.0)
    }

    pub fn push(&mut self, amount: f32, now: f64) {
        (self.trauma, self.at) = ((self.left(now) + amount.max(0.0)).min(1.0), now);
    }

    /// Whole pixels of the street and a small lift of its light.
    pub fn read(&self, now: f64) -> (i32, i32, f32) {
        let trauma = self.left(now);
        if trauma <= 0.004 {
            return (0, 0, 0.0);
        }
        let (x, y, _) = shake(trauma, (now / 1000.0) as f32);
        ((x / 0.55 * 5.0).round() as i32, (y / 0.44 * 3.0).round() as i32, trauma * trauma * 0.07)
    }
}
