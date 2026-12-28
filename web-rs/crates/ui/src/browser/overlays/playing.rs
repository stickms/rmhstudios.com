//! Recently played and playtime (`components/site/{RecentsTracker,PlaytimeTracker}.tsx`) for a page that is a catalog
//! title: it says so with `data-playing` holding the title as JSON. No Rust page is one yet.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};
use web_sys::{Event, EventTarget};

use crate::browser::{api, dom, storage, visible};
use crate::i18n::use_t;
use crate::islands::toast::{Kind, Toast};

const RECENTS: &str = "rmh-recents";
const MOST: usize = 8;
/// `HEARTBEAT_INTERVAL_S` and `IDLE_LIMIT_MS` of `lib/playtime/credit.ts`.
const BEAT: Duration = Duration::from_secs(30);
const IDLE: f64 = 5.0 * 60_000.0;

pub fn start(member: bool) {
    let Some(data) = document().query_selector("[data-playing]").ok().flatten() else { return };
    let Some(data) = data.get_attribute("data-playing") else { return };
    let Ok(title) = serde_json::from_str::<Value>(&data) else { return };
    if !title["href"].is_string() {
        return;
    }
    record(&title);
    if let (true, Some(id)) = (member, title["id"].as_str()) {
        beat(id.to_owned());
    }
}

fn record(title: &Value) {
    let mut entry = title.clone();
    // A recent is named by its address; the id is only playtime's.
    if let Some(entry) = entry.as_object_mut() {
        entry.remove("id");
    }
    entry["at"] = json!(js_sys::Date::now() as u64);
    let mut list = storage::read_json::<Vec<Value>>(RECENTS).unwrap_or_default();
    list.retain(|e| e["href"] != title["href"]);
    list.insert(0, entry);
    list.truncate(MOST);
    storage::write_json(RECENTS, &list);
    if let Ok(event) = Event::new("rmh:recents-changed") {
        let _ = window().dispatch_event(&event);
    }
}

/// A beat every 30s while the tab is seen and was touched in the last five minutes.
fn beat(id: String) {
    let touched = Rc::new(Cell::new(js_sys::Date::now()));
    let page: EventTarget = window().into();
    for name in ["pointerdown", "pointermove", "keydown", "touchstart", "wheel"] {
        let touched = touched.clone();
        std::mem::forget(dom::passive(&page, name, move |_| touched.set(js_sys::Date::now())));
    }
    let send = move || {
        if !visible() || js_sys::Date::now() - touched.get() > IDLE {
            return;
        }
        let body = json!({ "gameId": id });
        leptos::task::spawn_local(async move {
            if let Ok(answer) = api::send::<Value>("POST", "/api/games/playtime", &body).await {
                dropped(&answer);
            }
        });
    };
    let _ = set_interval_with_handle(send, BEAT);
}

/// A trading card dropped: say so, with a way to see it.
fn dropped(answer: &Value) {
    let t = use_t("games-hub");
    for card in answer["drops"].as_array().into_iter().flatten() {
        let name = card["name"].as_str().unwrap_or_default();
        let text = if card["foil"] == true {
            t.with("steam-card-drop-foil", "Foil card drop: {{name}}", &[("name", &name)])
        } else {
            t.with("steam-card-drop", "Card drop: {{name}}", &[("name", &name)])
        };
        Toast::new(Kind::Plain, text)
            .action(t.s("steam-card-drop-view", "View"), || {
                let _ = window().location().assign("/games/inventory");
            })
            .show();
    }
}
