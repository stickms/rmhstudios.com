//! The browser: microphone, MIDI, computer keyboard and sound.
//!
//! A game starts it once (`cx.attach(device::open, Msg::Device)`), tells it things with [`Command::send`] and hears
//! [`Event`]s back, which [`Event::of`] reads from the kit's `Live`. All of it is here as plain types, so screens and
//! their tests build natively; outside the browser [`open`] does nothing.
//!
//! ```ignore
//! Command::Use(Source::Mic).send(cx);                  // the mic, and no other input, once it runs
//! if let Some(Event::Note(note)) = Event::of(&live) {} // whatever was played on
//! // in a test
//! assert!(stage.commands.iter().filter_map(Command::of).any(|c| c == Command::Use(Source::Mic)));
//! stage.device(Event::Input { source: Source::Mic, phase: Phase::Active }.live());
//! ```
//!
//! Sounds and clicks carry an `id` the screen chooses: what comes back names it, and [`Command::Cancel`] stops it.
//! A later `Play`, `Metronome`, `Pattern`, `Rhythm` or `Clicks` with an id in use replaces the earlier one.
//! Times are milliseconds on the `performance.now()` clock (`Cx::now`). Anything that makes sound for the first time
//! should be sent while handling a press, or after [`Command::Wake`] was: the browser keeps audio asleep until one.
//!
//! The learner's own `Screen` and `Keys` notes are silent until a screen sends `Command::Echo { on: true, .. }`.
//! Every note, of every source, comes back as [`Event::Note`]; the rules for them (chord window, echo guard with
//! [`release_ms`], pad guard) are in `engine::input`, their timers being the screen's (`cx.later`).

pub mod catalog;
pub mod ear;
pub mod files;
pub mod load;
pub mod timing;
pub mod voices;
#[cfg(target_arch = "wasm32")]
mod web;
pub mod zones;

pub use crate::engine::input::events::{NoteEvent, Source};
pub use crate::engine::input::mic_gain::{MicHum, MicSettings};
pub use catalog::InstrumentId;

use kit::{Cx, Live};
use serde::{Deserialize, Serialize};

/// What a screen tells the device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    /// Starts this input and, once it runs, stops the other of mic, MIDI and keys. A failure leaves the old one.
    Use(Source),
    /// Starts an input beside the others. `Screen` needs no starting.
    Start(Source),
    Stop(Source),
    /// The microphone chain (kept by the device while the page lives).
    Mic(MicSettings),
    /// Whether the mic starts a held pitch again when it is struck again (songs).
    Reattack(bool),
    /// Whether [`Event::Frame`] is sent for every poll of the mic (about 40 a second): the tuner and the level meter.
    Frames(bool),
    /// Whole octaves added to the computer keys.
    Octave(i32),
    /// A key of the page's piano or fretboard went down or came up: comes back as a `Screen` note.
    Press(i32),
    Release(i32),
    /// Whether the learner's own `Screen` and `Keys` notes are sounded, and with what (`None`: the plain tone).
    Echo {
        on: bool,
        instrument: Option<InstrumentId>,
    },
    /// Wakes the audio context; send while handling a press.
    Wake,
    /// A lesson will sound this instrument: its samples are fetched, and until they are there (or are given up on
    /// after 2.5 s, for the plain tone) sound reads `Loading`. `None` ends the session.
    Session(Option<InstrumentId>),
    /// Fetch an instrument's samples ahead (not with Data Saver on).
    Prefetch(InstrumentId),
    /// One held note (a preview, a drone), until `NoteOff` or `Cancel` of its id.
    NoteOn {
        id: u32,
        midi: i32,
        velocity: f64,
        instrument: Option<InstrumentId>,
    },
    NoteOff(u32),
    /// Notes one after another or together.
    Play(Sequence),
    Metronome {
        id: u32,
        bpm: f64,
        beats_per_bar: u32,
        count: Option<u32>,
    },
    /// Two bars of `beats_per_bar` clicks and a closing downbeat (the 4/4 or 3/4 lesson). `Heard` when it has.
    Pattern {
        id: u32,
        bpm: f64,
        beats_per_bar: u32,
    },
    /// A written rhythm once: a click per sound, `(beats from the start, written note)`. `RhythmNote` as each sounds,
    /// then `Heard`.
    Rhythm {
        id: u32,
        bpm: f64,
        clicks: Vec<(f64, u32)>,
    },
    /// The timing check's beeps: `Clicks` says when each is, `Done` when the last is over.
    Clicks {
        id: u32,
        count: u32,
        beat_s: f64,
        lead_s: f64,
        click_s: f64,
    },
    /// Stops whatever has this id. It reports nothing more.
    Cancel(u32),
    /// Stops every sound and click.
    Silence,
}

/// Notes to sound. `gaps_ms` empty is a chord; one value is the same gap throughout; else one per note but the last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: u32,
    pub notes: Vec<i32>,
    pub gaps_ms: Vec<f64>,
    /// How long each note sounds: one value for all, one per note, or empty for 700 (a chord: 1400).
    pub holds_ms: Vec<f64>,
    pub velocity: Option<f64>,
    pub instrument: Option<InstrumentId>,
}

/// How long a released note of this sound can keep sounding (ms), which the echo guard waits out: the longer of the
/// plain tone's 250 and the instrument's own.
pub fn release_ms(instrument: Option<InstrumentId>) -> f64 {
    instrument.map_or(SYNTH_RELEASE_MS, |id| SYNTH_RELEASE_MS.max(id.meta().release_ms))
}

/// The plain tone's release.
pub const SYNTH_RELEASE_MS: f64 = 250.0;

/// The gap between the two notes of an interval.
pub const INTERVAL_GAP_MS: f64 = 750.0;

/// Where an input is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Idle,
    /// Waiting, perhaps on the browser's permission question.
    Starting,
    Active,
    Failed(Failure),
}

/// Why an input did not start, or stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Failure {
    /// The browser or the reader said no.
    Denied,
    /// No such device.
    Missing,
    /// This browser cannot (no Web MIDI, an insecure page).
    Unsupported,
    /// Sound would not start.
    Audio,
    /// Busy or broken, or it went away while running.
    Broken,
}

/// Whether sound can be made now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoundStatus {
    Ready,
    /// Asleep until a press.
    #[default]
    Asleep,
    /// No Web Audio.
    None,
    /// The session's samples are on the way.
    Loading,
}

/// One poll of the microphone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub time: f64,
    /// Hz, when a pitch was heard.
    pub freq: Option<f64>,
    pub clarity: f64,
    pub rms: f64,
    /// The cutoff and the gain in force (the learner's, or the automatic ones).
    pub gate: f64,
    pub gain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Away {
    /// The tab is hidden.
    Hidden,
    /// The window has been out of focus for 1.5 s.
    Blurred,
}

/// What the device says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    Note(NoteEvent),
    /// An input's phase changed.
    Input {
        source: Source,
        phase: Phase,
    },
    /// The names of the MIDI inputs there are now.
    Midi(Vec<String>),
    Frame(Frame),
    /// The sound status changed. `fallback`: the session plays the plain tone because these samples did not come.
    Sound {
        status: SoundStatus,
        fallback: Option<InstrumentId>,
    },
    /// A `Play`, `Metronome`, `Pattern`, `Rhythm` or `Clicks` could not start (sound is not ready).
    Refused(u32),
    /// Note `index` of a sequence has started to sound.
    NoteStarted {
        id: u32,
        index: u32,
    },
    /// Every note of a sequence has started, or a pattern or rhythm has been heard to its end.
    Heard(u32),
    /// A metronome click was scheduled: it sounds at `at` (up to 100 ms from now).
    Beat {
        id: u32,
        beat: u32,
        bar: u32,
        at: f64,
    },
    /// A metronome's timer stalled and clicks were left out.
    Skipped(u32),
    /// The written note sounding now; `None` at the end.
    RhythmNote {
        id: u32,
        note: Option<u32>,
    },
    /// When each of the timing check's clicks is.
    Clicks {
        id: u32,
        times: Vec<f64>,
    },
    Done(u32),
    /// The reader looked away. The device has already stopped the mic if the tab was hidden.
    Away(Away),
}

impl Command {
    pub fn send<M>(&self, cx: &mut Cx<M>) {
        cx.command("do", self);
    }

    /// Back from what `Stage::commands` holds, in a test.
    pub fn of((name, data): &(String, String)) -> Option<Self> {
        if name == "do" { kit::json::read(data) } else { None }
    }
}

impl Event {
    /// What a game hears, if it is the device's.
    pub fn of(live: &Live) -> Option<Self> {
        match live {
            Live::Event(name, data) if name == "device" => kit::json::read(data),
            _ => None,
        }
    }

    /// As the device says it, for `Stage::device` in a test.
    pub fn live(&self) -> Live {
        Live::Event("device".to_owned(), kit::json::write(self).unwrap_or_default())
    }
}

/// The device itself, for `cx.attach`. Outside the browser it does nothing.
#[cfg(target_arch = "wasm32")]
pub use web::open;

#[cfg(not(target_arch = "wasm32"))]
pub fn open(_hear: Box<dyn Fn(Live)>) -> Box<dyn kit::cx::Line> {
    struct Nothing;
    impl kit::cx::Line for Nothing {
        fn emit(&self, _name: &str, _data: &str) {}
        fn leave(&self) {}
    }
    Box::new(Nothing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_there_and_back() {
        let command =
            Command::Play(Sequence { id: 3, notes: vec![60, 64], gaps_ms: vec![750.0], ..Default::default() });
        let data = kit::json::write(&command).unwrap();
        assert_eq!(Command::of(&("do".into(), data)), Some(command));
        for command in [
            Command::Use(Source::Mic),
            Command::Silence,
            Command::Echo { on: true, instrument: None },
            Command::Echo { on: false, instrument: Some(InstrumentId::GuitarNylon) },
            Command::Rhythm { id: 1, bpm: 80.0, clicks: vec![(0.0, 0), (1.5, 1)] },
        ] {
            let data = kit::json::write(&command).unwrap();
            assert_eq!(Command::of(&("do".into(), data.clone())), Some(command), "{data}");
        }
        let event = Event::Input { source: Source::Midi, phase: Phase::Failed(Failure::Denied) };
        assert_eq!(Event::of(&event.live()), Some(event));
    }
}
