//! What a page of forms needs beyond a press: a field written into at its caret, keys and a pointer on one element, an
//! element's size, a list that stays at its end, and an answer that comes in pieces.
//!
//! | Attribute | What it does |
//! | --- | --- |
//! | `data-value` | on a `textarea` or `select`: what it holds. Typing changes a field, its markup does not |
//! | `data-keys="Enter *"` with `data-onkey` | those keys, pressed inside, are the game's (`*`: any that types) |
//! | `data-pointer` | `"$value"` is `kind,x,y,pointer,buttons` for `move`, `down`, `leave`, `focus`, `blur` |
//! | `data-size` | `"$value"` is `width,height,window,font,still` when the element is drawn and when it changes; `font` of its `[data-font]` |
//! | `data-stick` | stays scrolled to its end, if it was there |
//! | `data-caret` | on a field: `"$value"` is where its caret is (UTF-16 units), after a press or a key |
//! | `data-keep-focus` | a press here leaves the keyboard where it is |

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AbortController, Element, Event, Headers, HtmlTextAreaElement, KeyboardEvent, PointerEvent,
    ReadableStreamDefaultReader, RequestInit, Response, ScrollIntoViewOptions, ScrollLogicalPosition,
};

use super::Stage;
use super::dom::{after, document, on, window};
use crate::Game;
use crate::cx::{Answer, Edit, Hear, Piece};

/// What the kit keeps for these.
#[derive(Default)]
pub(super) struct Kept {
    streams: RefCell<Vec<(u8, AbortController)>>,
    sizes: RefCell<Vec<(Element, String)>>,
}

fn all(root: &Element, selector: &str) -> Vec<Element> {
    let Ok(found) = root.query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|i| found.item(i)?.dyn_into().ok()).collect()
}

/// Which lists are at their end, before the page changes.
pub(super) fn stuck(root: &Element) -> Vec<Element> {
    let mut at_end = all(root, "[data-stick]");
    at_end.retain(|el| el.scroll_height() - el.scroll_top() - el.client_height() < 32);
    at_end
}

pub(super) fn stick(stuck: &[Element]) {
    for el in stuck {
        el.set_scroll_top(el.scroll_height());
    }
}

fn selector(found: &str) -> Option<Element> {
    document().query_selector(found).ok()?
}

/// Writes into a field as the reader would. The answer is what it then holds.
pub(super) fn edit(into: &str, edit: &Edit, focus: bool) -> Option<String> {
    let found = selector(into)?;
    let field: HtmlTextAreaElement = found.dyn_into().ok()?;
    let value: Vec<u16> = field.value().encode_utf16().collect();
    let start = field.selection_start().ok().flatten().map_or(value.len(), |at| at as usize).min(value.len());
    let end = field.selection_end().ok().flatten().map_or(value.len(), |at| at as usize).clamp(start, value.len());
    let take = |from: usize, to: usize| String::from_utf16_lossy(&value[from..to]);
    let (now, caret) = match edit {
        Edit::Insert(text) => {
            let now = [take(0, start), text.clone(), take(end, value.len())].concat();
            (now, start + text.encode_utf16().count())
        }
        Edit::Backspace => {
            let from = if start == end { start.saturating_sub(1) } else { start };
            ([take(0, from), take(end, value.len())].concat(), from)
        }
        // As an edit, so that the browser's undo brings the text back.
        Edit::Clear => {
            let _ = field.focus();
            field.select();
            let html: web_sys::HtmlDocument = document().unchecked_into();
            if !html.exec_command("delete").unwrap_or(false) || !field.value().is_empty() {
                field.set_value("");
            }
            return Some(field.value());
        }
        Edit::End(text) => {
            field.set_value(text);
            (text.clone(), text.encode_utf16().count())
        }
    };
    if field.value() != now {
        field.set_value(&now);
    }
    if focus {
        let _ = field.focus();
    }
    let _ = field.set_selection_range(caret as u32, caret as u32);
    Some(now)
}

/// Brings an element into view, by the shortest way.
pub(super) fn reveal(found: &str) {
    let found = found.to_owned();
    after(0.0, move || {
        if let Some(el) = selector(&found) {
            let how = ScrollIntoViewOptions::new();
            how.set_block(ScrollLogicalPosition::Nearest);
            el.scroll_into_view_with_scroll_into_view_options(&how);
        }
    });
}

impl Kept {
    pub(super) fn stop(&self, slot: u8) {
        self.streams.borrow_mut().retain(|(of, abort)| {
            if *of == slot {
                abort.abort();
            }
            *of != slot
        });
    }
}

/// Sends `body` and hands on what comes back, piece by piece. A second one in the same slot takes the first's place.
pub(super) fn stream<G: Game>(stage: &Rc<Stage<G>>, slot: u8, path: String, body: String, hear: Hear<G::Msg, Piece>) {
    stage.field.stop(slot);
    let Ok(abort) = AbortController::new() else { return };
    stage.field.streams.borrow_mut().push((slot, abort.clone()));
    let stage = stage.clone();
    spawn_local(async move {
        let signal = abort.signal();
        // One that was stopped says nothing more.
        let tell = |piece| {
            if !signal.aborted() {
                stage.send(hear(piece));
            }
        };
        if read(&path, &body, &signal, &tell).await.is_err() {
            tell(Piece::Refused(Answer { status: 0, text: String::new() }));
        }
    });
}

async fn read(path: &str, body: &str, signal: &web_sys::AbortSignal, tell: &impl Fn(Piece)) -> Result<(), JsValue> {
    let request = RequestInit::new();
    request.set_method("POST");
    request.set_signal(Some(signal));
    let headers = Headers::new()?;
    headers.set("content-type", "application/json")?;
    request.set_headers(&headers);
    request.set_body(&body.into());
    let answer: Response = JsFuture::from(window().fetch_with_str_and_init(path, &request)).await?.unchecked_into();
    let Some(stream) = answer.body().filter(|_| answer.ok()) else {
        let text = JsFuture::from(answer.text()?).await?.as_string().unwrap_or_default();
        tell(Piece::Refused(Answer { status: answer.status(), text }));
        return Ok(());
    };
    let reader: ReadableStreamDefaultReader = stream.get_reader().unchecked_into();
    // A letter may be cut between two pieces.
    let mut left: Vec<u8> = Vec::new();
    loop {
        let next = JsFuture::from(reader.read()).await?;
        if js_sys::Reflect::get(&next, &"done".into())?.is_truthy() {
            break;
        }
        let bytes: js_sys::Uint8Array = js_sys::Reflect::get(&next, &"value".into())?.unchecked_into();
        left.extend(bytes.to_vec());
        let whole = match std::str::from_utf8(&left) {
            Ok(_) => left.len(),
            Err(cut) if cut.error_len().is_none() => cut.valid_up_to(),
            Err(_) => left.len(),
        };
        let rest = left.split_off(whole);
        tell(Piece::Text(String::from_utf8_lossy(&left).into_owned()));
        left = rest;
    }
    tell(Piece::End);
    Ok(())
}

/// Sends the sizes of `[data-size]` elements that are new or have changed.
pub(super) fn measure<G: Game>(stage: &Rc<Stage<G>>) {
    let found = all(&stage.root, "[data-size]");
    stage.field.sizes.borrow_mut().retain(|(el, _)| el.is_connected());
    if found.is_empty() {
        return;
    }
    let stage = stage.clone();
    after(0.0, move || {
        let html = document().document_element();
        let still = html.is_some_and(|el| el.get_attribute("data-jelly-motion").as_deref() == Some("still"));
        let across = window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or_default();
        for el in found {
            // The size of the words is that of what asks for it, when a part of the element does.
            let words = el.query_selector("[data-font]").ok().flatten();
            let font = window().get_computed_style(words.as_ref().unwrap_or(&el)).ok().flatten();
            let font = font.and_then(|style| style.get_property_value("font-size").ok()).unwrap_or_default();
            let font = font.trim_end_matches("px");
            let size = format!("{},{},{},{font},{}", el.client_width(), el.client_height(), across, u8::from(still));
            let known = {
                let mut sizes = stage.field.sizes.borrow_mut();
                match sizes.iter_mut().find(|(of, _)| of.is_same_node(Some(&el))) {
                    Some((_, had)) if *had == size => true,
                    Some((_, had)) => {
                        had.clone_from(&size);
                        false
                    }
                    None => {
                        sizes.push((el.clone(), size.clone()));
                        false
                    }
                }
            };
            if !known && let Some(msg) = said(&el, "data-size", &size) {
                stage.send(msg);
            }
        }
    });
}

fn said<M: serde::de::DeserializeOwned>(el: &Element, attribute: &str, value: &str) -> Option<M> {
    let msg = el.get_attribute(attribute)?.replace("\"$value\"", &crate::json::write(value)?);
    crate::json::read(&msg)
}

fn closest(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok()?
}

/// A key that `[data-keys]` around the pressed place asks for. True when it was one.
pub(super) fn key<G: Game>(stage: &Rc<Stage<G>>, event: &KeyboardEvent) -> bool {
    if event.default_prevented() || event.meta_key() || event.alt_key() || event.is_composing() {
        return false;
    }
    let Some(el) = closest(event, "[data-keys]") else { return false };
    let mut key = event.key();
    if key == "Enter" && event.shift_key() {
        return false;
    }
    if event.ctrl_key() {
        key = ["Ctrl+", &key].concat();
    }
    let asked = el.get_attribute("data-keys").unwrap_or_default();
    let types = key.chars().count() == 1 && key != " ";
    if !asked.split(' ').any(|one| one == key || one == "*" && types) {
        return false;
    }
    let Some(msg) = said(&el, "data-onkey", &key) else { return false };
    event.prevent_default();
    stage.send(msg);
    true
}

pub(super) fn listen<G: Game>(stage: &Rc<Stage<G>>) {
    for kind in ["pointermove", "pointerdown", "pointerout", "focusin", "focusout"] {
        let stage = stage.clone();
        on(&stage.root.clone(), kind, move |event| {
            let Some(el) = closest(&event, "[data-pointer]") else { return };
            let what = match kind {
                "pointermove" => "move",
                "pointerdown" => "down",
                "focusin" => "focus",
                "focusout" => "blur",
                _ => "leave",
            };
            // Out of the element, not from one part of it to another.
            if kind == "pointerout" {
                let to = event.unchecked_ref::<PointerEvent>().related_target();
                let to = to.and_then(|to| to.dyn_into::<web_sys::Node>().ok());
                if el.contains(to.as_ref()) {
                    return;
                }
            }
            let value = match event.dyn_ref::<PointerEvent>() {
                Some(finger) => {
                    let at = el.get_bounding_client_rect();
                    let x = f64::from(finger.client_x()) - at.left();
                    let y = f64::from(finger.client_y()) - at.top();
                    format!("{what},{},{},{},{}", x.round(), y.round(), finger.pointer_type(), finger.buttons())
                }
                // Focus by the keyboard says so.
                None => {
                    let seen = el.matches(":focus-visible").unwrap_or(true);
                    format!("{what},0,0,{},0", if seen { "key" } else { "mouse" })
                }
            };
            if let Some(msg) = said(&el, "data-pointer", &value) {
                stage.send(msg);
            }
        });
    }
    for kind in ["click", "keyup", "input"] {
        let stage = stage.clone();
        on(&stage.root.clone(), kind, move |event| {
            let Some(el) = closest(&event, "[data-caret]") else { return };
            let Some(field) = el.dyn_ref::<HtmlTextAreaElement>() else { return };
            let at = field.selection_start().ok().flatten().unwrap_or_default().to_string();
            if let Some(msg) = said(&el, "data-caret", &at) {
                stage.send(msg);
            }
        });
    }
    on(&stage.root, "mousedown", |event| {
        if closest(&event, "[data-keep-focus]").is_some() {
            event.prevent_default();
        }
    });
    let stage = stage.clone();
    on(&window(), "resize", move |_| measure(&stage));
}
