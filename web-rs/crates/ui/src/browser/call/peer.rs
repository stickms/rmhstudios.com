//! The browser half of a call (`lib/call/peer.ts`): microphone in, `RTCPeerConnection`, their audio out. The caller
//! always makes the offer, so there is no glare to negotiate.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Event, HtmlAudioElement, MediaStream, MediaStreamTrack, RtcPeerConnection};

use crate::browser::dom::{Listener, on};
use crate::browser::field;

pub enum Signal {
    /// An offer or answer to send to the other side.
    Description(Value),
    Candidate(Value),
    Connected,
    /// The audio stopped; it may come back by itself.
    Dropped,
    /// It will not recover (`disconnected` often does, on mobile networks).
    Failed,
}

pub fn js(value: &Value) -> JsValue {
    js_sys::JSON::parse(&value.to_string()).unwrap_or(JsValue::NULL)
}

pub fn value(js: &JsValue) -> Value {
    let text = js_sys::JSON::stringify(js).ok().and_then(|s| s.as_string());
    text.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null)
}

pub fn supported() -> bool {
    field(&window(), "RTCPeerConnection").is_function()
        && window().navigator().media_devices().is_ok_and(|d| field(&d, "getUserMedia").is_function())
}

/// The microphone, tuned for speech.
pub async fn microphone() -> Result<MediaStream, JsValue> {
    let constraints = js(&json!({
        "audio": { "echoCancellation": true, "noiseSuppression": true, "autoGainControl": true, "channelCount": 1 },
        "video": false,
    }));
    let devices = window().navigator().media_devices()?;
    let promise = devices.get_user_media_with_constraints(constraints.unchecked_ref())?;
    Ok(JsFuture::from(promise).await?.unchecked_into())
}

pub fn tracks(stream: &MediaStream) -> Vec<MediaStreamTrack> {
    stream.get_tracks().iter().map(JsCast::unchecked_into).collect()
}

pub struct Peer {
    ice: Value,
    tell: Rc<dyn Fn(Signal)>,
    pc: RefCell<Option<(RtcPeerConnection, Vec<Listener>)>>,
    stream: RefCell<Option<MediaStream>>,
    audio: RefCell<Option<HtmlAudioElement>>,
    /// Candidates that came before the description they belong to, as trickle ICE has it.
    pending: RefCell<Vec<Value>>,
    muted: Cell<bool>,
    /// The microphone is another's (a group's, shared by its connections), so closing does not stop it.
    shared: Cell<bool>,
    closed: Cell<bool>,
}

impl Peer {
    pub fn new(ice: Value, tell: impl Fn(Signal) + 'static) -> Rc<Self> {
        Rc::new(Self {
            ice,
            tell: Rc::new(tell),
            pc: RefCell::default(),
            stream: RefCell::default(),
            audio: RefCell::default(),
            pending: RefCell::default(),
            muted: Cell::new(false),
            shared: Cell::new(false),
            closed: Cell::new(false),
        })
    }

    /// Asked when the callee presses Accept, not while it rings.
    pub async fn open_microphone(&self) -> Result<(), JsValue> {
        if self.stream.borrow().is_some() {
            return Ok(());
        }
        let stream = microphone().await?;
        // Hung up while the browser was asking: the microphone is let go at once.
        if self.closed.get() {
            tracks(&stream).iter().for_each(MediaStreamTrack::stop);
            return Ok(());
        }
        *self.stream.borrow_mut() = Some(stream);
        self.set_muted(self.muted.get());
        Ok(())
    }

    /// Sends this microphone, which stays its owner's.
    pub fn share(&self, stream: MediaStream) {
        self.shared.set(true);
        *self.stream.borrow_mut() = Some(stream);
    }

    /// What they send, once it has come.
    pub fn remote(&self) -> Option<MediaStream> {
        self.audio.borrow().as_ref()?.src_object()
    }

    pub fn current(&self) -> Option<RtcPeerConnection> {
        self.pc.borrow().as_ref().map(|(pc, _)| pc.clone())
    }

    /// Sends silence, keeping the track: stopping it would renegotiate, and they would hear a drop.
    pub fn set_muted(&self, muted: bool) {
        self.muted.set(muted);
        if let Some(stream) = &*self.stream.borrow() {
            tracks(stream).iter().for_each(|t| t.set_enabled(!muted));
        }
    }

    fn connection(self: &Rc<Self>) -> Result<RtcPeerConnection, JsValue> {
        if let Some((pc, _)) = &*self.pc.borrow() {
            return Ok(pc.clone());
        }
        if self.closed.get() {
            return Err(JsValue::NULL);
        }
        let configuration = js(&json!({
            "iceServers": self.ice,
            "iceCandidatePoolSize": 1,
            "bundlePolicy": "max-bundle",
            "rtcpMuxPolicy": "require",
        }));
        let pc = RtcPeerConnection::new_with_configuration(configuration.unchecked_ref())?;
        if let Some(stream) = &*self.stream.borrow() {
            tracks(stream).iter().for_each(|track| drop(pc.add_track_0(track, stream)));
        }
        let tell = self.tell.clone();
        let candidate = on(&pc, "icecandidate", move |event: Event| {
            let candidate = field(&event, "candidate");
            if candidate.is_object() {
                tell(Signal::Candidate(value(&candidate)));
            }
        });
        let peer = Rc::downgrade(self);
        let track = on(&pc, "track", move |event: Event| {
            let stream = js_sys::Array::from(&field(&event, "streams")).get(0);
            if let Some(peer) = peer.upgrade()
                && stream.is_object()
            {
                peer.play(stream.unchecked_ref());
            }
        });
        let tell = self.tell.clone();
        let watched = pc.clone();
        let state = on(&pc, "connectionstatechange", move |_| {
            match field(&watched, "connectionState").as_string().as_deref() {
                Some("connected") => tell(Signal::Connected),
                Some("failed") => tell(Signal::Failed),
                Some("disconnected") => tell(Signal::Dropped),
                _ => {}
            }
        });
        *self.pc.borrow_mut() = Some((pc.clone(), vec![candidate, track, state]));
        Ok(pc)
    }

    /// Through an element in no document: a page's own never touches it.
    fn play(&self, stream: &MediaStream) {
        let mut audio = self.audio.borrow_mut();
        if audio.is_none() {
            *audio = HtmlAudioElement::new().ok();
        }
        let Some(audio) = &*audio else { return };
        audio.set_autoplay(true);
        audio.set_src_object(Some(stream));
        // The press that answered covers autoplay; a refusal must not end the call.
        if let Ok(playing) = audio.play() {
            leptos::task::spawn_local(async move {
                let _ = JsFuture::from(playing).await;
            });
        }
    }

    async fn describe(&self, pc: &RtcPeerConnection, made: js_sys::Promise) -> Result<(), JsValue> {
        let description = JsFuture::from(made).await?;
        JsFuture::from(pc.set_local_description(description.unchecked_ref())).await?;
        (self.tell)(Signal::Description(value(&description)));
        Ok(())
    }

    /// The caller's side.
    pub async fn offer(self: &Rc<Self>) -> Result<(), JsValue> {
        let pc = self.connection()?;
        self.describe(&pc, pc.create_offer()).await
    }

    /// A new offer that looks for a new path (an ICE restart).
    pub async fn restart(self: &Rc<Self>, ice: Value) -> Result<(), JsValue> {
        let pc = self.connection()?;
        // Relay credentials are short-lived: a long call restarts with new ones.
        self.set_ice(ice);
        let restart = field(&pc, "restartIce").unchecked_into::<js_sys::Function>();
        restart.call0(&pc)?;
        self.describe(&pc, pc.create_offer()).await
    }

    /// New relay servers for the connection as it stands.
    pub fn set_ice(&self, ice: Value) {
        let Some(pc) = self.current() else { return };
        let set = field(&pc, "setConfiguration").unchecked_into::<js_sys::Function>();
        let _ = set.call1(&pc, &js(&json!({ "iceServers": ice, "bundlePolicy": "max-bundle" })));
    }

    /// Their offer or answer; an offer is answered.
    pub async fn accept(self: &Rc<Self>, description: Value) -> Result<(), JsValue> {
        let pc = self.connection()?;
        JsFuture::from(pc.set_remote_description(js(&description).unchecked_ref())).await?;
        for candidate in self.pending.take() {
            self.add(&pc, &candidate).await;
        }
        if description["type"] == "offer" {
            self.describe(&pc, pc.create_answer()).await?;
        }
        Ok(())
    }

    pub async fn candidate(&self, candidate: Value) {
        let pc = self.pc.borrow().as_ref().map(|(pc, _)| pc.clone());
        match pc {
            Some(pc) if field(&pc, "remoteDescription").is_object() => self.add(&pc, &candidate).await,
            _ => self.pending.borrow_mut().push(candidate),
        }
    }

    async fn add(&self, pc: &RtcPeerConnection, candidate: &Value) {
        // A stale or malformed one is not fatal.
        let added = pc.add_ice_candidate_with_opt_rtc_ice_candidate_init(Some(js(candidate).unchecked_ref()));
        let _ = JsFuture::from(added).await;
    }

    /// Releases the microphone (the browser's recording mark goes with it), the connection and the audio.
    pub fn close(&self) {
        if self.closed.replace(true) {
            return;
        }
        if let Some(stream) = self.stream.take()
            && !self.shared.get()
        {
            tracks(&stream).iter().for_each(MediaStreamTrack::stop);
        }
        if let Some(audio) = self.audio.take() {
            let _ = audio.pause();
            audio.set_src_object(None);
        }
        if let Some((pc, listeners)) = self.pc.take() {
            drop(listeners);
            pc.close();
        }
        self.pending.take();
    }
}
