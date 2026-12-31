//! The curves an animation can follow, as the game defines them.

use std::f64::consts::PI;

use kit::names;

names!(Kind {
    Linear = "linear",
    Accel = "accel",
    Deaccel = "deaccel",
    Spline = "spline",
    Pulse = "pulse",
    Flicker = "flicker",
    Gain = "gain",
    Bias = "bias",
    Bounce = "bounce",
});

const KINDS: [Kind; 9] = [
    Kind::Linear,
    Kind::Accel,
    Kind::Deaccel,
    Kind::Spline,
    Kind::Pulse,
    Kind::Flicker,
    Kind::Gain,
    Kind::Bias,
    Kind::Bounce,
];

impl Kind {
    pub fn named(name: &str) -> Option<Self> {
        KINDS.into_iter().find(|kind| kind.word().eq_ignore_ascii_case(name))
    }
    /// Whether a number follows its name in a script.
    pub fn has_param(self) -> bool {
        matches!(self, Self::Pulse | Self::Flicker | Self::Gain | Self::Bias)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub kind: Kind,
    /// How often a pulse beats, how often a flicker is on, or what the gain or bias is. 0 for the others.
    pub param: f64,
}

fn bias(t: f64, b: f64) -> f64 {
    if b <= 0.0 {
        0.0
    } else if b >= 1.0 {
        1.0
    } else {
        t.powf(b.ln() / 0.5_f64.ln())
    }
}

fn gain(t: f64, g: f64) -> f64 {
    if t < 0.5 { bias(2.0 * t, 1.0 - g) / 2.0 } else { 1.0 - bias(2.0 - 2.0 * t, 1.0 - g) / 2.0 }
}

/// A number from 0 to 1 that looks like chance and is the same on every run.
fn chance(n: f64) -> f64 {
    let x = (n * 12.9898).sin() * 43758.5453;
    x - x.floor()
}

impl Curve {
    /// How far from the first value to the last an animation is when `t` of its time is over, both to 1. A flicker is
    /// at one or the other, and draws anew in every `frame`; `seed` keeps two of them apart.
    pub fn weight(self, t: f64, frame: f64, seed: f64) -> f64 {
        let x = t.clamp(0.0, 1.0);
        let square = |x: f64| x * x;
        match self.kind {
            Kind::Linear => x,
            Kind::Accel => square(x),
            Kind::Deaccel => x.sqrt(),
            Kind::Spline => x * x * (3.0 - 2.0 * x),
            // Beats of a cosine that end on the last value.
            Kind::Pulse => square((PI * (self.param + 0.5) * x).sin()),
            Kind::Flicker => f64::from(x >= 1.0 || chance(frame + seed) < self.param),
            // It falls onto the last value and springs off it a few times.
            Kind::Bounce => {
                const WIDE: f64 = 2.75;
                if x < 1.0 / WIDE {
                    7.5625 * x * x
                } else if x < 2.0 / WIDE {
                    7.5625 * square(x - 1.5 / WIDE) + 0.75
                } else if x < 2.5 / WIDE {
                    7.5625 * square(x - 2.25 / WIDE) + 0.9375
                } else {
                    7.5625 * square(x - 2.625 / WIDE) + 0.984375
                }
            }
            Kind::Gain => gain(x, self.param),
            Kind::Bias => bias(x, self.param),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_curve_goes_from_one_end_to_the_other() {
        for kind in KINDS {
            let curve = Curve { kind, param: if kind == Kind::Pulse { 3.0 } else { 0.3 } };
            let at = |t| curve.weight(t, 0.0, 0.0);
            assert!((at(1.0) - 1.0).abs() < 1e-9 && at(5.0) == at(1.0), "{kind:?}");
            // A flicker may be on from the first frame.
            assert!(at(0.0).abs() < 1e-9 && at(-1.0) == at(0.0) || kind == Kind::Flicker, "{kind:?}");
        }
    }

    #[test]
    fn a_pulse_beats_as_often_as_it_is_told() {
        let curve = Curve { kind: Kind::Pulse, param: 3.0 };
        let all: Vec<_> = (0..=1000).map(|i| curve.weight(f64::from(i) / 1000.0, 0.0, 0.0)).collect();
        assert_eq!(all.windows(3).filter(|w| w[1] > w[0] && w[1] >= w[2]).count(), 3);
    }
}
