//! "How to say your name" on /settings/profile (`PronunciationRecorder.tsx`): up to five seconds, sent as soon as it
//! stops. The microphone is let go on every way out.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobEvent, BlobPropertyBag, Element, FormData, MediaRecorder, MediaStream, MediaStreamConstraints,
    MediaStreamTrack,
};

use super::api;
use super::dom::{find, set_attr};
use super::listen;
use crate::i18n::use_t;
use crate::islands::toast;

/// `PRONUNCIATION_MAX_MS`.
const MOST_MS: f64 = 5000.0;

struct Recording {
    recorder: MediaRecorder,
    stream: MediaStream,
    tick: IntervalHandle,
    _data: Closure<dyn FnMut(BlobEvent)>,
    _stopped: Closure<dyn FnMut()>,
}

thread_local! {
    static HOLDER: RefCell<Option<Element>> = const { RefCell::new(None) };
    static RECORDING: RefCell<Option<Recording>> = const { RefCell::new(None) };
    /// From the press until the microphone answers, so that a second press opens no second one.
    static STARTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PLAYING: RefCell<Option<web_sys::HtmlAudioElement>> = const { RefCell::new(None) };
}

fn quiet(stream: &MediaStream) {
    for track in stream.get_tracks().iter() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

/// Ends a recording without keeping it.
fn cancel() {
    if let Some(recording) = RECORDING.take() {
        recording.tick.clear();
        recording.recorder.set_onstop(None);
        let _ = recording.recorder.stop();
        quiet(&recording.stream);
    }
    if let Some(audio) = PLAYING.take() {
        let _ = audio.pause();
    }
}

pub fn attach(root: &Element) {
    HOLDER.set(find(root, "[data-voice]"));
    listen(&window(), "pagehide", false, |_| cancel());
}

fn shown(holder: &Element, recording: bool) {
    let has = holder.get_attribute("data-url").is_some_and(|u| !u.is_empty());
    for (act, hidden) in
        [("record", recording), ("stop", !recording), ("play", recording || !has), ("remove", recording || !has)]
    {
        if let Some(button) = find::<Element>(holder, &["[data-voice-act=", act, "]"].concat()) {
            set_attr(&button, "hidden", hidden.then_some(""));
        }
    }
    let t = use_t("f-profile-plus");
    if let Some(word) = find::<Element>(holder, "[data-record-word]") {
        word.set_text_content(Some(if has {
            t.s("pron-rerecord", "Record again")
        } else {
            t.s("pron-record", "Record (5 s)")
        }));
    }
}

fn busy(holder: &Element, on: bool) {
    for act in ["record", "remove"] {
        if let Some(button) = find::<Element>(holder, &["[data-voice-act=", act, "]"].concat()) {
            set_attr(&button, "disabled", on.then_some(""));
        }
    }
}

fn elapsed(holder: &Element, ms: f64) {
    let Some(word) = find::<Element>(holder, "[data-stop-word]") else { return };
    let tenths = (ms / 100.0).floor() as u32;
    let seconds = [(tenths / 10).to_string(), ".".to_owned(), (tenths % 10).to_string()].concat();
    let max = (MOST_MS / 1000.0) as u32;
    let words = use_t("f-profile-plus").with(
        "pron-stop",
        "Stop ({{seconds}} / {{max}} s)",
        &[("seconds", &seconds), ("max", &max)],
    );
    word.set_text_content(Some(&words));
}

pub fn pressed(button: &Element) {
    let Some(holder) = HOLDER.with_borrow(Clone::clone) else { return };
    match button.get_attribute("data-voice-act").as_deref() {
        Some("record") => start(holder),
        Some("stop") => stop(),
        Some("play") => play(&holder),
        Some("remove") => remove(holder),
        _ => {}
    }
}

fn play(holder: &Element) {
    let Some(url) = holder.get_attribute("data-url") else { return };
    if let Some(old) = PLAYING.take() {
        let _ = old.pause();
    }
    if let Ok(audio) = web_sys::HtmlAudioElement::new_with_src(&url) {
        if let Ok(promise) = audio.play() {
            spawn_local(async move {
                let _ = JsFuture::from(promise).await;
            });
        }
        PLAYING.set(Some(audio));
    }
}

fn start(holder: Element) {
    if STARTING.get() || RECORDING.with_borrow(Option::is_some) {
        return;
    }
    let t = use_t("f-profile-plus");
    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&JsValue::TRUE);
    let asked = window().navigator().media_devices().and_then(|d| d.get_user_media_with_constraints(&constraints));
    let Ok(promise) = asked else {
        toast::error(t.s("pron-unsupported", "This browser can't record audio.").to_owned());
        return;
    };
    STARTING.set(true);
    busy(&holder, true);
    spawn_local(async move {
        let answer = JsFuture::from(promise).await;
        STARTING.set(false);
        busy(&holder, false);
        let stream: MediaStream = match answer {
            Ok(stream) => stream.unchecked_into(),
            Err(error) => {
                let name = super::field(&error, "name").as_string().unwrap_or_default();
                let words = if name == "NotAllowedError" || name == "SecurityError" {
                    t.s("pron-denied", "Allow microphone access to record.")
                } else {
                    t.s("pron-unsupported", "This browser can't record audio.")
                };
                toast::error(words.to_owned());
                return;
            }
        };
        // The page was left while the browser asked.
        if !holder.is_connected() {
            quiet(&stream);
            return;
        }
        let parts: Rc<RefCell<Vec<Blob>>> = Rc::default();
        let started = js_sys::Date::now();
        let Ok(recorder) = MediaRecorder::new_with_media_stream(&stream) else {
            quiet(&stream);
            toast::error(t.s("pron-unsupported", "This browser can't record audio.").to_owned());
            return;
        };
        let kept = parts.clone();
        let data = Closure::<dyn FnMut(BlobEvent)>::new(move |event: BlobEvent| {
            if let Some(blob) = event.data() {
                kept.borrow_mut().push(blob);
            }
        });
        let (held, kept) = (holder.clone(), parts.clone());
        // Some browsers name the container only once it has recorded.
        let said = recorder.clone();
        let stopped = Closure::<dyn FnMut()>::new(move || {
            let mime = Some(said.mime_type()).filter(|m| !m.is_empty()).unwrap_or_else(|| "audio/webm".to_owned());
            let ms = (js_sys::Date::now() - started).min(MOST_MS);
            let list = js_sys::Array::new();
            for blob in kept.borrow().iter() {
                list.push(blob);
            }
            let options = BlobPropertyBag::new();
            options.set_type(&mime);
            if let Ok(clip) = Blob::new_with_blob_sequence_and_options(&list, &options) {
                upload(held.clone(), clip, ms);
            }
        });
        recorder.set_ondataavailable(Some(data.as_ref().unchecked_ref()));
        recorder.set_onstop(Some(stopped.as_ref().unchecked_ref()));
        if recorder.start().is_err() {
            quiet(&stream);
            toast::error(t.s("pron-error", "Recording failed. Try again.").to_owned());
            return;
        }
        let counted = holder.clone();
        let tick = set_interval_with_handle(
            move || {
                let ms = js_sys::Date::now() - started;
                if ms >= MOST_MS {
                    stop();
                } else {
                    elapsed(&counted, ms);
                }
            },
            Duration::from_millis(100),
        );
        let Ok(tick) = tick else {
            quiet(&stream);
            return;
        };
        RECORDING.set(Some(Recording { recorder, stream, tick, _data: data, _stopped: stopped }));
        elapsed(&holder, 0.0);
        shown(&holder, true);
        if let Some(button) = find::<Element>(&holder, "[data-voice-act=stop]") {
            super::dom::focus(&button);
        }
    });
}

fn stop() {
    let Some(recording) = RECORDING.take() else { return };
    recording.tick.clear();
    let _ = recording.recorder.stop();
    quiet(&recording.stream);
    if let Some(holder) = HOLDER.with_borrow(Clone::clone) {
        shown(&holder, false);
    }
    // The last of the sound is still to come: the recording is kept until then.
    set_timeout(move || drop(recording), Duration::from_secs(5));
}

fn upload(holder: Element, clip: Blob, ms: f64) {
    let Ok(data) = FormData::new() else { return };
    let _ = data.append_with_blob_and_filename("audio", &clip, "pronunciation");
    let _ = data.append_with_str("durationMs", &(ms.round() as u32).to_string());
    busy(&holder, true);
    spawn_local(async move {
        let t = use_t("f-profile-plus");
        let failed = t.s("pron-failed", "Couldn't save that recording");
        match api::raw("POST", "/api/profile/pronunciation", Some(JsValue::from(data)), &[], None).await {
            Ok(said) if said.ok() => {
                set_attr(&holder, "data-url", said.body["pronunciationUrl"].as_str());
                toast::success(t.s("pron-saved", "Pronunciation saved").to_owned());
            }
            Ok(said) => {
                toast::error(said.body["error"].as_str().unwrap_or(failed).to_owned());
            }
            Err(_) => {
                toast::error(failed.to_owned());
            }
        }
        busy(&holder, false);
        shown(&holder, false);
        if let Some(button) = find::<Element>(&holder, "[data-voice-act=record]") {
            super::dom::focus(&button);
        }
    });
}

fn remove(holder: Element) {
    busy(&holder, true);
    spawn_local(async move {
        // Not removed: the clip stays and the button is usable again.
        if api::act::<Value>("DELETE", "/api/profile/pronunciation").await.is_ok() {
            set_attr(&holder, "data-url", None);
            toast::success(use_t("f-profile-plus").s("pron-removed", "Pronunciation removed").to_owned());
        }
        busy(&holder, false);
        shown(&holder, false);
    });
}
