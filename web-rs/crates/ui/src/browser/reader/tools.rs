//! What the reader does besides showing the book (`components/reading/ReaderReadingTools.tsx`): the shelf menu and
//! finishing a book, reading time, the reading ruler, and on the text view highlights, notes, glossary terms, Listen and
//! passage links (`ReaderTextView.tsx`). Highlights, Listen and the ruler are the ones of a news article
//! (`browser/story/`); where words are is the reading widget's (`components/reading/rust-widget.ts`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::closure::Closure;
use web_sys::Element;

use super::Reader;
use crate::address::href;
use crate::browser::story::highlights::{self, Kit};
use crate::browser::story::{self, Tools, listen, popover, ruler};
use crate::browser::{api, dom, listen as hear};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::islands::toast;
use crate::ui::history::{switch_class, thumb_class};

/// How long the last page stays on show before the book counts as finished.
const FINISH_DWELL: Duration = Duration::from_secs(8);
const SHELVES: [&str; 3] = ["want", "reading", "read"];

#[derive(Deserialize)]
struct Entry {
    slug: String,
    shelf: String,
}

#[derive(Deserialize)]
struct Shelves {
    entries: Vec<Entry>,
}

#[derive(Default)]
pub struct State {
    /// The member's shelf entries, once they are here.
    shelves: RefCell<Option<Vec<Entry>>>,
    /// The time spent in this book, while the member keeps count.
    seconds: Cell<Option<f64>>,
    clocked: Cell<bool>,
    finishing: RefCell<Option<TimeoutHandle>>,
    finished: Cell<bool>,
    kit: RefCell<Option<Rc<Kit>>>,
    /// The text view the kit and the Listen button are on.
    view: RefCell<Option<Element>>,
    player: RefCell<Option<Rc<listen::Player>>>,
    /// The page or chapter a `?p=` link was made in.
    linked: Cell<Option<u32>>,
    /// The linked passage has been scrolled to.
    arrived: Cell<bool>,
}

pub fn ruler_on() -> bool {
    ruler::stored()
}

/// The text view's own switch of the reading ruler.
pub fn ruler_switch() -> String {
    let words = esc(use_t("f-reading").s("ruler-label", "Reading ruler"));
    let on = ruler_on();
    let state = if on { "checked" } else { "unchecked" };
    format!(
        r#"<label class="flex items-center gap-2 text-sm text-site-text-muted"><button type="button" role="switch" data-slot="switch" data-ruler aria-checked="{on}" data-state="{state}" aria-label="{words}" class="{}"><span data-slot="switch-thumb" data-state="{state}" class="{}"></span></button>{words}</label>"#,
        switch_class(on),
        thumb_class(on),
    )
}

fn labels(shelf: &str) -> &'static str {
    let t = use_t("f-reading");
    match shelf {
        "want" => t.s("shelf-want", "Want to read"),
        "reading" => t.s("shelf-reading", "Reading"),
        _ => t.s("shelf-read", "Read"),
    }
}

impl Reader {
    /// Once the book is open.
    pub(super) fn start_tools(self: &Rc<Self>) {
        self.apply_ruler();
        // Switched in another tab.
        let reader = self.clone();
        hear(&window(), "storage", false, move |_| {
            reader.apply_ruler();
            reader.update_bar();
        });
        if self.member {
            self.load_shelves();
            self.reading_time(true);
        }
    }

    /// Runs `then` with the reading widget: at once when it is in.
    fn with_widget(self: &Rc<Self>, then: impl FnOnce(&Rc<Self>, Tools) + 'static) {
        let Some(src) = self.root.get_attribute("data-tools") else { return };
        let reader = self.clone();
        story::widget(&src, move |tools| then(&reader, tools));
    }

    /// The pages on show have changed.
    pub(super) fn turned(self: &Rc<Self>) {
        // A page turn is reading, whatever turned it (`useReadingClock`'s `touch`).
        if self.tools.clocked.get()
            && let Ok(event) = web_sys::Event::new("rmh:turn")
        {
            let _ = document().dispatch_event(&event);
        }
        self.watch_finish();
    }

    /* ─── Shelves ─────────────────────────────────────────────────────────────────────────────────────────────── */

    pub(super) fn shelf(&self) -> Option<String> {
        let shelves = self.tools.shelves.borrow();
        shelves.as_ref()?.iter().find(|e| e.slug == self.info.slug).map(|e| e.shelf.clone())
    }

    fn load_shelves(self: &Rc<Self>) {
        let reader = self.clone();
        spawn_local(async move {
            let Ok(said) = api::get::<Shelves>("/api/reading/shelves").await else { return };
            *reader.tools.shelves.borrow_mut() = Some(said.entries);
            reader.update_bar();
            reader.watch_finish();
        });
    }

    pub(super) fn shelf_body(&self) -> String {
        let t = use_t("f-reading");
        let head = esc(t.s("shelf-menu", "Shelf"));
        let current = self.shelf();
        let mut rows: String = SHELVES
            .iter()
            .map(|shelf| {
                let on = current.as_deref() == Some(shelf);
                let tick = if on { r#"<span class="lib-marks__item-page">✓</span>"# } else { "" };
                format!(
                    r#"<li class="lib-marks__item"><button type="button" class="lib-marks__jump" role="menuitemradio" aria-checked="{on}" data-shelf="{shelf}"><span class="lib-marks__item-title">{}</span>{tick}</button></li>"#,
                    esc(labels(shelf))
                )
            })
            .collect();
        if current.is_some() {
            rows += &format!(
                r#"<li class="lib-marks__item"><button type="button" class="lib-marks__jump" role="menuitem" data-shelf="remove"><span class="lib-marks__item-title">{}</span></button></li>"#,
                esc(t.s("remove-from-shelf", "Remove"))
            );
        }
        format!(
            r#"<div class="lib-marks" role="group" aria-label="{head}"><h3 class="lib-marks__head">{head}</h3><ul class="lib-marks__list">{rows}</ul><div data-read-time>{}</div></div>"#,
            self.time_line()
        )
    }

    pub(super) fn shelf_pressed(self: &Rc<Self>, from: &Element) {
        let Some(row) = from.closest("[data-shelf]").ok().flatten() else { return };
        let chosen = row.get_attribute("data-shelf").unwrap_or_default();
        self.panels.close_menu();
        if chosen == "remove" {
            let reader = self.clone();
            spawn_local(async move {
                let path = href("/api/reading/shelves", &[("slug", Some(&reader.info.slug))]);
                if api::act::<IgnoredAny>("DELETE", &path).await.is_ok() {
                    reader.load_shelves();
                }
            });
            return;
        }
        let Some(shelf) = SHELVES.into_iter().find(|s| *s == chosen) else { return };
        let t = use_t("f-reading");
        if !self.member {
            toast::info(t.s("shelves-signed-out", "Sign in to keep shelves"));
            return;
        }
        let reader = self.clone();
        spawn_local(async move {
            match reader.put_shelf(shelf).await {
                Ok(()) => {
                    toast::success(t.with("shelved-as", "Moved to {{shelf}}.", &[("shelf", &labels(shelf))]));
                }
                Err(_) => {
                    toast::error(t.s("shelf-failed", "Could not update the shelf."));
                }
            }
        });
    }

    async fn put_shelf(self: &Rc<Self>, shelf: &str) -> Result<(), api::ApiError> {
        let pages = if self.info.pages > 0 { self.info.pages } else { self.num_pages() };
        let body = json!({ "slug": self.info.slug, "title": self.info.title, "shelf": shelf, "pages": pages });
        api::send::<IgnoredAny>("PUT", "/api/reading/shelves", &body).await?;
        self.load_shelves();
        Ok(())
    }

    /// The last page, held for a few seconds, puts the book on the Read shelf.
    fn watch_finish(self: &Rc<Self>) {
        let (num, page) = (self.num_pages(), self.ui.borrow().shown.page);
        let there = self.member && self.tools.shelves.borrow().is_some() && num >= 2 && page >= num;
        if !there {
            if let Some(timer) = self.tools.finishing.borrow_mut().take() {
                timer.clear();
            }
            return;
        }
        let done = |reader: &Reader| reader.tools.finished.get() || reader.shelf().as_deref() == Some("read");
        if done(self) || self.tools.finishing.borrow().is_some() {
            return;
        }
        let reader = self.clone();
        let finish = move || {
            reader.tools.finishing.borrow_mut().take();
            if done(&reader) {
                return;
            }
            reader.tools.finished.set(true);
            spawn_local(async move {
                if reader.put_shelf("read").await.is_ok() {
                    toast::success(use_t("f-reading").with(
                        "finished-book",
                        "Finished “{{title}}”. Added to your Read shelf.",
                        &[("title", &reader.info.title)],
                    ));
                } else {
                    reader.tools.finished.set(false);
                }
            });
        };
        *self.tools.finishing.borrow_mut() = set_timeout_with_handle(finish, FINISH_DWELL).ok();
    }

    /* ─── Reading time ────────────────────────────────────────────────────────────────────────────────────────── */

    fn time_line(&self) -> String {
        let Some(seconds) = self.tools.seconds.get() else { return String::new() };
        // `minutesOf`: whole minutes, at least one once anything was read.
        let minutes = if seconds <= 0.0 { 0 } else { (seconds / 60.0).round().max(1.0) as usize };
        let words = use_t("reading-time").count(
            "doc-line",
            "You've read this for {{count}} minute",
            "You've read this for {{count}} minutes",
            minutes,
        );
        format!(r#"<p class="t-meta px-3 pb-2">{}</p>"#, esc(&words))
    }

    /// While the member keeps count: the time so far, and with `start`, the clock that adds to it.
    fn reading_time(self: &Rc<Self>, start: bool) {
        let reader = self.clone();
        spawn_local(async move {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Prefs {
                track_time: bool,
                doc_seconds: Option<f64>,
            }
            let asked = [("kind", Some("library")), ("key", Some(reader.info.slug.as_str()))];
            let Ok(prefs) = api::get::<Prefs>(&href("/api/reading/time/prefs", &asked)).await else { return };
            if !prefs.track_time {
                return;
            }
            reader.tools.seconds.set(prefs.doc_seconds);
            if let Ok(Some(line)) = reader.root.query_selector("[data-read-time]") {
                line.set_inner_html(&reader.time_line());
            }
            if start && !reader.tools.clocked.replace(true) {
                reader.with_widget(|reader, tools| {
                    let again = reader.clone();
                    let recorded = Closure::<dyn FnMut()>::new(move || again.reading_time(false)).into_js_value();
                    tools.call("clock", &[reader.info.slug.as_str().into(), recorded, "library".into()]);
                });
            }
        });
    }

    /* ─── The reading ruler ───────────────────────────────────────────────────────────────────────────────────── */

    pub(super) fn toggle_ruler(self: &Rc<Self>) {
        ruler::store(!ruler::stored());
        self.apply_ruler();
        self.update_bar();
    }

    /// The ruler lies over the text view while that is open, and over the book otherwise.
    fn apply_ruler(&self) {
        let view = self.text.element();
        if let Some(switch) = view.as_ref().and_then(|v| dom::find::<Element>(v, "[data-ruler]")) {
            ruler::show(&switch, ruler::stored());
        }
        if !ruler::stored() {
            return ruler::off();
        }
        match view {
            Some(view) => {
                let body = dom::find::<Element>(&view, ".rf-textview__body");
                let over = dom::find::<Element>(&view, "[data-over-text]");
                if let (Some(body), Some(over)) = (body, over) {
                    ruler::start(&body, Some(&over));
                }
            }
            None => ruler::start(&self.stage, Some(&self.stage)),
        }
    }

    /* ─── The text view ───────────────────────────────────────────────────────────────────────────────────────── */

    /// The unit the text view opens on where a passage link names one.
    pub(super) fn linked_unit(&self) -> Option<u32> {
        self.tools.linked.get()
    }

    pub(super) fn text_opened(self: &Rc<Self>, view: &Element) {
        if let Some(switch) = dom::find::<Element>(view, "[data-ruler]") {
            let reader = self.clone();
            hear(&switch, "click", false, move |_| reader.toggle_ruler());
        }
        if let Some(body) = dom::find::<Element>(view, ".rf-textview__body") {
            popover::attach(&body);
        }
        self.apply_ruler();
    }

    pub(super) fn text_closed(&self) {
        self.part_loading();
        self.tools.view.borrow_mut().take();
        self.tools.player.borrow_mut().take();
        self.apply_ruler();
    }

    /// No words are on show: Listen stops and the marks go.
    pub(super) fn part_loading(&self) {
        if let Some(player) = self.tools.player.borrow().as_ref() {
            listen::reset(player);
        }
        if let Some(kit) = self.tools.kit.borrow().as_ref() {
            highlights::hide(kit);
        }
        if let Some(note) = self.tools.view.borrow().as_ref().and_then(|v| dom::find::<Element>(v, "[data-missing]")) {
            note.set_text_content(None);
        }
    }

    /// The words of `unit` are here.
    pub(super) fn part_shown(self: &Rc<Self>, view: &Element, unit: u32, text: &str) {
        let Some(body) = dom::find::<Element>(view, ".rf-textview__body") else { return };
        Reader::plain_part(&body, text);
        self.paint_mark(&body, text);
        self.with_widget(move |reader, tools| reader.dress_part(&tools, unit));
    }

    /// Lays out the part on show with its glossary terms, then its marks, its list, Listen and a linked passage. Again
    /// when what the account holds of the book arrives.
    fn dress_part(self: &Rc<Self>, tools: &Tools, unit: u32) {
        let Some(view) = self.text.element() else { return };
        if self.text.unit() != unit {
            return;
        }
        let Some(text) = self.ui.borrow().texts.get(&unit).cloned() else { return };
        let Some(body) = dom::find::<Element>(&view, ".rf-textview__body") else { return };
        // A scanned page: the note that says so stands, with no marks to make.
        if dom::find::<Element>(&view, "[data-note-line] [role=note]").is_some() {
            return;
        }
        let kit = self.tools.kit.borrow().clone();
        let kit = kit.unwrap_or_else(|| {
            let (reader, widget) = (Rc::downgrade(self), tools.clone());
            let loaded = move || {
                if let Some(reader) = reader.upgrade() {
                    reader.dress_part(&widget, reader.text.unit());
                }
            };
            let kit = highlights::library(tools, &self.info.slug, &self.info.title, loaded);
            *self.tools.kit.borrow_mut() = Some(kit.clone());
            kit
        });
        if !self.tools.view.borrow().as_ref().is_some_and(|held| held.is_same_node(Some(&view))) {
            *self.tools.view.borrow_mut() = Some(view.clone());
            if let Some(under) = dom::find::<Element>(&view, "[data-reading-tools]") {
                highlights::view(&kit, &body, &under);
            }
            let player = dom::find::<Element>(&view, "[data-listen]")
                .and_then(|host| listen::mount(host, body.clone(), tools));
            *self.tools.player.borrow_mut() = player;
        }
        // The paragraphs are made again: a voice reading the old ones stops.
        if let Some(player) = self.tools.player.borrow().as_ref() {
            listen::reset(player);
        }
        let label = use_t("f-reading").s("glossary-term", "Glossary: {{term}}");
        let args = [body.clone().into(), text.as_str().into(), kit.glossary().into(), label.into()];
        tools.call("fill", &args);
        self.paint_mark(&body, &text);
        let key = format!("{}{unit}", if self.is_pdf() { 'p' } else { 'c' });
        highlights::show(&kit, &key);
        self.arrive(tools, &view, unit);
    }

    /// `usePassageArrival` and `PassageMissingNote`.
    fn arrive(&self, tools: &Tools, view: &Element, unit: u32) {
        let Some(code) = story::passage() else { return };
        let t = use_t("passage-links");
        let linked = self.tools.linked.get();
        let missing = if linked == Some(unit) {
            let label = t.s("linked-passage", "Linked passage");
            let stay = self.tools.arrived.replace(true);
            !tools.call("arrive", &[code.into(), label.into(), stay.into()]).is_truthy()
        } else {
            // A link into another part stays quiet; one into no part of this book says so.
            linked.is_none()
        };
        let Some(note) = dom::find::<Element>(view, "[data-missing]") else { return };
        let words = esc(t.s("passage-missing", "That passage is no longer in this text."));
        note.set_inner_html(&if missing {
            format!(r#"<p role="status" class="t-meta mb-4 border-b border-site-border pb-2 arrive">{words}</p>"#)
        } else {
            String::new()
        });
    }

    /// A passage link (`?p=`) opens the text view at its page or chapter.
    pub(super) fn arrive_at_passage(self: &Rc<Self>) {
        let Some(code) = story::passage() else { return };
        self.with_widget(move |reader, tools| {
            let unit = tools.text("linkedUnit", &[code.into()]);
            let kind = if reader.is_pdf() { 'p' } else { 'c' };
            let number = unit.strip_prefix(kind).and_then(|n| n.parse::<u32>().ok());
            reader.tools.linked.set(number.filter(|n| (1..=reader.units()).contains(n)));
            if !reader.text.is_open() {
                reader.toggle_text();
                reader.update_bar();
            }
        });
    }
}
