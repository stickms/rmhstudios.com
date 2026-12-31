//! `engine/dmath.ts`, the software versions only: the sim is always seeded, so these are what it uses. Never call
//! `f64::sin`, `cos`, `atan2`, `exp`, `powf`, `powi` or `hypot` in the sim. `sqrt`, `floor`, `%` are exact and fine;
//! `Math.round` is `jround`, `Math.min`/`max` differ from Rust only for NaN.
#![allow(clippy::excessive_precision, clippy::unreadable_literal)]

use std::f64::consts::PI;

const PIO2: f64 = PI / 2.0;
const TWO_PI: f64 = 2.0 * PI;
const BIG: f64 = 100000.0;
#[allow(clippy::approx_constant)]
const INV_PIO2: f64 = 6.36619772367581382433e-1;
const P1: f64 = 1.57079632673412561417;
const P1T: f64 = 6.0771005065061922e-11;
const S1: f64 = -1.66666666666666324348e-1;
const S2: f64 = 8.33333333332248946124e-3;
const S3: f64 = -1.98412698298579493134e-4;
const S4: f64 = 2.75573137070700676789e-6;
const S5: f64 = -2.50507602534068634195e-8;
const S6: f64 = 1.58969099521155010221e-10;
const C1: f64 = 4.16666666666666019037e-2;
const C2: f64 = -1.38888888888741095749e-3;
const C3: f64 = 2.48015872894767294178e-5;
const C4: f64 = -2.75573143513906633035e-7;
const C5: f64 = 2.0875723212981748279e-9;
const C6: f64 = -1.13596475577881948265e-11;
const LN2_HI: f64 = 6.9314718036912381649e-1;
const LN2_LO: f64 = 1.9082149292705877e-10;
#[allow(clippy::approx_constant)] // The TypeScript's own digits.
const LOG2E: f64 = 1.4426950408889634;

/// `Math.round`: a half goes up, below zero too.
pub fn jround(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

fn ksin(x: f64) -> f64 {
    let z = x * x;
    let r = S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)));
    x + z * x * (S1 + z * r)
}

fn kcos(x: f64) -> f64 {
    let z = x * x;
    let r = z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))));
    1.0 - (0.5 * z - z * r)
}

fn reduce(mut x: f64) -> (f64, u8) {
    if x > BIG || x < -BIG {
        x %= TWO_PI;
    }
    let n = jround(x * INV_PIO2);
    let y = x - n * P1 - n * P1T;
    (y, (((n % 4.0) + 4.0) % 4.0) as u8)
}

pub fn dsin(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let (y, q) = reduce(x);
    match q {
        0 => ksin(y),
        1 => kcos(y),
        2 => -ksin(y),
        _ => -kcos(y),
    }
}

pub fn dcos(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let (y, q) = reduce(x);
    match q {
        0 => kcos(y),
        1 => -ksin(y),
        2 => -kcos(y),
        _ => ksin(y),
    }
}

fn satan(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    let neg = x < 0.0;
    let mut a = if neg { -x } else { x };
    if a == f64::INFINITY {
        return if neg { -PIO2 } else { PIO2 };
    }
    let inv = a > 1.0;
    if inv {
        a = 1.0 / a;
    }
    let mut y = a / (1.0 + 0.28125 * a * a);
    for _ in 0..3 {
        let t = dsin(y) / dcos(y);
        y += (a - t) / (1.0 + a * t);
    }
    if inv {
        y = PIO2 - y;
    }
    if neg { -y } else { y }
}

pub fn datan2(y: f64, x: f64) -> f64 {
    if y.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        if y == 0.0 {
            let y_neg = y.is_sign_negative();
            return if x.is_sign_negative() {
                if y_neg { -PI } else { PI }
            } else if y_neg {
                -0.0
            } else {
                0.0
            };
        }
        return if y > 0.0 { PIO2 } else { -PIO2 };
    }
    if y == 0.0 {
        return if x > 0.0 {
            y
        } else if y.is_sign_negative() {
            -PI
        } else {
            PI
        };
    }
    let a = satan(y / x);
    if x > 0.0 {
        a
    } else if y >= 0.0 {
        a + PI
    } else {
        a - PI
    }
}

pub fn dexp(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k = jround(x * LOG2E);
    let r = x - k * LN2_HI - k * LN2_LO;
    let mut inv_fact = [0.0; 17];
    let mut f = 1.0;
    for (i, slot) in inv_fact.iter_mut().enumerate() {
        if i > 0 {
            f *= i as f64;
        }
        *slot = 1.0 / f;
    }
    let mut p = inv_fact[16];
    for i in (0..16).rev() {
        p = p * r + inv_fact[i];
    }
    let mut n = k as i64;
    while n > 0 {
        p *= 2.0;
        n -= 1;
    }
    while n < 0 {
        p *= 0.5;
        n += 1;
    }
    p
}

/// Integer exponents up to 64; anything else is `powf`, as in the TypeScript (check before relying on it).
pub fn dpow(b: f64, e: f64) -> f64 {
    if e.fract() != 0.0 || !(-64.0..=64.0).contains(&e) {
        return b.powf(e);
    }
    let mut r = 1.0;
    let mut base = b;
    let mut n = e.abs() as u32;
    while n > 0 {
        if n & 1 == 1 {
            r *= base;
        }
        base *= base;
        n >>= 1;
    }
    if e < 0.0 { 1.0 / r } else { r }
}

pub fn dhypot(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

pub fn dsq(x: f64) -> f64 {
    x * x
}
