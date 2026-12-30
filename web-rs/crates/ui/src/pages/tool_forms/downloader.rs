//! `components/toolbox/social`: X, Instagram and TikTok posts, split into their pictures and videos.
//!
//! The work surface is the contact strip, as wide as the window: the link field across the top of it, and under it the
//! frames of every post (empty frames of the three shapes before the first). A post, a frame, a set of save options,
//! a finished file and a song's video are `<template>`s the browser copies; the clip and crop editors, the preview, the
//! settings and the queue's rows are the converter's own (`pictures.rs`). `browser/toolbox/downloader.rs` works it.

use crate::calc::tool::downloader::SOUNDTRACK_TARGETS;
use crate::calc::tool::pictures::formats::target;
use crate::icons::{Icon, markup};
use crate::pages::tool::*;
use crate::ui::button::{DEFAULT_SM, GHOST_ICON_SM, GHOST_SM, PRIMARY};
use crate::ui::history::{switch_class, thumb_class};

use super::pictures;

const WORDS: &[(&str, &str, &str)] = &[
    ("notify-title", "fc-notify-title", "Your files are ready"),
    ("notify-body", "fc-notify-body", "{{done}} converted."),
    ("notify-failed", "fc-notify-body-failed", "{{done}} converted, {{failed}} could not be."),
    ("working-title", "fc-title-working", "{{percent}}% converting"),
    ("looking", "sd-looking", "Opening the {{platform}} post"),
    ("err-not-found", "sd-err-not-found", "This post was deleted or is not public."),
    ("err-private", "sd-err-private", "This post is private, so it cannot be downloaded here."),
    ("err-no-media", "sd-err-no-media", "This post has no pictures or video."),
    ("err-unsupported", "sd-err-unsupported", "This is not a link to a post."),
    ("err-busy", "sd-err-busy", "Too many posts at once. Wait a minute, then try again."),
    ("err-connection", "sd-err-connection", "The connection failed. Check it and try again."),
    ("err-instagram", "sd-err-instagram", "Instagram did not let this site open the post."),
    ("err-refused", "sd-err-refused", "{{platform}} did not answer. Try again in a few minutes."),
    ("size-original", "sd-size-original", "Original"),
    ("item-picture", "sd-item-picture", "Picture {{n}}"),
    ("item-gif", "sd-item-gif", "GIF {{n}}"),
    ("item-video", "sd-item-video", "Video {{n}}"),
    ("item-size", "sd-item-size", "Size of {{name}}"),
    ("item-save", "sd-item-save", "Save {{name}}"),
    ("item-kept", "sd-item-kept", "{{platform}} shows this only in its own app."),
    ("format-own-named", "sd-format-own-named", "Original ({{format}})"),
    ("format-own", "sd-format-own", "Original"),
    ("group-pictures", "sd-group-pictures", "Pictures"),
    ("group-videos", "sd-group-videos", "Videos"),
    ("pick-none", "sd-pick-none", "Pick none"),
    ("pick-all", "sd-pick-all", "Pick all"),
    ("download-one", "fc-download", "Download"),
    ("save-picked", "sd-save-picked", "Download picked item"),
    ("save-zip", "sd-save-zip", "Download {{n}} as ZIP"),
    ("save-posts", "sd-save-posts", "Download every post ({{n}})"),
    ("converting", "sd-converting", "Converting {{n}} of {{total}}"),
    ("fetching", "sd-fetching", "Fetching {{n}} of {{total}}"),
    ("expired", "sd-expired", "These posts were opened over an hour ago. Remove them and paste the links again."),
    ("fetch-failed", "sd-fetch-failed", "A file could not be fetched. Try again, or pick another size."),
    ("music-open", "sd-music-open", "Add music"),
    ("music-close", "sd-music-close", "Close music"),
    ("music-untitled", "sd-music-untitled", "Sound of the post"),
    ("music-of-video", "sd-music-of-video", "Sound of video {{n}} by @{{author}}"),
    ("music-file", "sd-music-file", "An audio or video file"),
    (
        "music-named",
        "sd-music-named",
        "This post plays {{title}} by {{artist}}. Instagram does not hand out the song, so add a file of it, or paste a link to a reel or TikTok that uses it.",
    ),
    (
        "music-instagram",
        "sd-music-instagram",
        "Instagram does not hand out the song on a picture post. Add a file of it, or paste a link to a reel or TikTok that uses it.",
    ),
    ("music-failed", "sd-music-failed", "{{platform}} did not send this sound. Choose another one."),
];

fn toggle_words(off: &str, on: &str) -> String {
    format!(r#"<span data-when="off">{off}</span><span data-when="on" hidden>{on}</span>"#)
}

fn small(act: &str, icon: Option<Icon>, label: &str, class: &str, attrs: &str) -> String {
    let icon = icon.map(|i| markup(i, "")).unwrap_or_default();
    format!(
        r#"<button type="button" data-slot="button" class="{class}" data-act="{act}" {attrs}>{icon}<span>{label}</span></button>"#
    )
}

fn icon_only(act: &str, icon: Icon, label: &str, attrs: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM}" data-act="{act}" aria-label="{label}" title="{label}" {attrs}>{}</button>"#,
        markup(icon, "")
    )
}

fn switch_of(name: &str, label: &str) -> String {
    format!(
        r#"<div class="dl-switch"><button type="button" role="switch" aria-checked="false" aria-label="{label}" data-f="{name}" data-slot="switch" class="{}"><span aria-hidden="true" class="{}"></span></button><span class="t-body">{label}</span></div>"#,
        switch_class(false),
        thumb_class(false)
    )
}

/// Files on their way for a download: how far, and a way to stop.
fn work(f: &Form) -> String {
    format!(
        r#"<span class="dl-work" data-p="work" hidden><span class="t-meta" role="status"></span>{}</span>"#,
        small("halt", Some(Icon::Square), &f.s("fc-stop", "Stop"), GHOST_SM, "")
    )
}

/// A conversion of one item: what it is doing, or made.
fn job_template(f: &Form) -> String {
    format!(
        r#"<template data-tpl="job"><div class="dl-job"><p class="t-meta tlp-status" data-p="status" aria-live="polite"></p><p class="t-meta text-site-danger" data-p="over" hidden></p><div class="tlp-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" data-p="bar" hidden><i></i></div><details class="tlp-detail" data-p="detail" hidden><summary class="t-meta">{}</summary><pre dir="ltr" data-p="log"></pre><p class="t-meta">{}</p></details><div data-p="preview"></div></div></template>"#,
        toggle_words(
            &f.s("fc-detail-show", "Show the technical details"),
            &f.s("fc-detail-hide", "Hide the technical details")
        ),
        f.s("fc-detail-local", "These lines stay on this device unless you copy them."),
    )
}

fn post_template(f: &Form) -> String {
    let hand = format!(
        r#"<div class="dl-hand" data-p="hand" hidden><p class="t-body">{}</p><ol class="t-body"><li>{}</li><li>{}</li><li>{}</li></ol><a data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-p="embed" target="_blank" rel="noopener noreferrer">{}<span>{}</span></a><p class="t-meta">{}</p></div>"#,
        f.s("sd-hand-intro", "Your own browser can still open it. On a computer:"),
        f.s("sd-hand-open", "Open the embed page of the post."),
        f.s(
            "sd-hand-source",
            "Show its source: Ctrl+U, or on a Mac Command+U in Firefox and Option+Command+U in Chrome or Safari."
        ),
        f.s("sd-hand-paste", "Select all of it, copy it, and paste it on this page."),
        markup(Icon::ExternalLink, ""),
        f.s("sd-hand-button", "Open the embed page"),
        f.s(
            "sd-hand-private",
            "The source is read in this browser. Only the addresses of the files in it are sent to this site."
        ),
    );
    let retry = f.s("fc-retry", "Try again");
    let remove = f.s("sd-remove-post", "Remove this post");
    let open = f.s("sd-open-post", "Open the post");
    format!(
        r#"<template data-tpl="post"><li class="dl-post"><div class="dl-head"><div class="dl-names"><p class="dl-author"><bdi dir="ltr" data-p="author"></bdi></p><p class="t-meta" data-p="status"></p><p class="t-body dl-text" data-p="text" dir="auto" hidden></p><p class="t-meta dl-sound" data-p="sound" hidden>{music}<span></span></p></div><div class="dl-acts">{retry}<a data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM}" data-p="open" target="_blank" rel="noopener noreferrer" aria-label="{open}" title="{open}" hidden>{link}</a>{remove}</div></div>{hand}<div class="dl-loading" data-p="loading" aria-hidden="true"></div><div class="dl-body" data-p="body" hidden><div class="dl-pick" data-p="pickbar">{each}{pick}</div><ul class="dl-tiles" data-p="tiles"></ul><div class="dl-options" data-p="options"></div><div data-p="only-job"></div><div class="tl-buttons" data-p="actions">{save}{apart}{work}</div></div></li></template>"#,
        music = markup(Icon::Music, ""),
        retry = icon_only("retry", Icon::RotateCcw, &retry, "hidden"),
        link = markup(Icon::ExternalLink, ""),
        remove = icon_only("remove", Icon::X, &remove, ""),
        each = switch_of("each", &f.s("sd-each", "Set each item separately")),
        pick = small("pick", None, "", GHOST_SM, ""),
        save = small("save", Some(Icon::Download), &f.s("fc-download", "Download"), DEFAULT_SM, ""),
        apart = small("apart", Some(Icon::Files), &f.s("sd-save-apart", "Download separately"), DEFAULT_SM, "hidden"),
        work = work(f),
    )
}

fn tile_template() -> String {
    format!(
        r#"<template data-tpl="tile"><li class="dl-tile"><div class="dl-item"><label class="dl-frame"><img loading="lazy" decoding="async" hidden><span class="dl-blank" data-p="blank" aria-hidden="true">{images}</span><span class="dl-check" data-p="check"><input type="checkbox" data-k="pick"><span data-p="lock" aria-hidden="true" hidden>{lock}</span></span><span class="t-meta dl-badge" data-p="badge" hidden>{film}<span></span></span></label><div class="dl-sizes" data-p="sizes"><select class="tlp-native" data-k="quality" hidden></select><span class="t-meta" dir="ltr" data-p="only-size"></span><button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM}" data-act="save-one" hidden>{download}</button></div><p class="t-meta" data-p="kept" hidden></p></div><div data-p="options"></div><div data-p="job"></div></li></template>"#,
        images = markup(Icon::Images, ""),
        lock = markup(Icon::Lock, ""),
        film = markup(Icon::Film, ""),
        download = markup(Icon::Download, ""),
    )
}

fn options_template(f: &Form) -> String {
    let cut_clip = toggle_words(
        &[markup(Icon::Scissors, ""), f.s("fc-clip", "Clip")].concat(),
        &[markup(Icon::Scissors, ""), f.s("fc-clip-done", "Close clip")].concat(),
    );
    let cut_crop = toggle_words(
        &[markup(Icon::Crop, ""), f.s("fc-crop", "Crop")].concat(),
        &[markup(Icon::Crop, ""), f.s("fc-crop-done", "Close crop")].concat(),
    );
    format!(
        r#"<template data-tpl="options"><div class="dl-set" role="group"><p class="t-body dl-set-name" data-p="label" hidden></p><div class="dl-fields"><label class="tlp-f"><span>{save_as}</span><select class="tlp-native" data-k="format"></select></label><label class="tlp-f" data-p="size"><span>{max}</span><input class="tlp-native" type="number" inputmode="decimal" dir="ltr" min="0" step="any" data-k="max" placeholder="{any}"></label></div><button type="button" data-slot="button" data-variant="ghost" class="{GHOST_SM} dl-more-button" data-act="more" aria-expanded="false"><span>{advanced}</span>{chevron}</button><div class="dl-more" data-p="more" hidden><p class="t-meta" data-p="each-only" hidden>{each}</p><p role="alert" class="t-body text-site-danger" data-p="cut-failed" hidden>{failed}</p><p class="t-meta" role="status" data-p="cut-loading" hidden>{loading}</p><div class="tl-buttons" data-p="cuts" hidden><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="clip" aria-expanded="false" hidden>{cut_clip}</button><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="crop" aria-expanded="false" hidden>{cut_crop}</button></div><div data-p="editor" data-ed="clip"></div><div data-p="editor" data-ed="crop"></div><div data-p="settings"></div></div></div></template>"#,
        save_as = f.s("fc-save-as", "Save as"),
        max = f.s("fc-max-size", "Max size (MB)"),
        any = f.s("sd-size-any", "Original size"),
        advanced = f.s("sd-advanced", "Advanced options"),
        chevron = markup(Icon::ChevronDown, "tlp-chevron"),
        each = f.s("sd-cut-each", "To clip or crop, set each item separately."),
        failed = f.s("sd-cut-failed", "The file could not be fetched, so it cannot be clipped or cropped yet. Close these options and open them again."),
        loading = f.s("sd-cut-loading", "Fetching the file"),
    )
}

fn music(f: &mut Form) -> String {
    let targets: String =
        SOUNDTRACK_TARGETS.iter().map(|id| format!(r#"<option value="{id}">{}</option>"#, target(id).label)).collect();
    f.say_count(
        "share",
        "sd-music-share",
        "{{count}} picture for {{seconds}} seconds",
        "{{count}} pictures, {{seconds}} seconds each",
    );
    format!(
        r#"<section class="tl-part dl-music" data-if="music" hidden><h2 class="t-label">{title}</h2><label class="tlp-f"><span>{sound}</span><select class="tlp-native" data-k="sound"></select></label><p class="t-meta" data-o="instagram" hidden></p><div class="tl-buttons" data-if="own"><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="choose-sound">{upload}<span>{choose}</span></button><span class="t-meta dl-file-name" data-o="sound-name" dir="auto"></span><input type="file" class="sr-only" tabindex="-1" aria-hidden="true" accept="audio/*,video/*" data-k="sound-file"></div><p class="t-meta" role="status" data-if="sound-loading" hidden>{loading}</p><p role="alert" class="t-body text-site-danger" data-if="sound-failed" data-o="sound-failed" hidden></p><p role="alert" class="t-body text-site-danger" data-if="silent" hidden>{silent}</p><div class="dl-cut" data-if="sound-ready" hidden><div data-p="sound-editor"></div>{fade}<div class="dl-make"><label class="tlp-f"><span>{save_as}</span><select class="tlp-native" data-k="song-format">{targets}</select></label>{make}</div><p class="t-meta" aria-live="polite" data-o="share"></p></div></section>"#,
        title = f.s("sd-music", "Music for the pictures"),
        sound = f.s("sd-music-source", "Sound"),
        upload = markup(Icon::Upload, ""),
        choose = f.s("sd-music-choose", "Choose a file"),
        loading = f.s("sd-music-loading", "Fetching the sound"),
        silent = f.s("sd-music-silent", "This video has no sound. Choose another one."),
        fade = switch_of("fade", &f.s("sd-music-fade", "Fade out at the end")),
        save_as = f.s("fc-save-as", "Save as"),
        make = small("make", Some(Icon::Clapperboard), &f.s("sd-music-make", "Make video"), PRIMARY, ""),
    )
}

/// The empty strip: the three shapes a post's files come in.
fn strip() -> String {
    let frames: String = [("X", "16 / 9"), ("Instagram", "4 / 5"), ("TikTok", "9 / 16"), ("Instagram", "1 / 1")]
        .iter()
        .enumerate()
        .map(|(i, (site, shape))| {
            format!(
                r#"<li style="aspect-ratio: {shape}"><span dir="ltr">{}</span><span dir="ltr">{site}</span></li>"#,
                i + 1
            )
        })
        .collect();
    format!(r#"<ol class="dl-strip" data-if="empty" aria-hidden="true">{frames}</ol>"#)
}

pub fn downloader(f: &mut Form) -> String {
    for &(name, key, english) in WORDS {
        let words = f.t.s(key, english);
        f.say(name, words);
    }
    f.say_count("items", "sd-items", "{{count}} item", "{{count}} items");
    let way = format!(
        r#"<section class="dl-way" data-stage="way"><label class="dl-label" for="tl-links">{links}</label><textarea id="tl-links" data-slot="textarea" class="dl-field" data-f="links" rows="2" dir="ltr" spellcheck="false" autocapitalize="off" placeholder="https://www.instagram.com/p/…" aria-describedby="tl-links-hint"></textarea><p id="tl-links-hint" class="t-meta">{hint}</p><div class="tl-buttons">{get}{paste}</div><p role="alert" class="t-body text-site-danger" data-if="note-none" hidden>{none}</p><p role="alert" class="t-body text-site-danger" data-if="note-clipboard" hidden>{clipboard}</p><div class="dl-unsupported" role="alert" data-if="note-unsupported" hidden><p class="t-body text-site-danger">{unsupported}</p><p class="t-meta" dir="ltr" data-o="note-unsupported-links"></p></div></section>"#,
        links = f.s("sd-links", "Links to posts"),
        hint =
            f.s("sd-links-hint", "X, Instagram and TikTok. Paste one link, many, or a whole message with links in it."),
        get = small("get", Some(Icon::Search), &f.s("sd-get", "Get media"), PRIMARY, "disabled"),
        paste = small("paste", Some(Icon::ClipboardPaste), &f.s("sd-paste", "Paste"), DEFAULT_SM, ""),
        none = f.s("sd-no-links", "No link to an X, Instagram or TikTok post was found."),
        clipboard = f.s("sd-no-clipboard", "The browser did not share the clipboard. Paste into the field instead."),
        unsupported =
            f.s("sd-unsupported", "These links are not to a single post. Open the post and copy its own link."),
    );
    let posts = format!(
        r#"<section class="dl-posts" data-if="posts" hidden><div class="dl-bar"><h2 class="t-label">{title}</h2>{clear}</div><ul class="dl-list" data-p="list"></ul><p class="t-meta" role="status" data-if="load" data-o="load" hidden></p><div class="tl-buttons" data-if="all">{every}{music}{work}</div><p role="alert" class="t-body text-site-danger" data-if="failed" data-o="failed" hidden></p></section>"#,
        title = f.s("sd-posts", "Posts"),
        clear = small("clear", None, &f.s("sd-clear-posts", "Clear posts"), GHOST_SM, "hidden"),
        every = small("every", Some(Icon::Download), "", PRIMARY, "hidden"),
        music = small(
            "music",
            Some(Icon::Music),
            &f.s("sd-music-open", "Add music"),
            DEFAULT_SM,
            r#"aria-expanded="false""#
        ),
        work = work(f),
    );
    let actions = [
        small("song-stop", Some(Icon::Square), &f.s("fc-stop", "Stop"), DEFAULT_SM, "hidden"),
        small("song-start", Some(Icon::Play), &f.s("fc-start-convert", "Convert"), PRIMARY, "hidden"),
        small("song-again", Some(Icon::RotateCcw), &f.s("fc-start-again", "Convert again"), DEFAULT_SM, "hidden"),
        small("song-zip", Some(Icon::Archive), &f.s("fc-download-all", "Download all as ZIP"), DEFAULT_SM, "hidden"),
        small("song-clear-done", None, &f.s("fc-clear-done", "Clear finished"), GHOST_SM, "hidden"),
        small("song-clear-all", None, &f.s("fc-clear-all", "Clear all"), GHOST_SM, ""),
    ]
    .concat();
    let songs = format!(
        r#"<section class="tl-part dl-songs" data-if="songs" hidden><h2 class="t-label">{}</h2><ul class="tlp-rows" data-p="songs"></ul><div class="tl-buttons">{actions}</div></section>"#,
        f.s("fc-files", "Files")
    );
    let settings = format!(
        r#"<div data-p="settings-home"><div class="dl-settings" data-p="panel" hidden>{}</div></div>"#,
        pictures::settings(f)
    );
    let meta = format!(
        r#"<p class="t-meta">{}</p><p class="t-meta">{}</p>"#,
        f.s("sd-privacy", "This server opens the post and passes its files to you, and keeps none of them. X posts are looked up through FxTwitter. Converting happens in this browser."),
        f.s("sd-rights", "Public posts only. The pictures, video and music belong to the people who made them, so ask before you post them again."),
    );
    [
        way,
        strip(),
        posts,
        music(f),
        songs,
        settings,
        meta,
        post_template(f),
        tile_template(),
        options_template(f),
        job_template(f),
        pictures::queue_parts(f),
        pictures::clip_template(f),
        pictures::crop_template(f),
    ]
    .concat()
}
