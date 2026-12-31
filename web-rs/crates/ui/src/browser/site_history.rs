//! /site-history in the browser (`components/site-history/SiteHistoryTimeline.tsx`): the filter, each entry's views,
//! and the frames. No frame is loaded until it is asked for, there is one to an entry, and Close removes it.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, KeyboardEvent};

use super::dom::{all, find, set_attr};
use super::listen;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".sh-page") else { return };
    let page = root.clone();
    listen(&root, "click", false, move |event| pressed(&page, &event));
    let page = root.clone();
    listen(&root, "keydown", false, move |event| key(&page, &event));
}

fn target(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn pressed(page: &Element, event: &Event) {
    if let Some(chip) = target(event, ".sh-chips > button") {
        filter(page, &attr(&chip, "data-kind"));
    } else if let Some(one) = target(event, ".sh-seg__one") {
        let Some(figure) = one.closest("figure").ok().flatten() else { return };
        show(page, &figure, &attr(&one, "data-view"), &attr(&figure, "data-frame"));
    } else if let Some(open) = target(event, "[data-open]") {
        let Some(figure) = open.closest("figure").ok().flatten() else { return };
        let view = attr(&figure, "data-view");
        // A frame has no picture of the navigator to go with it.
        let view = if view == "open" || view.is_empty() { "desktop".to_owned() } else { view };
        show(page, &figure, &view, &attr(&open, "data-open"));
    } else if let Some(shut) = target(event, "[data-shut]") {
        let Some(figure) = shut.closest("figure").ok().flatten() else { return };
        let view = attr(&figure, "data-view");
        let opener = attr(&figure, "data-frame");
        show(page, &figure, if view.is_empty() { "desktop" } else { &view }, "");
        if let Some(back) = find::<HtmlElement>(&figure, &["[data-open=", &opener, "]"].concat()) {
            let _ = back.focus();
        }
    } else if let Some(older) = target(event, "[data-older]") {
        for note in all::<Element>(page, ".sh-note[hidden]") {
            set_attr(&note, "hidden", None);
        }
        older.remove();
    }
}

/// Arrows move along a row of views or kinds, as along a tab strip.
fn key(page: &Element, event: &Event) {
    let Some(row) = target(event, ".sh-seg, .sh-chips") else { return };
    let Some(at) = target(event, "button") else { return };
    let buttons: Vec<HtmlElement> = all(&row, "button");
    let Some(here) = buttons.iter().position(|b| b.is_same_node(Some(&at))) else { return };
    let rtl = page.closest("[dir=rtl]").ok().flatten().is_some();
    let (back, on) = if rtl { ("ArrowRight", "ArrowLeft") } else { ("ArrowLeft", "ArrowRight") };
    let key = event.unchecked_ref::<KeyboardEvent>().key();
    let next = match key.as_str() {
        k if k == on => (here + 1) % buttons.len(),
        k if k == back => (here + buttons.len() - 1) % buttons.len(),
        "Home" => 0,
        "End" => buttons.len() - 1,
        _ => return,
    };
    event.prevent_default();
    let _ = buttons[next].focus();
    buttons[next].click();
}

/// One kind, or all: entries of others go, and months and core segments left empty go with them.
fn filter(page: &Element, kind: &str) {
    let all_kinds = kind == "all";
    for chip in all::<Element>(page, ".sh-chips > button") {
        set_attr(&chip, "aria-pressed", Some(if attr(&chip, "data-kind") == kind { "true" } else { "false" }));
    }
    for month in all::<Element>(page, ".sh-m") {
        let mut left = 0;
        for entry in all::<Element>(&month, ".sh-e") {
            let keep = all_kinds || attr(&entry, "data-kind") == kind;
            set_attr(&entry, "hidden", (!keep).then_some(""));
            left += usize::from(keep);
        }
        set_attr(&month, "hidden", (left == 0).then_some(""));
        let segment = [".sh-core li[data-month=\"", &attr(&month, "data-month"), "\"]"].concat();
        if let Some(segment) = find::<Element>(page, &segment) {
            set_attr(&segment, "hidden", (left == 0).then_some(""));
            if let Some(count) = find::<Element>(&segment, ".sh-core__n") {
                count.set_text_content(Some(&left.to_string()));
            }
            for tick in all::<Element>(&segment, ".sh-core__ticks > i") {
                set_attr(&tick, "hidden", (!all_kinds && attr(&tick, "data-kind") != kind).then_some(""));
            }
        }
    }
    // A silence between two months says nothing about one kind.
    for gap in all::<Element>(page, ".sh-gap") {
        set_attr(&gap, "hidden", (!all_kinds).then_some(""));
    }
}

fn filled(words: &str, pairs: &[(&str, &str)]) -> String {
    pairs.iter().fold(words.to_owned(), |text, (name, value)| text.replace(&["{{", name, "}}"].concat(), value))
}

/// Draws an entry's stage for a view (`desktop`, `mobile`, `open`) and a frame (`archive`, `live` or none).
fn show(page: &Element, figure: &Element, view: &str, frame: &str) {
    let Some(stage) = find::<Element>(figure, ".sh-stage") else { return };
    let title = attr(figure, "data-title");
    let shot = attr(figure, "data-shot");
    let commit = attr(figure, "data-commit");
    set_attr(figure, "data-view", Some(view));
    set_attr(figure, "data-frame", (!frame.is_empty()).then_some(frame));
    let size =
        if view == "desktop" || (view == "open" && attr(figure, "data-alt") == "both") { "desktop" } else { "mobile" };
    let mut view_name = String::new();
    for one in all::<Element>(figure, ".sh-seg__one") {
        let on = attr(&one, "data-view") == view;
        set_attr(&one, "aria-pressed", Some(if on { "true" } else { "false" }));
        // The navigator's picture is not offered beside a frame.
        set_attr(&one, "hidden", (!frame.is_empty() && attr(&one, "data-view") == "open").then_some(""));
        if on {
            view_name = one.text_content().unwrap_or_default().trim().to_owned();
        }
    }
    let src = match frame {
        "archive" => attr(figure, "data-archive"),
        "live" => attr(figure, "data-live"),
        _ => String::new(),
    };
    for open in all::<Element>(figure, "[data-open]") {
        set_attr(&open, "hidden", (!src.is_empty()).then_some(""));
    }
    if let Some(shut) = find::<Element>(figure, "[data-shut]") {
        set_attr(&shut, "hidden", src.is_empty().then_some(""));
        if !src.is_empty() && document().active_element().is_some_and(|at| at.has_attribute("data-open")) {
            let _ = shut.unchecked_ref::<HtmlElement>().focus();
        }
    }
    if let Some(tab) = find::<Element>(figure, "[data-newtab]") {
        set_attr(&tab, "href", (!src.is_empty()).then_some(&src));
        set_attr(&tab, "hidden", src.is_empty().then_some(""));
    }
    // A frame takes the whole width of its stratum.
    if let Some(entry) = figure.closest(".sh-e").ok().flatten() {
        set_attr(&entry, "data-framed", (!src.is_empty()).then_some(""));
    }

    let held = find::<Element>(&stage, "iframe").filter(|held| attr(held, "src") == src);
    if !src.is_empty() {
        // The same frame at another width keeps what was done in it.
        if let Some(held) = held {
            set_attr(&held, "data-size", Some(size));
        } else if let Ok(held) = document().create_element("iframe") {
            let words = attr(page, if frame == "archive" { "data-frame-archive" } else { "data-frame-live" });
            set_attr(&held, "allow", Some("fullscreen; autoplay; gamepad"));
            set_attr(&held, "title", Some(&filled(&words, &[("title", &title)])));
            set_attr(&held, "data-size", Some(size));
            set_attr(&held, "src", Some(&src));
            stage.set_text_content(None);
            let _ = stage.append_child(&held);
        }
    } else if !shot.is_empty() {
        let suffix = if view == "open" { "-alt-" } else { "-" };
        let file = ["/images/site-history/", &shot, suffix, size, ".webp"].concat();
        let (Ok(link), Ok(image)) = (document().create_element("a"), document().create_element("img")) else { return };
        for (name, value) in [("class", "sh-shot"), ("target", "_blank"), ("rel", "noopener"), ("data-size", size)] {
            set_attr(&link, name, Some(value));
        }
        set_attr(&link, "href", Some(&file));
        let (width, height) = if size == "desktop" { ("640", "400") } else { ("260", "563") };
        let alt = filled(&attr(page, "data-alt-words"), &[("title", &title), ("view", &view_name)]);
        for (name, value) in [("width", width), ("height", height), ("decoding", "async"), ("alt", alt.as_str())] {
            set_attr(&image, name, Some(value));
        }
        set_attr(&image, "src", Some(&file));
        let _ = link.append_child(&image);
        stage.set_text_content(None);
        let _ = stage.append_child(&link);
    } else if let Ok(line) = document().create_element("p") {
        let words = if attr(figure, "data-archive").is_empty() { "data-none" } else { "data-none-archive" };
        line.set_class_name("sh-none");
        line.set_text_content(Some(&attr(page, words)));
        stage.set_text_content(None);
        let _ = stage.append_child(&line);
    }

    if let Some(caption) = find::<Element>(figure, "figcaption") {
        let words = match frame {
            "archive" => filled(&attr(page, "data-cap-archive"), &[("commit", &attr(figure, "data-recorded"))]),
            "live" => attr(page, "data-cap-live"),
            _ if shot.is_empty() => String::new(),
            _ if figure.has_attribute("data-current") => attr(page, "data-cap-current"),
            _ => filled(&attr(page, "data-cap-built"), &[("commit", &commit)]),
        };
        caption.set_text_content(Some(&words));
    }
}
