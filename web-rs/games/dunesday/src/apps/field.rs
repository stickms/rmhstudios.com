//! What the apps of group 4 need of the browser beyond the kit: a field's selection, where an element is, the
//! clipboard's text, IE's frame and its addresses. In a test each has a plain answer.

use kit::Html;
use maud::html;

#[cfg(target_arch = "wasm32")]
use js::*;

/// A lucide icon, as `lucide-react` draws it.
pub fn glyph(path: &str, size: u32) -> Html {
    html! {
        svg width=(size) height=(size) viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { path d=(path) {} }
    }
}

#[cfg(target_arch = "wasm32")]
mod js {
    use js_sys::{Array, Function, Reflect};
    use wasm_bindgen::{JsCast, JsValue};

    pub fn get(on: &JsValue, name: &str) -> Option<JsValue> {
        Reflect::get(on, &name.into()).ok().filter(|v| !v.is_undefined() && !v.is_null())
    }
    pub fn call(on: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
        let f: Function = get(on, name)?.dyn_into().ok()?;
        let list = Array::new();
        args.iter().for_each(|a| {
            list.push(a);
        });
        Reflect::apply(&f, on, &list).ok()
    }
    pub fn text(on: &JsValue, name: &str) -> Option<String> {
        get(on, name)?.as_string()
    }
    pub fn number(on: &JsValue, name: &str) -> Option<f64> {
        get(on, name)?.as_f64()
    }
    pub fn window() -> JsValue {
        kit::browser::window().into()
    }
    pub fn document() -> JsValue {
        kit::browser::document().into()
    }
    pub fn by_id(id: &str) -> Option<JsValue> {
        call(&document(), "getElementById", &[id.into()]).filter(|v| !v.is_null())
    }
}

/// Two things no attribute of the kit's says: a field with `data-caret` says `change` as the keys move its caret,
/// which `data-change` then hears, and one with `data-pick` picks all of its text as the keyboard comes to it.
pub fn watch_fields() {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsValue;
        use wasm_bindgen::closure::Closure;
        thread_local!(static WATCHING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
        if WATCHING.replace(true) {
            return;
        }
        let marked = |event: &JsValue, mark: &str| {
            let target = get(event, "target")?;
            let carries = call(&target, "hasAttribute", &[mark.into()])?.as_bool()?;
            carries.then_some(target)
        };
        let moved = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
            let Some(target) = marked(&event, "data-caret") else { return };
            let options = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&options, &"bubbles".into(), &true.into());
            let Some(class) = get(&window(), "Event") else { return };
            let args = js_sys::Array::of2(&"change".into(), &options);
            if let Ok(change) =
                js_sys::Reflect::construct(wasm_bindgen::JsCast::unchecked_ref::<js_sys::Function>(&class), &args)
            {
                call(&target, "dispatchEvent", &[change]);
            }
        });
        call(&window(), "addEventListener", &["keyup".into(), moved.into_js_value()]);
        let came = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
            if let Some(target) = marked(&event, "data-pick") {
                call(&target, "select", &[]);
            }
        });
        call(&window(), "addEventListener", &["focusin".into(), came.into_js_value()]);
    }
}

/// The left, top and bottom of the element with this id.
pub fn rect(id: &str) -> Option<[f64; 3]> {
    #[cfg(target_arch = "wasm32")]
    {
        let r = call(&by_id(id)?, "getBoundingClientRect", &[])?;
        Some([number(&r, "left")?, number(&r, "top")?, number(&r, "bottom")?])
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        None
    }
}

/// How wide the element with this id is inside.
pub fn width(id: &str) -> Option<f64> {
    #[cfg(target_arch = "wasm32")]
    return number(&by_id(id)?, "clientWidth");
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        None
    }
}

/// A field's selection, in UTF-16 units as the browser counts.
pub fn selection(id: &str) -> Option<(usize, usize)> {
    #[cfg(target_arch = "wasm32")]
    {
        let field = by_id(id)?;
        Some((number(&field, "selectionStart")? as usize, number(&field, "selectionEnd")? as usize))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        None
    }
}

/// Puts the keyboard in a field and picks from `start` to `end`.
pub fn select(id: &str, start: usize, end: usize) {
    #[cfg(target_arch = "wasm32")]
    if let Some(field) = by_id(id) {
        call(&field, "focus", &[]);
        call(&field, "setSelectionRange", &[(start as f64).into(), (end as f64).into()]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (id, start, end);
}

/// Reads the clipboard's text into the hidden field with this id, which then says so as if typed.
pub fn paste_into(id: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsValue;
        use wasm_bindgen::closure::Closure;
        let Some(clipboard) = get(&window(), "navigator").and_then(|n| get(&n, "clipboard")) else { return };
        let Some(promise) = call(&clipboard, "readText", &[]) else { return };
        let id = id.to_owned();
        let done = Closure::once_into_js(move |text: JsValue| {
            let Some(field) = by_id(&id) else { return };
            let _ = js_sys::Reflect::set(&field, &"value".into(), &text);
            let options = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&options, &"bubbles".into(), &true.into());
            let Some(event) = get(&window(), "Event") else { return };
            let args = js_sys::Array::of2(&"input".into(), &options);
            if let Ok(event) =
                js_sys::Reflect::construct(wasm_bindgen::JsCast::unchecked_ref::<js_sys::Function>(&event), &args)
            {
                call(&field, "dispatchEvent", &[event]);
            }
        });
        let refused = Closure::once_into_js(move |_: JsValue| {});
        call(&promise, "then", &[done, refused]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = id;
}

pub fn open_tab(url: &str) {
    #[cfg(target_arch = "wasm32")]
    call(&window(), "open", &[url.into(), "_blank".into(), "noopener,noreferrer".into()]);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = url;
}

/// What a frame holds that it did not at the last look: the React component's `onLoad`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub enum Frame {
    /// Nothing new, or not loaded yet.
    Waiting,
    /// A page of this site has loaded.
    Loaded { path: String, title: String },
    /// Something that may not be read: another origin, after a redirect.
    Elsewhere,
}

pub fn frame(id: &str) -> Frame {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(inside) = by_id(id).and_then(|f| get(&f, "contentWindow")) else { return Frame::Waiting };
        // Reading across origins throws, which `get` takes for nothing there.
        let Some(at) = get(&inside, "location") else { return Frame::Elsewhere };
        let Some(href) = text(&at, "href") else { return Frame::Elsewhere };
        let Some(page) = get(&inside, "document") else { return Frame::Elsewhere };
        let complete = text(&page, "readyState").is_some_and(|s| s == "complete");
        if href == "about:blank" || !complete || get(&page, "__dsSeen").is_some() {
            return Frame::Waiting;
        }
        let _ = js_sys::Reflect::set(&page, &"__dsSeen".into(), &true.into());
        let part = |name| text(&at, name).unwrap_or_default();
        let path = [part("pathname"), part("search"), part("hash")].concat();
        Frame::Loaded { path, title: text(&page, "title").unwrap_or_default() }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        Frame::Waiting
    }
}

pub fn stop_frame(id: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(inside) = by_id(id).and_then(|f| get(&f, "contentWindow")) {
        call(&inside, "stop", &[]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = id;
}

/// The site's own origin.
pub fn origin() -> String {
    #[cfg(target_arch = "wasm32")]
    return get(&window(), "location")
        .and_then(|l| text(&l, "origin"))
        .unwrap_or_else(|| "https://rmhstudios.com".to_owned());
    #[cfg(not(target_arch = "wasm32"))]
    "https://rmhstudios.com".to_owned()
}

/// The parts of `new URL(input, base)` that IE looks at.
pub struct Url {
    pub protocol: String,
    pub hostname: String,
    pub origin: String,
    pub pathname: String,
    pub search: String,
    pub hash: String,
    pub href: String,
}

/// `new URL`: the browser's own, so that an address means here what it means to the frame.
pub fn url(input: &str, base: Option<&str>) -> Option<Url> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let class = get(&window(), "URL")?;
        let args = js_sys::Array::of1(&input.into());
        if let Some(base) = base {
            args.push(&base.into());
        }
        let u = js_sys::Reflect::construct(class.unchecked_ref::<js_sys::Function>(), &args).ok()?;
        let of = |name| text(&u, name).unwrap_or_default();
        Some(Url {
            protocol: of("protocol"),
            hostname: of("hostname"),
            origin: of("origin"),
            pathname: of("pathname"),
            search: of("search"),
            hash: of("hash"),
            href: of("href"),
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    plain_url(input, base)
}

/// As much of `new URL` as the tests ask of it.
#[cfg(not(target_arch = "wasm32"))]
fn plain_url(input: &str, base: Option<&str>) -> Option<Url> {
    let whole = match base {
        Some(base) if input.starts_with("//") => ["https:", input].concat() + &base[..0],
        Some(base) if input.starts_with('/') => [base, input].concat(),
        _ => input.to_owned(),
    };
    let (scheme, rest) = whole.split_once(':')?;
    let protocol = [&scheme.to_ascii_lowercase(), ":"].concat();
    if protocol != "http:" && protocol != "https:" {
        return Some(Url {
            protocol,
            hostname: String::new(),
            origin: "null".to_owned(),
            pathname: rest.to_owned(),
            search: String::new(),
            hash: String::new(),
            href: whole,
        });
    }
    let rest = rest.replace('\\', "/");
    let rest = rest.trim_start_matches('/');
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, rest) = rest.split_at(end);
    let host = authority.rsplit('@').next().unwrap_or_default().to_ascii_lowercase();
    let (hostname, port) = host.split_once(':').unwrap_or((&host, ""));
    if hostname.is_empty() || hostname.contains(char::is_whitespace) {
        return None;
    }
    let default = if protocol == "http:" { "80" } else { "443" };
    let port = if port.is_empty() || port == default { String::new() } else { [":", port].concat() };
    let (rest, hash) = rest.split_at(rest.find('#').unwrap_or(rest.len()));
    let (path, search) = rest.split_at(rest.find('?').unwrap_or(rest.len()));
    let mut parts: Vec<&str> = Vec::new();
    let segments: Vec<&str> = path.strip_prefix('/').unwrap_or(path).split('/').collect();
    for (i, segment) in segments.iter().enumerate() {
        let last = i + 1 == segments.len();
        match *segment {
            "." | "%2e" => {}
            ".." | "%2e%2e" | ".%2e" | "%2e." => {
                parts.pop();
            }
            s => {
                parts.push(s);
                continue;
            }
        }
        if last {
            parts.push("");
        }
    }
    let pathname = ["/", &parts.join("/")].concat();
    let origin = [&protocol, "//", hostname, &port].concat();
    let href = [&origin, &pathname, search, hash].concat();
    Some(Url {
        hostname: hostname.to_owned(),
        origin,
        pathname,
        search: search.to_owned(),
        hash: hash.to_owned(),
        href,
        protocol,
    })
}
