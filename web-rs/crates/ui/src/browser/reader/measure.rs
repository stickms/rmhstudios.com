//! Measuring an EPUB (`lib/library/epub-layout.ts`): every section laid out once at the size of a page, with epub-ts's
//! own `Layout` and `Contents`, so that it breaks exactly where the rendition will break it.

use std::collections::HashMap;

use leptos::prelude::*;
use wasm_bindgen::JsValue;

use super::js::{self, Res};
use crate::calc::reader::pages::{EpubPages, Layout, Section};

/// What makes a section with no words worth a page.
const PICTURE: &str = "img, svg, video, canvas, object";

#[derive(Clone)]
pub struct NavEntry {
    pub title: String,
    pub href: String,
    pub depth: u32,
}

/// The book's own contents, flattened and capped.
pub fn nav_entries(book: &JsValue) -> Vec<NavEntry> {
    let mut out = Vec::new();
    fn walk(items: &JsValue, depth: u32, out: &mut Vec<NavEntry>) {
        if !js_sys::Array::is_array(items) {
            return;
        }
        for item in js_sys::Array::from(items).iter() {
            let title = js::string(&item, "label").trim().to_owned();
            let href = js::string(&item, "href");
            if !title.is_empty() && !href.is_empty() {
                out.push(NavEntry { title, href, depth });
            }
            walk(&js::get(&item, "subitems"), depth + 1, out);
        }
    }
    walk(&js::path(book, "navigation.toc"), 0, &mut out);
    out.truncate(80);
    out
}

pub struct Measure<'a> {
    pub book: &'a JsValue,
    pub rendition: &'a JsValue,
    pub lib: &'a JsValue,
    pub host: &'a JsValue,
    pub width: u32,
    pub height: u32,
    pub nav: &'a [NavEntry],
}

async fn load_frame(host: &JsValue, html: &str, width: u32, height: u32) -> Res {
    let frame: web_sys::Element = document().create_element("iframe")?;
    let _ = frame.set_attribute("sandbox", "allow-same-origin");
    let _ = frame.set_attribute("scrolling", "no");
    let style = format!("border:0;overflow:hidden;width:{width}px;height:{height}px");
    let _ = frame.set_attribute("style", &style);
    let frame: JsValue = frame.into();
    let (promise, resolve) = js::gate();
    js::set(
        &frame,
        "onload",
        js::function(move |_| {
            let _ = resolve.call0(&JsValue::NULL);
            JsValue::UNDEFINED
        }),
    );
    js::set(&frame, "srcdoc", html);
    js::call(host, "append", std::slice::from_ref(&frame))?;
    js::wait(promise.into()).await?;
    Ok(frame)
}

fn sized(rect: &JsValue) -> bool {
    js::number(rect, "width") > 0.0 || js::number(rect, "height") > 0.0
}

/// The first of a range's or element's rectangles that takes up room.
fn visible_rect(of: &JsValue) -> Option<JsValue> {
    let rects = js::call(of, "getClientRects", &[]).ok()?;
    let count = js::number(&rects, "length") as u32;
    (0..count).filter_map(|i| js_sys::Reflect::get_u32(&rects, i).ok()).find(sized)
}

/// Where a place starts: its left and top.
fn start_rect(contents: &JsValue, cfi: &str, rtl: bool) -> Option<JsValue> {
    let range = js::call(contents, "range", &[cfi.into()]).ok().filter(JsValue::is_object)?;
    if rtl {
        // The library looks for a place at the left edge of its box, where it ends in a right-to-left book: that is the
        // screen readers saw when they saved the number.
        let rect = js::call(&range, "getBoundingClientRect", &[]).ok()?;
        let (left, top) = (js::number(&rect, "left"), js::number(&rect, "top"));
        return Some(js::object(&[("left", left.into()), ("top", top.into()), ("right", (left + 1.0).into())]));
    }
    let node = js::get(&range, "startContainer");
    let at = js::number(&range, "startOffset");
    // Counted as JavaScript counts a string.
    let length = js::get(&node, "textContent").as_string().map_or(0, |t| t.encode_utf16().count()) as f64;
    if js::number(&node, "nodeType") == 3.0 && at < length {
        let first = js::call(&range, "cloneRange", &[]).ok()?;
        let _ = js::call(&first, "setEnd", &[node, (at + 1.0).into()]);
        if let Some(rect) = visible_rect(&first) {
            return Some(rect);
        }
    }
    visible_rect(&range)
}

pub async fn measure(m: Measure<'_>) -> Res<Layout> {
    let Measure { book, rendition, lib, host, width, height, nav } = m;
    let properties = js::call(rendition, "determineLayoutProperties", &[js::path(book, "packaging.metadata")])?;
    let layout = js::construct(&js::get(lib, "Layout"), &[properties])?;
    js::call(&layout, "calculate", &[width.into(), height.into(), JsValue::UNDEFINED])?;
    let load = js::call(&js::get(book, "load"), "bind", std::slice::from_ref(book))?;
    let spine = js::get(book, "spine");
    let locations = js::get(book, "locations");

    let mut places: HashMap<String, Vec<String>> = HashMap::new();
    let listed = js::get(&locations, "_locations");
    if js_sys::Array::is_array(&listed) {
        for cfi in js_sys::Array::from(&listed).iter().filter_map(|v| v.as_string()) {
            if let Some((base, _)) = cfi.strip_prefix("epubcfi(").and_then(|c| c.split_once('!')) {
                places.entry(base.to_owned()).or_default().push(cfi.clone());
            }
        }
    }
    let section_of = |href: &str| {
        let section = js::call(&spine, "get", &[href.into()]).ok().filter(JsValue::is_object)?;
        Some(js::number(&section, "index") as u32)
    };
    let mut entries: HashMap<u32, Vec<(usize, String)>> = HashMap::new();
    for (entry, item) in nav.iter().enumerate() {
        if let Some(index) = section_of(&item.href) {
            let id = item.href.split_once('#').map_or("", |(_, id)| id).to_owned();
            entries.entry(index).or_default().push((entry, id));
        }
    }

    let mut out = Layout { sections: Vec::new(), starts: Vec::new(), contents: vec![0; nav.len()] };
    let mut before = 0u32;
    for section in js_sys::Array::from(&js::get(&spine, "spineItems")).iter() {
        // Outside the reading order: never part of the pages.
        if !js::get(&section, "linear").is_truthy() {
            continue;
        }
        let base = js::string(&section, "cfiBase");
        let index = js::number(&section, "index") as u32;
        let cfis = places.get(&base).map(Vec::as_slice).unwrap_or_default();
        let entries = entries.get(&index).map(Vec::as_slice).unwrap_or_default();
        let mut screens = 1u32;
        if js::call(&locations, "isPrePaginated", std::slice::from_ref(&section))?.is_truthy() {
            out.starts.extend(cfis.iter().map(|_| before + 1));
            for (entry, _) in entries {
                out.contents[*entry] = before + 1;
            }
        } else {
            // A section that cannot be read takes no page; the rest of the book still opens.
            let html = js::call_wait(&section, "render", std::slice::from_ref(&load)).await;
            let Some(html) = html.ok().and_then(|h| h.as_string()) else { continue };
            let frame = load_frame(host, &html, width, height).await?;
            let doc = js::get(&frame, "contentDocument");
            let body = js::get(&doc, "body");
            let empty = !body.is_object()
                || (js::string(&body, "textContent").trim().is_empty()
                    && !js::call(&doc, "querySelector", &[PICTURE.into()])?.is_object());
            if empty {
                let _ = js::call(&frame, "remove", &[]);
                continue;
            }
            let contents = js::construct(
                &js::get(lib, "Contents"),
                &[doc.clone(), body, base.as_str().into(), index.into()],
            )?;
            js::call(&layout, "format", &[contents.clone(), section.clone()])?;
            // The book's own fonts change where its lines break.
            js::wait(js::path(&doc, "fonts.ready")).await?;
            let mode = js::call(&contents, "writingMode", &[])?.as_string().unwrap_or_default();
            let vertical = mode.starts_with("vertical");
            let rtl = !vertical && js::path(&layout, "settings.direction").as_string().as_deref() == Some("rtl");
            let length = js::call(&contents, if vertical { "textHeight" } else { "textWidth" }, &[])?;
            let size = f64::from(if vertical { height } else { width });
            // One pixel of grace, for rounding.
            screens = ((length.as_f64().unwrap_or_default() - 1.0) / size).ceil().max(1.0) as u32;
            let screen_at = |rect: Option<JsValue>| {
                let Some(rect) = rect else { return 0 };
                let at = if vertical {
                    js::number(&rect, "top") / f64::from(height)
                } else if rtl {
                    (f64::from(width) - js::number(&rect, "right")) / f64::from(width)
                } else {
                    js::number(&rect, "left") / f64::from(width)
                };
                ((at + 0.001).floor().max(0.0) as u32).min(screens - 1)
            };
            for cfi in cfis {
                out.starts.push(before + 1 + screen_at(start_rect(&contents, cfi, rtl)));
            }
            for (entry, id) in entries {
                let target = (!id.is_empty())
                    .then(|| {
                        let id = js_sys::decode_uri_component(id).map_or_else(|_| id.clone(), String::from);
                        js::call(&doc, "getElementById", &[id.into()]).ok().filter(JsValue::is_object)
                    })
                    .flatten();
                // Its first rectangle, of any size.
                let rect = target.and_then(|el| {
                    let rects = js::call(&el, "getClientRects", &[]).ok()?;
                    js_sys::Reflect::get_u32(&rects, 0).ok().filter(JsValue::is_object)
                });
                out.contents[*entry] = before + 1 + screen_at(rect);
            }
            let _ = js::call(&contents, "destroy", &[]);
            let _ = js::call(&frame, "remove", &[]);
            let _ = js::call(&section, "unload", &[]);
        }
        out.sections.push(Section { index, screens });
        before += screens;
    }
    // An entry whose section has no page of its own opens the next one that has.
    let pages = EpubPages::new(out.clone());
    for (entry, item) in nav.iter().enumerate() {
        if out.contents[entry] == 0 {
            out.contents[entry] = pages.screen_of_section(section_of(&item.href).unwrap_or(0));
        }
    }
    // Places run forward through the book; a floated first letter must not send one backwards.
    for i in 1..out.starts.len() {
        out.starts[i] = out.starts[i].max(out.starts[i - 1]);
    }
    Ok(out)
}
