//! The sums as V8 does them, so that a run in Rust is the run in TypeScript to the last bit. Its arc tangent is
//! fdlibm's, which `libm` has. Its sine and cosine are fdlibm's too, but `libm`'s add their terms in another order
//! and differ in the last bit one time in a hundred, so those two are written out here.

// fdlibm's constants as it writes them.
#![allow(clippy::excessive_precision, clippy::approx_constant)]

pub use libm::{atan2, pow};

const INV_PIO2: f64 = 6.366_197_723_675_813_824_33e-1;
/// π/2 in three parts, and what each leaves out.
const PIO2: [(f64, f64); 3] = [
    (1.570_796_326_734_125_614_17, 6.077_100_506_506_192_249_32e-11),
    (6.077_100_506_303_965_976_60e-11, 2.022_266_248_795_950_631_54e-21),
    (2.022_266_248_711_166_455_80e-21, 8.478_427_660_368_899_569_97e-32),
];

fn high(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32 & 0x7fff_ffff
}

/// `x` as `n` quarter turns and a rest in two parts (`__ieee754_rem_pio2`, up to 2^19 quarter turns).
fn reduce(x: f64) -> (i32, f64, f64) {
    let ix = high(x);
    let t = x.abs();
    let (n, y0, y1) = if ix < 0x4002_d97c {
        let (mut z, mut tail) = (t - PIO2[0].0, PIO2[0].1);
        // Near π/2 itself more bits are needed.
        if ix == 0x3ff9_21fb {
            z -= PIO2[1].0;
            tail = PIO2[1].1;
        }
        let y0 = z - tail;
        (1, y0, (z - y0) - tail)
    } else {
        let n = (t * INV_PIO2 + 0.5) as i32;
        let turns = f64::from(n);
        let mut r = t - turns * PIO2[0].0;
        let mut w = turns * PIO2[0].1;
        let mut y0 = r - w;
        if !(n < 32 && ix != high(turns * std::f64::consts::FRAC_PI_2)) {
            let j = (ix >> 20) as i32;
            for (round, most) in [(1, 16), (2, 49)] {
                if j - (high(y0) >> 20) as i32 <= most {
                    break;
                }
                let before = r;
                w = turns * PIO2[round].0;
                r = before - w;
                w = turns * PIO2[round].1 - ((before - r) - w);
                y0 = r - w;
            }
        }
        (n, y0, (r - y0) - w)
    };
    if x < 0.0 { (-n, -y0, -y1) } else { (n, y0, y1) }
}

fn kernel_sin(x: f64, y: f64, rest: bool) -> f64 {
    const S: [f64; 6] = [
        -1.666_666_666_666_663_243_48e-1,
        8.333_333_333_322_489_461_24e-3,
        -1.984_126_982_985_794_931_34e-4,
        2.755_731_370_707_006_767_89e-6,
        -2.505_076_025_340_686_341_95e-8,
        1.589_690_995_211_550_102_21e-10,
    ];
    if high(x) < 0x3e40_0000 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = S[1] + z * (S[2] + z * (S[3] + z * (S[4] + z * S[5])));
    if rest { x - ((z * (0.5 * y - v * r) - y) - v * S[0]) } else { x + v * (S[0] + z * r) }
}

fn kernel_cos(x: f64, y: f64) -> f64 {
    const C: [f64; 6] = [
        4.166_666_666_666_660_190_37e-2,
        -1.388_888_888_887_410_957_49e-3,
        2.480_158_728_947_672_941_78e-5,
        -2.755_731_435_139_066_330_35e-7,
        2.087_572_321_298_174_827_90e-9,
        -1.135_964_755_778_819_482_65e-11,
    ];
    let ix = high(x);
    if ix < 0x3e40_0000 {
        return 1.0;
    }
    let z = x * x;
    let r = z * (C[0] + z * (C[1] + z * (C[2] + z * (C[3] + z * (C[4] + z * C[5])))));
    if ix < 0x3fd3_3333 {
        return 1.0 - (0.5 * z - (z * r - x * y));
    }
    let quarter = if ix > 0x3fe9_0000 { 0.281_25 } else { f64::from_bits(u64::from(ix - 0x0020_0000) << 32) };
    let hz = 0.5 * z - quarter;
    (1.0 - quarter) - (hz - (z * r - x * y))
}

/// The sine of `x` turned on by `by` quarter turns.
fn wave(x: f64, by: i32) -> f64 {
    let ix = high(x);
    if ix >= 0x7ff0_0000 {
        return f64::NAN;
    }
    // No angle of the game is this large.
    if ix > 0x4139_21fb {
        return if by == 0 { libm::sin(x) } else { libm::cos(x) };
    }
    let (n, y0, y1) = if ix <= 0x3fe9_21fb { (0, x, 0.0) } else { reduce(x) };
    let quarter = (n + by) & 3;
    let value = if quarter & 1 == 0 { kernel_sin(y0, y1, ix > 0x3fe9_21fb) } else { kernel_cos(y0, y1) };
    if quarter & 2 == 0 { value } else { -value }
}

pub fn sin(x: f64) -> f64 {
    wave(x, 0)
}

pub fn cos(x: f64) -> f64 {
    wave(x, 1)
}

pub const PI: f64 = std::f64::consts::PI;
pub const TAU: f64 = std::f64::consts::PI * 2.0;

/// V8's `Math.hypot` of two.
pub fn hypot(x: f64, y: f64) -> f64 {
    let (a, b) = (x.abs(), y.abs());
    let max = a.max(b);
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0_f64, 0.0_f64);
    for value in [a, b] {
        let n = value / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// `Math.round`.
pub fn round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

pub fn clamp(x: f64, min: f64, max: f64) -> f64 {
    max.min(min.max(x))
}

/// `toFixed(1)` of a number that is not negative: a half of the binary value itself goes up.
pub fn fixed1(x: f64) -> String {
    let floor = (x * 10.0).floor();
    let tenths = if libm::fma(x, 10.0, -(floor + 0.5)) >= 0.0 { floor + 1.0 } else { floor } as i64;
    [&(tenths / 10).to_string(), ".", &(tenths % 10).to_string()].concat()
}

pub fn dist(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let (dx, dy) = (ax - bx, ay - by);
    (dx * dx + dy * dy).sqrt()
}

pub fn norm(x: f64, y: f64) -> (f64, f64) {
    let len = (x * x + y * y).sqrt();
    if len == 0.0 { (0.0, 0.0) } else { (x / len, y / len) }
}

/// Smallest signed difference between two angles.
pub fn angle_diff(a: f64, b: f64) -> f64 {
    let mut d = a - b;
    while d > PI {
        d -= TAU;
    }
    while d < -PI {
        d += TAU;
    }
    d
}
