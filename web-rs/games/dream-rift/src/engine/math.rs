//! Sums as V8 does them: its sine, cosine and arctangent are fdlibm's, and `Math.hypot` is its own.

pub const PI: f64 = std::f64::consts::PI;
pub const TAU: f64 = PI * 2.0;

// fdlibm's own order of additions, which the `libm` crate (musl's) changed: it differs in the last bit, and a bullet's
// path with it. The angles here stay far below 2^19 quarter turns, so the reduction for huge ones is not written out.

const PIO2_1: f64 = f64::from_bits(0x3FF9_21FB_5440_0000);
const PIO2_1T: f64 = f64::from_bits(0x3DD0_B461_1A62_6331);
const PIO2_2: f64 = f64::from_bits(0x3DD0_B461_1A60_0000);
const PIO2_2T: f64 = f64::from_bits(0x3BA3_198A_2E03_7073);
const PIO2_3: f64 = f64::from_bits(0x3BA3_198A_2E00_0000);
const PIO2_3T: f64 = f64::from_bits(0x397B_839A_2520_49C1);
const INV_PIO2: f64 = f64::from_bits(0x3FE4_5F30_6DC9_C883);

fn high(x: f64) -> i32 {
    (x.to_bits() >> 32) as i32
}

fn kernel_sin(x: f64, y: f64, tail: bool) -> f64 {
    const S: [u64; 6] = [
        0xBFC5_5555_5555_5549,
        0x3F81_1111_1110_F8A6,
        0xBF2A_01A0_19C1_61D5,
        0x3EC7_1DE3_57B1_FE7D,
        0xBE5A_E5E6_8A2B_9CEB,
        0x3DE5_D93A_5ACF_D57C,
    ];
    let [s1, s2, s3, s4, s5, s6] = S.map(f64::from_bits);
    if high(x) & 0x7fff_ffff < 0x3e40_0000 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = s2 + z * (s3 + z * (s4 + z * (s5 + z * s6)));
    if tail { x - ((z * (0.5 * y - v * r) - y) - v * s1) } else { x + v * (s1 + z * r) }
}

fn kernel_cos(x: f64, y: f64) -> f64 {
    const C: [u64; 6] = [
        0x3FA5_5555_5555_554C,
        0xBF56_C16C_16C1_5177,
        0x3EFA_01A0_19CB_1590,
        0xBE92_7E4F_809C_52AD,
        0x3E21_EE9E_BDB4_B1C4,
        0xBDA8_FAE9_BE88_38D4,
    ];
    let [c1, c2, c3, c4, c5, c6] = C.map(f64::from_bits);
    let ix = high(x) & 0x7fff_ffff;
    if ix < 0x3e40_0000 {
        return 1.0;
    }
    let z = x * x;
    let r = z * (c1 + z * (c2 + z * (c3 + z * (c4 + z * (c5 + z * c6)))));
    if ix < 0x3fd3_3333 {
        return 1.0 - (0.5 * z - (z * r - x * y));
    }
    let q = if ix > 0x3fe9_0000 { 0.28125 } else { f64::from_bits(((ix - 0x0020_0000) as u64) << 32) };
    let half = 0.5 * z - q;
    (1.0 - q) - (half - (z * r - x * y))
}

/// `x` as a number of quarter turns and what is left over, in two parts.
fn reduce(x: f64) -> (i32, f64, f64) {
    let hx = high(x);
    let ix = hx & 0x7fff_ffff;
    if ix < 0x4002_d97c {
        let sign = if hx > 0 { 1.0 } else { -1.0 };
        let mut z = x - sign * PIO2_1;
        let mut tail = PIO2_1T;
        if ix == 0x3ff9_21fb {
            z -= sign * PIO2_2;
            tail = PIO2_2T;
        }
        let y0 = z - sign * tail;
        return (sign as i32, y0, (z - y0) - sign * tail);
    }
    let t = x.abs();
    let n = (t * INV_PIO2 + 0.5) as i32;
    let f = f64::from(n);
    let mut r = t - f * PIO2_1;
    let mut w = f * PIO2_1T;
    let j = ix >> 20;
    let mut y0 = r - w;
    let lost = |y: f64| j - ((high(y) >> 20) & 0x7ff);
    if lost(y0) > 16 {
        let t = r;
        w = f * PIO2_2;
        r = t - w;
        w = f * PIO2_2T - ((t - r) - w);
        y0 = r - w;
        if lost(y0) > 49 {
            let t = r;
            w = f * PIO2_3;
            r = t - w;
            w = f * PIO2_3T - ((t - r) - w);
            y0 = r - w;
        }
    }
    let y1 = (r - y0) - w;
    if hx < 0 { (-n, -y0, -y1) } else { (n, y0, y1) }
}

pub fn sin(x: f64) -> f64 {
    let ix = high(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return kernel_sin(x, 0.0, false);
    }
    if ix >= 0x7ff0_0000 {
        return f64::NAN;
    }
    let (n, y0, y1) = reduce(x);
    match n & 3 {
        0 => kernel_sin(y0, y1, true),
        1 => kernel_cos(y0, y1),
        2 => -kernel_sin(y0, y1, true),
        _ => -kernel_cos(y0, y1),
    }
}

pub fn cos(x: f64) -> f64 {
    let ix = high(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return kernel_cos(x, 0.0);
    }
    if ix >= 0x7ff0_0000 {
        return f64::NAN;
    }
    let (n, y0, y1) = reduce(x);
    match n & 3 {
        0 => kernel_cos(y0, y1),
        1 => -kernel_sin(y0, y1, true),
        2 => -kernel_cos(y0, y1),
        _ => kernel_sin(y0, y1, true),
    }
}

pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

/// `Math.hypot` of two: scaled by the larger, the squares added with their error carried.
pub fn hypot(x: f64, y: f64) -> f64 {
    let (x, y) = (x.abs(), y.abs());
    let max = x.max(y);
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut lost) = (0.0f64, 0.0f64);
    for n in [x / max, y / max] {
        let summand = n * n - lost;
        let next = sum + summand;
        lost = (next - sum) - summand;
        sum = next;
    }
    sum.sqrt() * max
}

/// `Math.round`.
pub fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `Math.floor` of a number that is a count.
pub fn floor(x: f64) -> f64 {
    x.floor()
}

pub fn clamp(x: f64, low: f64, high: f64) -> f64 {
    x.max(low).min(high)
}
