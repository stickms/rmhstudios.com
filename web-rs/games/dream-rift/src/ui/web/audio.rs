//! The sound (`engine/sound/`): the effects and the nine looping tracks made with oscillators and noise, the tracks
//! scheduled a tenth of a second ahead of the sound clock, and the recorded music the manifest names.

use std::cell::RefCell;
use std::rc::Rc;

use kit::browser::wasm_bindgen::JsCast;
use kit::browser::wasm_bindgen::prelude::Closure;
use kit::js::mulberry32;
use web_sys::{
    AudioBuffer, AudioContext, AudioContextState, AudioNode, AudioScheduledSourceNode, BiquadFilterType, GainNode,
    HtmlAudioElement, OscillatorType,
};

use super::super::manifest::Manifest;
use crate::engine::data::{self, ART, Track};

const LOOKAHEAD: f64 = 0.1;
const TICK_MS: i32 = 25;
const FADE: f64 = 0.6;
/// `shot` and `graze` fire almost every frame: a repeat within this is dropped.
const RAPID_MS: f64 = 30.0;

struct State {
    context: Option<AudioContext>,
    master: Option<GainNode>,
    sfx_bus: Option<GainNode>,
    track_bus: Option<GainNode>,
    noise: Option<AudioBuffer>,
    music_on: bool,
    music_vol: f64,
    sfx_on: bool,
    sfx_vol: f64,
    /// What should be playing.
    wanted: Option<&'static str>,
    /// What the scheduler is playing.
    track: Option<(&'static str, &'static Track)>,
    next: f64,
    step: usize,
    bar: usize,
    timer: Option<i32>,
    urls: std::collections::BTreeMap<String, String>,
    file: Option<(String, HtmlAudioElement)>,
    /// A press has been seen: the browser lets sound begin.
    woken: bool,
    last: [f64; 2],
    dice: i32,
}

pub struct Audio(Rc<RefCell<State>>);

fn mtof(midi: f64) -> f64 {
    440.0 * 2.0f64.powf((midi - 69.0) / 12.0)
}

fn degree_to_midi(root: i32, scale: &[i32], degree: i32) -> f64 {
    let len = scale.len().max(1) as i32;
    f64::from(root + degree.div_euclid(len) * 12 + scale.get(degree.rem_euclid(len) as usize).copied().unwrap_or(0))
}

fn gain(context: &AudioContext, into: &AudioNode, value: f64) -> Option<GainNode> {
    let node = context.create_gain().ok()?;
    node.gain().set_value(value as f32);
    node.connect_with_audio_node(into).ok()?;
    Some(node)
}

/// Lets go of a voice's nodes when its source has ended.
fn after(source: &AudioScheduledSourceNode, nodes: Vec<AudioNode>) {
    let ended = Closure::once_into_js(move || {
        for node in &nodes {
            let _ = node.disconnect();
        }
    });
    source.set_onended(Some(ended.unchecked_ref()));
}

impl State {
    /// The context, made at the first sound after a press.
    fn context(&mut self) -> Option<AudioContext> {
        if !self.woken {
            return None;
        }
        if self.context.is_none() {
            let context = AudioContext::new().ok()?;
            let master = gain(&context, &context.destination(), 1.0)?;
            self.sfx_bus = gain(&context, &master, self.sfx_vol);
            self.master = Some(master);
            self.context = Some(context);
        }
        self.context.clone()
    }

    fn noise(&mut self, context: &AudioContext) -> Option<AudioBuffer> {
        if self.noise.is_none() {
            let rate = context.sample_rate();
            let samples: Vec<f32> =
                (0..(rate * 0.5) as u32).map(|_| (mulberry32(&mut self.dice) * 2.0 - 1.0) as f32).collect();
            let buffer = context.create_buffer(1, samples.len() as u32, rate).ok()?;
            buffer.copy_to_channel(&samples, 0).ok()?;
            self.noise = Some(buffer);
        }
        self.noise.clone()
    }

    // ── effects ──

    #[allow(clippy::too_many_arguments)]
    fn tone(&mut self, kind: OscillatorType, f0: f64, f1: f64, peak: f64, dur: f64, t: f64) -> Option<()> {
        let context = self.context()?;
        let bus = self.sfx_bus.clone()?;
        let osc = context.create_oscillator().ok()?;
        let g = context.create_gain().ok()?;
        osc.set_type(kind);
        osc.frequency().set_value_at_time(f0 as f32, t).ok()?;
        if f1 != f0 {
            osc.frequency().exponential_ramp_to_value_at_time(f1.max(1.0) as f32, t + dur).ok()?;
        }
        g.gain().set_value_at_time(0.0001, t).ok()?;
        g.gain().exponential_ramp_to_value_at_time(peak as f32, t + (dur * 0.2).min(0.008)).ok()?;
        g.gain().exponential_ramp_to_value_at_time(0.0001, t + dur).ok()?;
        osc.connect_with_audio_node(&g).ok()?;
        g.connect_with_audio_node(&bus).ok()?;
        osc.start_with_when(t).ok()?;
        let source: &AudioScheduledSourceNode = &osc;
        source.stop_with_when(t + dur + 0.02).ok()?;
        after(source, vec![osc.clone().into(), g.into()]);
        Some(())
    }

    fn noise_hit(&mut self, kind: BiquadFilterType, f0: f64, f1: f64, peak: f64, dur: f64, t: f64) -> Option<()> {
        let context = self.context()?;
        let bus = self.sfx_bus.clone()?;
        let buffer = self.noise(&context)?;
        let source = context.create_buffer_source().ok()?;
        let filter = context.create_biquad_filter().ok()?;
        let g = context.create_gain().ok()?;
        source.set_buffer(Some(&buffer));
        filter.set_type(kind);
        filter.q().set_value(2.0);
        filter.frequency().set_value_at_time(f0 as f32, t).ok()?;
        if f1 != f0 {
            filter.frequency().exponential_ramp_to_value_at_time(f1.max(20.0) as f32, t + dur).ok()?;
        }
        g.gain().set_value_at_time(peak as f32, t).ok()?;
        g.gain().exponential_ramp_to_value_at_time(0.0001, t + dur).ok()?;
        source.connect_with_audio_node(&filter).ok()?;
        filter.connect_with_audio_node(&g).ok()?;
        g.connect_with_audio_node(&bus).ok()?;
        source.start_with_when(t).ok()?;
        let node: &AudioScheduledSourceNode = &source;
        node.stop_with_when(t + dur + 0.02).ok()?;
        after(node, vec![source.clone().into(), filter.into(), g.into()]);
        Some(())
    }

    /// The bomb: noise swept upwards over a deep note.
    fn bomb(&mut self, t: f64) -> Option<()> {
        let context = self.context()?;
        let bus = self.sfx_bus.clone()?;
        let buffer = self.noise(&context)?;
        let source = context.create_buffer_source().ok()?;
        let filter = context.create_biquad_filter().ok()?;
        let g = context.create_gain().ok()?;
        source.set_buffer(Some(&buffer));
        source.set_loop(true);
        filter.set_type(BiquadFilterType::Bandpass);
        filter.q().set_value(1.2);
        filter.frequency().set_value_at_time(200.0, t).ok()?;
        filter.frequency().exponential_ramp_to_value_at_time(6000.0, t + 0.55).ok()?;
        g.gain().set_value_at_time(0.0001, t).ok()?;
        g.gain().exponential_ramp_to_value_at_time(0.45, t + 0.08).ok()?;
        g.gain().exponential_ramp_to_value_at_time(0.0001, t + 0.7).ok()?;
        source.connect_with_audio_node(&filter).ok()?;
        filter.connect_with_audio_node(&g).ok()?;
        g.connect_with_audio_node(&bus).ok()?;
        source.start_with_when(t).ok()?;
        let node: &AudioScheduledSourceNode = &source;
        node.stop_with_when(t + 0.72).ok()?;
        after(node, vec![source.clone().into(), filter.into(), g.into()]);
        self.tone(OscillatorType::Sine, 80.0, 40.0, 0.4, 0.7, t)
    }

    fn sfx(&mut self, name: &str) {
        use BiquadFilterType::{Bandpass, Highpass, Lowpass};
        use OscillatorType::{Sawtooth, Sine, Square, Triangle};
        if !self.sfx_on {
            return;
        }
        let Some(context) = self.context() else { return };
        let t = context.current_time();
        if let Some(i) = ["shot", "graze"].iter().position(|n| *n == name) {
            if t * 1000.0 - self.last[i] < RAPID_MS {
                return;
            }
            self.last[i] = t * 1000.0;
        }
        match name {
            "shot" => {
                self.tone(Square, 1750.0, 1300.0, 0.05, 0.045, t);
            }
            "graze" => {
                self.noise_hit(Bandpass, 2600.0, 5200.0, 0.06, 0.07, t);
            }
            "death" => {
                self.noise_hit(Lowpass, 2400.0, 120.0, 0.6, 0.5, t);
                self.tone(Sawtooth, 260.0, 50.0, 0.5, 0.6, t);
            }
            "bomb" => {
                self.bomb(t);
            }
            "extend" => {
                for (i, n) in [72.0, 76.0, 79.0, 84.0].into_iter().enumerate() {
                    self.tone(Square, mtof(n), mtof(n), 0.16, 0.12, t + i as f64 * 0.07);
                }
            }
            "spell" => {
                for (i, n) in [60.0, 64.0, 67.0, 71.0, 74.0].into_iter().enumerate() {
                    let i = i as f64;
                    self.tone(Sawtooth, mtof(n - 12.0), mtof(n), 0.12, 0.5 - i * 0.04, t + i * 0.04);
                }
                self.noise_hit(Highpass, 4000.0, 9000.0, 0.12, 0.4, t);
            }
            "enemyDown" => {
                self.tone(Square, 900.0, 1400.0, 0.18, 0.07, t);
                self.noise_hit(Highpass, 3000.0, 6000.0, 0.16, 0.09, t);
            }
            "bossDown" => {
                self.tone(Sawtooth, 420.0, 40.0, 0.5, 1.1, t);
                self.tone(Sine, 120.0, 30.0, 0.5, 1.2, t);
                self.noise_hit(Lowpass, 4000.0, 150.0, 0.5, 1.0, t);
            }
            "menuMove" => {
                self.tone(Square, 660.0, 660.0, 0.12, 0.05, t);
            }
            "menuSelect" => {
                self.tone(Square, 660.0, 660.0, 0.14, 0.05, t);
                self.tone(Square, 990.0, 990.0, 0.14, 0.08, t + 0.05);
            }
            "comment" => {
                self.tone(Sine, 1200.0, 1200.0, 0.1, 0.04, t);
                self.tone(Sine, 1600.0, 1600.0, 0.1, 0.05, t + 0.05);
            }
            "pause" => {
                self.tone(Triangle, 300.0, 220.0, 0.18, 0.12, t);
            }
            _ => {}
        }
    }

    // ── music ──

    fn fade_out(&mut self) {
        let Some(bus) = self.track_bus.take() else { return };
        if let Some(context) = &self.context {
            let now = context.current_time();
            let _ = bus.gain().cancel_scheduled_values(now);
            let _ = bus.gain().set_value_at_time(bus.gain().value(), now);
            let _ = bus.gain().linear_ramp_to_value_at_time(0.0, now + FADE);
            kit_after((FADE + 0.1) * 1000.0, move || drop(bus.disconnect()));
        }
    }

    fn stop_procedural(&mut self) {
        if let Some(timer) = self.timer.take() {
            kit::browser::window().clear_interval_with_handle(timer);
        }
        self.fade_out();
        self.track = None;
    }

    fn stop_file(&mut self) {
        if let Some((_, element)) = &self.file {
            let _ = element.pause();
            element.set_current_time(0.0);
        }
    }

    /// Brings what plays to what is wanted. True if the scheduler has to be started.
    fn settle(&mut self) -> bool {
        let Some(wanted) = self.wanted.filter(|_| self.music_on && self.woken) else {
            self.stop_procedural();
            if let Some((_, element)) = &self.file {
                let _ = element.pause();
            }
            return false;
        };
        if let Some(url) = self.urls.get(wanted).cloned() {
            self.stop_procedural();
            // Stage and boss may share one looping file, which then plays on.
            if self.file.as_ref().is_none_or(|(had, _)| *had != url) {
                self.stop_file();
                let Ok(element) = HtmlAudioElement::new() else { return false };
                let mut source = url.clone();
                if source.ends_with(".ogg") && element.can_play_type("audio/ogg").is_empty() {
                    source = source.replace(".ogg", ".mp3");
                }
                element.set_src(&source);
                element.set_loop(true);
                self.file = Some((url, element));
            }
            if let Some((_, element)) = &self.file {
                element.set_volume(self.music_vol.clamp(0.0, 1.0));
                if element.paused() {
                    let _ = element.play();
                }
            }
            return false;
        }
        self.stop_file();
        if self.track.is_some_and(|t| t.0 == wanted) && self.track_bus.is_some() {
            return false;
        }
        let Some(def) = data::named(&ART.tracks, wanted) else { return false };
        let Some(context) = self.context() else { return false };
        let Some(master) = self.master.clone() else { return false };
        self.fade_out();
        let Some(bus) = gain(&context, &master, 0.0) else { return false };
        let target = (self.music_vol * def.intensity) as f32;
        let _ = bus.gain().set_target_at_time(target, context.current_time(), FADE / 3.0);
        self.track_bus = Some(bus);
        self.track = Some((wanted, def));
        (self.step, self.bar) = (0, 0);
        self.next = context.current_time() + 0.05;
        self.timer.is_none()
    }

    fn schedule(&mut self) {
        let (Some((_, def)), Some(context)) = (self.track, self.context.clone()) else { return };
        if self.track_bus.is_none() {
            return;
        }
        let per_step = 60.0 / def.bpm / 4.0;
        // A tab that was away does not play all it missed.
        self.next = self.next.max(context.current_time() - 0.2);
        while self.next < context.current_time() + LOOKAHEAD {
            self.voice(def, self.next, per_step);
            self.next += per_step;
            self.step += 1;
            if self.step >= 16 {
                self.step = 0;
                self.bar = (self.bar + 1) % def.progression.len().max(1);
            }
        }
    }

    fn voice(&mut self, def: &'static Track, time: f64, step_secs: f64) -> Option<()> {
        let context = self.context.clone()?;
        let bus = self.track_bus.clone()?;
        let step = self.step;
        let scale = data::named(&ART.scales, &def.scale)?.0;
        let chord = def.progression.get(self.bar).copied().unwrap_or(0);
        if def.kick.get(step).is_some_and(|&k| k != 0) {
            let osc = context.create_oscillator().ok()?;
            let g = context.create_gain().ok()?;
            osc.set_type(OscillatorType::Sine);
            osc.frequency().set_value_at_time(150.0, time).ok()?;
            osc.frequency().exponential_ramp_to_value_at_time(45.0, time + 0.12).ok()?;
            g.gain().set_value_at_time(0.0001, time).ok()?;
            g.gain().exponential_ramp_to_value_at_time((0.9 * def.intensity) as f32, time + 0.004).ok()?;
            g.gain().exponential_ramp_to_value_at_time(0.0001, time + 0.25).ok()?;
            osc.connect_with_audio_node(&g).ok()?;
            g.connect_with_audio_node(&bus).ok()?;
            osc.start_with_when(time).ok()?;
            let source: &AudioScheduledSourceNode = &osc;
            source.stop_with_when(time + 0.3).ok()?;
            after(source, vec![osc.clone().into(), g.into()]);
        }
        if def.hat.get(step).is_some_and(|&h| h != 0) {
            let level = if step % 4 == 2 { 0.5 } else { 0.32 };
            let buffer = self.noise(&context)?;
            let source = context.create_buffer_source().ok()?;
            let filter = context.create_biquad_filter().ok()?;
            let g = context.create_gain().ok()?;
            source.set_buffer(Some(&buffer));
            filter.set_type(BiquadFilterType::Highpass);
            filter.frequency().set_value(7000.0);
            g.gain().set_value_at_time((level * 0.3) as f32, time).ok()?;
            g.gain().exponential_ramp_to_value_at_time(0.0001, time + 0.04).ok()?;
            source.connect_with_audio_node(&filter).ok()?;
            filter.connect_with_audio_node(&g).ok()?;
            g.connect_with_audio_node(&bus).ok()?;
            source.start_with_when(time).ok()?;
            let node: &AudioScheduledSourceNode = &source;
            node.stop_with_when(time + 0.06).ok()?;
            after(node, vec![source.clone().into(), filter.into(), g.into()]);
        }
        if let Some(Some(degree)) = def.bass.get(step) {
            let freq = mtof(degree_to_midi(def.root - 12, scale, chord + degree));
            let dur = step_secs * 0.95;
            let osc = context.create_oscillator().ok()?;
            let filter = context.create_biquad_filter().ok()?;
            let g = context.create_gain().ok()?;
            osc.set_type(OscillatorType::Sawtooth);
            osc.frequency().set_value(freq as f32);
            filter.set_type(BiquadFilterType::Lowpass);
            filter.q().set_value(6.0);
            filter.frequency().set_value_at_time((freq * 8.0).min(2400.0) as f32, time).ok()?;
            filter.frequency().exponential_ramp_to_value_at_time((freq * 1.5).max(120.0) as f32, time + dur).ok()?;
            g.gain().set_value_at_time(0.0001, time).ok()?;
            g.gain().exponential_ramp_to_value_at_time(0.34, time + 0.01).ok()?;
            g.gain().exponential_ramp_to_value_at_time(0.0001, time + dur).ok()?;
            osc.connect_with_audio_node(&filter).ok()?;
            filter.connect_with_audio_node(&g).ok()?;
            g.connect_with_audio_node(&bus).ok()?;
            osc.start_with_when(time).ok()?;
            let source: &AudioScheduledSourceNode = &osc;
            source.stop_with_when(time + dur + 0.02).ok()?;
            after(source, vec![osc.clone().into(), filter.into(), g.into()]);
        }
        if let Some(Some(degree)) = def.arp.get(step) {
            self.pluck(
                &context,
                &bus,
                mtof(degree_to_midi(def.root + 12, scale, chord + degree)),
                time,
                step_secs * 1.6,
            );
        }
        // The chord is voiced anew at the top of each bar.
        if def.pad && step == 0 {
            self.pad_chord(&context, &bus, def.root, scale, chord, time, step_secs * 16.0);
        }
        Some(())
    }

    /// A square note through a feedback delay.
    fn pluck(&self, context: &AudioContext, bus: &GainNode, freq: f64, time: f64, dur: f64) -> Option<()> {
        let osc = context.create_oscillator().ok()?;
        let g = context.create_gain().ok()?;
        let delay = context.create_delay().ok()?;
        let feedback = context.create_gain().ok()?;
        let wet = context.create_gain().ok()?;
        osc.set_type(OscillatorType::Square);
        osc.frequency().set_value(freq as f32);
        g.gain().set_value_at_time(0.0001, time).ok()?;
        g.gain().exponential_ramp_to_value_at_time(0.16, time + 0.005).ok()?;
        g.gain().exponential_ramp_to_value_at_time(0.0001, time + dur * 0.5).ok()?;
        delay.delay_time().set_value(0.18);
        feedback.gain().set_value(0.32);
        wet.gain().set_value(0.5);
        osc.connect_with_audio_node(&g).ok()?;
        g.connect_with_audio_node(bus).ok()?;
        g.connect_with_audio_node(&delay).ok()?;
        delay.connect_with_audio_node(&feedback).ok()?;
        feedback.connect_with_audio_node(&delay).ok()?;
        delay.connect_with_audio_node(&wet).ok()?;
        wet.connect_with_audio_node(bus).ok()?;
        osc.start_with_when(time).ok()?;
        let source: &AudioScheduledSourceNode = &osc;
        source.stop_with_when(time + dur * 0.5 + 0.02).ok()?;
        // The echoes are still sounding when the note ends.
        let nodes: [AudioNode; 5] = [osc.clone().into(), g.into(), delay.into(), feedback.into(), wet.into()];
        let ms = (time + dur * 0.5 + 0.7 - context.current_time()).max(0.0) * 1000.0 + 30.0;
        kit_after(ms, move || nodes.iter().for_each(|n| drop(n.disconnect())));
        Some(())
    }

    #[allow(clippy::too_many_arguments)]
    fn pad_chord(
        &mut self,
        context: &AudioContext,
        bus: &GainNode,
        root: i32,
        scale: &[i32],
        chord: i32,
        time: f64,
        dur: f64,
    ) -> Option<()> {
        let g = context.create_gain().ok()?;
        let filter = context.create_biquad_filter().ok()?;
        filter.set_type(BiquadFilterType::Lowpass);
        filter.frequency().set_value(1800.0);
        g.gain().set_value_at_time(0.0001, time).ok()?;
        g.gain().linear_ramp_to_value_at_time(0.09, time + dur * 0.25).ok()?;
        g.gain().set_value_at_time(0.09, time + dur * 0.6).ok()?;
        g.gain().exponential_ramp_to_value_at_time(0.0001, time + dur).ok()?;
        filter.connect_with_audio_node(&g).ok()?;
        g.connect_with_audio_node(bus).ok()?;
        for voice in [0, 2, 4] {
            let osc = context.create_oscillator().ok()?;
            osc.set_type(OscillatorType::Sawtooth);
            osc.frequency().set_value(mtof(degree_to_midi(root, scale, chord + voice)) as f32);
            osc.detune().set_value(((mulberry32(&mut self.dice) - 0.5) * 8.0) as f32);
            osc.connect_with_audio_node(&filter).ok()?;
            osc.start_with_when(time).ok()?;
            let source: &AudioScheduledSourceNode = &osc;
            source.stop_with_when(time + dur + 0.05).ok()?;
            after(source, vec![osc.clone().into()]);
        }
        let ms = (time + dur + 0.2 - context.current_time()).max(0.0) * 1000.0;
        kit_after(ms, move || {
            let _ = filter.disconnect();
            let _ = g.disconnect();
        });
        Some(())
    }
}

fn kit_after(ms: f64, then: impl FnOnce() + 'static) {
    let then = Closure::once_into_js(then);
    let _ =
        kit::browser::window().set_timeout_with_callback_and_timeout_and_arguments_0(then.unchecked_ref(), ms as i32);
}

fn settle(shared: &Rc<RefCell<State>>) {
    if !shared.borrow_mut().settle() {
        return;
    }
    let state = shared.clone();
    let tick = Closure::<dyn FnMut()>::new(move || state.borrow_mut().schedule());
    let timer = kit::browser::window()
        .set_interval_with_callback_and_timeout_and_arguments_0(tick.into_js_value().unchecked_ref(), TICK_MS);
    shared.borrow_mut().timer = timer.ok();
}

impl Audio {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(State {
            context: None,
            master: None,
            sfx_bus: None,
            track_bus: None,
            noise: None,
            music_on: true,
            music_vol: 0.6,
            sfx_on: true,
            sfx_vol: 0.7,
            wanted: None,
            track: None,
            next: 0.0,
            step: 0,
            bar: 0,
            timer: None,
            urls: Default::default(),
            file: None,
            woken: false,
            last: [0.0; 2],
            dice: 1,
        })))
    }

    /// What a press does: the browser lets sound begin, and iOS has to be asked again after each time away.
    pub fn waker(&self) -> impl Fn() + Clone + 'static {
        let shared = self.0.clone();
        move || {
            let first = {
                let mut state = shared.borrow_mut();
                let first = !state.woken;
                state.woken = true;
                if let Some(context) = state.context()
                    && context.state() != AudioContextState::Running
                {
                    let _ = context.resume();
                }
                first
            };
            if first {
                settle(&shared);
            }
        }
    }

    pub fn tracks(&self, manifest: &Manifest) {
        self.0.borrow_mut().urls = manifest.music.clone();
        settle(&self.0);
    }

    pub fn levels(&self, music_on: bool, music_vol: f64, sfx_on: bool, sfx_vol: f64) {
        {
            let mut state = self.0.borrow_mut();
            (state.music_on, state.music_vol, state.sfx_on, state.sfx_vol) = (music_on, music_vol, sfx_on, sfx_vol);
            if let Some(context) = state.context.clone() {
                let now = context.current_time();
                if let Some(bus) = &state.sfx_bus {
                    let _ = bus.gain().set_target_at_time(sfx_vol as f32, now, 0.02);
                }
                if let (Some(bus), Some((_, def))) = (&state.track_bus, state.track) {
                    let _ = bus.gain().set_target_at_time((music_vol * def.intensity) as f32, now, 0.05);
                }
            }
        }
        settle(&self.0);
    }

    pub fn music(&self, track: &'static str) {
        self.0.borrow_mut().wanted = Some(track);
        settle(&self.0);
    }

    pub fn stop_music(&self) {
        {
            let mut state = self.0.borrow_mut();
            state.wanted = None;
            state.stop_file();
        }
        settle(&self.0);
    }

    pub fn sfx(&self, name: &str) {
        self.0.borrow_mut().sfx(name);
    }
}
