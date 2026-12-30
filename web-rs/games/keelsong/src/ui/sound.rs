//! All sound is made here: wind, the salt's chord, the ground's rumble, wings, bells and the keelback's call. The beds
//! go on as long as the page, so they are nodes of the game's own and not the kit's single sounds.

/// How loud each bed is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mix {
    pub wind: f64,
    pub song: f64,
    pub rumble: f64,
    pub wing: f64,
    /// Beats of the wings in a second.
    pub beat: f64,
    pub cut: f64,
}

/// Something heard once, and how loud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Bell(f64),
    Chime,
    Lantern,
    Warn(f64),
    Breach(f64),
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct Sound;

#[cfg(not(target_arch = "wasm32"))]
impl Sound {
    pub fn start(&mut self) {}
    pub fn mute(&mut self, _on: bool) {}
    pub fn mix(&mut self, _to: &Mix, _dt: f64) {}
    pub fn play(&mut self, _cue: Cue) {}
}

#[cfg(target_arch = "wasm32")]
pub use browser::Sound;

#[cfg(target_arch = "wasm32")]
mod browser {
    use web_sys::{
        AudioBuffer, AudioBufferSourceNode, AudioContext, AudioNode, BiquadFilterNode, BiquadFilterType, GainNode,
        OscillatorNode, OscillatorType,
    };

    use super::{Cue, Mix};

    type Done<T> = Option<T>;

    struct Graph {
        context: AudioContext,
        master: GainNode,
        noise: AudioBuffer,
        /// Wind, song, rumble, cut.
        beds: [GainNode; 4],
    }

    #[derive(Default)]
    pub struct Sound {
        graph: Option<Graph>,
        muted: bool,
        wing: f64,
    }

    const LOUD: f32 = 0.55;

    impl Sound {
        /// From a press: browsers only start sound on one.
        pub fn start(&mut self) {
            match &self.graph {
                Some(graph) => drop(graph.context.resume()),
                None => self.graph = Graph::new(if self.muted { 0.0 } else { LOUD }),
            }
        }

        pub fn mute(&mut self, on: bool) {
            self.muted = on;
            if let Some(graph) = &self.graph {
                let gain = if on { 0.0 } else { LOUD };
                let _ = graph.master.gain().set_target_at_time(gain, graph.context.current_time(), 0.05);
            }
        }

        pub fn mix(&mut self, to: &Mix, dt: f64) {
            let Some(graph) = &self.graph else { return };
            let now = graph.context.current_time();
            for (bed, loud) in graph.beds.iter().zip([to.wind, to.song, to.rumble, to.cut]) {
                let _ = bed.gain().set_target_at_time(loud as f32, now, 0.12);
            }
            if to.wing <= 0.0 {
                return;
            }
            self.wing += dt * to.beat;
            if self.wing >= 1.0 {
                self.wing %= 1.0;
                graph.burst(260.0, 0.16, to.wing);
            }
        }

        pub fn play(&mut self, cue: Cue) {
            let Some(graph) = &self.graph else { return };
            let many = |notes: &[f32], secs: f64, gap: f64| {
                for (i, hz) in notes.iter().enumerate() {
                    graph.tone(OscillatorType::Triangle, *hz, *hz, secs, 0.16, i as f64 * gap);
                }
            };
            match cue {
                Cue::Bell(loud) => {
                    for (hz, part) in [(523.0, 1.0), (1246.0, 0.45), (1987.0, 0.2)] {
                        graph.tone(OscillatorType::Sine, hz, hz, 1.5, loud * part, 0.0);
                    }
                }
                Cue::Chime => many(&[392.0, 587.0, 784.0], 0.7, 0.09),
                Cue::Lantern => many(&[196.0, 294.0, 392.0, 587.0, 784.0, 988.0], 3.2, 0.2),
                Cue::Warn(loud) => graph.tone(OscillatorType::Sawtooth, 48.0, 92.0, 2.3, 0.8 * loud, 0.0),
                Cue::Breach(loud) => {
                    graph.burst(900.0, 2.6, 0.9 * loud);
                    graph.tone(OscillatorType::Sawtooth, 150.0, 46.0, 2.4, 0.34 * loud, 0.0);
                    graph.tone(OscillatorType::Sawtooth, 224.0, 61.0, 2.0, 0.22 * loud, 0.1);
                }
            }
        }
    }

    impl Graph {
        fn new(loud: f32) -> Done<Self> {
            let context = AudioContext::new().ok()?;
            let _ = context.resume();
            let master = context.create_gain().ok()?;
            master.gain().set_value(loud);
            let squash = context.create_dynamics_compressor().ok()?;
            master.connect_with_audio_node(&squash).ok()?;
            squash.connect_with_audio_node(&context.destination()).ok()?;
            let rate = context.sample_rate();
            let noise = context.create_buffer(1, rate as u32 * 3, rate).ok()?;
            let mut dice = 1;
            let samples: Vec<f32> =
                (0..noise.length()).map(|_| (kit::js::mulberry32(&mut dice) * 2.0 - 1.0) as f32).collect();
            noise.copy_to_channel(&samples, 0).ok()?;
            let bed = || {
                let gain = context.create_gain().ok()?;
                gain.gain().set_value(0.0);
                gain.connect_with_audio_node(&master).ok()?;
                Some(gain)
            };
            let beds = [bed()?, bed()?, bed()?, bed()?];
            let this = Self { context, master, noise, beds };
            this.fill()?;
            Some(this)
        }

        fn fill(&self) -> Done<()> {
            let [wind, song, rumble, cut] = &self.beds;
            let (_, breeze) = self.hiss(wind, BiquadFilterType::Bandpass, 420.0, 0.6)?;
            let depth = self.context.create_gain().ok()?;
            depth.gain().set_value(190.0);
            depth.connect_with_audio_param(&breeze.frequency()).ok()?;
            self.hum(&depth, OscillatorType::Sine, 0.11, 1.0)?;
            // The salt sings an open chord with slow beating between close pairs.
            for (hz, loud) in [(196.0, 0.3), (197.1, 0.3), (293.7, 0.2), (440.0, 0.12), (441.6, 0.12), (659.3, 0.06)] {
                self.hum(song, OscillatorType::Sine, hz, loud)?;
            }
            self.hiss(rumble, BiquadFilterType::Lowpass, 75.0, 1.2)?;
            self.hum(rumble, OscillatorType::Triangle, 34.0, 0.7)?;
            // Dunes boom between about 60 and 105 Hz, which small speakers can also play.
            for hz in [84.0, 85.3] {
                self.hum(rumble, OscillatorType::Sine, hz, 0.16)?;
            }
            self.hiss(cut, BiquadFilterType::Bandpass, 2600.0, 5.0)?;
            self.hum(cut, OscillatorType::Triangle, 587.0, 0.2)
        }

        /// A note without end.
        fn hum(&self, into: &AudioNode, wave: OscillatorType, hz: f32, loud: f32) -> Done<()> {
            let (note, gain): (OscillatorNode, GainNode) =
                (self.context.create_oscillator().ok()?, self.context.create_gain().ok()?);
            note.set_type(wave);
            note.frequency().set_value(hz);
            gain.gain().set_value(loud);
            note.connect_with_audio_node(&gain).ok()?.connect_with_audio_node(into).ok()?;
            note.start().ok()
        }

        /// Noise without end, through a filter.
        fn hiss(
            &self,
            into: &AudioNode,
            kind: BiquadFilterType,
            hz: f32,
            q: f32,
        ) -> Done<(AudioBufferSourceNode, BiquadFilterNode)> {
            let source = self.context.create_buffer_source().ok()?;
            source.set_buffer(Some(&self.noise));
            source.set_loop(true);
            let filter = self.context.create_biquad_filter().ok()?;
            filter.set_type(kind);
            filter.frequency().set_value(hz);
            filter.q().set_value(q);
            source.connect_with_audio_node(&filter).ok()?.connect_with_audio_node(into).ok()?;
            source.start().ok()?;
            Some((source, filter))
        }

        fn burst(&self, hz: f32, secs: f64, loud: f64) {
            let made = || {
                let now = self.context.current_time();
                let gain = self.context.create_gain().ok()?;
                let (source, filter) = self.hiss(&gain, BiquadFilterType::Lowpass, hz, 0.8)?;
                let level = gain.gain();
                level.set_value_at_time(0.0, now).ok()?;
                level.linear_ramp_to_value_at_time(loud as f32, now + secs * 0.25).ok()?;
                level.exponential_ramp_to_value_at_time(0.001, now + secs).ok()?;
                filter.frequency().set_target_at_time(hz * 0.4, now, secs * 0.4).ok()?;
                gain.connect_with_audio_node(&self.master).ok()?;
                let source: &web_sys::AudioScheduledSourceNode = &source;
                source.stop_with_when(now + secs + 0.1).ok()
            };
            made().unwrap_or_default();
        }

        fn tone(&self, wave: OscillatorType, hz: f32, to: f32, secs: f64, loud: f64, wait: f64) {
            let made = || {
                let at = self.context.current_time() + wait;
                let (note, gain) = (self.context.create_oscillator().ok()?, self.context.create_gain().ok()?);
                note.set_type(wave);
                note.frequency().set_value_at_time(hz, at).ok()?;
                note.frequency().exponential_ramp_to_value_at_time(to, at + secs).ok()?;
                let level = gain.gain();
                level.set_value_at_time(0.0001, at).ok()?;
                level.exponential_ramp_to_value_at_time((loud as f32).max(0.0001), at + (secs * 0.2).min(0.12)).ok()?;
                level.exponential_ramp_to_value_at_time(0.0001, at + secs).ok()?;
                note.connect_with_audio_node(&gain).ok()?.connect_with_audio_node(&self.master).ok()?;
                note.start_with_when(at).ok()?;
                note.stop_with_when(at + secs).ok()
            };
            made().unwrap_or_default();
        }
    }
}
