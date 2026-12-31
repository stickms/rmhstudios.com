//! Sounds made on the spot: an oscillator or noise, a filter, and how pitch and loudness move. A game says what a sound
//! is; `browser::audio` plays it.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Sine,
    Square,
    Saw,
    Triangle,
    Noise,
}

/// How a value gets to the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum To {
    Set,
    Line,
    Curve,
}

/// `(seconds from the sound's start, value, how it gets there)`.
pub type Step = (f64, f64, To);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    Low,
    High,
    Band,
    /// A low-pass or band-pass whose frequency slides from the one given beside it to `to`, with its sharpness `q`.
    Sweep {
        low: bool,
        to: f64,
        q: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub wave: Wave,
    /// Seconds from now.
    pub at: f64,
    pub secs: f64,
    /// Hertz.
    pub pitch: Vec<Step>,
    pub gain: Vec<Step>,
    pub filter: Option<(Filter, f64)>,
}

impl Sound {
    /// A note that dies away.
    pub fn note(wave: Wave, hz: f64, gain: f64, secs: f64) -> Self {
        Self {
            wave,
            at: 0.0,
            secs: secs + 0.02,
            pitch: vec![(0.0, hz, To::Set)],
            gain: vec![(0.0, gain, To::Set), (secs, 0.0001, To::Curve)],
            filter: None,
        }
    }

    /// The note slides to `hz` as it dies.
    pub fn to(mut self, hz: f64) -> Self {
        self.pitch.push((self.secs - 0.02, hz, To::Curve));
        self
    }

    pub fn after(self, secs: f64) -> Self {
        Self { at: self.at + secs, ..self }
    }

    pub fn through(self, filter: Filter, hz: f64) -> Self {
        Self { filter: Some((filter, hz)), ..self }
    }
}
