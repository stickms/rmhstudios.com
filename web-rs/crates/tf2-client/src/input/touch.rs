//! The sums behind the controls on a touch screen: a stick under the left thumb that stands where the finger came
//! down, and a view that is drawn along by the other. Who shows them has the fingers.

use source_formats::math::js::hypot;

use super::Vec2;

/// How far the stick goes, in CSS pixels, when the controls are at scale 1.
pub const STICK_RADIUS: f64 = 56.0;
/// The part of that in which nothing happens.
pub const STICK_DEADZONE: f64 = 0.12;

/// A finger at `to` on a stick that stands at `from`: to the right, and forward, which is up the screen.
pub fn stick_vector(from: Vec2, to: Vec2, radius: f64) -> Vec2 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let far = hypot(&[dx, dy]);
    if far == 0.0 || radius <= 0.0 {
        return Vec2::default();
    }
    let share = (far / radius).min(1.0);
    if share <= STICK_DEADZONE {
        return Vec2::default();
    }
    let share = (share - STICK_DEADZONE) / (1.0 - STICK_DEADZONE);
    Vec2 { x: dx / far * share, y: -dy / far * share }
}

/// Where the stick's knob is drawn, from its middle.
pub fn knob(from: Vec2, to: Vec2, radius: f64) -> Vec2 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let far = hypot(&[dx, dy]);
    if far <= radius || far == 0.0 {
        return Vec2 { x: dx, y: dy };
    }
    Vec2 { x: dx / far * radius, y: dy / far * radius }
}

/// Where a stick stands for a finger that came down at `at`: there, but all of it inside the part of the screen from
/// `start` to `end`.
pub fn stick_origin(at: Vec2, start: Vec2, end: Vec2, radius: f64) -> Vec2 {
    let axis = |at: f64, start: f64, end: f64| {
        if end - start < 2.0 * radius { (start + end) / 2.0 } else { at.clamp(start + radius, end - radius) }
    };
    Vec2 { x: axis(at.x, start.x, end.x), y: axis(at.y, start.y, end.y) }
}

/// Yaw and pitch for a finger that was drawn so far.
pub fn drag_look(dx: f64, dy: f64, degrees: f64, invert_y: bool) -> (f64, f64) {
    (-dx * degrees, dy * degrees * if invert_y { -1.0 } else { 1.0 })
}

/// What the browser says of the pointers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointers {
    /// `(pointer: coarse)`.
    pub coarse: bool,
    /// `(any-pointer: fine)`.
    pub any_fine: bool,
    /// `(hover: none)`.
    pub no_hover: bool,
    /// `navigator.maxTouchPoints`.
    pub most: u32,
}

impl Pointers {
    /// A phone or a tablet with no mouse.
    pub fn touch_first(self) -> bool {
        self.most > 0 && self.coarse && !self.any_fine && self.no_hover
    }
}
