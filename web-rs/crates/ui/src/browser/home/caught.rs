//! "You're all caught up" and "Since your visit" (`hooks/useCaughtUpMarker.ts`, `lib/feed/caught-up.ts`): a member's
//! own browser remembers the newest post it has shown them. For you only.

use std::cell::RefCell;

use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use web_sys::Element;

use super::{Feed, copy, feed};
use crate::browser::dom::{all, find};
use crate::browser::{listen, member, page_locale, storage, visible};
use crate::calc::caught;
use crate::i18n::use_t;

#[derive(Deserialize, Serialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
struct Visit {
    seen_through: Option<String>,
    left_at: Option<String>,
}

thread_local!(static VISIT: RefCell<Visit> = RefCell::default());

fn key() -> Option<String> {
    member().map(|id| ["rmh:feed:seen-through:v2:", &id].concat())
}

fn stored(key: &str) -> Visit {
    storage::read_json(key).and_then(|value| serde_json::from_value(value).ok()).unwrap_or_default()
}

fn ms(iso: &str) -> f64 {
    js_sys::Date::parse(iso)
}

pub fn attach(held: &Feed) {
    let Some(key) = key() else { return };
    VISIT.set(stored(&key));
    place(held);
    listen(&window(), "pagehide", false, |_| leave());
    listen(&document(), "visibilitychange", false, |_| {
        if !visible() {
            leave();
        }
    });
}

/// Keeps the newest post shown, and when the reader went.
fn leave() {
    let (Some(key), Some(feed)) = (key(), feed()) else { return };
    let mut visit = stored(&key);
    for row in rows(&feed) {
        let Some(at) = row.get_attribute("data-at") else { continue };
        if visit.seen_through.as_deref().is_none_or(|seen| ms(&at) > ms(seen)) {
            visit.seen_through = Some(at);
        }
    }
    visit.left_at = Some(String::from(js_sys::Date::new_0().to_iso_string()));
    storage::write_json(&key, &visit);
}

fn rows(feed: &Feed) -> Vec<Element> {
    all(&feed.posts, "article[data-at]")
}

/// Puts the divider before the previous visit's first post, and the line under the heading.
pub(super) fn place(feed: &Feed) {
    let olds = all::<Element>(&feed.root, ".lq-caught[role=separator], [data-visit]");
    let gone = || olds.iter().for_each(Element::remove);
    let visit = VISIT.with_borrow(Clone::clone);
    let Some(seen) = visit.seen_through.as_deref().map(ms).filter(|_| !feed.following.get()) else {
        return gone();
    };
    let mut rows = rows(feed);
    let times: Vec<f64> = rows.iter().map(|row| row.get_attribute("data-at").map_or(f64::NAN, |at| ms(&at))).collect();
    let (new, boundary) = caught::boundary(&times, seen);
    let boundary = boundary.map(|at| rows.swap_remove(at));
    let line = visit.left_at.as_deref().filter(|_| new > 0).map(|since| line(since, new));
    // Before the row's place in the feed, which for one that faded in is its wrapper.
    let at = boundary.map(|row| row.parent_element().filter(|p| p.class_name() == "arrive-group").unwrap_or(row));
    // Every page that joins the feed asks again, and nearly always it stands where it should.
    let stands = |old: &Element| match old.has_attribute("data-visit") {
        true => old.text_content() == line,
        false => at.is_some() && old.next_element_sibling() == at,
    };
    if !olds.is_empty()
        && olds.iter().all(stands)
        && at.is_some() == olds.iter().any(|old| !old.has_attribute("data-visit"))
    {
        return;
    }
    gone();
    if let Some(text) = &line
        && let Some(head) = find::<Element>(&feed.root, ".home-feed__head")
    {
        paragraph(text, "home-feed__live", |p| head.append_child(p).is_ok());
    }
    let Some(at) = at else { return };
    let Some(divider) = copy("caught").and_then(|holder| holder.first_element_child()) else { return };
    if at.before_with_node_1(&divider).is_err() {
        return;
    }
    if let Some(text) = &line
        && let Some(earlier) = find::<Element>(&divider, ".lq-caught__earlier")
    {
        paragraph(text, "lq-caught__line", |p| earlier.before_with_node_1(p).is_ok());
    }
}

fn paragraph(text: &str, class: &str, put: impl FnOnce(&Element) -> bool) {
    if let Ok(p) = document().create_element("p") {
        let _ = p.set_attribute("class", class);
        let _ = p.set_attribute("data-visit", "");
        p.set_text_content(Some(text));
        put(&p);
    }
}

/// "Since your visit at 9:12 AM · 14 new posts" (`VisitLine`).
fn line(since: &str, new: usize) -> String {
    let t = use_t("f-feed-plus");
    let text = t.count(
        "visit-line",
        "Since your visit at {{when}} · {{formatted}} new post",
        "Since your visit at {{when}} · {{formatted}} new posts",
        new,
    );
    // Isolated (FSI … PDI), so a time in one direction does not pull the count into its run.
    text.replace("{{when}}", &["\u{2068}", &when(since), "\u{2069}"].concat())
        .replace("{{formatted}}", &new.to_string())
}

/// The time today, with the day this week, else the date.
fn when(since: &str) -> String {
    let at = js_sys::Date::new(&since.into());
    let now = js_sys::Date::new_0();
    let parts: &[(&str, &str)] = if at.to_date_string() == now.to_date_string() {
        &[("hour", "numeric"), ("minute", "2-digit")]
    } else if now.get_time() - at.get_time() < 6.0 * 86_400_000.0 {
        &[("weekday", "short"), ("hour", "numeric"), ("minute", "2-digit")]
    } else {
        &[("day", "numeric"), ("month", "short")]
    };
    let options = js_sys::Object::new();
    for (name, value) in parts {
        let _ = js_sys::Reflect::set(&options, &(*name).into(), &(*value).into());
    }
    let locales = js_sys::Array::of1(&page_locale().code.into());
    let format = js_sys::Intl::DateTimeFormat::new(&locales, &options).format();
    format.call1(&JsValue::NULL, &at).ok().and_then(|said| said.as_string()).unwrap_or_default()
}
