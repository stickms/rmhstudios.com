//! The page's height as an instrument (`components/shell/Altimeter.tsx`, `altimeter.css`): a ruler in the gutter on a
//! desktop, a grip that comes up on a fast scroll on a phone. A pointer convenience over the page's own scroll, so it is
//! `aria-hidden` and holds nothing focusable. Layout is read only when the page's size changes.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, HtmlElement, PointerEvent, ResizeObserver, ScrollBehavior, ScrollToOptions};

use super::motion::{media, motion_still};
use super::{listen, storage, when_idle};
use crate::calc::altimeter::{MIN_SCREENS, Mark, fraction_at, is_count, marks, section_at};

const LINGER: Duration = Duration::from_millis(1400);
/// Scroll speed, px per ms, that brings the phone's grip up.
const FAST: f64 = 1.8;

struct Altimeter {
    root: Element,
    track: Element,
    dot: Element,
    bubble: Element,
    range: Cell<f64>,
    /// A window with the phone's grip and no ruler.
    narrow: Cell<bool>,
    marks: RefCell<Vec<Mark>>,
    /// The lit section; -2 makes the next placing light it again.
    section: Cell<isize>,
    /// The press being dragged: where it began, and whether it has moved.
    press: Cell<Option<(f64, bool)>>,
}

fn part(tag: &str, class: &str) -> Option<Element> {
    let element = document().create_element(tag).ok()?;
    let _ = element.set_attribute("class", class);
    Some(element)
}

fn build() -> Option<Altimeter> {
    let root = part("div", "altimeter")?;
    let track = part("div", "altimeter__track")?;
    let dot = part("span", "altimeter__dot")?;
    let bubble = part("span", "altimeter__bubble")?;
    let _ = root.set_attribute("aria-hidden", "true");
    let _ = dot.append_child(&bubble);
    let _ = track.append_child(&dot);
    let _ = root.append_child(&track);
    Some(Altimeter {
        root,
        track,
        dot,
        bubble,
        range: Cell::new(0.0),
        narrow: Cell::new(false),
        marks: RefCell::new(Vec::new()),
        section: Cell::new(-2),
        press: Cell::new(None),
    })
}

pub fn attach() {
    // The site shell's, not an app's with a frame of its own (RMH Med Schools).
    if document().get_element_by_id("med-root").is_some() {
        return;
    }
    when_idle(|| {
        let Some(main) = document().get_element_by_id("main-content") else { return };
        let Some(it) = build().map(Rc::new) else { return };
        if main.after_with_node_1(&it.root).is_err() {
            return;
        }
        watch_size(&it, &main);
        follow_scroll(it.clone());
        scrub(it);
    });
}

/// A fraction as script writes it, without the code that writes a float.
fn number(said: Result<js_sys::JsString, wasm_bindgen::JsValue>) -> String {
    said.map(String::from).unwrap_or_default()
}

fn scroll_y() -> f64 {
    window().scroll_y().unwrap_or_default()
}

fn inner_height() -> f64 {
    window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default()
}

fn style(element: &Element, name: &str, value: &str) {
    let _ = element.unchecked_ref::<HtmlElement>().style().set_property(name, value);
}

/// A heading's words without a count beside them.
fn heading(element: &Element) -> String {
    if let Some(named) = element.get_attribute("data-altimeter-mark").filter(|n| !n.is_empty()) {
        return named;
    }
    let children = element.child_nodes();
    let mut words = Vec::new();
    for at in 0..children.length() {
        let text = children.get(at).and_then(|n| n.text_content()).unwrap_or_default();
        let text = text.trim();
        if !text.is_empty() && !is_count(text) {
            words.push(text.to_owned());
        }
    }
    words.join(" ")
}

fn measure(it: &Altimeter, main: &Element) {
    let Some(html) = document().document_element() else { return };
    let height = f64::from(html.scroll_height());
    let range = height - inner_height();
    it.narrow.set(media("(max-width: 1023.98px)"));
    let mut headings = Vec::new();
    if let Ok(found) = main.query_selector_all("h2, [data-altimeter-mark]") {
        for at in 0..found.length() {
            let Some(element) = found.get(at).and_then(|n| n.dyn_into::<HtmlElement>().ok()) else { continue };
            let hidden = element.closest("[aria-hidden=\"true\"], dialog, [role=\"dialog\"]").ok().flatten();
            if element.offset_parent().is_some() && hidden.is_none() {
                headings.push((element.get_bounding_client_rect().top() + scroll_y(), heading(&element)));
            }
        }
    }
    let next = marks(headings.into_iter(), range);
    it.range.set(range);
    it.section.set(-2);
    let _ = it.root.toggle_attribute_with_force("data-tall", height >= inner_height() * MIN_SCREENS);
    let same = {
        let old = it.marks.borrow();
        old.len() == next.len() && old.iter().zip(&next).all(|(a, b)| a.label == b.label && (a.at - b.at).abs() < 0.002)
    };
    if !same {
        draw(it, &next);
        style(&it.root, "--marks", &next.len().to_string());
        *it.marks.borrow_mut() = next;
    }
    place(it, None);
}

fn draw(it: &Altimeter, marks: &[Mark]) {
    while let Some(first) = it.track.first_element_child().filter(|e| *e != it.dot) {
        first.remove();
    }
    for mark in marks {
        let (Some(line), Some(label)) = (part("span", "altimeter__mark"), part("span", "altimeter__label")) else {
            return;
        };
        let _ = line.set_attribute("data-mark", "");
        style(&line, "--at", &number(js_sys::Number::from(mark.at).to_string_with_radix(10)));
        label.set_text_content(Some(&mark.label));
        let _ = line.append_child(&label);
        let _ = it.track.insert_before(&line, Some(&it.dot));
    }
}

/// Puts the dot where the page is, or at `p` while scrubbing, and lights the section it is in.
fn place(it: &Altimeter, p: Option<f64>) {
    let range = it.range.get();
    let p = p.unwrap_or_else(|| if range > 0.0 { (scroll_y() / range).clamp(0.0, 1.0) } else { 0.0 });
    style(&it.dot, "--p", &number(js_sys::Number::from(p).to_fixed(4)));
    let marks = it.marks.borrow();
    let section = section_at(&marks, p).map_or(-1, |at| at as isize);
    if section == it.section.replace(section) {
        return;
    }
    if let Ok(lines) = it.track.query_selector_all("[data-mark]") {
        for at in 0..lines.length() {
            if let Some(line) = lines.get(at).and_then(|n| n.dyn_into::<Element>().ok()) {
                let _ = line.toggle_attribute_with_force("data-current", at as isize == section);
            }
        }
    }
    let label = usize::try_from(section).ok().and_then(|at| marks.get(at)).map_or("", |m| &m.label);
    it.bubble.set_text_content(Some(label));
}

fn watch_size(it: &Rc<Altimeter>, main: &Element) {
    let settle = Rc::new(Cell::new(None::<TimeoutHandle>));
    let soon = {
        let (it, main) = (it.clone(), main.clone());
        move || {
            if let Some(timer) = settle.take() {
                timer.clear();
            }
            let (it, main) = (it.clone(), main.clone());
            let measured = move || {
                let (it, main) = (it.clone(), main.clone());
                when_idle(move || measure(&it, &main));
            };
            settle.set(set_timeout_with_handle(measured, Duration::from_millis(120)).ok());
        }
    };
    measure(it, main);
    // The observer and the listener last as long as the page.
    let resized = soon.clone();
    let _ = window_event_listener_untyped("resize", move |_| resized());
    let changed = Closure::<dyn FnMut()>::new(soon).into_js_value();
    if let Ok(observer) = ResizeObserver::new(changed.unchecked_ref()) {
        observer.observe(main);
    }
}

fn follow_scroll(it: Rc<Altimeter>) {
    let linger = Cell::new(None::<TimeoutHandle>);
    let last = Cell::new((scroll_y(), 0.0));
    let now = || window().performance().map_or(0.0, |p| p.now());
    let _ = window_event_listener_untyped("scroll", move |_| {
        if !it.narrow.get() {
            return place(&it, None);
        }
        // Fast is over 1.8px per ms between two events close together: a pause has no speed worth reading.
        let (y, t) = (scroll_y(), now());
        let (last_y, last_t) = last.replace((y, t));
        let dt = t - last_t;
        let fast = last_t > 0.0 && dt > 0.0 && dt <= 120.0 && (y - last_y).abs() / dt > FAST;
        let root = &it.root;
        if fast && root.has_attribute("data-tall") {
            let _ = root.set_attribute("data-active", "");
        }
        // Nothing is written for a grip nobody sees.
        if !root.has_attribute("data-active") {
            return;
        }
        place(&it, None);
        if let Some(timer) = linger.take() {
            timer.clear();
        }
        let root = root.clone();
        let hide = move || {
            if !root.has_attribute("data-scrubbing") {
                let _ = root.remove_attribute("data-active");
            }
        };
        linger.set(set_timeout_with_handle(hide, LINGER).ok());
    });
}

fn go_to(it: &Altimeter, p: f64, behavior: ScrollBehavior) {
    let to = ScrollToOptions::new();
    to.set_top(p * it.range.get());
    to.set_behavior(behavior);
    window().scroll_to_with_scroll_to_options(&to);
}

/// The fraction of the ruler a pointer at `y` names, and the ruler's height.
fn under(it: &Altimeter, y: i32) -> (f64, f64) {
    let ruler = it.track.get_bounding_client_rect();
    (fraction_at(f64::from(y), ruler.top(), ruler.height()), ruler.height())
}

fn buzz() {
    if storage::read("rmh:haptics:enabled").is_none_or(|v| v == "1") {
        let navigator = window().navigator();
        // Not in Safari.
        if !super::field(&navigator, "vibrate").is_undefined() {
            navigator.vibrate_with_duration(6);
        }
    }
}

/// Press anywhere on the ruler (desktop) or on the grip (phone) and drag.
fn scrub(it: Rc<Altimeter>) {
    let track = it.track.clone();
    let on = |name: &str, heard: fn(&Altimeter, PointerEvent)| {
        let it = it.clone();
        listen(&track, name, false, move |event| heard(&it, event.unchecked_into()));
    };
    on("pointerdown", |it, event| {
        if event.button() != 0 {
            return;
        }
        event.prevent_default();
        it.press.set(Some((f64::from(event.client_y()), false)));
        let _ = it.root.set_attribute("data-scrubbing", "");
        let _ = it.track.set_pointer_capture(event.pointer_id());
    });
    on("pointermove", |it, event| {
        let Some((from, moved)) = it.press.get() else { return };
        if !moved && (f64::from(event.client_y()) - from).abs() < 4.0 {
            return;
        }
        it.press.set(Some((from, true)));
        let (p, _) = under(it, event.client_y());
        go_to(it, p, ScrollBehavior::Instant);
        let was = it.section.get();
        place(it, Some(p));
        if was != it.section.get() {
            buzz();
        }
    });
    on("pointerup", |it, event| {
        let Some((_, moved)) = it.press.take() else { return };
        let _ = it.root.remove_attribute("data-scrubbing");
        if moved {
            return;
        }
        // A click: to the nearest section if it is within 14px of the press, else to the point pressed.
        let (mut p, height) = under(it, event.client_y());
        if let Some(near) = it.marks.borrow().iter().find(|m| (m.at - p).abs() * height < 14.0) {
            p = near.at;
        }
        go_to(it, p, if motion_still() { ScrollBehavior::Instant } else { ScrollBehavior::Smooth });
    });
    on("pointercancel", |it, _| {
        it.press.set(None);
        let _ = it.root.remove_attribute("data-scrubbing");
    });
}
