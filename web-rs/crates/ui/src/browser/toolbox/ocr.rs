//! Words read out of pictures and PDFs (`OcrTool.tsx`, `use-ocr.ts`): the files are read one after another by the
//! engines behind the `ocr` widget, off the main thread; what they find is put in order here (`calc/tool/ocr.rs`),
//! drawn as boxes over the page, and written beside it to be corrected, copied and saved.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::JSON;
use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, File, HtmlTextAreaElement};

use super::kit::{self, Did, Tool, call, get};
use crate::browser::dom::{all, find, set_attr, set_style};
use crate::browser::{page_locale, storage};
use crate::calc::tool::ocr::{self, Line, Reading};
use crate::calc::tool::pictures::sizes::format_bytes;

const LANGUAGE_KEY: &str = "rmh-ocr-language";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Waiting,
    Reading,
    Done,
    Failed,
    Stopped,
}

/// How far the page in hand has got.
#[derive(Clone, Copy)]
enum Stage {
    Downloaded(f64),
    Progress(f64),
}

struct Item {
    id: u32,
    file: File,
    status: Status,
    stage: Option<Stage>,
    reading: Reading,
    read_with: &'static str,
    error: String,
    row: Element,
    /// The page shown: its address, to let go, and whether it is the file itself.
    shown: Option<String>,
}

impl Item {
    /// Whether reading it with `model` goes on after the pages it has.
    fn can_go_on(&self, model: &str) -> bool {
        self.read_with == model && self.reading.pages_read > 0 && self.reading.pages_read < self.reading.pages
    }
}

#[derive(Default)]
struct State {
    items: Vec<Item>,
    running: bool,
    /// The file in hand was told to stop.
    stop: bool,
    next: u32,
}

#[derive(Clone)]
struct App {
    tool: Tool,
    state: Rc<RefCell<State>>,
    library: Rc<RefCell<Option<JsValue>>>,
}

pub fn attach() {
    if let Some(tool) = kit::tool("ocr") {
        App { tool, state: Rc::default(), library: Rc::default() }.start();
    }
}

async fn resolved(value: Option<JsValue>) -> Option<JsValue> {
    let promise: js_sys::Promise = value?.dyn_into().ok()?;
    JsFuture::from(promise).await.ok()
}

fn part(within: &Element, name: &str) -> Option<Element> {
    find(within, &["[data-p='", name, "']"].concat())
}

fn text(element: &Element, words: &str) {
    if element.text_content().as_deref() != Some(words) {
        element.set_text_content(Some(words));
    }
}

fn hide(element: &Element, hidden: bool) {
    set_attr(element, "hidden", hidden.then_some(""));
}

fn say_in(within: &Element, name: &str, words: &str) {
    if let Some(element) = part(within, name) {
        text(&element, words);
        hide(&element, words.is_empty());
    }
}

/// The name a text file of `name` is saved as (`safeFileName`).
fn text_name(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let clean: String = stem
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control())
        .collect();
    let clean: String = clean.trim().chars().take(100).collect();
    format!("{}.txt", if clean.is_empty() { "text" } else { &clean })
}

fn save_text(words: &str, name: &str) {
    if let Some(blob) = kit::blob(words.as_bytes(), "text/plain;charset=utf-8") {
        kit::save(&blob, &text_name(name));
    }
}

fn address(blob: &web_sys::Blob) -> Option<String> {
    web_sys::Url::create_object_url_with_blob(blob).ok()
}

impl App {
    fn start(&self) {
        let saved: Option<String> = storage::read_json(LANGUAGE_KEY);
        let language = saved
            .filter(|code| ocr::is_language(code))
            .unwrap_or_else(|| ocr::language_for(page_locale().code).to_owned());
        self.set_language(&language);
        let held = self.clone();
        self.tool.files("in", move |_, files| held.add(files));
        let held = self.clone();
        self.tool.hear(move |_, did| held.heard(did));
        self.paint();
    }

    fn set_language(&self, code: &str) {
        let Some(list) = self.tool.get::<Element>("[data-f=language]") else { return };
        set_attr(&list, "data-value", Some(code));
        if let (Some(shown), Some((_, name))) =
            (list.first_element_child(), ocr::LANGUAGES.iter().find(|l| l.0 == code))
        {
            shown.set_text_content(Some(name));
        }
    }

    fn model(&self) -> &'static str {
        ocr::model_for(&self.tool.text("language"))
    }

    fn with<T>(&self, id: u32, change: impl FnOnce(&mut Item) -> T) -> Option<T> {
        self.state.borrow_mut().items.iter_mut().find(|i| i.id == id).map(change)
    }

    fn add(&self, files: Vec<File>) {
        let Some(list) = self.tool.get::<Element>("[data-p=list]") else { return };
        let Some(template) = self.tool.get::<Element>("template[data-tpl=file]") else { return };
        for file in files {
            let first = get(&get(&template, "content"), "firstElementChild").dyn_into::<Element>().ok();
            let row = first.and_then(|first| call(&document(), "importNode", &[first.into(), true.into()]));
            let Some(row) = row.and_then(|row| row.dyn_into::<Element>().ok()) else { return };
            let _ = list.append_child(&row);
            let mut state = self.state.borrow_mut();
            state.next += 1;
            let id = state.next;
            set_attr(&row, "data-id", Some(&id.to_string()));
            // A picture is its own preview; a PDF's first page comes once it is drawn.
            let shown = (!ocr::is_pdf(&file.name(), &file.type_())).then(|| address(&file)).flatten();
            if let Some(img) = part(&row, "page") {
                if let Some(url) = &shown {
                    set_attr(&img, "src", Some(url));
                    hide(&img, false);
                }
                // A kind the browser cannot draw keeps its plain mark.
                let broken = img.clone();
                crate::browser::listen(&img, "error", false, move |_| hide(&broken, true));
            }
            state.items.push(Item {
                id,
                file,
                status: Status::Waiting,
                stage: None,
                reading: Reading::default(),
                read_with: "",
                error: String::new(),
                row,
                shown,
            });
        }
        self.paint();
        self.pump();
    }

    /// Reads again with the language chosen now, or goes on with a file stopped part way.
    fn again(&self, only: Option<u32>) {
        let model = self.model();
        for item in &mut self.state.borrow_mut().items {
            let wanted = match only {
                Some(id) => item.id == id && item.status != Status::Reading,
                None => item.status == Status::Done && item.read_with != model,
            };
            if wanted {
                item.status = Status::Waiting;
                item.error.clear();
            }
        }
        self.paint();
        self.pump();
    }

    fn halt(&self) {
        if let Some(library) = self.library.borrow().as_ref() {
            let _ = call(library, "stop", &[]);
        }
    }

    fn stop(&self) {
        {
            let mut state = self.state.borrow_mut();
            state.stop = state.running;
            for item in &mut state.items {
                if item.status == Status::Waiting {
                    item.status = Status::Stopped;
                }
            }
        }
        self.halt();
        self.paint();
    }

    fn remove(&self, id: u32) {
        if self.with(id, |i| i.status == Status::Reading) == Some(true) {
            self.halt();
        }
        self.state.borrow_mut().items.retain(|item| {
            if item.id != id {
                return true;
            }
            if let Some(url) = &item.shown {
                let _ = web_sys::Url::revoke_object_url(url);
            }
            item.row.remove();
            false
        });
        self.paint();
    }

    /// Whether the file in hand is to be left: stopped, or removed.
    fn left(&self, id: u32) -> bool {
        let state = self.state.borrow();
        state.stop || !state.items.iter().any(|i| i.id == id)
    }

    fn pump(&self) {
        if std::mem::replace(&mut self.state.borrow_mut().running, true) {
            return;
        }
        let app = self.clone();
        leptos::task::spawn_local(async move {
            loop {
                let next = {
                    let model = app.model();
                    let mut state = app.state.borrow_mut();
                    state.stop = false;
                    state.items.iter_mut().find(|i| i.status == Status::Waiting).map(|item| {
                        // A file stopped part way goes on from there, unless another model reads it now.
                        let from = if item.can_go_on(model) { item.reading.pages_read } else { 0 };
                        if from == 0 {
                            item.reading = Reading::default();
                            if let Some(boxes) = part(&item.row, "boxes") {
                                boxes.set_inner_html("");
                            }
                        }
                        item.status = Status::Reading;
                        item.stage = None;
                        item.error.clear();
                        item.read_with = model;
                        (item.id, item.file.clone(), model, from)
                    })
                };
                let Some((id, file, model, from)) = next else { break };
                app.paint();
                let ended = app.read(id, &file, model, from).await;
                app.with(id, |item| match ended {
                    Ok(()) => item.status = Status::Done,
                    Err(reason) if reason == "cancelled" => item.status = Status::Stopped,
                    Err(reason) => {
                        item.status = Status::Failed;
                        item.error = reason;
                    }
                });
                app.paint();
            }
            app.state.borrow_mut().running = false;
            app.paint();
        });
    }

    async fn library(&self) -> Option<JsValue> {
        if let Some(library) = self.library.borrow().clone() {
            return Some(library);
        }
        let library = self.tool.library("ocr").await?;
        *self.library.borrow_mut() = Some(library.clone());
        Some(library)
    }

    /// The pages of one file after the first `from`; the error is the reason it could not go on.
    async fn read(&self, id: u32, file: &File, model: &'static str, from: u32) -> Result<(), String> {
        let library = self.library().await.ok_or("connection")?;
        let opened = resolved(call(&library, "open", &[file.clone().into()])).await.ok_or("start")?;
        if let Some(reason) = get(&opened, "failed").as_string() {
            return Err(reason);
        }
        let handle = get(&opened, "id");
        let count = get(&opened, "count").as_f64().unwrap_or_default() as u32;
        self.with(id, |item| item.reading.pages = count);
        let read = self.pages(&library, id, &handle, model, from, count).await;
        let _ = call(&library, "close", &[handle]);
        read
    }

    async fn pages(
        &self,
        library: &JsValue,
        id: u32,
        handle: &JsValue,
        model: &str,
        from: u32,
        count: u32,
    ) -> Result<(), String> {
        for n in from + 1..=count {
            if self.left(id) {
                return Err("cancelled".to_owned());
            }
            self.paint();
            let app = self.clone();
            let on_stage = Closure::<dyn FnMut(f64, f64)>::new(move |downloaded: f64, progress: f64| {
                app.with(id, |item| {
                    item.stage =
                        Some(if downloaded >= 0.0 { Stage::Downloaded(downloaded) } else { Stage::Progress(progress) });
                });
                app.paint();
            });
            let args = [handle.clone(), n.into(), model.into(), on_stage.as_ref().clone()];
            let page = resolved(call(library, "read", &args)).await.ok_or("start")?;
            if let Some(reason) = get(&page, "failed").as_string() {
                return Err(reason);
            }
            if get(&page, "blank").as_bool() == Some(true) {
                if count == 1 {
                    return Err("unreadable".to_owned());
                }
                self.with(id, |item| {
                    item.reading.add_page(None);
                    item.stage = Some(Stage::Progress(0.0));
                });
                continue;
            }
            let lines = JSON::stringify(&get(&page, "lines")).ok().and_then(|s| s.as_string()).unwrap_or_default();
            let lines: Vec<Line> = serde_json::from_str(&lines).unwrap_or_default();
            let sure = get(&page, "confidence").as_f64().unwrap_or_default();
            let width = get(&page, "width").as_f64().unwrap_or(1.0);
            let height = get(&page, "height").as_f64().unwrap_or(1.0);
            let view = get(&page, "view").dyn_into::<web_sys::Blob>().ok();
            let as_found: Vec<Line> =
                lines.iter().map(|l| Line { area: l.area.as_found(), text: l.text.clone() }).collect();
            let words = ocr::lay_out(&as_found);
            // The text may have been edited since the last page, so the page goes after what is there now.
            self.with(id, |item| {
                item.reading.add_page(Some((&words, sure)));
                item.stage = Some(Stage::Progress(0.0));
                if let Some(area) = find::<HtmlTextAreaElement>(&item.row, "textarea") {
                    area.set_value(&item.reading.text);
                }
                draw_page(item, view.as_ref(), width, height, &lines);
            });
        }
        Ok(())
    }

    fn heard(&self, did: &Did) {
        let id: Option<u32> = did
            .on
            .closest("[data-id]")
            .ok()
            .flatten()
            .and_then(|r| r.get_attribute("data-id"))
            .and_then(|i| i.parse().ok());
        if did.field("language") {
            storage::write_json(LANGUAGE_KEY, &self.tool.text("language"));
        } else if did.field("text") {
            if let (Some(id), Some(area)) = (id, did.on.dyn_ref::<HtmlTextAreaElement>()) {
                self.with(id, |item| item.reading.text = area.value());
            }
        } else if did.act("stop") {
            return self.stop();
        } else if did.act("stale") {
            return self.again(None);
        } else if did.act("save-all") {
            return save_text(&self.everything(), "text");
        } else if let Some(id) = id {
            match did.name.as_str() {
                "remove" => return self.remove(id),
                "again" => return self.again(Some(id)),
                "save" => {
                    if let Some((words, name)) = self.with(id, |i| (i.reading.text.clone(), i.file.name())) {
                        save_text(&words, &name);
                    }
                    return;
                }
                "join" => {
                    self.with(id, |item| {
                        item.reading.text = ocr::join_lines(&item.reading.text);
                        if let Some(area) = find::<HtmlTextAreaElement>(&item.row, "textarea") {
                            area.set_value(&item.reading.text);
                        }
                    });
                }
                _ => {}
            }
        }
        self.paint();
    }

    fn everything(&self) -> String {
        let state = self.state.borrow();
        let texts: Vec<&str> = state.items.iter().map(|i| i.reading.text.as_str()).filter(|t| !t.is_empty()).collect();
        texts.join("\n\n")
    }

    fn paint(&self) {
        let t = &self.tool;
        let model = self.model();
        let everything = self.everything();
        let state = self.state.borrow();
        for item in &state.items {
            paint_item(t, item, model);
        }
        let busy = state.items.iter().any(|i| matches!(i.status, Status::Reading | Status::Waiting));
        let stale = state.items.iter().any(|i| i.status == Status::Done && i.read_with != model);
        let texts = state.items.iter().filter(|i| !i.reading.text.is_empty()).count();
        for (act, shown) in [("stop", busy), ("stale", !busy && stale)] {
            if let Some(button) = t.get::<Element>(&[".oc-controls [data-act=", act, "]"].concat()) {
                hide(&button, !shown);
            }
        }
        t.show("all", texts > 1 && !busy);
        t.copies("all", Some(&everything));
        if let Some(stage) = t.get::<Element>("[data-stage=way]") {
            let filled = !state.items.is_empty();
            set_attr(&stage, "data-filled", filled.then_some(""));
            if let Some(choose) = find::<Element>(&stage, "[data-choose]") {
                text(&choose, &t.say(if filled { "add" } else { "choose" }));
            }
        }
    }
}

/// The page as it was drawn, and a box round every line found on it.
fn draw_page(item: &mut Item, view: Option<&web_sys::Blob>, width: f64, height: f64, lines: &[Line]) {
    if let (Some(url), Some(img)) = (view.and_then(address), part(&item.row, "page")) {
        set_attr(&img, "src", Some(&url));
        hide(&img, false);
        if let Some(old) = item.shown.replace(url) {
            let _ = web_sys::Url::revoke_object_url(&old);
        }
    }
    let Some(boxes) = part(&item.row, "boxes") else { return };
    set_attr(&boxes, "viewBox", Some(&format!("0 0 {width} {height}")));
    let drawn: String = lines
        .iter()
        .map(|Line { area: b, .. }| {
            format!(
                r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" transform="rotate({:.2} {:.1} {:.1})"/>"#,
                b.x - b.width / 2.0,
                b.y - b.height / 2.0,
                b.width,
                b.height,
                b.angle.to_degrees(),
                b.x,
                b.y
            )
        })
        .collect();
    boxes.set_inner_html(&drawn);
}

fn paint_item(t: &Tool, item: &Item, model: &str) {
    let row = &item.row;
    let name = item.file.name();
    say_in(row, "name", &name);
    if let Some(button) = find::<Element>(row, "[data-act=remove]") {
        let label = t.fill("remove", &[("name", &name)]);
        set_attr(&button, "aria-label", Some(&label));
        set_attr(&button, "title", Some(&label));
    }
    let Reading { pages, pages_read, ref text, found, ref unsure } = item.reading;
    let busy = matches!(item.status, Status::Waiting | Status::Reading);
    let doing = match (item.status, item.stage) {
        (Status::Waiting, _) => t.say("waiting"),
        (_, Some(Stage::Downloaded(size))) => t.fill("downloading", &[("size", &format_bytes(size))]),
        _ if pages > 1 => {
            t.fill("reading-page", &[("page", &pages.min(pages_read + 1).to_string()), ("pages", &pages.to_string())])
        }
        _ => t.say("reading"),
    };
    let status = if busy {
        doing.clone()
    } else if item.status != Status::Done {
        String::new()
    } else if !found {
        t.say("none")
    } else if unsure.is_empty() {
        t.say("done")
    } else if pages > 1 {
        let list: Vec<String> = unsure.iter().map(u32::to_string).collect();
        t.fill("unsure-pages", &[("list", &list.join(", "))])
    } else {
        t.say("unsure")
    };
    say_in(row, "status", &status);
    let progress = match item.stage {
        Some(Stage::Progress(p)) => Some((f64::from(pages_read) + p) / f64::from(pages.max(1))),
        _ => None,
    };
    if let Some(bar) = part(row, "bar") {
        hide(&bar, item.status != Status::Reading);
        set_attr(&bar, "aria-label", Some(&doing));
        set_attr(&bar, "aria-valuenow", progress.map(|p| (p * 100.0).round().to_string()).as_deref());
        set_attr(&bar, "data-unknown", progress.is_none().then_some(""));
        if let Some(fill) = bar.first_element_child() {
            set_style(&fill, "transform", progress.map(|p| format!("scaleX({})", p.clamp(0.02, 1.0))).as_deref());
        }
    }
    // The reading head goes down the page with the lines read on it.
    if let Some(scan) = part(row, "scan") {
        hide(&scan, item.status != Status::Reading);
        let at = match item.stage {
            Some(Stage::Progress(p)) => p.clamp(0.0, 1.0),
            _ => 0.0,
        };
        set_style(&scan, "transform", Some(&format!("translateY({}%)", at * 100.0)));
    }
    let error = if item.status == Status::Failed {
        let words = t.say(&["err-", &item.error].concat());
        if words.is_empty() { t.say("err-unreadable") } else { words }
    } else {
        String::new()
    };
    say_in(row, "error", &error);
    let left_off = matches!(item.status, Status::Failed | Status::Stopped);
    let stopped = if left_off && pages_read > 0 && pages_read < pages {
        t.fill("stopped-at", &[("page", &pages_read.to_string()), ("pages", &pages.to_string())])
    } else {
        String::new()
    };
    say_in(row, "stopped", &stopped);
    if let Some(button) = find::<Element>(row, "[data-act=again]") {
        hide(&button, !left_off);
    }
    say_in(row, "again", &t.say(if item.can_go_on(model) { "go-on" } else { "again" }));
    if let Some(result) = part(row, "result") {
        hide(&result, !found && text.is_empty());
        if let Some(area) = find::<Element>(&result, "textarea") {
            set_attr(&area, "aria-label", Some(&t.fill("text-of", &[("name", &name)])));
        }
        for button in all::<Element>(&result, "[data-copy]") {
            set_attr(&button, "data-value", Some(text));
            set_attr(&button, "disabled", text.is_empty().then_some(""));
        }
        if let Some(button) = find::<Element>(&result, "[data-act=save]") {
            set_attr(&button, "disabled", text.is_empty().then_some(""));
        }
        if let Some(button) = find::<Element>(&result, "[data-act=join]") {
            hide(&button, ocr::join_lines(text) == *text);
        }
    }
}
