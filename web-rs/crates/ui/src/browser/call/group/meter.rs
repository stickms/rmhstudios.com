//! Who is talking (`lib/groupcall/mesh.ts`): an analyser on each stream, read every 80 ms while the call has a
//! microphone. Nothing of it reaches the speakers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use leptos::prelude::*;
use web_sys::{AnalyserNode, AudioContext, AudioContextState, MediaStream, MediaStreamAudioSourceNode};

use crate::calc::group_call::speaks;

struct Voice {
    stream: MediaStream,
    source: MediaStreamAudioSourceNode,
    analyser: AnalyserNode,
    speaking: bool,
    loud_at: f64,
}

impl Drop for Voice {
    fn drop(&mut self) {
        let _ = self.source.disconnect();
    }
}

#[derive(Default)]
struct Meter {
    /// One per document, never closed: browsers cap how many there may be.
    context: Option<AudioContext>,
    voices: HashMap<String, Voice>,
    tick: Option<IntervalHandle>,
}

thread_local!(static METER: RefCell<Meter> = RefCell::default());

pub fn start() {
    METER.with_borrow_mut(|meter| {
        if meter.context.is_none() {
            meter.context = AudioContext::new().ok();
        }
        if let Some(context) = &meter.context
            && context.state() == AudioContextState::Suspended
        {
            let _ = context.resume();
        }
        if meter.tick.is_none() {
            meter.tick = set_interval_with_handle(tick, Duration::from_millis(80)).ok();
        }
    });
}

pub fn stop() {
    METER.with_borrow_mut(|meter| {
        meter.voices.clear();
        if let Some(tick) = meter.tick.take() {
            tick.clear();
        }
    });
}

pub fn talking() -> Vec<String> {
    METER.with_borrow(|meter| meter.voices.iter().filter(|(_, v)| v.speaking).map(|(user, _)| user.clone()).collect())
}

fn voice(context: &AudioContext, stream: MediaStream) -> Option<Voice> {
    let source = context.create_media_stream_source(&stream).ok()?;
    let analyser = context.create_analyser().ok()?;
    analyser.set_fft_size(512);
    source.connect_with_audio_node(&analyser).ok()?;
    Some(Voice { stream, source, analyser, speaking: false, loud_at: 0.0 })
}

fn tick() {
    let streams = super::streams();
    let now = js_sys::Date::now();
    let changed: Vec<(String, bool)> = METER.with_borrow_mut(|meter| {
        let Some(context) = meter.context.clone() else { return Vec::new() };
        let mut changed = Vec::new();
        meter.voices.retain(|user, held| {
            let kept = streams.iter().any(|(theirs, stream)| theirs == user && *stream == held.stream);
            if !kept && held.speaking {
                changed.push((user.clone(), false));
            }
            kept
        });
        let mut samples = [0u8; 512];
        for (user, stream) in streams {
            if !meter.voices.contains_key(&user) {
                let Some(made) = voice(&context, stream) else { continue };
                meter.voices.insert(user.clone(), made);
            }
            let Some(held) = meter.voices.get_mut(&user) else { continue };
            held.analyser.get_byte_time_domain_data(&mut samples);
            // Bytes are centred on 128.
            let sum: f32 = samples.iter().map(|&s| (f32::from(s) - 128.0) / 128.0).map(|s| s * s).sum();
            let (speaking, loud_at) = speaks((sum / 512.0).sqrt(), held.speaking, held.loud_at, now);
            held.loud_at = loud_at;
            if speaking != held.speaking {
                held.speaking = speaking;
                changed.push((user, speaking));
            }
        }
        changed
    });
    changed.iter().for_each(|(user, speaking)| super::view::speaking(user, *speaking));
}
