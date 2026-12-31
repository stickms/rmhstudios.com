//! Plays a [`Sound`]. One context for the page, made at the first sound; a device without Web Audio is silent.

use std::cell::RefCell;

use web_sys::{
    AudioBuffer, AudioContext, AudioContextState, AudioNode, AudioParam, AudioScheduledSourceNode, BiquadFilterType,
    HtmlAudioElement, OscillatorType,
};

use crate::sound::{Filter, Sound, Step, To, Wave};

#[derive(Default)]
pub struct Audio {
    context: RefCell<Option<AudioContext>>,
    noise: RefCell<Option<AudioBuffer>>,
    music: RefCell<Option<HtmlAudioElement>>,
}

fn move_along(param: &AudioParam, steps: &[Step], from: f64) {
    for &(at, value, how) in steps {
        let (value, at) = (value as f32, from + at);
        let _ = match how {
            To::Set => param.set_value_at_time(value, at),
            To::Line => param.linear_ramp_to_value_at_time(value, at),
            To::Curve => param.exponential_ramp_to_value_at_time(value, at),
        };
    }
}

impl Audio {
    pub fn track(&self, url: &str, volume: f64) {
        if self.music.borrow().is_none() {
            if volume <= 0.0 {
                return;
            }
            self.music.replace(HtmlAudioElement::new().ok());
        }
        let music = self.music.borrow();
        let Some(music) = music.as_ref() else { return };
        if music.get_attribute("src").as_deref() != Some(url) {
            music.set_loop(true);
            music.set_src(url);
        }
        music.set_volume(volume.clamp(0.0, 1.0));
        if volume <= 0.0 {
            let _ = music.pause();
        } else if music.paused() {
            // Refused before the first press: the next call asks again.
            if let Ok(playing) = music.play() {
                wasm_bindgen_futures::spawn_local(async move {
                    let _ = wasm_bindgen_futures::JsFuture::from(playing).await;
                });
            }
        }
    }

    /// The context, if anything has asked for sound yet.
    pub fn made(&self) -> Option<AudioContext> {
        self.context.borrow().clone()
    }

    /// The context, made if it is not there, and woken: browsers hold it back until the reader has pressed something,
    /// and iOS again after each time away.
    pub fn context(&self) -> Option<AudioContext> {
        if self.context.borrow().is_none() {
            self.context.replace(AudioContext::new().ok());
        }
        let context = self.made()?;
        if context.state() != AudioContextState::Running {
            let _ = context.resume();
        }
        Some(context)
    }

    pub fn play(&self, sounds: &[Sound]) {
        let Some(context) = self.context() else { return };
        for sound in sounds {
            let _ = self.one(&context, sound);
        }
    }

    fn one(&self, context: &AudioContext, sound: &Sound) -> Result<(), wasm_bindgen::JsValue> {
        let from = context.current_time() + sound.at;
        let gain = context.create_gain()?;
        move_along(&gain.gain(), &sound.gain, from);
        gain.connect_with_audio_node(&context.destination())?;
        let mut into: AudioNode = gain.into();
        if let Some((kind, hz)) = sound.filter {
            let filter = context.create_biquad_filter()?;
            filter.set_type(match kind {
                Filter::Low => BiquadFilterType::Lowpass,
                Filter::High => BiquadFilterType::Highpass,
                Filter::Band => BiquadFilterType::Bandpass,
                Filter::Sweep { low: true, .. } => BiquadFilterType::Lowpass,
                Filter::Sweep { low: false, .. } => BiquadFilterType::Bandpass,
            });
            filter.frequency().set_value(hz as f32);
            if let Filter::Sweep { to, q, .. } = kind {
                filter.q().set_value(q as f32);
                filter.frequency().set_value_at_time(hz as f32, from)?;
                filter.frequency().exponential_ramp_to_value_at_time(to as f32, from + sound.secs - 0.02)?;
            }
            filter.connect_with_audio_node(&into)?;
            into = filter.into();
        }
        if sound.wave == Wave::Noise {
            let source = context.create_buffer_source()?;
            source.set_buffer(Some(&self.noise(context)?));
            source.set_loop(true);
            source.connect_with_audio_node(&into)?;
            source.start_with_when(from)?;
            let source: &AudioScheduledSourceNode = &source;
            return source.stop_with_when(from + sound.secs);
        }
        let source = context.create_oscillator()?;
        source.set_type(match sound.wave {
            Wave::Sine => OscillatorType::Sine,
            Wave::Square => OscillatorType::Square,
            Wave::Saw => OscillatorType::Sawtooth,
            Wave::Triangle | Wave::Noise => OscillatorType::Triangle,
        });
        move_along(&source.frequency(), &sound.pitch, from);
        source.connect_with_audio_node(&into)?;
        source.start_with_when(from)?;
        source.stop_with_when(from + sound.secs)
    }

    /// A second of it, made once.
    fn noise(&self, context: &AudioContext) -> Result<AudioBuffer, wasm_bindgen::JsValue> {
        if let Some(noise) = &*self.noise.borrow() {
            return Ok(noise.clone());
        }
        let rate = context.sample_rate();
        let mut state = 1;
        let samples: Vec<f32> =
            (0..rate as u32).map(|_| (crate::js::mulberry32(&mut state) * 2.0 - 1.0) as f32).collect();
        let buffer = context.create_buffer(1, rate as u32, rate)?;
        buffer.copy_to_channel(&samples, 0)?;
        self.noise.replace(Some(buffer.clone()));
        Ok(buffer)
    }
}
