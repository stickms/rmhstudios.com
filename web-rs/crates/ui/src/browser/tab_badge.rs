//! The unread total on the tab's title, its icon and the installed app's icon (`components/site/TabBadge.tsx`,
//! `lib/tab-badge.ts`, `hooks/useAppBadge.ts`). The count is the inbox's, so this asks for nothing.

use js_sys::{Function, Object, Reflect};
use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlImageElement};

use super::{inbox, listen, storage};
use crate::calc::tab_title::badged;

const FAVICON: &str = "/favicon.svg";

fn wanted() -> bool {
    storage::read("rmh-tab-badge").as_deref() != Some("0")
}

pub fn attach() {
    let unread = inbox::unread();
    // The member's switch is in their settings, which tell of a change.
    let shown = RwSignal::new(wanted());
    listen(&window(), "rmh:tab-badge-pref", false, move |_| shown.set(wanted()));
    Effect::new(move |dotted: Option<bool>| {
        let count = if shown.get() { unread.get() } else { 0 };
        let title = document().title();
        let next = badged(&title, count);
        if next != title {
            document().set_title(&next);
        }
        app_badge(count);
        // The icon is redrawn only when there starts or stops being something.
        let dot = count > 0;
        if dot != dotted.unwrap_or(false) {
            favicon(dot);
        }
        dot
    });
}

fn call(target: &JsValue, method: &str, argument: &JsValue) {
    let found = Reflect::get(target, &method.into()).ok().and_then(|f| f.dyn_into::<Function>().ok());
    if let Some(function) = found {
        let _ = function.call1(target, argument);
    }
}

fn app_badge(count: usize) {
    let navigator: JsValue = window().navigator().into();
    let count = count.min(999) as f64;
    if count > 0.0 {
        call(&navigator, "setAppBadge", &count.into());
    } else {
        call(&navigator, "clearAppBadge", &JsValue::UNDEFINED);
    }
    // The service worker counts on from here while the app is closed.
    let worker =
        Reflect::get(&navigator, &"serviceWorker".into()).and_then(|sw| Reflect::get(&sw, &"controller".into()));
    if let Ok(worker) = worker
        && worker.is_object()
    {
        let message = Object::new();
        let _ = Reflect::set(&message, &"type".into(), &"RMH_BADGE_SET".into());
        let _ = Reflect::set(&message, &"count".into(), &count.into());
        call(&worker, "postMessage", &message);
    }
}

fn icon_link() -> Option<Element> {
    let selector = "link[rel='icon'][type='image/svg+xml'], link[rel='icon']";
    document().query_selector(selector).ok().flatten()
}

fn favicon(dot: bool) {
    let Some(link) = icon_link() else { return };
    if !dot {
        let _ = link.set_attribute("href", FAVICON);
        return;
    }
    let Ok(image) = HtmlImageElement::new() else { return };
    let loaded = image.clone();
    let draw = Closure::once_into_js(move || {
        if let Some(url) = drawn(&loaded) {
            let _ = link.set_attribute("href", &url);
        }
    });
    image.set_onload(Some(draw.unchecked_ref()));
    image.set_src(FAVICON);
}

/// The site's icon with the dot on it.
fn drawn(image: &HtmlImageElement) -> Option<String> {
    const SIZE: f64 = 64.0;
    let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.unchecked_into();
    canvas.set_width(SIZE as u32);
    canvas.set_height(SIZE as u32);
    let ctx: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.unchecked_into();
    ctx.draw_image_with_html_image_element_and_dw_and_dh(image, 0.0, 0.0, SIZE, SIZE).ok()?;
    let styles = window().get_computed_style(&document().document_element()?).ok()??;
    let colour = |name: &str, fallback: &str| {
        let value = styles.get_property_value(name).unwrap_or_default();
        let value = value.trim();
        if value.is_empty() { fallback.to_owned() } else { value.to_owned() }
    };
    // The fixed notify pink, never the theme's accent.
    let r = SIZE * 0.22;
    for (radius, fill) in [(r + 3.0, colour("--site-bg", "#000")), (r, colour("--site-notify", "#ff5c7a"))] {
        ctx.begin_path();
        ctx.arc(SIZE - r - 2.0, r + 2.0, radius, 0.0, std::f64::consts::TAU).ok()?;
        ctx.set_fill_style_str(&fill);
        ctx.fill();
    }
    canvas.to_data_url().ok()
}
