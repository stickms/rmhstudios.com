//! HDR video to SDR (`hdr.ts`): one lookup table made from the published curves, and the filters that apply it.

use std::fmt::Write as _;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Transfer {
    Pq,
    Hlg,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Info {
    pub transfer: Transfer,
    /// The brightest light in the file, in nits, when it says.
    pub peak: Option<f64>,
}

pub const LUT_NAME: &str = "hdr.cube";
/// HDR's reference white, in nits (BT.2408).
pub const REFERENCE_WHITE: f64 = 203.0;
const DEFAULT_PEAK: f64 = 1000.0;
const LUT_SIZE: usize = 33;

const M1: f64 = 2610.0 / 16384.0;
const M2: f64 = 2523.0 / 4096.0 * 128.0;
const C1: f64 = 3424.0 / 4096.0;
const C2: f64 = 2413.0 / 4096.0 * 32.0;
const C3: f64 = 2392.0 / 4096.0 * 32.0;

pub fn pq_to_nits(signal: f64) -> f64 {
    let p = signal.max(0.0).powf(1.0 / M2);
    10_000.0 * ((p - C1).max(0.0) / (C2 - C3 * p)).powf(1.0 / M1)
}

pub fn nits_to_pq(nits: f64) -> f64 {
    let y = (nits.max(0.0) / 10_000.0).powf(M1);
    ((C1 + C2 * y) / (1.0 + C3 * y)).powf(M2)
}

pub fn hlg_to_scene(signal: f64) -> f64 {
    let a: f64 = 0.178_832_77;
    let b = 1.0 - 4.0 * a;
    let c = 0.5 - a * (4.0 * a).ln();
    if signal <= 0.5 { signal * signal / 3.0 } else { (((signal - c) / a).exp() + b) / 12.0 }
}

/// The BT.2390 roll-off from a display of `peak` nits to one of reference white.
pub fn roll_off(nits: f64, peak: f64) -> f64 {
    if peak <= REFERENCE_WHITE {
        return nits.min(REFERENCE_WHITE);
    }
    let top = nits_to_pq(peak);
    let e = (nits_to_pq(nits) / top).min(1.0);
    let max = nits_to_pq(REFERENCE_WHITE) / top;
    let knee = 1.5 * max - 0.5;
    if e < knee {
        return nits;
    }
    let t = (e - knee) / (1.0 - knee);
    let out = (2.0 * t.powi(3) - 3.0 * t.powi(2) + 1.0) * knee
        + (t.powi(3) - 2.0 * t.powi(2) + t) * (1.0 - knee)
        + (-2.0 * t.powi(3) + 3.0 * t.powi(2)) * max;
    pq_to_nits(out * top)
}

/// A linear BT.709 colour pulled toward grey of the same brightness, just far enough to fit.
fn fit_gamut([r, g, b]: [f64; 3]) -> [f64; 3] {
    let y = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0);
    let mut keep: f64 = 1.0;
    for c in [r, g, b] {
        if c < 0.0 {
            keep = keep.min(y / (y - c));
        } else if c > 1.0 {
            keep = keep.min((1.0 - y) / (c - y));
        }
    }
    [r, g, b].map(|c| y + (c - y) * keep)
}

/// One HDR colour (its signal, each 0 to 1) as the SDR signal that shows it.
pub fn to_sdr(signal: [f64; 3], info: Info) -> [f64; 3] {
    let peak = match info.transfer {
        Transfer::Hlg => 1000.0,
        Transfer::Pq => info.peak.unwrap_or(DEFAULT_PEAK).clamp(REFERENCE_WHITE, 10_000.0),
    };
    let light = match info.transfer {
        Transfer::Pq => signal.map(pq_to_nits),
        Transfer::Hlg => {
            let scene = signal.map(hlg_to_scene);
            let y = 0.2627 * scene[0] + 0.678 * scene[1] + 0.0593 * scene[2];
            let gain = if y > 0.0 { 1000.0 * y.powf(0.2) } else { 0.0 };
            scene.map(|c| c * gain)
        }
    };
    let max = light[0].max(light[1]).max(light[2]);
    let together = if max > 0.0 { roll_off(max, peak) / max } else { 0.0 };
    let [r, g, b] = light.map(|c| (c * together + roll_off(c, peak)) / 2.0 / REFERENCE_WHITE);
    let sdr = fit_gamut([
        1.660491 * r - 0.587641 * g - 0.07285 * b,
        -0.12455 * r + 1.1329 * g - 0.008349 * b,
        -0.018151 * r - 0.100579 * g + 1.11873 * b,
    ]);
    sdr.map(|c| c.clamp(0.0, 1.0).powf(1.0 / 2.2))
}

/// The whole conversion as a `.cube` file, red changing fastest.
pub fn cube(info: Info) -> String {
    let mut out = format!("LUT_3D_SIZE {LUT_SIZE}\n");
    let at = |i: usize| i as f64 / (LUT_SIZE - 1) as f64;
    for b in 0..LUT_SIZE {
        for g in 0..LUT_SIZE {
            for r in 0..LUT_SIZE {
                let [x, y, z] = to_sdr([at(r), at(g), at(b)], info);
                let _ = writeln!(out, "{x:.5} {y:.5} {z:.5}");
            }
        }
    }
    out
}

/// The filters that apply the table, after any crop and resize.
pub fn filters(video: bool) -> Vec<String> {
    let mut out = vec![
        "scale=in_color_matrix=bt2020:flags=bicubic+accurate_rnd+full_chroma_int".to_owned(),
        "format=gbrp10le".to_owned(),
        format!("lut3d=file={LUT_NAME}:interp=tetrahedral"),
    ];
    let end: &[&str] = if video {
        &[
            "scale=out_color_matrix=bt709:out_range=tv:flags=bicubic+accurate_rnd",
            "format=yuv420p",
            "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709",
        ]
    } else {
        &["format=rgb24", "setparams=color_primaries=bt709:color_trc=iec61966-2-1"]
    };
    out.extend(end.iter().map(|s| (*s).to_owned()));
    out
}
