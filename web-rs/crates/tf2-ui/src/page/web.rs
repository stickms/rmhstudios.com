//! The markup's extra attributes at work.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::Array;
use kit::Live;
use kit::browser::on;
use kit::cx::Line;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, Event, File, FocusOptions, HtmlAnchorElement, HtmlElement, HtmlInputElement, IntersectionObserver,
    IntersectionObserverEntry, IntersectionObserverInit, KeyboardEvent, MutationObserver, MutationObserverInit, Node,
    ResizeObserver, ScrollIntoViewOptions, ScrollLogicalPosition,
};

use super::{Say, document, window};

const EDGE: f64 = 8.0;
const GAP: f64 = 6.0;

thread_local! {
    static PICKED: RefCell<Vec<File>> = const { RefCell::new(Vec::new()) };
    /// What the pointer is over, and the message that says it.
    static HOVER: RefCell<(String, String)> = const { RefCell::new((String::new(), String::new())) };
}

/// The files last picked, once.
pub fn picked() -> Vec<File> {
    PICKED.take()
}

pub async fn read_file(file: &File) -> Option<Vec<u8>> {
    let read = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await.ok()?;
    Some(js_sys::Uint8Array::new(&read).to_vec())
}

/// A file of the site as bytes. None if it is not there.
pub async fn fetch(url: &str) -> Option<Vec<u8>> {
    let answer = wasm_bindgen_futures::JsFuture::from(window().fetch_with_str(url)).await.ok()?;
    let answer: web_sys::Response = answer.dyn_into().ok()?;
    if !answer.ok() {
        // What nobody reads keeps its line to the site busy.
        if let Some(body) = answer.body() {
            let _ = body.cancel();
        }
        return None;
    }
    let bytes = wasm_bindgen_futures::JsFuture::from(answer.array_buffer().ok()?).await.ok()?;
    Some(js_sys::Uint8Array::new(&bytes).to_vec())
}

/// Gives the reader a file.
pub fn download(name: &str, kind: &str, bytes: &[u8]) {
    let parts = Array::of1(&js_sys::Uint8Array::from(bytes));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(kind);
    let Ok(blob) = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options) else { return };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else { return };
    if let Ok(link) = document().create_element("a") {
        let link: HtmlAnchorElement = link.unchecked_into();
        link.set_href(&url);
        link.set_download(name);
        link.click();
    }
    // The browser has it by then.
    let forget = Closure::once_into_js(move || drop(web_sys::Url::revoke_object_url(&url)));
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(forget.unchecked_ref(), 10_000);
}

struct Page {
    root: Element,
    say: Say,
    /// What had the keyboard before a menu opened, by the menu's element.
    menus: RefCell<Vec<(Element, Option<HtmlElement>)>>,
    seen: RefCell<Option<IntersectionObserver>>,
    sizes: RefCell<Option<ResizeObserver>>,
    watched: RefCell<Vec<Element>>,
}

struct Wire {
    say: Say,
    more: fn(&str, &str, &Say),
}

impl Line for Wire {
    fn emit(&self, name: &str, data: &str) {
        match name {
            "copy" => {
                let Some(text) = kit::json::read::<String>(data) else { return };
                let say = self.say.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let done = wasm_bindgen_futures::JsFuture::from(window().navigator().clipboard().write_text(&text));
                    let done = done.await.is_ok();
                    say(Live::Event("copied".into(), done.to_string()));
                });
            }
            // Says at once whether the window is so, and again when that changes: `Live::Event("media", …)`.
            "media" => {
                let Some(query) = kit::json::read::<String>(data) else { return };
                let Ok(Some(list)) = window().match_media(&query) else { return };
                let say = self.say.clone();
                say(Live::Event("media".into(), list.matches().to_string()));
                let is = list.clone();
                on(&list, "change", move |_| say(Live::Event("media".into(), is.matches().to_string())));
            }
            // The page has become another without being loaded again.
            "address" => {
                if let Some(to) = kit::json::read::<String>(data)
                    && let Ok(history) = window().history()
                {
                    let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&to));
                }
            }
            _ => (self.more)(name, data, &self.say),
        }
    }

    // It is there as long as the page.
    fn leave(&self) {}
}

/// Puts the page's helpers to work. `more` takes the commands that are the page's own.
pub fn attach(say: Box<dyn Fn(Live)>, more: fn(&str, &str, &Say)) -> Box<dyn Line> {
    let say: Say = Rc::from(say);
    if let Some(root) = document().get_element_by_id("play") {
        let page = Rc::new(Page {
            root,
            say: say.clone(),
            menus: RefCell::default(),
            seen: RefCell::default(),
            sizes: RefCell::default(),
            watched: RefCell::default(),
        });
        page.start();
    }
    Box::new(Wire { say, more })
}

/// All that a selector finds.
fn all(under: &Element, selector: &str) -> Vec<HtmlElement> {
    let Ok(found) = under.query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|at| found.item(at)?.dyn_into().ok()).collect()
}

fn listed(files: Option<web_sys::FileList>) -> Vec<File> {
    files.map(|files| (0..files.length()).filter_map(|at| files.get(at)).collect()).unwrap_or_default()
}

fn focused() -> Option<HtmlElement> {
    document().active_element()?.dyn_into().ok()
}

fn target(event: &Event) -> Option<Element> {
    let node: Node = event.target()?.dyn_into().ok()?;
    node.dyn_ref::<Element>().cloned().or_else(|| node.parent_element())
}

impl Page {
    fn send(&self, message: Option<String>) {
        if let Some(message) = message {
            (self.say)(Live::Event("msg".into(), message));
        }
    }

    fn start(self: &Rc<Self>) {
        let page = self.clone();
        let near = Closure::<dyn FnMut(Array)>::new(move |entries: Array| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    page.send(entry.target().get_attribute("data-seen"));
                }
            }
        });
        let options = IntersectionObserverInit::new();
        options.set_root_margin("600px");
        let near = near.into_js_value();
        self.seen.replace(IntersectionObserver::new_with_options(near.unchecked_ref(), &options).ok());

        let page = self.clone();
        let sized = Closure::<dyn FnMut()>::new(move || page.measure()).into_js_value();
        self.sizes.replace(ResizeObserver::new(sized.unchecked_ref()).ok());

        let page = self.clone();
        let changed = Closure::<dyn FnMut()>::new(move || page.look()).into_js_value();
        let options = MutationObserverInit::new();
        options.set_child_list(true);
        options.set_subtree(true);
        options.set_attributes(true);
        options.set_attribute_filter(&Array::of5(
            &"aria-selected".into(),
            &"data-at".into(),
            &"data-float".into(),
            &"data-seen".into(),
            &"data-away".into(),
        ));
        if let Ok(watch) = MutationObserver::new(changed.unchecked_ref()) {
            let _ = watch.observe_with_options(&self.root, &options);
            // It stays.
            std::mem::forget(watch);
        }
        self.look();

        for kind in ["resize", "scroll"] {
            let page = self.clone();
            // A panel's own list scrolls too, which moves nothing.
            let moved = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                let inside = target(&event).is_some_and(|el| el.closest("[data-float]").ok().flatten().is_some());
                if !inside {
                    page.floats();
                }
            });
            let _ =
                window().add_event_listener_with_callback_and_bool(kind, moved.into_js_value().unchecked_ref(), true);
        }
        let page = self.clone();
        let down = Closure::<dyn FnMut(Event)>::new(move |event: Event| page.pressed_at(&event));
        let _ = document().add_event_listener_with_callback_and_bool(
            "pointerdown",
            down.into_js_value().unchecked_ref(),
            true,
        );
        let page = self.clone();
        let key = Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| page.key(&event));
        let _ =
            document().add_event_listener_with_callback_and_bool("keydown", key.into_js_value().unchecked_ref(), true);
        let missing = Closure::<dyn FnMut(Event)>::new(move |event: Event| next_picture(&event));
        let _ =
            self.root.add_event_listener_with_callback_and_bool("error", missing.into_js_value().unchecked_ref(), true);

        on(&self.root, "click", |event| {
            let Some(from) = target(&event).and_then(|el| el.closest("[data-pick]").ok().flatten()) else { return };
            let field = from.get_attribute("data-pick").and_then(|id| document().get_element_by_id(&id));
            if let Some(field) = field.and_then(|field| field.dyn_into::<HtmlInputElement>().ok()) {
                // That is a press too, and comes here once this one is over.
                wasm_bindgen_futures::spawn_local(async move { field.click() });
            }
        });
        on(&self.root, "pointermove", |event| {
            let finger: &web_sys::PointerEvent = event.unchecked_ref();
            if let Some(line) = target(&event)
                && let Some(name) = line.get_attribute("data-split")
                && line.has_pointer_capture(finger.pointer_id())
            {
                split(&line, &name, Shift::To(f64::from(finger.client_x())));
            }
        });
        self.pointers();
        let page = self.clone();
        on(&self.root, "change", move |event| {
            let field = target(&event).and_then(|el| el.dyn_into::<HtmlInputElement>().ok());
            // A number that was too large, or is none, gives way to the one that counts.
            if let Some(field) = &field
                && field.type_() == "number"
                && field.has_attribute("data-input")
                && let Some(counts) = field.get_attribute("value")
            {
                field.set_value(&counts);
            }
            let Some(field) = field.filter(|field| field.has_attribute("data-files")) else { return };
            let files = listed(field.files());
            // The same file can be picked again.
            field.set_value("");
            if !files.is_empty() {
                PICKED.set(files);
                page.send(field.get_attribute("data-files"));
            }
        });
    }

    /// What a press can do besides pressing.
    fn pointers(self: &Rc<Self>) {
        let closest = |event: &Event, attribute: &str| {
            let on = target(event)?.closest(&["[", attribute, "]"].concat()).ok()??;
            on.get_attribute(attribute)
        };
        let page = self.clone();
        on(&self.root, "contextmenu", move |event| {
            let Some(says) = closest(&event, "data-context") else { return };
            event.prevent_default();
            let mouse: &web_sys::MouseEvent = event.unchecked_ref();
            let at = [&mouse.client_x().to_string(), " ", &mouse.client_y().to_string()].concat();
            page.send(Some(says.replace("$at", &at)));
        });
        let page = self.clone();
        let with = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            let mouse: &web_sys::MouseEvent = event.unchecked_ref();
            if (mouse.shift_key() || mouse.ctrl_key() || mouse.meta_key())
                && let Some(says) = closest(&event, "data-with")
            {
                event.stop_propagation();
                page.send(Some(says));
            }
        });
        let _ =
            self.root.add_event_listener_with_callback_and_bool("click", with.into_js_value().unchecked_ref(), true);
        for kind in ["pointerover", "pointerout"] {
            let page = self.clone();
            on(&self.root, kind, move |event| {
                // Out of one thing is into the next, but for a finger that is lifted.
                let gone = kind == "pointerout";
                if gone && event.unchecked_ref::<web_sys::MouseEvent>().related_target().is_some() {
                    return;
                }
                let is = if gone { None } else { closest(&event, "data-hover") }.unwrap_or_default();
                let (had, says) = HOVER.take();
                if is == had {
                    return HOVER.set((had, says));
                }
                let says = closest(&event, "data-hovers").unwrap_or(says);
                HOVER.set((is.clone(), says.clone()));
                page.send(Some(says.replace("\"$value\"", &kit::json::write(&is).unwrap_or_default())));
            });
        }
        on(&self.root, "dragover", move |event| {
            if closest(&event, "data-drop").is_some() {
                event.prevent_default();
            }
        });
        let page = self.clone();
        on(&self.root, "drop", move |event| {
            let Some(says) = closest(&event, "data-drop") else { return };
            event.prevent_default();
            let files = event.unchecked_ref::<web_sys::DragEvent>().data_transfer().and_then(|data| data.files());
            let files = listed(files);
            if !files.is_empty() {
                PICKED.set(files);
                page.send(Some(says));
            }
        });
    }

    /// The page has changed.
    fn look(&self) {
        self.menus();
        self.floats();
        let mut watched = self.watched.borrow_mut();
        watched.retain(|had| {
            let there = had.is_connected();
            if !there {
                if let Some(seen) = &*self.seen.borrow() {
                    seen.unobserve(had);
                }
                if let Some(sizes) = &*self.sizes.borrow() {
                    sizes.unobserve(had);
                }
            }
            there
        });
        for new in all(&self.root, "[data-seen],[data-fit],[data-strip]") {
            if watched.iter().any(|had| had.is_same_node(Some(&new))) {
                continue;
            }
            if new.has_attribute("data-seen") {
                if let Some(seen) = &*self.seen.borrow() {
                    seen.observe(&new);
                }
            } else if let Some(sizes) = &*self.sizes.borrow() {
                sizes.observe(&new);
            }
            watched.push(new.into());
        }
        drop(watched);
        self.underline();
    }

    /// Tabs that do not fit are a select.
    fn measure(&self) {
        for fit in all(&self.root, "[data-fit]") {
            let Ok(Some(strip)) = fit.query_selector("[data-strip]") else { continue };
            let room = fit.parent_element().map_or(0, |parent| parent.client_width());
            let _ = fit.toggle_attribute_with_force("data-narrow", room > 0 && strip.scroll_width() > room);
        }
        self.underline();
    }

    /// The line under the chosen tab, which moves from one to the next by the sheet's transition.
    fn underline(&self) {
        for strip in all(&self.root, "[data-strip]") {
            let Ok(Some(on)) = strip.query_selector("[aria-selected=true]") else { continue };
            let on: HtmlElement = on.unchecked_into();
            let style = strip.style();
            let at = [&on.offset_left().to_string(), "px"].concat();
            let new = style.get_property_value("--tab-x").is_ok_and(|had| had != at);
            let _ = style.set_property("--tab-x", &at);
            let _ = style.set_property("--tab-w", &[&on.offset_width().to_string(), "px"].concat());
            if new && strip.scroll_width() > strip.client_width() {
                near(&on);
            }
        }
    }

    /// The keyboard goes into a menu as it opens, and back to its button as it closes.
    fn menus(&self) {
        let mut open = self.menus.borrow_mut();
        let there = all(&self.root, "[data-menu]");
        open.retain(|(menu, before)| {
            let stays = menu.is_connected();
            if !stays
                && let Some(before) = before
                && before.is_connected()
                && focused().is_none_or(|now| now.tag_name() == "BODY")
            {
                let _ = before.focus();
            }
            stays
        });
        for menu in there {
            if open.iter().any(|(had, _)| had.is_same_node(Some(&menu))) {
                continue;
            }
            open.push((menu.clone().into(), focused()));
            // One with a field to type in begins there.
            if let Ok(Some(field)) = menu.query_selector("input") {
                let _ = field.unchecked_into::<HtmlElement>().focus();
                continue;
            }
            let lines = lines(&menu);
            let first = lines.iter().find(|line| line.get_attribute("aria-selected").as_deref() == Some("true"));
            if let Some(first) = first.or(lines.first()) {
                put(first);
            }
        }
    }

    fn floats(&self) {
        for panel in all(&self.root, "[data-float]") {
            let at = panel.get_attribute("data-at");
            let at = at.as_deref().and_then(|at| at.split_once(' ')).map(|(x, y)| (x.parse().ok(), y.parse().ok()));
            let by = match at {
                Some((Some(x), Some(y))) => {
                    web_sys::DomRect::new_with_x_and_y_and_width_and_height(x, y, 0.0, 0.0).ok()
                }
                _ => {
                    let by = panel.get_attribute("data-float").and_then(|id| document().get_element_by_id(&id));
                    by.map(|by| by.get_bounding_client_rect())
                }
            };
            let Some(by) = by else { continue };
            let number = |value: Result<JsValue, JsValue>| value.ok().and_then(|value| value.as_f64()).unwrap_or(0.0);
            let (wide, high) = (number(window().inner_width()), number(window().inner_height()));
            let style = panel.style();
            let asked = panel.get_attribute("data-width").and_then(|width| width.parse().ok());
            let width = match asked {
                Some(asked) => {
                    let width = by.width().max(asked).min(wide - 2.0 * EDGE);
                    let _ = style.set_property("width", &px(width));
                    width
                }
                None => f64::from(panel.offset_width()),
            };
            let tall = f64::from(panel.offset_height());
            let below = by.bottom() + if at.is_some() { 0.0 } else { GAP };
            let top = if below + tall > high - EDGE { (by.top() - tall - GAP).max(EDGE) } else { below };
            // By the side its language starts from.
            let mirrored =
                document().document_element().and_then(|el| el.get_attribute("dir")).as_deref() == Some("rtl");
            let left = if mirrored { by.right() - width } else { by.left() };
            let left = left.min(wide - width - EDGE).max(EDGE);
            let _ = style.set_property("left", &px(left));
            let _ = style.set_property("top", &px(top));
            // In a dialog that is moved into the middle, `fixed` counts from the dialog.
            let is = panel.get_bounding_client_rect();
            if (is.left() - left).abs() > 1.0 || (is.top() - top).abs() > 1.0 {
                let _ = style.set_property("left", &px(2.0 * left - is.left()));
                let _ = style.set_property("top", &px(2.0 * top - is.top()));
            }
        }
    }

    fn pressed_at(&self, event: &Event) {
        let Some(at) = target(event) else { return };
        if at.has_attribute("data-split") {
            event.prevent_default();
            let _ = at.set_pointer_capture(event.unchecked_ref::<web_sys::PointerEvent>().pointer_id());
        }
        for open in all(&self.root, "[data-away]") {
            let by = open.get_attribute("data-float").and_then(|id| document().get_element_by_id(&id));
            // Its own button closes it by itself.
            if !open.contains(Some(&at)) && !by.is_some_and(|by| by.contains(Some(&at))) {
                self.send(open.get_attribute("data-away"));
            }
        }
    }

    fn key(&self, event: &KeyboardEvent) {
        let key = event.key();
        let stop = || {
            event.prevent_default();
            event.stop_propagation();
        };
        if key == "Escape" {
            // The one on top, and no more.
            let open = all(&self.root, "[data-away],[data-escape]").pop();
            if let Some(open) = open {
                stop();
                self.send(open.get_attribute("data-away").or_else(|| open.get_attribute("data-escape")));
            }
            return;
        }
        let Some(at) = target(event) else { return };
        if event.ctrl_key() || event.meta_key() {
            let chord = [if event.shift_key() { "shift+" } else { "" }, &key.to_lowercase()].concat();
            let own = at.closest("[data-own-chords]").ok().flatten().and_then(|el| el.get_attribute("data-own-chords"));
            if own.is_some_and(|own| own.split(' ').any(|one| one == chord)) || event.alt_key() {
                return;
            }
            for one in all(&self.root, "[data-chord]") {
                if one.get_attribute("data-chord").is_some_and(|had| had.split(' ').any(|had| had == chord)) {
                    stop();
                    self.send(one.get_attribute("data-says"));
                    return;
                }
            }
            return;
        }
        if event.alt_key() {
            return;
        }
        if key == "Enter"
            && !event.is_composing()
            && let Some(field) = at.dyn_ref::<HtmlInputElement>()
            && let Some(says) = field.get_attribute("data-enter")
        {
            stop();
            self.send(Some(says.replace("\"$value\"", &kit::json::write(&field.value()).unwrap_or_default())));
            return;
        }
        if let Some(by) = at.get_attribute("data-split") {
            let mirrored = is_mirrored();
            let step = match (key.as_str(), mirrored) {
                ("ArrowLeft", false) | ("ArrowRight", true) => -2.0,
                ("ArrowRight", false) | ("ArrowLeft", true) => 2.0,
                _ => return,
            };
            stop();
            split(&at, &by, Shift::By(step));
            return;
        }
        let step = match key.as_str() {
            "ArrowDown" => 1,
            "ArrowUp" => -1,
            _ => 0,
        };
        if let Ok(Some(menu)) = at.closest("[data-menu]") {
            if key == "Tab" {
                let away = menu.closest("[data-away]").ok().flatten().and_then(|open| open.get_attribute("data-away"));
                stop();
                self.send(away);
                return;
            }
            let lines = lines(&menu);
            let here = lines.iter().position(|line| line.is_same_node(Some(&at)));
            let field = at.tag_name() == "INPUT";
            let to = match key.as_str() {
                _ if step != 0 => match here {
                    Some(here) => here.saturating_add_signed(step).min(lines.len().saturating_sub(1)),
                    None => 0,
                },
                "Home" if !field => 0,
                "End" if !field => lines.len().saturating_sub(1),
                letter if !field && letter.chars().count() == 1 && letter != " " => {
                    let letter = letter.to_lowercase();
                    let begins = |line: &HtmlElement| {
                        line.text_content().unwrap_or_default().trim_start().to_lowercase().starts_with(&letter)
                    };
                    let after = here.map_or(0, |here| here + 1);
                    let next = lines.iter().skip(after).position(begins).map(|at| at + after);
                    let Some(found) = next.or_else(|| lines.iter().position(begins)) else { return };
                    found
                }
                _ => return,
            };
            stop();
            if let Some(line) = lines.get(to) {
                put(line);
            }
            return;
        }
        if step != 0 && at.has_attribute("data-menu-button") {
            stop();
            at.unchecked_ref::<HtmlElement>().click();
            return;
        }
        // Tabs: the arrow keys choose.
        if at.get_attribute("role").as_deref() == Some("tab")
            && let Ok(Some(strip)) = at.closest("[role=tablist]")
        {
            let tabs = all(&strip, "[role=tab]:not([disabled])");
            let Some(here) = tabs.iter().position(|tab| tab.is_same_node(Some(&at))) else { return };
            let count = tabs.len();
            let mirrored =
                document().document_element().and_then(|el| el.get_attribute("dir")).as_deref() == Some("rtl");
            let to = match (key.as_str(), mirrored) {
                ("ArrowRight", false) | ("ArrowLeft", true) | ("ArrowDown", _) => (here + 1) % count,
                ("ArrowLeft", false) | ("ArrowRight", true) | ("ArrowUp", _) => (here + count - 1) % count,
                ("Home", _) => 0,
                ("End", _) => count - 1,
                _ => return,
            };
            stop();
            tabs[to].click();
            let _ = tabs[to].focus();
        }
    }
}

fn is_mirrored() -> bool {
    document().document_element().and_then(|el| el.get_attribute("dir")).as_deref() == Some("rtl")
}

enum Shift {
    /// In hundredths of the whole.
    By(f64),
    /// The pointer, in the window.
    To(f64),
}

/// Moves the line between two parts of the page. How wide the part before it is, or after it with `data-after`, is in
/// the property `name` of the element around them.
fn split(line: &Element, name: &str, shift: Shift) {
    let Some(around) = line.parent_element().and_then(|el| el.dyn_into::<HtmlElement>().ok()) else { return };
    let whole = around.get_bounding_client_rect();
    let after = line.has_attribute("data-after");
    let at = line.get_bounding_client_rect().left();
    let at = match shift {
        Shift::By(hundredths) => at + hundredths * whole.width() / 100.0,
        Shift::To(x) => x,
    };
    let from_start = if after != is_mirrored() { whole.right() - at } else { at - whole.left() };
    let number = |attribute, or| line.get_attribute(attribute).and_then(|n| n.parse().ok()).unwrap_or(or);
    let now = (from_start / whole.width() * 100.0).clamp(number("data-least", 10.0), number("data-most", 90.0));
    let _ = around.style().set_property(name, &[&kit::js::short(now), "%"].concat());
    let _ = line.set_attribute("aria-valuenow", &kit::js::short(now.round()));
}

fn px(value: f64) -> String {
    [&kit::js::short(value), "px"].concat()
}

/// What the keyboard can stand on in a menu.
fn lines(menu: &Element) -> Vec<HtmlElement> {
    all(menu, "button:not([disabled]):not([data-aside])")
}

fn near(line: &HtmlElement) {
    let options = ScrollIntoViewOptions::new();
    options.set_block(ScrollLogicalPosition::Nearest);
    options.set_inline(ScrollLogicalPosition::Nearest);
    line.scroll_into_view_with_scroll_into_view_options(&options);
}

/// Gives a line the keyboard. The page behind does not move for it.
fn put(line: &HtmlElement) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = line.focus_with_options(&options);
    near(line);
}

/// A picture that is not there gives way to the next, and to the words behind it in the end.
fn next_picture(event: &Event) {
    let Some(picture) = target(event).filter(|el| el.tag_name() == "IMG" && el.has_attribute("data-next")) else {
        return;
    };
    let rest = picture.get_attribute("data-next").unwrap_or_default();
    let (next, rest) = rest.split_once(' ').unwrap_or((&rest, ""));
    if next.is_empty() {
        let _ = picture.set_attribute("data-gone", "");
    } else {
        let _ = picture.set_attribute("data-next", rest);
        let _ = picture.set_attribute("src", next);
    }
}
