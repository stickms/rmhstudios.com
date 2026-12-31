//! An EPUB as the same open book (`lib/library/epub-raster.ts`): epub-ts lays a section out in a hidden frame, each
//! screen of it is drawn to a picture, one at a time, nearest the reader first. A page here is a screen; what is saved
//! is the place behind it (`EpubPages`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement};

use super::book::Pages;
use super::gl::PageImage;
use super::idb;
use super::js::{self, Res};
use super::measure::{Measure, NavEntry, measure, nav_entries};
use super::snapshot::{FACES, LOOK, Picture, SHEETS, Snapshot};
use crate::browser::dom::{self, all};
use crate::calc::reader::look::{Look, book_css, face_rules};
use crate::calc::reader::pages::{EpubPages, Layout};

const PAGE_HEIGHT: f64 = 1180.0;
pub const PAGE_ASPECT: f64 = 0.64;
const SNAP_SCALE: f64 = 1.6;
const CACHE: usize = 10;
const PRUNE: u32 = 12;
const LOCATION_CHARS: u32 = 1200;
/// The measured pages, kept on the device in React's own database and keys, so a book measured by either is not
/// measured again. Raise the version when the measuring changes.
const DB: &str = "rmh-library-layout";
const STORE: &str = "layouts";
const VERSION: u32 = 2;
const KEEP: u32 = 40;

/// A face the reader may set a book in, as the page names it.
#[derive(Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Face {
    pub id: String,
    pub label: String,
    pub family: String,
    pub kind: String,
    pub sheet: String,
}

#[derive(Clone)]
struct Style {
    look: Look,
    css: String,
    faces: String,
}

/// The face's own stylesheet with full addresses, as a section has none to resolve them against.
async fn face(face: &Face) -> Res<(String, String)> {
    let base = window().location().href()?;
    let absolute = |url: &str, base: &str| {
        web_sys::Url::new_with_base(url, base).map_or_else(|_| url.to_owned(), |u| u.href())
    };
    let sheet = absolute(&face.sheet, &base);
    let init = js::object(&[("headers", js::object(&[("accept", "text/css".into())]))]);
    let answer = js::call_wait(window().unchecked_ref(), "fetch", &[sheet.as_str().into(), init]).await?;
    if !js::get(&answer, "ok").is_truthy() {
        return Err("no font".into());
    }
    let text = js::call_wait(&answer, "text", &[]).await?.as_string().unwrap_or_default();
    let css = face_rules(&text)
        .map(|rule| {
            let mut out = String::new();
            let mut rest = rule;
            while let Some(at) = rest.find("url(") {
                let Some(end) = rest[at..].find(')') else { break };
                let url = rest[at + 4..at + end].trim_matches(|c| c == '\'' || c == '"');
                out.push_str(&rest[..at]);
                out.push_str("url('");
                out.push_str(&absolute(url, &sheet));
                out.push_str("')");
                rest = &rest[at + end + 1..];
            }
            out.push_str(rest);
            out
        })
        .collect::<Vec<_>>()
        .join("\n");
    let generic = if face.kind == "serif" { "serif" } else { "sans-serif" };
    Ok((css, format!("'{}', {generic}", face.family)))
}

async fn style(look: &Look, faces: &[Face]) -> Res<Style> {
    let (font_css, family) = match faces.iter().find(|f| f.id == look.font) {
        Some(chosen) => {
            let (css, family) = face(chosen).await?;
            (css, Some(family))
        }
        None => (String::new(), None),
    };
    Ok(Style { look: look.clone(), css: book_css(look, family.as_deref()), faces: font_css })
}

/// Written into a section that has been read and not yet laid out.
fn style_section(doc: &JsValue, style: &Style) {
    let head = js::call(doc, "querySelector", &["head".into()]).ok().filter(JsValue::is_object);
    let head = head.unwrap_or_else(|| js::get(doc, "documentElement"));
    for (css, mark) in [(&style.faces, FACES), (&style.css, LOOK)] {
        if css.is_empty() {
            continue;
        }
        let Ok(element) = js::call(doc, "createElementNS", &["http://www.w3.org/1999/xhtml".into(), "style".into()])
        else {
            continue;
        };
        let element: Element = element.unchecked_into();
        let _ = element.set_attribute(mark, "");
        element.set_text_content(Some(css));
        let _ = js::call(&head, "append", &[element.into()]);
    }
}

/// How wide this browser sets a line of text: another font, or version of one, breaks lines elsewhere.
fn text_width() -> String {
    let measure = || -> Res<String> {
        let canvas: JsValue = document().create_element("canvas")?.into();
        let context = js::call(&canvas, "getContext", &["2d".into()])?;
        let mut widths = Vec::new();
        for font in ["serif", "sans-serif", "monospace"] {
            js::set(&context, "font", format!("100px {font}"));
            let size = js::call(&context, "measureText", &["The quick brown fox, 1234567890".into()])?;
            let width = js_sys::Number::from(js::number(&size, "width")).to_fixed(2);
            widths.push(width.map(String::from).unwrap_or_default());
        }
        Ok(widths.join("/"))
    };
    measure().unwrap_or_default()
}

fn layout_key(bytes: f64, width: u32, height: u32, part: &str) -> String {
    let agent = window().navigator().user_agent().unwrap_or_default();
    [
        VERSION.to_string(),
        dom::number(bytes),
        format!("{width}x{height}"),
        part.to_owned(),
        dom::number(window().device_pixel_ratio()),
        text_width(),
        agent,
    ]
    .join("|")
}

async fn read_layout(slug: &str, key: &str) -> Option<Layout> {
    let db = idb::open(DB, STORE, Some("at")).await.ok()?;
    let row = idb::read(&db, STORE, slug).await;
    let _ = js::call(&db, "close", &[]);
    let row = row.ok().filter(|r| r.is_object() && js::string(r, "key") == key)?;
    let text = js_sys::JSON::stringify(&js::get(&row, "layout")).ok()?.as_string()?;
    serde_json::from_str(&text).ok()
}

async fn write_layout(slug: String, key: String, layout: Layout) {
    let Ok(db) = idb::open(DB, STORE, Some("at")).await else { return };
    if let Some(layout) = serde_json::to_string(&layout).ok().and_then(|t| js_sys::JSON::parse(&t).ok()) {
        let row = js::object(&[
            ("slug", slug.into()),
            ("key", key.into()),
            ("at", js::now().into()),
            ("layout", layout),
        ]);
        if idb::put(&db, STORE, &row).await.is_ok() {
            let _ = idb::trim(&db, STORE, "at", KEEP).await;
        }
    }
    let _ = js::call(&db, "close", &[]);
}

#[derive(Default)]
struct Queue {
    /// Least recently used first: page, the colours' era, picture.
    cache: Vec<(u32, u32, Rc<PageImage>)>,
    jobs: Vec<u32>,
    drawing: Option<u32>,
    focus: u32,
}

pub struct Epub {
    lib_book: JsValue,
    rendition: JsValue,
    host: HtmlElement,
    pub pages: EpubPages,
    /// The book's own contents: title, screen and depth.
    pub toc: Vec<(String, u32, u32)>,
    style: Rc<RefCell<Style>>,
    queue: RefCell<Queue>,
    snapshot: Snapshot,
    width: u32,
    height: u32,
    /// Raised by a change of colours, so a page drawn before it is known to be old.
    era: Cell<u32>,
    restyled: Cell<bool>,
    gone: Cell<bool>,
    changed: Rc<dyn Fn()>,
}

impl Epub {
    /// Opens `file` (an `ArrayBuffer`) set as `look` says.
    pub async fn open(
        lib: &JsValue,
        file: &JsValue,
        slug: &str,
        look: &Look,
        faces: &[Face],
        changed: Rc<dyn Fn()>,
    ) -> Res<Rc<Self>> {
        let module = js::call_wait(lib, "epub", &[]).await?;
        // Larger text is a smaller page drawn larger, so everything on it grows by the same amount.
        let width = ((PAGE_HEIGHT * PAGE_ASPECT).round() / look.size).round() as u32;
        let height = (PAGE_HEIGHT / look.size).round() as u32;
        let style = Rc::new(RefCell::new(style(look, faces).await?));
        let host: HtmlElement = document().create_element("div")?.unchecked_into();
        let (background, _) = look.colors();
        let _ = host.set_attribute(
            "style",
            &format!(
                "position:fixed;left:-10000px;top:0;width:{width}px;height:{height}px;overflow:hidden;background:{background};z-index:-1;pointer-events:none"
            ),
        );
        let _ = host.set_attribute("aria-hidden", "true");
        document().body().ok_or(JsValue::NULL)?.append_child(&host)?;
        match Self::prepare(&module, file, slug, look, style, &host, width, height, changed).await {
            Ok(epub) => Ok(epub),
            Err(error) => {
                host.remove();
                Err(error)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn prepare(
        module: &JsValue,
        file: &JsValue,
        slug: &str,
        look: &Look,
        style: Rc<RefCell<Style>>,
        host: &HtmlElement,
        width: u32,
        height: u32,
        changed: Rc<dyn Fn()>,
    ) -> Res<Rc<Self>> {
        let key = layout_key(js::number(file, "byteLength"), width, height, &look.layout_part());
        let book = js::call(module, "default", std::slice::from_ref(file))?;
        js::wait(js::get(&book, "ready")).await?;
        let hooked = style.clone();
        let hook = js::function(move |doc| {
            style_section(&doc, &hooked.borrow());
            JsValue::UNDEFINED
        });
        js::call(&js::path(&book, "spine.hooks.content"), "register", &[hook])?;
        let options = js::object(&[
            ("width", width.into()),
            ("height", height.into()),
            ("flow", "paginated".into()),
            ("spread", "none".into()),
            ("allowScriptedContent", false.into()),
        ]);
        let host_value: JsValue = host.clone().into();
        let rendition = js::call(&book, "renderTo", &[host_value.clone(), options])?;
        js::call_wait(&rendition, "display", &[]).await?;
        let nav = nav_entries(&book);
        let layout = match read_layout(slug, &key).await {
            Some(layout) if layout.contents.len() == nav.len() => layout,
            _ => {
                keep_page_numbers(&js::get(&book, "locations"))?;
                js::call_wait(&js::get(&book, "locations"), "generate", &[LOCATION_CHARS.into()]).await?;
                let measured = measure(Measure {
                    book: &book,
                    rendition: &rendition,
                    lib: module,
                    host: &host_value,
                    width,
                    height,
                    nav: &nav,
                })
                .await?;
                spawn_local(write_layout(slug.to_owned(), key, measured.clone()));
                measured
            }
        };
        let pages = EpubPages::new(layout);
        let toc = nav
            .iter()
            .enumerate()
            .map(|(i, NavEntry { title, depth, .. })| (title.clone(), pages.screen_of_contents(i), *depth))
            .collect();
        Ok(Rc::new(Self {
            lib_book: book,
            rendition,
            host: host.clone(),
            pages,
            toc,
            style,
            queue: RefCell::default(),
            snapshot: Snapshot::default(),
            width,
            height,
            era: Cell::new(0),
            restyled: Cell::new(false),
            gone: Cell::new(false),
            changed,
        }))
    }

    pub fn chapters(&self) -> u32 {
        let length = js::path(&self.lib_book, "spine.length").as_f64();
        length.unwrap_or_else(|| js::path(&self.lib_book, "spine.spineItems.length").as_f64().unwrap_or(0.0)) as u32
    }

    /// One chapter's plain text: block elements as paragraphs.
    pub async fn text(&self, index: u32) -> String {
        const BLOCKS: &str = "p,h1,h2,h3,h4,h5,h6,li,blockquote,pre,figcaption,dd,dt";
        let Ok(section) = js::call(&js::get(&self.lib_book, "spine"), "get", &[index.into()]) else {
            return String::new();
        };
        if !section.is_object() {
            return String::new();
        }
        let read = async {
            let load = js::call(&js::get(&self.lib_book, "load"), "bind", std::slice::from_ref(&self.lib_book))?;
            js::call_wait(&section, "load", &[load]).await
        };
        let Some(root) = read.await.ok().filter(JsValue::is_object) else { return String::new() };
        let root: Element = root.unchecked_into();
        let paragraphs: Vec<String> = all::<Element>(&root, BLOCKS)
            .iter()
            // Leaf blocks only, so a quoted paragraph is not read twice.
            .filter(|el| el.query_selector(BLOCKS).ok().flatten().is_none())
            .map(|el| el.text_content().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|text| !text.is_empty())
            .collect();
        if !paragraphs.is_empty() {
            return paragraphs.join("\n\n");
        }
        let own: Element = match root.clone_node_with_deep(true) {
            Ok(own) => own.unchecked_into(),
            Err(_) => return String::new(),
        };
        for el in all::<Element>(&own, SHEETS) {
            el.remove();
        }
        let text = own.text_content().unwrap_or_default();
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            let c = if c == '\t' { ' ' } else { c };
            if !(c == ' ' && out.ends_with(' ')) {
                out.push(c);
            }
        }
        out.trim().to_owned()
    }

    pub fn focus(&self, page: u32) {
        self.queue.borrow_mut().focus = page;
    }

    /// Whether `look` breaks lines where this one does. If not, the book has to be opened again.
    pub fn same_layout(&self, look: &Look) -> bool {
        look.layout_part() == self.style.borrow().look.layout_part()
    }

    /// Other colours on the same pages. The old ones stay on show until each is drawn again.
    pub async fn recolor(self: &Rc<Self>, look: &Look, faces: &[Face]) {
        {
            let was = &self.style.borrow().look;
            if was.colors() == look.colors() && (was.theme == "original") == (look.theme == "original") {
                return;
            }
        }
        let Ok(next) = style(look, faces).await else { return };
        if self.gone.get() {
            return;
        }
        *self.style.borrow_mut() = next;
        self.era.set(self.era.get() + 1);
        self.restyled.set(true);
        let _ = self.host.style().set_property("background", &look.colors().0);
        let held: Vec<u32> = self.queue.borrow().cache.iter().map(|e| e.0).collect();
        for n in held {
            self.want(n);
        }
    }

    fn want(self: &Rc<Self>, n: u32) {
        if self.gone.get() || n < 1 || n > self.pages.num_pages {
            return;
        }
        {
            let mut q = self.queue.borrow_mut();
            let fresh = q.cache.iter().any(|e| e.0 == n && e.1 == self.era.get());
            if fresh || q.drawing == Some(n) || q.jobs.contains(&n) {
                return;
            }
            q.jobs.push(n);
        }
        self.pump();
    }

    fn pump(self: &Rc<Self>) {
        let n = {
            let mut q = self.queue.borrow_mut();
            if self.gone.get() || q.drawing.is_some() {
                return;
            }
            let focus = q.focus.max(1);
            q.jobs.retain(|n| n.abs_diff(focus) <= PRUNE);
            let best = q.jobs.iter().enumerate().min_by_key(|(_, n)| n.abs_diff(focus));
            let Some((at, _)) = best else { return };
            let n = q.jobs.remove(at);
            q.drawing = Some(n);
            n
        };
        let epub = self.clone();
        spawn_local(async move {
            let again = epub.raster(n).await.unwrap_or(false);
            epub.queue.borrow_mut().drawing = None;
            if again {
                epub.want(n);
            }
            epub.pump();
        });
    }

    /// Moves the section on screen to one of its screens, counted from 0 in the reading direction.
    fn show_screen(&self, at: u32) -> Res<()> {
        let manager = js::get(&self.rendition, "manager");
        let settings = js::get(&manager, "settings");
        let at = f64::from(at);
        let delta = js::path(&manager, "layout.delta").as_f64().unwrap_or_default();
        let to = |x: f64, y: f64| js::call(&manager, "scrollTo", &[x.into(), y.into(), true.into()]).map(drop);
        if js::string(&settings, "axis") == "vertical" {
            return to(0.0, at * js::path(&manager, "layout.height").as_f64().unwrap_or_default());
        }
        if js::string(&settings, "direction") != "rtl" {
            return to(at * delta, 0.0);
        }
        // Browsers count a right-to-left box's scroll down from zero; the library knows the older way round too.
        let from_start = js::string(&settings, "rtlScrollType") == "default";
        let width = js::path(&manager, "container.scrollWidth").as_f64().unwrap_or_default();
        to(if from_start { width - (at + 1.0) * delta } else { -at * delta }, 0.0)
    }

    /// Draws a page into the cache. True when the colours changed meanwhile, so it goes round again.
    async fn raster(&self, n: u32) -> Res<bool> {
        if self.restyled.replace(false) {
            // The sections written in the old colours are let go, so the next one shown is written again.
            js::call(&self.rendition, "clear", &[])?;
            for section in js_sys::Array::from(&js::path(&self.lib_book, "spine.spineItems")).iter() {
                let _ = js::call(&section, "unload", &[]);
            }
            self.snapshot.forget();
        }
        let era = self.era.get();
        let spot = self.pages.section_of(n);
        js::call_wait(&self.rendition, "display", &[spot.index.into()]).await?;
        if self.gone.get() {
            return Ok(false);
        }
        self.show_screen(spot.at)?;
        // The frame lays out and its fonts settle before the picture.
        js::frame().await;
        js::frame().await;
        let frame = self.host.query_selector("iframe").ok().flatten();
        if let Some(frame) = frame {
            js::wait(js::path(&frame, "contentDocument.fonts.ready")).await?;
        }
        if self.gone.get() {
            return Ok(false);
        }
        let stage = js::path(&self.rendition, "manager.container");
        let (background, _) = self.style.borrow().look.colors();
        let picture = Picture {
            width: self.width,
            height: self.height,
            background: &background,
            scale: SNAP_SCALE * (PAGE_HEIGHT * PAGE_ASPECT).round() / f64::from(self.width),
        };
        let canvas = self.snapshot.draw(&stage, picture).await?;
        if self.gone.get() {
            return Ok(false);
        }
        if era != self.era.get() {
            return Ok(true);
        }
        {
            let mut q = self.queue.borrow_mut();
            q.cache.retain(|e| e.0 != n);
            q.cache.push((n, era, PageImage::new(canvas, Vec::new())));
            let over = q.cache.len().saturating_sub(CACHE);
            q.cache.drain(..over);
        }
        (self.changed)();
        Ok(false)
    }

    pub fn destroy(&self) {
        if self.gone.replace(true) {
            return;
        }
        *self.queue.borrow_mut() = Queue::default();
        let _ = js::call(&self.rendition, "destroy", &[]);
        let _ = js::call(&self.lib_book, "destroy", &[]);
        self.host.remove();
    }
}

/// Saved places are numbers of these cuts, so the numbering must not move: a section with no text has never had one,
/// and epub-ts would give it one (`keepPageNumbers`).
fn keep_page_numbers(locations: &JsValue) -> Res<()> {
    let parse = js::get(locations, "parse");
    let own = locations.clone();
    let kept = wasm_bindgen::closure::Closure::<dyn FnMut(JsValue, JsValue, JsValue) -> JsValue>::new(
        move |contents: JsValue, base: JsValue, chars: JsValue| {
            let body = js::call(&js::get(&contents, "ownerDocument"), "querySelector", &["body".into()]);
            let words = body.is_ok_and(|b| !js::string(&b, "textContent").trim().is_empty());
            let args = js_sys::Array::of3(&contents, &base, &chars);
            words
                .then(|| js_sys::Reflect::apply(parse.unchecked_ref::<js_sys::Function>(), &own, &args).ok())
                .flatten()
                .unwrap_or_else(|| JsValue::from(js_sys::Array::new()))
        },
    );
    js::set(locations, "parse", kept.into_js_value());
    Ok(())
}

pub struct EpubSource(pub Rc<Epub>);

impl Pages for EpubSource {
    fn image(&self, n: u32) -> Option<Rc<PageImage>> {
        let mut q = self.0.queue.borrow_mut();
        let at = q.cache.iter().position(|e| e.0 == n)?;
        let entry = q.cache.remove(at);
        let image = entry.2.clone();
        q.cache.push(entry);
        Some(image)
    }

    fn ensure(&self, n: u32) {
        self.0.want(n);
    }
}
