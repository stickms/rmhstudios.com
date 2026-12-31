//! Sprite sheets: several pictures in one texture, in sequences. The frames of the game's sheets are of any size and
//! length, so a sheet is no grid.

use serde::{Deserialize, Deserializer};

use super::bundle::number;
use crate::named::Named;

/// Left, top, right and bottom, as parts of the texture.
pub type UvRect = [f64; 4];
const WHOLE: UvRect = [0.0, 0.0, 1.0, 1.0];

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Frame {
    pub duration: f64,
    /// One for each channel.
    pub uv: Vec<UvRect>,
}

impl Frame {
    fn rect(&self, channel: usize) -> UvRect {
        self.uv.get(channel).or(self.uv.first()).copied().unwrap_or(WHOLE)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Sequence {
    /// Stays on its last frame, and does not start over.
    pub clamp: bool,
    pub duration: f64,
    pub frames: Vec<Frame>,
}

/// The sequences of a texture by their numbers, lowest first. None at all for one that is not a sheet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet(pub Vec<(f64, Sequence)>);

impl<'de> Deserialize<'de> for Sheet {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let named: Named<Sequence> = Deserialize::deserialize(from)?;
        let mut all: Vec<_> =
            named.0.into_iter().filter_map(|(name, sequence)| Some((number(&name)?, sequence))).collect();
        all.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        Ok(Self(all))
    }
}

impl Sheet {
    pub fn exact(&self, number: f64) -> Option<&Sequence> {
        self.0.iter().find(|(had, _)| *had == number).map(|(_, sequence)| sequence)
    }

    /// The sequence of a number. A system may ask for one the sheet does not have (Aces High draws 0 to 5 from cards
    /// that have only 0). The game shows a sequence there and never the whole sheet, so it is the first.
    pub fn sequence(&self, number: f64) -> Option<&Sequence> {
        self.exact(number).or_else(|| self.0.first().map(|(_, sequence)| sequence))
    }
}

/// How fast a sequence is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// Once in a particle's life.
    Life,
    /// So many frames in a second.
    Frames(f64),
    /// So many times its own speed.
    Rate(f64),
}

/// Two frames, and how far it is from one to the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub first: UvRect,
    pub second: UvRect,
    pub blend: f64,
}

/// What a particle of `age` seconds that lives for `life` shows. None is a texture that is no sheet: all of it is.
pub fn sample(sequence: Option<&Sequence>, age: f64, life: f64, pace: Pace, channel: usize) -> Shown {
    let whole = Shown { first: WHOLE, second: WHOLE, blend: 0.0 };
    let Some(sequence) = sequence else { return whole };
    let frames = &sequence.frames;
    let either = |a: f64, b: f64| if a == 0.0 { b } else { a };
    let sum = || frames.iter().map(|frame| frame.duration).sum();
    let duration = either(if sequence.duration == 0.0 { sum() } else { sequence.duration }, 1.0);
    let time = match pace {
        Pace::Life => (age / life.max(0.001)).max(0.0) * duration,
        Pace::Frames(rate) => age * rate * duration / frames.len() as f64,
        Pace::Rate(rate) => age * rate,
    };
    let clamp = sequence.clamp || pace == Pace::Life;
    let mut left =
        if clamp { time.min(duration - 1e-8).max(0.0) } else { (time % duration + duration) % duration };
    let mut at = 0;
    while at + 1 < frames.len() && left >= frames[at].duration {
        left -= frames[at].duration;
        at += 1;
    }
    let Some(frame) = frames.get(at) else { return whole };
    let next = frames.get(at + 1).unwrap_or(if clamp { frame } else { &frames[0] });
    Shown {
        first: frame.rect(channel),
        second: next.rect(channel),
        blend: (left / frame.duration.max(1e-8)).clamp(0.0, 1.0),
    }
}
