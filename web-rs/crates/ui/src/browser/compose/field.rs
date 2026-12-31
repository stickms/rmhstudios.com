//! The text field: `@`, `#` and `:code` suggestions, closed codes becoming emoji, its caret and its height
//! (`components/feed/MentionTextarea.tsx`, `lib/feed/caret-coordinates.ts`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlTextAreaElement, KeyboardEvent};

use super::popover::{Menu, Popover};
use crate::browser::dom::{self, Listener, esc, on};
use crate::browser::{api, emoji_table, field as js_field};
use crate::calc::placement::{Align, Side};
use crate::calc::shortcode::{self, Sign, Trigger};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

const DEBOUNCE: Duration = Duration::from_millis(120);
const ROW: &str = "flex min-h-9 pointer-coarse:min-h-11 items-center gap-3 w-full rounded-site-sm px-3 py-2 \
    text-left transition-colors duration-site ";
const CHOSEN: &str = "bg-site-surface-hover";
const RESTING: &str = "hover:bg-site-surface-hover";

#[derive(Deserialize)]
struct User {
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
    username: Option<String>,
    #[serde(default, rename = "isVerified")]
    verified: bool,
}

#[derive(Deserialize)]
struct Tag {
    tag: String,
    count: usize,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Found {
    users: Vec<User>,
    tags: Vec<Tag>,
}

struct Suggestion {
    insert: String,
    row: String,
}

#[derive(Default)]
struct State {
    trigger: RefCell<Option<Trigger>>,
    suggestions: RefCell<Vec<Suggestion>>,
    active: Cell<usize>,
    seq: Cell<u32>,
    timer: Cell<Option<TimeoutHandle>>,
    anchor: RefCell<Option<Element>>,
    popover: Popover,
    panel: RefCell<Option<Element>>,
}

struct Field {
    input: HtmlTextAreaElement,
    state: State,
    /// Only `:code` suggests: a direct message has nobody to tag.
    codes_only: bool,
    /// Only `@` suggests: a game discussion has neither `#` nor `:`.
    at_only: bool,
    typed: Box<dyn Fn(String)>,
}

/// The caret as a byte of the value.
fn caret(input: &HtmlTextAreaElement, value: &str) -> usize {
    let place = input.selection_start().ok().flatten().map_or(usize::MAX, |p| p as usize);
    shortcode::byte_at(value, place)
}

fn caret_to(input: &HtmlTextAreaElement, value: &str, at: usize) {
    let (input, place) = (input.clone(), shortcode::place_of(value, at) as u32);
    request_animation_frame(move || {
        let _ = input.focus();
        let _ = input.set_selection_range(place, place);
    });
}

pub fn selected(input: &HtmlTextAreaElement) -> String {
    let value = input.value();
    let at =
        |place: Result<Option<u32>, JsValue>| shortcode::byte_at(&value, place.ok().flatten().unwrap_or(0) as usize);
    value.get(at(input.selection_start())..at(input.selection_end())).unwrap_or_default().to_owned()
}

/// `text` over the selection, the caret left after it.
pub fn insert(input: &HtmlTextAreaElement, text: &str, typed: impl FnOnce(String)) {
    let value = input.value();
    let at = |place: Result<Option<u32>, JsValue>| {
        place.ok().flatten().map_or(value.len(), |p| shortcode::byte_at(&value, p as usize))
    };
    let (next, to) = shortcode::insert(&value, text, at(input.selection_start()), at(input.selection_end()));
    typed(next.clone());
    caret_to(input, &next, to);
}

/// Grows with its text where the engine has no `field-sizing`.
pub fn grow(input: &HtmlTextAreaElement) {
    thread_local!(static NATIVE: Cell<Option<bool>> = const { Cell::new(None) });
    let native = NATIVE.get().unwrap_or_else(|| {
        let css = js_field(&window(), "CSS");
        let supports: Option<js_sys::Function> = js_field(&css, "supports").dyn_into().ok();
        let native = supports
            .and_then(|f| f.call2(&css, &"field-sizing".into(), &"content".into()).ok())
            .is_some_and(|v| v.is_truthy());
        NATIVE.set(Some(native));
        native
    });
    if !native {
        dom::set_style(input, "height", Some("auto"));
        dom::set_style(input, "height", Some(&dom::px(input.scroll_height().into())));
    }
}

/// The field of a direct message: `:code` suggestions and closed codes, no `@` or `#`.
pub fn attach_codes(input: &HtmlTextAreaElement, typed: Box<dyn Fn(String)>) -> Vec<Listener> {
    wire(input, true, false, typed, Box::new(|_| {}))
}

/// A field that offers `@` members only (`MentionTextarea`'s `atOnly`).
pub fn attach_at(input: &HtmlTextAreaElement, typed: Box<dyn Fn(String)>) -> Vec<Listener> {
    wire(input, false, true, typed, Box::new(|_| {}))
}

/// Wires the field. `typed` hears every new value, `keys` every key the list did not take.
pub fn attach(
    input: &HtmlTextAreaElement,
    typed: Box<dyn Fn(String)>,
    keys: Box<dyn Fn(KeyboardEvent)>,
) -> Vec<Listener> {
    wire(input, false, false, typed, keys)
}

fn wire(
    input: &HtmlTextAreaElement,
    codes_only: bool,
    at_only: bool,
    typed: Box<dyn Fn(String)>,
    keys: Box<dyn Fn(KeyboardEvent)>,
) -> Vec<Listener> {
    let field = Rc::new(Field { input: input.clone(), state: State::default(), codes_only, at_only, typed });
    let this = field.clone();
    let input_heard = on(input, "input", move |_| this.input());
    let this = field.clone();
    let key = on(input, "keydown", move |event| {
        let event: KeyboardEvent = event.unchecked_into();
        if !this.key(&event) {
            keys(event);
        }
    });
    let this = field.clone();
    let click = on(input, "click", move |_| this.sync());
    let this = field.clone();
    let blur = on(input, "blur", move |_| {
        // Late, so a press on a row lands first.
        let this = this.clone();
        set_timeout(move || this.close(), Duration::from_millis(120));
    });
    let focus = on(input, "focus", |_: Event| emoji_table::warm());
    if document().active_element().as_ref() == Some(input.as_ref()) {
        emoji_table::warm();
    }
    vec![input_heard, key, click, blur, focus]
}

impl Field {
    fn input(self: &Rc<Self>) {
        let value = self.input.value();
        let at = caret(&self.input, &value);
        let converted = emoji_table::loaded()
            .filter(|_| !self.at_only)
            .and_then(|table| shortcode::complete(&value, at, |name| table.emoji(name).map(str::to_owned)));
        if let Some((next, to)) = converted {
            (self.typed)(next.clone());
            self.close();
            caret_to(&self.input, &next, to);
            return;
        }
        (self.typed)(value);
        self.sync();
    }

    fn close(&self) {
        self.state.seq.set(self.state.seq.get() + 1);
        if let Some(timer) = self.state.timer.take() {
            timer.clear();
        }
        self.state.trigger.take();
        self.state.suggestions.take();
        self.state.panel.take();
        self.state.popover.close();
        if let Some(anchor) = self.state.anchor.take() {
            anchor.remove();
        }
    }

    /// Whether the key was the list's.
    fn key(self: &Rc<Self>, event: &KeyboardEvent) -> bool {
        let count = self.state.suggestions.borrow().len();
        if count == 0 || !self.state.popover.is_open() {
            return false;
        }
        let active = self.state.active.get();
        match event.key().as_str() {
            "ArrowDown" => self.choose((active + 1) % count),
            "ArrowUp" => self.choose((active + count - 1) % count),
            "Enter" | "Tab" => self.apply(active),
            "Escape" => self.close(),
            _ => return false,
        }
        event.prevent_default();
        true
    }

    fn sync(self: &Rc<Self>) {
        let value = self.input.value();
        let Some(trigger) = shortcode::trigger(&value, caret(&self.input, &value), false) else {
            return self.close();
        };
        if (self.codes_only && trigger.sign != Sign::Colon) || (self.at_only && trigger.sign != Sign::At) {
            return self.close();
        }
        if self.state.trigger.borrow().as_ref() == Some(&trigger) {
            return;
        }
        let seq = self.state.seq.get() + 1;
        self.state.seq.set(seq);
        if let Some(timer) = self.state.timer.take() {
            timer.clear();
        }
        self.place(&value, trigger.start);
        *self.state.trigger.borrow_mut() = Some(trigger.clone());
        self.show();
        let this = self.clone();
        let ask = move || {
            leptos::task::spawn_local(async move {
                let found = find(&trigger).await;
                if this.state.seq.get() != seq {
                    return;
                }
                let empty = found.is_empty();
                *this.state.suggestions.borrow_mut() = found;
                this.state.active.set(0);
                if empty {
                    this.state.panel.take();
                    this.state.popover.close();
                } else {
                    this.show();
                }
            });
        };
        if self.state.trigger.borrow().as_ref().is_some_and(|t| t.sign == Sign::Colon) {
            ask();
        } else {
            self.state.timer.set(set_timeout_with_handle(ask, DEBOUNCE).ok());
        }
    }

    /// The list hangs off the place in the text where the sign is, so a span stands there.
    fn place(&self, value: &str, start: usize) {
        let anchor = self.state.anchor.borrow().clone().or_else(|| {
            let span = dom::build(r#"<span aria-hidden="true" class="pointer-events-none absolute h-1 w-1"></span>"#)?;
            self.input.parent_element()?.append_child(&span).ok()?;
            Some(span)
        });
        let (Some(anchor), Some((top, left))) = (anchor, coordinates(&self.input, &value[..start], &value[start..]))
        else {
            return;
        };
        dom::set_style(&anchor, "top", Some(&dom::px(top)));
        dom::set_style(&anchor, "left", Some(&dom::px(left.max(0.0))));
        *self.state.anchor.borrow_mut() = Some(anchor);
    }

    /// Draws the list, or "Searching..." before there is one.
    fn show(self: &Rc<Self>) {
        let suggestions = self.state.suggestions.borrow();
        let searching = use_t("feed").s("searching", "Searching...");
        let mut html = String::new();
        if suggestions.is_empty() {
            html.push_str(r#"<div class="px-3 py-2 text-xs text-site-text-muted">"#);
            html.push_str(&esc(searching));
            html.push_str("</div>");
        }
        for (at, suggestion) in suggestions.iter().enumerate() {
            let tone = if at == self.state.active.get() { CHOSEN } else { RESTING };
            let at = at.to_string();
            html.extend([r#"<button type="button" data-row=""#, &at, r#"" class=""#, ROW, tone, "\">"]);
            html.extend([suggestion.row.as_str(), "</button>"]);
        }
        drop(suggestions);
        let open = self.state.panel.borrow().clone().filter(|_| self.state.popover.is_open());
        // The rows are swapped inside a box that stays: the menu watches it for its size.
        if let Some(list) = open.and_then(|panel| panel.first_element_child()) {
            list.set_inner_html(&html);
            return;
        }
        let Some(anchor) = self.state.anchor.borrow().clone() else { return };
        let spec = Menu {
            role: "listbox",
            label: searching,
            class: "py-1.5 w-64 max-h-64",
            side: Side::Bottom,
            align: Align::Start,
            focus: false,
        };
        let Some(panel) = self.state.popover.open(&anchor, &spec, &["<div>", &html, "</div>"].concat()) else { return };
        *self.state.panel.borrow_mut() = Some(panel.clone());
        let row = |event: &Event| {
            let target = event.target()?.dyn_into::<Element>().ok()?;
            target.closest("[data-row]").ok()??.get_attribute("data-row")?.parse::<usize>().ok()
        };
        // Keeps the focus in the field when a row is pressed.
        let down = on(&panel, "mousedown", |event| event.prevent_default());
        let this = self.clone();
        let click = on(&panel, "click", move |event| {
            if let Some(at) = row(&event) {
                this.apply(at);
            }
        });
        let this = self.clone();
        let over = on(&panel, "mouseover", move |event| {
            if let Some(at) = row(&event).filter(|&at| at != this.state.active.get()) {
                this.choose(at);
            }
        });
        self.state.popover.listen([down, click, over]);
    }

    fn choose(&self, at: usize) {
        self.state.active.set(at);
        let Some(panel) = self.state.panel.borrow().clone() else { return };
        for (i, row) in dom::all::<HtmlElement>(&panel, "[data-row]").iter().enumerate() {
            row.set_class_name(&[ROW, if i == at { CHOSEN } else { RESTING }].concat());
        }
    }

    fn apply(&self, at: usize) {
        let Some(start) = self.state.trigger.borrow().as_ref().map(|t| t.start) else { return };
        let Some(chosen) = self.state.suggestions.borrow().get(at).map(|s| s.insert.clone()) else { return };
        let value = self.input.value();
        let end = caret(&self.input, &value);
        let (next, to) = shortcode::insert(&value, &[&chosen, " "].concat(), start, end);
        (self.typed)(next.clone());
        self.close();
        caret_to(&self.input, &next, to);
    }
}

/// The first place `query` stands in `text`, set in bold.
fn highlight(text: &str, query: &str) -> String {
    let at = (!query.is_empty()).then(|| text.to_lowercase().find(&query.to_lowercase())).flatten();
    match at.and_then(|at| Some((text.get(..at)?, text.get(at..at + query.len())?, text.get(at + query.len()..)?))) {
        Some((before, hit, after)) => {
            [&esc(before), r#"<span class="font-semibold text-site-text">"#, &esc(hit), "</span>", &esc(after)].concat()
        }
        None => esc(text),
    }
}

async fn find(trigger: &Trigger) -> Vec<Suggestion> {
    let query = &trigger.query;
    if trigger.sign == Sign::Colon {
        let Some(table) = emoji_table::load().await else { return Vec::new() };
        return table
            .suggest(query, 8)
            .into_iter()
            .map(|(name, emoji)| Suggestion {
                insert: emoji.to_owned(),
                row: [
                    r#"<span class="w-7 h-7 shrink-0 flex items-center justify-center text-lg">"#,
                    &esc(emoji),
                    r#"</span><span class="min-w-0 flex-1"><span class="block text-sm text-site-text truncate">:"#,
                    &highlight(name, query),
                    ":</span></span>",
                ]
                .concat(),
            })
            .collect();
    }
    let kind = if trigger.sign == Sign::At { "mention" } else { "hashtag" };
    let asked = String::from(js_sys::encode_uri_component(query));
    let path = ["/api/feed/", kind, "-search?q=", &asked].concat();
    let found: Found = api::get(&path).await.unwrap_or_default();
    if trigger.sign == Sign::At {
        found.users.into_iter().take(8).map(|user| person(&user, query)).collect()
    } else {
        found.tags.into_iter().map(|tag| hashtag(&tag, query)).collect()
    }
}

fn person(user: &User, query: &str) -> Suggestion {
    let some = |text: &Option<String>| text.clone().filter(|t| !t.is_empty());
    let handle = user.handle.clone().or_else(|| user.username.clone()).unwrap_or_default();
    let face = match some(&user.image) {
        Some(image) => [r#"<img src=""#, &esc(&image), r#"" alt="" class="w-full h-full object-cover">"#].concat(),
        None => {
            let name = some(&user.name).or_else(|| some(&user.handle));
            let first = name.and_then(|n| n.chars().next()).unwrap_or('U');
            esc(&first.to_uppercase().collect::<String>())
        }
    };
    let name = some(&user.name).or_else(|| some(&user.handle)).unwrap_or_default();
    let tick =
        if user.verified { markup(Icon::BadgeCheck, "w-3.5 h-3.5 text-site-accent shrink-0") } else { String::new() };
    let at = if handle.is_empty() { String::new() } else { ["<bdi>@", &highlight(&handle, query), "</bdi>"].concat() };
    Suggestion {
        row: [
            r#"<span class="w-7 h-7 rounded-full bg-site-surface-hover shrink-0 overflow-hidden flex items-center justify-center text-xs font-bold text-site-text">"#,
            &face,
            r#"</span><span class="min-w-0 flex-1"><span class="flex items-center gap-1 text-sm text-site-text truncate">"#,
            &highlight(&name, query),
            &tick,
            r#"</span><span class="block text-xs text-site-text-muted truncate">"#,
            &at,
            "</span></span>",
        ]
        .concat(),
        insert: ["@", &handle].concat(),
    }
}

fn hashtag(tag: &Tag, query: &str) -> Suggestion {
    let posts = use_t("feed").count("tag-post-count", "{{count}} post", "{{count}} posts", tag.count);
    Suggestion {
        row: [
            r##"<span class="w-7 h-7 rounded-full bg-site-accent/15 text-site-text shrink-0 flex items-center justify-center text-sm font-bold">#</span><span class="min-w-0 flex-1"><span class="block text-sm text-site-text truncate">#"##,
            &highlight(&tag.tag, query),
            r#"</span><span class="block text-xs text-site-text-muted">"#,
            &esc(&posts),
            "</span></span>",
        ]
        .concat(),
        insert: ["#", &tag.tag].concat(),
    }
}

/// Where the caret is between `before` and `after`, from the field's corner: a copy of the field is laid out and
/// measured (component/textarea-caret-position).
fn coordinates(input: &HtmlTextAreaElement, before: &str, after: &str) -> Option<(f64, f64)> {
    const COPIED: [&str; 32] = [
        "box-sizing",
        "width",
        "height",
        "overflow-x",
        "overflow-y",
        "border-top-width",
        "border-right-width",
        "border-bottom-width",
        "border-left-width",
        "border-style",
        "padding-top",
        "padding-right",
        "padding-bottom",
        "padding-left",
        "font-style",
        "font-variant",
        "font-weight",
        "font-stretch",
        "font-size",
        "font-size-adjust",
        "line-height",
        "font-family",
        "text-align",
        "text-transform",
        "text-indent",
        "text-decoration",
        "letter-spacing",
        "word-spacing",
        "tab-size",
        "white-space",
        "word-wrap",
        "word-break",
    ];
    let computed = window().get_computed_style(input).ok().flatten()?;
    let own = |name: &str| computed.get_property_value(name).unwrap_or_default();
    let mirror: HtmlElement = dom::build("<div></div>")?.unchecked_into();
    let style = mirror.style();
    for name in COPIED {
        let _ = style.set_property(name, &own(name));
    }
    for (name, value) in [("position", "absolute"), ("visibility", "hidden"), ("overflow", "hidden")] {
        let _ = style.set_property(name, value);
    }
    mirror.set_text_content(Some(before));
    let marker: HtmlElement = dom::build("<span></span>")?.unchecked_into();
    marker.set_text_content(Some(if after.is_empty() { "." } else { after }));
    mirror.append_child(&marker).ok()?;
    dom::body()?.append_child(&mirror).ok()?;
    let line = dom::parsed(&own("line-height"));
    let line = if line > 0.0 { line.trunc() } else { dom::parsed(&own("font-size")).trunc() };
    let top = f64::from(marker.offset_top()) + dom::parsed(&own("border-top-width")) - f64::from(input.scroll_top());
    let left =
        f64::from(marker.offset_left()) + dom::parsed(&own("border-left-width")) - f64::from(input.scroll_left());
    mirror.remove();
    Some((top + line + 2.0, left))
}
