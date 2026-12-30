//! `components/toolbox/convert`: the cropper, the clipper, the compressor and the converter.
//!
//! Each tool is one stage as wide as the window: a large reading of its state, the file it works on, and the way in.
//! The rows, the clip and crop editors and a finished file's preview are `<template>`s the browser copies, so every word
//! and class is written here. `browser/toolbox/pictures.rs` works them.

use crate::calc::tool::pictures::args::COMBINE_TARGETS;
use crate::calc::tool::pictures::crop::ASPECTS;
use crate::calc::tool::pictures::formats::{Kind, target, targets_for};
use crate::calc::tool::pictures::settings as st;
use crate::calc::tool::pictures::sizes::PRESETS_MB;
use crate::icons::{Icon, markup};
use crate::pages::tool::*;
use crate::ui::button::{DEFAULT_SM, GHOST_ICON_SM, GHOST_SM};

type Words = &'static [(&'static str, &'static str, &'static str)];

/// The words the browser fills in: the name it asks by, the catalog key and the English.
pub(super) const WORDS: Words = &[
    ("status-ready", "fc-status-ready", "Ready"),
    ("status-waiting", "fc-status-waiting", "Waiting"),
    ("status-cancelled", "fc-status-cancelled", "Cancelled"),
    ("stage-loading", "fc-stage-loading", "Starting the converter"),
    ("stage-reading", "fc-stage-reading", "Reading the file"),
    ("stage-fitting", "fc-stage-fitting", "Too big, trying again smaller (try {{n}})"),
    ("stage-packing", "fc-stage-packing", "Packing the frames"),
    ("stage-working", "fc-stage-working", "Converting"),
    ("time-left", "fc-time-left", "about {{time}} left"),
    ("smaller", "fc-smaller", "{{n}}% smaller"),
    ("larger", "fc-larger", "{{n}}% larger"),
    ("status-kept", "fc-status-kept", "Already as small as it gets, so the original is kept · {{size}}"),
    ("status-done-change", "fc-status-done-change", "Done · {{size}}, {{change}}"),
    ("status-done-size", "fc-status-done-size", "Done · {{size}}"),
    ("over-size", "fc-over-size", "Could not get under {{size}}. This is the smallest it made."),
    ("err-no-audio", "fc-err-no-audio", "This file has no sound to keep. Choose a video or picture format."),
    ("err-no-video", "fc-err-no-video", "This file has no picture. Choose an audio format."),
    (
        "err-unreadable",
        "fc-err-unreadable",
        "This file could not be read. It may be damaged, or in a format the browser cannot open.",
    ),
    ("err-memory", "fc-err-memory", "The browser ran out of memory. Try a shorter clip or a smaller size."),
    (
        "err-copy-unsupported",
        "fc-err-copy",
        "These streams cannot be copied into that format. Turn off the fast cut or copying, or pick another format.",
    ),
    ("err-load-failed", "fc-err-load", "The converter could not be downloaded. Check the connection and try again."),
    (
        "err-outdated",
        "fc-err-outdated",
        "The site was updated while this page was open. Reload the page and add your files again.",
    ),
    (
        "err-start-failed",
        "fc-err-start",
        "The converter could not start in this browser. Update the browser, or try another one.",
    ),
    (
        "err-encode-unsupported",
        "fc-err-encode",
        "This browser cannot write that picture format. Choose PNG, JPEG or another format.",
    ),
    (
        "err-too-large",
        "fc-err-too-large",
        "This picture is too large for the browser to draw. Set a smaller width or height under More settings.",
    ),
    (
        "err-data-too-large",
        "fc-err-data-too-large",
        "Data files up to 20 MB can be converted here, and this one is larger.",
    ),
    (
        "err-too-small",
        "fc-err-too-small",
        "That size is too small for this file. Allow a larger size or clip it shorter.",
    ),
    (
        "err-size-lossless",
        "fc-err-lossless",
        "WAV and FLAC keep every detail, so their size cannot be chosen. Pick MP3, M4A, OGG or Opus.",
    ),
    (
        "err-no-length",
        "fc-err-no-length",
        "The length of this file could not be read, so a size cannot be aimed for. Convert it without a size limit.",
    ),
    ("err-data-parse", "fc-err-data", "This data file could not be read in its format. Check it for a syntax error."),
    (
        "err-toml-root",
        "fc-err-toml",
        "TOML needs a table at the top level, and this file holds a list or a single value.",
    ),
    ("err-csv-shape", "fc-err-csv", "CSV needs a list of rows. This file holds something else at the top level."),
    ("err-unknown", "fc-err-unknown", "The conversion failed. Try another format or other settings."),
    ("kind-video", "fc-kind-video", "Video"),
    ("kind-audio", "fc-kind-audio", "Audio"),
    ("kind-animation", "fc-kind-animation", "GIF"),
    ("kind-image", "fc-kind-image", "Picture"),
    ("kind-data", "fc-kind-data", "Data"),
    ("group-video", "fc-group-video", "Video"),
    ("group-animation", "fc-group-animation", "Animation"),
    ("group-audio", "fc-group-audio", "Audio"),
    ("group-audio-only", "fc-group-audio-only", "Audio only"),
    ("group-frames", "fc-group-frames", "Every frame (ZIP)"),
    ("group-frame", "fc-group-frame", "One frame"),
    ("group-image", "fc-group-image", "Picture"),
    ("group-data", "fc-group-data", "Data"),
    ("hdr", "fc-hdr", "HDR"),
    ("clipped", "fc-clipped", "clipped {{from}} to {{to}}"),
    ("clip-end-word", "fc-clip-end-word", "end"),
    ("cropped", "fc-cropped", "cropped"),
    ("combined-name", "fc-combined-name", "{{n}} pictures in one animation"),
    ("remove", "fc-remove", "Remove {{name}}"),
    ("download-name", "fc-download-name", "Download {{name}}"),
    (
        "loading",
        "fc-loading-engine",
        "Downloading the converter once ({{loaded}} of {{total}}). Later files start straight away.",
    ),
    (
        "loading-unknown",
        "fc-loading-engine-unknown",
        "Downloading the converter once ({{loaded}}). Later files start straight away.",
    ),
    ("drop-compact", "fc-drop-compact", "or drop or paste them here"),
];

fn say_all(f: &mut Form, words: Words) {
    for &(name, key, english) in words {
        let word = f.t.s(key, english);
        f.say(name, word);
    }
}

/// A native list: the rows' lists are copied from a template, so they are the browser's own.
fn native(label: &str, key: &str, options: &str) -> String {
    format!(
        r#"<label class="tlp-f"><span>{label}</span><select class="tlp-native" data-k="{key}">{options}</select></label>"#
    )
}

fn icon_button(act: &str, icon: Icon, label: &str, attrs: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM}" data-act="{act}" aria-label="{label}" title="{label}" {attrs}>{}</button>"#,
        markup(icon, "")
    )
}

/// Two states of one button's words; the browser shows one.
fn two(off: &str, on: &str) -> String {
    format!(r#"<span data-when="off">{off}</span><span data-when="on" hidden>{on}</span>"#)
}

fn toggle(act: &str, icon: Icon, off: &str, on: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="{act}" aria-expanded="false">{}{}</button>"#,
        markup(icon, ""),
        two(off, on)
    )
}

/// The reading at the head of a stage: the one large figure, a line under it and the measure of the work under that.
fn reading(figure: &str, sub: &str) -> String {
    format!(
        r#"<div class="tlp-read"><p class="tlp-figure" dir="ltr"><bdi data-o="figure">{figure}</bdi></p><p class="tlp-sub" data-o="sub" aria-live="polite">{sub}</p></div>"#
    )
}

fn rail() -> String {
    r#"<div class="tlp-rail" data-p="rail" aria-hidden="true"><i></i></div>"#.to_owned()
}

fn refused(message: &str) -> String {
    format!(
        r#"<div class="tlp-refused" role="alert" data-if="refused" hidden><p class="t-body">{message}</p><p class="t-meta break-all" data-o="refused"></p></div>"#
    )
}

/// One file of the queue.
fn row_template(f: &mut Form) -> String {
    let kinds: String = [
        ("video", Icon::FileVideo),
        ("audio", Icon::FileAudio),
        ("animation", Icon::ImagePlay),
        ("image", Icon::FileImage),
        ("data", Icon::FileJson),
    ]
    .iter()
    .map(|(kind, icon)| format!(r#"<span data-kind="{kind}" hidden>{}</span>"#, markup(*icon, "")))
    .collect();
    let head = format!(
        r#"<div class="tlp-row-head"><span class="tlp-kind" aria-hidden="true">{kinds}<img data-p="thumb" alt="" hidden></span><div class="tlp-row-names"><p class="tlp-name" data-p="name" dir="auto"></p><p class="t-meta" data-p="meta"></p><p class="t-meta tlp-status" data-p="status" aria-live="polite"></p><p class="t-meta text-site-danger" data-p="over" hidden></p></div><div class="tlp-row-acts">{preview}{download}{retry}{remove}</div></div>"#,
        preview = format!(
            r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM}" data-act="preview" aria-expanded="false" aria-label="{show}" data-off="{show}" data-on="{hide}" hidden><span data-when="off">{}</span><span data-when="on" hidden>{}</span></button>"#,
            markup(Icon::Eye, ""),
            markup(Icon::EyeOff, ""),
            show = f.s("fc-preview-show", "Show the preview"),
            hide = f.s("fc-preview-hide", "Hide the preview"),
        ),
        download = format!(
            r#"<button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="download" hidden>{}<span class="tlp-wide">{}</span></button>"#,
            markup(Icon::Download, ""),
            f.s("fc-download", "Download"),
        ),
        retry = icon_button("retry", Icon::RotateCcw, &f.s("fc-retry", "Try again"), "hidden"),
        remove = icon_button("remove", Icon::X, "", ""),
    );
    let detail = format!(
        r#"<details class="tlp-detail" data-p="detail" hidden><summary class="t-meta">{}</summary><pre dir="ltr" data-p="log"></pre><div class="tl-buttons"><button type="button" data-slot="button" data-variant="ghost" class="{GHOST_SM}" data-copy="log" data-done="{}">{}<span>{}</span></button><span class="t-meta">{}</span></div></details>"#,
        two(&f.s("fc-detail-show", "Show the technical details"), &f.s("fc-detail-hide", "Hide the technical details")),
        crate::calc::html::esc(crate::i18n::use_t("c-ui").s("copied", "Copied")),
        markup(Icon::Copy, ""),
        f.s("fc-detail-copy", "Copy the details"),
        f.s("fc-detail-local", "These lines stay on this device unless you copy them."),
    );
    let size = format!(
        r#"<label class="tlp-f" data-p="size"><span>{}</span><input class="tlp-native" type="number" inputmode="decimal" dir="ltr" min="0" step="any" data-k="size" placeholder="{}"></label>"#,
        f.s("fc-max-size", "Max size (MB)"),
        f.s("fc-no-limit", "No limit"),
    );
    let controls = format!(
        r#"<div class="tlp-controls" data-p="controls">{}{size}{}{}</div>"#,
        native(&f.s("fc-save-as", "Save as"), "target", ""),
        toggle("clip", Icon::Scissors, &f.s("fc-clip", "Clip"), &f.s("fc-clip-done", "Close clip")),
        toggle("crop", Icon::Crop, &f.s("fc-crop", "Crop"), &f.s("fc-crop-done", "Close crop")),
    );
    format!(
        r#"<template data-tpl="row"><li class="tlp-row">{head}<div class="tlp-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" data-p="bar" hidden><i></i></div>{detail}{controls}<div data-p="editor"></div><div data-p="preview"></div></li></template>"#
    )
}

/// A finished file, shown, with the ways to use it without downloading it.
fn preview_template(f: &mut Form) -> String {
    say_all(
        f,
        &[
            ("copied-png", "fc-copied-png", "Copied as a PNG. Paste it anywhere that takes a picture."),
            ("copied-text", "fc-copied-text", "Copied the text."),
            ("copied-file", "fc-copied-file", "Copied. Paste it anywhere that takes a picture."),
            ("copy-failed", "fc-copy-failed", "The browser would not copy this file. Download it instead."),
            ("share-failed", "fc-share-failed", "This file could not be shared. Download it instead."),
            ("copy-png", "fc-copy-png", "Copy as PNG"),
            ("copy-text", "fc-copy-text", "Copy the text"),
            ("copy-file", "fc-copy-file", "Copy"),
            (
                "none-share",
                "fc-copy-none-share",
                "Browsers cannot put a video, GIF or sound on the clipboard, so share it or download it.",
            ),
            (
                "none-drag",
                "fc-copy-none-drag",
                "Browsers cannot put a video, GIF or sound on the clipboard. Drag it out of the page to save it, or download it.",
            ),
            ("none", "fc-copy-none", "Browsers cannot put a video, GIF or sound on the clipboard, so download it."),
            (
                "png-hint",
                "fc-copy-png-hint",
                "The clipboard takes pictures as PNG, so the copy is a PNG of the same picture.",
            ),
            ("before", "fc-preview-before", "Before · {{size}}"),
            ("after", "fc-preview-after", "After · {{size}}"),
            ("preview-size", "fc-preview-size", "{{width}} × {{height}} px"),
        ],
    );
    format!(
        r#"<template data-tpl="preview"><div class="tlp-preview"><div class="tlp-pair"><figure data-p="before" hidden><img alt="{before_alt}"><figcaption class="t-meta"></figcaption></figure><figure><div data-p="drag"><video controls playsinline preload="metadata" hidden></video><audio controls preload="metadata" hidden></audio><img alt="{after_alt}" data-p="after" hidden><pre dir="ltr" aria-label="{text_label}" hidden></pre></div><figcaption class="t-meta" data-p="caption" hidden></figcaption></figure></div><p class="t-meta" data-p="unplayable" hidden>{unplayable}</p><div class="tl-buttons"><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="copy-result" hidden>{copy_icon}<span></span></button><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="share" hidden>{share_icon}<span>{share}</span></button><p class="t-meta" data-p="hint"></p></div></div></template>"#,
        before_alt = f.s("fc-preview-before-alt", "The original file"),
        after_alt = f.s("fc-preview-after-alt", "The finished file"),
        text_label = f.s("fc-preview-text", "The converted text"),
        unplayable = f.s(
            "fc-preview-unplayable",
            "This browser cannot play this format, but the file is fine. Download it to open it elsewhere."
        ),
        copy_icon = markup(Icon::Copy, ""),
        share_icon = markup(Icon::Share2, ""),
        share = f.s("fc-share", "Share"),
    )
}

/// The part of a video, sound or GIF to keep.
pub(super) fn clip_template(f: &mut Form) -> String {
    say_all(
        f,
        &[
            (
                "gif-range",
                "fc-clip-gif-hint-range",
                "The preview plays the whole GIF. Drag the range or type the times.",
            ),
            ("gif-typed", "fc-clip-gif-hint", "Type the start and end in seconds. A GIF plays from its first frame."),
            ("clip-length", "fc-clip-length", "Clip length {{len}}"),
            ("clip-open", "fc-clip-length-open", "From {{start}} to the end"),
            ("end-of-file", "fc-clip-end-placeholder", "End of file"),
        ],
    );
    let time = |key: &str, label: &str, here_act: &str, here: &str, placeholder: &str| {
        format!(
            r#"<div class="tlp-time"><label class="tlp-f"><span>{label}</span><input class="tlp-native tlp-mono" type="text" dir="ltr" spellcheck="false" autocomplete="off" data-k="{key}" placeholder="{placeholder}"></label><button type="button" data-slot="button" data-variant="ghost" class="{GHOST_SM}" data-act="{here_act}" hidden><span>{here}</span></button></div>"#
        )
    };
    let start = f.s("fc-clip-start", "Start");
    let end = f.s("fc-clip-end", "End");
    format!(
        r#"<template data-tpl="clip"><div class="tlp-clip"><video controls playsinline preload="metadata" hidden></video><audio controls preload="metadata" hidden></audio><img alt="{gif_alt}" hidden><p class="t-meta" data-p="unplayable" hidden>{unplayable}</p><p class="t-meta" data-p="gif" hidden></p><div class="tlp-tape" data-p="tape" dir="ltr" hidden><span class="tlp-kept" aria-hidden="true"></span><span class="tlp-head" aria-hidden="true"></span><input type="range" step="0.1" min="0" data-k="from" aria-label="{start}"><input type="range" step="0.1" min="0" data-k="to" aria-label="{end}"></div><div class="tlp-times">{from}{to}</div><p role="alert" class="t-body text-site-danger" data-p="bad" hidden>{bad}</p><p role="alert" class="t-body text-site-danger" data-p="order" hidden>{order}</p><div class="tlp-clip-foot"><p class="t-body" data-p="length" aria-live="polite"></p><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="play" hidden><span data-when="off">{play_icon}{play}</span><span data-when="on" hidden>{stop_icon}{stop}</span></button></div><div data-p="fast" hidden><button type="button" role="switch" aria-checked="false" data-slot="switch" data-f="fast" class="{off_class}"><span aria-hidden="true" class="{thumb}"></span></button><span class="t-body" data-p="fast-label">{fast}</span><p class="t-meta">{fast_hint}</p></div></div></template>"#,
        gif_alt = f.s("fc-clip-preview", "The GIF being clipped"),
        unplayable = f.s("fc-clip-unplayable", "This browser cannot play this file, so type the start and end times."),
        from = time("start", &start, "start-here", &f.s("fc-clip-start-here", "Start here"), "0:00"),
        to = time("end", &end, "end-here", &f.s("fc-clip-end-here", "End here"), ""),
        bad = f.s("fc-clip-bad-time", "Write times as seconds (90) or minutes and seconds (1:30)."),
        order = f.s("fc-clip-order", "The end must come after the start."),
        play_icon = markup(Icon::Play, ""),
        play = f.s("fc-clip-play", "Play the clip"),
        stop_icon = markup(Icon::Square, ""),
        stop = f.s("fc-clip-stop", "Stop"),
        off_class = crate::ui::history::switch_class(false),
        thumb = crate::ui::history::thumb_class(false),
        fast = f.s("fc-clip-fast", "Fast cut, without re-encoding"),
        fast_hint = f.s("fc-clip-fast-hint", "Instant and lossless, but the clip starts at the nearest keyframe before the start, which can be a second or two early. Format and size settings do not apply."),
    )
}

/// The box over the picture, and the same box as four numbers.
pub(super) fn crop_template(f: &mut Form) -> String {
    say_all(
        f,
        &[
            (
                "crop-none",
                "fc-crop-none",
                "Keeps the whole frame, {{w}} × {{h}} pixels. Drag the box or its corners to crop.",
            ),
            ("crop-keeps", "fc-crop-keeps", "Keeps {{w}} × {{h}} pixels of {{fw}} × {{fh}}."),
            ("crop-whole", "fc-crop-whole", "The crop holds for the whole clip."),
        ],
    );
    let aspects: String = ASPECTS
        .iter()
        .map(|(id, _)| {
            let label = match *id {
                "free" => f.s("fc-crop-aspect-free", "Free"),
                "original" => f.s("fc-crop-aspect-original", "Original shape"),
                other => other.to_owned(),
            };
            format!(r#"<option value="{id}">{label}</option>"#)
        })
        .collect();
    let pixel = |key: &str, label: String| {
        format!(
            r#"<label class="tlp-f"><span>{label}</span><input class="tlp-native" type="number" inputmode="numeric" dir="ltr" step="1" data-k="{key}"></label>"#
        )
    };
    let corners: String = ["nw", "ne", "sw", "se"]
        .iter()
        .map(|c| format!(r#"<span class="tlp-corner" data-handle="{c}"></span>"#))
        .collect();
    format!(
        r#"<template data-tpl="crop"><div class="tlp-crop"><div class="tlp-frame" dir="ltr"><video muted playsinline preload="auto" aria-label="{video_label}" hidden></video><img alt="{image_label}" draggable="false" hidden><div class="tlp-over" data-p="over" hidden><div class="tlp-box" data-handle="move">{corners}</div></div></div><p class="t-body" data-p="unreadable" hidden>{unreadable}</p><div data-p="fields" hidden><div class="tlp-controls">{shape}<button type="button" data-slot="button" data-variant="ghost" class="{GHOST_SM}" data-act="crop-reset">{reset_icon}<span>{reset}</span></button></div><div class="tlp-pixels">{w}{h}{x}{y}</div><p class="t-body" data-p="keeps" aria-live="polite"></p></div></div></template>"#,
        video_label = f.s("fc-crop-preview-video", "A frame of the video being cropped"),
        image_label = f.s("fc-crop-preview", "The picture being cropped"),
        unreadable = f.s(
            "fc-crop-unreadable",
            "This browser cannot show this file, so it cannot be cropped here. Convert it to MP4 first, then crop that."
        ),
        shape = native(&f.s("fc-crop-aspect", "Shape"), "aspect", &aspects),
        reset_icon = markup(Icon::RotateCcw, ""),
        reset = f.s("fc-crop-reset", "Keep the whole frame"),
        w = pixel("width", f.s("fc-crop-width", "Width (px)")),
        h = pixel("height", f.s("fc-crop-height", "Height (px)")),
        x = pixel("x", f.s("fc-crop-left", "From the left (px)")),
        y = pixel("y", f.s("fc-crop-top", "From the top (px)")),
    )
}

/// The files and what is done with all of them.
fn files(f: &mut Form, title: &str, start: &str, again: &str) -> String {
    let actions = [
        button("stop", &f.s("fc-stop", "Stop"), Some(Icon::Square), Look::Default, "hidden"),
        button("start", start, Some(Icon::Play), Look::Primary, "hidden"),
        button("again", again, Some(Icon::RotateCcw), Look::Default, "hidden"),
        button("zip-all", &f.s("fc-download-all", "Download all as ZIP"), Some(Icon::Archive), Look::Default, "hidden"),
        button("clear-done", &f.s("fc-clear-done", "Clear finished"), None, Look::Ghost, "hidden"),
        button("clear-all", &f.s("fc-clear-all", "Clear all"), None, Look::Ghost, ""),
    ]
    .concat();
    when(
        "files",
        &section(
            title,
            "",
            &format!(
                r#"<p class="t-meta" role="status" data-if="load" data-o="load" hidden></p><ul class="tlp-rows" data-p="rows"></ul><div class="tl-buttons">{actions}</div>"#
            ),
        ),
    )
}

/// The comforts, kept on this device.
fn comforts(f: &mut Form, auto_start: bool) -> String {
    let start = if auto_start {
        switch("pref-autoStart", &f.s("fc-pref-auto-start", "Start as soon as files are added"), false, "")
    } else {
        String::new()
    };
    let body = format!(
        r#"<div class="tlp-switches">{start}{}<div class="tlp-sound">{}{}</div>{}</div><p class="t-meta" role="status" data-if="blocked" hidden>{}</p>"#,
        switch("pref-autoDownload", &f.s("fc-pref-auto-download", "Download each file when it is done"), false, ""),
        switch("pref-sound", &f.s("fc-pref-sound", "Play a soft sound when everything is done"), true, ""),
        button("hear", &f.s("fc-pref-sound-test", "Hear it"), None, Look::Ghost, ""),
        switch("pref-notify", &f.s("fc-pref-notify", "Notify me when done while I am in another tab"), false, ""),
        f.s(
            "fc-pref-notify-blocked",
            "This browser has notifications turned off for this site. Allow them in the site settings to use this."
        ),
    );
    section(&f.s("fc-when-done", "When it is done"), "", &body)
}

fn options(values: &[f64], label: impl Fn(f64) -> String) -> Vec<(String, String)> {
    values.iter().map(|v| (v.to_string(), label(*v))).collect()
}

fn choose(name: &str, label: &str, value: &str, options: &[(String, String)]) -> String {
    let options: Vec<(&str, String)> = options.iter().map(|(v, l)| (v.as_str(), l.clone())).collect();
    select(name, label, value, &options)
}

fn named(list: &[(&str, String)]) -> Vec<(String, String)> {
    list.iter().map(|(v, l)| ((*v).to_owned(), l.clone())).collect()
}

/// A part of the settings only some choices leave on show (`data-only`).
fn only(rule: &str, body: String) -> String {
    format!(r#"<div data-only="{rule}">{body}</div>"#)
}

fn slider(f: &mut Form, name: &str, say: &str, key: &str, english: &'static str, min: u8, value: u8) -> String {
    let words = f.t.s(key, english);
    f.say(say, words);
    let label = crate::calc::html::esc(&words.replace("{{q}}", &value.to_string()));
    format!(
        r#"<div class="tl-field"><label class="tlp-f" for="tl-{name}"><span data-o="{name}-label">{label}</span></label><input id="tl-{name}" class="tlp-slider" type="range" min="{min}" max="100" step="1" value="{value}" data-f="{name}"></div>"#
    )
}

fn group(f: &mut Form, name: &str, title: &str, simple: String, advanced: String) -> String {
    let advanced = if advanced.is_empty() {
        String::new()
    } else {
        format!(
            r#"<button type="button" data-slot="button" data-variant="ghost" class="{GHOST_SM} self-start" data-act="advanced" aria-expanded="false"><span>{}</span>{}</button><div class="tlp-settings" data-p="advanced" hidden>{advanced}</div>"#,
            f.s("fc-advanced", "Advanced settings"),
            markup(Icon::ChevronDown, "tlp-chevron"),
        )
    };
    format!(
        r#"<div data-group="{name}" hidden>{}</div>"#,
        section(title, "", &format!(r#"<div class="tlp-settings">{simple}</div>{advanced}"#))
    )
}

/// The settings for every kind of output, one group each; the browser shows the groups the files call for.
pub(super) fn settings(f: &mut Form) -> String {
    f.say(
        "hdr-hint",
        f.t.s(
            "fc-remove-hdr-hint",
            "Gives standard colours that look right on every screen. HDR left in can look grey and washed out.",
        ),
    );
    f.say("hdr-maybe", f.t.s("fc-remove-hdr-maybe", "A video here does not say if it is HDR. It is checked as it converts, and standard video keeps its colours."));
    let quality = named(&[
        ("small", f.s("fc-q-small", "Smaller file")),
        ("balanced", f.s("fc-q-balanced", "Balanced")),
        ("high", f.s("fc-q-high", "Higher quality")),
    ]);
    let original = f.s("fc-original", "Original");
    let automatic = f.s("fc-automatic", "Automatic");
    let width = f.s("fc-width", "Width");
    let fps = f.s("fc-fps", "Frame rate");
    let kbps = |b: f64| format!("{b} kbps");
    let widths = options(st::GIF_WIDTHS, |w| if w == 0.0 { original.clone() } else { format!("{w} px") });

    let hdr = format!(
        r#"<div data-group="hdr" hidden>{}</div>"#,
        section(
            &f.s("fc-set-hdr", "HDR video"),
            "",
            &format!(
                r#"<div data-only="hdr-removable"><div class="flex min-h-11 items-center gap-3"><button type="button" role="switch" aria-checked="true" aria-labelledby="tlp-hdr-label" data-f="s-video-removeHdr" data-slot="switch" class="{}"><span aria-hidden="true" class="{}"></span></button><span class="flex min-w-0 flex-col"><span id="tlp-hdr-label" class="t-body">{}</span><span class="t-meta" data-o="hdr-hint"></span></span></div></div><p class="t-meta" data-only="hdr-copied">{}</p>"#,
                crate::ui::history::switch_class(true),
                crate::ui::history::thumb_class(true),
                f.s("fc-remove-hdr", "Remove HDR"),
                f.s("fc-hdr-copied", "Videos cut or copied without re-encoding stay in HDR."),
            ),
        )
    );

    let resolutions = options(st::RESOLUTIONS, |r| {
        if r == 0.0 {
            original.clone()
        } else if r == 2160.0 {
            "4K (2160p)".to_owned()
        } else {
            format!("{r}p")
        }
    });
    let codecs = named(&[
        ("auto", automatic.clone()),
        ("h264", "H.264".to_owned()),
        ("vp8", f.s("fc-codec-vp8", "VP8 (MKV and WebM)")),
        ("copy", f.s("fc-codec-copy", "Copy streams (fast, no re-encoding)")),
    ]);
    let speeds = named(&[
        ("fastest", f.s("fc-speed-fastest", "Fastest (larger file)")),
        ("fast", f.s("fc-speed-fast", "Fast")),
        ("medium", f.s("fc-speed-medium", "Medium")),
        ("slow", f.s("fc-speed-slow", "Slow (smaller file)")),
    ]);
    let video = group(
        f,
        "video",
        &f.s("fc-set-video", "Video settings"),
        [
            only("free", choose("s-video-quality", &f.s("fc-quality", "Quality"), "balanced", &quality)),
            choose("s-video-resolution", &f.s("fc-resolution", "Resolution"), "0", &resolutions),
        ]
        .concat(),
        [
            choose("s-video-codec", &f.s("fc-codec", "Video codec"), "auto", &codecs),
            choose("s-video-speed", &f.s("fc-speed", "Encoder speed"), "fast", &speeds),
            only(
                "free",
                field(
                    "s-video-crf",
                    &f.s("fc-crf", "Constant quality (CRF)"),
                    &bare("s-video-crf", "number", "", r#"inputmode="numeric" dir="ltr" min="0" max="51" step="1""#),
                    &f.s("fc-crf-hint", "Lower is better and larger. Empty follows the quality."),
                ),
            ),
            choose(
                "s-video-fps",
                &fps,
                "0",
                &options(&[0.0, 15.0, 24.0, 25.0, 30.0, 50.0, 60.0], |r| {
                    if r == 0.0 { original.clone() } else { format!("{r} fps") }
                }),
            ),
            only(
                "free",
                choose(
                    "s-video-audioBitrate",
                    &f.s("fc-audio-bitrate", "Sound bitrate"),
                    "128",
                    &options(st::AUDIO_BITRATES, kbps),
                ),
            ),
            format!(
                "<div>{}{}</div>",
                switch("s-video-removeAudio", &f.s("fc-remove-audio", "Remove the sound"), false, ""),
                switch("s-video-stripMetadata", &f.s("fc-strip-meta", "Remove metadata (place, device)"), true, ""),
            ),
        ]
        .concat(),
    );

    let channels = named(&[
        ("original", original.clone()),
        ("mono", f.s("fc-mono", "Mono")),
        ("stereo", f.s("fc-stereo", "Stereo")),
    ]);
    let channels_label = f.s("fc-channels", "Channels");
    let mut bitrates = vec![("auto".to_owned(), automatic.clone())];
    bitrates.extend(options(st::AUDIO_BITRATES, kbps));
    let rates = options(st::SAMPLE_RATES, |r| {
        if r == 0.0 {
            original.clone()
        } else if r % 1000.0 != 0.0 {
            format!("{:.2} kHz", r / 1000.0)
        } else {
            format!("{} kHz", r / 1000.0)
        }
    });
    // Under a size limit the quality and bitrate follow the size, so the channels move up to take their place.
    let audio = group(
        f,
        "audio",
        &f.s("fc-set-audio", "Audio settings"),
        [
            only("free", choose("s-audio-quality", &f.s("fc-quality", "Quality"), "balanced", &quality)),
            choose("s-audio-channels", &channels_label, "original", &channels),
        ]
        .concat(),
        [
            only("free", choose("s-audio-bitrate", &f.s("fc-bitrate", "Bitrate (lossy formats)"), "auto", &bitrates)),
            choose("s-audio-sampleRate", &f.s("fc-sample-rate", "Sample rate"), "0", &rates),
            choose(
                "s-audio-bitDepth",
                &f.s("fc-bit-depth", "Bit depth (WAV and FLAC)"),
                "16",
                &named(&[("16", "16-bit".into()), ("24", "24-bit".into())]),
            ),
            format!(
                "<div>{}{}</div>",
                switch("s-audio-normalize", &f.s("fc-normalize", "Even out the loudness"), false, ""),
                switch("s-audio-stripMetadata", &f.s("fc-strip-tags", "Remove tags (title, artist)"), false, ""),
            ),
        ]
        .concat(),
    );

    let colours: Vec<(String, String)> =
        [256, 128, 64, 32, 16].iter().map(|c| (c.to_string(), c.to_string())).collect();
    let dithers = named(&[
        ("sierra2_4a", f.s("fc-dither-smooth", "Smooth (Sierra)")),
        ("floyd_steinberg", "Floyd–Steinberg".to_owned()),
        ("bayer", f.s("fc-dither-pattern", "Patterned (Bayer, smaller)")),
        ("none", f.s("fc-dither-none", "None (flat colour)")),
    ]);
    let webp = slider(f, "s-animation-quality", "webp-quality", "fc-webp-quality", "WebP quality: {{q}}", 1, 75);
    let animation = group(
        f,
        "animation",
        &f.s("fc-set-animation", "GIF and animation settings"),
        [
            choose("s-animation-fps", &fps, "12", &options(st::GIF_FPS, |r| format!("{r} fps"))),
            choose("s-animation-width", &width, "480", &widths),
        ]
        .concat(),
        [
            choose("s-animation-colors", &f.s("fc-colors", "Colours (GIF)"), "256", &colours),
            choose("s-animation-dither", &f.s("fc-dither", "Dithering (GIF)"), "sierra2_4a", &dithers),
            webp,
            number(
                "s-animation-secondsPerImage",
                &f.s("fc-seconds-per-image", "Seconds per picture (when combining)"),
                "0.5",
                r#"min="0.05" max="10" step="0.05""#,
            ),
            switch("s-animation-loop", &f.s("fc-loop", "Loop forever"), true, ""),
        ]
        .concat(),
    );

    let every = f.t.s("fc-frames-every", "One every {{s}} seconds");
    let per = f.t.s("fc-frames-per-second", "{{n}} per second");
    let all_frames = f.s("fc-frames-all", "Every frame");
    let frame_rates = options(st::FRAME_RATES, |r| {
        if r == 0.0 {
            all_frames.clone()
        } else if r < 1.0 {
            every.replace("{{s}}", &(1.0 / r).round().to_string())
        } else {
            per.replace("{{n}}", &r.to_string())
        }
    });
    let frames = group(
        f,
        "frames",
        &f.s("fc-set-frames", "Frame settings"),
        [
            choose("s-frames-fps", &f.s("fc-frames-rate", "Frames to take"), "1", &frame_rates),
            choose("s-frames-width", &width, "0", &widths),
        ]
        .concat(),
        number("s-frames-maxFrames", &f.s("fc-max-frames", "Most frames"), "500", r#"min="1" max="5000" step="1""#),
    );

    let quality_slider = slider(f, "s-image-quality", "image-quality", "fc-image-quality", "Quality: {{q}}", 10, 85);
    let icons: String = st::ICO_SIZES
        .iter()
        .map(|size| {
            format!(
                r#"<label class="tlp-check t-body"><input type="checkbox" data-k="ico" value="{size}">{size}</label>"#
            )
        })
        .collect();
    let image = group(
        f,
        "image",
        &f.s("fc-set-image", "Picture settings"),
        [
            only("free", quality_slider),
            choose(
                "s-image-maxSide",
                &f.s("fc-longest-side", "Longest side"),
                "0",
                &options(st::IMAGE_SIDES, |s| if s == 0.0 { original.clone() } else { format!("{s} px") }),
            ),
        ]
        .concat(),
        [
            number("s-image-width", &f.s("fc-exact-width", "Exact width (px, 0 for auto)"), "0", r#"min="0" step="1""#),
            number(
                "s-image-height",
                &f.s("fc-exact-height", "Exact height (px, 0 for auto)"),
                "0",
                r#"min="0" step="1""#,
            ),
            input("s-image-background", &f.s("fc-background", "Background for JPEG and BMP"), "color", "#ffffff", ""),
            only(
                "frame",
                input(
                    "s-frames-at",
                    &f.s("fc-frame-at", "One frame: time to take it at"),
                    "text",
                    "",
                    r#"placeholder="0:00""#,
                ),
            ),
            format!(
                r#"<fieldset class="tlp-icons"><legend class="t-label">{}</legend>{icons}</fieldset>"#,
                f.s("fc-ico-sizes", "Icon sizes (ICO)")
            ),
        ]
        .concat(),
    );

    let indents = named(&[
        ("2", f.s("fc-indent-2", "2 spaces")),
        ("4", f.s("fc-indent-4", "4 spaces")),
        ("0", f.s("fc-indent-0", "One line (JSON)")),
    ]);
    let delimiters = named(&[
        (",", f.s("fc-delim-comma", "Comma")),
        (";", f.s("fc-delim-semicolon", "Semicolon")),
        ("\t", f.s("fc-delim-tab", "Tab")),
        ("|", f.s("fc-delim-pipe", "Pipe")),
    ]);
    let data = group(
        f,
        "data",
        &f.s("fc-set-data", "Data settings"),
        choose("s-data-indent", &f.s("fc-indent", "Indent"), "2", &indents),
        [
            choose("s-data-csvDelimiter", &f.s("fc-delimiter", "CSV separator"), ",", &delimiters),
            format!(
                "<div>{}{}{}</div>",
                switch("s-data-csvHeader", &f.s("fc-csv-header", "First CSV row names the columns"), true, ""),
                switch("s-data-csvInfer", &f.s("fc-csv-infer", "Read numbers and true or false"), true, ""),
                switch(
                    "s-data-csvGuard",
                    &f.s("fc-csv-guard", "Keep spreadsheets from running formulas in the CSV"),
                    true,
                    ""
                ),
            ),
        ]
        .concat(),
    );
    [hdr, video, audio, animation, frames, image, data].concat()
}

/// What every queue needs, once.
pub(super) fn queue_parts(f: &mut Form) -> String {
    say_all(f, WORDS);
    [row_template(f), preview_template(f)].concat()
}

/// The way in, and a made-up file to try the tool with.
fn way_in(f: &mut Form, drop: String) -> String {
    let example = button("example", &f.s("fc-try-example", "Try an example"), None, Look::Ghost, "");
    format!(r#"<div class="tlp-way">{drop}<div class="tlp-example">{example}</div></div>"#)
}

/// What each kind of file can become, as the empty converter shows it.
fn outputs(f: &Form) -> String {
    let rows: String = [
        (Kind::Video, f.s("fc-kind-video", "Video")),
        (Kind::Audio, f.s("fc-kind-audio", "Audio")),
        (Kind::Animation, f.s("fc-kind-animation", "GIF")),
        (Kind::Image, f.s("fc-kind-image", "Picture")),
        (Kind::Data, f.s("fc-kind-data", "Data")),
    ]
    .into_iter()
    .map(|(kind, label)| {
        let mut labels: Vec<&str> = targets_for(kind).into_iter().map(|id| target(id).label).collect();
        // Frames and a single frame are the same pictures.
        let mut seen = std::collections::HashSet::new();
        labels.retain(|label| seen.insert(*label));
        format!(r#"<div><dt>{label}</dt><dd dir="ltr">{}</dd></div>"#, labels.join(" · "))
    })
    .collect();
    format!(r#"<dl class="tlp-outputs" data-p="empty">{rows}</dl>"#)
}

/// A stage: its reading, the way in, and the editor of the one file.
fn stage(f: &mut Form, kind: &str, figure: &str, sub: &str, drop: String, refused: String) -> String {
    let drop = way_in(f, drop);
    format!(
        r#"<section class="tlp-stage" data-stage="{kind}">{}{}{drop}{refused}<div data-p="stage-editor"></div><p class="t-body tlp-locked" data-if="locked" hidden></p></section>"#,
        reading(figure, sub),
        rail(),
    )
}

pub fn crop(f: &mut Form) -> String {
    say_all(
        f,
        &[
            ("notify-title", "fx-notify-title", "Your crop is ready"),
            ("notify-body", "fx-notify-body", "The cropped file has been saved."),
            ("working-title", "fx-title-working", "{{percent}}% cropping"),
            ("add-more", "fx-replace", "Choose another file"),
            ("locked", "fx-locked", "The crop is being made. Stop it to change the box."),
        ],
    );
    let drop = drop_zone(
        f,
        "in",
        &f.s("fx-drop-label", "Choose a picture, GIF or video"),
        &f.s("fx-drop-hint", "The file stays on this device. A new file replaces the one here."),
        &f.s("fx-choose", "Choose a file"),
        "image/*,video/*,.mkv,.avi,.heic,.heif",
        false,
    );
    let refused = refused(&f.s("fx-refused", "The cropper takes pictures, GIFs and video."));
    [
        stage(f, "crop", "0 × 0", "", drop, refused),
        files(f, &f.s("fx-output", "Save"), &f.s("fx-start", "Crop"), &f.s("fx-start-again", "Crop it again")),
        settings(f),
        comforts(f, false),
        queue_parts(f),
        crop_template(f),
    ]
    .concat()
}

pub fn clip(f: &mut Form) -> String {
    say_all(
        f,
        &[
            ("notify-title", "fk-notify-title", "Your clip is ready"),
            ("notify-body", "fk-notify-body", "The clip has been saved."),
            ("working-title", "fk-title-working", "{{percent}}% clipping"),
            ("add-more", "fk-replace", "Choose another file"),
            ("locked", "fk-locked", "The clip is being made. Stop it to change the times."),
        ],
    );
    let drop = drop_zone(
        f,
        "in",
        &f.s("fk-drop-label", "Choose a video, sound or GIF"),
        &f.s("fk-drop-hint", "The file stays on this device. A new file replaces the one here."),
        &f.s("fk-choose", "Choose a file"),
        "video/*,audio/*,image/gif,.mkv,.avi,.flac,.opus",
        false,
    );
    let refused = refused(&f.s("fk-refused", "The clipper takes video, sound and GIFs."));
    [
        stage(f, "clip", "0:00", "", drop, refused),
        files(f, &f.s("fk-output", "Save"), &f.s("fk-start", "Make the clip"), &f.s("fk-start-again", "Make it again")),
        settings(f),
        comforts(f, false),
        queue_parts(f),
        clip_template(f),
    ]
    .concat()
}

/// The two lengths of the compressor's stage: what went in and what came out.
fn weights(f: &mut Form, limit: &str) -> String {
    let before = f.t.s("fc-preview-before", "Before · {{size}}");
    f.say("weigh-before", before);
    let after = f.t.s("fc-preview-after", "After · {{size}}");
    f.say("weigh-after", after);
    let said = |words: &str, size: &str| crate::calc::html::esc(&words.replace("{{size}}", size));
    format!(
        r#"<div class="tlp-weights" data-p="weights" data-empty><div class="tlp-weight" data-w="before"><span class="t-meta">{}</span><i></i></div><div class="tlp-weight" data-w="after"><span class="t-meta">{}</span><i></i></div></div>"#,
        said(before, "—"),
        said(after, limit),
    )
}

fn shrink(f: &mut Form) -> String {
    say_all(
        f,
        &[
            ("notify-title", "fz-notify-title", "Your files are smaller"),
            ("notify-body", "fz-notify-body", "{{done}} compressed."),
            ("notify-failed", "fc-notify-body-failed", "{{done}} converted, {{failed}} could not be."),
            ("working-title", "fz-title-working", "{{percent}}% compressing"),
            ("add-more", "fc-add-more", "Add more files"),
        ],
    );
    let mb = f.t.s("fz-mb", "{{mb}} MB");
    let mut sizes: Vec<(String, String)> =
        PRESETS_MB.iter().map(|n| (n.to_string(), mb.replace("{{mb}}", &n.to_string()))).collect();
    sizes.push(("custom".into(), f.s("fz-size-custom", "Another size")));
    sizes.push(("none".into(), f.s("fz-size-none", "No limit, use the quality setting")));
    let custom = when(
        "custom",
        &format!(
            "{}{}",
            input("custom", &f.s("fz-size-custom-label", "Size"), "text", "", r#"placeholder="750 KB""#),
            error("size-bad", &f.s("fz-size-bad", "Write a size such as 750 KB, 3.5 MB or 1 GB.")),
        ),
    );
    let drop = drop_zone(
        f,
        "in",
        &f.s("fz-drop-label", "Choose files to make smaller"),
        &f.s("fz-drop-hint", "Video, audio, GIFs and pictures. Files stay on this device."),
        &f.s("fc-choose", "Choose files"),
        "",
        true,
    );
    let no_limit = f.t.s("fc-no-limit", "No limit");
    f.say("no-limit", no_limit);
    f.say("mb", mb);
    let stage = format!(
        r#"<section class="tlp-stage" data-stage="compress"><div class="tlp-limit"><div class="tlp-read"><p class="tlp-figure" dir="ltr"><bdi data-o="figure">{first}</bdi></p><p class="tlp-sub" data-if="under">{under}</p></div><div class="tlp-limit-pick">{pick}{custom}</div></div>{weights}{rail}<p class="t-meta">{hint}</p>{drop}{refused}</section>"#,
        drop = way_in(f, drop),
        first = mb.replace("{{mb}}", "8"),
        under = f.s("fz-size-limit", "Each file under"),
        pick = choose("limit", &f.s("fz-size", "Size"), "8", &sizes),
        weights = weights(f, &mb.replace("{{mb}}", "8")),
        rail = rail(),
        hint = f.s("fz-size-hint", "Video and sound are aimed at the size from their length and tried again smaller if they come out over. Lossless formats (WAV, FLAC, PNG) only get smaller through their own settings."),
        refused = refused(&f.s("fz-refused", "These files are not video, audio or pictures. Use Archive to compress any other file.")),
    );
    [
        stage,
        files(f, &f.s("fc-files", "Files"), &f.s("fz-start", "Compress"), &f.s("fz-start-again", "Compress again")),
        settings(f),
        comforts(f, true),
        queue_parts(f),
        clip_template(f),
    ]
    .concat()
}

fn archive(f: &mut Form) -> String {
    say_all(
        f,
        &[
            ("level", "fz-level", "Compression level {{level}}"),
            ("saved", "fz-before-after-saved", "{{before}} to {{after}}, {{percent}}% smaller"),
            (
                "grew",
                "fz-before-after-larger",
                "{{before}} to {{after}}. These files were compressed already, so they did not get smaller.",
            ),
            ("download-file", "fz-download-name", "Download {{name}}"),
        ],
    );
    let drop = drop_zone(
        f,
        "pack",
        &f.s("fz-archive-drop", "Choose files to archive"),
        &f.s("fz-archive-hint", "Any kind of file. They stay on this device."),
        &f.s("fc-choose", "Choose files"),
        "",
        true,
    );
    let stage = format!(
        r#"<section class="tlp-stage" data-stage="archive"><div class="tlp-read"><p class="tlp-figure" dir="ltr"><bdi data-o="packed-figure">0 B</bdi></p><p class="tlp-sub" data-o="packed-sub" aria-live="polite"></p></div>{}{drop}</section>"#,
        weights(f, "—"),
    );
    let list = when(
        "packing",
        &section(
            &f.s("fc-files", "Files"),
            &button("unpack-all", &f.s("fc-clear-all", "Clear all"), None, Look::Ghost, ""),
            r#"<ul class="tlp-list" data-p="pack-list"></ul>"#,
        ),
    );
    let formats = named(&[
        ("zip", f.s("fz-format-zip", "ZIP, every file in one archive")),
        ("gzip", f.s("fz-format-gzip", "GZIP (.gz), each file on its own")),
        ("zlib", f.s("fz-format-zlib", "zlib (.zz), each file on its own")),
        ("deflate", f.s("fz-format-deflate", "Raw Deflate, each file on its own")),
    ]);
    let level = f.t.s("fz-level", "Compression level {{level}}").replace("{{level}}", "6");
    let form = section(
        &f.s("fz-archive-settings", "Archive"),
        "",
        &format!(
            r#"<div class="tlp-settings">{format}{name}<div class="tl-field"><label class="tlp-f" for="tl-level"><span data-o="level-label">{level}</span></label><input id="tl-level" class="tlp-slider" type="range" min="0" max="9" step="1" value="6" data-f="level"><p class="t-meta">{level_hint}</p></div></div>{pack}{failed}"#,
            format = choose("format", &f.s("fz-format", "Format"), "zip", &formats),
            name = only("zip", input("archive-name", &f.s("fz-archive-name", "Archive name"), "text", "archive", r#"dir="auto""#)),
            level_hint = f.s("fz-level-hint", "0 only stores the files, 9 is smallest and slowest. Video, music and photos are compressed already and barely shrink."),
            pack = button("pack", &f.s("fz-pack", "Make the archive"), Some(Icon::PackagePlus), Look::Primary, "disabled"),
            failed = error("pack-failed", &f.s("fz-pack-failed", "The archive could not be made. The files may be too large for the browser to hold at once.")),
        ),
    );
    let result =
        when("packed", &section(&f.s("fz-result", "Result"), "", r#"<ul class="tlp-list" data-p="packed-list"></ul>"#));
    let item = |act: &str, icon: Icon| {
        format!(
            r#"<template data-tpl="{act}"><li class="tlp-item"><span class="tlp-name" dir="auto"></span><span class="t-meta" data-p="value"></span>{}</li></template>"#,
            icon_button(act, icon, "", "")
        )
    };
    [stage, list, form, result, item("unpack", Icon::X), item("save-packed", Icon::Download)].concat()
}

pub fn compress(f: &mut Form) -> String {
    let strip = tabs(
        "mode",
        &f.s("fz-mode", "How to compress"),
        "shrink",
        &[
            ("shrink", f.s("fz-tab-shrink", "Make media smaller")),
            ("archive", f.s("fz-tab-archive", "Archive any files")),
        ],
    );
    let shrink = shrink(f);
    let archive = archive(f);
    [strip, panel("mode", "shrink", true, &shrink), panel("mode", "archive", false, &archive)].concat()
}

pub fn convert(f: &mut Form) -> String {
    say_all(
        f,
        &[
            ("notify-title", "fc-notify-title", "Your files are ready"),
            ("notify-body", "fc-notify-body", "{{done}} converted."),
            ("notify-failed", "fc-notify-body-failed", "{{done}} converted, {{failed}} could not be."),
            ("working-title", "fc-title-working", "{{percent}}% converting"),
            ("add-more", "fc-add-more", "Add more files"),
            (
                "combine-hint",
                "fc-combine-hint",
                "Play the {{n}} pictures in the list, in order, as one GIF or video. Set how long each one shows under Animation settings.",
            ),
        ],
    );
    let drop = drop_zone(
        f,
        "in",
        &f.s("fc-drop-label", "Choose files to convert"),
        &f.s("fc-drop-hint", "Video, audio, GIFs, pictures, and JSON, YAML, TOML or CSV. Files stay on this device."),
        &f.s("fc-choose", "Choose files"),
        "",
        true,
    );
    let refused = refused(&f.s("fc-refused", "These files are not a kind this tool can convert."));
    let large = format!(
        r#"<p class="t-meta" role="status" data-if="large" hidden>{}</p>"#,
        f.s(
            "fc-large",
            "Files over 1 GB may be more than the browser can hold in memory. Clip them shorter if one fails."
        )
    );
    let combined: Vec<(String, String)> =
        COMBINE_TARGETS.iter().map(|id| ((*id).to_owned(), target(id).label.to_owned())).collect();
    let combine = when(
        "combine",
        &section(
            &f.s("fc-combine", "Pictures into one animation"),
            "",
            &format!(
                r#"<p class="t-body text-site-text-muted" data-o="combine-hint"></p><div class="tlp-controls">{}{}</div>"#,
                choose("combine", &f.s("fc-combine-format", "Make a"), "gif", &combined),
                button("combine", &f.s("fc-combine-go", "Combine"), Some(Icon::Layers), Look::Default, ""),
            ),
        ),
    );
    let drop = way_in(f, drop);
    let outputs = outputs(f);
    let crossing = format!(
        r#"<section class="tlp-stage" data-stage="convert"><div class="tlp-read"><p class="tlp-figure tlp-cross" dir="ltr"><bdi data-o="from">—</bdi><span aria-hidden="true">→</span><span class="sr-only">&gt;</span><bdi data-o="to">—</bdi></p><p class="tlp-sub" data-o="sub" aria-live="polite" dir="auto"></p></div>{}{drop}{outputs}{refused}{large}</section>"#,
        rail(),
    );
    let privacy = format!(
        r#"<p class="t-meta">{}</p>"#,
        f.s("fc-privacy", "Converting happens in this browser with FFmpeg, so nothing is uploaded. Video and audio need a one-time download of about 10 MB.")
    );
    [
        crossing,
        files(
            f,
            &f.s("fc-files", "Files"),
            &f.s("fc-start-convert", "Convert"),
            &f.s("fc-start-again", "Convert again"),
        ),
        combine,
        settings(f),
        comforts(f, true),
        privacy,
        queue_parts(f),
        clip_template(f),
        crop_template(f),
    ]
    .concat()
}
