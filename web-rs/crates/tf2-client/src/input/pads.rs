//! Controllers with the standard layout: the left stick walks, the right one looks. They are read once a frame.

use source_formats::math::js::hypot;

use super::{Action, Input, Source, Vec2};
use crate::Game;
use crate::settings::Gamepad;

/// What the browser says of one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pad {
    pub connected: bool,
    /// Its `mapping` is `standard`.
    pub standard: bool,
    pub axes: Vec<f64>,
    /// Whether each button is pressed, and how far.
    pub buttons: Vec<(bool, f64)>,
}

// The standard layout's numbers.
pub const PAD_A: usize = 0;
pub const PAD_B: usize = 1;
pub const PAD_X: usize = 2;
pub const PAD_Y: usize = 3;
pub const PAD_LB: usize = 4;
pub const PAD_RB: usize = 5;
pub const PAD_LT: usize = 6;
pub const PAD_RT: usize = 7;
pub const PAD_SELECT: usize = 8;
pub const PAD_START: usize = 9;
pub const PAD_L3: usize = 10;
pub const PAD_R3: usize = 11;
pub const PAD_UP: usize = 12;
pub const PAD_DOWN: usize = 13;
pub const PAD_LEFT: usize = 14;
pub const PAD_RIGHT: usize = 15;

const TRIGGER: f64 = 0.35;

/// Nothing within the dead zone, and from its edge on as `curve` has it. It counts from the middle all round, so that
/// a slanted push does not snap to an axis.
pub fn stick(x: f64, y: f64, deadzone: f64, curve: f64) -> Vec2 {
    let far = hypot(&[x, y]);
    if far <= deadzone || far == 0.0 {
        return Vec2::default();
    }
    let far_enough = ((far - deadzone) / (1.0 - deadzone).max(1e-6)).min(1.0).powf(curve);
    Vec2 { x: x / far * far_enough, y: y / far * far_enough }
}

/// What a button does in a game.
fn does(game: Game, button: usize) -> Option<Action> {
    let always = match button {
        PAD_RT => Some(Action::Attack),
        PAD_LT => Some(Action::Attack2),
        PAD_A => Some(Action::Jump),
        PAD_B => Some(Action::Duck),
        PAD_X => Some(Action::Reload),
        PAD_START => Some(Action::Menu),
        _ => None,
    };
    always.or(match (game, button) {
        (Game::Tf2 | Game::Hl2, PAD_LB) => Some(Action::InvPrev),
        (Game::Tf2 | Game::Hl2, PAD_RB) => Some(Action::InvNext),
        (Game::Tf2, PAD_SELECT) => Some(Action::ShowScores),
        (Game::Tf2, PAD_L3) => Some(Action::Attack3),
        (Game::Tf2, PAD_Y) => Some(Action::Medic),
        (Game::Tf2, PAD_R3) => Some(Action::Taunt),
        (Game::Tf2, PAD_UP) => Some(Action::VoiceMenu1),
        (Game::Tf2, PAD_RIGHT) => Some(Action::VoiceMenu2),
        (Game::Tf2, PAD_DOWN) => Some(Action::VoiceMenu3),
        (Game::Tf2, PAD_LEFT) => Some(Action::LastInv),
        (_, PAD_Y) => Some(Action::Use),
        (Game::Hl2, PAD_L3) => Some(Action::Speed),
        (Game::Hl2, PAD_R3) => Some(Action::Zoom),
        (Game::Hl2, PAD_UP) => Some(Action::Flashlight),
        (Game::Hl2, PAD_LEFT) => Some(Action::InvPrev),
        (Game::Hl2, PAD_RIGHT) => Some(Action::InvNext),
        (Game::Hl2, PAD_DOWN) => Some(Action::LastInv),
        // One gun: the bumpers fire as well.
        (_, PAD_RB) => Some(Action::Attack),
        (_, PAD_LB) => Some(Action::Attack2),
        _ => None,
    })
}

/// And while a menu is open.
fn in_menu(button: usize) -> Option<Action> {
    match button {
        PAD_UP => Some(Action::MenuUp),
        PAD_DOWN => Some(Action::MenuDown),
        PAD_LEFT => Some(Action::MenuLeft),
        PAD_RIGHT => Some(Action::MenuRight),
        PAD_A => Some(Action::MenuAccept),
        PAD_B => Some(Action::MenuBack),
        _ => None,
    }
}

/// The controller in use, and what was pressed on it the last time.
#[derive(Clone, Debug, Default)]
pub struct Pads {
    before: Vec<bool>,
    index: Option<usize>,
}

impl Pads {
    /// The one that is used: the last one as long as it is there, or else the first of the standard layout.
    pub fn current<'a>(&mut self, pads: &'a [Option<Pad>]) -> Option<&'a Pad> {
        let there = |at: usize| pads.get(at)?.as_ref().filter(|pad| pad.connected);
        if !self.index.is_some_and(|at| there(at).is_some()) {
            self.index = (0..pads.len()).find(|at| there(*at).is_some_and(|pad| pad.standard));
        }
        there(self.index?)
    }

    /// Once for each frame, which took `dt` seconds.
    pub fn poll(&mut self, input: &mut Input, pads: &[Option<Pad>], dt: f64, game: Game, settings: &Gamepad) {
        match self.current(pads) {
            Some(pad) => self.apply(input, pad, dt, game, settings),
            None if !self.before.is_empty() => {
                input.release(Source::Pad);
                self.before.clear();
            }
            None => {}
        }
    }

    pub fn apply(&mut self, input: &mut Input, pad: &Pad, dt: f64, game: Game, settings: &Gamepad) {
        // Whether a menu is open is that of the frame: what a button does may open one.
        let menu = input.menu_open;
        if self.before.len() < pad.buttons.len() {
            self.before.resize(pad.buttons.len(), false);
        }
        for (at, (pressed, value)) in pad.buttons.iter().enumerate() {
            let down = *pressed || matches!(at, PAD_LT | PAD_RT) && *value > TRIGGER;
            let was = std::mem::replace(&mut self.before[at], down);
            let through = in_menu(at).filter(|_| menu);
            let action = does(game, at);
            if let Some(action) = action.filter(|action| action.is_held()) {
                input.hold(Source::Pad, action, down && through.is_none() && !input.suspended);
            }
            if down
                && !was
                && let Some(action) = through.or(action.filter(|action| !action.is_held()))
            {
                input.push(action, true);
            }
        }
        if input.suspended {
            input.analog[Source::Pad as usize] = Vec2::default();
            return;
        }
        let axis = |at: usize| pad.axes.get(at).copied().unwrap_or(0.0);
        let walk = stick(axis(0), axis(1), settings.deadzone, 1.0);
        // Down is more on a stick.
        input.analog[Source::Pad as usize] = Vec2 { x: walk.x, y: -walk.y };
        let look = stick(axis(2), axis(3), settings.deadzone, settings.curve);
        let up = if settings.invert_y { -1.0 } else { 1.0 };
        input.look_yaw += -look.x * settings.look_speed * dt;
        input.look_pitch += look.y * settings.look_speed * 0.75 * dt * up;
    }
}
