//! What the picker needs of the browser: where the pointer is in the square, the eyedropper, which faces there are, and
//! for the inspector the field that is looked at.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use js_sys::{Function, Reflect};
use kit::Live;
use kit::browser::{document, on, window};
use tf2_ui::page::Say;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, Element, Event, HtmlCanvasElement, HtmlElement, KeyboardEvent, PointerEvent};

pub fn command(name: &str, data: &str, say: &Say) {
    match name {
        "picker" => listen(say),
        "picker:eye" => drop(eye(say)),
        "picker:back" => {
            if let Some(id) = kit::json::read::<String>(data) {
                back(id);
            }
        }
        _ => {}
    }
}

fn closest(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok()?
}

/// Where the pointer is, as parts of the square.
fn place(of: &Element, pointer: &PointerEvent) -> String {
    let square = of.get_bounding_client_rect();
    let x = (f64::from(pointer.client_x()) - square.left()) / square.width().max(1.0);
    let y = (f64::from(pointer.client_y()) - square.top()) / square.height().max(1.0);
    kit::json::write(&(x, y)).unwrap_or_default()
}

fn listen(say: &Say) {
    let Some(root) = document().get_element_by_id("play") else { return };
    // The square that is held, and by which finger.
    let held: Rc<RefCell<Option<(Element, i32)>>> = Rc::default();

    let (hold, tell) = (held.clone(), say.clone());
    on(&root, "pointerdown", move |event| {
        let pointer: &PointerEvent = event.unchecked_ref();
        let Some(square) = closest(&event, "[data-square]").filter(|_| pointer.button() == 0) else { return };
        let _ = square.set_pointer_capture(pointer.pointer_id());
        tell(Live::Event("picker:down".into(), place(&square, pointer)));
        hold.replace(Some((square, pointer.pointer_id())));
    });
    let (hold, tell) = (held.clone(), say.clone());
    on(&window(), "pointermove", move |event| {
        let pointer: &PointerEvent = event.unchecked_ref();
        if let Some((square, _)) = hold.borrow().as_ref().filter(|(_, id)| *id == pointer.pointer_id()) {
            tell(Live::Event("picker:at".into(), place(square, pointer)));
        }
    });
    for kind in ["pointerup", "pointercancel"] {
        let (hold, tell) = (held.clone(), say.clone());
        on(&window(), kind, move |event| {
            let id = event.unchecked_ref::<PointerEvent>().pointer_id();
            if hold.borrow().as_ref().is_some_and(|(_, held)| *held == id) {
                hold.take();
                tell(Live::Event("picker:up".into(), String::new()));
            }
        });
    }
    let tell = say.clone();
    on(&root, "keydown", move |event| {
        let key: &KeyboardEvent = event.unchecked_ref();
        if key.ctrl_key() || key.meta_key() || key.alt_key() || !key.key().starts_with("Arrow") {
            return;
        }
        if closest(&event, "[data-square]").is_some() {
            // The preview would move the panel, and the page scroll.
            event.prevent_default();
            let said = kit::json::write(&(key.key(), key.shift_key())).unwrap_or_default();
            tell(Live::Event("picker:key".into(), said));
        }
    });

    // `data-looks` on a field says what is said while the keyboard or the pointer is on it, `data-unlooks` what after.
    for (kind, comes) in [("focusin", true), ("pointerover", true), ("focusout", false), ("pointerout", false)] {
        let tell = say.clone();
        on(&root, kind, move |event| {
            let Some(field) = closest(&event, "[data-looks]") else { return };
            // The field with the keyboard goes before one the pointer has left.
            let writes =
                document().active_element().filter(|el| kind == "pointerout" && el.has_attribute("data-looks"));
            let message = match writes {
                Some(field) => field.get_attribute("data-looks"),
                None => field.get_attribute(if comes { "data-looks" } else { "data-unlooks" }),
            };
            if let Some(message) = message {
                tell(Live::Event("msg".into(), message));
            }
        });
    }
}

/// The keyboard goes back to the button of a picker it was in, and stays where it is when it was elsewhere.
fn back(id: String) {
    let inside = document().active_element().and_then(|el| el.closest("[data-float]").ok()?);
    if inside.is_none() {
        return;
    }
    let then = Closure::once_into_js(move || {
        let nowhere = document().active_element().is_none_or(|el| el.tag_name() == "BODY");
        if let Some(button) = document().get_element_by_id(&id).filter(|_| nowhere) {
            let _ = button.unchecked_into::<HtmlElement>().focus();
        }
    });
    let _ = window().set_timeout_with_callback(then.unchecked_ref());
}

pub fn has_eyedropper() -> bool {
    Reflect::has(&window(), &"EyeDropper".into()).unwrap_or(false)
}

/// Asks for a colour of the screen. A reader who thinks better of it says nothing.
fn eye(say: &Say) -> Result<(), JsValue> {
    let make: Function = Reflect::get(&window(), &"EyeDropper".into())?.dyn_into()?;
    let dropper = Reflect::construct(&make, &js_sys::Array::new())?;
    let open: Function = Reflect::get(&dropper, &"open".into())?.dyn_into()?;
    let found: js_sys::Promise = open.call0(&dropper)?.dyn_into()?;
    let say = say.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let found = wasm_bindgen_futures::JsFuture::from(found).await;
        let color = found.and_then(|found| Reflect::get(&found, &"sRGBHex".into()));
        if let Some(color) = color.ok().and_then(|color| color.as_string()) {
            say(Live::Event("picker:eye".into(), kit::json::write(&color).unwrap_or_default()));
        }
    });
    Ok(())
}

thread_local! {
    static PEN: Cell<Option<CanvasRenderingContext2d>> = const { Cell::new(None) };
    static FACES: RefCell<BTreeMap<String, bool>> = const { RefCell::new(BTreeMap::new()) };
}

/// Whether the device has a face: words in it are not as wide as in what stands in for it.
pub fn installed(face: &str) -> bool {
    if let Some(had) = FACES.with_borrow(|faces| faces.get(face).copied()) {
        return had;
    }
    let pen = PEN.take().or_else(|| {
        let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
        canvas.get_context("2d").ok()??.dyn_into().ok()
    });
    let Some(pen) = pen else { return true };
    let width = |stack: &str| {
        pen.set_font(&["72px ", stack].concat());
        pen.measure_text("mmmmmmmmmmlli wWÆ0123").map_or(0.0, |words| words.width())
    };
    let own = ["\"", &face.replace('"', ""), "\", "].concat();
    let there = ["monospace", "serif"].into_iter().any(|other| width(&[own.as_str(), other].concat()) != width(other));
    PEN.set(Some(pen));
    FACES.with_borrow_mut(|faces| faces.insert(face.to_owned(), there));
    there
}
