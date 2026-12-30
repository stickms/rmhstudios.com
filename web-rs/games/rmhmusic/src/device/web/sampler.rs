//! The sampled instruments (`audio/instruments/sampler.ts`, `loader.ts` and the registry of `engine.ts`): recorded
//! zones decoded into buffers. At most two instruments stay decoded. The files are under
//! `<meta name="asset-base">` (the CDN in production, nothing in development) and `SAMPLE_DIR`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use js_sys::{ArrayBuffer, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{AudioBuffer, AudioBufferSourceNode, BiquadFilterNode, BiquadFilterType, GainNode};

use super::super::InstrumentId;
use super::super::load::{CONCURRENCY, Load, RETRY_DELAYS_MS, ZONE_TIMEOUT_MS};
use super::super::voices::Pool;
use super::super::zones::{Zone, chord_gain, coverage, nearest_zone, velocity_cutoff_hz, velocity_gain, zones_of};
use super::Dev;
use super::dom;
use super::sound::{Audio, scheduled};

const SAMPLE_DIR: &str = "/music/rmhmusic/instruments";
/// The fade-in of every voice, and how fast a replaced one gets out of the way.
const ATTACK_S: f64 = 0.004;
const HANDOVER_S: f64 = 0.07;
const MAX_DECODED: usize = 2;

pub struct Instrument {
    load: Load,
    /// The zones that came, and their sound.
    zones: Vec<Zone>,
    buffers: Vec<AudioBuffer>,
    pool: Pool,
    voices: HashMap<u32, Voice>,
}

impl Instrument {
    fn new(id: InstrumentId) -> Self {
        let max = id.meta().max_voices;
        Self {
            load: Load::Idle,
            zones: Vec::new(),
            buffers: Vec::new(),
            pool: Pool::new(max, max == 1),
            voices: HashMap::new(),
        }
    }
}

struct Voice {
    src: AudioBufferSourceNode,
    gain: GainNode,
    filter: Option<BiquadFilterNode>,
    when: f64,
    level: f64,
    released: bool,
}

impl Voice {
    /// Silent `seconds` after `at`.
    fn release(&mut self, at: f64, seconds: f64) {
        if std::mem::replace(&mut self.released, true) {
            return;
        }
        // Before it starts: stopping the source there means it never sounds.
        if at < self.when {
            let _ = scheduled(&self.src).stop_with_when(at);
            return;
        }
        let level = if at >= self.when + ATTACK_S { self.level } else { self.level * (at - self.when) / ATTACK_S };
        let param = self.gain.gain();
        let _ = param.cancel_scheduled_values(at);
        let _ = param.set_value_at_time(level as f32, at);
        let _ = param.linear_ramp_to_value_at_time(0.0, at + seconds);
        let _ = scheduled(&self.src).stop_with_when(at + seconds + 0.01);
    }
}

fn base() -> String {
    let meta = dom::document().query_selector("meta[name=\"asset-base\"]").ok().flatten();
    meta.and_then(|m| m.get_attribute("content")).unwrap_or_default().trim_end_matches('/').to_owned()
}

enum Lost {
    /// The server is taken to be hung: no further zone is started.
    Hung,
    Network,
    Other,
}

/// One zone, with its retries.
async fn zone(audio: &Audio, url: &str) -> Result<AudioBuffer, Lost> {
    let mut bytes = None;
    for attempt in 0..=RETRY_DELAYS_MS.len() {
        match fetch(url).await {
            Ok(found) => {
                bytes = Some(found);
                break;
            }
            // Only a failing server or line is asked again.
            Err(Lost::Network) => {}
            Err(other) => return Err(other),
        }
        if let Some(&wait) = RETRY_DELAYS_MS.get(attempt) {
            dom::sleep(wait).await;
        }
    }
    let bytes = bytes.ok_or(Lost::Network)?;
    let decoding: Promise = audio.ctx.decode_audio_data(&bytes).map_err(|_| Lost::Other)?;
    let buffer = JsFuture::from(decoding).await.map_err(|_| Lost::Other)?;
    buffer.dyn_into().map_err(|_| Lost::Other)
}

async fn fetch(url: &str) -> Result<ArrayBuffer, Lost> {
    let abort = web_sys::AbortController::new().map_err(|_| Lost::Other)?;
    let init = web_sys::RequestInit::new();
    init.set_credentials(web_sys::RequestCredentials::Omit);
    init.set_signal(Some(&abort.signal()));
    let asked = dom::window().fetch_with_str_and_init(url, &init);
    let Some(answer) = dom::within(asked, ZONE_TIMEOUT_MS).await else {
        abort.abort();
        return Err(Lost::Hung);
    };
    let response: web_sys::Response = match answer {
        Ok(response) => response.unchecked_into(),
        // Another origin that will not have us fails the same way every time.
        Err(error) => {
            let cross =
                url.starts_with("http") && !url.starts_with(&dom::window().location().origin().unwrap_or_default());
            let cors = error.is_instance_of::<js_sys::TypeError>() && cross && dom::window().navigator().on_line();
            return Err(if cors { Lost::Other } else { Lost::Network });
        }
    };
    if !response.ok() {
        return Err(if response.status() < 500 { Lost::Other } else { Lost::Network });
    }
    let body = response.array_buffer().map_err(|_| Lost::Network)?;
    match dom::within(body, ZONE_TIMEOUT_MS).await {
        Some(Ok(bytes)) => Ok(bytes.unchecked_into()),
        Some(Err(_)) => Err(Lost::Network),
        None => {
            abort.abort();
            Err(Lost::Hung)
        }
    }
}

struct Loading {
    id: InstrumentId,
    next: Cell<usize>,
    workers: Cell<usize>,
    hung: Cell<bool>,
    network: Cell<bool>,
    got: RefCell<Vec<(Zone, AudioBuffer)>>,
}

impl Dev {
    fn instrument<T>(&self, id: InstrumentId, f: impl FnOnce(&mut Instrument) -> T) -> T {
        f(self.instruments.borrow_mut().entry(id).or_insert_with(|| Instrument::new(id)))
    }

    pub fn load_of(&self, id: InstrumentId) -> Load {
        self.instruments.borrow().get(&id).map_or(Load::Idle, |i| i.load)
    }

    /// Counts as a use: the least recently used of the decoded ones is the one given up.
    fn touch(&self, id: InstrumentId) {
        let mut recent = self.recent.borrow_mut();
        recent.retain(|r| *r != id);
        recent.push(id);
    }

    pub fn load(self: &Rc<Self>, id: InstrumentId, user: bool) {
        self.touch(id);
        let now = js_sys::Date::now();
        if !self.instrument(id, |i| i.load.request(now, user)) {
            return;
        }
        let Some(audio) = self.audio() else {
            self.instrument(id, |i| i.load.settled(false, false, now));
            return self.session_loaded(id);
        };
        let job = Rc::new(Loading {
            id,
            next: Cell::new(0),
            workers: Cell::new(CONCURRENCY),
            hung: Cell::new(false),
            network: Cell::new(false),
            got: RefCell::default(),
        });
        let base = base();
        for _ in 0..CONCURRENCY {
            let (dev, job, audio, base) = (self.clone(), job.clone(), audio.clone(), base.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let zones = zones_of(job.id);
                while !job.hung.get() && job.next.get() < zones.len() {
                    let next = zones[job.next.replace(job.next.get() + 1)];
                    let url = [&base, SAMPLE_DIR, "/", job.id.as_str(), "/", next.0].concat();
                    match zone(&audio, &url).await {
                        Ok(buffer) => job.got.borrow_mut().push((next, buffer)),
                        Err(lost) => {
                            job.hung.set(job.hung.get() || matches!(lost, Lost::Hung));
                            job.network.set(job.network.get() || !matches!(lost, Lost::Other));
                        }
                    }
                }
                job.workers.set(job.workers.get() - 1);
                if job.workers.get() == 0 {
                    dev.settle(&job);
                }
            });
        }
    }

    fn settle(&self, job: &Loading) {
        let id = job.id;
        let meta = id.meta();
        let (zones, buffers): (Vec<Zone>, Vec<AudioBuffer>) = job.got.take().into_iter().unzip();
        let covered = coverage(&zones, meta.range, meta.max_shift);
        self.instrument(id, |i| {
            i.load.settled(covered, job.network.get(), js_sys::Date::now());
            if covered {
                (i.zones, i.buffers) = (zones, buffers);
            }
        });
        self.evict();
        self.session_loaded(id);
    }

    /// Frees the least recently used decoded instruments beyond two, never the running session's.
    fn evict(&self) {
        let decoded: Vec<InstrumentId> =
            self.recent.borrow().iter().copied().filter(|&id| self.load_of(id) == Load::Ready).collect();
        let kept = self.session.borrow().as_ref().map(|s| s.id);
        let excess = decoded.len().saturating_sub(MAX_DECODED);
        for id in decoded.into_iter().filter(|id| Some(*id) != kept).take(excess) {
            self.instrument(id, |i| {
                if let Some(audio) = self.audio.borrow().as_ref() {
                    let now = audio.ctx.current_time();
                    i.voices.values_mut().for_each(|v| v.release(now, HANDOVER_S));
                }
                i.load.dispose();
                i.zones = Vec::new();
                i.buffers = Vec::new();
            });
        }
    }

    /// A note on the samples; none when they are not there or do not reach it.
    pub fn play_sample(
        &self,
        audio: &Audio,
        id: InstrumentId,
        midi: i32,
        velocity: f64,
        chord_of: usize,
        when: f64,
    ) -> Option<u32> {
        let meta = id.meta();
        if midi < meta.range.0 || midi > meta.range.1 {
            return None;
        }
        self.touch(id);
        let voice = self.next();
        let me = self.me.clone();
        let mut instruments = self.instruments.borrow_mut();
        let inst = instruments.get_mut(&id).filter(|i| i.load == Load::Ready)?;
        let (zone, rate) = nearest_zone(&inst.zones, midi, meta.max_shift)?;
        let buffer = &inst.buffers[inst.zones.iter().position(|z| z.0 == zone.0)?];
        let level = velocity_gain(velocity) * chord_gain(chord_of) * 10f64.powf(zone.3 / 20.0);

        let src = audio.ctx.create_buffer_source().ok()?;
        src.set_buffer(Some(buffer));
        src.playback_rate().set_value(rate as f32);
        let gain = audio.ctx.create_gain().ok()?;
        let _ = gain.gain().set_value_at_time(0.0, when);
        let _ = gain.gain().linear_ramp_to_value_at_time(level as f32, when + ATTACK_S);
        let filter = if meta.soft_lowpass { audio.ctx.create_biquad_filter().ok() } else { None };
        match &filter {
            Some(filter) => {
                filter.set_type(BiquadFilterType::Lowpass);
                filter.frequency().set_value(velocity_cutoff_hz(velocity) as f32);
                filter.q().set_value(0.5);
                src.connect_with_audio_node(filter).ok()?;
                filter.connect_with_audio_node(&gain).ok()?;
            }
            None => drop(src.connect_with_audio_node(&gain).ok()?),
        }
        gain.connect_with_audio_node(&audio.master).ok()?;
        let ended = Closure::once_into_js(move || {
            if let Some(dev) = me.upgrade() {
                dev.sample_ended(id, voice);
            }
        });
        scheduled(&src).set_onended(Some(ended.unchecked_ref()));

        // Make room first: what is stolen, or on a mono instrument was sounding, hands over quickly.
        for old in inst.pool.start(voice, when) {
            if let Some(old) = inst.voices.get_mut(&old) {
                old.release(when, HANDOVER_S);
            }
        }
        src.start_with_when_and_grain_offset(when, zone.4).ok()?;
        inst.voices.insert(voice, Voice { src, gain, filter, when, level, released: false });
        Some(voice)
    }

    fn sample_ended(&self, id: InstrumentId, voice: u32) {
        self.instrument(id, |i| {
            i.pool.ended(voice);
            if let Some(v) = i.voices.remove(&voice) {
                let _ = v.src.disconnect();
                let _ = v.gain.disconnect();
                if let Some(filter) = v.filter {
                    let _ = filter.disconnect();
                }
            }
        });
    }

    pub fn stop_sample(&self, id: InstrumentId, voice: u32) {
        let Some(audio) = self.audio.borrow().clone() else { return };
        let now = audio.ctx.current_time();
        self.instrument(id, |i| {
            i.pool.release(voice);
            if let Some(v) = i.voices.get_mut(&voice) {
                v.release(now, id.meta().release_ms / 1000.0);
            }
        });
    }
}
