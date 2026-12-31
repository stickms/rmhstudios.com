//! `lib/kaikai-debt/credit.ts`: the score is a function of the clock.

use super::debt::{YEAR_MS, accrual_factor};

pub const MIN: f64 = 300.0;
pub const MAX: f64 = 850.0;
pub const TICK_MS: f64 = 70.0;
pub const WINDOWS: [f64; 4] = [60_000.0, 300_000.0, 900_000.0, 3_600_000.0];
pub const SAMPLES: usize = 240;
const LIMIT_CENTS: f64 = 50_000.0;

/// The bands, worst first, each with its lowest score.
pub const BANDS: [(&str, f64); 5] =
    [("ruinous", MIN), ("poor", 480.0), ("fair", 580.0), ("good", 670.0), ("exceptional", 800.0)];

pub fn band(score: f64) -> &'static str {
    BANDS.iter().rev().find(|(_, from)| score >= *from).map_or("ruinous", |(name, _)| name)
}

pub fn band_series(band: &str) -> usize {
    match band {
        "ruinous" => 7,
        "poor" => 0,
        "fair" => 4,
        "good" => 2,
        _ => 6,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inputs {
    pub basis: f64,
    pub member_count: f64,
    pub oldest_ms: f64,
    pub categories: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Factor {
    pub id: &'static str,
    pub weight: f64,
    pub health: f64,
    pub penalty: f64,
    pub value: f64,
}

pub fn factors(of: &Inputs, at_ms: f64) -> [Factor; 5] {
    let utilisation = of.basis * accrual_factor(at_ms) / LIMIT_CENTS;
    let years = ((at_ms - of.oldest_ms) / YEAR_MS).max(0.0);
    let make = |id, weight: f64, health: f64, value| Factor {
        id,
        weight,
        health,
        penalty: (1.0 - health) * weight * (MAX - MIN),
        value,
    };
    [
        make("payment", 0.35, 0.0, 0.0),
        make("utilization", 0.3, (1.0 / (1.0 + utilisation)).clamp(0.0, 1.0), utilisation),
        make("age", 0.15, (years / 10.0).clamp(0.0, 1.0), years),
        make("mix", 0.1, (of.categories / 8.0).clamp(0.0, 1.0), of.categories),
        make("inquiries", 0.1, (1.0 - of.member_count / 6.0).clamp(0.0, 1.0), of.member_count),
    ]
}

fn hash01(n: i32) -> f64 {
    let mut h = n;
    h = (h ^ ((h as u32 >> 16) as i32)).wrapping_mul(0x45d_9f3b);
    h = (h ^ ((h as u32 >> 16) as i32)).wrapping_mul(0x45d_9f3b);
    f64::from((h ^ ((h as u32 >> 16) as i32)) as u32) / 4_294_967_296.0
}

/// `slot | 0` of a whole number, and the salt.
fn hash_at(slot: f64, salt: i32) -> f64 {
    hash01((slot as i64 as i32).wrapping_add(salt.wrapping_mul(0x9e37)))
}

fn noise(at_ms: f64, salt: i32) -> f64 {
    let position = at_ms / 1000.0 * 11.0;
    let slot = position.floor();
    let t = position - slot;
    let t = t * t * (3.0 - 2.0 * t);
    let a = hash_at(slot, salt) * 2.0 - 1.0;
    let b = hash_at(slot + 1.0, salt) * 2.0 - 1.0;
    a + (b - a) * t
}

/// Seconds, points, phase.
const WAVES: [(f64, f64, f64); 6] = [
    (0.41, 26.0, 0.0),
    (1.7, 34.0, 1.9),
    (6.3, 41.0, 3.4),
    (23.9, 33.0, 0.7),
    (97.3, 28.0, 5.1),
    (907.1, 22.0, 2.2),
];

fn shocks(at_ms: f64) -> f64 {
    let slot = (at_ms / 1_300.0).floor();
    let mut sum = 0.0;
    for back in 0..8 {
        let s = slot - f64::from(back);
        if hash_at(s, 17) > 0.34 {
            continue;
        }
        let age = (at_ms - s * 1_300.0) / 1000.0;
        if age < 0.0 {
            continue;
        }
        let magnitude = 96.0 * (0.35 + 0.65 * hash_at(s, 91));
        let sign = if hash_at(s, 233) < 0.62 { -1.0 } else { 1.0 };
        sum += sign * magnitude * (-age / 2.6).exp();
    }
    sum
}

pub fn score(of: &Inputs, at_ms: f64, volatility: f64) -> f64 {
    let seconds = at_ms / 1000.0;
    let mut swing: f64 = WAVES
        .iter()
        .map(|(period, points, phase)| points * (std::f64::consts::TAU * seconds / period + phase).sin())
        .sum();
    swing += noise(at_ms, 3) * 38.0;
    swing += shocks(at_ms);
    let anchor = MAX - factors(of, at_ms).iter().map(|f| f.penalty).sum::<f64>();
    (anchor + swing * volatility.max(0.0)).clamp(MIN, MAX)
}

/// `SAMPLES + 1` scores over the `span` that ends at `to`.
pub fn sample(of: &Inputs, to: f64, span: f64, volatility: f64) -> Vec<(f64, f64)> {
    let from = to - span;
    (0..=SAMPLES)
        .map(|i| {
            let at = from + span * i as f64 / SAMPLES as f64;
            (at, score(of, at, volatility))
        })
        .collect()
}

/// Lowest, highest, mean and standard deviation.
pub fn stats(samples: &[(f64, f64)]) -> (f64, f64, f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let count = samples.len() as f64;
    let min = samples.iter().fold(f64::INFINITY, |m, s| m.min(s.1));
    let max = samples.iter().fold(f64::NEG_INFINITY, |m, s| m.max(s.1));
    let mean = samples.iter().map(|s| s.1).sum::<f64>() / count;
    let variance = samples.iter().map(|s| (s.1 - mean) * (s.1 - mean)).sum::<f64>();
    (min, max, mean, (variance / count).sqrt())
}
