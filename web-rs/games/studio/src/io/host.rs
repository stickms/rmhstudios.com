//! Carries out the app's commands: storage, files, the audio, the clipboard, the MIDI keyboard, the jam, and the
//! listeners the hooks had on the window (`useKeybinds`, the store's pointer listeners, the session's page events).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use js_sys::{Array, ArrayBuffer, Function, Promise, Reflect, Uint8Array};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AudioBuffer, AudioContext, Blob, BlobPropertyBag, DragEvent, Element, Event as Dom, File, FileList,
    HtmlAnchorElement, HtmlElement, HtmlInputElement, KeyboardEvent, RequestInit, Response, Window,
};

use super::{db, socket};
use crate::audio::{live, render};
use crate::engine::app::{Cmd, Event, Purpose, RenderJob, Sync};
use crate::engine::midi::{LiveNote, MidiInput, MidiStatus, parse_midi_messages};
use crate::engine::types::{ClipType, Project, SampleMeta};
use crate::engine::{export, keybinds, time};

/// The input listened to: its name, its port and the listener.
type Bound = (String, JsValue, Closure<dyn FnMut(JsValue)>);

#[derive(Default)]
struct Host {
    send: Option<Rc<dyn Fn(Event)>>,
    sync: Option<Sync>,
    listening: bool,
    /// Keys of the typing keyboard that are down, with the note each began.
    keys: Vec<(String, i32)>,
    /// Decoded samples.
    buffers: BTreeMap<String, AudioBuffer>,
    /// The mix kept for a challenge entry.
    mix: Option<(Vec<u8>, String)>,
    midi: Option<JsValue>,
    midi_bound: Option<Bound>,
    midi_change: Option<Closure<dyn FnMut()>>,
}

thread_local! {
    static HOST: RefCell<Host> = RefCell::default();
    /// The render that may still deliver, and its progress timer.
    static RENDER: Cell<(u32, i32)> = const { Cell::new((0, 0)) };
}

fn with<T>(f: impl FnOnce(&mut Host) -> T) -> T {
    HOST.with_borrow_mut(f)
}

fn say(event: Event) {
    let send = with(|h| h.send.clone());
    if let Some(send) = send {
        send(event);
    }
}

fn window() -> Option<Window> {
    web_sys::window()
}

fn get(of: &JsValue, name: &str) -> JsValue {
    Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

/// Calls a method by name: for the parts of the browser `web-sys` keeps behind a flag (MIDI, the clipboard's text).
fn call(of: &JsValue, name: &str, args: &[&JsValue]) -> Option<JsValue> {
    let method: Function = get(of, name).dyn_into().ok()?;
    let all = Array::new();
    for arg in args {
        all.push(arg);
    }
    method.apply(of, &all).ok()
}

async fn settled(value: Option<JsValue>) -> Option<JsValue> {
    JsFuture::from(value?.dyn_into::<Promise>().ok()?).await.ok()
}

/// A request to the site: `GET`, or `POST` of a form.
pub(crate) async fn ask(path: &str, form: Option<web_sys::FormData>) -> Option<(u16, String)> {
    let init = RequestInit::new();
    if let Some(form) = form {
        init.set_method("POST");
        init.set_body(&form);
    }
    let answer: Response = JsFuture::from(window()?.fetch_with_str_and_init(path, &init)).await.ok()?.unchecked_into();
    let text = JsFuture::from(answer.text().ok()?).await.ok()?.as_string()?;
    Some((answer.status(), text))
}

pub fn run(cmds: Vec<Cmd>, send: Rc<dyn Fn(Event)>) {
    let first = with(|h| {
        h.send = Some(send.clone());
        !std::mem::replace(&mut h.listening, true)
    });
    live::attach(send);
    if first {
        listen();
    }
    for cmd in cmds {
        carry(cmd);
    }
}

fn carry(cmd: Cmd) {
    match cmd {
        // The kit's own.
        Cmd::Keep(..) | Cmd::Http { .. } | Cmd::Later(..) => {}
        Cmd::Sync(sync) => apply(*sync),
        Cmd::SaveLocal { project, covered, after } => spawn_local(async move {
            let ok = db::save_project(&project).await.is_ok();
            say(Event::LocalSaved { ok, covered, after });
        }),
        Cmd::LoadLocal(id) => spawn_local(async move {
            let found = db::load_project(&id).await;
            say(Event::LocalLoaded(found.map(|p| p.map(Box::new)).map_err(drop)));
        }),
        Cmd::ListLocal => spawn_local(async move {
            say(Event::LocalList(db::list_projects().await.map_err(drop)));
        }),
        Cmd::DeleteLocal(id) => spawn_local(async move {
            let ok = db::delete("projects", &id).await.is_ok();
            say(Event::LocalDeleted(id, ok));
        }),
        // Without sample storage there is nothing reliable to report.
        Cmd::CheckSamples => spawn_local(async move {
            if let Ok(list) = db::list_samples().await {
                say(Event::SamplesChecked(list.into_iter().map(|s| s.id).collect()));
            }
        }),
        Cmd::ListSamples => spawn_local(list_samples()),
        Cmd::DeleteSample(id) => spawn_local(async move {
            with(|h| h.buffers.remove(&id));
            let _ = db::delete("samples", &id).await;
            list_samples().await;
        }),
        Cmd::ImportSamples(selector) => {
            let files = chosen(&selector);
            spawn_local(import(files));
        }
        Cmd::ReadMidiFile(selector) => {
            let Some(file) = chosen(&selector).into_iter().next() else { return };
            spawn_local(async move {
                let size = file.size();
                // More than the reader takes is not read at all.
                let bytes = if size <= crate::engine::midi::SMF_MAX_BYTES as f64 {
                    JsFuture::from(file.array_buffer()).await.ok().map(|b| Uint8Array::new(&b).to_vec())
                } else {
                    None
                };
                say(Event::MidiFile { name: file.name(), bytes: bytes.unwrap_or_default(), size });
            });
        }
        Cmd::Download { name, mime, bytes } => download(&name, mime, &bytes),
        Cmd::Render(job) => start_render(*job),
        Cmd::CancelRender => {
            stop_progress();
            RENDER.set((0, 0));
        }
        Cmd::CountIn { run, clicks, beat_ms } => live::count_in(run, clicks, beat_ms),
        Cmd::Roll { run, beat, bpm } => live::roll(run, beat, bpm),
        Cmd::EndTake { rolled } => live::end_take(rolled),
        Cmd::MidiEnable => spawn_local(enable_midi()),
        Cmd::MidiDisable => disable_midi(),
        Cmd::ClipboardWrite(text) => {
            // Failure is silent: this tab still has it.
            if let Some(window) = window() {
                let board = get(&window.navigator(), "clipboard");
                spawn_local(async move { drop(settled(call(&board, "writeText", &[&text.into()])).await) });
            }
        }
        Cmd::ClipboardRead => {
            let read = window().and_then(|w| call(&get(&w.navigator(), "clipboard"), "readText", &[]));
            spawn_local(async move {
                say(Event::Clipboard(settled(read).await.and_then(|text| text.as_string())));
            });
        }
        Cmd::CopyShareLink(token) => {
            let Some(window) = window() else { return };
            let url = format!("{}/studio?share={token}", window.location().origin().unwrap_or_default());
            let wrote = call(&get(&window.navigator(), "clipboard"), "writeText", &[&url.into()]);
            spawn_local(async move { say(Event::Copied(settled(wrote).await.is_some())) });
        }
        Cmd::DropShareParam => drop_share_param(),
        Cmd::UploadChallengeAudio(selector) => upload(selector.as_deref()),
        Cmd::JamOpen => {
            if let Some(send) = with(|h| h.send.clone()) {
                socket::open(send);
            }
        }
        Cmd::JamClose => socket::close(),
        Cmd::JamEmit { event, data, tag } => socket::emit(event, &data, tag),
    }
}

/// The store has changed: the transport, the MIDI input, and what the listeners go by.
fn apply(sync: Sync) {
    live::set(&live::Settings {
        playing: sync.is_playing,
        bpm: sync.bpm,
        beats_per_bar: sync.beats_per_bar,
        looping: sync.loop_enabled,
        loop_start: sync.loop_start,
        loop_end: sync.loop_end,
        metronome: sync.metronome,
    });
    let name = sync.midi_input.clone();
    with(|h| h.sync = Some(sync));
    bind_midi(name.as_deref());
}

// ── The page's listeners ────────────────────────────────────────────────────

fn on(target: &web_sys::EventTarget, name: &str, heard: impl FnMut(Dom) + 'static) {
    let heard = Closure::<dyn FnMut(Dom)>::new(heard);
    let _ = target.add_event_listener_with_callback(name, heard.as_ref().unchecked_ref());
    // It lives as long as the page.
    heard.forget();
}

/// Typing in a field is the field's.
fn in_field(event: &Dom) -> bool {
    let target = event.target().and_then(|t| t.dyn_into::<HtmlElement>().ok());
    target.is_some_and(|el| matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA") || el.is_content_editable())
}

fn dialog_open() -> bool {
    let open = "[aria-modal=\"true\"],[role=\"alertdialog\"],[role=\"dialog\"][data-state=\"open\"],dialog[open]";
    window().and_then(|w| w.document()).is_some_and(|d| d.query_selector(open).ok().flatten().is_some())
}

/// A note of the typing keyboard or the MIDI keyboard, at the transport's time less its lateness. The take's synth
/// sounds it.
fn note(on: bool, pitch: i32, velocity: f64, late: f64) {
    let recording = with(|h| h.sync.as_ref().is_some_and(|s| s.recording));
    if !recording {
        return;
    }
    if on {
        live::monitor_on(pitch, velocity);
    } else {
        live::monitor_off(pitch);
    }
    say(Event::Note { on, pitch, velocity, seconds: live::seconds() - late.max(0.0) });
}

fn key_down(event: &Dom) {
    if event.default_prevented() || in_field(event) || dialog_open() {
        return;
    }
    let key: &KeyboardEvent = event.unchecked_ref();
    let found = with(|h| {
        let s = h.sync.as_ref()?;
        let ctrl = key.ctrl_key() || key.meta_key();
        let string = keybinds::event_to_key_string(&key.key(), ctrl, key.alt_key(), key.shift_key());
        if let Some(action) = keybinds::find_action(&string, &s.keybinds, s.typing_keyboard) {
            return Some(Ok(action));
        }
        if !s.typing_keyboard || ctrl || key.alt_key() {
            return None;
        }
        let name = key.key().to_lowercase();
        let offset = keybinds::typing_offset(&name)?;
        if h.keys.iter().any(|(k, _)| *k == name) {
            return None;
        }
        let pitch = s.typing_octave * 12 + offset;
        let velocity = s.typing_velocity;
        h.keys.push((name, pitch));
        Some(Err((pitch, velocity)))
    });
    match found {
        Some(Ok(action)) => {
            event.prevent_default();
            live::context();
            say(Event::Action(action));
        }
        Some(Err((pitch, velocity))) => {
            event.prevent_default();
            if (0..=127).contains(&pitch) {
                note(true, pitch, velocity, 0.0);
            }
        }
        None => {}
    }
}

fn key_up(event: &Dom) {
    let name = event.unchecked_ref::<KeyboardEvent>().key().to_lowercase();
    let pitch = with(|h| h.keys.iter().position(|(k, _)| *k == name).map(|i| h.keys.remove(i).1));
    if let Some(pitch) = pitch.filter(|p| (0..=127).contains(p)) {
        note(false, pitch, 0.0, 0.0);
    }
}

fn listen() {
    let Some(window) = window() else { return };
    on(&window, "keydown", |event| key_down(&event));
    on(&window, "keyup", |event| key_up(&event));
    // The first press starts the audio; a held pointer is one history step.
    on(&window, "pointerdown", |_| time::pointer_down());
    on(&window, "click", |_| drop(live::context()));
    for name in ["pointerup", "pointercancel", "blur"] {
        on(&window, name, |_| time::pointer_up());
    }
    on(&window, "beforeunload", |event| {
        if with(|h| h.sync.as_ref().is_some_and(|s| s.unsaved.is_some())) {
            event.prevent_default();
            let _ = Reflect::set(&event, &"returnValue".into(), &"".into());
        }
    });
    // A last local write on the way out. It never uploads.
    on(&window, "pagehide", |_| {
        let unsaved = with(|h| h.sync.as_ref().and_then(|s| s.unsaved.clone()));
        let Some(u) = unsaved else { return };
        let now = time::now();
        let project = Project {
            id: u.id.clone().unwrap_or_else(time::new_id),
            name: u.name.clone(),
            bpm: u.doc.bpm,
            time_signature: *u.doc.time_signature,
            tracks: u.doc.tracks.to_vec(),
            clips: (*u.doc.clips).clone(),
            patterns: u.doc.patterns.to_vec(),
            master_volume: u.doc.master_volume,
            created_at: u.created_at.unwrap_or(now),
            updated_at: now,
        };
        spawn_local(async move { drop(db::save_project(&project).await) });
    });
    // Audio files dropped on an element with `data-sample-drop`.
    let droppable = |event: &Dom| {
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        target.is_some_and(|el| el.closest("[data-sample-drop]").ok().flatten().is_some())
    };
    on(&window, "dragover", move |event| {
        if droppable(&event) {
            event.prevent_default();
        }
    });
    on(&window, "drop", move |event| {
        if droppable(&event) {
            event.prevent_default();
            let files = event.unchecked_ref::<DragEvent>().data_transfer().and_then(|d| d.files());
            spawn_local(import(files_of(files)));
        }
    });
}

// ── Files and samples ───────────────────────────────────────────────────────

fn files_of(list: Option<FileList>) -> Vec<File> {
    list.map_or_else(Vec::new, |l| (0..l.length()).filter_map(|i| l.get(i)).collect())
}

/// The files chosen in an input, which is emptied so that the same can be chosen again.
fn chosen(selector: &str) -> Vec<File> {
    let input = window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(selector).ok().flatten())
        .and_then(|el| el.dyn_into::<HtmlInputElement>().ok());
    let Some(input) = input else { return Vec::new() };
    let files = files_of(input.files());
    input.set_value("");
    files
}

async fn list_samples() {
    say(Event::Samples(db::list_samples().await.unwrap_or_default()));
}

async fn decode(ctx: &AudioContext, data: &ArrayBuffer) -> Option<AudioBuffer> {
    // Decoding takes the buffer away, so it gets a copy.
    let promise = ctx.decode_audio_data(&data.slice(0)).ok()?;
    JsFuture::from(promise).await.ok().map(JsCast::unchecked_into)
}

async fn import(files: Vec<File>) {
    let Some(ctx) = live::context() else { return };
    for file in files.into_iter().filter(|f| f.type_().starts_with("audio/")) {
        let Ok(data) = JsFuture::from(file.array_buffer()).await else { continue };
        let data: ArrayBuffer = data.unchecked_into();
        let Some(audio) = decode(&ctx, &data).await else { continue };
        let name = file.name();
        let meta = SampleMeta {
            id: time::new_id(),
            name: name.rsplit_once('.').map_or(name.as_str(), |(stem, _)| stem).to_owned(),
            duration: audio.duration(),
            sample_rate: audio.sample_rate().into(),
            channels: audio.number_of_channels(),
            size: data.byte_length().into(),
            folder: "User".into(),
            tags: Vec::new(),
        };
        if db::save_sample(&meta, &data).await.is_ok() {
            with(|h| h.buffers.insert(meta.id, audio));
        }
    }
    list_samples().await;
}

fn blob(bytes: &[u8], mime: &str) -> Option<Blob> {
    let options = BlobPropertyBag::new();
    options.set_type(mime);
    let parts = Array::of1(&Uint8Array::from(bytes));
    Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()
}

fn download(name: &str, mime: &str, bytes: &[u8]) {
    let Some(document) = window().and_then(|w| w.document()) else { return };
    let Some(url) = blob(bytes, mime).and_then(|b| web_sys::Url::create_object_url_with_blob(&b).ok()) else {
        return;
    };
    let Ok(a) = document.create_element("a") else { return };
    let a: HtmlAnchorElement = a.unchecked_into();
    a.set_href(&url);
    a.set_download(name);
    a.set_rel("noopener");
    if let Some(body) = document.body() {
        let _ = body.append_child(&a);
        a.click();
        a.remove();
    }
    let revoke = Closure::once_into_js(move || drop(web_sys::Url::revoke_object_url(&url)));
    if let Some(window) = window() {
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 10_000);
    }
}

fn drop_share_param() {
    let Some(window) = window() else { return };
    let location = window.location();
    let search = location.search().unwrap_or_default();
    let kept: Vec<&str> = search
        .trim_start_matches('?')
        .split('&')
        .filter(|p| !p.is_empty() && *p != "share" && !p.starts_with("share="))
        .collect();
    let query = if kept.is_empty() { String::new() } else { format!("?{}", kept.join("&")) };
    let url = [location.pathname().unwrap_or_default(), query, location.hash().unwrap_or_default()].concat();
    if let Ok(history) = window.history() {
        let state = history.state().unwrap_or(JsValue::NULL);
        let _ = history.replace_state_with_url(&state, "", Some(&url));
    }
}

fn upload(selector: Option<&str>) {
    let form = web_sys::FormData::new().ok();
    let added = form.as_ref().and_then(|form| match selector {
        Some(selector) => {
            let file = chosen(selector).into_iter().next()?;
            form.append_with_blob_and_filename("audio", &file, &file.name()).ok()
        }
        None => with(|h| {
            let (bytes, name) = h.mix.as_ref()?;
            form.append_with_blob_and_filename("audio", &blob(bytes, "audio/wav")?, name).ok()
        }),
    });
    let (Some(form), Some(())) = (form, added) else {
        say(Event::ChallengeAudio(Err(String::new())));
        return;
    };
    spawn_local(async move {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct Answer {
            key: Option<String>,
            error: Option<String>,
        }
        let (status, text) = ask("/api/studio/challenges/audio", Some(form)).await.unwrap_or_default();
        let answer: Answer = kit::json::read(&text).unwrap_or_default();
        let result = match answer.key.filter(|_| (200..300).contains(&status)) {
            Some(key) => Ok(key),
            None => Err(answer.error.unwrap_or_default()),
        };
        say(Event::ChallengeAudio(result));
    });
}

// ── The export ──────────────────────────────────────────────────────────────

fn stop_progress() {
    let (_, timer) = RENDER.get();
    if timer != 0
        && let Some(window) = window()
    {
        window.clear_interval_with_handle(timer);
    }
}

fn start_render(job: RenderJob) {
    stop_progress();
    let turn = job.turn;
    let started = js_sys::Date::now();
    // Offline rendering is usually several times faster than real time; only this estimate uses the figure.
    let total_ms = (job.range.duration_seconds * 1000.0 / 8.0).max(500.0);
    let progress = Closure::<dyn FnMut()>::new(move || {
        let elapsed_ms = js_sys::Date::now() - started;
        // Held below 95% until the render really ends.
        let fraction = (elapsed_ms / total_ms).min(0.95);
        say(Event::MixProgress { turn, fraction, elapsed_ms, total_ms });
    });
    let timer = window()
        .and_then(|w| {
            w.set_interval_with_callback_and_timeout_and_arguments_0(progress.as_ref().unchecked_ref(), 250).ok()
        })
        .unwrap_or(0);
    progress.forget();
    RENDER.set((turn, timer));
    let ctx = live::context();
    spawn_local(async move {
        let mix = mix(&job, ctx).await;
        if RENDER.get().0 != turn {
            return;
        }
        stop_progress();
        let ok = mix.is_some();
        let bytes = mix.as_ref().map_or(0.0, |m| m.len() as f64);
        if let Some(mix) = mix {
            match job.purpose {
                Purpose::Download => download(&job.file_name, "audio/wav", &mix),
                Purpose::Challenge if bytes <= export::CHALLENGE_AUDIO_MAX_BYTES => {
                    with(|h| h.mix = Some((mix, job.file_name.clone())));
                }
                Purpose::Challenge => {}
            }
        }
        say(Event::MixDone { turn, ok, bytes });
    });
}

async fn mix(job: &RenderJob, ctx: Option<AudioContext>) -> Option<Vec<u8>> {
    let ctx = ctx?;
    // The samples the audible audio clips need. A missing one is left out.
    let ids: Vec<String> = export::audible_tracks(&job.tracks)
        .iter()
        .flat_map(|t| t.clip_ids.iter())
        .filter_map(|id| job.clips.get(id))
        .filter(|c| c.kind == ClipType::Audio)
        .filter_map(|c| c.buffer_id.clone())
        .collect();
    let mut buffers = BTreeMap::new();
    for id in ids {
        let mut found = with(|h| h.buffers.get(&id).cloned());
        if found.is_none()
            && let Ok(Some(data)) = db::load_sample(&id).await
        {
            found = decode(&ctx, &data).await;
        }
        if let Some(buffer) = found {
            with(|h| h.buffers.insert(id.clone(), buffer.clone()));
            buffers.insert(id, buffer);
        }
    }
    let rate = job.sample_rate.unwrap_or_else(|| ctx.sample_rate().into());
    render::render(job, rate, &buffers).await.ok()
}

// ── The MIDI keyboard ───────────────────────────────────────────────────────

fn midi_inputs() -> Vec<(MidiInput, JsValue)> {
    let Some(access) = with(|h| h.midi.clone()) else { return Vec::new() };
    let Some(values) = call(&get(&access, "inputs"), "values", &[]) else { return Vec::new() };
    let Ok(Some(all)) = js_sys::try_iter(&values) else { return Vec::new() };
    all.filter_map(Result::ok)
        .filter(|port| get(port, "state").as_string().as_deref() != Some("disconnected"))
        .map(|port| {
            let id = get(&port, "id").as_string().unwrap_or_default();
            let name = get(&port, "name").as_string().unwrap_or_else(|| id.clone());
            (MidiInput { id, name }, port)
        })
        .collect()
}

fn unbind_midi() {
    if let Some((_, port, closure)) = with(|h| h.midi_bound.take()) {
        let _ = Reflect::set(&port, &"onmidimessage".into(), &JsValue::NULL);
        closure.forget();
    }
}

/// Listens to the chosen input, by name.
fn bind_midi(name: Option<&str>) {
    let bound = with(|h| h.midi_bound.as_ref().map(|(n, port, _)| (n.clone(), port.clone())));
    let found = name.and_then(|name| midi_inputs().into_iter().find(|(i, _)| i.name == name));
    match (&bound, &found) {
        (Some((n, port)), Some((i, new))) if *n == i.name && port == new => return,
        (None, None) => return,
        _ => unbind_midi(),
    }
    let Some((input, port)) = found else { return };
    let mut running = 0;
    let heard = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
        let data = get(&event, "data");
        if data.is_undefined() || data.is_null() {
            return;
        }
        let stamp = get(&event, "timeStamp").as_f64().unwrap_or(0.0);
        let now = window().and_then(|w| w.performance()).map_or(0.0, |p| p.now());
        let late = if stamp > 0.0 { (now - stamp) / 1000.0 } else { 0.0 };
        for LiveNote { on, pitch, velocity, .. } in parse_midi_messages(&Uint8Array::new(&data).to_vec(), &mut running)
        {
            note(on, pitch.into(), velocity.into(), late);
        }
    });
    let _ = Reflect::set(&port, &"onmidimessage".into(), heard.as_ref());
    with(|h| h.midi_bound = Some((input.name, port, heard)));
}

fn tell_inputs() {
    say(Event::MidiInputs(midi_inputs().into_iter().map(|(i, _)| i).collect()));
    let name = with(|h| h.sync.as_ref().and_then(|s| s.midi_input.clone()));
    bind_midi(name.as_deref());
}

async fn enable_midi() {
    let navigator: Option<JsValue> = window().map(|w| w.navigator().into());
    let supported = navigator.as_ref().is_some_and(|n| get(n, "requestMIDIAccess").is_function());
    let Some(navigator) = navigator.filter(|_| supported) else {
        say(Event::MidiStatus(MidiStatus::Unsupported));
        return;
    };
    // System exclusive is not asked for.
    let Some(access) = settled(call(&navigator, "requestMIDIAccess", &[])).await else {
        say(Event::MidiStatus(MidiStatus::Denied));
        return;
    };
    let changed = Closure::<dyn FnMut()>::new(tell_inputs);
    let _ = Reflect::set(&access, &"onstatechange".into(), changed.as_ref());
    with(|h| {
        h.midi = Some(access);
        h.midi_change = Some(changed);
    });
    say(Event::MidiStatus(MidiStatus::Ready));
    tell_inputs();
}

fn disable_midi() {
    unbind_midi();
    if let Some(access) = with(|h| h.midi.take()) {
        let _ = Reflect::set(&access, &"onstatechange".into(), &JsValue::NULL);
    }
    with(|h| h.midi_change = None);
}
