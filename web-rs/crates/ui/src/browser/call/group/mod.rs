//! Group calls (`lib/groupcall/store.ts`, `mesh.ts`): everyone holds a connection to everyone, and the hub says who is
//! in. Same socket as the 1:1 calls.

mod meter;
mod view;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{MediaStream, MediaStreamTrack};

use super::peer::{self, Peer, Signal};
use super::{Person, emit, ice_servers};
use crate::browser::api;
use crate::browser::field;
use crate::browser::stay::{self, Hold};
use crate::calc::group_call::{Event, MAX_PARTICIPANTS, Participant, Phase, Room, offers};

/// A leg that has not connected, or not come back, by then is given up (ms).
const NEGOTIATE: f64 = 25_000.0;
const RECONNECT: f64 = 20_000.0;
const RESTARTS: u8 = 2;
/// Relay credentials are short-lived, so a long call takes new ones before they lapse.
const ICE_REFRESH: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Connecting,
    Connected,
    Reconnecting,
    Failed,
}

struct Leg {
    peer: Rc<Peer>,
    status: Status,
    since: f64,
    connected: bool,
    restarts: u8,
    /// Of their certificate: a new one is a new connection on their side (they reloaded).
    print: Option<String>,
}

#[derive(Default)]
struct Group {
    room: Room,
    /// Who rang.
    from: Option<Person>,
    /// Epoch ms: the room's opening, and when the ring gives up.
    started: Option<f64>,
    denied: bool,
    /// Counts attempts, so that an answer to an abandoned one is dropped.
    attempt: u32,
    join_sent: Option<String>,
    start_sent: bool,
    mic: Option<MediaStream>,
    ice: Value,
    legs: HashMap<String, Leg>,
    orphans: HashMap<String, Vec<Value>>,
    watch: Option<IntervalHandle>,
    refresh: Option<IntervalHandle>,
    expiry: Option<TimeoutHandle>,
    hold: Option<Hold>,
    /// The framed page that asked about a voice room.
    asker: Option<js_sys::Object>,
}

thread_local!(static GROUP: RefCell<Group> = RefCell::default());

fn with<T>(run: impl FnOnce(&mut Group) -> T) -> T {
    GROUP.with_borrow_mut(run)
}

fn phase() -> Phase {
    with(|g| g.room.phase)
}

fn id() -> Option<String> {
    with(|g| g.room.id.clone())
}

fn current(attempt: u32) -> bool {
    with(|g| g.attempt == attempt)
}

fn next_attempt() -> u32 {
    with(|g| {
        g.attempt += 1;
        g.attempt
    })
}

fn tell(event: &str, call: &str) -> bool {
    emit(event, json!({ "callId": call }))
}

fn dispatch(event: Event) {
    let released = with(|g| {
        g.room.apply(event);
        match (g.room.busy(), g.hold.is_some()) {
            (true, false) => {
                g.hold = Some(stay::hold());
                None
            }
            (false, _) => g.hold.take(),
            _ => None,
        }
    });
    drop(released);
    draw();
}

fn draw() {
    let (room, from, started, denied, trouble) = with(|g| {
        let trouble = g.legs.iter().map(|(id, leg)| (id.clone(), leg.status)).collect::<HashMap<_, _>>();
        (g.room.clone(), g.from.clone(), g.started, g.denied, trouble)
    });
    view::draw(&room, from.as_ref(), started, denied, &trouble);
}

/// Who we are: the hub's messages name people by it.
async fn me() -> Option<String> {
    let session = api::get::<Value>("/api/auth/get-session").await.ok()?;
    session["user"]["id"].as_str().map(str::to_owned)
}

// ---- The microphone and the connections ------------------------------------------------------------------------------

/// Closes every connection and lets the microphone go.
fn close_mesh() {
    let (legs, mic, timers) = with(|g| {
        g.orphans.clear();
        (std::mem::take(&mut g.legs), g.mic.take(), [g.watch.take(), g.refresh.take()])
    });
    meter::stop();
    legs.into_values().for_each(|leg| leg.peer.close());
    if let Some(mic) = mic {
        peer::tracks(&mic).iter().for_each(MediaStreamTrack::stop);
    }
    timers.into_iter().flatten().for_each(|timer| timer.clear());
}

/// Stops waiting for whatever was under way.
fn abandon() {
    next_attempt();
    let expiry = with(|g| {
        (g.join_sent, g.start_sent) = (None, false);
        g.expiry.take()
    });
    if let Some(expiry) = expiry {
        expiry.clear();
    }
    close_mesh();
}

/// Ends here, and tells the hub `notify` about the room if there is one.
fn finish(reason: &str, notify: Option<&str>) {
    if let (Some(event), Some(call)) = (notify, id()) {
        tell(event, &call);
    }
    abandon();
    dispatch(Event::End(reason.into()));
}

/// False when refused, missing or overtaken.
async fn open_microphone(attempt: u32) -> bool {
    with(|g| g.denied = false);
    let ice = ice_servers().await;
    if !current(attempt) {
        return false;
    }
    with(|g| g.ice = ice);
    let opened = peer::microphone().await;
    match opened {
        Ok(mic) if current(attempt) => {
            let muted = with(|g| g.room.muted);
            peer::tracks(&mic).iter().for_each(|t| t.set_enabled(!muted));
            with(|g| g.mic = Some(mic));
            meter::start();
            let refresh = set_interval_with_handle(|| leptos::task::spawn_local(refresh_ice()), ICE_REFRESH).ok();
            if let Some(old) = with(|g| std::mem::replace(&mut g.refresh, refresh)) {
                old.clear();
            }
            true
        }
        // Overtaken while the browser was asking: let go at once.
        Ok(mic) => {
            peer::tracks(&mic).iter().for_each(MediaStreamTrack::stop);
            false
        }
        Err(refused) => {
            let name = field(&refused, "name").as_string().unwrap_or_default();
            if current(attempt) {
                with(|g| g.denied = matches!(name.as_str(), "NotAllowedError" | "SecurityError"));
            }
            false
        }
    }
}

async fn refresh_ice() {
    let ice = ice_servers().await;
    // A failed fetch answers with STUN alone or nothing: the older credential may still have minutes left.
    if !ice.to_string().contains("turn") {
        return;
    }
    let peers: Vec<Rc<Peer>> = with(|g| {
        g.ice = ice.clone();
        g.legs.values().map(|leg| leg.peer.clone()).collect()
    });
    peers.iter().for_each(|peer| peer.set_ice(ice.clone()));
}

/// Everyone's audio by member, ours unless muted.
fn streams() -> Vec<(String, MediaStream)> {
    with(|g| {
        let own = g.mic.clone().filter(|_| !g.room.muted).map(|mic| (g.room.me.clone(), mic));
        let theirs = g.legs.iter().filter_map(|(user, leg)| Some((user.clone(), leg.peer.remote()?)));
        theirs.chain(own).collect()
    })
}

fn set_status(user: &str, status: Status) {
    let changed = with(|g| {
        let Some(leg) = g.legs.get_mut(user) else { return false };
        leg.connected |= status == Status::Connected;
        if status == Status::Connected {
            leg.restarts = 0;
        }
        let changed = leg.status != status;
        if changed {
            (leg.status, leg.since) = (status, js_sys::Date::now());
        }
        changed
    });
    if changed {
        draw();
    }
}

/// The path failed: the offering side looks for another, the other waits for its offer.
fn recover(user: &str) {
    let me = with(|g| g.room.me.clone());
    let restart = with(|g| {
        let leg = g.legs.get_mut(user)?;
        if !offers(&me, user) || leg.restarts >= RESTARTS {
            return None;
        }
        leg.restarts += 1;
        Some(leg.peer.clone())
    });
    set_status(user, if offers(&me, user) && restart.is_none() { Status::Failed } else { Status::Reconnecting });
    let Some(peer) = restart else { return };
    let user = user.to_owned();
    leptos::task::spawn_local(async move {
        let ice = ice_servers().await;
        if peer.restart(ice).await.is_err() {
            set_status(&user, Status::Failed);
        }
    });
}

fn create_leg(user: &str) -> Option<Rc<Peer>> {
    let (mic, ice, call, orphans) = with(|g| (g.mic.clone(), g.ice.clone(), g.room.id.clone(), g.orphans.remove(user)));
    let (mic, call) = (mic?, call?);
    let them = user.to_owned();
    let peer = Peer::new(ice, move |signal| match signal {
        Signal::Description(description) => {
            emit("gcall:signal", json!({ "callId": call, "to": them, "description": description }));
        }
        Signal::Candidate(candidate) => {
            emit("gcall:ice", json!({ "callId": call, "to": them, "candidate": candidate }));
        }
        Signal::Connected => set_status(&them, Status::Connected),
        Signal::Dropped => {
            let was = with(|g| g.legs.get(&them).is_some_and(|l| l.connected));
            set_status(&them, if was { Status::Reconnecting } else { Status::Connecting });
        }
        Signal::Failed => recover(&them),
    });
    peer.share(mic);
    let leg = Leg {
        peer: peer.clone(),
        status: Status::Connecting,
        since: js_sys::Date::now(),
        connected: false,
        restarts: 0,
        print: None,
    };
    with(|g| g.legs.insert(user.to_owned(), leg));
    if let Some(orphans) = orphans {
        let peer = peer.clone();
        leptos::task::spawn_local(async move {
            for candidate in orphans {
                peer.candidate(candidate).await;
            }
        });
    }
    if with(|g| g.watch.is_none()) {
        let watch = set_interval_with_handle(stalled, Duration::from_secs(5)).ok();
        with(|g| g.watch = watch);
    }
    Some(peer)
}

fn stalled() {
    let now = js_sys::Date::now();
    let late: Vec<(String, Status)> = with(|g| {
        let late = g.legs.iter().filter(|(_, l)| match l.status {
            Status::Connecting => now - l.since > NEGOTIATE,
            Status::Reconnecting => now - l.since > RECONNECT,
            _ => false,
        });
        late.map(|(user, l)| (user.clone(), l.status)).collect()
    });
    let me = with(|g| g.room.me.clone());
    for (user, status) in late {
        if status == Status::Connecting && offers(&me, &user) {
            recover(&user);
        } else {
            set_status(&user, Status::Failed);
        }
    }
}

/// Makes the connections match who is in the room.
fn sync() {
    let (wanted, me) = with(|g| (g.room.mesh_peers(), g.room.me.clone()));
    if phase() != Phase::Active {
        return;
    }
    let gone: Vec<Leg> = with(|g| {
        g.orphans.retain(|user, _| wanted.contains(user));
        let gone: Vec<String> = g.legs.keys().filter(|user| !wanted.contains(user)).cloned().collect();
        gone.iter().filter_map(|user| g.legs.remove(user)).collect()
    });
    gone.into_iter().for_each(|leg| leg.peer.close());
    for user in wanted {
        if with(|g| g.legs.contains_key(&user)) {
            continue;
        }
        if let Some(peer) = create_leg(&user)
            && offers(&me, &user)
        {
            leptos::task::spawn_local(async move {
                if peer.offer().await.is_err() {
                    set_status(&user, Status::Failed);
                }
            });
        }
    }
    draw();
}

fn fingerprint(description: &Value) -> Option<String> {
    let sdp = description["sdp"].as_str()?;
    sdp.lines().find_map(|line| line.strip_prefix("a=fingerprint:")).map(|f| f.trim().to_ascii_lowercase())
}

async fn signal(from: String, description: Value) {
    if phase() != Phase::Active || from == with(|g| g.room.me.clone()) {
        return;
    }
    let offer = description["type"] == "offer";
    let print = fingerprint(&description);
    // An offer from a connection they have since replaced needs a new one here too.
    let spent = with(|g| {
        let spent = offer
            && g.legs.get(&from).is_some_and(|leg| {
                leg.print.is_some() && print.is_some() && leg.print != print
                    || leg.status == Status::Failed && !leg.connected
            });
        spent.then(|| g.legs.remove(&from)).flatten()
    });
    if let Some(leg) = spent {
        leg.peer.close();
    }
    let peer = match with(|g| g.legs.get(&from).map(|leg| leg.peer.clone())) {
        Some(peer) => peer,
        None if offer => match create_leg(&from) {
            Some(peer) => peer,
            None => return,
        },
        None => return,
    };
    let state = peer.current().and_then(|pc| field(&pc, "signalingState").as_string());
    let state = state.as_deref().unwrap_or("stable");
    let me = with(|g| g.room.me.clone());
    if offer && offers(&me, &from) && state != "stable" || !offer && state != "have-local-offer" {
        return;
    }
    with(|g| {
        if let Some(leg) = g.legs.get_mut(&from) {
            leg.print = print;
        }
    });
    if peer.accept(description).await.is_err() {
        set_status(&from, Status::Failed);
    }
}

// ---- The hub ---------------------------------------------------------------------------------------------------------

/// The room's facts as `gcall:incoming` and `gcall:joined` send them.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Told {
    call_id: String,
    origin: String,
    host_id: String,
    self_id: String,
    participants: Vec<Participant>,
    started_at: Option<f64>,
    expires_at: f64,
    from: Person,
}

pub fn heard(name: &str, data: Value) {
    let ours = data["callId"].as_str().is_some_and(|call| id().as_deref() == Some(call));
    let text = |key: &str| data[key].as_str().unwrap_or_default().to_owned();
    match name {
        "incoming" => {
            if let Ok(told) = Told::deserialize(&data) {
                leptos::task::spawn_local(incoming(told));
            }
        }
        "joined" => {
            if let Ok(told) = Told::deserialize(&data) {
                joined(told);
            }
        }
        "roster" if ours => {
            if let Ok(people) = Vec::<Participant>::deserialize(&data["participants"]) {
                dispatch(Event::Roster(people));
                sync();
            }
        }
        "peer-joined" if ours => {
            if let Ok(person) = Participant::deserialize(&data["participant"]) {
                dispatch(Event::PeerJoined(person));
                sync();
            }
        }
        "peer-left" if ours => {
            dispatch(Event::PeerLeft(text("userId")));
            sync();
        }
        "signal" if ours => {
            leptos::task::spawn_local(signal(text("from"), data["description"].clone()));
        }
        "ice" if ours => {
            let (from, candidate) = (text("from"), data["candidate"].clone());
            match with(|g| g.legs.get(&from).map(|leg| leg.peer.clone())) {
                Some(peer) => leptos::task::spawn_local(async move { peer.candidate(candidate).await }),
                None => with(|g| {
                    let held = g.orphans.entry(from).or_default();
                    if held.len() < 32 {
                        held.push(candidate);
                    }
                }),
            }
        }
        "state" if ours => dispatch(Event::PeerMuted(text("userId"), data["muted"] == true)),
        "ended" if ours => {
            // A room we are only about to ask into cannot end on us.
            let unasked = with(|g| g.room.phase == Phase::Joining && g.join_sent.is_none() && g.from.is_none());
            if !matches!(phase(), Phase::Idle | Phase::Ended) && !unasked {
                abandon();
                dispatch(Event::End(text("reason")));
            }
        }
        "rejected" => rejected(&text("operation"), data["callId"].as_str(), text("reason")),
        "error" => {
            let fatal = matches!(data["code"].as_str(), Some("unknown-call" | "not-participant"));
            let named = data["callId"].as_str();
            if fatal && id().is_some_and(|own| named.is_none_or(|call| call == own)) {
                abandon();
                dispatch(Event::End("gone".into()));
            }
            // What we asked to start or join was refused, so no room is coming.
            let refused = matches!(data["code"].as_str(), Some("malformed" | "unauthenticated" | "rate-limited"));
            let asked = with(|g| g.room.phase == Phase::Joining && (g.start_sent || g.join_sent.is_some()));
            if refused && asked && named.is_none_or(|call| id().as_deref() == Some(call)) {
                finish("failed", None);
            }
        }
        "active" => {
            if let Some(asker) = with(|g| g.asker.clone()) {
                let message = peer::js(&json!({ "type": "rmh:room", "payload": data }));
                if let Ok(own) = window().location().origin() {
                    let _ = asker.unchecked_into::<web_sys::Window>().post_message(&message, &own);
                }
            }
        }
        _ => {}
    }
}

fn rejected(operation: &str, call: Option<&str>, reason: String) {
    let phase = phase();
    if operation == "invite" {
        if phase == Phase::Active && call == id().as_deref() {
            view::invite_failed(reason == "full");
        }
        return;
    }
    if call.zip(id()).is_some_and(|(theirs, ours)| theirs != ours) {
        return;
    }
    if phase == Phase::Joining || operation == "join" && phase == Phase::Active {
        abandon();
        dispatch(Event::End(reason));
    }
}

async fn incoming(told: Told) {
    let Some(me) = me().await else { return };
    let left = told.expires_at - js_sys::Date::now();
    if left <= 0.0 {
        return;
    }
    let call = told.call_id;
    if with(|g| g.room.busy()) {
        tell("gcall:decline", &call);
        return;
    }
    let host = told.participants.iter().find(|p| p.host).map_or_else(|| told.from.id.clone(), |p| p.user_id.clone());
    with(|g| (g.from, g.denied, g.started) = (Some(told.from), false, None));
    dispatch(Event::Incoming { id: call.clone(), origin: told.origin, host, me, people: told.participants });
    let unanswered = move || {
        if phase() == Phase::Incoming && id().as_deref() == Some(&call) {
            finish("unanswered", None);
        }
    };
    let expiry = set_timeout_with_handle(unanswered, Duration::from_millis(left as u64)).ok();
    if let Some(old) = with(|g| std::mem::replace(&mut g.expiry, expiry)) {
        old.clear();
    }
}

fn joined(told: Told) {
    let call = told.call_id;
    let (phase, own, muted) = with(|g| (g.room.phase, g.room.id.clone(), g.room.muted));
    let again = phase == Phase::Active && own.as_deref() == Some(&call);
    if !again && (phase != Phase::Joining || own.is_some_and(|own| own != call)) {
        tell("gcall:leave", &call);
        return;
    }
    let expiry = with(|g| {
        g.started = told.started_at;
        g.room.me.clone_from(&told.self_id);
        g.expiry.take()
    });
    if let Some(expiry) = expiry {
        expiry.clear();
    }
    dispatch(match again {
        true => Event::Roster(told.participants),
        false => Event::Joined {
            id: call.clone(),
            origin: told.origin,
            host: told.host_id,
            me: told.self_id,
            people: told.participants,
        },
    });
    if muted {
        emit("gcall:state", json!({ "callId": call, "muted": true }));
    }
    sync();
}

/// The socket came back: the hub dropped what the old one was in.
pub fn rejoin() {
    let (phase, call, join_sent, start_sent) =
        with(|g| (g.room.phase, g.room.id.clone(), g.join_sent.clone(), g.start_sent));
    match (phase, call) {
        (Phase::Active, Some(call)) => {
            // New connections: theirs to us are gone.
            let legs = with(|g| std::mem::take(&mut g.legs));
            legs.into_values().for_each(|leg| leg.peer.close());
            with(|g| g.join_sent = Some(call.clone()));
            tell("gcall:join", &call);
        }
        (Phase::Joining, None) if start_sent => finish("failed", None),
        (Phase::Joining, Some(call)) if join_sent.as_ref() == Some(&call) => {
            tell("gcall:join", &call);
        }
        _ => {}
    }
}

pub fn unload() {
    let (phase, call, join_sent) = with(|g| (g.room.phase, g.room.id.clone(), g.join_sent.clone()));
    if let Some(call) = call
        && (phase == Phase::Active || phase == Phase::Joining && join_sent.as_ref() == Some(&call))
    {
        tell("gcall:leave", &call);
    }
}

// ---- What a person does ----------------------------------------------------------------------------------------------

/// What a page in the frame asks of this one (`lib/call/held.ts`).
pub fn asked(data: &Value, from: Option<js_sys::Object>) {
    let text = |key: &str| data[key].as_str().map(str::to_owned);
    match data["type"].as_str() {
        Some("rmh:group-start") => {
            let Some(origin) = text("origin") else { return };
            let mut payload = data.clone();
            if let Some(map) = payload.as_object_mut() {
                map.remove("type");
            }
            leptos::task::spawn_local(start(origin, payload));
        }
        Some("rmh:group-join") => {
            if let Some(call) = text("callId") {
                leptos::task::spawn_local(join(call));
            }
        }
        Some("rmh:room-lookup") => {
            with(|g| g.asker = from);
            emit("gcall:lookup", json!({ "origin": data["origin"], "originId": data["originId"] }));
        }
        _ => {}
    }
}

/// Rings one person into a new room; more are invited from inside it.
pub fn adhoc(user: String) {
    leptos::task::spawn_local(start("adhoc".into(), json!({ "origin": "adhoc", "inviteeIds": [user] })));
}

/// Opens a room, or walks into a space's. `payload` is `gcall:start`'s.
async fn start(origin: String, payload: Value) {
    if with(|g| g.room.busy()) {
        return;
    }
    let attempt = next_attempt();
    let Some(me) = me().await else { return };
    if !current(attempt) || with(|g| g.room.busy()) {
        return;
    }
    with(|g| (g.from, g.started) = (None, None));
    dispatch(Event::Start { origin, me });
    let opened = open_microphone(attempt).await;
    if !current(attempt) {
        return;
    }
    if !opened {
        return finish("failed", None);
    }
    with(|g| g.start_sent = true);
    if !emit("gcall:start", payload) {
        finish("failed", None);
    }
}

/// Answers a ring, or walks into an open room.
async fn join(call: String) {
    let (before, own) = with(|g| (g.room.phase, g.room.id.clone()));
    let ringing = before == Phase::Incoming;
    if matches!(before, Phase::Joining | Phase::Active) || ringing && own.as_ref() != Some(&call) {
        return;
    }
    let attempt = next_attempt();
    if !ringing {
        with(|g| (g.from, g.started) = (None, None));
    }
    dispatch(Event::Join(call.clone()));
    if let Some(expiry) = with(|g| g.expiry.take()) {
        expiry.clear();
    }
    let opened = open_microphone(attempt).await;
    if !current(attempt) {
        return;
    }
    if !opened {
        // A ring we cannot answer is declined, so nobody waits for this tab.
        return finish("failed", ringing.then_some("gcall:decline"));
    }
    with(|g| g.join_sent = Some(call.clone()));
    if !tell("gcall:join", &call) {
        finish("failed", None);
    }
}

fn decline() {
    if phase() == Phase::Incoming {
        finish("declined", Some("gcall:decline"));
    }
}

fn leave() {
    let (phase, call, join_sent, rung) =
        with(|g| (g.room.phase, g.room.id.clone(), g.join_sent.clone(), g.from.is_some()));
    match phase {
        Phase::Idle | Phase::Ended => {}
        Phase::Incoming => decline(),
        Phase::Joining if call.is_some() && join_sent != call => {
            finish("left", rung.then_some("gcall:decline"));
        }
        _ => finish("left", Some("gcall:leave")),
    }
}

fn end_for_everyone() {
    let (phase, host, me) = with(|g| (g.room.phase, g.room.host.clone(), g.room.me.clone()));
    if phase != Phase::Active {
        return;
    }
    if host == me {
        finish("host-ended", Some("gcall:end"));
    } else {
        leave();
    }
}

fn invite(users: Vec<String>) {
    if phase() == Phase::Active
        && !users.is_empty()
        && let Some(call) = id()
    {
        let users: Vec<String> = users.into_iter().take(MAX_PARTICIPANTS - 1).collect();
        emit("gcall:invite", json!({ "callId": call, "userIds": users }));
    }
}

fn toggle_mute() {
    let (phase, muted, mic) = with(|g| (g.room.phase, !g.room.muted, g.mic.clone()));
    if !matches!(phase, Phase::Joining | Phase::Active) {
        return;
    }
    if let Some(mic) = mic {
        peer::tracks(&mic).iter().for_each(|t| t.set_enabled(!muted));
    }
    dispatch(Event::SetMuted(muted));
    if phase == Phase::Active
        && let Some(call) = id()
    {
        emit("gcall:state", json!({ "callId": call, "muted": muted }));
    }
}

/// Takes the ended notice away.
fn dismiss() {
    abandon();
    with(|g| (g.from, g.started, g.denied) = (None, None, false));
    dispatch(Event::Reset);
}
