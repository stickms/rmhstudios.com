//! The GIF: the picker over the composer and the chosen one under the field
//! (`components/feed/GifPicker.tsx`, `compose/{GifAttachment,GifDescriptionField}.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

use super::extras::{icon_button, redraw};
use super::popover::Menu;
use super::tools::{Place, Tool, word};
use super::{Composer, Surface};
use crate::browser::api;
use crate::browser::dom::{self, esc, on};
use crate::calc::compose::{self, Attachment, MAX_ALT, Poll};
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button;

pub(super) const GIF: Tool = Tool {
    id: "gif",
    group: 1,
    place: |c| Some(if c.surface() == Surface::Row { Place::Both } else { Place::Menu }),
    icon: Icon::Gif,
    label: |c| match c.surface() {
        Surface::Row => word("menu-add-gif", "Add GIF"),
        Surface::Dialog => word("attach-gif-title", "Add a GIF"),
    },
    enabled: |_| true,
    hint: None,
    checked: None,
    href: None,
    press: |c, arg, at| {
        if arg == "remove" {
            c.change(|post| {
                post.attachment = Attachment::None;
                post.gif_url.clear();
                post.gif_alt.clear();
            });
        } else {
            open(c, at);
        }
    },
    draw: Some(("gif", draw)),
};

#[derive(Deserialize)]
struct Found {
    url: String,
    preview: String,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Deserialize)]
struct Page {
    results: Vec<Found>,
    next: Option<String>,
}

/// One open picker.
struct Picker {
    panel: Element,
    query: RefCell<String>,
    next: RefCell<Option<String>>,
    /// The request whose answer is wanted.
    seq: Cell<u32>,
    loading: Cell<bool>,
    timer: Cell<Option<TimeoutHandle>>,
}

fn open(composer: &Composer, at: &Element) {
    // In the dialog the menu row that asked is gone by now; the panel hangs off the three dots.
    let anchor = dom::find::<Element>(composer.root(), "[data-act=more]")
        .filter(|_| composer.surface() == Surface::Dialog)
        .unwrap_or_else(|| at.clone());
    let composer = composer.clone();
    let popover = composer.menu().clone();
    pick_gif(&popover, &anchor, Side::Bottom, move |url, alt| {
        composer.change(|post| {
            post.attachment = Attachment::Gif;
            post.gif_url = url;
            post.gif_alt = alt;
            post.poll = Poll::default();
        });
        composer.ask_alt_rule();
    });
}

/// The search and grid of GIFs by `anchor`; `chosen` hears the address and the description.
pub fn pick_gif(
    popover: &super::popover::Popover,
    anchor: &Element,
    side: Side,
    chosen_one: impl Fn(String, String) + 'static,
) {
    let label = word("menu-add-gif", "Add GIF");
    let spec = Menu { role: "dialog", label, class: "w-80 p-0", side, align: Align::Start, focus: false };
    let html = [
        r#"<div class="p-4"><div class="flex items-center justify-between gap-2 mb-2"><div class="relative flex-1">"#,
        &markup(Icon::Search, "absolute start-3 top-1/2 -translate-y-1/2 w-4 h-4 text-site-text-muted"),
        r#"<input aria-label=""#,
        &esc(word("field-search-gifs", "Search GIFs")),
        r#"" placeholder=""#,
        &esc(word("gif-search-placeholder", "Search GIFs...")),
        r#"" class="w-full surface-field text-site-text placeholder:text-site-text-muted text-sm rounded-site-sm ps-9 pe-3 py-2 outline-none focus:border-site-accent transition-colors"></div></div><div data-list class="h-72 overflow-y-auto"><div data-said></div><div data-grid class="grid grid-cols-2 gap-1"></div><div data-loading class="grid grid-cols-2 gap-1 mt-1"><div class="rounded-site-sm bg-site-bg-subtle h-24"></div><div class="rounded-site-sm bg-site-bg-subtle h-24"></div></div></div></div>"#,
    ]
    .concat();
    let Some(panel) = popover.open(anchor, &spec, &html) else { return };
    let Some(field) = dom::find::<HtmlInputElement>(&panel, "input") else { return };
    let _ = field.focus();
    let picker = Rc::new(Picker {
        panel: panel.clone(),
        query: RefCell::default(),
        next: RefCell::default(),
        seq: Cell::new(0),
        loading: Cell::new(false),
        timer: Cell::new(None),
    });
    soon(&picker);
    let (this, typed) = (picker.clone(), field.clone());
    let input = on(&field, "input", move |_| {
        *this.query.borrow_mut() = typed.value();
        soon(&this);
    });
    let held = popover.clone();
    let click = on(&panel, "click", move |event| {
        let chosen = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[data-url]").ok()?);
        let Some(chosen) = chosen else { return };
        let url = chosen.get_attribute("data-url").unwrap_or_default();
        let alt = clean(&chosen.get_attribute("data-alt").unwrap_or_default());
        held.close();
        chosen_one(url, alt);
    });
    let mut listeners = vec![input, click];
    if let Some(list) = dom::find::<Element>(&panel, "[data-list]") {
        let this = picker;
        listeners.push(on(&list, "scroll", move |_| further(&this)));
    }
    popover.listen(listeners);
}

/// The provider's description as the field takes it: one line, no longer than the limit.
fn clean(description: &str) -> String {
    let line = description.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(MAX_ALT).collect()
}

/// A fresh set, a moment after the typing stops.
fn soon(picker: &Rc<Picker>) {
    if let Some(timer) = picker.timer.take() {
        timer.clear();
    }
    let this = picker.clone();
    let run = move || {
        if this.panel.is_connected() {
            fetch(&this, None);
        }
    };
    picker.timer.set(set_timeout_with_handle(run, Duration::from_millis(300)).ok());
}

/// The next page once the end of the list is near.
fn further(picker: &Rc<Picker>) {
    let next = picker.next.borrow().clone();
    let Some(list) = dom::find::<Element>(&picker.panel, "[data-list]") else { return };
    if next.is_some() && !picker.loading.get() && list.scroll_height() - list.scroll_top() - list.client_height() < 8 {
        fetch(picker, next);
    }
}

fn fetch(picker: &Rc<Picker>, pos: Option<String>) {
    let seq = picker.seq.get() + 1;
    picker.seq.set(seq);
    picker.loading.set(true);
    let show = |part: &str, on: bool| {
        if let Some(part) = dom::find::<Element>(&picker.panel, part) {
            dom::set_attr(&part, "hidden", (!on).then_some(""));
        }
    };
    show("[data-loading]", true);
    let encode = |text: &str| String::from(js_sys::encode_uri_component(text));
    let mut asked = Vec::new();
    let query = picker.query.borrow().clone();
    if !compose::trim(&query).is_empty() {
        asked.push(["q=", &encode(compose::trim(&query))].concat());
    }
    if let Some(pos) = &pos {
        asked.push(["pos=", &encode(pos)].concat());
    }
    let mut path = "/api/gif/search".to_owned();
    if !asked.is_empty() {
        path.extend(["?", &asked.join("&")]);
    }
    let picker = picker.clone();
    leptos::task::spawn_local(async move {
        let answer = api::raw("GET", &path, None, &[], Some(15_000)).await;
        if seq != picker.seq.get() || !picker.panel.is_connected() {
            return;
        }
        picker.loading.set(false);
        if answer.as_ref().is_ok_and(|a| a.status == 503) {
            let said = esc(word("gif-unavailable", "GIF search is not available right now."));
            picker.panel.set_inner_html(&[r#"<p class="t-body p-4 text-site-text-muted">"#, &said, "</p>"].concat());
            return;
        }
        let page = answer.ok().filter(|a| a.ok()).and_then(|a| serde_json::from_value::<Page>(a.body).ok());
        let (Some(grid), Some(said)) =
            (dom::find::<Element>(&picker.panel, "[data-grid]"), dom::find::<Element>(&picker.panel, "[data-said]"))
        else {
            return;
        };
        if let Some(loading) = dom::find::<Element>(&picker.panel, "[data-loading]") {
            let _ = loading.set_attribute("hidden", "");
        }
        let Some(page) = page else {
            said.set_inner_html(
                &[
                    r#"<div class="flex items-center justify-center gap-2 py-6 text-site-text-muted text-xs">"#,
                    &markup(Icon::ImageOff, "w-4 h-4"),
                    &esc(word("gif-search-failed", "Could not load GIFs. Try again.")),
                    "</div>",
                ]
                .concat(),
            );
            grid.set_inner_html("");
            return;
        };
        said.set_inner_html("");
        if pos.is_none() {
            grid.set_inner_html("");
            if page.results.is_empty() {
                let none = esc(word("gif-search-empty", "No GIFs found"));
                said.set_inner_html(
                    &[r#"<div class="py-6 text-center text-xs text-site-text-muted">"#, &none, "</div>"].concat(),
                );
            }
        }
        let mut html = String::new();
        for found in &page.results {
            let description = found.description.as_deref().unwrap_or_default();
            let name = if description.is_empty() { word("gif-alt", "GIF") } else { description };
            html.extend([r#"<button type="button" data-url=""#, &esc(&found.url), "\" data-alt=\"", &esc(description)]);
            html.extend([r#"" class="arrive block rounded-site-sm overflow-hidden border border-site-border hover:border-site-accent transition-colors"><img src=""#, &esc(&found.preview)]);
            html.extend(["\" alt=\"", &esc(name), "\" loading=\"lazy\" class=\"w-full h-auto\"></button>"]);
        }
        let _ = grid.insert_adjacent_html("beforeend", &html);
        *picker.next.borrow_mut() = page.next;
        further(&picker);
    });
}

fn draw(composer: &Composer, slot: &Element) {
    if !slot.has_attribute("data-wired") {
        let _ = slot.set_attribute("data-wired", "");
        let (this, within) = (composer.clone(), slot.clone());
        composer.listen("input", move |event| {
            let input = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
            if let Some(input) = input.filter(|i| within.contains(Some(i))) {
                let alt = input.value();
                this.change(|post| post.gif_alt = alt);
            }
        });
    }
    // A restored draft asks the rule too.
    composer.ask_alt_rule();
    composer.read(|post| {
        let url = if post.has_gif() { compose::trim(&post.gif_url) } else { "" };
        let t = use_t("gif-descriptions");
        redraw(slot, url, || {
            let remove = [button::GHOST_ICON_SM, " absolute top-1 right-1 rounded-full bg-site-media-scrim-strong text-site-media-ink hover:bg-site-media-scrim-hover sm:size-auto"];
            [
                r#"<div class="mt-2"><div class="relative"><a href=""#,
                &esc(url),
                r#"" target="_blank" rel="noopener noreferrer" class="block rounded-site overflow-hidden"><img src=""#,
                &esc(url),
                r#"" loading="lazy" class="w-full max-h-72 object-contain"></a>"#,
                &icon_button("gif:remove", Icon::X, word("remove-gif-aria", "Remove GIF"), &remove.concat(), ""),
                r#"</div><div class="mt-2"><label for="cm-gif-alt" class="t-label">"#,
                &esc(t.s("describe-label", "Describe this GIF")),
                r#"</label><input id="cm-gif-alt" data-gif-alt-input="" data-slot="input" maxlength="1000" placeholder=""#,
                &esc(t.s("describe-placeholder", "What happens in the GIF")),
                r#"" aria-describedby="cm-gif-hint" value=""#,
                &esc(&post.gif_alt),
                r#"" class="flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text placeholder:text-site-text-muted aria-invalid:border-site-danger mt-1"><p id="cm-gif-hint" class="t-meta mt-1" aria-live="off"></p></div></div>"#,
            ]
            .concat()
        });
        let (Some(field), Some(hint)) =
            (dom::find::<HtmlInputElement>(slot, "input"), dom::find::<Element>(slot, "p"))
        else {
            return;
        };
        let missing = composer.requires_alt() && compose::trim(&post.gif_alt).is_empty();
        dom::set_attr(&field, "aria-invalid", missing.then_some("true"));
        if let Some(image) = dom::find::<Element>(slot, "img") {
            let alt = compose::trim(&post.gif_alt);
            let _ = image.set_attribute("alt", if alt.is_empty() { word("gif-alt", "GIF") } else { alt });
        }
        let said = if missing {
            t.s("describe-required", "A description is required.").to_owned()
        } else {
            let used = compose::length(&post.gif_alt).to_string();
            t.with("describe-count", "{{used}} / {{max}}", &[("used", &used), ("max", &"1000")]).into_owned()
        };
        hint.set_text_content(Some(&said));
    });
}
