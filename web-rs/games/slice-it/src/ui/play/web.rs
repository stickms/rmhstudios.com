//! What the kit does not hear for the game: the mouse's other buttons, the first key and finger, the menu of a right
//! click, and a reload in the middle of a run. What is heard waits for the next frame.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use kit::browser::wasm_bindgen::prelude::Closure;
use kit::browser::wasm_bindgen::{JsCast, JsValue};
use kit::browser::web_sys::{AddEventListenerOptions, Element, Event, EventTarget, MouseEvent};
use kit::browser::{document, now, window};

pub enum Heard {
    Mouse { button: i16, down: bool, at: f64 },
    Touch,
    Key,
}

pub struct Web {
    heard: Rc<RefCell<Vec<Heard>>>,
    /// A run is being played: the right button has no menu.
    pub run: Rc<Cell<bool>>,
    /// Past its countdown: leaving the page asks first.
    pub guard: Rc<Cell<bool>>,
}

fn on(target: &EventTarget, kind: &str, heard: impl FnMut(Event) + 'static) {
    let heard = Closure::<dyn FnMut(Event)>::new(heard).into_js_value();
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    let _ =
        target.add_event_listener_with_callback_and_add_event_listener_options(kind, heard.unchecked_ref(), &options);
}

fn matches(query: &str) -> bool {
    window().match_media(query).ok().flatten().is_some_and(|found| found.matches())
}

impl Web {
    pub fn new() -> Self {
        let web = Self { heard: Rc::default(), run: Rc::default(), guard: Rc::default() };
        if matches("(hover: none) and (pointer: coarse)") {
            web.heard.borrow_mut().push(Heard::Touch);
        }
        let target: EventTarget = window().into();
        let touched = Rc::new(Cell::new(-1000.0));
        for (kind, down) in [("mousedown", true), ("mouseup", false)] {
            let (heard, run, touched) = (web.heard.clone(), web.run.clone(), touched.clone());
            on(&target, kind, move |event| {
                // A finger's emulated mouse is not a second press.
                if !run.get() || now() - touched.get() < 500.0 {
                    return;
                }
                let mouse: &MouseEvent = event.unchecked_ref();
                let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                let control = "button,[role=button],input,[data-mobile-btn],[data-settings-panel]";
                if down && from.is_some_and(|el| el.closest(control).ok().flatten().is_some()) {
                    return;
                }
                heard.borrow_mut().push(Heard::Mouse { button: mouse.button(), down, at: event.time_stamp() });
            });
        }
        let heard = web.heard.clone();
        on(&target, "touchstart", move |_| {
            touched.set(now());
            heard.borrow_mut().push(Heard::Touch);
        });
        let heard = web.heard.clone();
        let told = Cell::new(false);
        on(&target, "keydown", move |_| {
            if !told.replace(true) {
                heard.borrow_mut().push(Heard::Key);
            }
        });
        let run = web.run.clone();
        on(&target, "contextmenu", move |event| {
            if run.get() {
                event.prevent_default();
            }
        });
        let guard = web.guard.clone();
        on(&target, "beforeunload", move |event| {
            if guard.get() {
                event.prevent_default();
                let _ = js_sys::Reflect::set(&event, &"returnValue".into(), &"".into());
            }
        });
        web
    }

    pub fn take(&self) -> Vec<Heard> {
        std::mem::take(&mut *self.heard.borrow_mut())
    }
}

/// Whether blurred shadows and bursts are affordable and wanted: not on a small device, and not where the reader
/// asked for stillness.
pub fn glow() -> bool {
    let navigator: JsValue = window().navigator().into();
    let number = |key: &str| js_sys::Reflect::get(&navigator, &key.into()).ok().and_then(|v| v.as_f64());
    let low =
        number("deviceMemory").is_some_and(|gb| gb < 4.0) || number("hardwareConcurrency").is_some_and(|n| n <= 2.0);
    !low && !still()
}

pub fn still() -> bool {
    let set = document().document_element().and_then(|html| html.get_attribute("data-jelly-motion"));
    set.as_deref() == Some("still") || matches("(prefers-reduced-motion: reduce)")
}

fn call(of: &JsValue, name: &str) -> Option<js_sys::Function> {
    js_sys::Reflect::get(of, &name.into()).ok()?.dyn_into().ok()
}

/// The pad that pressed answers (`rumble`, `lib/shared/platform`).
pub fn rumble(pad: usize, ms: f64, strength: f64) {
    let navigator: JsValue = window().navigator().into();
    let Some(pads) = call(&navigator, "getGamepads").and_then(|get| get.call0(&navigator).ok()) else { return };
    // Those that are there, in order: the kit's list has no holes.
    let pad = js_sys::Array::from(&pads).iter().filter(|pad| !pad.is_null() && !pad.is_undefined()).nth(pad);
    let Some(actuator) = pad.and_then(|pad| js_sys::Reflect::get(&pad, &"vibrationActuator".into()).ok()) else {
        return;
    };
    let Some(play) = call(&actuator, "playEffect") else { return };
    let params = js_sys::Object::new();
    for (key, value) in [("duration", ms), ("strongMagnitude", 0.2 * strength), ("weakMagnitude", 0.2 * strength)] {
        let _ = js_sys::Reflect::set(&params, &key.into(), &value.into());
    }
    let _ = play.call2(&actuator, &"dual-rumble".into(), &params);
}
