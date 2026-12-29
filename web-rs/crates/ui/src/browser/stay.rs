//! Keeps this document alive while something in it must not stop (a call). Pages are whole documents, so while a
//! [`Hold`] is kept, the next page opens in one full-window frame over this one, and the address bar, title, theme
//! colour and back button follow the frame. Once nothing holds, the next page replaces this document again.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlFormElement, HtmlIFrameElement, PopStateEvent, Url, Window};

use super::dom::{self, Listener, on};
use super::field;

/// Set on this window while it holds a frame, so that the page inside knows not to start a call of its own
/// (`lib/call/held.ts` reads it too).
const FLAG: &str = "__rmhStay";
/// What an element that stays usable over the frame carries.
pub const OVER: &str = "data-stay-over";

/// Set by [`hold`], so that [`go`] costs the pages that never hold anything nothing.
static GO: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

/// `location.assign`, for the browser's own code: into the frame while something is held.
pub fn go(url: &str) {
    match GO.get() {
        Some(held) => held(url),
        None => {
            let _ = window().location().assign(url);
        }
    }
}

/// Whether this document is inside another's frame of this kind. Its call code must not start.
pub fn framed() -> bool {
    let own = window();
    match own.parent() {
        Ok(Some(parent)) if parent != own => field(&parent, FLAG).is_string(),
        _ => false,
    }
}

struct Frame {
    element: HtmlIFrameElement,
    /// What of this document was put out of reach, to give back.
    hidden: Vec<(Element, Option<String>, bool)>,
    title: String,
    theme: Option<String>,
    seen: String,
    poll: Option<IntervalHandle>,
    inner: Vec<Listener>,
    load: Option<Listener>,
}

#[derive(Default)]
struct Stay {
    listeners: Vec<Listener>,
    frame: Option<Frame>,
}

thread_local! {
    static STAY: RefCell<Stay> = RefCell::default();
    static HOLDS: Cell<u32> = const { Cell::new(0) };
}

pub struct Hold;

impl Drop for Hold {
    fn drop(&mut self) {
        HOLDS.set(HOLDS.get().saturating_sub(1));
        if HOLDS.get() == 0 {
            flag(STAY.with_borrow(|s| s.frame.is_some()).then_some("free"));
            if STAY.with_borrow(|s| s.frame.is_none()) {
                unlisten();
            }
        }
    }
}

pub fn hold() -> Hold {
    let _ = GO.set(held_go);
    HOLDS.set(HOLDS.get() + 1);
    flag(Some("busy"));
    if STAY.with_borrow(|s| s.listeners.is_empty()) {
        listen();
    }
    Hold
}

fn held() -> bool {
    HOLDS.get() > 0
}

fn flag(value: Option<&str>) {
    let window: JsValue = window().into();
    let value = value.map_or(JsValue::UNDEFINED, JsValue::from);
    let _ = js_sys::Reflect::set(&window, &FLAG.into(), &value);
}

fn listen() {
    let window: web_sys::EventTarget = window().into();
    let listeners = vec![
        on(&window, "click", |event| {
            if let Some(url) = followed(&event)
                && same_origin(&url)
                && held()
            {
                event.prevent_default();
                open(&url.href(), true);
            }
        }),
        on(&window, "submit", submitted),
        on(&window, "popstate", |event| {
            let state = event.unchecked_into::<PopStateEvent>().state();
            let url = if state.is_object() { field(&state, "rmhStay").as_string() } else { None };
            match url {
                Some(url) if STAY.with_borrow(|s| s.frame.is_none()) => open(&url, false),
                Some(_) => {}
                None => close(),
            }
        }),
        // Leaving this document ends what is held: the browser asks first.
        on(&window, "beforeunload", |event| {
            if held() {
                event.prevent_default();
            }
        }),
    ];
    STAY.with_borrow_mut(|s| s.listeners = listeners);
}

fn unlisten() {
    let listeners = STAY.with_borrow_mut(|s| std::mem::take(&mut s.listeners));
    drop(listeners);
}

/// Where a plain click on a link would take this window, if the page did not take the click itself.
fn followed(event: &Event) -> Option<Url> {
    let click = event.unchecked_ref::<web_sys::MouseEvent>();
    if event.default_prevented()
        || click.button() != 0
        || click.meta_key()
        || click.ctrl_key()
        || click.shift_key()
        || click.alt_key()
    {
        return None;
    }
    // Unchecked: the target may belong to the frame's window.
    let target = event.target()?.unchecked_into::<web_sys::Node>();
    let element = match target.dyn_ref::<Element>() {
        Some(element) => element.clone(),
        None => target.unchecked_into::<Element>(),
    };
    let link = element.closest("a[href]").ok()??;
    if link.has_attribute("download") || link.get_attribute("target").is_some_and(|t| !t.is_empty() && t != "_self") {
        return None;
    }
    let url = Url::new(&field(&link, "href").as_string()?).ok()?;
    let here = Url::new(&field(&link.owner_document()?.into(), "URL").as_string()?).ok()?;
    // A place on the same page is the browser's to scroll to.
    let same_page = !url.hash().is_empty() && url.pathname() == here.pathname() && url.search() == here.search();
    (matches!(url.protocol().as_str(), "http:" | "https:") && !(same_page && url.origin() == here.origin()))
        .then_some(url)
}

fn same_origin(url: &Url) -> bool {
    window().location().origin().is_ok_and(|origin| origin == url.origin())
}

/// A `GET` form goes to the frame by name.
fn submitted(event: Event) {
    if !held() || event.default_prevented() {
        return;
    }
    let Some(form) = event.target().map(JsCast::unchecked_into::<HtmlFormElement>) else { return };
    let plain = |name: &str, only: &str| form.get_attribute(name).is_none_or(|v| v.eq_ignore_ascii_case(only));
    if !plain("method", "get") || !plain("target", "_self") {
        return;
    }
    let Ok(url) = Url::new(&form.action()) else { return };
    if same_origin(&url) {
        if STAY.with_borrow(|s| s.frame.is_none()) {
            open(&url.href(), true);
        }
        let _ = form.set_attribute("target", "rmh-stay");
    }
}

fn held_go(url: &str) {
    let resolved = window().location().href().ok().and_then(|here| Url::new_with_base(url, &here).ok());
    match resolved {
        Some(resolved) if held() && same_origin(&resolved) => open(&resolved.href(), true),
        _ => {
            let _ = window().location().assign(url);
        }
    }
}

fn entry(url: &str) -> JsValue {
    let state = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&state, &"rmhStay".into(), &url.into());
    state.into()
}

/// Shows `url` in the frame, making the frame if there is none. `push` adds the step the back button takes to close it.
fn open(url: &str, push: bool) {
    if let Some(frame) = STAY.with_borrow(|s| s.frame.as_ref().map(|f| f.element.clone())) {
        if let Some(inner) = frame.content_window() {
            let _ = inner.location().assign(url);
        }
        return;
    }
    let Some(body) = dom::body() else { return };
    let Ok(element) = document().create_element("iframe") else { return };
    let element: HtmlIFrameElement = element.unchecked_into();
    let _ = element.set_attribute("name", "rmh-stay");
    let _ = element.set_attribute("data-stay", "");
    let _ = element
        .set_attribute("allow", "microphone; camera; fullscreen; autoplay; clipboard-read; clipboard-write; gamepad");
    let _ = element.set_attribute(
        "style",
        "position:fixed;inset:0;width:100%;height:100%;height:100dvh;border:0;z-index:calc(var(--z-call) - 1);background:var(--site-bg)",
    );
    element.set_src(url);
    let title = document().title();
    let theme = theme_meta().and_then(|m| m.get_attribute("content"));
    if push && let Ok(history) = window().history() {
        let _ = history.push_state_with_url(&entry(url), "", Some(url));
    }
    let children = body.children();
    let hidden = (0..children.length())
        .filter_map(|i| children.item(i))
        .filter(|child| {
            !child.has_attribute(OVER)
                && !child.has_attribute("data-react-aria-top-layer")
                && !matches!(child.tag_name().as_str(), "SCRIPT" | "STYLE")
        })
        .map(|child| {
            let style = child.get_attribute("style");
            let inert = child.has_attribute("inert");
            let _ = child.set_attribute("inert", "");
            dom::set_style(&child, "visibility", Some("hidden"));
            (child, style, inert)
        })
        .collect();
    for media in dom::all::<web_sys::HtmlMediaElement>(&body, "video, audio") {
        let _ = media.pause();
    }
    let load = on(&element, "load", |_| loaded());
    if body.append_child(&element).is_err() {
        return;
    }
    let poll = set_interval_with_handle(follow, Duration::from_millis(250)).ok();
    let frame =
        Frame { element, hidden, title, theme, seen: url.to_owned(), poll, inner: Vec::new(), load: Some(load) };
    STAY.with_borrow_mut(|s| s.frame = Some(frame));
}

fn close() {
    let Some(mut frame) = STAY.with_borrow_mut(|s| s.frame.take()) else { return };
    if let Some(poll) = frame.poll.take() {
        poll.clear();
    }
    frame.inner.clear();
    frame.load = None;
    frame.element.remove();
    for (element, style, inert) in frame.hidden {
        dom::set_attr(&element, "style", style.as_deref());
        if !inert {
            let _ = element.remove_attribute("inert");
        }
    }
    document().set_title(&frame.title);
    set_theme(frame.theme.as_deref());
    if !held() {
        flag(None);
        unlisten();
    }
}

fn inner() -> Option<(HtmlIFrameElement, Window)> {
    let element = STAY.with_borrow(|s| s.frame.as_ref().map(|f| f.element.clone()))?;
    let window = element.content_window()?;
    Some((element, window))
}

/// The frame has a new document: its links that must leave this one are caught.
fn loaded() {
    let Some((element, inner)) = inner() else { return };
    // Another site, which cannot be read or framed.
    if inner.location().href().is_err() {
        return;
    }
    let target: &web_sys::EventTarget = &inner;
    let listeners = vec![on(target, "click", |event| {
        if let Some(url) = followed(&event)
            && (!held() || !same_origin(&url))
        {
            event.prevent_default();
            let _ = window().location().assign(&url.href());
        }
    })];
    STAY.with_borrow_mut(|s| {
        if let Some(frame) = &mut s.frame {
            frame.inner = listeners;
        }
    });
    let active = document().active_element();
    if active.is_none_or(|a| a.tag_name() == "BODY") {
        let _ = element.unchecked_ref::<HtmlElement>().focus();
    }
    follow();
}

fn theme_meta() -> Option<Element> {
    document().query_selector("meta[name=theme-color]").ok().flatten()
}

fn set_theme(colour: Option<&str>) {
    if let (Some(meta), Some(colour)) = (theme_meta(), colour) {
        let _ = meta.set_attribute("content", colour);
    }
}

/// Brings the address bar, title and theme colour to what the frame shows, however it got there.
fn follow() {
    let Some((element, inner)) = inner() else { return };
    let Ok(href) = inner.location().href() else { return };
    if !href.starts_with("http") {
        return;
    }
    let Some(page) = inner.document() else { return };
    let title = page.title();
    if !title.is_empty() && document().title() != title {
        document().set_title(&title);
        let _ = element.set_attribute("title", &title);
    }
    let theme = page.query_selector("meta[name=theme-color]").ok().flatten().and_then(|m| m.get_attribute("content"));
    set_theme(theme.as_deref());
    let before = STAY.with_borrow_mut(|s| {
        let frame = s.frame.as_mut()?;
        (frame.seen != href).then(|| std::mem::replace(&mut frame.seen, href.clone()))
    });
    let Some(before) = before else { return };
    let path = |url: &str| Url::new(url).map(|u| u.pathname()).unwrap_or_default();
    // Nothing holds any more and another page is asked for: it gets the window. A changed query alone may be what
    // the reader is typing, so it stays.
    if !held() && path(&before) != path(&href) {
        let _ = window().location().replace(&href);
    } else if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&entry(&href), "", Some(&href));
    }
}
