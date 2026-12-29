//! A voice note: record, listen back, send. The microphone is let go as soon as the recording stops.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::{TimeoutHandle, set_timeout_with_handle};
use leptos::task::spawn_local;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobEvent, BlobPropertyBag, FormData, MediaRecorder, MediaStream, MediaStreamConstraints, MediaStreamTrack,
};

use super::{Held, find, refresh, set_attr};
use crate::browser::dom::esc;
use crate::browser::{api, window};
use crate::icons::{Icon, markup};
use crate::islands::toast;

/// The server refuses longer.
const LONGEST: Duration = Duration::from_secs(5 * 60);

type Parts = Rc<RefCell<Vec<Blob>>>;
/// The recording, how long it ran and an address to play it by.
type Note = (Blob, f64, String);
type Data = Closure<dyn FnMut(BlobEvent)>;
type Stopped = Closure<dyn FnMut()>;

pub struct Recording {
    recorder: Option<MediaRecorder>,
    stream: MediaStream,
    parts: Parts,
    started: f64,
    /// Set once stopped.
    note: Option<Note>,
    limit: Option<TimeoutHandle>,
    _heard: (Data, Stopped),
}

fn quiet(stream: &MediaStream) {
    for track in stream.get_tracks().iter() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

fn panel(talk: &Held, html: &str) {
    if let Some(line) = talk.within(".talk-context") {
        line.set_inner_html(html);
        set_attr(&line, "hidden", html.is_empty().then_some(""));
    }
    if let Some(field) = talk.field() {
        set_attr(&field, "hidden", (!html.is_empty()).then_some(""));
    }
}

fn button(act: &str, icon: Icon, label: &str) -> String {
    [
        "<button type=\"button\" class=\"talk-again\" data-act=\"",
        act,
        "\">",
        &markup(icon, "size-4"),
        "<span>",
        &esc(label),
        "</span></button>",
    ]
    .concat()
}

pub fn start(talk: &Held) {
    if talk.state.borrow().recording.is_some() {
        return;
    }
    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&JsValue::TRUE);
    let asked = window().navigator().media_devices().and_then(|d| d.get_user_media_with_constraints(&constraints));
    let talk = talk.clone();
    spawn_local(async move {
        let stream = match asked {
            Ok(promise) => JsFuture::from(promise).await.ok().map(JsCast::unchecked_into::<MediaStream>),
            Err(_) => None,
        };
        let Some(stream) = stream else {
            toast::error(talk.word("mic-denied"));
            return;
        };
        let Ok(recorder) = MediaRecorder::new_with_media_stream(&stream) else {
            quiet(&stream);
            toast::error(talk.word("mic-denied"));
            return;
        };
        let parts: Parts = Rc::default();
        let kept = parts.clone();
        let data = Closure::new(move |event: BlobEvent| {
            if let Some(blob) = event.data() {
                kept.borrow_mut().push(blob);
            }
        });
        let held = talk.clone();
        let stopped = Closure::new(move || ready(&held));
        recorder.set_ondataavailable(Some(data.as_ref().unchecked_ref()));
        recorder.set_onstop(Some(stopped.as_ref().unchecked_ref()));
        if recorder.start().is_err() {
            quiet(&stream);
            return;
        }
        let held = talk.clone();
        let limit = set_timeout_with_handle(move || stop(&held), LONGEST).ok();
        talk.state.borrow_mut().recording = Some(Recording {
            recorder: Some(recorder),
            stream,
            parts,
            started: js_sys::Date::now(),
            note: None,
            limit,
            _heard: (data, stopped),
        });
        panel(
            &talk,
            &[
                "<span class=\"talk-live\" role=\"status\">".to_owned(),
                markup(Icon::Mic, "size-4"),
                esc(&talk.word("recording")).to_string(),
                "</span>".to_owned(),
                button("voice-stop", Icon::Check, &talk.word("stop")),
                button("voice-cancel", Icon::X, &talk.word("cancel")),
            ]
            .concat(),
        );
    });
}

pub fn stop(talk: &Held) {
    let recorder = talk.state.borrow_mut().recording.as_mut().and_then(|r| r.recorder.take());
    if let Some(recorder) = recorder {
        let _ = recorder.stop();
    }
}

/// The last words are in: a note to listen to before it goes.
fn ready(talk: &Held) {
    let made = {
        let mut state = talk.state.borrow_mut();
        let Some(recording) = state.recording.as_mut() else { return };
        quiet(&recording.stream);
        if let Some(limit) = recording.limit.take() {
            limit.clear();
        }
        let parts = js_sys::Array::new();
        for part in recording.parts.borrow().iter() {
            parts.push(part);
        }
        let kind = recording.parts.borrow().first().map(Blob::type_).unwrap_or_default();
        let options = BlobPropertyBag::new();
        options.set_type(&kind);
        let Ok(blob) = Blob::new_with_blob_sequence_and_options(&parts, &options) else { return };
        let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else { return };
        recording.note = Some((blob, js_sys::Date::now() - recording.started, url.clone()));
        url
    };
    panel(
        talk,
        &[
            ["<audio controls src=\"", &esc(&made), "\"></audio>"].concat(),
            button("voice-send", Icon::Send, &talk.word("send-voice")),
            button("voice-cancel", Icon::X, &talk.word("cancel")),
        ]
        .concat(),
    );
}

pub fn cancel(talk: &Held) {
    let Some(mut recording) = talk.state.borrow_mut().recording.take() else { return };
    if let Some(recorder) = recording.recorder.take() {
        recorder.set_onstop(None);
        let _ = recorder.stop();
    }
    quiet(&recording.stream);
    if let Some(limit) = recording.limit.take() {
        limit.clear();
    }
    if let Some((.., url)) = recording.note {
        let _ = web_sys::Url::revoke_object_url(&url);
    }
    panel(talk, "");
}

pub fn send(talk: &Held) {
    let Some((blob, ms, _)) = talk.state.borrow().recording.as_ref().and_then(|r| r.note.clone()) else { return };
    let Ok(form) = FormData::new() else { return };
    let name = if blob.type_().contains("mp4") { "note.mp4" } else { "note.webm" };
    let _ = form.append_with_blob_and_filename("audio", &blob, name);
    let _ = form.append_with_str("durationMs", &(ms.round() as u32).to_string());
    let path = talk.path("/voice");
    let talk = talk.clone();
    if let Some(button) = talk.within("[data-act=voice-send]") {
        set_attr(&button, "disabled", Some(""));
    }
    spawn_local(async move {
        match api::raw("POST", &path, Some(form.into()), &[], Some(60_000)).await {
            Ok(said) if said.ok() => {
                cancel(&talk);
                refresh(talk.clone()).await;
                super::bottom(&talk);
            }
            answer => {
                // The note stays, to be sent again.
                let said = answer.ok().and_then(|a| a.body["error"].as_str().map(str::to_owned));
                toast::error(said.unwrap_or_else(|| talk.word("failed")));
                if let Some(button) = find::<web_sys::Element>(&talk.root, "[data-act=voice-send]") {
                    set_attr(&button, "disabled", None);
                }
            }
        }
    });
}
