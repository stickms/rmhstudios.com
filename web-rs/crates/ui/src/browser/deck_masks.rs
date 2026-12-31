//! The mask editor of a picture-occlusion card (`OcclusionEditor`): drag on the picture to add, move and resize; the
//! list and the keys do the same without a pointer. The masks are kept on the form's `[data-occlusion]`.

use std::cell::{Cell, RefCell};

use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, PointerEvent};

use super::dom::{self, all, find, set_attr};
use crate::calc::deck_masks::{self as masks, Mask, Rect};

/// One arrow key press moves a mask by this share of the picture.
const STEP: f64 = 0.01;

enum Drag {
    New { from: (f64, f64), to: Rect },
    Move { id: u32, grab: (f64, f64) },
    Resize { id: u32, corner: String },
}

thread_local! {
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    /// The pointer that drags.
    static POINTER: Cell<i32> = const { Cell::new(0) };
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn holder(within: &Element) -> Option<Element> {
    within.closest("[data-occlusion]").ok().flatten()
}

fn of_form(form: &Element) -> Option<Element> {
    find::<Element>(form, "[data-occlusion]")
}

fn list(holder: &Element) -> Vec<Mask> {
    serde_json::from_str(&attr(holder, "data-masks")).unwrap_or_default()
}

fn selected(holder: &Element) -> Option<u32> {
    attr(holder, "data-selected").parse().ok()
}

fn keep(holder: &Element, list: &[Mask]) {
    set_attr(holder, "data-masks", Some(&serde_json::to_string(list).unwrap_or_default()));
}

/// The picture of the form's front, as the server or an upload put it there.
fn picture(form: &Element) -> Option<(String, String)> {
    let holder = find::<Element>(form, "[data-picture=front]")?;
    let url = attr(&holder, "data-url");
    if url.is_empty() {
        return None;
    }
    let alt = find::<web_sys::HtmlInputElement>(&holder, "[data-alt]").map(|i| i.value()).unwrap_or_default();
    Some((url, alt))
}

/// The editor drawn again from what the form holds.
pub fn refresh(form: &Element) {
    let Some(holder) = of_form(form) else { return };
    let picture = picture(form);
    let list = list(&holder);
    holder.set_inner_html(&masks::editor(&masks::Editor {
        uid: &attr(&holder, "data-uid"),
        picture: picture.as_ref().map(|(url, alt)| (url.as_str(), alt.as_str())),
        mode: &attr(&holder, "data-mode"),
        masks: &list,
        selected: selected(&holder),
        errors: form.has_attribute("data-submitted"),
    }));
}

/// The form's masks emptied, after its card was added.
pub fn reset(form: &Element) {
    let Some(holder) = of_form(form) else { return };
    for name in ["data-selected", "data-floor"] {
        set_attr(&holder, name, None);
    }
    set_attr(&holder, "data-mode", Some("hide-all"));
    keep(&holder, &[]);
    refresh(form);
}

/// What is sent: the mode and the masks, labels trimmed.
pub fn value(form: &Element) -> serde_json::Value {
    let Some(holder) = of_form(form) else { return serde_json::Value::Null };
    let mut list = list(&holder);
    for mask in &mut list {
        mask.label = mask.label.trim().to_owned();
    }
    serde_json::json!({ "mode": attr(&holder, "data-mode"), "masks": list })
}

pub fn check(form: &Element) -> Result<(), crate::calc::deck::CardError> {
    of_form(form).map_or(Err(crate::calc::deck::CardError::NoMasks), |holder| masks::check(&list(&holder)))
}

/// A label that is still wanted, marked; the first such field is returned.
pub fn mark(form: &Element) -> Option<Element> {
    let mut first = None;
    for input in all::<web_sys::HtmlInputElement>(form, "[data-occlusion] [data-label]") {
        let missing = input.value().trim().is_empty();
        set_attr(&input, "aria-invalid", missing.then_some("true"));
        if let Some(line) = input.parent_element().and_then(|p| find::<Element>(&p, "[data-label-error]")) {
            set_attr(&line, "hidden", (!missing).then_some(""));
        }
        if missing && first.is_none() {
            first = Some(Element::from(input));
        }
    }
    first
}

/// The boxes, the pressed number and the surface's words, without drawing the list again: a field keeps its focus.
fn paint(holder: &Element) {
    let list = list(holder);
    let selected = selected(holder);
    if let Some(layer) = find::<Element>(holder, "[data-layer]") {
        layer.set_inner_html(&masks::boxes(&list, selected));
    }
    if let Some(surface) = find::<Element>(holder, "[data-surface]") {
        set_attr(&surface, "aria-label", Some(&masks::surface_label(&list, selected)));
    }
    for button in all::<Element>(holder, "[data-act=select-mask]") {
        let on = selected.is_some_and(|id| attr(&button, "data-mask") == id.to_string());
        set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
    }
}

fn select(holder: &Element, id: Option<u32>) {
    set_attr(holder, "data-selected", id.map(|id| id.to_string()).as_deref());
    paint(holder);
}

/// A change to which masks there are, or their order: the whole editor again.
fn redrawn(holder: &Element) {
    let Some(form) = holder.closest("form").ok().flatten() else { return };
    refresh(&form);
    super::deck::recheck(&form);
}

fn add(holder: &Element, at: Rect) {
    let mut list = list(holder);
    if list.len() >= masks::MAX_MASKS {
        return;
    }
    // Never an id that was handed out before: a mask keeps its card and its history.
    let id = masks::next_id(&list, attr(holder, "data-floor").parse().unwrap_or(0));
    set_attr(holder, "data-floor", Some(&id.to_string()));
    let mut mask = Mask { id, ..Mask::default() };
    mask.place(at);
    list.push(mask);
    keep(holder, &list);
    set_attr(holder, "data-selected", Some(&id.to_string()));
    redrawn(holder);
    if let Some(label) = find::<Element>(holder, &["[data-label][data-mask='", &id.to_string(), "']"].concat()) {
        dom::focus(&label);
    }
}

fn remove(holder: &Element, id: u32) {
    let mut list = list(holder);
    let Some(at) = list.iter().position(|m| m.id == id) else { return };
    // The floor still counts the one that goes.
    let floor = attr(holder, "data-floor").parse().unwrap_or(0).max(id);
    set_attr(holder, "data-floor", Some(&floor.to_string()));
    list.remove(at);
    keep(holder, &list);
    let next = list.get(at).or_else(|| at.checked_sub(1).and_then(|i| list.get(i))).map(|m| m.id);
    set_attr(holder, "data-selected", next.map(|id| id.to_string()).as_deref());
    redrawn(holder);
    if let Some(surface) = find::<Element>(holder, "[data-surface]") {
        dom::focus(&surface);
    }
}

fn shift(holder: &Element, id: u32, up: bool) {
    let mut list = list(holder);
    let Some(at) = list.iter().position(|m| m.id == id) else { return };
    let to = if up { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < list.len()) };
    let Some(to) = to else { return };
    list.swap(at, to);
    keep(holder, &list);
    redrawn(holder);
    let act = if up { "mask-up" } else { "mask-down" };
    let button = ["[data-act=", act, "][data-mask='", &id.to_string(), "']:not([disabled])"].concat();
    let other = ["[data-act=select-mask][data-mask='", &id.to_string(), "']"].concat();
    if let Some(button) = find::<Element>(holder, &button).or_else(|| find::<Element>(holder, &other)) {
        dom::focus(&button);
    }
}

/// The editor's buttons.
pub fn press(pressed: &Element) {
    let Some(holder) = holder(pressed) else { return };
    let id: u32 = attr(pressed, "data-mask").parse().unwrap_or(0);
    match attr(pressed, "data-act").as_str() {
        "add-mask" => add(&holder, Rect { x: 0.35, y: 0.4, w: 0.3, h: 0.2 }),
        "select-mask" => select(&holder, Some(id)),
        "mask-up" => shift(&holder, id, true),
        "mask-down" => shift(&holder, id, false),
        "mask-delete" => remove(&holder, id),
        _ => {}
    }
}

/// A mask's label, or the mode. True when it was the editor's.
pub fn input(target: &Element) -> bool {
    let Some(holder) = holder(target) else { return false };
    if target.has_attribute("data-label") {
        let id: u32 = attr(target, "data-mask").parse().unwrap_or(0);
        let mut list = list(&holder);
        if let (Some(mask), Some(field)) =
            (list.iter_mut().find(|m| m.id == id), target.dyn_ref::<web_sys::HtmlInputElement>())
        {
            mask.label = field.value();
        }
        keep(&holder, &list);
        if let Some(form) = holder.closest("form").ok().flatten() {
            if form.has_attribute("data-submitted") {
                mark(&form);
            }
            super::deck::recheck(&form);
        }
        return true;
    }
    if let Some(select) = target.dyn_ref::<web_sys::HtmlSelectElement>() {
        let mode = select.value();
        set_attr(&holder, "data-mode", Some(&mode));
        if let Some(hint) = find::<Element>(&holder, "[data-mode-hint]") {
            hint.set_text_content(Some(masks::mode_hint(&mode)));
        }
    }
    true
}

/// A label's field selects its mask.
pub fn focused(target: &Element) {
    if target.has_attribute("data-label")
        && let Some(holder) = holder(target)
    {
        select(&holder, attr(target, "data-mask").parse().ok());
    }
}

/// Arrows move the selected mask, Shift with them resizes it, Delete removes it. Only on the surface and the numbers.
pub fn key(target: &Element, event: &KeyboardEvent) {
    if !target.has_attribute("data-surface") && attr(target, "data-act") != "select-mask" {
        return;
    }
    if event.alt_key() || event.ctrl_key() || event.meta_key() {
        return;
    }
    let Some(holder) = holder(target) else { return };
    let Some(id) = selected(&holder) else { return };
    let (dx, dy) = match event.key().as_str() {
        "ArrowLeft" => (-STEP, 0.0),
        "ArrowRight" => (STEP, 0.0),
        "ArrowUp" => (0.0, -STEP),
        "ArrowDown" => (0.0, STEP),
        "Delete" | "Backspace" => {
            event.prevent_default();
            remove(&holder, id);
            return;
        }
        _ => return,
    };
    event.prevent_default();
    let mut list = list(&holder);
    let Some(mask) = list.iter_mut().find(|m| m.id == id) else { return };
    let to = if event.shift_key() { masks::resize(mask.rect(), dx, dy) } else { masks::nudge(mask.rect(), dx, dy) };
    mask.place(to);
    keep(&holder, &list);
    paint(&holder);
}

/// A point of the picture, 0 to 1 each way.
fn point(holder: &Element, event: &PointerEvent) -> Option<(f64, f64)> {
    let rect = find::<Element>(holder, "[data-board]")?.get_bounding_client_rect();
    if rect.width() == 0.0 || rect.height() == 0.0 {
        return None;
    }
    let held = |n: f64| n.clamp(0.0, 1.0);
    Some((
        held((f64::from(event.client_x()) - rect.left()) / rect.width()),
        held((f64::from(event.client_y()) - rect.top()) / rect.height()),
    ))
}

pub fn down(target: &Element, event: &PointerEvent) {
    let Some(surface) = target.closest("[data-surface]").ok().flatten() else { return };
    let Some(holder) = holder(&surface) else { return };
    if event.button() != 0 {
        return;
    }
    let Some(at) = point(&holder, event) else { return };
    let list = list(&holder);
    let mask = target.closest("[data-mask]").ok().flatten();
    let mask =
        mask.and_then(|m| attr(&m, "data-mask").parse::<u32>().ok()).and_then(|id| list.iter().find(|m| m.id == id));
    let drag = match mask {
        Some(mask) if target.has_attribute("data-corner") => {
            Drag::Resize { id: mask.id, corner: attr(target, "data-corner") }
        }
        Some(mask) => Drag::Move { id: mask.id, grab: (at.0 - mask.x, at.1 - mask.y) },
        None if list.len() >= masks::MAX_MASKS => return,
        None => Drag::New { from: at, to: Rect { x: at.0, y: at.1, w: 0.0, h: 0.0 } },
    };
    event.prevent_default();
    dom::focus(&surface);
    let _ = surface.set_pointer_capture(event.pointer_id());
    POINTER.set(event.pointer_id());
    select(&holder, mask.map(|m| m.id));
    DRAG.set(Some(drag));
}

pub fn moved(target: &Element, event: &PointerEvent) {
    if DRAG.with_borrow(Option::is_none) || POINTER.get() != event.pointer_id() {
        return;
    }
    let Some(holder) = holder(target) else { return };
    let Some(at) = point(&holder, event) else { return };
    DRAG.with_borrow_mut(|drag| {
        let Some(drag) = drag else { return };
        if let Drag::New { from, to } = drag {
            *to = Rect { x: from.0.min(at.0), y: from.1.min(at.1), w: (at.0 - from.0).abs(), h: (at.1 - from.1).abs() };
            let Some(layer) = find::<Element>(&holder, "[data-layer]") else { return };
            if let Some(old) = find::<Element>(&layer, "[data-new]") {
                old.remove();
            }
            let html =
                [r#"<div class="dk-mask" data-new aria-hidden="true" style=""#, &masks::style(*to), r#""></div>"#];
            let _ = layer.insert_adjacent_html("beforeend", &html.concat());
            return;
        }
        let mut list = list(&holder);
        let id = match drag {
            Drag::Move { id, .. } | Drag::Resize { id, .. } => *id,
            Drag::New { .. } => return,
        };
        let Some(mask) = list.iter_mut().find(|m| m.id == id) else { return };
        let to = match drag {
            Drag::Move { grab, .. } => masks::nudge(mask.rect(), at.0 - grab.0 - mask.x, at.1 - grab.1 - mask.y),
            Drag::Resize { corner, .. } => masks::corner(mask.rect(), corner, at),
            Drag::New { .. } => return,
        };
        mask.place(to);
        keep(&holder, &list);
        paint(&holder);
    });
}

/// The pointer is up (`commit`), or was taken away.
pub fn up(target: &Element, event: &PointerEvent, commit: bool) {
    if POINTER.get() != event.pointer_id() {
        return;
    }
    let Some(drag) = DRAG.take() else { return };
    let Some(holder) = holder(target) else { return };
    let Drag::New { to, .. } = drag else { return };
    // A drag shorter than the smallest mask, either way, is a click.
    if commit && to.w >= masks::MIN_SIZE && to.h >= masks::MIN_SIZE {
        add(&holder, masks::from_drag((to.x, to.y), (to.x + to.w, to.y + to.h)));
    } else {
        paint(&holder);
    }
}
