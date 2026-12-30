//! `components/toolbox/pdf`: the text of a PDF changed where it is, erasing, drawing, signing, forms and pages.
//!
//! The work surface is the document: empty, one great sheet of paper to put a file on; with one open, its pages as wide
//! as the window on a desk, under a rail of tools. Everything with words is drawn here, hidden until it is wanted, and a
//! page, a list row and a notice are `<template>`s. `browser/toolbox/pdf.rs` works it.

use crate::calc::html::esc;
use crate::calc::tool::ocr::LANGUAGES;
use crate::icons::{Icon, markup};
use crate::pages::tool::*;
use crate::ui::button::{DEFAULT_SM, GHOST_ICON_SM, GHOST_SM, PRIMARY};

const ACCEPT: &str = "application/pdf,.pdf,image/*,.heic,.heif";
const PICTURES: &str = "image/*,.heic,.heif";

/// A button that is its icon alone, named for a reader and on hover.
fn icon(act: &str, label: &str, icon: Icon, attrs: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM}" data-act="{act}" aria-label="{label}" title="{label}" {attrs}>{}</button>"#,
        markup(icon, "")
    )
}

/// One of a few, as radios set side by side.
fn choice(name: &str, label: &str, at: &str, options: &[(&str, String)]) -> String {
    let options: String = options
        .iter()
        .map(|(value, word)| {
            let on = if *value == at { " checked" } else { "" };
            format!(
                r#"<label><input type="radio" name="pf-{name}" value="{value}" data-f="{name}"{on}><span>{word}</span></label>"#
            )
        })
        .collect();
    format!(r#"<div class="pf-choice" role="radiogroup" aria-label="{label}">{options}</div>"#)
}

/// A button on the tray of tools.
fn tool(mode: &str, label: &str, glyph: Icon, on: Option<bool>) -> String {
    let (act, pressed) = match on {
        Some(on) => ("mode", format!(r#" data-mode="{mode}" aria-pressed="{on}""#)),
        None => (mode, String::new()),
    };
    format!(r#"<button type="button" data-act="{act}"{pressed}>{}<span>{label}</span></button>"#, markup(glyph, ""))
}

fn colour(name: &str, label: &str, value: &str) -> String {
    format!(r#"<input type="color" class="pf-colour" data-f="{name}" aria-label="{label}" value="{value}">"#)
}

fn thickness(name: &str, label: &str) -> String {
    format!(
        r#"<input type="range" class="pf-thick" data-f="{name}" aria-label="{label}" min="0.5" max="30" step="0.5" value="2">"#
    )
}

pub fn pdf(f: &mut Form) -> String {
    for (name, key, english) in [
        (
            "err-connection",
            "pdf-err-connection",
            "Part of the editor could not be downloaded. Check the connection and try again.",
        ),
        (
            "err-password",
            "pdf-err-password",
            "This PDF opens with a password. The copy you save will have the same one.",
        ),
        ("err-owner", "pdf-err-owner", "The owner of this PDF does not allow changes. Their password unlocks it."),
        ("err-wrong", "pdf-err-wrong", "That password does not unlock this PDF. Try it again."),
        ("err-unreadable", "pdf-err-unreadable", "This file could not be opened. Try another PDF, or a PNG or JPEG."),
        ("close-title", "pdf-close-title", "Close without saving?"),
        ("close-body", "pdf-close-body", "The changes since the last save will be lost."),
        ("close", "pdf-close", "Close"),
        ("covered-title", "pdf-covered-title", "Some lines are only covered"),
        ("covered-save", "pdf-covered-save", "Save anyway"),
        ("saving", "pdf-saving", "Saving page {{done}} of {{total}}"),
        ("saved", "pdf-saved", "Saved"),
        ("page", "pdf-page", "Page {{number}}"),
        ("surface", "pdf-page-surface", "Contents of page {{number}}"),
        ("change-line", "pdf-change-line", "Change \"{{text}}\""),
        ("item-text", "pdf-item-text", "Text \"{{text}}\""),
        ("item-picture", "pdf-item-picture", "Picture"),
        ("item-ink", "pdf-item-ink", "Drawing"),
        ("item-erase", "pdf-item-erase", "Erased area"),
        ("field", "pdf-field", "Form field"),
        ("field-none", "pdf-field-none", "None"),
        ("font-own", "pdf-font-own", "As on the page"),
        ("font-sans", "pdf-font-sans", "Sans serif"),
        ("font-serif", "pdf-font-serif", "Serif"),
        ("font-mono", "pdf-font-mono", "Monospace"),
        ("place", "pdf-place", "Place of page {{number}}"),
        ("turn-left", "pdf-turn-left", "Turn page {{number}} left"),
        ("turn-right", "pdf-turn-right", "Turn page {{number}} right"),
        ("delete-page", "pdf-delete-page", "Delete page {{number}}"),
        ("downloading", "ocr-downloading", "Downloading the text reader once ({{size}})"),
        ("reading", "ocr-reading", "Reading the text"),
        (
            "ocr-connection",
            "ocr-err-connection",
            "The text reader could not be downloaded. Check the connection and try again.",
        ),
        (
            "ocr-outdated",
            "fc-err-outdated",
            "The site was updated while this page was open. Reload the page and add your files again.",
        ),
        ("ocr-memory", "ocr-err-memory", "The browser ran out of memory. Close other tabs, or try a smaller file."),
        ("ocr-locked", "ocr-err-locked", "This PDF needs a password. Save a copy without one and add that."),
        ("ocr-start", "ocr-err-start", "The text reader stopped. Try again, or use an up-to-date browser."),
        ("ocr-unreadable", "ocr-err-unreadable", "This file could not be opened. Try a PNG, a JPEG or a PDF."),
    ] {
        let words = f.t.s(key, english);
        f.say(name, words);
    }
    f.say_count("count", "pdf-count", "{{count}} page", "{{count}} pages");
    f.say_count(
        "covered",
        "pdf-covered-body",
        "On page {{pages}}, a line or drawing runs through an erased area. It is hidden there, but it is still in the file and someone could get it back.",
        "On pages {{pages}}, lines or drawings run through erased areas. They are hidden there, but they are still in the file and someone could get them back.",
    );
    let shared = crate::i18n::use_t("c-ui");
    let template = |key: &str, english: &'static str| shared.s(key, english).to_owned();
    f.say("move-up", &template("move-up", "Move up{{name}}"));
    f.say("move-down", &template("move-down", "Move down{{name}}"));

    let drop = drop_zone(
        f,
        "in",
        &f.s("pdf-drop", "Choose a PDF to edit"),
        &f.s("pdf-drop-hint", "Scans and photos of pages work too. Several files become one document."),
        &f.s("pdf-choose", "Choose files"),
        ACCEPT,
        true,
    );
    let way = format!(
        r#"<div class="pf-way" data-if="empty">{drop}<p class="t-meta" role="status" data-if="opening" hidden>{opening}</p></div>"#,
        opening = f.s("pdf-opening", "Opening the file"),
    );
    let failure = format!(
        r#"<div class="pf-notice" data-if="failure" hidden><p class="t-body" role="alert" data-o="failure"></p><form class="pf-unlock" data-if="locked" hidden><label class="tl-field"><span class="t-body">{password}</span><input type="password" data-slot="input" class="pf-input" data-f="password" autocomplete="off" dir="ltr"></label><button type="submit" data-slot="button" data-variant="primary" class="{PRIMARY}" data-act="unlock" disabled>{unlock}</button></form></div>"#,
        password = f.s("pdf-password", "Password"),
        unlock = f.s("pdf-unlock", "Open"),
    );

    let zooms: Vec<(&str, String)> = ["100", "150", "200", "300"].iter().map(|z| (*z, format!("{z}%"))).collect();
    let actions = format!(
        r#"<div class="pf-actions" role="toolbar" aria-label="{bar}">{undo}{redo}<span class="t-meta pf-status" role="status" data-o="status"></span><span class="pf-zoom" data-if="zoom">{zoom}</span>{save}</div>"#,
        bar = f.s("pdf-bar", "Undo and save"),
        undo = icon("undo", &f.s("pdf-undo", "Undo"), Icon::Undo2, "disabled"),
        redo = icon("redo", &f.s("pdf-redo", "Redo"), Icon::Redo2, "disabled"),
        zoom = pick("zoom", "100", &zooms, &format!(r#"aria-label="{}""#, f.s("pdf-zoom", "Zoom"))),
        save = button("save", &f.s("pdf-save", "Save"), Some(Icon::Save), Look::Primary, ""),
    );
    let tray = format!(
        r#"<div class="pf-tools" role="toolbar" aria-label="{tools}"><div class="pf-tray" data-p="tray" style="--pf-tool:0"><span class="pf-thumb" aria-hidden="true"></span>{edit}{text}{draw}{erase}</div><div class="pf-tray">{picture}{sign}</div></div>"#,
        tools = f.s("pdf-tools", "Tools"),
        edit = tool("edit", &f.s("pdf-tool-select", "Select"), Icon::MousePointer2, Some(true)),
        text = tool("text", &f.s("pdf-tool-text", "Text"), Icon::Type, Some(false)),
        draw = tool("draw", &f.s("pdf-tool-draw", "Draw"), Icon::PenLine, Some(false)),
        erase = tool("erase", &f.s("pdf-tool-erase", "Erase"), Icon::Eraser, Some(false)),
        picture = tool("picture", &f.s("pdf-tool-picture", "Picture"), Icon::ImagePlus, None),
        sign = tool("sign", &f.s("pdf-tool-sign", "Sign"), Icon::Signature, None),
    );

    let shapes = [
        ("pen", f.s("pdf-pen", "Pen")),
        ("marker", f.s("pdf-marker", "Marker")),
        ("line", f.s("pdf-line", "Line")),
        ("box", f.s("pdf-box", "Box")),
    ];
    let fills = [("paper", f.s("pdf-erase-paper", "Blank paper")), ("black", f.s("pdf-erase-black", "Black bar"))];
    let color = f.s("pdf-color", "Colour");
    let thick = f.s("pdf-thickness", "Thickness");
    let remove = icon("remove", &f.s("pdf-remove", "Remove"), Icon::Trash2, "");
    let fonts = [("sans", f.s("pdf-font-sans", "Sans serif"))];
    let text_options = format!(
        r#"<div class="pf-stack" data-if="opt-item-text" hidden><textarea data-slot="textarea" class="pf-text" data-f="text" rows="1" dir="auto" aria-label="{words}"></textarea><div class="pf-row"><span class="pf-font">{font}</span><input type="number" data-slot="input" class="pf-input pf-size" data-f="size" inputmode="decimal" min="3" max="400" step="0.5" dir="ltr" aria-label="{size}">{bold}{italic}{colour}{remove}</div></div>"#,
        words = f.s("pdf-text", "Text"),
        font = pick("font", "sans", &fonts, &format!(r#"aria-label="{}""#, f.s("pdf-font", "Font"))),
        size = f.s("pdf-size", "Text size"),
        bold = icon("bold", &f.s("pdf-bold", "Bold"), Icon::Bold, r#"aria-pressed="false""#),
        italic = icon("italic", &f.s("pdf-italic", "Italic"), Icon::Italic, r#"aria-pressed="false""#),
        colour = colour("textcolor", &color, "#000000"),
    );
    let what_left = f.s("pdf-erase-with", "What is left there");
    let options = format!(
        r#"<div class="pf-options" data-p="options"><p class="t-meta pf-hint" data-if="opt-edit">{edit_hint}</p><p class="t-meta pf-hint" data-if="opt-text" hidden>{text_hint}</p><div class="pf-stack" data-if="opt-draw" hidden>{shape}<div class="pf-row">{pen_colour}{pen_width}</div></div><div class="pf-stack" data-if="opt-erase" hidden>{erase_fill}<p class="t-meta">{erase_hint}</p></div>{text_options}<div class="pf-row" data-if="opt-item" hidden><span class="pf-row" data-if="opt-item-ink" hidden>{ink_colour}{ink_width}</span><span data-if="opt-item-erase" hidden>{item_fill}</span>{remove}</div></div>"#,
        edit_hint = f.s("pdf-edit-hint", "Select a line of text to change it."),
        text_hint = f.s("pdf-text-hint", "Select a place on a page for the text."),
        shape = choice("shape", &f.s("pdf-draw-with", "Draw with"), "pen", &shapes),
        pen_colour = colour("pencolor", &color, "#1a3fae"),
        pen_width = thickness("penwidth", &thick),
        erase_fill = choice("fill", &what_left, "paper", &fills),
        erase_hint = f.s("pdf-erase-hint", "Drag over an area. What was there leaves the saved file too."),
        ink_colour = colour("inkcolor", &color, "#1a3fae"),
        ink_width = thickness("inkwidth", &thick),
        item_fill = choice("itemfill", &what_left, "paper", &fills),
    );

    let pages_view = format!(
        r#"<div class="pf-stack"><div class="tl-buttons">{add}{blank}</div><input type="file" class="sr-only" tabindex="-1" aria-hidden="true" data-p="more" accept="{ACCEPT}" multiple><ol class="pf-list" data-p="list"></ol></div>"#,
        add = button("add-files", &f.s("pdf-add-files", "Add files"), Some(Icon::Plus), Look::Default, ""),
        blank = button("add-blank", &f.s("pdf-add-blank", "Add blank page"), Some(Icon::FilePlus2), Look::Default, ""),
    );
    let views = tabs(
        "view",
        &f.s("pdf-views", "Editor views"),
        "edit",
        &[("edit", f.s("pdf-view-edit", "Edit")), ("pages", f.s("pdf-view-pages", "Pages"))],
    );
    let editor = format!(
        r#"<div class="pf-editor" data-if="editor" hidden><header class="pf-title"><h2 class="t-heading" dir="auto" data-o="name"></h2>{close}</header><p class="pf-notice t-body" data-if="signed" hidden>{signed}</p>{views}<div class="pf-bar">{actions}<div class="pf-stack" data-if="tools">{tray}{options}</div></div>{save_failed}{picture_failed}<input type="file" class="sr-only" tabindex="-1" aria-hidden="true" data-p="picture" accept="{PICTURES}">{edit_panel}{pages_panel}<div data-if="searchable" hidden>{searchable}</div></div>"#,
        close = icon("close", &f.s("pdf-close-file", "Close file"), Icon::X, ""),
        signed =
            f.s("pdf-signed", "This PDF has a certificate signature. A changed copy will no longer count as signed."),
        save_failed = error(
            "save-failed",
            &f.s("pdf-save-failed", "The PDF could not be saved. Undo the last change and try again.")
        ),
        picture_failed = error(
            "picture-failed",
            &f.s("pdf-picture-failed", "That picture could not be opened. Try a PNG or a JPEG.")
        ),
        edit_panel = panel("view", "edit", true, r#"<div class="pf-desk" data-p="desk"></div>"#),
        pages_panel = panel("view", "pages", false, &pages_view),
        searchable = switch(
            "searchable",
            &f.s("pdf-searchable", "Searchable scans"),
            true,
            &f.s("pdf-searchable-hint", "The words that were read can be searched and copied in the saved file."),
        ),
    );
    let privacy = format!(
        r#"<p class="t-meta" data-if="empty">{}</p>"#,
        f.s("pdf-privacy", "Files are opened, changed and saved in this browser, and nothing is uploaded. Up to a few hundred pages works well.")
    );
    format!(r#"<div class="pf">{way}{failure}{editor}{privacy}{}</div>"#, templates(f))
}

/// What the browser copies: a page, its row in the list, and what stands over a scan.
fn templates(f: &mut Form) -> String {
    let sheet = format!(
        r#"<template data-tpl="sheet"><section class="pf-page"><div class="pf-caption"><h3 class="t-meta" data-p="label"></h3><span class="t-meta" role="status" data-p="busy" hidden>{matching}</span></div><div data-p="notice"></div><div class="pf-sheet" dir="ltr" data-p="sheet"><div class="pf-turned" data-p="turned"><div class="pf-blank" data-p="blank" aria-hidden="true"></div><div class="pf-under" data-p="host"></div><p class="t-body pf-damaged" data-p="damaged" hidden>{damaged}</p><svg class="pf-surface" data-p="surface" role="group" data-gesture=""><g data-g="content"></g><g data-g="marks"></g><g data-g="live"></g></svg><div class="pf-fields" data-p="fields"></div></div></div></section></template>"#,
        matching = f.s("pdf-matching", "Matching the letters"),
        damaged = f.s("pdf-page-damaged", "This page is damaged and cannot be drawn. It is saved as it was."),
    );
    let row = format!(
        r#"<template data-tpl="row"><li class="pf-item"><span class="pf-grip" aria-hidden="true" data-gesture="">{grip}</span><div class="pf-thumbbox"><div class="pf-sheet" dir="ltr" data-p="sheet"><div class="pf-under" data-p="host"></div><svg class="pf-surface" data-p="surface" aria-hidden="true"></svg></div></div><input type="number" data-slot="input" class="pf-input pf-place" inputmode="numeric" min="1" dir="ltr" data-p="place"><span class="pf-rowacts"><span class="pf-wide">{left}</span>{right}{delete}</span><span class="pf-moves">{up}{down}</span></li></template>"#,
        grip = markup(Icon::GripVertical, ""),
        left = icon("turn-left", "", Icon::RotateCcw, ""),
        right = icon("turn-right", "", Icon::RotateCw, ""),
        delete = icon("delete-page", "", Icon::Trash2, ""),
        up = icon("move-up", "", Icon::ChevronUp, ""),
        down = icon("move-down", "", Icon::ChevronDown, ""),
    );
    let languages: Vec<(&str, String)> = LANGUAGES.iter().map(|(code, name)| (*code, (*name).to_owned())).collect();
    let read = format!(
        r#"<button type="button" data-slot="button" data-variant="primary" class="{PRIMARY}" data-act="read">{}<span>{}</span></button>"#,
        markup(Icon::ScanText, ""),
        f.s("pdf-read", "Read the words"),
    );
    let scan = format!(
        r#"<template data-tpl="scan"><div class="pf-stack"><p class="t-body">{scan}</p><p role="alert" class="t-body text-site-danger" data-p="error" hidden></p><div class="pf-row pf-scanrow">{language}{read}</div></div></template>"#,
        scan = f.s("pdf-scan", "This page is a scan. Read its words to change them. That takes one download of 10 to 14 MB, and the page stays on this device."),
        language = select("language", &f.s("ocr-language", "Language of the text"), "eng", &languages),
    );
    let reading = format!(
        r#"<template data-tpl="reading"><div class="pf-row"><div class="pf-progress"><p class="t-meta" role="status" data-p="doing"></p><progress max="1" data-p="bar"></progress></div><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="stop">{}<span>{}</span></button></div></template>"#,
        markup(Icon::Square, ""),
        f.s("fc-stop", "Stop"),
    );
    let pictures = format!(
        r#"<template data-tpl="pictures"><div><button type="button" data-slot="button" data-variant="ghost" class="{GHOST_SM}" data-act="read">{}<span>{}</span></button><p role="alert" class="t-body text-site-danger" data-p="error" hidden></p></div></template><template data-tpl="none"><p class="t-meta">{}</p></template>"#,
        markup(Icon::ScanText, ""),
        f.s("pdf-read-pictures", "Read pictures"),
        f.s("pdf-read-none", "No words were found on this page."),
    );
    [sheet, row, scan, reading, pictures, sign(f)].concat()
}

/// The signature dialog's body.
fn sign(f: &mut Form) -> String {
    let how = [
        ("draw", f.s("pdf-sign-draw", "Draw")),
        ("type", f.s("pdf-sign-type", "Type")),
        ("picture", f.s("pdf-sign-picture", "Photo")),
    ];
    let inks = [("black", f.s("pdf-ink-black", "Black")), ("blue", f.s("pdf-ink-blue", "Blue"))];
    let error =
        esc(f.t.s("pdf-sign-none", "No signature was found in that picture. Try one with dark ink on white paper."));
    format!(
        r##"<template data-tpl="sign"><div class="flex flex-col gap-2 pr-11"><h2 data-dialog-title class="t-heading">{title}</h2></div><div class="pf-stack pf-sign">{how}<div data-how="draw"><svg class="pf-pad" role="img" aria-label="{pad}" data-gesture="" data-p="pad" viewBox="0 0 400 150"><line x1="24" x2="376" y1="112" y2="112" stroke="#9aa0a8" stroke-width="1"></line><path data-p="ink" fill="none" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"></path></svg></div><div class="pf-stack" data-how="type" hidden><label class="tl-field"><span class="t-body">{name}</span><input type="text" data-slot="input" class="pf-input" maxlength="80" autocomplete="name" data-p="name"></label><p class="pf-typed" aria-hidden="true" dir="auto" data-p="typed"></p></div><div class="pf-stack" data-how="picture" hidden><label class="tl-field"><span class="t-body">{photo}</span><input type="file" class="pf-input" accept="{PICTURES}" data-p="photo"></label><p role="alert" class="t-body text-site-danger" data-p="unread" hidden>{error}</p></div><div data-p="inks">{ink}</div><p class="t-meta">{note}</p><div class="pf-signfoot" data-p="foot">{clear}{add}</div></div></template>"##,
        title = f.s("pdf-sign-title", "Add a signature"),
        how = choice("how", &f.s("pdf-sign-how", "How to sign"), "draw", &how),
        pad = f.s("pdf-sign-pad", "Signing area"),
        name = f.s("pdf-sign-name", "Your name"),
        photo = f.s("pdf-sign-photo", "A photo of your signature on plain paper"),
        ink = choice("ink", &f.s("pdf-sign-ink", "Ink"), "black", &inks),
        note = f.s("pdf-sign-note", "This adds a picture of your signature. It is not a certificate signature."),
        clear = button("clear", &f.s("pdf-sign-clear", "Clear"), None, Look::Default, r#"data-p="clear" disabled"#),
        add = button("add", &f.s("pdf-sign-add", "Add to page"), None, Look::Primary, r#"data-p="add" disabled"#),
    )
}
