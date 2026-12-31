//! The phone keyboard for Balatro's text fields (`engine/text-input.ts`). iOS raises its keyboard only for a `focus()`
//! inside the reader's own tap, so the tap is checked against where Lua says the open field is (`/rmh/text`), and what
//! is typed becomes the key events SDL listens for on the document.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::Object;
use wasm_bindgen::{JsCast, JsValue};

use super::fs::Fs;
use super::js::{self, call, get, object};
use crate::engine::text_input::{
    Fire, KeyQueue, TEXT_FILE, TextState, hits_field, key_for_char, key_for_named, parse_text_state,
};

fn fire(event: &Fire) {
    let kind = if event.down { "keydown" } else { "keyup" };
    let code = JsValue::from(event.spec.key_code);
    let init = object(&[
        ("key", event.spec.key.as_str().into()),
        ("code", event.spec.code.as_str().into()),
        ("keyCode", code.clone()),
        ("which", code.clone()),
        ("shiftKey", event.shift.into()),
        ("bubbles", true.into()),
        ("cancelable", true.into()),
    ]);
    let Ok(sent) = js::make("KeyboardEvent", &[&kind.into(), &init]) else { return };
    // Safari and Firefox ignore keyCode and which in the init dictionary.
    if get(&sent, "keyCode").as_f64() != Some(f64::from(event.spec.key_code)) {
        for name in ["keyCode", "which"] {
            let value = code.clone();
            let getter = wasm_bindgen::closure::Closure::<dyn FnMut() -> JsValue>::new(move || value.clone());
            let descriptor = object(&[("get", getter.into_js_value())]);
            Object::define_property(sent.unchecked_ref::<Object>(), &name.into(), descriptor.unchecked_ref());
        }
    }
    let _ = call(&js::path(&["document"]), "dispatchEvent", &[&sent]);
}

struct Keys {
    queue: RefCell<KeyQueue>,
    running: Cell<bool>,
}

impl Keys {
    fn pump(self: Rc<Self>) {
        let events = self.queue.borrow_mut().pump();
        events.iter().for_each(fire);
        if self.queue.borrow().busy() {
            self.next();
        } else {
            self.running.set(false);
        }
    }

    fn next(self: Rc<Self>) {
        self.running.set(true);
        js::animation_frame(&wasm_bindgen::closure::Closure::once_into_js(move || self.pump()));
    }

    fn press(self: &Rc<Self>, spec: crate::engine::text_input::KeySpec) {
        self.queue.borrow_mut().push(spec);
        if !self.running.get() {
            self.clone().next();
        }
    }
}

fn state(fs: &Fs) -> TextState {
    parse_text_state(&fs.read_text(TEXT_FILE).unwrap_or_default())
}

fn active(input: &JsValue) -> bool {
    js::path(&["document", "activeElement"]) == *input
}

/// Wires the tap-to-keyboard path to the frame's hidden input, for as long as the page lasts.
pub fn attach(frame: &JsValue, canvas: &JsValue, input: &JsValue, fs: Fs) {
    let keys = Rc::new(Keys { queue: RefCell::default(), running: Cell::new(false) });
    let release = Rc::new(RefCell::new(JsValue::UNDEFINED));
    let stop_watching = {
        let release = release.clone();
        move || js::clear(&release.replace(JsValue::UNDEFINED))
    };

    let tapped = {
        let (canvas, input, fs) = (canvas.clone(), input.clone(), fs.clone());
        let (release, stop) = (release.clone(), stop_watching.clone());
        move |event: JsValue| {
            let touch = get(&get(&event, "changedTouches"), "0");
            if !touch.is_object() {
                return;
            }
            let bounds = call(&canvas, "getBoundingClientRect", &[]).unwrap_or_default();
            let side = |of: &JsValue, name: &str| get(of, name).as_f64().unwrap_or(0.0);
            let (width, height) = (side(&bounds, "width"), side(&bounds, "height"));
            if width == 0.0 || height == 0.0 {
                return;
            }
            let x = (side(&touch, "clientX") - side(&bounds, "left")) / width;
            let y = (side(&touch, "clientY") - side(&bounds, "top")) / height;
            if !hits_field(state(&fs).field, x, y, 12.0 / width, 12.0 / height) {
                return;
            }
            // Inside the tap's own handler: the only place iOS raises the keyboard from.
            let _ = call(&input, "focus", &[&object(&[("preventScroll", true.into())])]);
            stop();
            // The game lets go of the field itself (Enter, Escape, a tap elsewhere): put the keyboard away.
            let (input, fs, stop) = (input.clone(), fs.clone(), stop.clone());
            let timer = js::every(150.0, move || {
                let hooked = state(&fs).hooked;
                if !active(&input) {
                    stop();
                } else if !hooked {
                    let _ = call(&input, "blur", &[]);
                    stop();
                }
            });
            release.replace(timer);
        }
    };
    // They last as long as the page: nothing undoes them.
    let _ = js::listen(canvas, "touchend", tapped);

    // Autocorrect, input methods and dead keys make `keydown` unreliable on phones: text comes from `input`, the named
    // keys from keydown.
    let named = {
        let (keys, input) = (keys.clone(), input.clone());
        move |event: JsValue| {
            let _ = call(&event, "stopPropagation", &[]);
            let Some(spec) = get(&event, "key").as_string().and_then(|key| key_for_named(&key)) else { return };
            let _ = call(&event, "preventDefault", &[]);
            let enter = spec.key == "Enter";
            keys.press(spec);
            if enter {
                let _ = call(&input, "blur", &[]);
            }
        }
    };
    let _ = js::listen(input, "keydown", named);
    for kind in ["keyup", "keypress"] {
        let _ = js::listen(input, kind, |event| drop(call(&event, "stopPropagation", &[])));
    }
    let of = input.clone();
    let _ = js::listen(input, "input", move |_| {
        let text = get(&of, "value").as_string().unwrap_or_default();
        js::set(&of, "value", &"".into());
        text.chars().filter_map(key_for_char).for_each(|spec| keys.press(spec));
    });
    let _ = js::listen(input, "blur", move |_| stop_watching());

    // The keyboard covers the lower part of the page: while it is up the frame is only as tall as what is left.
    let viewport = js::path(&["visualViewport"]);
    let fit = {
        let (frame, input, viewport) = (frame.clone(), input.clone(), viewport.clone());
        move || {
            if !viewport.is_object() {
                return;
            }
            let height = get(&viewport, "height").as_f64().unwrap_or(0.0);
            let window = get(&js::window(), "innerHeight").as_f64().unwrap_or(0.0);
            let style = get(&frame, "style");
            if active(&input) && height < window - 80.0 {
                let pixels = [kit::js::short((height + 0.5).floor()).as_str(), "px"].concat();
                let _ = call(&style, "setProperty", &[&"--balatro-vvh".into(), &pixels.into()]);
                let _ = call(&frame, "setAttribute", &[&"data-keyboard".into(), &"".into()]);
                let _ = call(&js::window(), "scrollTo", &[&0.into(), &0.into()]);
            } else {
                let _ = call(&style, "removeProperty", &[&"--balatro-vvh".into()]);
                let _ = call(&frame, "removeAttribute", &[&"data-keyboard".into()]);
            }
        }
    };
    for (target, kind) in [(&viewport, "resize"), (&viewport, "scroll"), (input, "blur"), (input, "focus")] {
        if target.is_object() {
            let fit = fit.clone();
            let _ = js::listen(target, kind, move |_| fit());
        }
    }
}
