//! The jam's connection: Socket.IO with acknowledgements, which the kit's hub client (`crates/live`) does not ask
//! for. The frames are read and written with its `protocol`. A jam that loses its connection is over, so there is no
//! dialling again.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use live::protocol::{self, Packet};
use serde::Deserialize;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{MessageEvent, WebSocket};

use crate::engine::app::Event;

/// How long an answer may take.
const ACK_MS: i32 = 8_000;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Hub {
    url: String,
    protocol: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Seed {
    hub: Option<Hub>,
}

struct Line {
    ws: WebSocket,
    send: Rc<dyn Fn(Event)>,
    waiting: BTreeSet<u32>,
    _message: Closure<dyn FnMut(MessageEvent)>,
    _closed: Closure<dyn FnMut()>,
}

thread_local! {
    static LINE: RefCell<Option<Line>> = const { RefCell::new(None) };
}

fn say(event: Event) {
    let send = LINE.with_borrow(|l| l.as_ref().map(|l| l.send.clone()));
    if let Some(send) = send {
        send(event);
    }
}

fn frame(text: &str) {
    LINE.with_borrow(|l| {
        if let Some(line) = l {
            let _ = line.ws.send_with_str(text);
        }
    });
}

async fn auth() -> String {
    #[derive(Deserialize)]
    struct Session {
        token: Option<String>,
    }
    #[derive(Deserialize)]
    struct Signed {
        session: Option<Session>,
    }
    let answer = super::host::ask("/api/auth/get-session", None).await;
    let token = answer
        .and_then(|(_, text)| kit::json::read::<Signed>(&text))
        .and_then(|s| s.session?.token)
        .and_then(|token| kit::json::write(&token));
    token.map_or_else(|| "{}".to_owned(), |token| ["{\"token\":", &token, "}"].concat())
}

fn lost() {
    say(Event::JamLost);
    close();
}

fn read(text: &str, version: &str) {
    // An acknowledgement: `43<number>[value]`.
    if let Some(rest) = text.strip_prefix("43") {
        let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let Ok(tag) = rest[..digits].parse::<u32>() else { return };
        let body = rest[digits..].strip_prefix('[').and_then(|b| b.strip_suffix(']')).map(str::to_owned);
        if LINE.with_borrow_mut(|l| l.as_mut().is_some_and(|l| l.waiting.remove(&tag))) {
            say(Event::JamAck(tag, body));
        }
        return;
    }
    match protocol::read(text) {
        Packet::Open { .. } => {
            let version = version.to_owned();
            wasm_bindgen_futures::spawn_local(async move {
                let auth = auth().await;
                frame(&protocol::connect(&protocol::stamped(&auth, &version)));
            });
        }
        Packet::Ping => frame(protocol::PONG),
        Packet::Connected => say(Event::JamOpened),
        Packet::Event(json) => {
            if let Some((name, data)) = protocol::parts(json) {
                say(Event::JamHeard(name.to_owned(), data.to_owned()));
            }
        }
        Packet::Refused(_) | Packet::Disconnect | Packet::Close => lost(),
        Packet::Answer(..) | Packet::Other => {}
    }
}

pub(crate) fn open(send: Rc<dyn Fn(Event)>) {
    close();
    let seed = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("play-seed"))
        .and_then(|el| el.text_content())
        .and_then(|text| kit::json::read::<Seed>(&text))
        .unwrap_or_default();
    let ws: Result<WebSocket, JsValue> = match &seed.hub {
        Some(hub) => WebSocket::new(&protocol::address(&hub.url, "/socket/")),
        None => Err(JsValue::NULL),
    };
    let Ok(ws) = ws else {
        send(Event::JamLost);
        return;
    };
    let version = seed.hub.map(|hub| hub.protocol).unwrap_or_default();
    let message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        if let Some(text) = event.data().as_string() {
            read(&text, &version);
        }
    });
    let closed = Closure::<dyn FnMut()>::new(lost);
    ws.set_onmessage(Some(message.as_ref().unchecked_ref()));
    ws.set_onclose(Some(closed.as_ref().unchecked_ref()));
    LINE.set(Some(Line { ws, send, waiting: BTreeSet::new(), _message: message, _closed: closed }));
}

/// Sends an event; with a `tag` other than 0 it asks to be answered.
pub(crate) fn emit(name: &str, data: &str, tag: u32) {
    if tag == 0 {
        frame(&protocol::event(name, data));
        return;
    }
    let mut text = protocol::event(name, data);
    text.insert_str(2, &tag.to_string());
    LINE.with_borrow_mut(|l| {
        if let Some(line) = l {
            line.waiting.insert(tag);
        }
    });
    frame(&text);
    let late = Closure::once_into_js(move || {
        if LINE.with_borrow_mut(|l| l.as_mut().is_some_and(|l| l.waiting.remove(&tag))) {
            say(Event::JamAck(tag, None));
        }
    });
    if let Some(window) = web_sys::window() {
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(late.unchecked_ref(), ACK_MS);
    }
}

pub(crate) fn close() {
    let Some(line) = LINE.take() else { return };
    line.ws.set_onmessage(None);
    line.ws.set_onclose(None);
    let _ = line.ws.close();
    // One of its closures may be running.
    wasm_bindgen_futures::spawn_local(async move { drop(line) });
}
