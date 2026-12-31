//! `math/scene.ts`: what the instrument's screen draws for each of its modules.

use super::signal::{alias_frequency, bits_per_minute, chance_threshold, thermal_noise_vrms};
use super::{fixed, kalman, round};

pub const SCOPE_POINTS: usize = 240;

#[derive(Clone, Copy, PartialEq)]
pub enum Module {
    Itr,
    Nyq,
    Noise,
    Chance,
    Dec,
}

#[derive(Clone, Copy)]
pub struct Params {
    pub targets: f64,
    pub accuracy: f64,
    pub secs: f64,
    pub fs: f64,
    pub f: f64,
    /// Resistance in kΩ, temperature in K, bandwidth in kHz.
    pub r: f64,
    pub temp: f64,
    pub bw: f64,
    pub trials: f64,
    pub classes: f64,
    pub units: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            targets: 4.0,
            accuracy: 0.85,
            secs: 3.0,
            fs: 30.0,
            f: 7.0,
            r: 100.0,
            temp: 310.0,
            bw: 10.0,
            trials: 60.0,
            classes: 2.0,
            units: 32.0,
        }
    }
}

pub struct Scene {
    pub x_unit: &'static str,
    pub y_unit: &'static str,
    /// Where along x, 0 to 1, and its label.
    pub x_ticks: Vec<(f64, String)>,
    /// The trace the waterfall keeps, 0 to 1 a point.
    pub main: Vec<f32>,
    /// A second trace drawn dashed.
    pub reference: Option<Vec<f32>>,
    pub cursors: Vec<(f64, String)>,
}

fn grid(f: impl Fn(f64) -> f64) -> Vec<f32> {
    (0..SCOPE_POINTS).map(|i| f(i as f64 / (SCOPE_POINTS - 1) as f64).clamp(0.0, 1.0) as f32).collect()
}

fn stick(centre: f64, width: f64) -> impl Fn(f64) -> f64 {
    move |u| (-((u - centre) / width).powi(2)).exp()
}

fn percent(v: f64) -> String {
    fixed(round(v * 100.0), 0)
}

pub fn build(module: Module, p: &Params) -> Scene {
    let quarters = [0.0, 0.25, 0.5, 0.75, 1.0];
    let spread = [0.0, 5.0, 10.0, 15.0, 20.0];
    match module {
        Module::Itr => {
            let top = bits_per_minute(p.targets, 1.0, p.secs).max(1e-9);
            Scene {
                x_unit: "P",
                y_unit: "bit/min",
                x_ticks: quarters.iter().map(|&at| (at, [&percent(at), "%"].concat())).collect(),
                main: grid(|u| bits_per_minute(p.targets, u, p.secs) / top),
                reference: None,
                cursors: vec![(p.accuracy, ["P ", &percent(p.accuracy), "%"].concat())],
            }
        }
        Module::Nyq => {
            let span = 20.0;
            let alias = alias_frequency(p.f, p.fs);
            let floor = |u: f64| 0.04 + 0.02 * (u * 90.0).sin();
            let tone = stick((p.f / span).min(1.0), 0.006);
            let folded = stick(alias / span, 0.006);
            Scene {
                x_unit: "kHz",
                y_unit: "a.u.",
                x_ticks: spread.iter().map(|&v| (v / span, fixed(v, 0))).collect(),
                main: grid(|u| floor(u) + 0.9 * folded(u)),
                reference: Some(grid(|u| floor(u) + 0.7 * tone(u))),
                cursors: vec![((p.fs / 2.0 / span).min(1.0), "fs/2".to_owned())],
            }
        }
        Module::Noise => {
            let span = 20_000.0;
            let v = |bw: f64| thermal_noise_vrms(p.r * 1e3, p.temp, bw);
            let top = v(span).max(1e-30);
            Scene {
                x_unit: "kHz",
                y_unit: "µV rms",
                x_ticks: spread.iter().map(|&k| (k / 20.0, fixed(k, 0))).collect(),
                main: grid(|u| v(u * span) / top),
                reference: None,
                cursors: vec![((p.bw * 1e3 / span).min(1.0), format!("Δf {} kHz", p.bw))],
            }
        }
        Module::Chance => {
            let (n, k) = (p.trials as u32, p.classes as u32);
            let p0 = 1.0 / p.classes;
            let threshold = chance_threshold(n, k);
            let sd = (p0 * (1.0 - p0) / p.trials).sqrt();
            let lo = (p0 - 4.0 * sd).max(0.0);
            let hi = (threshold + 3.0 * sd).max(p0 + 5.0 * sd).min(1.0);
            let mut logs = vec![0.0; n as usize + 1];
            for i in 1..=n as usize {
                logs[i] = logs[i - 1] + (i as f64).ln();
            }
            let pmf = |accuracy: f64| {
                let right = (round(accuracy * p.trials) as usize).min(n as usize);
                (logs[n as usize] - logs[right] - logs[n as usize - right]
                    + right as f64 * p0.ln()
                    + (n as usize - right) as f64 * (1.0 - p0).ln())
                .exp()
            };
            let raw: Vec<f64> =
                (0..SCOPE_POINTS).map(|i| pmf(lo + i as f64 / (SCOPE_POINTS - 1) as f64 * (hi - lo))).collect();
            let top = raw.iter().copied().fold(1e-12, f64::max);
            let at = |accuracy: f64| (accuracy - lo) / (hi - lo);
            Scene {
                x_unit: "%",
                y_unit: "P(k)",
                x_ticks: (0..5)
                    .map(|i| {
                        let v = lo + (hi - lo) * f64::from(i) / 4.0;
                        (at(v), percent(v))
                    })
                    .collect(),
                main: raw.iter().map(|r| (r / top) as f32).collect(),
                reference: None,
                cursors: vec![
                    (at(p0).clamp(0.0, 1.0), format!("1/{}", p.classes)),
                    (at(threshold).clamp(0.0, 1.0), ["p<.05 ", &fixed(threshold * 100.0, 1), "%"].concat()),
                ],
            }
        }
        Module::Dec => {
            let demo = kalman::demo(3, p.units as usize);
            let top = demo.truth.iter().chain(&demo.decoded).fold(1e-9, |m: f64, v| m.max(v.abs()));
            let trace = |a: &[f64]| {
                grid(|u| 0.5 + a.get(round(u * (a.len() - 1) as f64) as usize).copied().unwrap_or(0.0) / top * 0.45)
            };
            let secs = demo.truth.len() as f64 * kalman::DT;
            Scene {
                x_unit: "s",
                y_unit: "velocity",
                x_ticks: quarters.iter().map(|&u| (u, fixed(u * secs, 0))).collect(),
                main: trace(&demo.decoded),
                reference: Some(trace(&demo.truth)),
                cursors: Vec::new(),
            }
        }
    }
}
