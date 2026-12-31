use std::cell::{Cell, RefCell};
use std::time::Duration;

use js_sys::{Array, Function, Object, Reflect};
use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::api;
use site_ui::browser::dom::{self, on};
use site_ui::i18n::{URL_LOCALES, is_localized, with_locale};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, Event, HtmlButtonElement, HtmlDocument, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement,
};

use super::play;

thread_local! {
    /// The row being dragged.
    static DRAGGED: RefCell<Option<Element>> = const { RefCell::new(None) };
    /// Which drawing of the leaderboard was asked for last.
    static ASKED: Cell<u32> = const { Cell::new(0) };
}

pub(super) fn start() {
    let page = document();
    std::mem::forget(on(&page, "click", clicked));
    std::mem::forget(on(&page, "input", typed));
    std::mem::forget(on(&page, "change", changed));
    std::mem::forget(on(&page, "dragstart", drag_start));
    std::mem::forget(on(&page, "dragover", |event: Event| {
        if target(&event).and_then(|t| closest(&t, "[data-order] > [data-row]")).is_some() {
            event.prevent_default();
        }
    }));
    std::mem::forget(on(&page, "drop", dropped));
    std::mem::forget(on(&page, "dragend", |_| drag_end()));
    ready();
    set_interval(tick, Duration::from_secs(1));
    set_interval(poll, Duration::from_secs(30));
}

/// What a newly drawn page needs before anyone presses anything.
fn ready() {
    let Some(root) = one(".doctrine-layout") else { return };
    write_locally(&root);
    greet();
    play::begin();
    heatmap();
    zones();
}

pub(super) fn one(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

fn every(selector: &str) -> Vec<Element> {
    document().document_element().map(|root| dom::all(&root, selector)).unwrap_or_default()
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

pub(super) fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}

pub(super) fn set_hidden(element: &Element, hidden: bool) {
    dom::set_attr(element, "hidden", hidden.then_some(""));
}

fn path() -> String {
    window().location().pathname().unwrap_or_default()
}

pub(super) fn lang() -> String {
    document().document_element().and_then(|html| html.get_attribute("lang")).unwrap_or_else(|| "en".to_owned())
}

pub(super) fn member_of(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

/// `object.name(..args)`, for what web-sys would need a feature apiece for.
pub(super) fn call(object: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
    let method: Function = member_of(object, name).dyn_into().ok()?;
    method.apply(object, &args.iter().collect::<Array>()).ok()
}

fn intl(kind: &str, locale: &str, options: &Object) -> Option<JsValue> {
    let namespace = member_of(&js_sys::global(), "Intl");
    let make: Function = member_of(&namespace, kind).dyn_into().ok()?;
    let locales = if locale.is_empty() { JsValue::UNDEFINED } else { locale.into() };
    Reflect::construct(&make, &Array::of2(&locales, options)).ok()
}

fn number(n: f64) -> String {
    let format = intl("NumberFormat", &lang(), &Object::new());
    let text = format.and_then(|f| {
        let write: Function = member_of(&f, "format").dyn_into().ok()?;
        write.call1(&f, &n.into()).ok()?.as_string()
    });
    text.unwrap_or_else(|| dom::number(n))
}

/// The form of a phrase for `count`, from those the server wrote (`shell::forms`).
pub(super) fn plural(forms: &str, count: i64) -> String {
    let forms: Value = serde_json::from_str(forms).unwrap_or_default();
    let category = intl("PluralRules", &lang(), &Object::new())
        .and_then(|rules| call(&rules, "select", &[(count as f64).into()]))
        .and_then(|c| c.as_string())
        .unwrap_or_else(|| "other".to_owned());
    let form = forms[&category].as_str().or_else(|| forms["other"].as_str()).unwrap_or_default();
    form.replace("{{count}}", &count.to_string())
}

/// Numbers and days in the reader's language, and days where the reader is.
pub(super) fn write_locally(root: &Element) {
    for place in dom::all::<Element>(root, "[data-n]") {
        if let Some(n) = place.get_attribute("data-n").and_then(|n| n.parse::<f64>().ok()) {
            place.set_text_content(Some(&number(n)));
        }
    }
    for place in dom::all::<Element>(root, "[data-fill]") {
        let Some(mut text) = place.get_attribute("data-fill") else { continue };
        for name in ["current", "max", "xp"] {
            if let Some(n) = place.get_attribute(&["data-", name].concat()).and_then(|n| n.parse::<f64>().ok()) {
                text = text.replace(&["{{", name, "}}"].concat(), &number(n));
            }
        }
        place.set_text_content(Some(&text));
    }
    for place in dom::all::<Element>(root, "[data-date]") {
        let Some(at) = place.get_attribute("data-date") else { continue };
        let options = Object::new();
        if place.has_attribute("data-medium") {
            let _ = Reflect::set(&options, &"dateStyle".into(), &"medium".into());
        }
        let day = js_sys::Date::new(&at.into());
        if day.get_time().is_nan() {
            continue;
        }
        let text = intl("DateTimeFormat", &lang(), &options).and_then(|f| {
            let write: Function = member_of(&f, "format").dyn_into().ok()?;
            write.call1(&f, &day).ok()?.as_string()
        });
        if let Some(text) = text {
            place.set_text_content(Some(&text));
        }
    }
}

/// The Sahur greeting: once a visit, for three seconds or until pressed.
fn greet() {
    let Some(overlay) = one("[data-overlay]") else { return };
    let kept = window().session_storage().ok().flatten();
    let today: String = js_sys::Date::new_0().to_date_string().into();
    if kept.as_ref().and_then(|k| k.get_item("doctrine-sahur-greeted").ok().flatten()).as_deref() == Some(&today) {
        return;
    }
    if let Some(kept) = kept {
        let _ = kept.set_item("doctrine-sahur-greeted", &today);
    }
    set_hidden(&overlay, false);
    set_timeout(move || set_hidden(&overlay, true), Duration::from_secs(3));
}

fn tick() {
    for timer in every("[data-countdown]") {
        let Some(until) = timer.get_attribute("data-countdown").and_then(|at| at.parse::<f64>().ok()) else { continue };
        let left = ((until - js_sys::Date::now()) / 1000.0).floor().max(0.0) as u32;
        if let Some(expired) = dom::find::<Element>(&timer, "[data-expired]") {
            set_hidden(&expired, left > 0);
        }
        if let Some(running) = dom::find::<Element>(&timer, "[data-running]") {
            dom::set_style(&running, "display", (left == 0).then_some("none"));
        }
        if let Some(clock) = dom::find::<Element>(&timer, "[data-clock]") {
            let two = |n: u32| if n < 10 { format!("0{n}") } else { n.to_string() };
            let mut text = [two(left / 60 % 60), two(left % 60)].join(":");
            if left >= 3600 {
                text = [two(left / 3600), text].join(":");
            }
            clock.set_text_content(Some(&text));
        }
    }
}

/// The Sahur window, asked every half minute (`useDoctrineSahur`).
fn poll() {
    leptos::task::spawn_local(async {
        let Ok(said) = api::get::<Value>("/api/doctrine/sahur/status").await else { return };
        let (active, minutes) =
            (said["status"]["active"] == true, said["status"]["minutesRemaining"].as_i64().unwrap_or_default());
        let Some(root) = one(".doctrine-layout") else { return };
        if (root.get_attribute("data-doctrine").as_deref() == Some("1")) != active {
            turned(&root, active).await;
            return;
        }
        for place in every("[data-minutes]") {
            place.set_text_content(Some(&minutes.to_string()));
        }
        for place in every("[data-remaining]") {
            let forms = place.get_attribute("data-remaining").unwrap_or_default();
            place.set_text_content(Some(&plural(&forms, minutes)));
        }
        for place in every("[data-until]") {
            let text = if minutes > 0 { format!("{}h {}m", minutes / 60, minutes % 60) } else { "\u{2014}".to_owned() };
            place.set_text_content(Some(&text));
        }
        for place in every("[data-until-sahur]") {
            if minutes > 0 {
                let template = place.get_attribute("data-until-sahur").unwrap_or_default();
                let text = template
                    .replace("{{hours}}", &(minutes / 60).to_string())
                    .replace("{{minutes}}", &(minutes % 60).to_string());
                place.set_text_content(Some(&text));
            }
        }
    });
}

/// Sahur began or ended under the reader. A puzzle being played keeps its board.
async fn turned(root: &Element, active: bool) {
    let url = path();
    let Some(fresh) = dom::served(&url).await else { return };
    let Some(drawn) = fresh.query_selector(".doctrine-layout").ok().flatten() else { return };
    if !root.has_attribute("data-bare") {
        if root.replace_with_with_node_1(&drawn).is_ok() {
            ready();
        }
        return;
    }
    let _ = root.set_attribute("data-doctrine", if active { "1" } else { "0" });
    for bonus in every("[data-sahur-only]") {
        set_hidden(&bonus, !active);
        dom::set_style(&bonus, "display", None);
    }
    if let Some(old) = one("[data-overlay]") {
        old.remove();
    }
    if let Some(overlay) = drawn.query_selector("[data-overlay]").ok().flatten() {
        let _ = root.append_child(&overlay);
        greet();
    }
}

fn clicked(event: Event) {
    let Some(target) = target(&event) else { return };
    if let Some(overlay) = closest(&target, "[data-overlay]") {
        set_hidden(&overlay, true);
    } else if let Some(button) = closest(&target, "[data-react]") {
        react(&button);
    } else if let Some(button) = closest(&target, "button[data-mode]") {
        board(&button);
    } else if let Some(button) = closest(&target, "[data-choice]") {
        play::choose(&button);
    } else if let Some(button) = closest(&target, "[data-move]") {
        play::step(&button);
    } else if closest(&target, "[data-submit]").is_some() {
        play::submit();
    } else if closest(&target, "[data-again]").is_some() {
        play::again();
    } else if closest(&target, "[data-share]").is_some() {
        play::share();
    } else if closest(&target, "[data-generate]").is_some() {
        generate();
    } else if closest(&target, "[data-copy]").is_some() {
        copy();
    } else if closest(&target, "[data-another]").is_some() {
        another();
    } else if let Some(button) = closest(&target, "[data-more]") {
        more(button);
    } else if closest(&target, "[data-retry]").is_some() {
        let _ = window().location().reload();
    }
}

fn drag_start(event: Event) {
    let Some(row) = target(&event).and_then(|t| closest(&t, "[data-order] > [data-row]")) else { return };
    // Firefox starts no drag without something carried.
    let carried = member_of(&event, "dataTransfer");
    call(&carried, "setData", &["text/plain".into(), "".into()]);
    let _ = row.class_list().add_2("opacity-50", "scale-95");
    DRAGGED.set(Some(row));
}

fn drag_end() {
    if let Some(row) = DRAGGED.take() {
        let _ = row.class_list().remove_2("opacity-50", "scale-95");
    }
}

fn dropped(event: Event) {
    let Some(onto) = target(&event).and_then(|t| closest(&t, "[data-order] > [data-row]")) else { return };
    event.prevent_default();
    let dragged = DRAGGED.with_borrow(Clone::clone);
    drag_end();
    if let Some(row) = dragged
        && row != onto
    {
        play::move_onto(&row, &onto);
    }
}

fn react(button: &Element) {
    let Some(bar) = closest(button, "[data-reactions]") else { return };
    let (Some(field), Some(id), Some(reaction)) =
        (bar.get_attribute("data-reactions"), bar.get_attribute("data-id"), button.get_attribute("data-react"))
    else {
        return;
    };
    let buttons = dom::all::<HtmlButtonElement>(&bar, "button");
    for button in &buttons {
        button.set_disabled(true);
    }
    let mut body = serde_json::Map::new();
    body.insert("reaction".to_owned(), reaction.into());
    body.insert(field, id.into());
    leptos::task::spawn_local(async move {
        // A reaction that is refused says nothing.
        let _ = api::send::<Value>("POST", "/api/doctrine/reactions", &body).await;
        for button in buttons {
            button.set_disabled(false);
        }
    });
}

/// Another mode's scores, as the server draws them.
fn board(button: &Element) {
    let Some(mode) = button.get_attribute("data-mode") else { return };
    if button.get_attribute("aria-pressed").as_deref() == Some("true") {
        return;
    }
    for other in every("button[data-mode]") {
        let chosen = other == *button;
        let _ = other.set_attribute("aria-pressed", if chosen { "true" } else { "false" });
        let classes = other.class_list();
        for class in ["text-white", "bg-white/10"] {
            let _ = classes.toggle_with_force(class, chosen);
        }
        for class in ["text-white/60", "hover:text-white/90"] {
            let _ = classes.toggle_with_force(class, !chosen);
        }
    }
    let Some(body) = one("[data-board]") else { return };
    if let Some(waiting) = one("[data-board-loading]") {
        let rows = waiting.unchecked_into::<web_sys::HtmlTemplateElement>().content().first_element_child();
        body.set_inner_html(&rows.map(|rows| rows.inner_html()).unwrap_or_default());
        let _ = body.set_attribute("aria-busy", "true");
    }
    ASKED.set(ASKED.get() + 1);
    let mine = ASKED.get();
    let url = [path().as_str(), "?mode=", &mode].concat();
    leptos::task::spawn_local(async move {
        let drawn = dom::served(&url).await.and_then(|f| f.query_selector("[data-board]").ok().flatten());
        if ASKED.get() != mine {
            return;
        }
        match drawn {
            Some(drawn) => {
                body.set_inner_html(&drawn.inner_html());
                let _ = body.remove_attribute("aria-busy");
            }
            // What could not be drawn here is loaded whole.
            None => {
                let _ = window().location().reload();
            }
        }
    });
}

fn value_of(selector: &str) -> String {
    let Some(field) = one(selector) else { return String::new() };
    match field.dyn_into::<HtmlTextAreaElement>() {
        Ok(area) => area.value(),
        Err(field) => field.dyn_into::<HtmlInputElement>().map(|input| input.value()).unwrap_or_default(),
    }
}

fn may_generate() {
    let Some(button) = one("[data-generate]") else { return };
    let busy = button.has_attribute("data-waiting");
    let empty = value_of("[data-message]").trim().is_empty();
    button.unchecked_ref::<HtmlButtonElement>().set_disabled(busy || empty);
    let word = button.get_attribute(if busy { "data-busy" } else { "data-idle" }).unwrap_or_default();
    button.set_text_content(Some(&word));
}

fn typed(event: Event) {
    if target(&event).and_then(|t| closest(&t, "[data-message]")).is_some() {
        may_generate();
    }
}

fn generate() {
    let Some(button) = one("[data-generate]") else { return };
    let message = value_of("[data-message]");
    if message.trim().is_empty() || button.has_attribute("data-waiting") {
        return;
    }
    let skills: Vec<String> =
        value_of("[data-skills]").split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
    let _ = button.set_attribute("data-waiting", "");
    may_generate();
    let body = json!({ "personalMessage": message, "targetSkills": skills, "maxUses": 5 });
    leptos::task::spawn_local(async move {
        let said = api::send::<Value>("POST", "/api/doctrine/recruitment/create", &body).await;
        let _ = button.remove_attribute("data-waiting");
        may_generate();
        let Ok(said) = said else { return };
        let Some(code) = said["code"].as_str() else { return };
        let origin = window().location().origin().unwrap_or_default();
        if let (Some(form), Some(made), Some(link)) = (one("[data-form]"), one("[data-made]"), one("[data-link]")) {
            link.set_text_content(Some(&[origin.as_str(), "/strategies?recruit=", code].concat()));
            set_hidden(&form, true);
            set_hidden(&made, false);
        }
    });
}

pub(super) fn clipboard(text: &str) {
    let clipboard = member_of(&window().navigator(), "clipboard");
    call(&clipboard, "writeText", &[text.into()]);
}

fn show_copied(yes: bool) {
    let Some(button) = one("[data-copy]") else { return };
    if let Some(word) = button.get_attribute(if yes { "data-copied-word" } else { "data-copy-word" }) {
        let _ = button.set_attribute("aria-label", &word);
    }
    if let (Some(copy), Some(done)) = (one("[data-to-copy]"), one("[data-was-copied]")) {
        dom::set_style(&copy, "display", Some(if yes { "none" } else { "contents" }));
        dom::set_style(&done, "display", Some(if yes { "contents" } else { "none" }));
    }
}

fn copy() {
    let Some(link) = one("[data-link]").and_then(|l| l.text_content()) else { return };
    clipboard(&link);
    show_copied(true);
    set_timeout(|| show_copied(false), Duration::from_secs(2));
}

fn another() {
    let (Some(form), Some(made)) = (one("[data-form]"), one("[data-made]")) else { return };
    if let Some(message) = one("[data-message]") {
        message.unchecked_into::<HtmlTextAreaElement>().set_value("");
    }
    set_hidden(&made, true);
    set_hidden(&form, false);
    may_generate();
}

/// The next page of the XP ledger, as the server draws it.
fn more(button: Element) {
    let Some(cursor) = button.get_attribute("data-more") else { return };
    button.unchecked_ref::<HtmlButtonElement>().set_disabled(true);
    let url = [path().as_str(), "?cursor=", &String::from(js_sys::encode_uri_component(&cursor))].concat();
    leptos::task::spawn_local(async move {
        let fresh = dom::served(&url).await;
        let rows = fresh.as_ref().and_then(|f| f.query_selector("[data-ledger]").ok().flatten());
        let (Some(fresh), Some(rows), Some(list)) = (fresh, rows, one("[data-ledger]")) else {
            button.unchecked_ref::<HtmlButtonElement>().set_disabled(false);
            return;
        };
        write_locally(&rows);
        while let Some(row) = rows.first_element_child() {
            if list.append_child(&row).is_err() {
                break;
            }
        }
        match fresh.query_selector("[data-more]").ok().flatten().and_then(|b| b.get_attribute("data-more")) {
            Some(next) => {
                let _ = button.set_attribute("data-more", &next);
                button.unchecked_ref::<HtmlButtonElement>().set_disabled(false);
            }
            None => button.remove(),
        }
    });
}

/// The zone the browser reports.
fn zone() -> String {
    intl("DateTimeFormat", "", &Object::new())
        .and_then(|f| call(&f, "resolvedOptions", &[]))
        .and_then(|options| member_of(&options, "timeZone").as_string())
        .unwrap_or_else(|| "UTC".to_owned())
}

/// The settings' list of zones, the reader's own picked. Nothing keeps the choice, as on the React page.
fn zones() {
    let Some(select) = one("[data-timezone]") else { return };
    let namespace = member_of(&js_sys::global(), "Intl");
    let Some(all) = call(&namespace, "supportedValuesOf", &["timeZone".into()]) else { return };
    let options: String = Array::from(&all)
        .iter()
        .filter_map(|z| z.as_string())
        .map(|z| ["<option value=\"", &dom::esc(&z), "\">", &dom::esc(&z), "</option>"].concat())
        .collect();
    select.set_inner_html(&options);
    let select = select.unchecked_into::<HtmlSelectElement>();
    select.set_value(&zone());
    // A zone the list does not name (`UTC`) leaves the first one picked, as React's select does.
    if select.selected_index() < 0 {
        select.set_selected_index(0);
    }
}

fn changed(event: Event) {
    let Some(select) = target(&event).and_then(|t| closest(&t, "[data-language]")) else { return };
    switch(&select.unchecked_into::<HtmlSelectElement>().value());
}

/// `components/i18n/switch-locale.ts`: saved in the cookie, and the page opened again in that language.
fn switch(code: &str) {
    let location = window().location();
    let path = path();
    let page = URL_LOCALES
        .into_iter()
        .find_map(|c| {
            let rest = path.strip_prefix('/')?.strip_prefix(c)?;
            (rest.is_empty() || rest.starts_with('/')).then_some(if rest.is_empty() { "/" } else { rest })
        })
        .unwrap_or(&path);
    let cookie = ["rmh-lang=", code, "; path=/; max-age=31536000; samesite=lax"].concat();
    let _ = document().unchecked_into::<HtmlDocument>().set_cookie(&cookie);
    let next =
        if is_localized(page) && URL_LOCALES.contains(&code) { with_locale(code, page) } else { page.to_owned() };
    if next == path {
        let _ = location.reload();
    } else {
        let _ = location.assign(&next);
    }
}

/// The last sixteen weeks of XP, by the reader's own days (`ActivityHeatmap`).
fn heatmap() {
    let Some(map) = one("[data-heatmap]") else { return };
    leptos::task::spawn_local(async move {
        let url =
            ["/api/doctrine/reputation/activity?tz=", &String::from(js_sys::encode_uri_component(&zone()))].concat();
        // Without an answer the days stand empty, each with its date.
        let said = api::get::<Value>(&url).await.unwrap_or_default();
        let cells = dom::all::<Element>(&map, "[data-day]");
        let total = cells.len();
        let days: Vec<(String, u64)> = (0..total)
            .rev()
            .map(|back| {
                let day = js_sys::Date::new_0();
                // Below 1 it counts back into the months before.
                day.set_date((i64::from(day.get_date()) - back as i64) as u32);
                let two = |n: u32| if n < 10 { format!("0{n}") } else { n.to_string() };
                let date = format!("{}-{}-{}", day.get_full_year(), two(day.get_month() + 1), two(day.get_date()));
                let count = said["days"][&date].as_u64().unwrap_or(0);
                (date, count)
            })
            .collect();
        let most = days.iter().map(|d| d.1).max().unwrap_or(0).max(1);
        for (cell, (date, count)) in cells.iter().zip(&days) {
            // In quarters of the fullest day.
            let color = match count * 4 {
                0 => "rgba(255,255,255,0.04)",
                c if c > most * 3 => "var(--doctrine-accent, #F97316)",
                c if c > most * 2 => "rgba(249,115,22,0.7)",
                c if c > most => "rgba(249,115,22,0.4)",
                _ => "rgba(249,115,22,0.2)",
            };
            dom::set_style(cell, "background-color", Some(color));
            let _ = cell.set_attribute("title", &format!("{date}: {count} actions"));
        }
        let active = days.iter().filter(|d| d.1 > 0).count();
        if let (Some(words), Some(summary)) = (map.get_attribute("data-heatmap"), dom::find::<Element>(&map, "p")) {
            let text = words.replace("{{active}}", &active.to_string()).replace("{{total}}", &total.to_string());
            summary.set_text_content(Some(&text));
        }
    });
}
