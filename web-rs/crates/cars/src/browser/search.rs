//! `LocationSearch` in the browser: the debounced search, the device's position, and the list of answers, which is put
//! at the end of `<body>` as React's `AnchoredMenu` portals it.

use std::cell::RefCell;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use site_ui::browser::dom::{self, Listener, esc, on};
use site_ui::browser::field;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, markup};
use site_ui::islands::toast::{self, Kind, Toast};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, KeyboardEvent, Node};

use super::net;
use crate::app::state::Search;
use crate::app::types::Place;

const ROW: &str = "flex min-h-11 w-full py-2 text-start text-site-text transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50 items-start gap-2";

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    results: Vec<Place>,
}

thread_local!(static MENUS: RefCell<Vec<(&'static str, Element, Vec<Listener>)>> = RefCell::default());

pub fn pick(search: Search, place: Place) {
    search.value.set(Some(Place { id: String::new(), saved: String::new(), ..place }));
    search.query.set(String::new());
    search.results.set(Vec::new());
    search.open.set(false);
}

pub fn clear(search: Search) {
    search.value.set(None);
    search.query.set(String::new());
    search.results.set(Vec::new());
}

fn close(name: &str) {
    MENUS.with_borrow_mut(|menus| {
        menus.retain(|(menu, element, _)| {
            if *menu != name {
                return true;
            }
            element.remove();
            false
        });
    });
}

/// Searches as the field is typed in and shows what it finds.
pub fn watch(search: Search) {
    Effect::new(move |_| {
        let query = search.query.get();
        if search.value.with(Option::is_some) {
            return;
        }
        let turn = search.turn.get_untracked() + 1;
        search.turn.set(turn);
        let query = query.trim().to_owned();
        if query.encode_utf16().count() < 3 {
            search.results.set(Vec::new());
            search.loading.set(false);
            return;
        }
        search.loading.set(true);
        search.error.set(None);
        let ask = move || {
            if search.turn.get_untracked() != turn {
                return;
            }
            net::run(async move {
                let answer = net::read::<Found>(&format!("/api/rideshare/geocode?q={}", net::encoded(&query))).await;
                if search.turn.get_untracked() != turn {
                    return;
                }
                match answer {
                    Ok(found) => {
                        search.results.set(found.results);
                        search.open.set(true);
                    }
                    Err((status, body)) => {
                        let failed = use_t("c-rideshare").s("search-failed", "Search failed");
                        search.error.set(Some(body["error"].as_str().unwrap_or(failed).to_owned()));
                        if status > 0 {
                            search.results.set(Vec::new());
                        }
                    }
                }
                search.loading.set(false);
            });
        };
        set_timeout(ask, Duration::from_millis(450));
    });
    Effect::new(move |_| {
        let results = search.results.get();
        let show = search.open.get() && !results.is_empty() && search.value.with(Option::is_none);
        close(search.name);
        if show {
            open(search, &results);
        }
    });
}

fn anchor(name: &str) -> Option<Element> {
    document().query_selector(&format!("[data-search=\"{name}\"]")).ok().flatten()
}

fn place_menu(menu: &Element, name: &str) {
    let Some(rect) = anchor(name).map(|a| a.get_bounding_client_rect()) else { return };
    let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
    let (below, above) = (height - rect.bottom() - 12.0, rect.top() - 12.0);
    let tall = f64::from(menu.scroll_height()).min(256.0);
    let up = below < tall && above > below;
    let px = dom::px;
    dom::set_attr(menu, "data-side", Some(if up { "top" } else { "bottom" }));
    dom::set_style(menu, "top", (!up).then(|| px(rect.bottom() + 4.0)).as_deref());
    dom::set_style(menu, "bottom", up.then(|| px(height - rect.top() + 4.0)).as_deref());
    dom::set_style(menu, "left", Some(&px(rect.left())));
    dom::set_style(menu, "--anchored-menu-anchor-w", Some(&px(rect.width().round())));
    dom::set_style(menu, "--anchored-menu-max-h", Some(&px(if up { above } else { below }.min(256.0))));
}

fn open(search: Search, results: &[Place]) {
    let words = use_t("c-rideshare").s("search-placeholder", "Search for an address or place");
    let pin = markup(Icon::MapPin, "mt-0.5 h-4 w-4 shrink-0 text-site-text-muted");
    let rows: String = results
        .iter()
        .enumerate()
        .map(|(at, place)| {
            format!(
                r#"<button type="button" data-slot="list-row" class="{ROW}" role="option" aria-selected="false" data-at="{at}" data-evert="" data-row-glow="">{pin}<span class="min-w-0 flex-1">{}</span></button>"#,
                esc(&place.label),
            )
        })
        .collect();
    let html = format!(
        r#"<div role="listbox" tabindex="-1" aria-label="{}" data-slot="anchored-menu" data-align="start" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 w-[var(--anchored-menu-anchor-w)] max-h-64">{rows}</div>"#,
        esc(words),
    );
    let Some(menu) = dom::append(&html) else { return };
    place_menu(&menu, search.name);
    let (name, list) = (search.name, results.to_vec());
    let mut listeners = vec![on(&menu, "click", move |event: Event| {
        let at = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[data-at]").ok()?);
        let at = at.and_then(|row| row.get_attribute("data-at")?.parse::<usize>().ok());
        if let Some(place) = at.and_then(|at| list.get(at)) {
            pick(search, place.clone());
        }
    })];
    let page: web_sys::EventTarget = document().into();
    let inside = menu.clone();
    listeners.push(on(&page, "pointerdown", move |event| {
        let at = event.target().and_then(|t| t.dyn_into::<Node>().ok());
        let held = inside.contains(at.as_ref()) || anchor(name).is_some_and(|a| a.contains(at.as_ref()));
        if !held {
            search.open.set(false);
        }
    }));
    let keys = menu.clone();
    listeners.push(on(&page, "keydown", move |event: Event| {
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        if key == "Escape" {
            search.open.set(false);
            if let Some(input) = anchor(name).and_then(|a| a.query_selector("input").ok().flatten()) {
                dom::focus(&input);
            }
            return;
        }
        let rows = dom::all::<Element>(&keys, "[data-at]");
        let now = document().active_element();
        let Some(at) = rows.iter().position(|row| now.as_ref() == Some(row)) else { return };
        let to = match key.as_str() {
            "ArrowDown" => (at + 1) % rows.len(),
            "ArrowUp" => (at + rows.len() - 1) % rows.len(),
            "Home" => 0,
            "End" => rows.len() - 1,
            _ => return,
        };
        event.prevent_default();
        dom::focus(&rows[to]);
    }));
    let moved = menu.clone();
    listeners.push(dom::capture(&page, "scroll", move |_| place_menu(&moved, name)));
    let sized = menu.clone();
    let view: web_sys::EventTarget = window().into();
    listeners.push(on(&view, "resize", move |_| place_menu(&sized, name)));
    MENUS.with_borrow_mut(|menus| menus.push((name, menu, listeners)));
}

fn options(timeout: u32, age: u32) -> web_sys::PositionOptions {
    let options = web_sys::PositionOptions::new();
    options.set_enable_high_accuracy(true);
    options.set_timeout(timeout);
    options.set_maximum_age(age);
    options
}

/// "Current location".
pub fn locate(search: Search) {
    let t = use_t("c-rideshare");
    let Ok(geolocation) = window().navigator().geolocation() else {
        toast::error(t.s("location-services-unavailable", "Location services aren't available on this device."));
        return;
    };
    search.locating.set(true);
    let found = Closure::once_into_js(move |position: JsValue| {
        let coords = field(&position, "coords");
        let lat = field(&coords, "latitude").as_f64().unwrap_or_default();
        let lng = field(&coords, "longitude").as_f64().unwrap_or_default();
        net::run(async move {
            let answer = net::read::<Value>(&format!("/api/rideshare/reverse?lat={lat}&lng={lng}")).await;
            let label = match &answer {
                Ok(data) => data["label"].as_str().map(str::to_owned),
                Err((0, _)) => {
                    toast::error(t.s("location-lookup-failed", "Could not look up your location."));
                    search.locating.set(false);
                    return;
                }
                Err((_, body)) => body["label"].as_str().map(str::to_owned),
            };
            if label.is_none() {
                Toast::new(Kind::Plain, t.s("using-current-location", "Using your current location.")).show();
            }
            // Still usable without a nice name.
            let label = label.unwrap_or_else(|| {
                let fixed = |n: f64| js_sys::Number::from(n).to_fixed(4).map(String::from).unwrap_or_default();
                format!("Current location ({}, {})", fixed(lat), fixed(lng))
            });
            search.value.set(Some(Place { label, lat, lng, ..Place::default() }));
            search.locating.set(false);
        });
    });
    let failed = Closure::once_into_js(move |error: JsValue| {
        search.locating.set(false);
        let denied = field(&error, "code").as_f64() == Some(1.0);
        toast::error(if denied {
            t.s("location-permission-denied", "Location permission denied. Enable it in your browser to use this.")
        } else {
            t.s("location-get-failed", "Could not get your location.")
        });
    });
    let _ = geolocation.get_current_position_with_error_callback_and_options(
        found.unchecked_ref(),
        Some(failed.unchecked_ref()),
        &options(15_000, 30_000),
    );
}
