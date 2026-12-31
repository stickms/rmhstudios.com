//! A plain WebSocket. What comes is handed over once a painted frame, all of it, in order: a stream of many small
//! messages is then one draw of the page. A hidden tab paints nothing, so a timer hands it over too.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Event, MessageEvent, WebSocket};

use super::dom::{after, window};
use crate::cx::{Sock, Wire};

const FALLBACK_MS: f64 = 100.0;

struct Held {
    hear: Box<dyn Fn(Sock)>,
    queue: RefCell<Vec<String>>,
    waiting: Cell<bool>,
    /// Given up by the game: nothing more is said.
    shut: Cell<bool>,
}

impl Held {
    fn flush(&self) {
        self.waiting.set(false);
        let frames = self.queue.take();
        if !frames.is_empty() && !self.shut.get() {
            (self.hear)(Sock::Frames(frames));
        }
    }
}

struct Plain {
    socket: Option<WebSocket>,
    held: Rc<Held>,
}

impl Wire for Plain {
    fn write(&self, text: &str) {
        if let Some(socket) = self.socket.as_ref().filter(|s| s.ready_state() == WebSocket::OPEN) {
            let _ = socket.send_with_str(text);
        }
    }
}

impl Drop for Plain {
    fn drop(&mut self) {
        self.held.shut.set(true);
        if let Some(socket) = &self.socket {
            let _ = socket.close();
        }
    }
}

pub(crate) fn dial(url: &str, hear: Box<dyn Fn(Sock)>) -> Box<dyn Wire> {
    let held = Rc::new(Held { hear, queue: RefCell::default(), waiting: Cell::new(false), shut: Cell::new(false) });
    let full = if url.starts_with('/') {
        let at = window().location();
        let scheme = if at.protocol().is_ok_and(|p| p == "https:") { "wss://" } else { "ws://" };
        [scheme, &at.host().unwrap_or_default(), url].concat()
    } else {
        url.to_owned()
    };
    let socket = WebSocket::new(&full).ok();
    match &socket {
        Some(socket) => {
            let at = held.clone();
            let opened = Closure::<dyn FnMut(Event)>::new(move |_| {
                if !at.shut.get() {
                    (at.hear)(Sock::Open);
                }
            });
            socket.set_onopen(Some(opened.into_js_value().unchecked_ref()));
            let at = held.clone();
            let message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
                let Some(text) = event.data().as_string() else { return };
                at.queue.borrow_mut().push(text);
                if !at.waiting.replace(true) {
                    let (frame, timer) = (at.clone(), at.clone());
                    let painted = Closure::once_into_js(move || frame.flush());
                    let _ = window().request_animation_frame(painted.unchecked_ref());
                    after(FALLBACK_MS, move || timer.flush());
                }
            });
            socket.set_onmessage(Some(message.into_js_value().unchecked_ref()));
            let at = held.clone();
            let closed = Closure::<dyn FnMut(Event)>::new(move |_| {
                at.flush();
                if !at.shut.get() {
                    (at.hear)(Sock::Closed);
                }
            });
            socket.set_onclose(Some(closed.into_js_value().unchecked_ref()));
        }
        // An address that cannot be dialled is closed, once the caller has its socket.
        None => {
            let at = held.clone();
            after(0.0, move || (at.hear)(Sock::Closed));
        }
    }
    Box::new(Plain { socket, held })
}
