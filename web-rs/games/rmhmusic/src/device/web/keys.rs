//! The computer keyboard as a piano (`input/keyboard.ts`). A release is looked up from the keys that are down, so a
//! note never stays sounding when the octave moved in between; losing focus lets go of everything.

use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlElement, KeyboardEvent};

use super::super::Source;
use super::Dev;
use super::dom::{self, Listener};
use crate::engine::input::event_time::event_time;
use crate::engine::input::events::NoteEvent;
use crate::engine::input::keyboard_map::{KEY_VELOCITY, key_to_midi};

#[derive(Default)]
pub struct Keys {
    /// `code` and the note that key turned on.
    pressed: Vec<(String, i32)>,
    _listeners: Vec<Listener>,
}

/// Typing here plays nothing.
fn typing(target: Option<web_sys::EventTarget>) -> bool {
    let Some(el) = target.and_then(|t| t.dyn_into::<Element>().ok()) else { return false };
    matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
        || el.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::is_content_editable)
}

fn off(midi: i32, time: f64) -> NoteEvent {
    NoteEvent { on: false, midi, velocity: 0.0, time, source: Source::Keys, cents: None }
}

impl Dev {
    pub fn open_keys(self: &Rc<Self>) {
        let window: web_sys::EventTarget = dom::window().into();
        let me = self.me.clone();
        let down = Listener::new(&window, "keydown", move |e| {
            let e: KeyboardEvent = e.unchecked_into();
            let Some(dev) = me.upgrade() else { return };
            if e.repeat() || e.ctrl_key() || e.meta_key() || e.alt_key() || typing(e.target()) {
                return;
            }
            let code = e.code();
            let Some(midi) = key_to_midi(&code, dev.octave.get()) else { return };
            {
                let mut keys = dev.keys.borrow_mut();
                let Some(keys) = keys.as_mut() else { return };
                if keys.pressed.iter().any(|(c, _)| *c == code) {
                    return;
                }
                keys.pressed.push((code, midi));
            }
            let time = event_time(e.time_stamp(), dom::now());
            dev.note(NoteEvent { on: true, midi, velocity: KEY_VELOCITY, time, source: Source::Keys, cents: None });
        });
        // Not gated by modifiers or target: a key that went down must always come up.
        let me = self.me.clone();
        let up = Listener::new(&window, "keyup", move |e| {
            let e: KeyboardEvent = e.unchecked_into();
            let Some(dev) = me.upgrade() else { return };
            let code = e.code();
            let midi = dev.keys.borrow_mut().as_mut().and_then(|keys| {
                let at = keys.pressed.iter().position(|(c, _)| *c == code)?;
                Some(keys.pressed.remove(at).1)
            });
            if let Some(midi) = midi {
                dev.note(off(midi, event_time(e.time_stamp(), dom::now())));
            }
        });
        let me = self.me.clone();
        let blur = Listener::new(&window, "blur", move |_| {
            if let Some(dev) = me.upgrade() {
                dev.release_keys();
            }
        });
        *self.keys.borrow_mut() = Some(Keys { pressed: Vec::new(), _listeners: vec![down, up, blur] });
    }

    fn release_keys(&self) {
        let held = self.keys.borrow_mut().as_mut().map(|k| std::mem::take(&mut k.pressed)).unwrap_or_default();
        for (_, midi) in held {
            self.note(off(midi, dom::now()));
        }
    }

    pub fn close_keys(&self) {
        self.release_keys();
        let keys = self.keys.borrow_mut().take();
        drop(keys);
    }
}
