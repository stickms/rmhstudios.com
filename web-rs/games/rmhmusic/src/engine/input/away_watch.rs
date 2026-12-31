//! `lib/rmhmusic/learn/input/away-watch.ts`: whether the learner has gone from a timed run (timers are throttled
//! there). A hidden tab is away at once; a window out of focus only after 1.5 s. The device watches and says
//! `Event::Away`.

pub const AWAY_BLUR_MS: f64 = 1500.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct AwayWatch {
    /// Which blur a timer belongs to.
    blur: u32,
    waiting: bool,
}

impl AwayWatch {
    /// The window lost focus: wait [`AWAY_BLUR_MS`], then [`Self::late`] with this.
    pub fn blurred(&mut self) -> u32 {
        (self.blur, self.waiting) = (self.blur.wrapping_add(1), true);
        self.blur
    }
    /// Focus came back, or the tab was hidden (which is told at once).
    pub fn clear(&mut self) {
        self.waiting = false;
    }
    /// The timer came: whether the learner is still away.
    pub fn late(&mut self, blur: u32) -> bool {
        blur == self.blur && std::mem::take(&mut self.waiting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_blur_that_stays() {
        let mut w = AwayWatch::default();
        let first = w.blurred();
        w.clear();
        assert!(!w.late(first));
        let second = w.blurred();
        assert!(!w.late(first));
        assert!(w.late(second));
        assert!(!w.late(second));
    }
}
