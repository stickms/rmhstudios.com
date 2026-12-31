//! `Math`: the browser's own in the browser, so that the last digit is the same. A test has Rust's, which may differ in
//! the last digit of `sin`, `log` or a power; the traces therefore hold only what is exact in both.

macro_rules! one {
    ($name:ident, $std:ident, $script:ident) => {
        pub fn $name(x: f64) -> f64 {
            #[cfg(target_arch = "wasm32")]
            return js_sys::Math::$script(x);
            #[cfg(not(target_arch = "wasm32"))]
            x.$std()
        }
    };
}
one!(sin, sin, sin);
one!(cos, cos, cos);
one!(tan, tan, tan);
one!(ln, ln, log);
one!(log10, log10, log10);

pub fn pow(base: f64, power: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Math::pow(base, power);
    // Script says NaN where C says 1.
    #[cfg(not(target_arch = "wasm32"))]
    if power.is_nan() || (base.abs() == 1.0 && power.is_infinite()) { f64::NAN } else { base.powf(power) }
}

/// `Math.round`: a half goes up, below zero too.
pub fn round(x: f64) -> f64 {
    let down = x.floor();
    let out = if x - down >= 0.5 { down + 1.0 } else { down };
    if out == 0.0 && x.is_sign_negative() { -0.0 } else { out }
}
