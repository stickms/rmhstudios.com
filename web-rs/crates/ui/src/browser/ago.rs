//! `<time data-ago>` says how long ago it was, from the moment the page is up (`components/ui/RelativeTime.tsx`).

use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::visible;
use crate::dates::{Moment, ago};

const EVERY: Duration = Duration::from_secs(30);

pub fn attach() {
    if tell() {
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
pub(super) fn tell() -> bool {
    let Ok(times) = document().query_selector_all("time[data-ago]") else { return false };
    let now = Moment::from_ms(js_sys::Date::now() as i64);
    for index in 0..times.length() {
        let Some(time) = times.item(index).and_then(|node| node.dyn_into::<Element>().ok()) else { continue };
        if let Some(then) = time.get_attribute("datetime").as_deref().and_then(Moment::read) {
            let text = ago(then, now);
            if time.text_content().as_deref() != Some(&text) {
                time.set_text_content(Some(&text));
            }
        }
    }
    times.length() > 0
}
