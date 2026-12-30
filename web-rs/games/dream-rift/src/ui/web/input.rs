//! The keys held (by `KeyboardEvent.key`, as the bindings name them), and the fingers on the screen's own stick and
//! buttons, several at once.

use std::cell::RefCell;
use std::rc::Rc;

use kit::browser::wasm_bindgen::JsCast;
use kit::browser::wasm_bindgen::prelude::Closure;
use web_sys::{Element, Event, KeyboardEvent, PointerEvent};

use crate::engine::keys::{Virtual, lower, normalize};

const RADIUS: f64 = 56.0;

#[derive(Default)]
struct State {
    keys: Vec<String>,
    /// Pressed since the last frame that read them: a tap shorter than a frame still counts.
    tapped: Vec<String>,
    capturing: bool,
    /// Fingers on the controls, by their pointer.
    fingers: Vec<(i32, String)>,
    center: (f64, f64),
    knob: (f64, f64),
    pad: Vec<String>,
}

pub struct Input(Rc<RefCell<State>>);

fn listen(state: &Rc<RefCell<State>>, kind: &str, heard: impl Fn(&mut State, Event) + 'static) {
    let state = state.clone();
    let heard = Closure::<dyn FnMut(Event)>::new(move |event| heard(&mut state.borrow_mut(), event));
    let _ = kit::browser::window().add_event_listener_with_callback(kind, heard.into_js_value().unchecked_ref());
}

fn control(event: &Event) -> Option<(Element, String)> {
    let from: Element = event.target()?.dyn_into().ok()?;
    let on = from.closest("[data-touch]").ok()??;
    let name = on.get_attribute("data-touch")?;
    Some((on, name))
}

fn drag(state: &mut State, at: &PointerEvent) {
    let mut dx = f64::from(at.client_x()) - state.center.0;
    let mut dy = f64::from(at.client_y()) - state.center.1;
    let far = crate::engine::math::hypot(dx, dy);
    if far > RADIUS {
        dx = dx / far * RADIUS;
        dy = dy / far * RADIUS;
    }
    state.knob = (dx, dy);
}

fn lift(state: &mut State, pointer: i32) {
    if state.fingers.iter().any(|f| f.0 == pointer && f.1 == "stick") {
        state.knob = (0.0, 0.0);
    }
    state.fingers.retain(|f| f.0 != pointer);
}

impl Input {
    /// `gesture` is told of every press: sound may only begin from one.
    pub fn new(gesture: impl Fn() + Clone + 'static) -> Self {
        let state = Rc::new(RefCell::new(State::default()));
        let wake = gesture.clone();
        listen(&state, "keydown", move |state, event| {
            wake();
            let key: &KeyboardEvent = event.unchecked_ref();
            if state.capturing || key.ctrl_key() || key.meta_key() {
                return;
            }
            let repeat = key.repeat();
            let key = normalize(&key.key());
            if !state.keys.contains(&key) {
                if !repeat {
                    state.tapped.push(key.clone());
                }
                state.keys.push(key);
            }
        });
        listen(&state, "keyup", |state, event| {
            let key = normalize(&event.unchecked_ref::<KeyboardEvent>().key());
            // A letter let go with Shift now up, or down, is the same letter.
            state.keys.retain(|held| lower(held) != lower(&key));
        });
        listen(&state, "blur", |state, _| {
            state.keys.clear();
            state.fingers.clear();
            state.knob = (0.0, 0.0);
        });
        listen(&state, "pointerdown", move |state, event| {
            gesture();
            let Some((on, name)) = control(&event) else { return };
            event.prevent_default();
            let at: &PointerEvent = event.unchecked_ref();
            if name == "stick" {
                if state.fingers.iter().any(|f| f.1 == "stick") {
                    return;
                }
                let rect = on.get_bounding_client_rect();
                state.center = (rect.left() + rect.width() / 2.0, rect.top() + rect.height() / 2.0);
                let _ = on.set_pointer_capture(at.pointer_id());
                drag(state, at);
            }
            state.fingers.push((at.pointer_id(), name));
        });
        listen(&state, "pointermove", |state, event| {
            let at: &PointerEvent = event.unchecked_ref();
            if state.fingers.iter().any(|f| f.0 == at.pointer_id() && f.1 == "stick") {
                drag(state, at);
            }
        });
        for kind in ["pointerup", "pointercancel"] {
            listen(&state, kind, |state, event| lift(state, event.unchecked_ref::<PointerEvent>().pointer_id()));
        }
        listen(&state, "pointerout", |state, event| {
            if control(&event).is_some_and(|(_, name)| name != "stick") {
                lift(state, event.unchecked_ref::<PointerEvent>().pointer_id());
            }
        });
        Self(state)
    }

    pub fn capture(&self, on: bool) {
        let mut state = self.0.borrow_mut();
        state.capturing = on;
        state.keys.clear();
        state.tapped.clear();
    }

    pub fn release(&self) {
        let mut state = self.0.borrow_mut();
        state.fingers.clear();
        state.knob = (0.0, 0.0);
        state.tapped.clear();
    }

    /// Asked only when a frame is about to be stepped.
    pub fn held(&self) -> Vec<String> {
        let mut state = self.0.borrow_mut();
        let mut held = std::mem::take(&mut state.tapped);
        held.extend(state.keys.iter().cloned());
        held
    }

    pub fn knob(&self) -> (f64, f64) {
        self.0.borrow().knob
    }

    pub fn touch(&self) -> Virtual {
        let state = self.0.borrow();
        let on = |name: &str| state.fingers.iter().any(|f| f.1 == name);
        Virtual {
            mx: state.knob.0 / RADIUS,
            my: state.knob.1 / RADIUS,
            shot: on("shot"),
            bomb: on("bomb"),
            focus: on("focus"),
            pause: false,
        }
    }

    pub fn pad(&self, held: &[String]) {
        self.0.borrow_mut().pad = held.to_vec();
    }

    pub fn pad_held(&self) -> Vec<String> {
        self.0.borrow().pad.clone()
    }
}
