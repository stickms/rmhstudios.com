//! A card side's sound (`lib/study/card-sound.ts`): its limits, its play button and the field of the card form
//! (`CardSoundField`). `browser/deck_sound.rs` records and uploads.

use serde::{Deserialize, Serialize};

use super::deck_form::button;
use super::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::{Size, Variant};

pub const MAX_BYTES: f64 = 512.0 * 1024.0;
pub const MAX_MS: f64 = 15_000.0;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    pub url: String,
    #[serde(default)]
    pub duration_ms: f64,
    #[serde(default)]
    pub transcript: String,
}

pub fn clock(ms: f64) -> String {
    let seconds = (ms / 1000.0).round().max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The play button. `said` is the id of what describes it.
pub fn player(sound: &Sound, said: &str, back: bool) -> String {
    let t = use_t("card-sound");
    let (play, stop) = if back {
        (t.s("play-back", "Play the back’s sound"), t.s("stop-back", "Stop the back’s sound"))
    } else {
        (t.s("play-front", "Play the front’s sound"), t.s("stop-front", "Stop the front’s sound"))
    };
    [
        r#"<button type="button" class="rv-play" data-act="sound" data-url=""#,
        &esc(&sound.url),
        r#"" aria-label=""#,
        &esc(play),
        r#"" data-play=""#,
        &esc(play),
        r#"" data-stop=""#,
        &esc(stop),
        r#"" aria-describedby=""#,
        &esc(said),
        r#"">"#,
        &markup(Icon::Play, "h-4 w-4 rv-off"),
        &markup(Icon::Square, "h-4 w-4 rv-on"),
        r#"<span dir="ltr">"#,
        &clock(sound.duration_ms),
        "</span></button>",
    ]
    .concat()
}

/// One side's field in a card form. The record button stays hidden until the browser says it can record.
pub fn field(uid: &str, back: bool, sound: Option<&Sound>) -> String {
    let t = use_t("card-sound");
    let pick = |front: (&str, &'static str), behind: (&str, &'static str)| {
        let (key, english) = if back { behind } else { front };
        t.s(key, english)
    };
    let side = if back { "back" } else { "front" };
    let record = pick(("record-front", "Record a sound for the front"), ("record-back", "Record a sound for the back"));
    let upload = pick(("upload-front", "Upload a sound for the front"), ("upload-back", "Upload a sound for the back"));
    let remove = pick(("remove-front", "Remove the front sound"), ("remove-back", "Remove the back sound"));
    let file = pick(("front-sound-file", "Front sound file"), ("back-sound-file", "Back sound file"));
    let uid = esc(&[uid, "-", side].concat());
    let inside = |icon: Icon, words: &str| [&markup(icon, "h-4 w-4"), " ", &esc(words)].concat();
    let player = sound.map_or_else(String::new, |s| {
        let said = [&uid, "-said"].concat();
        let words = t.with("transcript-description", "Transcript: {{text}}", &[("text", &s.transcript)]);
        [
            r#"<div class="dk-sound">"#,
            &player(s, &said, back),
            r#"<span class="sr-only" dir="auto" id=""#,
            &said,
            r#"">"#,
            &esc(&words),
            "</span></div>",
        ]
        .concat()
    });
    let mut acts = button(
        Variant::Default,
        Size::Default,
        "record",
        &inside(Icon::Mic, if sound.is_some() { t.s("record-again", "Record again") } else { record }),
        " hidden",
    );
    acts += &button(
        Variant::Default,
        Size::Default,
        "stop-record",
        &inside(Icon::Square, t.s("stop-recording", "Stop recording")),
        " hidden",
    );
    acts += &button(
        Variant::Default,
        Size::Default,
        "pick-sound",
        &inside(Icon::Upload, if sound.is_some() { t.s("replace-file", "Upload another file") } else { upload }),
        "",
    );
    if sound.is_some() {
        acts += &button(Variant::Ghost, Size::Default, "drop-sound", &inside(Icon::Trash2, remove), "");
    }
    acts += &[r#"<span class="dk-meta" dir="ltr" data-clock hidden></span>"#].concat();
    if sound.is_none() {
        let limit = t.s("upload-limit", "WebM, Ogg, M4A or AAC, up to 15 seconds and 512 KB.");
        acts += &[r#"<span class="dk-meta" data-limit>"#, &esc(limit), "</span>"].concat();
    }
    let transcript = sound.map_or_else(String::new, |s| {
        [
            r#"<label class="dk-field" for=""#,
            &uid,
            r#"-text"><span>"#,
            &esc(t.s("transcript", "Transcript")),
            r#"</span></label><input id=""#,
            &uid,
            r#"-text" dir="auto" data-transcript maxlength="500" required value=""#,
            &esc(&s.transcript),
            r#""><p class="dk-meta">"#,
            &esc(t.s(
                "transcript-hint",
                "Required. What is said, or what the sound is. A screen reader reads it with the sound.",
            )),
            r#"</p><p class="dk-error" role="alert" data-text-error hidden>"#,
            &esc(t.s("transcript-required", "Write the transcript before you save the card")),
            "</p>",
        ]
        .concat()
    });
    [
        r#"<div class="dk-soundfield" data-sound=""#,
        side,
        r#"" data-url=""#,
        &esc(sound.map_or("", |s| &s.url)),
        r#"" data-ms=""#,
        &sound.map_or(0.0, |s| s.duration_ms).round().to_string(),
        r#""><input type="file" accept="audio/webm,audio/ogg,audio/mp4,audio/x-m4a,audio/aac,.webm,.ogg,.m4a,.mp4,.aac" class="sr-only" tabindex="-1" data-sound-file aria-label=""#,
        &esc(file),
        r#"">"#,
        &player,
        r#"<div class="dk-acts">"#,
        &acts,
        r#"</div><p role="status" aria-live="polite" class="sr-only" data-sound-status></p>"#,
        &transcript,
        "</div>",
    ]
    .concat()
}
