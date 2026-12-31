//! Sums as script does them, to the last bit: two players race on one seed, and one of them may have the React page.

pub use browsers::{cos, sin};

/// `Math.hypot`, as V8 adds it up.
pub fn hypot<const N: usize>(parts: [f64; N]) -> f64 {
    let most = parts.iter().fold(0.0, |most: f64, part| most.max(part.abs()));
    if most == 0.0 {
        return 0.0;
    }
    let (mut sum, mut lost) = (0.0, 0.0);
    for part in parts {
        let n = part.abs() / most;
        let next = n * n - lost;
        let more = sum + next;
        lost = (more - sum) - next;
        sum = more;
    }
    sum.sqrt() * most
}

/// The browser's own, so that this page and React's agree in every one of them.
#[cfg(target_arch = "wasm32")]
mod browsers {
    pub fn sin(x: f64) -> f64 {
        js_sys::Math::sin(x)
    }
    pub fn cos(x: f64) -> f64 {
        js_sys::Math::cos(x)
    }
}

/// Node's, for the tests: fdlibm's (© 1993 Sun Microsystems, freely granted), for |x| below 800,000. The machine's own
/// differ from it in the last bit of 3 in 100.
#[cfg(not(target_arch = "wasm32"))]
mod browsers {
    use std::f64::consts::FRAC_PI_2;

    fn high(x: f64) -> u32 {
        (x.to_bits() >> 32) as u32 & 0x7fff_ffff
    }

    /// Which quarter turn `x` is in, and what is over, in two parts.
    fn quarter(x: f64) -> (i32, f64, f64) {
        const PART_1: f64 = f64::from_bits(0x3ff9_21fb_5440_0000);
        const REST_1: f64 = f64::from_bits(0x3dd0_b461_1a62_6331);
        const PART_2: f64 = f64::from_bits(0x3dd0_b461_1a60_0000);
        const REST_2: f64 = f64::from_bits(0x3ba3_198a_2e03_7073);
        const PART_3: f64 = f64::from_bits(0x3ba3_198a_2e00_0000);
        const REST_3: f64 = f64::from_bits(0x397b_839a_2520_49c1);
        if high(x) <= 0x3fe9_21fb {
            return (0, x, 0.0);
        }
        let t = x.abs();
        let n = (t * f64::from_bits(0x3fe4_5f30_6dc9_c883) + 0.5) as i32;
        let by = f64::from(n);
        let mut r = t - by * PART_1;
        let mut w = by * REST_1;
        let mut y = r - w;
        let near = n >= 32 || high(t) == high(by * FRAC_PI_2);
        let size = |v: f64| (high(v) >> 20) as i32;
        if near && size(t) - size(y) > 16 {
            let had = r;
            w = by * PART_2;
            r = had - w;
            w = by * REST_2 - ((had - r) - w);
            y = r - w;
            if size(t) - size(y) > 49 {
                let had = r;
                w = by * PART_3;
                r = had - w;
                w = by * REST_3 - ((had - r) - w);
                y = r - w;
            }
        }
        let rest = (r - y) - w;
        if x < 0.0 { (-n, -y, -rest) } else { (n, y, rest) }
    }

    fn sine(x: f64, y: f64, whole: bool) -> f64 {
        const S: [u64; 6] = [
            0xbfc5_5555_5555_5549,
            0x3f81_1111_1110_f8a6,
            0xbf2a_01a0_19c1_61d5,
            0x3ec7_1de3_57b1_fe7d,
            0xbe5a_e5e6_8a2b_9ceb,
            0x3de5_d93a_5acf_d57c,
        ];
        let s = S.map(f64::from_bits);
        if high(x) < 0x3e40_0000 {
            return x;
        }
        let z = x * x;
        let v = z * x;
        let r = s[1] + z * (s[2] + z * (s[3] + z * (s[4] + z * s[5])));
        if whole { x + v * (s[0] + z * r) } else { x - ((z * (0.5 * y - v * r) - y) - v * s[0]) }
    }

    fn cosine(x: f64, y: f64) -> f64 {
        const C: [u64; 6] = [
            0x3fa5_5555_5555_554c,
            0xbf56_c16c_16c1_5177,
            0x3efa_01a0_19cb_1590,
            0xbe92_7e4f_809c_52ad,
            0x3e21_ee9e_bdb4_b1c4,
            0xbda8_fae9_be88_38d4,
        ];
        let c = C.map(f64::from_bits);
        let ix = high(x);
        if ix < 0x3e40_0000 {
            return 1.0;
        }
        let z = x * x;
        let r = z * (c[0] + z * (c[1] + z * (c[2] + z * (c[3] + z * (c[4] + z * c[5])))));
        if ix < 0x3fd3_3333 {
            return 1.0 - (0.5 * z - (z * r - x * y));
        }
        let q = if ix > 0x3fe9_0000 { 0.28125 } else { f64::from_bits(u64::from(ix - 0x0020_0000) << 32) };
        let half = 0.5 * z - q;
        (1.0 - q) - (half - (z * r - x * y))
    }

    pub fn sin(x: f64) -> f64 {
        let (n, y, rest) = quarter(x);
        let whole = high(x) <= 0x3fe9_21fb;
        match n & 3 {
            0 => sine(y, rest, whole),
            1 => cosine(y, rest),
            2 => -sine(y, rest, false),
            _ => -cosine(y, rest),
        }
    }

    pub fn cos(x: f64) -> f64 {
        let (n, y, rest) = quarter(x);
        match n & 3 {
            0 => cosine(y, rest),
            1 => -sine(y, rest, false),
            2 => -cosine(y, rest),
            _ => sine(y, rest, false),
        }
    }
}
