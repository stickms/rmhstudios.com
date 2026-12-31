//! The temple's sound (`lib/temple-of-joy/audio.ts`): the recorded soundtrack and its two stings, and the cues made on
//! the spot, soft sines and triangles of one scale.

use kit::sound::{Sound, To, Wave};

pub const TRACKS: &[&str] =
    &["/music/temple-of-joy/soundtrack/1.mp3", "/music/temple-of-joy/soundtrack/2.mp3"];
pub const CLICK: &str = "/music/temple-of-joy/sfx/click.mp3";
pub const TROPHY: &str = "/music/temple-of-joy/sfx/achievement.mp3";

/// A just-intoned pentatonic on C: any two sound well together.
const SCALE: [f64; 10] = [261.63, 293.66, 329.63, 392.0, 440.0, 523.25, 587.33, 659.25, 783.99, 880.0];

/// Scale degrees, shape, seconds, gain.
fn tone(name: &str) -> Option<(&'static [usize], Wave, f64, f64)> {
    use Wave::{Sine, Triangle};
    Some(match name {
        "purchase" => (&[3, 5], Sine, 0.18, 0.16),
        "purchaseBig" => (&[0, 4, 7], Sine, 0.42, 0.18),
        "blessing" => (&[4, 7, 9], Triangle, 0.5, 0.15),
        "halo" => (&[5, 7, 9, 12], Sine, 0.7, 0.22),
        "haloAppear" => (&[9, 12], Sine, 0.5, 0.1),
        "haloMiss" => (&[4, 2], Sine, 0.35, 0.07),
        "strike" => (&[0, 2], Triangle, 0.3, 0.2),
        "sow" => (&[2], Sine, 0.12, 0.1),
        "harvest" => (&[4, 7], Sine, 0.24, 0.14),
        "discover" => (&[7, 11, 14], Triangle, 0.8, 0.16),
        "choir" => (&[0, 4, 7, 11], Sine, 1.1, 0.13),
        "trade" => (&[5, 7], Triangle, 0.15, 0.12),
        "prayer" => (&[7, 9, 12, 16], Sine, 1.0, 0.15),
        "backfire" => (&[3, 1, 0], Triangle, 0.6, 0.14),
        "manna" => (&[9, 12], Sine, 0.6, 0.13),
        "level" => (&[4, 7, 12], Sine, 0.55, 0.16),
        "ascend" => (&[0, 4, 7, 12, 16], Sine, 2.2, 0.2),
        "tab" => (&[7], Sine, 0.06, 0.05),
        "tick" => (&[9], Sine, 0.05, 0.045),
        "refuse" => (&[1], Triangle, 0.12, 0.06),
        _ => return None,
    })
}

/// The notes of a cue at the effects slider's `volume` (above 0), each a little after the one before.
pub fn cue(name: &str, volume: f64) -> Vec<Sound> {
    let Some((degrees, wave, secs, gain)) = tone(name) else { return Vec::new() };
    degrees
        .iter()
        .enumerate()
        .map(|(i, &degree)| {
            // Past the top of the scale it goes up an octave.
            let octave = if degree >= SCALE.len() { 2.0 } else { 1.0 };
            let hz = SCALE[degree % SCALE.len()] * octave;
            let quiet = 0.0001 * volume;
            Sound {
                wave,
                at: i as f64 * 0.028,
                secs: secs + 0.02,
                pitch: vec![(0.0, hz, To::Set)],
                gain: vec![(0.0, quiet, To::Set), (0.012, gain * volume, To::Curve), (secs, quiet, To::Curve)],
                filter: None,
            }
        })
        .collect()
}
