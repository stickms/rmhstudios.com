//! `srs/fsrs.ts`: FSRS-6 with its default weights. The sums are in the TypeScript's order.

/// How a review went, 1 to 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rating {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

impl Rating {
    fn number(self) -> f64 {
        f64::from(self as i32)
    }
}

pub const AGAIN: Rating = Rating::Again;
pub const HARD: Rating = Rating::Hard;
pub const GOOD: Rating = Rating::Good;
pub const EASY: Rating = Rating::Easy;

pub const DESIRED_RETENTION: f64 = 0.9;
pub const S_MIN: f64 = 0.001;
pub const S_MAX: f64 = 36_500.0;

pub const WEIGHTS: [f64; 21] = [
    0.212, 1.2931, 2.3065, 8.2956, 6.4133, 0.8334, 3.0194, 0.001, 1.8722, 0.1666, 0.796, 1.4835, 0.0614, 0.2629,
    1.6483, 0.6014, 1.8729, 0.5425, 0.0912, 0.0658, 0.1542,
];
const W: [f64; 21] = WEIGHTS;
const DECAY: f64 = -W[20];

fn factor() -> f64 {
    (0.9f64.ln() / DECAY).exp() - 1.0
}

/// Clamp that maps NaN to `fallback`.
pub(crate) fn clamp(n: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if n.is_nan() { fallback } else { hi.min(lo.max(n)) }
}

/// The chance of recalling an item `days` after its last review.
pub fn retrievability(days: f64, stability: f64) -> f64 {
    let t = if days.is_finite() { days.max(0.0) } else { 0.0 };
    let s = clamp(stability, S_MIN, S_MAX, S_MIN);
    (1.0 + factor() * t / s).powf(DECAY)
}

/// Days until retrievability falls to `retention`.
pub fn interval_for(stability: f64, retention: f64) -> f64 {
    let s = clamp(stability, S_MIN, S_MAX, S_MIN);
    let r = clamp(retention, 0.01, 0.99, DESIRED_RETENTION);
    s / factor() * (r.powf(1.0 / DECAY) - 1.0)
}

pub fn init_stability(g: Rating) -> f64 {
    W[g as usize - 1].max(0.1)
}

pub fn init_difficulty(g: Rating) -> f64 {
    clamp(raw_init_difficulty(g), 1.0, 10.0, 1.0)
}

fn raw_init_difficulty(g: Rating) -> f64 {
    W[4] - ((g.number() - 1.0) * W[5]).exp() + 1.0
}

pub fn next_difficulty(d: f64, g: Rating) -> f64 {
    let cur = clamp(d, 1.0, 10.0, 5.0);
    let delta = -W[6] * (g.number() - 3.0);
    let damped = cur + delta * (10.0 - cur) / 9.0;
    clamp(W[7] * raw_init_difficulty(EASY) + (1.0 - W[7]) * damped, 1.0, 10.0, 1.0)
}

pub fn next_recall_stability(d: f64, s: f64, r: f64, g: Rating) -> f64 {
    let hard_penalty = if g == HARD { W[15] } else { 1.0 };
    let easy_bonus = if g == EASY { W[16] } else { 1.0 };
    let out = s
        * (1.0
            + W[8].exp() * (11.0 - d) * s.powf(-W[9]) * (((1.0 - r) * W[10]).exp() - 1.0) * hard_penalty * easy_bonus);
    clamp(out, S_MIN, S_MAX, s)
}

pub fn next_forget_stability(d: f64, s: f64, r: f64) -> f64 {
    let after_fail =
        clamp(W[11] * d.powf(-W[12]) * ((s + 1.0).powf(W[13]) - 1.0) * ((1.0 - r) * W[14]).exp(), S_MIN, S_MAX, S_MIN);
    let floor = s / (W[17] * W[18]).exp();
    clamp(floor, S_MIN, S_MIN.max(after_fail), S_MIN)
}

pub fn next_short_term_stability(s: f64, g: Rating) -> f64 {
    let sinc = s.powf(-W[19]) * (W[17] * (g.number() - 3.0 + W[18])).exp();
    let masked = if g >= HARD { sinc.max(1.0) } else { sinc };
    clamp(s * masked, S_MIN, S_MAX, s)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    pub stability: f64,
    pub difficulty: f64,
}

/// The memory after a review: `prev` is None for an item never reviewed.
pub fn next_memory(prev: Option<Memory>, elapsed_days: f64, g: Rating) -> Memory {
    let Some(prev) = prev.filter(|p| p.stability > 0.0) else {
        return Memory { stability: init_stability(g), difficulty: init_difficulty(g) };
    };
    let d = clamp(prev.difficulty, 1.0, 10.0, 5.0);
    let s = clamp(prev.stability, S_MIN, S_MAX, S_MIN);
    let t = if elapsed_days.is_finite() { elapsed_days.max(0.0) } else { 0.0 };
    let r = retrievability(t, s);
    let stability = if t < 1.0 {
        next_short_term_stability(s, g)
    } else if g == AGAIN {
        next_forget_stability(d, s, r)
    } else {
        next_recall_stability(d, s, r, g)
    };
    Memory { stability, difficulty: next_difficulty(d, g) }
}
