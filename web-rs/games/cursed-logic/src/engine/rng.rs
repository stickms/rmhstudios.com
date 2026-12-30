//! The run's generator. Its state is saved beside the run.

use kit::js::{floor, mulberry32};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rng(pub u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x9e37_79b9 } else { seed })
    }
    /// From 0 up to 1.
    pub fn draw(&mut self) -> f64 {
        let mut state = self.0 as i32;
        let drawn = mulberry32(&mut state);
        self.0 = state as u32;
        drawn
    }
    pub fn upto(&mut self, n: usize) -> usize {
        floor(self.draw() * n as f64) as usize
    }
    /// One of a list that is not empty.
    pub fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.upto(list.len())]
    }
    /// The first `n` of the list shuffled.
    pub fn some<T: Copy>(&mut self, list: &[T], n: usize) -> Vec<T> {
        let mut out = list.to_vec();
        for i in (1..out.len()).rev() {
            let j = self.upto(i + 1);
            out.swap(i, j);
        }
        out.truncate(n);
        out
    }
}
