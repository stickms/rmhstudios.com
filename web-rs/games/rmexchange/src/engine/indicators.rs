//! Chart overlays from candle closes (`engine/indicators.ts`). Display only, so floats are fine.

use super::decimal::number;
use super::types::Candle;

/// A value at a bar, by the bar's place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: usize,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub at: usize,
    pub upper: f64,
    pub middle: f64,
    pub lower: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Macd {
    pub at: usize,
    pub macd: f64,
    pub signal: f64,
    pub hist: f64,
}

pub fn closes(candles: &[Candle]) -> Vec<f64> {
    candles.iter().map(|c| number(&c.c)).collect()
}

pub fn sma(closes: &[f64], period: usize) -> Vec<Point> {
    let mut out = Vec::new();
    let mut sum = 0.0;
    for i in 0..closes.len() {
        sum += closes[i];
        if i >= period {
            sum -= closes[i - period];
        }
        if i + 1 >= period {
            out.push(Point { at: i, value: sum / period as f64 });
        }
    }
    out
}

pub fn ema(closes: &[f64], period: usize) -> Vec<Point> {
    let values = ema_values(closes, period);
    let from = period.saturating_sub(1);
    values.iter().enumerate().skip(from).map(|(at, value)| Point { at, value: *value }).collect()
}

/// Volume-weighted average of the typical price over the loaded bars.
pub fn vwap(candles: &[Candle]) -> Vec<Point> {
    let mut out = Vec::new();
    let (mut pv, mut volume) = (0.0, 0.0);
    for (at, c) in candles.iter().enumerate() {
        let v = number(&c.v);
        let typical = (number(&c.h) + number(&c.l) + number(&c.c)) / 3.0;
        pv += typical * v;
        volume += v;
        if volume > 0.0 {
            out.push(Point { at, value: pv / volume });
        }
    }
    out
}

/// The `period` SMA of closes and `mult` population standard deviations either side.
pub fn bollinger(closes: &[f64], period: usize, mult: f64) -> Vec<Band> {
    let mut out = Vec::new();
    for i in period.saturating_sub(1)..closes.len() {
        let window = &closes[i + 1 - period..=i];
        let mut sum = 0.0;
        for x in window {
            sum += x;
        }
        let mean = sum / period as f64;
        let mut square = 0.0;
        for x in window {
            square += (x - mean) * (x - mean);
        }
        let sd = (square / period as f64).sqrt();
        out.push(Band { at: i, upper: mean + mult * sd, middle: mean, lower: mean - mult * sd });
    }
    out
}

/// Wilder's RSI.
pub fn rsi(closes: &[f64], period: usize) -> Vec<Point> {
    let mut out = Vec::new();
    let (mut gain, mut loss) = (0.0, 0.0);
    let p = period as f64;
    for i in 1..closes.len() {
        let d = closes[i] - closes[i - 1];
        let g = d.max(0.0);
        let l = (-d).max(0.0);
        if i <= period {
            gain += g / p;
            loss += l / p;
            if i < period {
                continue;
            }
        } else {
            gain = (gain * (p - 1.0) + g) / p;
            loss = (loss * (p - 1.0) + l) / p;
        }
        out.push(Point { at: i, value: if loss == 0.0 { 100.0 } else { 100.0 - 100.0 / (1.0 + gain / loss) } });
    }
    out
}

/// An EMA seeded with the first value.
fn ema_values(values: &[f64], period: usize) -> Vec<f64> {
    let k = 2.0 / (period as f64 + 1.0);
    let mut out: Vec<f64> = Vec::with_capacity(values.len());
    for (i, v) in values.iter().enumerate() {
        out.push(if i == 0 { *v } else { v * k + out[i - 1] * (1.0 - k) });
    }
    out
}

/// EMA(12) - EMA(26) of closes, its EMA(9) and the difference, from the slow EMA's first full bar.
pub fn macd(closes: &[f64], fast: usize, slow: usize, signal: usize) -> Vec<Macd> {
    let f = ema_values(closes, fast);
    let s = ema_values(closes, slow);
    let line: Vec<f64> = (0..closes.len()).skip(slow - 1).map(|i| f[i] - s[i]).collect();
    let sig = ema_values(&line, signal);
    line.iter()
        .zip(&sig)
        .enumerate()
        .map(|(i, (m, sig))| Macd { at: i + slow - 1, macd: *m, signal: *sig, hist: m - sig })
        .collect()
}
