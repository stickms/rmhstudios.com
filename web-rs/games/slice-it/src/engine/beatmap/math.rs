//! JavaScript's sums. In the browser the transcendental ones are script's own `Math`, so that a chart made here has,
//! to the last bit, the numbers `useStartRun` would have had in the same browser. Natively (the tests) they are the
//! system's, which `tests/beatmap.rs` holds against Node's.

macro_rules! math {
    ($($name:ident = $js:ident / $std:ident;)*) => {$(
        #[inline]
        pub fn $name(x: f64) -> f64 {
            #[cfg(target_arch = "wasm32")]
            return js_sys::Math::$js(x);
            #[cfg(not(target_arch = "wasm32"))]
            return x.$std();
        }
    )*};
}

math! {
    sin = sin / sin;
    cos = cos / cos;
    exp = exp / exp;
    expm1 = expm1 / exp_m1;
    ln = log / ln;
    log2 = log2 / log2;
    log1p = log1p / ln_1p;
}

pub fn pow(x: f64, y: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Math::pow(x, y);
    #[cfg(not(target_arch = "wasm32"))]
    return x.powf(y);
}

/// `Math.round`: a half goes up, not away from zero.
pub fn round(x: f64) -> f64 {
    let down = x.floor();
    if x - down >= 0.5 { down + 1.0 } else { down }
}

/// `Number(x.toFixed(digits))`, for `scale` = 10 to the power of `digits`. `toFixed` rounds the number's exact binary
/// value and takes the larger of two as near, so the product's own rounding error has to be had.
pub fn fixed(x: f64, scale: f64) -> f64 {
    let size = x.abs();
    let product = size * scale;
    // Dekker's product: `product + error` is exactly `size * scale`.
    let split = 134_217_729.0 * size;
    let high = split - (split - size);
    let error = (high * scale - product) + (size - high) * scale;
    let down = product.floor();
    let rest = product - down;
    let up = rest > 0.5 || (rest == 0.5 && error >= 0.0);
    let value = if up { down + 1.0 } else { down } / scale;
    if x < 0.0 { -value } else { value }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_as_script_does() {
        assert_eq!((round(-21.5), round(2.5), round(0.499_999_999_999_999_94)), (-21.0, 3.0, 0.0));
        // 1.0625 is a tie and goes up; 1.0005 is just under one and goes down.
        assert_eq!((fixed(1.0625, 1000.0), fixed(1.0005, 1000.0), fixed(0.125, 100.0)), (1.063, 1.0, 0.13));
        assert_eq!(fixed(-1.0625, 1000.0), -1.063);
    }
}
