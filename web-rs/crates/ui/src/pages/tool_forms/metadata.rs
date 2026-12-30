//! The metadata editor's page as sent: where files come in, and the blank label that says what can be written on one.
//! `browser/toolbox/metadata/` draws the list, the covers and the saving under it.

use std::fmt::Write as _;

use super::super::tool::{Form, drop_zone};
use crate::calc::tool::metadata::fields::accept;
use crate::calc::tool::metadata::words::{COUNTED, WORDS};

/// The lines of the blank label: keys of `WORDS`.
const LINES: [&str; 7] =
    ["md-f-title", "md-f-artist", "md-f-album", "md-f-track", "md-f-released", "md-f-gps", "md-f-copyright"];

pub fn metadata(f: &mut Form) -> String {
    for &(key, english) in WORDS {
        let word = f.t.s(key, english);
        f.say(key, word);
    }
    for &(key, one, other) in COUNTED {
        f.say_count(key, key, one, other);
    }
    let lines: String = LINES.iter().fold(String::new(), |mut out, key| {
        let english = WORDS.iter().find(|(k, _)| k == key).map_or("", |(_, english)| english);
        let _ = write!(out, "<li><span>{}</span></li>", f.s(key, english));
        out
    });
    let label = f.s("md-drop-label", "Choose files, or a ZIP of an album");
    let hint = f.s(
        "md-drop-hint",
        "MP3, FLAC, M4A, OGG, WAV, MP4, MKV, JPEG, PNG, HEIC, EPUB, CBZ, PDF, Word and more. ZIP, 7z, RAR and TAR open as folders. They stay on this device.",
    );
    let button = f.s("md-choose", "Choose files");
    let zone = drop_zone(f, "md", &label, &hint, &button, &accept(), true);
    let folder = f.s("md-open-folder", "Open a folder");
    let clear = f.s("md-clear", "Clear the list");
    format!(
        r#"<div class="md"><div class="md-bench">{zone}<ul class="md-lines" aria-hidden="true">{lines}</ul></div><div class="tl-buttons md-top"><button type="button" class="md-ghost" data-act="open-folder" hidden>{folder}</button><button type="button" class="md-ghost" data-act="clear" hidden>{clear}</button></div><div data-md="notes" class="md-notes"></div><div data-md="groups" class="md-groups"></div><div data-md="saving"></div><div data-md="bar" class="md-foot"></div></div>"#
    )
}
