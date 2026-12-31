//! The nodes: Tone's channel strips, limiter and synths in the Web Audio API (`graph.ts`, `RMHDrums.ts`).

use std::collections::BTreeMap;

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    AudioBuffer, AudioNode, AudioParam, BaseAudioContext, BiquadFilterType, ChannelCountMode, OscillatorType,
};

use super::plan::{CLICK, CLICK_DB, Envelope, HAT_DB, Hit, LEAD_DB, Plan, Voice, approach};

/// `stop(when)`, by the interface that has it undeprecated.
fn stop(source: &web_sys::AudioBufferSourceNode, when: f64) -> Result<(), JsValue> {
    source.unchecked_ref::<web_sys::AudioScheduledSourceNode>().stop_with_when(when)
}

pub(crate) fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// A 0 to 1 fader as a gain; its bottom is -100 dB.
fn fader(gain: f64) -> f64 {
    if gain <= 0.0 { db_to_gain(-100.0) } else { gain }
}

fn tau(ramp: f64) -> f64 {
    (ramp + 1.0).ln() / 200f64.ln()
}

/// Tone's exponential ramp from `from` (the value at `start`) to `to`, stopping at `until`.
fn glide(param: &AudioParam, start: f64, from: f64, to: f64, ramp: f64, until: f64, map: &impl Fn(f64) -> f64) {
    let _ = param.set_target_at_time(map(to) as f32, start, tau(ramp).max(1e-6));
    let knee = ramp * 0.9;
    if until >= start + knee {
        let _ = param.set_value_at_time(map(approach(from, to, ramp, knee)) as f32, start + knee);
        if until >= start + ramp {
            let _ = param.linear_ramp_to_value_at_time(map(to) as f32, start + ramp);
            return;
        }
    }
    let at = until - start;
    let _ = param.set_value_at_time(map(approach(from, to, ramp, at)) as f32, until);
}

/// A note's whole envelope: attack, decay, and the release `held` seconds after `at`.
pub(crate) fn envelope(param: &AudioParam, e: &Envelope, at: f64, held: f64, peak: f64, map: impl Fn(f64) -> f64) {
    let _ = param.set_value_at_time(map(0.0) as f32, at);
    let off = at + held;
    let level = e.level(peak, held);
    if held <= e.attack {
        let _ = param.linear_ramp_to_value_at_time(map(level) as f32, off);
    } else {
        let top = at + e.attack;
        let _ = param.linear_ramp_to_value_at_time(map(peak) as f32, top);
        glide(param, top, peak, peak * e.sustain, e.decay, off, &map);
    }
    if e.sustain == 0.0 && held >= e.attack + e.decay {
        return;
    }
    let _ = param.set_value_at_time(map(level) as f32, off);
    glide(param, off, level, 0.0, e.release, off + e.release, &map);
}

/// `Tone.Channel`: a panner that mixes its input down to `channels`, then the fader. Returns (input, output).
fn channel(ctx: &BaseAudioContext, channels: u32, pan: f64, gain: f64) -> Result<(AudioNode, AudioNode), JsValue> {
    let panner = ctx.create_stereo_panner()?;
    panner.set_channel_count(channels);
    panner.set_channel_count_mode(ChannelCountMode::Explicit);
    panner.pan().set_value(pan as f32);
    let volume = ctx.create_gain()?;
    volume.gain().set_value(gain as f32);
    panner.connect_with_audio_node(&volume)?;
    Ok((panner.unchecked_into(), volume.unchecked_into()))
}

/// The master channel and limiter into the destination; its input.
pub(crate) fn master(ctx: &BaseAudioContext, volume: f64) -> Result<AudioNode, JsValue> {
    let (input, output) = channel(ctx, 2, 0.0, fader(volume))?;
    let limiter = ctx.create_dynamics_compressor()?;
    limiter.threshold().set_value(-1.0);
    limiter.ratio().set_value(20.0);
    limiter.attack().set_value(0.003);
    limiter.release().set_value(0.01);
    limiter.knee().set_value(30.0);
    output.connect_with_audio_node(&limiter)?;
    limiter.connect_with_audio_node(&ctx.destination())?;
    Ok(input)
}

/// One track's strip into the master; its input.
pub(crate) fn strip(ctx: &BaseAudioContext, master: &AudioNode, volume: f64, pan: f64) -> Result<AudioNode, JsValue> {
    let (input, output) = channel(ctx, 1, pan.clamp(-1.0, 1.0), fader(volume))?;
    output.connect_with_audio_node(master)?;
    Ok(input)
}

/// Tone's noise buffers: five seconds of white or pink, looped.
fn noise_buffer(ctx: &BaseAudioContext, pink: bool) -> Result<AudioBuffer, JsValue> {
    const LENGTH: u32 = 44_100 * 5;
    let buffer = ctx.create_buffer(2, LENGTH, ctx.sample_rate())?;
    let mut data = vec![0f32; LENGTH as usize];
    for channel in 0..2 {
        let mut b = [0f64; 7];
        for out in &mut data {
            let white = js_sys::Math::random() * 2.0 - 1.0;
            *out = if pink {
                b[0] = 0.99886 * b[0] + white * 0.0555179;
                b[1] = 0.99332 * b[1] + white * 0.0750759;
                b[2] = 0.969 * b[2] + white * 0.153852;
                b[3] = 0.8665 * b[3] + white * 0.3104856;
                b[4] = 0.55 * b[4] + white * 0.5329522;
                b[5] = -0.7616 * b[5] - white * 0.016898;
                let sum = b.iter().sum::<f64>() + white * 0.5362;
                b[6] = white * 0.115926;
                (sum * 0.11) as f32
            } else {
                white as f32
            };
        }
        buffer.copy_to_channel(&data, channel)?;
    }
    Ok(buffer)
}

/// An oscillator through its envelope into `out`, from `at` to `end`.
pub(crate) fn tone(
    ctx: &BaseAudioContext,
    out: &AudioNode,
    kind: OscillatorType,
    frequency: f64,
    at: f64,
    end: f64,
) -> Result<(web_sys::OscillatorNode, web_sys::GainNode), JsValue> {
    let osc = ctx.create_oscillator()?;
    osc.set_type(kind);
    osc.frequency().set_value(frequency as f32);
    let amp = ctx.create_gain()?;
    amp.gain().set_value(0.0);
    osc.connect_with_audio_node(&amp)?;
    amp.connect_with_audio_node(out)?;
    osc.start_with_when(at)?;
    if end.is_finite() {
        osc.stop_with_when(end)?;
    }
    Ok((osc, amp))
}

/// The metronome's and count-in's click: C6 on the downbeat, C5 else, a 32nd long.
pub(crate) fn click(
    ctx: &BaseAudioContext,
    out: &AudioNode,
    down: bool,
    at: f64,
    bpm: f64,
) -> Result<web_sys::OscillatorNode, JsValue> {
    let held = 60.0 / bpm.max(1.0) / 8.0;
    let pitch = if down { 1046.502 } else { 523.251 };
    let (osc, amp) = tone(ctx, out, OscillatorType::Triangle, pitch, at, at + CLICK.length(held))?;
    let gain = db_to_gain(CLICK_DB);
    envelope(&amp.gain(), &CLICK, at, held, 1.0, |v| v * gain);
    Ok(osc)
}

/// Every hit of a plan into its track's strip.
pub(crate) fn play_hits(ctx: &BaseAudioContext, strips: &[AudioNode], plan: &Plan) -> Result<(), JsValue> {
    let mut kits: BTreeMap<usize, AudioNode> = BTreeMap::new();
    let mut noises: [Option<AudioBuffer>; 2] = [None, None];
    for hit in &plan.hits {
        let strip = &strips[hit.track];
        let out = if hit.voice == Voice::Lead {
            strip.clone()
        } else if let Some(kit) = kits.get(&hit.track) {
            kit.clone()
        } else {
            // The drum machine's own channel.
            let (input, output) = channel(ctx, 1, 0.0, 1.0)?;
            output.connect_with_audio_node(strip)?;
            kits.insert(hit.track, input.clone());
            input
        };
        let out = match hit.cut {
            Some(cut) => {
                let gate = ctx.create_gain()?;
                let _ = gate.gain().set_value_at_time(1.0, cut);
                let _ = gate.gain().linear_ramp_to_value_at_time(0.0, cut + 0.002);
                gate.connect_with_audio_node(&out)?;
                gate.unchecked_into()
            }
            None => out,
        };
        play_hit(ctx, &out, hit, &mut noises)?;
    }
    Ok(())
}

fn play_hit(
    ctx: &BaseAudioContext,
    out: &AudioNode,
    hit: &Hit,
    noises: &mut [Option<AudioBuffer>; 2],
) -> Result<(), JsValue> {
    let Hit { at, held, frequency, velocity, envelope: e, .. } = *hit;
    let end = at + e.length(held);
    match hit.voice {
        Voice::Lead | Voice::Perc => {
            let (_, amp) = tone(ctx, out, OscillatorType::Triangle, frequency, at, end)?;
            let gain = if hit.voice == Voice::Lead { db_to_gain(LEAD_DB) } else { 1.0 };
            envelope(&amp.gain(), &e, at, held, velocity, |v| v * gain);
        }
        Voice::Membrane { pitch_decay, octaves } => {
            let (osc, amp) = tone(ctx, out, OscillatorType::Sine, frequency, at, end)?;
            let _ = osc.frequency().set_value_at_time((frequency * octaves) as f32, at);
            let _ = osc.frequency().exponential_ramp_to_value_at_time(frequency as f32, at + pitch_decay);
            envelope(&amp.gain(), &e, at, held, velocity, |v| v);
        }
        Voice::Noise { pink } => {
            let slot = &mut noises[usize::from(pink)];
            if slot.is_none() {
                *slot = Some(noise_buffer(ctx, pink)?);
            }
            let source = ctx.create_buffer_source()?;
            source.set_buffer(slot.as_ref());
            source.set_loop(true);
            let amp = ctx.create_gain()?;
            amp.gain().set_value(0.0);
            source.connect_with_audio_node(&amp)?;
            amp.connect_with_audio_node(out)?;
            let length = slot.as_ref().map_or(1.0, AudioBuffer::duration);
            source.start_with_when_and_grain_offset(at, js_sys::Math::random() * (length - 0.001))?;
            stop(&source, end)?;
            envelope(&amp.gain(), &e, at, held, velocity, |v| v);
        }
        Voice::Metal => {
            let amp = ctx.create_gain()?;
            amp.gain().set_value(0.0);
            let level = ctx.create_gain()?;
            level.gain().set_value(db_to_gain(HAT_DB) as f32);
            amp.connect_with_audio_node(&level)?;
            level.connect_with_audio_node(out)?;
            let highpass = ctx.create_biquad_filter()?;
            highpass.set_type(BiquadFilterType::Highpass);
            highpass.q().set_value(0.0);
            highpass.connect_with_audio_node(&amp)?;
            // Resonance 4000 Hz, 1.5 octaves above it at the top of the envelope.
            let (low, high) = (4000.0, 4000.0 * 2f64.powf(1.5));
            highpass.frequency().set_value(low as f32);
            envelope(&amp.gain(), &e, at, held, velocity, |v| v);
            envelope(&highpass.frequency(), &e, at, held, velocity, |v| low + v * (high - low));
            for ratio in [1.0, 1.483, 1.932, 2.546, 2.63, 3.897] {
                let f = frequency * ratio;
                let carrier = ctx.create_oscillator()?;
                carrier.set_type(OscillatorType::Square);
                carrier.frequency().set_value(f as f32);
                let modulator = ctx.create_oscillator()?;
                modulator.set_type(OscillatorType::Square);
                modulator.frequency().set_value((f * 5.1) as f32);
                let depth = ctx.create_gain()?;
                depth.gain().set_value((f * 32.0) as f32);
                modulator.connect_with_audio_node(&depth)?;
                depth.connect_with_audio_param(&carrier.frequency())?;
                carrier.connect_with_audio_node(&highpass)?;
                for osc in [&carrier, &modulator] {
                    osc.start_with_when(at)?;
                    osc.stop_with_when(end)?;
                }
            }
        }
    }
    Ok(())
}

/// A sample player with its fades.
pub(crate) fn play_sample(
    ctx: &BaseAudioContext,
    out: &AudioNode,
    buffer: &AudioBuffer,
    s: &super::plan::Sample,
) -> Result<(), JsValue> {
    if s.offset >= buffer.duration() {
        return Ok(());
    }
    let source = ctx.create_buffer_source()?;
    source.set_buffer(Some(buffer));
    let gain = ctx.create_gain()?;
    let level = gain.gain();
    if s.fade_in > 0.0 {
        level.set_value_at_time(0.0, s.at)?;
        level.linear_ramp_to_value_at_time(1.0, s.at + s.fade_in)?;
    } else {
        level.set_value_at_time(1.0, s.at)?;
    }
    let end = s.at + s.length;
    if s.fade_out > 0.0 {
        let from = (end - s.fade_out).max(s.at + s.fade_in);
        if from < end {
            level.set_value_at_time(1.0, from)?;
            level.linear_ramp_to_value_at_time(0.0, end)?;
        }
    }
    source.connect_with_audio_node(&gain)?;
    gain.connect_with_audio_node(out)?;
    source.start_with_when_and_grain_offset(s.at, s.offset)?;
    stop(&source, end)?;
    Ok(())
}
