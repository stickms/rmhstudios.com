//! A run-finished hook for the daily and setlist modes (`ui/modes/runTracker.ts`). The panel arms what should happen;
//! the game tells each change of status, and gets it back once, when a run being played ends.

#[derive(Clone, Debug)]
pub struct RunTracker<T> {
    armed: Option<T>,
}

impl<T> Default for RunTracker<T> {
    fn default() -> Self {
        Self { armed: None }
    }
}

impl<T> RunTracker<T> {
    /// The last one armed wins.
    pub fn arm(&mut self, then: T) {
        self.armed = Some(then);
    }

    pub fn disarm(&mut self) {
        self.armed = None;
    }

    pub fn is_armed(&self) -> bool {
        self.armed.is_some()
    }

    /// Call on every change of status with whether it was PLAYING and whether it is now FINISHED. What was armed is
    /// given once, and disarmed before it is acted on. The caller reads the run's tally from the engine.
    pub fn status_changed(&mut self, was_playing: bool, is_finished: bool) -> Option<T> {
        if was_playing && is_finished { self.armed.take() } else { None }
    }
}
