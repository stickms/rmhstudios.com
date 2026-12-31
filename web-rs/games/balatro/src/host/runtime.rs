//! Boots Balatro on love.js (`engine/runtime.ts`, docs/balatro-wasm.md): the packs into Emscripten's filesystem, the
//! saves restored and kept, the drawing size, and the hooks multiplayer's mailbox runs on.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Array, Function, Object, Promise, Uint8Array};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{future_to_promise, spawn_local};

use super::cloud::{CloudSaves, Reader};
use super::fs::{Done, Fs};
use super::js::{self, call, get, object};
use super::packs::{self, Files, PackError};
use crate::engine::pack::{self, GAME_DIR, Phase, SAVE_DIR};
use crate::engine::render::{Governor, render_size};
use crate::engine::saves::{self, Choice, SaveFile};
use crate::engine::zip;

/// Why multiplayer starts at boot (`/rmh/mp/autoload`): an invite link, a match to rejoin, or a run continued in
/// single player from a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpAutoload {
    Invite,
    Rejoin,
    Sp,
}

impl MpAutoload {
    pub fn word(self) -> &'static str {
        match self {
            Self::Invite => "invite",
            Self::Rejoin => "rejoin",
            Self::Sp => "sp",
        }
    }
}

/// Writes a multiplayer pack's files into the game directory, then the ready marker.
pub fn mount_mp_files(fs: &Fs, files: &Files, version: &str) -> Done<usize> {
    let n = mount(fs, files)?;
    fs.mkdirp("/rmh/mp")?;
    fs.write_text("/rmh/mp/ready", version)?;
    Ok(n)
}

/// An optional pack's files and its marker. It never touches `/rmh/mp/ready`.
pub fn mount_optional_files(fs: &Fs, kind: &str, files: &Files, version: &str) -> Done<usize> {
    let n = mount(fs, files)?;
    fs.mkdirp("/rmh/mp/packs")?;
    fs.write_text(&pack::optional_pack_marker(kind), version)?;
    Ok(n)
}

fn mount(fs: &Fs, files: &Files) -> Done<usize> {
    let mut n = 0;
    for (name, data) in files {
        let Some(path) = pack::mp_pack_path(name) else { continue };
        fs.mkdirs_for(&path)?;
        fs.write(&path, data)?;
        n += 1;
    }
    Ok(n)
}

type Moved = Rc<dyn Fn(&str, &str)>;
type Deleted = Rc<dyn Fn(&str)>;

#[derive(Default)]
struct Hooks {
    next: Cell<u32>,
    moves: RefCell<Vec<(u32, Moved)>>,
    deletes: RefCell<Vec<(u32, Deleted)>>,
}

/// What multiplayer gets from the running engine.
pub struct MpHost {
    pub fs: Fs,
    /// False when the engine has no `FS.trackingDelegate`: the mailbox polls.
    pub tracking: bool,
    /// Why multiplayer started at boot, or None.
    pub autoload: Option<MpAutoload>,
    /// The multiplayer pack was mounted during boot.
    pub mounted: bool,
    hooks: Rc<Hooks>,
}

impl MpHost {
    /// Called synchronously inside every rename. Returns the unsubscribe.
    pub fn on_move(&self, f: impl Fn(&str, &str) + 'static) -> Box<dyn FnOnce()> {
        let id = self.hooks.next.replace(self.hooks.next.get() + 1);
        self.hooks.moves.borrow_mut().push((id, Rc::new(f)));
        let hooks = self.hooks.clone();
        Box::new(move || hooks.moves.borrow_mut().retain(|(at, _)| *at != id))
    }

    /// Called synchronously inside every unlink and rmdir. Returns the unsubscribe.
    pub fn on_delete(&self, f: impl Fn(&str) + 'static) -> Box<dyn FnOnce()> {
        let id = self.hooks.next.replace(self.hooks.next.get() + 1);
        self.hooks.deletes.borrow_mut().push((id, Rc::new(f)));
        let hooks = self.hooks.clone();
        Box::new(move || hooks.deletes.borrow_mut().retain(|(at, _)| *at != id))
    }
}

#[derive(Default)]
struct State {
    fs: RefCell<Option<Fs>>,
    flushing: RefCell<Option<Promise>>,
    flush_again: Cell<bool>,
    ratio: Cell<f64>,
    scale: Cell<f64>,
    stopped: Cell<bool>,
}

/// Flushes the save directory to IndexedDB. The first `syncfs` is called before this returns.
fn flush(state: &Rc<State>) -> Promise {
    let Some(fs) = state.fs.borrow().clone() else { return Promise::resolve(&JsValue::NULL) };
    if let Some(under_way) = state.flushing.borrow().clone() {
        state.flush_again.set(true);
        return under_way;
    }
    let mut resolve = None;
    let promise = Promise::new(&mut |done, _| resolve = Some(done));
    state.flushing.replace(Some(promise.clone()));
    if let Some(resolve) = resolve {
        sync(state.clone(), fs, resolve);
    }
    promise
}

fn sync(state: Rc<State>, fs: Fs, resolve: Function) {
    let (again, of, done) = (state.clone(), fs.clone(), resolve.clone());
    let then = Closure::once_into_js(move |error: JsValue| {
        if error.is_truthy() {
            js::warn(&["[balatro] save sync failed: ", &js::said(&error)].concat());
        }
        if again.flush_again.replace(false) {
            sync(again, of, done);
        } else {
            again.flushing.replace(None);
            let _ = done.call0(&JsValue::NULL);
        }
    });
    if fs.syncfs(false, then).is_err() {
        state.flushing.replace(None);
        let _ = resolve.call0(&JsValue::NULL);
    }
}

fn read_save_files(fs: &Fs) -> Done<Vec<SaveFile>> {
    let mut out = Vec::new();
    for (name, path) in fs.list_files(SAVE_DIR)? {
        if saves::is_save_path(&name) {
            out.push(SaveFile { data: fs.read(&path)?.to_vec(), mtime: fs.mtime(&path)?, path: name });
        }
    }
    Ok(out)
}

fn replace_save_files(fs: &Fs, files: &[SaveFile]) -> Done<()> {
    for (name, path) in fs.list_files(SAVE_DIR)? {
        if saves::is_save_path(&name) {
            fs.unlink(&path)?;
        }
    }
    for file in files {
        let path = [SAVE_DIR, "/", &file.path].concat();
        fs.mkdirs_for(&path)?;
        fs.write_bytes(&path, &file.data)?;
        fs.utime(&path, file.mtime, file.mtime)?;
    }
    Ok(())
}

// Every AudioContext the engine opens, so a left game goes silent.
thread_local! {
    static AUDIO: RefCell<Vec<JsValue>> = const { RefCell::new(Vec::new()) };
    static TRACKED: Cell<bool> = const { Cell::new(false) };
}

fn track_audio_contexts() {
    let native = get(&js::window(), "AudioContext");
    if !native.is_function() || TRACKED.replace(true) {
        return;
    }
    let construct = Closure::<dyn FnMut(JsValue, JsValue) -> JsValue>::new(|target: JsValue, args: JsValue| {
        match js_sys::Reflect::construct(target.unchecked_ref::<Function>(), &Array::from(&args)) {
            Ok(context) => {
                AUDIO.with_borrow_mut(|all| all.push(context.clone()));
                context
            }
            Err(_) => JsValue::UNDEFINED,
        }
    });
    let handler = object(&[("construct", construct.into_js_value())]);
    let proxy = js_sys::Proxy::new(&native, handler.unchecked_ref::<Object>());
    js::set(&js::window(), "AudioContext", &proxy);
}

fn audio(command: &str) {
    AUDIO.with_borrow(|all| {
        for context in all {
            // A closed one refuses, with a promise nobody waits for.
            if let Ok(promise) = call(context, command, &[])
                && let Ok(promise) = promise.dyn_into::<Promise>()
            {
                let _ = promise.catch(&Closure::once(|_: JsValue| {}));
            }
        }
    });
}

async fn engine_script() -> Result<(), JsValue> {
    if get(&js::window(), "Love").is_function() {
        return Ok(());
    }
    let document = js::path(&["document"]);
    let script = call(&document, "createElement", &[&"script".into()])?;
    js::set(&script, "src", &pack::engine_url("love.js").into());
    js::set(&script, "async", &true.into());
    let loaded = Promise::new(&mut |done, failed| {
        js::set(&script, "onload", &done);
        js::set(&script, "onerror", &failed);
    });
    call(&get(&document, "head"), "appendChild", &[&script])?;
    js::wait(loaded.into()).await.map(drop)
}

/// Starts fetching love.wasm (the large part) before the engine script asks.
pub fn prefetch_engine() {
    if js::element("link[data-balatro-engine]").is_some() {
        return;
    }
    let document = js::path(&["document"]);
    let Ok(link) = call(&document, "createElement", &[&"link".into()]) else { return };
    for (name, value) in [("rel", "preload"), ("as", "fetch"), ("crossOrigin", "anonymous")] {
        js::set(&link, name, &value.into());
    }
    js::set(&link, "href", &pack::engine_url("love.wasm").into());
    let _ = call(&link, "setAttribute", &[&"data-balatro-engine".into(), &"".into()]);
    let _ = call(&get(&document, "head"), "appendChild", &[&link]);
}

/// Begins a future at once; awaiting the result later takes its value.
struct Begun<T>(Promise, Rc<RefCell<Option<T>>>);

impl<T: 'static> Begun<T> {
    fn new(future: impl Future<Output = T> + 'static) -> Self {
        let slot = Rc::new(RefCell::new(None));
        let into = slot.clone();
        let done = future_to_promise(async move {
            let value = future.await;
            into.replace(Some(value));
            Ok(JsValue::NULL)
        });
        Self(done, slot)
    }

    async fn get(self) -> Option<T> {
        let _ = js::wait(self.0.into()).await;
        self.1.take()
    }
}

pub async fn fetch_pack(
    kind: &'static str,
    info: pack::PackInfo,
    progress: Rc<dyn Fn(f64)>,
) -> Result<Files, PackError> {
    let bytes = packs::load_pack(kind, &info, &*progress).await?;
    packs::unpack(&bytes, &|_| {}).await
}

/// The multiplayer pack's files, from IndexedDB or the network.
pub async fn fetch_mp_pack(progress: Rc<dyn Fn(f64)>) -> Result<Files, PackError> {
    let info = pack::packs().and_then(|p| p.mp).ok_or(PackError { status: 0 })?;
    let of = progress.clone();
    let bytes = packs::load_pack("mp", &info, &move |f| of(f * 0.9)).await?;
    packs::unpack(&bytes, &move |f| progress(0.9 + f * 0.1)).await
}

pub struct Options {
    pub canvas: JsValue,
    /// The element whose size the game follows.
    pub frame: JsValue,
    pub cloud: CloudSaves,
    pub phase: Rc<dyn Fn(Phase, f64)>,
    /// The audio pack failed to load (the game keeps running, silent).
    pub audio_error: Box<dyn FnOnce()>,
    /// Options → QUIT: called once the saves are flushed here and queued to the account.
    pub quit: Box<dyn FnOnce()>,
    /// Why multiplayer starts at boot: its pack is then fetched beside the core.
    pub mp: Option<MpAutoload>,
}

type Undo = Vec<Box<dyn FnOnce()>>;

#[derive(Clone)]
pub struct Session {
    state: Rc<State>,
    module: JsValue,
    cloud: CloudSaves,
    reader: Reader,
    undo: Rc<RefCell<Undo>>,
    pub mp: Rc<MpHost>,
}

impl Session {
    pub fn flush_saves(&self) -> Promise {
        flush(&self.state)
    }

    /// The save directory as a zip, as the desktop game lays its folder out.
    pub async fn export_saves(&self) -> Option<Vec<u8>> {
        js::wait(self.flush_saves().into()).await.ok()?;
        let files: Vec<_> = (self.reader)()?.into_iter().map(|f| (["Balatro/", &f.path].concat(), f.data)).collect();
        Some(zip::write_zip(&files))
    }

    /// Replaces the saves with a zip's `.jkr` files; a reload takes them up. An error is a file that is no zip.
    pub async fn import_saves(&self, all: &Uint8Array) -> Result<usize, JsValue> {
        let Some(fs) = self.state.fs.borrow().clone() else { return Ok(0) };
        let bytes = all.to_vec();
        let archive = zip::read_zip(&bytes).map_err(|_| JsValue::NULL)?;
        let now = js::now();
        let mut incoming = Vec::new();
        for entry in &archive.entries {
            if let Some(path) = saves::save_import_path(&entry.name) {
                let data = packs::extract(&bytes, all, entry).await?.to_vec();
                incoming.push(SaveFile { path, data, mtime: now });
            }
        }
        if incoming.is_empty() {
            return Ok(0);
        }
        replace_save_files(&fs, &incoming)?;
        js::wait(self.flush_saves().into()).await?;
        self.cloud.flush(&self.reader);
        Ok(incoming.len())
    }

    pub fn pause(&self) {
        let _ = call(&self.module, "pauseMainLoop", &[]);
        audio("suspend");
    }

    pub fn resume(&self) {
        if !self.state.stopped.get() {
            let _ = call(&self.module, "resumeMainLoop", &[]);
            audio("resume");
        }
    }

    /// Stops the frame loop and audio for good: the page is being left.
    pub fn stop(&self) {
        if self.state.stopped.replace(true) {
            return;
        }
        let _ = self.flush_saves();
        self.cloud.flush(&self.reader);
        for undo in self.undo.take() {
            undo();
        }
        let _ = call(&self.module, "pauseMainLoop", &[]);
        audio("close");
        AUDIO.with_borrow_mut(Vec::clear);
    }
}

fn write_size(state: &State, canvas: &JsValue, frame: &JsValue) {
    let Some(fs) = state.fs.borrow().clone() else { return };
    // The canvas's own box: the page insets it from the frame by the device's safe areas.
    let side = |name: &str| {
        let own = get(canvas, name).as_f64().filter(|&v| v != 0.0);
        own.or_else(|| get(frame, name).as_f64()).unwrap_or(0.0)
    };
    let dpr = get(&js::window(), "devicePixelRatio").as_f64().unwrap_or(1.0);
    let size = render_size(side("clientWidth"), side("clientHeight"), dpr, state.scale.get());
    state.ratio.set(size.ratio);
    let text = [size.w, size.h, size.ratio].map(kit::js::short).join(" ");
    let _ = fs.write_text("/rmh/size", &text);
}

/// The engine asks for a plain WebGL context. A laptop with two GPUs gives that one to the integrated chip unless the
/// page says otherwise, and the game is fill-bound.
fn prefer_fast_gpu(canvas: &JsValue) {
    let Ok(original) = get(canvas, "getContext").dyn_into::<Function>() else { return };
    let of = canvas.clone();
    let ask = Closure::<dyn FnMut(JsValue, JsValue) -> JsValue>::new(move |kind: JsValue, attrs: JsValue| {
        let gl = kind.as_string().is_some_and(|k| matches!(k.as_str(), "webgl" | "experimental-webgl" | "webgl2"));
        let attrs = if gl {
            let all = Object::new();
            if attrs.is_object() {
                Object::assign(&all, attrs.unchecked_ref());
            }
            js::set(&all, "powerPreference", &"high-performance".into());
            all.into()
        } else {
            attrs
        };
        original.call2(&of, &kind, &attrs).unwrap_or(JsValue::NULL)
    });
    js::set(canvas, "getContext", &ask.into_js_value());
}

/// What `preRun` found.
#[derive(Default)]
struct Ran {
    ok: bool,
    tracking: bool,
    autoload: Option<MpAutoload>,
    mounted: bool,
}

/// Prefixes `require "rmh_web"` onto main.lua. The platform layer itself ships inside the core pack.
fn patch_files(files: &mut Files) -> Result<(), PackError> {
    if !files.iter().any(|(name, _)| name == "rmh_web.lua") {
        return Err(PackError { status: 0 });
    }
    let (_, main) = files.iter_mut().find(|(name, _)| name == "main.lua").ok_or(PackError { status: 0 })?;
    *main = Uint8Array::from(pack::patch_main(&js::text_of(main)).as_bytes());
    Ok(())
}

pub async fn boot(options: Options) -> Result<Session, PackError> {
    let Options { canvas, frame, cloud, phase, audio_error, quit, mp } = options;
    track_audio_contexts();
    let info = pack::packs().ok_or(PackError { status: 0 })?;

    // Everything the boot waits on starts at once.
    phase(Phase::Download, 0.0);
    let engine = Begun::new(engine_script());
    let of = cloud.clone();
    let cloud_copy = Begun::new(async move { of.read().await });
    let of = phase.clone();
    let core = Begun::new({
        let info = info.core.clone();
        async move { packs::load_pack("core", &info, &|f| of(Phase::Download, f)).await }
    });
    // The audio follows in the background; nothing waits on it.
    let sounds = Begun::new(fetch_pack("audio", info.audio.clone(), Rc::new(|_| {})));
    let mp_files = mp.map(|_| Begun::new(fetch_mp_pack(Rc::new(|_| {}))));

    let lost = || PackError { status: 0 };
    let core = core.get().await.ok_or_else(lost)??;
    phase(Phase::Unpack, 0.0);
    let mut files = packs::unpack(&core, &|f| phase(Phase::Unpack, f)).await?;
    patch_files(&mut files)?;
    let cloud_files = cloud_copy.get().await.flatten();
    // A failed multiplayer preload is not a failed boot: it is tried again after it.
    let mp_files = match mp_files {
        Some(begun) => begun.get().await.and_then(Result::ok),
        None => None,
    };
    engine.get().await.ok_or_else(lost)??;

    phase(Phase::Start, 1.0);
    let state = Rc::new(State { ratio: Cell::new(1.0), scale: Cell::new(1.0), ..State::default() });
    let hooks = Rc::new(Hooks::default());
    let ran = Rc::new(RefCell::new(Ran::default()));
    prefer_fast_gpu(&canvas);

    let module: JsValue = Object::new().into();
    let ratio = state.clone();
    let printed = js::func1(|line| js::warn(&["[balatro] ", &line.as_string().unwrap_or_default()].concat()));
    let mp_version = info.mp.as_ref().map_or("dev", pack::PackInfo::version).to_owned();
    let pre_run = {
        let (state, hooks, ran, module) = (state.clone(), hooks.clone(), ran.clone(), module.clone());
        let (canvas, frame) = (canvas.clone(), frame.clone());
        move || -> Result<(), JsValue> {
            // IDBFS has filled the save directory by now; the game itself has not started.
            let fs = Some(get(&module, "FS")).filter(JsValue::is_object).map(Fs);
            let fs = fs.ok_or_else(|| JsValue::from_str("engine-missing-fs-export"))?;
            state.fs.replace(Some(fs.clone()));
            for (name, data) in files.drain(..) {
                let path = [GAME_DIR, "/", &name].concat();
                fs.mkdirs_for(&path)?;
                fs.write(&path, &data)?;
            }
            for dir in ["/rmh", "/rmh/net", "/rmh/mp"] {
                fs.mkdirp(dir)?;
            }
            write_size(&state, &canvas, &frame);
            let mut ran = ran.borrow_mut();
            // The mailbox runs on these; existing delegates keep working.
            if let Some(delegate) = fs.tracking_delegate() {
                ran.tracking = true;
                delegate_hooks(&delegate, &hooks);
            }
            if let Some(cloud) = &cloud_files
                && saves::choose_snapshot(&read_save_files(&fs)?, Some(cloud)) == Choice::Cloud
            {
                replace_save_files(&fs, cloud)?;
                let _ = flush(&state);
            }
            ran.autoload = mp.or_else(|| saves::has_mp_sidecar(SAVE_DIR, |p| fs.exists(p)).then_some(MpAutoload::Sp));
            if let Some(autoload) = ran.autoload {
                if let Some(files) = &mp_files {
                    mount_mp_files(&fs, files, &mp_version)?;
                    ran.mounted = true;
                }
                fs.write_text("/rmh/mp/autoload", autoload.word())?;
            }
            ran.ok = true;
            Ok(())
        }
    };
    for (name, value) in [
        ("arguments", Array::of1(&GAME_DIR.into()).into()),
        ("INITIAL_MEMORY", JsValue::from(256 * 1024 * 1024)),
        ("canvas", canvas.clone()),
        // Engine patches (scripts/balatro/vendor-lovejs.sh): the page owns fullscreen and the pixel ratio.
        ("rmhOwnsFullscreen", true.into()),
        ("rmhPixelRatio", Closure::<dyn FnMut() -> f64>::new(move || ratio.ratio.get()).into_js_value()),
        (
            "locateFile",
            Closure::<dyn FnMut(String) -> String>::new(|path: String| pack::engine_url(&path)).into_js_value(),
        ),
        ("print", js::func1(|_| {})),
        ("printErr", printed),
        ("setStatus", js::func1(|_| {})),
        ("preRun", Array::of1(&Closure::once_into_js(pre_run)).into()),
    ] {
        js::set(&module, name, &value);
    }

    js::wait(call(&js::window(), "Love", &[&module])?).await?;
    let ran = ran.take();
    let fs = state.fs.borrow().clone().filter(|_| ran.ok).ok_or_else(lost)?;

    let of = state.clone();
    spawn_local(async move {
        let files = sounds.get().await;
        if of.stopped.get() {
            return;
        }
        let write = |files: &Files| -> Done<()> {
            let Some(fs) = of.fs.borrow().clone() else { return Ok(()) };
            for (name, data) in files {
                let path = [GAME_DIR, "/", name].concat();
                fs.mkdirs_for(&path)?;
                fs.write(&path, data)?;
            }
            fs.write_text("/rmh/audio-ready", "1")
        };
        if !files.is_some_and(|files| files.is_ok_and(|files| write(&files).is_ok())) {
            audio_error();
        }
    });

    let reader: Reader = {
        let fs = fs.clone();
        Rc::new(move || read_save_files(&fs).ok())
    };
    let undo = keep(&state, &cloud, &reader, &canvas, &frame, fs.clone(), quit);
    let mp = Rc::new(MpHost { fs, tracking: ran.tracking, autoload: ran.autoload, mounted: ran.mounted, hooks });
    Ok(Session { state, module, cloud, reader, undo: Rc::new(RefCell::new(undo)), mp })
}

fn delegate_hooks(delegate: &JsValue, hooks: &Rc<Hooks>) {
    let prev_move = get(delegate, "onMovePath").dyn_into::<Function>().ok();
    let prev_delete = get(delegate, "onDeletePath").dyn_into::<Function>().ok();
    let of = hooks.clone();
    let moved = js::func2(move |from, to| {
        if let Some(prev) = &prev_move {
            let _ = prev.call2(&JsValue::NULL, &from, &to);
        }
        let listeners: Vec<Moved> = of.moves.borrow().iter().map(|(_, f)| f.clone()).collect();
        if !listeners.is_empty() {
            let (from, to) = (from.as_string().unwrap_or_default(), to.as_string().unwrap_or_default());
            for f in listeners {
                f(&from, &to);
            }
        }
    });
    let of = hooks.clone();
    let deleted = js::func1(move |path| {
        if let Some(prev) = &prev_delete {
            let _ = prev.call1(&JsValue::NULL, &path);
        }
        let listeners: Vec<Deleted> = of.deletes.borrow().iter().map(|(_, f)| f.clone()).collect();
        if !listeners.is_empty() {
            let path = path.as_string().unwrap_or_default();
            for f in listeners {
                f(&path);
            }
        }
    });
    js::set(delegate, "onMovePath", &moved);
    js::set(delegate, "onDeletePath", &deleted);
}

/// What runs while the game does: the size follows the frame, frames are timed, and writes are flushed and backed up.
/// Returns how to undo it all.
fn keep(
    state: &Rc<State>,
    cloud: &CloudSaves,
    reader: &Reader,
    canvas: &JsValue,
    frame: &JsValue,
    fs: Fs,
    quit: Box<dyn FnOnce()>,
) -> Undo {
    let mut undo = Undo::new();
    let governor = Rc::new(RefCell::new(Governor::default()));
    let resized = {
        let (state, governor) = (state.clone(), governor.clone());
        let (canvas, frame) = (canvas.clone(), frame.clone());
        js::func1(move |_| {
            governor.borrow_mut().hold();
            write_size(&state, &canvas, &frame);
        })
    };
    if let Ok(observer) = js::make("ResizeObserver", &[&resized]) {
        let _ = call(&observer, "observe", &[frame]);
        let _ = call(&observer, "observe", &[canvas]);
        undo.push(Box::new(move || drop(call(&observer, "disconnect", &[]))));
    }

    // Frame pacing: lower the pixel ratio when frames stay slow.
    let sample = Rc::new(RefCell::new(JsValue::UNDEFINED));
    let sampler = Rc::new(RefCell::new(JsValue::UNDEFINED));
    let tick = {
        let (state, sample, sampler) = (state.clone(), sample.clone(), sampler.clone());
        let (canvas, frame) = (canvas.clone(), frame.clone());
        let mut last = 0.0;
        js::func1(move |now| {
            if state.stopped.get() {
                return;
            }
            let next = js::animation_frame(&sample.borrow());
            sampler.replace(next);
            let now = now.as_f64().unwrap_or(0.0);
            if js::hidden() {
                last = 0.0;
                return;
            }
            if last != 0.0 {
                let lower = governor.borrow_mut().push(now - last);
                if let Some(scale) = lower {
                    state.scale.set(scale);
                    write_size(&state, &canvas, &frame);
                }
            }
            last = now;
        })
    };
    sample.replace(tick);
    let first = js::animation_frame(&sample.borrow());
    sampler.replace(first);
    undo.push(Box::new(move || drop(call(&js::window(), "cancelAnimationFrame", &[&sampler.borrow()]))));

    // The shim marks writes: flush them promptly, and anyway every 30 s.
    let poll = {
        let (state, cloud, reader) = (state.clone(), cloud.clone(), reader.clone());
        let mut quit = Some(quit);
        js::every(500.0, move || {
            // Options → QUIT: save everything now, then hand over to the page.
            if quit.is_some() && fs.exists("/rmh/quit") {
                let _ = fs.unlink("/rmh/quit");
                let (saved, cloud, reader, quit) = (flush(&state), cloud.clone(), reader.clone(), quit.take());
                spawn_local(async move {
                    let _ = js::wait(saved.into()).await;
                    cloud.flush(&reader);
                    if let Some(quit) = quit {
                        quit();
                    }
                });
                return;
            }
            if fs.exists("/rmh/dirty") {
                let _ = fs.unlink("/rmh/dirty");
                let _ = flush(&state);
                cloud.schedule(reader.clone());
            }
        })
    };
    let of = state.clone();
    let slow = js::every(30_000.0, move || drop(flush(&of)));
    undo.push(Box::new(move || {
        js::clear(&poll);
        js::clear(&slow);
    }));

    for (target, kind) in [(js::path(&["document"]), "visibilitychange"), (js::window(), "pagehide")] {
        let (state, cloud, reader) = (state.clone(), cloud.clone(), reader.clone());
        undo.push(Box::new(js::listen(&target, kind, move |_| {
            if js::hidden() {
                let _ = flush(&state);
                cloud.flush(&reader);
            }
        })));
    }
    undo
}
