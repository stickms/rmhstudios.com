//! Highlights and notes (`useHighlightKit.tsx`, `HighlightsSection.tsx`, `HighlightEditor.tsx`), the reading clock and
//! its line. Everything about where words are is the widget's; this asks the API and draws. An article has one text; a
//! book has one for each page or chapter (its `unit`), shown in the reader's text view a part at a time.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlTextAreaElement, MouseEvent};

use super::super::dom::{self, esc, find, set_attr, set_style};
use super::super::{api, listen as hear, when_idle};
use super::{Story, Tools, cards};
use crate::address::{href, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button::{DEFAULT, DEFAULT_SM, GHOST_ICON_SM, GHOST_SM};
use crate::ui::history::{switch_class, thumb_class};

const NOTE_MAX: &str = "2000";
const EXACT_MAX: usize = 2000;
/// A passage needs this many readers before it is shown (`MIN_READERS_TO_SHOW`).
const MIN_READERS: usize = 3;
const FIELD: &str = "flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2 text-base sm:text-sm \
    text-site-text placeholder:text-site-text-muted";

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Highlight {
    id: String,
    unit: String,
    exact: String,
    prefix: String,
    suffix: String,
    start: usize,
    end: usize,
    note: Option<String>,
    is_public: bool,
}

#[derive(Deserialize)]
struct Author {
    id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
struct Public {
    #[serde(flatten)]
    at: Highlight,
    author: Author,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Bundle {
    signed_in: bool,
    mine: Vec<Highlight>,
    public_notes: Vec<Public>,
    popular: Vec<Value>,
    glossary: Vec<Value>,
}

#[derive(Deserialize, Clone, Copy)]
struct Place {
    start: usize,
    end: usize,
}

#[derive(Deserialize)]
struct Found {
    id: String,
    start: usize,
    end: usize,
}

#[derive(Deserialize, Default)]
struct Painted {
    found: Vec<Found>,
    lost: Vec<String>,
    popular: usize,
    paints: bool,
}

#[derive(Deserialize, Clone, Copy)]
struct Chosen {
    start: usize,
    end: usize,
    top: f64,
    left: f64,
    bottom: f64,
}

#[derive(Deserialize)]
struct Saved {
    highlight: Highlight,
}

pub struct Kit {
    tools: Tools,
    /// "news", "blog" or "library".
    kind: &'static str,
    slug: String,
    title: String,
    /// The part on screen; '' for an article.
    unit: RefCell<String>,
    article: RefCell<Element>,
    /// Under the article: the reading time, then the list.
    under: RefCell<Element>,
    bundle: RefCell<Option<Bundle>>,
    painted: RefCell<Painted>,
    chosen: Cell<Option<Chosen>>,
    bar: RefCell<Option<Element>>,
    pending: Cell<Option<TimeoutHandle>>,
    all: Cell<bool>,
    seconds: Cell<Option<f64>>,
    clock: RefCell<Option<js_sys::Function>>,
}

fn new(tools: &Tools, kind: &'static str, slug: String, title: String, article: Element, under: Element) -> Rc<Kit> {
    under.set_inner_html(r#"<div data-time=""></div><div data-list=""></div>"#);
    Rc::new(Kit {
        tools: tools.clone(),
        kind,
        slug,
        title,
        unit: RefCell::default(),
        article: RefCell::new(article),
        under: RefCell::new(under),
        bundle: RefCell::default(),
        painted: RefCell::default(),
        chosen: Cell::new(None),
        bar: RefCell::default(),
        pending: Cell::new(None),
        all: Cell::new(false),
        seconds: Cell::new(None),
        clock: RefCell::default(),
    })
}

pub(super) fn attach(story: &Story, tools: &Tools) {
    let Some(under) = find::<Element>(&story.holder, "[data-reading-tools]") else { return };
    let kit = new(tools, story.kind, story.slug.clone(), story.title.clone(), story.article.clone(), under);
    // Once the page is read: none of this is on the first paint.
    when_idle(move || {
        let this = kit.clone();
        load(kit.clone(), move || {
            wire_page(&this);
            wire_view(&this);
            repaint(&this);
            if this.bundle.borrow().as_ref().is_some_and(|b| b.signed_in) {
                reading_time(this.clone(), true);
            }
        });
    });
}

/// A book's, for as long as the reader is open. It has no text until [`view`] gives it one; [`load`] asks for what
/// the account holds of the book, and `loaded` then fills the part on screen.
pub fn library(tools: &Tools, slug: &str, title: &str, loaded: impl FnOnce() + 'static) -> Rc<Kit> {
    let nowhere = || document().create_element("div").expect("a div");
    let kit = new(tools, "library", slug.to_owned(), title.to_owned(), nowhere(), nowhere());
    wire_page(&kit);
    load(kit.clone(), loaded);
    kit
}

/// A text view has opened: `body` holds its words and `under` the list.
pub fn view(kit: &Rc<Kit>, body: &Element, under: &Element) {
    under.set_inner_html(r#"<div data-list=""></div>"#);
    *kit.article.borrow_mut() = body.clone();
    *kit.under.borrow_mut() = under.clone();
    wire_view(kit);
}

/// The words of part `unit` are on screen: they are indexed, their marks painted and the list drawn.
pub fn show(kit: &Kit, unit: &str) {
    *kit.unit.borrow_mut() = unit.to_owned();
    let body = kit.article.borrow().clone();
    kit.tools.call("open", &[body.into(), unit.into()]);
    repaint(kit);
}

/// No words are on screen (loading, a scanned page, the view closed).
pub fn hide(kit: &Kit) {
    kit.chosen.set(None);
    kit.no_bar();
    kit.tools.call("clear", &[]);
    if let Some(list) = find::<Element>(&kit.under.borrow(), "[data-list]") {
        list.set_inner_html("");
    }
}

impl Kit {
    /// The glossary's terms as JSON, for the widget to link in the part's text.
    pub fn glossary(&self) -> String {
        let bundle = self.bundle.borrow();
        bundle.as_ref().map_or_else(|| "[]".to_owned(), |b| serde_json::to_string(&b.glossary).unwrap_or_default())
    }
}

fn load(kit: Rc<Kit>, then: impl FnOnce() + 'static) {
    spawn_local(async move {
        let path = href("/api/reading/doc", &[("kind", Some(kit.kind)), ("key", Some(&kit.slug))]);
        // A failed read leaves the text as it is, as React's does.
        let Ok(bundle) = api::get::<Bundle>(&path).await else { return };
        *kit.bundle.borrow_mut() = Some(bundle);
        then();
    });
}

fn wire_page(kit: &Rc<Kit>) {
    let this = kit.clone();
    hear(&document(), "selectionchange", false, move |_| {
        if let Some(wait) = this.pending.take() {
            wait.clear();
        }
        let again = this.clone();
        let wait = set_timeout_with_handle(move || selected(&again), Duration::from_millis(140));
        this.pending.set(wait.ok());
    });
    let this = kit.clone();
    hear(&window(), "pagehide", false, move |_| {
        this.no_bar();
        if let Some(stop) = this.clock.borrow_mut().take() {
            let _ = stop.call0(&JsValue::NULL);
        }
    });
    if kit.kind == "library" {
        return;
    }
    let this = kit.clone();
    hear(&window(), "pageshow", false, move |event| {
        // Back to the page as it was left: its marks and its clock went with the leaving.
        if super::super::field(&event, "persisted").is_truthy() {
            repaint(&this);
            if this.bundle.borrow().as_ref().is_some_and(|b| b.signed_in) {
                reading_time(this.clone(), true);
            }
        }
    });
}

fn wire_view(kit: &Rc<Kit>) {
    let this = kit.clone();
    let article = kit.article.borrow().clone();
    hear(&article, "click", false, move |event| pressed_text(&this, event.unchecked_ref()));
    let this = kit.clone();
    hear(&kit.under.borrow(), "click", false, move |event| {
        let Some(act) = dom::act(&event) else { return };
        section_press(&this, &act);
    });
}

/// The member's time on this article, and the clock that adds to it while tracking is on (`useReadingClock`).
fn reading_time(kit: Rc<Kit>, start: bool) {
    spawn_local(async move {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Prefs {
            track_time: bool,
            doc_seconds: Option<f64>,
        }
        let path = href("/api/reading/time/prefs", &[("kind", Some(kit.kind)), ("key", Some(&kit.slug))]);
        let Ok(prefs) = api::get::<Prefs>(&path).await else { return };
        if !prefs.track_time {
            return;
        }
        kit.seconds.set(prefs.doc_seconds);
        time_line(&kit);
        if start && kit.clock.borrow().is_none() {
            let this = kit.clone();
            let recorded = Closure::<dyn FnMut()>::new(move || reading_time(this.clone(), false)).into_js_value();
            let stop = kit.tools.call("clock", &[kit.slug.as_str().into(), recorded, kit.kind.into()]);
            *kit.clock.borrow_mut() = stop.dyn_into().ok();
        }
    });
}

fn time_line(kit: &Kit) {
    let (Some(host), Some(seconds)) = (find::<Element>(&kit.under.borrow(), "[data-time]"), kit.seconds.get()) else {
        return;
    };
    // `minutesOf`: whole minutes, at least one once anything was read.
    let minutes = if seconds <= 0.0 { 0 } else { (seconds / 60.0).round().max(1.0) as usize };
    let words = use_t("reading-time").count(
        "doc-line",
        "You've read this for {{count}} minute",
        "You've read this for {{count}} minutes",
        minutes,
    );
    host.set_inner_html(&[r#"<p class="t-meta mt-6 arrive">"#, &esc(&words), "</p>"].concat());
}

/// Paints again and draws the list: after the data came or changed.
fn repaint(kit: &Kit) {
    {
        let bundle = kit.bundle.borrow();
        let Some(bundle) = bundle.as_ref() else { return };
        let mine = serde_json::to_string(&bundle.mine).unwrap_or_default();
        let popular = serde_json::to_string(&bundle.popular).unwrap_or_default();
        *kit.painted.borrow_mut() = kit.tools.read("paint", &[mine.into(), popular.into()]).unwrap_or_default();
    }
    draw(kit);
}

fn avatar(author: &Author, name: &str) -> String {
    match author.image.as_deref().filter(|i| !i.is_empty()) {
        Some(image) => [
            r#"<img data-slot="avatar" alt="" loading="lazy" width="24" height="24" class="size-6 shrink-0 rounded-full object-cover" src=""#,
            &esc(image),
            "\">",
        ]
        .concat(),
        None => [
            r#"<span aria-hidden="true" class="flex size-6 shrink-0 items-center justify-center rounded-full bg-site-bg-subtle text-xs">"#,
            &esc(&name.chars().next().map(String::from).unwrap_or_default()),
            "</span>",
        ]
        .concat(),
    }
}

fn icon_button(act: &str, label: &str, icon: Icon) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class=""#,
        GHOST_ICON_SM,
        r#"" data-act=""#,
        &esc(act),
        r#"" aria-label=""#,
        &esc(label),
        r#"" title=""#,
        &esc(label),
        "\">",
        &markup(icon, ""),
        "</button>",
    ]
    .concat()
}

fn words(variant: &str, class: &str, act: &str, icon: Option<Icon>, label: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant,
        r#"" data-size="sm" class=""#,
        class,
        r#"" data-act=""#,
        &esc(act),
        "\">",
        &icon.map(|icon| markup(icon, "")).unwrap_or_default(),
        &esc(label),
        "</button>",
    ]
    .concat()
}

fn quoted(highlight: &Highlight) -> String {
    let note = highlight
        .note
        .as_deref()
        .filter(|n| !n.is_empty())
        .map(|note| [r#"<span class="mt-0.5 block text-site-text-muted">"#, &esc(note), "</span>"].concat());
    [r#"<span class="line-clamp-2 text-site-text">“"#, &esc(&highlight.exact), "”</span>", &note.unwrap_or_default()]
        .concat()
}

fn draw(kit: &Kit) {
    let Some(host) = find::<Element>(&kit.under.borrow(), "[data-list]") else { return };
    let bundle = kit.bundle.borrow();
    let Some(bundle) = bundle.as_ref() else { return };
    let painted = kit.painted.borrow();
    let t = use_t("f-reading");
    let mine = |id: &str| bundle.mine.iter().find(|h| h.id == id);
    let unit = kit.unit.borrow();
    let notes: Vec<&Public> = bundle.public_notes.iter().filter(|n| n.at.unit == *unit).collect();
    let idle = kit.chosen.get().is_none();

    let mut html = [
        r#"<section data-rf-skip="" aria-label=""#,
        &esc(t.s("highlights-section", "Highlights and notes")),
        r#"" class="rule-section mt-10 space-y-5 text-sm arrive"><div class="flex flex-wrap items-center justify-between gap-2"><h2 class="flex items-center gap-2 font-display text-lg font-semibold text-site-text">"#,
        &markup(Icon::Highlighter, "size-4 text-site-accent"),
        &esc(t.s("highlights-heading", "Highlights and notes")),
        r#"</h2><div class="flex gap-2">"#,
        &words("default", DEFAULT_SM, "highlight", None, t.s("highlight-selection", "Highlight selection")),
        &words("default", DEFAULT_SM, "note", Some(Icon::StickyNote), t.s("note-selection", "Add note")),
        "</div></div>",
    ]
    .concat();
    let muted = |words: &str| [r#"<p class="text-site-text-muted">"#, &esc(words), "</p>"].concat();
    if painted.found.is_empty() && painted.lost.is_empty() && notes.is_empty() {
        html += &muted(if bundle.signed_in {
            t.s(
                "highlights-empty",
                "Select any passage to highlight it or attach a note. Only you see them unless you make a note public.",
            )
        } else {
            t.s("highlights-signed-out", "Sign in to highlight passages and keep notes.")
        });
    }
    if !painted.paints && !painted.found.is_empty() {
        html += &muted(
            t.s("no-paint", "This browser cannot draw highlights on the page, so they are listed here instead."),
        )
        .replacen("<p ", r#"<p role="note" "#, 1);
    }
    if !painted.found.is_empty() {
        html += r#"<ul class="space-y-2">"#;
        let shown = if kit.all.get() { painted.found.len() } else { 5 };
        for found in painted.found.iter().take(shown) {
            let Some(highlight) = mine(&found.id) else { continue };
            let (privacy, icon) = if highlight.is_public {
                (t.s("public", "Public"), Icon::Globe)
            } else {
                (t.s("private", "Private"), Icon::Lock)
            };
            html += &[
                r#"<li class="flex items-start gap-2"><button type="button" class="min-w-0 flex-1 rounded-site-sm px-2 py-1 text-start hover:bg-site-surface-hover focus-visible:ring-2 focus-visible:ring-site-accent" data-act="go:"#,
                &esc(&found.id),
                "\">",
                &quoted(highlight),
                r#"</button><span class="mt-1.5 text-site-text-muted" title=""#,
                &esc(privacy),
                "\">",
                &markup(icon, "size-4"),
                r#"<span class="sr-only">"#,
                &esc(privacy),
                "</span></span>",
                &icon_button(&["edit:", &found.id].concat(), t.s("edit-highlight", "Edit highlight"), Icon::Pencil),
                "</li>",
            ]
            .concat();
        }
        if painted.found.len() > 5 {
            let label = if kit.all.get() {
                t.s("show-fewer", "Show fewer").into()
            } else {
                t.with("show-all-n", "Show all {{n}}", &[("n", &painted.found.len())])
            };
            html += &["<li>", &words("ghost", GHOST_SM, "more", None, &label), "</li>"].concat();
        }
        html += "</ul>";
    }
    if !painted.lost.is_empty() {
        let heading = t.count(
            "orphans-heading",
            "{{count}} highlight no longer matches the text",
            "{{count}} highlights no longer match the text",
            painted.lost.len(),
        );
        html += &[
            r#"<div class="space-y-2"><h3 class="font-semibold text-site-text">"#,
            &esc(&heading),
            "</h3>",
            &muted(t.s(
                "orphans-hint",
                "The passage was edited or removed. We list these rather than guess where they belong.",
            )),
            r#"<ul class="space-y-2">"#,
        ]
        .concat();
        for highlight in painted.lost.iter().filter_map(|id| mine(id)) {
            html += &[
                r#"<li class="flex items-start gap-2"><span class="min-w-0 flex-1 px-2 py-1">"#,
                &quoted(highlight),
                "</span>",
                &icon_button(
                    &["drop:", &highlight.id].concat(),
                    t.s("remove-highlight", "Remove highlight"),
                    Icon::Trash2,
                ),
                "</li>",
            ]
            .concat();
        }
        html += "</ul></div>";
    }
    if !notes.is_empty() {
        html += &[
            r#"<div class="space-y-2"><h3 class="font-semibold text-site-text">"#,
            &esc(t.s("public-notes", "Notes from readers")),
            r#"</h3><ul class="space-y-3">"#,
        ]
        .concat();
        let anchors: Vec<&Highlight> = notes.iter().map(|n| &n.at).collect();
        let anchors = serde_json::to_string(&anchors).unwrap_or_default();
        let places: Vec<Option<Place>> = kit.tools.read("resolve", &[anchors.into()]).unwrap_or_default();
        for (at, note) in notes.iter().enumerate() {
            let author = &note.author;
            let someone = t.s("someone", "Someone");
            let name = author.name.as_deref().or(author.handle.as_deref()).unwrap_or(someone);
            let to = author.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&author.id);
            let quote = ["“", &note.at.exact, "”"].concat();
            let passage = match places.get(at).copied().flatten() {
                Some(_) => words("ghost", GHOST_SM, &format!("note:{at}"), None, &quote).replacen(
                    "class=\"",
                    "class=\"max-w-full overflow-hidden text-ellipsis ",
                    1,
                ),
                None => [r#"<p class="line-clamp-1 text-site-text-muted">"#, &esc(&quote), "</p>"].concat(),
            };
            html += &[
                r#"<li class="flex items-start gap-2">"#,
                &avatar(author, name),
                r#"<div class="min-w-0 flex-1"><p class="text-site-text-muted"><a class="font-medium text-site-text hover:underline" href="/u/"#,
                &esc(&segment(to)),
                "\">",
                &esc(name),
                r#"</a></p><p class="text-site-text" dir="auto">"#,
                &esc(note.at.note.as_deref().unwrap_or_default()),
                "</p>",
                &passage,
                "</div></li>",
            ]
            .concat();
        }
        html += "</ul></div>";
    }
    if painted.popular > 0 {
        let legend = t.count(
            "popular-legend",
            "Dotted underlines mark passages at least {{n}} reader highlighted.",
            "Dotted underlines mark passages at least {{n}} readers highlighted.",
            MIN_READERS,
        );
        html += &muted(&legend.replace("{{n}}", &MIN_READERS.to_string()));
    }
    html += "</section>";
    host.set_inner_html(&html);
    offer(&host, idle);
}

/// The section's two buttons work while words are selected.
fn offer(host: &Element, idle: bool) {
    for act in ["highlight", "note"] {
        if let Some(button) = find::<Element>(host, &["[data-act=", act, "]"].concat()) {
            set_attr(&button, "disabled", idle.then_some(""));
        }
    }
}

impl Kit {
    fn no_bar(&self) {
        if let Some(bar) = self.bar.borrow_mut().take() {
            bar.remove();
        }
    }
}

/// The floating toolbar over a selection.
fn selected(kit: &Rc<Kit>) {
    let chosen: Option<Chosen> = kit.tools.read("selection", &[]);
    kit.chosen.set(chosen);
    kit.no_bar();
    if let Some(host) = find::<Element>(&kit.under.borrow(), "[data-list]") {
        offer(&host, chosen.is_none());
    }
    let Some(chosen) = chosen else { return };
    let t = use_t("f-reading");
    let p = use_t("passage-links");
    let html = [
        r#"<div class="rf-seltool surface-overlay" data-rf-skip="" role="toolbar" aria-label=""#,
        &esc(t.s("selection-toolbar", "Selection actions")),
        "\">",
        &words("ghost", GHOST_SM, "highlight", Some(Icon::Highlighter), t.s("highlight", "Highlight")),
        &words("ghost", GHOST_SM, "note", Some(Icon::StickyNote), t.s("add-note", "Add note")),
        &words("ghost", GHOST_SM, "copy", Some(Icon::Link2), p.s("copy-link", "Copy link to passage")),
        &words("ghost", GHOST_SM, "post", Some(Icon::MessageSquareQuote), p.s("post-passage", "Post this passage")),
        "</div>",
    ]
    .concat();
    let Some(bar) = dom::append(&html) else { return };
    let px = |value: f64| [dom::number(value), "px".to_owned()].concat();
    let wide = document().document_element().map_or(0.0, |root| f64::from(root.client_width()));
    let top = if chosen.top > 64.0 { chosen.top - 52.0 } else { chosen.bottom + 8.0 };
    set_style(&bar, "top", Some(&px(top)));
    set_style(&bar, "left", Some(&px(chosen.left.min(wide - 220.0).max(8.0))));
    // A press on it keeps the selection.
    hear(&bar, "mousedown", false, |event| event.prevent_default());
    let this = kit.clone();
    hear(&bar, "click", false, move |event| {
        let Some(act) = dom::act(&event) else { return };
        match act.as_str() {
            "highlight" => begin(&this, false),
            "note" => begin(&this, true),
            "copy" => copy_passage(&this, chosen.start, chosen.end),
            _ => post_passage(&this, chosen.start, chosen.end),
        }
    });
    *kit.bar.borrow_mut() = Some(bar);
}

fn section_press(kit: &Rc<Kit>, act: &str) {
    let (name, id) = act.split_once(':').unwrap_or((act, ""));
    let found = || kit.painted.borrow().found.iter().find(|f| f.id == id).map(|f| (f.start, f.end));
    let go = |(start, end): (usize, usize)| {
        kit.tools.call("scrollTo", &[(start as u32).into(), (end as u32).into()]);
    };
    match name {
        "highlight" => begin(kit, false),
        "note" if id.is_empty() => begin(kit, true),
        "note" => {
            let place = {
                let bundle = kit.bundle.borrow();
                let unit = kit.unit.borrow();
                let notes = bundle.as_ref().map(|b| b.public_notes.iter().filter(|n| n.at.unit == *unit));
                let note = notes.and_then(|mut n| n.nth(id.parse().unwrap_or(0)));
                let anchor = note.and_then(|n| serde_json::to_string(&[&n.at]).ok());
                anchor.and_then(|a| kit.tools.read::<Vec<Option<Place>>>("resolve", &[a.into()]))
            };
            if let Some(Some(place)) = place.and_then(|p| p.into_iter().next()) {
                go((place.start, place.end));
            }
        }
        "go" => {
            if let Some(at) = found() {
                go(at);
            }
        }
        "edit" => {
            let highlight = kit.bundle.borrow().as_ref().and_then(|b| b.mine.iter().find(|h| h.id == id).cloned());
            if let (Some(highlight), Some((start, end))) = (highlight, found()) {
                editor(kit, Editor::Saved { highlight, start, end });
            }
        }
        "drop" => {
            let (kit, id) = (kit.clone(), id.to_owned());
            spawn_local(async move {
                if remove(&kit, &id).await.is_err() {
                    toast::error(use_t("f-reading").s("highlight-failed", "Could not save that. Try again."));
                }
            });
        }
        "more" => {
            kit.all.set(!kit.all.get());
            draw(kit);
        }
        _ => {}
    }
}

/// A press on a painted highlight opens it.
fn pressed_text(kit: &Rc<Kit>, event: &MouseEvent) {
    let collapsed = window().get_selection().ok().flatten().is_none_or(|s| s.is_collapsed());
    let on_control = event
        .target()
        .and_then(|t| t.dyn_into::<Element>().ok())
        .is_some_and(|at| at.closest("a,button,[data-rf-skip]").ok().flatten().is_some());
    if !collapsed || on_control {
        return;
    }
    let point = [JsValue::from(event.client_x()), JsValue::from(event.client_y())];
    let Some(at) = kit.tools.call("offsetAt", &point).as_f64().filter(|at| *at >= 0.0) else { return };
    let at = at as usize;
    let hit = kit
        .painted
        .borrow()
        .found
        .iter()
        .find(|f| at >= f.start && at <= f.end)
        .map(|f| (f.id.clone(), f.start, f.end));
    let Some((id, start, end)) = hit else { return };
    let highlight = kit.bundle.borrow().as_ref().and_then(|b| b.mine.iter().find(|h| h.id == id).cloned());
    if let Some(highlight) = highlight {
        editor(kit, Editor::Saved { highlight, start, end });
    }
}

/// A new highlight of the selection, at once or with a note.
fn begin(kit: &Rc<Kit>, with_note: bool) {
    let Some(chosen) = kit.chosen.get() else { return };
    let t = use_t("f-reading");
    if !kit.bundle.borrow().as_ref().is_some_and(|b| b.signed_in) {
        toast::info(t.s("sign-in-to-highlight", "Sign in to save highlights and notes."));
        return;
    }
    let range = [JsValue::from(chosen.start as u32), JsValue::from(chosen.end as u32)];
    let Some(mut anchor) = kit.tools.read::<Value>("anchor", &range) else { return };
    let exact = anchor["exact"].as_str().unwrap_or_default().to_owned();
    if exact.encode_utf16().count() > EXACT_MAX {
        toast::error(t.s("selection-too-long", "That selection is too long to highlight. Select a shorter passage."));
        return;
    }
    anchor["kind"] = kit.kind.into();
    anchor["key"] = kit.slug.as_str().into();
    let unselect = || {
        if let Some(selection) = window().get_selection().ok().flatten() {
            let _ = selection.remove_all_ranges();
        }
    };
    if with_note {
        editor(kit, Editor::New { exact, anchor, start: chosen.start, end: chosen.end });
    } else {
        anchor["isPublic"] = false.into();
        anchor["passages"] = json!([]);
        let kit = kit.clone();
        spawn_local(async move {
            match create(&kit, &anchor).await {
                Ok(()) => {
                    toast::success(use_t("f-reading").s("highlight-saved", "Highlight saved."));
                }
                Err(error) => failure(&error),
            }
        });
    }
    unselect();
    kit.chosen.set(None);
    kit.no_bar();
}

fn failure(error: &api::ApiError) {
    let t = use_t("f-reading");
    if error.status == 401 {
        toast::info(t.s("sign-in-to-highlight", "Sign in to save highlights and notes."));
    } else {
        let words = t.s("highlight-failed", "Could not save that. Try again.");
        toast::error(error.message.as_deref().unwrap_or(words));
    }
}

async fn create(kit: &Kit, body: &Value) -> Result<(), api::ApiError> {
    let saved: Saved = api::send("POST", "/api/reading/highlights", body).await?;
    if let Some(bundle) = kit.bundle.borrow_mut().as_mut() {
        bundle.mine.push(saved.highlight);
    }
    repaint(kit);
    Ok(())
}

async fn update(kit: &Kit, id: &str, body: &Value) -> Result<(), api::ApiError> {
    let path = ["/api/reading/highlights/", &segment(id)].concat();
    let saved: Saved = api::send("PATCH", &path, body).await?;
    if let Some(bundle) = kit.bundle.borrow_mut().as_mut()
        && let Some(held) = bundle.mine.iter_mut().find(|h| h.id == id)
    {
        *held = saved.highlight;
    }
    repaint(kit);
    Ok(())
}

async fn remove(kit: &Kit, id: &str) -> Result<(), api::ApiError> {
    let path = ["/api/reading/highlights/", &segment(id)].concat();
    api::act::<serde::de::IgnoredAny>("DELETE", &path).await?;
    if let Some(bundle) = kit.bundle.borrow_mut().as_mut() {
        bundle.mine.retain(|h| h.id != id);
    }
    repaint(kit);
    Ok(())
}

fn copy_passage(kit: &Kit, start: usize, end: usize) {
    let url = kit.tools.text("passageUrl", &[(start as u32).into(), (end as u32).into()]);
    if url.is_empty() {
        return;
    }
    let clipboard = window().navigator().clipboard();
    let writing = (!clipboard.is_undefined()).then(|| clipboard.write_text(&url));
    spawn_local(async move {
        let t = use_t("passage-links");
        let copied = match writing {
            Some(promise) => wasm_bindgen_futures::JsFuture::from(promise).await.is_ok(),
            None => false,
        };
        if copied {
            toast::success(t.s("link-copied", "Link copied."));
        } else {
            toast::error(t.s("link-copy-failed", "Could not copy the link."));
        }
    });
}

fn post_passage(kit: &Kit, start: usize, end: usize) {
    #[derive(Deserialize)]
    struct Share {
        text: String,
        url: String,
    }
    let template = use_t("passage-links").s("share-quote", "“{{quote}}” — {{title}}");
    let args = [(start as u32).into(), (end as u32).into(), kit.title.as_str().into(), template.into()];
    let Some(share) = kit.tools.read::<Share>("share", &args) else { return };
    let to = href(
        "/share",
        &[("title", Some("")), ("text", Some(&share.text)), ("url", Some(&share.url)), ("pending", Some(""))],
    );
    super::super::stay::go(&to);
}

/// What the dialog is opened on.
enum Editor {
    New { exact: String, anchor: Value, start: usize, end: usize },
    Saved { highlight: Highlight, start: usize, end: usize },
}

fn editor(kit: &Rc<Kit>, state: Editor) {
    let t = use_t("f-reading");
    let (heading, exact, note, public, saved, start, end) = match &state {
        Editor::New { exact, start, end, .. } => {
            (t.s("new-note", "Add a note"), exact.clone(), String::new(), false, false, *start, *end)
        }
        Editor::Saved { highlight, start, end } => (
            t.s("edit-highlight", "Edit highlight"),
            highlight.exact.clone(),
            highlight.note.clone().unwrap_or_default(),
            highlight.is_public,
            true,
            *start,
            *end,
        ),
    };
    let button = |act: &str, label: &str| {
        [
            r#"<button type="button" data-slot="button" data-variant="default" data-size="default" class=""#,
            DEFAULT,
            r#"" data-act=""#,
            act,
            "\">",
            &esc(label),
            "</button>",
        ]
        .concat()
    };
    let passage = saved.then(|| {
        let p = use_t("passage-links");
        [
            r#"<div class="flex flex-wrap gap-2">"#,
            &words("ghost", GHOST_SM, "copy", Some(Icon::Link2), p.s("copy-link", "Copy link to passage")),
            &words("ghost", GHOST_SM, "post", Some(Icon::MessageSquareQuote), p.s("post-passage", "Post this passage")),
            "</div>",
        ]
        .concat()
    });
    let ends = if saved {
        [
            r#"<div class="flex flex-wrap gap-2">"#,
            &button("remove", t.s("remove-highlight", "Remove highlight")),
            &button("card", use_t("highlight-cards").s("make-card", "Make a card")),
            "</div>",
        ]
        .concat()
    } else {
        "<span></span>".to_owned()
    };
    let html = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(heading),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(t.s("editor-description", "Notes are private unless you make them public.")),
        r#"</p></div><blockquote class="max-h-32 overflow-y-auto border-s-4 border-site-accent ps-3 text-sm text-site-text-muted" dir="auto">"#,
        &esc(&exact),
        r#"</blockquote><div class="space-y-1.5"><label for="rf-note" class="text-sm font-medium text-site-text">"#,
        &esc(t.s("note-label", "Note")),
        r#"</label><textarea data-slot="textarea" dir="auto" id="rf-note" rows="4" maxlength=""#,
        NOTE_MAX,
        r#"" class=""#,
        FIELD,
        r#"" placeholder=""#,
        &esc(t.s("note-placeholder", "Your thoughts (optional)")),
        "\">",
        &esc(&note),
        r#"</textarea></div><div class="flex items-start gap-3"><span class="inline-flex shrink-0"><button type="button" role="switch" data-slot="switch" data-act="public" aria-labelledby="rf-public-label" aria-describedby="rf-public-hint" aria-checked=""#,
        if public { "true" } else { "false" },
        r#"" class=""#,
        &switch_class(public),
        r#""><span data-slot="switch-thumb" class=""#,
        thumb_class(public),
        r#""></span></button></span><div class="text-sm"><p id="rf-public-label" class="font-medium text-site-text">"#,
        &esc(t.s("make-public", "Make public")),
        r#"</p><p id="rf-public-hint" class="text-site-text-muted">"#,
        &esc(t.s(
            "make-public-hint",
            "Others can read your note, and your highlight counts toward “N readers highlighted this”.",
        )),
        "</p></div></div>",
        &passage.unwrap_or_default(),
        r#"<div class=""#,
        dialog::FOOTER,
        r#" gap-2 sm:justify-between">"#,
        &ends,
        &button("save", t.s("save", "Save")),
        "</div>",
    ]
    .concat();
    let Some(open) = Dialog::open(Look::new(dialog::LG), &html, || {}) else { return };
    let (kit, dialog, state) = (kit.clone(), open.clone(), Rc::new(state));
    let public = Rc::new(Cell::new(public));
    let busy = Rc::new(Cell::new(false));
    open.on("click", move |content, event| {
        let Some(act) = dom::act(&event) else { return };
        match act.as_str() {
            "public" => {
                public.set(!public.get());
                if let Some(button) = find::<Element>(content, "[data-act=public]") {
                    set_attr(&button, "aria-checked", Some(if public.get() { "true" } else { "false" }));
                    set_attr(&button, "class", Some(&switch_class(public.get())));
                    if let Some(thumb) = button.first_element_child() {
                        set_attr(&thumb, "class", Some(thumb_class(public.get())));
                    }
                }
            }
            "copy" => copy_passage(&kit, start, end),
            "post" => {
                dialog.close();
                post_passage(&kit, start, end);
            }
            "card" => {
                if let Editor::Saved { highlight, .. } = &*state {
                    // One dialog at a time.
                    dialog.close();
                    cards::open(&kit.tools, &highlight.id, &highlight.exact, highlight.note.as_deref());
                }
            }
            "save" | "remove" => {
                if busy.replace(true) {
                    return;
                }
                let note = find::<HtmlTextAreaElement>(content, "#rf-note").map(|n| n.value()).unwrap_or_default();
                let note = note.trim().to_owned();
                let public = public.get();
                let removing = act == "remove";
                let (kit, dialog, state, busy) = (kit.clone(), dialog.clone(), state.clone(), busy.clone());
                spawn_local(async move {
                    let t = use_t("f-reading");
                    let done = if removing {
                        match &*state {
                            Editor::Saved { highlight, .. } => remove(&kit, &highlight.id)
                                .await
                                .map(|()| t.s("highlight-removed", "Highlight removed.")),
                            Editor::New { .. } => return,
                        }
                    } else {
                        save(&kit, &state, &note, public).await.map(|()| t.s("note-saved", "Saved."))
                    };
                    busy.set(false);
                    match done {
                        Ok(words) => {
                            toast::success(words);
                            dialog.close();
                        }
                        Err(error) => failure(&error),
                    }
                });
            }
            _ => {}
        }
    });
}

async fn save(kit: &Kit, state: &Editor, note: &str, public: bool) -> Result<(), api::ApiError> {
    let passages = |start: usize, end: usize| {
        kit.tools.read::<Value>("passages", &[(start as u32).into(), (end as u32).into()]).unwrap_or_else(|| json!([]))
    };
    match state {
        Editor::New { anchor, start, end, .. } => {
            let mut body = anchor.clone();
            if !note.is_empty() {
                body["note"] = note.into();
            }
            body["isPublic"] = public.into();
            body["passages"] = if public { passages(*start, *end) } else { json!([]) };
            create(kit, &body).await
        }
        Editor::Saved { highlight, start, end } => {
            let mut body = json!({ "note": (!note.is_empty()).then_some(note), "isPublic": public });
            if public && !highlight.is_public {
                body["passages"] = passages(*start, *end);
            }
            update(kit, &highlight.id, &body).await
        }
    }
}
