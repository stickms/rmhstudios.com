//! Bedtime starts and ends while a page stays open (`components/access/AccessMount.tsx`). The first answer is painted
//! before the page shows (`lib/prepaint/access.ts`).

use std::time::Duration;

use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};

use super::storage;
use crate::calc::upkeep::{quiet_hours, within};

/// Only a member who turned bedtime mode on has a clock to watch.
pub fn attach() {
    if storage::read_json::<Value>("rmh-access").is_some_and(|prefs| prefs["bedtime"] == true) {
        let _ = set_interval_with_handle(check, Duration::from_secs(60));
    }
}

/// Dims the page or not by the clock as it is now.
pub(super) fn check() {
    let Some(html) = document().document_element() else { return };
    let kept = storage::read("rmh-quiet-hours").unwrap_or_default();
    let on = quiet_hours(&kept).is_some_and(|(start, end, zone)| within(start, end, minute(zone)));
    let _ = if on { html.set_attribute("data-bedtime", "1") } else { html.remove_attribute("data-bedtime") };
}

/// The minute of the day where the window was set, or on the device for no zone or one it does not know.
fn minute(zone: Option<&str>) -> u32 {
    let now = js_sys::Date::new_0();
    let device = now.get_hours() * 60 + now.get_minutes();
    let Some(zone) = zone else { return device };
    let options = js_sys::Object::new();
    for (key, value) in [("timeZone", zone), ("hour", "2-digit"), ("minute", "2-digit"), ("hourCycle", "h23")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    // `toLocaleTimeString` throws for a zone it does not know; the constructor is asked through `Reflect` for that.
    let Ok(maker) = js_sys::Reflect::get(&js_sys::global(), &"Intl".into())
        .and_then(|intl| js_sys::Reflect::get(&intl, &"DateTimeFormat".into()))
    else {
        return device;
    };
    let arguments = js_sys::Array::of2(&"en-GB".into(), &options);
    let Ok(format) = js_sys::Reflect::construct(maker.unchecked_ref::<js_sys::Function>(), &arguments) else {
        return device;
    };
    let method: Result<JsValue, JsValue> = js_sys::Reflect::get(&format, &"format".into());
    let Ok(method) = method else { return device };
    let said: Result<JsValue, JsValue> =
        js_sys::Reflect::apply(method.unchecked_ref::<js_sys::Function>(), &format, &js_sys::Array::of1(&now));
    let text = said.ok().and_then(|t| t.as_string()).unwrap_or_default();
    let mut parts = text.split(':').map(|p| p.trim().parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(hours), Some(minutes)) => hours % 24 * 60 + minutes,
        _ => device,
    }
}
