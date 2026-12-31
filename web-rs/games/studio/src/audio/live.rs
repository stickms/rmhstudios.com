//! The live side (`StudioEngine`, `TransportController`, `useRecording`'s synths): the audio context, a transport
//! with a lookahead scheduler, the metronome, the count-in and the synth that sounds a take. As in the TypeScript,
//! playback moves the playhead and clicks the metronome; clips are heard in the export.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{AudioContext, AudioContextState, AudioNode, GainNode, OscillatorNode, OscillatorType};

use super::plan::{LEAD, LEAD_DB, frequency};
use super::voices::{click, db_to_gain, tone};
use crate::engine::app::Event;

const TICK_MS: i32 = 25;
/// How far ahead sounds are scheduled, in seconds.
const AHEAD: f64 = 0.1;

#[derive(Default)]
struct Transport {
    started: bool,
    /// The position at `anchor` (context time), in beats.
    base: f64,
    anchor: f64,
    bpm: f64,
    looping: bool,
    loop_start: f64,
    loop_end: f64,
    metronome: bool,
    beats_per_bar: u32,
    next_click: f64,
    sixteenth: i64,
    timer: Option<(i32, Closure<dyn FnMut()>)>,
}

impl Transport {
    fn beats(&self, now: f64) -> f64 {
        if self.started { self.base + (now - self.anchor).max(0.0) * self.bpm / 60.0 } else { self.base }
    }
    fn time_of(&self, beat: f64) -> f64 {
        self.anchor + (beat - self.base) * 60.0 / self.bpm
    }
    fn re_anchor(&mut self, now: f64) {
        self.base = self.beats(now);
        self.anchor = now;
    }
}

struct Held {
    pitch: i32,
    at: f64,
    peak: f64,
    osc: OscillatorNode,
    amp: GainNode,
}

#[derive(Default)]
struct Live {
    ctx: Option<AudioContext>,
    send: Option<Rc<dyn Fn(Event)>>,
    transport: Transport,
    held: Vec<Held>,
    count_in: Vec<OscillatorNode>,
    count_in_timer: Option<(i32, Closure<dyn FnMut()>)>,
}

thread_local! {
    static LIVE: RefCell<Live> = RefCell::default();
}

fn with<T>(f: impl FnOnce(&mut Live) -> T) -> T {
    LIVE.with_borrow_mut(f)
}

fn say(event: Event) {
    let send = with(|l| l.send.clone());
    if let Some(send) = send {
        send(event);
    }
}

pub(crate) fn attach(send: Rc<dyn Fn(Event)>) {
    with(|l| l.send = Some(send));
}

/// The context, made and resumed. Call it from a press, so that the browser lets it start.
pub(crate) fn context() -> Option<AudioContext> {
    let (ctx, new) = with(|l| {
        if let Some(ctx) = &l.ctx {
            return (Some(ctx.clone()), false);
        }
        l.ctx = AudioContext::new().ok();
        (l.ctx.clone(), true)
    });
    let ctx = ctx?;
    if ctx.state() == AudioContextState::Suspended {
        let _ = ctx.resume();
    }
    if new {
        say(Event::AudioReady(f64::from(ctx.sample_rate())));
    }
    Some(ctx)
}

fn now() -> f64 {
    with(|l| l.ctx.as_ref().map_or(0.0, AudioContext::current_time))
}

/// `transport.seconds`.
pub(crate) fn seconds() -> f64 {
    let now = now();
    with(|l| if l.transport.bpm > 0.0 { l.transport.beats(now) * 60.0 / l.transport.bpm } else { 0.0 })
}

pub(crate) struct Settings {
    pub playing: bool,
    pub bpm: f64,
    pub beats_per_bar: u32,
    pub looping: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub metronome: bool,
}

/// Brings the transport to what the store says.
pub(crate) fn set(s: &Settings) {
    let ready = with(|l| l.ctx.is_some());
    if !ready && (!s.playing || context().is_none()) {
        with(|l| l.transport.bpm = s.bpm);
        return;
    }
    let now = now();
    let run = with(|l| {
        let t = &mut l.transport;
        if t.bpm != s.bpm {
            t.re_anchor(now);
            t.bpm = s.bpm.max(1.0);
        }
        (t.looping, t.loop_start, t.loop_end) = (s.looping, s.loop_start, s.loop_end);
        t.beats_per_bar = s.beats_per_bar.max(1);
        if s.metronome && !t.metronome {
            t.next_click = t.beats(now).ceil();
        }
        t.metronome = s.metronome;
        (s.playing != t.started).then_some(s.playing)
    });
    match run {
        Some(true) => start(),
        Some(false) => pause(),
        None => {}
    }
}

/// `transport.seconds = beat * 60 / bpm`.
fn seek(beat: f64, bpm: f64) {
    let now = now();
    with(|l| {
        let t = &mut l.transport;
        (t.base, t.anchor, t.bpm) = (beat, now, bpm.max(1.0));
        t.next_click = beat.ceil();
        t.sixteenth = -1;
    });
}

fn start() {
    if context().is_none() {
        return;
    }
    let now = now();
    with(|l| {
        let t = &mut l.transport;
        if t.started {
            return;
        }
        t.started = true;
        t.anchor = now;
        t.next_click = t.base.ceil();
        t.sixteenth = -1;
    });
    let frame = Closure::<dyn FnMut()>::new(tick);
    let Some(window) = web_sys::window() else { return };
    let id = window
        .set_interval_with_callback_and_timeout_and_arguments_0(frame.as_ref().unchecked_ref(), TICK_MS)
        .unwrap_or(0);
    with(|l| l.transport.timer = Some((id, frame)));
}

fn pause() {
    let now = now();
    let timer = with(|l| {
        let t = &mut l.transport;
        t.re_anchor(now);
        t.started = false;
        t.timer.take()
    });
    if let (Some((id, _)), Some(window)) = (&timer, web_sys::window()) {
        window.clear_interval_with_handle(*id);
    }
}

fn tick() {
    let Some(ctx) = with(|l| l.ctx.clone()) else { return };
    let now = ctx.current_time();
    let out: AudioNode = ctx.destination().unchecked_into();
    let mut clicks = Vec::new();
    let position = with(|l| {
        let t = &mut l.transport;
        if t.looping && t.loop_end > t.loop_start && t.base < t.loop_end && t.time_of(t.loop_end) <= now + AHEAD {
            // Clicks before the turn are placed already; go back to the start at its time.
            while t.metronome && t.next_click < t.loop_end {
                clicks.push((t.next_click, t.time_of(t.next_click)));
                t.next_click += 1.0;
            }
            t.anchor = t.time_of(t.loop_end);
            t.base = t.loop_start;
            t.next_click = t.loop_start.ceil();
        }
        while t.metronome && t.time_of(t.next_click) <= now + AHEAD {
            clicks.push((t.next_click, t.time_of(t.next_click)));
            t.next_click += 1.0;
        }
        let beats = t.beats(now);
        let sixteenth = (beats * 4.0).floor() as i64;
        let changed = sixteenth != t.sixteenth;
        t.sixteenth = sixteenth;
        changed.then_some(sixteenth as f64 / 4.0)
    });
    let (per_bar, bpm) = with(|l| (l.transport.beats_per_bar, l.transport.bpm));
    for (beat, at) in clicks {
        let down = (beat.round() as i64).rem_euclid(i64::from(per_bar)) == 0;
        let _ = click(&ctx, &out, down, at.max(now), bpm);
    }
    if let Some(beat) = position {
        say(Event::Beat(beat));
    }
}

// ── The count-in and the take ───────────────────────────────────────────────

pub(crate) fn count_in(run: u32, clicks: u32, beat_ms: f64) {
    cancel_count_in();
    let Some(ctx) = context() else {
        say(Event::EngineFailed(run));
        return;
    };
    let out: AudioNode = ctx.destination().unchecked_into();
    let now = ctx.current_time();
    let nodes: Vec<OscillatorNode> = (0..clicks)
        .filter_map(|i| click(&ctx, &out, i == 0, now + f64::from(i) * beat_ms / 1000.0, 60_000.0 / beat_ms).ok())
        .collect();
    let done = Closure::<dyn FnMut()>::new(move || say(Event::CountInDone(run)));
    let Some(window) = web_sys::window() else { return };
    let ms = (f64::from(clicks) * beat_ms) as i32;
    let id = window.set_timeout_with_callback_and_timeout_and_arguments_0(done.as_ref().unchecked_ref(), ms);
    with(|l| {
        l.count_in = nodes;
        l.count_in_timer = id.ok().map(|id| (id, done));
    });
}

fn cancel_count_in() {
    let (nodes, timer) = with(|l| (std::mem::take(&mut l.count_in), l.count_in_timer.take()));
    for node in nodes {
        let _ = node.stop();
    }
    if let (Some((id, _)), Some(window)) = (&timer, web_sys::window()) {
        window.clear_timeout_with_handle(*id);
    }
    // The closure may be the one running; it is dropped after it returns.
    if let Some((_, closure)) = timer {
        closure.forget();
    }
}

/// Rolls the transport from `beat` for a take.
pub(crate) fn roll(run: u32, beat: f64, bpm: f64) {
    if context().is_none() {
        say(Event::EngineFailed(run));
        return;
    }
    seek(beat, bpm);
    start();
    say(Event::Rolled { run, seconds: seconds() });
}

/// Ends a count-in or a take; `rolled` says a take's end time is wanted.
pub(crate) fn end_take(rolled: bool) {
    cancel_count_in();
    let end = seconds();
    let pitches: Vec<i32> = with(|l| l.held.iter().map(|h| h.pitch).collect());
    for pitch in pitches {
        monitor_off(pitch);
    }
    if rolled {
        say(Event::TakeEnded(end));
    }
}

/// Sounds a note played into a take.
pub(crate) fn monitor_on(pitch: i32, velocity: f64) {
    let Some(ctx) = context() else { return };
    monitor_off(pitch);
    let out: AudioNode = ctx.destination().unchecked_into();
    let now = ctx.current_time();
    let Ok((osc, amp)) = tone(&ctx, &out, OscillatorType::Triangle, frequency(pitch), now, f64::INFINITY) else {
        return;
    };
    let peak = velocity / 127.0 * db_to_gain(LEAD_DB);
    let gain = amp.gain();
    let _ = gain.set_value_at_time(0.0, now);
    let _ = gain.linear_ramp_to_value_at_time(peak as f32, now + LEAD.attack);
    let _ = gain.set_target_at_time((peak * LEAD.sustain) as f32, now + LEAD.attack, LEAD.decay / 4.0);
    with(|l| l.held.push(Held { pitch, at: now, peak, osc, amp }));
}

pub(crate) fn monitor_off(pitch: i32) {
    let now = now();
    let held = with(|l| l.held.iter().position(|h| h.pitch == pitch).map(|i| l.held.remove(i)));
    let Some(h) = held else { return };
    let gain = h.amp.gain();
    let _ = gain.cancel_scheduled_values(now);
    let _ = gain.set_value_at_time(LEAD.level(h.peak, now - h.at) as f32, now);
    let _ = gain.linear_ramp_to_value_at_time(0.0, now + LEAD.release);
    let _ = h.osc.stop_with_when(now + LEAD.release);
}
