//! Pictures, sound and video cut, packed and turned into other kinds (`components/toolbox/convert`): the queue behind
//! the cropper, the clipper, the compressor and the converter. Files in, one job at a time (the converter runs one),
//! results out as object addresses. What is decided is `calc/tool/pictures/`; the pictures are cut by the browser's
//! canvas (`canvas`), timed media by ffmpeg.wasm (`run`), and data files are read and written here in Rust.

mod archive;
pub(super) mod canvas;
pub(super) mod editors;
mod example;
pub(super) mod extras;
mod paint;
pub(super) mod preview;
pub(super) mod run;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::Reflect;
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, Element, File, HtmlInputElement, HtmlSelectElement};

use super::kit::{self, Did, Tool, call, construct, get, global};
use crate::browser::dom::{all, find, set_attr};
use crate::browser::{listen, storage};
use crate::calc::tool::pictures::crop::Crop;
use crate::calc::tool::pictures::formats::{self, Kind};
use crate::calc::tool::pictures::hdr_detect::Check;
use crate::calc::tool::pictures::settings::{self, Settings};
use crate::calc::tool::pictures::sizes;
use editors::{Clip, CropEditor};

const PREFS_KEY: &str = "rmh-filetools-prefs";
const SETTINGS_KEY: &str = "rmh-filetools-settings";
const TARGETS_KEY: &str = "rmh-filetools-targets";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    Crop,
    Clip,
    Compress,
    Convert,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Ready,
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Prefs {
    auto_start: bool,
    auto_download: bool,
    sound: bool,
    notify: bool,
}

/// A finished file.
#[derive(Clone)]
struct Done {
    blob: Blob,
    url: String,
    name: String,
    over: bool,
    kept: bool,
}

struct Item {
    id: u32,
    file: File,
    name: String,
    kind: Kind,
    target: &'static str,
    start: Option<f64>,
    end: Option<f64>,
    fast: bool,
    crop: Option<Crop>,
    max_bytes: Option<f64>,
    hdr: Option<Check>,
    /// Pictures combined into one animation: this item's job is their combination.
    sources: Vec<File>,
    status: Status,
    stage: &'static str,
    attempt: u32,
    progress: Option<f64>,
    started: f64,
    result: Option<Done>,
    error: String,
    detail: String,
    row: Element,
    clip: Option<Rc<Clip>>,
    cropper: Option<Rc<CropEditor>>,
    preview: bool,
}

impl Item {
    /// The bytes that went in.
    fn size(&self) -> f64 {
        if self.sources.is_empty() { self.file.size() } else { self.sources.iter().map(|f| f.size()).sum() }
    }

    fn release(&mut self) {
        if let Some(done) = self.result.take() {
            let _ = web_sys::Url::revoke_object_url(&done.url);
        }
    }

    fn close_editors(&mut self) {
        if let Some(clip) = self.clip.take() {
            clip.close();
        }
        if let Some(cropper) = self.cropper.take() {
            cropper.close();
        }
    }
}

struct State {
    items: Vec<Item>,
    settings: Settings,
    prefs: Prefs,
    running: bool,
    /// The job in hand was told to stop.
    stop: bool,
    done: u32,
    failed: u32,
    next: u32,
    load: Option<(f64, f64)>,
    refused: Vec<String>,
    /// The compressor's limit for every file.
    limit: Option<f64>,
    notify_blocked: bool,
}

#[derive(Clone)]
struct App {
    tool: Tool,
    which: Which,
    state: Rc<RefCell<State>>,
    zipping: Rc<Cell<bool>>,
}

pub fn attach() {
    for (slug, which) in
        [("crop", Which::Crop), ("clip", Which::Clip), ("compress", Which::Compress), ("convert", Which::Convert)]
    {
        if let Some(tool) = kit::tool(slug) {
            App::start(tool, which);
        }
    }
}

fn read_prefs() -> Prefs {
    let raw: serde_json::Value = storage::read_json(PREFS_KEY).unwrap_or_default();
    let flag = |key: &str, or: bool| raw[key].as_bool().unwrap_or(or);
    Prefs {
        auto_start: flag("autoStart", false),
        auto_download: flag("autoDownload", false),
        sound: flag("sound", true),
        notify: flag("notify", false),
    }
}

/// The format last chosen for each kind of file.
fn remembered(kind: Kind) -> Option<String> {
    let all: serde_json::Value = storage::read_json(TARGETS_KEY)?;
    all[kind.name()].as_str().map(str::to_owned)
}

fn remember(kind: Kind, target: &str) {
    let mut all: serde_json::Map<String, serde_json::Value> = storage::read_json(TARGETS_KEY).unwrap_or_default();
    all.insert(kind.name().to_owned(), target.into());
    storage::write_json(TARGETS_KEY, &all);
}

fn object_url(blob: &Blob) -> String {
    web_sys::Url::create_object_url_with_blob(blob).unwrap_or_default()
}

/// A template's first element, copied into the page's own document.
fn copy_of(tool: &Tool, name: &str) -> Option<Element> {
    let template: Element = tool.get(&["template[data-tpl='", name, "']"].concat())?;
    let content = get(&template, "content");
    let first = get(&content, "firstElementChild").dyn_into::<Element>().ok()?;
    let copy = call(&document(), "importNode", &[first.into(), true.into()])?;
    copy.dyn_into().ok()
}

impl App {
    fn start(tool: Tool, which: Which) {
        let settings = settings::parse(&storage::read(SETTINGS_KEY).unwrap_or_default());
        let app = App {
            tool,
            which,
            zipping: Rc::default(),
            state: Rc::new(RefCell::new(State {
                items: Vec::new(),
                settings,
                prefs: read_prefs(),
                running: false,
                stop: false,
                done: 0,
                failed: 0,
                next: 1,
                load: None,
                refused: Vec::new(),
                limit: (which == Which::Compress).then_some(8e6),
                notify_blocked: false,
            })),
        };
        app.show_settings();
        app.show_prefs();
        let held = app.clone();
        app.tool.files("in", move |_, files| held.route(files));
        if which == Which::Compress {
            archive::attach(&app);
        }
        let held = app.clone();
        app.tool.hear(move |_, did| held.heard(did));
        // Leaving with work under way asks first.
        let held = app.clone();
        listen(&window(), "beforeunload", false, move |event| {
            if held.busy() {
                event.prevent_default();
            }
        });
        app.paint();
    }

    /// Where a file goes: the compressor's archive takes any, when it is the one on show.
    fn route(&self, files: Vec<File>) {
        if self.which == Which::Compress && self.tool.text("mode") == "archive" {
            archive::add(self, files);
        } else {
            self.add(files);
        }
    }

    fn busy(&self) -> bool {
        self.state.borrow().items.iter().any(|i| matches!(i.status, Status::Running | Status::Waiting))
    }

    fn single(&self) -> bool {
        matches!(self.which, Which::Crop | Which::Clip)
    }

    fn accepts(&self, kind: Kind) -> bool {
        match self.which {
            Which::Crop => matches!(kind, Kind::Image | Kind::Animation | Kind::Video),
            Which::Clip => matches!(kind, Kind::Video | Kind::Audio | Kind::Animation),
            Which::Compress => kind != Kind::Data,
            Which::Convert => true,
        }
    }

    fn first_target(&self, kind: Kind, name: &str) -> &'static str {
        match self.which {
            Which::Crop | Which::Clip => {
                sizes::same_format_target(kind, name).unwrap_or_else(|| formats::default_target(kind, name, None))
            }
            Which::Compress => sizes::compress_target(kind, name),
            Which::Convert => formats::default_target(kind, name, remembered(kind).as_deref()),
        }
    }

    fn new_item(&self, file: File, kind: Kind, target: &'static str, status: Status) -> Option<Item> {
        let row = copy_of(&self.tool, "row")?;
        let mut state = self.state.borrow_mut();
        let id = state.next;
        state.next += 1;
        set_attr(&row, "data-id", Some(&id.to_string()));
        Some(Item {
            id,
            name: file.name(),
            file,
            kind,
            target,
            start: None,
            end: None,
            fast: false,
            crop: None,
            max_bytes: state.limit,
            hdr: None,
            sources: Vec::new(),
            status,
            stage: "",
            attempt: 0,
            progress: None,
            started: 0.0,
            result: None,
            error: String::new(),
            detail: String::new(),
            row,
            clip: None,
            cropper: None,
            preview: true,
        })
    }

    fn add(&self, files: Vec<File>) {
        // The cropper and clipper are chosen on after a file is in, so nothing starts on its own there.
        let auto = self.state.borrow().prefs.auto_start && !self.single();
        let mut added = Vec::new();
        let mut refused = Vec::new();
        for file in files {
            let kind = formats::detect_kind(&file.name(), &file.type_()).filter(|k| self.accepts(*k));
            let Some(kind) = kind else {
                refused.push(file.name());
                continue;
            };
            let target = self.first_target(kind, &file.name());
            let status = if auto { Status::Waiting } else { Status::Ready };
            added.extend(self.new_item(file, kind, target, status));
            if self.single() {
                break;
            }
        }
        self.state.borrow_mut().refused = refused;
        if added.is_empty() {
            self.paint();
            return;
        }
        if self.single() {
            self.drop_items(|_| true);
        }
        let videos: Vec<(u32, File)> =
            added.iter().filter(|i| i.kind == Kind::Video).map(|i| (i.id, i.file.clone())).collect();
        for item in added {
            self.place(item);
        }
        for (id, file) in videos {
            let app = self.clone();
            leptos::task::spawn_local(async move {
                let hdr = run::detect_hdr(&file).await;
                app.with(id, |item| item.hdr = Some(hdr));
                app.paint();
            });
        }
        self.paint();
        if auto {
            self.pump();
        }
    }

    fn place(&self, mut item: Item) {
        if let Some(list) = self.tool.get::<Element>("[data-p=rows]") {
            let _ = list.append_child(&item.row);
        }
        // One file's editor is the stage itself.
        if let Some(stage) = self.tool.get::<Element>("[data-p=stage-editor]").filter(|_| self.single()) {
            set_attr(&stage, "data-id", Some(&item.id.to_string()));
            match self.which {
                Which::Clip => item.clip = Clip::open(self, &stage, &item.file, item.kind),
                _ => item.cropper = CropEditor::open(self, &stage, item.id, &item.file, item.kind),
            }
        }
        self.state.borrow_mut().items.push(item);
    }

    /// Takes out of the queue every item `which` names.
    fn drop_items(&self, which: impl Fn(&Item) -> bool) {
        let mut state = self.state.borrow_mut();
        state.items.retain_mut(|item| {
            if !which(item) {
                return true;
            }
            item.release();
            item.close_editors();
            if let Some(thumb) = find::<Element>(&item.row, "[data-p=thumb]").and_then(|t| t.get_attribute("src")) {
                let _ = web_sys::Url::revoke_object_url(&thumb);
            }
            if let Some(host) = find::<Element>(&item.row, "[data-p=preview]") {
                preview::remove(&host);
            }
            item.row.remove();
            false
        });
    }

    fn with<T>(&self, id: u32, change: impl FnOnce(&mut Item) -> T) -> Option<T> {
        self.state.borrow_mut().items.iter_mut().find(|i| i.id == id).map(change)
    }

    /// A changed setting makes a finished file ready to run again.
    fn update(&self, id: u32, change: impl FnOnce(&mut Item)) {
        self.with(id, |item| {
            if item.status == Status::Running {
                return;
            }
            let before = (item.target, item.start, item.end, item.fast, item.crop, item.max_bytes);
            change(item);
            if before == (item.target, item.start, item.end, item.fast, item.crop, item.max_bytes) {
                return;
            }
            item.release();
            if item.status != Status::Waiting {
                item.status = Status::Ready;
            }
            item.error.clear();
            item.detail.clear();
            item.progress = None;
        });
        self.paint();
    }

    fn save_settings(&self) {
        storage::write(SETTINGS_KEY, &settings::write(&self.state.borrow().settings));
    }

    fn pref(&self, change: impl FnOnce(&mut Prefs)) {
        let mut state = self.state.borrow_mut();
        change(&mut state.prefs);
        storage::write_json(PREFS_KEY, &state.prefs);
    }

    fn show_prefs(&self) {
        let prefs = self.state.borrow().prefs.clone();
        for (name, on) in [
            ("autoStart", prefs.auto_start),
            ("autoDownload", prefs.auto_download),
            ("sound", prefs.sound),
            ("notify", prefs.notify),
        ] {
            if let Some(switch) = self.tool.get::<Element>(&["[data-f='pref-", name, "']"].concat()) {
                self.tool.check(&switch, on);
            }
        }
    }

    /// Queues every file that is ready, failed or stopped; with `again`, the finished ones too.
    fn start_all(&self, only: Option<u32>, again: bool) {
        for item in &mut self.state.borrow_mut().items {
            if only.is_some_and(|id| id != item.id) {
                continue;
            }
            if matches!(item.status, Status::Ready | Status::Failed | Status::Cancelled)
                || (again && item.status == Status::Done)
            {
                item.release();
                item.status = Status::Waiting;
                item.error.clear();
                item.detail.clear();
                item.progress = None;
            }
        }
        self.paint();
        self.pump();
    }

    /// Stops the running file and everything waiting.
    fn cancel(&self) {
        {
            let mut state = self.state.borrow_mut();
            state.stop = state.running;
            for item in &mut state.items {
                if item.status == Status::Waiting {
                    item.status = Status::Ready;
                }
            }
        }
        run::cancel();
        self.paint();
    }

    fn pump(&self) {
        {
            let mut state = self.state.borrow_mut();
            if state.running {
                return;
            }
            state.running = true;
        }
        let app = self.clone();
        leptos::task::spawn_local(async move {
            let title = document().title();
            let awake = extras::keep_awake().await;
            loop {
                let next = {
                    let mut state = app.state.borrow_mut();
                    let settings = state.settings.clone();
                    state.stop = false;
                    state.items.iter_mut().find(|i| i.status == Status::Waiting).map(|item| {
                        item.status = Status::Running;
                        item.progress = None;
                        item.started = js_sys::Date::now();
                        item.stage = "";
                        item.attempt = 0;
                        item.close_editors_while_running();
                        (item.id, run::Spec::of(item, &settings, app.which == Which::Compress))
                    })
                };
                let Some((id, spec)) = next else { break };
                app.paint();
                let ran = run::job(Rc::new(app.clone()), id, &spec).await;
                app.state.borrow_mut().load = None;
                app.finish(id, &spec, ran);
                app.paint();
            }
            app.state.borrow_mut().running = false;
            document().set_title(&title);
            extras::release(awake);
            app.paint();
            app.finish_batch();
        });
    }

    fn finish(&self, id: u32, spec: &run::Spec, ran: Result<run::Made, run::Failed>) {
        match ran {
            Ok(made) => {
                let done = Done {
                    url: object_url(&made.blob),
                    blob: made.blob,
                    name: made.name,
                    over: made.over,
                    kept: made.kept,
                };
                // The file may have been removed while it ran.
                let held = self.with(id, |item| {
                    item.status = Status::Done;
                    item.progress = Some(1.0);
                    item.result = Some(done.clone());
                });
                if held.is_none() {
                    let _ = web_sys::Url::revoke_object_url(&done.url);
                    return;
                }
                let auto = {
                    let mut state = self.state.borrow_mut();
                    state.done += 1;
                    state.prefs.auto_download
                };
                if auto {
                    extras::save(&done.url, &done.name);
                }
            }
            Err(failure) if failure.reason == "cancelled" => {
                self.with(id, |item| {
                    item.status = Status::Cancelled;
                    item.progress = None;
                });
            }
            Err(failure) => {
                extras::report(&failure, spec);
                let held = self.with(id, |item| {
                    item.status = Status::Failed;
                    item.progress = None;
                    item.error = failure.reason.clone();
                    item.detail = failure.detail.clone();
                });
                if held.is_some() {
                    self.state.borrow_mut().failed += 1;
                }
            }
        }
    }

    fn finish_batch(&self) {
        let (done, failed, prefs) = {
            let mut state = self.state.borrow_mut();
            let batch = (state.done, state.failed, state.prefs.clone());
            (state.done, state.failed) = (0, 0);
            batch
        };
        if done + failed == 0 {
            return;
        }
        if prefs.sound {
            extras::chime(failed > 0);
        }
        if prefs.notify && document().hidden() {
            let body = if failed > 0 && !self.tool.say("notify-failed").is_empty() {
                self.tool.fill("notify-failed", &[("done", &done.to_string()), ("failed", &failed.to_string())])
            } else {
                self.tool.fill("notify-body", &[("done", &done.to_string())])
            };
            extras::notify(&self.tool.say("notify-title"), &body);
        }
    }

    /// The stage and attempt of the job in hand.
    fn stage(&self, id: u32, stage: &'static str, attempt: u32) {
        self.with(id, |item| {
            item.stage = stage;
            item.attempt = attempt;
            item.progress = None;
        });
        self.paint();
    }

    fn progress(&self, id: u32, fraction: f64) {
        self.with(id, |item| item.progress = Some(fraction));
        let percent = (fraction * 100.0).round().to_string();
        document().set_title(&self.tool.fill("working-title", &[("percent", &percent)]));
        self.paint();
    }

    fn loading(&self, loaded: f64, total: f64) {
        self.state.borrow_mut().load = (!(loaded >= total && total > 0.0)).then_some((loaded, total));
        self.paint();
    }

    fn stopped(&self, id: u32) -> bool {
        let state = self.state.borrow();
        state.stop || !state.items.iter().any(|i| i.id == id)
    }

    fn remove(&self, id: u32) {
        if self.with(id, |item| item.status == Status::Running) == Some(true) {
            run::cancel();
        }
        self.drop_items(|item| item.id == id);
        self.paint();
    }

    /// One item that plays the listed pictures in order.
    fn combine(&self) {
        let sources: Vec<File> = {
            let state = self.state.borrow();
            state
                .items
                .iter()
                .filter(|i| i.kind == Kind::Image && i.sources.is_empty())
                .map(|i| i.file.clone())
                .collect()
        };
        if sources.len() < 2 {
            return;
        }
        let target = formats::find(&self.tool.text("combine")).map_or("gif", |t| t.id);
        let Some(mut item) = self.new_item(sources[0].clone(), Kind::Image, target, Status::Waiting) else { return };
        item.max_bytes = None;
        item.sources = sources;
        self.place(item);
        self.paint();
        self.pump();
    }

    fn zip_all(&self) {
        if self.zipping.replace(true) {
            return;
        }
        let done: Vec<Done> = self.state.borrow().items.iter().filter_map(|i| i.result.clone()).collect();
        let app = self.clone();
        app.paint();
        leptos::task::spawn_local(async move {
            archive::download_all(done).await;
            app.zipping.set(false);
            app.paint();
        });
    }

    /// The size every file is to fit under, from the compressor's list and its own field.
    fn apply_limit(&self) {
        let choice = self.tool.text("limit");
        let custom = self.tool.text("custom");
        let parsed = sizes::parse_size(&custom);
        self.tool.show("custom", choice == "custom");
        let bad = choice == "custom" && !custom.trim().is_empty() && parsed.is_none();
        self.tool.show("size-bad", bad);
        self.tool.invalid("custom", bad);
        let limit = match choice.as_str() {
            "none" => None,
            "custom" => match parsed {
                Some(bytes) => Some(bytes),
                None => return,
            },
            mb => Some(mb.parse::<f64>().unwrap_or(8.0) * 1e6),
        };
        self.state.borrow_mut().limit = limit;
        let ids: Vec<u32> = self.state.borrow().items.iter().map(|i| i.id).collect();
        for id in ids {
            self.update(id, |item| item.max_bytes = limit);
        }
        self.paint();
    }

    fn set_notify(&self, on: bool) {
        self.state.borrow_mut().notify_blocked = false;
        if !on {
            self.pref(|p| p.notify = false);
            self.paint();
            return;
        }
        let app = self.clone();
        leptos::task::spawn_local(async move {
            let granted = extras::may_notify().await;
            app.pref(|p| p.notify = granted);
            app.state.borrow_mut().notify_blocked = !granted;
            app.show_prefs();
            app.paint();
        });
    }

    fn heard(&self, did: &Did) {
        let row: Option<u32> = did
            .on
            .closest("[data-id]")
            .ok()
            .flatten()
            .and_then(|r| r.get_attribute("data-id"))
            .and_then(|id| id.parse().ok());
        let name = did.name.as_str();
        if did.act {
            self.pressed(name, row, &did.on);
            return;
        }
        if let Some(setting) = name.strip_prefix("s-") {
            self.set_setting(setting);
            return;
        }
        if let Some(pref) = name.strip_prefix("pref-") {
            let on = self.tool.on(name);
            match pref {
                "autoStart" => self.pref(|p| p.auto_start = on),
                "autoDownload" => self.pref(|p| p.auto_download = on),
                "sound" => self.pref(|p| p.sound = on),
                _ => self.set_notify(on),
            }
            return;
        }
        match name {
            "limit" | "custom" => self.apply_limit(),
            "mode" => self.paint(),
            "ico" => self.set_icons(&did.on),
            "format" | "level" | "archive-name" => archive::changed(self, name),
            _ => {
                if let Some(id) = row {
                    self.row_field(id, name, &did.on);
                }
            }
        }
    }

    /// A field of a row or of its editors was written in.
    fn row_field(&self, id: u32, name: &str, on: &Element) {
        // `kit::value_of` reads the drawn lists; a row's are the browser's own.
        let value = on.dyn_ref::<HtmlSelectElement>().map_or_else(|| kit::value_of(on), HtmlSelectElement::value);
        match name {
            "target" => {
                let Some(target) = formats::find(&value).map(|t| t.id) else { return };
                let same = self.with(id, |i| {
                    if i.sources.is_empty() {
                        remember(i.kind, target);
                    }
                    sizes::same_format_target(i.kind, &i.name)
                });
                self.update(id, |item| {
                    item.target = target;
                    // Copying the streams only works into the file's own format.
                    if same != Some(Some(target)) {
                        item.fast = false;
                    }
                });
            }
            "size" => {
                let mb = kit::to_number(&value);
                let bytes = (!value.trim().is_empty() && mb > 0.0).then(|| (mb * 1e6).round());
                self.update(id, |item| item.max_bytes = bytes);
            }
            "fast" => {
                let fast = on.get_attribute("aria-checked").as_deref() == Some("true");
                self.update(id, |item| item.fast = fast);
            }
            "from" | "to" | "start" | "end" => {
                let held = self.with(id, |i| i.clip.clone().map(|c| (c, i.start, i.end))).flatten();
                if let Some((clip, start, end)) = held
                    && let Some((start, end)) = clip.typed(name, &value, start, end)
                {
                    self.update(id, |item| (item.start, item.end) = (start, end));
                }
                // What is no time yet is said under the fields.
                self.paint();
            }
            "aspect" | "width" | "height" | "x" | "y" => {
                let held = self.with(id, |i| i.cropper.clone().map(|c| (c, i.crop))).flatten();
                if let Some((cropper, crop)) = held
                    && let Some(crop) = cropper.typed(name, &value, crop)
                {
                    self.update(id, |item| item.crop = crop);
                }
                self.paint();
            }
            _ => {}
        }
    }

    fn pressed(&self, act: &str, row: Option<u32>, on: &Element) {
        match act {
            "start" => self.start_all(None, false),
            "again" => self.start_all(None, true),
            "stop" => self.cancel(),
            "zip-all" => self.zip_all(),
            "clear-done" => {
                self.drop_items(|i| i.status == Status::Done);
                self.paint();
            }
            "clear-all" => {
                if self.state.borrow().running {
                    self.cancel();
                }
                self.drop_items(|_| true);
                self.state.borrow_mut().refused.clear();
                self.paint();
            }
            "combine" => self.combine(),
            "example" => example::try_one(self),
            "hear" => extras::chime(false),
            "advanced" => {
                let open = on.get_attribute("aria-expanded").as_deref() != Some("true");
                set_attr(on, "aria-expanded", Some(if open { "true" } else { "false" }));
                if let Some(panel) = on.next_element_sibling() {
                    set_attr(&panel, "hidden", (!open).then_some(""));
                }
            }
            "pack" => archive::pack(self),
            "unpack" | "unpack-all" | "save-packed" => archive::pressed(self, act, on),
            _ => {
                if let Some(id) = row {
                    self.row_pressed(id, act);
                }
            }
        }
    }

    fn row_pressed(&self, id: u32, act: &str) {
        match act {
            "remove" => self.remove(id),
            "retry" => self.start_all(Some(id), false),
            "download" => {
                if let Some(done) = self.with(id, |i| i.result.clone()).flatten() {
                    extras::save(&done.url, &done.name);
                }
            }
            "preview" => {
                self.with(id, |i| i.preview = !i.preview);
                self.paint();
            }
            "copy-result" | "share" => {
                if let Some((done, still)) = self
                    .with(id, |i| {
                        i.result.clone().map(|d| (d, formats::target(i.target).output == formats::Output::Image))
                    })
                    .flatten()
                {
                    preview::give(&self.tool, act, done.blob, done.name, still);
                }
            }
            "clip" | "crop" => self.open_editor(id, act),
            "play" | "start-here" | "end-here" => {
                let held = self.with(id, |i| i.clip.clone().map(|c| (c, i.start, i.end))).flatten();
                if let Some((clip, start, end)) = held
                    && let Some((start, end)) = clip.pressed(act, start, end)
                {
                    self.update(id, |item| (item.start, item.end) = (start, end));
                }
            }
            "crop-reset" => {
                if let Some(cropper) = self.with(id, |i| i.cropper.clone()).flatten() {
                    cropper.reset();
                }
                self.update(id, |item| item.crop = None);
            }
            _ => {}
        }
    }

    fn open_editor(&self, id: u32, which: &str) {
        let held = self.with(id, |i| {
            (find::<Element>(&i.row, "[data-p=editor]"), i.file.clone(), i.kind, i.clip.is_some(), i.cropper.is_some())
        });
        let Some((Some(host), file, kind, clip_open, crop_open)) = held else { return };
        // Each editor has a place of its own, so both may be open.
        let place = |name: &str| {
            find::<Element>(&host, &["[data-ed=", name, "]"].concat()).or_else(|| {
                let place = document().create_element("div").ok()?;
                set_attr(&place, "data-ed", Some(name));
                host.append_child(&place).ok()?;
                Some(place)
            })
        };
        let Some(place) = place(which) else { return };
        if which == "clip" {
            let editor = if clip_open { None } else { Clip::open(self, &place, &file, kind) };
            self.with(id, |i| {
                if let Some(old) = std::mem::replace(&mut i.clip, editor) {
                    old.close();
                }
            });
        } else {
            let editor = if crop_open { None } else { CropEditor::open(self, &place, id, &file, kind) };
            self.with(id, |i| {
                if let Some(old) = std::mem::replace(&mut i.cropper, editor) {
                    old.close();
                }
            });
        }
        self.paint();
    }

    fn set_icons(&self, on: &Element) {
        let Some(box_) = on.dyn_ref::<HtmlInputElement>() else { return };
        let Ok(size) = box_.value().parse::<u32>() else { return };
        {
            let mut state = self.state.borrow_mut();
            let sizes = &mut state.settings.image.ico_sizes;
            let mut next = sizes.clone();
            next.retain(|s| *s != size);
            if box_.checked() {
                next.push(size);
                next.sort_unstable();
            }
            // At least one size stays.
            if next.is_empty() {
                box_.set_checked(true);
                return;
            }
            *sizes = next;
        }
        self.save_settings();
    }

    /// A setting's field, named `<group>-<field>` as the stored copy names them.
    fn set_setting(&self, name: &str) {
        if !apply_setting(&self.tool, name, &mut self.state.borrow_mut().settings) {
            return;
        }
        self.save_settings();
        self.paint();
    }

    /// Writes the stored settings into the fields the server drew with their defaults.
    fn show_settings(&self) {
        let s = self.state.borrow().settings.clone();
        show_settings(&self.tool, &s);
    }
}

/// [`App::show_settings`] for any tool that draws the settings.
pub(super) fn show_settings(tool: &Tool, settings: &Settings) {
    let s = settings.clone();
    let number = |n: f64| n.to_string();
    let flag = |b: bool| b.to_string();
    let fields: Vec<(&str, String)> = vec![
        ("video-quality", s.video.quality),
        ("video-resolution", number(s.video.resolution)),
        ("video-codec", s.video.codec),
        ("video-speed", s.video.speed),
        ("video-crf", s.video.crf.map(number).unwrap_or_default()),
        ("video-fps", number(s.video.fps)),
        ("video-audioBitrate", number(s.video.audio_bitrate)),
        ("video-removeAudio", flag(s.video.remove_audio)),
        ("video-removeHdr", flag(s.video.remove_hdr)),
        ("video-stripMetadata", flag(s.video.strip_metadata)),
        ("audio-quality", s.audio.quality),
        ("audio-bitrate", s.audio.bitrate.map_or_else(|| "auto".to_owned(), number)),
        ("audio-sampleRate", number(s.audio.sample_rate)),
        ("audio-channels", s.audio.channels),
        ("audio-bitDepth", number(s.audio.bit_depth)),
        ("audio-normalize", flag(s.audio.normalize)),
        ("audio-stripMetadata", flag(s.audio.strip_metadata)),
        ("animation-fps", number(s.animation.fps)),
        ("animation-width", number(s.animation.width)),
        ("animation-colors", number(s.animation.colors)),
        ("animation-dither", s.animation.dither),
        ("animation-quality", number(s.animation.quality)),
        ("animation-secondsPerImage", number(s.animation.seconds_per_image)),
        ("animation-loop", flag(s.animation.loops)),
        ("frames-fps", number(s.frames.fps)),
        ("frames-width", number(s.frames.width)),
        ("frames-maxFrames", number(s.frames.max_frames)),
        ("frames-at", if s.frames.at > 0.0 { settings::clock(s.frames.at) } else { String::new() }),
        ("image-quality", number(s.image.quality)),
        ("image-maxSide", number(s.image.max_side)),
        ("image-width", number(s.image.width)),
        ("image-height", number(s.image.height)),
        ("image-background", s.image.background),
        ("data-indent", s.data.indent.to_string()),
        ("data-csvDelimiter", s.data.csv_delimiter),
        ("data-csvHeader", flag(s.data.csv_header)),
        ("data-csvInfer", flag(s.data.csv_infer)),
        ("data-csvGuard", flag(s.data.csv_guard)),
    ];
    for (name, value) in fields {
        set_field(tool, &["s-", name].concat(), &value);
    }
    for size in all::<HtmlInputElement>(&tool.root, "[data-k=ico]") {
        let on = size.value().parse::<u32>().is_ok_and(|n| settings.image.ico_sizes.contains(&n));
        size.set_checked(on);
    }
}

impl Item {
    /// React takes the editors away while their file is being made.
    fn close_editors_while_running(&mut self) {
        if let Some(host) = find::<Element>(&self.row, "[data-p=editor]")
            && (self.clip.is_some() || self.cropper.is_some())
        {
            set_attr(&host, "hidden", Some(""));
        }
    }
}

/// Writes what the setting's field `s-<name>` now holds into `s`; false where it holds nothing that can be kept.
pub(super) fn apply_setting(tool: &Tool, name: &str, s: &mut Settings) -> bool {
        let full = ["s-", name].concat();
        let text = tool.text(&full);
        let on = text == "true";
        let n = kit::to_number(&text);
        let or = |n: f64, other: f64| if n.is_nan() || n == 0.0 { other } else { n };
            match name {
                "video-quality" => s.video.quality = text,
                "video-resolution" => s.video.resolution = n,
                "video-codec" => s.video.codec = text,
                "video-speed" => s.video.speed = text,
                "video-crf" => {
                    s.video.crf = (!text.trim().is_empty()).then(|| or(n.round(), 0.0).clamp(0.0, 51.0));
                }
                "video-fps" => s.video.fps = n,
                "video-audioBitrate" => s.video.audio_bitrate = n,
                "video-removeAudio" => s.video.remove_audio = on,
                "video-removeHdr" => s.video.remove_hdr = on,
                "video-stripMetadata" => s.video.strip_metadata = on,
                "audio-quality" => s.audio.quality = text,
                "audio-bitrate" => s.audio.bitrate = (text != "auto").then_some(n),
                "audio-sampleRate" => s.audio.sample_rate = n,
                "audio-channels" => s.audio.channels = text,
                "audio-bitDepth" => s.audio.bit_depth = if n == 24.0 { 24.0 } else { 16.0 },
                "audio-normalize" => s.audio.normalize = on,
                "audio-stripMetadata" => s.audio.strip_metadata = on,
                "animation-fps" => s.animation.fps = n,
                "animation-width" => s.animation.width = n,
                "animation-colors" => s.animation.colors = n,
                "animation-dither" => s.animation.dither = text,
                "animation-quality" => s.animation.quality = n,
                "animation-secondsPerImage" => s.animation.seconds_per_image = or(n, 0.5).clamp(0.05, 10.0),
                "animation-loop" => s.animation.loops = on,
                "frames-fps" => s.frames.fps = n,
                "frames-width" => s.frames.width = n,
                "frames-maxFrames" => s.frames.max_frames = or(n.round(), 500.0).clamp(1.0, 5000.0),
                "frames-at" => {
                    let at = settings::parse_time(&text);
                    tool.invalid(&full, at.is_some_and(f64::is_nan));
                    if at.is_some_and(f64::is_nan) {
                        return false;
                    }
                    s.frames.at = at.unwrap_or(0.0);
                }
                "image-quality" => s.image.quality = n,
                "image-maxSide" => s.image.max_side = n,
                "image-width" => s.image.width = or(n.round(), 0.0).max(0.0),
                "image-height" => s.image.height = or(n.round(), 0.0).max(0.0),
                "image-background" => s.image.background = text,
                "data-indent" => {
                    s.data.indent = if n == 4.0 {
                        4
                    } else if n == 0.0 {
                        0
                    } else {
                        2
                    }
                }
                "data-csvDelimiter" => s.data.csv_delimiter = text,
                "data-csvHeader" => s.data.csv_header = on,
                "data-csvInfer" => s.data.csv_infer = on,
                "data-csvGuard" => s.data.csv_guard = on,
                _ => return false,
            }
    true
}

/// Writes into a field, a switch or a list the server drew.
pub(super) fn set_field(tool: &Tool, name: &str, value: &str) {
    let Some(element) = tool.get::<Element>(&["[data-f='", name, "']"].concat()) else { return };
    if element.get_attribute("role").as_deref() == Some("switch") {
        tool.check(&element, value == "true");
    } else if let Some(options) = element.get_attribute("data-options") {
        let options: Vec<(String, String)> = serde_json::from_str(&options).unwrap_or_default();
        let Some((value, label)) = options.into_iter().find(|(v, _)| v == value) else { return };
        set_attr(&element, "data-value", Some(&value));
        if let Some(shown) = element.first_element_child() {
            shown.set_text_content(Some(&label));
        }
    } else {
        tool.put(name, value);
    }
}

/// What a promise gives, or None when it fails or is no promise.
async fn resolved(value: Option<JsValue>) -> Option<JsValue> {
    let promise: js_sys::Promise = value?.dyn_into().ok()?;
    JsFuture::from(promise).await.ok()
}

fn new_blob(parts: &[JsValue], mime: &str) -> Option<Blob> {
    let parts: js_sys::Array = parts.iter().collect();
    let options = js_sys::Object::new();
    let _ = Reflect::set(&options, &"type".into(), &mime.into());
    construct(&global("Blob")?, &[parts.into(), options.into()])?.dyn_into().ok()
}
