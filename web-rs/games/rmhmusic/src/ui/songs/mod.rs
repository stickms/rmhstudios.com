//! The songbook's screens: `components/rmhmusic/learn/songs/` and `components/rmhmusic/score/`.

pub mod editor;
pub mod import;
pub mod library;
pub mod new;
pub mod play;
pub mod score_view;
pub mod sheet;
pub mod transcribe;
pub mod web;

use std::borrow::Cow;

use kit::{Html, html};

use super::shell::t;
use crate::engine::songs::library::Instrument;

pub const TEXT_BUTTON: &str = super::social::parts::TEXT_BUTTON;
pub const SMALL_BUTTON: &str = "inline-flex min-h-11 items-center rounded-app-sm px-2 text-sm font-medium text-app-accent transition-colors hover:bg-app-surface-hover disabled:opacity-50";
pub const FIELD: &str = "min-h-11 w-full rounded-app-sm border border-app-border bg-app-surface px-3 text-sm text-app-text placeholder:text-app-text-muted";

/// A file field's look (`FILE_FIELD`): the button sits 6px from the field's edge on every side.
pub fn file_field() -> String {
    [
        &FIELD.replace(" px-3", ""),
        " file:mr-3 file:cursor-pointer file:rounded-app-sm file:border-0 file:bg-app-accent file:h-7 file:px-3 file:text-sm file:font-medium file:text-app-accent-fg p-1.5",
    ]
    .concat()
}

pub fn instrument_name(instrument: Instrument) -> &'static str {
    let t = t();
    match instrument {
        Instrument::Guitar => t.s("instrument-guitar", "Guitar"),
        Instrument::Bass => t.s("instrument-bass", "Bass"),
        Instrument::Piano => t.s("instrument-piano", "Piano"),
        Instrument::Voice => t.s("instrument-voice", "Voice"),
        Instrument::Ukulele => t.s("instrument-ukulele", "Ukulele"),
        Instrument::Other => t.s("instrument-other", "Other"),
    }
}

/// "Traditional" and its notes of origin are words; any other composer is a name.
pub fn composer_name(composer: &str) -> Cow<'_, str> {
    let t = t();
    match composer {
        "Traditional" => t.s("song-composer-traditional", "Traditional").into(),
        "Traditional (French)" => t.s("song-composer-traditional-french", "Traditional (French)").into(),
        "Traditional (German)" => t.s("song-composer-traditional-german", "Traditional (German)").into(),
        other => other.into(),
    }
}

/// A heading's line while its words are on the way.
pub fn title_pending() -> Html {
    html! { span aria-hidden="true" class="app-skeleton inline-block h-9 w-64 max-w-full align-middle" {} }
}

/// A query value as `URLSearchParams` would send it.
pub fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(char::from(byte)),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
