//! The device in the browser: what it holds, what each command does, the inputs' starting and stopping, and the
//! watching for a reader who looks away.

mod dom;
mod files;
mod keys;
mod mic;
mod midi;
mod sampler;
mod sound;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use kit::Live;
use kit::cx::Line;
use wasm_bindgen::prelude::*;

use super::files::Ask;
use super::{Away, Command, Event, Failure, InstrumentId, MicSettings, Phase, SoundStatus, Source};
use crate::engine::input::away_watch::{AWAY_BLUR_MS, AwayWatch};
use crate::engine::input::events::NoteEvent;
use crate::engine::input::key_repeat::is_held_activation;
use crate::engine::input::lifecycle::{Effect, Lifecycle, State, others};
use dom::{Listener, Timer};

/// The most of the learner's own notes sounding at once.
const MAX_ECHOED: usize = 12;

struct Input {
    life: Lifecycle,
    failed: Option<Failure>,
    said: Phase,
}

impl Default for Input {
    fn default() -> Self {
        Self { life: Lifecycle::default(), failed: None, said: Phase::Idle }
    }
}

pub struct Dev {
    me: Weak<Dev>,
    hear: Rc<dyn Fn(Live)>,
    files: files::Files,
    ids: Cell<u32>,

    // Sound.
    audio: RefCell<Option<Rc<sound::Audio>>>,
    said: Cell<Option<(SoundStatus, Option<InstrumentId>)>>,
    session: RefCell<Option<sound::Session>>,
    instruments: RefCell<HashMap<InstrumentId, sampler::Instrument>>,
    recent: RefCell<Vec<InstrumentId>>,
    tones: RefCell<Vec<sound::Tone>>,
    jobs: RefCell<HashMap<u32, sound::Job>>,
    /// Ids waiting for sound to wake, and which wait each is.
    pending: RefCell<HashMap<u32, u32>>,
    echo: Cell<(bool, Option<InstrumentId>)>,
    echoed: RefCell<Vec<((Source, i32), sound::Handle)>>,

    // Inputs.
    inputs: RefCell<[Input; 3]>,
    /// The input that is to be the only one once it runs.
    switching: Cell<Option<Source>>,
    settings: Cell<MicSettings>,
    reattack: Cell<bool>,
    frames: Cell<bool>,
    octave: Cell<i32>,
    screen: RefCell<Vec<i32>>,
    mic: RefCell<Option<mic::Mic>>,
    midi: RefCell<Option<midi::Midi>>,
    keys: RefCell<Option<keys::Keys>>,

    away: Cell<AwayWatch>,
    blur: RefCell<Option<Timer>>,
    watching: RefCell<Vec<Listener>>,
}

fn slot(source: Source) -> Option<usize> {
    match source {
        Source::Mic => Some(0),
        Source::Midi => Some(1),
        Source::Keys => Some(2),
        Source::Screen => None,
    }
}

impl Dev {
    fn say(&self, event: Event) {
        (self.hear)(event.live());
    }

    fn next(&self) -> u32 {
        self.ids.set(self.ids.get().wrapping_add(1));
        self.ids.get()
    }

    /// Something was played: sound it if it is the page's to sound, and say it.
    fn note(&self, note: NoteEvent) {
        if matches!(note.source, Source::Screen | Source::Keys) {
            self.echo_note(&note);
        }
        self.say(Event::Note(note));
    }

    fn echo_note(&self, note: &NoteEvent) {
        let key = (note.source, note.midi);
        let held = {
            let mut echoed = self.echoed.borrow_mut();
            let at = echoed.iter().position(|(k, _)| *k == key);
            at.map(|at| echoed.remove(at).1)
        };
        if let Some(held) = held {
            self.stop_note(held);
        }
        let (on, instrument) = self.echo.get();
        if !(note.on && on) {
            return;
        }
        if self.echoed.borrow().len() >= MAX_ECHOED {
            let oldest = self.echoed.borrow_mut().remove(0).1;
            self.stop_note(oldest);
        }
        if let Some(sounding) = self.play_note(note.midi, note.velocity, instrument, 1, 0.0) {
            self.echoed.borrow_mut().push((key, sounding));
        }
    }

    // --- inputs ---

    fn phase(&self, source: Source) -> Phase {
        let Some(slot) = slot(source) else { return Phase::Idle };
        let input = &self.inputs.borrow()[slot];
        match input.life.state {
            State::Active => Phase::Active,
            State::Starting(_) | State::Cancelling { restart: Some(_), .. } => Phase::Starting,
            State::Idle | State::Cancelling { .. } => input.failed.map_or(Phase::Idle, Phase::Failed),
        }
    }

    fn phase_changed(self: &Rc<Self>, source: Source) {
        let phase = self.phase(source);
        let Some(slot) = slot(source) else { return };
        if std::mem::replace(&mut self.inputs.borrow_mut()[slot].said, phase) == phase {
            return;
        }
        self.say(Event::Input { source, phase });
        if self.switching.get() == Some(source) {
            if phase == Phase::Active {
                self.switching.set(None);
                others(source).for_each(|other| self.stop(other));
            } else if phase != Phase::Starting {
                self.switching.set(None);
            }
        }
    }

    fn life<T>(&self, source: Source, f: impl FnOnce(&mut Input) -> T) -> Option<T> {
        slot(source).map(|slot| f(&mut self.inputs.borrow_mut()[slot]))
    }

    fn wanted(&self, source: Source, run: u32) -> bool {
        self.life(source, |i| i.life.wanted(run)).unwrap_or(false)
    }

    fn start(self: &Rc<Self>, source: Source) {
        let effect = self.life(source, |i| {
            i.failed = None;
            i.life.start()
        });
        let Some(effect) = effect else { return };
        self.phase_changed(source);
        effect.into_iter().for_each(|e| self.effect(source, e));
    }

    fn stop(self: &Rc<Self>, source: Source) {
        if source == Source::Screen {
            let held = std::mem::take(&mut *self.screen.borrow_mut());
            for midi in held {
                self.press(midi, false);
            }
        }
        // A failure stays said until the input is started again.
        let effect = self.life(source, |i| {
            let effect = i.life.stop();
            if effect.is_some() {
                i.failed = None;
            }
            effect
        });
        let Some(effect) = effect else { return };
        effect.into_iter().for_each(|e| self.effect(source, e));
        self.phase_changed(source);
    }

    fn effect(self: &Rc<Self>, source: Source, effect: Effect) {
        match (effect, source) {
            (Effect::Launch(run), Source::Mic) => self.open_mic(run),
            (Effect::Launch(run), Source::Midi) => self.open_midi(run),
            (Effect::Launch(run), Source::Keys) => {
                self.open_keys();
                self.answered(source, run, Ok(()));
            }
            (Effect::StopDevice, Source::Mic) => self.close_mic(),
            (Effect::StopDevice, Source::Midi) => self.close_midi(),
            (Effect::StopDevice, Source::Keys) => self.close_keys(),
            (_, Source::Screen) => {}
        }
    }

    fn answered(self: &Rc<Self>, source: Source, run: u32, result: Result<(), Failure>) {
        let effects = self.life(source, |i| {
            if i.life.wanted(run) {
                i.failed = result.err();
            }
            i.life.answered(run, result.is_ok())
        });
        effects.into_iter().flatten().for_each(|e| self.effect(source, e));
        self.phase_changed(source);
    }

    /// The device went away while running.
    fn lost(self: &Rc<Self>, source: Source) {
        let was = self.life(source, |i| {
            let was = i.life.lost();
            if was {
                i.failed = Some(Failure::Broken);
            }
            was
        });
        if was == Some(true) {
            self.effect(source, Effect::StopDevice);
            self.phase_changed(source);
        }
    }

    fn press(&self, midi: i32, on: bool) {
        {
            let mut screen = self.screen.borrow_mut();
            if screen.contains(&midi) == on {
                return;
            }
            if on {
                screen.push(midi);
            } else {
                screen.retain(|&m| m != midi);
            }
        }
        let velocity = if on { 0.8 } else { 0.0 };
        self.note(NoteEvent { on, midi, velocity, time: dom::now(), source: Source::Screen, cents: None });
    }

    fn command(self: &Rc<Self>, command: Command) {
        match command {
            Command::Use(Source::Screen) => {}
            Command::Use(source) => {
                self.switching.set(Some(source));
                if self.phase(source) == Phase::Active {
                    self.switching.set(None);
                    others(source).for_each(|other| self.stop(other));
                    self.say(Event::Input { source, phase: Phase::Active });
                } else {
                    self.start(source);
                }
            }
            Command::Start(source) => self.start(source),
            Command::Stop(source) => self.stop(source),
            Command::Mic(settings) => {
                let settings = settings.normalized();
                self.settings.set(settings);
                if let Some(mic) = self.mic.borrow_mut().as_mut() {
                    mic.apply(settings);
                }
            }
            Command::Reattack(on) => self.reattack.set(on),
            Command::Frames(on) => self.frames.set(on),
            Command::Octave(shift) => self.octave.set(shift),
            Command::Press(midi) => self.press(midi, true),
            Command::Release(midi) => self.press(midi, false),
            Command::Echo { on, instrument } => self.echo.set((on, instrument)),
            Command::Wake => self.wake(),
            Command::Session(id) => self.begin_session(id),
            Command::Prefetch(id) => {
                let connection = dom::get(&dom::window().navigator(), "connection");
                if connection.is_undefined() || dom::get(&connection, "saveData").as_bool() != Some(true) {
                    self.load(id, false);
                }
            }
            Command::NoteOff(id) | Command::Cancel(id) => self.cancel(id),
            Command::Silence => self.silence(),
            command @ (Command::NoteOn { .. }
            | Command::Play(_)
            | Command::Metronome { .. }
            | Command::Pattern { .. }
            | Command::Rhythm { .. }
            | Command::Clicks { .. }) => self.start_job(command),
        }
    }

    // --- looking away ---

    fn watch(self: &Rc<Self>) {
        let window: web_sys::EventTarget = dom::window().into();
        let document: web_sys::EventTarget = dom::document().into();
        let on = |target: &web_sys::EventTarget, name, run: fn(&Rc<Dev>, web_sys::Event)| {
            let me = self.me.clone();
            Listener::new(target, name, move |e| {
                if let Some(dev) = me.upgrade() {
                    run(&dev, e);
                }
            })
        };
        *self.watching.borrow_mut() = vec![
            on(&document, "visibilitychange", |dev, _| {
                if dom::document().hidden() {
                    dev.stay();
                    dev.stop(Source::Mic);
                    dev.say(Event::Away(Away::Hidden));
                }
            }),
            on(&window, "pagehide", |dev, _| dev.stop(Source::Mic)),
            on(&window, "blur", |dev, _| {
                let mut away = dev.away.get();
                let blur = away.blurred();
                dev.away.set(away);
                let me = dev.me.clone();
                *dev.blur.borrow_mut() = Some(Timer::new(AWAY_BLUR_MS, move || {
                    let Some(dev) = me.upgrade() else { return };
                    let mut away = dev.away.get();
                    if away.late(blur) {
                        dev.say(Event::Away(Away::Blurred));
                    }
                    dev.away.set(away);
                }));
            }),
            on(&window, "focus", |dev, _| dev.stay()),
            // A held Enter would press one button after another as the focus moves on.
            on(&document, "keydown", |_, e| {
                let key: &web_sys::KeyboardEvent = e.unchecked_ref();
                if !is_held_activation(&key.key(), key.repeat()) {
                    return;
                }
                let target = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
                if target.is_some_and(|t| t.closest("button, a[href]").ok().flatten().is_some()) {
                    e.prevent_default();
                }
            }),
        ];
    }

    fn stay(&self) {
        let mut away = self.away.get();
        away.clear();
        self.away.set(away);
        self.blur.borrow_mut().take();
    }
}

struct Open(Rc<Dev>);

impl Line for Open {
    fn emit(&self, name: &str, data: &str) {
        let said = (name.to_owned(), data.to_owned());
        if let Some(command) = Command::of(&said) {
            self.0.command(command);
        } else if let Some(ask) = Ask::of(&said) {
            self.0.files.ask(ask);
        }
    }

    fn leave(&self) {
        let dev = &self.0;
        dev.watching.borrow_mut().clear();
        dev.blur.borrow_mut().take();
        dev.session.borrow_mut().take();
        dev.silence();
        for source in [Source::Mic, Source::Midi, Source::Keys] {
            dev.stop(source);
        }
        if let Some(audio) = dev.audio.borrow_mut().take() {
            let _ = audio.ctx.close();
        }
    }
}

pub fn open(hear: Box<dyn Fn(Live)>) -> Box<dyn Line> {
    let hear: Rc<dyn Fn(Live)> = hear.into();
    let dev = Rc::new_cyclic(|me| Dev {
        me: me.clone(),
        files: files::Files::new(hear.clone()),
        hear,
        ids: Cell::new(0),
        audio: RefCell::default(),
        said: Cell::new(None),
        session: RefCell::default(),
        instruments: RefCell::default(),
        recent: RefCell::default(),
        tones: RefCell::default(),
        jobs: RefCell::default(),
        pending: RefCell::default(),
        echo: Cell::new((false, None)),
        echoed: RefCell::default(),
        inputs: RefCell::default(),
        switching: Cell::new(None),
        settings: Cell::new(MicSettings::default()),
        reattack: Cell::new(false),
        frames: Cell::new(false),
        octave: Cell::new(0),
        screen: RefCell::default(),
        mic: RefCell::default(),
        midi: RefCell::default(),
        keys: RefCell::default(),
        away: Cell::default(),
        blur: RefCell::default(),
        watching: RefCell::default(),
    });
    dev.watch();
    Box::new(Open(dev))
}
