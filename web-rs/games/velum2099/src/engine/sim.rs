//! One drive: what `main.ts` starts, steps each frame and ends.

use serde::{Deserialize, Serialize};

use super::mission::{BUST_TIME, Contract, ESCAPE_TIME, Mission, Phase};
use super::save::Save;
use super::story::{Story, With};
use super::vehicle::{Keys, Pushed, Touch, Vehicle};
use super::weapon::Weapon;
use super::world::{Hit, World};
use super::{Dice, Event, hypot};

/// What is held in one frame.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Input {
    pub keys: Keys,
    pub touch: Touch,
    pub fire: bool,
    /// C: an evidence frame.
    pub capture: bool,
}

/// What the HUD shows (`getState`, `getHudState`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Hud {
    pub credits: i64,
    pub best: i64,
    pub combo: f64,
    pub heat: i32,
    pub phase: Phase,
    pub drug: bool,
    pub objective: String,
    pub distance: Option<f64>,
    pub bearing: f64,
    pub time_left: Option<f64>,
    pub time_max: Option<f64>,
    pub police: usize,
    pub bust: f64,
    pub escape: f64,
    pub speed: f64,
    /// `true` busted, `false` escaped.
    pub event: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sim {
    pub car: Vehicle,
    pub world: World,
    pub mission: Mission,
    pub weapon: Weapon,
    pub story: Option<Story>,
    pub save: Save,
    pub hud: Hud,
}

struct Others<'a>(&'a mut World, &'a mut Mission);

impl Pushed for Others<'_> {
    fn push(&mut self, kind: Hit, mesh: u32, by: [f64; 3]) {
        match kind {
            Hit::Traffic => {
                if let Some(car) = self.0.traffic.iter_mut().find(|c| c.mesh == mesh) {
                    car.x += by[0];
                    car.z += by[2];
                }
            }
            Hit::Police => {
                if let Some(cop) = self.1.police.iter_mut().find(|c| c.mesh == mesh) {
                    cop.x += by[0];
                    cop.z += by[2];
                }
            }
            _ => {
                for cone in self.0.chunks.iter_mut().flat_map(|c| &mut c.cones).filter(|c| c.mesh == mesh) {
                    for i in 0..3 {
                        cone.pos[i] += by[i];
                    }
                }
            }
        }
    }
}

macro_rules! with {
    ($sim:ident, $dice:ident, $out:ident) => {
        With {
            car: &$sim.car,
            world: &$sim.world,
            mission: &mut $sim.mission,
            save: &mut $sim.save,
            dice: $dice,
            out: $out,
        }
    };
}

impl Sim {
    pub fn new(best: i64, save: Save) -> Self {
        Self {
            car: Vehicle::default(),
            world: World::new(),
            mission: Mission::new(best),
            weapon: Weapon::default(),
            story: None,
            save,
            hud: Hud::default(),
        }
    }

    /// `_startSimulation`: a free drive, or a mission of the campaign.
    pub fn start(&mut self, mission: Option<&str>, dice: Dice, out: &mut Vec<Event>) {
        self.story = None;
        self.mission.story_mode = mission.is_some();
        self.mission.start_session(&self.car, &mut *dice, out);
        if let Some(id) = mission {
            let mut story = Story::default();
            story.start(id, &mut with!(self, dice, out));
            self.story = Some(story);
        }
        self.mission.said.clear();
    }

    /// `_teardownSimulation`.
    pub fn stop(&mut self) {
        if self.story.take().is_some() {
            self.mission.target = None;
        }
        self.mission.story_mode = false;
        self.mission.contract = None;
        self.mission.suspend();
    }

    pub fn take_contract(&mut self, contract: Contract, out: &mut Vec<Event>) {
        self.mission.set_contract(Some(contract), out);
    }

    /// A shared drive begins side by side.
    pub fn line_up(&mut self, slot: i32) {
        self.car.pos = [(f64::from(slot) - 3.5) * 3.6, 0.0, 0.0];
        self.car.ry = 0.0;
        self.car.velocity = 0.0;
        self.car.lateral = 0.0;
    }

    pub fn choose(&mut self, id: &str, dice: Dice, out: &mut Vec<Event>) {
        let Some(mut story) = self.story.take() else { return };
        story.choose(id, &mut with!(self, dice, out));
        self.story = Some(story);
    }

    pub fn proceed(&mut self, again: bool, dice: Dice, out: &mut Vec<Event>) {
        let Some(mut story) = self.story.take() else { return };
        story.proceed(again, &mut with!(self, dice, out));
        self.story = Some(story);
    }

    /// One frame of `_gameLoop`.
    pub fn step(&mut self, input: Input, dt: f64, dice: Dice, out: &mut Vec<Event>) {
        if let Some(story) = &mut self.story {
            story.capture_pressed |= input.capture;
        }
        self.car.ground_y = self.world.ground_height(self.car.pos[0], self.car.pos[2]);
        self.car.update(dt, input.keys, input.touch, &mut *dice);
        let mut solids = self.world.collidables(self.car.pos[0], self.car.pos[2], 30.0);
        self.mission.police_solids(&mut solids);
        let bumps = self.car.collide(&solids, dt, &mut Others(&mut self.world, &mut self.mission));
        self.world.update_chunks(self.car.pos[0], self.car.pos[2]);
        self.world.drive(dt);

        self.mission.report_collisions(&bumps, out);
        self.mission.update(dt, &self.car, &mut self.world, &mut *dice, out);
        if let Some(mut story) = self.story.take() {
            story.hear(&mut self.mission);
            story.report_collisions(&bumps);
            story.update(dt, &mut with!(self, dice, out));
            self.story = Some(story);
        }
        if input.fire || input.touch.fire {
            self.weapon.fire(&self.car, out);
        }
        self.weapon.update(dt, &mut self.mission, out);
        if let Some(story) = &mut self.story {
            story.hear(&mut self.mission);
        }
        self.mission.said.clear();
        self.hud = self.read_hud();
    }

    fn read_hud(&mut self) -> Hud {
        let m = &mut self.mission;
        let car = &self.car;
        let mut distance = None;
        let mut bearing = 0.0;
        if let Some(t) = m.target {
            let (dx, dz) = (t.x - car.pos[0], t.z - car.pos[2]);
            let d = hypot(dx, dz);
            distance = Some(d);
            let (fx, fz) = (-libm::sin(car.ry), -libm::cos(car.ry));
            let d = if d == 0.0 { 1.0 } else { d };
            let (tx, tz) = (dx / d, dz / d);
            bearing = (fx * tz - fz * tx).atan2(fx * tx + fz * tz);
        }
        let tag = if m.is_drug { " [DRUG]" } else { "" };
        let mut hud = Hud {
            credits: m.credits,
            best: m.best,
            combo: m.combo,
            heat: m.heat,
            phase: m.phase,
            drug: m.is_drug,
            objective: match m.phase {
                Phase::Idle => "空闲 · STANDBY".to_owned(),
                Phase::Pickup => format!("取货 · PICK UP{tag}"),
                Phase::Deliver => format!("送达 · DELIVER{tag}"),
            },
            distance,
            bearing,
            time_left: m.time_left,
            time_max: m.time_max,
            police: m.police.len(),
            bust: if m.police.is_empty() { 0.0 } else { (m.bust_timer / BUST_TIME).min(1.0) },
            escape: if m.police.is_empty() { 0.0 } else { (m.escape_timer / ESCAPE_TIME).min(1.0) },
            speed: car.speed_kmh(),
            event: m.last_event.take(),
        };
        if let Some(story) = &self.story {
            hud.objective = story.label();
            let timed = story.current.as_ref().filter(|c| c.timer.is_some());
            hud.time_left = timed.and_then(|c| c.timer);
            hud.time_max = timed.and_then(|c| c.timer_max);
        }
        hud
    }
}
