//! `Math.exp` and `Math.pow` with Node's bits, which the damage and accuracy curves need. `tests/combat_traces.rs`
//! compares them.

/// `Math.exp`: fdlibm's, in V8 and in the crate.
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}

/// `Math.pow`: V8 calls the platform's C library, and so does Rust natively. In a browser Rust brings its own, which may
/// differ in the last bit; only the fall-off of damage with range uses it, on the host, and damage is then cut to a
/// whole number.
pub fn pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}
