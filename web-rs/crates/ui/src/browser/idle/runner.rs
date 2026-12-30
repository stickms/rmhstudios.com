//! The page's frame loop over the sim (`features/mjify/engine/sim-runner.ts`), over the sim compiled into this part.

use mjify_sim::consts::{SIM_MAX_SECONDS, SIM_MAX_STEPS_PER_FRAME, SIM_REST_EPSILON, SIM_REST_FRAMES, SIM_STEP_MS};
use mjify_sim::sim::Sim;

/// Sim units under which a return counts as arrived.
const RETURN_DONE_DISTANCE: f32 = 0.5;

enum Mode {
    Play,
    Return { k: f32, max: u32, steps: u32, start: Option<f32> },
}

/// What a frame came to.
#[derive(Default)]
pub struct Frame {
    /// Draw, with the sim's progress.
    pub progress: Option<f32>,
    /// What is left of a return, 1 to 0.
    pub returning: f32,
    /// The loop is over: the sim has come to rest, or the return has arrived.
    pub done: bool,
}

pub struct Runner {
    pub sim: Sim,
    mode: Mode,
    /// Start, last frame and time owed. None until the first frame, which runs one step.
    clock: Option<(f64, f64, f64)>,
    quiet: u32,
}

impl Runner {
    pub fn new(sim: Sim) -> Self {
        Self { sim, mode: Mode::Play, clock: None, quiet: 0 }
    }

    pub fn play(&mut self) {
        self.mode = Mode::Play;
        self.sim.prepare_play(false);
        self.restart();
    }

    pub fn return_home(&mut self, k: f32, max: u32) {
        self.mode = Mode::Return { k, max, steps: 0, start: None };
        self.restart();
    }

    fn restart(&mut self) {
        self.clock = None;
        self.quiet = 0;
    }

    pub fn frame(&mut self, time: f64) -> Frame {
        let (start, last, owed) = self.clock.unwrap_or((time, time, 0.0));
        let first = self.clock.is_none();
        let mut owed = (owed + time - last).max(0.0);
        let mut steps = if first { 1 } else { (owed / SIM_STEP_MS).floor() as u32 };
        if !first {
            // A late play frame catches up a little and forgets the rest; a return owes every step.
            if matches!(self.mode, Mode::Play) && steps > SIM_MAX_STEPS_PER_FRAME {
                steps = SIM_MAX_STEPS_PER_FRAME;
                owed = 0.0;
            } else {
                owed -= f64::from(steps) * SIM_STEP_MS;
            }
        }
        self.clock = Some((start, time, owed));
        let mut out = Frame::default();
        match &mut self.mode {
            Mode::Return { k, max, steps: taken, start: from } => {
                if steps == 0 {
                    return out;
                }
                let mut remaining = 0.0;
                for _ in 0..steps {
                    remaining = self.sim.return_step(*k);
                    let from = *from.get_or_insert(remaining);
                    *taken += 1;
                    if remaining < RETURN_DONE_DISTANCE || *taken >= *max {
                        self.sim.return_step(1.0);
                        return Frame { progress: Some(self.sim.progress()), returning: 0.0, done: true };
                    }
                    out.returning = remaining / from;
                }
                if from.is_none_or(|f| f <= 0.0) {
                    out.returning = 0.0;
                } else if let Some(from) = *from {
                    out.returning = remaining / from;
                }
                out.progress = Some(self.sim.progress());
            }
            Mode::Play => {
                if steps > 0 {
                    let rest = self.sim.step(steps);
                    self.quiet = if rest < SIM_REST_EPSILON { self.quiet + 1 } else { 0 };
                    out.progress = Some(self.sim.progress());
                }
                out.done = self.quiet >= SIM_REST_FRAMES || time - start >= f64::from(SIM_MAX_SECONDS) * 1000.0;
            }
        }
        out
    }
}
