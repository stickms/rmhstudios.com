//! What is heard (`audio/EngineSound.ts`, `audio/LofiRadio.ts`, the seatbelt chime). The kit's sounds are begun and left
//! alone, so what React holds and bends is said here again every beat: the engine as short overlapping notes, the
//! radio's pad as one chord a bar.

use kit::sound::{Filter, Sound, To, Wave};

/// Seconds between two of the engine's notes.
const DRONE: f64 = 0.1;
const GEARS: [f64; 5] = [14.0, 26.0, 38.0, 50.0, 65.0];
const UPSHIFT: f64 = 0.92;
const DOWNSHIFT: f64 = 0.22;
const SHIFT_COOLDOWN: f64 = 0.55;
/// The engine's master gain.
const ENGINE: f64 = 0.07;

fn swell(wave: Wave, hz: f64, gain: f64, at: f64, secs: f64) -> Sound {
    Sound {
        wave,
        at,
        secs,
        pitch: vec![(0.0, hz, To::Set)],
        gain: vec![
            (0.0, 0.0, To::Set),
            (secs * 0.3, gain, To::Line),
            (secs * 0.7, gain, To::Set),
            (secs, 0.0, To::Line),
        ],
        filter: None,
    }
}

fn hit(wave: Wave, gain: f64, rise: f64, fall: f64, filter: Filter, hz: f64) -> Sound {
    Sound {
        wave,
        at: 0.0,
        secs: fall + 0.02,
        pitch: Vec::new(),
        gain: vec![(0.0, 0.0001, To::Set), (rise, gain, To::Line), (fall, 0.0001, To::Curve)],
        filter: Some((filter, hz)),
    }
}

#[derive(Clone, Debug)]
pub struct Engine {
    rpm: f64,
    spool: f64,
    thrust: bool,
    pub gear: usize,
    shift: f64,
    next: f64,
}

impl Default for Engine {
    fn default() -> Self {
        Self { rpm: 0.0, spool: 0.0, thrust: false, gear: 1, shift: 0.0, next: 0.0 }
    }
}

impl Engine {
    pub fn update(&mut self, dt: f64, velocity: f64, throttle: f64, out: &mut Vec<Sound>) {
        let speed = velocity.abs();
        self.shift = (self.shift - dt).max(0.0);
        let within = |gear: usize| {
            let bottom = if gear == 1 { 0.0 } else { GEARS[gear - 2] };
            ((speed - bottom) / (GEARS[gear - 1] - bottom)).clamp(0.0, 1.0)
        };
        if self.shift <= 0.0 {
            let at = within(self.gear);
            let to = if at > UPSHIFT && self.gear < GEARS.len() {
                Some(self.gear + 1)
            } else if at < DOWNSHIFT && self.gear > 1 {
                Some(self.gear - 1)
            } else {
                None
            };
            if let Some(gear) = to {
                self.gear = gear;
                self.shift = SHIFT_COOLDOWN;
                out.push(hit(Wave::Noise, 0.04 * ENGINE, 0.005, 0.06, Filter::Low, 800.0));
            }
        }
        let target = within(self.gear);
        let rate = if target > self.rpm { 8.0 } else { 5.0 };
        self.rpm += (target - self.rpm) * (1.0 - (-rate * dt).exp());
        let thrusting = throttle > 0.0 && speed > 8.0;
        self.spool = if thrusting { (self.spool + dt * 0.5).min(1.0) } else { (self.spool - dt * 0.8).max(0.0) };
        if self.thrust && throttle == 0.0 && self.spool > 0.3 {
            out.push(hit(Wave::Noise, 0.06 * ENGINE, 0.01, 0.18, Filter::Band, 3000.0));
            self.spool = 0.0;
        }
        self.thrust = thrusting;
        self.next -= dt;
        if self.next <= 0.0 {
            self.next = DRONE;
            let base = 30.0 + (self.gear - 1) as f64 * 6.0 + self.rpm * 90.0;
            let gain = (0.3 + self.rpm * 0.7) * ENGINE;
            let through = |s: Sound| s.through(Filter::Band, base * 1.5);
            out.push(through(swell(Wave::Saw, base, gain, 0.0, DRONE * 1.6)));
            out.push(through(swell(Wave::Saw, base * 1.0029, gain, 0.0, DRONE * 1.6)));
            out.push(through(swell(Wave::Square, base * 2.0, gain * 0.15, 0.0, DRONE * 1.6)));
            if self.spool > 0.02 {
                out.push(swell(Wave::Sine, 2000.0 + self.spool * 4000.0, self.spool * 0.08 * ENGINE, 0.0, DRONE * 1.6));
            }
        }
    }
}

/// The two tones as a drive begins.
pub fn chime() -> Vec<Sound> {
    [(523.25, 0.1), (659.25, 0.35)]
        .into_iter()
        .map(|(hz, at)| Sound {
            wave: Wave::Sine,
            at,
            secs: 0.45,
            pitch: vec![(0.0, hz, To::Set)],
            gain: vec![(0.0, 0.0001, To::Set), (0.02, 0.06, To::Line), (0.15, 0.06, To::Set), (0.4, 0.001, To::Curve)],
            filter: None,
        })
        .collect()
}

type Chords = [[u8; 4]; 4];

const LOFI: [Chords; 3] = [
    [[57, 60, 64, 67], [53, 57, 60, 64], [48, 52, 55, 59], [55, 59, 62, 66]],
    [[50, 53, 57, 60], [55, 59, 62, 65], [48, 52, 55, 59], [57, 60, 64, 67]],
    [[52, 55, 59, 62], [57, 60, 64, 67], [50, 53, 57, 60], [55, 59, 62, 66]],
];
const JAZZ: [Chords; 2] = [
    [[50, 53, 57, 60], [55, 59, 62, 65], [48, 52, 55, 59], [57, 61, 64, 67]],
    [[53, 56, 60, 63], [58, 62, 65, 68], [51, 55, 58, 62], [48, 51, 55, 58]],
];

fn hz(midi: i32) -> f64 {
    440.0 * 2f64.powf(f64::from(midi - 69) / 12.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Station {
    #[default]
    Off,
    Lofi,
    Jazz,
}

#[derive(Clone, Debug, Default)]
pub struct Radio {
    pub station: Station,
    progression: usize,
    beat: f64,
    /// Seconds until the next eighth.
    wait: f64,
    index: usize,
    chord: usize,
    pop: f64,
}

impl Radio {
    /// Off, lo-fi, jazz, off.
    pub fn toggle(&mut self, random: &mut dyn FnMut() -> f64, out: &mut Vec<Sound>) -> Station {
        self.station = match self.station {
            Station::Off => Station::Lofi,
            Station::Lofi => Station::Jazz,
            Station::Jazz => Station::Off,
        };
        let jazz = self.station == Station::Jazz;
        if jazz {
            out.push(hit(Wave::Noise, 0.08 * 0.15, 0.001, 0.3, Filter::Band, 3000.0));
        }
        let (least, range, count) = if jazz { (100.0, 20.0, JAZZ.len()) } else { (75.0, 10.0, LOFI.len()) };
        self.beat = 60.0 / (least + random() * range);
        self.progression = ((random() * count as f64) as usize).min(count - 1);
        self.index = 0;
        self.chord = 0;
        self.wait = if jazz { 0.45 } else { 0.1 };
        self.pop = 0.0;
        self.station
    }

    pub fn update(&mut self, dt: f64, volume: f64, random: &mut dyn FnMut() -> f64, out: &mut Vec<Sound>) {
        let jazz = match self.station {
            Station::Off => return,
            station => station == Station::Jazz,
        };
        let progression: &Chords = if jazz { &JAZZ[self.progression] } else { &LOFI[self.progression] };
        let eighth = self.beat / 2.0;
        self.wait -= dt;
        while self.wait < 0.2 {
            let at = self.wait.max(0.0);
            let in_bar = self.index % 16;
            if in_bar == 0 && self.index > 0 {
                self.chord += 1;
            }
            let chord = progression[self.chord % progression.len()];
            let root = i32::from(chord[0]) - 12;
            if in_bar == 0 {
                let (wave, gain, cut) = if jazz { (Wave::Triangle, 0.14, 600.0) } else { (Wave::Saw, 0.12, 800.0) };
                for note in chord {
                    let pad = swell(wave, hz(i32::from(note)), gain * volume / 4.0, at, eighth * 16.0);
                    out.push(pad.through(Filter::Low, cut));
                }
            }
            if random() >= 0.1 {
                let (gain, long, cut, swing) = if jazz {
                    let swing = if self.index % 2 == 1 { eighth * 0.22 } else { 0.0 };
                    (0.01 + random() * 0.02, 0.1, 4000.0, swing)
                } else {
                    (0.02 + random() * 0.04, 0.05, 8000.0, 0.0)
                };
                out.push(hit(Wave::Noise, gain * volume, 0.001, long, Filter::High, cut).after(at + swing));
            }
            if jazz {
                const WALK: [i32; 8] = [0, 4, 7, 12, 7, 4, 0, -5];
                let note = hz(root + WALK[in_bar % WALK.len()]);
                out.push(swell(Wave::Sine, note, 0.2 * volume, at, eighth).through(Filter::Low, 250.0));
                if in_bar.is_multiple_of(4) && random() >= 0.3 {
                    let note = chord[((random() * 4.0) as usize).min(3)];
                    let long = (1.0 + random()) * self.beat;
                    let tune = swell(Wave::Square, hz(i32::from(note) + 12), 0.05 * volume, at, long);
                    out.push(tune.through(Filter::Low, 1200.0));
                }
            } else if in_bar.is_multiple_of(4) {
                let note = hz(if in_bar % 8 == 4 { root + 12 } else { root });
                out.push(swell(Wave::Sine, note, 0.18 * volume, at, eighth * 4.0).through(Filter::Low, 300.0));
            }
            self.wait += eighth;
            self.index += 1;
        }
        if !jazz {
            self.pop += dt;
            if self.pop > 0.5 + random() * 1.5 {
                self.pop = 0.0;
                out.push(hit(Wave::Noise, 0.06 * volume, 0.001, 0.012, Filter::High, 200.0));
            }
        }
    }
}
