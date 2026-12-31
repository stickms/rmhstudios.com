//! [`AudioBackend`] over Web Audio (the graph, loading and page rules of audio/engine.ts).
//!
//! source → low-pass → gain → panner (spatialised) or source → gain, into the sound's group; effects go through the
//! duck gain; master → headroom → limiter → speakers. The panner's own distance model is neutral (linear, rolloff 0):
//! distance is Source's curve on the gain node.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use js_sys::Reflect;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AddEventListenerOptions, AudioBuffer, AudioBufferSourceNode, AudioContext, AudioContextState, AudioNode,
    AudioParam, AudioScheduledSourceNode, BiquadFilterNode, BiquadFilterType, DistanceModelType, Document, EventTarget,
    GainNode, PannerNode, PanningModelType, Response, VisibilityState,
};

use super::buffer_cache::{BufferCache, decoded_bytes};
use super::channels::{SoundGroup, VolumeGroup};
use super::engine::{DESKTOP_BUDGET, MOBILE_BUDGET};
use super::{AudioBackend, Listener, Load, Voice};

/// Smoothing of level changes, seconds.
const SMOOTH: f64 = 0.03;
/// Fixed mix headroom (−6 dB) before the output limiter.
const MIX_HEADROOM: f32 = 0.5;
/// Peaks above this are held down rather than clipping.
const LIMITER_THRESHOLD_DB: f32 = -6.0;

const GESTURES: [&str; 5] = ["pointerdown", "touchstart", "touchend", "mousedown", "keydown"];

/// Where a sound's bytes are, by its content hash.
pub type SoundUrl = Box<dyn Fn(&str) -> String>;

struct Cache {
    buffers: BufferCache<AudioBuffer>,
    failed: HashSet<String>,
}

struct Playing {
    file: String,
    source: AudioBufferSourceNode,
    gain: GainNode,
    filter: Option<BiquadFilterNode>,
    panner: Option<PannerNode>,
    _ended: Closure<dyn FnMut()>,
}

struct Graph {
    master: GainNode,
    duck: GainNode,
    sfx: GainNode,
    voice: GainNode,
    music: GainNode,
    ui: GainNode,
}

impl Graph {
    fn new(context: &AudioContext) -> Result<Graph, JsValue> {
        let master = context.create_gain()?;
        let headroom = context.create_gain()?;
        headroom.gain().set_value(MIX_HEADROOM);
        master.connect_with_audio_node(&headroom)?;
        match context.create_dynamics_compressor() {
            Ok(limiter) => {
                limiter.threshold().set_value(LIMITER_THRESHOLD_DB);
                limiter.knee().set_value(0.0);
                limiter.ratio().set_value(20.0);
                limiter.attack().set_value(0.003);
                limiter.release().set_value(0.25);
                headroom.connect_with_audio_node(&limiter)?;
                limiter.connect_with_audio_node(&context.destination())?;
            }
            Err(_) => {
                headroom.connect_with_audio_node(&context.destination())?;
            }
        }
        let duck = context.create_gain()?;
        duck.connect_with_audio_node(&master)?;
        let group = |into: &GainNode| -> Result<GainNode, JsValue> {
            let node = context.create_gain()?;
            node.connect_with_audio_node(into)?;
            Ok(node)
        };
        Ok(Graph {
            sfx: group(&duck)?,
            voice: group(&master)?,
            music: group(&master)?,
            ui: group(&master)?,
            master,
            duck,
        })
    }

    fn group(&self, group: SoundGroup) -> &GainNode {
        match group {
            SoundGroup::Sfx => &self.sfx,
            SoundGroup::Voice => &self.voice,
            SoundGroup::Music => &self.music,
            SoundGroup::Ui => &self.ui,
        }
    }
}

pub struct WebAudioBackend {
    context: AudioContext,
    graph: Graph,
    mobile: bool,
    /// `None`: the host hands the bytes in.
    url: Option<SoundUrl>,
    /// By the path asked for, the file the mixer named.
    awaited: HashMap<String, String>,
    wanted: Vec<String>,
    cache: Rc<RefCell<Cache>>,
    playing: HashMap<u32, Playing>,
    ended: Rc<RefCell<Vec<u32>>>,
    next_id: u32,
}

async fn decode(context: AudioContext, bytes: js_sys::ArrayBuffer) -> Result<AudioBuffer, JsValue> {
    JsFuture::from(context.decode_audio_data(&bytes)?).await?.dyn_into()
}

/// Puts what was loaded into the cache, when it is.
fn keep(
    cache: Rc<RefCell<Cache>>,
    file: String,
    loading: impl Future<Output = Result<AudioBuffer, JsValue>> + 'static,
) {
    spawn_local(async move {
        let loaded = loading.await;
        let mut cache = cache.borrow_mut();
        match loaded {
            Ok(buffer) => {
                let bytes = decoded_bytes(buffer.length() as usize, buffer.number_of_channels() as usize);
                cache.buffers.finish(&file, Some((buffer, bytes)));
            }
            Err(_) => {
                cache.buffers.finish(&file, None);
                cache.failed.insert(file);
            }
        }
    });
}

async fn fetch_and_decode(context: AudioContext, url: String) -> Result<AudioBuffer, JsValue> {
    let window = web_sys::window().ok_or(JsValue::NULL)?;
    let response: Response = JsFuture::from(window.fetch_with_str(&url)).await?.dyn_into()?;
    if !response.ok() {
        return Err(JsValue::from_f64(f64::from(response.status())));
    }
    let bytes: js_sys::ArrayBuffer = JsFuture::from(response.array_buffer()?).await?.dyn_into()?;
    decode(context, bytes).await
}

/// A context of the page's own and the backend over it, which fetches nothing. Keep the [`PageAudio`] as long as the
/// backend: with it the first press of a key or button lets the sound start.
pub fn open(mobile: bool) -> Result<(WebAudioBackend, Option<PageAudio>), JsValue> {
    let context = AudioContext::new()?;
    let listeners = attach(&context);
    Ok((WebAudioBackend::held(context, mobile)?, listeners))
}

impl WebAudioBackend {
    /// Over the page's context. `mobile` picks the cache budget and equal-power panning.
    pub fn new(context: AudioContext, mobile: bool, url: SoundUrl) -> Result<Self, JsValue> {
        let mut backend = Self::held(context, mobile)?;
        backend.url = Some(url);
        Ok(backend)
    }

    /// One that fetches nothing: see [`AudioBackend::wanted`].
    pub fn held(context: AudioContext, mobile: bool) -> Result<Self, JsValue> {
        let budget = if mobile { MOBILE_BUDGET } else { DESKTOP_BUDGET };
        Ok(WebAudioBackend {
            graph: Graph::new(&context)?,
            context,
            mobile,
            url: None,
            awaited: HashMap::new(),
            wanted: Vec::new(),
            cache: Rc::new(RefCell::new(Cache {
                buffers: BufferCache::new(budget.cache_bytes),
                failed: HashSet::new(),
            })),
            playing: HashMap::new(),
            ended: Rc::default(),
            next_id: 1,
        })
    }

    pub fn context(&self) -> &AudioContext {
        &self.context
    }

    fn start(&mut self, file: &str, voice: Voice) -> Result<u32, JsValue> {
        let buffer = self.cache.borrow_mut().buffers.peek(file).cloned().ok_or(JsValue::NULL)?;
        let source = self.context.create_buffer_source()?;
        source.set_buffer(Some(&buffer));
        source.playback_rate().set_value(voice.rate as f32);
        if voice.looped {
            source.set_loop(true);
            if let Some((start, end)) = voice.loop_region {
                source.set_loop_start(start);
                source.set_loop_end(end.unwrap_or_else(|| buffer.duration()));
            }
        }
        let gain = self.context.create_gain()?;
        gain.gain().set_value(voice.gain as f32);
        let out: &AudioNode = self.graph.group(voice.group);
        let (mut filter, mut panner) = (None, None);
        if let Some(at) = voice.position {
            let low = self.context.create_biquad_filter()?;
            low.set_type(BiquadFilterType::Lowpass);
            low.frequency().set_value(voice.lowpass as f32);
            let pan = self.context.create_panner()?;
            pan.set_panning_model(if self.mobile { PanningModelType::Equalpower } else { PanningModelType::Hrtf });
            pan.set_distance_model(DistanceModelType::Linear);
            pan.set_rolloff_factor(0.0);
            place(&pan, at.x, at.y, at.z);
            source.connect_with_audio_node(&low)?;
            low.connect_with_audio_node(&gain)?;
            gain.connect_with_audio_node(&pan)?;
            pan.connect_with_audio_node(out)?;
            (filter, panner) = (Some(low), Some(pan));
        } else {
            source.connect_with_audio_node(&gain)?;
            gain.connect_with_audio_node(out)?;
        }
        let id = self.next_id;
        self.next_id += 1;
        let ended = self.ended.clone();
        let on_end = Closure::<dyn FnMut()>::new(move || ended.borrow_mut().push(id));
        let scheduled: &AudioScheduledSourceNode = &source;
        scheduled.set_onended(Some(on_end.as_ref().unchecked_ref()));
        source.start_with_when(self.context.current_time() + voice.delay)?;
        self.cache.borrow_mut().buffers.retain(file);
        self.playing.insert(id, Playing { file: file.to_owned(), source, gain, filter, panner, _ended: on_end });
        Ok(id)
    }

    fn drop_voice(&mut self, id: u32, stop: bool) {
        let Some(p) = self.playing.remove(&id) else { return };
        let scheduled: &AudioScheduledSourceNode = &p.source;
        scheduled.set_onended(None);
        if stop {
            // Never started or already stopped: nothing to do.
            let _ = scheduled.stop_with_when(0.0);
        }
        let _ = p.source.disconnect();
        let _ = p.gain.disconnect();
        if let Some(filter) = p.filter {
            let _ = filter.disconnect();
        }
        if let Some(panner) = p.panner {
            let _ = panner.disconnect();
        }
        self.cache.borrow_mut().buffers.release(&p.file);
    }
}

fn place(panner: &PannerNode, x: f64, y: f64, z: f64) {
    if Reflect::has(panner, &"positionX".into()).unwrap_or(false) {
        panner.position_x().set_value(x as f32);
        panner.position_y().set_value(y as f32);
        panner.position_z().set_value(z as f32);
    } else {
        panner.set_position(x, y, z);
    }
}

impl AudioBackend for WebAudioBackend {
    fn now(&self) -> f64 {
        self.context.current_time()
    }

    fn request(&mut self, file: &str) -> Load {
        self.cache.borrow_mut().failed.remove(file);
        let start = {
            let mut cache = self.cache.borrow_mut();
            if let Some(buffer) = cache.buffers.peek(file) {
                return Load::Ready { seconds: buffer.duration() };
            }
            cache.buffers.begin(file)
        };
        if start {
            match &self.url {
                Some(url) => {
                    let loading = fetch_and_decode(self.context.clone(), url(file));
                    keep(self.cache.clone(), file.to_owned(), loading);
                }
                None => {
                    // As `soundUrl` names it.
                    let end = if file.ends_with(".mp3") { "" } else { ".mp3" };
                    let path = format!("snd/{file}{end}");
                    self.awaited.insert(path.clone(), file.to_owned());
                    self.wanted.push(path);
                }
            }
        }
        Load::Loading
    }

    fn poll(&mut self, file: &str) -> Load {
        let mut cache = self.cache.borrow_mut();
        if let Some(buffer) = cache.buffers.peek(file) {
            Load::Ready { seconds: buffer.duration() }
        } else if cache.buffers.is_pending(file) {
            Load::Loading
        } else {
            Load::Missing
        }
    }

    fn play(&mut self, file: &str, voice: Voice) -> Option<u32> {
        self.start(file, voice).ok()
    }

    fn update(&mut self, id: u32, voice: Voice) {
        let now = self.context.current_time();
        let Some(p) = self.playing.get(&id) else { return };
        let _ = p.gain.gain().set_target_at_time(voice.gain as f32, now, SMOOTH);
        if let Some(filter) = &p.filter {
            let _ = filter.frequency().set_target_at_time(voice.lowpass as f32, now, 0.08);
        }
        if let (Some(panner), Some(at)) = (&p.panner, voice.position) {
            place(panner, at.x, at.y, at.z);
        }
    }

    fn stop(&mut self, id: u32) {
        self.drop_voice(id, true);
    }

    fn ended(&mut self, into: &mut Vec<u32>) {
        let done: Vec<u32> = self.ended.borrow_mut().drain(..).collect();
        for id in done {
            self.drop_voice(id, false);
            into.push(id);
        }
    }

    fn set_listener(&mut self, l: Listener) {
        let listener = self.context.listener();
        let (p, f, u) = (l.position, l.forward, l.up);
        // Firefox has no AudioParams on the listener, and web-sys declares none.
        if Reflect::has(&listener, &"positionX".into()).unwrap_or(false) {
            let values = [
                ("positionX", p.x),
                ("positionY", p.y),
                ("positionZ", p.z),
                ("forwardX", f.x),
                ("forwardY", f.y),
                ("forwardZ", f.z),
                ("upX", u.x),
                ("upY", u.y),
                ("upZ", u.z),
            ];
            for (name, value) in values {
                if let Ok(param) = Reflect::get(&listener, &name.into()).and_then(|v| v.dyn_into::<AudioParam>()) {
                    param.set_value(value as f32);
                }
            }
        } else {
            listener.set_position(p.x, p.y, p.z);
            listener.set_orientation(f.x, f.y, f.z, u.x, u.y, u.z);
        }
    }

    fn set_volume(&mut self, group: VolumeGroup, volume: f64) {
        let node = match group {
            VolumeGroup::Master => &self.graph.master,
            VolumeGroup::Sfx => &self.graph.sfx,
            VolumeGroup::Voice => &self.graph.voice,
            VolumeGroup::Music => &self.graph.music,
            VolumeGroup::Ui => &self.graph.ui,
        };
        let _ = node.gain().set_target_at_time(volume as f32, self.context.current_time(), SMOOTH);
    }

    fn duck(&mut self, gain: f64) {
        let _ = self.graph.duck.gain().set_target_at_time(gain as f32, self.context.current_time(), 0.15);
    }

    fn wanted(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    fn give(&mut self, path: &str, bytes: Option<&[u8]>) -> bool {
        let Some(file) = self.awaited.remove(path) else { return false };
        match bytes {
            // Decoding takes the buffer for itself, so it gets a copy.
            Some(bytes) => {
                let bytes = js_sys::Uint8Array::from(bytes).buffer();
                keep(self.cache.clone(), file, decode(self.context.clone(), bytes));
            }
            None => {
                let mut cache = self.cache.borrow_mut();
                cache.buffers.finish(&file, None);
                cache.failed.insert(file);
            }
        }
        true
    }

    fn cache_use(&self) -> (usize, usize) {
        let cache = self.cache.borrow();
        (cache.buffers.bytes(), cache.buffers.len())
    }
}

impl Drop for WebAudioBackend {
    fn drop(&mut self) {
        let ids: Vec<u32> = self.playing.keys().copied().collect();
        for id in ids {
            self.drop_voice(id, true);
        }
        let _ = self.graph.master.disconnect();
    }
}

#[derive(Default)]
struct Unlock {
    unlocked: bool,
    hidden_suspend: bool,
}

impl Unlock {
    /// Inside a user gesture: resume (`suspended` or Safari's `interrupted`) and unlock iOS with a silent sound.
    fn gesture(&mut self, context: &AudioContext) {
        if context.state() != AudioContextState::Running && !self.hidden_suspend {
            let _ = context.resume();
        }
        if !self.unlocked {
            self.unlocked = true;
            let _ = silence(context);
        }
    }

    fn visibility(&mut self, context: &AudioContext, hidden: bool) {
        if hidden {
            if context.state() == AudioContextState::Running {
                self.hidden_suspend = true;
                let _ = context.suspend();
            }
        } else if self.hidden_suspend {
            self.hidden_suspend = false;
            let _ = context.resume();
        }
    }
}

fn silence(context: &AudioContext) -> Result<(), JsValue> {
    let source = context.create_buffer_source()?;
    source.set_buffer(Some(&context.create_buffer(1, 1, context.sample_rate())?));
    source.connect_with_audio_node(&context.destination())?;
    source.start()
}

/// The page's listeners: they go when this is dropped.
pub struct PageAudio {
    target: EventTarget,
    document: Option<Document>,
    gesture: Closure<dyn FnMut()>,
    visibility: Closure<dyn FnMut()>,
}

/// Resumes audio in the user's gesture handlers (autoplay policy) and suspends it while the tab is hidden.
pub fn attach(context: &AudioContext) -> Option<PageAudio> {
    let window = web_sys::window()?;
    let document = window.document();
    let state = Rc::new(RefCell::new(Unlock::default()));
    let (held, at) = (context.clone(), state.clone());
    let gesture = Closure::<dyn FnMut()>::new(move || at.borrow_mut().gesture(&held));
    let (held, page) = (context.clone(), document.clone());
    let visibility = Closure::<dyn FnMut()>::new(move || {
        let hidden = page.as_ref().is_some_and(|d| d.visibility_state() == VisibilityState::Hidden);
        state.borrow_mut().visibility(&held, hidden);
    });
    let target: EventTarget = window.into();
    let options = AddEventListenerOptions::new();
    options.set_capture(true);
    options.set_passive(true);
    for event in GESTURES {
        let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
            event,
            gesture.as_ref().unchecked_ref(),
            &options,
        );
    }
    if let Some(document) = &document {
        let _ = document.add_event_listener_with_callback("visibilitychange", visibility.as_ref().unchecked_ref());
    }
    Some(PageAudio { target, document, gesture, visibility })
}

impl Drop for PageAudio {
    fn drop(&mut self) {
        for event in GESTURES {
            let _ = self.target.remove_event_listener_with_callback_and_bool(
                event,
                self.gesture.as_ref().unchecked_ref(),
                true,
            );
        }
        if let Some(document) = &self.document {
            let _ = document
                .remove_event_listener_with_callback("visibilitychange", self.visibility.as_ref().unchecked_ref());
        }
    }
}
