//! The browser's half (`webrtc.ts`, `connector.ts`): an `RTCPeerConnection` per host and member pair with two
//! negotiated data channels, and the browser's [`Scheduler`].
//!
//! The host makes the offer; candidates trickle through the hub, queued until the remote description is set. When no
//! direct or TURN pair connects in time, or the connection fails, `on_failed` asks the owner for the hub relay.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::rc::{Rc, Weak};

use js_sys::{Array, ArrayBuffer, Function, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    MessageEvent, RtcConfiguration, RtcDataChannel, RtcDataChannelInit, RtcDataChannelState, RtcDataChannelType,
    RtcIceCandidateInit, RtcIceServer, RtcIceTransportPolicy, RtcPeerConnection, RtcPeerConnectionIceEvent,
    RtcPeerConnectionState, RtcSdpType, RtcSessionDescriptionInit,
};

use super::channel::{ChannelLike, ChannelPair, Handlers, OnEvent, OnMessage, ReadyState, SendError};
use super::connector::{
    Cancel, Failed, IceCandidateLike, P2pTestHooks, PathKind, PeerAttempt, PeerConnectOptions, PeerConnector,
    PeerSignalIn, Role, Scheduler, SdpType, SessionDescriptionLike, SignalOut,
};
use super::ice::{IceServerConfig, has_turn};

pub const DIRECT_TIMEOUT_MS: f64 = 8_000.0;
/// With a TURN server to try, the wait before the hub relay is longer (an allocation takes round trips).
pub const TURN_TIMEOUT_MS: f64 = 12_000.0;

// ── Time ────────────────────────────────────────────────────────────────────────────────────────────────────────────

thread_local! {
    /// The closures of pending timers, by timer id: here so that a dropped [`Cancel`] leaves the timer running.
    static TIMERS: RefCell<BTreeMap<i32, Closure<dyn FnMut()>>> = const { RefCell::new(BTreeMap::new()) };
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = setTimeout)]
    fn set_timeout(f: &Function, ms: f64) -> i32;
    #[wasm_bindgen(js_name = setInterval)]
    fn set_interval(f: &Function, ms: f64) -> i32;
    /// Clears intervals too: the two share their ids.
    #[wasm_bindgen(js_name = clearTimeout)]
    fn clear_timeout(id: i32);
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn performance_now() -> f64;
}

fn cancel(id: i32) -> Cancel {
    Box::new(move || {
        clear_timeout(id);
        let closure = TIMERS.with(|t| t.borrow_mut().remove(&id));
        drop(closure);
    })
}

struct RealScheduler;

impl Scheduler for RealScheduler {
    fn now(&self) -> f64 {
        js_sys::Date::now()
    }
    fn mono(&self) -> f64 {
        performance_now()
    }
    fn after(&self, ms: f64, f: Box<dyn FnOnce()>) -> Cancel {
        let id = Rc::new(Cell::new(0));
        let own = id.clone();
        let mut f = Some(f);
        let closure = Closure::<dyn FnMut()>::new(move || {
            // Dropping a closure while it runs is put off until it returns.
            let me = TIMERS.with(|t| t.borrow_mut().remove(&own.get()));
            if let Some(f) = f.take() {
                f();
            }
            drop(me);
        });
        id.set(set_timeout(closure.as_ref().unchecked_ref(), ms));
        TIMERS.with(|t| t.borrow_mut().insert(id.get(), closure));
        cancel(id.get())
    }
    fn every(&self, ms: f64, f: Box<dyn FnMut()>) -> Cancel {
        let closure = Closure::<dyn FnMut()>::new(f);
        let id = set_interval(closure.as_ref().unchecked_ref(), ms);
        TIMERS.with(|t| t.borrow_mut().insert(id, closure));
        cancel(id)
    }
    fn soon(&self, f: Box<dyn FnOnce()>) {
        spawn_local(async move { f() });
    }
}

pub fn real_scheduler() -> Rc<dyn Scheduler> {
    Rc::new(RealScheduler)
}

// ── A data channel ──────────────────────────────────────────────────────────────────────────────────────────────────

type Listeners = Vec<Closure<dyn FnMut(JsValue)>>;

/// What the channels are handed to once, by the stats or by the limit on them.
type HandOver = Rc<RefCell<Option<(ChannelPair, Rc<dyn Fn(ChannelPair, PathKind)>)>>>;

/// Messages held while nobody listens yet (the other side may send the moment the channel opens).
const EARLY_MESSAGES_MAX: usize = 512;

/// An `RTCDataChannel` as a [`ChannelLike`]. Messages that arrive before a listener is set are held for it.
pub struct DataChannelAdapter {
    dc: RtcDataChannel,
    me: Weak<DataChannelAdapter>,
    on: Handlers,
    early: RefCell<VecDeque<Vec<u8>>>,
    draining: Cell<bool>,
    closures: RefCell<Listeners>,
}

impl DataChannelAdapter {
    pub fn new(dc: RtcDataChannel) -> Rc<Self> {
        dc.set_binary_type(RtcDataChannelType::Arraybuffer);
        let adapter = Rc::new_cyclic(|me| Self {
            dc,
            me: me.clone(),
            on: Handlers::default(),
            early: RefCell::default(),
            draining: Cell::new(false),
            closures: RefCell::default(),
        });
        let on = |f: fn(&Self, JsValue)| {
            let me = adapter.me.clone();
            Closure::<dyn FnMut(JsValue)>::new(move |event| {
                if let Some(me) = me.upgrade() {
                    f(&me, event);
                }
            })
        };
        let closures = vec![
            on(Self::received),
            on(|me, _| Handlers::fire(&me.on.open)),
            on(|me, _| Handlers::fire(&me.on.close)),
            on(|me, _| Handlers::fire(&me.on.buffered_amount_low)),
        ];
        let f = |i: usize| Some(closures[i].as_ref().unchecked_ref::<Function>());
        adapter.dc.set_onmessage(f(0));
        adapter.dc.set_onopen(f(1));
        adapter.dc.set_onclose(f(2));
        adapter.dc.set_onbufferedamountlow(f(3));
        *adapter.closures.borrow_mut() = closures;
        adapter
    }

    fn received(&self, event: JsValue) {
        let data = event.unchecked_into::<MessageEvent>().data();
        let Ok(buffer) = data.dyn_into::<ArrayBuffer>() else { return };
        let bytes = Uint8Array::new(&buffer).to_vec();
        if self.on.message.borrow().is_some() && !self.draining.get() {
            self.on.deliver(&bytes);
        } else if self.early.borrow().len() < EARLY_MESSAGES_MAX {
            self.early.borrow_mut().push_back(bytes);
        }
    }
}

impl Drop for DataChannelAdapter {
    fn drop(&mut self) {
        self.dc.set_onmessage(None);
        self.dc.set_onopen(None);
        self.dc.set_onclose(None);
        self.dc.set_onbufferedamountlow(None);
    }
}

impl ChannelLike for DataChannelAdapter {
    fn ready_state(&self) -> ReadyState {
        match self.dc.ready_state() {
            RtcDataChannelState::Connecting => ReadyState::Connecting,
            RtcDataChannelState::Open => ReadyState::Open,
            RtcDataChannelState::Closing => ReadyState::Closing,
            _ => ReadyState::Closed,
        }
    }
    fn buffered_amount(&self) -> usize {
        self.dc.buffered_amount() as usize
    }
    fn buffered_amount_low_threshold(&self) -> usize {
        self.dc.buffered_amount_low_threshold() as usize
    }
    fn set_buffered_amount_low_threshold(&self, bytes: usize) {
        self.dc.set_buffered_amount_low_threshold(bytes as u32);
    }
    fn send(&self, data: &[u8]) -> Result<(), SendError> {
        // A copy of its own: the browser refuses a view of memory that can grow under it.
        self.dc.send_with_array_buffer(&Uint8Array::from(data).buffer()).map_err(|_| SendError)
    }
    fn set_on_message(&self, f: OnMessage) {
        let held = f.is_some() && !self.early.borrow().is_empty();
        *self.on.message.borrow_mut() = f;
        if !held || self.draining.replace(true) {
            return;
        }
        // Handed over once whoever set the listener is done; what arrives meanwhile queues behind.
        let me = self.me.clone();
        spawn_local(async move {
            let Some(me) = me.upgrade() else { return };
            me.draining.set(false);
            let held = std::mem::take(&mut *me.early.borrow_mut());
            for message in held {
                me.on.deliver(&message);
            }
        });
    }
    fn set_on_open(&self, f: OnEvent) {
        *self.on.open.borrow_mut() = f;
    }
    fn set_on_close(&self, f: OnEvent) {
        *self.on.close.borrow_mut() = f;
    }
    fn set_on_buffered_amount_low(&self, f: OnEvent) {
        *self.on.buffered_amount_low.borrow_mut() = f;
    }
    fn close(&self) {
        self.dc.close();
    }
}

// ── The direct path ─────────────────────────────────────────────────────────────────────────────────────────────────

pub struct DirectConnectionOptions {
    pub role: Role,
    pub ice_servers: Vec<IceServerConfig>,
    pub hooks: P2pTestHooks,
    /// Whether to signal the end of candidates; Balatro's hub has no null candidate.
    pub end_of_candidates: bool,
    pub signal: Rc<dyn Fn(SignalOut)>,
    /// Both channels open.
    pub on_channels: Rc<dyn Fn(ChannelPair, PathKind)>,
    /// No direct or TURN path in time, or the connection failed.
    pub on_failed: Rc<dyn Fn(Failed)>,
}

struct Direct {
    pc: RtcPeerConnection,
    u: Rc<DataChannelAdapter>,
    r: Rc<DataChannelAdapter>,
    opts: DirectConnectionOptions,
    /// Candidates waiting for the remote description.
    pending: RefCell<Vec<IceCandidateLike>>,
    remote_set: Cell<bool>,
    open: Cell<u8>,
    done: Cell<bool>,
    timer: RefCell<Option<Cancel>>,
    closures: RefCell<Listeners>,
}

/// The direct WebRTC path for one host and member pair.
pub struct DirectConnection(Rc<Direct>);

fn set(object: &JsValue, key: &str, value: &str) {
    // Setting a property on a plain object does not fail.
    let _ = Reflect::set(object, &key.into(), &value.into());
}

fn text_of(object: &JsValue, key: &str) -> Option<String> {
    Reflect::get(object, &key.into()).ok()?.as_string()
}

fn connection(servers: &[IceServerConfig], relay_only: bool) -> Result<RtcPeerConnection, JsValue> {
    let list = Array::new();
    for s in servers {
        let server = RtcIceServer::new();
        let urls: Array = s.urls.list().iter().map(|u| JsValue::from_str(u)).collect();
        server.set_urls(&urls);
        if let Some(username) = &s.username {
            server.set_username(username);
        }
        if let Some(credential) = &s.credential {
            server.set_credential(credential);
        }
        list.push(&server);
    }
    let config = RtcConfiguration::new();
    config.set_ice_servers(&list);
    config.set_ice_transport_policy(if relay_only { RtcIceTransportPolicy::Relay } else { RtcIceTransportPolicy::All });
    RtcPeerConnection::new_with_configuration(&config)
}

impl DirectConnection {
    /// An error when the browser will not make a connection at all.
    pub fn new(opts: DirectConnectionOptions) -> Result<Self, JsValue> {
        let pc = connection(&opts.ice_servers, opts.hooks.relay_only)?;
        let unreliable = RtcDataChannelInit::new();
        unreliable.set_ordered(false);
        unreliable.set_max_retransmits(0);
        unreliable.set_negotiated(true);
        unreliable.set_id(0);
        let reliable = RtcDataChannelInit::new();
        reliable.set_ordered(true);
        reliable.set_negotiated(true);
        reliable.set_id(1);
        let u = DataChannelAdapter::new(pc.create_data_channel_with_data_channel_dict("unreliable", &unreliable));
        let r = DataChannelAdapter::new(pc.create_data_channel_with_data_channel_dict("reliable", &reliable));
        let direct = Rc::new(Direct {
            pc,
            u,
            r,
            opts,
            pending: RefCell::default(),
            remote_set: Cell::new(false),
            open: Cell::new(0),
            done: Cell::new(false),
            timer: RefCell::default(),
            closures: RefCell::default(),
        });
        Direct::listen(&direct);
        if direct.opts.role == Role::Host {
            let direct = direct.clone();
            spawn_local(async move {
                if direct.describe(SdpType::Offer).await.is_err() {
                    direct.fail(Failed::Failed);
                }
            });
        }
        Ok(Self(direct))
    }

    /// A signal from the other side (already schema-checked).
    pub fn handle(&self, signal: PeerSignalIn) {
        let direct = &self.0;
        if let Some(description) = signal.description {
            let direct = direct.clone();
            spawn_local(async move {
                // A bad signal: the timeout decides.
                let _ = direct.on_description(description).await;
            });
        } else if let Some(Some(candidate)) = signal.candidate {
            if direct.remote_set.get() {
                let added = direct.add_candidate(&candidate);
                spawn_local(async move {
                    let _ = JsFuture::from(added).await;
                });
            } else {
                direct.pending.borrow_mut().push(candidate);
            }
        }
    }

    /// Closes the peer connection (the relay took over, or the session ended).
    pub fn close(&self) {
        let direct = &self.0;
        direct.done.set(true);
        direct.stop_timer();
        direct.pc.set_onicecandidate(None);
        direct.pc.set_onconnectionstatechange(None);
        direct.pc.close();
    }
}

impl Drop for Direct {
    fn drop(&mut self) {
        self.pc.set_onicecandidate(None);
        self.pc.set_onconnectionstatechange(None);
        self.stop_timer();
    }
}

impl Direct {
    fn listen(this: &Rc<Self>) {
        for channel in [&this.u, &this.r] {
            let weak = Rc::downgrade(this);
            channel.set_on_open(Some(Rc::new(move || {
                if let Some(direct) = weak.upgrade() {
                    Self::channel_opened(&direct);
                }
            })));
        }
        let on = |f: fn(&Self, JsValue)| {
            let weak = Rc::downgrade(this);
            Closure::<dyn FnMut(JsValue)>::new(move |event| {
                if let Some(direct) = weak.upgrade() {
                    f(&direct, event);
                }
            })
        };
        let ice = on(Self::local_candidate);
        let state = on(|direct, _| {
            if direct.pc.connection_state() == RtcPeerConnectionState::Failed {
                direct.fail(Failed::Failed);
            }
        });
        this.pc.set_onicecandidate(Some(ice.as_ref().unchecked_ref()));
        this.pc.set_onconnectionstatechange(Some(state.as_ref().unchecked_ref()));
        *this.closures.borrow_mut() = vec![ice, state];

        let wait = this.opts.hooks.direct_timeout_ms.unwrap_or(if has_turn(&this.opts.ice_servers) {
            TURN_TIMEOUT_MS
        } else {
            DIRECT_TIMEOUT_MS
        });
        let weak = Rc::downgrade(this);
        let timer = RealScheduler.after(
            wait,
            Box::new(move || {
                if let Some(direct) = weak.upgrade() {
                    direct.fail(Failed::Timeout);
                }
            }),
        );
        *this.timer.borrow_mut() = Some(timer);
    }

    fn stop_timer(&self) {
        let timer = self.timer.borrow_mut().take();
        if let Some(cancel) = timer {
            cancel();
        }
    }

    fn fail(&self, why: Failed) {
        if self.done.replace(true) {
            return;
        }
        self.stop_timer();
        (self.opts.on_failed)(why);
    }

    fn channel_opened(this: &Rc<Self>) {
        this.open.set(this.open.get().saturating_add(1));
        if this.open.get() != 2 || this.done.replace(true) {
            return;
        }
        this.stop_timer();
        // The label from the selected pair; the stats answer within a frame or two, and 500 ms is the limit.
        let pair = ChannelPair { unreliable: this.u.clone(), reliable: this.r.clone() };
        let on_channels = this.opts.on_channels.clone();
        let once = Rc::new(RefCell::new(Some((pair, on_channels))));
        let hand_over = |once: HandOver, kind| {
            let taken = once.borrow_mut().take();
            if let Some((pair, on_channels)) = taken {
                on_channels(pair, kind);
            }
        };
        let late = once.clone();
        drop(RealScheduler.after(500.0, Box::new(move || hand_over(late, PathKind::Direct))));
        let pc = this.pc.clone();
        spawn_local(async move {
            let kind = if through_turn(&pc).await { PathKind::Turn } else { PathKind::Direct };
            hand_over(once, kind);
        });
    }

    fn local_candidate(&self, event: JsValue) {
        let candidate = event.unchecked_into::<RtcPeerConnectionIceEvent>().candidate();
        if candidate.is_some() && self.opts.hooks.block_candidates {
            return;
        }
        if candidate.is_none() && !self.opts.end_of_candidates {
            return;
        }
        let candidate = candidate.map(|c| IceCandidateLike {
            candidate: c.candidate(),
            sdp_mid: c.sdp_mid(),
            sdp_m_line_index: c.sdp_m_line_index(),
            username_fragment: text_of(&c, "usernameFragment"),
        });
        (self.opts.signal)(SignalOut { description: None, candidate: Some(candidate) });
    }

    fn add_candidate(&self, c: &IceCandidateLike) -> Promise {
        let init = RtcIceCandidateInit::new(&c.candidate);
        init.set_sdp_mid(c.sdp_mid.as_deref());
        init.set_sdp_m_line_index(c.sdp_m_line_index);
        if let Some(fragment) = &c.username_fragment {
            set(&init, "usernameFragment", fragment);
        }
        self.pc.add_ice_candidate_with_opt_rtc_ice_candidate_init(Some(&init))
    }

    /// Makes the offer or the answer, takes it as our own and signals it.
    async fn describe(&self, kind: SdpType) -> Result<(), JsValue> {
        let make = match kind {
            SdpType::Offer => self.pc.create_offer(),
            SdpType::Answer => self.pc.create_answer(),
        };
        let made = JsFuture::from(make).await?;
        let sdp = text_of(&made, "sdp").unwrap_or_default();
        JsFuture::from(self.pc.set_local_description(&description(kind, &sdp))).await?;
        (self.opts.signal)(SignalOut { description: Some(SessionDescriptionLike { kind, sdp }), candidate: None });
        Ok(())
    }

    async fn on_description(&self, d: SessionDescriptionLike) -> Result<(), JsValue> {
        let wanted = match self.opts.role {
            Role::Host => SdpType::Answer,
            Role::Member => SdpType::Offer,
        };
        if d.kind != wanted {
            return Ok(());
        }
        JsFuture::from(self.pc.set_remote_description(&description(d.kind, &d.sdp))).await?;
        self.remote_set.set(true);
        // One candidate the browser refuses must not stop the rest, or the answer.
        let pending = std::mem::take(&mut *self.pending.borrow_mut());
        for c in &pending {
            let _ = JsFuture::from(self.add_candidate(c)).await;
        }
        if d.kind == SdpType::Offer {
            self.describe(SdpType::Answer).await?;
        }
        Ok(())
    }
}

fn description(kind: SdpType, sdp: &str) -> RtcSessionDescriptionInit {
    let init = RtcSessionDescriptionInit::new(match kind {
        SdpType::Offer => RtcSdpType::Offer,
        SdpType::Answer => RtcSdpType::Answer,
    });
    init.set_sdp(sdp);
    init
}

/// Whether a TURN server carries the selected pair on either side.
async fn through_turn(pc: &RtcPeerConnection) -> bool {
    let Ok(stats) = JsFuture::from(pc.get_stats()).await else {
        return false;
    };
    // A stats report is a map in all but its class.
    let stats: js_sys::Map = stats.unchecked_into();
    let mut selected = None;
    stats.for_each(&mut |s, _| {
        if text_of(&s, "type").as_deref() == Some("transport")
            && let Some(id) = text_of(&s, "selectedCandidatePairId")
        {
            selected = Some(id);
        }
    });
    let entry = |id: Option<String>| -> Option<Object> { stats.get(&JsValue::from_str(&id?)).dyn_into().ok() };
    let Some(pair) = entry(selected) else {
        return false;
    };
    ["localCandidateId", "remoteCandidateId"]
        .iter()
        .any(|side| entry(text_of(&pair, side)).and_then(|c| text_of(&c, "candidateType")).as_deref() == Some("relay"))
}

// ── The connector ───────────────────────────────────────────────────────────────────────────────────────────────────

impl PeerAttempt for DirectConnection {
    fn handle(&self, signal: PeerSignalIn) {
        DirectConnection::handle(self, signal);
    }
    fn close(&self) {
        DirectConnection::close(self);
    }
}

/// An attempt the browser would not make.
struct NoAttempt;

impl PeerAttempt for NoAttempt {
    fn handle(&self, _: PeerSignalIn) {}
    fn close(&self) {}
}

struct WebRtcConnector(P2pTestHooks);

impl PeerConnector for WebRtcConnector {
    fn connect(&self, opts: PeerConnectOptions) -> Rc<dyn PeerAttempt> {
        let on_failed = opts.on_failed.clone();
        let made = DirectConnection::new(DirectConnectionOptions {
            role: opts.role,
            ice_servers: self.0.ice_servers.clone().unwrap_or(opts.ice),
            hooks: self.0.clone(),
            end_of_candidates: false,
            signal: opts.signal,
            on_channels: opts.on_channels,
            on_failed: opts.on_failed,
        });
        match made {
            Ok(connection) => Rc::new(connection),
            Err(_) => {
                RealScheduler.soon(Box::new(move || on_failed(Failed::Failed)));
                Rc::new(NoAttempt)
            }
        }
    }
}

/// The browser's [`PeerConnector`]: one [`DirectConnection`] per host and member pair.
pub fn webrtc_connector(hooks: P2pTestHooks) -> Rc<dyn PeerConnector> {
    Rc::new(WebRtcConnector(hooks))
}
