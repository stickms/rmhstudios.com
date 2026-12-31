//! One state that every device writes into, and the command of a tick that is made from it ([`Input::command`], the
//! SDK's `CInput::CreateMove`). Each device keeps what it holds by itself: a finger lifted from the jump button does
//! not let go of the space bar.

mod actions;
mod keyboard;
mod pads;
mod touch;

pub use actions::*;
pub use keyboard::*;
pub use pads::*;
pub use touch::*;

use source_formats::math::{QAngle, clamp, vec3};
use source_sim::constants::*;
use source_sim::types::UserCmd;

use crate::settings::{CL_FORWARDSPEED, CL_SIDESPEED, PITCH_LIMIT, Settings, mouse_to_degrees};

// Of `in_buttons.h`, which `source_sim` does not name.
pub const IN_WALK: u32 = 1 << 18;
pub const IN_ZOOM: u32 = 1 << 19;

impl Action {
    /// What it sets in a command while it is held.
    pub fn button(self) -> u32 {
        match self {
            Self::Forward => IN_FORWARD,
            Self::Back => IN_BACK,
            Self::MoveLeft => IN_MOVELEFT,
            Self::MoveRight => IN_MOVERIGHT,
            Self::Jump => IN_JUMP,
            Self::Duck => IN_DUCK,
            Self::Attack => IN_ATTACK,
            Self::Attack2 => IN_ATTACK2,
            Self::Attack3 => IN_ATTACK3,
            Self::Reload => IN_RELOAD,
            Self::Use => IN_USE,
            Self::Speed => IN_SPEED,
            Self::Walk => IN_WALK,
            Self::Zoom => IN_ZOOM,
            Self::ShowScores => IN_SCORE,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Key,
    Pad,
    Touch,
}

/// To the right, and forward, each from -1 to 1. In the touch controls, a place in CSS pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Prev,
    Last,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    /// A bit for each held action, by source.
    held: [u64; 3],
    pub analog: [Vec2; 3],
    /// Counts of the mouse since the last command, and those before.
    pub mouse: Vec2,
    before: Vec2,
    /// Degrees that a stick or a finger turned the view by since then.
    pub look_yaw: f64,
    pub look_pitch: f64,
    /// [`zoom_scale`](crate::settings::zoom_scale) of the moment, for all that turns the view.
    pub look_scale: f64,
    /// The slot that is asked for, from 1. 0 is none.
    pub weapon: i32,
    pub step: Option<Step>,
    /// It was asked for by a pad or a finger, which take a weapon at once whatever `hud_fastswitch` says.
    pub quick: bool,
    impulses: Vec<Action>,
    /// A menu of the HUD is open, and the numbers choose in it.
    pub menu_open: bool,
    /// That menu is a PDA's, which the wheel and the last weapon's key still put away.
    pub pda_open: bool,
    /// Something is being typed, or the game's menu is open: the game hears no keys.
    pub suspended: bool,
    /// A panel of the HUD is used with the pointer, which a press then does not take away again.
    pub cursor: bool,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            held: [0; 3],
            analog: [Vec2::default(); 3],
            mouse: Vec2::default(),
            before: Vec2::default(),
            look_yaw: 0.0,
            look_pitch: 0.0,
            look_scale: 1.0,
            weapon: 0,
            step: None,
            quick: false,
            impulses: Vec::new(),
            menu_open: false,
            pda_open: false,
            suspended: false,
            cursor: false,
        }
    }
}

/// The slots a player has a weapon in, in order, and those of the weapon in hand and the one before it. 0 is none.
#[derive(Clone, Copy, Debug, Default)]
pub struct Weapons<'a> {
    pub slots: &'a [i32],
    pub active: i32,
    pub last: i32,
}

/// Nobody asks for so much between two frames.
const MOST_IMPULSES: usize = 64;

/// Into (-180, 180].
pub fn normalize_yaw(yaw: f64) -> f64 {
    let y = yaw % 360.0;
    if y > 180.0 {
        y - 360.0
    } else if y <= -180.0 {
        y + 360.0
    } else {
        y
    }
}

impl Input {
    pub fn hold(&mut self, source: Source, action: Action, down: bool) {
        let bit = 1 << action as u64;
        let held = &mut self.held[source as usize];
        if down { *held |= bit } else { *held &= !bit }
    }
    pub fn holds(&self, source: Source, action: Action) -> bool {
        self.held[source as usize] & 1 << action as u64 != 0
    }
    /// All that a device holds: the page lost the keyboard, or a touch was taken away.
    pub fn release(&mut self, source: Source) {
        self.held[source as usize] = 0;
        self.analog[source as usize] = Vec2::default();
    }
    pub fn release_all(&mut self) {
        for source in [Source::Key, Source::Pad, Source::Touch] {
            self.release(source);
        }
    }

    /// Something is asked for once. In a menu a weapon's number is a choice (`menuselect`).
    pub fn push(&mut self, action: Action, quick: bool) {
        let slot = action.slot();
        let step = match action {
            Action::InvNext => Some(Step::Next),
            Action::InvPrev => Some(Step::Prev),
            Action::LastInv => Some(Step::Last),
            _ => None,
        };
        if slot > 0 || step.is_some() {
            self.quick = quick;
        }
        if !self.menu_open || self.pda_open && slot == 0 {
            if slot > 0 {
                self.weapon = slot;
            } else if step.is_some() {
                self.step = step;
            }
        }
        if self.impulses.len() == MOST_IMPULSES {
            self.impulses.remove(0);
        }
        self.impulses.push(action);
    }
    /// What the HUD has not heard of yet: it asks once a frame.
    pub fn impulses(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.impulses)
    }

    pub fn buttons(&self) -> u32 {
        let held = self.held.iter().fold(0, |all, one| all | one);
        Action::ALL.iter().filter(|action| held & 1 << **action as u64 != 0).fold(0, |all, one| all | one.button())
    }
    /// Two keys against each other are none.
    fn keys(&self) -> Vec2 {
        let on = |action| f64::from(u8::from(self.holds(Source::Key, action)));
        Vec2 { x: on(Action::MoveRight) - on(Action::MoveLeft), y: on(Action::Forward) - on(Action::Back) }
    }

    /// Turns the view by what was turned since the last command. `frame` is false for a command's own call: the mouse's
    /// filter has one sample for each frame.
    pub fn look(&mut self, view: &mut QAngle, settings: &Settings, frame: bool) {
        let mut mouse = self.mouse;
        if frame {
            if settings.mouse_filter {
                mouse = Vec2 { x: (mouse.x + self.before.x) * 0.5, y: (mouse.y + self.before.y) * 0.5 };
            }
            self.before = self.mouse;
        }
        let scale = if self.look_scale > 0.0 { self.look_scale } else { 1.0 };
        let (yaw, pitch) = mouse_to_degrees(mouse.x, mouse.y, settings, settings.sensitivity * scale);
        view.y = normalize_yaw(view.y + yaw + self.look_yaw * scale);
        view.x = clamp(view.x + pitch + self.look_pitch * scale, -PITCH_LIMIT, PITCH_LIMIT);
        view.z = 0.0;
    }

    /// The command of this tick, with none of its numbers: who sends it has those. What was turned and asked for is
    /// used up by it.
    pub fn command(&mut self, view: &mut QAngle, settings: &Settings, weapons: Option<Weapons>) -> UserCmd {
        self.look(view, settings, false);
        let (mut buttons, mut x, mut y) = (0, 0.0, 0.0);
        if !self.suspended {
            buttons = self.buttons();
            let (keys, [_, pad, touch]) = (self.keys(), self.analog);
            x = clamp(keys.x + pad.x + touch.x, -1.0, 1.0);
            y = clamp(keys.y + pad.y + touch.y, -1.0, 1.0);
            // A stick more than half over presses the key as well (`CInput::JoyStickMove`).
            for (over, button) in
                [(y > 0.5, IN_FORWARD), (y < -0.5, IN_BACK), (x > 0.5, IN_MOVERIGHT), (x < -0.5, IN_MOVELEFT)]
            {
                buttons |= if over { button } else { 0 };
            }
        }
        let command = UserCmd {
            view_angles: vec3(view.x, view.y, 0.0),
            forward_move: y * CL_FORWARDSPEED,
            side_move: x * CL_SIDESPEED,
            buttons,
            weapon_select: self.selected(weapons),
            ..UserCmd::default()
        };
        self.mouse = Vec2::default();
        (self.look_yaw, self.look_pitch) = (0.0, 0.0);
        (self.weapon, self.step) = (0, None);
        command
    }

    /// The slot that is asked for, if there is a weapon in it that is not in hand (`CBaseHudWeaponSelection`).
    pub fn selected(&self, weapons: Option<Weapons>) -> i32 {
        if self.weapon > 0 {
            return if weapons.is_none_or(|had| had.slots.contains(&self.weapon)) { self.weapon } else { 0 };
        }
        let (Some(step), Some(Weapons { slots, active, last })) = (self.step, weapons) else { return 0 };
        let at = slots.iter().position(|slot| *slot == active);
        let count = slots.len();
        let to = match step {
            _ if count == 0 => 0,
            Step::Last => {
                if slots.contains(&last) {
                    last
                } else {
                    0
                }
            }
            Step::Next => slots[at.map_or(0, |at| (at + 1) % count)],
            // From nowhere it is the one before the last, as the engine's sums have it.
            Step::Prev => slots[at.map_or((2 * count - 2) % count, |at| (at + count - 1) % count)],
        };
        if to == active { 0 } else { to }
    }
}
