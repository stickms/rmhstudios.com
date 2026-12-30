//! The metadata editor at work: the files that were read and the document of edits are apart, so an edit only ever
//! makes a new document and undo needs nothing but the last one. `draw` writes the page from them, `morph` takes it in,
//! and reading and writing the files is the `metadata` widget's (`engine`).

mod dialogs;
mod draw;
mod engine;
mod menus;
mod morph;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use js_sys::Array;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Blob, ClipboardEvent, DragEvent, Element, Event, File, HtmlElement, HtmlInputElement, HtmlSelectElement,
    KeyboardEvent, MouseEvent, PointerEvent,
};

use super::kit::{self, Tool, call, get};
use crate::browser::dom::{find, set_attr};
use crate::browser::listen;
use crate::calc::tool::metadata::batch::Numbering;
use crate::calc::tool::metadata::fields::{Family, layout};
use crate::calc::tool::metadata::save::{self, Edited, Settings};
use crate::calc::tool::metadata::session::{self as s, Doc, Files, History, Id, Loaded};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use engine::{Made, Opened, Picked, Read, ask, settled};

const STORED: &str = "rmh-filetools-metadata";

#[derive(Clone)]
struct Problem {
    name: String,
    /// The end of the key that says why.
    reason: String,
}

struct Report {
    saved: usize,
    original: bool,
    failed: Vec<Problem>,
}

#[derive(Default)]
struct Model {
    files: Files,
    history: History,
    settings: Settings,
    reading: usize,
    problems: Vec<Problem>,
    refused: Vec<String>,
    /// A `cover.jpg` found beside the tracks of a folder, by folder.
    offers: Vec<(String, Id, String)>,
    /// The draft each file was last saved with, so a file is only "saved" until it changes again.
    saved_as: HashMap<Id, Rc<s::Draft>>,
    saving: Option<(usize, usize)>,
    report: Option<Report>,
    /// Ticked rows, and the row the last tick was on.
    picked: HashSet<Id>,
    anchor: Option<Id>,
    open: HashSet<Id>,
    more_groups: HashSet<Id>,
    more_files: HashSet<Id>,
    /// Everything in each opened archive.
    archives: HashMap<Id, (String, Vec<String>)>,
    /// Addresses of pictures, by number, and of files shown as pictures.
    pictures: HashMap<u32, String>,
    previews: HashMap<Id, String>,
    broken: HashSet<String>,
    split: u32,
    /// The row being dragged.
    held: Option<Id>,
}

impl Model {
    fn doc(&self) -> &Doc {
        &self.history.doc
    }

    fn changed(&self) -> HashSet<Id> {
        let drafts = &self.doc().drafts;
        drafts
            .iter()
            .filter(|(id, d)| self.files.get(id).is_some_and(|f| s::is_changed(f, d)))
            .map(|(id, _)| *id)
            .collect()
    }

    fn unsaved(&self) -> bool {
        self.changed().iter().any(|id| self.saved_as.get(id) != self.doc().drafts.get(id))
    }

    /// The ticked files of a group.
    fn selected(&self, group: Id) -> Vec<Id> {
        let files = self.doc().group(group).map(|g| g.files.clone()).unwrap_or_default();
        files.into_iter().filter(|id| self.picked.contains(id)).collect()
    }

    /// What a group's tools and shared fields act on.
    fn targets(&self, group: Id) -> Vec<Id> {
        let selected = self.selected(group);
        if !selected.is_empty() {
            return selected;
        }
        self.doc().group(group).map(|g| g.files.clone()).unwrap_or_default()
    }
}

struct App {
    tool: Tool,
    lib: RefCell<Option<JsValue>>,
    m: RefCell<Model>,
    /// The browser gives handles to files, and can write over them.
    handles: Cell<bool>,
}

type Shared = Rc<App>;

pub fn attach() {
    let Some(tool) = kit::tool("metadata") else { return };
    let stored = window().local_storage().ok().flatten().and_then(|s| s.get_item(STORED).ok().flatten());
    let m = Model { settings: Settings::read(&stored.unwrap_or_default()), split: 1 << 31, ..Model::default() };
    let app = Rc::new(App { tool, lib: RefCell::new(None), m: RefCell::new(m), handles: Cell::new(false) });
    wire(&app);
    let held = app.clone();
    spawn_local(async move {
        let Some(lib) = held.lib().await else { return };
        let can = call(&lib, "can", &[]).unwrap_or(JsValue::UNDEFINED);
        held.handles.set(get(&can, "files").is_truthy());
        if get(&can, "folders").is_truthy()
            && let Some(button) = held.tool.get::<Element>("[data-act='open-folder']")
        {
            set_attr(&button, "hidden", None);
        }
    });
}

impl App {
    async fn lib(&self) -> Option<JsValue> {
        if let Some(lib) = self.loaded() {
            return Some(lib);
        }
        let lib = self.tool.library("metadata").await?;
        *self.lib.borrow_mut() = Some(lib.clone());
        Some(lib)
    }

    fn loaded(&self) -> Option<JsValue> {
        self.lib.borrow().clone()
    }

    /// Draws the page again from what is held.
    fn draw(&self) {
        let root = &self.tool.root;
        let focused = document().active_element().and_then(|e| e.get_attribute("data-fk"));
        self.addresses();
        let m = self.m.borrow();
        let page = draw::page(&self.tool, &m);
        for (name, html) in [("notes", page.notes), ("groups", page.groups), ("saving", page.saving), ("bar", page.bar)]
        {
            if let Some(place) = find::<Element>(root, &["[data-md='", name, "']"].concat()) {
                morph::morph(&place, &html);
            }
        }
        let some = !m.files.is_empty();
        if let Some(bench) = find::<Element>(root, ".md-bench") {
            set_attr(&bench, "data-some", some.then_some(""));
        }
        if let Some(choose) = find::<Element>(root, "[data-choose='md']") {
            let word = self.tool.say(if some { "md-add" } else { "md-choose" });
            if choose.text_content().as_deref() != Some(&word) {
                choose.set_text_content(Some(&word));
            }
        }
        if let Some(clear) = find::<Element>(root, "[data-act='clear']") {
            set_attr(&clear, "hidden", (!some).then_some(""));
        }
        drop(m);
        // A row that moved took the focus off the page with it.
        if let Some(key) = focused
            && document().active_element().is_none_or(|e| e.tag_name() == "BODY")
            && let Some(element) = find::<HtmlElement>(root, &["[data-fk='", &key, "']"].concat())
        {
            let _ = element.focus();
        }
    }

    /// An address for every picture now shown, and none for what has left.
    fn addresses(&self) {
        let Some(lib) = self.loaded() else { return };
        let mut m = self.m.borrow_mut();
        let m = &mut *m;
        let mut pictures = HashSet::new();
        for draft in m.history.doc.drafts.values() {
            pictures.extend(draft.tags.pictures.iter().map(|p| p.data));
        }
        pictures.extend(m.files.values().filter_map(|f| f.preview.as_ref().map(|p| p.data)));
        let previews: HashSet<Id> = m
            .history
            .doc
            .drafts
            .keys()
            .copied()
            .filter(|id| m.files.get(id).is_some_and(|f| f.family == Family::Image))
            .collect();
        let address = |method: &str, id: u32| {
            let blob: Blob = call(&lib, method, &[id.into()])?.dyn_into().ok()?;
            web_sys::Url::create_object_url_with_blob(&blob).ok()
        };
        let let_go = |url: &String| {
            let _ = web_sys::Url::revoke_object_url(url);
            false
        };
        m.pictures.retain(|id, url| pictures.contains(id) || let_go(url));
        m.previews.retain(|id, url| previews.contains(id) || let_go(url));
        for id in pictures {
            if !m.pictures.contains_key(&id)
                && let Some(url) = address("picture", id)
            {
                m.pictures.insert(id, url);
            }
        }
        for id in previews {
            if !m.previews.contains_key(&id)
                && let Some(url) = address("file", id)
            {
                m.previews.insert(id, url);
            }
        }
    }

    /// An edit: the document as it is, to the document as it should be. Edits with one key, close together, are one
    /// step of undo.
    fn apply(&self, key: Option<String>, edit: impl FnOnce(&Model) -> Doc) {
        {
            let mut m = self.m.borrow_mut();
            let doc = edit(&m);
            m.history.record(doc, key, js_sys::Date::now());
            m.report = None;
        }
        self.draw();
    }

    fn change(&self, edit: impl FnOnce(&mut Model)) {
        edit(&mut self.m.borrow_mut());
        self.draw();
    }

    fn settings(&self, edit: impl FnOnce(&mut Settings)) {
        {
            let mut m = self.m.borrow_mut();
            edit(&mut m.settings);
            let text = serde_json::to_string(&m.settings).unwrap_or_default();
            if let Ok(Some(storage)) = window().local_storage() {
                let _ = storage.set_item(STORED, &text);
            }
        }
        self.draw();
    }
}

/// Text in the order people count in.
fn collator() -> impl Fn(&str, &str) -> std::cmp::Ordering {
    let collator = kit::intl("Collator", "en", &[("numeric", "true"), ("sensitivity", "base")]);
    move |a, b| {
        let order = collator.as_ref().and_then(|c| call(c, "compare", &[a.into(), b.into()])).and_then(|v| v.as_f64());
        order.map_or_else(|| a.cmp(b), |n| n.total_cmp(&0.0))
    }
}

fn number_of(element: &Element, name: &str) -> Id {
    element.get_attribute(name).and_then(|v| v.parse().ok()).unwrap_or_default()
}

fn images(files: Vec<File>) -> Vec<File> {
    files.into_iter().filter(|f| f.type_().starts_with("image/")).collect()
}

/* Files in. */

/// Takes what the widget's `method` holds of what was given, and reads it.
fn take(app: &Shared, method: &'static str, args: Vec<JsValue>) {
    // What a drop holds must be asked for before the first wait.
    let now = app.loaded().filter(|_| method == "drop").map(|lib| call(&lib, method, &args));
    let app = app.clone();
    spawn_local(async move {
        let answer = match now {
            Some(promise) => settled(promise).await,
            None => match app.lib().await {
                Some(lib) => settled(call(&lib, method, &args)).await.or_else(|| {
                    // `hold` answers at once.
                    call(&lib, method, &args).filter(Array::is_array)
                }),
                None => None,
            },
        };
        match answer {
            // The picker was closed.
            Some(value) if value.is_null() => {}
            Some(value) => match engine::read::<Vec<Picked>>(&value) {
                Some(picked) => add(&app, picked).await,
                None => {
                    toast::error(app.tool.say("md-open-failed"));
                }
            },
            None => {
                toast::error(app.tool.say("md-open-failed"));
            }
        }
    });
}

/// Chosen, pasted or dropped where the browser gives no more than the files.
fn hold(app: &Shared, files: Vec<File>) {
    if files.is_empty() {
        return;
    }
    let app = app.clone();
    spawn_local(async move {
        let held = match app.lib().await {
            Some(lib) => {
                let list: Array = files.iter().map(JsValue::from).collect();
                call(&lib, "hold", &[list.into()]).and_then(|v| engine::read::<Vec<Picked>>(&v))
            }
            None => None,
        };
        match held {
            Some(picked) => add(&app, picked).await,
            None => {
                toast::error(app.tool.say("md-open-failed"));
            }
        }
    });
}

async fn add(app: &Shared, given: Vec<Picked>) {
    let Some(lib) = app.lib().await else { return };
    if given.is_empty() {
        return;
    }
    app.change(|m| {
        m.reading += given.len();
        m.problems.clear();
        m.refused.clear();
        m.report = None;
    });
    let mut failed: Vec<Problem> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut queue: Vec<Picked> = Vec::new();
    let mut opened: Vec<(String, Vec<Id>)> = Vec::new();
    let first = given[0].clone();
    // One at a time: unpacking takes memory.
    for p in given {
        let value = settled(call(&lib, "open", &[p.id.into()])).await;
        match value {
            Some(v) if v.is_null() => queue.push(p),
            value => match value.as_ref().and_then(engine::read::<Opened>) {
                Some(Opened { failed: None, archive, name, paths, inside }) => {
                    app.m.borrow_mut().archives.insert(archive, (name, paths));
                    app.change(|m| m.reading = (m.reading + inside.len()).saturating_sub(1));
                    opened.push((p.name, inside.iter().map(|i| i.id).collect()));
                    queue.extend(inside.into_iter().map(|mut i| {
                        i.archive = archive;
                        i
                    }));
                }
                other => {
                    let reason = other.and_then(|o| o.failed).unwrap_or_else(|| "unknown".to_owned());
                    failed.push(Problem { name: p.name, reason });
                    app.change(|m| m.reading = m.reading.saturating_sub(1));
                }
            },
        }
    }
    // A few at a time: an album opens quickly, and a folder of thousands does not open every file at once.
    let mut read: Vec<(Picked, Read)> = Vec::new();
    for some in queue.chunks(6) {
        let asked: Array = some.iter().filter_map(|p| call(&lib, "read", &[p.id.into()])).collect();
        let answers = settled(Some(js_sys::Promise::all(&asked).into())).await;
        let answers: Array = answers.and_then(|v| v.dyn_into().ok()).unwrap_or_default();
        for (i, p) in some.iter().enumerate() {
            let answer: Read = engine::read(&answers.get(i as u32))
                .unwrap_or_else(|| Read { failed: Some("unknown".to_owned()), ..Read::default() });
            if let Some(reason) = answer.failed {
                failed.push(Problem { name: p.name.clone(), reason });
            } else if answer.unknown {
                // The text files beside an album are not worth a word. A file chosen by itself is.
                if p.folder.is_empty() {
                    unknown.push(p.name.clone());
                }
            } else {
                read.push((p.clone(), answer));
            }
        }
        app.change(|m| m.reading = m.reading.saturating_sub(some.len()));
    }

    let used: HashSet<Id> = read.iter().map(|(p, _)| p.id).collect();
    let none_read = read.is_empty();
    // `cover.jpg` in an album's folder is that album's cover, and not a picture to edit.
    let audio: HashSet<String> = read
        .iter()
        .filter(|(p, r)| r.family == Some(Family::Audio) && !p.folder.is_empty())
        .map(|(p, _)| s::album_folder(&p.folder).to_owned())
        .collect();
    let (covers, kept): (Vec<_>, Vec<_>) = read.into_iter().partition(|(p, r)| {
        r.family == Some(Family::Image) && audio.contains(s::album_folder(&p.folder)) && save::is_cover_name(&p.name)
    });
    let troubled = !failed.is_empty() || !unknown.is_empty();
    for (name, inside) in opened {
        if !troubled && !inside.iter().any(|id| used.contains(id)) {
            failed.push(Problem { name, reason: "nothing".to_owned() });
        }
    }
    // A folder with nothing for the editor in it.
    if none_read && failed.is_empty() && unknown.is_empty() {
        let top = first.folder.split('/').next().filter(|f| !f.is_empty()).unwrap_or(&first.name);
        failed.push(Problem { name: top.to_owned(), reason: "nothing".to_owned() });
    }
    app.change(|m| {
        m.offers.extend(covers.into_iter().map(|(p, _)| (p.folder, p.id, p.name)));
        let mut added = Vec::new();
        for (p, r) in kept {
            let Some(family) = r.family else { continue };
            added.push(p.id);
            m.files.insert(
                p.id,
                Loaded {
                    id: p.id,
                    name: p.name,
                    folder: p.folder,
                    size: p.size,
                    format: r.format,
                    family,
                    info: r.info,
                    tags: r.tags,
                    preview: r.preview,
                    from: (p.archive != 0).then_some(s::From { archive: p.archive, entry: p.entry }),
                    in_place: p.in_place,
                    target: p.target,
                },
            );
        }
        if !added.is_empty() {
            // Adding files is not an edit: they join every step of the history, so undoing one never takes a file away.
            let collate = collator();
            let files = &m.files;
            m.history.place(|doc| s::add_files(doc, files, &added, &collate));
        }
        m.problems = failed;
        m.refused = unknown;
    });
}

/* Saving. */

async fn wait(ms: i32) {
    let promise = js_sys::Promise::new(&mut |done, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// Hands over a download, and waits a little: browsers drop those that start in the same moment.
async fn hand(lib: &JsValue, out: u32, name: &str) {
    if let Some(blob) = call(lib, "made", &[out.into()]).and_then(|v| v.dyn_into::<Blob>().ok()) {
        kit::save(&blob, name);
    }
    wait(250).await;
}

fn edited(file: &Loaded, draft: &s::Draft) -> Edited {
    Edited { id: file.id, name: file.name.clone(), folder: file.folder.clone(), renamed: draft.name.clone() }
}

async fn made(lib: &JsValue, method: &str, args: &[JsValue]) -> Result<Made, String> {
    match ask::<Made>(lib, method, args).await {
        Some(Made { failed: Some(reason), .. }) => Err(reason),
        Some(made) => Ok(made),
        None => Err("unknown".to_owned()),
    }
}

async fn zip(lib: &JsValue, items: Vec<serde_json::Value>) -> Result<u32, String> {
    let list = serde_json::to_string(&items).unwrap_or_default();
    made(lib, "zip", &[list.into()]).await.map(|m| m.out)
}

fn start_save(app: &Shared) {
    if app.m.borrow().saving.is_some() {
        return;
    }
    let app = app.clone();
    spawn_local(async move { save_all(&app).await });
}

async fn save_all(app: &Shared) {
    let Some(lib) = app.lib().await else { return };
    let (doc, files, mut options, zip_name) = {
        let m = app.m.borrow();
        let doc = m.doc().clone();
        let changed = m.changed();
        let albums: Vec<&s::Group> =
            doc.groups.iter().filter(|g| g.files.iter().any(|id| changed.contains(id))).collect();
        let album = match albums.as_slice() {
            [g] if g.family == Family::Audio => g.files.first().map_or("", |&id| doc.value(id, "album")),
            _ => "",
        };
        let zip_name = save::safe_file_name(album, "files") + ".zip";
        (doc, m.files.clone(), m.settings.clone(), zip_name)
    };
    if options.save_as == "original" && !files.values().any(|f| f.in_place) {
        options.save_as = "zip".to_owned();
    }
    let original = options.save_as == "original";
    let ids: Vec<Id> = doc
        .groups
        .iter()
        .flat_map(|g| g.files.iter().copied())
        .filter(|id| files.get(id).zip(doc.drafts.get(id)).is_some_and(|(f, d)| s::is_changed(f, d)))
        .collect();
    if ids.is_empty() {
        return;
    }
    app.change(|m| {
        m.report = None;
        m.saving = Some((0, ids.len()));
    });
    let mut failed: Vec<Problem> = Vec::new();
    let mut saved: HashSet<Id> = HashSet::new();
    let mut downloads: Vec<(Id, u32)> = Vec::new();
    let mut rewritten: Vec<(Id, Made)> = Vec::new();
    // One question per folder, asked before any work so the press still counts.
    let mut allowed: HashMap<Id, bool> = HashMap::new();
    if original {
        for id in &ids {
            let target = files[id].target;
            if target != 0 && !allowed.contains_key(&target) {
                let may = settled(call(&lib, "mayWrite", &[(*id).into()])).await;
                allowed.insert(target, may.is_some_and(|v| v.is_truthy()));
            }
        }
    }
    let options_json = serde_json::to_string(&options).unwrap_or_default();
    for (i, id) in ids.iter().enumerate() {
        let (file, draft) = (&files[id], &doc.drafts[id]);
        let text = serde_json::to_string(&**draft).unwrap_or_default();
        let fail = |reason: String| Problem { name: file.name.clone(), reason };
        match made(&lib, "write", &[(*id).into(), text.into(), options_json.as_str().into()]).await {
            Err(reason) => failed.push(fail(reason)),
            Ok(built) if original && file.in_place => {
                if allowed.get(&file.target) != Some(&true) {
                    failed.push(fail("denied".to_owned()));
                } else {
                    match made(&lib, "overwrite", &[(*id).into(), built.out.into()]).await {
                        Ok(written) => {
                            rewritten.push((*id, written));
                            saved.insert(*id);
                        }
                        Err(reason) => failed.push(fail(reason)),
                    }
                }
            }
            Ok(built) => {
                downloads.push((*id, built.out));
                saved.insert(*id);
            }
        }
        app.change(|m| m.saving = Some((i + 1, ids.len())));
    }

    // An archive comes back whole, with the edited files in it and the rest as they were.
    let mut archives: Vec<(Id, Vec<(Id, u32)>)> = Vec::new();
    let mut loose = Vec::new();
    for &(id, out) in &downloads {
        match files[&id].from {
            Some(from) if options.save_as != "separate" => match archives.iter_mut().find(|a| a.0 == from.archive) {
                Some(a) => a.1.push((id, out)),
                None => archives.push((from.archive, vec![(id, out)])),
            },
            _ => loose.push((id, out)),
        }
    }
    let mut lose = |some: &[(Id, u32)], reason: &str, saved: &mut HashSet<Id>| {
        for (id, _) in some {
            saved.remove(id);
            failed.push(Problem { name: files[id].name.clone(), reason: reason.to_owned() });
        }
    };
    for (archive, some) in archives {
        let Some((name, paths)) = app.m.borrow().archives.get(&archive).cloned() else { continue };
        let entries: Vec<(usize, Edited)> = some
            .iter()
            .filter_map(|(id, _)| Some((files[id].from?.entry, edited(&files[id], &doc.drafts[id]))))
            .collect();
        let items = save::archive_names(&paths, &entries)
            .into_iter()
            .enumerate()
            .map(|(entry, (id, path))| match id.and_then(|id| some.iter().find(|x| x.0 == id)) {
                Some((id, out)) => serde_json::json!({ "name": path, "out": out, "from": id }),
                None => serde_json::json!({ "name": path, "archive": archive, "entry": entry }),
            })
            .collect();
        match zip(&lib, items).await {
            Ok(out) => hand(&lib, out, &(name + ".zip")).await,
            Err(reason) => lose(&some, &reason, &mut saved),
        }
    }
    if !loose.is_empty() {
        let list: Vec<Edited> = loose.iter().map(|(id, _)| edited(&files[id], &doc.drafts[id])).collect();
        let named: Vec<(u32, String)> =
            save::loose_names(&list).into_iter().zip(&loose).map(|((_, name), (_, out))| (*out, name)).collect();
        if named.len() == 1 || options.save_as == "separate" {
            for (out, name) in &named {
                hand(&lib, *out, name.rsplit('/').next().unwrap_or(name)).await;
            }
        } else {
            let items = named.iter().map(|(out, name)| serde_json::json!({ "name": name, "out": out })).collect();
            match zip(&lib, items).await {
                Ok(out) => hand(&lib, out, &zip_name).await,
                Err(reason) => lose(&loose, &reason, &mut saved),
            }
        }
    }
    let _ = call(&lib, "drop_made", &[]);

    let any_rewritten = !rewritten.is_empty();
    app.change(|m| {
        if any_rewritten {
            let ids: Vec<Id> = rewritten.iter().map(|r| r.0).collect();
            for (id, written) in rewritten {
                if let Some(file) = m.files.get_mut(&id) {
                    file.size = written.size;
                    file.info = written.info;
                    file.tags = written.tags;
                }
            }
            // What was stripped is gone from the file now, so the drafts need not say so again.
            m.history.doc = s::settle(&m.history.doc, &m.files, &ids, &doc);
        }
        for id in &saved {
            if let Some(draft) = doc.drafts.get(id) {
                m.saved_as.insert(*id, draft.clone());
            }
        }
        m.saving = None;
        m.report = Some(Report { saved: saved.len(), original: any_rewritten && downloads.is_empty(), failed });
    });
}

/* Covers and pictures. */

/// Where a picture is put: on one file, or on everything a group's tools act on.
#[derive(Clone, Copy)]
enum Scope {
    Group(Id),
    File(Id),
}

impl Scope {
    fn of(element: &Element) -> Option<Scope> {
        let at = element.closest("[data-scope]").ok()??;
        let id = number_of(&at, "data-id");
        match at.get_attribute("data-scope")?.as_str() {
            "g" => Some(Scope::Group(id)),
            _ => Some(Scope::File(id)),
        }
    }

    fn targets(self, m: &Model) -> Vec<Id> {
        match self {
            Scope::Group(g) => m.targets(g),
            Scope::File(id) => vec![id],
        }
    }
}

/// Where the widget takes a picture from: a chosen one, or one it holds, by number.
enum Source {
    Chosen(Blob),
    Held(u32),
}

impl Source {
    fn value(self) -> JsValue {
        match self {
            Source::Chosen(blob) => blob.into(),
            Source::Held(id) => id.into(),
        }
    }
}

/// The picture made ready to be a cover.
async fn prepared(app: &Shared, source: Source, square: bool) -> Option<s::Picture> {
    let lib = app.lib().await?;
    let limit = app.m.borrow().settings.cover_limit;
    let value = settled(call(&lib, "cover", &[source.value(), limit.into(), square.into()])).await;
    let picture = value.filter(|v| get(v, "failed").is_undefined()).and_then(|v| engine::read::<s::Picture>(&v));
    if picture.is_none() {
        toast::error(app.tool.say("md-cover-failed"));
    }
    picture
}

fn put_cover(app: &Shared, scope: Scope, source: Source, square: bool) {
    let app = app.clone();
    spawn_local(async move {
        if let Some(cover) = prepared(&app, source, square).await {
            app.apply(None, |m| s::set_cover(m.doc(), &m.files, &scope.targets(m), Some(&cover)));
        }
    });
}

/// One more picture for a file, shown as a back cover until it is said to be something else.
fn add_picture(app: &Shared, id: Id, file: File) {
    let app = app.clone();
    spawn_local(async move {
        if let Some(picture) = prepared(&app, Source::Chosen(file.into()), false).await {
            app.apply(None, |m| {
                let mut pictures = m.doc().drafts.get(&id).map(|d| d.tags.pictures.clone()).unwrap_or_default();
                pictures.push(s::Picture { kind: 4, ..picture });
                s::set_pictures(m.doc(), id, pictures)
            });
        }
    });
}

fn save_picture(app: &Shared, data: u32, mime: &str, stem: &str) {
    let blob = app.loaded().and_then(|lib| call(&lib, "picture", &[data.into()]));
    if let Some(blob) = blob.and_then(|v| v.dyn_into::<Blob>().ok()) {
        kit::save(&blob, &save::picture_name(mime, stem));
    }
}

/// A picture handed to a cover or to the other pictures, rather than to the page.
fn take_picture(app: &Shared, on: &Element, files: Vec<File>) -> bool {
    let Some(file) = images(files).into_iter().next() else { return false };
    let Some(scope) = Scope::of(on) else { return false };
    let others = on.closest("[data-others]").ok().flatten().is_some();
    match scope {
        Scope::File(id) if others => add_picture(app, id, file),
        _ => put_cover(app, scope, Source::Chosen(file.into()), false),
    }
    true
}

fn paste_picture(app: &Shared, on: Element) {
    let app = app.clone();
    spawn_local(async move {
        match kit::clipboard_pictures().await {
            None => {
                toast::error(app.tool.say("paste-blocked"));
            }
            Some(files) if files.is_empty() => {
                toast::error(app.tool.say("paste-empty"));
            }
            Some(files) => {
                take_picture(&app, &on, files);
            }
        }
    });
}

/* Rows. */

fn move_to(app: &Shared, group: Id, id: Id, to: usize, key: Option<String>) {
    app.apply(key, |m| {
        // Moving a file means its place is its number, so numbering comes on with the first move.
        let doc = m.doc();
        let on = match doc.group(group) {
            Some(g) if g.numbering.is_none() && layout(g.family).order.is_some() => {
                s::set_numbering(doc, &m.files, group, Some(s::suggest_numbering(doc, g)))
            }
            _ => doc.clone(),
        };
        let moved = s::move_file(&on, &m.files, group, id, to);
        if moved == on { doc.clone() } else { moved }
    });
}

fn group_of(m: &Model, id: Id) -> Option<(Id, usize)> {
    m.doc().groups.iter().find_map(|g| Some((g.id, g.files.iter().position(|f| *f == id)?)))
}

fn tick(app: &Shared, id: Id, on: bool, range: bool) {
    app.change(|m| {
        let Some((group, to)) = group_of(m, id) else { return };
        let list = m.doc().group(group).map(|g| g.files.clone()).unwrap_or_default();
        let from = m.anchor.filter(|_| range).and_then(|a| list.iter().position(|f| *f == a));
        let some = from.map_or_else(|| vec![id], |from| list[from.min(to)..=from.max(to)].to_vec());
        m.anchor = Some(id);
        for x in some {
            if on {
                m.picked.insert(x);
            } else {
                m.picked.remove(&x);
            }
        }
    });
}

fn flip(set: &mut HashSet<Id>, id: Id) {
    if !set.remove(&id) {
        set.insert(id);
    }
}

fn custom(app: &Shared, id: Id, key: Option<String>, change: impl FnOnce(&mut Vec<s::Custom>)) {
    app.apply(key, |m| {
        let mut tags = m.doc().drafts.get(&id).map(|d| d.tags.custom.clone()).unwrap_or_default();
        change(&mut tags);
        s::set_custom(m.doc(), id, tags)
    });
}

fn numbering(app: &Shared, group: Id, change: impl FnOnce(&Model, &s::Group) -> Option<Numbering>) {
    app.apply(Some(format!("{group}:numbering")), |m| {
        let Some(g) = m.doc().group(group) else { return m.doc().clone() };
        let next = change(m, g);
        s::set_numbering(m.doc(), &m.files, group, next)
    });
}

/* Presses, writing and keys. */

fn pressed(app: &Shared, on: &Element, event: &Event) {
    let Some(act) = on.get_attribute("data-act") else { return };
    let id = number_of(on, "data-i");
    let group = number_of(on, "data-g");
    match act.as_str() {
        "open-folder" => take(app, "folder", Vec::new()),
        "clear" => clear(app),
        "save" => start_save(app),
        "undo" => app.change(|m| {
            m.history.undo();
            m.report = None;
        }),
        "redo" => app.change(|m| {
            m.history.redo();
            m.report = None;
        }),
        "tick" => {
            let ticked = on.dyn_ref::<HtmlInputElement>().is_some_and(HtmlInputElement::checked);
            tick(app, id, ticked, event.unchecked_ref::<MouseEvent>().shift_key());
        }
        "toggle" => app.change(|m| flip(&mut m.open, id)),
        "row-menu" => menus::row(app, on, id),
        "tools" => menus::tools(app, on, group),
        "cover-menu" => menus::cover(app, on),
        "more-group" => app.change(|m| flip(&mut m.more_groups, group)),
        "more-file" => app.change(|m| flip(&mut m.more_files, id)),
        "unpick" => app.change(|m| {
            for id in m.selected(group) {
                m.picked.remove(&id);
            }
        }),
        "number-by-order" => numbering(app, group, |m, g| match g.numbering {
            Some(_) => None,
            None => Some(s::suggest_numbering(m.doc(), g)),
        }),
        "totals" => numbering(app, group, |_, g| g.numbering.map(|n| Numbering { totals: !n.totals, ..n })),
        "restart" => numbering(app, group, |_, g| g.numbering.map(|n| Numbering { restart: !n.restart, ..n })),
        "cover-pick" | "picture-add" => {
            let input = on.parent_element().and_then(|p| find::<HtmlInputElement>(&p, "input[type=file]"));
            if let Some(input) = input {
                input.click();
            }
        }
        "picture-paste" => paste_picture(app, on.clone()),
        "cover-offer" => {
            let blob = app.loaded().and_then(|lib| call(&lib, "file", &[id.into()]));
            if let Some(blob) = blob.and_then(|v| v.dyn_into::<Blob>().ok()) {
                put_cover(app, Scope::Group(group), Source::Chosen(blob), false);
            }
        }
        "picture-save" | "picture-remove" => {
            let at = number_of(on, "data-at") as usize;
            let pictures = app.m.borrow().doc().drafts.get(&id).map(|d| d.tags.pictures.clone()).unwrap_or_default();
            let Some(picture) = pictures.get(at) else { return };
            if act == "picture-save" {
                save_picture(app, picture.data, &picture.mime, "picture");
            } else {
                app.apply(None, |m| {
                    let mut next = pictures.clone();
                    next.remove(at);
                    s::set_pictures(m.doc(), id, next)
                });
            }
        }
        "tag-add" => custom(app, id, None, |tags| tags.push(s::Custom { key: String::new(), value: String::new() })),
        "tag-remove" => {
            let at = number_of(on, "data-at") as usize;
            custom(app, id, None, |tags| {
                if at < tags.len() {
                    tags.remove(at);
                }
            });
        }
        _ => {}
    }
}

/// A field was written in.
fn wrote(app: &Shared, on: &Element, value: &str) {
    let Some(name) = on.get_attribute("data-f") else { return };
    let (id, group) = (number_of(on, "data-i"), number_of(on, "data-g"));
    match name.as_str() {
        "field" => {
            let field = on.get_attribute("data-field").unwrap_or_default();
            if id != 0 {
                app.apply(Some(format!("{id}:{field}")), |m| {
                    s::set_fields(m.doc(), &m.files, &[id], &s::one_field(&field, value))
                });
            } else {
                let targets = app.m.borrow().targets(group);
                app.apply(Some(format!("{group}:{}:{field}", targets.len())), |m| {
                    s::set_fields(m.doc(), &m.files, &targets, &s::one_field(&field, value))
                });
            }
        }
        "file-name" => app.apply(Some(format!("{id}:name")), |m| match m.files.get(&id) {
            Some(file) => s::set_name(m.doc(), file, Some(value)),
            None => m.doc().clone(),
        }),
        "tag-key" | "tag-value" => {
            let at = number_of(on, "data-at") as usize;
            custom(app, id, Some(format!("{id}:custom:{at}:{name}")), |tags| {
                if let Some(tag) = tags.get_mut(at) {
                    if name == "tag-key" {
                        tag.key = value.to_owned();
                    } else {
                        tag.value = value.to_owned();
                    }
                }
            });
        }
        "start" => {
            let start = kit::to_number(value).floor();
            let start = if start.is_nan() { 0 } else { start.clamp(0.0, 1e9) as u32 };
            numbering(app, group, |_, g| g.numbering.map(|n| Numbering { start, ..n }));
        }
        _ => {}
    }
}

/// A list's choice, a tick box for them all, or files chosen.
fn changed(app: &Shared, on: &Element) {
    let id = number_of(on, "data-i");
    if let Some(input) = on.dyn_ref::<HtmlInputElement>() {
        if input.type_() == "file" {
            let files = kit::list(input.files());
            input.set_value("");
            match input.get_attribute("data-file").as_deref() {
                Some("md") => hold(app, files),
                _ => {
                    take_picture(app, on, files);
                }
            }
        } else if on.get_attribute("data-f").as_deref() == Some("all") {
            let (group, ticked) = (number_of(on, "data-g"), input.checked());
            app.change(|m| {
                let files = m.doc().group(group).map(|g| g.files.clone()).unwrap_or_default();
                for id in files {
                    if ticked {
                        m.picked.insert(id);
                    } else {
                        m.picked.remove(&id);
                    }
                }
            });
        }
        return;
    }
    let Some(select) = on.dyn_ref::<HtmlSelectElement>() else { return };
    let value = select.value();
    match on.get_attribute("data-f").as_deref() {
        Some("field") => wrote(app, on, &value),
        Some("save-as") => app.settings(|s| s.save_as = value),
        Some("cover-limit") => app.settings(|s| s.cover_limit = value.parse().unwrap_or(0)),
        Some("id3") => app.settings(|s| s.id3 = value),
        Some("id3v1") => app.settings(|s| s.id3v1 = value),
        Some("picture-type") => {
            let at = number_of(on, "data-at") as usize;
            let kind: u8 = value.parse().unwrap_or(0);
            app.apply(None, |m| {
                let mut pictures = m.doc().drafts.get(&id).map(|d| d.tags.pictures.clone()).unwrap_or_default();
                for (i, p) in pictures.iter_mut().enumerate() {
                    // Two front covers would leave it to each player which one shows.
                    if i == at {
                        p.kind = kind;
                    } else if kind == 3 && p.kind == 3 {
                        p.kind = 0;
                    }
                }
                s::set_pictures(m.doc(), id, pictures)
            });
        }
        _ => {}
    }
}

fn clear(app: &Shared) {
    let app = app.clone();
    spawn_local(async move {
        if app.m.borrow().unsaved() {
            let question = Confirm {
                title: app.tool.say("md-clear-title"),
                description: Some(app.tool.say("md-clear-body")),
                confirm_label: Some(app.tool.say("md-clear")),
                cancel_label: None,
                danger: true,
            };
            let Ok(answer) = crate::browser::lazy::confirm(question).await else { return };
            if !answer.await {
                return;
            }
        }
        app.change(|m| {
            for url in m.pictures.values().chain(m.previews.values()) {
                let _ = web_sys::Url::revoke_object_url(url);
            }
            *m = Model { settings: m.settings.clone(), split: m.split, ..Model::default() };
        });
        if let Some(lib) = app.loaded() {
            let _ = call(&lib, "clear", &[]);
        }
    });
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}

fn wire(app: &Shared) {
    let root = app.tool.root.clone();
    let on = |name: &str, run: fn(&Shared, Element, &Event)| {
        let app = app.clone();
        listen(&root, name, false, move |event| {
            if let Some(element) = target(&event) {
                run(&app, element, &event);
            }
        });
    };
    on("click", |app, element, event| {
        if closest(&element, "[data-choose='md']").is_some() {
            if app.handles.get() {
                take(app, "pick", Vec::new());
            } else if let Some(input) = app.tool.get::<HtmlInputElement>("input[data-file='md']") {
                input.click();
            }
        } else if closest(&element, "[data-paste='md']").is_some() {
            let app = app.clone();
            spawn_local(async move {
                match kit::clipboard_pictures().await {
                    None => {
                        toast::error(app.tool.say("paste-blocked"));
                    }
                    Some(files) if files.is_empty() => {
                        toast::error(app.tool.say("paste-empty"));
                    }
                    Some(files) => hold(&app, files),
                }
            });
        } else if let Some(button) = closest(&element, "[data-act]") {
            pressed(app, &button, event);
        }
    });
    on("input", |app, element, _| {
        // A list and a box say so with `change`.
        let value = kit::value_of(&element);
        let typed = element.tag_name() == "TEXTAREA"
            || element
                .dyn_ref::<HtmlInputElement>()
                .is_some_and(|i| !matches!(i.type_().as_str(), "file" | "checkbox"));
        if typed {
            wrote(app, &element, &value);
        }
    });
    on("change", |app, element, _| changed(app, &element));
    on("keydown", |app, element, event| {
        let Some(grip) = closest(&element, "[data-grip]") else { return };
        let step: isize = match event.unchecked_ref::<KeyboardEvent>().key().as_str() {
            "ArrowUp" => -1,
            "ArrowDown" => 1,
            _ => return,
        };
        event.prevent_default();
        let id = number_of(&grip, "data-grip");
        let at = group_of(&app.m.borrow(), id);
        if let Some((group, at)) = at
            && let Some(to) = at.checked_add_signed(step)
        {
            move_to(app, group, id, to, None);
        }
    });
    on("pointerdown", |app, element, event| {
        let Some(grip) = closest(&element, "[data-grip]") else { return };
        if event.unchecked_ref::<PointerEvent>().button() == 0 {
            event.prevent_default();
            app.m.borrow_mut().held = Some(number_of(&grip, "data-grip"));
        }
    });
    let held = app.clone();
    listen(&window(), "pointermove", false, move |event| {
        let Some(id) = held.m.borrow().held else { return };
        let event = event.unchecked_ref::<PointerEvent>();
        let under = document().element_from_point(event.client_x() as f32, event.client_y() as f32);
        let Some(row) = under.and_then(|e| closest(&e, "li[data-row]")) else { return };
        let other = number_of(&row, "data-row");
        let (mine, theirs) = {
            let m = held.m.borrow();
            (group_of(&m, id), group_of(&m, other))
        };
        if let (Some((group, _)), Some((same, to))) = (mine, theirs)
            && group == same
            && other != id
        {
            move_to(&held, group, id, to, Some(format!("{group}:drag:{id}")));
        }
    });
    for end in ["pointerup", "pointercancel"] {
        let held = app.clone();
        listen(&window(), end, false, move |_| held.m.borrow_mut().held = None);
    }
    // The drop zone, and a cover's own square.
    for kind in ["dragenter", "dragover", "dragleave", "drop"] {
        on(kind, |app, element, event| {
            let drag = event.unchecked_ref::<DragEvent>();
            let cover = closest(&element, "[data-cover]");
            let Some(zone) = cover.clone().or_else(|| closest(&element, "[data-drop='md']")) else { return };
            let kind = event.type_();
            let over = match kind.as_str() {
                "dragleave" => drag
                    .related_target()
                    .and_then(|to| to.dyn_into::<web_sys::Node>().ok())
                    .is_some_and(|to| zone.contains(Some(&to))),
                "drop" => false,
                _ => true,
            };
            if kind != "dragleave" {
                event.prevent_default();
            }
            set_attr(&zone, "data-over", over.then_some(""));
            if let Some(release) = find::<Element>(&zone, "[data-release]") {
                let words =
                    if over { release.get_attribute("data-release").unwrap_or_default() } else { String::new() };
                if release.text_content().as_deref() != Some(&words) {
                    release.set_text_content(Some(&words));
                }
            }
            if kind != "drop" {
                return;
            }
            let Some(data) = drag.data_transfer() else { return };
            if cover.is_some() {
                take_picture(app, &zone, kit::list(data.files()));
            } else if app.loaded().is_some() {
                take(app, "drop", vec![data.into()]);
            } else {
                hold(app, kit::list(data.files()));
            }
        });
    }
    let held = app.clone();
    listen(&window(), "paste", false, move |event| {
        if event.default_prevented() {
            return;
        }
        let data = event.unchecked_ref::<ClipboardEvent>().clipboard_data();
        let files = kit::list(data.as_ref().and_then(web_sys::DataTransfer::files));
        if files.is_empty() {
            return;
        }
        let element = target(&event);
        let within = |selector: &str| element.as_ref().and_then(|t| closest(t, selector));
        // A copied cell or document is text and a picture of it at once: in a text field the text is wanted.
        let text = data.is_some_and(|data| data.types().includes(&"text/plain".into(), 0));
        if within("[contenteditable='true'], [role=dialog]").is_some()
            || (text && within("input:not([type='file']), textarea").is_some())
        {
            return;
        }
        // On a cover or its other pictures, a picture is theirs; anywhere else it is a file to edit.
        if let Some(on) = within("[data-cover], [data-others]")
            && take_picture(&held, &on, files.clone())
        {
            event.prevent_default();
            return;
        }
        event.prevent_default();
        hold(&held, files);
    });
    let held = app.clone();
    listen(&window(), "keydown", false, move |event| {
        let key = event.unchecked_ref::<KeyboardEvent>();
        if !(key.meta_key() || key.ctrl_key()) || key.alt_key() || key.key().to_lowercase() != "z" {
            return;
        }
        if target(&event).and_then(|t| closest(&t, "[role=dialog]")).is_some() {
            return;
        }
        event.prevent_default();
        let redo = key.shift_key();
        held.change(|m| {
            if redo {
                m.history.redo();
            } else {
                m.history.undo();
            }
            m.report = None;
        });
    });
    let held = app.clone();
    listen(&window(), "beforeunload", false, move |event| {
        if held.m.borrow().unsaved() {
            event.prevent_default();
        }
    });
    // A picture the browser cannot draw gives way to a plain mark.
    let held = app.clone();
    listen(&root, "error", true, move |event| {
        let src = target(&event).and_then(|e| e.get_attribute("src"));
        if let Some(src) = src {
            held.change(|m| {
                m.broken.insert(src);
            });
        }
    });
}
