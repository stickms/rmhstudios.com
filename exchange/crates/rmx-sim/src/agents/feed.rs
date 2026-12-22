//! What agents may know about the hidden value: a delayed feed.
//!
//! [`crate::Market`] pushes a step's values into the feed only after every agent has acted on that
//! step, so the newest entry an agent can read is always at least one step (250 ms) old. Agents
//! receive `&ValueFeed`, never a [`crate::StepOutput`], so the exact current value is out of reach
//! by construction; each agent adds its own lag and noise on top (see [`Noise`]).

use rand::{Rng, RngExt};
use rand_distr::StandardNormal;

use crate::instruments::INSTRUMENTS;

/// Steps of history kept (128 s); the largest lag any agent asks for must stay below this.
pub(crate) const FEED_RING: usize = 512;

pub struct ValueFeed {
    ring: Vec<[f64; INSTRUMENTS.len()]>,
    /// Index of the newest entry.
    head: usize,
}

impl ValueFeed {
    pub(crate) fn new(opening: &[f64]) -> Self {
        let mut row = [0.0; INSTRUMENTS.len()];
        row.copy_from_slice(opening);
        ValueFeed {
            ring: vec![row; FEED_RING],
            head: 0,
        }
    }

    pub(crate) fn push(&mut self, values: &[f64]) {
        self.head = (self.head + 1) % FEED_RING;
        self.ring[self.head].copy_from_slice(values);
    }

    /// Value of instrument `i`, `lag` steps before the newest entry (which is itself at least one
    /// step behind the simulator). Lags past the ring are clamped to the oldest entry.
    pub fn lagged(&self, i: usize, lag: usize) -> f64 {
        let lag = lag.min(FEED_RING - 1);
        self.ring[(self.head + FEED_RING - lag) % FEED_RING][i]
    }
}

/// Persistent (OU) observation noise in log space: an agent's private error about value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Noise {
    x: f64,
    a: f64,
    sd: f64,
}

impl Noise {
    /// `sd`: stationary log sd; `half_life_steps`: persistence.
    pub(crate) fn new(rng: &mut impl Rng, sd: f64, half_life_steps: f64) -> Self {
        let z: f64 = rng.sample(StandardNormal);
        Noise {
            x: sd * z,
            a: (-std::f64::consts::LN_2 / half_life_steps).exp(),
            sd,
        }
    }

    pub(crate) fn step(&mut self, rng: &mut impl Rng) -> f64 {
        let z: f64 = rng.sample(StandardNormal);
        self.x = self.a * self.x + self.sd * (1.0 - self.a * self.a).sqrt() * z;
        self.x
    }
}
