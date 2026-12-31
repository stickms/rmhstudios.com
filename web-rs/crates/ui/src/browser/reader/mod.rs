//! /library/:slug: the book reader (`BookReader.tsx` and `EpubReader.tsx`). The server draws the frame and the cover;
//! this opens the file, stands the 3D book on the stage and works the bar, the scrubber, the panels and the keys.
//!
//! The shelf menu, auto-finish, reading time, the ruler and what the text view adds (highlights, notes, glossary,
//! Listen, passage links) are in `tools.rs`, on the parts a news article uses (`browser/story/`). Offline, the device's
//! own copy of the place and the notes (`store.rs`) is what there is, as in React.

mod bar;
mod book;
mod epub;
mod find;
mod gl;
mod idb;
mod js;
mod measure;
mod panels;
mod pdf;
mod snapshot;
mod store;
mod text;
mod tools;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement, KeyboardEvent};

use self::book::{Book, Options, Pages, Shown};
use self::epub::{Epub, EpubSource, Face};
use self::gl::Ink;
use self::pdf::{Pdf, PdfPages};
use self::store::Store;
use crate::browser::{dom, listen, storage};
use crate::calc::html::esc;
use crate::calc::reader::look::{self, Look};
use crate::i18n::{Locale, use_t};

/// Wait this long after the last press before setting an EPUB again: the size buttons are pressed in runs.
const SETTLE: Duration = Duration::from_millis(350);
/// A drag in the colour picker sends many; each one draws the pages on show again.
const RECOLOR: Duration = Duration::from_millis(80);
const COMPACT: &str = "(max-width: 800px)";

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct TocEntry {
    title: String,
    page: u32,
    depth: u32,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Uploader {
    handle: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Info {
    slug: String,
    url: String,
    title: String,
    description: String,
    pages: u32,
    format: String,
    cover_url: Option<String>,
    hue: u16,
    toc: Vec<TocEntry>,
    uploaded_by: Option<Uploader>,
    curated: bool,
}

#[derive(Clone)]
struct Chapter {
    title: String,
    page: u32,
    depth: u32,
}

#[derive(Clone)]
enum Source {
    Pdf(Rc<Pdf>),
    Epub(Rc<Epub>),
}

/// What of the reader changes as it is used.
struct Ui {
    source: Option<Source>,
    book: Option<Rc<Book>>,
    chapters: Vec<Chapter>,
    shown: Shown,
    look: Look,
    zoom: f64,
    compact: bool,
    /// The saved place has been opened; before that nothing is saved over it.
    resumed: bool,
    /// The book's text a part at a time, once read: find and the text view share it.
    texts: HashMap<u32, Rc<String>>,
}

pub struct Reader {
    root: HtmlElement,
    stage: Element,
    info: Info,
    faces: Vec<Face>,
    store: Rc<Store>,
    epub: bool,
    ui: RefCell<Ui>,
    bar: bar::Bar,
    find: find::Find,
    text: text::TextView,
    panels: panels::Panels,
    /// An EPUB's file, for setting it again in another face or size, and the widget's programs.
    file: RefCell<JsValue>,
    lib: RefCell<JsValue>,
    /// Raised by every change of an EPUB's look, so an older setting that lands late is dropped.
    setting: Cell<u32>,
    settle: Cell<Option<TimeoutHandle>>,
    /// Signed in, as the server drew the page.
    member: bool,
    tools: tools::State,
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("main[data-reader]") else { return };
    let root: HtmlElement = root.unchecked_into();
    if root.has_attribute("data-started") {
        return;
    }
    let _ = root.set_attribute("data-started", "");
    spawn_local(start(root));
}

fn attribute<T: for<'a> Deserialize<'a> + Default>(root: &Element, name: &str) -> T {
    root.get_attribute(name).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// The programs of others the reader hosts, by the widget of the island build.
async fn programs(src: &str) -> js::Res {
    let held = || js::get(window().unchecked_ref(), "__rmhReader");
    if held().is_object() {
        return Ok(held());
    }
    let script = document().create_element("script")?;
    script.set_attribute("type", "module")?;
    script.set_attribute("src", src)?;
    let (promise, resolve) = js::gate();
    let done = js::function(move |_| {
        let _ = resolve.call0(&JsValue::NULL);
        JsValue::UNDEFINED
    });
    js::set(&script, "onload", done.clone());
    js::set(&script, "onerror", done);
    document().head().ok_or(JsValue::NULL)?.append_child(&script)?;
    js::wait(promise.into()).await?;
    if held().is_object() {
        Ok(held())
    } else {
        script.remove();
        Err("the reader's programs did not load".into())
    }
}

fn read_look(epub: bool) -> Look {
    let kind = if epub { "epub" } else { "pdf" };
    let saved: serde_json::Value = storage::read_json(look::LOOK_KEY).unwrap_or_default();
    if saved[kind].is_null() && epub {
        // The EPUB theme before 2026-12-28.
        let old = storage::read(look::OLD_THEME_KEY);
        let theme = old.map(|t| if t == "light" { "original".to_owned() } else { t });
        return look::normalize(&serde_json::json!({ "theme": theme }), epub);
    }
    look::normalize(&saved[kind], epub)
}

fn write_look(epub: bool, chosen: &Look) {
    let saved = storage::read_json::<serde_json::Value>(look::LOOK_KEY).filter(serde_json::Value::is_object);
    let mut saved = saved.unwrap_or_else(|| serde_json::json!({}));
    saved[if epub { "epub" } else { "pdf" }] = chosen.value();
    storage::write_json(look::LOOK_KEY, &saved);
}

/// The colours a PDF's printed pages are inked in; an EPUB is written in its colours.
fn ink(epub: bool, chosen: &Look) -> Ink {
    (!epub && chosen.theme != "original").then(|| chosen.colors())
}

fn compact() -> bool {
    window().match_media(COMPACT).ok().flatten().is_some_and(|m| m.matches())
}

async fn start(root: HtmlElement) {
    let info: Info = attribute(&root, "data-book");
    let faces: Vec<Face> = attribute(&root, "data-faces");
    let Ok(Some(stage)) = root.query_selector(".lib-reader__stage") else { return };
    let libs = root.get_attribute("data-libs").unwrap_or_default();
    let epub = info.format == "epub";
    let member = root.has_attribute("data-member");
    let store = Store::open(&info.slug, member).await;
    let chapters = if epub {
        Vec::new()
    } else {
        info.toc.iter().map(|c| Chapter { title: c.title.clone(), page: c.page, depth: c.depth }).collect()
    };
    let reader = Rc::new(Reader {
        ui: RefCell::new(Ui {
            source: None,
            book: None,
            chapters,
            shown: Shown::default(),
            look: read_look(epub),
            zoom: 1.0,
            compact: compact(),
            resumed: false,
            texts: HashMap::new(),
        }),
        root,
        stage,
        info,
        faces,
        store,
        epub,
        bar: Default::default(),
        find: Default::default(),
        text: Default::default(),
        panels: Default::default(),
        file: RefCell::new(JsValue::NULL),
        lib: RefCell::new(JsValue::NULL),
        setting: Cell::new(0),
        settle: Cell::new(None),
        member,
        tools: Default::default(),
    });
    reader.dress();
    reader.wire();
    // The account's copy is merged while the file opens.
    let pulled = {
        let store = reader.store.clone();
        let (promise, done) = js::gate();
        #[allow(clippy::type_complexity)]
        let continued: Rc<RefCell<Option<(i64, Option<String>)>>> = Rc::default();
        let kept = continued.clone();
        spawn_local(async move {
            *kept.borrow_mut() = store.start().await;
            let _ = done.call0(&JsValue::NULL);
        });
        (promise, continued)
    };
    let opened = reader.open(&libs).await;
    let _ = js::wait(pulled.0.into()).await;
    if opened.is_err() {
        return reader.failed();
    }
    reader.ready();
    let continued = pulled.1.borrow_mut().take();
    reader.resume(true);
    if let Some((page, loc)) = continued {
        reader.say_continued(page, loc.as_deref());
    }
    reader.arrive_at_passage();
}

impl Reader {
    async fn open(self: &Rc<Self>, libs: &str) -> js::Res<()> {
        let lib = programs(libs).await?;
        *self.lib.borrow_mut() = lib.clone();
        let source = if self.epub {
            let answer = js::call_wait(window().unchecked_ref(), "fetch", &[self.info.url.as_str().into()]).await?;
            if !js::get(&answer, "ok").is_truthy() {
                return Err("no file".into());
            }
            let file = js::call_wait(&answer, "arrayBuffer", &[]).await?;
            *self.file.borrow_mut() = file.clone();
            let chosen = self.ui.borrow().look.clone();
            let opened = Epub::open(&lib, &file, &self.info.slug, &chosen, &self.faces, self.redraws()).await?;
            Source::Epub(opened)
        } else {
            let redraw = self.redraws();
            Source::Pdf(Pdf::open(&lib, &self.info.url, move || redraw()).await?)
        };
        self.stand(source)
    }

    /// A page has been drawn: the book, and what is taken from its pages, follow.
    fn redraws(self: &Rc<Self>) -> Rc<dyn Fn()> {
        let weak = Rc::downgrade(self);
        Rc::new(move || {
            if let Some(reader) = weak.upgrade() {
                if let Some(book) = reader.book() {
                    book.redraw();
                }
                reader.surround();
            }
        })
    }

    fn book(&self) -> Option<Rc<Book>> {
        self.ui.borrow().book.clone()
    }

    fn source(&self) -> Option<Source> {
        self.ui.borrow().source.clone()
    }

    fn num_pages(&self) -> u32 {
        match &self.ui.borrow().source {
            Some(Source::Pdf(pdf)) => pdf.num_pages,
            Some(Source::Epub(epub)) => epub.pages.num_pages,
            None => 0,
        }
    }

    /// Single on a narrow screen, or where a spread would be letterboxed by width.
    fn single(&self, aspect: f64) -> bool {
        let number = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(1.0);
        let (w, h) = (number(window().inner_width()), number(window().inner_height()));
        w <= 820.0 || w / h < 2.0 * aspect
    }

    /// Puts a book that has been laid out on the stage, in place of the one there.
    fn stand(self: &Rc<Self>, source: Source) -> js::Res<()> {
        let (pages, aspect): (Rc<dyn Pages>, f64) = match &source {
            Source::Pdf(pdf) => (Rc::new(PdfPages(pdf.clone())), pdf.aspect),
            Source::Epub(epub) => (Rc::new(EpubSource(epub.clone())), epub::PAGE_ASPECT),
        };
        let chosen = self.ui.borrow().look.clone();
        let num = match &source {
            Source::Pdf(pdf) => pdf.num_pages,
            Source::Epub(epub) => epub.pages.num_pages,
        };
        if let Source::Epub(epub) = &source {
            let own = !self.info.toc.is_empty();
            let chapters = if own {
                let at = |c: &TocEntry| Chapter {
                    title: c.title.clone(),
                    page: epub.pages.screen_of_contents_page(c.page),
                    depth: c.depth,
                };
                self.info.toc.iter().map(at).collect()
            } else {
                epub.toc
                    .iter()
                    .map(|(t, page, depth)| Chapter { title: t.clone(), page: *page, depth: *depth })
                    .collect()
            };
            self.ui.borrow_mut().chapters = chapters;
        }
        let old = {
            let mut ui = self.ui.borrow_mut();
            ui.resumed = false;
            ui.source.replace(source)
        };
        let blank = self.epub.then(|| chosen.colors().0);
        if let Some(book) = self.book() {
            book.replace(pages, num, aspect, self.single(aspect), blank);
        } else {
            let viewport = document().create_element("div")?;
            viewport.set_class_name("lib-reader__viewport is-fit");
            let options = Options { aspect, single: self.single(aspect), num, ink: ink(self.epub, &chosen), blank };
            let (weak_show, weak_raster) = (Rc::downgrade(self), Rc::downgrade(self));
            self.stage.set_inner_html("");
            self.stage.append_child(&viewport)?;
            let book = Book::mount(
                &viewport,
                pages,
                options,
                move |shown| {
                    if let Some(reader) = weak_show.upgrade() {
                        reader.shown(shown);
                    }
                },
                move |width| {
                    if let Some(Source::Pdf(pdf)) = weak_raster.upgrade().and_then(|r| r.source()) {
                        pdf.set_display(width);
                    }
                },
            )
            .ok_or(JsValue::NULL)?;
            self.ui.borrow_mut().book = Some(book);
        }
        if let Some(Source::Epub(old)) = old {
            old.destroy();
        }
        self.store.pages.set(i64::from(num));
        Ok(())
    }

    fn failed(self: &Rc<Self>) {
        let t = use_t("c-library");
        let (says, link) = if self.epub {
            (t.s("couldnt-open-epub", "Couldn't open this EPUB."), t.s("download-book", "Download book"))
        } else {
            (t.s("couldnt-open-pdf", "Couldn't open this PDF."), t.s("open-directly", "Open it directly →"))
        };
        let how = if self.epub { "download" } else { r#"target="_blank" rel="noreferrer""# };
        self.stage.set_inner_html(&format!(
            r#"<div class="lib-reader__status" role="alert"><span>{}</span><a class="lib-reader__fallback" href="{}" {how}>{}</a></div>"#,
            esc(says),
            esc(&self.info.url),
            esc(link),
        ));
        let _ = self.root.remove_attribute("aria-busy");
    }

    fn ready(self: &Rc<Self>) {
        let _ = self.root.remove_attribute("aria-busy");
        self.build_bar();
        self.build_scrub();
        self.start_tools();
        let weak = Rc::downgrade(self);
        self.store.on_change(move || {
            if let Some(reader) = weak.upgrade() {
                reader.marks_changed();
            }
        });
        if let Some(Source::Pdf(pdf)) = self.source()
            && self.ui.borrow().chapters.is_empty()
        {
            let reader = self.clone();
            spawn_local(async move {
                let outline = pdf.outline().await;
                if !outline.is_empty() {
                    reader.ui.borrow_mut().chapters =
                        outline.into_iter().map(|(title, page, depth)| Chapter { title, page, depth }).collect();
                    reader.build_bar();
                }
            });
        }
    }

    /// Opens at the saved place. `first` honours a link that names a page (`?page=`, a read-along's part).
    fn resume(self: &Rc<Self>, first: bool) {
        let start = first
            .then(|| web_sys::UrlSearchParams::new_with_str(&window().location().search().unwrap_or_default()).ok())
            .flatten()
            .and_then(|q| q.get("page"))
            .filter(|p| p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|p| p.parse::<u32>().ok())
            .filter(|p| (1..=100_000).contains(p));
        let state = self.store.state();
        let page = match self.source() {
            Some(Source::Pdf(pdf)) => {
                let page = start.map_or(state.page, i64::from);
                (page > 1 && page <= i64::from(pdf.num_pages)).then_some(page as u32)
            }
            Some(Source::Epub(epub)) => {
                let pages = &epub.pages;
                Some(match start {
                    Some(start) if self.info.pages == epub.chapters() => pages.screen_of_section(start - 1),
                    Some(start) => pages.screen_of(start, None),
                    None if state.page > 0 => pages.screen_of(state.page as u32, state.loc.as_deref()),
                    None => 1,
                })
            }
            None => None,
        };
        let reader = self.clone();
        request_animation_frame(move || {
            reader.ui.borrow_mut().resumed = true;
            let shown = reader.ui.borrow().shown.clone();
            let held = page.is_some_and(|p| p >= shown.page && p <= shown.right.max(shown.page));
            match page {
                Some(page) if !held => reader.go(page),
                _ => reader.save_place(&shown),
            }
        });
    }

    fn go(&self, page: u32) {
        if let Some(book) = self.book() {
            book.seek(page);
        }
    }

    /// Saves the first page on show, unless the saved place is on show already: a place from another device then keeps
    /// its own number.
    fn save_place(self: &Rc<Self>, shown: &Shown) {
        if shown.page == 0 {
            return;
        }
        match self.source() {
            Some(Source::Pdf(_)) => self.store.set_page(i64::from(shown.page)),
            Some(Source::Epub(epub)) => {
                let saved = self.store.state();
                let at = if saved.page > 0 { epub.pages.screen_of(saved.page as u32, saved.loc.as_deref()) } else { 0 };
                let same = at >= shown.page && at <= shown.right.max(shown.page);
                if same && saved.loc.is_some() {
                    return;
                }
                let (page, loc) = epub.pages.place_of(if same { at } else { shown.page });
                self.store.set_loc(loc, if same { saved.page } else { i64::from(page) });
            }
            None => {}
        }
    }

    fn shown(self: &Rc<Self>, shown: &Shown) {
        let resumed = {
            let mut ui = self.ui.borrow_mut();
            ui.shown = shown.clone();
            ui.resumed
        };
        match self.source() {
            Some(Source::Pdf(pdf)) => pdf.focus(shown.page),
            Some(Source::Epub(epub)) => epub.focus(shown.page),
            None => {}
        }
        if resumed {
            self.save_place(shown);
        }
        self.update_bar();
        self.surround();
        self.turned();
    }

    fn say_continued(&self, page: i64, loc: Option<&str>) {
        let page = match self.source() {
            Some(Source::Epub(epub)) => i64::from(epub.pages.screen_of(page as u32, loc)),
            _ => page,
        };
        let Ok(Some(notice)) = self.root.query_selector("[data-continued]") else { return };
        let number = js_sys::Number::from(page as f64).to_locale_string(Locale::current().code);
        let text = use_t("reading-sync").with(
            "continued-from",
            "Continued from your other device (page {{page}})",
            &[("page", &String::from(number))],
        );
        notice.set_text_content(Some(&text));
        set_timeout(move || notice.set_text_content(Some("")), Duration::from_secs(8));
    }

    /// Applies a choice made in the appearance panel.
    fn restyle(self: &Rc<Self>, chosen: Look) {
        write_look(self.epub, &chosen);
        self.ui.borrow_mut().look = chosen.clone();
        self.dress();
        if let (Some(book), Some(Source::Pdf(_))) = (self.book(), self.source()) {
            book.set_ink(ink(false, &chosen), None);
        }
        self.surround();
        let Some(Source::Epub(epub)) = self.source() else { return };
        let generation = self.setting.get() + 1;
        self.setting.set(generation);
        if let Some(timer) = self.settle.take() {
            timer.clear();
        }
        let reader = self.clone();
        if epub.same_layout(&chosen) {
            self.panels.busy(false);
            let later = move || {
                if let Some(book) = reader.book() {
                    book.set_ink(None, Some(chosen.colors().0));
                }
                spawn_local(async move { epub.recolor(&chosen, &reader.faces).await });
            };
            self.settle.set(set_timeout_with_handle(later, RECOLOR).ok());
            return;
        }
        // Another face, size or spacing moves every line: the book is set again beside the one being read.
        let later = move || {
            reader.panels.busy(true);
            spawn_local(async move {
                let (lib, file) = (reader.lib.borrow().clone(), reader.file.borrow().clone());
                let slug = reader.info.slug.clone();
                let next = Epub::open(&lib, &file, &slug, &chosen, &reader.faces, reader.redraws()).await;
                let stale = reader.setting.get() != generation;
                match next {
                    Ok(next) if stale => next.destroy(),
                    Ok(next) => {
                        if reader.stand(Source::Epub(next)).is_ok() {
                            reader.build_bar();
                            reader.build_scrub();
                            reader.resume(false);
                        }
                        reader.panels.busy(false);
                    }
                    Err(_) => {
                        if !stale {
                            reader.panels.busy(false);
                        }
                    }
                }
            });
        };
        self.settle.set(set_timeout_with_handle(later, SETTLE).ok());
    }

    /// Toggles the bookmark of the page on show.
    fn bookmark(self: &Rc<Self>) {
        let page = self.ui.borrow().shown.page;
        if page == 0 || self.source().is_none() {
            return;
        }
        let here: Vec<String> = self.marks().0.iter().filter(|m| m.page == page).map(|m| m.id.clone()).collect();
        if !here.is_empty() {
            return self.store.remove_bookmarks(&here);
        }
        let chapter = self.ui.borrow().chapters.iter().rev().find(|c| c.page <= page).map(|c| c.title.clone());
        let (saved, loc) = match self.source() {
            Some(Source::Epub(epub)) => {
                let (saved, loc) = epub.pages.place_of(page);
                (saved, Some(loc))
            }
            _ => (page, None),
        };
        let label = chapter.unwrap_or_else(|| numbered(saved.into()));
        self.store.add_bookmark(i64::from(saved), label, loc);
    }

    /// A page note on the page on show.
    fn note(self: &Rc<Self>, text: &str) {
        let page = self.ui.borrow().shown.page;
        let (saved, loc) = match self.source() {
            Some(Source::Epub(epub)) => {
                let (saved, loc) = epub.pages.place_of(page);
                (saved, Some(loc))
            }
            Some(Source::Pdf(_)) => (page, None),
            None => return,
        };
        let text: String = text.chars().take(crate::calc::reader::sync::MAX_NOTE).collect();
        self.store.add_note(i64::from(saved), &text, loc);
    }

    /// The bookmarks and notes as this device shows them: an EPUB's on their screens.
    fn marks(&self) -> (Vec<Mark>, Vec<Mark>) {
        let state = self.store.state();
        let epub = match self.source() {
            Some(Source::Epub(epub)) => Some(epub),
            _ => None,
        };
        let screen = |page: i64, loc: Option<&str>| {
            let page = page.max(0) as u32;
            epub.as_ref().map_or(page, |e| e.pages.screen_of(page, loc))
        };
        let bookmarks = state.bookmarks.iter().map(|b| {
            let page = screen(b.page, b.loc.as_deref());
            // A caption that is only a page number follows the screen.
            let text =
                if epub.is_some() && b.label == numbered(b.page) { numbered(page.into()) } else { b.label.clone() };
            Mark { id: b.id.clone(), page, text }
        });
        let notes = state.notes.iter().map(|n| Mark {
            id: n.id.clone(),
            page: screen(n.page, n.loc.as_deref()),
            text: n.text.clone(),
        });
        (bookmarks.collect(), notes.collect())
    }

    fn marks_changed(self: &Rc<Self>) {
        self.update_bar();
        self.panels.marks_changed(self);
    }

    /* ─── The book's text ─────────────────────────────────────────────────────────────────────────────────────── */

    /// How many parts the text comes in: a PDF's pages, an EPUB's chapters.
    fn units(&self) -> u32 {
        match self.source() {
            Some(Source::Pdf(pdf)) => pdf.num_pages,
            Some(Source::Epub(epub)) => epub.chapters(),
            None => 0,
        }
    }

    async fn unit_text(self: &Rc<Self>, unit: u32) -> Rc<String> {
        if let Some(text) = self.ui.borrow().texts.get(&unit) {
            return text.clone();
        }
        let text = Rc::new(match self.source() {
            Some(Source::Pdf(pdf)) => pdf.text(unit).await,
            Some(Source::Epub(epub)) => epub.text(unit - 1).await,
            None => String::new(),
        });
        self.ui.borrow_mut().texts.insert(unit, text.clone());
        text
    }

    /// The part the page on show belongs to.
    fn current_unit(&self) -> u32 {
        let page = self.ui.borrow().shown.page;
        match self.source() {
            Some(Source::Epub(epub)) => epub.pages.section_of(page).index + 1,
            _ => page.max(1),
        }
    }

    fn page_of_unit(&self, unit: u32) -> u32 {
        match self.source() {
            Some(Source::Epub(epub)) => epub.pages.screen_of_section(unit.saturating_sub(1)),
            _ => unit,
        }
    }

    /* ─── What surrounds the book ─────────────────────────────────────────────────────────────────────────────── */

    fn dress(&self) {
        let chosen = self.ui.borrow().look.clone();
        dom::set_attr(&self.root, "data-around", (chosen.around != "site").then_some(chosen.around.as_str()));
        if let Some(face) = self.faces.iter().find(|f| f.id == chosen.font) {
            link_face(&face.sheet);
        }
        self.text.dress(&chosen, &self.faces);
    }

    fn surround(&self) {
        panels::surround(self);
    }

    /* ─── Keys, fullscreen, sizes ─────────────────────────────────────────────────────────────────────────────── */

    fn fullscreen(&self) {
        if document().fullscreen_element().is_some() {
            document().exit_fullscreen();
        } else {
            // The browser's policy may refuse.
            let _ = self.root.request_fullscreen();
        }
    }

    fn set_zoom(self: &Rc<Self>, zoom: f64) {
        let zoom = ((zoom * 10.0).round() / 10.0).clamp(0.8, 1.5);
        self.ui.borrow_mut().zoom = zoom;
        if let Some(book) = self.book() {
            book.set_zoom(zoom);
        }
        if let Ok(Some(viewport)) = self.stage.query_selector(".lib-reader__viewport") {
            let _ = viewport.class_list().toggle_with_force("is-fit", zoom <= 1.0);
        }
        self.update_bar();
    }

    fn wire(self: &Rc<Self>) {
        let reader = self.clone();
        listen(&window(), "keydown", false, move |event| {
            let key: KeyboardEvent = event.unchecked_into();
            if !reader.root.is_connected() || reader.source().is_none() {
                return;
            }
            let target = key.target().and_then(|t| t.dyn_into::<Element>().ok());
            let inside = target.as_ref().is_some_and(|t| reader.root.contains(Some(t)));
            let code = key.key().to_lowercase();
            // Mod+F finds in the book only while focus is inside the reader; elsewhere the browser keeps it.
            if (key.ctrl_key() || key.meta_key()) && !key.alt_key() && !key.shift_key() && code == "f" {
                let search = target.as_ref().is_some_and(|t| t.closest("[role=search]").ok().flatten().is_some());
                if inside && (search || !book::blocked(key.target())) {
                    key.prevent_default();
                    reader.open_find();
                }
                return;
            }
            if code == "escape" && reader.escape() {
                return key.prevent_default();
            }
            if key.default_prevented()
                || key.meta_key()
                || key.ctrl_key()
                || key.alt_key()
                || book::blocked(key.target())
            {
                return;
            }
            match code.as_str() {
                "b" => {
                    key.prevent_default();
                    reader.bookmark();
                }
                "f" => {
                    key.prevent_default();
                    reader.fullscreen();
                }
                _ => {}
            }
        });
        // The book is let go when the page is: pdf.js holds the file in a worker that outlives the page's own code.
        let reader = self.clone();
        listen(&window(), "pagehide", false, move |event| {
            if !js::get(&event, "persisted").is_truthy() {
                match reader.source() {
                    Some(Source::Pdf(pdf)) => pdf.destroy(),
                    Some(Source::Epub(epub)) => epub.destroy(),
                    None => {}
                }
            }
        });
        let reader = self.clone();
        listen(&document(), "fullscreenchange", false, move |_| reader.update_bar());
        let reader = self.clone();
        listen(&window(), "resize", false, move |_| {
            if let (Some(book), Some(source)) = (reader.book(), reader.source()) {
                let aspect = match source {
                    Source::Pdf(pdf) => pdf.aspect,
                    Source::Epub(_) => epub::PAGE_ASPECT,
                };
                book.set_single(reader.single(aspect));
            }
            let narrow = compact();
            let changed = std::mem::replace(&mut reader.ui.borrow_mut().compact, narrow) != narrow;
            if changed && reader.source().is_some() {
                reader.build_bar();
            }
        });
    }

    fn open_find(self: &Rc<Self>) {
        self.panels.close_menu();
        self.find.open(self);
        self.update_bar();
    }

    /// Closes what Escape closes, the nearest first.
    fn escape(self: &Rc<Self>) -> bool {
        if self.panels.close_menu() || self.panels.close_details() {
            return true;
        }
        if self.find.close(self) {
            self.update_bar();
            return true;
        }
        false
    }
}

struct Mark {
    id: String,
    page: u32,
    text: String,
}

/// "Page 40", a bookmark's caption where no chapter names it.
fn numbered(page: i64) -> String {
    use_t("c-library").with("page-n", "Page {{page}}", &[("page", &page)]).into_owned()
}

/// Links a face's stylesheet once (`ensureFontSheet`); the site's own declares the default.
fn link_face(href: &str) {
    let linked = document().query_selector(&format!("link[rel=stylesheet][href=\"{href}\"]"));
    if href.is_empty() || linked.ok().flatten().is_some() {
        return;
    }
    if let (Ok(link), Some(head)) = (document().create_element("link"), document().head()) {
        let _ = link.set_attribute("rel", "stylesheet");
        let _ = link.set_attribute("href", href);
        let _ = head.append_child(&link);
    }
}
