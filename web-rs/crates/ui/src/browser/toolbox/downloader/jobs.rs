//! The converter's work for the downloader (`use-file-queue.ts`, as `SocialTool.tsx` uses it): items changed before
//! they are saved and the videos of pictures and music, one at a time, and saving what was asked for.

use std::rc::Rc;

use js_sys::Function;
use leptos::prelude::*;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, Element, File};

use super::fetch::Lost;
use super::paint::{act, disable, hide, say_in, text};
use super::{App, Held, PREFS_KEY, Picked, Work, copy_of, fetch, part};
use crate::browser::dom::{find, set_attr, set_style};
use crate::browser::storage;
use crate::browser::toolbox::kit::{self, Tool};
use crate::browser::toolbox::pictures::{self, extras, preview, run};
use crate::calc::tool::downloader as rules;
use crate::calc::tool::pictures::formats::{self, Kind};
use crate::calc::tool::pictures::settings::{self as conv, clock};
use crate::calc::tool::pictures::sizes::format_bytes;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    Ready,
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone)]
pub(super) struct Done {
    pub blob: Blob,
    pub url: String,
    pub name: String,
    over: bool,
    kept: bool,
}

#[derive(Clone)]
// Jobs are few and short lived: boxing the large one would save nothing that matters.
#[allow(clippy::large_enum_variant)]
pub(super) enum What {
    /// One item of a post, changed as `signature` says.
    Item { item: String, signature: String, file: File, job: Rc<rules::Job>, settings: Option<conv::Settings> },
    /// Pictures over part of a sound, with its row in the list.
    Song { pictures: Vec<File>, music: Rc<run::Music>, row: Element },
}

pub(super) struct Task {
    pub id: u32,
    pub what: What,
    pub status: Status,
    stage: &'static str,
    attempt: u32,
    progress: Option<f64>,
    started: f64,
    pub target: &'static str,
    pub max_bytes: Option<f64>,
    result: Option<Done>,
    error: String,
    detail: String,
    preview: bool,
    /// Whoever waits for it to end.
    waiting: Option<Function>,
}

impl Task {
    fn new(id: u32, what: What, target: &'static str, max_bytes: Option<f64>) -> Task {
        Task {
            id,
            what,
            status: Status::Waiting,
            stage: "",
            attempt: 0,
            progress: None,
            started: 0.0,
            target,
            max_bytes,
            result: None,
            error: String::new(),
            detail: String::new(),
            preview: true,
            waiting: None,
        }
    }

    fn reset(&mut self, status: Status) {
        if let Some(done) = self.result.take() {
            let _ = web_sys::Url::revoke_object_url(&done.url);
        }
        self.status = status;
        self.error.clear();
        self.detail.clear();
        self.progress = None;
    }

    fn settle(&mut self) {
        if let Some(waiting) = self.waiting.take() {
            let _ = waiting.call0(&JsValue::NULL);
        }
    }

    fn row(&self) -> Option<&Element> {
        match &self.what {
            What::Song { row, .. } => Some(row),
            What::Item { .. } => None,
        }
    }

    fn source(&self) -> Option<&File> {
        match &self.what {
            What::Item { file, .. } => Some(file),
            What::Song { pictures, .. } => pictures.first(),
        }
    }

    fn size(&self) -> f64 {
        match &self.what {
            What::Item { file, .. } => file.size(),
            What::Song { pictures, .. } => pictures.iter().map(|f| f.size()).sum(),
        }
    }
}

#[derive(Default)]
pub(super) struct Jobs {
    list: Vec<Task>,
    running: bool,
    /// The job in hand was told to stop.
    stop: bool,
    done: u32,
    failed: u32,
    pub load: Option<(f64, f64)>,
    next: u32,
}

impl Jobs {
    pub fn songs(&self) -> Vec<&Task> {
        self.list.iter().filter(|t| t.row().is_some()).collect()
    }

    fn of_item(&self, item: &str) -> Option<&Task> {
        self.list.iter().find(|t| matches!(&t.what, What::Item { item: held, .. } if held == item))
    }

    /// The finished file of a job named on the page, and whether it is a still picture.
    pub fn made_of(&self, id: &str) -> Option<(Done, bool)> {
        let id: u32 = id.parse().ok()?;
        let task = self.list.iter().find(|t| t.id == id)?;
        let still = formats::target(task.target).output == formats::Output::Image;
        Some((task.result.clone()?, still))
    }
}

/// The same item saved the same way, so a finished conversion is used again until something changes.
fn signature(one: &Picked) -> String {
    let o = &one.options;
    let settings = o.settings.as_ref().map(conv::write).unwrap_or_default();
    format!("{} {:?} {} {:?} {:?} {} {:?} {settings}", one.url, o.target, o.max_mb, o.start, o.end, o.fast, o.crop)
}

fn object_url(blob: &Blob) -> String {
    web_sys::Url::create_object_url_with_blob(blob).unwrap_or_default()
}

impl run::Host for App {
    fn tool(&self) -> &Tool {
        &self.tool
    }
    fn stopped(&self, id: u32) -> bool {
        let held = self.held.borrow();
        held.jobs.stop || !held.jobs.list.iter().any(|t| t.id == id)
    }
    fn loading(&self, loaded: f64, total: f64) {
        self.held.borrow_mut().jobs.load = (!(loaded >= total && total > 0.0)).then_some((loaded, total));
        self.paint();
    }
    fn progress(&self, id: u32, fraction: f64) {
        self.task(id, |t| t.progress = Some(fraction));
        let percent = (fraction * 100.0).round().to_string();
        document().set_title(&self.tool.fill("working-title", &[("percent", &percent)]));
        self.paint();
    }
    fn stage(&self, id: u32, stage: &'static str, attempt: u32) {
        self.task(id, |t| {
            t.stage = stage;
            t.attempt = attempt;
            t.progress = None;
        });
        self.paint();
    }
}

impl App {
    fn task(&self, id: u32, change: impl FnOnce(&mut Task)) {
        if let Some(task) = self.held.borrow_mut().jobs.list.iter_mut().find(|t| t.id == id) {
            change(task);
        }
    }

    pub(super) fn converting(&self) -> bool {
        self.held.borrow().jobs.list.iter().any(|t| matches!(t.status, Status::Running | Status::Waiting))
    }

    fn next_job(&self) -> u32 {
        let mut held = self.held.borrow_mut();
        held.jobs.next += 1;
        held.jobs.next
    }

    fn pump(&self) {
        if std::mem::replace(&mut self.held.borrow_mut().jobs.running, true) {
            return;
        }
        let app = self.clone();
        leptos::task::spawn_local(async move {
            let title = document().title();
            let awake = extras::keep_awake().await;
            loop {
                let next = {
                    let base = app.base();
                    let mut held = app.held.borrow_mut();
                    held.jobs.stop = false;
                    held.jobs.list.iter_mut().find(|t| t.status == Status::Waiting).map(|t| {
                        t.reset(Status::Running);
                        t.stage = "";
                        t.attempt = 0;
                        t.started = js_sys::Date::now();
                        (t.id, t.what.clone(), t.target, t.max_bytes, base)
                    })
                };
                let Some((id, what, target, max_bytes, base)) = next else { break };
                app.paint();
                app.work_on(id, what, target, max_bytes, base).await;
                app.held.borrow_mut().jobs.load = None;
                app.paint();
            }
            app.held.borrow_mut().jobs.running = false;
            document().set_title(&title);
            extras::release(awake);
            app.paint();
            app.finish_batch();
        });
    }

    async fn work_on(&self, id: u32, what: What, target: &'static str, max_bytes: Option<f64>, base: conv::Settings) {
        let host = Rc::new(self.clone());
        let (ran, spec) = match what {
            What::Item { file, job, settings, .. } => {
                let kind = formats::detect_kind(&file.name(), &file.type_()).unwrap_or(Kind::Video);
                let spec = run::Spec {
                    file,
                    kind,
                    target: job.target,
                    start: job.start,
                    end: job.end,
                    fast: job.fast,
                    crop: job.crop,
                    max_bytes: job.max_bytes,
                    never_larger: job.never_larger,
                    sources: Vec::new(),
                    settings: settings.unwrap_or(base),
                };
                (run::job(host, id, &spec).await, Some(spec))
            }
            What::Song { pictures, music, .. } => {
                (run::soundtrack(host, id, &pictures, &music, target, &base, max_bytes).await, None)
            }
        };
        match &ran {
            Err(failure) if failure.reason != "cancelled" => {
                if let Some(spec) = &spec {
                    extras::report(failure, spec);
                }
            }
            _ => {}
        }
        let mut held = self.held.borrow_mut();
        let jobs = &mut held.jobs;
        // It may have been removed while it ran.
        let Some(task) = jobs.list.iter_mut().find(|t| t.id == id) else { return };
        match ran {
            Ok(made) => {
                task.status = Status::Done;
                task.progress = Some(1.0);
                task.result = Some(Done {
                    url: object_url(&made.blob),
                    blob: made.blob,
                    name: made.name,
                    over: made.over,
                    kept: made.kept,
                });
                jobs.done += 1;
            }
            Err(failure) if failure.reason == "cancelled" => {
                task.status = Status::Cancelled;
                task.progress = None;
            }
            Err(failure) => {
                task.status = Status::Failed;
                task.progress = None;
                task.error = failure.reason;
                task.detail = failure.detail;
                jobs.failed += 1;
            }
        }
        task.settle();
    }

    fn finish_batch(&self) {
        let (done, failed) = {
            let mut held = self.held.borrow_mut();
            let batch = (held.jobs.done, held.jobs.failed);
            (held.jobs.done, held.jobs.failed) = (0, 0);
            batch
        };
        let prefs: serde_json::Value = storage::read_json(PREFS_KEY).unwrap_or_default();
        if done + failed == 0 || prefs["notify"].as_bool() != Some(true) || !document().hidden() {
            return;
        }
        let counts = [("done", done.to_string()), ("failed", failed.to_string())];
        let values: Vec<(&str, &str)> = counts.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let body = self.tool.fill(if failed > 0 { "notify-failed" } else { "notify-body" }, &values);
        extras::notify(&self.tool.say("notify-title"), &body);
    }

    /// Stops the download under way and every conversion.
    pub(super) fn halt(&self) {
        if let Some(stop) = self.held.borrow().stop.as_ref() {
            stop.stop();
        }
        self.cancel();
    }

    fn cancel(&self) {
        {
            let mut held = self.held.borrow_mut();
            held.jobs.stop = held.jobs.running;
            for task in &mut held.jobs.list {
                if task.status == Status::Waiting {
                    task.status = Status::Ready;
                    task.settle();
                }
            }
        }
        run::cancel();
        self.paint();
    }

    /// The finished file of `one` as it is asked for now, converting it if need be.
    async fn convert(&self, one: &Picked, file: File, job: rules::Job) -> Option<Done> {
        let signature = signature(one);
        if let Some(done) = self
            .held
            .borrow()
            .jobs
            .of_item(&one.id)
            .filter(|t| matches!(&t.what, What::Item { signature: held, .. } if *held == signature))
            .and_then(|t| t.result.clone())
        {
            return Some(done);
        }
        self.drop_tasks(|t| matches!(&t.what, What::Item { item, .. } if *item == one.id));
        let id = self.next_job();
        let target = job.target;
        let max = job.max_bytes;
        let what = What::Item {
            item: one.id.clone(),
            signature,
            file,
            job: Rc::new(job),
            settings: one.options.settings.clone(),
        };
        let mut task = Task::new(id, what, target, max);
        let ended = js_sys::Promise::new(&mut |done, _| task.waiting = Some(done));
        self.held.borrow_mut().jobs.list.push(task);
        self.paint();
        self.pump();
        let _ = JsFuture::from(ended).await;
        self.held.borrow().jobs.list.iter().find(|t| t.id == id).and_then(|t| t.result.clone())
    }

    fn drop_tasks(&self, which: impl Fn(&Task) -> bool) {
        let mut held = self.held.borrow_mut();
        held.jobs.list.retain_mut(|task| {
            if !which(task) {
                return true;
            }
            task.reset(Status::Cancelled);
            task.settle();
            if let Some(row) = task.row() {
                if let Some(host) = part(row, "preview") {
                    preview::remove(&host);
                }
                row.remove();
            }
            false
        });
    }

    /// Fetches the items one after another and, with `change`, makes each what it was asked to be. None when a file
    /// could not be fetched or the reader stopped it; an item that could not be converted says so and is left out.
    pub(super) async fn collect(&self, items: &[Picked], change: bool) -> Option<Vec<File>> {
        let stop = fetch::Token::default();
        {
            let mut held = self.held.borrow_mut();
            held.stop = Some(stop.clone());
            held.failed = "";
        }
        let total = items.len();
        let mut files = Vec::new();
        let mut lost = None;
        for (done, one) in items.iter().enumerate() {
            let at = |fraction: Option<f64>| {
                self.held.borrow_mut().work = Some(Work { key: one.entry.clone(), done, total, fraction });
                self.paint();
            };
            at(Some(0.0));
            let progress = |loaded: f64, size: f64| {
                if size > 0.0 {
                    at(Some(loaded / size));
                }
            };
            let file = match self.fetch_item(&one.url, &one.stem, false, &stop, &progress).await {
                Ok(file) => file,
                Err(why) => {
                    lost = Some(why);
                    break;
                }
            };
            let kind = if one.video { Kind::Video } else { Kind::Image };
            let job = if change { rules::job_for(kind, &file.name(), file.size(), &one.options) } else { None };
            let Some(job) = job else {
                files.push(file);
                continue;
            };
            at(None);
            let made = self.convert(one, file, job).await;
            if stop.stopped() {
                lost = Some(Lost::Stopped);
                break;
            }
            if let Some(made) = made {
                let parts = js_sys::Array::of1(&made.blob);
                let options = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&options, &"type".into(), &made.blob.type_().into());
                let file = kit::global("File")
                    .and_then(|ctor| kit::construct(&ctor, &[parts.into(), made.name.into(), options.into()]))
                    .and_then(|f| wasm_bindgen::JsCast::dyn_into::<File>(f).ok());
                files.extend(file);
            }
        }
        {
            let mut held = self.held.borrow_mut();
            held.work = None;
            held.failed = match lost {
                Some(Lost::Gone) => "expired",
                Some(Lost::Connection) => "fetch-failed",
                _ => "",
            };
        }
        self.paint();
        lost.is_none().then_some(files)
    }

    /// Saves the items: one file as it is, several as one ZIP or with `apart` a file each.
    pub(super) fn save(&self, items: Vec<Picked>, apart: bool) {
        if items.is_empty() || self.held.borrow().work.is_some() {
            return;
        }
        let app = self.clone();
        leptos::task::spawn_local(async move {
            let Some(files) = app.collect(&items, true).await else { return };
            if files.len() == 1 {
                return kit::save(&files[0], &files[0].name());
            }
            if apart {
                for file in &files {
                    kit::save(file, &file.name());
                    // Browsers drop downloads that start on top of one another.
                    let pause = js_sys::Promise::new(&mut |done, _| {
                        set_timeout(move || drop(done.call0(&JsValue::NULL)), std::time::Duration::from_millis(400));
                    });
                    let _ = JsFuture::from(pause).await;
                }
                return;
            }
            if files.is_empty() {
                return;
            }
            let (platform, id, author) = items[0].post.clone();
            let name = if items.iter().all(|i| i.post.1 == id) {
                let who = if author.is_empty() { platform.to_lowercase() } else { author };
                format!("{who}-{id}.zip")
            } else {
                "posts.zip".to_owned()
            };
            let mut entries = Vec::new();
            for file in &files {
                let Some(data) = kit::bytes(file).await else { return };
                entries.push(pictures::archive::entry(&file.name(), data));
            }
            // Media is compressed already, so the ZIP only stores it.
            let zip = crate::calc::tool::pictures::archive::zip(&entries, 0);
            if let Some(blob) = zip.and_then(|zip| kit::blob(&zip, "application/zip")) {
                kit::save(&blob, &name);
            }
        });
    }

    /// Queues a video of `pictures` over part of a sound.
    pub(super) fn add_song(&self, pictures: Vec<File>, music: run::Music, target: &'static str) {
        if pictures.is_empty() {
            return;
        }
        let Some(row) = copy_of(&self.tool, "row") else { return };
        let Some(list) = self.tool.get::<Element>("[data-p=songs]") else { return };
        let _ = list.append_child(&row);
        let id = self.next_job();
        set_attr(&row, "data-song", Some(&id.to_string()));
        let what = What::Song { pictures, music: Rc::new(music), row };
        self.held.borrow_mut().jobs.list.push(Task::new(id, what, target, None));
        self.paint();
        self.pump();
    }

    /// A field or button of the songs' list.
    pub(super) fn heard_song(&self, did: &kit::Did, name: &str, value: &str) -> bool {
        if did.act {
            let songs = |t: &Task| t.row().is_some();
            match name {
                "song-stop" => {
                    self.cancel();
                    return true;
                }
                "song-start" | "song-again" => {
                    for task in &mut self.held.borrow_mut().jobs.list {
                        let again = name == "song-again" && task.status == Status::Done;
                        let ready = matches!(task.status, Status::Ready | Status::Failed | Status::Cancelled);
                        if songs(task) && (ready || again) {
                            task.reset(Status::Waiting);
                        }
                    }
                    self.paint();
                    self.pump();
                    return true;
                }
                "song-clear-done" | "song-clear-all" => {
                    let all = name == "song-clear-all";
                    if all && self.held.borrow().jobs.songs().iter().any(|t| t.status == Status::Running) {
                        run::cancel();
                    }
                    self.drop_tasks(|t| songs(t) && (all || t.status == Status::Done));
                    self.paint();
                    return true;
                }
                "song-zip" => {
                    self.zip_songs();
                    return true;
                }
                _ => {}
            }
        }
        let row = did.on.closest("[data-song]").ok().flatten();
        let Some(id) = row.and_then(|r| r.get_attribute("data-song")).and_then(|i| i.parse::<u32>().ok()) else {
            return false;
        };
        match name {
            "target" => {
                let Some(target) = formats::find(value).map(|t| t.id) else { return true };
                self.task(id, |t| {
                    if t.status != Status::Running && t.target != target {
                        t.target = target;
                        t.reset(if t.status == Status::Waiting { Status::Waiting } else { Status::Ready });
                    }
                });
            }
            "size" => {
                let max = rules::max_bytes(value);
                self.task(id, |t| {
                    if t.status != Status::Running && t.max_bytes != max {
                        t.max_bytes = max;
                        t.reset(if t.status == Status::Waiting { Status::Waiting } else { Status::Ready });
                    }
                });
            }
            "remove" if did.act => {
                let running = self.held.borrow().jobs.list.iter().any(|t| t.id == id && t.status == Status::Running);
                if running {
                    run::cancel();
                }
                self.drop_tasks(|t| t.id == id);
            }
            "retry" => {
                self.task(id, |t| t.reset(Status::Waiting));
                self.paint();
                self.pump();
                return true;
            }
            "download" => {
                let done = self.held.borrow().jobs.list.iter().find(|t| t.id == id).and_then(|t| t.result.clone());
                if let Some(done) = done {
                    extras::save(&done.url, &done.name);
                }
            }
            "preview" => self.task(id, |t| t.preview = !t.preview),
            "copy-result" | "share" => {
                let done = self.held.borrow().jobs.made_of(&id.to_string());
                if let Some((done, still)) = done {
                    preview::give(&self.tool, name, done.blob, done.name, still);
                }
            }
            _ => {}
        }
        self.paint();
        true
    }

    fn zip_songs(&self) {
        let done: Vec<Done> = self.held.borrow().jobs.songs().iter().filter_map(|t| t.result.clone()).collect();
        leptos::task::spawn_local(async move {
            let mut entries = Vec::new();
            for result in &done {
                let Some(data) = kit::bytes(&result.blob).await else { return };
                entries.push(pictures::archive::entry(&result.name, data));
            }
            let zip = crate::calc::tool::pictures::archive::zip(&entries, 0);
            if let Some(blob) = zip.and_then(|zip| kit::blob(&zip, "application/zip")) {
                kit::save(&blob, "converted.zip");
            }
        });
    }

    fn words(&self, task: &Task) -> (String, String) {
        let t = &self.tool;
        let mut over = String::new();
        let words = match task.status {
            Status::Ready => t.say("status-ready"),
            Status::Waiting => t.say("status-waiting"),
            Status::Cancelled => t.say("status-cancelled"),
            Status::Running => {
                let mut words = self.stage_words(task);
                if let Some(p) = task.progress {
                    words = format!("{words} · {}%", (p * 100.0).round());
                    if p > 0.03 && p < 1.0 {
                        let elapsed = (js_sys::Date::now() - task.started) / 1000.0;
                        let left = t.fill("time-left", &[("time", &clock(elapsed * (1.0 - p) / p))]);
                        words = format!("{words} · {left}");
                    }
                }
                words
            }
            Status::Done => {
                let Some(done) = &task.result else { return (String::new(), over) };
                let size = format_bytes(done.blob.size());
                let change = ((1.0 - done.blob.size() / task.size().max(1.0)) * 100.0).round();
                if done.over
                    && let Some(max) = task.max_bytes
                {
                    over = t.fill("over-size", &[("size", &format_bytes(max))]);
                }
                if done.kept {
                    t.fill("status-kept", &[("size", &size)])
                } else if task.row().is_some() || change == 0.0 {
                    t.fill("status-done-size", &[("size", &size)])
                } else {
                    let n = change.abs().to_string();
                    let change = t.fill(if change > 0.0 { "smaller" } else { "larger" }, &[("n", &n)]);
                    t.fill("status-done-change", &[("size", &size), ("change", &change)])
                }
            }
            Status::Failed => {
                let words = t.say(&["err-", &task.error].concat());
                if words.is_empty() { t.say("err-unknown") } else { words }
            }
        };
        (words, over)
    }

    fn stage_words(&self, task: &Task) -> String {
        let stage = if task.stage.is_empty() { "working" } else { task.stage };
        self.tool.fill(&["stage-", stage].concat(), &[("n", &(task.attempt + 1).to_string())])
    }

    /// Status, bar, detail and preview of a job, within `row`.
    fn paint_task(&self, row: &Element, task: &Task, previewed: bool) {
        set_attr(row, "data-job", Some(&task.id.to_string()));
        let (words, over) = self.words(task);
        if let Some(status) = part(row, "status") {
            text(&status, &words);
            let state = match task.status {
                Status::Done => Some("done"),
                Status::Failed => Some("failed"),
                _ => None,
            };
            set_attr(&status, "data-state", state);
        }
        say_in(row, "over", &over);
        if let Some(bar) = part(row, "bar") {
            hide(&bar, task.status != Status::Running);
            set_attr(&bar, "aria-label", Some(&self.stage_words(task)));
            set_attr(&bar, "aria-valuenow", task.progress.map(|p| (p * 100.0).round().to_string()).as_deref());
            if let Some(fill) = bar.first_element_child() {
                let p = task.progress.map_or(0.0, |p| p.clamp(0.02, 1.0));
                set_style(&fill, "transform", Some(&format!("scaleX({p})")));
            }
        }
        if let Some(detail) = part(row, "detail") {
            let shown = task.status == Status::Failed && !task.detail.is_empty();
            hide(&detail, !shown);
            if shown {
                say_in(&detail, "log", &task.detail);
            }
        }
        let Some(host) = part(row, "preview") else { return };
        let wanted = task
            .result
            .as_ref()
            .filter(|_| previewed && formats::target(task.target).output != formats::Output::Frames);
        let held = host.first_element_child().and_then(|c| c.get_attribute("data-url"));
        if held.as_deref() == wanted.map(|d| d.url.as_str()) {
            return;
        }
        preview::remove(&host);
        if let (Some(done), Some(file)) = (wanted, task.source()) {
            let shown = preview::Shown {
                file,
                kind: formats::detect_kind(&file.name(), &file.type_()).unwrap_or(Kind::Video),
                alone: task.row().is_none(),
                target: task.target,
                blob: &done.blob,
                url: &done.url,
                name: &done.name,
            };
            if let Some(built) = preview::build(&self.tool, &shown) {
                let _ = host.append_child(&built);
            }
        }
    }

    /// Each item's conversion under its frame or its post, while it is still what the item asks for.
    pub(super) fn paint_jobs(&self) {
        let held = self.held.borrow();
        let Held { entries, jobs, open, .. } = &*held;
        for entry in entries {
            let Some(post) = &entry.post else { continue };
            let single = post.items.len() == 1;
            let tiles = crate::browser::dom::all::<Element>(&entry.row, ".dl-tile");
            for index in 0..post.items.len() {
                let host =
                    if single { part(&entry.row, "only-job") } else { tiles.get(index).and_then(|t| part(t, "job")) };
                let Some(host) = host else { continue };
                let task = entry.picked_of(index).and_then(|one| {
                    let wanted = signature(&one);
                    jobs.of_item(&one.id)
                        .filter(|t| matches!(&t.what, What::Item { signature, .. } if *signature == wanted))
                });
                let Some(task) = task else {
                    if host.first_element_child().is_some() {
                        if let Some(preview) = part(&host, "preview") {
                            preview::remove(&preview);
                        }
                        host.set_inner_html("");
                    }
                    continue;
                };
                if host.first_element_child().is_none()
                    && let Some(block) = copy_of(&self.tool, "job")
                {
                    let _ = host.append_child(&block);
                }
                let wide = single || (entry.each && open.key == entry.key && open.at == Some(super::At::Own(index)));
                if let Some(block) = host.first_element_child() {
                    self.paint_task(&block, task, wide);
                }
            }
        }
    }

    pub(super) fn paint_songs(&self) {
        let held = self.held.borrow();
        let songs = held.jobs.songs();
        let t = &self.tool;
        t.show("songs", !songs.is_empty());
        let open = songs.len() <= 3;
        for task in &songs {
            let What::Song { pictures, row, .. } = &task.what else { continue };
            let n = pictures.len().to_string();
            let name = t.fill("combined-name", &[("n", &n)]);
            say_in(row, "name", &name);
            say_in(row, "meta", &[t.say("kind-image"), format_bytes(task.size())].join(" · "));
            if let Some(mark) = find::<Element>(row, "[data-kind=image]") {
                hide(&mark, false);
            }
            let done = task.status == Status::Done && task.result.is_some();
            let running = task.status == Status::Running;
            if let Some(button) = act(row, "preview") {
                let shown = task.preview && open;
                hide(&button, !done);
                set_attr(&button, "aria-expanded", Some(if shown { "true" } else { "false" }));
                let label = button.get_attribute(if shown { "data-on" } else { "data-off" });
                set_attr(&button, "aria-label", label.as_deref());
                set_attr(&button, "title", label.as_deref());
                pictures::editors::pressed_words(&button, shown);
            }
            if let Some(button) = act(row, "download") {
                hide(&button, !done);
                if let Some(result) = &task.result {
                    set_attr(&button, "aria-label", Some(&t.fill("download-name", &[("name", &result.name)])));
                }
            }
            if let Some(button) = act(row, "retry") {
                hide(&button, !matches!(task.status, Status::Failed | Status::Cancelled));
            }
            if let Some(button) = act(row, "remove") {
                let label = t.fill("remove", &[("name", &name)]);
                set_attr(&button, "aria-label", Some(&label));
                set_attr(&button, "title", Some(&label));
            }
            for name in ["clip", "crop"] {
                if let Some(button) = act(row, name) {
                    hide(&button, true);
                }
            }
            if let Some(list) = find::<web_sys::HtmlSelectElement>(row, "[data-k=target]") {
                if list.length() == 0 {
                    let options: String = rules::SOUNDTRACK_TARGETS
                        .iter()
                        .map(|id| format!(r#"<option value="{id}">{}</option>"#, formats::target(id).label))
                        .collect();
                    list.set_inner_html(&options);
                }
                list.set_value(task.target);
                list.set_disabled(running);
            }
            if let Some(field) = find::<web_sys::HtmlInputElement>(row, "[data-k=size]") {
                let shown = task.max_bytes.map(|b| (b / 1e6).to_string()).unwrap_or_default();
                if rules::max_bytes(&field.value()) != task.max_bytes {
                    field.set_value(&shown);
                }
            }
            self.paint_task(row, task, task.preview && open);
        }
        let busy = songs.iter().any(|t| matches!(t.status, Status::Running | Status::Waiting));
        let startable = songs.iter().any(|t| matches!(t.status, Status::Ready | Status::Failed | Status::Cancelled));
        let done = songs.iter().filter(|t| t.status == Status::Done).count();
        for (name, shown) in [
            ("song-stop", busy),
            ("song-start", !busy && (startable || done == 0)),
            ("song-again", !busy && !startable && done > 0),
            ("song-zip", done > 1),
            ("song-clear-done", done > 0),
        ] {
            if let Some(button) = act(&t.root, name) {
                hide(&button, !shown);
                if name == "song-start" {
                    disable(&button, !startable);
                }
            }
        }
    }
}
