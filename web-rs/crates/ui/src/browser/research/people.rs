//! What the researcher, r-index and topic pages do (`pages/research/`): the act repeated in the foot, the field picker,
//! the people type-ahead, the facts and the r-index panel fetched from the server, the topic picks and the watches.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlButtonElement, HtmlElement, HtmlInputElement, HtmlSelectElement, KeyboardEvent};

use super::super::dom::{all, find, focus, set_attr};
use super::super::{api, listen, page_locale};
use super::{closest, esc, wait};
use crate::address::{href, segment};
use crate::calc::research::author_href;

fn goto(to: &str) {
    let _ = window().location().assign(to);
}

pub fn attach(page: &Element) {
    first_act(page);
    pick(page);
    if let Some(to) = find::<Element>(page, "[data-rr-to]").and_then(|e| e.get_attribute("data-rr-to")) {
        let _ = window().location().replace(&to);
    }
    local_times(page);
    people(page);
    facts(page);
    panel(page);
    picks(page);
    watch_list(page);
    watch_box(page);
}

/// The sheet's first act, said again in its foot.
fn first_act(page: &Element) {
    let (Some(act), Some(slot)) =
        (find::<Element>(page, "[data-rr-first-act]"), find::<Element>(page, "[data-rr-first]"))
    else {
        return;
    };
    if let Ok(copy) = act.clone_node_with_deep(true) {
        let _ = slot.append_child(&copy);
    }
}

fn pick(page: &Element) {
    let Some(select) = find::<HtmlSelectElement>(page, "select[data-rr-field]") else { return };
    let field = select.clone();
    listen(&select, "change", false, move |_| {
        let value = field.value();
        let value = (!value.is_empty()).then_some(value.as_str());
        goto(&href("/rmh-research/authors", &[("field", value)]));
    });
}

fn method(target: &JsValue, name: &str, argument: &JsValue) -> Option<String> {
    let method: js_sys::Function = js_sys::Reflect::get(target, &name.into()).ok()?.dyn_into().ok()?;
    method.call1(target, argument).ok()?.as_string()
}

/// The server writes a moment in UTC; the reader's own time replaces it, with the weekday when it is not today.
fn local_times(within: &Element) {
    for time in all::<Element>(within, "time[data-rr-local]") {
        let Some(iso) = time.get_attribute("datetime") else { continue };
        let at = js_sys::Date::new(&iso.into());
        if at.get_time().is_nan() {
            continue;
        }
        let today = at.to_date_string() == js_sys::Date::new_0().to_date_string();
        let options = js_sys::Object::new();
        let set = |name: &str, value: &str| {
            let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
        };
        if !today {
            set("weekday", "long");
        }
        set("hour", "numeric");
        set("minute", "2-digit");
        let said = at.to_locale_string(page_locale().code, &options);
        time.set_text_content(said.as_string().as_deref());
    }
}

/// A country's name in the reader's language from its ISO code; the code stays when there is no name.
fn countries(within: &Element) {
    let Ok(intl) = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()) else { return };
    let Ok(kind) = js_sys::Reflect::get(&intl, &"DisplayNames".into()).and_then(|k| k.dyn_into::<js_sys::Function>())
    else {
        return;
    };
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"type".into(), &"region".into());
    let arguments = js_sys::Array::of2(&page_locale().code.into(), &options);
    let Ok(names) = js_sys::Reflect::construct(&kind, &arguments) else { return };
    for place in all::<Element>(within, "[data-rr-country]") {
        let code = place.get_attribute("data-rr-country").unwrap_or_default().to_uppercase();
        if let Some(name) = method(&names, "of", &code.into()) {
            place.set_text_content(Some(&name));
        }
    }
}

fn facts(page: &Element) {
    let Some(slot) = find::<Element>(page, "[data-rr-facts]") else { return };
    let id = slot.get_attribute("data-rr-facts").unwrap_or_default();
    spawn_local(async move {
        let lang = page_locale().code.split('-').next().unwrap_or("en");
        // `labels` is the language Wikidata is asked in; `api::part` adds the one the part is drawn in.
        let path = ["/api/rs/research-facts?id=", &segment(&id), "&labels=", lang].concat();
        let Ok(html) = api::part(&path).await else { return };
        slot.set_inner_html(&html);
        countries(&slot);
        // The facts push the parts under them down: a link to one is kept to.
        let hash = window().location().hash().unwrap_or_default();
        if let Some(to) = hash.strip_prefix('#').and_then(|h| document().get_element_by_id(h)) {
            to.scroll_into_view_with_bool(true);
        }
    });
}

// --- The people type-ahead of the r-index sheet ---

#[derive(Deserialize, Default)]
struct Suggestion {
    kind: String,
    id: String,
    label: String,
    hint: Option<String>,
}

#[derive(Deserialize, Default)]
struct Suggestions {
    suggestions: Vec<Suggestion>,
}

/// An OpenAlex author id: `A` and 4 to 12 digits.
fn author_id(text: &str) -> bool {
    text.strip_prefix('A').is_some_and(|d| (4..=12).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Default)]
struct Typed {
    turn: u32,
    active: Option<usize>,
    ids: Vec<String>,
}

fn open_author(id: &str) {
    goto(&[&author_href(id), "#r-index"].concat());
}

fn people(page: &Element) {
    let Some(form) = find::<Element>(page, "[data-rr-people]") else { return };
    let (Some(input), Some(list)) =
        (find::<HtmlInputElement>(&form, "[role=combobox]"), find::<Element>(&form, "[role=listbox]"))
    else {
        return;
    };
    let state = Rc::new(RefCell::new(Typed::default()));
    let close: Rc<dyn Fn()> = {
        let (input, list, state) = (input.clone(), list.clone(), state.clone());
        Rc::new(move || {
            let mut state = state.borrow_mut();
            state.turn += 1;
            state.active = None;
            state.ids.clear();
            list.set_inner_html("");
            set_attr(&list, "hidden", Some(""));
            set_attr(&input, "aria-expanded", Some("false"));
            set_attr(&input, "aria-activedescendant", None);
        })
    };
    {
        let (field, list, state, close) = (input.clone(), list.clone(), state.clone(), close.clone());
        listen(&input, "input", false, move |_| {
            let text = field.value().trim().to_owned();
            if text.chars().count() < 2 || author_id(&text) {
                return close();
            }
            state.borrow_mut().turn += 1;
            let turn = state.borrow().turn;
            let (field, list, state) = (field.clone(), list.clone(), state.clone());
            spawn_local(async move {
                wait(180).await;
                if state.borrow().turn != turn {
                    return;
                }
                let path = href("/api/research/suggest", &[("q", Some(&text))]);
                let Ok(found) = api::get::<Suggestions>(&path).await else { return };
                if state.borrow().turn != turn {
                    return;
                }
                let kind = list.get_attribute("data-person").unwrap_or_default();
                let found = found.suggestions.into_iter().filter(|s| s.kind == "author" && author_id(&s.id)).take(8);
                let mut html = String::new();
                let mut ids = Vec::new();
                for s in found {
                    let option = ["pp-rx-o", &ids.len().to_string()].concat();
                    let hint = s.hint.filter(|h| !h.is_empty());
                    let hint =
                        hint.map(|h| ["<bdi dir=\"auto\" class=\"pp-ask-hint\">", &esc(&h), "</bdi>"].concat());
                    html.extend([
                        "<li role=\"option\" aria-selected=\"false\" id=\"",
                        &option,
                        "\"><span class=\"pp-ask-kind\">",
                        &esc(&kind),
                        "</span><span><bdi dir=\"auto\">",
                        &esc(&s.label),
                        "</bdi>",
                        &hint.unwrap_or_default(),
                        "</span></li>",
                    ]);
                    ids.push(s.id);
                }
                list.set_inner_html(&html);
                set_attr(&list, "hidden", ids.is_empty().then_some(""));
                set_attr(&field, "aria-expanded", Some(if ids.is_empty() { "false" } else { "true" }));
                set_attr(&field, "aria-activedescendant", None);
                let mut state = state.borrow_mut();
                state.active = None;
                state.ids = ids;
            });
        });
    }
    {
        let (field, list, state, close) = (input.clone(), list.clone(), state.clone(), close.clone());
        listen(&input, "keydown", false, move |event: Event| {
            let Ok(key) = event.dyn_into::<KeyboardEvent>() else { return };
            let many = state.borrow().ids.len();
            match key.key().as_str() {
                "ArrowDown" | "ArrowUp" if many > 0 => {
                    key.prevent_default();
                    let down = key.key() == "ArrowDown";
                    let next = match state.borrow().active {
                        Some(at) if down => (at + 1) % many,
                        Some(at) if at > 0 => at - 1,
                        _ if down => 0,
                        _ => many - 1,
                    };
                    state.borrow_mut().active = Some(next);
                    for (i, option) in all::<Element>(&list, "[role=option]").into_iter().enumerate() {
                        set_attr(&option, "aria-selected", Some(if i == next { "true" } else { "false" }));
                    }
                    set_attr(&field, "aria-activedescendant", Some(&["pp-rx-o", &next.to_string()].concat()));
                }
                "Escape" if many > 0 => {
                    key.stop_propagation();
                    key.prevent_default();
                    close();
                }
                _ => {}
            }
        });
    }
    {
        let close = close.clone();
        listen(&input, "blur", false, move |_| {
            let close = close.clone();
            spawn_local(async move {
                wait(120).await;
                close();
            });
        });
    }
    for (name, pick) in [("mousedown", true), ("mouseover", false)] {
        let (state, box_) = (state.clone(), list.clone());
        listen(&list, name, false, move |event: Event| {
            let Some(option) = closest(&event, "[role=option]") else { return };
            let at = all::<Element>(&box_, "[role=option]").iter().position(|o| *o == option);
            let Some(at) = at else { return };
            if pick {
                event.prevent_default();
                let id = state.borrow().ids.get(at).cloned();
                if let Some(id) = id {
                    open_author(&id);
                }
            } else {
                state.borrow_mut().active = Some(at);
                for (i, option) in all::<Element>(&box_, "[role=option]").into_iter().enumerate() {
                    set_attr(&option, "aria-selected", Some(if i == at { "true" } else { "false" }));
                }
            }
        });
    }
    let (field, state) = (input.clone(), state.clone());
    listen(&form, "submit", false, move |event: Event| {
        let state = state.borrow();
        let typed = field.value().trim().to_owned();
        let picked = state.ids.get(state.active.unwrap_or(0));
        // Else the form is sent as it is, to the search for researchers.
        if let Some(id) = picked {
            event.prevent_default();
            open_author(id);
        } else if author_id(&typed) {
            event.prevent_default();
            open_author(&typed);
        } else if typed.is_empty() {
            event.prevent_default();
        }
    });
}

// --- The r-index panel ---

fn say(panel: &Element, attribute: &str) {
    if let Some(error) = find::<Element>(panel, "[data-rr-ri-error]") {
        error.set_text_content(panel.get_attribute(attribute).as_deref());
        set_attr(&error, "hidden", None);
    }
}

/// Takes the panel again from the server. The status line stays the same element, so that its change is heard.
async fn redraw(panel: &Element) {
    let id = panel.get_attribute("data-rr-ri").unwrap_or_default();
    let Ok(html) = api::part(&["/api/rs/research-rindex?id=", &segment(&id)].concat()).await else { return };
    let Ok(holder) = document().create_element("div") else { return };
    holder.set_inner_html(&html);
    let Some(next) = find::<Element>(&holder, "[data-rr-ri]") else { return };
    for name in ["data-phase", "aria-busy"] {
        set_attr(panel, name, next.get_attribute(name).as_deref());
    }
    let (Some(status), Some(said)) =
        (find::<Element>(panel, "[role=status]"), find::<Element>(&next, "[role=status]"))
    else {
        return;
    };
    if status.text_content() != said.text_content() {
        status.set_text_content(said.text_content().as_deref());
    }
    while let Some(last) = status.next_sibling() {
        let _ = panel.remove_child(&last);
    }
    while let Some(child) = said.next_sibling() {
        let _ = panel.append_child(&child);
    }
    local_times(panel);
}

/// Asks again every two seconds while a run moves.
fn follow(panel: Element, following: Rc<Cell<bool>>) {
    if following.replace(true) {
        return;
    }
    spawn_local(async move {
        while panel.is_connected() && panel.get_attribute("data-phase").as_deref() == Some("moving") {
            wait(2000).await;
            redraw(&panel).await;
        }
        following.set(false);
    });
}

fn panel(page: &Element) {
    let Some(panel) = find::<Element>(page, "[data-rr-ri]") else { return };
    let following = Rc::new(Cell::new(false));
    follow(panel.clone(), following.clone());
    let root = panel.clone();
    listen(&panel, "click", false, move |event: Event| {
        let Some(button) = closest(&event, "[data-rr-measure]") else { return };
        let Ok(button) = button.dyn_into::<HtmlButtonElement>() else { return };
        let word = button.text_content();
        button.set_disabled(true);
        button.set_text_content(button.get_attribute("data-starting").as_deref());
        let (panel, following) = (root.clone(), following.clone());
        spawn_local(async move {
            let id = panel.get_attribute("data-rr-ri").unwrap_or_default();
            match api::send::<Value>("POST", "/api/research/r-index", &json!({ "id": id })).await {
                Ok(_) => {
                    redraw(&panel).await;
                    follow(panel, following);
                }
                Err(error) => {
                    button.set_disabled(false);
                    button.set_text_content(word.as_deref());
                    say(&panel, if error.status == 429 { "data-busy" } else { "data-error" });
                }
            }
        });
    });
    local_times(&panel);
}

// --- Topic picks ---

/// Up to three boxes ticked make the picks.
fn picks(page: &Element) {
    let Some(form) = find::<Element>(page, "form[data-rr-picks]") else { return };
    let chosen: Rc<RefCell<Vec<String>>> = Rc::default();
    let (root, ticked) = (form.clone(), chosen.clone());
    listen(&form, "change", false, move |event: Event| {
        let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let mut ticked = ticked.borrow_mut();
        let value = input.value();
        ticked.retain(|v| *v != value);
        if input.checked() && ticked.len() < 3 {
            ticked.push(value);
        }
        for other in all::<HtmlInputElement>(&root, "input[type=checkbox]") {
            other.set_disabled(ticked.len() >= 3 && !other.checked());
        }
        if let Some(button) = find::<HtmlButtonElement>(&root, "button[type=submit]") {
            button.set_disabled(ticked.is_empty());
            set_attr(&button, "aria-disabled", Some(if ticked.is_empty() { "true" } else { "false" }));
        }
    });
    let query = form.get_attribute("data-rr-picks").unwrap_or_default();
    listen(&form, "submit", false, move |event: Event| {
        event.prevent_default();
        let picks = chosen.borrow().join(",");
        if !picks.is_empty() {
            let q = (!query.is_empty()).then_some(query.as_str());
            goto(&href("/rmh-research/topics", &[("q", q), ("pick", Some(&picks))]));
        }
    });
}

// --- Watches ---

fn announce(root: &Element, attribute: &str) {
    if let Some(live) = find::<Element>(root, "[aria-live]") {
        live.set_text_content(root.get_attribute(attribute).as_deref());
    }
}

/// Pause, resume and remove on the rows of "Your watches".
fn watch_list(page: &Element) {
    let Some(root) = find::<Element>(page, "[data-rr-watches]") else { return };
    let held = root.clone();
    listen(&root, "click", false, move |event: Event| {
        let email = closest(&event, "[data-rr-watch-email]");
        let remove = closest(&event, "[data-rr-watch-remove]");
        let Some(button) = email.clone().or_else(|| remove.clone()) else { return };
        let Ok(button) = button.dyn_into::<HtmlButtonElement>() else { return };
        button.set_disabled(true);
        let root = held.clone();
        spawn_local(async move {
            let done = if let Some(id) = button.get_attribute("data-rr-watch-email") {
                let on = button.get_attribute("data-on").as_deref() == Some("true");
                api::send::<Value>("PATCH", "/api/research/watches/item", &json!({ "id": id, "email": on })).await
            } else {
                let id = button.get_attribute("data-rr-watch-remove").unwrap_or_default();
                api::act::<Value>("DELETE", &href("/api/research/watches/item", &[("id", Some(&id))])).await
            };
            if done.is_err() {
                button.set_disabled(false);
                return announce(&root, "data-failed");
            }
            let said = button.get_attribute("data-said");
            if let (Ok(html), Some(body)) = (
                api::part("/api/rs/research-watches").await,
                find::<Element>(&root, "[data-rr-watches-body]"),
            ) {
                body.set_inner_html(&html);
            }
            if let Some(live) = find::<Element>(&root, "[aria-live]") {
                live.set_text_content(said.as_deref());
            }
        });
    });
}

/// "Watch weekly" beside a list.
fn watch_box(page: &Element) {
    let Some(root) = find::<Element>(page, "[data-rr-watch-box]") else { return };
    let held = root.clone();
    listen(&root, "change", false, move |_| {
        let Some(control) = find::<Element>(&held, "[data-rr-watch]") else { return };
        let Some(input) = find::<HtmlInputElement>(&control, "input") else { return };
        let key = control.get_attribute("data-rr-watch").unwrap_or_default();
        let id = control.get_attribute("data-id");
        // The box says what was: checked now means it is to be watched.
        let on = input.checked();
        input.set_checked(!on);
        input.set_disabled(true);
        let root = held.clone();
        spawn_local(async move {
            let done = match id {
                Some(id) if !on => {
                    api::act::<Value>("DELETE", &href("/api/research/watches/item", &[("id", Some(&id))])).await
                }
                _ => api::send::<Value>("POST", "/api/research/watches", &json!({ "pick": key })).await,
            };
            if done.is_err() {
                input.set_disabled(false);
                return announce(&root, "data-failed");
            }
            let path = ["/api/rs/research-watch?key=", &segment(&key)].concat();
            if let (Ok(html), Some(body)) =
                (api::part(&path).await, find::<Element>(&root, "[data-rr-watch-body]"))
            {
                body.set_inner_html(&html);
                if let Some(input) = find::<HtmlElement>(&body, "input") {
                    focus(&input);
                }
            }
            announce(&root, if on { "data-on-said" } else { "data-off-said" });
        });
    });
}
