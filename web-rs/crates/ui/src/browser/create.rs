//! /create's slate and call sheet (`PagesTab.tsx`), and /analytics' audience section (`AudienceInsights.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, IntersectionObserver,
    IntersectionObserverEntry, IntersectionObserverInit, KeyboardEvent,
};

use super::dom::{all, esc, find, set_attr};
use super::{api, field, listen};
use crate::i18n::use_t;
use crate::ui::button::{Size, Variant};

/// How long the search waits for more letters.
const SETTLE_MS: u64 = 300;

pub fn attach() {
    let Some(body) = document().body() else { return };
    if let Some(form) = find::<Element>(&body, "form.cr-slate") {
        slate(&form);
    }
    if let Some(sheet) = find::<Element>(&body, "[data-gallery]") {
        gallery(sheet);
    }
    if let Some(section) = find::<Element>(&body, "[data-audience]") {
        audience(section);
    }
}

fn slate(form: &Element) {
    let Some(prompt) = find::<HtmlTextAreaElement>(form, "textarea") else { return };
    // The sticks clap each time a scene is chosen, the same one again included.
    let held = form.clone();
    listen(form, "change", false, move |event| {
        let chosen = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
        if chosen.is_some_and(|input| input.name() == "kind") {
            let _ = held.class_list().remove_1("is-clapped");
            let _ = held.unchecked_ref::<HtmlElement>().offset_width();
            let _ = held.class_list().add_1("is-clapped");
        }
    });
    let held = form.clone();
    listen(&prompt, "keydown", false, move |event| {
        let key: &KeyboardEvent = event.unchecked_ref();
        if key.key() == "Enter" && !key.shift_key() && !key.is_composing() {
            event.prevent_default();
            generate(&held);
        }
    });
    let held = form.clone();
    listen(form, "submit", false, move |event| {
        event.prevent_default();
        generate(&held);
    });
}

/// A value as TanStack's router writes it in an address: a string that would read as something else is quoted.
fn searched(value: &str) -> String {
    let quoted = js_sys::JSON::parse(value)
        .ok()
        .and_then(|_| js_sys::JSON::stringify(&value.into()).ok())
        .and_then(|s| s.as_string());
    String::from(js_sys::encode_uri_component(quoted.as_deref().unwrap_or(value)))
}

/// /v/new builds only on a hand-off in the history entry's state, which no link can set (`vibe-handoff.ts`): the entry
/// is made here, with the key the router looks for, and then read by loading it.
fn generate(form: &Element) {
    let Some(prompt) = find::<HtmlTextAreaElement>(form, "textarea") else { return };
    let words = prompt.value().trim().to_owned();
    if words.is_empty() {
        let _ = prompt.focus();
        return;
    }
    let model = find::<HtmlSelectElement>(form, "select").map(|s| s.value()).unwrap_or_default();
    let kind = find::<HtmlInputElement>(form, "input[name=kind]:checked").map_or_else(|| "page".into(), |i| i.value());
    let set = |on: &js_sys::Object, name: &str, value: JsValue| {
        let _ = js_sys::Reflect::set(on, &name.into(), &value);
    };
    let handoff = js_sys::Object::new();
    for (name, value) in [("prompt", &words), ("model", &model), ("kind", &kind)] {
        set(&handoff, name, value.as_str().into());
    }
    let state = js_sys::Object::new();
    set(&state, "vibeHandoff", handoff.into());
    set(&state, "key", "create".into());
    set(&state, "__TSR_key", "create".into());
    set(&state, "__TSR_index", 1.into());
    let url = ["/v/new?prompt=", &searched(&words), "&model=", &searched(&model), "&kind=", &searched(&kind)].concat();
    let Ok(history) = window().history() else { return };
    if history.push_state_with_url(&state, "", Some(&url)).is_ok() {
        let _ = window().location().reload();
    }
}

struct Sheet {
    /// The part that answers with the list.
    part: String,
    found: Element,
    status: HtmlElement,
    search: Option<HtmlInputElement>,
    sort: HtmlSelectElement,
    /// Which answer is wanted: one that a later press overtook is dropped.
    turn: Cell<u32>,
    busy: Cell<bool>,
    wait: Cell<Option<TimeoutHandle>>,
    seen: RefCell<Option<IntersectionObserver>>,
}

fn gallery(sheet: Element) {
    let (Some(part), Some(found), Some(status), Some(sort)) = (
        sheet.get_attribute("data-gallery"),
        find(&sheet, ".cr-found"),
        find(&sheet, ".cr-more"),
        find::<HtmlSelectElement>(&sheet, ".cr-sort"),
    ) else {
        return;
    };
    let search = find::<HtmlInputElement>(&sheet, ".cr-search");
    let sheet = Rc::new(Sheet {
        part,
        found,
        status,
        search,
        sort,
        turn: Cell::new(0),
        busy: Cell::new(false),
        wait: Cell::new(None),
        seen: RefCell::new(None),
    });
    if let Some(search) = &sheet.search {
        let held = sheet.clone();
        listen(search, "input", false, move |_| later(&held));
    }
    let held = sheet.clone();
    listen(&sheet.sort, "change", false, move |_| later(&held));
    // Near the end of the sheet the next rows are fetched.
    let held = sheet.clone();
    let seen = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
        let shown = entries.iter().any(|e| e.unchecked_into::<IntersectionObserverEntry>().is_intersecting());
        if shown && !held.busy.get() {
            spawn_local(load(held.clone(), true));
        }
    })
    .into_js_value();
    let options = IntersectionObserverInit::new();
    options.set_root_margin(super::ahead::ROW);
    if let Ok(observer) = IntersectionObserver::new_with_options(seen.unchecked_ref(), &options) {
        *sheet.seen.borrow_mut() = Some(observer);
        watch(&sheet);
    }
}

/// Watches the status line while there is a next page. Observing anew reports where it is now.
fn watch(sheet: &Sheet) {
    let seen = sheet.seen.borrow();
    let Some(observer) = seen.as_ref() else { return };
    observer.disconnect();
    if find::<Element>(&sheet.found, "[data-next]").is_some() {
        sheet.status.set_hidden(false);
        observer.observe(&sheet.status);
    } else {
        sheet.status.set_hidden(true);
    }
}

fn later(sheet: &Rc<Sheet>) {
    if let Some(wait) = sheet.wait.take() {
        wait.clear();
    }
    let held = sheet.clone();
    let wait =
        set_timeout_with_handle(move || spawn_local(load(held.clone(), false)), Duration::from_millis(SETTLE_MS));
    sheet.wait.set(wait.ok());
}

async fn load(sheet: Rc<Sheet>, more: bool) {
    let next = find::<Element>(&sheet.found, "[data-next]").and_then(|list| list.get_attribute("data-next"));
    if more && next.is_none() {
        return;
    }
    if !more {
        sheet.turn.set(sheet.turn.get() + 1);
    }
    let turn = sheet.turn.get();
    let encode = |value: String| String::from(js_sys::encode_uri_component(&value));
    let words = sheet.search.as_ref().map(HtmlInputElement::value).unwrap_or_default();
    let mut path = [&sheet.part, "?sort=", &sheet.sort.value(), "&q=", &encode(words)].concat();
    if let Some(next) = next.filter(|_| more) {
        path += &["&cursor=", &encode(next)].concat();
    }
    sheet.busy.set(true);
    set_attr(&sheet.found, "aria-busy", Some("true"));
    let words = sheet.found.get_attribute("data-busy-words").unwrap_or_default();
    sheet.status.set_hidden(false);
    sheet.status.set_text_content(Some(&words));
    let answer = api::part(&path).await;
    if sheet.turn.get() != turn {
        return;
    }
    sheet.busy.set(false);
    set_attr(&sheet.found, "aria-busy", None);
    sheet.status.set_text_content(None);
    let Ok(html) = answer else {
        // What is shown stays; the next letter or scroll asks again.
        sheet.status.set_hidden(true);
        return;
    };
    let list = find::<Element>(&sheet.found, "ol[data-list]");
    let fresh = document().create_element("div").ok();
    match (more, list, fresh) {
        (true, Some(list), Some(fresh)) => {
            fresh.set_inner_html(&html);
            for row in all::<Element>(&fresh, "ol[data-list]>li") {
                let _ = list.append_child(&row);
            }
            let next = find::<Element>(&fresh, "[data-next]").and_then(|l| l.get_attribute("data-next"));
            set_attr(&list, "data-next", next.as_deref());
        }
        _ => sheet.found.set_inner_html(&html),
    }
    watch(&sheet);
}

fn lang() -> String {
    document().document_element().and_then(|root| root.get_attribute("lang")).unwrap_or_else(|| "en".into())
}

/// The language's first day of the week, as `getUTCDay` numbers it (`lib/locale-week.ts`).
fn first_day(code: &str) -> u32 {
    let read = || {
        let intl = field(&window(), "Intl");
        let make: js_sys::Function = field(&intl, "Locale").dyn_into().ok()?;
        let locale = js_sys::Reflect::construct(&make, &js_sys::Array::of1(&code.into())).ok()?;
        let info = match field(&locale, "getWeekInfo").dyn_into::<js_sys::Function>() {
            Ok(get) => get.call0(&locale).ok()?,
            Err(_) => field(&locale, "weekInfo"),
        };
        field(&info, "firstDay").as_f64()
    };
    read().map_or(1, |day| day as u32 % 7)
}

/// The weekdays the server wrote in English, in the page's language.
fn name_days(section: &Element, code: &str) {
    for day in all::<Element>(section, "[data-dow]") {
        let dow: u32 = day.get_attribute("data-dow").and_then(|d| d.parse().ok()).unwrap_or(0);
        let width = if day.has_attribute("data-short") { "short" } else { "long" };
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"weekday".into(), &width.into());
        let _ = js_sys::Reflect::set(&options, &"timeZone".into(), &"UTC".into());
        // 2023-01-01 was a Sunday.
        let at = js_sys::Date::new(&JsValue::from_f64(f64::from(1_672_531_200_u32 + dow * 86_400) * 1000.0));
        let name = String::from(at.to_locale_date_string(code, &options));
        day.set_text_content(Some(&name));
    }
}

fn audience(section: Element) {
    let turn = Rc::new(Cell::new(0));
    let (held, count) = (section.clone(), turn.clone());
    listen(&section, "change", false, move |event| {
        let chosen = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
        if let Some(input) = chosen.filter(|input| input.name() == "range") {
            spawn_local(crowd(held.clone(), count.clone(), input.value()));
        }
    });
    let (held, count) = (section.clone(), turn.clone());
    listen(&section, "click", false, move |event| {
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if target.and_then(|t| t.closest("[data-retry]").ok().flatten()).is_some() {
            spawn_local(crowd(held.clone(), count.clone(), "30".into()));
        }
    });
    spawn_local(crowd(section, turn, "30".into()));
}

async fn crowd(section: Element, turn: Rc<Cell<u32>>, range: String) {
    turn.set(turn.get() + 1);
    let mine = turn.get();
    let code = lang();
    let zone = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new()).resolved_options();
    let zone = field(&zone, "timeZone").as_string().unwrap_or_default();
    let mut path = ["/api/rs/audience?range=", &range, "&week=", &first_day(&code).to_string()].concat();
    if !zone.is_empty() {
        path += &["&tz=", &String::from(js_sys::encode_uri_component(&zone))].concat();
    }
    set_attr(&section, "aria-busy", Some("true"));
    let answer = api::part(&path).await;
    if turn.get() != mine {
        return;
    }
    set_attr(&section, "aria-busy", None);
    let had_focus = document().active_element().is_some_and(|at| section.contains(Some(&at)));
    match answer {
        Ok(html) => {
            section.set_inner_html(&html);
            name_days(&section, &code);
            if had_focus && let Some(chosen) = find::<HtmlElement>(&section, "input[name=range]:checked") {
                let _ = chosen.focus();
            }
        }
        // With a range already on the page, it stays.
        Err(_) if find::<Element>(&section, ".an-crowd").is_some() => {}
        Err(_) => {
            let t = use_t("audience");
            section.set_inner_html(
                &[
                    r#"<div class="an-card an-blank" role="alert"><p>"#,
                    &esc(t.s("error-title", "Could not load your audience")),
                    r#"</p><button type="button" data-retry data-slot="button" data-variant="default" class=""#,
                    Variant::Default.class(Size::Default),
                    r#"">"#,
                    &esc(t.s("retry", "Try again")),
                    "</button></div>",
                ]
                .concat(),
            );
        }
    }
}
