//! The alley: `BowlOverlay.tsx`'s state (frame, rack, dials, swipe, swing) over `BowlLane.tsx`'s roll, settle and
//! camera. No page in it: a test rolls frames here.

use kit::Hands;
use serde::{Deserialize, Serialize};

use super::geometry::{
    DECK_DEPTH, GUTTER_DROP, LANE_LENGTH, LANE_WIDTH, PIN_HEIGHT, PINS, clamp, hook_force, pin_spots, pin_standing,
    release,
};
use super::sensor;
use super::sim::{Body, STEP, World};
use super::swing::{Sample, Swing};
use super::vec::{Q, V};

const MIN_ROLL_SECONDS: f64 = 1.4;
const MAX_ROLL_SECONDS: f64 = 9.0;
const REST_SPEED: f64 = 0.28;
const DECK_HOLD_SECONDS: f64 = 2.6;

/// How far up the view a swipe must travel to count as a roll, as the power it gives.
const SWIPE_MIN: f64 = 0.14;
const SWIPE_POWER_SPAN: f64 = 0.5;
const SWIPE_AIM_SPAN: f64 = 0.34;
/// Pixels a second sideways at release that read as a full hook.
const SWIPE_SPIN_SPAN: f64 = 900.0;
/// `VELOCITY_WINDOW_MS` of `lib/fluid.ts`.
const VELOCITY_WINDOW: f64 = 100.0;

/// What is pressed, dragged and typed in the alley.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Msg {
    /// The Roll button.
    Roll,
    /// A finger or the mouse goes down on the view: a swipe may begin.
    Down,
    /// The three sliders, with what they hold.
    Aim(String),
    Power(String),
    Spin(String),
    /// A slider was let go: the tick.
    Tick,
    /// "Swing to bowl", on and off.
    Arm,
    /// "Take the hour".
    Bank,
    Leave,
}

/// What the screens do about what happened in the alley.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A cue of `templeAudio`: `strike`, `ascend`, `purchase`, `refuse`, `blessing`, `tick`.
    Sound(&'static str),
    /// `templeAudio.buzz`: milliseconds on, off, on…
    Buzz(&'static [u32]),
    /// The frame is over: `finishFrame(down, firstBall)`, which also closes the lane.
    Bank {
        down: u32,
        first_ball: u32,
    },
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Aim,
    Rolling,
    Between,
    Done,
}

#[derive(Clone, Copy, Debug)]
struct Swipe {
    /// Where it began, once the first frame has seen the pointer.
    from: Option<(f64, f64)>,
    /// The settings before it, for a tap or a swipe given up.
    had: (f64, f64, f64),
}

pub struct Lane {
    pub phase: Phase,
    /// −1…1, 0…1, −1…1.
    pub aim: f64,
    pub power: f64,
    pub spin: f64,
    /// Which pins are up, by spot.
    pub standing: [bool; PINS],
    pub ball: u32,
    pub first_ball: u32,
    /// The device has an accelerometer to swing.
    pub swingable: bool,
    pub swing_armed: bool,
    /// The Motion setting is still: the camera stays at the approach. The screens keep it current.
    pub still: bool,
    pub(crate) radius: f64,
    /// The ball, then the ten pins.
    pub(crate) world: World,
    pub(crate) camera: V,
    pub(crate) look: V,
    target: V,
    /// The canvas as it was last drawn, in CSS pixels: a swipe is measured against it.
    pub(crate) view: (f64, f64),
    elapsed: f64,
    deck_hold: f64,
    owed: f64,
    last: Option<f64>,
    swipe: Option<Swipe>,
    trail: Vec<(f64, f64)>,
    swinging: Swing,
    swing_spent: bool,
}

impl Lane {
    /// A fresh frame with a ball of `radius` (`bowlBallRadius(globes)`).
    pub fn new(radius: f64, swingable: bool, still: bool) -> Self {
        let mut bodies = vec![Some(Body::ball(radius, V(0.0, radius + 0.02, 0.0)))];
        bodies
            .extend(pin_spots().iter().map(|[x, z]| Some(Body::pin(V(*x, PIN_HEIGHT / 2.0 + 0.001, LANE_LENGTH + z)))));
        let camera = V(0.0, 1.32, -3.6);
        Lane {
            phase: Phase::Aim,
            aim: 0.0,
            power: 0.62,
            spin: 0.0,
            standing: [true; PINS],
            ball: 1,
            first_ball: 0,
            swingable,
            swing_armed: false,
            still,
            radius,
            world: World { bodies },
            camera,
            look: V(0.0, 0.4, LANE_LENGTH),
            target: camera,
            view: (1.0, 1.0),
            elapsed: 0.0,
            deck_hold: 0.0,
            owed: 0.0,
            last: None,
            swipe: None,
            trail: Vec::new(),
            swinging: Swing::default(),
            swing_spent: false,
        }
    }

    /// Pins down this frame, over both balls.
    pub fn down(&self) -> u32 {
        self.standing.iter().filter(|up| !**up).count() as u32
    }

    fn can_throw(&self) -> bool {
        matches!(self.phase, Phase::Aim | Phase::Between)
    }

    /// Escape leaves, but never mid-roll.
    pub fn key(&self, key: &kit::Key) -> Option<Msg> {
        (key.key == "Escape" && self.phase != Phase::Rolling).then_some(Msg::Leave)
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Event> {
        let number = |text: &str, was: f64| text.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(was);
        match msg {
            Msg::Roll => return self.roll(),
            Msg::Down if self.can_throw() && self.swipe.is_none() => {
                self.swipe = Some(Swipe { from: None, had: (self.aim, self.power, self.spin) });
                self.trail.clear();
                self.power = 0.0;
            }
            Msg::Aim(v) if self.can_throw() => self.aim = clamp(number(&v, self.aim), -1.0, 1.0),
            Msg::Power(v) if self.can_throw() => self.power = clamp(number(&v, self.power), 0.0, 1.0),
            Msg::Spin(v) if self.can_throw() => self.spin = clamp(number(&v, self.spin), -1.0, 1.0),
            Msg::Tick => return vec![Event::Sound("tick")],
            Msg::Arm if self.can_throw() => {
                self.swing_armed = !self.swing_armed;
                self.swinging.reset();
                self.swing_spent = false;
                // From the press itself, or Safari does not ask.
                if self.swing_armed {
                    sensor::listen();
                }
                return vec![Event::Sound("tick")];
            }
            Msg::Bank if self.phase == Phase::Done => {
                return vec![Event::Sound("tick"), Event::Bank { down: self.down(), first_ball: self.first_ball }];
            }
            Msg::Leave if self.phase != Phase::Rolling => return vec![Event::Sound("tick"), Event::Leave],
            _ => {}
        }
        Vec::new()
    }

    /// The ball leaves the hand.
    pub fn roll(&mut self) -> Vec<Event> {
        if !self.can_throw() || self.power < 0.05 {
            return Vec::new();
        }
        let shot = release(self.aim, self.power, self.spin, self.radius);
        let [px, py, pz] = shot.position;
        let [vx, vy, vz] = shot.velocity;
        let [wx, wy, wz] = shot.angular;
        if let Some(Some(ball)) = self.world.bodies.first_mut() {
            ball.at = V(px, py, pz);
            ball.turn = Q::default();
            ball.velocity = V(vx, vy, vz);
            ball.spin = V(wx, wy, wz);
            ball.force = V::default();
        }
        for body in self.world.bodies.iter_mut().flatten() {
            body.wake();
        }
        self.phase = Phase::Rolling;
        self.swipe = None;
        self.elapsed = 0.0;
        self.deck_hold = 0.0;
        vec![Event::Sound("strike"), Event::Buzz(&[14])]
    }

    /// Whether anything moves or is waited for.
    pub fn moving(&self) -> bool {
        self.phase == Phase::Rolling
            || self.swipe.is_some()
            || (self.swing_armed && self.can_throw())
            || self.deck_hold > 0.0
            || (self.camera - self.target).len() > 0.002
            || !self.world.at_rest()
    }

    /// Before a frame: `now` in milliseconds (`Cx::now`) and the hands, for the swipe.
    pub fn frame(&mut self, now: f64, hands: &Hands) -> Vec<Event> {
        let mut events = self.swiped(now, hands);
        events.append(&mut self.swung(&sensor::take()));
        let dt = self.last.map_or(STEP, |last| ((now - last) / 1000.0).clamp(0.0, 0.5));
        events.append(&mut self.step(dt));
        self.last = self.moving().then_some(now);
        events
    }

    /// What the accelerometer said, while a swing is armed and there is a ball to throw.
    pub fn swung(&mut self, samples: &[Sample]) -> Vec<Event> {
        let mut events = Vec::new();
        if self.swing_armed && self.can_throw() {
            for sample in samples {
                if self.swing_spent {
                    break;
                }
                let Some(thrown) = self.swinging.feed(sample) else { continue };
                self.swing_spent = true;
                self.power = thrown.power;
                self.spin = thrown.spin;
                events.push(Event::Buzz(&[12, 24, 40]));
                events.append(&mut self.roll());
            }
        }
        events
    }

    fn swiped(&mut self, now: f64, hands: &Hands) -> Vec<Event> {
        let Some(mut swipe) = self.swipe else { return Vec::new() };
        if let Some((x, y)) = hands.at.filter(|_| hands.down) {
            let (x0, y0) = *swipe.from.get_or_insert((x, y));
            self.swipe = Some(swipe);
            self.trail.push((x, now));
            while self.trail.len() > 2 && self.trail[0].1 < now - VELOCITY_WINDOW {
                self.trail.remove(0);
            }
            self.aim = clamp((x - x0) / (self.view.0 * SWIPE_AIM_SPAN), -1.0, 1.0);
            self.power = clamp((y0 - y) / (self.view.1 * SWIPE_POWER_SPAN), 0.0, 1.0);
            return Vec::new();
        }
        // Let go. The hook is how the hand was moving as it did.
        self.swipe = None;
        let speed = match (self.trail.first(), self.trail.last()) {
            (Some(first), Some(last)) if last.1 > first.1 => (last.0 - first.0) / (last.1 - first.1) * 1000.0,
            _ => 0.0,
        };
        if self.power >= SWIPE_MIN {
            self.spin = clamp(speed / SWIPE_SPIN_SPAN, -1.0, 1.0);
            return self.roll();
        }
        (self.aim, self.power, self.spin) = swipe.had;
        Vec::new()
    }

    /// `dt` seconds pass: fixed steps of physics, then the camera.
    pub fn step(&mut self, dt: f64) -> Vec<Event> {
        let mut events = Vec::new();
        self.owed += dt;
        while self.owed >= STEP - 1e-9 {
            self.owed -= STEP;
            events.append(&mut self.tick());
        }
        self.owed = self.owed.max(0.0);
        self.aim_camera(dt);
        events
    }

    fn ball_body(&self) -> Option<&Body> {
        self.world.bodies.first()?.as_ref()
    }

    /// One step: the hook, the solver and the settle.
    fn tick(&mut self) -> Vec<Event> {
        let rolling = self.phase == Phase::Rolling;
        if rolling && let Some(Some(ball)) = self.world.bodies.first_mut() {
            let on_lane = ball.at.0.abs() < LANE_WIDTH / 2.0 && ball.at.1 > -0.02 && ball.at.2 < LANE_LENGTH + 0.4;
            ball.force = V(hook_force(ball.spin.1, on_lane), 0.0, 0.0);
        }
        if !self.world.at_rest() {
            self.world.step();
        }
        if !rolling {
            self.deck_hold = (self.deck_hold - STEP).max(0.0);
            return Vec::new();
        }
        self.elapsed += STEP;
        if self.elapsed < MIN_ROLL_SECONDS {
            return Vec::new();
        }
        let done = self.ball_body().is_none_or(|ball| {
            ball.at.2 > LANE_LENGTH + DECK_DEPTH * 0.6 || ball.at.1 < -GUTTER_DROP || ball.velocity.len() < REST_SPEED
        });
        let quiet = self.world.bodies.iter().skip(1).flatten().all(|pin| pin.velocity.len() <= REST_SPEED);
        if (done && quiet) || self.elapsed > MAX_ROLL_SECONDS { self.settle() } else { Vec::new() }
    }

    fn settle(&mut self) -> Vec<Event> {
        self.deck_hold = DECK_HOLD_SECONDS;
        for (i, up) in self.standing.iter_mut().enumerate() {
            let pin = &mut self.world.bodies[i + 1];
            *up = *up && pin.as_ref().is_some_and(|pin| pin_standing(pin.turn.array(), pin.at.array()));
            // A pin that is down leaves the lane.
            if !*up {
                *pin = None;
            }
        }
        if let Some(Some(ball)) = self.world.bodies.first_mut() {
            ball.force = V::default();
        }
        self.counted()
    }

    /// `onSettled`, once `standing` says what is left.
    fn counted(&mut self) -> Vec<Event> {
        let knocked = self.down();
        let all = knocked as usize >= PINS;
        let plain = if knocked > 0 { "purchase" } else { "refuse" };
        self.swing_spent = false;
        self.swinging.reset();
        if self.ball == 1 {
            self.first_ball = knocked;
            if all {
                self.phase = Phase::Done;
                return vec![Event::Sound("ascend"), Event::Buzz(&[16, 40, 16, 40, 24])];
            }
            self.ball = 2;
            self.phase = Phase::Between;
            return vec![Event::Sound(plain)];
        }
        self.phase = Phase::Done;
        vec![Event::Sound(if all { "blessing" } else { plain })]
    }

    /// The camera rides behind the ball, hands over to the deck as it arrives, and otherwise stands on the line aimed.
    fn aim_camera(&mut self, dt: f64) {
        let ball = self.ball_body().map(|ball| ball.at).unwrap_or_default();
        let rolling = self.phase == Phase::Rolling;
        let (target, look) = if self.still {
            (V(0.0, 1.9, -3.4), V(0.0, 0.3, LANE_LENGTH * 0.5))
        } else if rolling && ball.2 < LANE_LENGTH - 4.5 {
            (V(ball.0 * 0.4, 0.95, ball.2 - 3.2), V(ball.0 * 0.4, 0.3, ball.2 + 6.0))
        } else if rolling || self.deck_hold > 0.0 {
            (V(0.0, 0.92, LANE_LENGTH - 3.1), V(0.0, 0.24, LANE_LENGTH + 0.5))
        } else {
            let x = clamp(self.aim, -1.0, 1.0) * (LANE_WIDTH / 2.0) * 0.8;
            (V(x, 1.32, -3.6), V(0.0, 0.1, LANE_LENGTH * 0.46))
        };
        (self.target, self.look) = (target, look);
        let k = 1.0 - (-3.6 * dt).exp();
        self.camera += (target - self.camera) * k;
    }
}
