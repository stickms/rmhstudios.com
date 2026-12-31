//! The microphone (`input/mic.ts`): source, rumble filter, mains notches, gain, analyser, polled every 25 ms through
//! YIN, the automatic sensitivity and the note segmenter. Echo cancelling, noise suppression and the browser's own gain
//! are off: all three distort an instrument's pitch and level.

use std::rc::Rc;

use js_sys::{Object, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AnalyserNode, AudioContextState, AudioNode, BiquadFilterNode, BiquadFilterType, GainNode, MediaStream,
    MediaStreamAudioSourceNode, MediaStreamTrack,
};

use super::super::timing::fft_size_for;
use super::super::{Event, Failure, Frame, MicHum, MicSettings, Source};
use super::Dev;
use super::dom::{self, Listener, Timer};
use crate::engine::input::mic_auto::AutoLevel;
use crate::engine::input::mic_segmenter::{PitchFrame, Segmenter};
use crate::engine::notes::freq_to_midi;
use crate::engine::yin::{Detector, Options};

const POLL_MS: f64 = 25.0;
/// Below the lowest note here (a guitar's E2 is 82 Hz): rumble, wind, handling.
const RUMBLE_HZ: f32 = 40.0;
const NOTCH_Q: f32 = 35.0;

pub struct Mic {
    stream: MediaStream,
    source: MediaStreamAudioSourceNode,
    rumble: BiquadFilterNode,
    notches: [BiquadFilterNode; 2],
    gain: GainNode,
    analyser: AnalyserNode,
    auto: Option<AutoLevel>,
    segmenter: Segmenter,
    detector: Detector,
    buffer: Vec<f32>,
    rate: f64,
    timer: Option<Timer>,
    _ended: Vec<Listener>,
}

impl Mic {
    /// The settings in force, applied to the running chain.
    pub fn apply(&mut self, settings: MicSettings) {
        if settings.auto {
            // From the gain in force, so that switching to automatic does not jump.
            if self.auto.is_none() {
                self.auto = Some(AutoLevel::new(f64::from(self.gain.gain().value())));
            }
        } else {
            self.auto = None;
            self.gain.gain().set_value(settings.gain as f32);
        }
        for (i, notch) in self.notches.iter().enumerate() {
            match settings.hum {
                // An all-pass leaves the level alone, so the chain keeps its shape.
                MicHum::Off => notch.set_type(BiquadFilterType::Allpass),
                hum => {
                    notch.set_type(BiquadFilterType::Notch);
                    notch.frequency().set_value((hum.hz().unwrap_or(50.0) * (i + 1) as f64) as f32);
                    notch.q().set_value(NOTCH_Q);
                }
            }
        }
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        stop_tracks(&self.stream);
        let nodes: [&AudioNode; 6] =
            [&self.source, &self.rumble, &self.notches[0], &self.notches[1], &self.gain, &self.analyser];
        for node in nodes {
            let _ = node.disconnect();
        }
    }
}

fn stop_tracks(stream: &MediaStream) {
    for track in stream.get_tracks().iter() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

/// `getUserMedia` for sound as it is.
fn ask() -> Result<js_sys::Promise, Failure> {
    let devices = dom::get(&dom::window().navigator(), "mediaDevices");
    if devices.is_undefined() || dom::get(&devices, "getUserMedia").is_undefined() {
        return Err(Failure::Unsupported);
    }
    let audio = Object::new();
    for name in ["echoCancellation", "noiseSuppression", "autoGainControl"] {
        let _ = Reflect::set(&audio, &name.into(), &JsValue::FALSE);
    }
    let constraints = web_sys::MediaStreamConstraints::new();
    constraints.set_audio(&audio);
    let devices: web_sys::MediaDevices = devices.unchecked_into();
    devices.get_user_media_with_constraints(&constraints).map_err(|e| failure(&e))
}

fn failure(error: &JsValue) -> Failure {
    match dom::get(error, "name").as_string().as_deref() {
        Some("NotAllowedError" | "SecurityError") => Failure::Denied,
        Some("NotFoundError" | "OverconstrainedError") => Failure::Missing,
        _ => Failure::Broken,
    }
}

impl Dev {
    /// One run of the microphone's start. Answers the lifecycle itself.
    pub fn open_mic(self: &Rc<Self>, run: u32) {
        let dev = self.clone();
        let Some(audio) = self.audio() else { return self.answered(Source::Mic, run, Err(Failure::Unsupported)) };
        // Still inside the press that asked, which is what lets iOS wake the context.
        let woken = audio.ctx.resume();
        wasm_bindgen_futures::spawn_local(async move {
            if audio.ctx.state() != AudioContextState::Running
                && let Ok(promise) = woken
            {
                let _ = dom::within(promise, 3000).await;
            }
            if !dev.wanted(Source::Mic, run) {
                return dev.answered(Source::Mic, run, Ok(()));
            }
            if audio.ctx.state() != AudioContextState::Running {
                return dev.answered(Source::Mic, run, Err(Failure::Audio));
            }
            let asked = match ask() {
                Ok(asked) => asked,
                Err(why) => return dev.answered(Source::Mic, run, Err(why)),
            };
            let stream: MediaStream = match JsFuture::from(asked).await {
                Ok(stream) => stream.unchecked_into(),
                Err(error) => return dev.answered(Source::Mic, run, Err(failure(&error))),
            };
            // A stop arrived while the question was open: never leave the mic recording.
            if !dev.wanted(Source::Mic, run) {
                stop_tracks(&stream);
                return dev.answered(Source::Mic, run, Ok(()));
            }
            let result = dev.build_mic(&audio.ctx, stream);
            dev.answered(Source::Mic, run, result);
        });
    }

    fn build_mic(self: &Rc<Self>, ctx: &web_sys::AudioContext, stream: MediaStream) -> Result<(), Failure> {
        let made = (|| {
            let source = ctx.create_media_stream_source(&stream)?;
            let analyser = ctx.create_analyser()?;
            let rate = f64::from(ctx.sample_rate());
            analyser.set_fft_size(fft_size_for(rate));
            let rumble = ctx.create_biquad_filter()?;
            rumble.set_type(BiquadFilterType::Highpass);
            rumble.frequency().set_value(RUMBLE_HZ);
            rumble.q().set_value(std::f32::consts::FRAC_1_SQRT_2);
            let notches = [ctx.create_biquad_filter()?, ctx.create_biquad_filter()?];
            let gain = ctx.create_gain()?;
            gain.gain().set_value(self.settings.get().gain as f32);
            source.connect_with_audio_node(&rumble)?;
            rumble.connect_with_audio_node(&notches[0])?;
            notches[0].connect_with_audio_node(&notches[1])?;
            notches[1].connect_with_audio_node(&gain)?;
            gain.connect_with_audio_node(&analyser)?;
            Ok::<_, JsValue>((source, rumble, notches, gain, analyser, rate))
        })();
        let Ok((source, rumble, notches, gain, analyser, rate)) = made else {
            stop_tracks(&stream);
            return Err(Failure::Broken);
        };
        // Unplugged, or taken back in the browser's settings.
        let ended = stream
            .get_tracks()
            .iter()
            .map(|track| {
                let me = self.me.clone();
                Listener::new(track.unchecked_ref(), "ended", move |_| {
                    // After this handler, which the mic's end drops.
                    let me = me.clone();
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Some(dev) = me.upgrade() {
                            dev.lost(Source::Mic);
                        }
                    });
                })
            })
            .collect();
        let buffer = vec![0.0; analyser.fft_size() as usize];
        let mut mic = Mic {
            stream,
            source,
            rumble,
            notches,
            gain,
            analyser,
            auto: None,
            segmenter: Segmenter::default(),
            detector: Detector::default(),
            buffer,
            rate,
            timer: None,
            _ended: ended,
        };
        mic.apply(self.settings.get());
        let me = self.me.clone();
        mic.timer = Some(Timer::every(POLL_MS, move || {
            if let Some(dev) = me.upgrade() {
                dev.poll();
            }
        }));
        *self.mic.borrow_mut() = Some(mic);
        Ok(())
    }

    fn poll(&self) {
        let settings = self.settings.get();
        let (frame, notes) = {
            let mut mic = self.mic.borrow_mut();
            let Some(mic) = mic.as_mut() else { return };
            mic.analyser.get_float_time_domain_data(&mut mic.buffer);
            let time = dom::now();
            let sum: f64 = mic.buffer.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
            let rms = (sum / mic.buffer.len() as f64).sqrt();
            let gate = mic.auto.as_ref().map_or(settings.gate, |a| a.gate);
            let gain = f64::from(mic.gain.gain().value());
            let mut frame = Frame { time, freq: None, clarity: 0.0, rms, gate, gain };
            let mut pitched = None;
            // Silence, most of the time, skips the detector; a level that is no number fails the test too.
            if rms >= gate {
                let options = Options { min_rms: gate, ..Options::default() };
                if let Some(pitch) = mic.detector.detect(&mic.buffer, mic.rate, &options) {
                    (frame.freq, frame.clarity) = (Some(pitch.freq), pitch.clarity);
                    let exact = freq_to_midi(pitch.freq);
                    let midi = (exact + 0.5).floor();
                    pitched = Some(PitchFrame { midi: midi as i32, cents: (exact - midi) * 100.0, rms: Some(rms) });
                }
            }
            if let Some(auto) = mic.auto.as_mut() {
                auto.step(rms, pitched.is_some());
                mic.gain.gain().set_value(auto.gain as f32);
            }
            (frame, mic.segmenter.push(pitched, time, self.reattack.get()))
        };
        for note in notes {
            self.note(note);
        }
        if self.frames.get() {
            self.say(Event::Frame(frame));
        }
    }

    /// Releases the device and the sounding note.
    pub fn close_mic(&self) {
        let mic = self.mic.borrow_mut().take();
        if let Some(mut mic) = mic {
            mic.timer = None;
            if let Some(note) = mic.segmenter.flush(dom::now()) {
                self.note(note);
            }
        }
    }
}
