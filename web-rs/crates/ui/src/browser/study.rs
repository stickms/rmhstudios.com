//! What works on /study, /study/browse and /study/stats: the piles' menus and the new deck, the reminder, the search
//! and the copy, the deck filter.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::{set_timeout, window};
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement};

use super::dom::{self, all, find, set_attr};
use super::post_menu::row;
use super::{api, document, lazy, listen, menu};
use crate::calc::html::esc;
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::icons::Icon;
use crate::islands::dialog::{self, Look};
use crate::islands::dialogs::{Confirm, Prompt};
use crate::islands::toast;
use crate::ui::button::{Size, Variant};

pub fn attach() {
    let Some(body) = document().query_selector("[data-study]").ok().flatten() else { return };
    let Some(page) = body.closest(".st-page").ok().flatten() else { return };
    // Answers an earlier review could not send.
    super::outbox::flush_left_over();
    match body.get_attribute("data-study").as_deref() {
        Some("decks") => decks(page, body),
        Some("browse") => browse(body),
        _ => stats(body),
    }
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn pressed(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn encoded(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

/// The reader's own time zone.
fn zone() -> String {
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
    super::field(&format.resolved_options(), "timeZone").as_string().unwrap_or_else(|| "UTC".to_owned())
}

/// One request whose refusal is read: the body it came with, `null` when there was no answer.
async fn ask(method: &str, path: &str, body: Option<Value>) -> Result<Value, Value> {
    let body = body.map(|b| JsValue::from_str(&b.to_string()));
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    match api::raw(method, path, body, headers, Some(60_000)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => Err(answer.body),
        Err(_) => Err(Value::Null),
    }
}

/// The server's own words for a refusal, else `body`'s line `otherwise`.
fn reason(refusal: &Value, body: &Element, otherwise: &str) -> String {
    refusal["error"].as_str().map_or_else(|| attr(body, otherwise), str::to_owned)
}

/// The part at `path`, parsed.
async fn drawn(path: &str) -> Option<Element> {
    dom::build(&api::part(path).await.ok()?)
}

/// Marks a control as at work; false when it already was.
fn busy(control: &Element, on: bool) -> bool {
    if on && control.has_attribute("data-busy") {
        return false;
    }
    set_attr(control, "data-busy", on.then_some(""));
    set_attr(control, "aria-busy", on.then_some("true"));
    true
}

// ─── Menus ──────────────────────────────────────────────────────────────

thread_local!(static MENU: std::cell::RefCell<Option<(menu::Open, HtmlElement, Element)>> = const { std::cell::RefCell::new(None) });

fn close_menu() {
    if let Some((held, panel, trigger)) = MENU.with_borrow_mut(Option::take) {
        panel.remove();
        drop(held);
        set_attr(&trigger, "aria-expanded", Some("false"));
    }
}

/// A menu by `trigger`; `chose` hears the `data-act` of the row taken.
pub(super) fn open_menu(trigger: &Element, label: &str, rows: &str, chose: impl Fn(String) + 'static) {
    let was = trigger.get_attribute("aria-expanded").as_deref() == Some("true");
    close_menu();
    if was {
        return;
    }
    let html = [
        r#"<div role="menu" aria-label=""#,
        &esc(label),
        r#"" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-align="end" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 w-56" style="top:0;left:0;visibility:hidden">"#,
        rows,
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    let options = menu::Options { side: Side::Bottom, align: Align::End, over: None, focus: true };
    let held = menu::open(panel.clone(), trigger.clone(), options, Rc::new(close_menu));
    set_attr(trigger, "aria-expanded", Some("true"));
    listen(&panel, "click", false, move |event| {
        let Some(row) = pressed(&event, "[data-act]") else { return };
        if !row.has_attribute("disabled") {
            close_menu();
            chose(attr(&row, "data-act"));
        }
    });
    MENU.with_borrow_mut(|open| *open = Some((held, panel, trigger.clone())));
}

// ─── The piles ──────────────────────────────────────────────────────────

struct Piles {
    page: Element,
    body: Element,
}

/// The control in use inside `body`, as a selector that finds it again once its list is drawn anew.
fn in_use(body: &Element) -> Option<String> {
    let at = document().active_element().filter(|at| body.contains(Some(at)))?;
    let act = at.get_attribute("data-act")?;
    let holder = |name: &str| {
        let id = at.closest(&["[", name, "]"].concat()).ok().flatten()?.get_attribute(name)?;
        Some(["[", name, "='", &id, "'] "].concat())
    };
    let holder = holder("data-deck").or_else(|| holder("data-id")).unwrap_or_default();
    Some([&holder, "[data-act='", &act, "']"].concat())
}

async fn redraw(piles: &Piles) {
    let Some(fresh) = drawn(&["/api/rs/study-decks?tz=", &encoded(&zone())].concat()).await else { return };
    // Nothing is dealt a second time.
    set_attr(&piles.body, "data-drawn", Some(""));
    let pile = find::<Element>(&fresh, ".sd-pile");
    if let Some(pile) = &pile {
        pile.remove();
    }
    if let Some(hero) = find::<Element>(&piles.body, ".sd-hero") {
        hero.set_inner_html(&pile.map_or_else(String::new, |p| p.outer_html()));
    }
    let Some(shelves) = find::<Element>(&piles.body, ".sd-shelves") else { return };
    let used = in_use(&shelves);
    shelves.set_inner_html(&fresh.inner_html());
    if let Some(control) = used.and_then(|used| find::<Element>(&shelves, &used)) {
        dom::focus(&control);
    }
}

fn decks(page: Element, body: Element) {
    let piles = Rc::new(Piles { page, body });
    // The server counts a paced deck's new cards in UTC.
    if piles.body.has_attribute("data-paced") && zone() != "UTC" {
        let held = piles.clone();
        spawn_local(async move { redraw(&held).await });
    }
    reminder(&piles.body);
    let held = piles.clone();
    listen(&piles.page, "click", false, move |event| {
        let Some(button) = pressed(&event, "[data-act]") else { return };
        press(&held, button);
    });
    let held = piles.clone();
    listen(&piles.page, "input", false, move |event| {
        let Some(form) = pressed(&event, ".sd-form") else { return };
        let Some(title) = find::<HtmlInputElement>(&form, "[name=title]") else { return };
        let Some(send) = find::<Element>(&held.body, ".sd-form [type=submit]") else { return };
        set_attr(&send, "disabled", title.value().trim().is_empty().then_some(""));
    });
    listen(&piles.page, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = pressed(&event, ".sd-form") else { return };
        create(form);
    });
}

fn show_form(piles: &Piles, show: bool) {
    let Some(form) = find::<Element>(&piles.body, ".sd-form") else { return };
    set_attr(&form, "hidden", (!show).then_some(""));
    if let Some(button) = find::<Element>(&piles.page, ".st-head [data-act=new]") {
        set_attr(&button, "aria-expanded", Some(if show { "true" } else { "false" }));
    }
    if show && let Some(title) = find::<Element>(&form, "[name=title]") {
        dom::focus(&title);
    }
}

fn create(form: Element) {
    let value = |name: &str| {
        find::<HtmlInputElement>(&form, &["[name=", name, "]"].concat())
            .map_or_else(String::new, |i| i.value())
            .trim()
            .to_owned()
    };
    let Some(send) = find::<Element>(&form, "[type=submit]") else { return };
    let title = value("title");
    if title.is_empty() || !busy(&send, true) {
        return;
    }
    let public = find::<Element>(&form, ".sd-who").is_some_and(|w| w.has_attribute("data-on"));
    let mut body = json!({ "title": title, "isPublic": public });
    for (key, name) in [("description", "description"), ("generateTopic", "topic")] {
        let said = value(name);
        if !said.is_empty() {
            body[key] = said.into();
        }
    }
    let said = find::<Element>(&form, "[data-error]");
    if let Some(said) = &said {
        said.set_text_content(None);
    }
    spawn_local(async move {
        match ask("POST", "/api/study/decks", Some(body)).await {
            Ok(made) => {
                if let Some(id) = made.get("id").and_then(Value::as_str) {
                    super::stay::go(&["/study/", id].concat());
                }
            }
            Err(refusal) => {
                busy(&send, false);
                if let Some(said) = said {
                    said.set_text_content(Some(&reason(&refusal, &form, "data-failed")));
                }
            }
        }
    });
}

/// A folder name as stored: trimmed, one space between words, at most 40 characters.
fn named(raw: &str) -> Option<String> {
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty() && name.encode_utf16().count() <= 40).then_some(name)
}

async fn asked_name(body: &Element, title: &str, confirm: &str, now: String) -> Option<String> {
    let invalid = attr(body, "data-invalid");
    let question = Prompt {
        title: attr(body, title),
        label: Some(attr(body, "data-name")),
        initial_value: now,
        confirm_label: Some(attr(body, confirm)),
        validate: Some(Box::new(move |v: &str| named(v).is_none().then(|| invalid.clone()))),
        ..Prompt::default()
    };
    let asked = lazy::prompt(question).await.ok()?;
    named(&asked.await?)
}

/// The line for a folder the server would not make or rename.
fn refused(body: &Element, refusal: &Value, otherwise: &str) {
    let key = match refusal["code"].as_str() {
        Some("STUDY_FOLDER_LIMIT") => "data-too-many",
        Some("STUDY_NAME_TAKEN") => "data-taken",
        _ => otherwise,
    };
    toast::error(attr(body, key));
}

/// The change, then the shelves again; `otherwise` names the line for a failure.
fn change(piles: Rc<Piles>, method: &'static str, path: String, body: Option<Value>, otherwise: &'static str) {
    spawn_local(async move {
        match ask(method, &path, body).await {
            Ok(_) => redraw(&piles).await,
            Err(refusal) => refused(&piles.body, &refusal, otherwise),
        }
    });
}

fn folder_path(folder: &Element) -> String {
    ["/api/study/folders/", &encoded(&attr(folder, "data-id"))].concat()
}

fn press(piles: &Rc<Piles>, button: Element) {
    let body = &piles.body;
    match attr(&button, "data-act").as_str() {
        "new" => {
            let hidden = find::<Element>(body, ".sd-form").is_some_and(|f| f.has_attribute("hidden"));
            show_form(piles, hidden);
        }
        "close" => show_form(piles, false),
        "who" => {
            let public = !button.has_attribute("data-on");
            set_attr(&button, "data-on", public.then_some(""));
            for (icon, shown) in [("lock", !public), ("globe", public)] {
                if let Some(icon) = find::<Element>(&button, &["[data-icon=", icon, "]"].concat()) {
                    set_attr(&icon, "hidden", (!shown).then_some(""));
                }
            }
            if let Some(word) = find::<Element>(&button, "[data-word]") {
                word.set_text_content(Some(&attr(&button, if public { "data-public" } else { "data-private" })));
            }
        }
        "reload" => {
            let _ = window().location().reload();
        }
        "new-folder" => {
            let piles = piles.clone();
            spawn_local(async move {
                let Some(name) = asked_name(&piles.body, "data-new-title", "data-create", String::new()).await else {
                    return;
                };
                change(
                    piles.clone(),
                    "POST",
                    "/api/study/folders".to_owned(),
                    Some(json!({ "name": name })),
                    "data-failed",
                );
            });
        }
        "toggle" => toggle(piles, button),
        "folder" => folder_menu(piles, button),
        "move" => move_menu(piles, button),
        "accept" | "decline" => {
            let Some(line) = button.closest("[data-invite]").ok().flatten() else { return };
            if !busy(&line, true) {
                return;
            }
            let accept = attr(&button, "data-act") == "accept";
            let path = ["/api/study/decks/", &encoded(&attr(&line, "data-invite")), "/invitation"].concat();
            let piles = piles.clone();
            spawn_local(async move {
                match ask("POST", &path, Some(json!({ "accept": accept }))).await {
                    Ok(_) => redraw(&piles).await,
                    Err(refusal) => {
                        busy(&line, false);
                        toast::error(reason(&refusal, &piles.body, "data-answer-failed"));
                    }
                }
            });
        }
        _ => {}
    }
}

/// Shows or hides a folder's decks at once; the server is told after.
fn toggle(piles: &Rc<Piles>, button: Element) {
    let Some(folder) = button.closest(".sd-folder").ok().flatten() else { return };
    let Some(inside) = find::<Element>(&folder, &["#deck-folder-", &attr(&folder, "data-id")].concat()) else { return };
    let show = move |open: bool| {
        set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
        set_attr(&button, "aria-label", Some(&attr(&button, if open { "data-collapse" } else { "data-expand" })));
        set_attr(&inside, "hidden", (!open).then_some(""));
    };
    let open = find::<Element>(&folder, ".sd-turn").is_some_and(|b| attr(&b, "aria-expanded") != "true");
    show(open);
    let path = folder_path(&folder);
    let piles = piles.clone();
    spawn_local(async move {
        if let Err(refusal) = ask("PATCH", &path, Some(json!({ "collapsed": !open }))).await {
            show(!open);
            refused(&piles.body, &refusal, "data-failed");
        }
    });
}

fn folder_menu(piles: &Rc<Piles>, button: Element) {
    let Some(folder) = button.closest(".sd-folder").ok().flatten() else { return };
    let body = &piles.body;
    let mut rows = row("rename", Some(Icon::Pencil), &attr(body, "data-rename"), false);
    for (act, icon, word, off) in
        [("up", Icon::ChevronUp, "data-up", "data-first"), ("down", Icon::ChevronDown, "data-down", "data-last")]
    {
        let one = row(act, Some(icon), &attr(body, word), false);
        rows += &if folder.has_attribute(off) { one.replacen("<button", "<button disabled", 1) } else { one };
    }
    rows += &row("delete", Some(Icon::Trash2), &attr(body, "data-delete"), true);
    let piles = piles.clone();
    open_menu(&button, &attr(body, "data-options"), &rows, move |chosen| {
        let piles = piles.clone();
        let folder = folder.clone();
        match chosen.as_str() {
            "up" | "down" => {
                let body = json!({ "move": chosen });
                change(piles, "PATCH", folder_path(&folder), Some(body), "data-failed");
            }
            "rename" => spawn_local(async move {
                let now = attr(&folder, "data-name");
                let Some(name) = asked_name(&piles.body, "data-rename-title", "data-rename", now.clone()).await else {
                    return;
                };
                if name != now {
                    change(piles, "PATCH", folder_path(&folder), Some(json!({ "name": name })), "data-failed");
                }
            }),
            _ => spawn_local(async move {
                let question = Confirm {
                    title: attr(&piles.body, "data-delete-title").replace("{{name}}", &attr(&folder, "data-name")),
                    description: Some(attr(&piles.body, "data-delete-body")),
                    confirm_label: Some(attr(&piles.body, "data-delete")),
                    danger: true,
                    ..Confirm::default()
                };
                let Ok(asked) = lazy::confirm(question).await else { return };
                if asked.await {
                    change(piles, "DELETE", folder_path(&folder), None, "data-failed");
                }
            }),
        }
    });
}

/// The lists are drawn again also when it failed: a folder may have been made for it.
async fn move_to(piles: &Piles, deck: &str, folder: Value) {
    let path = ["/api/study/decks/", &encoded(deck), "/folder"].concat();
    if ask("PUT", &path, Some(json!({ "folderId": folder }))).await.is_err() {
        toast::error(attr(&piles.body, "data-move-failed"));
    }
    redraw(piles).await;
}

fn move_menu(piles: &Rc<Piles>, button: Element) {
    let Some(deck) = button.closest("[data-deck]").ok().flatten().map(|d| attr(&d, "data-deck")) else { return };
    let body = &piles.body;
    let now = attr(&button, "data-folder");
    let tick = |id: &str| (id == now).then_some(Icon::Check);
    let mut rows = String::new();
    for folder in all::<Element>(body, ".sd-folder") {
        let id = attr(&folder, "data-id");
        rows += &row(&id, tick(&id), &attr(&folder, "data-name"), false);
    }
    rows += &row("-", tick(""), &attr(body, "data-no-folder"), false);
    rows += r#"<div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border"></div>"#;
    rows += &row("+", Some(Icon::FolderPlus), &attr(body, "data-new-item"), false);
    let piles = piles.clone();
    open_menu(&button, &attr(body, "data-move-label"), &rows, move |chosen| {
        let (piles, deck) = (piles.clone(), deck.clone());
        match chosen.as_str() {
            "+" => spawn_local(async move {
                let Some(name) = asked_name(&piles.body, "data-new-title", "data-create", String::new()).await else {
                    return;
                };
                match ask("POST", "/api/study/folders", Some(json!({ "name": name }))).await {
                    Ok(made) => move_to(&piles, &deck, made["folder"]["id"].clone()).await,
                    Err(refusal) => refused(&piles.body, &refusal, "data-move-failed"),
                }
            }),
            "-" if !now.is_empty() => spawn_local(async move { move_to(&piles, &deck, Value::Null).await }),
            id if id != "-" && id != now => spawn_local(async move { move_to(&piles, &deck, chosen.into()).await }),
            _ => {}
        }
    });
}

// ─── The reminder ───────────────────────────────────────────────────────

/// `when` in `zone`, as the reader's language writes a date and time.
fn when_in(at: &str, zone: &str) -> Option<String> {
    let options = js_sys::Object::new();
    for (key, value) in [("dateStyle", "medium"), ("timeStyle", "short"), ("timeZone", zone)] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    let date = js_sys::Date::new(&JsValue::from_str(at));
    (!date.get_time().is_nan())
        .then(|| String::from(date.to_locale_string(crate::i18n::Locale::current().code, &options)))
}

fn reminder(body: &Element) {
    let Some(section) = find::<Element>(body, "[data-reminder]") else {
        return;
    };
    // Nothing saved yet: the browser's own zone is what would be saved.
    if section.has_attribute("data-new") {
        set_zone(&section, &zone());
    }
    local_next(&section);
    keep_time(&section);
    let held = section.clone();
    listen(&section, "click", false, move |event| {
        let Some(button) = pressed(&event, "button") else { return };
        if button.has_attribute("data-switch") {
            let on = attr(&button, "aria-checked") != "true";
            save(&held, json!({ "enabled": on }));
            return;
        }
        match attr(&button, "data-act").as_str() {
            "zone" => zones(&held),
            "resume" => save(&held, json!({ "enabled": true, "resume": true })),
            _ => {}
        }
    });
    let held = section.clone();
    listen(&section, "change", false, move |event| {
        let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        let key = if select.has_attribute("data-time") { "time" } else { "timeZone" };
        save(&held, json!({ key: select.value() }));
    });
}

/// What is saved, for a save that fails to go back to.
fn keep_time(section: &Element) {
    if let Some(select) = find::<HtmlSelectElement>(section, "[data-time]") {
        set_attr(section, "data-saved", Some(&select.value()));
    }
}

fn set_zone(section: &Element, zone: &str) {
    if let Some(shown) = find::<Element>(section, "[data-zone]") {
        set_attr(&shown, "data-zone", Some(zone));
        shown.set_inner_html(&["<bdi>", &esc(zone), "</bdi>"].concat());
    }
}

fn local_next(section: &Element) {
    let Some(time) = find::<Element>(section, "time[data-next]") else { return };
    let zone = find::<Element>(section, "[data-zone]").map(|z| attr(&z, "data-zone")).unwrap_or_default();
    if let Some(said) = when_in(&attr(&time, "data-next"), &zone) {
        time.set_text_content(Some(&said));
    }
}

/// The time zones the browser knows, in the list that takes the zone's place.
fn zones(section: &Element) {
    let (Some(select), Some(shown)) =
        (find::<Element>(section, "[data-zones]"), find::<Element>(section, "[data-zone]"))
    else {
        return;
    };
    let now = attr(&shown, "data-zone");
    let mut names = vec![now.clone()];
    let intl = super::field(&window(), "Intl");
    if let Ok(list) = super::field(&intl, "supportedValuesOf").dyn_into::<js_sys::Function>()
        && let Ok(all) = list.call1(&intl, &"timeZone".into())
    {
        names.extend(js_sys::Array::from(&all).iter().filter_map(|z| z.as_string()).filter(|z| *z != now));
    }
    let own = zone();
    if !names.contains(&own) {
        names.push(own);
    }
    let options: String = names.iter().map(|z| ["<option>", &esc(z), "</option>"].concat()).collect();
    select.set_inner_html(&options);
    set_attr(&select, "hidden", None);
    set_attr(&shown, "hidden", Some(""));
    if let Some(change) = find::<Element>(section, "[data-act=zone]") {
        set_attr(&change, "hidden", Some(""));
    }
    dom::focus(&select);
}

/// Saves the reminder as the row now says it, with `patch` over it, and takes the server's row back.
fn save(section: &Element, patch: Value) {
    if !busy(section, true) {
        return;
    }
    let on = find::<Element>(section, "[data-switch]").is_some_and(|s| attr(&s, "aria-checked") == "true");
    let time = find::<HtmlSelectElement>(section, "[data-time]").map_or_else(String::new, |s| s.value());
    let zone = find::<Element>(section, "[data-zone]").map(|z| attr(&z, "data-zone")).unwrap_or_default();
    let mut body = json!({ "enabled": on, "time": time, "timeZone": zone });
    if let (Some(body), Value::Object(patch)) = (body.as_object_mut(), patch) {
        body.extend(patch);
    }
    let section = section.clone();
    spawn_local(async move {
        let answer = ask("PUT", "/api/study/reminders", Some(body)).await;
        busy(&section, false);
        match answer {
            Ok(saved) => shown(&section, &saved["reminder"]),
            Err(_) => {
                // What the row showed before is what is saved.
                if let Some(select) = find::<HtmlSelectElement>(&section, "[data-time]") {
                    select.set_value(&attr(&section, "data-saved"));
                }
                if let Some(select) = find::<HtmlSelectElement>(&section, "[data-zones]") {
                    select.set_value(&zone);
                }
                toast::error(attr(&section, "data-failed"));
            }
        }
    });
}

fn shown(section: &Element, reminder: &Value) {
    let t = use_t("study-reminders");
    let on = reminder["enabled"].as_bool().unwrap_or(false);
    if let Some(switch) = find::<Element>(section, "[data-switch]") {
        set_attr(&switch, "aria-checked", Some(if on { "true" } else { "false" }));
        switch.set_class_name(&crate::ui::history::switch_class(on));
        if let Some(thumb) = switch.first_element_child() {
            thumb.set_class_name(crate::ui::history::thumb_class(on));
        }
    }
    set_attr(section, "data-new", None);
    keep_time(section);
    let zone = reminder["timeZone"].as_str().unwrap_or("UTC");
    set_zone(section, zone);
    for (selector, hidden) in [("[data-zones]", true), ("[data-zone]", false), ("[data-act=zone]", false)] {
        if let Some(element) = find::<Element>(section, selector) {
            set_attr(&element, "hidden", hidden.then_some(""));
        }
    }
    for old in all::<Element>(section, ".st-next, .st-paused") {
        old.remove();
    }
    let html = if reminder["paused"].as_bool() == Some(true) {
        [
            r#"<div class="st-paused"><p>"#,
            &esc(t.s("paused", "Paused because you have not reviewed in two weeks")),
            "</p>",
            &crate::ui::button::html(
                "default",
                "sm",
                Variant::Default.class(Size::Sm),
                "resume",
                &esc(t.s("resume", "Resume")),
            ),
            "</div>",
        ]
        .concat()
    } else if let Some(at) = reminder["nextAt"].as_str() {
        let line = attr(section, "data-line").replace("{{when}}", "\u{1}");
        let time = [r#"<time data-next=""#, &esc(at), r#""></time>"#].concat();
        [r#"<p class="st-next">"#, &esc(&line).replace('\u{1}', &time), "</p>"].concat()
    } else {
        [r#"<p class="st-next">"#, &esc(t.s("off", "Turn on to get a reminder when cards are due.")), "</p>"].concat()
    };
    if let Some(element) = dom::build(&html) {
        let _ = section.append_child(&element);
    }
    local_next(section);
}

// ─── The ranking ────────────────────────────────────────────────────────

struct Ranking {
    body: Element,
    asked: Cell<u32>,
}

fn order(body: &Element) -> String {
    find::<Element>(body, "[role=tab][aria-selected=true]")
        .map_or_else(|| "cards".to_owned(), |t| attr(&t, "data-sort"))
}

/// The ranking for what is typed and chosen, `after` a pause. A newer call wins.
fn search(ranking: Rc<Ranking>, after: Duration) {
    ranking.asked.set(ranking.asked.get() + 1);
    let mine = ranking.asked.get();
    set_timeout(
        move || {
            if ranking.asked.get() != mine {
                return;
            }
            let Some(list) = find::<Element>(&ranking.body, "[data-ranking]") else { return };
            let q = find::<HtmlInputElement>(&ranking.body, "[data-search]").map_or_else(String::new, |i| i.value());
            let path = ["/api/rs/study-market?sort=", &order(&ranking.body), "&q=", &encoded(q.trim())].concat();
            set_attr(&list, "data-loading", Some(""));
            spawn_local(async move {
                // A failed search keeps the decks on screen.
                let fresh = drawn(&path).await;
                if ranking.asked.get() == mine {
                    if let Some(fresh) = fresh {
                        list.set_inner_html(&fresh.inner_html());
                    }
                    set_attr(&list, "data-loading", None);
                }
            });
        },
        after,
    );
}

fn choose(ranking: &Rc<Ranking>, tab: &Element) {
    if attr(tab, "aria-selected") == "true" {
        return;
    }
    for other in all::<Element>(&ranking.body, "[role=tab]") {
        let this = other == *tab;
        set_attr(&other, "aria-selected", Some(if this { "true" } else { "false" }));
        set_attr(&other, "tabindex", (!this).then_some("-1"));
    }
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&attr(tab, "href")));
    }
    search(ranking.clone(), Duration::ZERO);
}

fn browse(body: Element) {
    let ranking = Rc::new(Ranking { body, asked: Cell::new(0) });
    let held = ranking.clone();
    listen(&ranking.body, "input", false, move |_| search(held.clone(), Duration::from_millis(300)));
    let held = ranking.clone();
    listen(&ranking.body, "keydown", false, move |event| {
        let Some(tab) = pressed(&event, "[role=tab]") else { return };
        let tabs = all::<Element>(&held.body, "[role=tab]");
        let Some(at) = tabs.iter().position(|t| *t == tab) else { return };
        let key = event.unchecked_ref::<web_sys::KeyboardEvent>().key();
        let back = document().document_element().is_some_and(|d| attr(&d, "dir") == "rtl");
        let to = match key.as_str() {
            "ArrowRight" | "ArrowLeft" if (key == "ArrowRight") != back => (at + 1) % tabs.len(),
            "ArrowRight" | "ArrowLeft" => (at + tabs.len() - 1) % tabs.len(),
            "Home" => 0,
            "End" => tabs.len() - 1,
            " " => at,
            _ => return,
        };
        event.prevent_default();
        if let Some(tab) = tabs.get(to) {
            dom::focus(tab);
            choose(&held, tab);
        }
    });
    let held = ranking.clone();
    listen(&ranking.body, "click", false, move |event| {
        if let Some(tab) = pressed(&event, "[role=tab]") {
            event.prevent_default();
            event.stop_propagation();
            choose(&held, &tab);
        } else if let Some(button) = pressed(&event, "[data-act=clone]") {
            clone(&held.body, button);
        } else if let Some(button) = pressed(&event, "[data-act=picture]") {
            picture(&button);
        }
    });
}

/// A deck's picture at full size, named by its description (`CardPicture`).
fn picture(button: &Element) {
    let Some(image) = find::<Element>(button, "img") else { return };
    dom::focus(button);
    let html = [
        r#"<h2 data-dialog-title class="t-body break-words" style="padding-inline-end:2.75rem" dir="auto">"#,
        &esc(&attr(&image, "alt")),
        r#"</h2><div class="sm-large">"#,
        &image.outer_html(),
        "</div>",
    ]
    .concat();
    let look = Look { described: false, ..Look::new(dialog::PICTURE) };
    spawn_local(async move {
        let _ = lazy::dialog(look, html, Box::new(|| {})).await;
    });
}

fn clone(body: &Element, button: Element) {
    if attr(body, "data-signed").is_empty() {
        toast::error(attr(body, "data-signin"));
        return;
    }
    if !busy(&button, true) {
        return;
    }
    let path = ["/api/study/decks/", &encoded(&attr(&button, "data-id")), "/clone"].concat();
    let body = body.clone();
    spawn_local(async move {
        match ask("POST", &path, None).await {
            Ok(_) => {
                let added = button.next_element_sibling().map(|t| t.inner_html()).unwrap_or_default();
                if let Some(holder) = button.parent_element() {
                    holder.set_inner_html(&[r#"<span class="sm-added">"#, &added, "</span>"].concat());
                }
                toast::success(attr(&body, "data-added"));
            }
            Err(refusal) => {
                busy(&button, false);
                toast::error(reason(&refusal, &body, "data-failed"));
            }
        }
    });
}

// ─── The year ───────────────────────────────────────────────────────────

/// The year and what is under the reminder again, for `deck` or all of them, in the reader's zone.
fn year(body: Element, deck: String, asked: bool) {
    let part = |name| find::<Element>(&body, name);
    let (Some(year), Some(rest)) = (part("[data-year]"), part("[data-rest]")) else { return };
    let path = ["/api/rs/study-stats?deck=", &encoded(&deck), "&tz=", &encoded(&zone())].concat();
    if asked {
        set_attr(&year, "data-loading", Some(""));
        set_attr(&rest, "data-loading", Some(""));
    }
    spawn_local(async move {
        let fresh = drawn(&path).await;
        // A later choice has its own answer on the way.
        if find::<HtmlSelectElement>(&body, "[data-deck]").is_some_and(|s| s.value() != deck) {
            return;
        }
        let used = document().active_element().is_some_and(|at| year.contains(Some(&at)));
        set_attr(&body, "data-drawn", Some(""));
        if let Some(fresh) = fresh {
            for (name, holder) in [("[data-year]", &year), ("[data-rest]", &rest)] {
                if let Some(new) = find::<Element>(&fresh, name).map(|n| n.inner_html())
                    && new != holder.inner_html()
                {
                    holder.set_inner_html(&new);
                }
            }
        } else if asked {
            let t = use_t("study-stats");
            year.set_inner_html(
                &[
                    r#"<div class="st-empty" role="alert" data-again=""#,
                    &esc(&deck),
                    r#""><h2>"#,
                    &esc(t.s("error-title", "Could not load your statistics")),
                    "</h2>",
                    &crate::ui::button::html(
                        "default",
                        "default",
                        Variant::Default.class(Size::Default),
                        "again",
                        &esc(t.s("retry", "Try again")),
                    ),
                    "</div>",
                ]
                .concat(),
            );
            rest.set_inner_html("");
        }
        set_attr(&year, "data-loading", None);
        set_attr(&rest, "data-loading", None);
        if used && let Some(control) = find::<Element>(&year, "[data-deck], [data-act=again]") {
            dom::focus(&control);
        }
    });
}

fn stats(body: Element) {
    reminder(&body);
    // The server counts days in UTC.
    if zone() != "UTC" {
        let deck = find::<HtmlSelectElement>(&body, "[data-deck]").map_or_else(String::new, |s| s.value());
        year(body.clone(), deck, false);
    }
    let held = body.clone();
    listen(&body, "change", false, move |event| {
        let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        if !select.has_attribute("data-deck") {
            return;
        }
        let chosen = select.value();
        let query = if chosen.is_empty() { String::new() } else { ["?deck=", &encoded(&chosen)].concat() };
        if let Ok(history) = window().history() {
            let at = window().location().pathname().unwrap_or_default();
            let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&[at, query].concat()));
        }
        year(held.clone(), chosen, true);
    });
    let held = body.clone();
    listen(&body, "click", false, move |event| {
        if let Some(line) = pressed(&event, "[data-act=again]").and_then(|b| b.closest("[data-again]").ok().flatten()) {
            year(held.clone(), attr(&line, "data-again"), true);
        } else if pressed(&event, "[data-act=reload]").is_some() {
            let _ = window().location().reload();
        }
    });
}
