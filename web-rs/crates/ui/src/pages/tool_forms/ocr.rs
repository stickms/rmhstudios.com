//! `components/toolbox/ocr`: text out of pictures and PDFs.
//!
//! The work surface is the sheet being read, as wide as the window: empty, it is a page with the reader's boxes drawn
//! around its lines; with files, each is the page at full size with the lines found marked on it and their text beside.
//! A file's row is a `<template>` the browser copies. `browser/toolbox/ocr.rs` works it.

use crate::calc::tool::ocr::LANGUAGES;
use crate::icons::{Icon, markup};
use crate::pages::tool::*;
use crate::ui::button::{DEFAULT_SM, GHOST_ICON_SM, PRIMARY};

fn say(f: &mut Form, name: &str, key: &str, english: &'static str) {
    let words = f.t.s(key, english);
    f.say(name, words);
}

/// A button that copies `data-value`, saying it has.
fn copy(name: &str, label: &str, done: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="primary" class="{PRIMARY}" data-copy="{name}" data-done="{done}">{}{}<span>{label}</span><span class="sr-only" role="status" aria-live="polite"></span></button>"#,
        markup(Icon::Copy, "tl-idle"),
        markup(Icon::Check, "tl-did"),
    )
}

pub fn ocr(f: &mut Form) -> String {
    for (name, key, english) in [
        ("waiting", "ocr-waiting", "Waiting"),
        ("downloading", "ocr-downloading", "Downloading the text reader once ({{size}})"),
        ("reading-page", "ocr-reading-page", "Reading page {{page}} of {{pages}}"),
        ("reading", "ocr-reading", "Reading the text"),
        ("none", "ocr-none", "No text was found. Try a sharper picture, or crop it to the text."),
        ("done", "ocr-done", "Text found"),
        ("unsure-pages", "ocr-unsure-pages", "Some pages were hard to read, so check them: {{list}}"),
        (
            "unsure",
            "ocr-unsure",
            "This was hard to read, so check it. A sharper picture or another language may do better.",
        ),
        ("stopped-at", "ocr-stopped-at", "Read {{page}} of {{pages}} pages"),
        ("go-on", "ocr-go-on", "Read the rest"),
        ("again", "ocr-again", "Read again"),
        ("remove", "ocr-remove", "Remove {{name}}"),
        ("text-of", "ocr-text-of", "Text in {{name}}"),
        ("add", "ocr-add", "Add files"),
        ("choose", "ocr-choose", "Choose files"),
        (
            "err-connection",
            "ocr-err-connection",
            "The text reader could not be downloaded. Check the connection and try again.",
        ),
        (
            "err-outdated",
            "fc-err-outdated",
            "The site was updated while this page was open. Reload the page and add your files again.",
        ),
        ("err-memory", "ocr-err-memory", "The browser ran out of memory. Close other tabs, or try a smaller file."),
        ("err-locked", "ocr-err-locked", "This PDF needs a password. Save a copy without one and add that."),
        ("err-start", "ocr-err-start", "The text reader stopped. Try again, or use an up-to-date browser."),
        ("err-unreadable", "ocr-err-unreadable", "This file could not be opened. Try a PNG, a JPEG or a PDF."),
    ] {
        say(f, name, key, english);
    }
    let copied = crate::calc::html::esc(crate::i18n::use_t("c-ui").s("copied", "Copied"));
    let drop = drop_zone(
        f,
        "in",
        &f.s("ocr-drop-label", "Choose pictures or PDFs with text in them"),
        &f.s("ocr-drop-hint", "Photos, screenshots and scanned documents. They stay on this device."),
        &f.s("ocr-choose", "Choose files"),
        "image/*,.heic,.heif,application/pdf,.pdf",
        true,
    );
    let languages: Vec<(&str, String)> = LANGUAGES.iter().map(|(code, name)| (*code, (*name).to_owned())).collect();
    let save_label = f.s("ocr-save-all", "Save as text");
    let download = markup(Icon::Download, "");
    let controls = format!(
        r#"<div class="oc-controls">{language}<button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="stop" hidden>{stop_icon}<span>{stop}</span></button><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="stale" hidden>{again_icon}<span>{again}</span></button></div>"#,
        language = select("language", &f.s("ocr-language", "Language of the text"), "eng", &languages),
        stop_icon = markup(Icon::Square, ""),
        stop = f.s("fc-stop", "Stop"),
        again_icon = markup(Icon::RotateCcw, ""),
        again = f.s("ocr-again", "Read again"),
    );
    let row = format!(
        r#"<template data-tpl="file"><li class="oc-bench"><div class="oc-head"><h2 class="oc-name" data-p="name" dir="auto"></h2><button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM}" data-act="remove">{x}</button></div><div class="oc-sheet" data-p="sheet"><span class="oc-mark" aria-hidden="true">{mark}</span><img data-p="page" alt="" hidden><svg data-p="boxes" preserveAspectRatio="xMidYMid meet" aria-hidden="true"></svg><span class="oc-scan" data-p="scan" aria-hidden="true" hidden><i></i></span></div><div class="oc-side"><p class="t-body" data-p="status" role="status"></p><div class="oc-bar" data-p="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" hidden><i></i></div><p role="alert" class="t-body text-site-danger" data-p="error" hidden></p><p class="t-meta" role="status" data-p="stopped" hidden></p><div class="tl-buttons"><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="again" hidden>{again_icon}<span data-p="again"></span></button></div><div class="oc-text" data-p="result" hidden><textarea data-slot="textarea" class="oc-area" data-k="text" rows="8" dir="auto" spellcheck="false"></textarea><div class="tl-buttons">{copy}<button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="save">{download}<span>{save_label}</span></button><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="join" hidden>{wrap}<span>{join}</span></button></div></div></div></li></template>"#,
        x = markup(Icon::X, ""),
        mark = markup(Icon::Image, ""),
        again_icon = markup(Icon::RotateCcw, ""),
        copy = copy("text", &f.s("ocr-copy", "Copy text"), &copied),
        wrap = markup(Icon::WrapText, ""),
        join = f.s("ocr-join", "Join lines"),
    );
    let all = when(
        "all",
        &section(
            &f.s("ocr-all", "All the text"),
            "",
            &format!(
                r#"<div class="tl-buttons">{}<button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="save-all">{download}<span>{save_label}</span></button></div>"#,
                copy("all", &f.s("ocr-copy-all", "Copy all"), &copied),
            ),
        ),
    );
    let privacy = format!(
        r#"<p class="t-meta">{}</p>"#,
        f.s("ocr-privacy", "The reading happens in this browser with PaddleOCR, so nothing is uploaded. It needs a one-time download of 10 to 14 MB, or 24 MB for Japanese. Printed text works best.")
    );
    [
        format!(r#"<section class="oc-way" data-stage="way">{drop}{controls}</section>"#),
        r#"<ul class="oc-list" data-p="list"></ul>"#.to_owned(),
        all,
        privacy,
        row,
    ]
    .concat()
}
