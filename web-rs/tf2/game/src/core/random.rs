//! `core/random.ts`: the seeded streams a server and a predicting client both roll.

const IA: i64 = 16807;
const IM: i64 = 2_147_483_647;
const IQ: i64 = 127_773;
const IR: i64 = 2836;
const NTAB: usize = 32;
const NDIV: i64 = 1 + (IM - 1) / NTAB as i64;
const AM: f64 = 1.0 / IM as f64;
const RNMX: f64 = 1.0 - 1.2e-7;

/// The minimal-standard Park–Miller generator with a Bays–Durham shuffle.
#[derive(Clone, Debug)]
pub struct UniformRandomStream {
    idum: i64,
    iy: i64,
    iv: [i32; NTAB],
}

impl Default for UniformRandomStream {
    fn default() -> Self {
        Self::new(0)
    }
}

impl UniformRandomStream {
    pub fn new(seed: i32) -> Self {
        let mut s = Self {
            idum: 0,
            iy: 0,
            iv: [0; NTAB],
        };
        s.set_seed(seed);
        s
    }

    pub fn set_seed(&mut self, seed: i32) {
        // `-(seed | 0)` is a double in the TypeScript, so negating the lowest i32 does not wrap.
        let seed = i64::from(seed);
        self.idum = if seed < 0 { seed } else { -seed };
        self.iy = 0;
    }

    fn step(&mut self) {
        let k = self.idum.div_euclid(IQ);
        self.idum = IA * (self.idum - k * IQ) - IR * k;
        if self.idum < 0 {
            self.idum += IM;
        }
    }

    fn generate(&mut self) -> i64 {
        if self.idum <= 0 || self.iy == 0 {
            self.idum = if -self.idum < 1 { 1 } else { -self.idum };
            for j in (0..NTAB + 8).rev() {
                self.step();
                if j < NTAB {
                    self.iv[j] = self.idum as i32;
                }
            }
            self.iy = i64::from(self.iv[0]);
        }
        self.step();
        let j = self.iy.div_euclid(NDIV) as usize;
        self.iy = i64::from(self.iv[j]);
        self.iv[j] = self.idum as i32;
        self.iy
    }

    /// Uniform float in [lo, hi).
    pub fn random_float(&mut self, lo: f64, hi: f64) -> f64 {
        let fl = (AM * self.generate() as f64).min(RNMX);
        fl * (hi - lo) + lo
    }

    /// Uniform integer in [lo, hi].
    pub fn random_int(&mut self, lo: i64, hi: i64) -> i64 {
        let span = hi - lo + 1;
        if span <= 1 {
            return lo;
        }
        lo + self.generate() % span
    }
}

/// A cheap 32-bit hash for per-command seeds (`hashSeed`).
pub fn hash_seed(n: i32) -> i32 {
    let mut x = n as u32;
    x = (x ^ (x >> 16)).wrapping_mul(0x45d9_f3b);
    x = (x ^ (x >> 16)).wrapping_mul(0x45d9_f3b);
    x ^= x >> 16;
    (x & 0x7fff_ffff) as i32
}
