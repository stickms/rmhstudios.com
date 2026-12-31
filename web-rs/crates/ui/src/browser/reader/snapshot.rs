//! A picture of one screen of an EPUB section (`lib/library/epub-snapshot.ts`): the section's own document, with its
//! stylesheets, fonts and pictures written into it, inside an SVG `<foreignObject>` that the browser draws. The text is
//! laid out by the same engine as in the frame, so each picture holds the lines the pages were counted by.

use std::cell::RefCell;
use std::collections::HashMap;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlCanvasElement};

use super::js::{self, Res};
use crate::browser::dom::all;
use crate::calc::reader::look::faces_for;

/// Marks the sheet with the reader's face, and the sheet with the reader's look.
pub const FACES: &str = "data-reader-faces";
pub const LOOK: &str = "data-reader-look";
pub const SHEETS: &str = "style[data-reader-faces], style[data-reader-look]";
const REDRAW_MS: i32 = 100;

thread_local! {
    /// A font file as a data address, read once.
    static FACE_FILES: RefCell<HashMap<String, String>> = RefCell::default();
}

/// A file of the book (by its `blob:` address) or of the site, as a `data:` address.
async fn data_url(url: &str) -> Res<String> {
    let answer = js::call_wait(window().unchecked_ref(), "fetch", &[url.into()]).await?;
    let blob = js::call_wait(&answer, "blob", &[]).await?;
    let reader = js::construct(&js::get(window().unchecked_ref(), "FileReader"), &[])?;
    let (promise, resolve) = js::gate();
    let done = js::function(move |_| {
        let _ = resolve.call0(&JsValue::NULL);
        JsValue::UNDEFINED
    });
    js::set(&reader, "onloadend", done);
    js::call(&reader, "readAsDataURL", &[blob])?;
    js::wait(promise.into()).await?;
    js::get(&reader, "result").as_string().ok_or(JsValue::NULL)
}

/// Each `open` … `end` run of `text`, where `end` is the first character `stops` takes.
fn runs(text: &str, open: &str, stops: fn(char) -> bool) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (at, _) in text.match_indices(open) {
        let rest = &text[at..];
        let end = rest[open.len()..].find(stops).map_or(rest.len(), |i| i + open.len());
        if end > open.len() && !found.iter().any(|f| f == &rest[..end]) {
            found.push(rest[..end].to_owned());
        }
    }
    found
}

async fn inline_faces(mut css: String) -> String {
    let urls: Vec<String> =
        runs(&css, "url('", |c| c == '\'').into_iter().map(|run| run["url('".len()..].to_owned()).collect();
    for url in urls {
        let file = match FACE_FILES.with_borrow(|f| f.get(&url).cloned()) {
            Some(file) => file,
            None => match data_url(&url).await {
                Ok(file) => {
                    FACE_FILES.with_borrow_mut(|f| f.insert(url.clone(), file.clone()));
                    file
                }
                Err(_) => "data:,".to_owned(),
            },
        };
        css = css.replace(&["url('", &url, "')"].concat(), &["url('", &file, "')"].concat());
    }
    css
}

fn text(element: &Element) -> String {
    element.text_content().unwrap_or_default()
}

/// The section as markup that needs nothing outside itself. An SVG drawn as a picture may load nothing.
async fn markup(doc: &JsValue) -> Res<String> {
    let root: Element = js::call(&js::get(doc, "documentElement"), "cloneNode", &[true.into()])?.unchecked_into();
    for el in all::<Element>(&root, "script, base, meta, title, iframe, object, embed") {
        el.remove();
    }
    for link in all::<Element>(&root, "link") {
        let href = link.get_attribute("href").unwrap_or_default();
        let rel = link.get_attribute("rel").unwrap_or_default().to_lowercase();
        let sheet = rel.split_ascii_whitespace().any(|r| r == "stylesheet")
            && (href.starts_with("blob:") || href.starts_with("data:"));
        let mut css = String::new();
        if sheet {
            let read = async {
                let answer = js::call_wait(window().unchecked_ref(), "fetch", &[href.as_str().into()]).await?;
                js::call_wait(&answer, "text", &[]).await
            };
            css = read.await.ok().and_then(|t| t.as_string()).unwrap_or_default();
        }
        let style: Element = js::call(doc, "createElement", &["style".into()])?.unchecked_into();
        style.set_text_content(Some(&css));
        if let Some(media) = link.get_attribute("media") {
            let _ = style.set_attribute("media", &media);
        }
        let _ = link.replace_with_with_node_1(&style);
    }
    // The reader's own face, cut down to the scripts this section is written in.
    if let Ok(Some(faces)) = root.query_selector("style[data-reader-faces]") {
        let others: String =
            all::<Element>(&root, "style").iter().filter(|s| !s.has_attribute(FACES)).map(text).collect();
        let italic = root.query_selector("i, em, cite, dfn, var, address").ok().flatten().is_some()
            || others.contains("italic")
            || others.contains("oblique");
        let cut = faces_for(&text(&faces), &text(&root), italic);
        faces.set_text_content(Some(&inline_faces(cut).await));
    }
    // In the frame a page's `overflow: hidden` belongs to the frame's window; here it would cut the text off.
    let body = root.query_selector("body").ok().flatten();
    for el in [Some(root.clone()), body].into_iter().flatten() {
        let _ =
            js::call(&js::get(&el, "style"), "setProperty", &["overflow".into(), "visible".into(), "important".into()]);
    }
    let serializer = js::construct(&js::get(window().unchecked_ref(), "XMLSerializer"), &[])?;
    let mut markup = js::call(&serializer, "serializeToString", &[root.into()])?.as_string().ok_or(JsValue::NULL)?;
    // What XML cannot hold, which a book's text sometimes does.
    markup.retain(|c| !matches!(c, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}'));
    let ends = |c: char| c.is_whitespace() || "\"'()<>&".contains(c);
    let mut files = runs(&markup, "blob:", ends);
    // The longest first, so that one address is never replaced inside another.
    files.sort_by_key(|url| std::cmp::Reverse(url.len()));
    for url in files {
        let file = data_url(&url).await.unwrap_or_else(|_| "data:,".to_owned());
        markup = markup.replace(&url, &file);
    }
    Ok(markup)
}

pub struct Picture<'a> {
    pub width: u32,
    pub height: u32,
    pub background: &'a str,
    /// Bitmap pixels per CSS pixel.
    pub scale: f64,
}

/// The markup of the section now in the frame, kept for the section's other screens.
#[derive(Default)]
pub struct Snapshot {
    kept: RefCell<Option<(JsValue, String, String)>>,
}

impl Snapshot {
    pub fn forget(&self) {
        self.kept.borrow_mut().take();
    }

    /// `stage` is the scrolled box the rendition shows the section's frame in.
    pub async fn draw(&self, stage: &JsValue, picture: Picture<'_>) -> Res<HtmlCanvasElement> {
        let Picture { width, height, background, scale } = picture;
        let frame = js::call(stage, "querySelector", &["iframe".into()])?;
        let doc = js::get(&frame, "contentDocument");
        if !js::get(&doc, "body").is_object() {
            return Err("no section on screen".into());
        }
        // A right-to-left or fixed page gets its size written onto it after it is shown.
        let style = format!(
            "{}|{}",
            js::path(&doc, "documentElement.style.cssText").as_string().unwrap_or_default(),
            js::path(&doc, "body.style.cssText").as_string().unwrap_or_default()
        );
        let kept = self.kept.borrow().as_ref().filter(|k| k.0 == doc && k.1 == style).map(|k| k.2.clone());
        let markup = match kept {
            Some(markup) => markup,
            None => {
                let made = markup(&doc).await?;
                *self.kept.borrow_mut() = Some((doc.clone(), style, made.clone()));
                made
            }
        };
        let at = js::call(&frame, "getBoundingClientRect", &[])?;
        let from = js::call(stage, "getBoundingClientRect", &[])?;
        let view = js::get(&doc, "defaultView");
        let rem = js::call(&view, "getComputedStyle", &[js::get(&doc, "documentElement")])
            .map(|s| js::string(&s, "fontSize"))
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "16px".into());
        let svg = format!(
            concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" style="font-size:{rem}">"#,
                r#"<foreignObject x="0" y="0" width="{w}" height="{h}">"#,
                r#"<div xmlns="http://www.w3.org/1999/xhtml" style="position:relative;width:{w}px;height:{h}px;overflow:hidden;background:{bg}">"#,
                r#"<div style="font-size:medium;width:{fw}px;height:{fh}px;transform:translate({x}px,{y}px)">{markup}</div>"#,
                "</div></foreignObject></svg>",
            ),
            w = width,
            h = height,
            rem = rem,
            bg = background,
            fw = js::number(&frame, "clientWidth"),
            fh = js::number(&frame, "clientHeight"),
            x = js::number(&at, "left") - js::number(&from, "left"),
            y = js::number(&at, "top") - js::number(&from, "top"),
            markup = markup,
        );
        let image = js::construct(&js::get(window().unchecked_ref(), "Image"), &[])?;
        let encoded = String::from(js_sys::encode_uri_component(&svg));
        js::set(&image, "src", ["data:image/svg+xml;charset=utf-8,", &encoded].concat());
        js::call_wait(&image, "decode", &[]).await?;
        let canvas: HtmlCanvasElement = document().create_element("canvas")?.unchecked_into();
        canvas.set_width((f64::from(width) * scale).round() as u32);
        canvas.set_height((f64::from(height) * scale).round() as u32);
        let context = js::call(&canvas, "getContext", &["2d".into()])?;
        let paint = || -> Res<()> {
            js::set(&context, "fillStyle", background);
            let (w, h): (JsValue, JsValue) = (canvas.width().into(), canvas.height().into());
            js::call(&context, "fillRect", &[0.into(), 0.into(), w.clone(), h.clone()])?;
            js::call(&context, "drawImage", &[image.clone(), 0.into(), 0.into(), w, h])?;
            Ok(())
        };
        paint()?;
        // WebKit and Gecko can report an SVG loaded before the pictures in it are decoded.
        let inlined = ["data:image/", "data:font/", "data:application/"].iter().any(|kind| markup.contains(kind));
        let agent = window().navigator().user_agent().unwrap_or_default();
        if inlined && !agent.contains("Chrome/") && !agent.contains("Chromium/") {
            for _ in 0..2 {
                js::sleep(REDRAW_MS).await;
                paint()?;
            }
        }
        Ok(canvas)
    }
}
