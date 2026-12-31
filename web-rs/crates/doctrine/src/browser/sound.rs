//! The two sounds of `useDoctrineSound`.

use std::cell::RefCell;

use web_sys::{AudioContext, OscillatorType};

thread_local! {
    static CONTEXT: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
}

fn context() -> Option<AudioContext> {
    CONTEXT.with_borrow_mut(|held| {
        if held.is_none() {
            *held = AudioContext::new().ok();
        }
        if let Some(context) = held {
            let _ = context.resume();
        }
        held.clone()
    })
}

/// One note: `steps` are its frequencies and when each begins.
fn play(shape: OscillatorType, steps: &[(f32, f64)], slide: Option<(f32, f64)>, loud: f32, length: f64) -> Option<()> {
    let context = context()?;
    let now = context.current_time();
    let oscillator = context.create_oscillator().ok()?;
    let gain = context.create_gain().ok()?;
    oscillator.set_type(shape);
    for (frequency, after) in steps {
        oscillator.frequency().set_value_at_time(*frequency, now + after).ok()?;
    }
    if let Some((to, after)) = slide {
        oscillator.frequency().exponential_ramp_to_value_at_time(to, now + after).ok()?;
    }
    gain.gain().set_value_at_time(loud, now).ok()?;
    gain.gain().exponential_ramp_to_value_at_time(0.01, now + length).ok()?;
    oscillator.connect_with_audio_node(&gain).ok()?;
    gain.connect_with_audio_node(&context.destination()).ok()?;
    oscillator.start_with_when(now).ok()?;
    oscillator.stop_with_when(now + length).ok()?;
    Some(())
}

/// Only during Sahur.
pub fn tung() {
    let _ = play(OscillatorType::Square, &[(120.0, 0.0)], Some((60.0, 0.15)), 0.3, 0.2);
}

pub fn success() {
    let _ = play(OscillatorType::Sine, &[(523.0, 0.0), (659.0, 0.1), (784.0, 0.2)], None, 0.2, 0.4);
}
