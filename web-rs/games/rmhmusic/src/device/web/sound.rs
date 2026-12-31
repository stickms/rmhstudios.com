//! The audio context, the sound session, one note (sampled or the plain tone) and whatever runs on timers: held
//! notes, sequences, the metronome, patterns, rhythms and the timing check's clicks (`audio/voice.ts`,
//! `instruments/engine.ts`, `sequence.ts`, `metronome.ts`, `clicks.ts`, `pattern-playback.ts`, `rhythm-playback.ts`).

use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{AudioContext, AudioContextState, AudioNode, GainNode, OscillatorNode, OscillatorType};

use super::super::load::{Load, SLOW_MS};
use super::super::timing::{self, Click, Grid};
use super::super::zones::{chord_dice, strum_offsets};
use super::super::{Command, Event, InstrumentId, SYNTH_RELEASE_MS, Sequence, SoundStatus};
use super::Dev;
use super::dom::{self, Listener, Timer};
use crate::engine::notes::midi_to_freq;

const RESUME_TIMEOUT_MS: i32 = 3000;
const ATTACK_S: f64 = 0.01;
const PEAK: f64 = 0.18;
/// Voices of the plain tone at once.
const SYNTH_VOICES: usize = 6;

/// Start, stop and end are the scheduled source's.
pub fn scheduled(node: &web_sys::AudioNode) -> &web_sys::AudioScheduledSourceNode {
    node.unchecked_ref()
}

pub struct Audio {
    pub ctx: AudioContext,
    /// Gain 0.8 into a compressor, the safety net for chords.
    pub master: AudioNode,
    _state: Listener,
}

/// What a lesson's session settled on.
#[derive(Clone, Copy, PartialEq)]
pub enum Choice {
    Pending,
    Samples,
    Synth,
}

pub struct Session {
    pub id: InstrumentId,
    pub choice: Choice,
    wait: Option<Timer>,
}

/// A sounding note.
#[derive(Clone, Copy)]
pub enum Handle {
    Sampled(InstrumentId, u32),
    Synth(u32),
}

pub struct Tone {
    pub id: u32,
    osc: OscillatorNode,
    gain: GainNode,
    when: f64,
    peak: f64,
}

struct Beep {
    osc: OscillatorNode,
    gain: GainNode,
}

impl Drop for Beep {
    fn drop(&mut self) {
        // One that has ended by itself is stopped already, which is not an error worth hearing of.
        let _ = scheduled(&self.osc).stop();
        let _ = self.osc.disconnect();
        let _ = self.gain.disconnect();
    }
}

/// Everything one `id` has going. Dropping it silences and clears it; the notes are released by [`Dev::cancel`].
#[derive(Default)]
pub struct Job {
    /// Which job under this id this is: a timer of an earlier one does nothing.
    serial: u32,
    timers: Vec<Timer>,
    beeps: Vec<Beep>,
    notes: Vec<(u32, Handle)>,
    run: Option<Run>,
    grid: Option<Grid>,
}

struct Run {
    seq: Sequence,
    chord: bool,
    delays: Vec<f64>,
    begun: usize,
}

/// What a metronome is for.
#[derive(Clone, Copy)]
enum Beat {
    Metronome,
    /// The pattern's last click, by its place on the grid.
    Pattern {
        last: u32,
        per_bar: u32,
    },
}

impl Dev {
    /// The context, made on first use.
    pub fn audio(&self) -> Option<Rc<Audio>> {
        if let Some(audio) = self.audio.borrow().as_ref() {
            return Some(audio.clone());
        }
        let ctx = AudioContext::new().ok()?;
        let master = ctx.create_gain().ok()?;
        master.gain().set_value(0.8);
        let comp = ctx.create_dynamics_compressor().ok()?;
        comp.threshold().set_value(-12.0);
        comp.knee().set_value(12.0);
        comp.ratio().set_value(6.0);
        comp.attack().set_value(0.003);
        comp.release().set_value(0.15);
        master.connect_with_audio_node(&comp).ok()?;
        comp.connect_with_audio_node(&ctx.destination()).ok()?;
        let me = self.me.clone();
        let state = Listener::new(&ctx, "statechange", move |_| {
            if let Some(dev) = me.upgrade() {
                dev.session_wait();
                dev.status_changed();
            }
        });
        let audio = Rc::new(Audio { ctx, master: master.into(), _state: state });
        *self.audio.borrow_mut() = Some(audio.clone());
        Some(audio)
    }

    fn running(&self) -> bool {
        self.audio.borrow().as_ref().is_some_and(|a| a.ctx.state() == AudioContextState::Running)
    }

    fn status(&self) -> SoundStatus {
        let Some(audio) = self.audio.borrow().clone() else { return SoundStatus::Asleep };
        match audio.ctx.state() {
            AudioContextState::Closed => SoundStatus::None,
            AudioContextState::Running => {
                let pending = self.session.borrow().as_ref().is_some_and(|s| s.choice == Choice::Pending);
                if pending { SoundStatus::Loading } else { SoundStatus::Ready }
            }
            _ => SoundStatus::Asleep,
        }
    }

    /// Says the status when it is not what was said last.
    pub fn status_changed(&self) {
        let status = self.status();
        let fallback = self.session.borrow().as_ref().filter(|s| s.choice == Choice::Synth).map(|s| s.id);
        if self.said.replace(Some((status, fallback))) != Some((status, fallback)) {
            self.say(Event::Sound { status, fallback });
        }
    }

    /// Asks the context to run (at once, while still inside the press) and hears whether it did.
    fn resume(self: &Rc<Self>, then: impl FnOnce(&Rc<Dev>, bool) + 'static) {
        let Some(audio) = self.audio() else {
            self.say(Event::Sound { status: SoundStatus::None, fallback: None });
            return then(self, false);
        };
        if audio.ctx.state() == AudioContextState::Running {
            return then(self, true);
        }
        let asked = audio.ctx.resume();
        let dev = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(promise) = asked {
                let _ = dom::within(promise, RESUME_TIMEOUT_MS).await;
            }
            then(&dev, dev.running());
        });
    }

    pub fn wake(self: &Rc<Self>) {
        self.resume(|dev, _| {
            dev.said.set(None);
            dev.status_changed();
        });
    }

    // --- the session ---

    pub fn begin_session(self: &Rc<Self>, id: Option<InstrumentId>) {
        *self.session.borrow_mut() = id.map(|id| Session { id, choice: Choice::Pending, wait: None });
        if let Some(id) = id {
            self.audio();
            if matches!(self.load_of(id), Load::Ready) {
                self.decide(id, Choice::Samples);
            } else {
                self.session_wait();
                self.load(id, true);
                // Without Web Audio the load has failed already.
                self.session_loaded(id);
            }
        }
        self.status_changed();
    }

    /// The wait counts from when sound can play, not from when the page was opened.
    fn session_wait(self: &Rc<Self>) {
        if !self.running() {
            return;
        }
        let mut session = self.session.borrow_mut();
        let Some(session) = session.as_mut().filter(|s| s.choice == Choice::Pending && s.wait.is_none()) else {
            return;
        };
        let (me, id) = (self.me.clone(), session.id);
        session.wait = Some(Timer::new(SLOW_MS, move || {
            if let Some(dev) = me.upgrade() {
                dev.decide(id, Choice::Synth);
                dev.status_changed();
            }
        }));
    }

    fn decide(&self, id: InstrumentId, choice: Choice) {
        if let Some(s) = self.session.borrow_mut().as_mut()
            && s.id == id
            && s.choice == Choice::Pending
        {
            s.choice = choice;
        }
    }

    /// An instrument's load ended.
    pub fn session_loaded(&self, id: InstrumentId) {
        match self.load_of(id) {
            Load::Ready => self.decide(id, Choice::Samples),
            Load::Failed { .. } => self.decide(id, Choice::Synth),
            Load::Idle | Load::Loading { .. } => {}
        }
        self.status_changed();
    }

    // --- one note ---

    /// Starts a note `delay` seconds from now. None when nothing will sound: no Web Audio, or the session is still
    /// deciding (the note is dropped, so the timbre never changes in the middle of a lesson).
    pub fn play_note(
        &self,
        midi: i32,
        velocity: f64,
        instrument: Option<InstrumentId>,
        chord_of: usize,
        delay: f64,
    ) -> Option<Handle> {
        let audio = self.audio()?;
        match audio.ctx.state() {
            AudioContextState::Closed => return None,
            AudioContextState::Suspended => drop(audio.ctx.resume()),
            _ => {}
        }
        let when = audio.ctx.current_time() + delay.max(0.0);
        let mut samples = instrument;
        if let (Some(id), Some(session)) = (instrument, self.session.borrow().as_ref())
            && session.id == id
        {
            match session.choice {
                Choice::Pending => return None,
                Choice::Synth => samples = None,
                Choice::Samples => {}
            }
        }
        if let Some(id) = samples
            && let Some(voice) = self.play_sample(&audio, id, midi, velocity, chord_of, when)
        {
            return Some(Handle::Sampled(id, voice));
        }
        self.play_tone(&audio, midi, velocity, chord_of, when).map(Handle::Synth)
    }

    fn play_tone(&self, audio: &Audio, midi: i32, velocity: f64, chord_of: usize, when: f64) -> Option<u32> {
        while self.tones.borrow().len() >= SYNTH_VOICES {
            let oldest = self.tones.borrow()[0].id;
            self.stop_tone(oldest);
        }
        let ctx = &audio.ctx;
        let osc = ctx.create_oscillator().ok()?;
        let gain = ctx.create_gain().ok()?;
        osc.set_type(OscillatorType::Triangle);
        osc.frequency().set_value(midi_to_freq(f64::from(midi)) as f32);
        let chord = if chord_of > 1 { (1.0 / (chord_of as f64 / 3.0).sqrt()).min(1.0) } else { 1.0 };
        let peak = PEAK * velocity.clamp(0.05, 1.0) * chord;
        let _ = gain.gain().set_value_at_time(0.0, when);
        let _ = gain.gain().linear_ramp_to_value_at_time(peak as f32, when + ATTACK_S);
        osc.connect_with_audio_node(&gain).ok()?;
        gain.connect_with_audio_node(&ctx.destination()).ok()?;
        scheduled(&osc).start_with_when(when).ok()?;
        let id = self.next();
        self.tones.borrow_mut().push(Tone { id, osc, gain, when, peak });
        Some(id)
    }

    fn stop_tone(&self, id: u32) {
        let Some(audio) = self.audio.borrow().clone() else { return };
        let mut tones = self.tones.borrow_mut();
        let Some(at) = tones.iter().position(|t| t.id == id) else { return };
        let tone = tones.remove(at);
        let t = audio.ctx.current_time();
        let (osc, gain) = (tone.osc.clone(), tone.gain.clone());
        let ended = Closure::once_into_js(move || {
            let _ = osc.disconnect();
            let _ = gain.disconnect();
        });
        scheduled(&tone.osc).set_onended(Some(ended.unchecked_ref()));
        // Let go before it starts (a strum cancelled half way): it never sounds.
        if t < tone.when {
            let _ = scheduled(&tone.osc).stop_with_when(t);
            return;
        }
        let level = if t >= tone.when + ATTACK_S { tone.peak } else { tone.peak * (t - tone.when) / ATTACK_S };
        let release = SYNTH_RELEASE_MS / 1000.0;
        let param = tone.gain.gain();
        let _ = param.cancel_scheduled_values(t);
        let _ = param.set_value_at_time(level as f32, t);
        let _ = param.set_target_at_time(0.0, t, release / 4.0);
        let _ = scheduled(&tone.osc).stop_with_when(t + release);
    }

    pub fn stop_note(&self, note: Handle) {
        match note {
            Handle::Synth(id) => self.stop_tone(id),
            Handle::Sampled(id, voice) => self.stop_sample(id, voice),
        }
    }

    // --- what has an id ---

    pub fn cancel(&self, id: u32) {
        self.pending.borrow_mut().remove(&id);
        let job = self.jobs.borrow_mut().remove(&id);
        if let Some(job) = job {
            for &(_, note) in &job.notes {
                self.stop_note(note);
            }
        }
    }

    pub fn silence(&self) {
        let ids: Vec<u32> = self.jobs.borrow().keys().chain(self.pending.borrow().keys()).copied().collect();
        for id in ids {
            self.cancel(id);
        }
        let echoed = std::mem::take(&mut *self.echoed.borrow_mut());
        for (_, note) in echoed {
            self.stop_note(note);
        }
    }

    /// Starts what has an id once sound runs; `Refused` when it cannot.
    pub fn start_job(self: &Rc<Self>, command: Command) {
        let id = match &command {
            Command::NoteOn { id, .. }
            | Command::Metronome { id, .. }
            | Command::Pattern { id, .. }
            | Command::Rhythm { id, .. }
            | Command::Clicks { id, .. } => *id,
            Command::Play(seq) => seq.id,
            _ => return,
        };
        self.cancel(id);
        let ticket = self.next();
        self.pending.borrow_mut().insert(id, ticket);
        self.resume(move |dev, running| {
            // Cancelled or replaced while waking.
            if dev.pending.borrow().get(&id) != Some(&ticket) {
                return;
            }
            dev.pending.borrow_mut().remove(&id);
            dev.status_changed();
            let loading = matches!(command, Command::Play(_)) && dev.status() == SoundStatus::Loading;
            if !running || loading || !dev.begin(id, command) {
                dev.say(Event::Refused(id));
            }
        });
    }

    fn begin(self: &Rc<Self>, id: u32, command: Command) -> bool {
        let Some(audio) = self.audio() else { return false };
        let serial = self.next();
        self.jobs.borrow_mut().insert(id, Job { serial, ..Job::default() });
        match command {
            Command::NoteOn { midi, velocity, instrument, .. } => {
                if let Some(note) = self.play_note(midi, velocity, instrument, 1, 0.0) {
                    self.job(id, serial, |job| job.notes.push((0, note)));
                }
            }
            Command::Play(seq) => return self.sequence(id, serial, seq),
            Command::Metronome { bpm, beats_per_bar, count, .. } => {
                let grid = |start| Grid::new(bpm, beats_per_bar, count, start);
                self.metronome(&audio, id, serial, grid, Beat::Metronome);
            }
            Command::Pattern { bpm, beats_per_bar, .. } => {
                let per_bar = beats_per_bar.max(1);
                let clicks = timing::PATTERN_BARS * per_bar + 1;
                let grid = |start| Grid::new(bpm, per_bar, Some(clicks), start);
                self.metronome(&audio, id, serial, grid, Beat::Pattern { last: clicks - 1, per_bar });
            }
            Command::Rhythm { bpm, clicks, .. } => self.rhythm(&audio, id, serial, bpm, &clicks),
            Command::Clicks { count, beat_s, lead_s, click_s, .. } => {
                self.clicks(&audio, id, serial, count, beat_s, lead_s, click_s);
            }
            _ => return false,
        }
        true
    }

    /// The job, if it is still the one a timer was set for.
    fn job<T>(&self, id: u32, serial: u32, f: impl FnOnce(&mut Job) -> T) -> Option<T> {
        self.jobs.borrow_mut().get_mut(&id).filter(|j| j.serial == serial).map(f)
    }

    /// A timer of a job.
    fn later(self: &Rc<Self>, id: u32, serial: u32, ms: f64, run: impl FnOnce(&Rc<Dev>) + 'static) {
        let me = self.me.clone();
        let mut run = Some(run);
        let timer = Timer::new(ms, move || {
            if let (Some(dev), Some(run)) = (me.upgrade(), run.take())
                && dev.job(id, serial, |_| ()).is_some()
            {
                run(&dev);
            }
        });
        self.job(id, serial, |job| job.timers.push(timer));
    }

    // --- sequences ---

    fn sequence(self: &Rc<Self>, id: u32, serial: u32, seq: Sequence) -> bool {
        let n = seq.notes.len();
        if n == 0 {
            return false;
        }
        let chord = timing::is_chord(&seq.gaps_ms, n);
        // A chord strums low to high on a strummed instrument, a few ms apart.
        let mut delays = vec![0.0; n];
        if chord {
            let strum = seq.instrument.map_or(0.0, |i| i.meta().strum_ms);
            let offsets = strum_offsets(n, strum, chord_dice(&seq.notes));
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by_key(|&i| seq.notes[i]);
            for (at, &i) in order.iter().enumerate() {
                delays[i] = offsets[at];
            }
        }
        let one_by_one = !chord && (seq.gaps_ms.len() > 1 || timing::gap_after(&seq.gaps_ms, 0) > 0.0);
        self.job(id, serial, |job| job.run = Some(Run { seq, chord, delays, begun: 0 }));
        for i in 0..if one_by_one { 1 } else { n } {
            self.request(id, serial, i);
        }
        true
    }

    /// Asks for note `i`; the rest follows when it has started.
    fn request(self: &Rc<Self>, id: u32, serial: u32, i: usize) {
        let Some(Some((midi, velocity, instrument, chord_of, delay))) = self.job(id, serial, |job| {
            let run = job.run.as_ref()?;
            let of = if run.chord { run.seq.notes.len() } else { 1 };
            Some((*run.seq.notes.get(i)?, run.seq.velocity.unwrap_or(0.8), run.seq.instrument, of, run.delays[i]))
        }) else {
            return;
        };
        let Some(note) = self.play_note(midi, velocity, instrument, chord_of, delay) else { return };
        self.job(id, serial, |job| job.notes.push((i as u32, note)));
        if delay > 0.0 {
            self.later(id, serial, delay * 1000.0, move |dev| dev.started(id, serial, i));
        } else {
            self.started(id, serial, i);
        }
    }

    fn started(self: &Rc<Self>, id: u32, serial: u32, i: usize) {
        let Some(Some((hold, begun, len, gap, chord, melody))) = self.job(id, serial, |job| {
            let run = job.run.as_mut()?;
            run.begun += 1;
            let gap = timing::gap_after(&run.seq.gaps_ms, i);
            let hold = timing::hold_of(&run.seq.holds_ms, i, run.chord);
            Some((hold, run.begun, run.seq.notes.len(), gap, run.chord, run.seq.gaps_ms.len() > 1))
        }) else {
            return;
        };
        self.later(id, serial, hold, move |dev| {
            let note = dev.job(id, serial, |job| {
                let at = job.notes.iter().position(|(at, _)| *at == i as u32)?;
                Some(job.notes.remove(at).1)
            });
            if let Some(Some(note)) = note {
                dev.stop_note(note);
            }
        });
        self.say(Event::NoteStarted { id, index: i as u32 });
        if begun == len {
            self.say(Event::Heard(id));
        } else if !chord && (melody || gap > 0.0) && i + 1 < len {
            self.later(id, serial, gap, move |dev| dev.request(id, serial, i + 1));
        }
    }

    // --- clicks ---

    /// One neutral click at audio time `at`.
    fn beep(audio: &Audio, at: f64, freq: f64, peak: f64, length: f64) -> Option<Beep> {
        let osc = audio.ctx.create_oscillator().ok()?;
        let gain = audio.ctx.create_gain().ok()?;
        osc.frequency().set_value(freq as f32);
        let _ = gain.gain().set_value_at_time(0.0, at);
        let _ = gain.gain().linear_ramp_to_value_at_time(peak as f32, at + 0.002);
        let _ = gain.gain().exponential_ramp_to_value_at_time(0.0001, at + length);
        osc.connect_with_audio_node(&gain).ok()?;
        gain.connect_with_audio_node(&audio.ctx.destination()).ok()?;
        scheduled(&osc).start_with_when(at).ok()?;
        let _ = scheduled(&osc).stop_with_when(at + length);
        Some(Beep { osc, gain })
    }

    fn latency_ms(audio: &Audio) -> f64 {
        let of = |name| dom::get(&audio.ctx, name).as_f64();
        timing::latency_ms(of("outputLatency"), of("baseLatency"))
    }

    /// Ms to add to an audio time in ms to get `performance.now()`'s clock.
    fn clock_offset(audio: &Audio) -> f64 {
        let stamp = dom::get(&audio.ctx, "getOutputTimestamp");
        let stamp = stamp
            .dyn_ref::<js_sys::Function>()
            .and_then(|f| f.call0(&audio.ctx).ok())
            .and_then(|s| Some((dom::get(&s, "contextTime").as_f64()?, dom::get(&s, "performanceTime").as_f64()?)));
        timing::clock_offset_ms(dom::now(), audio.ctx.current_time(), Self::latency_ms(audio), stamp)
    }

    fn metronome(self: &Rc<Self>, audio: &Audio, id: u32, serial: u32, grid: impl FnOnce(f64) -> Grid, kind: Beat) {
        let now = audio.ctx.current_time();
        let mut grid = grid(now + timing::LEAD_S);
        let offset = Self::clock_offset(audio);
        let first = grid.first(now);
        self.job(id, serial, |job| job.grid = Some(grid));
        if let Some(click) = first {
            self.click(id, serial, click, offset, kind);
        }
        self.tick(id, serial, offset, kind);
    }

    fn tick(self: &Rc<Self>, id: u32, serial: u32, offset: f64, kind: Beat) {
        let Some(audio) = self.audio() else { return };
        let now = audio.ctx.current_time();
        let Some(Some((clicks, skipped, done))) = self.job(id, serial, |job| {
            job.timers.clear();
            // Clicks long over are let go.
            let extra = job.beeps.len().saturating_sub(8);
            job.beeps.drain(..extra);
            let grid = job.grid.as_mut()?;
            let before = grid.skipped;
            let clicks = grid.due(now);
            Some((clicks, before == 0 && grid.skipped > 0, grid.done()))
        }) else {
            return;
        };
        if skipped {
            self.say(Event::Skipped(id));
        }
        // The next wake first: a pattern's last click sets a timer of its own after it.
        if !done {
            self.later(id, serial, f64::from(timing::TIMER_MS), move |dev| dev.tick(id, serial, offset, kind));
        }
        for click in clicks {
            self.click(id, serial, click, offset, kind);
        }
    }

    fn click(self: &Rc<Self>, id: u32, serial: u32, click: Click, offset: f64, kind: Beat) {
        let Some(audio) = self.audio() else { return };
        let (freq, peak) = timing::accent_of(click.beat);
        if let Some(beep) = Self::beep(&audio, click.at, freq, peak, timing::CLICK_S) {
            self.job(id, serial, |job| job.beeps.push(beep));
        }
        let at = click.at * 1000.0 + offset;
        match kind {
            Beat::Metronome => self.say(Event::Beat { id, beat: click.beat, bar: click.bar, at }),
            Beat::Pattern { last, per_bar } => {
                // By grid place, not by how many were scheduled: a skipped click does not shift it.
                if click.bar * per_bar + click.beat == last {
                    let ms = (at - dom::now()).max(0.0) + Self::latency_ms(&audio) + timing::CLICK_S * 1000.0;
                    self.later(id, serial, ms, move |dev| {
                        dev.cancel(id);
                        dev.say(Event::Heard(id));
                    });
                }
            }
        }
    }

    /// A written rhythm, all on the audio clock at once; the timers only say what sounds now.
    fn rhythm(self: &Rc<Self>, audio: &Audio, id: u32, serial: u32, bpm: f64, clicks: &[(f64, u32)]) {
        let per_beat = 60.0 / timing::clamp_bpm(bpm);
        let t0 = audio.ctx.current_time() + timing::PLAYBACK_LEAD_S;
        let latency = Self::latency_ms(audio);
        let until = |at: f64| ((at - audio.ctx.current_time()) * 1000.0).max(0.0) + latency;
        for (k, &(beats, note)) in clicks.iter().enumerate() {
            let at = t0 + beats * per_beat;
            let freq = if k == 0 { 1500.0 } else { 1000.0 };
            if let Some(beep) = Self::beep(audio, at, freq, 0.3, timing::CLICK_S) {
                self.job(id, serial, |job| job.beeps.push(beep));
            }
            self.later(id, serial, until(at), move |dev| dev.say(Event::RhythmNote { id, note: Some(note) }));
        }
        let last = clicks.last().map_or(0.0, |c| c.0);
        self.later(id, serial, until(t0 + last * per_beat) + timing::CLICK_S * 1000.0, move |dev| {
            dev.say(Event::RhythmNote { id, note: None });
            dev.say(Event::Heard(id));
        });
    }

    /// The timing check's beeps.
    #[allow(clippy::too_many_arguments)]
    fn clicks(
        self: &Rc<Self>,
        audio: &Audio,
        id: u32,
        serial: u32,
        count: u32,
        beat_s: f64,
        lead_s: f64,
        click_s: f64,
    ) {
        let offset = Self::clock_offset(audio);
        let t0 = audio.ctx.current_time() + lead_s;
        let mut times = Vec::new();
        for i in 0..count {
            let at = t0 + f64::from(i) * beat_s;
            let freq = if i == 0 { 1500.0 } else { 1000.0 };
            if let Some(beep) = Self::beep(audio, at, freq, 0.3, click_s) {
                self.job(id, serial, |job| job.beeps.push(beep));
            }
            times.push(at * 1000.0 + offset);
        }
        let end = times.last().map_or(0.0, |t| t + beat_s * 1000.0 - dom::now());
        self.say(Event::Clicks { id, times });
        self.later(id, serial, end, move |dev| dev.say(Event::Done(id)));
    }
}
