//! The docked globe's two gestures on a touch screen (`lib/globe/dock-gesture.ts`). A press that sets off upward pulls
//! the ball to the middle of the screen; one that sets off sideways turns it and on release steps to the next section;
//! anything else turns it. Decided once, at the first 10px of travel, by the larger axis.

use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Turn,
    Pending,
    Pull,
    Swipe,
}

const DECIDE_PX: f64 = 10.0;
const AXIS_MARGIN: f64 = 1.2;

/// What a press `dx`, `dy` from where it started is (y grows downward).
pub fn classify(dx: f64, dy: f64) -> Kind {
    let (ax, ay) = (dx.abs(), dy.abs());
    if ax.max(ay) < DECIDE_PX {
        Kind::Pending
    } else if dy < 0.0 && ay > ax * AXIS_MARGIN {
        Kind::Pull
    } else if ax > ay * AXIS_MARGIN {
        Kind::Swipe
    } else {
        Kind::Turn
    }
}

/// Where a release is heading: its offset plus what its velocity (px per ms) would still carry it.
pub fn project(offset: f64, velocity: f64, rate: f64) -> f64 {
    offset + velocity * rate / (1.0 - rate)
}

/// A pull lets go: open when heading past a third of the way, or flung up hard from anywhere.
pub fn pull_opens(dy: f64, vy: f64, travel: f64) -> bool {
    if vy < -0.6 {
        true
    } else if vy > 0.4 {
        false
    } else {
        -project(dy, vy, 0.99) > travel / 3.0
    }
}

/// A swipe lets go: -1 the previous section, 1 the next, 0 stay. Right-to-left flips the axis.
pub fn swipe_step(dx: f64, vx: f64, rtl: bool) -> i8 {
    let heading = project(dx, vx, 0.99);
    if heading.abs() < 72.0 && vx.abs() < 0.5 {
        return 0;
    }
    // A finger moving left brings in what is to the right: the next section.
    if (heading < 0.0) != rtl { 1 } else { -1 }
}

/// The ball's offset for a pull of `dy` toward a target `travel` px above: 1:1 up to the target, then rubber-banded
/// past it, and rubber-banded downward below the dock.
pub fn pull_offset(dy: f64, travel: f64) -> f64 {
    let band = |x: f64, d: f64| (1.0 - 1.0 / (x * 0.55 / d + 1.0)) * d;
    if dy > 0.0 {
        band(dy, 120.0)
    } else if -dy <= travel {
        dy
    } else {
        -(travel + band(-dy - travel, 160.0))
    }
}

/// A press's last 80ms, for its velocity at release: px per ms.
#[derive(Default)]
pub struct Tracker {
    samples: VecDeque<(f64, f64, f64)>,
}

impl Tracker {
    pub fn reset(&mut self, x: f64, y: f64, t: f64) {
        self.samples.clear();
        self.samples.push_back((x, y, t));
    }

    pub fn add(&mut self, x: f64, y: f64, t: f64) {
        self.samples.push_back((x, y, t));
        while self.samples.len() > 2 && t - self.samples[0].2 > 80.0 {
            self.samples.pop_front();
        }
    }

    /// Zero when the finger has rested.
    pub fn velocity(&self, now: f64) -> (f64, f64) {
        match (self.samples.front(), self.samples.back()) {
            (Some(&(x0, y0, t0)), Some(&(x1, y1, t1))) if self.samples.len() > 1 && now - t1 <= 80.0 => {
                let dt = (t1 - t0).max(1.0);
                ((x1 - x0) / dt, (y1 - y0) / dt)
            }
            _ => (0.0, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_read_once_it_has_travelled() {
        assert!(classify(4.0, -6.0) == Kind::Pending);
        assert!(classify(2.0, -14.0) == Kind::Pull);
        assert!(classify(14.0, 3.0) == Kind::Swipe);
        assert!(classify(2.0, 14.0) == Kind::Turn && classify(12.0, -12.0) == Kind::Turn);
    }

    #[test]
    fn a_pull_opens_by_where_it_is_heading() {
        assert!(pull_opens(-20.0, -1.0, 300.0));
        assert!(!pull_opens(-280.0, 0.5, 300.0));
        assert!(pull_opens(-150.0, 0.0, 300.0) && !pull_opens(-60.0, 0.0, 300.0));
    }

    #[test]
    fn a_swipe_steps_and_flips_in_right_to_left() {
        assert_eq!(swipe_step(-90.0, 0.0, false), 1);
        assert_eq!(swipe_step(-90.0, 0.0, true), -1);
        assert_eq!(swipe_step(90.0, 0.0, false), -1);
        assert_eq!(swipe_step(20.0, 0.0, false), 0);
    }

    #[test]
    fn a_pull_follows_the_finger_and_bands_past_the_ends() {
        assert_eq!(pull_offset(-100.0, 300.0), -100.0);
        assert!(pull_offset(-500.0, 300.0) > -460.0 && pull_offset(-500.0, 300.0) < -300.0);
        assert!(pull_offset(50.0, 300.0) > 0.0 && pull_offset(50.0, 300.0) < 50.0);
    }

    #[test]
    fn a_rested_finger_has_no_velocity() {
        let mut t = Tracker::default();
        t.reset(0.0, 0.0, 0.0);
        t.add(40.0, 0.0, 40.0);
        assert_eq!(t.velocity(50.0), (1.0, 0.0));
        assert_eq!(t.velocity(200.0), (0.0, 0.0));
    }
}
