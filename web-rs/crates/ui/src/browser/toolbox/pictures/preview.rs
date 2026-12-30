//! A finished file, shown (`ResultPreview.tsx`), and the ways to use it without downloading it (`share.ts`): the
//! clipboard, the system's share sheet, or a drag out of the page.

use js_sys::{Array, Object, Reflect};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, DragEvent, Element, File};

use super::super::kit::{Tool, call, construct, get, global};
use super::{Item, canvas, copy_of, object_url, resolved};
use crate::browser::dom::{find, set_attr};
use crate::browser::listen;
use crate::calc::tool::pictures::formats::{self, Kind, Output};
use crate::calc::tool::pictures::sizes::format_bytes;
use crate::islands::toast;

/// The most text a data result shows: the rest is in the file.
const TEXT_CHARS: usize = 20_000;

fn mime_of(blob: &Blob) -> String {
    blob.type_().split(';').next().unwrap_or_default().trim().to_owned()
}

fn clipboard() -> JsValue {
    get(&window().navigator(), "clipboard")
}

/// How this browser can copy the file: `file`, `png`, `text` or `none`. `still` marks a one-frame GIF.
fn route(mime: &str, still: bool) -> &'static str {
    let clipboard = clipboard();
    if !clipboard.is_object() {
        return "none";
    }
    let text =
        ["text/", "application/json", "application/yaml", "application/x-yaml", "application/toml", "application/xml"];
    if text.iter().any(|t| mime.starts_with(t)) {
        return "text";
    }
    let Some(item) = global("ClipboardItem") else { return "none" };
    if !get(&clipboard, "write").is_function() {
        return "none";
    }
    if mime == "image/png" {
        return "file";
    }
    let supported = call(&item, "supports", &[mime.into()]).and_then(|v| v.as_bool()).unwrap_or_default();
    if supported && mime.starts_with("image/") && mime != "image/gif" {
        return "file";
    }
    let redrawn = ["jpeg", "webp", "avif", "bmp", "x-icon", "vnd.microsoft.icon", "svg+xml"];
    let redrawn = mime.strip_prefix("image/").is_some_and(|m| redrawn.contains(&m));
    if redrawn || (still && mime == "image/gif") { "png" } else { "none" }
}

fn file_of(blob: &Blob, name: &str) -> Option<JsValue> {
    let parts = Array::of1(blob);
    let options = Object::new();
    Reflect::set(&options, &"type".into(), &blob.type_().into()).ok()?;
    construct(&global("File")?, &[parts.into(), name.into(), options.into()])
}

fn share_data(blob: &Blob, name: &str) -> Option<JsValue> {
    let data = Object::new();
    Reflect::set(&data, &"files".into(), &Array::of1(&file_of(blob, name)?)).ok()?;
    Some(data.into())
}

fn can_share(blob: &Blob, name: &str) -> bool {
    let navigator: JsValue = window().navigator().into();
    share_data(blob, name)
        .and_then(|data| call(&navigator, "canShare", &[data]))
        .and_then(|v| v.as_bool())
        .unwrap_or_default()
}

/// Chromium is the browser that saves a file dragged out of the page.
fn drags_out() -> bool {
    !get(&window().navigator(), "userAgentData").is_undefined()
}

/// Copies or shares. The write starts inside the press: Safari refuses one that starts after a wait.
pub fn give(tool: &Tool, act: &str, blob: Blob, name: String, still: bool) {
    let tool = tool.clone();
    if act == "share" {
        let navigator: JsValue = window().navigator().into();
        let promise = share_data(&blob, &name).and_then(|data| call(&navigator, "share", &[data]));
        leptos::task::spawn_local(async move {
            let Some(promise) = promise.and_then(|p| p.dyn_into::<js_sys::Promise>().ok()) else {
                toast::error(tool.say("share-failed"));
                return;
            };
            if let Err(error) = wasm_bindgen_futures::JsFuture::from(promise).await
                && get(&error, "name").as_string().as_deref() != Some("AbortError")
            {
                toast::error(tool.say("share-failed"));
            }
        });
        return;
    }
    let mime = mime_of(&blob);
    let way = route(&mime, still);
    let clipboard = clipboard();
    let item = match way {
        "file" => canvas::clipboard_item(&mime, &blob),
        "png" => {
            let blob = blob.clone();
            let png = wasm_bindgen_futures::future_to_promise(async move {
                canvas::as_png(&blob).await.map(JsValue::from).ok_or(JsValue::NULL)
            });
            canvas::clipboard_item("image/png", &png)
        }
        _ => None,
    };
    let written = item.and_then(|item| call(&clipboard, "write", &[Array::of1(&item).into()]));
    leptos::task::spawn_local(async move {
        let ok = if way == "text" {
            match resolved(Some(blob.text().into())).await.and_then(|t| t.as_string()) {
                Some(text) => resolved(call(&clipboard, "writeText", &[text.into()])).await.is_some(),
                None => false,
            }
        } else {
            resolved(written).await.is_some()
        };
        if ok {
            toast::success(tool.say(&format!("copied-{way}")));
        } else {
            toast::error(tool.say("copy-failed"));
        }
    });
}

fn show(within: &Element, selector: &str) -> Option<Element> {
    let element: Element = find(within, selector)?;
    set_attr(&element, "hidden", None);
    Some(element)
}

fn words(within: &Element, selector: &str, text: &str) {
    if let Some(element) = show(within, selector) {
        element.set_text_content(Some(text));
    }
}

/// A finished file to show, and what it was made of.
pub struct Shown<'a> {
    pub file: &'a File,
    pub kind: Kind,
    /// Made of that one file, so the two can be compared.
    pub alone: bool,
    pub target: &'a str,
    pub blob: &'a Blob,
    pub url: &'a str,
    pub name: &'a str,
}

pub fn build(tool: &Tool, item: &Shown) -> Option<Element> {
    let root = copy_of(tool, "preview")?;
    set_attr(&root, "data-url", Some(item.url));
    let output = formats::target(item.target).output;
    let visual = matches!(item.kind, Kind::Image | Kind::Animation) && item.alone;
    let compared = visual && matches!(output, Output::Image | Output::Animation);
    if compared && let Some(figure) = show(&root, "[data-p=before]") {
        // The original, to check what was lost.
        let url = object_url(item.file);
        set_attr(&figure, "data-url", Some(&url));
        if let Some(img) = find::<Element>(&figure, "img") {
            set_attr(&img, "src", Some(&url));
        }
        let size = format_bytes(item.file.size());
        words(&figure, "figcaption", &tool.fill("before", &[("size", &size)]));
    }
    let after = if compared { tool.fill("after", &[("size", &format_bytes(item.blob.size()))]) } else { String::new() };
    if !after.is_empty() {
        words(&root, "[data-p=caption]", &after);
    }
    let (tag, picture) = match output {
        Output::Video => ("video", false),
        Output::Audio => ("audio", false),
        Output::Data => ("pre", false),
        _ => ("img[data-p=after]", true),
    };
    let shown = show(&root, tag)?;
    if output == Output::Data {
        let (pre, blob) = (shown.clone(), item.blob.clone());
        leptos::task::spawn_local(async move {
            let Some(mut text) = resolved(Some(blob.text().into())).await.and_then(|t| t.as_string()) else { return };
            if let Some((at, _)) = text.char_indices().nth(TEXT_CHARS) {
                text.truncate(at);
                text.push_str("\n…");
            }
            pre.set_text_content(Some(&text));
        });
    } else {
        let unplayable = root.clone();
        listen(&shown, "error", false, move |_| {
            show(&unplayable, "[data-p=unplayable]");
        });
        if picture {
            // The size it came out at, so a resize or a crop can be checked.
            let (img, root, tool) = (shown.clone(), root.clone(), tool.clone());
            listen(&shown, "load", false, move |_| {
                let number = |key: &str| get(&img, key).as_f64().unwrap_or_default().to_string();
                let size = tool
                    .fill("preview-size", &[("width", &number("naturalWidth")), ("height", &number("naturalHeight"))]);
                let both = if after.is_empty() { size } else { format!("{after} · {size}") };
                words(&root, "[data-p=caption]", &both);
            });
        }
        set_attr(&shown, "src", Some(item.url));
    }
    if drags_out()
        && let Some(drag) = find::<Element>(&root, "[data-p=drag]")
    {
        set_attr(&drag, "draggable", Some("true"));
        let kind = match item.blob.type_() {
            kind if kind.is_empty() => "application/octet-stream".to_owned(),
            kind => kind,
        };
        let data = format!("{kind}:{}:{}", item.name, item.url);
        listen(&drag, "dragstart", false, move |event| {
            if let Some(transfer) = event.unchecked_ref::<DragEvent>().data_transfer() {
                let _ = transfer.set_data("DownloadURL", &data);
            }
        });
    }
    let way = route(&mime_of(item.blob), output == Output::Image);
    if way != "none"
        && let Some(button) = show(&root, "[data-act=copy-result]")
    {
        words(&button, "span", &tool.say(&format!("copy-{way}")));
    }
    let share = can_share(item.blob, item.name);
    if share {
        show(&root, "[data-act=share]");
    }
    let timed = matches!(output, Output::Video | Output::Audio | Output::Animation);
    let hint = match way {
        "none" if timed && share => "none-share",
        "none" if timed && drags_out() => "none-drag",
        "none" if timed => "none",
        "png" => "png-hint",
        _ => "",
    };
    if !hint.is_empty() {
        words(&root, "[data-p=hint]", &tool.say(hint));
    }
    Some(root)
}

/// Takes a preview away, with the address it made for the original.
pub fn remove(host: &Element) {
    if let Some(figure) = find::<Element>(host, "[data-p=before]")
        && let Some(url) = figure.get_attribute("data-url")
    {
        let _ = web_sys::Url::revoke_object_url(&url);
    }
    host.set_inner_html("");
}

/// The preview of an item as it should be now: built once for a result, taken away with it.
pub(super) fn sync(tool: &Tool, item: &Item) {
    let Some(host) = find::<Element>(&item.row, "[data-p=preview]") else { return };
    let wanted = item.result.as_ref().filter(|_| item.preview && formats::target(item.target).output != Output::Frames);
    let held = host.first_element_child().and_then(|c| c.get_attribute("data-url"));
    if held.as_deref() == wanted.map(|d| d.url.as_str()) {
        return;
    }
    remove(&host);
    if let Some(done) = wanted
        && let Some(preview) = build(
            tool,
            &Shown {
                file: &item.file,
                kind: item.kind,
                alone: item.sources.is_empty(),
                target: item.target,
                blob: &done.blob,
                url: &done.url,
                name: &done.name,
            },
        )
    {
        let _ = host.append_child(&preview);
    }
}
