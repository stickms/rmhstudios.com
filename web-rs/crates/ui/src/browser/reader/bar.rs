//! The bar above the book and the scrubber below it: one set of controls, in a row on a wide screen and folded into
//! the ⋯ menu on a phone.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, KeyboardEvent};

use super::{Reader, Source, tools};
use crate::browser::{dom, listen};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

#[derive(Default)]
pub struct Bar {
    wired: Cell<bool>,
}

/// A button of the bar that only shows its icon.
pub fn button(act: &str, icon: Icon, label: &str, extra: &str) -> String {
    let label = esc(label);
    format!(
        r#"<button type="button" class="lib-reader__btn" data-do="{act}" aria-label="{label}" title="{label}" {extra}>{}</button>"#,
        markup(icon, "size-4")
    )
}

/// A button that opens a menu, in the wrapper the menu is put into.
pub fn menu_button(name: &str, icon: Icon, label: &str, popup: &str) -> String {
    let label = esc(label);
    format!(
        r#"<div class="lib-reader__chapters" data-wrap="{name}"><button type="button" class="lib-reader__btn" data-menu="{name}" aria-haspopup="{popup}" aria-expanded="false" aria-label="{label}" title="{label}">{}</button></div>"#,
        markup(icon, "size-4")
    )
}

impl Reader {
    pub(super) fn build_bar(self: &Rc<Self>) {
        let Ok(Some(actions)) = self.root.query_selector(".lib-reader__actions") else { return };
        self.panels.close_menu();
        let t = use_t("c-library");
        let find = use_t("find-in-book").s("panel-title", "Find in book");
        let (compact, chapters) = {
            let ui = self.ui.borrow();
            (ui.compact, !ui.chapters.is_empty())
        };
        let counter = if self.epub {
            r#"<span class="lib-reader__count"></span>"#.to_owned()
        } else {
            format!(
                r#"<span data-counter><button type="button" class="lib-reader__count lib-reader__count--btn" data-do="jump" title="{}" aria-label="{}"></button></span>"#,
                esc(t.s("jump-to-page", "Jump to page")),
                esc(t.s("jump-to-a-page", "Jump to a page")),
            )
        };
        let bookmark = button(
            "bookmark",
            Icon::Bookmark,
            t.s("add-bookmark", "Bookmark this page"),
            r#"aria-pressed="false" aria-keyshortcuts="B""#,
        );
        let download =
            if self.epub { t.s("download-book", "Download book") } else { t.s("download-pdf", "Download PDF") };
        let mut html = String::new();
        if compact {
            html += &counter;
            html += &bookmark;
            html += &menu_button("more", Icon::MoreHorizontal, t.s("more-actions", "More actions"), "menu");
        } else {
            if chapters {
                html += &menu_button("chapters", Icon::List, t.s("chapters", "Chapters"), "menu");
            }
            html += &counter;
            html += &bookmark;
            html += &button("find", Icon::Search, find, r#"aria-pressed="false" aria-keyshortcuts="Control+F Meta+F""#);
            html += &menu_button("marks", Icon::StickyNote, t.s("bookmarks-notes", "Bookmarks & notes"), "dialog");
            html += &menu_button("shelf", Icon::BookMarked, use_t("f-reading").s("shelf-menu", "Shelf"), "menu");
            html += &button(
                "text",
                Icon::FileText,
                use_t("f-reading").s("text-view", "Text view: highlights and notes"),
                r#"aria-pressed="false""#,
            );
            html += &button(
                "ruler",
                Icon::ScanLine,
                use_t("f-reading").s("ruler-label", "Reading ruler"),
                r#"aria-pressed="false""#,
            );
            html += &menu_button("look", Icon::Palette, t.s("appearance", "Appearance"), "dialog");
            if !self.epub {
                html += &menu_button("quality", Icon::SlidersHorizontal, t.s("page-quality", "Page quality"), "menu");
            }
            html += &button("details", Icon::Info, t.s("book-details", "Book details"), "");
            html += &button(
                "fullscreen",
                Icon::Maximize2,
                t.s("enter-fullscreen", "Enter fullscreen"),
                r#"aria-keyshortcuts="F""#,
            );
            html += &format!(
                r#"<a class="lib-reader__btn" href="{}" download aria-label="{}">{}</a>"#,
                esc(&self.info.url),
                esc(download),
                markup(Icon::Download, "size-4")
            );
        }
        actions.set_inner_html(&html);
        self.wire_bar();
        self.update_bar();
    }

    fn wire_bar(self: &Rc<Self>) {
        if self.bar.wired.replace(true) {
            return;
        }
        let reader = self.clone();
        listen(&self.root, "click", false, move |event| reader.pressed(&event));
        let reader = self.clone();
        listen(&self.root, "input", false, move |event| reader.typed(&event));
        let reader = self.clone();
        listen(&self.root, "submit", false, move |event| {
            event.prevent_default();
            reader.submitted(&event);
        });
        let reader = self.clone();
        listen(&self.root, "keydown", false, move |event| reader.key_in(&event));
        let reader = self.clone();
        listen(&self.root, "focusout", false, move |event| {
            let Some(input) = target(&event).filter(|t| t.matches("[data-jump]").unwrap_or(false)) else { return };
            reader.jumped(&input);
        });
        let reader = self.clone();
        listen(&document(), "pointerdown", false, move |event| {
            let inside = target(&event).is_some_and(|t| t.closest("[data-wrap]").ok().flatten().is_some());
            if !inside {
                reader.panels.close_menu();
            }
        });
    }

    /// Everything one click may mean.
    fn pressed(self: &Rc<Self>, event: &Event) {
        let Some(from) = target(event) else { return };
        if let Some(menu) = from.closest("[data-menu]").ok().flatten() {
            return self.toggle_menu(&menu);
        }
        if let Some(act) = from.closest("[data-do]").ok().flatten() {
            let name = act.get_attribute("data-do").unwrap_or_default();
            match name.as_str() {
                "bookmark" => self.bookmark(),
                "find" => {
                    if !self.find.close(self) {
                        self.open_find();
                    }
                    self.update_bar();
                }
                "text" => {
                    self.panels.close_menu();
                    self.toggle_text();
                    self.update_bar();
                }
                "ruler" => self.toggle_ruler(),
                "details" => self.open_details(&act),
                "close-details" => {
                    self.panels.close_details();
                }
                "fullscreen" => {
                    self.panels.close_menu();
                    self.fullscreen();
                }
                "jump" => self.jump_field(),
                "zoom-out" => self.set_zoom(self.zoom() - 0.1),
                "zoom-in" => self.set_zoom(self.zoom() + 0.1),
                "zoom-reset" => self.set_zoom(1.0),
                "find-close" => {
                    self.find.close(self);
                    self.update_bar();
                }
                _ => {}
            }
            return;
        }
        self.shelf_pressed(&from);
        self.panel_pressed(&from);
        self.find.pressed(self, &from);
        self.text_pressed(&from);
    }

    fn zoom(&self) -> f64 {
        self.ui.borrow().zoom
    }

    fn typed(self: &Rc<Self>, event: &Event) {
        let Some(from) = target(event) else { return };
        let Ok(input) = from.clone().dyn_into::<HtmlInputElement>() else {
            return self.panel_typed(&from);
        };
        if input.matches("[data-scrub]").unwrap_or(false) {
            if let Ok(page) = input.value().parse() {
                self.go(page);
            }
        } else if from.closest("[data-find]").ok().flatten().is_some() {
            self.find.typed(self, &input);
        } else {
            self.panel_typed(&from);
        }
    }

    fn submitted(self: &Rc<Self>, event: &Event) {
        let Some(form) = target(event) else { return };
        if let Some(input) = dom::find::<Element>(&form, "[data-jump]") {
            self.jumped(&input);
        } else {
            self.panel_submitted(&form);
        }
    }

    fn key_in(self: &Rc<Self>, event: &Event) {
        let Some(from) = target(event) else { return };
        let key: &KeyboardEvent = event.unchecked_ref();
        if from.matches("[data-jump]").unwrap_or(false) && key.key() == "Escape" {
            event.prevent_default();
            event.stop_propagation();
            let _ = from.set_attribute("data-done", "");
            return self.build_bar();
        }
        self.find.key(self, &from, key);
        self.panel_key(&from, key);
    }

    fn jump_field(self: &Rc<Self>) {
        let Ok(Some(counter)) = self.root.query_selector("[data-counter]") else { return };
        let (num, page) = (self.num_pages(), self.ui.borrow().shown.page);
        let label = use_t("c-library").with("go-to-page", "Go to page (1–{{numPages}})", &[("numPages", &num)]);
        counter.set_inner_html(&format!(
            r#"<form class="lib-reader__jump"><input data-jump type="number" min="1" max="{num}" inputmode="numeric" class="lib-reader__jump-input" value="{page}" aria-label="{}"><span class="lib-reader__jump-total">/ {num}</span></form>"#,
            esc(&label)
        ));
        if let Some(input) = dom::find::<HtmlInputElement>(&counter, "input") {
            let _ = input.focus();
            input.select();
        }
    }

    fn jumped(self: &Rc<Self>, input: &Element) {
        if input.has_attribute("data-done") {
            return;
        }
        let _ = input.set_attribute("data-done", "");
        let value: &HtmlInputElement = input.unchecked_ref();
        let page = value.value().trim().parse::<i64>().ok();
        let num = i64::from(self.num_pages().max(1));
        if let Some(page) = page {
            self.go(page.clamp(1, num) as u32);
        }
        // The field gives its place back to the counter.
        let reader = self.clone();
        request_animation_frame(move || reader.build_bar());
    }

    pub(super) fn build_scrub(self: &Rc<Self>) {
        let t = use_t("c-library");
        if let Ok(Some(old)) = self.stage.query_selector(".lib-reader__scrub") {
            old.remove();
        }
        let num = self.num_pages();
        if num <= 1 {
            return;
        }
        let zoom = |act: &str, icon, label: &str| button(act, icon, label, "");
        let html = format!(
            r#"<div class="lib-reader__scrub"><div class="lib-reader__zoom" aria-label="{}">{}<button type="button" class="lib-reader__zoom-value" data-do="zoom-reset" aria-label="{}"></button>{}</div><span class="lib-reader__scrub-num" data-cur aria-hidden="true"></span><div class="lib-reader__scrub-track"><span data-ticks></span><input type="range" class="rd-range" data-scrub min="1" max="{num}" step="1" aria-label="{}"></div><span class="lib-reader__scrub-num" aria-hidden="true">{num}</span></div>"#,
            esc(t.s("page-size", "Page size")),
            zoom("zoom-out", Icon::Minus, t.s("make-pages-smaller", "Make pages smaller")),
            esc(t.s("reset-page-size", "Reset page size")),
            zoom("zoom-in", Icon::Plus, t.s("make-pages-larger", "Make pages larger")),
            esc(t.s("scrub-pages", "Scrub through pages")),
        );
        if let Some(scrub) = dom::build(&html) {
            let _ = self.stage.append_child(&scrub);
        }
        self.update_bar();
    }

    /// The count, the pressed states, the scrubber.
    pub(super) fn update_bar(&self) {
        let t = use_t("c-library");
        let (shown, zoom) = {
            let ui = self.ui.borrow();
            (ui.shown.clone(), ui.zoom)
        };
        if self.source().is_none() {
            return;
        }
        let find = |selector: &str| self.root.query_selector(selector).ok().flatten();
        if let Some(count) = find(".lib-reader__count") {
            count.set_text_content(Some(&shown.label));
        }
        let (bookmarks, notes) = self.marks();
        if let Some(mark) = find("[data-do=bookmark]") {
            let on = bookmarks.iter().any(|b| b.page == shown.page);
            let label =
                if on { t.s("remove-bookmark", "Remove bookmark") } else { t.s("add-bookmark", "Bookmark this page") };
            let was = mark.get_attribute("aria-pressed");
            if was.as_deref() != Some(if on { "true" } else { "false" }) {
                let _ = mark.set_attribute("aria-pressed", if on { "true" } else { "false" });
                let _ = mark.set_attribute("aria-label", label);
                let _ = mark.set_attribute("title", label);
                let _ = mark.class_list().toggle_with_force("is-on", on);
                mark.set_inner_html(&markup(if on { Icon::BookmarkCheck } else { Icon::Bookmark }, "size-4"));
            }
        }
        for (selector, on) in [("[data-do=find]", self.find.is_open()), ("[data-do=text]", self.text.is_open())] {
            if let Some(control) = find(selector) {
                let _ = control.set_attribute("aria-pressed", if on { "true" } else { "false" });
                let _ = control.class_list().toggle_with_force("is-on", on);
            }
        }
        if let Some(ruler) = find("[data-do=ruler]") {
            let on = tools::ruler_on();
            let _ = ruler.set_attribute("aria-pressed", if on { "true" } else { "false" });
            let _ = ruler.class_list().toggle_with_force("is-on", on);
        }
        if let Some(menu) = find("[data-menu=shelf]") {
            let _ = menu.class_list().toggle_with_force("is-on", self.shelf().is_some());
        }
        if let Some(menu) = find("[data-menu=marks]") {
            let _ = menu.class_list().toggle_with_force("is-on", !bookmarks.is_empty() || !notes.is_empty());
        }
        if let Some(full) = find("[data-do=fullscreen]") {
            let on = document().fullscreen_element().is_some();
            let label = if on {
                t.s("exit-fullscreen", "Exit fullscreen")
            } else {
                t.s("enter-fullscreen", "Enter fullscreen")
            };
            if full.get_attribute("aria-label").as_deref() != Some(label) {
                let _ = full.set_attribute("aria-label", label);
                let _ = full.set_attribute("title", label);
                full.set_inner_html(&markup(if on { Icon::Minimize2 } else { Icon::Maximize2 }, "size-4"));
            }
        }
        let num = self.num_pages();
        let page = shown.page.min(num);
        if let Some(cur) = find("[data-cur]") {
            cur.set_text_content(Some(&page.to_string()));
        }
        if let Some(scrub) = find("[data-scrub]") {
            scrub.unchecked_ref::<HtmlInputElement>().set_value(&page.to_string());
        }
        if let Some(value) = find(".lib-reader__zoom-value") {
            value.set_text_content(Some(&format!("{}%", (zoom * 100.0).round())));
        }
        for (selector, off) in [("[data-do=zoom-out]", zoom <= 0.8), ("[data-do=zoom-in]", zoom >= 1.5)] {
            if let Some(control) = find(selector) {
                dom::set_attr(&control, "disabled", off.then_some(""));
            }
        }
        if let Some(ticks) = find("[data-ticks]") {
            let html: String = bookmarks
                .iter()
                .map(|b| {
                    let at = f64::from(b.page.saturating_sub(1)) / f64::from(num.saturating_sub(1).max(1)) * 100.0;
                    format!(r#"<span class="lib-reader__scrub-tick" style="inset-inline-start:{at:.2}%" aria-hidden="true"></span>"#)
                })
                .collect();
            if ticks.inner_html() != html {
                ticks.set_inner_html(&html);
            }
        }
    }

    pub(super) fn is_pdf(&self) -> bool {
        matches!(self.source(), Some(Source::Pdf(_)))
    }
}

pub fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}
