//! The functions WebAssembly has no instruction for. In the browser they are the browser's own, so the wasm carries no
//! copy of them.

macro_rules! math {
    ($($name:ident($($arg:ident),+) => $js:ident;)+) => {$(
        #[inline]
        pub fn $name($($arg: f64),+) -> f64 {
            #[cfg(feature = "hydrate")]
            return js_sys::Math::$js($($arg),+);
            #[cfg(not(feature = "hydrate"))]
            return f64::$name($($arg),+);
        }
    )+};
}

math! {
    sin(x) => sin;
    cos(x) => cos;
    exp(x) => exp;
    ln(x) => log;
    asin(x) => asin;
    acos(x) => acos;
    atan2(y, x) => atan2;
    powf(x, y) => pow;
}

/// `Math.hypot`, without libm's.
#[inline]
pub fn hypot(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

#[inline]
pub fn hypot3(x: f64, y: f64, z: f64) -> f64 {
    (x * x + y * y + z * z).sqrt()
}
