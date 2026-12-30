//! The salon clocks and the fitting book (`AppointmentsPage.tsx`). The book checks what is entered and confirms in the
//! page; nothing is sent anywhere.

use std::rc::Rc;

use brand::{all, document, every, on, one, set_attr, within};
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlFormElement, HtmlInputElement, HtmlSelectElement};

use super::{attr, child, create, focus, set_style};
use crate::salons::{Status, opens_on_date, status};

/// `{{name}}` filled in one pass, so that what was typed is never filled itself.
fn fill(text: &str, vars: &[(&str, &str)]) -> String {
    let mut parts = text.split("{{");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let known = part
            .split_once("}}")
            .and_then(|(name, rest)| vars.iter().find(|v| v.0 == name.trim()).map(|v| (v.1, rest)));
        match known {
            Some((value, rest)) => {
                out.push_str(value);
                out.push_str(rest);
            }
            None => {
                out.push_str("{{");
                out.push_str(part);
            }
        }
    }
    out
}

fn hhmm(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The weekday (0 = Sunday) and minutes since midnight on a zone's wall clock now. None without `Intl`.
fn clock(zone: &str) -> Option<(u32, u32)> {
    let options = js_sys::Object::new();
    for (name, value) in
        [("timeZone", zone), ("weekday", "short"), ("hour", "numeric"), ("minute", "numeric"), ("hourCycle", "h23")]
    {
        js_sys::Reflect::set(&options, &name.into(), &value.into()).ok()?;
    }
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::of1(&"en-US".into()), &options);
    let parts = format.format_to_parts(&js_sys::Date::new_0());
    let get = |kind: &str| {
        parts.iter().find_map(|part| {
            let field = |name: &str| js_sys::Reflect::get(&part, &name.into()).ok()?.as_string();
            (field("type")? == kind).then(|| field("value"))?
        })
    };
    let weekday = get("weekday")?;
    let day = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].iter().position(|d| *d == weekday).unwrap_or(0);
    let hour: u32 = get("hour")?.parse().ok()?;
    let minute: u32 = get("minute")?.parse().ok()?;
    Some((day as u32, (hour % 24) * 60 + minute))
}

fn days(li: &Element) -> Vec<u32> {
    attr(li, "data-days").split(',').filter_map(|d| d.parse().ok()).collect()
}

fn read(root: &Element) {
    let weekdays = attr(root, "data-say-weekdays");
    let weekdays: Vec<&str> = weekdays.split('|').collect();
    for li in within(root, ".ap-clock") {
        let Some((day, minutes)) = clock(&attr(&li, "data-zone")) else { continue };
        let hours = attr(&li, "data-hours");
        let Some((open, close)) = hours.split_once(',') else { continue };
        let (Ok(open), Ok(close)) = (open.parse(), close.parse()) else { continue };
        let state = status(&days(&li), open, close, day, minutes);
        let said = match state {
            Status::Open { closes_at } => fill(&attr(root, "data-say-open"), &[("time", &hhmm(closes_at * 60))]),
            Status::Closed { opens_at, days_ahead: 0, .. } => {
                fill(&attr(root, "data-say-today"), &[("time", &hhmm(opens_at * 60))])
            }
            Status::Closed { opens_day, opens_at, .. } => {
                let day = weekdays.get(opens_day as usize).copied().unwrap_or_default();
                fill(&attr(root, "data-say-closed"), &[("day", day), ("time", &hhmm(opens_at * 60))])
            }
        };
        set_attr(&li, "data-open", Some(if matches!(state, Status::Open { .. }) { "true" } else { "false" }));
        if let Some(hand) = child(&li, ".ap-hand-h") {
            let turn = ((f64::from(minutes) / 60.0) % 12.0) * 30.0;
            set_style(&hand, "transform", &format!("rotate({turn}deg)"));
        }
        if let Some(hand) = child(&li, ".ap-hand-m") {
            set_style(&hand, "transform", &format!("rotate({}deg)", (minutes % 60) * 6));
        }
        if let Some(city) = child(&li, ".ap-city") {
            let time = child(&city, ".ap-local").or_else(|| {
                let time = create("time", "ap-local")?;
                city.append_child(&time).ok()?;
                Some(time)
            });
            if let Some(time) = time {
                set_attr(&time, "datetime", Some(&hhmm(minutes)));
                time.set_text_content(Some(&hhmm(minutes)));
            }
        }
        let Some(line) = child(&li, ".ap-state") else { continue };
        // The hours in words move under the state.
        if child(&li, ".ap-hours").is_none()
            && let Some(p) = create("p", "ap-hours")
        {
            p.set_text_content(line.text_content().as_deref());
            let _ = line.after_with_node_1(&p);
        }
        if line.text_content().as_deref() != Some(&said) {
            line.set_text_content(Some(&said));
        }
        if attr(&li, "data-salon") == "orangerie" {
            for row in within(root, ".ap-table tbody tr") {
                set_attr(&row, "data-today", (attr(&row, "data-day") == day.to_string()).then_some("true"));
            }
        }
    }
}

fn choose(root: &Element, salon: &str) {
    for li in within(root, ".ap-clock") {
        let on = attr(&li, "data-salon") == salon;
        set_attr(&li, "data-on", on.then_some("true"));
        if let Some(button) = child(&li, ".ap-choose") {
            set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
            button.set_text_content(Some(&attr(root, if on { "data-say-chosen" } else { "data-say-choose" })));
        }
    }
    for cell in within(root, ".ap-table [data-salon]") {
        let on = attr(&cell, "data-salon") == salon;
        set_attr(&cell, "data-on", on.then_some("true"));
        if cell.tag_name() != "TH" {
            continue;
        }
        let mark = child(&cell, "span");
        match (on, mark) {
            (false, Some(mark)) => mark.remove(),
            (true, None) => {
                if let Some(mark) = create("span", "") {
                    set_attr(&mark, "aria-hidden", Some("true"));
                    mark.set_text_content(Some("✓ "));
                    let _ = cell.prepend_with_node_1(&mark);
                }
            }
            _ => {}
        }
    }
    if let Some(select) = one(".ap-form select").and_then(|s| s.dyn_into::<HtmlSelectElement>().ok()) {
        select.set_value(salon);
    }
}

fn date_error(root: &Element, shown: bool) {
    let Some(date) = one(".ap-form input[name=\"date\"]") else { return };
    set_attr(&date, "aria-invalid", shown.then_some("true"));
    set_attr(&date, "aria-describedby", shown.then_some("rmhf-date-err"));
    let old = one("#rmhf-date-err");
    match (shown, old) {
        (false, Some(old)) => old.remove(),
        (true, None) => {
            let (Some(p), Some(label)) = (create("p", "ap-err"), date.closest("label").ok().flatten()) else { return };
            p.set_id("rmhf-date-err");
            set_attr(&p, "role", Some("alert"));
            p.set_text_content(Some(&attr(root, "data-say-date-closed")));
            let _ = label.after_with_node_1(&p);
        }
        _ => {}
    }
}

/// What the form holds under `name`, as `FormData` reads it.
fn field(form: &HtmlFormElement, name: &str) -> String {
    let data = web_sys::FormData::new_with_form(form);
    data.ok().and_then(|d| d.get(name).as_string()).unwrap_or_default()
}

fn submit(root: &Element, form: &HtmlFormElement) {
    if !form.report_validity() {
        return;
    }
    let salon = field(form, "salon");
    let date = field(form, "date");
    let salon_li = within(root, ".ap-clock").into_iter().find(|li| attr(li, "data-salon") == salon);
    if let Some(li) = &salon_li
        && !opens_on_date(&days(li), &date)
    {
        date_error(root, true);
        if let Some(input) = one(".ap-form input[name=\"date\"]") {
            focus(&input);
        }
        return;
    }
    date_error(root, false);
    let option = within(form, "option").into_iter().find(|o| attr(o, "value") == salon);
    let salon = option.map_or(salon, |o| attr(&o, "data-name"));
    let kind = field(form, "kind");
    let choice = within(form, "input[name=\"kind\"]");
    let choice = choice.iter().find(|i| attr(i, "value") == kind).or(choice.first());
    let kind = choice.and_then(|i| i.next_element_sibling()).and_then(|s| s.text_content()).unwrap_or_default();
    let name = field(form, "name");

    let (Some(done), Some(title), Some(body), Some(again)) = (
        create("div", "ap-done"),
        create("h3", "ap-name"),
        create("p", "ap-body"),
        create("button", "ap-btn ap-btn-line"),
    ) else {
        return;
    };
    set_attr(&done, "role", Some("status"));
    title.set_text_content(Some(&fill(&attr(root, "data-say-done-title"), &[("name", &name)])));
    body.set_text_content(Some(&fill(
        &attr(root, "data-say-done-body"),
        &[("kind", &kind), ("salon", &salon), ("date", &date)],
    )));
    set_attr(&again, "type", Some("button"));
    again.set_text_content(Some(&attr(root, "data-say-again")));
    for el in [&title, &body, &again] {
        let _ = done.append_child(el);
    }
    let Some(paper) = form.parent_element() else { return };
    form.remove();
    let _ = paper.append_child(&done);
    let (root, form) = (root.clone(), form.clone());
    on(&again, "click", move |_| {
        // A fresh form, with the salon that is chosen.
        form.reset();
        done.remove();
        let _ = paper.append_child(&form);
        let chosen = within(&root, ".ap-clock[data-on]").first().map(|li| attr(li, "data-salon"));
        if let Some(chosen) = chosen {
            choose(&root, &chosen);
        }
    });
}

pub fn start() {
    let Some(root) = one(".ap") else { return };
    let root = Rc::new(root);
    read(&root);
    // Twice a minute, but not while the tab is hidden.
    every(30_000, {
        let root = root.clone();
        move || {
            if !document().hidden() {
                read(&root);
            }
        }
    });
    on(&document(), "visibilitychange", {
        let root = root.clone();
        move |_| {
            if !document().hidden() {
                read(&root);
            }
        }
    });
    for button in all(".ap-choose") {
        let root = root.clone();
        let salon = button.closest(".ap-clock").ok().flatten().map(|li| attr(&li, "data-salon")).unwrap_or_default();
        on(&button, "click", move |_| choose(&root, &salon));
    }
    let Some(form) = one(".ap-form").and_then(|f| f.dyn_into::<HtmlFormElement>().ok()) else { return };
    // The first day that can be asked for is today, on the reader's own calendar.
    let today = js_sys::Date::new_0();
    let today = format!("{}-{:02}-{:02}", today.get_full_year(), today.get_month() + 1, today.get_date());
    if let Some(date) = child(&form, "input[name=\"date\"]") {
        set_attr(&date, "min", Some(&today));
        if date.dyn_ref::<HtmlInputElement>().is_some() {
            for event in ["input", "change"] {
                let root = root.clone();
                on(&date, event, move |_| date_error(&root, false));
            }
        }
    }
    if let Some(select) = child(&form, "select").and_then(|s| s.dyn_into::<HtmlSelectElement>().ok()) {
        // A browser may keep a choice over Back.
        choose(&root, &select.value());
        let root = root.clone();
        on(&select.clone(), "change", move |_| {
            choose(&root, &select.value());
            date_error(&root, false);
        });
    }
    on(&form.clone(), "submit", move |e| {
        e.prevent_default();
        submit(&root, &form);
    });
}
