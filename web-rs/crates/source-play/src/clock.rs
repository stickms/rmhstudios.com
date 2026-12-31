//! A frame's time and the whole ticks in it (`client/loop.ts`). The kit has the one `requestAnimationFrame`.

use source_sim::constants::TICK_INTERVAL;

/// A longer frame, in seconds, is a stall and is not simulated.
pub const MAX_FRAME_DT: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameInfo {
    /// Seconds since the frame before; 0 for the first, and for the first after a pause.
    pub dt: f64,
    /// As long as it really took, in milliseconds. 0 when that cannot be said.
    pub raw_ms: f64,
    pub now: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Clock {
    last: Option<f64>,
    /// `fps_max`. 0 is every frame of the screen.
    pub max_fps: f64,
}

impl Clock {
    /// None: it is too soon for the next one.
    pub fn frame(&mut self, now: f64) -> Option<FrameInfo> {
        let raw_ms = self.last.map_or(0.0, |last| now - last);
        // A millisecond is let pass, for no screen is that exact.
        if self.max_fps > 0.0 && self.last.is_some() && raw_ms < 1000.0 / self.max_fps - 1.0 {
            return None;
        }
        self.last = Some(now);
        Some(FrameInfo { dt: (raw_ms / 1000.0).clamp(0.0, MAX_FRAME_DT), raw_ms, now })
    }

    /// The page is hidden, or loads: the time until the next frame is not played.
    pub fn pause(&mut self) {
        self.last = None;
    }
}

/// `host_frame`'s accumulator.
#[derive(Clone, Debug)]
pub struct FixedStep {
    acc: f64,
    pub step: f64,
    pub max_steps: u32,
    /// Ticks that were owed and not run.
    pub dropped: u32,
}

impl Default for FixedStep {
    fn default() -> Self {
        Self::new(TICK_INTERVAL, 5)
    }
}

impl FixedStep {
    pub fn new(step: f64, max_steps: u32) -> Self {
        Self { acc: 0.0, step, max_steps, dropped: 0 }
    }

    /// How many ticks to run now that `dt` seconds have passed.
    pub fn advance(&mut self, dt: f64) -> u32 {
        self.acc += dt.max(0.0);
        let owed = (self.acc / self.step + 1e-9).floor() as u32;
        if owed > self.max_steps {
            self.dropped += owed - self.max_steps;
            self.acc = 0.0;
            return self.max_steps;
        }
        self.acc = (self.acc - f64::from(owed) * self.step).max(0.0);
        owed
    }

    /// How far it is into the next tick, 0 to 1.
    pub fn alpha(&self) -> f64 {
        (self.acc / self.step).min(1.0)
    }

    pub fn reset(&mut self) {
        self.acc = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_absence_is_not_played() {
        let mut clock = Clock::default();
        assert_eq!(clock.frame(1000.0).unwrap().dt, 0.0);
        assert_eq!(clock.frame(1016.0).unwrap().dt, 0.016);
        assert_eq!(clock.frame(9000.0).unwrap().dt, MAX_FRAME_DT);
        clock.pause();
        assert_eq!(clock.frame(99_000.0).unwrap().raw_ms, 0.0);
        clock.max_fps = 30.0;
        assert!(clock.frame(99_016.0).is_none() && clock.frame(99_033.0).is_some());
    }

    #[test]
    fn what_is_left_of_a_tick_is_kept() {
        let mut ticks = FixedStep::default();
        assert_eq!([ticks.advance(0.02), ticks.advance(0.01), ticks.advance(0.0)], [1, 1, 0]);
        assert!(ticks.alpha() < 1e-6);
        assert_eq!((ticks.advance(0.1), ticks.dropped, ticks.alpha()), (5, 1, 0.0));
    }
}
