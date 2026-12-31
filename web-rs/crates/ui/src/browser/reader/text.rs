//! The text view (`components/reading/ReaderTextView.tsx`): the same book as selectable text, a PDF page or an EPUB
//! chapter at a time. Highlights, margin notes and Listen work on this text: it says `rmh:reader-text` on the reader
//! each time a part is on screen, and keeps `[data-reader-tools]` in its bar for their controls.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlSelectElement, KeyboardEvent};

use super::epub::Face;
use super::{Reader, js};
use crate::browser::dom::{self, all, find, set_attr};
use crate::browser::listen;
use crate::calc::html::esc;
use crate::calc::reader::find::{Range, paragraph_offset};
use crate::calc::reader::look::{self, Look};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::{Size, Variant};

/// Fewer characters than this on a page means no usable text layer.
const MIN_TEXT: usize = 12;

#[derive(Default)]
pub struct TextView {
    view: RefCell<Option<Element>>,
    unit: Cell<u32>,
    generation: Cell<u32>,
    /// The match the find panel last chose.
    jump: Cell<Option<(u32, Range)>>,
    /// The reader's colours and type, as custom properties.
    style: RefCell<String>,
}

impl TextView {
    pub fn is_open(&self) -> bool {
        self.view.borrow().is_some()
    }

    /// Takes on the reader's look (`textViewStyle`).
    pub fn dress(&self, chosen: &Look, faces: &[Face]) {
        let (page, text) = chosen.colors();
        let mut style = format!("--rf-text-size:{};", chosen.size);
        if let Some(face) = faces.iter().find(|f| f.id == chosen.font) {
            let generic = if face.kind == "serif" { "serif" } else { "sans-serif" };
            style += &format!("--rf-text-font:'{}', {generic};", face.family);
        }
        if chosen.line != 0.0 {
            style += &format!("--rf-text-line:{};", chosen.line);
        }
        if chosen.theme != "original" {
            for (name, value) in look::ground_style(&page, Some(&text)) {
                style += &format!("{name}:{value};");
            }
        }
        if let Some(view) = self.view.borrow().as_ref() {
            let _ = view.set_attribute("style", &style);
        }
        *self.style.borrow_mut() = style;
    }

    fn close(&self) -> bool {
        self.generation.set(self.generation.get() + 1);
        match self.view.borrow_mut().take() {
            Some(view) => {
                view.remove();
                clear_mark();
                true
            }
            None => false,
        }
    }
}

fn clear_mark() {
    let highlights = js::path(window().unchecked_ref(), "CSS.highlights");
    if highlights.is_object() {
        let _ = js::call(&highlights, "delete", &["rf-find".into()]);
    }
}

fn icon_button(act: &str, label: &str, icon: Icon) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{}" data-text="{act}" aria-label="{}">{}</button>"#,
        Variant::Ghost.class(Size::IconSm),
        esc(label),
        markup(icon, "size-4 rtl:-scale-x-100")
    )
}

impl Reader {
    pub(super) fn toggle_text(self: &Rc<Self>) {
        if self.text.close() {
            return;
        }
        let t = use_t("f-reading");
        let count = self.units();
        if count == 0 {
            return;
        }
        let name = if self.is_pdf() { t.s("unit-page", "Page") } else { t.s("unit-chapter", "Chapter") };
        let options: String =
            (1..=count).map(|n| format!(r#"<option value="{n}">{} {n}</option>"#, esc(name))).collect();
        let region = t.with("text-view-region", "Text view of {{title}}", &[("title", &self.info.title)]);
        let html = format!(
            r#"<div class="rf-textview" role="region" aria-label="{}" style="{}"><div class="surface-chrome flex flex-wrap items-center gap-2 px-3 py-2"><button type="button" data-slot="button" data-variant="ghost" data-size="sm" class="{}" data-text="back">{}{}</button><div class="ms-auto flex items-center gap-1">{}<select class="rd-input rd-select" data-unit-select aria-label="{}">{options}</select>{}</div><span data-reader-tools></span></div><div class="relative min-h-0 flex-1"><div class="h-full overflow-y-auto" tabindex="0" aria-label="{}"><div class="mx-auto max-w-2xl px-4 py-6"><p role="status" class="sr-only" data-loading></p><div data-note-line></div><div class="rf-textview__body" dir="auto"></div></div></div></div></div>"#,
            esc(&region),
            esc(&self.text.style.borrow()),
            Variant::Ghost.class(Size::Sm),
            markup(Icon::ArrowLeft, "size-4 rtl:-scale-x-100"),
            esc(t.s("back-to-book", "Back to the book")),
            icon_button("prev", &t.with("prev-unit", "Previous {{unit}}", &[("unit", &name)]), Icon::ChevronLeft),
            esc(&t.with("go-to-unit", "Go to {{unit}}", &[("unit", &name)])),
            icon_button("next", &t.with("next-unit", "Next {{unit}}", &[("unit", &name)]), Icon::ChevronRight),
            esc(t.s("text-view-scroll", "Book text")),
        );
        let Some(view) = dom::build(&html) else { return };
        let _ = self.stage.append_child(&view);
        // The page-turn arrows must not fire behind this view.
        listen(&view, "keydown", false, |event| {
            let key: &KeyboardEvent = event.unchecked_ref();
            if matches!(key.key().as_str(), "ArrowLeft" | "ArrowRight") {
                event.stop_propagation();
            }
        });
        if let Some(select) = find::<Element>(&view, "select") {
            let reader = self.clone();
            listen(&select, "change", false, move |event| {
                let Some(select) = event.target() else { return };
                if let Ok(unit) = select.unchecked_into::<HtmlSelectElement>().value().parse() {
                    reader.show_unit(unit);
                }
            });
        }
        *self.text.view.borrow_mut() = Some(view);
        let unit = self.text.jump.get().map_or_else(|| self.current_unit(), |j| j.0);
        self.show_unit(unit);
    }

    fn show_unit(self: &Rc<Self>, unit: u32) {
        let count = self.units();
        let unit = unit.clamp(1, count.max(1));
        let Some(view) = self.text.view.borrow().clone() else { return };
        let t = use_t("f-reading");
        let generation = self.text.generation.get() + 1;
        self.text.generation.set(generation);
        self.text.unit.set(unit);
        if let Some(select) = find::<HtmlSelectElement>(&view, "select") {
            select.set_value(&unit.to_string());
        }
        for (act, off) in [("prev", unit <= 1), ("next", unit >= count)] {
            if let Some(button) = find::<Element>(&view, &format!("[data-text={act}]")) {
                set_attr(&button, "disabled", off.then_some(""));
            }
        }
        let say = |selector: &str, text: &str| {
            if let Some(line) = find::<Element>(&view, selector) {
                line.set_text_content(Some(text));
            }
        };
        say("[data-loading]", t.s("loading-text", "Loading text…"));
        say("[data-note-line]", "");
        say(".rf-textview__body", "");
        clear_mark();
        let reader = self.clone();
        spawn_local(async move {
            let text = reader.unit_text(unit).await;
            if reader.text.generation.get() != generation {
                return;
            }
            let Some(body) = find::<Element>(&view, ".rf-textview__body") else { return };
            if let Some(loading) = find::<Element>(&view, "[data-loading]") {
                loading.set_text_content(Some(""));
            }
            if text.chars().filter(|c| !c.is_whitespace()).count() < MIN_TEXT {
                if let Some(note) = find::<Element>(&view, "[data-note-line]") {
                    note.set_inner_html(&format!(
                        r#"<div class="border-y border-site-border py-5 text-site-text-muted" role="note"><p class="font-semibold text-site-text">{}</p><p class="mt-1">{}</p></div>"#,
                        esc(t.s("no-text-layer", "No selectable text here")),
                        esc(t.s("no-text-layer-hint", "This page is a scanned image with no text layer, so it cannot be highlighted or annotated. Pages that do have text can be.")),
                    ));
                }
                return;
            }
            let paragraphs: String = text
                .split("\n\n")
                .map(|p| p.trim_matches('\n'))
                .filter(|p| !p.is_empty())
                .map(|p| format!("<p>{}</p>", esc(p)))
                .collect();
            body.set_inner_html(&paragraphs);
            reader.paint_mark(&body, &text);
            let key = format!("{}{unit}", if reader.is_pdf() { 'p' } else { 'c' });
            let detail = js::object(&[
                ("slug", reader.info.slug.as_str().into()),
                ("unit", key.into()),
                ("body", body.into()),
            ]);
            let options = js::object(&[("detail", detail), ("bubbles", true.into())]);
            let class = js::get(window().unchecked_ref(), "CustomEvent");
            if let Ok(event) = js::construct(&class, &["rmh:reader-text".into(), options]) {
                let _ = js::call(&reader.root, "dispatchEvent", &[event]);
            }
        });
    }

    /// The find panel chose a match: the text view, if open, goes to it.
    pub(super) fn mark(self: &Rc<Self>, unit: u32, range: Range) {
        self.text.jump.set(Some((unit, range)));
        if self.text.is_open() {
            self.show_unit(unit);
        }
    }

    pub(super) fn unmark(&self) {
        self.text.jump.set(None);
        clear_mark();
    }

    fn paint_mark(&self, body: &Element, text: &str) {
        let Some((unit, range)) = self.text.jump.get() else { return };
        if unit != self.text.unit.get() {
            return;
        }
        let paragraphs: Vec<Element> = all(body, "p");
        // Where an offset of the laid-out text is: each paragraph is followed by one character that is not there.
        let at = |offset: usize| -> Option<(JsValue, u32)> {
            let mut before = 0;
            for p in &paragraphs {
                let node = p.first_child()?;
                let length = p.text_content()?.encode_utf16().count();
                if offset <= before + length {
                    return Some((node.into(), (offset - before) as u32));
                }
                before += length + 1;
            }
            None
        };
        let start = at(paragraph_offset(text, range.start));
        let end = at(paragraph_offset(text, range.end));
        let (Some(start), Some(end)) = (start, end) else { return };
        let marked = || -> js::Res<()> {
            let painted = js::call(document().unchecked_ref(), "createRange", &[])?;
            js::call(&painted, "setStart", &[start.0.clone(), start.1.into()])?;
            js::call(&painted, "setEnd", &[end.0.clone(), end.1.into()])?;
            let highlight = js::construct(&js::get(window().unchecked_ref(), "Highlight"), &[painted])?;
            let highlights = js::path(window().unchecked_ref(), "CSS.highlights");
            js::call(&highlights, "set", &["rf-find".into(), highlight])?;
            let parent = js::get(&start.0, "parentElement");
            js::call(&parent, "scrollIntoView", &[js::object(&[("block", "center".into())])])?;
            Ok(())
        };
        let _ = marked();
    }

    pub(super) fn text_pressed(self: &Rc<Self>, from: &Element) {
        let Some(control) = from.closest("[data-text]").ok().flatten() else { return };
        let unit = self.text.unit.get();
        match control.get_attribute("data-text").as_deref() {
            Some("back") => {
                self.text.close();
                self.update_bar();
                if let Ok(Some(button)) = self.root.query_selector("[data-do=text], [data-menu=more]") {
                    dom::focus(&button);
                }
            }
            Some("prev") => self.show_unit(unit.saturating_sub(1)),
            Some("next") => self.show_unit(unit + 1),
            _ => {}
        }
    }
}
