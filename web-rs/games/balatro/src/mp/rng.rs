//! The seeded generator for what the host decides (`mp/rng.ts`): xorshift32, its state one number in the referee's
//! checkpoint, so a restored host draws the same. Not cryptographic.

/// 0 is a fixed point of xorshift.
const ZERO_REPLACEMENT: u32 = 0x9e37_79b9;

/// Any whole number as a state: modulo 2^32, never 0.
pub fn rng_state(state: i64) -> u32 {
    match state as u32 {
        0 => ZERO_REPLACEMENT,
        s => s,
    }
}

/// A raw seed mixed (murmur3 fmix32) into a state: small seeds alone draw alike.
pub fn rng_seed(seed: i64) -> u32 {
    let mut h = seed as u32;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    rng_state(h.into())
}

pub fn rng_next_state(state: u32) -> u32 {
    let mut x = rng_state(state.into());
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    x
}

pub struct Rng(u32);

impl Rng {
    /// Continues the stream from `state`.
    pub fn new(state: i64) -> Self {
        Self(rng_state(state))
    }

    /// Starts a stream from a raw seed.
    pub fn from_seed(seed: i64) -> Self {
        Self(rng_seed(seed))
    }

    pub fn state(&self) -> u32 {
        self.0
    }

    /// In [0, 1).
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.0 = rng_next_state(self.0);
        f64::from(self.0) / 4_294_967_296.0
    }

    /// In [0, n); 0 and no draw when `n` is 0.
    pub fn int(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next() * n as f64).floor() as usize
    }

    /// In [lo, hi].
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.int(usize::try_from(hi - lo + 1).unwrap_or(0)) as i64
    }

    pub fn pick<'a, T>(&mut self, list: &'a [T]) -> Option<&'a T> {
        if list.is_empty() {
            return None;
        }
        list.get(self.int(list.len()))
    }

    /// A shuffled copy (Fisher and Yates).
    pub fn shuffle<T: Clone>(&mut self, list: &[T]) -> Vec<T> {
        let mut out = list.to_vec();
        for i in (1..out.len()).rev() {
            let j = self.int(i + 1);
            out.swap(i, j);
        }
        out
    }
}

const SEED_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// A match seed (8 long in TypeScript's default).
pub fn random_seed_string(rng: &mut Rng, length: usize) -> String {
    (0..length).map(|_| SEED_ALPHABET[rng.int(SEED_ALPHABET.len())] as char).collect()
}

/// FNV-1a over UTF-16 units.
pub fn hash_string(s: &str) -> u32 {
    s.encode_utf16().fold(0x811c_9dc5, |h, c| (h ^ u32::from(c)).wrapping_mul(0x0100_0193))
}

/// A fresh state from the platform's CSPRNG: host drivers only.
pub fn crypto_seed() -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        let draw = || {
            use js_sys::{Function, Reflect, Uint32Array};
            use wasm_bindgen::JsCast;
            let crypto = Reflect::get(&js_sys::global(), &"crypto".into()).ok()?;
            let fill: Function = Reflect::get(&crypto, &"getRandomValues".into()).ok()?.dyn_into().ok()?;
            let out = Uint32Array::new_with_length(1);
            fill.call1(&crypto, &out).ok()?;
            Some(out.get_index(0))
        };
        let n = draw().unwrap_or_else(|| (js_sys::Math::random() * 4_294_967_296.0) as u32);
        rng_state(n.into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::hash::{BuildHasher, Hasher};
        rng_state(std::collections::hash_map::RandomState::new().build_hasher().finish() as i64)
    }
}

/// A fresh 8-char match seed.
pub fn crypto_seed_string() -> String {
    random_seed_string(&mut Rng::new(crypto_seed().into()), 8)
}
