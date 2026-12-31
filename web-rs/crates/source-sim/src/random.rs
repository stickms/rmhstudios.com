//! Seeded random streams (core/random.ts): the server and a predicting client roll the same for the same command.

const IA: i64 = 16807;
const IM: i64 = 2_147_483_647;
const IQ: i64 = 127_773;
const IR: i64 = 2836;
const NTAB: usize = 32;
const NDIV: i64 = 1 + (IM - 1) / NTAB as i64;
const AM: f64 = 1.0 / IM as f64;
const RNMX: f64 = 1.0 - 1.2e-7;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct UniformRandomStream {
    idum: i64,
    iy: i64,
    iv: [i32; NTAB],
}

impl UniformRandomStream {
    pub fn new(seed: i32) -> Self {
        let mut s = UniformRandomStream { idum: 0, iy: 0, iv: [0; NTAB] };
        s.set_seed(seed);
        s
    }

    pub fn set_seed(&mut self, seed: i32) {
        // `-(seed | 0)` is a double there: the smallest seed does not wrap.
        self.idum = if seed < 0 { seed as i64 } else { -(seed as i64) };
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
            self.iy = self.iv[0] as i64;
        }
        self.step();
        let j = (self.iy / NDIV) as usize;
        self.iy = self.iv[j] as i64;
        self.iv[j] = self.idum as i32;
        self.iy
    }

    /// A float in [lo, hi).
    pub fn random_float(&mut self, lo: f64, hi: f64) -> f64 {
        let fl = (AM * self.generate() as f64).min(RNMX);
        fl * (hi - lo) + lo
    }

    /// An integer in [lo, hi].
    pub fn random_int(&mut self, lo: i32, hi: i32) -> i32 {
        let span = hi as i64 - lo as i64 + 1;
        if span <= 1 {
            return lo;
        }
        (lo as i64 + self.generate() % span) as i32
    }
}

/// The hash that derives a command's seed.
pub fn hash_seed(n: i32) -> i32 {
    let mut x = n;
    x = (x ^ ((x as u32) >> 16) as i32).wrapping_mul(0x45d_9f3b);
    x = (x ^ ((x as u32) >> 16) as i32).wrapping_mul(0x45d_9f3b);
    x ^= ((x as u32) >> 16) as i32;
    x & 0x7fff_ffff
}
