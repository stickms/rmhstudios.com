//! The browser's half of the paths between the players of a room (`lib/shared/p2p/webrtc.ts`): it does what
//! `tf2_net::direct` lists and says what came of it. The two channels are made on both sides with fixed ids.

use std::cell::RefCell;
use std::rc::Rc;
use tf2_net::direct::Event;
use tf2_net::host::ConnId;

type Heard = Rc<RefCell<Vec<(ConnId, Event)>>>;

/// Without a browser the acts are kept, for a test to carry out.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct Rtc {
    pub acts: Vec<(ConnId, tf2_net::direct::Act)>,
    pub heard: Heard,
}

#[cfg(not(target_arch = "wasm32"))]
impl Rtc {
    pub fn carry(&mut self, conn: ConnId, act: tf2_net::direct::Act) {
        self.acts.push((conn, act));
    }
}

#[cfg(target_arch = "wasm32")]
pub use real::Rtc;

impl Rtc {
    /// What the connections have said since the last time.
    pub fn heard(&self) -> Vec<(ConnId, Event)> {
        std::mem::take(&mut self.heard.borrow_mut())
    }
}

#[cfg(target_arch = "wasm32")]
mod real {
    use super::{ConnId, Event, Heard};
    use js_sys::{Array, Object, Promise, Reflect, Uint8Array};
    use std::collections::HashMap;
    use tf2_net::direct::Act;
    use tf2_net::link::{Channel, RELIABLE_LOW_WATER};
    use tf2_net::signal::{Candidate, Description, IceServer};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::{JsFuture, spawn_local};
    use web_sys::{
        RtcConfiguration, RtcDataChannel, RtcDataChannelInit, RtcDataChannelType, RtcIceCandidateInit,
        RtcPeerConnection, RtcPeerConnectionState, RtcSdpType, RtcSessionDescriptionInit,
    };

    /// The goodbyes of a room that is left have this long to go out.
    const LINGER_MS: i32 = 400;

    struct Conn {
        pc: RtcPeerConnection,
        /// The one that may lose what it sends, and the reliable one.
        channels: [RtcDataChannel; 2],
        /// Kept for as long as they may be called.
        _said: Vec<Closure<dyn FnMut(JsValue)>>,
    }

    #[derive(Default)]
    pub struct Rtc {
        conns: HashMap<ConnId, Conn>,
        pub heard: Heard,
    }

    fn get(of: &JsValue, name: &str) -> JsValue {
        Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED)
    }
    fn set(of: &JsValue, name: &str, value: &JsValue) {
        let _ = Reflect::set(of, &name.into(), value);
    }

    fn servers(all: &[IceServer]) -> Array {
        let one = |server: &IceServer| {
            let of = Object::new();
            let urls: Array = server.urls.iter().map(|url| JsValue::from_str(url)).collect();
            set(&of, "urls", &urls);
            for (name, word) in [("username", &server.username), ("credential", &server.credential)] {
                if let Some(word) = word {
                    set(&of, name, &word.as_str().into());
                }
            }
            JsValue::from(of)
        };
        all.iter().map(one).collect()
    }

    /// Makes an offer or an answer, and says it once it is set.
    async fn describe(pc: &RtcPeerConnection, offer: bool) -> Result<String, JsValue> {
        let making: Promise = if offer { pc.create_offer() } else { pc.create_answer() }.unchecked_into();
        let sdp = get(&JsFuture::from(making).await?, "sdp").as_string().unwrap_or_default();
        let of = RtcSessionDescriptionInit::new(if offer { RtcSdpType::Offer } else { RtcSdpType::Answer });
        of.set_sdp(&sdp);
        JsFuture::from(pc.set_local_description(&of)).await?;
        Ok(sdp)
    }

    fn candidate(of: &JsValue) -> Candidate {
        let word = |name| Some(get(of, name).as_string());
        Candidate {
            candidate: get(of, "candidate").as_string().unwrap_or_default(),
            sdp_mid: word("sdpMid"),
            sdp_line: Some(get(of, "sdpMLineIndex").as_f64().map(|n| n as i32)),
            username_fragment: word("usernameFragment"),
        }
    }

    /// Whether a TURN server is between, on either side.
    async fn relayed(pc: &RtcPeerConnection) -> bool {
        let asking: Promise = pc.get_stats().unchecked_into();
        let Ok(stats) = JsFuture::from(asking).await else { return false };
        let stats: js_sys::Map = stats.unchecked_into();
        let mut chosen = JsValue::UNDEFINED;
        stats.for_each(&mut |one, _| {
            let pair = get(&one, "selectedCandidatePairId");
            if get(&one, "type") == "transport" && pair.is_string() {
                chosen = pair;
            }
        });
        let pair = stats.get(&chosen);
        let is_relay = |side| get(&stats.get(&get(&pair, side)), "candidateType") == "relay";
        is_relay("localCandidateId") || is_relay("remoteCandidateId")
    }

    impl Conn {
        fn dial(id: ConnId, all: &[IceServer], heard: &Heard) -> Result<Self, JsValue> {
            let how = RtcConfiguration::new();
            how.set_ice_servers(&servers(all));
            let pc = RtcPeerConnection::new_with_configuration(&how)?;
            let mut said: Vec<Closure<dyn FnMut(JsValue)>> = Vec::new();
            let mut on = |then: Box<dyn Fn(JsValue) -> Option<Event>>| {
                let heard = heard.clone();
                let one = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
                    if let Some(event) = then(event) {
                        heard.borrow_mut().push((id, event));
                    }
                });
                let call = one.as_ref().unchecked_ref::<js_sys::Function>().clone();
                said.push(one);
                call
            };
            let mut channel = |name: &str, number: u16, which: Channel| {
                let how = RtcDataChannelInit::new();
                how.set_negotiated(true);
                how.set_id(number);
                how.set_ordered(which == Channel::Reliable);
                if which == Channel::Unreliable {
                    how.set_max_retransmits(0);
                }
                let made = pc.create_data_channel_with_data_channel_dict(name, &how);
                made.set_binary_type(RtcDataChannelType::Arraybuffer);
                made.set_buffered_amount_low_threshold(RELIABLE_LOW_WATER as u32);
                made.set_onopen(Some(&on(Box::new(move |_| Some(Event::Opened(which))))));
                made.set_onclose(Some(&on(Box::new(move |_| Some(Event::Closed(which))))));
                made.set_onmessage(Some(&on(Box::new(move |event| {
                    let data = get(&event, "data").dyn_into::<js_sys::ArrayBuffer>().ok()?;
                    Some(Event::Message(which, Uint8Array::new(&data).to_vec()))
                }))));
                if which == Channel::Reliable {
                    made.set_onbufferedamountlow(Some(&on(Box::new(|_| Some(Event::Drained)))));
                }
                made
            };
            let channels = [channel("unreliable", 0, Channel::Unreliable), channel("reliable", 1, Channel::Reliable)];
            pc.set_onicecandidate(Some(&on(Box::new(|event| {
                let one = get(&event, "candidate");
                Some(Event::Gathered(one.is_object().then(|| candidate(&one))))
            }))));
            let state = pc.clone();
            pc.set_onconnectionstatechange(Some(&on(Box::new(move |_| {
                (state.connection_state() == RtcPeerConnectionState::Failed).then_some(Event::Failed)
            }))));
            Ok(Self { pc, channels, _said: said })
        }

        fn close(&self) {
            for channel in &self.channels {
                channel.set_onopen(None);
                channel.set_onclose(None);
                channel.set_onmessage(None);
                channel.set_onbufferedamountlow(None);
            }
            self.pc.set_onicecandidate(None);
            self.pc.set_onconnectionstatechange(None);
            self.pc.close();
        }
    }

    impl Rtc {
        /// Runs beside the page, and says its event when it is done.
        fn later(&self, id: ConnId, what: impl Future<Output = Option<Event>> + 'static) {
            let heard = self.heard.clone();
            spawn_local(async move {
                if let Some(event) = what.await {
                    heard.borrow_mut().push((id, event));
                }
            });
        }

        fn describe(&self, id: ConnId, offer: bool) {
            let Some(conn) = self.conns.get(&id) else { return };
            let pc = conn.pc.clone();
            self.later(id, async move {
                match describe(&pc, offer).await {
                    Ok(sdp) => Some(Event::Described(sdp)),
                    // Without an answer the clock decides, as after a bad signal.
                    Err(_) => offer.then_some(Event::Failed),
                }
            });
        }

        pub fn carry(&mut self, id: ConnId, act: Act) {
            if let Act::Dial { servers, offer } = act {
                match Conn::dial(id, &servers, &self.heard) {
                    Ok(conn) => {
                        if let Some(old) = self.conns.insert(id, conn) {
                            old.close();
                        }
                        if offer {
                            self.describe(id, true);
                        }
                    }
                    Err(_) => self.heard.borrow_mut().push((id, Event::Failed)),
                }
                return;
            }
            let Some(conn) = self.conns.get(&id) else { return };
            match act {
                Act::Dial { .. } => {}
                Act::Remote(kind, sdp) => {
                    let kind = if kind == Description::Offer { RtcSdpType::Offer } else { RtcSdpType::Answer };
                    let of = RtcSessionDescriptionInit::new(kind);
                    of.set_sdp(&sdp);
                    let set = conn.pc.set_remote_description(&of);
                    self.later(id, async move { JsFuture::from(set).await.is_ok().then_some(Event::RemoteSet) });
                }
                Act::Candidate(one) => {
                    let of = RtcIceCandidateInit::new(&one.candidate);
                    of.set_sdp_mid(one.sdp_mid.flatten().as_deref());
                    of.set_sdp_m_line_index(one.sdp_line.flatten().map(|n| n as u16));
                    if let Some(word) = one.username_fragment.flatten() {
                        set(&of, "usernameFragment", &word.into());
                    }
                    let add = conn.pc.add_ice_candidate_with_opt_rtc_ice_candidate_init(Some(&of));
                    // One that the browser refuses does not stop the rest.
                    self.later(id, async move {
                        let _ = JsFuture::from(add).await;
                        None
                    });
                }
                Act::Answer => self.describe(id, false),
                Act::AskKind => {
                    let pc = conn.pc.clone();
                    self.later(id, async move { Some(Event::Kind { relayed: relayed(&pc).await }) });
                }
                Act::Send(which, data) => {
                    let channel = &conn.channels[usize::from(which == Channel::Reliable)];
                    // One that is closing says so by itself.
                    let _ = channel.send_with_u8_array(&data);
                    let left = channel.buffered_amount() as usize;
                    self.heard.borrow_mut().push((id, Event::Buffered(which, left)));
                }
                Act::CloseChannels => conn.channels.iter().for_each(RtcDataChannel::close),
                Act::Close => {
                    conn.close();
                    self.conns.remove(&id);
                }
            }
        }
    }

    impl Drop for Rtc {
        fn drop(&mut self) {
            let conns = std::mem::take(&mut self.conns);
            if conns.is_empty() {
                return;
            }
            let close = Closure::once_into_js(move || conns.values().for_each(Conn::close));
            if let Some(window) = web_sys::window() {
                let close = close.unchecked_ref();
                let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(close, LINGER_MS);
            }
        }
    }
}
