//! A card form's sounds (`CardSoundField`, `useCardSoundRecorder`): record for up to fifteen seconds or take a file,
//! upload it, and keep its transcript. The microphone is let go on every way out.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::{IntervalHandle, set_interval_with_handle, window};
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobEvent, BlobPropertyBag, Element, FormData, HtmlAudioElement, HtmlElement, HtmlInputElement,
    MediaRecorder, MediaStream, MediaStreamConstraints, MediaStreamTrack,
};

use super::dom::{self, all, find, set_attr};
use super::{api, listen};
use crate::calc::deck_sound::{self as sounds, Sound};
use crate::i18n::use_t;
use crate::islands::toast;

struct Recording {
    recorder: MediaRecorder,
    stream: MediaStream,
    tick: IntervalHandle,
    field: Element,
}

thread_local! {
    static RECORDING: RefCell<Option<Recording>> = const { RefCell::new(None) };
    /// From the press until the microphone answers.
    static STARTING: Cell<bool> = const { Cell::new(false) };
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn quiet(stream: &MediaStream) {
    for track in stream.get_tracks().iter() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

/// Ends a recording without keeping it.
pub fn cancel() {
    if let Some(recording) = RECORDING.take() {
        recording.tick.clear();
        recording.recorder.set_onstop(None);
        let _ = recording.recorder.stop();
        quiet(&recording.stream);
    }
}

/// Before a form is taken away.
pub fn leaving(form: &Element) {
    let inside = RECORDING.with_borrow(|r| r.as_ref().is_some_and(|r| form.contains(Some(&r.field))));
    if inside {
        cancel();
    }
}

fn can_record() -> bool {
    let devices = window().navigator().media_devices();
    let recorder = super::field(&window(), "MediaRecorder");
    !recorder.is_undefined() && devices.is_ok_and(|d| super::field(&d, "getUserMedia").is_function())
}

/// The record buttons, shown where the browser can record.
pub fn reveal(within: &Element) {
    if !can_record() {
        return;
    }
    for button in all::<Element>(within, "[data-act=record]") {
        set_attr(&button, "hidden", None);
    }
}

fn say(field: &Element, words: &str) {
    if let Some(line) = find::<Element>(field, "[data-sound-status]") {
        line.set_text_content(Some(words));
    }
}

fn enable(field: &Element, act: &str, on: bool) {
    if let Some(button) = find::<Element>(field, &["[data-act=", act, "]"].concat()) {
        set_attr(&button, "disabled", (!on).then_some(""));
    }
}

fn busy(field: &Element, on: bool) {
    for act in ["record", "pick-sound", "drop-sound"] {
        enable(field, act, !on);
    }
}

fn read(field: &Element) -> Option<Sound> {
    let url = attr(field, "data-url");
    if url.is_empty() {
        return None;
    }
    let transcript = find::<HtmlInputElement>(field, "[data-transcript]").map(|i| i.value()).unwrap_or_default();
    Some(Sound { url, duration_ms: attr(field, "data-ms").parse().unwrap_or(0.0), transcript })
}

/// The field drawn again with another sound, or none.
fn put(field: &Element, sound: Option<&Sound>) -> Option<Element> {
    let back = attr(field, "data-sound") == "back";
    let form = field.closest("form").ok().flatten()?;
    let uid = find::<Element>(&form, "[data-occlusion]").map(|h| attr(&h, "data-uid"))?;
    field.set_outer_html(&sounds::field(&uid, back, sound));
    let selector = ["[data-sound=", if back { "back" } else { "front" }, "]"].concat();
    let fresh = find::<Element>(&form, &selector)?;
    reveal(&fresh);
    Some(fresh)
}

/// The form's fields emptied, after its card was added.
pub fn reset(form: &Element) {
    for field in all::<Element>(form, "[data-sound]") {
        put(&field, None);
    }
}

/// The sounds as they are sent, front and back; none where the form offers none. An error, marked, for a sound
/// without its transcript.
pub fn values(form: &Element) -> Result<Option<(Value, Value)>, Element> {
    let kind = attr(form, "data-kind");
    let mut found = [Value::Null, Value::Null];
    let mut offered = false;
    let mut bad = None;
    for (at, side) in ["front", "back"].into_iter().enumerate() {
        let Some(field) = find::<Element>(form, &["[data-sound=", side, "]"].concat()) else { continue };
        offered = true;
        // A cloze or occlusion card's front is made for it: it takes no sound.
        if side == "front" && matches!(kind.as_str(), "cloze" | "occlusion") {
            continue;
        }
        let Some(sound) = read(&field) else { continue };
        let missing = sound.transcript.trim().is_empty();
        if let Some(line) = find::<Element>(&field, "[data-text-error]") {
            set_attr(&line, "hidden", (!missing).then_some(""));
        }
        if let Some(input) = find::<Element>(&field, "[data-transcript]") {
            set_attr(&input, "aria-invalid", missing.then_some("true"));
            if missing && bad.is_none() {
                bad = Some(input);
            }
        }
        found[at] = json!({
            "url": sound.url,
            "transcript": sound.transcript.trim(),
            "durationMs": sound.duration_ms.round() as u32,
        });
    }
    let [front, back] = found;
    match bad {
        Some(input) => Err(input),
        None => Ok(offered.then_some((front, back))),
    }
}

/// A transcript being written takes its "required" line away.
pub fn typed(input: &Element) {
    let filled = input.dyn_ref::<HtmlInputElement>().is_some_and(|i| !i.value().trim().is_empty());
    let Some(field) = input.closest("[data-sound]").ok().flatten().filter(|_| filled) else { return };
    set_attr(input, "aria-invalid", None);
    if let Some(line) = find::<Element>(&field, "[data-text-error]") {
        set_attr(&line, "hidden", Some(""));
    }
}

/// The field's buttons.
pub fn press(pressed: &Element) {
    let Some(field) = pressed.closest("[data-sound]").ok().flatten() else { return };
    match attr(pressed, "data-act").as_str() {
        "record" => start(field),
        "stop-record" => stop(),
        "pick-sound" => {
            if let Some(file) = find::<HtmlElement>(&field, "[data-sound-file]") {
                file.click();
            }
        }
        "drop-sound" => {
            if let Some(fresh) = put(&field, None)
                && let Some(pick) = find::<Element>(&fresh, "[data-act=pick-sound]")
            {
                dom::focus(&pick);
            }
        }
        _ => {}
    }
}

fn recording(field: &Element, on: bool) {
    for (selector, hidden) in [("[data-act=record]", on), ("[data-act=stop-record]", !on), ("[data-clock]", !on)] {
        if let Some(element) = find::<Element>(field, selector) {
            set_attr(&element, "hidden", hidden.then_some(""));
        }
    }
    if let Some(limit) = find::<Element>(field, "[data-limit]") {
        set_attr(&limit, "hidden", on.then_some(""));
    }
    for act in ["pick-sound", "drop-sound"] {
        enable(field, act, !on);
    }
}

fn elapsed(field: &Element, ms: f64) {
    if let Some(clock) = find::<Element>(field, "[data-clock]") {
        clock.set_text_content(Some(&[sounds::clock(ms), " / ".to_owned(), sounds::clock(sounds::MAX_MS)].concat()));
    }
}

fn start(field: Element) {
    if STARTING.get() || RECORDING.with_borrow(Option::is_some) {
        return;
    }
    let t = use_t("card-sound");
    let denied = move |field: &Element| {
        say(field, "");
        toast::error(t.s("mic-denied", "The microphone could not be used."));
    };
    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&JsValue::TRUE);
    let asked = window().navigator().media_devices().and_then(|d| d.get_user_media_with_constraints(&constraints));
    let Ok(promise) = asked else {
        denied(&field);
        return;
    };
    STARTING.set(true);
    say(&field, t.s("status-recording", "Recording"));
    spawn_local(async move {
        let answer = JsFuture::from(promise).await;
        STARTING.set(false);
        let stream: MediaStream = match answer {
            Ok(stream) => stream.unchecked_into(),
            Err(_) => return denied(&field),
        };
        // The form was closed while the browser asked.
        if !field.is_connected() {
            return quiet(&stream);
        }
        let Ok(recorder) = MediaRecorder::new_with_media_stream(&stream) else {
            quiet(&stream);
            return denied(&field);
        };
        let parts: Rc<RefCell<Vec<Blob>>> = Rc::default();
        let started = js_sys::Date::now();
        let kept = parts.clone();
        let data = Closure::<dyn FnMut(BlobEvent)>::new(move |event: BlobEvent| {
            if let Some(blob) = event.data().filter(|b| b.size() > 0.0) {
                kept.borrow_mut().push(blob);
            }
        })
        .into_js_value();
        let (held, said, hold) = (field.clone(), recorder.clone(), stream.clone());
        let stopped = Closure::<dyn FnMut()>::new(move || {
            if let Some(done) = RECORDING.take() {
                done.tick.clear();
            }
            quiet(&hold);
            if !held.is_connected() {
                return;
            }
            recording(&held, false);
            say(&held, use_t("card-sound").s("status-stopped", "Recording stopped"));
            let list = js_sys::Array::new();
            for blob in parts.borrow().iter() {
                list.push(blob);
            }
            let options = BlobPropertyBag::new();
            options.set_type(&said.mime_type());
            let ms = (js_sys::Date::now() - started).min(sounds::MAX_MS);
            if let Ok(clip) = Blob::new_with_blob_sequence_and_options(&list, &options) {
                store(held.clone(), clip, ms);
            }
        })
        .into_js_value();
        recorder.set_ondataavailable(Some(data.unchecked_ref()));
        recorder.set_onstop(Some(stopped.unchecked_ref()));
        if recorder.start().is_err() {
            quiet(&stream);
            return denied(&field);
        }
        let counted = field.clone();
        let tick = set_interval_with_handle(
            move || {
                let ms = js_sys::Date::now() - started;
                if !counted.is_connected() {
                    cancel();
                } else if ms >= sounds::MAX_MS {
                    stop();
                } else {
                    elapsed(&counted, ms);
                }
            },
            Duration::from_millis(250),
        );
        let Ok(tick) = tick else {
            return quiet(&stream);
        };
        recording(&field, true);
        elapsed(&field, 0.0);
        RECORDING.set(Some(Recording { recorder, stream, tick, field: field.clone() }));
        if let Some(button) = find::<Element>(&field, "[data-act=stop-record]") {
            dom::focus(&button);
        }
    });
}

/// The recorder's `stop` event finishes it.
fn stop() {
    let recorder = RECORDING.with_borrow(|r| r.as_ref().map(|r| (r.recorder.clone(), r.tick)));
    if let Some((recorder, tick)) = recorder {
        tick.clear();
        let _ = recorder.stop();
    }
}

fn store(field: Element, clip: Blob, ms: f64) {
    if clip.size() == 0.0 {
        return;
    }
    let t = use_t("card-sound");
    if clip.size() > sounds::MAX_BYTES {
        toast::error(t.s("too-large", "That sound is too large. Keep it under 512 KB."));
        return;
    }
    let Ok(data) = FormData::new() else { return };
    let _ = data.append_with_blob_and_filename("audio", &clip, "sound");
    let _ = data.append_with_str("durationMs", &(ms.round().clamp(1.0, sounds::MAX_MS) as u32).to_string());
    busy(&field, true);
    say(&field, t.s("status-uploading", "Uploading the sound"));
    spawn_local(async move {
        let failed = t.s("upload-failed", "The sound could not be uploaded.");
        let answer = api::raw("POST", "/api/study/card-sound", Some(data.into()), &[], None).await;
        match answer {
            Ok(said) if said.ok() => {
                let Some(url) = said.body["url"].as_str().filter(|_| field.is_connected()) else { return };
                // Replacing keeps the transcript already written.
                let transcript = read(&field).map(|s| s.transcript).unwrap_or_default();
                let duration_ms = said.body["durationMs"].as_f64().unwrap_or(ms);
                if let Some(fresh) = put(&field, Some(&Sound { url: url.to_owned(), duration_ms, transcript })) {
                    say(&fresh, t.s("status-added", "Sound added. Write what it says."));
                    if let Some(input) = find::<Element>(&fresh, "[data-transcript]") {
                        dom::focus(&input);
                    }
                }
            }
            other => {
                busy(&field, false);
                say(&field, "");
                let said = other.ok().and_then(|a| a.body["error"].as_str().map(str::to_owned));
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
            }
        }
    });
}

/// A chosen file: its length is read from the file itself, and the server checks the bytes.
pub fn picked(input: &Element) {
    let Some(input) = input.dyn_ref::<HtmlInputElement>() else { return };
    let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
    let Some(field) = input.closest("[data-sound]").ok().flatten() else { return };
    input.set_value("");
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&file) else { return };
    let Ok(audio) = HtmlAudioElement::new() else { return };
    let done = Rc::new(Cell::new(false));
    for name in ["loadedmetadata", "error"] {
        let (field, file, url, held, done) = (field.clone(), file.clone(), url.clone(), audio.clone(), done.clone());
        listen(&audio, name, false, move |_| {
            if done.replace(true) {
                return;
            }
            let _ = web_sys::Url::revoke_object_url(&url);
            let t = use_t("card-sound");
            if name == "error" {
                toast::error(t.s("unreadable", "That file could not be read as a sound."));
                return;
            }
            let seconds = held.duration();
            // A recording without a length header says Infinity: the longest allowed, and the byte cap bounds it.
            let ms = if seconds.is_finite() { (seconds * 1000.0).round().max(1.0) } else { sounds::MAX_MS };
            if ms > sounds::MAX_MS {
                toast::error(t.s("too-long", "Keep the sound to 15 seconds or less."));
                return;
            }
            store(field.clone(), file.clone().into(), ms);
        });
    }
    audio.set_preload("metadata");
    audio.set_src(&url);
}
