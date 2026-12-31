//! Draws. A seeded one (`gen/rng.ts`) is what makes a seed the same story everywhere; `Math.random` is a [`Dice`] of
//! the act's own.

use kit::js;

use super::data::BANKS;
use super::json::number;

/// The hash of a text (xmur3), over its UTF-16 units as script reads it.
pub fn xmur3(text: &str) -> u32 {
    let mut h = 1_779_033_703_u32 ^ text.encode_utf16().count() as u32;
    for unit in text.encode_utf16() {
        h = (h ^ u32::from(unit)).wrapping_mul(3_432_918_353);
        h = h.rotate_left(13);
    }
    h = (h ^ (h >> 16)).wrapping_mul(2_246_822_507);
    h = (h ^ (h >> 13)).wrapping_mul(3_266_489_909);
    h ^ (h >> 16)
}

/// Stands in for `Math.random` (mulberry32 from a number the caller draws).
#[derive(Clone, Copy, Debug)]
pub struct Dice(i32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed as i32)
    }
    /// In [0, 1).
    pub fn draw(&mut self) -> f64 {
        js::mulberry32(&mut self.0)
    }
    /// Fisher–Yates in place, as `words.ts` has it.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = (self.draw() * (i + 1) as f64).floor() as usize;
            items.swap(i, j);
        }
    }
}

pub struct Rng {
    state: i32,
    seed: String,
}

impl Rng {
    pub fn new(seed: &str) -> Self {
        Self { state: xmur3(seed) as i32, seed: seed.to_owned() }
    }
    /// A generator of its own, from this one's seed and a label: it draws nothing from this one.
    pub fn fork(&self, label: &str) -> Rng {
        Rng::new(&[&self.seed, "::", label].concat())
    }
    pub fn draw(&mut self) -> f64 {
        js::mulberry32(&mut self.state)
    }
    /// A whole number in [min, max].
    pub fn int(&mut self, min: i64, max: i64) -> i64 {
        let (min, max) = if max < min { (max, min) } else { (min, max) };
        min + (self.draw() * (max - min + 1) as f64).floor() as i64
    }
    pub fn bool(&mut self, p: f64) -> bool {
        self.draw() < p
    }
    /// One of them. An empty list has none, where the TypeScript throws.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            return None;
        }
        items.get(self.int(0, items.len() as i64 - 1) as usize)
    }
    pub fn shuffle<T: Clone>(&mut self, items: &[T]) -> Vec<T> {
        let mut all = items.to_vec();
        for i in (1..all.len()).rev() {
            let j = self.int(0, i as i64) as usize;
            all.swap(i, j);
        }
        all
    }
    pub fn sample<T: Clone>(&mut self, items: &[T], n: usize) -> Vec<T> {
        let mut all = self.shuffle(items);
        all.truncate(n);
        all
    }
}

/// A seed code such as `ember-tide-hush-417`.
pub fn make_seed_code(entropy: &str) -> String {
    let mut rng = Rng::new(entropy);
    let words = [(); 3].map(|()| rng.pick(BANKS.code_words.0).map_or("", |w| w.0));
    let n = rng.int(100, 999);
    [words[0], "-", words[1], "-", words[2], "-", &number(n as f64)].concat()
}

/// A seed as a reader typed it: lower case, `-` for spaces, nothing but letters, digits and `-`.
pub fn normalize_seed(raw: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in raw.trim().to_lowercase().chars() {
        if is_space(c) {
            space = true;
            continue;
        }
        if std::mem::take(&mut space) {
            out.push('-');
        }
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' {
            out.push(c);
        }
    }
    out
}

/// What script's `\s` and `trim` take for a space.
pub fn is_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}
