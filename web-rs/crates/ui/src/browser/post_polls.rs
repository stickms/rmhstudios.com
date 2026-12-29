//! When a ranked or quiz poll ends, as how far off that is (`lib/i18n/relative-time.ts`).

use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::visible;
use crate::dates::Moment;

const EVERY: Duration = Duration::from_secs(60);

pub fn attach() {
    thread_local!(static TICKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if tell() && !TICKING.replace(true) {
        let _ = set_interval_with_handle(
            || {
                if visible() {
                    tell();
                }
            },
            EVERY,
        );
    }
}

/// Whether there were any.
fn tell() -> bool {
    let Ok(times) = document().query_selector_all("time[data-when]") else { return false };
    for index in 0..times.length() {
        let Some(time) = times.item(index).and_then(|node| node.dyn_into::<Element>().ok()) else { continue };
        let at = time.get_attribute("datetime").as_deref().and_then(Moment::read);
        let (Some(at), Some(words)) = (at, time.get_attribute("data-when")) else { continue };
        let text = words.replace("{{when}}", &from_now(at));
        if time.text_content().as_deref() != Some(&text) {
            time.set_text_content(Some(&text));
        }
    }
    times.length() > 0
}

fn from_now(at: Moment) -> String {
    const UNITS: [(f64, &str); 5] =
        [(31_536_000.0, "year"), (2_592_000.0, "month"), (86_400.0, "day"), (3_600.0, "hour"), (60.0, "minute")];
    let seconds = ((at.ms() as f64 - js_sys::Date::now()) / 1000.0).round();
    let (size, unit) = UNITS.into_iter().find(|(size, _)| seconds.abs() >= *size).unwrap_or((1.0, "second"));
    let lang = document().document_element().and_then(|html| html.get_attribute("lang"));
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"numeric".into(), &"auto".into());
    let locales = js_sys::Array::of1(&lang.unwrap_or_else(|| "en".to_owned()).into());
    // `Math.round`: half goes up, also below zero.
    js_sys::Intl::RelativeTimeFormat::new(&locales, &options).format((seconds / size + 0.5).floor(), unit).into()
}
