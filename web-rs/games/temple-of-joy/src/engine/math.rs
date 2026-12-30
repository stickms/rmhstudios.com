//! `Math.pow`, `Math.log`, `Math.log10` and `Math.cbrt` to the bit. In the browser they are the browser's own, so this
//! game and React's agree wherever both run. In a plain `cargo test` they are V8's, which is what the traces were
//! played with: fdlibm (Sun Microsystems, 1993), and for `pow` with V8's own parenthesis in the last quotient. Rust's
//! `powf` differs from it in one case in ten.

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

    /// For a base that is not below zero, which is all the temple raises.
    pub fn pow(x: f64, y: f64) -> f64 {
        const DP_H: [f64; 2] = [0.0, bits(0x3fe2_b803_4000_0000)];
        const DP_L: [f64; 2] = [0.0, bits(0x3e4c_fdeb_43cf_d006)];
        const L: [f64; 6] = [
            bits(0x3fe3_3333_3333_3303),
            bits(0x3fdb_6db6_db6f_abff),
            bits(0x3fd5_5555_518f_264d),
            bits(0x3fd1_7460_a91d_4101),
            bits(0x3fcd_864a_93c9_db65),
            bits(0x3fca_7e28_4a45_4eef),
        ];
        const P: [f64; 5] = [
            bits(0x3fc5_5555_5555_553e),
            bits(0xbf66_c16c_16be_bd93),
            bits(0x3f11_566a_af25_de2c),
            bits(0xbebb_bd41_c5d2_6bf1),
            bits(0x3e66_3769_72be_a4d0),
        ];
        const LG2: f64 = bits(0x3fe6_2e42_fefa_39ef);
        const LG2_H: f64 = bits(0x3fe6_2e43_0000_0000);
        const LG2_L: f64 = bits(0xbe20_5c61_0ca8_6c39);
        const OVT: f64 = 8.008_566_259_537_294e-17;
        const CP: f64 = bits(0x3fee_c709_dc3a_03fd);
        const CP_H: f64 = bits(0x3fee_c709_e000_0000);
        const CP_L: f64 = bits(0xbe3e_2fe0_145b_01f5);

        if y == 0.0 {
            return 1.0;
        }
        if x.is_nan() || y.is_nan() || x < 0.0 {
            return f64::NAN;
        }
        if y == 1.0 {
            return x;
        }
        if y == 2.0 {
            return x * x;
        }
        if y == 0.5 {
            return x.sqrt();
        }
        // The huge and the endless: the answer is 0, 1 or endless, and every libm says it alike.
        if x == 0.0 || x == 1.0 || !x.is_finite() || y.abs() > 2_147_483_648.0 {
            return x.powf(y);
        }
        let mut ax = x;
        let mut ix = high(x);
        let mut n: i32 = 0;
        if ix < 0x0010_0000 {
            ax *= bits(0x4340_0000_0000_0000);
            n -= 53;
            ix = high(ax);
        }
        n += (ix >> 20) - 0x3ff;
        let j = ix & 0x000f_ffff;
        ix = j | 0x3ff0_0000;
        let k: usize = if j <= 0x3988e {
            0
        } else if j < 0xbb67a {
            1
        } else {
            n += 1;
            ix -= 0x0010_0000;
            0
        };
        ax = with_high(ax, ix as u32);
        let bp = [1.0, 1.5][k];
        let u = ax - bp;
        let v = 1.0 / (ax + bp);
        let ss = u * v;
        let s_h = with_low(ss, 0);
        let t_h = with_high(0.0, ((ix as u32 >> 1) | 0x2000_0000) + 0x0008_0000 + ((k as u32) << 18));
        let t_l = ax - (t_h - bp);
        let s_l = v * ((u - s_h * t_h) - s_h * t_l);
        let s2 = ss * ss;
        let mut r = s2 * s2 * (L[0] + s2 * (L[1] + s2 * (L[2] + s2 * (L[3] + s2 * (L[4] + s2 * L[5])))));
        r += s_l * (s_h + ss);
        let s2 = s_h * s_h;
        let t_h = with_low(3.0 + s2 + r, 0);
        let t_l = r - ((t_h - 3.0) - s2);
        let u = s_h * t_h;
        let v = s_l * t_h + t_l * ss;
        let p_h = with_low(u + v, 0);
        let p_l = v - (p_h - u);
        let z_h = CP_H * p_h;
        let z_l = CP_L * p_h + p_l * CP + DP_L[k];
        let t = f64::from(n);
        let t1 = with_low(((z_h + z_l) + DP_H[k]) + t, 0);
        let t2 = z_l - (((t1 - t) - DP_H[k]) - z_h);

        let y1 = with_low(y, 0);
        let p_l = (y - y1) * t1 + y * t2;
        let mut p_h = y1 * t1;
        let z = p_l + p_h;
        let j = high(z);
        let i = low(z) as i32;
        if j >= 0x4090_0000 {
            if ((j - 0x4090_0000) | i) != 0 || p_l + OVT > z - p_h {
                return f64::INFINITY;
            }
        } else if (j & 0x7fff_ffff) >= 0x4090_cc00
            && ((((j as u32).wrapping_sub(0xc090_cc00)) | i as u32) != 0 || p_l <= z - p_h)
        {
            return 0.0;
        }
        let i = j & 0x7fff_ffff;
        let mut k = (i >> 20) - 0x3ff;
        let mut n: i32 = 0;
        if i > 0x3fe0_0000 {
            n = j + (0x0010_0000 >> (k + 1));
            k = ((n & 0x7fff_ffff) >> 20) - 0x3ff;
            let t = with_high(0.0, (n & !(0x000f_ffff >> k)) as u32);
            n = ((n & 0x000f_ffff) | 0x0010_0000) >> (20 - k);
            if j < 0 {
                n = -n;
            }
            p_h -= t;
        }
        let t = with_low(p_l + p_h, 0);
        let u = t * LG2_H;
        let v = (p_l - (t - p_h)) * LG2 + t * LG2_L;
        let z = u + v;
        let w = v - (z - u);
        let t = z * z;
        let t1 = z - t * (P[0] + t * (P[1] + t * (P[2] + t * (P[3] + t * P[4]))));
        // V8's parenthesis: fdlibm takes `w + z * w` from the quotient, not from what divides.
        let r = (z * t1) / ((t1 - 2.0) - (w + z * w));
        let z = 1.0 - (r - z);
        let j = high(z) + (n << 20);
        if (j >> 20) > 0 {
            with_high(z, j as u32)
        } else {
            // Below the smallest number with all its digits: in two steps.
            z * f64::from_bits(((1023 + n + 54) as u64) << 52) * f64::from_bits(969 << 52)
        }
    }
}
