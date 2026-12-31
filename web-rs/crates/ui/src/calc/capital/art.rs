//! The smaller drawings' arithmetic: the company arc (`ui/arc-math.ts`), the tickets' lean (`journey/deals/useLean.ts`),
//! the Transactions readout (`content/amounts.ts`, `journey/deals/axis.ts`) and an article's stops.

use super::tape::{clamp, round};

const ARC_LOW: f64 = 86.0;
const ARC_HIGH: f64 = 14.0;

/// sin(u·π/2) for 0 ≤ u ≤ 1, without the transcendental functions' weight in the client.
fn quarter_sine(u: f64) -> f64 {
    let a = u * std::f64::consts::FRAC_PI_2;
    let a2 = a * a;
    a * (1.0 - a2 / 6.0 * (1.0 - a2 / 20.0 * (1.0 - a2 / 42.0 * (1.0 - a2 / 72.0 * (1.0 - a2 / 110.0)))))
}

pub fn arc_y(t: f64, count: f64) -> f64 {
    ARC_LOW - (ARC_LOW - ARC_HIGH) * quarter_sine(clamp(t / count, 0.0, 1.0))
}

fn arc_slope(t: f64, count: f64) -> f64 {
    let cosine = quarter_sine(1.0 - clamp(t / count, 0.0, 1.0));
    -(ARC_LOW - ARC_HIGH) * (std::f64::consts::PI / (2.0 * count)) * cosine
}

fn r2(n: f64) -> f64 {
    round(n * 100.0) / 100.0
}

/// The height of the drawn line at place `t`.
pub fn arc_curve_y(t: f64, count: f64) -> f64 {
    let u = clamp(t, 0.0, count);
    let index = u.floor().min(count - 1.0);
    let f = u - index;
    let y0 = arc_y(index, count);
    let y3 = arc_y(index + 1.0, count);
    let y1 = r2(y0 + arc_slope(index, count) / 3.0);
    let y2 = r2(y3 - arc_slope(index + 1.0, count) / 3.0);
    let (y0, y3) = (r2(y0), r2(y3));
    let g = 1.0 - f;
    g * g * g * y0 + 3.0 * g * g * f * y1 + 3.0 * g * f * f * y2 + f * f * f * y3
}

/// The ball's place on the line for a tape position: station `i` is where the tape rests for panel `i`.
pub fn station_place(pos: f64, stops: &[f64]) -> f64 {
    let n = stops.len();
    if n < 2 || !(pos > stops[0]) {
        return 0.0;
    }
    if pos >= stops[n - 1] {
        return (n - 1) as f64;
    }
    let mut i = 0;
    while i < n - 2 && pos >= stops[i + 1] {
        i += 1;
    }
    let span = stops[i + 1] - stops[i];
    i as f64 + if span > 0.0 { (pos - stops[i]) / span } else { 0.0 }
}

/// The ink at station `index` of `count`, mixed from emerald to cobalt: `#rrggbb`.
pub fn arc_color(index: f64, count: f64) -> String {
    let f = if count > 0.0 { clamp(index / count, 0.0, 1.0) } else { 0.0 };
    let mut out = String::from("#");
    for (a, b) in [(0x0a, 0x1b), (0x6b, 0x3f), (0x4a, 0xd6)] {
        let v = round(f64::from(a) + f64::from(b - a) * f) as u8;
        for nibble in [v >> 4, v & 15] {
            out.push(char::from_digit(u32::from(nibble), 16).unwrap_or('0'));
        }
    }
    out
}

pub const LEAN_FULL_SPEED: f64 = 1.2;
const LEAN_LIMIT: f64 = 1.2;

pub fn lean_target(delta: f64, width: f64, dt_ms: f64) -> f64 {
    if !(width > 0.0) || !(dt_ms > 0.0) {
        return 0.0;
    }
    clamp(delta / width / (dt_ms / 1000.0) / LEAN_FULL_SPEED, -1.0, 1.0)
}

/// One step of the spring toward `target`: `(x, v)`.
pub fn step_lean((x, v): (f64, f64), target: f64, dt_ms: f64) -> (f64, f64) {
    let dt = clamp(dt_ms, 0.0, 32.0) / 1000.0;
    let v = v + (170.0 * (target - x) - 18.0 * v) * dt;
    let x = clamp(x + v * dt, -LEAN_LIMIT, LEAN_LIMIT);
    (x, if x == LEAN_LIMIT || x == -LEAN_LIMIT { 0.0 } else { v })
}

/// A dollar value as a short number and a power of a thousand (0 dollars to 4 trillions).
pub fn usd_parts(v: f64) -> (f64, usize) {
    let mut i = [1e12, 1e9, 1e6, 1e3].iter().position(|&at| v >= at).map_or(0, |k| 4 - k);
    let mut n = v;
    for _ in 0..i {
        n /= 1000.0;
    }
    let mut s = if n < 9.95 { round(n * 10.0) / 10.0 } else { round(n) };
    if s >= 1000.0 && i < 4 {
        i += 1;
        s = 1.0;
    }
    (s, i)
}

/// How many stops Forward makes through an article of `n` pages, `k` to a screen, `step` to a move.
pub fn stops_of(n: f64, k: f64, step: f64) -> f64 {
    1.0 + ((n - k).max(0.0) / step.max(1.0)).ceil()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_typescript_has_it() {
        // ui/arc-math.ts with count 5.
        assert!((arc_y(0.0, 5.0) - 86.0).abs() < 1e-6 && (arc_y(5.0, 5.0) - 14.0).abs() < 1e-4);
        assert!((arc_y(2.5, 5.0) - 35.0883).abs() < 1e-3);
        assert_eq!(arc_color(0.0, 5.0), "#0a6b4a");
        assert_eq!(arc_color(5.0, 5.0), "#1b3fd6");
        assert_eq!(usd_parts(50.0), (50.0, 0));
        assert_eq!(usd_parts(955e9), (955.0, 3));
        assert_eq!(usd_parts(999_900.0), (1.0, 2));
        assert_eq!(usd_parts(3_200.0), (3.2, 1));
        assert_eq!(stops_of(5.0, 2.0, 1.0), 4.0);
    }
}
