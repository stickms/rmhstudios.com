//! The rider app (`RidePage`): its reads, its booking form and its saved places.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::motion;
use site_ui::i18n::use_t;
use site_ui::islands::toast;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use wasm_split_helpers::{SplitLoaderError, wasm_split};
use web_sys::Element;

use super::live::{self, Body};
use super::{net, search};
use crate::app::ride::{estimate, view};
use crate::app::state::{ACTIVE, RideBoot, Rider};
use crate::app::types::{Places, Rides};

pub fn attach() {
    if document().query_selector("[data-cars-app=\"ride\"]").ok().flatten().is_none() {
        return;
    }
    net::run(async {
        let _ = start().await;
    });
}

#[wasm_split(cars_ride, fallible)]
fn start() -> Result<(), SplitLoaderError> {
    live::mount("ride", |boot: RideBoot, host| {
        let map = boot.map.clone();
        let s = Rider::new(boot);
        if s.user.with_value(Option::is_some) {
            run(s, map, host);
        }
        view(s)
    });
    Ok(())
}

fn load_rides(s: Rider) {
    net::run(async move {
        // A failed load leaves the list as it was.
        if let Ok(answer) = net::read::<Rides>("/api/rideshare/rides?scope=mine").await {
            s.rides.set(answer.rides);
        }
        s.loading_rides.set(false);
    });
}

fn load_places(s: Rider) {
    net::run(async move {
        if let Ok(answer) = net::read::<Places>("/api/rideshare/places").await {
            s.places.set(answer.list());
        }
    });
}

/// The earliest a ride can be scheduled for: five minutes from now, in the reader's own time.
fn min_schedule() -> String {
    let offset = js_sys::Date::new_0().get_timezone_offset();
    let at = js_sys::Date::now() + 5.0 * 60_000.0 - offset * 60_000.0;
    let iso = String::from(js_sys::Date::new(&at.into()).to_iso_string());
    iso.chars().take(16).collect()
}

/// Road distance and time whenever both ends are set.
fn watch_route(s: Rider) {
    let ends = Memo::new(move |_| {
        let at = |v: &Option<crate::app::types::Place>| v.as_ref().map(|p| (p.lat, p.lng));
        s.pickup.value.with(at).zip(s.dropoff.value.with(at))
    });
    let turn = Rc::new(Cell::new(0u32));
    Effect::new(move |_| {
        let ends = ends.get();
        // A new pair of ends: the previous route's fare no longer applies.
        s.route.set(None);
        let asked = turn.get() + 1;
        turn.set(asked);
        let Some(((from_lat, from_lng), (to_lat, to_lng))) = ends else {
            s.routing.set(false);
            return;
        };
        s.routing.set(true);
        let turn = turn.clone();
        net::run(async move {
            let path = format!(
                "/api/rideshare/directions?fromLat={from_lat}&fromLng={from_lng}&toLat={to_lat}&toLng={to_lng}"
            );
            let answer = net::read::<Value>(&path).await;
            if turn.get() != asked {
                return;
            }
            if let Ok(data) = answer
                && let Some(meters) = data["distanceMeters"].as_f64()
            {
                s.route.set(Some((meters, data["durationSeconds"].as_f64().unwrap_or_default())));
            }
            s.routing.set(false);
        });
    });
}

/// `CARS_EASE` (`lib/rmh-cars/motion.ts`) at `x` of the way.
fn ease(x: f64) -> f64 {
    let at = |a: f64, b: f64, t: f64| 3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * b * t * t * (1.0 - t) + t * t * t;
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        if at(0.25, 0.22, mid) < x { low = mid } else { high = mid }
    }
    at(0.74, 0.99, low)
}

fn frame(run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(run);
    let _ = window().request_animation_frame(run.unchecked_ref());
}

fn roll(s: Rider, turn: Rc<Cell<u32>>, asked: u32, from: f64, to: f64, began: f64) {
    frame(move || {
        if turn.get() != asked {
            return;
        }
        let done = ((js_sys::Date::now() - began) / 240.0).min(1.0);
        s.shown.set(crate::app::calc::round(from + (to - from) * ease(done)));
        if done < 1.0 {
            roll(s, turn, asked, from, to, began);
        }
    });
}

/// The fare figure rolls to each new amount (`FareFigure`), and is set at once under Still.
fn watch_fare(s: Rider) {
    let cents = Memo::new(move |_| estimate(s));
    let turn = Rc::new(Cell::new(0u32));
    let from = Cell::new(0.0);
    Effect::new(move |_| {
        let asked = turn.get() + 1;
        turn.set(asked);
        let Some(to) = cents.get() else { return };
        let was = from.replace(to);
        if motion::motion_still() || was == to {
            s.shown.set(to);
        } else {
            roll(s, turn.clone(), asked, was, to, js_sys::Date::now());
        }
    });
}

fn submit(s: Rider) {
    let t = use_t("rideshare");
    if s.submitting.get_untracked() {
        return;
    }
    let (Some(pickup), Some(dropoff)) = (s.pickup.value.get_untracked(), s.dropoff.value.get_untracked()) else {
        toast::error(t.s("error-missing-locations", "Please set both a pickup and a drop-off."));
        return;
    };
    let scheduling = s.scheduling.get_untracked();
    let when = s.scheduled_for.get_untracked();
    if scheduling && when.is_empty() {
        toast::error(t.s("error-missing-schedule-time", "Pick a date and time for your scheduled ride."));
        return;
    }
    let mut body = Body::new();
    let mut put = |key: &str, value: Value| {
        body.insert(key.into(), value);
    };
    put("rideClass", json!(s.class.get_untracked()));
    for (end, place) in [("pickup", pickup), ("dropoff", dropoff)] {
        put(&format!("{end}Label"), json!(place.label));
        put(&format!("{end}Lat"), json!(place.lat));
        put(&format!("{end}Lng"), json!(place.lng));
    }
    let notes = s.notes.get_untracked().trim().to_owned();
    if !notes.is_empty() {
        put("notes", json!(notes));
    }
    if scheduling {
        let at = js_sys::Date::new(&when.into());
        if at.get_time().is_nan() {
            toast::error(t.s("error-missing-schedule-time", "Pick a date and time for your scheduled ride."));
            return;
        }
        put("scheduledFor", json!(String::from(at.to_iso_string())));
    }
    s.submitting.set(true);
    net::run(async move {
        match net::write("POST", "/api/rideshare/rides", Value::Object(body)).await {
            Ok(()) => {
                toast::success(if scheduling {
                    t.s("ride-scheduled-toast", "Ride scheduled. A driver is matched near your pickup time.")
                } else {
                    t.s("ride-requested-toast", "Ride requested. Finding you a driver.")
                });
                search::clear(s.pickup);
                search::clear(s.dropoff);
                s.notes.set(String::new());
                s.route.set(None);
                s.scheduling.set(false);
                s.scheduled_for.set(String::new());
                load_rides(s);
            }
            Err((0, _)) => {
                toast::error(t.s("error-generic", "Something went wrong. Please try again."));
            }
            Err((_, said)) => net::refused(said, t.s("error-request-failed", "Could not request your ride.")),
        }
        s.submitting.set(false);
    });
}

fn unschedule(s: Rider, id: String) {
    let t = use_t("rideshare");
    net::run(async move {
        let path = format!("/api/rideshare/rides/{}", net::encoded(&id));
        match net::write("POST", &path, json!({ "action": "cancel" })).await {
            Ok(()) => {
                toast::success(t.s("success-ride-cancelled", "Scheduled ride cancelled."));
                load_rides(s);
            }
            Err((_, said)) => net::refused(said, t.s("error-cancel-failed", "Could not cancel.")),
        }
    });
}

fn stop_adding(s: Rider) {
    s.adding.set(false);
    search::clear(s.place);
    s.place_name.set(String::new());
}

fn save_place(s: Rider) {
    let t = use_t("c-rideshare");
    if s.saving.get_untracked() {
        return;
    }
    let name = s.place_name.get_untracked().trim().to_owned();
    let Some(place) = s.place.value.get_untracked().filter(|_| !name.is_empty()) else {
        toast::error(t.s("pick-location-and-name", "Pick a location and give it a name."));
        return;
    };
    s.saving.set(true);
    net::run(async move {
        let body = json!({ "label": name, "address": place.label, "lat": place.lat, "lng": place.lng });
        match net::write("POST", "/api/rideshare/places", body).await {
            Ok(()) => {
                toast::success(t.s("place-saved", "Place saved."));
                stop_adding(s);
                load_places(s);
            }
            Err((_, said)) => net::refused(said, t.s("could-not-save-place", "Could not save place.")),
        }
        s.saving.set(false);
    });
}

fn remove_place(s: Rider, id: String) {
    let t = use_t("c-rideshare");
    net::run(async move {
        let path = format!("/api/rideshare/places/{}", net::encoded(&id));
        match net::write("DELETE", &path, json!({})).await {
            Ok(()) => load_places(s),
            Err(_) => {
                toast::error(t.s("could-not-remove-place", "Could not remove place."));
            }
        }
    });
}

fn run(s: Rider, map: Option<String>, host: Element) {
    let panel = live::panel(s.live, host.clone(), move || load_rides(s));
    // A ride in flight brings the panel up, and it stays through completion until it is dismissed.
    let active = Memo::new(move |_| {
        s.rides.with(|r| r.iter().find(|r| ACTIVE.contains(&r.status.as_str())).map(|r| r.id.clone()))
    });
    Effect::new(move |_| {
        if let Some(id) = active.get()
            && s.live.focus.with_untracked(|f| f.as_ref() != Some(&id))
        {
            s.live.focus.set(Some(id));
        }
    });
    for field in [s.pickup, s.dropoff, s.place] {
        search::watch(field);
    }
    watch_route(s);
    watch_fare(s);
    live::map(map, move || {
        s.live.ride.with(Option::is_some)
            || (s.pickup.value.with(Option::is_some) && s.dropoff.value.with(Option::is_some))
    });
    let press_panel = panel.clone();
    let typed_panel = panel.clone();
    live::hear(
        &host,
        move |act, value| {
            if press_panel.press(act, value) {
                return;
            }
            match act {
                "class" => s.class.set(value.into()),
                "schedule" => {
                    s.min_time.set(min_schedule());
                    s.scheduling.update(|on| *on = !*on);
                }
                "submit" => submit(s),
                "unschedule" => unschedule(s, value.into()),
                "refresh" => load_rides(s),
                "add" => s.adding.set(true),
                "add-cancel" => stop_adding(s),
                "save-place" => save_place(s),
                "remove" => remove_place(s, value.into()),
                "clear" => search::clear(s.search(value)),
                "current" => search::locate(s.search(value)),
                "saved" => {
                    let (name, id) = value.split_once('|').unwrap_or((value, ""));
                    if let Some(place) = s.places.with_untracked(|p| p.iter().find(|p| p.id == id).cloned()) {
                        search::pick(s.search(name), place);
                    }
                }
                _ => {}
            }
        },
        move |name, at, value, _| {
            if typed_panel.typed(name, value.clone()) {
                return;
            }
            match name {
                "search" => s.search(at).query.set(value),
                "notes" => s.notes.set(value),
                "when" => s.scheduled_for.set(value),
                "place-name" => s.place_name.set(value),
                _ => {}
            }
        },
        move |form| {
            if form == "chat" {
                panel.chat();
            }
        },
    );
    // The list opens again when a field that has answers is come back to.
    site_ui::browser::listen(&host, "focusin", false, move |event| {
        let Some(input) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(name) = input.get_attribute("data-field").and_then(|f| f.strip_prefix("search|").map(str::to_owned))
        {
            let field = s.search(&name);
            if field.results.with_untracked(|r| !r.is_empty()) {
                field.open.set(true);
            }
        }
    });
    live::hover(&host, s.live);
}
