//! A Socket.IO client for the site's hubs, on a WebSocket alone (`lib/shared/realtime/client.ts`): events both ways,
//! the hub's pings, and the same waits before dialling again. The protocol's text is `calc::socketio`.

use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Map, Value};
use wasm_bindgen::JsCast;
use web_sys::{MessageEvent, PageTransitionEvent, WebSocket};

use super::dom::{Listener, on};
use super::visible;
use crate::calc::socketio::{self as protocol, Packet};

/// How long a dial may take.
const DIAL_MS: u32 = 8_000;

pub enum Heard {
    /// Joined, the first time or `again`: the hub has forgotten what the old socket was in.
    Connected {
        again: bool,
    },
    Lost,
    Event(String, Value),
}

type Listening = Box<dyn Fn(&Socket, Heard)>;

pub type Auth = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Map<String, Value>>>>>;

#[derive(Default)]
struct State {
    ws: Option<WebSocket>,
    listeners: Vec<Listener>,
    /// Gives the connection up if the hub stays quiet.
    watchdog: Option<TimeoutHandle>,
    retry: Option<TimeoutHandle>,
    quiet_ms: u32,
    joined: bool,
    was_joined: bool,
    tried: u32,
    refused: u32,
    /// The hub will give the same answer forever: only a new page asks again.
    over: bool,
}

struct Hub {
    address: String,
    protocol: String,
    auth: Auth,
    heard: Listening,
    state: RefCell<State>,
    wake: RefCell<Vec<Listener>>,
}

#[derive(Clone)]
pub struct Socket(Rc<Hub>);

impl Socket {
    /// Connects to the hub at `origin` under `path`, and stays connected. `protocol` is the version the hub expects
    /// (`lib/shared/realtime/protocol.ts`); `auth` is asked anew for every try.
    pub fn open(
        origin: &str,
        path: &str,
        protocol: String,
        auth: Auth,
        heard: impl Fn(&Socket, Heard) + 'static,
    ) -> Self {
        let socket = Self(Rc::new(Hub {
            address: protocol::address(origin, path),
            protocol,
            auth,
            heard: Box::new(heard),
            state: RefCell::default(),
            wake: RefCell::default(),
        }));
        let window: web_sys::EventTarget = window().into();
        let page: web_sys::EventTarget = document().into();
        // Every sign that the network or the reader is back skips the wait.
        let wake = |target: &web_sys::EventTarget, name| {
            let socket = socket.clone();
            on(target, name, move |event| {
                let pageshow = event.type_() == "pageshow";
                if (!pageshow || event.unchecked_into::<PageTransitionEvent>().persisted()) && visible() {
                    socket.wake();
                }
            })
        };
        *socket.0.wake.borrow_mut() = vec![
            wake(&page, "visibilitychange"),
            wake(&window, "online"),
            wake(&window, "focus"),
            wake(&window, "pageshow"),
        ];
        socket.dial();
        socket
    }

    /// Sends an event. False if it could not go: nothing is queued.
    pub fn emit(&self, name: &str, data: &Value) -> bool {
        let state = self.0.state.borrow();
        match &state.ws {
            Some(ws) if state.joined => ws.send_with_str(&protocol::event(name, &data.to_string())).is_ok(),
            _ => false,
        }
    }

    /// Closes the connection as the page goes. A page that comes back dials again.
    pub fn drop_line(&self) {
        self.close();
    }

    fn wake(&self) {
        {
            let mut state = self.0.state.borrow_mut();
            if state.ws.is_some() || state.over {
                return;
            }
            state.tried = 0;
        }
        self.dial();
    }

    fn dial(&self) {
        self.close();
        let Ok(ws) = WebSocket::new(&self.0.address) else { return };
        let target: &web_sys::EventTarget = &ws;
        let heard = {
            let socket = self.clone();
            on(target, "message", move |event| {
                if let Some(frame) = event.unchecked_into::<MessageEvent>().data().as_string() {
                    socket.read(&frame);
                }
            })
        };
        let lost = {
            let socket = self.clone();
            on(target, "close", move |_| socket.lose(None))
        };
        {
            let mut state = self.0.state.borrow_mut();
            state.listeners = vec![heard, lost];
            state.ws = Some(ws);
        }
        self.expect(DIAL_MS);
    }

    /// Gives up on this connection unless it is heard from within `ms`.
    fn expect(&self, ms: u32) {
        let socket = self.clone();
        let quiet = move || socket.lose(None);
        let timer = set_timeout_with_handle(quiet, Duration::from_millis(ms.into())).ok();
        if let Some(old) = std::mem::replace(&mut self.0.state.borrow_mut().watchdog, timer) {
            old.clear();
        }
    }

    /// Lets go of the connection and its timers.
    fn close(&self) {
        let (ws, listeners) = {
            let mut state = self.0.state.borrow_mut();
            for timer in [state.watchdog.take(), state.retry.take()].into_iter().flatten() {
                timer.clear();
            }
            state.joined = false;
            (state.ws.take(), std::mem::take(&mut state.listeners))
        };
        drop(listeners);
        if let Some(ws) = ws {
            let _ = ws.close();
        }
    }

    /// The connection is gone: say so, and dial again after `wait`, or after the usual growing one.
    fn lose(&self, wait: Option<u32>) {
        let joined = self.0.state.borrow().joined;
        self.close();
        let wait = {
            let mut state = self.0.state.borrow_mut();
            wait.unwrap_or_else(|| {
                state.tried += 1;
                protocol::reconnect_ms(state.tried - 1, js_sys::Math::random())
            })
        };
        if !self.0.state.borrow().over {
            let socket = self.clone();
            let again = move || socket.dial();
            let timer = set_timeout_with_handle(again, Duration::from_millis(wait.into())).ok();
            self.0.state.borrow_mut().retry = timer;
        }
        if joined {
            (self.0.heard)(self, Heard::Lost);
        }
    }

    fn send(&self, frame: &str) {
        if let Some(ws) = &self.0.state.borrow().ws {
            let _ = ws.send_with_str(frame);
        }
    }

    fn read(&self, frame: &str) {
        match protocol::read(frame) {
            Packet::Open { ping } => {
                self.0.state.borrow_mut().quiet_ms = ping;
                self.expect(ping);
                let socket = self.clone();
                leptos::task::spawn_local(async move {
                    let mut auth = (socket.0.auth)().await;
                    // None on a build without a hub of its own: the hub takes a client that names none.
                    if !socket.0.protocol.is_empty() {
                        auth.insert("protocol".into(), socket.0.protocol.clone().into());
                    }
                    socket.send(&protocol::connect(&Value::Object(auth).to_string()));
                });
            }
            Packet::Ping => {
                let quiet = self.0.state.borrow().quiet_ms;
                self.expect(quiet);
                self.send(protocol::PONG);
            }
            Packet::Connected => {
                let again = {
                    let mut state = self.0.state.borrow_mut();
                    (state.tried, state.refused, state.joined) = (0, 0, true);
                    std::mem::replace(&mut state.was_joined, true)
                };
                (self.0.heard)(self, Heard::Connected { again });
            }
            Packet::Refused(reason) => {
                let reason: Value = serde_json::from_str(reason).unwrap_or_default();
                if protocol::auth_refusal(reason["message"].as_str().unwrap_or_default()) {
                    self.stop();
                } else {
                    let times = self.0.state.borrow().refused;
                    self.0.state.borrow_mut().refused += 1;
                    self.lose(Some(protocol::refused_ms(times, js_sys::Math::random())));
                }
            }
            // Sent away (a newer tab, a ban): not dialled again unless the reader comes back.
            Packet::Disconnect => {
                let joined = self.0.state.borrow().joined;
                self.close();
                if joined {
                    (self.0.heard)(self, Heard::Lost);
                }
            }
            Packet::Close => self.lose(None),
            Packet::Event(json) => {
                let Ok(Value::Array(mut parts)) = serde_json::from_str::<Value>(json) else { return };
                let data = if parts.len() > 1 { parts.swap_remove(1) } else { Value::Null };
                let Some(Value::String(name)) = parts.into_iter().next() else { return };
                // This tab is older than the hub: the same answer forever.
                if name == "protocol:outdated" {
                    self.stop();
                } else {
                    (self.0.heard)(self, Heard::Event(name, data));
                }
            }
            Packet::Other => {}
        }
    }

    fn stop(&self) {
        let joined = self.0.state.borrow().joined;
        self.0.state.borrow_mut().over = true;
        self.close();
        self.0.wake.borrow_mut().clear();
        if joined {
            (self.0.heard)(self, Heard::Lost);
        }
    }
}
