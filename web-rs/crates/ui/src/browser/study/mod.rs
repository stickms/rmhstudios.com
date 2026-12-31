//! RMH Study's landing, focus history and exam planner (`components/rmhstudy/`), worked on the server's markup.

mod buddy;
mod history;
mod landing;
mod planner;

use std::cell::RefCell;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, MouseEvent};

use super::dom::{find, set_attr};
use super::socket::{Heard, Socket};
use super::{listen, page_locale, storage};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::Icon;
use crate::islands::toast::{Kind, Toast};
use crate::study_icon;

thread_local! {
    /// The page's one connection to the hub, held for as long as the page is.
    static SOCKET: RefCell<Option<Socket>> = RefCell::default();
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-study]") else { return };
    appearance(&root);
    back(&root);
    match root.get_attribute("data-study").as_deref() {
        Some("landing") => landing::attach(root),
        Some("history") => history::attach(root),
        Some("planner") => planner::attach(root),
        _ => {}
    }
}

/// The appearance this browser keeps (`rmhstudy-settings`). The server draws the light one, the default.
fn appearance(root: &Element) {
    let kept = storage::read_json::<Value>("rmhstudy-settings");
    let theme = kept.as_ref().and_then(|kept| kept["state"]["settings"]["theme"].as_str());
    let theme = match theme {
        None | Some("light") => return,
        Some("high-contrast") => "high-contrast",
        _ => "dark",
    };
    let classes = root.class_list();
    let _ = classes.remove_1("app-light");
    if theme == "high-contrast" {
        let _ = classes.add_1("app-high-contrast");
    }
    set_attr(root, "data-app-theme", Some(theme));
}

/// The corner arrow steps back where there is a page of ours to go back to (`useBackOrFallback`).
fn back(root: &Element) {
    let Some(link) = find::<Element>(root, "[data-study-back]") else { return };
    listen(&link, "click", false, |event| {
        let click = event.unchecked_ref::<MouseEvent>();
        if click.ctrl_key() || click.meta_key() || click.shift_key() || click.alt_key() || click.button() != 0 {
            return;
        }
        let own = window().location().origin().is_ok_and(|own| document().referrer().starts_with(&own));
        if let Ok(history) = window().history()
            && own
            && history.length().is_ok_and(|length| length > 1)
        {
            event.prevent_default();
            let _ = history.back();
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Connecting,
    Connected,
    Reconnecting,
}

/// The dot in the header and the strip above it (`ConnectionBanner`).
fn show_status(root: &Element, status: Status) {
    let t = use_t("shared");
    let (tone, label) = match status {
        Status::Connecting => ("text-app-warning", t.s("connecting", "Connecting…")),
        Status::Connected => ("text-app-success", t.s("connected", "Connected")),
        Status::Reconnecting => ("text-app-warning", t.s("reconnecting", "Reconnecting…")),
    };
    if let Some(dot) = find::<Element>(root, "[data-study-dot]") {
        set_attr(&dot, "class", Some(&["shrink-0 ", tone].concat()));
        set_attr(&dot, "title", Some(label));
        set_attr(&dot, "aria-label", Some(label));
    }
    let Some(banner) = find::<Element>(root, "[data-study-banner]") else { return };
    let color = match status {
        Status::Connected => return banner.set_inner_html(""),
        Status::Reconnecting => "var(--app-warning, #d9c36e)",
        Status::Connecting => "var(--app-info, #7cacd4)",
    };
    banner.set_inner_html(
        &[
            r#"<div role="status" aria-live="polite" class="flex items-center justify-center gap-2 px-3 py-1.5 text-xs font-medium" style="color:"#,
            color,
            r#";background-color:color-mix(in srgb, currentColor 12%, transparent);border-bottom:1px solid color-mix(in srgb, currentColor 28%, transparent)">"#,
            &study_icon!(Icon::LoaderCircle, "h-3.5 w-3.5 shrink-0 app-spin"),
            "<span>",
            &esc(label),
            "</span></div>",
        ]
        .concat(),
    );
}

/// Joins the hub if the page has not, and hears its events. False if there is no hub to join.
fn connect(heard: impl Fn(&Socket, Heard) + 'static) -> bool {
    let socket = super::call::hub("/socket/", heard);
    let joined = socket.is_some();
    SOCKET.with_borrow_mut(|held| *held = socket);
    joined
}

fn emit(name: &str, data: Value) -> bool {
    let socket = SOCKET.with_borrow(Clone::clone);
    socket.is_some_and(|socket| socket.emit(name, &data))
}

/// The hub's own words for a refusal, and for being put out of a room.
fn heard_trouble(name: &str, data: &Value) {
    match name {
        "rmhstudy:room:kicked" => {
            Toast::new(Kind::Warning, "You have been kicked from the room.").show();
        }
        "rmhstudy:error" => {
            crate::islands::toast::error(data["message"].as_str().unwrap_or("An error occurred."));
        }
        _ => {}
    }
}

fn open_room(code: &str) {
    super::stay::go(&["/rmhstudy/", &crate::address::segment(code)].concat());
}

fn input_of(event: &Event) -> Option<(Element, String)> {
    let at = event.target()?.dyn_into::<Element>().ok()?;
    let value = js_sys::Reflect::get(&at, &"value".into()).ok()?.as_string()?;
    Some((at, value))
}

/// `Number(text)`.
fn number_of(text: &str) -> f64 {
    JsValue::from_str(text).unchecked_into_f64()
}

fn time_zone() -> Option<String> {
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
    js_sys::Reflect::get(&format.resolved_options(), &"timeZone".into()).ok()?.as_string()
}

/// `moment.toLocaleString(language, options)`.
fn written(moment: &js_sys::Date, options: &Value) -> String {
    let options = js_sys::JSON::parse(&options.to_string()).unwrap_or(JsValue::UNDEFINED);
    moment.to_locale_string(page_locale().code, &options).into()
}

/// A day key as the reader writes it: the key's own day wherever they are.
fn day_written(key: &str, mut options: Value) -> String {
    options["timeZone"] = json!("UTC");
    written(&js_sys::Date::new(&[key, "T00:00:00Z"].concat().into()), &options)
}
