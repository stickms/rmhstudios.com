//! `Math.pow`, `Math.log`, `Math.log10` and `Math.cbrt` to the bit. In the browser they are the browser's own, so this
//! game and React's agree wherever both run. In a plain `cargo test` they are those of the V8 in `.nvmrc`'s Node,
//! which plays the traces: the logarithms and the cube root are fdlibm's (Sun Microsystems, 1993), `pow` is `powf`.

#[cfg(target_arch = "wasm32")]
pub use script::{cbrt, ln, log10, pow};
#[cfg(not(target_arch = "wasm32"))]
pub use v8::{cbrt, ln, log10, pow};

#[cfg(target_arch = "wasm32")]
mod script {
    pub fn pow(x: f64, y: f64) -> f64 {
        js_sys::Math::pow(x, y)
    }
    pub fn ln(x: f64) -> f64 {
        js_sys::Math::log(x)
    }
    pub fn log10(x: f64) -> f64 {
        js_sys::Math::log10(x)
    }
    pub fn cbrt(x: f64) -> f64 {
        js_sys::Math::cbrt(x)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod v8 {
    fn high(x: f64) -> i32 {
        (x.to_bits() >> 32) as i32
    }
    fn low(x: f64) -> u32 {
        x.to_bits() as u32
    }
    fn with_high(x: f64, high: u32) -> f64 {
        f64::from_bits((x.to_bits() & 0xffff_ffff) | (u64::from(high) << 32))
    }
    fn with_low(x: f64, low: u32) -> f64 {
        f64::from_bits((x.to_bits() & 0xffff_ffff_0000_0000) | u64::from(low))
    }
    const fn bits(b: u64) -> f64 {
        f64::from_bits(b)
    }

    const TWO54: f64 = bits(0x4350_0000_0000_0000);
    const LN2_HI: f64 = bits(0x3fe6_2e42_fee0_0000);
    const LN2_LO: f64 = bits(0x3dea_39ef_3579_3c76);
    const LG: [f64; 7] = [
        bits(0x3fe5_5555_5555_5593),
        bits(0x3fd9_9999_9997_fa04),
        bits(0x3fd2_4924_9422_9359),
        bits(0x3fcc_71c5_1d8e_78af),
        bits(0x3fc7_4664_96cb_03de),
        bits(0x3fc3_9a09_d078_c69f),
        bits(0x3fc2_f112_df3e_5244),
    ];

    pub fn ln(mut x: f64) -> f64 {
        let mut hx = high(x);
        let lx = low(x);
        let mut k: i32 = 0;
        if hx < 0x0010_0000 {
            if ((hx & 0x7fff_ffff) as u32 | lx) == 0 {
                return f64::NEG_INFINITY;
            }
            if hx < 0 {
                return f64::NAN;
            }
            k -= 54;
            x *= TWO54;
            hx = high(x);
        }
        if hx >= 0x7ff0_0000 {
            return x + x;
        }
        k += (hx >> 20) - 1023;
        hx &= 0x000f_ffff;
        let mut i = (hx + 0x95f64) & 0x10_0000;
        x = with_high(x, (hx | (i ^ 0x3ff0_0000)) as u32);
        k += i >> 20;
        let f = x - 1.0;
        let dk = f64::from(k);
        if (0x000f_ffff & (2 + hx)) < 3 {
            if f == 0.0 {
                return if k == 0 { 0.0 } else { dk * LN2_HI + dk * LN2_LO };
            }
            let r = f * f * (0.5 - 0.333_333_333_333_333_3 * f);
            return if k == 0 { f - r } else { dk * LN2_HI - ((r - dk * LN2_LO) - f) };
        }
        let s = f / (2.0 + f);
        let z = s * s;
        i = hx - 0x6147a;
        let w = z * z;
        let j = 0x6b851 - hx;
        let t1 = w * (LG[1] + w * (LG[3] + w * LG[5]));
        let t2 = z * (LG[0] + w * (LG[2] + w * (LG[4] + w * LG[6])));
        i |= j;
        let r = t2 + t1;
        if i > 0 {
            let hfsq = 0.5 * f * f;
            if k == 0 {
                f - (hfsq - s * (hfsq + r))
            } else {
                dk * LN2_HI - ((hfsq - (s * (hfsq + r) + dk * LN2_LO)) - f)
            }
        } else if k == 0 {
            f - s * (f - r)
        } else {
            dk * LN2_HI - ((s * (f - r) - dk * LN2_LO) - f)
        }
    }

    pub fn log10(mut x: f64) -> f64 {
        const IVLN10: f64 = bits(0x3fdb_cb7b_1526_e50e);
        const LOG10_2HI: f64 = bits(0x3fd3_4413_509f_6000);
        const LOG10_2LO: f64 = bits(0x3d59_fef3_11f1_2b36);
        let mut hx = high(x);
        let lx = low(x);
        let mut k: i32 = 0;
        if hx < 0x0010_0000 {
            if ((hx & 0x7fff_ffff) as u32 | lx) == 0 {
                return f64::NEG_INFINITY;
            }
            if hx < 0 {
                return f64::NAN;
            }
            k -= 54;
            x *= TWO54;
            hx = high(x);
        }
        if hx >= 0x7ff0_0000 {
            return x + x;
        }
        if hx == 0x3ff0_0000 && lx == 0 {
            return 0.0;
        }
        k += (hx >> 20) - 1023;
        let i = ((k as u32) >> 31) as i32;
        hx = (hx & 0x000f_ffff) | ((0x3ff - i) << 20);
        let y = f64::from(k + i);
        x = with_low(with_high(x, hx as u32), lx);
        let z = y * LOG10_2LO + IVLN10 * ln(x);
        z + y * LOG10_2HI
    }

    pub fn cbrt(x: f64) -> f64 {
        const B1: u32 = 715_094_163;
        const B2: u32 = 696_219_795;
        const P: [f64; 5] = [
            bits(0x3ffe_03e6_0f61_e692),
            bits(0xbffe_28e0_92f0_2420),
            bits(0x3ff9_f160_4a49_d6c2),
            bits(0xbfe8_44cb_bee7_51d9),
            bits(0x3fc2_b000_d4e4_edd7),
        ];
        let mut hx = high(x);
        let sign = (hx as u32) & 0x8000_0000;
        hx ^= sign as i32;
        if hx >= 0x7ff0_0000 {
            return x + x;
        }
        let mut t = if hx < 0x0010_0000 {
            if (hx as u32 | low(x)) == 0 {
                return x;
            }
            let t = bits(0x4350_0000_0000_0000) * x;
            let h = high(t) as u32;
            f64::from_bits(u64::from(sign | ((h & 0x7fff_ffff) / 3 + B2)) << 32)
        } else {
            f64::from_bits(u64::from(sign | (hx as u32 / 3 + B1)) << 32)
        };
        let r = (t * t) * (t / x);
        t *= (P[0] + r * (P[1] + r * P[2])) + ((r * r) * r) * (P[3] + r * P[4]);
        t = f64::from_bits((t.to_bits().wrapping_add(0x8000_0000)) & 0xffff_ffff_c000_0000);
        let s = t * t;
        let mut r = x / s;
        let w = t + t;
        r = (r - t) / (w + r);
        t + t * r
    }

    /// V8 answers `Math.pow` with a correctly rounded `pow`, which the C library's also is, for all that was tried
    /// (20,000 pairs on Node 26).
    pub fn pow(x: f64, y: f64) -> f64 {
        x.powf(y)
    }
}
