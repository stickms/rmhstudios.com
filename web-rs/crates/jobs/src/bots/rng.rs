//! The draws a tick makes, in `Math.random`'s place. `RMH_BOTS_SEED` gives the comparison test's sequence
//! (mulberry32, which the test puts in `Math.random` too).

use std::sync::Mutex;

use site_api::id;

pub struct Rng(Option<Mutex<u32>>);

impl Rng {
    pub fn from_env() -> Rng {
        let seed = std::env::var("RMH_BOTS_SEED").ok().and_then(|seed| seed.parse().ok());
        Rng(seed.map(Mutex::new))
    }

    /// A number in [0, 1).
    pub fn next(&self) -> f64 {
        let Some(state) = &self.0 else {
            let bits = u64::from_str_radix(&id::hex::<8>(), 16).unwrap_or_default();
            return (bits >> 11) as f64 / (1u64 << 53) as f64;
        };
        let mut state = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        *state = state.wrapping_add(0x6d2b_79f5);
        let mut t = *state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    /// `floor(random() * n)`, for `n` above zero.
    pub fn below(&self, n: usize) -> usize {
        ((self.next() * n as f64).floor() as usize).min(n.saturating_sub(1))
    }

    /// `randomItem` and `pickOne`, of a list that is not empty.
    pub fn item<'a, T>(&self, list: &'a [T]) -> &'a T {
        &list[self.below(list.len())]
    }

    /// Fisher-Yates over a copy.
    pub fn shuffled<T>(&self, mut items: Vec<T>) -> Vec<T> {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
        items
    }
}
