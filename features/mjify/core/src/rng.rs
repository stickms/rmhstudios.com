//! SplitMix64: one 64-bit draw per solver attempt.

#[derive(Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    #[inline]
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    #[inline(always)]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1) with 24 bits of precision (an exact f32 grid).
    #[inline]
    pub fn next_unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 * (1.0 / 16_777_216.0)
    }
}

/// Shared helpers of the unit tests.
#[cfg(test)]
pub mod fixtures {
    use super::SplitMix64;

    /// n*n*3 bytes: a diagonal gradient plus noise, different per `seed`.
    pub fn rgb(n: usize, seed: u64) -> Vec<u8> {
        let mut rng = SplitMix64::new(seed);
        let mut out = Vec::with_capacity(n * n * 3);
        for y in 0..n {
            for x in 0..n {
                for c in 0..3 {
                    let g = match c {
                        0 => x as f32 / n as f32,
                        1 => y as f32 / n as f32,
                        _ => (x + y) as f32 / (2 * n) as f32,
                    };
                    let v = g * 255.0 + (rng.next_unit() - 0.5) * 120.0;
                    out.push(v.clamp(0.0, 255.0) as u8);
                }
            }
        }
        out
    }

    /// n*n weights in 64..=255.
    pub fn weights(n: usize, seed: u64) -> Vec<u8> {
        let mut rng = SplitMix64::new(seed);
        (0..n * n).map(|_| 64 + (rng.next() % 192) as u8).collect()
    }

    pub fn is_permutation(a: &[u32]) -> bool {
        let mut seen = vec![false; a.len()];
        for &v in a {
            let v = v as usize;
            if v >= a.len() || seen[v] {
                return false;
            }
            seen[v] = true;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_across_instances() {
        let mut a = SplitMix64::new(12345);
        let mut b = SplitMix64::new(12345);
        for _ in 0..1000 {
            assert_eq!(a.next(), b.next());
        }
    }

    #[test]
    fn seeds_differ() {
        assert_ne!(SplitMix64::new(1).next(), SplitMix64::new(2).next());
    }

    #[test]
    fn known_first_value() {
        // The reference SplitMix64 output for seed 0.
        assert_eq!(SplitMix64::new(0).next(), 0xE220_A839_7B1D_CDAF);
    }

    #[test]
    fn unit_is_half_open() {
        let mut r = SplitMix64::new(7);
        for _ in 0..10_000 {
            let u = r.next_unit();
            assert!((0.0..1.0).contains(&u));
        }
    }
}
