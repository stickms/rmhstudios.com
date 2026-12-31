//! The PDF editor (`PdfTool.tsx`, `use-pdf.ts`). The document's state, its history, every control and every word are
//! here (`calc/tool/pdf/` for the logic); pdf.js draws pages and pdf-lib writes the file behind the `pdf` widget.
//! `desk` shows the pages, `touch` hears the pointer and the keys on them, `list` is the Pages view and `sign` the
//! signature dialog.

mod desk;
mod list;
mod sign;
mod touch;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use js_sys::Array;
use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Blob, Element, File, HtmlElement};

use super::kit::{self, Did, Tool, call, get};
use crate::browser::dom::{all, find, set_attr};
use crate::browser::{listen, page_locale, select, storage};
use crate::calc::html::esc;
use crate::calc::tool::ocr;
use crate::calc::tool::pdf::*;
use crate::islands::dialogs::{self, Confirm};

const LANGUAGE_KEY: &str = "rmh-ocr-language";
const SOURCE: &str = "pdf";

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Edit,
    Text,
    Draw,
    Erase,
}

impl Mode {
    const ALL: [(Mode, &'static str); 4] =
        [(Mode::Edit, "edit"), (Mode::Text, "text"), (Mode::Draw, "draw"), (Mode::Erase, "erase")];

    fn id(self) -> &'static str {
        Self::ALL[self as usize].1
    }
}

/// What each kind of line starts as (`tools.ts`).
fn pen(shape: Shape) -> (Shape, String, f64) {
    let (color, width) = match shape {
        Shape::Pen => ("#1a3fae", 2.0),
        Shape::Marker => ("#ffe14d", 14.0),
        Shape::Line | Shape::Box => ("#c62828", 2.0),
    };
    (shape, color.to_owned(), width)
}

struct Open {
    name: String,
    id: String,
    signed: bool,
}

struct Failure {
    reason: String,
    file: File,
    first: bool,
}

#[derive(Clone)]
enum Reading {
    /// The bytes downloaded, or how far the page is read.
    Stage(Option<f64>, Option<f64>),
    Failed(String),
}

#[derive(Default)]
struct State {
    library: Option<JsValue>,
    file: Option<Open>,
    sizes: HashMap<String, Vec<Size>>,
    history: History,
    /// The page and the item on it.
    selection: Option<(String, String)>,
    /// Items as they were made from a line. One that is still the same has changed nothing.
    fresh: HashMap<String, Item>,
    mode: Mode,
    pages_view: bool,
    drawing: Option<(Shape, String, f64)>,
    black: bool,
    zoom: f64,
    saved: Option<Rc<Edits>>,
    saving: Option<usize>,
    /// Whether the last save worked.
    outcome: Option<bool>,
    opening: bool,
    failure: Option<Failure>,
    picture_failed: bool,
    /// By file and index; None while they are read.
    facts: HashMap<(String, usize), Option<Rc<Facts>>>,
    read: HashMap<String, Vec<ReadBox>>,
    reading: HashMap<String, Reading>,
    reading_now: bool,
    /// The fonts asked for.
    faces: HashSet<String>,
    desk: desk::Desk,
    rows: HashMap<String, list::Row>,
    touch: touch::Touch,
    sign: sign::Sign,
    /// The item whose options are shown.
    shown_options: String,
    /// The row being dragged.
    drag: Option<String>,
}

#[derive(Clone)]
struct App {
    tool: Tool,
    state: Rc<RefCell<State>>,
}

pub fn attach() {
    if let Some(tool) = kit::tool(SOURCE) {
        let state = State { zoom: 100.0, ..State::default() };
        App { tool, state: Rc::new(RefCell::new(state)) }.start();
    }
}

async fn resolved(value: Option<JsValue>) -> Option<JsValue> {
    let promise: js_sys::Promise = value?.dyn_into().ok()?;
    JsFuture::from(promise).await.ok()
}

fn parsed<T: serde::de::DeserializeOwned>(value: Option<JsValue>) -> Option<T> {
    serde_json::from_str(&value?.as_string()?).ok()
}

fn json<T: serde::Serialize + ?Sized>(value: &T) -> JsValue {
    serde_json::to_string(value).unwrap_or_default().into()
}

fn uuid() -> String {
    kit::global("crypto")
        .and_then(|crypto| call(&crypto, "randomUUID", &[]))
        .and_then(|id| id.as_string())
        .unwrap_or_else(|| format!("{}-{}", kit::random_word(), kit::random_word()))
}

fn part(within: &Element, name: &str) -> Option<Element> {
    find(within, &["[data-p='", name, "']"].concat())
}

fn text(element: &Element, words: &str) {
    if element.text_content().as_deref() != Some(words) {
        element.set_text_content(Some(words));
    }
}

fn attr(element: &Element, name: &str, value: &str) {
    if element.get_attribute(name).as_deref() != Some(value) {
        set_attr(element, name, Some(value));
    }
}

fn disable(element: &Element, disabled: bool) {
    set_attr(element, "disabled", disabled.then_some(""));
}

fn hide(element: &Element, hidden: bool) {
    set_attr(element, "hidden", hidden.then_some(""));
}

/// What a press or a key happened on.
fn target(event: &web_sys::Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}

/// The page something is in.
fn page_of(element: &Element) -> Option<String> {
    closest(element, "[data-page]")?.get_attribute("data-page")
}

/// A copy of what the template `name` holds.
fn stamp(tool: &Tool, name: &str) -> Option<Element> {
    let template = tool.get::<Element>(&["template[data-tpl=", name, "]"].concat())?;
    let first = get(&get(&template, "content"), "firstElementChild");
    call(&document(), "importNode", &[first, true.into()])?.dyn_into().ok()
}

/// Puts `elements` in `parent` in this order, moving only what is out of place, and keeps the focus where it was.
fn arrange(parent: &Element, elements: &[Element]) {
    let focused = document().active_element().filter(|a| parent.contains(Some(a)));
    let mut moved = false;
    for (i, element) in elements.iter().enumerate() {
        let at = parent.children().item(i as u32);
        if at.as_ref() != Some(element) {
            let _ = parent.insert_before(element, at.as_deref());
            moved = true;
        }
    }
    if moved && let Some(focused) = focused.and_then(|f| f.dyn_into::<HtmlElement>().ok()) {
        let _ = focused.focus();
    }
}

impl App {
    fn start(&self) {
        let held = self.clone();
        self.tool.files("in", move |_, files| {
            // With a document open the drop zone is gone, and so is what it takes.
            if held.state.borrow().file.is_none() {
                held.open(files, None, None);
            }
        });
        let held = self.clone();
        self.tool.hear(move |_, did| held.heard(did));
        self.listen_desk();
        self.listen_list();
        self.listen_pickers();
        self.watch();
        let held = self.clone();
        listen(&window(), "beforeunload", false, move |event| {
            if held.unsaved() {
                event.prevent_default();
            }
        });
        self.render();
    }

    fn listen_pickers(&self) {
        for (name, act) in [("picture", false), ("more", true)] {
            let Some(input) = self.tool.get::<web_sys::HtmlInputElement>(&["[data-p=", name, "]"].concat()) else {
                continue;
            };
            // A button presses this from inside the tool's own listener, which must not hear it again.
            listen(&input, "click", false, |event| event.stop_propagation());
            let (held, taken) = (self.clone(), input.clone());
            listen(&input, "change", false, move |_| {
                let files = kit::list(taken.files());
                taken.set_value("");
                let Some(first) = files.first().cloned() else { return };
                if act {
                    let after = held.state.borrow().history.now.pages.len();
                    held.open(files, Some(after), None);
                } else {
                    held.add_picture(first);
                }
            });
        }
    }

    fn library(&self) -> Option<JsValue> {
        self.state.borrow().library.clone()
    }

    /// Calls the widget's `method`.
    fn lib(&self, method: &str, args: &[JsValue]) -> Option<JsValue> {
        call(&self.library()?, method, args)
    }

    /// How wide the lines of a text on a page of the file `source` are, in points.
    fn width_of(&self, source: &str) -> impl Fn(&Text) -> f64 + use<> {
        let library = self.library();
        let source = JsValue::from_str(source);
        move |t: &Text| {
            let width =
                library.as_ref().and_then(|l| call(l, "width", &[json(&Item::Text(t.clone())), source.clone()]));
            width.and_then(|w| w.as_f64()).unwrap_or_default()
        }
    }

    fn page(&self, id: &str) -> Option<Page> {
        self.state.borrow().history.now.page(id).cloned()
    }

    /// A page's size, and the turn it is shown at.
    fn size_of(&self, page: &Page) -> (Size, u16) {
        let state = self.state.borrow();
        let size = state.sizes.get(&page.source).and_then(|s| s.get(page.index)).copied();
        let size = size.unwrap_or(Size { width: 612.0, height: 792.0, turn: 0 });
        (size, (size.turn + page.turn) % 360)
    }

    /// The items that change their page.
    fn visible(&self, page: &Page) -> Vec<Item> {
        let state = self.state.borrow();
        page.items.iter().filter(|i| state.fresh.get(i.id()) != Some(*i)).cloned().collect()
    }

    fn selected(&self) -> Option<(Page, Item)> {
        let state = self.state.borrow();
        let (page, item) = state.selection.as_ref()?;
        let page = state.history.now.page(page)?;
        Some((page.clone(), page.item(item)?.clone()))
    }

    fn select(&self, next: Option<(String, String)>) {
        let mut state = self.state.borrow_mut();
        state.history.settle();
        state.selection = next;
    }

    /// Changes the document. Changes in a row with one key are one step to undo.
    fn change(&self, key: Option<&str>, to: impl FnOnce(&mut Edits)) {
        let mut state = self.state.borrow_mut();
        // `to` may ask the widget, which never calls back, so the borrow is safe to hold.
        if state.history.change(key, to) {
            state.outcome = None;
        }
    }

    fn put(&self, page: &str, item: Item, key: Option<&str>) {
        let Some(source) = self.page(page).map(|p| p.source) else { return };
        let width = self.width_of(&source);
        let page = page.to_owned();
        self.change(key, move |edits| put_item(edits, &page, item, &width));
        self.render();
    }

    fn remove(&self, page: &str, id: &str) {
        self.change(None, |edits| remove_item(edits, page, id));
        self.select(None);
        self.render();
    }

    fn travel(&self, back: bool) {
        {
            let mut state = self.state.borrow_mut();
            if back {
                state.history.undo();
            } else {
                state.history.redo();
            }
            state.outcome = None;
            let now = state.history.now.clone();
            state.selection = state.selection.take().filter(|(p, i)| now.page(p).is_some_and(|p| p.item(i).is_some()));
        }
        self.render();
    }

    fn unsaved(&self) -> bool {
        let state = self.state.borrow();
        state.history.can_undo() && !state.saved.as_ref().is_some_and(|s| Rc::ptr_eq(s, &state.history.now))
    }

    fn heard(&self, did: &Did) {
        let value = kit::value_of(&did.on);
        let name = did.name.as_str();
        if !did.act {
            match name {
                "password" => {
                    if let Some(open) = self.tool.get::<Element>("[data-act=unlock]") {
                        disable(&open, value.is_empty());
                    }
                }
                "view" => {
                    // The strip holds the choice, not the tab that was pressed.
                    let pages = self.tool.text("view") == "pages";
                    self.state.borrow_mut().pages_view = pages;
                    self.select(None);
                    self.render();
                }
                "zoom" => {
                    self.state.borrow_mut().zoom = value.parse().unwrap_or(100.0);
                    self.render();
                }
                "searchable" => {}
                "language" => {
                    if ocr::is_language(&value) {
                        storage::write_json(LANGUAGE_KEY, &value);
                        self.render();
                    }
                }
                "shape" => {
                    self.state.borrow_mut().drawing = Some(pen(Shape::of(&value)));
                    self.render();
                }
                "pencolor" | "penwidth" => {
                    {
                        let mut state = self.state.borrow_mut();
                        let mut drawing = state.drawing.clone().unwrap_or_else(|| pen(Shape::Pen));
                        if name == "pencolor" {
                            drawing.1 = value;
                        } else {
                            drawing.2 = value.parse().unwrap_or(2.0);
                        }
                        state.drawing = Some(drawing);
                    }
                    self.render();
                }
                "fill" => {
                    self.state.borrow_mut().black = value == "black";
                    self.render();
                }
                _ => self.change_selected(name, &value),
            }
            return;
        }
        match name {
            "submit" => self.unlock(),
            "undo" => self.travel(true),
            "redo" => self.travel(false),
            "save" => self.save(),
            "close" => self.close_asked(),
            "mode" => {
                let id = did.on.get_attribute("data-mode").unwrap_or_default();
                let mode = Mode::ALL.iter().find(|m| m.1 == id).map_or(Mode::Edit, |m| m.0);
                self.state.borrow_mut().mode = mode;
                if mode != Mode::Edit {
                    self.select(None);
                }
                self.state.borrow_mut().touch.hover = None;
                self.render();
            }
            "picture" => {
                if let Some(input) = self.tool.get::<HtmlElement>("[data-p=picture]") {
                    input.click();
                }
            }
            "sign" => self.open_sign(),
            "add-files" => {
                if let Some(input) = self.tool.get::<HtmlElement>("[data-p=more]") {
                    input.click();
                }
            }
            "add-blank" => self.add_blank(),
            "turn-left" | "turn-right" | "delete-page" | "move-up" | "move-down" => {
                if let Some(page) = page_of(&did.on) {
                    self.row_act(name, &page);
                }
            }
            "read" => {
                if let Some(page) = page_of(&did.on) {
                    self.read_words(&page);
                }
            }
            "stop" => {
                self.lib("stop", &[]);
            }
            "bold" | "italic" | "remove" => self.change_selected(name, &value),
            _ => {}
        }
    }

    /// An option of what is selected was changed.
    fn change_selected(&self, name: &str, value: &str) {
        let Some((page, item)) = self.selected() else { return };
        if name == "remove" {
            return self.remove(&page.id, item.id());
        }
        let key = format!("{name}:{}", item.id());
        let next = match item {
            Item::Text(mut t) => {
                match name {
                    "text" => t = typed(&t, value.to_owned()),
                    "size" => match value.parse::<f64>() {
                        Ok(size) if (3.0..=400.0).contains(&size) => t.size = size,
                        _ => return,
                    },
                    "textcolor" => t.color = value.to_owned(),
                    "bold" => (t.bold, t.own) = (!t.bold, None),
                    "italic" => (t.italic, t.own) = (!t.italic, None),
                    "font" => {
                        let original = self.original(&page, &t);
                        match (Family::of(value), original) {
                            (Some(family), original) => {
                                (t.family, t.own, t.tracking, t.word_gap) = (family, None, 0.0, None);
                                if original.is_some() {
                                    t.stretch = 1.0;
                                }
                            }
                            (None, Some(o)) => {
                                (t.own, t.family, t.bold, t.italic) = (o.own, o.family, o.bold, o.italic);
                                (t.tracking, t.word_gap, t.stretch) = (o.tracking, o.word_gap, o.stretch);
                            }
                            (None, None) => return,
                        }
                    }
                    _ => return,
                }
                Item::Text(t)
            }
            Item::Ink(mut ink) => {
                match name {
                    "inkcolor" => ink.color = value.to_owned(),
                    "inkwidth" => ink.width = value.parse().unwrap_or(ink.width),
                    _ => return,
                }
                Item::Ink(ink)
            }
            Item::Erase(mut erase) if name == "itemfill" => {
                erase.black = value == "black";
                Item::Erase(erase)
            }
            _ => return,
        };
        self.put(&page.id, next, Some(&key));
    }

    /// The text as its line had it, where the file's own font can still draw it.
    fn original(&self, page: &Page, t: &Text) -> Option<Text> {
        let line = self.state.borrow().fresh.get(&t.id).and_then(Item::text).cloned()?;
        let own = line.own.clone()?;
        let has = self.lib("hasFace", &[page.source.as_str().into(), own.into()]);
        has.and_then(|h| h.as_bool()).unwrap_or(false).then_some(line)
    }

    fn render(&self) {
        let (open, name, signed, opening, pages_view, saving, failed, picture_failed) = {
            let s = self.state.borrow();
            let name = s.file.as_ref().map_or_else(String::new, |f| f.name.clone());
            let signed = s.file.as_ref().is_some_and(|f| f.signed);
            let failed = s.outcome == Some(false);
            (s.file.is_some(), name, signed, s.opening, s.pages_view, s.saving.is_some(), failed, s.picture_failed)
        };
        let tool = &self.tool;
        tool.show("empty", !open);
        tool.show("opening", !open && opening);
        tool.show("editor", open);
        self.render_failure();
        if !open {
            return;
        }
        tool.out("name", &name);
        if let Some(heading) = tool.get::<Element>("[data-o=name]") {
            attr(&heading, "title", &name);
        }
        tool.show("signed", signed);
        tool.show("tools", !pages_view);
        tool.show("zoom", !pages_view);
        tool.error("save-failed", failed.then_some(""));
        tool.error("picture-failed", picture_failed.then_some(""));
        {
            let s = self.state.borrow();
            tool.disable("undo", !s.history.can_undo());
            tool.disable("redo", !s.history.can_redo());
        }
        tool.disable("save", saving);
        for button in all::<Element>(&tool.root, "[data-act=add-files]") {
            disable(&button, opening);
        }
        self.render_status();
        self.render_options();
        if pages_view {
            self.render_list();
        } else {
            self.render_desk();
        }
        let read = !self.state.borrow().read.is_empty();
        tool.show("searchable", read);
    }

    fn render_status(&self) {
        let (saving, saved, total) = {
            let s = self.state.borrow();
            (s.saving, s.outcome == Some(true), s.history.now.pages.len())
        };
        let status = match saving {
            Some(done) => {
                let done = (done + 1).min(total).to_string();
                self.tool.fill("saving", &[("done", &done), ("total", &total.to_string())])
            }
            None if saved => self.tool.say("saved"),
            None => self.tool.count("count", total as f64, &[]),
        };
        self.tool.out("status", &status);
    }

    fn render_failure(&self) {
        let reason = self.state.borrow().failure.as_ref().map(|f| f.reason.clone());
        self.tool.show("failure", reason.is_some());
        let Some(reason) = reason else { return };
        let known = ["connection", "password", "owner", "wrong"];
        let word = known.iter().find(|k| **k == reason).copied().unwrap_or("unreadable");
        self.tool.out("failure", &self.tool.say(&["err-", word].concat()));
        self.tool.show("locked", matches!(word, "password" | "owner" | "wrong"));
        if let Some(button) = self.tool.get::<Element>("[data-act=unlock]") {
            disable(&button, self.state.borrow().opening || self.tool.text("password").is_empty());
        }
    }

    fn render_options(&self) {
        let (mode, drawing, black) = {
            let s = self.state.borrow();
            (s.mode, s.drawing.clone().unwrap_or_else(|| pen(Shape::Pen)), s.black)
        };
        let tool = &self.tool;
        for button in all::<Element>(&tool.root, "[data-mode]") {
            let on = button.get_attribute("data-mode").as_deref() == Some(mode.id());
            attr(&button, "aria-pressed", if on { "true" } else { "false" });
        }
        if let Some(tray) = tool.get::<Element>("[data-p=tray]") {
            attr(&tray, "style", &format!("--pf-tool:{}", mode as usize));
        }
        let selected = self.selected().filter(|_| mode == Mode::Edit);
        let item = selected.as_ref().map(|s| &s.1);
        tool.show("opt-edit", mode == Mode::Edit && item.is_none());
        tool.show("opt-text", mode == Mode::Text);
        tool.show("opt-draw", mode == Mode::Draw);
        tool.show("opt-erase", mode == Mode::Erase);
        tool.show("opt-item-text", matches!(item, Some(Item::Text(_))));
        tool.show("opt-item", item.is_some_and(|i| i.text().is_none()));
        tool.show("opt-item-ink", matches!(item, Some(Item::Ink(_))));
        tool.show("opt-item-erase", matches!(item, Some(Item::Erase(_))));
        tool.put("pencolor", &drawing.1);
        tool.put("penwidth", &kit::plain(drawing.2));
        self.check_radio("fill", if black { "black" } else { "paper" });
        let id = item.map_or(String::new(), |i| i.id().to_owned());
        let changed = std::mem::replace(&mut self.state.borrow_mut().shown_options, id.clone()) != id;
        match &selected {
            Some((page, Item::Text(t))) => self.render_text_options(page, t, changed),
            Some((_, Item::Ink(ink))) => {
                tool.put("inkcolor", &ink.color);
                tool.put("inkwidth", &kit::plain(ink.width));
            }
            Some((_, Item::Erase(erase))) => self.check_radio("itemfill", if erase.black { "black" } else { "paper" }),
            _ => {}
        }
    }

    fn check_radio(&self, name: &str, value: &str) {
        for radio in all::<web_sys::HtmlInputElement>(&self.tool.root, &["[data-f='", name, "']"].concat()) {
            radio.set_checked(radio.value() == value);
        }
    }

    fn render_text_options(&self, page: &Page, t: &Text, changed: bool) {
        let tool = &self.tool;
        tool.put("text", &t.text);
        if let Some(area) = tool.get::<HtmlElement>("[data-f=text]") {
            let style = area.style();
            let _ = style.set_property("height", "auto");
            let height = area.scroll_height();
            if height > 0 {
                let _ = style.set_property("height", &format!("{}px", height + 2));
            }
        }
        let size_focused =
            document().active_element().is_some_and(|a| a.get_attribute("data-f").as_deref() == Some("size"));
        if changed || !size_focused {
            tool.put("size", &kit::plain((t.size * 10.0).round() / 10.0));
        }
        tool.put("textcolor", &t.color);
        for (act, on) in [("bold", t.bold), ("italic", t.italic)] {
            if let Some(button) = tool.get::<Element>(&["[data-act=", act, "]"].concat()) {
                attr(&button, "aria-pressed", if on { "true" } else { "false" });
            }
        }
        let Some(font) = tool.get::<Element>("[data-f=font]") else { return };
        let mut options: Vec<(&str, String)> = Vec::new();
        if self.original(page, t).is_some() {
            options.push(("own", tool.say("font-own")));
        }
        for (id, say) in [("sans", "font-sans"), ("serif", "font-serif"), ("mono", "font-mono")] {
            options.push((id, tool.say(say)));
        }
        let at = if t.own.is_some() { "own" } else { t.family.id() };
        attr(&font, "data-options", &serde_json::to_string(&options).unwrap_or_default());
        attr(&font, "data-value", at);
        if let (Some(shown), Some((_, label))) = (font.first_element_child(), options.iter().find(|o| o.0 == at)) {
            text(&shown, label);
        }
    }

    /// Goes to the options of what is selected.
    fn to_options(&self) {
        let Some(options) = self.tool.get::<Element>("[data-p=options]") else { return };
        for control in all::<HtmlElement>(&options, "textarea, input, button") {
            if control.offset_parent().is_some() {
                let _ = control.focus();
                return;
            }
        }
    }

    /// A file's pages, put after page `after` or, for the first, as the document.
    fn open(&self, files: Vec<File>, after: Option<usize>, password: Option<String>) {
        let held = self.clone();
        {
            let mut state = self.state.borrow_mut();
            state.opening = true;
            state.failure = None;
        }
        self.render();
        spawn_local(async move {
            let mut at = after;
            // Files opened together are where the document starts, so none of them is a change to undo.
            let starting = held.state.borrow().history.now.pages.is_empty();
            for file in files {
                let first = {
                    let s = held.state.borrow();
                    s.file.is_none() || s.history.now.pages.is_empty()
                };
                if held.library().is_none() {
                    let library = held.tool.library(SOURCE).await;
                    held.state.borrow_mut().library = library;
                }
                let secret = password.as_deref().map_or(JsValue::UNDEFINED, JsValue::from_str);
                let answer = resolved(held.lib("open", &[file.clone().into(), secret])).await;

                #[derive(Deserialize)]
                struct Opened {
                    #[serde(default)]
                    failed: Option<String>,
                    #[serde(default)]
                    id: String,
                    #[serde(default)]
                    signed: bool,
                    #[serde(default)]
                    sizes: Vec<Size>,
                }
                let opened: Option<Opened> = parsed(answer);
                let reason = match &opened {
                    Some(o) => o.failed.clone(),
                    None => Some("connection".to_owned()),
                };
                if let Some(reason) = reason {
                    held.state.borrow_mut().failure = Some(Failure { reason, file, first });
                    held.tool.put("password", "");
                    if first {
                        held.lib("close", &[]);
                    }
                    break;
                }
                let Some(o) = opened else { break };
                let pages: Vec<Page> = (0..o.sizes.len()).map(|i| Page::new(uuid(), o.id.clone(), i)).collect();
                let count = pages.len();
                held.state.borrow_mut().sizes.insert(o.id.clone(), o.sizes);
                if first {
                    let mut state = held.state.borrow_mut();
                    state.history = History::begin(Edits { pages, ..Edits::default() });
                    state.file = Some(Open { name: file.name(), id: o.id, signed: o.signed });
                    at = Some(count);
                } else {
                    let len = held.state.borrow().history.now.pages.len();
                    let place = at.unwrap_or(len).min(len);
                    if starting {
                        let mut now = (*held.state.borrow().history.now).clone();
                        now.pages.splice(place..place, pages);
                        held.state.borrow_mut().history = History::begin(now);
                    } else {
                        held.change(None, |e| {
                            e.pages.splice(place..place, pages);
                        });
                    }
                    at = Some(place + count);
                }
            }
            held.state.borrow_mut().opening = false;
            held.render();
        });
    }

    fn unlock(&self) {
        let password = self.tool.text("password");
        let failed = {
            let s = self.state.borrow();
            s.failure.as_ref().filter(|_| !s.opening).map(|f| (f.file.clone(), f.first))
        };
        let Some((file, first)) = failed.filter(|_| !password.is_empty()) else { return };
        let after = (!first).then(|| self.state.borrow().history.now.pages.len());
        self.open(vec![file], after, Some(password));
    }

    fn close_asked(&self) {
        if !self.unsaved() {
            return self.close();
        }
        let held = self.clone();
        let ask = Confirm {
            title: self.tool.say("close-title"),
            description: Some(self.tool.say("close-body")),
            confirm_label: Some(self.tool.say("close")),
            danger: true,
            ..Confirm::default()
        };
        spawn_local(async move {
            if dialogs::confirm(ask).await {
                held.close();
            }
        });
    }

    fn close(&self) {
        self.lib("close", &[]);
        self.clear_desk();
        self.clear_list();
        {
            let mut state = self.state.borrow_mut();
            let library = state.library.take();
            let mut desk = std::mem::take(&mut state.desk);
            desk.near.clear();
            desk.focused.clear();
            desk.busy = None;
            // What is chosen for the tools goes with the editor, as React drops it.
            *state = State { library, desk, zoom: 100.0, ..State::default() };
        }
        if let Some(switch) = self.tool.get::<Element>("[data-f=searchable]") {
            self.tool.check(&switch, true);
        }
        // Pressed once this press is over: a listener cannot be entered while it runs.
        if let Some(edit) = self.tool.get::<HtmlElement>("[data-tab=edit]") {
            set_timeout(move || edit.click(), std::time::Duration::ZERO);
        }
        self.tool.put("password", "");
        self.check_radio("shape", "pen");
        if let Some(zoom) = self.tool.get::<Element>("[data-f=zoom]") {
            attr(&zoom, "data-value", "100");
            if let Some(shown) = zoom.first_element_child() {
                text(&shown, "100%");
            }
        }
        self.render();
    }

    /// The language a scan is read in: the one kept on the device, or the site's own.
    fn language(&self) -> String {
        let saved: Option<String> = storage::read_json(LANGUAGE_KEY);
        saved.filter(|code| ocr::is_language(code)).unwrap_or_else(|| ocr::language_for(page_locale().code).to_owned())
    }

    fn add_blank(&self) {
        let held = self.clone();
        let near = self.state.borrow().history.now.pages.last().cloned();
        let size = near.map_or(Size { width: 612.0, height: 792.0, turn: 0 }, |page| {
            let (size, turn) = self.size_of(&page);
            if turn % 180 != 0 { Size { width: size.height, height: size.width, turn: 0 } } else { size }
        });
        spawn_local(async move {
            #[derive(Deserialize)]
            struct Added {
                id: String,
                sizes: Vec<Size>,
            }
            let answer = resolved(held.lib("blank", &[size.width.into(), size.height.into()])).await;
            let Some(added) = parsed::<Added>(answer) else { return };
            held.state.borrow_mut().sizes.insert(added.id.clone(), added.sizes);
            held.change(None, |e| e.pages.push(Page::new(uuid(), added.id, 0)));
            held.render();
        });
    }

    /// The page nearest the middle of the window, and the place on it that is there, so what is added can be seen.
    fn in_view(&self) -> Option<(Page, Point)> {
        let desk = self.tool.get::<Element>("[data-p=desk]")?;
        let middle = window().inner_height().ok()?.as_f64()? / 2.0;
        let mut best: Option<(String, f64, f64)> = None;
        for section in all::<Element>(&desk, "[data-page]") {
            let Some(sheet) = part(&section, "sheet") else { continue };
            let bounds = sheet.get_bounding_client_rect();
            let y = middle.clamp(bounds.top(), bounds.bottom().max(bounds.top()));
            let far = (y - middle).abs();
            if best.as_ref().is_none_or(|b| far < b.1) {
                let share = ((y - bounds.top()) / bounds.height().max(1.0)).clamp(0.12, 0.88);
                best = Some((section.get_attribute("data-page")?, far, share));
            }
        }
        let (id, _, share) = best?;
        Some((self.page(&id)?, pt(0.5, share)))
    }

    fn add(&self, page: &str, item: Item) {
        let (id, placed) = (item.id().to_owned(), matches!(item, Item::Text(_) | Item::Picture(_)));
        self.put(page, item, None);
        // Drawing and erasing go on until another tool is taken. Anything else is moved into place next.
        if placed || self.state.borrow().mode == Mode::Edit {
            self.state.borrow_mut().mode = Mode::Edit;
            self.select(Some((page.to_owned(), id)));
        }
        self.render();
    }

    fn add_text(&self, page: String, at: Point, turn: u16) {
        // New text looks like what was edited last.
        let last = {
            let s = self.state.borrow();
            s.history.now.pages.iter().flat_map(|p| &p.items).filter_map(Item::text).next_back().cloned()
        };
        let held = self.clone();
        let family = last.as_ref().map_or(Family::Sans, |t| t.family);
        let item = Text {
            id: uuid(),
            text: String::new(),
            x: at.x,
            y: at.y,
            angle: level_on(turn),
            size: last.as_ref().filter(|t| t.size >= 6.0).map_or(12.0, |t| t.size.round()),
            family,
            bold: false,
            italic: false,
            color: last.map_or_else(|| "#000000".to_owned(), |t| t.color),
            own: None,
            stretch: 1.0,
            tracking: 0.0,
            word_gap: None,
            rtl: false,
            replaces: None,
            line: None,
            tail: None,
        };
        spawn_local(async move {
            resolved(held.lib("face", &[family.id().into(), false.into(), false.into()])).await;
            held.add(&page, Item::Text(item));
            held.to_options();
        });
    }

    /// Puts something in the middle of what is on the screen, `wide` points across at most.
    fn place_in_view(&self, shape: (f64, f64), wide: f64, make: impl FnOnce(Rect, f64) -> Item) {
        let Some((page, shown)) = self.in_view() else { return };
        let (size, turn) = self.size_of(&page);
        let (bounds, angle) = place(shape, wide, shown, turn, size);
        self.add(&page.id, make(bounds, angle));
    }

    /// `answer` is a picture the widget keeps: `{ source, width, height }`.
    fn place_picture(&self, answer: Option<JsValue>, wide: f64) -> bool {
        #[derive(Deserialize)]
        struct Kept {
            source: String,
            width: f64,
            height: f64,
        }
        let Some(kept) = parsed::<Kept>(answer) else { return false };
        self.place_in_view((kept.width, kept.height), wide, |b, angle| {
            let (x, y, width, height) = (b.x, b.y, b.width, b.height);
            Item::Picture(Picture { id: uuid(), x, y, width, height, angle, source: kept.source })
        });
        true
    }

    fn add_picture(&self, file: File) {
        self.state.borrow_mut().picture_failed = false;
        let held = self.clone();
        spawn_local(async move {
            let answer = resolved(held.lib("picture", &[file.into()])).await;
            if !held.place_picture(answer, 240.0) {
                held.state.borrow_mut().picture_failed = true;
                held.render();
            }
        });
    }

    /// Makes a line of the page something that can be changed, and selects it.
    async fn edit(&self, page: &Page, line: &Line) {
        let facts = self.facts_of(page);
        let mut made: Vec<Text> = Vec::new();
        if let Some(found) = &line.found {
            let args = [page.source.as_str().into(), (page.index as u32).into(), json(found)];
            let promise = self.lib("found", &args).and_then(|p| p.dyn_into::<js_sys::Promise>().ok());
            let answer = match promise {
                Some(promise) => JsFuture::from(promise).await,
                None => Err(JsValue::NULL),
            };
            let Ok(answer) = answer else {
                let file = File::new_with_str_sequence(&Array::new(), "");
                if let Ok(file) = file {
                    self.state.borrow_mut().failure = Some(Failure { reason: "connection".into(), file, first: false });
                    self.render();
                }
                return;
            };
            if let Some(mut item) = parsed::<Text>(Some(answer)) {
                let own = line.own.and_then(|i| facts.as_ref()?.lines.get(i));
                item.id = uuid();
                item.line = Some(line.key.clone());
                let areas = item.replaces.take().map(|r| r.areas).unwrap_or_default();
                item.replaces = Some(Replaces { glyphs: own.map(|l| l.glyphs.clone()).unwrap_or_default(), areas });
                made.push(item);
            }
        } else if let (Some(at), Some(facts)) = (line.own, &facts) {
            let Some(now) = self.page(&page.id) else { return };
            for i in chain(&facts.lines, at, &now) {
                let l = &facts.lines[i];
                resolved(self.lib("face", &[l.family.id().into(), l.bold.into(), l.italic.into()])).await;
                let own = self.lib("hasFace", &[page.source.as_str().into(), l.name.as_str().into()]);
                made.push(item_of_line(l, i, uuid(), own.and_then(|o| o.as_bool()).unwrap_or(false)));
            }
        }
        if made.is_empty() || self.page(&page.id).is_none() {
            return;
        }
        if made.len() > 1 {
            made[0].tail = Some(made[1..].iter().map(|t| t.id.clone()).collect());
        }
        let head = made[0].id.clone();
        {
            let mut state = self.state.borrow_mut();
            let items: Vec<Item> = made.into_iter().map(Item::Text).collect();
            for item in &items {
                state.fresh.insert(item.id().to_owned(), item.clone());
            }
            state.history.amend(|e| {
                if let Some(p) = e.page_mut(&page.id) {
                    p.items.extend(items);
                }
            });
        }
        self.select(Some((page.id.clone(), head)));
        self.render();
    }

    /// Reads the words of a page that is a picture. One page at a time.
    fn read_words(&self, id: &str) {
        let Some(page) = self.page(id) else { return };
        let key = page.read_key();
        {
            let mut state = self.state.borrow_mut();
            if state.reading_now {
                return;
            }
            state.reading_now = true;
            state.reading.insert(key.clone(), Reading::Stage(None, Some(0.0)));
        }
        let held = self.clone();
        let at = key.clone();
        let stage = Closure::<dyn FnMut(f64, f64)>::new(move |downloaded: f64, progress: f64| {
            let downloaded = (downloaded >= 0.0).then_some(downloaded);
            let progress = (progress >= 0.0).then_some(progress);
            held.state.borrow_mut().reading.insert(at.clone(), Reading::Stage(downloaded, progress));
            held.render_desk();
        });
        self.render();
        let held = self.clone();
        let model = ocr::model_for(&self.language());
        spawn_local(async move {
            #[derive(Deserialize)]
            struct Answer {
                #[serde(default)]
                failed: Option<String>,
                #[serde(default)]
                boxes: Vec<ReadBox>,
            }
            let args = [json(&page), model.into(), stage.as_ref().clone()];
            let answer: Option<Answer> = parsed(resolved(held.lib("read", &args)).await);
            drop(stage);
            {
                let mut state = held.state.borrow_mut();
                state.reading_now = false;
                // The document may have been closed meanwhile.
                if state.reading.remove(&key).is_none() {
                    return;
                }
                match answer {
                    Some(Answer { failed: Some(reason), .. }) => {
                        if reason != "cancelled" {
                            state.reading.insert(key, Reading::Failed(reason));
                        }
                    }
                    Some(answer) => {
                        state.read.insert(key, answer.boxes);
                    }
                    None => {
                        state.reading.insert(key, Reading::Failed("start".into()));
                    }
                }
            }
            held.render();
        });
    }

    fn save(&self) {
        let (edits, first, name) = {
            let s = self.state.borrow();
            let Some(file) = &s.file else { return };
            if s.saving.is_some() {
                return;
            }
            (s.history.now.clone(), file.id.clone(), file.name.clone())
        };
        let searchable = self.tool.on("searchable");
        let mut visible: HashMap<&str, Vec<Item>> = HashMap::new();
        let mut words: HashMap<&str, Vec<ReadBox>> = HashMap::new();
        for page in &edits.pages {
            let items = self.visible(page);
            if searchable && let Some(read) = self.state.borrow().read.get(&page.read_key()) {
                words.insert(&page.id, words_left(read, &items));
            }
            visible.insert(&page.id, items);
        }
        let args = [json(&*edits), JsValue::from_str(&first), json(&visible), json(&words)];
        {
            let mut state = self.state.borrow_mut();
            state.saving = Some(0);
            state.outcome = None;
        }
        self.render();
        let held = self.clone();
        let paged = Closure::<dyn FnMut(f64)>::new(move |done: f64| {
            let mut state = held.state.borrow_mut();
            if state.saving.is_some() {
                state.saving = Some(done as usize);
            }
            drop(state);
            held.render_status();
        });
        let held = self.clone();
        spawn_local(async move {
            let [edits_json, first_json, visible_json, words_json] = args;
            let args = [edits_json, first_json, visible_json, words_json, paged.as_ref().clone()];
            let answer = resolved(held.lib("save", &args)).await.filter(|a| a.is_object());
            drop(paged);
            let done = match answer {
                None => false,
                Some(answer) => {
                    let covered: Vec<usize> = parsed(Some(get(&answer, "covered"))).unwrap_or_default();
                    if !covered.is_empty() && !held.accept_covered(&covered).await {
                        held.state.borrow_mut().saving = None;
                        held.render();
                        return;
                    }
                    let parts = Array::of1(&get(&answer, "bytes"));
                    let options = kit::object(&[("type", "application/pdf")]);
                    let blob = kit::global("Blob")
                        .and_then(|ctor| kit::construct(&ctor, &[parts.into(), options]))
                        .and_then(|blob| blob.dyn_into::<Blob>().ok());
                    match blob {
                        Some(blob) => {
                            kit::save(&blob, &edited_name(&name));
                            true
                        }
                        None => false,
                    }
                }
            };
            {
                let mut state = held.state.borrow_mut();
                // Closed while it was written.
                if state.saving.take().is_none() {
                    return;
                }
                state.outcome = Some(done);
                if done {
                    state.saved = Some(edits);
                }
            }
            held.render();
        });
    }

    /// Asked before a file is saved that still holds, under a cover, lines that run through an erased area.
    async fn accept_covered(&self, on: &[usize]) -> bool {
        let numbers: Array = on.iter().map(|n| JsValue::from_str(&n.to_string())).collect();
        let pages = kit::intl("ListFormat", page_locale().code, &[])
            .and_then(|format| call(&format, "format", &[numbers.into()]))
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        dialogs::confirm(Confirm {
            title: self.tool.say("covered-title"),
            description: Some(self.tool.count("covered", on.len() as f64, &[("pages", &pages)])),
            confirm_label: Some(self.tool.say("covered-save")),
            danger: true,
            ..Confirm::default()
        })
        .await
    }

    /// Wires a list the browser copied from a template.
    fn wire_list(&self, trigger: HtmlElement) {
        let held = trigger.clone();
        select::wire_with(trigger, move || {
            let list = held.get_attribute("data-options").unwrap_or_default();
            let list: Vec<(String, String)> = serde_json::from_str(&list).unwrap_or_default();
            Rc::new(list)
        });
    }
}
