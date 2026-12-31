//! The site's shared controls on the server's markup: tabs (`ui/tabs.tsx`), the slider and the switch.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{later, on, one, passive, set_attr, still, window, within};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent, PointerEvent};

use super::{attr, closest, first, set_style, unset_style};

/// The marker's glide: `DURATION.glide` and `EASE.glide` of `lib/motion.ts`.
const GLIDE_MS: i32 = 240;

/// The strip named `name`; `chosen` is told the id of a newly chosen tab.
pub fn tabs(name: &str, chosen: impl Fn(&str) + 'static) {
    let Some(strip) = one(&format!("[data-tabs='{name}']")) else { return };
    let buttons = within(&strip, "[role='tab']");
    let on_class = buttons.iter().find(|b| attr(b, "data-tab-active") == "true").map(Element::class_name);
    let off_class = buttons.iter().find(|b| attr(b, "data-tab-active") == "false").map(Element::class_name);
    let (Some(on_class), Some(off_class)) = (on_class, off_class) else { return };
    let buttons = Rc::new(buttons);
    let gliding = Rc::new(Cell::new(0u32));

    let select: Rc<dyn Fn(usize, bool)> = {
        let (strip, buttons) = (strip.clone(), buttons.clone());
        Rc::new(move |to: usize, focus: bool| {
            let Some(tab) = buttons.get(to) else { return };
            if focus && let Some(tab) = tab.dyn_ref::<HtmlElement>() {
                let _ = tab.focus();
            }
            if attr(tab, "data-tab-active") == "true" {
                return;
            }
            let from = buttons.iter().find(|b| attr(b, "data-tab-active") == "true").cloned();
            for (i, button) in buttons.iter().enumerate() {
                let is = i == to;
                let said = if is { "true" } else { "false" };
                set_attr(button, "aria-selected", Some(said));
                set_attr(button, "data-tab-active", Some(said));
                set_attr(button, "tabindex", Some(if is { "0" } else { "-1" }));
                button.set_class_name(if is { &on_class } else { &off_class });
            }
            set_style(&strip, "--tab-i", &to.to_string());
            if let Some(from) = from
                && !still()
            {
                glide(&strip, &from, tab, &gliding);
            }
            reveal(&strip, tab);
            chosen(&attr(tab, "data-id"));
        })
    };

    on(&strip, "click", {
        let (select, buttons) = (select.clone(), buttons.clone());
        move |event| {
            let Some(tab) = closest(&event, "[role='tab']") else { return };
            if let Some(i) = buttons.iter().position(|b| *b == tab) {
                select(i, false);
            }
        }
    });
    on(&strip, "keydown", {
        let buttons = buttons.clone();
        move |event| {
            let Some(key) = event.dyn_ref::<KeyboardEvent>() else { return };
            let Some(at) = buttons.iter().position(|b| attr(b, "data-tab-active") == "true") else { return };
            let n = buttons.len();
            let next = match key.key().as_str() {
                "ArrowRight" | "ArrowDown" => (at + 1) % n,
                "ArrowLeft" | "ArrowUp" => (at + n - 1) % n,
                "Home" => 0,
                "End" => n - 1,
                _ => return,
            };
            event.prevent_default();
            if next != at {
                select(next, true);
            }
        }
    });

    // The fades at a strip that scrolls.
    let edges = {
        let strip = strip.clone();
        move || {
            let max = strip.scroll_width() - strip.client_width();
            let at = strip.scroll_left().abs();
            let said = |on: bool| if on { "true" } else { "false" };
            set_attr(&strip, "data-fade-start", Some(said(max > 1 && at > 1)));
            set_attr(&strip, "data-fade-end", Some(said(max > 1 && at < max - 1)));
        }
    };
    edges();
    if let Some(tab) = buttons.iter().find(|b| attr(b, "data-tab-active") == "true") {
        reveal(&strip, tab);
    }
    passive(&strip, "scroll", {
        let edges = edges.clone();
        move |_| edges()
    });
    passive(&window(), "resize", move |_| edges());
}

/// Scrolls the strip so the tab is clear of the fade.
fn reveal(strip: &Element, tab: &Element) {
    if strip.scroll_width() <= strip.client_width() {
        return;
    }
    let (strip_box, tab_box) = (strip.get_bounding_client_rect(), tab.get_bounding_client_rect());
    let inset = 24.0;
    let by = if tab_box.left() - inset < strip_box.left() {
        tab_box.left() - inset - strip_box.left()
    } else if tab_box.right() + inset > strip_box.right() {
        tab_box.right() + inset - strip_box.right()
    } else {
        return;
    };
    strip.scroll_by_with_x_and_y(by, 0.0);
}

/// The marker under the old tab slides to the new one.
fn glide(strip: &Element, from: &Element, to: &Element, running: &Rc<Cell<u32>>) {
    let Some(indicator) = first(strip, "[data-tab-indicator]") else { return };
    let Some(line) = first(&indicator, "[data-tab-indicator-slice='mid']") else { return };
    let base = indicator.get_bounding_client_rect();
    let place = |tab: &Element| {
        let tab = tab.get_bounding_client_rect();
        // A rule 2px thick, 1px below the tab.
        let y = tab.bottom() - base.top() - 1.0;
        format!("translate({}px, {y}px) scaleX({})", tab.left() - base.left(), tab.width() / 100.0)
    };
    let (start, end) = (place(from), place(to));
    set_style(&line, "height", "2px");
    set_style(&line, "transition", "none");
    set_style(&line, "transform", &start);
    set_attr(strip, "data-tab-gliding", Some(""));
    // Read, so that the start is taken before the end is set.
    let _ = line.get_bounding_client_rect();
    set_style(&line, "transition", &format!("transform {GLIDE_MS}ms cubic-bezier(0.2, 0, 0, 1)"));
    set_style(&line, "transform", &end);
    let this = running.get().wrapping_add(1);
    running.set(this);
    let (strip, running) = (strip.clone(), running.clone());
    later(GLIDE_MS, move || {
        if running.get() == this {
            set_attr(&strip, "data-tab-gliding", None);
            unset_style(&line, "transition");
        }
    });
}

/// What a slider tells of its new value.
type Changed = Box<dyn FnMut(u32)>;

#[derive(Clone)]
pub struct Slider {
    wrapper: Element,
    range: Element,
    thumb: Element,
    min: f64,
    max: f64,
    value: Rc<Cell<f64>>,
    changed: Rc<RefCell<Changed>>,
}

impl Slider {
    pub fn value(&self) -> u32 {
        self.value.get() as u32
    }

    /// Moves the thumb, telling no one.
    pub fn show(&self, value: f64) {
        self.value.set(value);
        let percent = (value - self.min) / (self.max - self.min) * 100.0;
        set_style(&self.range, "right", &format!("{}%", 100.0 - percent));
        set_style(&self.wrapper, "left", &format!("calc({percent}% + {}px)", 8.0 - percent / 50.0 * 8.0));
        set_attr(&self.thumb, "aria-valuenow", Some(&value.to_string()));
    }

    fn set(&self, to: f64) {
        let to = to.round().clamp(self.min, self.max);
        if to != self.value.get() {
            self.show(to);
            if let Ok(mut changed) = self.changed.try_borrow_mut() {
                changed(to as u32);
            }
        }
    }
}

pub fn slider(id: &str, changed: impl FnMut(u32) + 'static) -> Option<Slider> {
    let root = one(&format!("#{id}[data-slot='slider']"))?;
    let range = first(&root, "[data-slot='slider-range']")?;
    let thumb = first(&root, "[role='slider']")?;
    let wrapper = thumb.parent_element()?;
    let number = |name: &str| attr(&thumb, name).parse::<f64>().ok();
    let slider = Slider {
        min: number("aria-valuemin")?,
        max: number("aria-valuemax")?,
        value: Rc::new(Cell::new(number("aria-valuenow")?)),
        changed: Rc::new(RefCell::new(Box::new(changed))),
        wrapper,
        range,
        thumb: thumb.clone(),
    };
    let at = {
        let (root, slider) = (root.clone(), slider.clone());
        move |event: &PointerEvent| {
            let rect = root.get_bounding_client_rect();
            let width = if rect.width() > 0.0 { rect.width() } else { 1.0 };
            let along = ((f64::from(event.client_x()) - rect.left()) / width).clamp(0.0, 1.0);
            slider.set(slider.min + along * (slider.max - slider.min));
        }
    };
    let held = Rc::new(Cell::new(false));
    on(&root, "pointerdown", {
        let (root, at, held) = (root.clone(), at.clone(), held.clone());
        move |event| {
            let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
            if pointer.button() != 0 {
                return;
            }
            event.prevent_default();
            let _ = root.set_pointer_capture(pointer.pointer_id());
            held.set(true);
            at(pointer);
            if let Some(thumb) = thumb.dyn_ref::<HtmlElement>() {
                let _ = thumb.focus();
            }
        }
    });
    on(&root, "pointermove", {
        let (root, held) = (root.clone(), held.clone());
        move |event| {
            let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
            if held.get() && root.has_pointer_capture(pointer.pointer_id()) {
                at(pointer);
            }
        }
    });
    for name in ["pointerup", "pointercancel"] {
        let (root, held) = (root.clone(), held.clone());
        on(&root.clone(), name, move |event| {
            let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
            if held.replace(false) && root.has_pointer_capture(pointer.pointer_id()) {
                let _ = root.release_pointer_capture(pointer.pointer_id());
            }
        });
    }
    on(&root, "keydown", {
        let slider = slider.clone();
        move |event| {
            let Some(key) = event.dyn_ref::<KeyboardEvent>() else { return };
            let now = slider.value.get();
            let step = if key.shift_key() { 10.0 } else { 1.0 };
            let next = match key.key().as_str() {
                "ArrowRight" | "ArrowUp" => now + step,
                "ArrowLeft" | "ArrowDown" => now - step,
                "PageUp" => now + 10.0,
                "PageDown" => now - 10.0,
                "Home" => slider.min,
                "End" => slider.max,
                _ => return,
            };
            event.prevent_default();
            slider.set(next);
        }
    });
    Some(slider)
}

pub fn switch(selector: &str, changed: impl Fn(bool) + 'static) {
    let Some(button) = one(selector) else { return };
    let thumb = first(&button, "span");
    let this = button.clone();
    on(&button, "click", move |_| {
        let on = attr(&this, "aria-checked") != "true";
        set_attr(&this, "aria-checked", Some(if on { "true" } else { "false" }));
        let classes = this.class_list();
        for class in ["bg-site-accent", "in-[.site-shell]:bg-site-text"] {
            let _ = classes.toggle_with_force(class, on);
        }
        // Both colours at once would leave it to the sheet's order, where the off one wins.
        let _ = classes.toggle_with_force("bg-site-border", !on);
        if let Some(thumb) = &thumb {
            let classes = thumb.class_list();
            for class in ["translate-x-6", "rtl:-translate-x-6"] {
                let _ = classes.toggle_with_force(class, on);
            }
            let _ = classes.toggle_with_force("translate-x-0", !on);
        }
        changed(on);
    });
}
