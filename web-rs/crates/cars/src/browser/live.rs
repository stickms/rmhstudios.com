//! What both apps share in the browser: the trip panel's polling and actions, the driver's location, the map's script,
//! and hearing what the server's markup says it does.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::{dom, field, lazy, listen};
use site_ui::i18n::use_t;
use site_ui::islands::{dialogs, toast, tooltip};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlInputElement};

use super::net;
use crate::app::state::{Live, Sharing};
use crate::app::trip::tip_amount;
use crate::app::types::Sync;

#[derive(Default)]
struct Poll {
    /// Latest wins: a slow poll must not overwrite a newer answer, or land on another ride.
    turn: Cell<u32>,
    status: RefCell<Option<String>>,
    timer: Cell<Option<IntervalHandle>>,
}

impl Poll {
    fn stop(&self) {
        if let Some(timer) = self.timer.take() {
            timer.clear();
        }
    }
}

/// The panel of one page.
#[derive(Clone)]
pub struct Panel {
    live: Live,
    poll: Rc<Poll>,
    /// Reloads what the page lists.
    changed: Rc<dyn Fn()>,
}

impl Panel {
    pub async fn sync(&self) {
        let Some(id) = self.live.focus.get_untracked() else { return };
        let turn = self.poll.turn.get() + 1;
        self.poll.turn.set(turn);
        let answer = net::read::<Sync>(&format!("/api/rideshare/rides/{}/sync", net::encoded(&id))).await;
        if turn != self.poll.turn.get() {
            return;
        }
        // A failed poll is left to the next one.
        if let Ok(Sync { ride, role }) = answer {
            let status = ride.status.clone();
            self.live.driving.set(role == "driver");
            self.live.ride.set(Some(ride));
            let before = self.poll.status.replace(Some(status.clone()));
            if before.is_some_and(|before| before != status) {
                (self.changed)();
            }
            // Nothing else changes once the trip is over.
            if status == "COMPLETED" || status == "CANCELLED" {
                self.poll.stop();
            }
        }
        self.live.loading.set(false);
    }

    fn ride_path(&self, rest: &str) -> Option<String> {
        let id = self.live.focus.get_untracked()?;
        Some(format!("/api/rideshare/rides/{}{rest}", net::encoded(&id)))
    }

    fn act(&self, action: String) {
        let t = use_t("c-rideshare");
        let live = self.live;
        if live.busy.get_untracked() {
            return;
        }
        let panel = self.clone();
        net::run(async move {
            if action == "cancel" {
                let question = dialogs::Confirm {
                    title: t.s("cancel-this-ride", "Cancel this ride?").into(),
                    danger: true,
                    ..Default::default()
                };
                let Ok(answer) = lazy::confirm(question).await else { return };
                if !answer.await {
                    return;
                }
            }
            if live.busy.get_untracked() {
                return;
            }
            let Some(path) = panel.ride_path("") else { return };
            live.busy.set(true);
            match net::write("POST", &path, json!({ "action": action })).await {
                Ok(()) => {
                    panel.sync().await;
                    (panel.changed)();
                }
                Err((_, said)) => net::refused(said, t.s("action-failed", "Action failed.")),
            }
            live.busy.set(false);
        });
    }

    pub fn chat(&self) {
        let t = use_t("c-rideshare");
        let live = self.live;
        let content = live.draft.with_untracked(|d| d.trim().to_owned());
        if content.is_empty() || live.sending.get_untracked() {
            return;
        }
        let Some(path) = self.ride_path("/messages") else { return };
        let panel = self.clone();
        live.sending.set(true);
        net::run(async move {
            let sent = net::write("POST", &path, json!({ "content": content })).await;
            live.draft.set(String::new());
            live.sending.set(false);
            match sent {
                Ok(()) => panel.sync().await,
                Err((_, said)) => net::refused(said, t.s("could-not-send-message", "Could not send message.")),
            }
        });
    }

    fn rate(&self, stars: u8) {
        let t = use_t("c-rideshare");
        let live = self.live;
        if live.rating.get_untracked().is_some() {
            return;
        }
        let Some(path) = self.ride_path("/rate") else { return };
        let panel = self.clone();
        live.rating.set(Some(stars));
        net::run(async move {
            match net::write("POST", &path, json!({ "rating": stars })).await {
                Ok(()) => {
                    toast::success(t.s("rating-sent", "Rating sent. Thank you."));
                    panel.sync().await;
                }
                Err((_, said)) => {
                    live.rating.set(None);
                    net::refused(said, t.s("could-not-submit-rating", "Could not submit rating."));
                }
            }
        });
    }

    fn tip(&self) {
        let t = use_t("c-rideshare");
        let live = self.live;
        let amount = tip_amount(live);
        if live.tipping.get_untracked() || !(amount > 0.0 && amount <= crate::app::calc::MAX_TIP_CENTS) {
            return;
        }
        let Some(path) = self.ride_path("") else { return };
        let panel = self.clone();
        live.tipping.set(true);
        net::run(async move {
            match net::write("POST", &path, json!({ "action": "tip", "tipCents": amount as u64 })).await {
                Ok(()) => {
                    toast::success(t.s("tip-sent-thanks", "Tip sent. Thank you."));
                    panel.sync().await;
                }
                Err((_, said)) => net::refused(said, t.s("could-not-add-tip", "Could not add your tip.")),
            }
            live.tipping.set(false);
        });
    }

    /// Answers a press on the panel. False for one that is not the panel's.
    pub fn press(&self, act: &str, value: &str) -> bool {
        match act {
            "act" => self.act(value.to_owned()),
            "rate" => {
                if let Ok(stars) = value.parse() {
                    self.rate(stars);
                }
            }
            "tip-pick" => {
                self.live.tip.set(value.parse().ok());
                self.live.custom.set(String::new());
            }
            "tip-send" => self.tip(),
            "dismiss" => {
                self.live.focus.set(None);
                (self.changed)();
            }
            "report" => {
                let id = value.to_owned();
                net::run(async move {
                    let _ = lazy::report("ride", id).await;
                });
            }
            _ => return false,
        }
        true
    }

    pub fn typed(&self, name: &str, value: String) -> bool {
        match name {
            "chat" => self.live.draft.set(value),
            "tip" => {
                self.live.custom.set(value);
                self.live.tip.set(None);
            }
            _ => return false,
        }
        true
    }
}

/// Polls the ride in focus, shares the driver's position while it is under way and keeps its chat at the end.
pub fn panel(live: Live, host: Element, changed: impl Fn() + 'static) -> Panel {
    let panel = Panel { live, poll: Rc::default(), changed: Rc::new(changed) };
    let focus = Memo::new(move |_| live.focus.get());
    let polled = StoredValue::new_local(panel.clone());
    Effect::new(move |_| {
        let id = focus.get();
        let panel = polled.get_value();
        // A different ride: drop everything that belonged to the previous one.
        panel.poll.stop();
        panel.poll.turn.set(panel.poll.turn.get() + 1);
        panel.poll.status.replace(None);
        live.ride.set(None);
        live.driving.set(false);
        live.loading.set(true);
        live.busy.set(false);
        live.rating.set(None);
        live.hover.set(0);
        live.draft.set(String::new());
        live.tip.set(None);
        live.custom.set(String::new());
        if id.is_none() {
            return;
        }
        let first = panel.clone();
        net::run(async move { first.sync().await });
        let again = panel.clone();
        let timer = set_interval_with_handle(
            move || {
                if !live.busy.get_untracked() {
                    let panel = again.clone();
                    net::run(async move { panel.sync().await });
                }
            },
            Duration::from_millis(4000),
        );
        panel.poll.timer.set(timer.ok());
    });
    share(live);
    let messages = Memo::new(move |_| live.ride.with(|r| r.as_ref().map(|r| r.messages.len())));
    Effect::new(move |_| {
        if messages.get().is_none() {
            return;
        }
        let host = host.clone();
        request_animation_frame(move || {
            let Some(list) = dom::find::<Element>(&host, "[data-chat-scroll]") else { return };
            let to = web_sys::ScrollToOptions::new();
            to.set_top(f64::from(list.scroll_height()));
            to.set_behavior(web_sys::ScrollBehavior::Smooth);
            list.scroll_to_with_scroll_to_options(&to);
        });
    });
    panel
}

/// `useDriverLocationShare`: while a driver's trip is under way, the position is sent at most every 8 seconds.
fn share(live: Live) {
    let active = Memo::new(move |_| {
        live.driving.get()
            && live.ride.with(|r| r.as_ref().is_some_and(|r| r.status == "ACCEPTED" || r.status == "IN_PROGRESS"))
    });
    let watching = StoredValue::new_local(None::<i32>);
    Effect::new(move |_| {
        let geolocation = window().navigator().geolocation();
        if let (Some(id), Ok(geolocation)) = (watching.get_value(), &geolocation) {
            geolocation.clear_watch(id);
            watching.set_value(None);
        }
        if !active.get() {
            live.sharing.set(Sharing::Idle);
            return;
        }
        let Ok(geolocation) = geolocation else {
            live.sharing.set(Sharing::Unavailable);
            return;
        };
        let last = Cell::new(0.0);
        let found = Closure::<dyn Fn(JsValue)>::new(move |position: JsValue| {
            if live.sharing.get_untracked() != Sharing::On {
                live.sharing.set(Sharing::On);
            }
            let now = js_sys::Date::now();
            if now - last.get() < 8000.0 {
                return;
            }
            last.set(now);
            let coords = field(&position, "coords");
            let body = json!({
                "lat": field(&coords, "latitude").as_f64(),
                "lng": field(&coords, "longitude").as_f64(),
            });
            net::run(async move {
                let _ = net::write("POST", "/api/rideshare/location", body).await;
            });
        });
        let failed = Closure::<dyn Fn(JsValue)>::new(move |error: JsValue| {
            let denied = field(&error, "code").as_f64() == Some(1.0);
            live.sharing.set(if denied { Sharing::Denied } else { Sharing::Unavailable });
        });
        let options = web_sys::PositionOptions::new();
        options.set_enable_high_accuracy(true);
        options.set_maximum_age(5000);
        options.set_timeout(20_000);
        let id = geolocation.watch_position_with_error_callback_and_options(
            found.into_js_value().unchecked_ref(),
            Some(failed.into_js_value().unchecked_ref()),
            &options,
        );
        watching.set_value(id.ok());
    });
}

/// Fetches the map widget the first time there is something to draw.
pub fn map(src: Option<String>, needed: impl Fn() -> bool + 'static) {
    let asked = Cell::new(false);
    Effect::new(move |_| {
        if !needed() || asked.replace(true) {
            return;
        }
        let (Some(src), Some(body), Ok(script)) = (src.as_deref(), dom::body(), document().create_element("script"))
        else {
            return;
        };
        let _ = script.set_attribute("type", "module");
        let _ = script.set_attribute("src", src);
        let _ = body.append_child(&script);
    });
}

/// Reads what the server left beside the app and draws the app again in its place.
pub fn mount<B: serde::de::DeserializeOwned + 'static, N: IntoView + 'static>(
    name: &str,
    draw: impl FnOnce(B, Element) -> N + 'static,
) {
    let found = |selector: &str| document().query_selector(selector).ok().flatten();
    let Some(host) = found(&format!("[data-cars-app=\"{name}\"]")) else { return };
    let boot = found("[data-cars-boot]").and_then(|b| b.text_content());
    let Some(boot) = boot.and_then(|text| serde_json::from_str::<B>(&text).ok()) else { return };
    host.set_inner_html("");
    let inner = host.clone();
    leptos::mount::mount_to(host.clone().unchecked_into(), move || draw(boot, inner)).forget();
    tooltip::labels(&host);
}

fn target(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok()?
}

/// Hears presses (`data-act="name|value"`), typing (`data-field`) and forms (`data-form`) under `host`.
pub fn hear(
    host: &Element,
    press: impl Fn(&str, &str) + 'static,
    typed: impl Fn(&str, &str, String, &Element) + 'static,
    submit: impl Fn(&str) + 'static,
) {
    listen(host, "click", false, move |event| {
        let Some(act) = target(&event, "[data-act]").and_then(|at| at.get_attribute("data-act")) else { return };
        let (name, value) = act.split_once('|').unwrap_or((&act, ""));
        press(name, value);
    });
    listen(host, "input", false, move |event| {
        let Some(input) = target(&event, "[data-field]") else { return };
        let Some(name) = input.get_attribute("data-field") else { return };
        let (name, at) = name.split_once('|').unwrap_or((&name, ""));
        let value = field(&input, "value").as_string().unwrap_or_default();
        typed(name, at, value, &input);
    });
    listen(host, "submit", false, move |event| {
        event.prevent_default();
        if let Some(form) = target(&event, "[data-form]").and_then(|f| f.get_attribute("data-form")) {
            submit(&form);
        }
    });
}

/// The stars fill up to the one under the pointer.
pub fn hover(host: &Element, live: Live) {
    listen(host, "pointerover", false, move |event| {
        let star = target(&event, "[data-star]").and_then(|s| s.get_attribute("data-star")?.parse().ok());
        let star = star.unwrap_or(0);
        if live.hover.get_untracked() != star {
            live.hover.set(star);
        }
    });
}

/// Writes `value` into a field without losing the caret.
pub fn rewrite(input: &Element, value: &str) {
    let Some(input) = input.dyn_ref::<HtmlInputElement>() else { return };
    if input.value() == value {
        return;
    }
    let caret = input.selection_start().ok().flatten();
    input.set_value(value);
    if let Some(caret) = caret {
        let _ = input.set_selection_range(caret, caret);
    }
}

/// A request's body, built a field at a time.
pub type Body = serde_json::Map<String, Value>;
