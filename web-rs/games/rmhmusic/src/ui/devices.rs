//! What the screens know of the device: where each input is, what it hears and whether sound can be made. Kept from the
//! device's events for every screen.

use crate::device::{Event, Failure, Frame, Phase, SoundStatus, Source};

/// Speech and a plucked string sit around 0.02–0.2 RMS; scaled so they fill the meter.
const METER_SCALE: f64 = 5.0;
/// Level updates faster than this are dropped.
const METER_MS: f64 = 66.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meter {
    pub level: f64,
    pub gate: f64,
    pub gain: f64,
}

#[derive(Default)]
pub struct Devices {
    pub mic: Phase,
    pub midi: Phase,
    pub keys: Phase,
    pub midi_names: Vec<String>,
    /// The controller that was unplugged, until another comes.
    pub midi_gone: Option<String>,
    pub sound: SoundStatus,
    pub meter: Meter,
    metered: f64,
    /// The latest note of the microphone, with its cents.
    pub heard: Option<(i32, Option<f64>)>,
    /// What sounds now, by where it comes from.
    pub held: Vec<(Source, i32)>,
}

impl Devices {
    pub fn phase(&self, source: Source) -> Phase {
        match source {
            Source::Mic => self.mic,
            Source::Midi => self.midi,
            Source::Keys => self.keys,
            Source::Screen => Phase::Idle,
        }
    }

    pub fn active(&self, source: Source) -> bool {
        self.phase(source) == Phase::Active
    }

    pub fn failure(&self, source: Source) -> Option<Failure> {
        match self.phase(source) {
            Phase::Failed(why) => Some(why),
            _ => None,
        }
    }

    pub fn sounding(&self, midi: i32) -> bool {
        self.held.iter().any(|&(_, m)| m == midi)
    }

    /// The notes held from one source, low to high.
    pub fn playing(&self, source: Source) -> Vec<i32> {
        let mut notes: Vec<i32> = self.held.iter().filter(|h| h.0 == source).map(|h| h.1).collect();
        notes.sort_unstable();
        notes
    }

    fn frame(&mut self, frame: &Frame) {
        if frame.time - self.metered >= METER_MS {
            self.metered = frame.time;
            let scaled = |v: f64| (v * METER_SCALE).min(1.0);
            self.meter = Meter { level: scaled(frame.rms), gate: scaled(frame.gate), gain: frame.gain };
        }
    }

    pub fn heard(&mut self, event: &Event) {
        match event {
            Event::Note(note) => {
                let key = (note.source, note.midi);
                self.held.retain(|h| *h != key);
                if note.on {
                    self.held.push(key);
                    if note.source == Source::Mic {
                        self.heard = Some((note.midi, note.cents));
                    }
                }
            }
            Event::Input { source, phase } => {
                match source {
                    Source::Mic => self.mic = *phase,
                    Source::Midi => self.midi = *phase,
                    Source::Keys => self.keys = *phase,
                    Source::Screen => {}
                }
                if *phase != Phase::Active {
                    self.held.retain(|h| h.0 != *source || *source == Source::Screen);
                    if *source == Source::Mic {
                        self.meter = Meter::default();
                        self.heard = None;
                    }
                }
            }
            Event::Midi(names) => {
                let lost = self.midi_names.iter().find(|n| !names.contains(n));
                if let Some(lost) = lost {
                    self.midi_gone = Some(lost.clone());
                } else if names.len() > self.midi_names.len() {
                    self.midi_gone = None;
                }
                self.midi_names.clone_from(names);
            }
            Event::Frame(frame) => self.frame(frame),
            Event::Sound { status, .. } => self.sound = *status,
            _ => {}
        }
    }
}
