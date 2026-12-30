//! The studio as the screens hold it: the store, the project session, and what the hooks and the shell do
//! (`useKeybinds`, `useTransport`, `useRecording`, `useMixRender`). Nothing here touches the browser: what it needs
//! from it is queued as [`Cmd`]s, which [`App::drive`] carries out, and what the browser says comes back as
//! [`Event`]s.
//!
//! In a game's `update`: change `app.store` or call the app, pass events to [`App::hear`], then
//! [`App::drive`]`(cx, Msg::Studio)` last.

use std::rc::Rc;

use kit::{Cx, Start};

use super::constants::{DEFAULT_TRACK_HEIGHT, MAX_BPM, MIN_BPM, PAD_LABELS, SETTINGS_KEY, TRACK_COLORS};
use super::edit::{self, Clipboard};
use super::export::*;
use super::history::{Doc, Label};
use super::jam;
use super::midi::*;
use super::project::{Autosave, extract_share_param};
use super::record::{self, RecordEvent, TakeOptions, Watch};
use super::session::{After, Body, Session, Tag};
use super::store::{RecordPhase, Store};
use super::time;
use super::types::*;
use super::words::Notice;

/// Why a mix is rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// Saved as a file.
    Download,
    /// Kept for the challenge entry ([`App::upload_challenge_audio`]).
    Challenge,
}

#[derive(Clone, Debug)]
pub struct RenderJob {
    pub turn: u32,
    pub purpose: Purpose,
    pub range: ExportRange,
    pub bit_depth: u16,
    /// None: the live context's.
    pub sample_rate: Option<f64>,
    pub bpm: f64,
    pub master_volume: f64,
    pub tracks: Rc<Vec<Track>>,
    pub clips: Rc<Clips>,
    pub patterns: Rc<Vec<Pattern>>,
    pub file_name: String,
}

/// What the audio and the page's listeners have to know of the store (`useTransport`, `useKeybinds`).
#[derive(Clone, Debug)]
pub struct Sync {
    pub is_playing: bool,
    pub bpm: f64,
    pub beats_per_bar: u32,
    pub loop_enabled: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub metronome: bool,
    pub typing_keyboard: bool,
    pub typing_octave: i32,
    pub typing_velocity: f64,
    pub keybinds: Vec<(String, Vec<String>)>,
    /// The chosen MIDI input.
    pub midi_input: Option<String>,
    pub recording: bool,
    /// Unsaved changes: the browser warns before leaving, and writes this on the way out.
    pub unsaved: Option<Box<Unsaved>>,
}

/// The open project, shared with the store, for the browser to write as the page is left.
#[derive(Clone, Debug)]
pub struct Unsaved {
    pub id: Option<String>,
    pub name: String,
    pub doc: Doc,
    pub created_at: Option<f64>,
}

/// Browser work, in the order asked.
#[derive(Debug)]
pub enum Cmd {
    Sync(Box<Sync>),
    Keep(String, String),
    Http {
        method: &'static str,
        path: String,
        body: Option<Body>,
        tag: Tag,
    },
    Later(f64, Event),
    SaveLocal {
        project: Box<Project>,
        covered: u32,
        after: After,
    },
    LoadLocal(String),
    ListLocal,
    DeleteLocal(String),
    /// The ids of the samples on this device, for the missing-samples notice.
    CheckSamples,
    ListSamples,
    ImportSamples(String),
    DeleteSample(String),
    ReadMidiFile(String),
    Download {
        name: String,
        mime: &'static str,
        bytes: Vec<u8>,
    },
    Render(Box<RenderJob>),
    CancelRender,
    CountIn {
        run: u32,
        clicks: u32,
        beat_ms: f64,
    },
    Roll {
        run: u32,
        beat: f64,
        bpm: f64,
    },
    /// Drops a count-in and the monitor synth, and answers `Event::TakeEnded` if a take was rolling.
    EndTake {
        rolled: bool,
    },
    MidiEnable,
    MidiDisable,
    ClipboardWrite(String),
    ClipboardRead,
    CopyShareLink(String),
    /// Takes `?share=` off the address.
    DropShareParam,
    UploadChallengeAudio(Option<String>),
    JamOpen,
    JamClose,
    JamEmit {
        event: &'static str,
        data: String,
        tag: u32,
    },
}

/// What the browser says.
#[derive(Debug)]
pub enum Event {
    Answer(Tag, u16, String),
    Autosave,
    LocalSaved {
        ok: bool,
        covered: u32,
        after: After,
    },
    LocalLoaded(Result<Option<Box<Project>>, ()>),
    LocalList(Result<Vec<ProjectMeta>, ()>),
    LocalDeleted(String, bool),
    SamplesChecked(Vec<String>),
    Samples(Vec<SampleMeta>),
    MidiFile {
        name: String,
        bytes: Vec<u8>,
        size: f64,
    },
    /// The audio context is up, at this rate.
    AudioReady(f64),
    /// The transport's position, every 16th while it runs.
    Beat(f64),
    CountInDone(u32),
    /// The transport rolls for take `run`, at these seconds.
    Rolled {
        run: u32,
        seconds: f64,
    },
    EngineFailed(u32),
    /// A note from the typing keyboard or the MIDI keyboard, at these transport seconds.
    Note {
        on: bool,
        pitch: i32,
        velocity: f64,
        seconds: f64,
    },
    TakeEnded(f64),
    MixProgress {
        turn: u32,
        fraction: f64,
        elapsed_ms: f64,
        total_ms: f64,
    },
    MixDone {
        turn: u32,
        ok: bool,
        bytes: f64,
    },
    /// A keybind was pressed: its action id.
    Action(String),
    MidiStatus(MidiStatus),
    MidiInputs(Vec<MidiInput>),
    Clipboard(Option<String>),
    Copied(bool),
    /// The stored key, or why not.
    ChallengeAudio(Result<String, String>),
    JamOpened,
    JamLost,
    JamHeard(String, String),
    JamAck(u32, Option<String>),
    JamFlush,
    JamRelease(String, u32),
}

/// The import dialog (`ImportMidiDialog`).
#[derive(Clone, Debug, Default)]
pub struct MidiImport {
    pub open: bool,
    pub file_name: String,
    pub summary: Option<SmfImport>,
    pub error: Option<ImportError>,
    pub use_tempo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    Read(SmfError),
    /// A file with no notes.
    Empty,
}

struct Take {
    start_seconds: f64,
    end_seconds: f64,
    events: Vec<RecordEvent>,
    track_ids: Vec<String>,
    bpm: f64,
    beats_per_bar: f64,
    /// The typing keyboard was switched on for this take and goes back off after it.
    enabled_typing: bool,
}

#[derive(Default)]
struct Recorder {
    /// Bumped by every begin and end, so a begin cancelled while it waited does nothing.
    run: u32,
    take: Option<Take>,
    /// A take that has ended and waits for the transport's seconds: the take and whether it is dropped.
    ending: Option<(Take, bool)>,
    watch: Watch,
    clip_name: String,
}

pub struct App {
    pub store: Store,
    pub session: Session,
    pub user_id: Option<String>,
    /// Toasts to show; take them after each update.
    pub notices: Vec<Notice>,
    pub clipboard: Clipboard,
    pub mix: MixState,
    /// The export dialog (`useExportUi`).
    pub export_open: bool,
    pub import: MidiImport,
    pub midi: LiveMidi,
    pub samples: Rc<Vec<SampleMeta>>,
    /// The live context's rate, once there is one.
    pub sample_rate: Option<f64>,
    /// The mix kept for the challenge entry: its size in bytes.
    pub challenge_mix: Option<f64>,
    /// The key of the challenge audio uploaded last, or why it was refused.
    pub challenge_audio: Option<Result<String, String>>,
    /// The result of the last copy to the clipboard of a share link.
    pub copied: Option<bool>,

    pub(crate) queue: Vec<Cmd>,
    pub(crate) jam: jam::Sync,
    rec: Recorder,
    mix_turn: u32,
    kept_settings: String,
}

impl App {
    pub fn new(start: &Start) -> Self {
        let mut store = Store::new();
        if let Some(record) = start.read(SETTINGS_KEY) {
            store.load_settings(&record);
        }
        let kept_settings = store.settings_record();
        let mut app = Self {
            user_id: start.user.as_ref().map(|u| u.id.clone()).filter(|id| !id.is_empty()),
            store,
            session: Session::default(),
            notices: Vec::new(),
            clipboard: Clipboard::default(),
            mix: MixState::Idle,
            export_open: false,
            import: MidiImport::default(),
            midi: LiveMidi::default(),
            samples: Rc::default(),
            sample_rate: None,
            challenge_mix: None,
            challenge_audio: None,
            copied: None,
            queue: Vec::new(),
            jam: jam::Sync::default(),
            rec: Recorder { clip_name: "Take".into(), ..Recorder::default() },
            mix_turn: 0,
            kept_settings,
        };
        if let Some(key) = app.links_key() {
            app.load_links(start.read(&key).as_deref());
        }
        app.rec.watch = Watch::of(&app.store);
        app.watch_content();
        if let Some(raw) = start.query("share")
            && let Some(token) = extract_share_param(&format!("share={raw}"))
        {
            app.read_shared(token);
            app.queue.push(Cmd::DropShareParam);
        }
        app
    }

    /// Carries out what is queued. Call it last in every `update` (and in `new`).
    pub fn drive<M: 'static>(&mut self, cx: &mut Cx<M>, wrap: fn(Event) -> M) {
        self.settle();
        let mut browser = Vec::new();
        for cmd in std::mem::take(&mut self.queue) {
            match cmd {
                Cmd::Keep(key, value) => cx.store(&key, &value),
                Cmd::Later(ms, event) => cx.later(ms, wrap(event)),
                Cmd::Http { method, path, body, tag } => {
                    let then = move |a: kit::Answer| wrap(Event::Answer(tag, a.status, a.text));
                    match body {
                        None if method == "GET" => cx.get(&path, then),
                        body => cx.send(method, &path, body.as_ref(), then),
                    }
                }
                // The store's state first: what follows (a take's roll) acts on top of it.
                sync @ Cmd::Sync(_) => browser.insert(0, sync),
                other => browser.push(other),
            }
        }
        cx.run(move |send| {
            let send: Rc<dyn Fn(Event)> = Rc::new(move |event| send(wrap(event)));
            crate::io::run(browser, send);
        });
    }

    /// What the TypeScript's store subscriptions do, after every change.
    pub fn settle(&mut self) {
        self.watch_record();
        self.watch_content();
        self.watch_jam();
        let settings = self.store.settings_record();
        if settings != self.kept_settings {
            self.kept_settings.clone_from(&settings);
            self.queue.push(Cmd::Keep(SETTINGS_KEY.into(), settings));
        }
        let s = &self.store;
        let sync = Sync {
            is_playing: s.is_playing,
            bpm: s.bpm,
            beats_per_bar: s.time_signature[0],
            loop_enabled: s.loop_enabled,
            loop_start: s.loop_start,
            loop_end: s.loop_end,
            metronome: s.metronome_enabled,
            typing_keyboard: s.typing_keyboard_enabled,
            typing_octave: s.typing_keyboard_octave,
            typing_velocity: s.settings.typing_keyboard_velocity,
            keybinds: super::keybinds::resolve(&s.settings.keybind_overrides),
            midi_input: s.settings.midi_input_name.clone(),
            recording: self.rec.take.is_some(),
            unsaved: self.session.clock.is_dirty().then(|| {
                Box::new(Unsaved {
                    id: s.project_id.clone(),
                    name: s.project_name.clone(),
                    doc: s.doc(),
                    created_at: self.session.created_at(),
                })
            }),
        };
        self.queue.push(Cmd::Sync(Box::new(sync)));
    }

    /// What is queued, for a test.
    pub fn take_queue(&mut self) -> Vec<Cmd> {
        std::mem::take(&mut self.queue)
    }

    pub fn hear(&mut self, event: Event) {
        match event {
            Event::Answer(tag, status, text) => self.answered(tag, status, &text),
            Event::Autosave => self.autosave(),
            Event::LocalSaved { ok, covered, after } => self.local_saved(ok, covered, after),
            Event::LocalLoaded(found) => self.local_loaded(found),
            Event::LocalList(list) => {
                self.session.local_projects = match list {
                    Ok(list) => super::session::Loaded::Ready(list),
                    Err(()) => super::session::Loaded::Failed(0),
                };
            }
            Event::LocalDeleted(id, ok) => self.local_deleted(&id, ok),
            Event::SamplesChecked(ids) => self.samples_checked(&ids),
            Event::Samples(list) => self.samples_listed(list),
            Event::MidiFile { name, bytes, size } => self.midi_file(name, &bytes, size),
            Event::AudioReady(rate) => self.sample_rate = Some(rate),
            Event::Beat(beat) => self.store.set_current_beat(beat),
            Event::CountInDone(run) => {
                if run == self.rec.run {
                    self.roll(run);
                }
            }
            Event::Rolled { run, seconds } => self.rolled(run, seconds),
            Event::EngineFailed(run) => {
                if run == self.rec.run {
                    self.store.set_is_recording(false);
                    self.notices.push(Notice::EngineFailed);
                }
            }
            Event::Note { on, pitch, velocity, seconds } => {
                if self.store.record_phase == RecordPhase::Recording
                    && let Some(take) = &mut self.rec.take
                {
                    take.events.push(RecordEvent { on, pitch, velocity, seconds });
                }
            }
            Event::TakeEnded(seconds) => self.take_ended(seconds),
            Event::MixProgress { turn, fraction, elapsed_ms, total_ms } => {
                if turn == self.mix_turn && matches!(self.mix, MixState::Rendering { .. }) {
                    self.mix = MixState::Rendering { fraction, elapsed_ms, total_ms };
                }
            }
            Event::MixDone { turn, ok, bytes } => {
                if turn == self.mix_turn && matches!(self.mix, MixState::Rendering { .. }) {
                    self.mix = if ok { MixState::Done } else { MixState::Error(None) };
                    if ok {
                        self.challenge_mix = Some(bytes);
                    }
                }
            }
            Event::Action(id) => self.action(&id),
            Event::MidiStatus(status) => {
                self.midi.status = status;
                if status != MidiStatus::Ready {
                    self.midi.inputs.clear();
                }
            }
            Event::MidiInputs(inputs) => self.midi.inputs = inputs,
            Event::Clipboard(text) => {
                edit::paste(&mut self.store, &self.clipboard, text.as_deref());
            }
            Event::Copied(ok) => self.copied = Some(ok),
            Event::ChallengeAudio(result) => self.challenge_audio = Some(result),
            Event::JamOpened => self.jam_opened(),
            Event::JamLost => self.jam_lost(),
            Event::JamHeard(name, data) => self.jam_heard(&name, &data),
            Event::JamAck(tag, data) => self.jam_ack(tag, data.as_deref()),
            Event::JamFlush => self.jam_flush(),
            Event::JamRelease(track, turn) => self.jam_release(&track, turn),
        }
    }

    /// Whether autosave has anything to do (for a test).
    pub fn autosave_due(&self) -> Autosave {
        super::project::autosave_decision(&self.session.clock, time::now())
    }

    // ─── Keybind actions (`useKeybinds`, `runEditAction`) ───────────────────

    /// Runs a keybind action by id. Buttons may call it too.
    pub fn action(&mut self, id: &str) {
        let s = &mut self.store;
        match id {
            "transport.playPause" => s.set_is_playing(!s.is_playing),
            "transport.stop" => {
                s.set_is_recording(false);
                s.set_is_playing(false);
                s.set_current_beat(0.0);
            }
            "transport.record" => s.set_is_recording(!s.is_recording),
            "transport.loop" => s.set_loop_enabled(!s.loop_enabled),
            "transport.metronome" => s.set_metronome_enabled(!s.metronome_enabled),
            "view.arrangement" => s.set_active_view(ViewMode::Arrangement),
            "view.pianoRoll" => s.set_active_view(ViewMode::PianoRoll),
            "view.mixer" => s.set_active_view(ViewMode::Mixer),
            "view.pattern" => s.set_active_view(ViewMode::Pattern),
            "view.cycle" => s.set_active_view(match s.active_view {
                ViewMode::Arrangement => ViewMode::PianoRoll,
                ViewMode::PianoRoll => ViewMode::Mixer,
                ViewMode::Mixer => ViewMode::Pattern,
                ViewMode::Pattern => ViewMode::Arrangement,
            }),
            "tool.select" => s.set_selected_tool(ToolMode::Select),
            "tool.draw" => s.set_selected_tool(ToolMode::Draw),
            "tool.erase" => s.set_selected_tool(ToolMode::Erase),
            "tool.slice" => s.set_selected_tool(ToolMode::Slice),
            "tool.mute" => s.set_selected_tool(ToolMode::Mute),
            "zoom.in" => s.set_zoom((s.zoom_x * 1.25).min(10.0), s.zoom_y),
            "zoom.out" => s.set_zoom((s.zoom_x / 1.25).max(0.1), s.zoom_y),
            "typingKeyboard.toggle" => s.set_typing_keyboard_enabled(!s.typing_keyboard_enabled),
            "typingKeyboard.octaveUp" => s.set_typing_keyboard_octave(s.typing_keyboard_octave + 1),
            "typingKeyboard.octaveDown" => s.set_typing_keyboard_octave(s.typing_keyboard_octave - 1),
            "project.save" => self.save(),
            "project.saveAs" => self.save_as(),
            "project.export" => self.export_open = true,
            "track.muteSelected" => {
                if let Some(track) = s.selected_track_id.clone() {
                    s.toggle_track_mute(&track);
                }
            }
            "track.soloSelected" => {
                if let Some(track) = s.selected_track_id.clone() {
                    s.toggle_track_solo(&track);
                }
            }
            "edit.undo" => drop(edit::undo(s)),
            "edit.redo" => drop(edit::redo(s)),
            "edit.copy" => {
                if let Some(text) = edit::copy(s, &mut self.clipboard) {
                    self.queue.push(Cmd::ClipboardWrite(text));
                }
            }
            "edit.cut" => {
                if let Some(text) = edit::cut(s, &mut self.clipboard) {
                    self.queue.push(Cmd::ClipboardWrite(text));
                }
            }
            "edit.paste" => self.queue.push(Cmd::ClipboardRead),
            "edit.delete" => drop(edit::delete(s, Label::DeleteSelection)),
            "edit.duplicate" => drop(edit::duplicate(s)),
            "edit.selectAll" => edit::select_all(s),
            "pianoRoll.transposeUp" => drop(edit::transpose(s, 1)),
            "pianoRoll.transposeDown" => drop(edit::transpose(s, -1)),
            "pianoRoll.transposeOctaveUp" => drop(edit::transpose(s, 12)),
            "pianoRoll.transposeOctaveDown" => drop(edit::transpose(s, -12)),
            "pianoRoll.shiftLeft" => drop(edit::shift(s, -edit::shift_step(s))),
            "pianoRoll.shiftRight" => drop(edit::shift(s, edit::shift_step(s))),
            _ => {}
        }
    }

    // ─── Making things the views make ───────────────────────────────────────

    /// The "add track" buttons.
    pub fn add_new_track(&mut self, kind: TrackType) {
        let n = self.store.tracks.len();
        let name = if kind == TrackType::Midi { format!("MIDI {}", n + 1) } else { format!("Audio {}", n + 1) };
        self.store.add_track(Track {
            id: time::new_id(),
            name,
            kind,
            color: TRACK_COLORS[n % TRACK_COLORS.len()].into(),
            volume: 0.8,
            height: DEFAULT_TRACK_HEIGHT,
            ..Track::default()
        });
    }

    /// The pattern view's "new pattern": eight drum lanes of sixteen steps. Its id.
    pub fn add_new_pattern(&mut self) -> String {
        let id = time::new_id();
        let steps = vec![PatternStep { active: false, velocity: 100.0, pitch: None }; 16];
        self.store.add_pattern(Pattern {
            id: id.clone(),
            name: format!("Pattern {}", self.store.patterns.len() + 1),
            length_beats: 4.0,
            steps_per_beat: 4,
            tracks: (0..PAD_LABELS.len().min(8))
                .map(|i| PatternTrack { instrument_id: format!("drum-{i}"), steps: steps.clone() })
                .collect(),
        });
        id
    }

    // ─── Recording (`useRecording`) ─────────────────────────────────────────

    /// The name given to the clips takes make (translated by the screen).
    pub fn set_record_clip_name(&mut self, name: &str) {
        self.rec.clip_name = name.into();
    }

    fn watch_record(&mut self) {
        let now = Watch::of(&self.store);
        let prev = std::mem::replace(&mut self.rec.watch, now);
        match record::reaction(now, prev) {
            Some(record::Reaction::Begin) => self.begin_take(),
            Some(record::Reaction::End) => self.end_take(),
            Some(record::Reaction::StopTake) => {
                self.store.set_is_recording(false);
                self.watch_record();
                return;
            }
            Some(record::Reaction::CancelCountIn) => {
                // Ends the take first (nothing was recorded), then undoes the play press.
                self.store.set_is_recording(false);
                self.watch_record();
                self.store.set_is_playing(false);
            }
            None => {}
        }
        self.rec.watch = Watch::of(&self.store);
    }

    fn begin_take(&mut self) {
        self.rec.run += 1;
        let run = self.rec.run;
        if let Some(why) = record::refusal(&self.store) {
            self.store.set_is_recording(false);
            self.notices.push(match why {
                record::Refusal::NoArmedTrack => Notice::NoArmedTrack,
                record::Refusal::LoopOn => Notice::LoopOn,
            });
            return;
        }
        let s = &mut self.store;
        if s.settings.record_count_in && !s.is_playing {
            let [numerator, denominator] = *s.time_signature;
            let clicks = super::grid::js_round(f64::from(numerator) * (4.0 / f64::from(denominator))).max(1.0) as u32;
            s.set_record_phase(RecordPhase::CountIn);
            let beat_ms = 60_000.0 / s.bpm;
            self.queue.push(Cmd::CountIn { run, clicks, beat_ms });
        } else {
            self.roll(run);
        }
    }

    fn roll(&mut self, run: u32) {
        self.queue.push(Cmd::Roll { run, beat: self.store.current_beat, bpm: self.store.bpm });
    }

    fn rolled(&mut self, run: u32, seconds: f64) {
        if run != self.rec.run {
            return;
        }
        let s = &mut self.store;
        let enabled_typing = !s.typing_keyboard_enabled;
        s.set_typing_keyboard_enabled(true);
        self.rec.take = Some(Take {
            start_seconds: seconds,
            end_seconds: seconds,
            events: Vec::new(),
            track_ids: s.tracks.iter().filter(|t| t.kind == TrackType::Midi && t.armed).map(|t| t.id.clone()).collect(),
            bpm: s.bpm,
            beats_per_bar: f64::from(s.time_signature[0]) * (4.0 / f64::from(s.time_signature[1])),
            enabled_typing,
        });
        s.set_record_phase(RecordPhase::Recording);
        s.set_is_playing(true);
        self.rec.watch = Watch::of(&self.store);
    }

    fn end_take(&mut self) {
        self.rec.run += 1;
        let take = self.rec.take.take();
        // A project switch resets the phase in the same update that stops recording: that take is dropped.
        let dropped = take.is_some() && self.store.record_phase == RecordPhase::Idle;
        self.store.set_record_phase(RecordPhase::Idle);
        self.queue.push(Cmd::EndTake { rolled: take.is_some() });
        if let Some(take) = take {
            if take.enabled_typing {
                self.store.set_typing_keyboard_enabled(false);
            }
            self.rec.ending = Some((take, dropped));
        }
    }

    fn take_ended(&mut self, seconds: f64) {
        let Some((mut take, dropped)) = self.rec.ending.take() else { return };
        if dropped {
            return;
        }
        take.end_seconds = seconds;
        let s = &mut self.store;
        let targets: Vec<(String, String)> =
            take.track_ids.iter().filter_map(|id| s.track(id).map(|t| (t.id.clone(), t.color.clone()))).collect();
        let options = TakeOptions {
            bpm: take.bpm,
            beats_per_bar: take.beats_per_bar,
            start_seconds: take.start_seconds,
            end_seconds: take.end_seconds,
            latency_ms: s.settings.input_latency_ms,
            quantize: s.settings.record_quantize,
        };
        let clips = record::take_clips(&targets, &take.events, &options, &self.rec.clip_name, time::new_id);
        let made = record::commit_take_clips(s, clips);
        self.notices.push(if made { Notice::TakeSaved } else { Notice::EmptyTake });
    }

    // ─── Export (`useMixRender`, `ExportForChallenge`, MIDI) ────────────────

    /// The range a render of the project as it is would cover.
    pub fn export_range(&self, mode: ExportMode) -> Result<ExportRange, (RangeRefusal, f64)> {
        let s = &self.store;
        export_range(mode, s.bpm, &s.tracks, &s.clips, s.loop_start, s.loop_end)
    }

    pub fn render_mix(&mut self, mode: ExportMode, bit_depth: u16, sample_rate: Option<f64>, purpose: Purpose) {
        let range = match self.export_range(mode) {
            Ok(range) => range,
            Err((why, _)) => {
                self.mix = MixState::Error(Some(why));
                return;
            }
        };
        // The live transport stays stopped while the export runs.
        self.store.set_is_playing(false);
        self.mix_turn += 1;
        self.mix = MixState::Rendering { fraction: 0.0, elapsed_ms: 0.0, total_ms: 0.0 };
        self.challenge_mix = None;
        let s = &self.store;
        self.queue.push(Cmd::Render(Box::new(RenderJob {
            turn: self.mix_turn,
            purpose,
            range,
            bit_depth,
            sample_rate,
            bpm: s.bpm,
            master_volume: s.master_volume,
            tracks: s.tracks.clone(),
            clips: s.clips.clone(),
            patterns: s.patterns.clone(),
            file_name: format!("{}.wav", safe_file_name(&s.project_name)),
        })));
    }

    pub fn cancel_mix(&mut self) {
        if matches!(self.mix, MixState::Rendering { .. }) {
            self.mix_turn += 1;
            self.mix = MixState::Cancelled;
            self.queue.push(Cmd::CancelRender);
        }
    }

    pub fn reset_mix(&mut self) {
        self.mix = MixState::Idle;
    }

    /// Uploads a challenge entry's audio: the file in the input a selector finds, or the mix kept for it.
    pub fn upload_challenge_audio(&mut self, selector: Option<&str>) {
        self.challenge_audio = None;
        self.queue.push(Cmd::UploadChallengeAudio(selector.map(str::to_owned)));
    }

    /// The project's notes as a `.mid` file. False when there are none.
    pub fn export_midi(&mut self) -> bool {
        let s = &self.store;
        let (file, notes) = project_to_smf(s.bpm, *s.time_signature, &s.tracks, &s.clips, &s.patterns);
        if notes == 0 {
            return false;
        }
        let name = format!("{}.mid", safe_file_name(&s.project_name));
        self.queue.push(Cmd::Download { name, mime: "audio/midi", bytes: write_smf(&file) });
        true
    }

    /// Reads the file chosen in the input a selector finds, for the import dialog.
    pub fn choose_midi_file(&mut self, selector: &str) {
        self.import.summary = None;
        self.import.error = None;
        self.queue.push(Cmd::ReadMidiFile(selector.into()));
    }

    fn midi_file(&mut self, name: String, bytes: &[u8], size: f64) {
        self.import.file_name = name;
        self.import.summary = None;
        self.import.error = None;
        if size > SMF_MAX_BYTES as f64 {
            self.import.error = Some(ImportError::Read(SmfError::TooLarge));
            return;
        }
        match read_smf(bytes) {
            Err(e) => self.import.error = Some(ImportError::Read(e)),
            Ok(file) => {
                let found = smf_to_import(&file);
                if found.note_count == 0 {
                    self.import.error = Some(ImportError::Empty);
                } else {
                    self.import.summary = Some(found);
                    self.import.use_tempo = false;
                }
            }
        }
    }

    /// Adds the chosen file's tracks, clips and, if asked, tempo as one undo step, and closes the dialog.
    pub fn import_midi(&mut self) {
        let Some(summary) = self.import.summary.take() else { return };
        let use_tempo = self.import.use_tempo;
        let s = &mut self.store;
        let bar = f64::from(s.time_signature[0]) * (4.0 / f64::from(s.time_signature[1]));
        let (tracks, clips) = import_to_studio(
            &summary.tracks,
            time::new_id,
            s.tracks.len() + 1,
            &TRACK_COLORS,
            DEFAULT_TRACK_HEIGHT,
            if bar > 0.0 { bar } else { 4.0 },
        );
        s.run_step(Label::ImportMidi, |s| {
            if let (true, Some(bpm)) = (use_tempo, summary.bpm) {
                s.set_bpm(bpm.clamp(MIN_BPM, MAX_BPM));
            }
            for track in tracks {
                s.add_track(track);
            }
            for clip in clips {
                s.add_clip(clip);
            }
        });
        self.import = MidiImport::default();
    }

    // ─── Samples and MIDI keyboard ──────────────────────────────────────────

    pub fn load_samples(&mut self) {
        self.queue.push(Cmd::ListSamples);
    }
    /// Imports the audio files chosen in the input a selector finds.
    pub fn import_samples(&mut self, selector: &str) {
        self.queue.push(Cmd::ImportSamples(selector.into()));
    }
    pub fn delete_sample(&mut self, id: &str) {
        self.queue.push(Cmd::DeleteSample(id.into()));
    }

    /// "Use a MIDI keyboard": the browser asks only now.
    pub fn enable_midi(&mut self) {
        if matches!(self.midi.status, MidiStatus::Off | MidiStatus::Denied) {
            self.midi.status = MidiStatus::Requesting;
            self.queue.push(Cmd::MidiEnable);
        }
    }
    pub fn disable_midi(&mut self) {
        self.midi = LiveMidi::default();
        self.queue.push(Cmd::MidiDisable);
    }
}
