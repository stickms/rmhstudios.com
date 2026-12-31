//! The seeded draws of a round (mulberry32). Never `Math.random`: everyone in a race has the same laundry.

#[derive(Clone)]
pub struct Rng(i32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed as i32)
    }
    /// From 0 up to 1.
    pub fn next(&mut self) -> f64 {
        kit::js::mulberry32(&mut self.0)
    }
    pub fn range(&mut self, min: f64, max: f64) -> f64 {
        min + self.next() * (max - min)
    }
    /// A whole number below `n`.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() * n as f64) as usize
    }
    /// 0 up to `n`, in any order.
    pub fn shuffled(&mut self, n: usize) -> Vec<usize> {
        let mut out: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = self.below(i + 1);
            out.swap(i, j);
        }
        out
    }
}
