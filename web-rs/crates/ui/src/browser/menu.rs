//! An open anchored menu in the browser: where it stands, that it stays there, its keyboard, and what closes it
//! (`components/ui/anchored-menu.tsx`). [`Open`] holds all of it; dropping it lets go and hands focus back.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, Event, FocusOptions, HtmlElement, KeyboardEvent, Node, ResizeObserver};

use super::dom::{Listener, capture, on};
use crate::calc::grow::fixed;
use crate::calc::placement::{Align, Input, Rect, Side, place};

/// Gap between the trigger and the panel.
const GAP: f64 = 4.0;
/// Gap kept between the panel and each viewport edge.
const EDGE: f64 = 12.0;
/// The least gap a panel standing over its trigger keeps from the window's top: the phone's bar is 6px from it.
const OVER_EDGE: f64 = 3.0;
/// How long typed characters keep adding to one search.
const TYPEAHEAD_MS: f64 = 1000.0;
const ITEM: &str = "[data-menu-item]";

#[derive(Clone, Copy)]
pub struct Options {
    pub side: Side,
    pub align: Align,
    /// The panel stands over its trigger, corner on corner, this far out past it.
    pub over: Option<f64>,
    pub focus: bool,
}

pub struct Open {
    trigger: Element,
    panel: HtmlElement,
    listeners: Vec<Listener>,
    frame: Rc<Cell<Option<AnimationFrameRequestHandle>>>,
    focusing: Option<AnimationFrameRequestHandle>,
    observer: Option<(ResizeObserver, Closure<dyn FnMut()>)>,
}

impl Drop for Open {
    fn drop(&mut self) {
        if let Some(frame) = self.frame.take() {
            frame.cancel();
        }
        if let Some(frame) = self.focusing.take() {
            frame.cancel();
        }
        if let Some((observer, _)) = self.observer.take() {
            observer.disconnect();
        }
        self.listeners.clear();
        // Focus goes back only if this menu held it, or its removal left it on the body.
        let active = document().active_element();
        let orphaned = active.as_ref().is_none_or(|a| a.tag_name() == "BODY");
        if (orphaned || self.panel.contains(active.as_deref()))
            && let Some(trigger) = self.trigger.dyn_ref::<HtmlElement>()
        {
            let _ = trigger.focus();
        }
    }
}

/// Places `panel` by `trigger` and wires it until the result is dropped. `close` closes the menu.
pub fn open(panel: HtmlElement, trigger: Element, options: Options, close: Rc<dyn Fn()>) -> Open {
    let in_dialog = trigger.closest("[role='dialog']").ok().flatten().is_some();
    if in_dialog {
        let _ = panel.set_attribute("data-in-dialog", "");
    }
    measure(&panel, &trigger, options);

    // Re-anchoring: once a frame, and never for a scroll inside the panel.
    let frame = Rc::new(Cell::new(None));
    let schedule = {
        let (frame, panel, trigger) = (frame.clone(), panel.clone(), trigger.clone());
        move |event: Option<Event>| {
            let inside = event
                .and_then(|e| e.target())
                .and_then(|t| t.dyn_into::<Node>().ok())
                .is_some_and(|t| panel.contains(Some(&t)));
            if inside || frame.get().is_some() {
                return;
            }
            let (held, panel, trigger) = (frame.clone(), panel.clone(), trigger.clone());
            let next = request_animation_frame_with_handle(move || {
                held.set(None);
                measure(&panel, &trigger, options);
            });
            frame.set(next.ok());
        }
    };
    let mut listeners = Vec::with_capacity(8);
    let moved = |target: &web_sys::EventTarget, name| {
        let schedule = schedule.clone();
        capture(target, name, move |e| schedule(Some(e)))
    };
    listeners.push(moved(&window(), "scroll"));
    listeners.push(moved(&window(), "resize"));
    if let Some(viewport) = window().visual_viewport() {
        listeners.push(moved(&viewport, "resize"));
    }
    // And when the panel, or a row that arrived late, changes size.
    let resized = schedule.clone();
    let resized = Closure::<dyn FnMut()>::new(move || resized(None));
    let observer = ResizeObserver::new(resized.as_ref().unchecked_ref()).ok().map(|observer| {
        observer.observe(&panel);
        let rows = panel.children();
        for i in 0..rows.length() {
            if let Some(row) = rows.item(i) {
                observer.observe(&row);
            }
        }
        (observer, resized)
    });

    // Escape and a press outside close, on the way down so nothing on the way can swallow them.
    let (escaped, pressed) = (close.clone(), close.clone());
    listeners.push(capture(&document(), "keydown", move |event| {
        let event = event.unchecked_into::<KeyboardEvent>();
        if event.key() == "Escape" {
            event.stop_propagation();
            escaped();
        }
    }));
    let (inside, anchor) = (panel.clone(), trigger.clone());
    listeners.push(capture(&document(), "pointerdown", move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Node>().ok()) else { return };
        if !inside.contains(Some(&target)) && !anchor.contains(Some(&target)) {
            pressed();
        }
    }));
    // In a dialog, claim Escape before the dialog sees it.
    if in_dialog {
        listeners.push(capture(&window(), "keydown", |event| {
            if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
                event.prevent_default();
            }
        }));
    }
    let held = panel.clone();
    let typed = RefCell::new((String::new(), 0.0));
    listeners.push(on(&panel, "keydown", move |event| {
        keys(&held, &event.unchecked_into(), &typed, &*close);
    }));

    let focusing = options.focus.then(|| {
        let panel = panel.clone();
        request_animation_frame_with_handle(move || {
            let first = items(&panel).into_iter().next().or_else(|| {
                let other = panel.query_selector("input, button:not(:disabled), a[href]").ok().flatten();
                other.map(JsCast::unchecked_into)
            });
            focus(first.as_ref().unwrap_or(&panel));
        })
        .ok()
    });

    Open { trigger, panel, listeners, frame, focusing: focusing.flatten(), observer }
}

/// Focuses without scrolling the page under the fixed panel.
fn focus(element: &HtmlElement) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.focus_with_options(&options);
}

/// The rows the keyboard may land on.
fn items(panel: &HtmlElement) -> Vec<HtmlElement> {
    let Ok(found) = panel.query_selector_all(ITEM) else { return Vec::new() };
    (0..found.length())
        .filter_map(|i| found.item(i))
        .map(JsCast::unchecked_into::<HtmlElement>)
        .filter(|row| {
            !row.matches(":disabled, [aria-disabled='true']").unwrap_or(false) && row.offset_parent().is_some()
        })
        .collect()
}

fn keys(panel: &HtmlElement, event: &KeyboardEvent, typed: &RefCell<(String, f64)>, close: &dyn Fn()) {
    let rows = items(panel);
    if rows.is_empty() {
        return;
    }
    let len = rows.len();
    let active = document().active_element();
    let current = rows.iter().position(|row| active.as_ref().is_some_and(|a| a.is_same_node(Some(row))));
    let go = |index: usize| {
        event.prevent_default();
        let row = &rows[index % len];
        focus(row);
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_block(web_sys::ScrollLogicalPosition::Nearest);
        row.scroll_into_view_with_scroll_into_view_options(&options);
    };
    let key = event.key();
    match key.as_str() {
        "ArrowDown" => return go(current.map_or(0, |at| at + 1)),
        // From nowhere, Up enters at the bottom.
        "ArrowUp" => return go(current.map_or(len - 1, |at| at + len - 1)),
        "Home" => return go(0),
        "End" => return go(len - 1),
        // Tab dismisses; the browser then moves on from the trigger, which the close focuses.
        "Tab" => return close(),
        _ => {}
    }
    let mut chars = key.chars();
    let (Some(_), None) = (chars.next(), chars.next()) else { return };
    if key == " " || event.ctrl_key() || event.meta_key() || event.alt_key() {
        return;
    }
    let now = js_sys::Date::now();
    let mut typed = typed.borrow_mut();
    if now - typed.1 > TYPEAHEAD_MS {
        typed.0.clear();
    }
    typed.0.push_str(&key.to_lowercase());
    typed.1 = now;
    // From the row after the focused one, so a repeated letter goes round the rows that start with it.
    let from = current.map_or(0, |at| at + 1);
    let found = (0..len)
        .map(|i| (from + i) % len)
        .find(|i| rows[*i].text_content().unwrap_or_default().trim().to_lowercase().starts_with(typed.0.as_str()));
    if let Some(found) = found {
        go(found);
    }
}

/// The leading number of a CSS length, or 0.
fn number(value: &str) -> f64 {
    js_sys::parse_float(value).max(0.0)
}

fn measure(panel: &HtmlElement, trigger: &Element, options: Options) {
    let rect = trigger.get_bounding_client_rect();
    // A trigger with no box has no place: keep the last one.
    if rect.width() == 0.0 && rect.height() == 0.0 {
        return;
    }
    let Some(root) = document().document_element() else { return };
    let root = window().get_computed_style(&root).ok().flatten();
    let safe = |name: &str| number(&root.as_ref().and_then(|s| s.get_property_value(name).ok()).unwrap_or_default());
    let width = window().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or_default();
    let height = window().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or_default();
    let bounds = Rect {
        top: EDGE + safe("--safe-top"),
        bottom: height - EDGE - safe("--safe-bottom"),
        left: EDGE + safe("--safe-left"),
        right: width - EDGE - safe("--safe-right"),
    };
    let style = panel.style();
    // The panel's own height, free of the last cap; restored before anything paints.
    let cap = style.get_property_value("--anchored-menu-max-h").unwrap_or_default();
    let _ = style.set_property("--anchored-menu-max-h", "none");
    let natural = f64::from(panel.offset_height());
    let _ = style.set_property("--anchored-menu-max-h", &cap);
    let _ = style.set_property("--anchored-menu-anchor-w", &px(rect.width().round()));
    let panel_width = f64::from(panel.offset_width());

    let mut anchor = Rect { top: rect.top(), bottom: rect.bottom(), left: rect.left(), right: rect.right() };
    let mut align = options.align;
    let mut gap = GAP;
    if let Some(over) = options.over {
        let pad = over.min((rect.top() - safe("--safe-top") - OVER_EDGE).floor()).max(0.0);
        let _ = style.set_property("--over-pad", &px(pad));
        // Placed from the left whichever corner it is: `right` is measured inside the scrollbar's gutter.
        if align == Align::End {
            anchor.right += pad;
            anchor.left = anchor.right - panel_width;
        } else {
            anchor.left -= pad;
        }
        align = Align::Start;
        gap = -rect.height() - pad;
    }
    let placed = place(Input {
        anchor,
        panel_height: natural,
        bounds,
        width,
        height,
        side: options.side,
        align,
        gap,
        panel_width: Some(panel_width),
    });
    let (on, off) = if placed.side == Side::Top { ("bottom", "top") } else { ("top", "bottom") };
    let _ = style.remove_property(off);
    let _ = style.set_property(on, &px(placed.offset));
    let (on, off) = if align == Align::End { ("right", "left") } else { ("left", "right") };
    let _ = style.remove_property(off);
    let _ = style.set_property(on, &px(placed.inset));
    let _ = style.set_property("--anchored-menu-max-h", &px(placed.max_height));
    let _ = style.remove_property("visibility");
    let _ = panel.set_attribute("data-side", placed.side.name());
}

fn px(value: f64) -> String {
    [&fixed(value, 3), "px"].concat()
}
