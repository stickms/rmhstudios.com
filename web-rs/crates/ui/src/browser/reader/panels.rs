//! The bar's menus (contents, bookmarks and notes, appearance, page quality, ⋯), the details sheet, and the colours
//! around the book.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlCanvasElement, HtmlElement, HtmlInputElement, KeyboardEvent};

use super::book::Pages;
use super::pdf::Quality;
use super::{Reader, Source, js};
use crate::browser::dom::{self, all, find};
use crate::calc::html::esc;
use crate::calc::reader::look::{self, AROUNDS, LINES, Look, Pixels, THEMES};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::tabbables;
use crate::ui::button::{Size, Variant};
use crate::ui::history::{switch_class, thumb_class};

#[derive(Default)]
pub struct Panels {
    /// The open menu's panel and the button it hangs from.
    menu: RefCell<Option<(Element, Element)>>,
    /// The details sheet's overlay and panel, and what gets focus back.
    details: RefCell<Option<(Element, Element, Element)>>,
    /// Which of the reader's own colours the field changes.
    text_part: Cell<bool>,
    /// The book is being set again.
    busy: Cell<bool>,
    /// What was last taken from the pages for the surroundings.
    seen: RefCell<Option<(Vec<u32>, String)>>,
    front: Cell<usize>,
}

impl Panels {
    /// True when there was one to close.
    pub fn close_menu(&self) -> bool {
        let Some((panel, button)) = self.menu.borrow_mut().take() else { return false };
        let had_focus = panel.contains(document().active_element().as_deref());
        panel.remove();
        let _ = button.set_attribute("aria-expanded", "false");
        if had_focus {
            dom::focus(&button);
        }
        true
    }

    pub fn close_details(&self) -> bool {
        let Some((overlay, panel, opener)) = self.details.borrow_mut().take() else { return false };
        overlay.remove();
        panel.remove();
        if opener.is_connected() {
            dom::focus(&opener);
        }
        true
    }

    pub fn busy(&self, busy: bool) {
        self.busy.set(busy);
        let menu = self.menu.borrow().as_ref().map(|m| m.0.clone());
        if let Some(status) = menu.and_then(|m| find::<Element>(&m, "[data-busy-line]")) {
            status.set_text_content(Some(if busy { busy_words() } else { "" }));
        }
    }

    pub fn marks_changed(&self, reader: &Rc<Reader>) {
        let menu = self.menu.borrow().as_ref().map(|m| m.0.clone());
        if let Some(lists) = menu.and_then(|m| find::<Element>(&m, "[data-mark-lists]")) {
            lists.set_inner_html(&reader.mark_lists());
        }
    }
}

fn busy_words() -> &'static str {
    use_t("c-library").s("look-setting", "Setting the pages again…")
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn check(on: bool) -> String {
    if on { markup(Icon::Check, "size-3.5") } else { String::new() }
}

fn radio(on: bool, data: &str, body: &str, style: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="default" data-size="sm" role="radio" aria-checked="{on}" tabindex="{}" data-affordance="none" class="{}" style="{style}" {data}>{body}</button>"#,
        if on { 0 } else { -1 },
        Variant::Default.class(Size::Sm),
    )
}

fn group(label: &str, class: &str, radios: String) -> String {
    format!(r#"<div role="radiogroup" aria-label="{}" class="{class}">{radios}</div>"#, esc(label))
}

impl Reader {
    pub(super) fn toggle_menu(self: &Rc<Self>, button: &Element) {
        let was = button.get_attribute("aria-expanded").as_deref() == Some("true");
        let name = attr(button, "data-menu");
        // A row of the ⋯ menu folds open where it is, instead of floating a second panel over the first.
        if button.class_list().contains("lib-reader__row") {
            let Some(fold) = button.parent_element() else { return };
            if let Some(body) = find::<Element>(&fold, ".lib-reader__fold-body") {
                body.remove();
            }
            let _ = button.set_attribute("aria-expanded", if was { "false" } else { "true" });
            if !was {
                let html = format!(r#"<div class="lib-reader__fold-body">{}</div>"#, self.menu_body(&name));
                if let Some(body) = dom::build(&html) {
                    let _ = fold.append_child(&body);
                }
            }
            self.update_bar();
            return;
        }
        self.panels.close_menu();
        if was {
            return;
        }
        let Some(wrap) = button.parent_element() else { return };
        let dialog = button.get_attribute("aria-haspopup").as_deref() == Some("dialog");
        let class = match name.as_str() {
            "marks" | "look" => " lib-reader__marks-menu",
            "more" => " lib-reader__more-menu",
            _ => "",
        };
        let html = format!(
            r#"<div class="lib-reader__chapters-menu{class}" data-motion="pop" data-state="open" data-panel="{name}" role="{}" aria-label="{}">{}</div>"#,
            if dialog { "dialog" } else { "menu" },
            esc(&attr(button, "aria-label")),
            self.menu_body(&name),
        );
        let Some(panel) = dom::build(&html) else { return };
        let _ = wrap.append_child(&panel);
        let _ = button.set_attribute("aria-expanded", "true");
        *self.panels.menu.borrow_mut() = Some((panel, button.clone()));
        // The rows of the ⋯ menu that stay on or off say which.
        self.update_bar();
    }

    fn menu_body(self: &Rc<Self>, name: &str) -> String {
        match name {
            "chapters" => self.chapter_list(),
            "marks" => self.marks_body(),
            "shelf" => self.shelf_body(),
            "look" => format!(r#"<div class="lib-look">{}</div>"#, self.look_body()),
            "quality" => self.quality_body(),
            _ => self.more_body(),
        }
    }

    fn chapter_list(&self) -> String {
        let t = use_t("c-library");
        let ui = self.ui.borrow();
        let active = ui.chapters.iter().rposition(|c| c.page <= ui.shown.page);
        let rows: String = ui
            .chapters
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let on = active == Some(i);
                format!(
                    r#"<li><button type="button" role="menuitem" {} class="lib-reader__chapter{}" style="padding-inline-start:{}px" data-go="{}"><span class="lib-reader__chapter-title" dir="auto">{}</span><span class="lib-reader__chapter-page">{}</span></button></li>"#,
                    if on { r#"aria-current="page""# } else { "" },
                    if on { " is-active" } else { "" },
                    14 + c.depth * 14,
                    c.page,
                    esc(&c.title),
                    c.page,
                )
            })
            .collect();
        format!(
            r#"<ul class="lib-reader__chapters-list" aria-label="{}">{rows}</ul>"#,
            esc(t.s("chapters", "Chapters"))
        )
    }

    fn marks_body(&self) -> String {
        let t = use_t("c-library");
        let page = self.ui.borrow().shown.page;
        format!(
            r#"<div class="lib-marks"><div data-mark-lists>{}</div><section class="lib-marks__section"><form class="lib-marks__compose"><textarea data-note rows="2" maxlength="2000" dir="auto" class="lib-marks__textarea" aria-label="{}" placeholder="{}"></textarea><button type="submit" class="lib-marks__add">{} {}</button></form></section></div>"#,
            self.mark_lists(),
            esc(t.s("field-page-note", "Note for this page")),
            esc(&t.with("note-placeholder", "Add a note for page {{page}}…", &[("page", &page)])),
            markup(Icon::Plus, "size-3.5"),
            esc(t.s("add-note", "Add note")),
        )
    }

    fn mark_lists(&self) -> String {
        let t = use_t("c-library");
        let (bookmarks, notes) = self.marks();
        let remove = |data: &str, id: &str, label: &str| {
            format!(
                r#"<button type="button" class="lib-marks__del" {data}="{}" aria-label="{}">{}</button>"#,
                esc(id),
                esc(label),
                markup(Icon::Trash2, "size-4")
            )
        };
        let mut html = format!(
            r#"<section class="lib-marks__section"><h3 class="lib-marks__head">{}</h3>"#,
            esc(t.s("bookmarks", "Bookmarks"))
        );
        if bookmarks.is_empty() {
            html += &format!(r#"<p class="lib-marks__empty">{}</p>"#, esc(t.s("no-bookmarks", "No bookmarks yet.")));
        } else {
            html += r#"<ul class="lib-marks__list">"#;
            for b in &bookmarks {
                html += &format!(
                    r#"<li class="lib-marks__item"><button type="button" class="lib-marks__jump" data-go="{}"><span class="lib-marks__item-title" dir="auto">{}</span><span class="lib-marks__item-page">{}</span></button>{}</li>"#,
                    b.page,
                    esc(&b.text),
                    b.page,
                    remove("data-remove-bookmark", &b.id, t.s("remove-bookmark", "Remove bookmark")),
                );
            }
            html += "</ul>";
        }
        html += &format!(
            r#"</section><section class="lib-marks__section"><h3 class="lib-marks__head">{}</h3>"#,
            esc(t.s("notes", "Notes"))
        );
        if !notes.is_empty() {
            html += r#"<ul class="lib-marks__list">"#;
            for n in &notes {
                html += &format!(
                    r#"<li class="lib-marks__item lib-marks__item--note"><button type="button" class="lib-marks__jump" data-go="{}"><span class="lib-marks__note-text" dir="auto">{}</span><span class="lib-marks__item-page">{}</span></button>{}</li>"#,
                    n.page,
                    esc(&n.text),
                    esc(&t.with("page-n", "Page {{page}}", &[("page", &n.page)])),
                    remove("data-remove-note", &n.id, t.s("remove-note", "Remove note")),
                );
            }
            html += "</ul>";
        }
        html + "</section>"
    }

    fn quality_body(&self) -> String {
        let t = use_t("c-library");
        let Some(Source::Pdf(pdf)) = self.source() else { return String::new() };
        let rows: String = [
            (Quality::High, "high", t.s("quality-high", "High")),
            (Quality::Medium, "medium", t.s("quality-medium", "Medium")),
            (Quality::Low, "low", t.s("quality-low", "Low")),
        ]
        .into_iter()
        .map(|(quality, id, label)| {
            let on = pdf.quality() == quality;
            format!(
                r#"<li><button type="button" role="menuitemradio" aria-checked="{on}" class="lib-reader__chapter{}" data-quality="{id}"><span class="lib-reader__chapter-title">{}</span><span class="lib-reader__chapter-page">{}</span></button></li>"#,
                if on { " is-active" } else { "" },
                esc(label),
                check(on),
            )
        })
        .collect();
        format!(
            r#"<ul class="lib-reader__quality-menu" aria-label="{}">{rows}</ul>"#,
            esc(t.s("page-quality", "Page quality"))
        )
    }

    fn more_body(&self) -> String {
        let t = use_t("c-library");
        let row = |act: &str, icon, label: &str| {
            format!(
                r#"<button type="button" class="lib-reader__row" data-do="{act}">{}<span>{}</span></button>"#,
                markup(icon, "size-4"),
                esc(label)
            )
        };
        let fold = |name: &str, icon, label: &str| {
            format!(
                r#"<div class="lib-reader__fold"><button type="button" class="lib-reader__row" data-menu="{name}" aria-expanded="false">{}<span>{}</span>{}</button></div>"#,
                markup(icon, "size-4"),
                esc(label),
                markup(Icon::ChevronDown, "lib-reader__row-chevron size-3.5"),
            )
        };
        let mut html = String::new();
        if !self.ui.borrow().chapters.is_empty() {
            html += &fold("chapters", Icon::List, t.s("chapters", "Chapters"));
        }
        html += &row("find", Icon::Search, use_t("find-in-book").s("panel-title", "Find in book"));
        html += &fold("marks", Icon::StickyNote, t.s("bookmarks-notes", "Bookmarks & notes"));
        html += &fold("shelf", Icon::BookMarked, use_t("f-reading").s("shelf-menu", "Shelf"));
        html += &row("text", Icon::FileText, use_t("f-reading").s("text-view-row", "Text view"));
        html += &row("ruler", Icon::ScanLine, use_t("f-reading").s("ruler-label", "Reading ruler"));
        html += &fold("look", Icon::Palette, t.s("appearance", "Appearance"));
        if self.is_pdf() {
            html += &fold("quality", Icon::SlidersHorizontal, t.s("page-quality", "Page quality"));
        }
        html += &row("details", Icon::Info, t.s("book-details", "Book details"));
        let full = if document().fullscreen_element().is_some() {
            (Icon::Minimize2, t.s("exit-fullscreen", "Exit fullscreen"))
        } else {
            (Icon::Maximize2, t.s("enter-fullscreen", "Enter fullscreen"))
        };
        // Escape and fullscreen on a phone: the row works where the browser allows it.
        html += &row("fullscreen", full.0, full.1);
        let download =
            if self.epub { t.s("download-book", "Download book") } else { t.s("download-pdf", "Download PDF") };
        html += &format!(
            r#"<a href="{}" download class="lib-reader__row">{}<span>{}</span></a>"#,
            esc(&self.info.url),
            markup(Icon::Download, "size-4"),
            esc(download)
        );
        html
    }

    fn look_body(&self) -> String {
        let t = use_t("c-library");
        let chosen = self.ui.borrow().look.clone();
        let section = |head: &str, body: String| {
            format!(r#"<section><h3 class="lib-marks__head">{}</h3>{body}</section>"#, esc(head))
        };
        let colour_field = |which: &str, value: &str, label: &str| {
            format!(
                r#"<input type="color" class="rd-color" data-color="{which}" value="{value}" aria-label="{}">"#,
                esc(label)
            )
        };
        let theme_names = [
            t.s("look-original", "Original"),
            t.s("look-cream", "Cream"),
            t.s("look-sepia", "Sepia"),
            t.s("look-nature", "Nature"),
            t.s("look-rose", "Rose"),
            t.s("look-mist", "Mist"),
            t.s("look-dusk", "Dusk"),
            t.s("look-forest", "Forest"),
            t.s("look-dark", "Dark"),
            t.s("look-black", "Black"),
            t.s("look-custom", "Your own"),
        ];
        let themes = THEMES
            .iter()
            .map(|(id, page, text)| (*id, (*page).to_owned(), (*text).to_owned()))
            .chain([("custom", chosen.page.clone(), chosen.text.clone())])
            .zip(theme_names)
            .map(|((id, page, text), name)| {
                let on = chosen.theme == id;
                let swatch = if on { markup(Icon::Check, "") } else { "Aa".into() };
                radio(
                    on,
                    &format!(r#"data-theme-pick="{id}""#),
                    &format!(
                        r#"<span class="lib-look__swatch" aria-hidden="true">{swatch}</span><span>{}</span>"#,
                        esc(name)
                    ),
                    &format!("--look-page:{page};--look-text:{text}"),
                )
            })
            .collect();
        let page_colours = t.s("look-page-colors", "Page colors");
        let mut colours = group(page_colours, "lib-look__themes", themes);
        if chosen.theme == "custom" {
            let text = self.panels.text_part.get();
            let which = t.s("look-which-color", "Color to change");
            let parts = [(false, "page", t.s("look-part-page", "Page")), (true, "text", t.s("look-part-text", "Text"))]
                .into_iter()
                .map(|(is_text, id, label)| radio(text == is_text, &format!(r#"data-part="{id}""#), &esc(label), ""))
                .collect();
            colours += r#"<div class="lib-look__own">"#;
            colours += &group(which, "lib-look__picks", parts);
            if look::contrast(&chosen.page, &chosen.text) < 4.5 {
                colours += &format!(
                    r#"<p class="lib-look__warn" role="status">{}<span>{}</span><button type="button" data-slot="button" class="{}" data-fix>{}</button></p>"#,
                    markup(Icon::TriangleAlert, ""),
                    esc(t.s("look-hard-to-read", "These two colors are hard to read together.")),
                    Variant::Default.class(Size::Sm),
                    esc(t.s("look-fix-text", "Fix the text")),
                );
            }
            let (value, id) = if text { (&chosen.text, "text") } else { (&chosen.page, "page") };
            colours += &colour_field(id, value, which);
            colours += "</div>";
        }
        let mut html = section(page_colours, colours);

        let mut type_body = String::new();
        if !self.epub {
            type_body += &format!(
                r#"<p class="lib-marks__empty">{}</p>"#,
                esc(t.s("look-pdf-type", "A PDF page is printed as it is. These apply in Text view."))
            );
        }
        let own = t.s("look-font-book", "The book’s own");
        let fonts = std::iter::once(("book".to_owned(), own.to_owned()))
            .chain(self.faces.iter().map(|f| (f.id.clone(), f.label.clone())))
            .map(|(id, label)| {
                let on = chosen.font == id;
                radio(on, &format!(r#"data-font="{id}""#), &[check(on), esc(&label)].concat(), "")
            })
            .collect();
        type_body += &group(t.s("look-font", "Font"), "lib-look__picks", fonts);
        let step = |by: &str, icon, label: &str, off: bool| {
            format!(
                r#"<button type="button" data-slot="button" class="{}" data-size-step="{by}" aria-label="{}" {}>{}</button>"#,
                Variant::Ghost.class(Size::IconSm),
                esc(label),
                if off { "disabled" } else { "" },
                markup(icon, "size-4")
            )
        };
        type_body += &format!(
            r#"<div class="lib-look__row"><span>{}</span><span class="lib-look__size">{}<output>{}%</output>{}</span></div>"#,
            esc(t.s("look-size", "Text size")),
            step("-1", Icon::Minus, t.s("look-smaller", "Smaller text"), chosen.size <= look::SIZE_MIN),
            (chosen.size * 100.0).round(),
            step("1", Icon::Plus, t.s("look-larger", "Larger text"), chosen.size >= look::SIZE_MAX),
        );
        let line = t.s("look-line", "Line spacing");
        let lines = LINES
            .iter()
            .map(|l| {
                let label = if *l == 0.0 { t.s("look-line-auto", "Auto").to_owned() } else { format!("{l:.1}") };
                radio(chosen.line == *l, &format!(r#"data-line="{l}""#), &esc(&label), "")
            })
            .collect();
        type_body += &format!(
            r#"<div class="lib-look__row"><span>{}</span>{}</div><p class="lib-marks__empty" role="status" data-busy-line>{}</p>"#,
            esc(line),
            group(line, "lib-look__picks", lines),
            if self.panels.busy.get() { busy_words() } else { "" },
        );
        html += &section(t.s("look-type", "Text"), type_body);

        let around_label = t.s("look-around", "Around the book");
        let names = [
            t.s("around-site", "Site theme"),
            t.s("around-page", "Page color"),
            t.s("around-average", "Average of the pages"),
            t.s("around-blur", "Blurred pages"),
            t.s("around-custom", "Your own color"),
        ];
        let arounds = AROUNDS
            .iter()
            .zip(names)
            .map(|(id, name)| {
                let on = chosen.around == *id;
                radio(on, &format!(r#"data-around-pick="{id}""#), &[check(on), esc(name)].concat(), "")
            })
            .collect();
        let mut around = group(around_label, "lib-look__picks", arounds);
        if chosen.around == "custom" {
            around += &colour_field("around", &chosen.around_color, around_label);
        }
        html += &section(around_label, around);
        if chosen != look::default_look(self.epub) {
            html += &format!(
                r#"<button type="button" data-slot="button" data-variant="ghost" class="{}" data-reset>{} {}</button>"#,
                Variant::Ghost.class(Size::Sm),
                markup(Icon::RotateCcw, "size-4"),
                esc(t.s("look-reset", "Reset all"))
            );
        }
        html
    }

    /// Draws the appearance panel again, keeping the focus and the scroll where they were.
    fn refill_look(&self, from: &Element) {
        let Some(panel) = from.closest(".lib-look").ok().flatten() else { return };
        let marks = [
            "data-theme-pick",
            "data-part",
            "data-font",
            "data-line",
            "data-around-pick",
            "data-size-step",
            "data-color",
        ];
        let held = marks.iter().find_map(|m| Some((*m, from.get_attribute(m)?)));
        panel.set_inner_html(&self.look_body());
        if let Some((name, value)) = held
            && let Some(again) = find::<Element>(&panel, &format!("[{name}=\"{value}\"]"))
        {
            dom::focus(&again);
        }
    }

    fn pick(self: &Rc<Self>, from: &Element, change: impl FnOnce(&mut Look)) {
        let mut next = self.ui.borrow().look.clone();
        change(&mut next);
        // Through the same gate a saved look comes through.
        let next = look::normalize(&next.value(), self.epub);
        self.restyle(next);
        self.refill_look(from);
    }

    pub(super) fn panel_pressed(self: &Rc<Self>, from: &Element) {
        let Some(control) = from.closest("button").ok().flatten() else { return };
        let data = |name: &str| control.get_attribute(name);
        if let Some(page) = data("data-go").and_then(|p| p.parse().ok()) {
            self.panels.close_menu();
            self.panels.close_details();
            return self.go(page);
        }
        if let Some(id) = data("data-remove-bookmark") {
            return self.store.remove_bookmarks(&[id]);
        }
        if let Some(id) = data("data-remove-note") {
            return self.store.remove_note(&id);
        }
        if let Some(id) = data("data-quality") {
            if let Some(Source::Pdf(pdf)) = self.source() {
                pdf.set_quality(match id.as_str() {
                    "low" => Quality::Low,
                    "medium" => Quality::Medium,
                    _ => Quality::High,
                });
            }
            self.panels.close_menu();
            return;
        }
        if let Some(theme) = data("data-theme-pick") {
            return self.pick(&control, |l| {
                // The reader's own colours start from the ones on show.
                if theme == "custom" && l.theme != "custom" {
                    (l.page, l.text) = l.colors();
                }
                l.theme = theme;
            });
        }
        if let Some(part) = data("data-part") {
            self.panels.text_part.set(part == "text");
            return self.refill_look(&control);
        }
        if control.has_attribute("data-fix") {
            return self.pick(&control, |l| l.text = look::text_for(&l.page));
        }
        if let Some(font) = data("data-font") {
            return self.pick(&control, |l| l.font = font);
        }
        if let Some(step) = data("data-size-step").and_then(|s| s.parse::<f64>().ok()) {
            return self.pick(&control, |l| l.size += step * 0.1);
        }
        if let Some(line) = data("data-line").and_then(|s| s.parse::<f64>().ok()) {
            return self.pick(&control, |l| l.line = line);
        }
        if let Some(around) = data("data-around-pick") {
            return self.pick(&control, |l| l.around = around);
        }
        if control.has_attribute("data-reset") {
            let panel = control.closest(".lib-look").ok().flatten();
            self.restyle(look::default_look(self.epub));
            if let Some(panel) = panel {
                panel.set_inner_html(&self.look_body());
            }
            return;
        }
        if control.has_attribute("data-sync-off") {
            self.store.set_off(!self.store.off());
            return self.fill_sync("idle");
        }
        if let Some(step) = data("data-sync") {
            match step.as_str() {
                "ask" => self.fill_sync("confirming"),
                "cancel" => self.fill_sync("idle"),
                _ => {
                    self.fill_sync("working");
                    let reader = self.clone();
                    spawn_local(async move {
                        let done = reader.store.remove_synced().await;
                        reader.fill_sync(if done { "done" } else { "failed" });
                    });
                }
            }
        }
    }

    pub(super) fn panel_typed(self: &Rc<Self>, from: &Element) {
        let Some(which) = from.get_attribute("data-color") else { return };
        let hex = from.unchecked_ref::<HtmlInputElement>().value();
        let mut next = self.ui.borrow().look.clone();
        match which.as_str() {
            "text" => next.text = hex,
            "around" => next.around_color = hex,
            _ => {
                // Text that read on the old page follows it across to dark or light.
                if look::contrast(&next.text, &next.page) >= 4.5 && look::contrast(&next.text, &hex) < 4.5 {
                    next.text = look::text_for(&hex);
                }
                next.page = hex;
            }
        }
        self.restyle(look::normalize(&next.value(), self.epub));
    }

    pub(super) fn panel_submitted(self: &Rc<Self>, form: &Element) {
        let Some(area) = find::<Element>(form, "[data-note]") else { return };
        let area: web_sys::HtmlTextAreaElement = area.unchecked_into();
        let text = area.value();
        if text.trim().is_empty() {
            return;
        }
        self.note(&text);
        area.set_value("");
    }

    /// Arrow keys in a radio group, and Tab kept inside the details sheet.
    pub(super) fn panel_key(self: &Rc<Self>, from: &Element, key: &KeyboardEvent) {
        let code = key.key();
        if code == "Tab" {
            let sheet = self.panels.details.borrow().as_ref().map(|d| d.1.clone());
            if let Some(sheet) = sheet {
                let stops = tabbables(&sheet);
                let at = stops.iter().position(|s| s.is_same_node(Some(from)));
                let edge = if key.shift_key() { at == Some(0) } else { at.is_some_and(|a| a + 1 == stops.len()) };
                if (edge || at.is_none()) && !stops.is_empty() {
                    key.prevent_default();
                    let _ = stops[if key.shift_key() { stops.len() - 1 } else { 0 }].focus();
                }
            }
            return;
        }
        let Some(group) = from.closest("[role=radiogroup]").ok().flatten() else { return };
        let radios: Vec<HtmlElement> = all(&group, "[role=radio]");
        let Some(at) = radios.iter().position(|r| r.is_same_node(Some(from))) else { return };
        let rtl = document().document_element().and_then(|e| e.get_attribute("dir")).as_deref() == Some("rtl");
        let count = radios.len();
        let (next, back) = ((at + 1) % count, (at + count - 1) % count);
        let to = match code.as_str() {
            "ArrowDown" => next,
            "ArrowUp" => back,
            "ArrowRight" => {
                if rtl {
                    back
                } else {
                    next
                }
            }
            "ArrowLeft" => {
                if rtl {
                    next
                } else {
                    back
                }
            }
            "Home" => 0,
            "End" => count - 1,
            _ => return,
        };
        key.prevent_default();
        radios[to].click();
    }

    /* ─── Details ─────────────────────────────────────────────────────────────────────────────────────────────── */

    pub(super) fn open_details(self: &Rc<Self>, trigger: &Element) {
        let t = use_t("c-library");
        let opener = if trigger.closest("[data-panel]").ok().flatten().is_some() {
            self.root.query_selector("[data-menu=more]").ok().flatten().unwrap_or_else(|| trigger.clone())
        } else {
            trigger.clone()
        };
        self.panels.close_menu();
        self.panels.close_details();
        let info = &self.info;
        let cover = match &info.cover_url {
            Some(url) => format!(r#"<img src="{}" alt="">"#, esc(url)),
            None => format!(
                r#"<div class="lib-reader__details-fallback" style="--book-hue:{}">{}<strong>{}</strong></div>"#,
                info.hue,
                markup(Icon::BookOpen, "size-4"),
                esc(&info.title)
            ),
        };
        let kicker = if info.curated {
            t.s("rmh-archive", "RMH Studios archive")
        } else {
            t.s("community-library", "Community library")
        };
        let uploader = info.uploaded_by.as_ref().and_then(|u| {
            let name = u.name.clone().filter(|n| !n.is_empty());
            name.or_else(|| u.handle.as_ref().filter(|h| !h.is_empty()).map(|h| format!("@{h}")))
        });
        let description = if info.description.is_empty() {
            String::new()
        } else {
            format!(r#"<p class="lib-reader__details-description" dir="auto">{}</p>"#, esc(&info.description))
        };
        let uploader = uploader.map_or_else(String::new, |u| {
            format!(
                r#"<p class="lib-reader__details-uploader">{}</p>"#,
                esc(&t.with("added-by", "Added by {{uploader}}", &[("uploader", &u)]))
            )
        });
        let count = match self.num_pages() {
            0 => info.pages,
            n => n,
        };
        let chapters = self.ui.borrow().chapters.clone();
        let contents = if chapters.is_empty() {
            String::new()
        } else {
            let rows: String = chapters
                .iter()
                .map(|c| {
                    format!(
                        r#"<button type="button" style="padding-inline-start:{}px" data-go="{}"><span dir="auto">{}</span><small>{}</small></button>"#,
                        12 + c.depth * 12,
                        c.page,
                        esc(&c.title),
                        c.page
                    )
                })
                .collect();
            format!(
                r#"<nav class="lib-reader__details-toc" aria-label="{}"><h3>{}</h3>{rows}</nav>"#,
                esc(t.s("table-of-contents", "Table of contents")),
                esc(t.s("contents", "Contents"))
            )
        };
        let html = format!(
            r#"<aside class="lib-reader__details" role="dialog" aria-modal="true" aria-labelledby="reader-details-title" tabindex="-1"><button type="button" class="lib-reader__btn lib-reader__details-close" data-do="close-details" aria-label="{}">{}</button><div class="lib-reader__details-cover">{cover}</div><p class="lib-reader__details-kicker">{}</p><h2 id="reader-details-title" dir="auto">{}</h2>{description}{uploader}<dl class="lib-reader__details-meta"><div><dt>{}</dt><dd>{}</dd></div><div><dt>{}</dt><dd>{}</dd></div></dl>{contents}<div data-sync-section></div></aside>"#,
            esc(t.s("close-book-details", "Close book details")),
            markup(Icon::X, "size-4"),
            esc(kicker),
            esc(&info.title),
            esc(t.s("length", "Length")),
            esc(&t.count("page-count", "{{count}} page", "{{count}} pages", count as usize)),
            esc(t.s("format", "Format")),
            info.format.to_uppercase(),
        );
        let overlay = dom::build(r#"<div class="lib-reader__details-overlay" data-do="close-details"></div>"#);
        let (Some(overlay), Some(sheet)) = (overlay, dom::build(&html)) else { return };
        let _ = self.root.append_child(&overlay);
        let _ = self.root.append_child(&sheet);
        dom::focus(&sheet);
        *self.panels.details.borrow_mut() = Some((overlay, sheet, opener));
        self.fill_sync("idle");
    }

    /// The place-and-notes sync controls, for a member.
    fn fill_sync(&self, removal: &str) {
        let sheet = self.panels.details.borrow().as_ref().map(|d| d.1.clone());
        let Some(section) = sheet.and_then(|s| find::<Element>(&s, "[data-sync-section]")) else { return };
        if !self.store.member() {
            return;
        }
        let t = use_t("reading-sync");
        let off = self.store.off();
        let hint = if off {
            t.s("device-only-on-hint", "Nothing from this book is sent to your account from this device.")
        } else {
            t.s("device-only-off-hint", "Your place, bookmarks and notes follow you to your other devices.")
        };
        let button = |variant: Variant, data: &str, label: &str, disabled: bool| {
            format!(
                r#"<button type="button" data-slot="button" data-variant="{}" class="{}" {data} {}>{}</button>"#,
                variant.name(),
                variant.class(Size::Default),
                if disabled { "disabled" } else { "" },
                esc(label)
            )
        };
        let removing = if removal == "confirming" || removal == "working" {
            let busy = removal == "working";
            format!(
                r#"<div role="group" aria-labelledby="reader-sync-question"><p id="reader-sync-question" class="t-body text-site-text">{}</p><div class="mt-3 flex gap-2">{}{}</div></div>"#,
                esc(t.s("remove-question", "Remove the synced place and notes for this book from your account? Copies on your devices stay, and syncing turns off on this one.")),
                button(Variant::Danger, r#"data-sync="remove""#, t.s("remove-confirm", "Remove"), busy),
                button(Variant::Ghost, r#"data-sync="cancel""#, t.s("remove-cancel", "Cancel"), busy),
            )
        } else {
            button(Variant::Default, r#"data-sync="ask""#, t.s("remove-synced", "Remove synced place and notes"), false)
        };
        let said = match removal {
            "done" => t.s("remove-done", "Removed from your account."),
            "failed" => t.s("remove-failed", "Could not remove them. Try again."),
            _ => "",
        };
        section.set_inner_html(&format!(
            r#"<section class="mt-8 border-t border-site-border pt-5"><h3 class="t-label">{}</h3><div class="mt-3 flex items-center justify-between gap-4"><span id="reader-sync-off-label" class="t-body text-site-text">{}</span><button type="button" role="switch" data-slot="switch" data-sync-off aria-checked="{off}" aria-labelledby="reader-sync-off-label" class="{}"><span aria-hidden="true" class="{}"></span></button></div><p class="t-meta mt-2">{}</p><div class="mt-4">{removing}<p role="status" aria-live="polite" class="t-meta mt-2">{}</p></div></section>"#,
            esc(t.s("sync-heading", "Place and notes")),
            esc(t.s("device-only-label", "Keep my place and notes on this device only")),
            switch_class(off),
            thumb_class(off),
            esc(hint),
            esc(said),
        ));
    }
}

/* ─── Around the book ─────────────────────────────────────────────────────────────────────────────────────────── */

/// A page, small, as the stage shows it.
fn small(canvas: &HtmlCanvasElement) -> Option<Pixels> {
    if canvas.width() == 0 {
        return None;
    }
    let width = 40u32;
    let height = ((f64::from(width * canvas.height()) / f64::from(canvas.width())).round() as u32).max(1);
    let copy: JsValue = document().create_element("canvas").ok()?.into();
    js::set(&copy, "width", width);
    js::set(&copy, "height", height);
    let context = js::call(&copy, "getContext", &["2d".into()]).ok()?;
    js::set(&context, "imageSmoothingQuality", "medium");
    let args = [canvas.clone().into(), 0.into(), 0.into(), width.into(), height.into()];
    js::call(&context, "drawImage", &args).ok()?;
    let data = js::call(&context, "getImageData", &[0.into(), 0.into(), width.into(), height.into()]).ok()?;
    let data = js_sys::Uint8ClampedArray::new(&js::get(&data, "data")).to_vec();
    Some(Pixels { width: width as usize, height: height as usize, data })
}

/// Lays a backdrop into the layer behind, then fades to it.
fn show_backdrop(reader: &Reader, pixels: &Pixels) -> Option<()> {
    let holder = match reader.root.query_selector(".lib-reader__backdrop").ok().flatten() {
        Some(holder) => holder,
        None => {
            let holder = dom::build(
                r#"<div class="lib-reader__backdrop" aria-hidden="true"><canvas></canvas><canvas></canvas></div>"#,
            )?;
            reader.root.prepend_with_node_1(&holder).ok()?;
            holder
        }
    };
    let layers: Vec<HtmlCanvasElement> = all(&holder, "canvas");
    let next = 1 - reader.panels.front.get();
    let canvas = layers.get(next)?;
    let small: JsValue = document().create_element("canvas").ok()?.into();
    js::set(&small, "width", pixels.width as u32);
    js::set(&small, "height", pixels.height as u32);
    let pen = js::call(&small, "getContext", &["2d".into()]).ok()?;
    let size = [(pixels.width as u32).into(), (pixels.height as u32).into()];
    let image = js::call(&pen, "createImageData", &size).ok()?;
    js_sys::Uint8ClampedArray::new(&js::get(&image, "data")).copy_from(&pixels.data);
    js::call(&pen, "putImageData", &[image, 0.into(), 0.into()]).ok()?;
    // Ten times larger before the browser stretches it, or the pixels show as a grid.
    let (width, height) = (pixels.width as u32 * 10, pixels.height as u32 * 10);
    canvas.set_width(width);
    canvas.set_height(height);
    let context = js::call(canvas, "getContext", &["2d".into()]).ok()?;
    js::set(&context, "imageSmoothingQuality", "high");
    js::call(&context, "drawImage", &[small, 0.into(), 0.into(), width.into(), height.into()]).ok()?;
    let _ = canvas.set_attribute("data-front", "true");
    let _ = layers.get(1 - next)?.remove_attribute("data-front");
    reader.panels.front.set(next);
    Some(())
}

/// What surrounds the book: the site's theme, the page's colour, one colour, or what the pages on show give.
pub fn surround(reader: &Reader) {
    let (chosen, shown, source) = {
        let ui = reader.ui.borrow();
        (ui.look.clone(), ui.shown.clone(), ui.source.clone())
    };
    let (page, text) = chosen.colors();
    let from_pages = chosen.around == "average" || chosen.around == "blur";
    let mut ground: Option<(String, Option<String>)> = match chosen.around.as_str() {
        "site" => None,
        "custom" => Some((chosen.around_color.clone(), None)),
        _ => Some((page.clone(), Some(text.clone()))),
    };
    let mut backdrop = false;
    if from_pages {
        let images: Vec<_> = [shown.left, shown.right]
            .into_iter()
            .filter(|n| *n > 0)
            .filter_map(|n| match &source {
                Some(Source::Pdf(pdf)) => super::pdf::PdfPages(pdf.clone()).image(n),
                Some(Source::Epub(epub)) => super::epub::EpubSource(epub.clone()).image(n),
                None => None,
            })
            .collect();
        let key: Vec<u32> = images.iter().map(|i| i.id).collect();
        let seen = reader.panels.seen.borrow().clone();
        let style_key = format!("{}{page}{text}{}", chosen.around, chosen.theme);
        let average = match seen {
            Some((ids, held)) if ids == key && held.starts_with(&style_key) => Some(held[style_key.len()..].to_owned()),
            _ => {
                let pages: Vec<Pixels> = images
                    .iter()
                    .filter_map(|image| {
                        let mut pixels = small(&image.canvas)?;
                        if !reader.epub && chosen.theme != "original" {
                            look::ink_pixels(&mut pixels, &page, &text, &image.pictures);
                        }
                        Some(pixels)
                    })
                    .collect();
                let average = look::average(&pages);
                if let Some(average) = &average {
                    *reader.panels.seen.borrow_mut() = Some((key, style_key + average));
                    if chosen.around == "blur" {
                        show_backdrop(reader, &look::backdrop(&pages, average));
                    }
                }
                // While the next pages are drawn, the last surroundings stay.
                average.or_else(|| reader.panels.seen.borrow().as_ref().map(|s| s.1[s.1.len() - 7..].to_owned()))
            }
        };
        if let Some(average) = average {
            ground = Some((average, None));
            backdrop = chosen.around == "blur";
        }
    }
    if !backdrop && let Ok(Some(holder)) = reader.root.query_selector(".lib-reader__backdrop") {
        holder.remove();
        reader.panels.seen.borrow_mut().take();
    }
    let style: String = ground
        .map(|(ground, ink)| {
            look::ground_style(&ground, ink.as_deref()).into_iter().map(|(n, v)| format!("{n}:{v};")).collect()
        })
        .unwrap_or_default();
    dom::set_attr(&reader.root, "style", (!style.is_empty()).then_some(style.as_str()));
}
