//! A Socket.IO client for the site's hubs, on a WebSocket alone (`lib/shared/realtime/client.ts`): events both ways,
//! the hub's pings, and the same waits before dialling again. What they say is `protocol`.

use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{BinaryType, Event, EventTarget, MessageEvent, PageTransitionEvent, VisibilityState, WebSocket, Window};

use crate::protocol::{self, Packet};

/// Heard for as long as it is held.
struct Listener {
    target: EventTarget,
    name: &'static str,
    heard: Closure<dyn FnMut(Event)>,
}

fn on(target: &EventTarget, name: &'static str, heard: impl FnMut(Event) + 'static) -> Listener {
    let heard = Closure::new(heard);
    let _ = target.add_event_listener_with_callback(name, Closure::as_ref(&heard).unchecked_ref());
    Listener { target: target.clone(), name, heard }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback(self.name, self.heard.as_ref().unchecked_ref());
    }
}

#[allow(clippy::expect_used)]
fn window() -> Window {
    web_sys::window().expect("a page has a window")
}

fn visible() -> bool {
    window().document().is_some_and(|page| page.visibility_state() == VisibilityState::Visible)
}

/// A wait that ends when it is dropped.
struct Timer {
    id: i32,
    _then: Closure<dyn FnMut()>,
}

fn after(ms: u32, then: impl FnOnce() + 'static) -> Option<Timer> {
    let then = Closure::once(then);
    let id = window().set_timeout_with_callback_and_timeout_and_arguments_0(then.as_ref().unchecked_ref(), ms as i32);
    Some(Timer { id: id.ok()?, _then: then })
}

impl Drop for Timer {
    fn drop(&mut self) {
        window().clear_timeout_with_handle(self.id);
    }
}

/// How long a dial may take.
const DIAL_MS: u32 = 8_000;

pub enum Heard<'a> {
    /// Joined, the first time or `again`: the hub has forgotten what the old socket was in.
    Connected {
        again: bool,
    },
    Lost,
    /// Its name, and what came with it as JSON.
    Event(&'a str, &'a str),
}

type Listening = Box<dyn Fn(&Socket, Heard)>;

type Bytes = Rc<dyn Fn(&str, Vec<u8>)>;

/// Who asks to join, as a JSON object.
pub type Auth = Box<dyn Fn() -> Pin<Box<dyn Future<Output = String>>>>;

#[derive(Default)]
struct State {
    ws: Option<WebSocket>,
    /// How many answers were asked for, and those that have not come: number and event.
    questions: u32,
    asked: Vec<(u32, String)>,
    listeners: Vec<Listener>,
    /// Gives the connection up if the hub stays quiet.
    watchdog: Option<Timer>,
    retry: Option<Timer>,
    quiet_ms: u32,
    joined: bool,
    was_joined: bool,
    /// What the hub calls this connection.
    id: String,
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
    /// Hears events whose one value is bytes, for a page that asked.
    bytes: RefCell<Option<Bytes>>,
    /// The binary event whose bytes are the next frame.
    awaited: RefCell<Option<String>>,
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
            bytes: RefCell::default(),
            awaited: RefCell::default(),
            state: RefCell::default(),
            wake: RefCell::default(),
        }));
        let window: EventTarget = window().into();
        // Every sign that the network or the reader is back skips the wait.
        let wake = |target: &EventTarget, name| {
            let socket = socket.clone();
            on(target, name, move |event| {
                let pageshow = event.type_() == "pageshow";
                if (!pageshow || event.unchecked_into::<PageTransitionEvent>().persisted()) && visible() {
                    socket.wake();
                }
            })
        };
        *socket.0.wake.borrow_mut() = vec![
            wake(&window, "online"),
            wake(&window, "focus"),
            wake(&window, "pageshow"),
            wake(&window, "visibilitychange"),
        ];
        socket.dial();
        socket
    }

    /// Sends an event with its data, which is JSON. False if it could not go: nothing is queued.
    pub fn emit(&self, name: &str, data: &str) -> bool {
        let state = self.0.state.borrow();
        match &state.ws {
            Some(ws) if state.joined => ws.send_with_str(&protocol::event(name, data)).is_ok(),
            _ => false,
        }
    }

    /// An event the hub answers: the answer is heard as an event of the same name. It is lost with the connection.
    pub fn ask(&self, name: &str, data: &str) -> bool {
        let state = &mut *self.0.state.borrow_mut();
        let Some(ws) = state.ws.as_ref().filter(|_| state.joined) else { return false };
        state.questions += 1;
        state.asked.push((state.questions, name.to_owned()));
        ws.send_with_str(&protocol::question(state.questions, name, data)).is_ok()
    }

    /// Hears events that carry bytes (`heard` is told of text ones only).
    pub fn on_binary(&self, heard: impl Fn(&str, Vec<u8>) + 'static) {
        self.0.bytes.replace(Some(Rc::new(heard)));
    }

    /// Sends an event whose one value is `bytes`. False if it could not go.
    pub fn emit_binary(&self, name: &str, bytes: &[u8]) -> bool {
        let state = self.0.state.borrow();
        match &state.ws {
            Some(ws) if state.joined => {
                ws.send_with_str(&protocol::binary_event(name)).is_ok() && ws.send_with_u8_array(bytes).is_ok()
            }
            _ => false,
        }
    }

    /// How many bytes are still to be sent.
    pub fn waiting(&self) -> u32 {
        self.0.state.borrow().ws.as_ref().map_or(0, WebSocket::buffered_amount)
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
        self.0.awaited.take();
        let Ok(ws) = WebSocket::new(&self.0.address) else { return };
        ws.set_binary_type(BinaryType::Arraybuffer);
        let target: &EventTarget = &ws;
        let heard = {
            let socket = self.clone();
            on(target, "message", move |event| {
                let data = event.unchecked_into::<MessageEvent>().data();
                match data.as_string() {
                    Some(frame) => socket.read(&frame),
                    None => socket.read_bytes(&data),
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
        let timer = after(ms, move || socket.lose(None));
        let old = std::mem::replace(&mut self.0.state.borrow_mut().watchdog, timer);
        drop(old);
    }

    /// Lets go of the connection and its timers.
    fn close(&self) {
        let (ws, listeners) = {
            let mut state = self.0.state.borrow_mut();
            (state.watchdog, state.retry) = (None, None);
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
        self.0.state.borrow_mut().asked.clear();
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
            let timer = after(wait, move || socket.dial());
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

    fn read_bytes(&self, data: &JsValue) {
        let Some(name) = self.0.awaited.take() else { return };
        let heard = self.0.bytes.borrow().clone();
        if let Some(heard) = heard {
            heard(&name, js_sys::Uint8Array::new(data).to_vec());
        }
    }

    fn read(&self, frame: &str) {
        match protocol::read(frame) {
            Packet::Open { ping } => {
                self.0.state.borrow_mut().quiet_ms = ping;
                self.expect(ping);
                let socket = self.clone();
                spawn_local(async move {
                    let auth = (socket.0.auth)().await;
                    socket.send(&protocol::connect(&protocol::stamped(&auth, &socket.0.protocol)));
                });
            }
            Packet::Ping => {
                let quiet = self.0.state.borrow().quiet_ms;
                self.expect(quiet);
                self.send(protocol::PONG);
            }
            Packet::Connected => {
                self.0.state.borrow_mut().id = protocol::id(frame).to_owned();
                let again = {
                    let mut state = self.0.state.borrow_mut();
                    (state.tried, state.refused, state.joined) = (0, 0, true);
                    std::mem::replace(&mut state.was_joined, true)
                };
                (self.0.heard)(self, Heard::Connected { again });
            }
            Packet::Refused(reason) => {
                if protocol::auth_refusal(reason) {
                    self.quit();
                    // An event sent before a refusal does not arrive, so the refusal is heard as the event.
                    if reason.contains("protocol-outdated") {
                        (self.0.heard)(self, Heard::Event("protocol:outdated", reason));
                    }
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
                let Some((name, data)) = protocol::parts(json) else { return };
                // This tab is older than the hub: the same answer forever.
                if name == "protocol:outdated" {
                    self.quit();
                }
                (self.0.heard)(self, Heard::Event(name, data));
            }
            Packet::Answer(id, json) => {
                let name = {
                    let asked = &mut self.0.state.borrow_mut().asked;
                    asked.iter().position(|had| had.0 == id).map(|at| asked.swap_remove(at).1)
                };
                let data = json.strip_prefix('[').and_then(protocol::first);
                if let (Some(name), Some(data)) = (name, data) {
                    (self.0.heard)(self, Heard::Event(&name, data));
                }
            }
            Packet::Other => {
                if let Some(name) = protocol::binary_name(frame) {
                    self.0.awaited.replace(Some(name.to_owned()));
                }
            }
        }
    }

    /// `socket.id`: what the hub's events call this connection. Empty before the first.
    pub fn id(&self) -> String {
        self.0.state.borrow().id.clone()
    }

    /// Closes the connection as the page goes. A page that comes back dials again.
    pub fn drop_line(&self) {
        self.close();
    }

    /// Leaves for good because the hub will not have this tab, and says so to whoever had joined.
    fn quit(&self) {
        let joined = self.0.state.borrow().joined;
        self.stop();
        if joined {
            (self.0.heard)(self, Heard::Lost);
        }
    }

    /// Leaves for good.
    pub fn stop(&self) {
        self.0.state.borrow_mut().over = true;
        self.close();
        self.0.wake.borrow_mut().clear();
    }
}
