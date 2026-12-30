//! A new track, or a whole album (`UploadForm`). The files stay in the page's own fields, and the form is sent as it
//! stands.

use kit::cx::Answer;
use kit::{Cx, Html, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::data::Uploaded;
use super::parts::{self as p, btn, icon, input_class, on};
use super::{Over, State as Library, browse};
use crate::engine::constants::{AUDIO_MAX_BYTES, COVER_MAX_BYTES};
use crate::ui::{Msg as Root, Shared};

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Audio(String),
    Change,
    Cover(String),
    Title(String),
    Artist(String),
    Album(String),
    Description(String),
    Send,
    #[serde(skip)]
    Sent(Answer),
}

#[derive(Default)]
pub struct State {
    /// The first file's name; empty before one is chosen.
    file: String,
    /// The other tracks of an album.
    more: usize,
    cover: String,
    title: String,
    artist: String,
    album: String,
    description: String,
    uploading: bool,
    /// The fields of files are made anew, and so empty, when these change.
    audio_field: u32,
    cover_field: u32,
}

/// A file a field holds: its size in bytes and its name.
pub struct Chosen {
    size: f64,
    name: String,
}

/// What a file field sends: a line for each file.
pub fn files(value: &str) -> Vec<Chosen> {
    value
        .lines()
        .filter_map(|line| {
            let (size, name) = line.split_once(' ')?;
            Some(Chosen { size: size.parse().ok()?, name: name.to_owned() })
        })
        .collect()
}

pub enum Refused {
    Large(f64),
    Heic,
    Format,
}

fn ends(name: &str, endings: &[&str]) -> bool {
    name.rsplit_once('.').is_some_and(|(_, end)| endings.iter().any(|had| end.eq_ignore_ascii_case(had)))
}

/// Whether the server will take a picture: it decodes PNG, JPEG, GIF and WebP.
pub fn cover(file: &Chosen) -> Result<String, Refused> {
    if file.size > COVER_MAX_BYTES {
        Err(Refused::Large(file.size))
    } else if ends(&file.name, &["heic", "heif"]) {
        Err(Refused::Heic)
    } else if ends(&file.name, &["png", "jpg", "jpeg", "gif", "webp"]) {
        Ok(file.name.clone())
    } else {
        Err(Refused::Format)
    }
}

/// Bytes as megabytes, to one place.
pub fn megabytes(size: f64) -> String {
    let tenths = (size / 1024.0 / 1024.0 * 10.0 + 0.5).floor() as u64;
    [(tenths / 10).to_string(), (tenths % 10).to_string()].join(".")
}

fn send(msg: Msg) -> String {
    on(super::Msg::Upload(msg))
}

pub fn update(library: &mut Library, shared: &mut Shared, msg: Msg, cx: &mut Cx<Root>) {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    // An answer is heard even when the dialog was closed meanwhile.
    if let Msg::Sent(answer) = msg {
        let body = kit::json::read::<Uploaded>(&answer.text).unwrap_or_default();
        if answer.ok() {
            let text = match body.notes.and_then(|notes| notes.expert).filter(|expert| *expert > 0.0) {
                Some(expert) => t.count(
                    "upload-success-notes",
                    "Track uploaded — {{count}} note charted.",
                    "Track uploaded — {{count}} notes charted.",
                    expert as i64,
                ),
                None if body.charting => {
                    ts.s("upload-success-charting", "Track uploaded. Charting it now — this takes a moment.").into()
                }
                None => t.s("upload-success", "Track uploaded and map generated.").into(),
            };
            if matches!(library.over, Over::Upload(_)) {
                library.over = Over::Nothing;
            }
            library.say(cx, text);
            browse::load(library, cx, false);
        } else {
            if let Over::Upload(state) = &mut library.over {
                state.uploading = false;
            }
            match body.error {
                _ if answer.status == 0 => library.say(cx, t.s("upload-error", "Upload error")),
                Some(error) if !error.is_empty() => library.say(cx, error),
                _ => library.say(cx, t.s("upload-failed", "Upload failed")),
            }
        }
        return;
    }
    let Over::Upload(state) = &mut library.over else { return };
    match msg {
        Msg::Audio(value) => {
            let chosen = files(&value);
            let Some(first) = chosen.first() else { return };
            let unsupported =
                |file: &&Chosen| ends(&file.name, &["m4a", "aac", "mp4", "caf", "aif", "aiff", "wma", "amr"]);
            if let Some(file) = chosen.iter().find(unsupported) {
                state.audio_field += 1;
                let text = ts.with(
                    "audio-format-unsupported",
                    "{{name}} is not supported. Convert it to MP3, WAV, OGG or FLAC.",
                    &[("name", &file.name)],
                );
                library.say(cx, text);
            } else if let Some(file) = chosen.iter().find(|file| file.size > AUDIO_MAX_BYTES) {
                state.audio_field += 1;
                let size = megabytes(file.size);
                let text = t.with(
                    "audio-too-large",
                    "Audio file too large ({{sizeMb}} MB). Maximum size is 50 MB.",
                    &[("sizeMb", &size)],
                );
                library.say(cx, text);
            } else {
                state.file = first.name.clone();
                state.more = chosen.len() - 1;
                state.title = first.name.rsplit_once('.').map_or(first.name.as_str(), |(stem, _)| stem).to_owned();
                state.artist =
                    shared.user.as_ref().and_then(|user| user.name.clone()).unwrap_or_else(|| "Unknown".into());
            }
        }
        Msg::Change => {
            state.file.clear();
            state.more = 0;
            state.audio_field += 1;
        }
        Msg::Cover(value) => {
            let Some(file) = files(&value).into_iter().next() else { return };
            match cover(&file) {
                Ok(name) => state.cover = name,
                Err(refused) => {
                    state.cover.clear();
                    state.cover_field += 1;
                    let text = match refused {
                        Refused::Large(_) => t.s("cover-too-large", "Cover image must be under 10 MB."),
                        Refused::Heic => ts.s(
                            "cover-heic-unsupported",
                            "This browser can't open HEIC photos. Export it as JPEG or PNG, or pick it from Safari.",
                        ),
                        Refused::Format => ts.s(
                            "cover-format-unsupported",
                            "That image format is not supported. Use JPEG, PNG or WebP.",
                        ),
                    };
                    library.say(cx, text);
                }
            }
        }
        Msg::Title(value) => state.title = value,
        Msg::Artist(value) => state.artist = value,
        Msg::Album(value) => state.album = value,
        Msg::Description(value) => state.description = value,
        Msg::Send => {
            if state.file.is_empty() || state.uploading {
                return;
            }
            if state.more > 0 && state.album.trim().is_empty() {
                library.say(cx, ts.s("album-title-required", "An album upload needs an album title."));
                return;
            }
            state.uploading = true;
            cx.submit("POST", "/api/slice-it/songs/upload", "#slice-upload", |answer| {
                Root::Library(super::Msg::Upload(Msg::Sent(answer)))
            });
        }
        Msg::Sent(_) => {}
    }
}

fn field(name: &str, label: &str, value: &str, placeholder: Option<&str>, msg: Msg) -> Html {
    html! {
        label class="block space-y-1" data-key=(name) {
            span class="text-xs font-bold text-slice-text-light uppercase" { (label) }
            input data-slot="input" name=(name) value=(value) placeholder=[placeholder] data-input=(send(msg))
                class=(input_class("h-10 rounded-site bg-slice-card-bg text-slice-text border border-slice-shadow-dark/30"));
        }
    }
}

fn form(state: &State) -> Html {
    let (t, ts) = (use_t("c-game"), use_t("r-slice-it"));
    let none = state.file.is_empty();
    let album = state.more > 0;
    html! {
        form id="slice-upload" method="dialog" class="space-y-4" {
            // Both stand in the page whatever is chosen: a field that is taken out loses its files.
            label class={ "p-8 border-2 border-dashed border-slice-shadow-dark/50 rounded-xl flex-col items-center justify-center text-slice-text-muted relative h-56 cursor-pointer focus-within:outline-2 " (if none { "flex" } else { "hidden" }) } {
                input type="file" name="file" accept="audio/*" multiple data-key={ "audio-" (state.audio_field) }
                    class="absolute inset-0 opacity-0 cursor-pointer" data-change=(send(Msg::Audio(p::VALUE.into())));
                (icon(p::UPLOAD, "w-12 h-12 mb-4 text-slice-text-light"))
                span class="font-bold text-lg" { (t.s("click-to-select", "Click to select audio file")) }
                span class="text-sm text-slice-text-light mt-2" { (t.s("supported-formats", "MP3, WAV, OGG and FLAC — up to 50 MB")) }
                span class="text-xs text-slice-text-light mt-1" { (ts.s("select-album-hint", "Pick several files to upload a whole album at once.")) }
            }
            div class={ "space-y-4 " (if none { "hidden" } else { "" }) } {
                div class="p-3 bg-slice-card-bg rounded-xl border border-slice-shadow-dark/50 flex items-center justify-between gap-2" {
                    span class="font-bold text-blue-600 truncate" {
                        (state.file)
                        @if album {
                            span class="text-slice-text-light font-normal" {
                                " " (ts.with("plus-more-tracks", "+ {{count}} more", &[("count", &number(state.more as f64))]))
                            }
                        }
                    }
                    button type="button" data-slot="button" data-variant="ghost" data-size="sm"
                        class=(btn("rounded-site border-transparent text-site-text hover:bg-site-bg-subtle h-9 gap-1.5 px-4 pointer-coarse:h-11"))
                        data-do=(send(Msg::Change)) { (t.s("change", "Change")) }
                }
                div class="flex gap-4" {
                    label class="w-24 h-24 shrink-0 rounded-xl bg-slice-shadow-dark/40 border border-dashed border-slice-shadow-dark relative overflow-hidden flex items-center justify-center cursor-pointer focus-within:outline-2" {
                        input type="file" name="cover" accept="image/*" data-key={ "cover-" (state.cover_field) }
                            class="absolute inset-0 opacity-0 cursor-pointer" data-change=(send(Msg::Cover(p::VALUE.into())));
                        span class="flex flex-col items-center text-slice-text-light text-[10px] font-bold uppercase max-w-full px-1" {
                            (icon(p::IMAGE, "w-6 h-6 mb-1"))
                            span class="max-w-full truncate" {
                                @if state.cover.is_empty() { (t.s("cover-art", "Cover")) } @else { (state.cover) }
                            }
                        }
                    }
                    div class="flex-1 space-y-3 min-w-0" {
                        // An album takes each track's title from its file.
                        @if !album { (field("title", t.s("label-title", "Title"), &state.title, None, Msg::Title(p::VALUE.into()))) }
                        (field("artist", t.s("label-artist", "Artist"), &state.artist, None, Msg::Artist(p::VALUE.into())))
                        (field("album", if album { ts.s("label-album-required", "Album") } else { ts.s("label-album", "Album (Optional)") },
                            &state.album, None, Msg::Album(p::VALUE.into())))
                    }
                }
                (field("description", t.s("label-description", "Description (Optional)"), &state.description,
                    Some(t.s("description-placeholder", "Tell us about this track…")), Msg::Description(p::VALUE.into())))
            }
            @if state.uploading {
                div class="space-y-2" role="status" {
                    div class="flex items-center gap-2 text-xs font-bold text-slice-text-muted uppercase" {
                        (p::spinner("w-4 h-4"))
                        span { (t.s("status-uploading", "Uploading track…")) }
                    }
                }
            }
            button type="button" data-slot="button" data-variant="default" data-size="default"
                class=(btn("rounded-site border-site-border px-4 pointer-coarse:h-11 w-full bg-blue-500 hover:bg-blue-600 text-white font-bold h-12 rounded-xl"))
                data-do=(send(Msg::Send)) disabled[state.uploading || none] {
                @if state.uploading { (t.s("processing", "PROCESSING…")) } @else { (t.s("upload-track-title", "UPLOAD TRACK")) }
            }
        }
    }
}

pub fn dialog(state: &State) -> Html {
    let title = use_t("c-game").s("upload-track-title", "UPLOAD TRACK");
    p::dialog("upload", "max-w-lg", title, super::Msg::Close, use_t("common").s("close", "Close"), form(state))
}
