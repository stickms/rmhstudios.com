//! `graph.ts`'s scheduling, without the nodes: every sound of a render with its time, and the envelopes' shapes.
//!
//! Tone's synths are reproduced note for note: the melodic `PolySynth` of 32 triangle voices, the drum machine's
//! monophonic pads (the MIDI pitch is taken as a frequency in Hz, as Tone does with a number) and sample players.
//! One thing differs: the TypeScript calls the hi-hats' `triggerAttackRelease` with the arguments of a noise synth,
//! so Tone plays them at `velocity` seconds with a pitch of `duration` Hz. Here they sound where the pattern puts
//! them, at 400 Hz (the pad's declared frequency).

use crate::engine::export::{ExportRange, beats_to_seconds};
use crate::engine::midi::flatten_pattern;
use crate::engine::types::*;

pub const MAX_POLYPHONY: usize = 32;

/// A linear attack to the peak, then Tone's exponential decay to `sustain` and release to silence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

/// The melodic synth, `-8` dB.
pub const LEAD: Envelope = Envelope { attack: 0.01, decay: 0.1, sustain: 0.6, release: 0.3 };
pub const LEAD_DB: f64 = -8.0;
/// The metronome and count-in click, `-12` dB.
pub const CLICK: Envelope = Envelope { attack: 0.001, decay: 0.05, sustain: 0.0, release: 0.01 };
pub const CLICK_DB: f64 = -12.0;
/// Hi-hats are `-10` dB.
pub const HAT_DB: f64 = -10.0;

/// Where Tone's exponential ramp of `ramp` seconds is after `t` seconds, from `from` to `to`: an approach with the
/// time constant `ln(ramp+1)/ln(200)` until 90%, then a straight line home.
pub fn approach(from: f64, to: f64, ramp: f64, t: f64) -> f64 {
    if t >= ramp {
        return to;
    }
    let tau = (ramp + 1.0).ln() / 200f64.ln();
    let at = |t: f64| to + (from - to) * (-t / tau).exp();
    let knee = ramp * 0.9;
    if t <= knee { at(t) } else { at(knee) + (to - at(knee)) * (t - knee) / (ramp - knee) }
}

impl Envelope {
    /// The level `t` seconds after the attack, held (not released), for a peak of `peak`.
    pub fn level(&self, peak: f64, t: f64) -> f64 {
        if t <= 0.0 {
            0.0
        } else if t < self.attack {
            peak * t / self.attack
        } else {
            approach(peak, peak * self.sustain, self.decay, t - self.attack)
        }
    }

    /// How long a note held `held` seconds sounds.
    pub fn length(&self, held: f64) -> f64 {
        if self.sustain == 0.0 { (self.attack + self.decay).min(held + self.release) } else { held + self.release }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Voice {
    /// A triangle of the melodic synth.
    Lead,
    /// A sine falling from `octaves` times its pitch in `pitch_decay` seconds (kick and toms).
    Membrane { pitch_decay: f64, octaves: f64 },
    Noise { pink: bool },
    Metal,
    /// The other pads: a short triangle.
    Perc,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// Index into the tracks given.
    pub track: usize,
    pub voice: Voice,
    pub envelope: Envelope,
    /// Seconds from the render's start.
    pub at: f64,
    /// How long it is held.
    pub held: f64,
    pub frequency: f64,
    pub velocity: f64,
    /// A monophonic pad struck again is cut there.
    pub cut: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub track: usize,
    pub buffer_id: String,
    pub at: f64,
    /// Where in the sample it starts, and how long it plays.
    pub offset: f64,
    pub length: f64,
    pub fade_in: f64,
    pub fade_out: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub hits: Vec<Hit>,
    pub samples: Vec<Sample>,
}

fn pad(note: i32) -> (Voice, Envelope) {
    let env = |attack, decay, release| Envelope { attack, decay, sustain: 0.0, release };
    let membrane = |pitch_decay, octaves| Voice::Membrane { pitch_decay, octaves };
    match note {
        38 => (Voice::Noise { pink: false }, env(0.001, 0.15, 0.05)),
        42 => (Voice::Metal, env(0.001, 0.08, 0.01)),
        46 => (Voice::Metal, env(0.001, 0.3, 0.1)),
        39 => (Voice::Noise { pink: true }, env(0.005, 0.2, 0.1)),
        50 => (membrane(0.03, 4.0), env(0.001, 0.25, 0.1)),
        47 => (membrane(0.03, 4.0), env(0.001, 0.3, 0.1)),
        45 => (membrane(0.04, 5.0), env(0.001, 0.35, 0.1)),
        41 | 43 | 48 | 49 | 51 | 52 | 53 | 54 => (Voice::Perc, env(0.001, 0.1, 0.05)),
        // The kick, and what no pad has.
        _ => (membrane(0.05, 6.0), env(0.001, 0.4, 0.1)),
    }
}

/// MIDI pitch to Hz.
pub fn frequency(pitch: i32) -> f64 {
    440.0 * 2f64.powf(f64::from(pitch - 69) / 12.0)
}

/// Everything the audible tracks play in the range. `tracks` are the audible ones.
pub fn plan(tracks: &[&Track], clips: &Clips, patterns: &[Pattern], bpm: f64, range: &ExportRange) -> Plan {
    let mut out = Plan::default();
    let seconds = |beats: f64| beats_to_seconds(beats, bpm);
    let end = range.duration_seconds;
    for (index, track) in tracks.iter().enumerate() {
        let mut melody = Vec::new();
        let mut drums: Vec<(i32, Hit)> = Vec::new();
        for clip in track.clip_ids.iter().filter_map(|id| clips.get(id)) {
            let clip_start = seconds(clip.start_beat - range.start_beat);
            match clip.kind {
                ClipType::Midi => {
                    for n in clip.notes() {
                        let at = clip_start + seconds(n.start_beat);
                        if at < 0.0 || at >= end {
                            continue;
                        }
                        melody.push(Hit {
                            track: index,
                            voice: Voice::Lead,
                            envelope: LEAD,
                            at,
                            held: seconds(n.duration_beats).max(0.01),
                            frequency: frequency(n.pitch),
                            velocity: n.velocity / 127.0,
                            cut: None,
                        });
                    }
                }
                ClipType::Pattern => {
                    let Some(pattern) = patterns.iter().find(|p| Some(&p.id) == clip.pattern_id.as_ref()) else {
                        continue;
                    };
                    for n in flatten_pattern(pattern, clip.duration_beats) {
                        let at = clip_start + seconds(n.start_beat);
                        if at < 0.0 || at >= end {
                            continue;
                        }
                        let (voice, envelope) = pad(n.pitch);
                        // A noise synth is not handed the velocity.
                        let velocity = match voice {
                            Voice::Noise { .. } => 1.0,
                            _ => n.velocity / 127.0,
                        };
                        let frequency = if voice == Voice::Metal { 400.0 } else { f64::from(n.pitch) };
                        let hit = Hit {
                            track: index,
                            voice,
                            envelope,
                            at,
                            held: seconds(n.duration_beats).max(0.01),
                            frequency,
                            velocity,
                            cut: None,
                        };
                        // Unknown pitches play on the kick's synth.
                        let synth = if crate::engine::constants::PAD_NOTES.contains(&n.pitch) { n.pitch } else { 36 };
                        drums.push((synth, hit));
                    }
                }
                ClipType::Audio => {
                    let length = seconds(clip.duration_beats);
                    // A clip that starts before the window is joined part-way.
                    let skip = (-clip_start).max(0.0);
                    let at = clip_start.max(0.0);
                    if at >= end || skip >= length {
                        continue;
                    }
                    out.samples.push(Sample {
                        track: index,
                        buffer_id: clip.buffer_id.clone().unwrap_or_default(),
                        at,
                        offset: seconds(clip.sample_offset.unwrap_or(0.0)) + skip,
                        length: length - skip,
                        fade_in: seconds(clip.fade_in_beats.unwrap_or(0.0)),
                        fade_out: seconds(clip.fade_out_beats.unwrap_or(0.0)),
                    });
                }
                ClipType::Automation => {}
            }
        }
        // 32 voices: a note that finds none free is dropped. A voice is free once its release has ended.
        melody.sort_by(|a: &Hit, b| a.at.total_cmp(&b.at));
        let mut busy: Vec<f64> = Vec::new();
        for hit in melody {
            busy.retain(|until| *until > hit.at);
            if busy.len() < MAX_POLYPHONY {
                busy.push(hit.at + hit.envelope.length(hit.held));
                out.hits.push(hit);
            }
        }
        // A pad is one synth: the next strike ends the one before.
        drums.sort_by(|a, b| a.1.at.total_cmp(&b.1.at));
        for i in 0..drums.len() {
            let (synth, at) = (drums[i].0, drums[i].1.at);
            drums[i].1.cut = drums[i + 1..].iter().find(|(s, h)| *s == synth && h.at > at).map(|(_, h)| h.at);
        }
        out.hits.extend(drums.into_iter().map(|(_, hit)| hit));
    }
    out
}
