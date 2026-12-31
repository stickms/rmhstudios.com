//! Plays what [`crate::tape`] says, on the page's one `AudioContext` (`browser::audio`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AnalyserNode, AudioBuffer, AudioBufferSourceNode, AudioContext, AudioScheduledSourceNode, GainNode, Response,
};

use super::audio::Audio;
use super::dom::{now, window};
use crate::tape::{
    Command, Music, Observation, OutputClock, OutputTimestamp, Samples, Track, Transport, normalisation,
};

#[derive(Default)]
struct Inner {
    track: Track,
    transport: Transport,
    clock: OutputClock,
    observed_at: Option<f64>,
    buffer: Option<AudioBuffer>,
    normal: f64,
    source: Option<AudioBufferSourceNode>,
    /// Which source is current: an older one's end says nothing.
    turn: u32,
    out: Option<(GainNode, Option<AnalyserNode>)>,
    volume: Option<f64>,
}

#[derive(Clone, Default)]
pub struct Tape {
    inner: Rc<RefCell<Inner>>,
    samples: Rc<RefCell<HashMap<String, Option<AudioBuffer>>>>,
    load: Rc<Cell<u32>>,
}

async fn decode(context: &AudioContext, url: &str) -> Result<AudioBuffer, JsValue> {
    let response: Response = JsFuture::from(window().fetch_with_str(url)).await?.dyn_into()?;
    if !response.ok() {
        return Err(JsValue::from(response.status()));
    }
    let bytes = JsFuture::from(response.array_buffer()?).await?;
    JsFuture::from(context.decode_audio_data(bytes.unchecked_ref())?).await?.dyn_into()
}

fn number(of: &JsValue, key: &str) -> Option<f64> {
    js_sys::Reflect::get(of, &JsValue::from_str(key)).ok()?.as_f64()
}

fn latency(context: &AudioContext) -> f64 {
    ["outputLatency", "baseLatency"].iter().find_map(|key| number(context, key).filter(|v| *v > 0.0)).unwrap_or(0.0)
}

/// `ctx.getOutputTimestamp()`, where there is one.
fn stamp(context: &AudioContext) -> Option<OutputTimestamp> {
    let call = js_sys::Reflect::get(context, &"getOutputTimestamp".into()).ok()?;
    let stamp = call.dyn_ref::<js_sys::Function>()?.call0(context).ok()?;
    Some(OutputTimestamp {
        context_time: number(&stamp, "contextTime")?,
        performance_time: number(&stamp, "performanceTime")?,
    })
}

impl Inner {
    /// A reading of the clocks, at most every 8 ms.
    fn observe(&mut self, context: &AudioContext, perf_ms: f64) {
        if self.clock.ready() && self.observed_at.is_some_and(|at| perf_ms - at < 8.0) {
            return;
        }
        self.observed_at = Some(perf_ms);
        self.clock.observe(Observation {
            timestamp: stamp(context),
            context_time: context.current_time(),
            perf_ms,
            latency_seconds: latency(context),
        });
    }

    fn silence(&mut self) {
        self.turn += 1;
        if let Some(source) = self.source.take() {
            // One that has stopped already says so.
            let _ = source.unchecked_ref::<AudioScheduledSourceNode>().stop();
        }
    }

    fn out(&mut self, context: &AudioContext) -> Option<GainNode> {
        if self.out.is_none() {
            let gain = context.create_gain().ok()?;
            gain.connect_with_audio_node(&context.destination()).ok()?;
            gain.gain().set_value(self.volume.unwrap_or(1.0) as f32);
            // A tap for what draws the sound.
            let analyser = context.create_analyser().ok().inspect(|analyser| {
                analyser.set_fft_size(2048);
                analyser.set_smoothing_time_constant(0.0);
                let _ = gain.connect_with_audio_node(analyser);
            });
            self.out = Some((gain, analyser));
        }
        self.out.as_ref().map(|(gain, _)| gain.clone())
    }
}

impl Tape {
    fn start(&self, context: &AudioContext, lead_in: f64) {
        let mut inner = self.inner.borrow_mut();
        let Some(buffer) = inner.buffer.clone() else { return };
        if inner.transport.playing {
            inner.silence();
            inner.transport.stop();
        }
        let Some(out) = inner.out(context) else { return };
        let (Ok(source), Ok(normal)) = (context.create_buffer_source(), context.create_gain()) else { return };
        source.set_buffer(Some(&buffer));
        source.playback_rate().set_value(inner.transport.rate as f32);
        normal.gain().set_value(inner.normal as f32);
        let _ = source.connect_with_audio_node(&normal);
        let _ = normal.connect_with_audio_node(&out);
        let begin = inner.transport.play(context.current_time(), lead_in);
        let _ = source.start_with_when_and_grain_offset(begin.when, begin.offset);
        inner.turn += 1;
        let (turn, shared) = (inner.turn, self.inner.clone());
        let ended = Closure::once_into_js(move || {
            // A source stopped by us may tell of it while `inner` is in use; its turn is over either way.
            if let Ok(mut inner) = shared.try_borrow_mut()
                && inner.turn == turn
            {
                inner.source = None;
                inner.transport.ended();
            }
        });
        source.unchecked_ref::<AudioScheduledSourceNode>().set_onended(Some(ended.unchecked_ref()));
        inner.source = Some(source);
    }

    fn ready(&self, context: &AudioContext, url: String) {
        if self.samples.borrow().contains_key(&url) {
            return;
        }
        self.samples.borrow_mut().insert(url.clone(), None);
        let (samples, context) = (self.samples.clone(), context.clone());
        wasm_bindgen_futures::spawn_local(async move {
            match decode(&context, &url).await {
                Ok(buffer) => drop(samples.borrow_mut().insert(url, Some(buffer))),
                Err(_) => drop(samples.borrow_mut().remove(&url)),
            }
        });
    }

    /// Does what the game asked. `told` is called when a load ends, so that the game hears of it.
    pub fn carry(&self, audio: &Audio, command: Command, told: impl Fn() + 'static) {
        let Some(context) = audio.context() else {
            if matches!(command, Command::Load(_)) {
                self.inner.borrow_mut().track = Track::Failed;
                told();
            }
            return;
        };
        match command {
            Command::Load(url) => {
                let load = self.load.get() + 1;
                self.load.set(load);
                {
                    let mut inner = self.inner.borrow_mut();
                    inner.silence();
                    inner.transport.stop();
                    inner.transport.duration = 0.0;
                    inner.buffer = None;
                    inner.track = Track::Loading;
                }
                let (shared, latest) = (self.inner.clone(), self.load.clone());
                wasm_bindgen_futures::spawn_local(async move {
                    let got = decode(&context, &url).await;
                    // A later load has taken its place.
                    if latest.get() != load {
                        return;
                    }
                    {
                        let mut inner = shared.borrow_mut();
                        match got {
                            Ok(buffer) => {
                                let channels: Vec<Vec<f32>> = (0..buffer.number_of_channels())
                                    .filter_map(|c| buffer.get_channel_data(c).ok())
                                    .collect();
                                inner.normal = normalisation(channels.iter().map(Vec::as_slice));
                                inner.transport.duration = buffer.duration();
                                inner.buffer = Some(buffer);
                                inner.track = Track::Ready;
                            }
                            Err(_) => inner.track = Track::Failed,
                        }
                    }
                    told();
                });
            }
            Command::Ready(url) => self.ready(&context, url),
            Command::Play(lead_in) => self.start(&context, lead_in),
            Command::Pause => {
                let mut inner = self.inner.borrow_mut();
                if inner.transport.pause(context.current_time()) {
                    inner.silence();
                }
            }
            Command::Seek(seconds) => {
                let again = {
                    let mut inner = self.inner.borrow_mut();
                    inner.silence();
                    inner.transport.seek(seconds)
                };
                if again {
                    self.start(&context, 0.0);
                }
            }
            Command::Stop => {
                let mut inner = self.inner.borrow_mut();
                inner.silence();
                inner.transport.stop();
            }
            Command::Rate(rate) => {
                let mut inner = self.inner.borrow_mut();
                let now = context.current_time();
                let playing = inner.transport.playing;
                if inner.transport.set_rate(rate, now)
                    && playing
                    && let Some(source) = &inner.source
                {
                    let _ = source.playback_rate().set_value_at_time(rate as f32, now);
                }
            }
            Command::Volume(volume) => {
                let mut inner = self.inner.borrow_mut();
                let volume = volume.clamp(0.0, 1.0);
                inner.volume = Some(volume);
                if let Some((gain, _)) = &inner.out {
                    gain.gain().set_value(volume as f32);
                }
            }
            Command::Sample { url, gain, rate, instead } => {
                let buffer = self.samples.borrow().get(&url).cloned().flatten();
                let Some(buffer) = buffer else {
                    self.ready(&context, url);
                    if let Some(sound) = instead {
                        audio.play(&[*sound]);
                    }
                    return;
                };
                let (Ok(source), Ok(level)) = (context.create_buffer_source(), context.create_gain()) else { return };
                source.set_buffer(Some(&buffer));
                source.playback_rate().set_value(rate as f32);
                level.gain().set_value(gain.clamp(0.0, 1.0) as f32);
                let _ = source.connect_with_audio_node(&level);
                let _ = level.connect_with_audio_node(&context.destination());
                let _ = source.start();
            }
        }
    }

    /// Where the sound is now. All zero until the context is made.
    pub fn music(&self, audio: &Audio) -> Music {
        let mut inner = self.inner.borrow_mut();
        let track = inner.track.clone();
        let Some(context) = audio.made() else { return Music { track, ..Music::default() } };
        let perf = now();
        inner.observe(&context, perf);
        let time = context.current_time();
        let heard = inner.clock.context_time_at(perf).unwrap_or(time);
        Music {
            track,
            at: inner.transport.at(heard),
            render: inner.transport.render(time),
            duration: inner.transport.duration,
            playing: inner.transport.playing,
            begun: inner.transport.begun(),
            context_time: time,
            heard_ms: inner.clock.perf_time_heard(time).unwrap_or(perf),
            latency_ms: (latency(&context) * 1000.0).round(),
        }
    }

    /// The loaded track's samples. None where a channel cannot be read.
    pub fn samples(&self) -> Option<Samples> {
        let buffer = self.inner.borrow().buffer.clone()?;
        let channels: Option<Vec<Vec<f32>>> =
            (0..buffer.number_of_channels()).map(|c| buffer.get_channel_data(c).ok()).collect();
        Some(Samples { rate: f64::from(buffer.sample_rate()), channels: channels? })
    }

    /// The loudness of each frequency band of the track now, 0 to 255, into `into`. False where there is none.
    pub fn spectrum(&self, into: &mut [u8]) -> bool {
        let inner = self.inner.borrow();
        let Some((_, Some(analyser))) = &inner.out else { return false };
        analyser.get_byte_frequency_data(into);
        true
    }
}
