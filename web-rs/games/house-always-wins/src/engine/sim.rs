//! `engine/GameEngine.ts` and `scenes/IntroScene.ts`: the opening, the world, and the fade between them; and the one
//! door to all of it, [`Sim::after`].

use serde::{Deserialize, Serialize};

use super::data::{CANVAS_H, CANVAS_W, MAX_DT, color, room};
use super::ng::Meta;
use super::poker::Table;
use super::save::Run;
use super::world::{Out, World};
use super::{Events, Input, clamp};

kit::names!(Scene { Intro = "intro", World = "world" });
kit::names!(Fading { In = "in", Out = "out" });
kit::names!(Coin { Spin = "spin", Land = "land", Leave = "leave" });

const FADE_SECS: f64 = 0.4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Intro {
    pub t: f64,
    pub phase: Coin,
    pub landed: bool,
    pub leave_timer: f64,
}

impl Default for Intro {
    fn default() -> Self {
        Self { t: 0.0, phase: Coin::Spin, landed: false, leave_timer: 0.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sim {
    pub save: Run,
    pub meta: Meta,
    /// None until "Play".
    pub scene: Option<Scene>,
    pub intro: Intro,
    pub world: World,
    pub fade_alpha: f64,
    pub fading: Option<Fading>,
    pub fade_timer: f64,
    pub pending: Option<Scene>,
    /// The poker table, while it is sat at.
    pub poker: Option<Table>,
    /// What the last step did, for the page.
    pub events: Events,
}

/// One thing that happens to the game.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Act {
    Frame {
        held: Vec<String>,
        pressed: Vec<String>,
        dt: f64,
    },
    Choice(String),
    /// Only the traces: puts the player somewhere, so that the whole casino comes up.
    Warp {
        x: f64,
        y: f64,
    },
    Deal {
        stake: f64,
        seed: i32,
    },
    Hold(usize),
    Draw,
    Again,
    Leave,
}

impl Sim {
    pub fn new(save: Run, meta: Meta) -> Self {
        Self { save, meta, ..Self::default() }
    }

    /// `engine.start`: with the opening for who has not seen it.
    pub fn start(&mut self) {
        self.events = Events::default();
        let seen = self.save.intro_seen;
        self.save.intro_seen = true;
        self.switch(if seen { Scene::World } else { Scene::Intro }, &mut Input::default());
    }

    fn switch(&mut self, scene: Scene, input: &mut Input) {
        self.scene = Some(scene);
        match scene {
            Scene::Intro => {
                self.intro = Intro::default();
                self.events.note("music", "intro");
                self.events.note("area", "");
                self.events.note("music", "intro");
            }
            Scene::World => {
                let mut out = Out { save: &mut self.save, meta: &self.meta, events: &mut self.events, input };
                self.world.enter(&mut out);
                let name = room(&self.world.room_id).map_or("The Lobby", |room| room.name.0);
                self.events.note("area", name);
                self.events.note("music", "lobby");
            }
        }
    }

    /// A step of the loop: `dt` in seconds, at most `MAX_DT`. Events are of this step.
    pub fn frame(&mut self, input: &Input, dt: f64) {
        self.events = Events::default();
        let dt = dt.min(MAX_DT);
        let mut input = input.clone();
        if let Some(fading) = self.fading {
            self.fade_timer += dt;
            let t = clamp(self.fade_timer / FADE_SECS, 0.0, 1.0);
            match fading {
                Fading::Out => {
                    self.fade_alpha = t;
                    if t >= 1.0 {
                        self.fading = Some(Fading::In);
                        self.fade_timer = 0.0;
                        if let Some(scene) = self.pending.take() {
                            self.switch(scene, &mut input);
                        }
                    }
                }
                Fading::In => {
                    self.fade_alpha = 1.0 - t;
                    if t >= 1.0 {
                        self.fading = None;
                        self.fade_alpha = 0.0;
                    }
                }
            }
            return;
        }
        match self.scene {
            Some(Scene::Intro) => {
                if self.intro_frame(&input, dt) {
                    self.pending = Some(Scene::World);
                    self.fading = Some(Fading::Out);
                    self.fade_timer = 0.0;
                }
            }
            Some(Scene::World) => {
                let mut out =
                    Out { save: &mut self.save, meta: &self.meta, events: &mut self.events, input: &mut input };
                self.world.update(dt, &mut out);
                if self.events.0.iter().any(|e| e.k == "poker") {
                    self.poker = Some(Table::default());
                }
            }
            None => {}
        }
    }

    /// True when the opening is over.
    fn intro_frame(&mut self, input: &Input, dt: f64) -> bool {
        let called = input.jump() || input.interact();
        let intro = &mut self.intro;
        intro.t += dt;
        match intro.phase {
            Coin::Spin => {
                if called && intro.t > 1.0 {
                    intro.phase = Coin::Land;
                    intro.t = 0.0;
                    intro.landed = true;
                    let at = [CANVAS_W / 2.0, CANVAS_H / 2.0 - 10.0, 24.0, 120.0, 140.0, 0.9, 2.0];
                    self.events.burst(color::GOLD_BRIGHT, at);
                }
            }
            Coin::Land => {
                if called && intro.t > 1.2 {
                    intro.phase = Coin::Leave;
                    intro.t = 0.0;
                }
            }
            Coin::Leave => {
                intro.leave_timer += dt;
                return intro.leave_timer > 0.6;
            }
        }
        false
    }

    /// Applies an act in place. False, and nothing changed, for one that is refused.
    pub fn apply(&mut self, act: &Act) -> bool {
        if let Act::Frame { held, pressed, dt } = act {
            self.frame(&Input { held: held.clone(), pressed: pressed.clone() }, *dt);
            return true;
        }
        let events = std::mem::take(&mut self.events);
        let done = match act {
            Act::Frame { .. } => true,
            Act::Choice(action) => {
                let mut input = Input::default();
                let mut out =
                    Out { save: &mut self.save, meta: &self.meta, events: &mut self.events, input: &mut input };
                self.world.choose(action, &mut out)
            }
            Act::Warp { x, y } => {
                let player = &mut self.world.player;
                (player.x, player.y, player.vx, player.vy) = (*x, *y, 0.0, 0.0);
                true
            }
            Act::Deal { stake, seed } => {
                let mut state = *seed;
                let mut random = move || kit::js::mulberry32(&mut state);
                self.poker.as_mut().is_some_and(|table| table.deal(*stake, &mut random, &mut self.events))
            }
            Act::Hold(at) => self.poker.as_mut().is_some_and(|table| table.toggle(*at)),
            Act::Draw => self.poker.as_mut().is_some_and(|table| table.draw(&mut self.save, &mut self.events)),
            Act::Again => self.poker.as_mut().is_some_and(Table::again),
            Act::Leave => self.poker.take().is_some(),
        };
        if !done {
            self.events = events;
        }
        done
    }

    /// The state after `act`, or None when it is refused.
    pub fn after(&self, act: &Act) -> Option<Self> {
        let mut next = self.clone();
        next.apply(act).then_some(next)
    }
}
