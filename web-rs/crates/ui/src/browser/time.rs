//! What works on /calendar, /when and /office-hours: times where the reader is, the week's days as they fall there, the
//! game nights, the poll's grid and the office hours.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::{set_interval_with_handle, set_timeout, window};
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{self, all, find, set_attr};
use super::{api, document, lazy, listen};
use crate::calc::html::esc;
use crate::calc::time;
use crate::i18n::{Locale, use_t};
use crate::islands::dialog::{self, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::button::{Size, Variant};

pub fn attach() {
    let Some(page) = document().query_selector("[data-time]").ok().flatten() else { return };
    match page.get_attribute("data-time").as_deref() {
        Some("calendar") => calendar(page),
        Some("when") => when(page),
        Some("photo") => photo(page),
        Some("poll") => super::poll::attach(page),
        _ => hours(page),
    }
}

pub(super) fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

pub(super) fn pressed(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

/// The reader's own time zone.
pub(super) fn zone() -> String {
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
    super::field(&format.resolved_options(), "timeZone").as_string().unwrap_or_else(|| "UTC".to_owned())
}

/// `ms` as `Intl` writes it in the page's language with these options (name and value; `hour12` takes "false").
pub(super) fn written(ms: f64, lang: &str, options: &[(&str, &str)]) -> String {
    let object = js_sys::Object::new();
    for (name, value) in options {
        let value = if *name == "hourCycle" || *value != "false" { JsValue::from_str(value) } else { JsValue::FALSE };
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str(name), &value);
    }
    let lang = if lang.is_empty() { Locale::current().code } else { lang };
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::of1(&lang.into()), &object).format();
    format
        .call1(&JsValue::NULL, &js_sys::Date::new(&JsValue::from_f64(ms)))
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}

pub(super) fn parsed_ms(iso: &str) -> f64 {
    js_sys::Date::parse(iso)
}

pub(super) const HOUR: (&str, &str) = ("hour", "numeric");
pub(super) const MINUTE: (&str, &str) = ("minute", "2-digit");

/// The day `ms` falls on where the reader is, as `YYYY-MM-DD`.
pub(super) fn day_key(ms: f64, zone: &str) -> String {
    written(ms, "en-CA", &[("year", "numeric"), ("month", "2-digit"), ("day", "2-digit"), ("timeZone", zone)])
}

/// Every `<time data-say>` written again in the reader's zone.
pub(super) fn localise(within: &Element) {
    for time in all::<Element>(within, "time[data-say]") {
        let ms = parsed_ms(&attr(&time, "datetime"));
        if ms.is_nan() {
            continue;
        }
        let said = match attr(&time, "data-say").as_str() {
            "time" => written(ms, "", &[("hour", "2-digit"), MINUTE]),
            "week" => written(ms, "", &[("weekday", "long"), HOUR, MINUTE]),
            "when" => written(ms, "", &[("weekday", "short"), ("month", "short"), ("day", "numeric"), HOUR, MINUTE]),
            "day" => written(ms, "", &[("weekday", "long"), ("month", "long"), ("day", "numeric")]),
            "date" => written(ms, "", &[("month", "short"), ("day", "numeric")]),
            "next-day" => written(ms, "", &[("weekday", "long"), ("month", "short"), ("day", "numeric")]),
            _ => written(ms, "", &[("weekday", "long"), ("month", "long"), ("day", "numeric"), HOUR, MINUTE]),
        };
        let inner = time.query_selector("bdi").ok().flatten().unwrap_or_else(|| time.clone());
        inner.set_text_content(Some(&said));
    }
}

/// One request whose refusal is read: the server's `error`, or none when there was no answer.
pub(super) async fn ask(method: &str, path: &str, body: Option<Value>) -> Result<Value, Option<String>> {
    let body = body.map(|b| JsValue::from_str(&b.to_string()));
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    match api::raw(method, path, body, headers, Some(60_000)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => Err(answer.body.get("error").and_then(Value::as_str).map(str::to_owned)),
        Err(_) => Err(None),
    }
}

pub(super) fn refused(said: Option<String>, otherwise: &'static str) {
    toast::error(said.unwrap_or_else(|| otherwise.to_owned()));
}

/// Marks a control as at work; false when it already was.
pub(super) fn busy(control: &Element, on: bool) -> bool {
    if on && control.has_attribute("data-busy") {
        return false;
    }
    set_attr(control, "data-busy", on.then_some(""));
    set_attr(control, "aria-busy", on.then_some("true"));
    true
}

/// The value of the field `name` in `form`.
pub(super) fn value(form: &Element, name: &str) -> String {
    let Some(field) = find::<Element>(form, &["[name=", name, "]"].concat()) else { return String::new() };
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(select) = field.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        field.dyn_ref::<HtmlTextAreaElement>().map(HtmlTextAreaElement::value).unwrap_or_default()
    }
}

pub(super) fn number(form: &Element, name: &str) -> i64 {
    value(form, name).parse().unwrap_or(0)
}

/// The part at `path`, parsed.
pub(super) async fn drawn(path: &str) -> Option<Element> {
    dom::build(&["<div>", &api::part(path).await.ok()?, "</div>"].concat())
}

// ─── The week ───────────────────────────────────────────────────────────

/// Each timed entry moves to the day it starts on where the reader is (`regroupByViewerDay`).
fn regroup(page: &Element) {
    let zone = zone();
    let Some(week) = find::<Element>(page, ".cal-week:not([aria-hidden])") else { return };
    let days = all::<Element>(&week, ".cal-day");
    for item in all::<Element>(&week, "li[data-at]") {
        if item.has_attribute("data-key") {
            continue;
        }
        let key = day_key(parsed_ms(&attr(&item, "data-at")), &zone);
        let now = item.closest(".cal-day").ok().flatten().map(|d| attr(&d, "data-day"));
        if now.as_deref() == Some(key.as_str()) {
            continue;
        }
        let Some(to) = days.iter().find(|d| attr(d, "data-day") == key) else { continue };
        set_attr(to, "hidden", None);
        let list = find::<Element>(to, "ul").or_else(|| {
            let list = document().create_element("ul").ok()?;
            if let Some(quiet) = find::<Element>(to, ".cal-quiet") {
                quiet.remove();
            }
            to.append_child(&list).ok()?;
            Some(list)
        });
        let Some(list) = list else { continue };
        let after =
            all::<Element>(&list, "li").into_iter().find(|other| attr(other, "data-at") > attr(&item, "data-at"));
        let _ = list.insert_before(&item, after.as_ref().map(|e| e.unchecked_ref()));
    }
    let today = day_key(js_sys::Date::now(), &zone);
    if let Some(mine) = days.iter().find(|d| attr(d, "data-day") == today) {
        for day in &days {
            set_attr(day, "data-today", None);
        }
        set_attr(mine, "data-today", Some(""));
        set_attr(mine, "hidden", None);
    }
    for day in days {
        if let Some(list) = find::<Element>(&day, "ul").filter(|l| l.child_element_count() == 0) {
            list.set_inner_html("");
            let p = ["<p class=\"cal-quiet\">", &esc(use_t("site").s("schedule-quiet", "Nothing scheduled.")), "</p>"]
                .concat();
            list.remove();
            let _ = day.insert_adjacent_html("beforeend", &p);
        }
    }
}

async fn nights(holder: Element, keep_focus: bool) {
    let Some(next) = drawn("/api/rs/calendar-nights").await else { return };
    // A half-typed form is not pulled from under the writer.
    let writing = document().active_element().is_some_and(|at| holder.contains(Some(&at)));
    if keep_focus && writing {
        return;
    }
    // Nor one that has been ticked or filled and left for a moment.
    let touched = all::<HtmlInputElement>(&holder, "input")
        .iter()
        .any(|i| i.checked() != i.default_checked() || i.value() != i.default_value());
    if keep_focus && touched {
        return;
    }
    localise(&next);
    if holder.inner_html() != next.inner_html() {
        holder.set_inner_html(&next.inner_html());
    }
}

fn calendar(page: Element) {
    localise(&page);
    regroup(&page);
    let Some(holder) = find::<Element>(&page, "[data-nights]") else { return };
    let kept = holder.clone();
    let minute = Rc::new(RefCell::new(None));
    let stop = minute.clone();
    let every = set_interval_with_handle(
        move || {
            if !kept.is_connected() {
                if let Some(every) = stop.borrow_mut().take() {
                    let every: leptos::prelude::IntervalHandle = every;
                    every.clear();
                }
            } else if !document().hidden() {
                spawn_local(nights(kept.clone(), true));
            }
        },
        Duration::from_secs(60),
    );
    *minute.borrow_mut() = every.ok();
    let failed = || use_t("f-competitive").s("gn-failed", "Could not save");
    // The games of a new night are played in the order they were ticked.
    let ticked: Rc<RefCell<Vec<String>>> = Rc::default();
    let order = ticked.clone();
    listen(&holder, "change", false, move |event| {
        let Some(game) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        if game.name() == "game" {
            let mut order = order.borrow_mut();
            order.retain(|id| *id != game.value());
            if game.checked() {
                order.push(game.value());
            }
        }
    });
    let at = holder.clone();
    listen(&holder, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = pressed(&event, "form") else { return };
        let Some(button) = find::<Element>(&form, "button[type=submit]") else { return };
        let (method, body) = if form.has_attribute("data-code") {
            let code = value(&form, "code").trim().to_owned();
            let code = if code.is_empty() { Value::Null } else { Value::from(code) };
            let lobby = json!({ "gameId": attr(&form, "data-game"), "code": code });
            ("PATCH", json!({ "id": attr(&form, "data-night"), "lobby": lobby }))
        } else {
            let start = time::minutes_of(&value(&form, "time")).unwrap_or(0);
            let mut games: Vec<String> = all::<HtmlInputElement>(&form, "input[name=game]:checked")
                .iter()
                .map(HtmlInputElement::value)
                .collect();
            let order = ticked.borrow();
            games.sort_by_key(|id| order.iter().position(|ticked| ticked == id).unwrap_or(usize::MAX));
            let body = json!({
                "title": value(&form, "title"),
                "weekday": number(&form, "weekday"),
                "startMinute": start,
                "durationMinutes": number(&form, "duration"),
                "minutesPerGame": number(&form, "per"),
                "games": games,
            });
            ("POST", body)
        };
        if !busy(&button, true) {
            return;
        }
        let holder = at.clone();
        spawn_local(async move {
            match ask(method, "/api/game-night", Some(body)).await {
                Ok(_) => nights(holder, false).await,
                Err(said) => refused(said, failed()),
            }
            busy(&button, false);
        });
    });
    // The new night wants at least one game.
    listen(&holder, "change", false, |event| {
        let Some(form) = pressed(&event, "[data-add]") else { return };
        let none = form.query_selector("input[name=game]:checked").ok().flatten().is_none();
        if let Some(button) = find::<Element>(&form, "button[type=submit]") {
            set_attr(&button, "disabled", none.then_some(""));
        }
    });
}

// ─── Find a time ────────────────────────────────────────────────────────

/// The new poll's grid, drawn again as its days and hours are chosen.
fn sketch(form: &Element) {
    let Some(old) = find::<Element>(form, "[data-sketch]") else { return };
    let (days, from, to) = (number(form, "days"), number(form, "from"), number(form, "to"));
    let drawn = time::sketch(days, from, to.max(from), number(form, "slot"));
    if let Some(new) = dom::build(&drawn) {
        let _ = old.replace_with_with_node_1(&new);
    }
}

#[derive(serde::Deserialize)]
struct Users {
    users: Vec<crate::calc::poll::Person>,
}

fn chosen_ids(form: &Element) -> Vec<String> {
    all::<Element>(form, "[data-chosen] [data-id]").iter().map(|e| attr(e, "data-id")).collect()
}

/// Members found as they are typed, and the ones picked.
fn picker(form: &Element) {
    let (Some(input), Some(list), Some(chips)) = (
        find::<HtmlInputElement>(form, "[data-find]"),
        find::<Element>(form, "[data-found]"),
        find::<Element>(form, "[data-chosen]"),
    ) else {
        return;
    };
    let typed = Rc::new(RefCell::new(0u32));
    let picked = typed.clone();
    let found = Rc::new(RefCell::new(Vec::new()));
    let (kept, form_at, out, box_) = (found.clone(), form.clone(), list.clone(), input.clone());
    listen(&input, "input", false, move |_| {
        let mine = {
            let mut at = typed.borrow_mut();
            *at += 1;
            *at
        };
        let words = box_.value().trim().to_owned();
        if words.chars().count() < 2 || chosen_ids(&form_at).len() >= 20 {
            set_attr(&out, "hidden", Some(""));
            return;
        }
        let (typed, kept, form, out) = (typed.clone(), kept.clone(), form_at.clone(), out.clone());
        set_timeout(
            move || {
                if *typed.borrow() != mine {
                    return;
                }
                spawn_local(async move {
                    let path = ["/api/users/search?q=", &String::from(js_sys::encode_uri_component(&words))].concat();
                    let Ok(said) = ask("GET", &path, None).await else { return };
                    let Ok(Users { users }) = serde_json::from_value(said) else { return };
                    if *typed.borrow() != mine {
                        return;
                    }
                    let taken = chosen_ids(&form);
                    let users: Vec<_> = users.into_iter().filter(|u| !taken.contains(&u.id)).collect();
                    let rows: String = users
                        .iter()
                        .enumerate()
                        .map(|(at, u)| {
                            let handle = u.handle.as_deref().map(|h| ["<small>@", &esc(h), "</small>"].concat());
                            [
                                "<li><button type=\"button\" data-pick=\"",
                                &at.to_string(),
                                "\">",
                                &crate::avatar::html(u.image.as_deref(), "", 28, "h-7 w-7"),
                                "<bdi>",
                                &esc(u.called()),
                                "</bdi>",
                                &handle.unwrap_or_default(),
                                "</button></li>",
                            ]
                            .concat()
                        })
                        .collect();
                    set_attr(&out, "hidden", rows.is_empty().then_some(""));
                    out.set_inner_html(&rows);
                    *kept.borrow_mut() = users;
                });
            },
            Duration::from_millis(250),
        );
    });
    let (into, box_, shown, form_at) = (chips.clone(), input, list.clone(), form.clone());
    listen(&list, "click", false, move |event| {
        let Some(button) = pressed(&event, "[data-pick]") else { return };
        let users = found.borrow();
        let Some(user) = attr(&button, "data-pick").parse::<usize>().ok().and_then(|at| users.get(at)) else { return };
        let remove = attr(&form_at, "data-remove").replace("{{name}}", user.called());
        let _ = into.insert_adjacent_html(
            "beforeend",
            &[
                "<li data-id=\"",
                &esc(&user.id),
                "\"><bdi>",
                &esc(user.called()),
                "</bdi><button type=\"button\" data-drop aria-label=\"",
                &esc(&remove),
                "\">×</button></li>",
            ]
            .concat(),
        );
        box_.set_value("");
        // A search still on its way for the old words is not to open the list again.
        *picked.borrow_mut() += 1;
        set_attr(&shown, "hidden", Some(""));
        dom::focus(&box_);
    });
    listen(&chips, "click", false, |event| {
        if let Some(chip) = pressed(&event, "[data-drop]").and_then(|b| b.parent_element()) {
            chip.remove();
        }
    });
}

fn when(page: Element) {
    localise(&page);
    let Some(form) = find::<Element>(&page, "[data-new]") else { return };
    let zone = zone();
    if let Some(name) = find::<Element>(&form, "[data-zone]") {
        name.set_text_content(Some(&zone));
    }
    // The first day is today where the reader is.
    if let Some(first) = find::<HtmlInputElement>(&form, "[name=first]") {
        let today = day_key(js_sys::Date::now(), &zone);
        first.set_min(&today);
        first.set_value(&today);
    }
    picker(&form);
    let at = form.clone();
    listen(&form, "change", false, move |_| sketch(&at));
    let at = form.clone();
    listen(&page, "click", false, move |event| {
        let Some(control) = pressed(&event, "[data-act]") else { return };
        let open = attr(&control, "data-act") == "new";
        set_attr(&at, "hidden", (!open).then_some(""));
        let Some(new) = document().query_selector("[data-act=new]").ok().flatten() else { return };
        set_attr(&new, "hidden", open.then_some(""));
        let next = if open { find::<Element>(&at, "[name=title]") } else { Some(new) };
        if let Some(next) = next {
            dom::focus(&next);
        }
    });
    let at = form.clone();
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let form = at.clone();
        let Some(button) = find::<Element>(&form, "button[type=submit]") else { return };
        let (from, to) = (number(&form, "from"), number(&form, "to"));
        if to <= from {
            toast::error(attr(&form, "data-hours"));
            return;
        }
        let some = |name: &str| Some(attr(&form, name)).filter(|v| !v.is_empty());
        let mut body = json!({
            "title": value(&form, "title"),
            "description": value(&form, "description"),
            "tz": zone,
            "firstDay": value(&form, "first"),
            "days": number(&form, "days"),
            "dayStartHour": from,
            "dayEndHour": to,
            "slotMin": number(&form, "slot"),
            "requiredUserIds": chosen_ids(&form),
        });
        // Left out rather than null: the schema refuses a null.
        for (key, name) in [("communityId", "data-community"), ("groupChatId", "data-group")] {
            if let Some(id) = some(name) {
                body[key] = id.into();
            }
        }
        if !busy(&button, true) {
            return;
        }
        spawn_local(async move {
            let made = ask("POST", "/api/when", Some(body)).await;
            match made.as_ref().ok().and_then(|v| v["id"].as_str().or_else(|| v["poll"]["id"].as_str())) {
                Some(id) => {
                    // Back gives the form as new, not as it was sent.
                    super::leave_behind();
                    super::go(&["/when/", &String::from(js_sys::encode_uri_component(id))].concat());
                }
                None => {
                    toast::error(made.err().flatten().unwrap_or_else(|| attr(&form, "data-failed")));
                    busy(&button, false);
                }
            }
        });
    });
}

// ─── Office hours ───────────────────────────────────────────────────────

fn window_rows(form: &Element) -> Vec<(i64, i64, i64)> {
    all::<Element>(form, "[data-windows] [data-window]")
        .iter()
        .map(|row| {
            let at = |name: &str| time::minutes_of(&value(row, name)).unwrap_or(0);
            // An end of midnight is the day's end.
            let end = Some(at("end")).filter(|m| *m > 0).unwrap_or(1440);
            (number(row, "weekday"), at("start"), end)
        })
        .collect()
}

/// The week's pillars, lit again as the windows are changed.
fn preview(form: &Element) {
    let Some(week) = find::<Element>(form, "[data-week]") else { return };
    let names: Vec<String> = attr(form, "data-names").split('|').map(str::to_owned).collect();
    week.set_inner_html(&time::week(&window_rows(form), &names));
    if let Some(add) = find::<Element>(form, "[data-act=add-window]") {
        set_attr(&add, "hidden", (window_rows(form).len() >= 14).then_some(""));
    }
}

fn settings(form: Element) {
    let zone = Some(attr(&form, "data-tz")).filter(|z| !z.is_empty()).unwrap_or_else(zone);
    if let Some(name) = find::<Element>(&form, "[data-zone]") {
        name.set_text_content(Some(&zone));
    }
    let at = form.clone();
    listen(&form, "input", false, move |_| preview(&at));
    let at = form.clone();
    listen(&form, "click", false, move |event| {
        let Some(control) = pressed(&event, "[data-act]") else { return };
        match attr(&control, "data-act").as_str() {
            "enabled" => {
                let on = attr(&control, "aria-checked") != "true";
                super::settings::turn_switch(&control, on);
            }
            "copy" => super::post::copy(&attr(&control, "data-url")),
            "add-window" => {
                let (Some(blank), Some(list)) =
                    (find::<Element>(&at, "template"), find::<Element>(&at, "[data-windows]"))
                else {
                    return;
                };
                let _ = list.insert_adjacent_html("beforeend", &blank.inner_html());
                preview(&at);
                if let Some(select) = list.last_element_child().and_then(|row| find::<Element>(&row, "select")) {
                    dom::focus(&select);
                }
            }
            "remove-window" => {
                if let Some(row) = control.closest("[data-window]").ok().flatten() {
                    row.remove();
                    preview(&at);
                    if let Some(add) = find::<Element>(&at, "[data-act=add-window]") {
                        dom::focus(&add);
                    }
                }
            }
            _ => {}
        }
    });
    let at = form.clone();
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let Some(button) = find::<Element>(&at, "button[type=submit]") else { return };
        let enabled = find::<Element>(&at, "[data-act=enabled]").is_some_and(|s| attr(&s, "aria-checked") == "true");
        let windows: Vec<Value> = window_rows(&at)
            .into_iter()
            .map(|(weekday, from, to)| json!({ "weekday": weekday, "startMinute": from, "endMinute": to }))
            .collect();
        let max = value(&at, "max").parse::<i64>().ok();
        let body = json!({
            "title": value(&at, "title"),
            "blurb": value(&at, "blurb"),
            "tz": zone,
            "slotMin": number(&at, "slot"),
            "maxPerWeek": max,
            "enabled": enabled,
            "windows": windows,
        });
        if !busy(&button, true) {
            return;
        }
        let (saved, failed) = (attr(&at, "data-saved"), attr(&at, "data-failed"));
        spawn_local(async move {
            match ask("PUT", "/api/office-hours", Some(body)).await {
                Ok(_) => {
                    toast::success(saved);
                }
                Err(said) => {
                    toast::error(said.unwrap_or(failed));
                }
            }
            busy(&button, false);
        });
    });
}

/// The open times and the bookings read again, in place: the page stays where it was.
fn again() {
    spawn_local(async move {
        let location = window().location();
        let at = location.pathname().unwrap_or_default() + &location.search().unwrap_or_default();
        let Some(fresh) = dom::served(&at).await else { return super::replaced() };
        for held in ["[data-book]", "[data-bookings]"] {
            let Ok(old) = document().query_selector_all(held) else { continue };
            let Ok(new) = fresh.query_selector_all(held) else { continue };
            for i in 0..old.length() {
                let pair = (old.item(i), new.item(i));
                if let (Some(old), Some(new)) = pair
                    && let (Ok(old), Ok(new)) = (old.dyn_into::<Element>(), new.dyn_into::<Element>())
                {
                    old.set_inner_html(&new.inner_html());
                    localise(&old);
                    if let Some(list) = find::<Element>(&old, "[data-slots]") {
                        open_days(&list);
                        name_slots(&list);
                    }
                }
            }
        }
    });
}

/// Each time said with its day: a reader moving by button hears which it is.
fn name_slots(list: &Element) {
    let zone = zone();
    for slot in all::<Element>(list, "li[data-at]") {
        let Some(button) = find::<Element>(&slot, "button, a") else { continue };
        let said = written(
            parsed_ms(&attr(&slot, "data-at")),
            "",
            &[("weekday", "long"), ("month", "long"), ("day", "numeric"), HOUR, MINUTE, ("timeZone", &zone)],
        );
        set_attr(&button, "aria-label", Some(&said));
    }
}

fn cancelling(holder: Element) {
    let at = holder.clone();
    listen(&holder, "click", false, move |event| {
        let Some(control) = pressed(&event, "[data-act=cancel-booking]") else { return };
        let question = Confirm {
            title: attr(&at, "data-cancel-title"),
            description: Some(attr(&at, "data-cancel-body")),
            confirm_label: Some(attr(&at, "data-cancel-yes")),
            danger: true,
            ..Confirm::default()
        };
        let failed = attr(&at, "data-cancel-failed");
        spawn_local(async move {
            let Ok(answer) = lazy::confirm(question).await else { return };
            if !answer.await {
                return;
            }
            let id = String::from(js_sys::encode_uri_component(&attr(&control, "data-id")));
            match ask("DELETE", &["/api/office-hours/bookings/", &id].concat(), None).await {
                Ok(_) => again(),
                Err(said) => {
                    toast::error(said.unwrap_or(failed));
                }
            }
        });
    });
}

/// The open times set out by the days they fall on where the reader is.
fn open_days(list: &Element) {
    let zone = zone();
    let slots = all::<Element>(list, "li[data-at]");
    let moved = slots.iter().any(|slot| {
        let day = slot.closest("li[data-day]").ok().flatten().map(|d| attr(&d, "data-day"));
        day.as_deref() != Some(day_key(parsed_ms(&attr(slot, "data-at")), &zone).as_str())
    });
    if !moved {
        return;
    }
    list.set_inner_html("");
    let mut last = String::new();
    let mut into: Option<Element> = None;
    for slot in slots {
        let ms = parsed_ms(&attr(&slot, "data-at"));
        let key = day_key(ms, &zone);
        if key != last {
            let name = written(ms, "", &[("weekday", "long"), ("month", "long"), ("day", "numeric")]);
            let html = ["<li data-day=\"", &key, "\"><h3><bdi>", &esc(&name), "</bdi></h3><ul></ul></li>"].concat();
            let _ = list.insert_adjacent_html("beforeend", &html);
            into = list.last_element_child().and_then(|day| find::<Element>(&day, "ul"));
            last = key;
        }
        if let Some(into) = &into {
            let _ = into.append_child(&slot);
        }
    }
}

fn booking(section: Element) {
    let zone = zone();
    if let Some(list) = find::<Element>(&section, "[data-slots]") {
        open_days(&list);
        name_slots(&list);
    }
    let at = section.clone();
    listen(&section, "click", false, move |event| {
        let Some(control) = pressed(&event, "[data-act=pick]") else { return };
        let Some(starts) = control.closest("li[data-at]").ok().flatten().map(|li| attr(&li, "data-at")) else { return };
        let when = written(
            parsed_ms(&starts),
            "",
            &[("weekday", "long"), ("month", "long"), ("day", "numeric"), HOUR, MINUTE, ("timeZone", &zone)],
        );
        let word = |name: &str| esc(&attr(&at, name));
        let html = [
            "<h2 data-dialog-title class=\"t-heading\">",
            &word("data-title"),
            "</h2><p data-dialog-description class=\"text-sm text-site-text-muted\"><bdi>",
            &esc(&when),
            "</bdi></p><label class=\"grid gap-1 text-sm\">",
            &word("data-note"),
            "<textarea class=\"mt-field\" data-said maxlength=\"300\" rows=\"3\"></textarea></label><div class=\"",
            dialog::FOOTER,
            "\"><button type=\"button\" data-slot=\"button\" class=\"",
            Variant::Default.class(Size::Default),
            "\" data-act=\"cancel\">",
            &word("data-cancel"),
            "</button><button type=\"button\" data-slot=\"button\" class=\"",
            crate::ui::button::PRIMARY,
            "\" data-act=\"confirm\">",
            &word("data-confirm"),
            "</button></div>",
        ]
        .concat();
        let path =
            ["/api/office-hours/host/", &String::from(js_sys::encode_uri_component(&attr(&at, "data-host")))].concat();
        let (booked, failed) = (attr(&at, "data-booked"), attr(&at, "data-failed"));
        spawn_local(async move {
            let Ok(Some(open)) = lazy::dialog(Look::new(dialog::SM), html, Box::new(|| {})).await else { return };
            let close = open.clone();
            let _ = lazy::dialog_on(
                open,
                "click",
                Box::new(move |within, event| {
                    let Some(button) = pressed(&event, "[data-act]") else { return };
                    let shut = |open: crate::islands::dialog::Dialog| {
                        spawn_local(async move {
                            let _ = lazy::dialog_close(open).await;
                        });
                    };
                    if attr(&button, "data-act") == "cancel" {
                        shut(close.clone());
                        return;
                    }
                    if !busy(&button, true) {
                        return;
                    }
                    let note =
                        find::<HtmlTextAreaElement>(within, "[data-said]").map(|t| t.value()).unwrap_or_default();
                    let body = json!({ "startsAt": starts, "note": note });
                    let (path, booked, failed, close) = (path.clone(), booked.clone(), failed.clone(), close.clone());
                    let button = button.clone();
                    spawn_local(async move {
                        match ask("POST", &path, Some(body)).await {
                            Ok(_) => {
                                toast::success(booked);
                                shut(close);
                                again();
                            }
                            // The dialog and the note stay. Somebody else may have taken the time: the times behind
                            // are read again.
                            Err(said) => {
                                toast::error(said.unwrap_or(failed));
                                busy(&button, false);
                                again();
                            }
                        }
                    });
                }),
            )
            .await;
        });
    });
}

fn hours(page: Element) {
    localise(&page);
    if let Some(form) = find::<Element>(&page, "[data-office]") {
        settings(form);
    }
    for holder in all::<Element>(&page, "[data-bookings]") {
        cancelling(holder);
    }
    if let Some(section) = find::<Element>(&page, "[data-book]") {
        if let Some(name) = document().query_selector(".mt-host [data-zone]").ok().flatten() {
            name.set_text_content(Some(&zone()));
        }
        booking(section);
    }
}

// ─── Photo of the day ───────────────────────────────────────────────────

fn photo(page: Element) {
    let Some(holder) = find::<Element>(&page, "[data-photo]") else { return };
    let failed = attr(&page, "data-failed");
    let again = {
        let holder = holder.clone();
        move |keep_form: bool| {
            let holder = holder.clone();
            async move {
                if let Some(next) = drawn("/api/rs/photo").await {
                    // A half-filled nomination, its chosen file with it, is carried over a vote or a removal.
                    let written = keep_form.then(|| find::<Element>(&holder, "[data-nominate]")).flatten();
                    holder.set_inner_html(&next.inner_html());
                    if let (Some(old), Some(new)) = (written, find::<Element>(&holder, "[data-nominate]")) {
                        let _ = new.replace_with_with_node_1(&old);
                    }
                }
            }
        }
    };
    let (redraw, said) = (again.clone(), failed.clone());
    listen(&holder, "click", false, move |event| {
        let Some(button) = pressed(&event, "[data-act]") else { return };
        if !busy(&button, true) {
            return;
        }
        let id = attr(&button, "data-id");
        let (redraw, said) = (redraw.clone(), said.clone());
        let vote = attr(&button, "data-act") == "vote";
        spawn_local(async move {
            let done = if vote {
                ask("POST", "/api/photo-of-the-day/vote", Some(json!({ "nominationId": id }))).await
            } else {
                let id = String::from(js_sys::encode_uri_component(&id));
                ask("DELETE", &["/api/photo-of-the-day/", &id].concat(), None).await
            };
            match done {
                Ok(_) => redraw(true).await,
                Err(error) => {
                    toast::error(error.unwrap_or(said));
                    busy(&button, false);
                }
            }
        });
    });
    // The chosen picture shows in the viewfinder.
    listen(&holder, "change", false, |event| {
        let Some(input) = pressed(&event, "input[type=file]").and_then(|i| i.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(window) = input.parent_element() else { return };
        let (Some(preview), Some(words)) =
            (find::<Element>(&window, "[data-preview]"), find::<Element>(&window, "span"))
        else {
            return;
        };
        let url = input
            .files()
            .and_then(|files| files.get(0))
            .and_then(|file| web_sys::Url::create_object_url_with_blob(&file).ok());
        // The picture shown before is let go: the document outlives the page.
        if let Some(old) = preview.get_attribute("src").filter(|old| old.starts_with("blob:")) {
            let _ = web_sys::Url::revoke_object_url(&old);
        }
        set_attr(&preview, "src", url.as_deref());
        set_attr(&preview, "hidden", url.is_none().then_some(""));
        set_attr(&words, "hidden", url.is_some().then_some(""));
    });
    listen(&holder, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = pressed(&event, "[data-nominate]") else { return };
        let Some(button) = find::<Element>(&form, "button[type=submit]") else { return };
        let Some(body) =
            form.dyn_ref::<web_sys::HtmlFormElement>().and_then(|f| web_sys::FormData::new_with_form(f).ok())
        else {
            return;
        };
        if !busy(&button, true) {
            return;
        }
        let done = attr(&form, "data-done");
        let (redraw, failed) = (again.clone(), failed.clone());
        spawn_local(async move {
            let sent = api::raw("POST", "/api/photo-of-the-day", Some(body.into()), &[], Some(120_000)).await;
            match sent {
                Ok(answer) if answer.ok() => {
                    toast::success(done);
                    redraw(false).await;
                }
                Ok(answer) => {
                    let error = answer.body.get("error").and_then(Value::as_str).map(str::to_owned);
                    toast::error(error.unwrap_or(failed));
                    busy(&button, false);
                }
                Err(_) => {
                    toast::error(failed);
                    busy(&button, false);
                }
            }
        });
    });
}
