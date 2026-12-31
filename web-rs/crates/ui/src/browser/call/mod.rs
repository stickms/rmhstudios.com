//! 1:1 voice calls (`lib/call/store.ts`, `components/call/CallMount.tsx`): the socket, the peer connection and the
//! banner, joined up. One per document; an incoming call rings on whatever page it is.

mod group;
pub mod peer;
mod view;

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use wasm_bindgen::JsCast;
use web_sys::MessageEvent;

use self::peer::{Peer, Signal};
use super::socket::{Auth, Heard, Socket};
use super::stay::{self, Hold};
use super::{api, dom, listen};
use crate::calc::call::{Call, Event, Phase, Reason};

/// Who is on the other end.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Person {
    pub id: String,
    pub name: Option<String>,
    pub image: Option<String>,
    pub handle: Option<String>,
}

#[derive(Default)]
struct Calls {
    call: Call,
    peer: Person,
    mic_denied: bool,
    /// This tab pressed Accept.
    answering: bool,
    socket: Option<Socket>,
    connection: Option<Rc<Peer>>,
    ice: Value,
    /// Kept while a call rings or runs, so that changing page does not end it.
    hold: Option<Hold>,
}

thread_local!(static CALLS: RefCell<Calls> = RefCell::default());

fn with<T>(run: impl FnOnce(&mut Calls) -> T) -> T {
    CALLS.with_borrow_mut(run)
}

fn state() -> Call {
    with(|c| c.call.clone())
}

fn is_call(id: &Value) -> bool {
    with(|c| c.call.id.as_deref().is_some_and(|own| id.as_str() == Some(own)))
}

fn dispatch(event: Event) {
    let (released, call, peer, denied) = with(|c| {
        c.call.apply(event);
        // The old hold is dropped outside this borrow.
        let released = match (c.call.busy(), c.hold.is_some()) {
            (true, false) => {
                c.hold = Some(stay::hold());
                None
            }
            (false, _) => c.hold.take(),
            _ => None,
        };
        (released, c.call.clone(), c.peer.clone(), c.mic_denied)
    });
    drop(released);
    view::draw(&call, &peer, denied);
}

fn emit(name: &str, data: Value) -> bool {
    let socket = with(|c| c.socket.clone());
    socket.is_some_and(|s| s.emit(name, &data))
}

/// The hub's address and protocol version, which the server wrote on a member's `<body>`.
fn hub(path: &str, heard: impl Fn(&Socket, Heard) + 'static) -> Option<Socket> {
    let body = dom::body()?;
    let origin = body.get_attribute("data-hub")?;
    let protocol = body.get_attribute("data-hub-protocol")?;
    // The session's token, never a user id: the hub derives the user from it.
    let auth: Auth = Box::new(|| {
        Box::pin(async {
            let session = api::get::<Value>("/api/auth/get-session").await.unwrap_or_default();
            let token = session["session"]["token"].clone();
            Map::from_iter(token.is_string().then(|| ("token".into(), token)))
        })
    });
    Some(Socket::open(&origin, path, protocol, auth, heard))
}

/// Connects and listens for calls. Not inside another document's frame: that one rings.
pub fn attach() {
    if stay::framed() || !peer::supported() || with(|c| c.socket.is_some()) {
        return;
    }
    // `hub=live`: the site's calls may be served by the Rust live hub (`server/socket-server/live-hub.ts`).
    let socket = hub("/socket/?hub=live", heard);
    with(|c| c.socket = socket);
    // A call button in a framed page asks this one (`lib/call/held.ts`).
    listen(&window(), "message", false, |event| {
        let event = event.unchecked_into::<MessageEvent>();
        if window().location().origin().is_ok_and(|own| own == event.origin()) {
            asked(&peer::value(&event.data()), event.source());
        }
    });
    // Leaving the page leaves the room at once, not after the hub's grace for a lost socket.
    listen(&window(), "pagehide", false, |_| group::unload());
}

fn asked(data: &Value, from: Option<js_sys::Object>) {
    if data["type"] == "rmh:call"
        && let Ok(person) = Person::deserialize(&data["peer"])
    {
        let conversation = data["conversationId"].as_str().map(str::to_owned);
        leptos::task::spawn_local(start(person, conversation));
    }
    group::asked(data, from);
}

fn heard(_: &Socket, heard: Heard) {
    let (name, data) = match heard {
        Heard::Event(name, data) => (name, data),
        Heard::Connected { again: true } => return group::rejoin(),
        _ => return,
    };
    if let Some(name) = name.strip_prefix("gcall:") {
        return group::heard(name, data);
    }
    match name.as_str() {
        "call:incoming" => {
            let Ok(from) = Person::deserialize(&data["from"]) else { return };
            let Some(id) = data["callId"].as_str() else { return };
            // A second ring never replaces the call on screen.
            if state().busy() {
                return;
            }
            with(|c| (c.peer, c.mic_denied, c.answering) = (from, false, false));
            dispatch(Event::Incoming(id.into()));
        }
        "call:ringing" => {
            let Some(id) = data["callId"].as_str() else { return };
            let call = state();
            if call.phase == Phase::Outgoing && call.id.is_none() {
                dispatch(Event::Ringing(id.into()));
            } else if call.id.as_deref() != Some(id) {
                // We gave up while the invite was on its way: without this they ring at nobody.
                emit("call:cancel", json!({ "callId": id }));
            }
        }
        "call:accepted" => accepted(&data["callId"]),
        "call:signal" if is_call(&data["callId"]) => {
            let Some(id) = data["callId"].as_str().map(str::to_owned) else { return };
            let connection = connection(&id);
            let description = data["description"].clone();
            leptos::task::spawn_local(async move {
                if connection.accept(description).await.is_err() && is_call(&data["callId"]) {
                    finish(Reason::Failed);
                }
            });
        }
        "call:ice" if is_call(&data["callId"]) => {
            if let Some(connection) = with(|c| c.connection.clone()) {
                let candidate = data["candidate"].clone();
                leptos::task::spawn_local(async move { connection.candidate(candidate).await });
            }
        }
        "call:mute" if is_call(&data["callId"]) => dispatch(Event::PeerMuted(data["muted"] == true)),
        "call:ended" if is_call(&data["callId"]) => end(data["reason"].as_str()),
        "call:rejected" => end(data["reason"].as_str()),
        _ => {}
    }
}

/// The hub ended it.
fn end(reason: Option<&str>) {
    teardown();
    dispatch(Event::End(Reason::parse(reason.unwrap_or_default())));
}

fn accepted(id: &Value) {
    if !is_call(id) {
        return;
    }
    let call = state();
    // Answered in another of their tabs: this one stops ringing, and must not answer the offer too.
    if call.phase == Phase::Incoming && !with(|c| c.answering) {
        dismiss();
        return;
    }
    dispatch(Event::Accepted);
    // The caller makes the offer.
    if call.phase != Phase::Outgoing {
        return;
    }
    let Some(id) = call.id else { return };
    let connection = connection(&id);
    leptos::task::spawn_local(async move {
        let offered = match connection.open_microphone().await {
            Ok(()) => connection.offer().await,
            refused => refused,
        };
        if offered.is_err() && is_call(&Value::String(id)) && state().busy() {
            with(|c| c.mic_denied = true);
            finish(Reason::Failed);
        }
    });
}

/// The call's peer connection, made on first use.
fn connection(id: &str) -> Rc<Peer> {
    with(|c| {
        c.connection
            .get_or_insert_with(|| {
                let id = id.to_owned();
                Peer::new(c.ice.clone(), move |signal| match signal {
                    Signal::Description(description) => {
                        emit("call:signal", json!({ "callId": id, "description": description }));
                    }
                    Signal::Candidate(candidate) => {
                        emit("call:ice", json!({ "callId": id, "candidate": candidate }));
                    }
                    Signal::Connected => dispatch(Event::MediaConnected(js_sys::Date::now())),
                    Signal::Dropped => {}
                    Signal::Failed => finish(Reason::Failed),
                })
            })
            .clone()
    })
}

fn teardown() {
    if let Some(connection) = with(|c| c.connection.take()) {
        connection.close();
    }
}

/// Ends here and tells the hub, without waiting for it.
fn finish(reason: Reason) {
    let event = match reason {
        Reason::Declined => "call:decline",
        Reason::Cancelled => "call:cancel",
        _ => "call:hangup",
    };
    if let Some(id) = state().id {
        emit(event, json!({ "callId": id }));
    }
    teardown();
    dispatch(Event::End(reason));
}

/// Relay credentials, short-lived, so fetched per call. STUN alone still connects most pairs.
pub async fn ice_servers() -> Value {
    match api::get::<Value>("/api/calls/ice").await {
        Ok(mut body) if body["iceServers"].is_array() => body["iceServers"].take(),
        Ok(_) => json!([]),
        Err(_) => json!([{ "urls": ["stun:stun.l.google.com:19302"] }]),
    }
}

pub fn group_with(user: String) {
    attach();
    group::adhoc(user);
}

/// Places a call.
pub async fn start(callee: Person, conversation: Option<String>) {
    attach();
    if state().busy() {
        return;
    }
    let id = callee.id.clone();
    with(|c| (c.peer, c.mic_denied, c.answering) = (callee, false, false));
    // Before the round trip, so the bar is up while we wait and a refusal has a call to end.
    dispatch(Event::Dial);
    let ice = ice_servers().await;
    with(|c| c.ice = ice);
    // Hung up meanwhile: an invite now would ring someone we stopped calling.
    if state().phase != Phase::Outgoing {
        return;
    }
    let mut invite = json!({ "calleeId": id });
    if let Some(conversation) = conversation {
        invite["conversationId"] = conversation.into();
    }
    if !emit("call:invite", invite) {
        dispatch(Event::End(Reason::Failed));
    }
}

/// Answers. This is when the microphone is asked for.
async fn accept() {
    let call = state();
    let Some(id) = call.id.clone().filter(|_| call.phase == Phase::Incoming) else { return };
    if with(|c| std::mem::replace(&mut c.answering, true)) {
        return;
    }
    let ice = ice_servers().await;
    with(|c| c.ice = ice);
    let ringing = || state().phase == Phase::Incoming && state().id.as_deref() == Some(&id);
    if !ringing() {
        return;
    }
    let opened = connection(&id).open_microphone().await;
    if !ringing() {
        return;
    }
    if opened.is_err() {
        // Refused: decline, so the caller is not left ringing a tab that will never answer.
        with(|c| c.mic_denied = true);
        finish(Reason::Declined);
    } else {
        emit("call:accept", json!({ "callId": id }));
    }
}

fn decline() {
    if state().phase == Phase::Incoming {
        finish(Reason::Declined);
    }
}

fn hang_up() {
    match state().phase {
        Phase::Idle | Phase::Ended => {}
        Phase::Outgoing => finish(Reason::Cancelled),
        _ => finish(Reason::Hangup),
    }
}

fn toggle_mute() {
    let call = state();
    if !matches!(call.phase, Phase::Connecting | Phase::Connected) {
        return;
    }
    let muted = !call.muted;
    if let Some(connection) = with(|c| c.connection.clone()) {
        connection.set_muted(muted);
    }
    dispatch(Event::SetMuted(muted));
    if let Some(id) = call.id {
        emit("call:mute", json!({ "callId": id, "muted": muted }));
    }
}

/// Takes the ended card away.
fn dismiss() {
    teardown();
    dispatch(Event::Reset);
}

/// Declines the ring from `target` (if it still rings) and then saves the mute or block: the ringing stops on the press,
/// not two round trips later. True if it was saved.
async fn decline_and_restrict(target: String, mute: Option<&'static str>) -> bool {
    if state().phase == Phase::Incoming && with(|c| c.peer.id == target) {
        finish(Reason::Declined);
    }
    let post = |path: &'static str, body: Value| async move { api::send::<Value>("POST", path, &body).await };
    if let Some(duration) = mute {
        return post("/api/calls/mute", json!({ "targetUserId": target, "duration": duration })).await.is_ok();
    }
    // The endpoint toggles: if a block raced in from another tab, one press would lift it.
    for _ in 0..2 {
        match post("/api/moderation/block", json!({ "targetUserId": target })).await {
            Ok(answer) if answer["blocked"] == true => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

/// Whether this browser can be in a call.
pub fn peer_supported() -> bool {
    peer::supported()
}
