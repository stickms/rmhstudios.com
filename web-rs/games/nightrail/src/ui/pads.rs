//! What the fingers, the mouse and a gamepad hold, beside the kit's keys. The browser's listeners (`web.rs`) write it,
//! a frame reads it; a test writes it by hand. A thumb on drift and another on jump are two pointers, which the kit's
//! `data-down` cannot hold at once.

use crate::engine::tables::Direction;

/// How far a thumb travels on the trick pad before it is a flick, CSS pixels.
const FLICK: f64 = 22.0;
/// And a mouse that is dragged.
const DRAG: f64 = 48.0;

/// Which of the eight wedges a throw is in, counted from east. `dy` grows downward.
fn wedge(dx: f64, dy: f64, dead: f64) -> Option<usize> {
    if dx.hypot(dy) < dead {
        return None;
    }
    // Half goes up, as `Math.round`.
    let turns = dy.atan2(dx) / std::f64::consts::FRAC_PI_4;
    Some(((turns + 0.5).floor() as i32 & 7) as usize)
}

/// The direction of a drag or a stick: down the screen is clockwise from east.
pub fn direction(dx: f64, dy: f64, dead: f64) -> Option<Direction> {
    use Direction::*;
    let clockwise = [Right, DownRight, Down, DownLeft, Left, UpLeft, Up, UpRight];
    clockwise.get(wedge(dx, dy, dead)?).copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Left,
    Right,
    Drift,
    Jump,
    Boost,
}

impl Hold {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Drift => "drift",
            Self::Jump => "jump",
            Self::Boost => "boost",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        [Self::Left, Self::Right, Self::Drift, Self::Jump, Self::Boost].into_iter().find(|h| h.name() == name)
    }
}

#[derive(Default)]
pub struct Pads {
    held: Vec<(i32, Hold)>,
    /// A thumb on the trick pad: its pointer, where it began, and whether it has thrown.
    flick: Option<(i32, f64, f64, bool)>,
    /// A mouse that is down outside the controls, and where it was last thrown from.
    drag: Option<(i32, f64, f64)>,
    /// One throw, until a frame takes it.
    pub trick: Option<Direction>,
    /// The window lost the keyboard since the last frame.
    pub blurred: bool,
    /// The graphics were taken away, and have not come back.
    pub lost: bool,
}

impl Pads {
    pub fn holds(&self, hold: Hold) -> bool {
        self.held.iter().any(|(_, h)| *h == hold)
    }

    /// A pointer goes down on a control (`data-hold`), on the trick pad (`pad`) or elsewhere.
    pub fn down(&mut self, id: i32, on: Option<&str>, mouse: bool, x: f64, y: f64) {
        match on {
            Some("pad") => self.flick = Some((id, x, y, false)),
            Some(name) => {
                if let Some(hold) = Hold::named(name) {
                    self.held.push((id, hold));
                }
            }
            None => {}
        }
        if mouse {
            self.drag = Some((id, x, y));
        }
    }

    pub fn moved(&mut self, id: i32, x: f64, y: f64) {
        self.throw(id, x, y);
        if let Some((pointer, from_x, from_y)) = self.drag
            && pointer == id
            && let Some(thrown) = direction(x - from_x, y - from_y, DRAG)
        {
            self.trick = Some(thrown);
            // Anchored anew, so that one long drag can say a second trick.
            self.drag = Some((id, x, y));
        }
    }

    fn throw(&mut self, id: i32, x: f64, y: f64) {
        let Some((pointer, from_x, from_y, fired)) = &mut self.flick else { return };
        if *pointer != id || *fired {
            return;
        }
        // Anticlockwise from east, with up as up.
        use Direction::*;
        let around = [Right, UpRight, Up, UpLeft, Left, DownLeft, Down, DownRight];
        if let Some(thrown) = wedge(x - *from_x, *from_y - y, FLICK).and_then(|at| around.get(at)) {
            self.trick = Some(*thrown);
            *fired = true;
        }
    }

    pub fn up(&mut self, id: i32, x: f64, y: f64) {
        self.throw(id, x, y);
        self.cancel(id);
    }

    pub fn cancel(&mut self, id: i32) {
        self.held.retain(|(pointer, _)| *pointer != id);
        if self.flick.is_some_and(|flick| flick.0 == id) {
            self.flick = None;
        }
        if self.drag.is_some_and(|drag| drag.0 == id) {
            self.drag = None;
        }
    }

    /// Lets go of everything: a new run, another screen.
    pub fn clear(&mut self) {
        self.held.clear();
        self.flick = None;
        self.drag = None;
        self.trick = None;
    }
}

/// A gamepad as one frame reads it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gamepad {
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub drift: bool,
    pub boost: bool,
    /// The right stick.
    pub stick: Option<Direction>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbs_hold_at_once_and_a_flick_throws_once() {
        let mut pads = Pads::default();
        pads.down(1, Some("drift"), false, 0.0, 0.0);
        pads.down(2, Some("jump"), false, 0.0, 0.0);
        assert!(pads.holds(Hold::Drift) && pads.holds(Hold::Jump));
        pads.down(3, Some("pad"), false, 100.0, 100.0);
        pads.moved(3, 100.0, 70.0);
        assert_eq!(pads.trick.take(), Some(Direction::Up));
        pads.moved(3, 140.0, 70.0);
        assert_eq!(pads.trick, None);
        pads.up(1, 0.0, 0.0);
        assert!(!pads.holds(Hold::Drift) && pads.holds(Hold::Jump));
    }

    #[test]
    fn a_dragged_mouse_throws_in_eight_directions() {
        use Direction::*;
        let said = [
            (60.0, 0.0),
            (50.0, 50.0),
            (0.0, 60.0),
            (-50.0, 50.0),
            (-60.0, 0.0),
            (-50.0, -50.0),
            (0.0, -60.0),
            (50.0, -50.0),
        ]
        .map(|(x, y)| direction(x, y, DRAG).unwrap());
        assert_eq!(said, [Right, DownRight, Down, DownLeft, Left, UpLeft, Up, UpRight]);
        assert_eq!(direction(10.0, 10.0, DRAG), None);
    }
}
