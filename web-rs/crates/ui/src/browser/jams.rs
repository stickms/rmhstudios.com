//! What is done on a jam's page beyond entering and rating: a member's team and the feedback on their entry, and a
//! site admin's forms (`pages/{jam_team,jam_admin}.rs`). Part of the arena's browser code (`browser/arena.rs`).

use std::cell::Cell;

use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, HtmlInputElement, HtmlTextAreaElement, KeyboardEvent};

use super::arena::{reread, value};
use super::dom::{all, build, esc, find, set_attr};
use super::{api, lazy, stay};
use crate::calc::jam::{shortlist, theme_key};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

fn encoded(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

fn live(page: &Element) -> Option<Element> {
    find::<Element>(page, ".ar-live")
}

fn jam_path(page: &Element) -> String {
    let slug = live(page).and_then(|l| l.get_attribute("data-slug")).unwrap_or_default();
    ["/api/jams/", &encoded(&slug)].concat()
}

fn me(page: &Element) -> String {
    live(page).and_then(|l| l.get_attribute("data-me")).unwrap_or_default()
}

fn refresh(page: &Element) {
    let page = page.clone();
    spawn_local(async move { reread(&page).await });
}

/// A press the arena hands on. True when it was one of these.
pub fn clicked(page: &Element, act: &str, pressed: &Element) -> bool {
    match act {
        "new-jam" => create(page),
        "edit-jam" => edit(page),
        "edit-shortlist" => edit_shortlist(page),
        "delete-jam" => delete(page),
        "feedback" => feedback(page, pressed),
        "team-accept" => respond(page, pressed, true),
        "team-decline" => respond(page, pressed, false),
        "team-leave" => leave(page, pressed),
        "team-remove" => remove(page, pressed),
        "team-pick" => pick(page, pressed),
        _ => return false,
    }
    true
}

async fn agreed(question: Confirm) -> bool {
    match lazy::confirm(question).await {
        Ok(answer) => answer.await,
        Err(_) => false,
    }
}

// --- the team ---

struct Refused {
    code: String,
    entry: Option<String>,
}

/// The team's endpoints name their refusals by a code, which the sentence is chosen by.
async fn team_call(method: &str, path: &str, body: Option<Value>) -> Result<(), Refused> {
    let lost = |_: JsValue| Refused { code: String::new(), entry: None };
    let init = web_sys::RequestInit::new();
    init.set_method(method);
    if let Some(body) = body {
        let headers = web_sys::Headers::new().map_err(lost)?;
        headers.set("content-type", "application/json").map_err(lost)?;
        init.set_headers(&headers);
        init.set_body(&body.to_string().into());
    }
    let window = leptos::prelude::window();
    let answer = JsFuture::from(window.fetch_with_str_and_init(path, &init)).await.map_err(lost)?;
    let answer: web_sys::Response = answer.unchecked_into();
    if answer.ok() {
        return Ok(());
    }
    let text = JsFuture::from(answer.text().map_err(lost)?).await.map_err(lost)?.as_string().unwrap_or_default();
    let said: Value = serde_json::from_str(&text).unwrap_or_default();
    Err(Refused {
        code: said["code"].as_str().unwrap_or_default().to_owned(),
        entry: said["entry"].as_str().map(str::to_owned),
    })
}

fn refusal(refused: Refused) {
    let t = use_t("jam-teams");
    let words = match refused.code.as_str() {
        "already-on-entry" => {
            let entry = refused.entry.unwrap_or_else(|| t.s("another-entry", "another entry").to_owned());
            t.with("error-on-entry", "You are already on {{entry}}.", &[("entry", &entry)]).into_owned()
        }
        "full" => t.with("error-full", "A team can have at most {{max}} teammates.", &[("max", &3)]).into_owned(),
        "blocked" | "banned" => t.s("error-ineligible", "That member can't be invited.").to_owned(),
        "closed" => t.s("error-closed", "Submissions are closed, so the team can no longer change.").to_owned(),
        "no-invite" | "not-found" => t.s("error-gone", "That invitation is no longer open.").to_owned(),
        _ => t.s("error-generic", "Something went wrong. Try again.").to_owned(),
    };
    toast::error(words);
}

/// The team's section and its address.
fn team_of(page: &Element, within: &Element) -> Option<(Element, String)> {
    let team = within.closest("[data-team]").ok()??;
    let entry = encoded(&team.get_attribute("data-team")?);
    Some((team, [&jam_path(page), "/entries/", &entry, "/team"].concat()))
}

/// One change to a team at a time; what is shown is then read again, refused or not.
fn change(page: &Element, team: &Element, method: &'static str, path: String, body: Option<Value>, done: String) {
    if team.has_attribute("data-busy") {
        return;
    }
    set_attr(team, "data-busy", Some(""));
    let (page, team) = (page.clone(), team.clone());
    spawn_local(async move {
        match team_call(method, &path, body).await {
            Ok(()) => {
                toast::success(done);
            }
            Err(refused) => refusal(refused),
        }
        reread(&page).await;
        set_attr(&team, "data-busy", None);
    });
}

fn respond(page: &Element, pressed: &Element, accept: bool) {
    let Some((team, path)) = team_of(page, pressed) else { return };
    let t = use_t("jam-teams");
    let done = if accept {
        t.s("accepted-announce", "You are now on this team.")
    } else {
        t.s("declined-announce", "Invitation declined.")
    };
    let path = [&path, "/respond"].concat();
    change(page, &team, "POST", path, Some(json!({ "accept": accept })), done.to_owned());
}

fn leave(page: &Element, pressed: &Element) {
    let Some((team, path)) = team_of(page, pressed) else { return };
    let t = use_t("jam-teams");
    let question = Confirm {
        title: t.s("leave-title", "Leave this team?").to_owned(),
        description: Some(
            t.s("leave-body", "You will no longer be credited on this entry. The submitter can add you again.")
                .to_owned(),
        ),
        confirm_label: Some(t.s("leave", "Leave team").to_owned()),
        cancel_label: Some(t.s("stay", "Stay on team").to_owned()),
        ..Confirm::default()
    };
    let path = [&path, "?userId=", &encoded(&me(page))].concat();
    let page = page.clone();
    spawn_local(async move {
        if agreed(question).await {
            let done = use_t("jam-teams").s("left-announce", "You left the team.").to_owned();
            change(&page, &team, "DELETE", path, None, done);
        }
    });
}

fn remove(page: &Element, pressed: &Element) {
    let Some((team, path)) = team_of(page, pressed) else { return };
    let Some(row) = pressed.closest("[data-member]").ok().flatten() else { return };
    let id = row.get_attribute("data-member").unwrap_or_default();
    let name = row.get_attribute("data-name").unwrap_or_default();
    let t = use_t("jam-teams");
    let question = Confirm {
        title: t.with("remove-title", "Remove {{name}}?", &[("name", &name)]).into_owned(),
        description: Some(
            t.s("remove-body", "They are no longer credited on this entry. They are not told.").to_owned(),
        ),
        confirm_label: Some(t.s("remove", "Remove").to_owned()),
        cancel_label: Some(t.s("keep", "Keep").to_owned()),
        danger: true,
    };
    let done = t.with("removed-announce", "{{name}} was removed.", &[("name", &name)]).into_owned();
    let path = [&path, "?userId=", &encoded(&id)].concat();
    let page = page.clone();
    spawn_local(async move {
        if agreed(question).await {
            change(&page, &team, "DELETE", path, None, done);
        }
    });
}

fn pick(page: &Element, option: &Element) {
    let Some((team, path)) = team_of(page, option) else { return };
    let id = option.get_attribute("data-user").unwrap_or_default();
    let name = option.get_attribute("data-name").unwrap_or_default();
    let t = use_t("jam-teams");
    let done = t.with("invited-announce", "Invitation sent to {{name}}.", &[("name", &name)]).into_owned();
    change(page, &team, "POST", path, Some(json!({ "userId": id })), done);
}

thread_local! {
    /// Which keystroke a search was for, so an older answer is dropped.
    static TYPED: Cell<u32> = const { Cell::new(0) };
}

fn show(field: &HtmlInputElement, list: &Element, html: &str) {
    list.set_inner_html(html);
    set_attr(list, "hidden", html.is_empty().then_some(""));
    set_attr(field, "aria-expanded", Some(if html.is_empty() { "false" } else { "true" }));
    if html.is_empty() {
        set_attr(field, "aria-activedescendant", None);
    } else if let Some(first) = find::<Element>(list, "[role=option]") {
        set_attr(field, "aria-activedescendant", Some(&first.id()));
    }
}

/// The members the invite field offers, but not the viewer or those on the team.
pub fn search(page: &Element, field: &Element) {
    let Some(input) = field.dyn_ref::<HtmlInputElement>().cloned() else { return };
    let Some((team, _)) = team_of(page, field) else { return };
    let Some(list) = find::<Element>(&team, "[role=listbox]") else { return };
    let turn = TYPED.get().wrapping_add(1);
    TYPED.set(turn);
    let term = input.value().trim().trim_start_matches('@').to_owned();
    if term.is_empty() {
        return show(&input, &list, "");
    }
    let mut out: Vec<String> =
        all::<Element>(&team, "[data-member]").iter().filter_map(|m| m.get_attribute("data-member")).collect();
    out.push(me(page));
    leptos::prelude::set_timeout(
        move || {
            if TYPED.get() != turn {
                return;
            }
            spawn_local(async move {
                let asked = ["/api/feed/mention-search?q=", &encoded(&term)].concat();
                let found = api::get::<Value>(&asked).await.unwrap_or_default();
                if TYPED.get() != turn {
                    return;
                }
                let users = found["users"].as_array().cloned().unwrap_or_default();
                let base = list.id();
                let options: String = users
                    .iter()
                    .filter_map(|u| {
                        let id = u["id"].as_str()?;
                        if out.iter().any(|o| o == id) {
                            return None;
                        }
                        let handle = u["handle"].as_str();
                        let name = u["name"].as_str().or(handle).unwrap_or_default();
                        Some((id, name, handle, u["image"].as_str()))
                    })
                    .enumerate()
                    .map(|(i, (id, name, handle, image))| {
                        let handle = handle.map(|h| [r#"<span class="ar-note" dir="ltr">@"#, &esc(h), "</span>"].concat());
                        [
                            r#"<li role="presentation"><button type="button" role="option" tabindex="-1" class="ar-option" id=""#,
                            &base,
                            "-",
                            &i.to_string(),
                            r#"" aria-selected=""#,
                            if i == 0 { "true" } else { "false" },
                            r#"" data-act="team-pick" data-user=""#,
                            &esc(id),
                            r#"" data-name=""#,
                            &esc(name),
                            r#"">"#,
                            &crate::avatar::html(image, "", 24, ""),
                            r#"<span class="ar-who" dir="auto">"#,
                            &esc(name),
                            "</span>",
                            &handle.unwrap_or_default(),
                            "</button></li>",
                        ]
                        .concat()
                    })
                    .collect();
                show(&input, &list, &options);
            });
        },
        std::time::Duration::from_millis(150),
    );
}

/// Arrows walk the offered members, Enter takes one, Escape puts them away.
pub fn keyed(page: &Element, event: &Event) {
    let Some(field) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
    if field.name() != "invite" {
        return;
    }
    let Some(key) = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
    let Some((team, _)) = team_of(page, &field) else { return };
    let Some(list) = find::<Element>(&team, "[role=listbox]") else { return };
    if key == "Escape" {
        TYPED.set(TYPED.get().wrapping_add(1));
        return show(&field, &list, "");
    }
    let options = all::<Element>(&list, "[role=option]");
    if options.is_empty() {
        return;
    }
    let at = options.iter().position(|o| o.get_attribute("aria-selected").as_deref() == Some("true")).unwrap_or(0);
    let next = match key.as_str() {
        "ArrowDown" => (at + 1) % options.len(),
        "ArrowUp" => (at + options.len() - 1) % options.len(),
        "Enter" => {
            event.prevent_default();
            return pick(page, &options[at]);
        }
        _ => return,
    };
    event.prevent_default();
    for (i, option) in options.iter().enumerate() {
        set_attr(option, "aria-selected", Some(if i == next { "true" } else { "false" }));
    }
    set_attr(&field, "aria-activedescendant", Some(&options[next].id()));
}

// --- the feedback on an entry ---

fn feedback_row(item: &Value) -> String {
    let t = use_t("jam-feedback");
    let author = &item["author"];
    let name = author["name"]
        .as_str()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .or_else(|| author["handle"].as_str().map(|h| ["@", h].concat()))
        .unwrap_or_else(|| t.s("anonymous-author", "A rater").to_owned());
    let at = js_sys::Date::new(&JsValue::from_str(item["createdAt"].as_str().unwrap_or_default()));
    let date = String::from(at.to_locale_date_string(super::page_locale().code, &js_sys::Object::new()));
    let helpful = item["helpful"].as_bool().unwrap_or(false);
    let label = if helpful { t.s("helpful-on", "Marked helpful") } else { t.s("helpful-off", "Helpful") };
    let id = esc(item["id"].as_str().unwrap_or_default());
    [
        r#"<li class="ar-row ar-row--stack"><p class="ar-bar"><strong dir="auto">"#,
        &esc(&name),
        r#"</strong><span class="ar-note">"#,
        &esc(&date),
        r#"</span></p><p class="ar-words" dir="auto">"#,
        &esc(item["body"].as_str().unwrap_or_default()),
        r#"</p><p class="ar-acts"><button type="button" class="ar-toggle" data-act="helpful" data-id=""#,
        &id,
        r#"" aria-pressed=""#,
        if helpful { "true" } else { "false" },
        r#"">"#,
        &esc(label),
        r#"</button><button type="button" class="ar-toggle" data-act="report" data-id=""#,
        &id,
        r#"">"#,
        &esc(t.s("report", "Report")),
        "</button></p></li>",
    ]
    .concat()
}

async fn fill_feedback(list: Element, path: String) {
    let t = use_t("jam-feedback");
    let words = |w: &str| [r#"<li class="ar-note">"#, &esc(w), "</li>"].concat();
    let html = match api::get::<Value>(&path).await {
        Ok(found) => match found["feedback"].as_array().filter(|f| !f.is_empty()) {
            Some(items) => items.iter().map(feedback_row).collect(),
            None => words(t.s("empty", "No feedback yet.")),
        },
        Err(_) => words(t.s("load-error", "Could not load the feedback.")),
    };
    list.set_inner_html(&html);
}

/// Only the team may read it, which the server holds to.
fn feedback(page: &Element, pressed: &Element) {
    let entry = encoded(&pressed.get_attribute("data-entry").unwrap_or_default());
    let t = use_t("jam-feedback");
    let jam = jam_path(page);
    let path = [&jam, "/entries/", &entry, "/feedback"].concat();
    let html = [
        r#"<div class="ar-dialog"><div class="ar-dialog-head"><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("title", "Feedback for your entry")),
        r#"</h2><p data-dialog-description class="ar-note">"#,
        &esc(t.s("description", "Only your team can read this. Raters can leave their name off.")),
        r#"</p></div><ul class="ar-feedback" aria-busy="true"></ul></div>"#,
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::MD), &html, || {}) else { return };
    let Some(list) = find::<Element>(dialog.content(), ".ar-feedback") else { return };
    spawn_local(fill_feedback(list.clone(), path.clone()));
    dialog.on("click", move |_, event| {
        let Some(pressed) = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest("[data-act]").ok().flatten())
        else {
            return;
        };
        let id = pressed.get_attribute("data-id").unwrap_or_default();
        match pressed.get_attribute("data-act").as_deref() {
            Some("report") => {
                spawn_local(async move {
                    let _ = lazy::report("jam-feedback", id).await;
                });
            }
            Some("helpful") if !pressed.has_attribute("data-busy") => {
                set_attr(&pressed, "data-busy", Some(""));
                let method =
                    if pressed.get_attribute("aria-pressed").as_deref() == Some("true") { "DELETE" } else { "POST" };
                let mark = [&jam, "/feedback/", &encoded(&id), "/helpful"].concat();
                let (list, path) = (list.clone(), path.clone());
                spawn_local(async move {
                    let t = use_t("jam-feedback");
                    if api::act::<Value>(method, &mark).await.is_ok() {
                        toast::success(if method == "POST" {
                            t.s("announce-helpful-on", "Marked as helpful.")
                        } else {
                            t.s("announce-helpful-off", "Helpful flag removed.")
                        });
                    } else {
                        toast::error(t.s("error-generic", "Something went wrong. Try again."));
                    }
                    fill_feedback(list, path).await;
                });
            }
            _ => {}
        }
    });
}

// --- the admin's forms ---

fn open_form(page: &Element, template: &str, size: &'static str) -> Option<(Dialog, Element)> {
    let html = find::<Element>(page, &["template.", template].concat())?.inner_html();
    let dialog = Dialog::open(Look::new(size), &html, || {})?;
    let form = find::<Element>(dialog.content(), "form")?;
    let shown = dialog.clone();
    dialog.on("click", move |content, event| {
        let Some(pressed) = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest("[data-act]").ok().flatten())
        else {
            return;
        };
        match pressed.get_attribute("data-act").as_deref() {
            Some("cancel") => shown.close(),
            Some(act) => theme_act(content, act, &pressed),
            None => {}
        }
    });
    settle_themes(&form);
    Some((dialog, form))
}

fn themes(within: &Element) -> Vec<HtmlInputElement> {
    all::<HtmlInputElement>(within, "[name=theme][data-label]")
}

/// The numbers in the rows' names, and which of their ways are open.
fn settle_themes(within: &Element) {
    let rows = all::<Element>(within, "[data-themes]>li");
    let count = rows.len();
    let full = count >= 12 && themes(within).iter().all(|i| !i.value().trim().is_empty());
    for (i, row) in rows.iter().enumerate() {
        if let Some(input) = find::<Element>(row, "input") {
            let label = input.get_attribute("data-label").unwrap_or_default();
            set_attr(&input, "aria-label", Some(&label.replace("{{n}}", &(i + 1).to_string())));
        }
        for (act, off) in [("theme-up", i == 0), ("theme-down", i + 1 == count), ("theme-drop", count <= 3)] {
            if let Some(button) = find::<Element>(row, &["[data-act=", act, "]"].concat()) {
                set_attr(&button, "disabled", off.then_some(""));
            }
        }
    }
    if let Some(add) = find::<Element>(within, "[data-act=theme-add]") {
        set_attr(&add, "disabled", (count >= 12).then_some(""));
    }
    let listed: Vec<String> = themes(within).iter().map(|i| theme_key(&i.value())).collect();
    for button in all::<Element>(within, "[data-act=theme-suggested]") {
        let text = button.get_attribute("data-text").unwrap_or_default();
        let on = listed.contains(&theme_key(&text));
        set_attr(&button, "disabled", (on || full).then_some(""));
        if let Some(label) = find::<Element>(&button, "[data-slot=button-label]") {
            let s = use_t("jam-suggestions");
            label.set_text_content(Some(if on {
                s.s("on-shortlist", "On the shortlist")
            } else {
                s.s("add-to-shortlist", "Add to shortlist")
            }));
        }
    }
}

/// A new empty row, after the last.
fn add_theme(list: &Element) -> Option<HtmlInputElement> {
    let first = find::<Element>(list, "li")?;
    let row = build(&first.outer_html())?;
    let input = find::<HtmlInputElement>(&row, "input")?;
    let _ = input.set_attribute("value", "");
    input.set_value("");
    list.append_child(&row).ok()?;
    Some(input)
}

fn theme_act(content: &Element, act: &str, pressed: &Element) {
    let Some(list) = find::<Element>(content, "[data-themes]") else { return };
    let row = pressed.closest("[data-themes]>li").ok().flatten();
    match (act, row) {
        ("theme-add", _) => {
            if let Some(input) = add_theme(&list) {
                let _ = input.focus();
            }
        }
        ("theme-up", Some(row)) => {
            if let Some(before) = row.previous_element_sibling() {
                let _ = list.insert_before(&row, Some(&before));
            }
        }
        ("theme-down", Some(row)) => {
            if let Some(after) = row.next_element_sibling() {
                let _ = list.insert_before(&after, Some(&row));
            }
        }
        ("theme-drop", Some(row)) => row.remove(),
        ("theme-suggested", _) => {
            let text = pressed.get_attribute("data-text").unwrap_or_default();
            let blank = themes(content).into_iter().find(|i| i.value().trim().is_empty());
            if let Some(input) = blank.or_else(|| add_theme(&list)) {
                input.set_value(&text);
            }
        }
        _ => return,
    }
    settle_themes(content);
}

/// What the local time in a field is, as the server reads it.
fn iso(local: &str) -> Option<String> {
    let at = js_sys::Date::new(&JsValue::from_str(local));
    (!local.is_empty() && !at.get_time().is_nan()).then(|| String::from(at.to_iso_string()))
}

/// An ISO time as a `datetime-local` value in the reader's zone.
fn local(iso: &str) -> Option<String> {
    let at = js_sys::Date::new(&JsValue::from_str(iso));
    (!at.get_time().is_nan()).then(|| {
        format!(
            "{}-{:02}-{:02}T{:02}:{:02}",
            at.get_full_year(),
            at.get_month() + 1,
            at.get_date(),
            at.get_hours(),
            at.get_minutes()
        )
    })
}

/// A dialog's one request. A refusal leaves the dialog to mend.
fn save(
    shown: &Dialog,
    form: &Element,
    method: &'static str,
    path: String,
    body: Value,
    done: impl FnOnce(&Value) + 'static,
    failed: &'static str,
) {
    if form.has_attribute("data-busy") {
        return;
    }
    set_attr(form, "data-busy", Some(""));
    let submit = find::<Element>(form, "[type=submit]");
    if let Some(submit) = &submit {
        set_attr(submit, "disabled", Some(""));
    }
    let (shown, form) = (shown.clone(), form.clone());
    spawn_local(async move {
        match api::send::<Value>(method, &path, &body).await {
            Ok(answer) => {
                shown.close();
                done(&answer);
            }
            Err(error) => {
                let said = error.message.filter(|m| !m.is_empty());
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
                set_attr(&form, "data-busy", None);
                if let Some(submit) = submit {
                    set_attr(&submit, "disabled", None);
                }
            }
        }
    });
}

fn voting(form: &Element) -> bool {
    find::<HtmlInputElement>(form, "[name=voting]").is_some_and(|b| b.checked())
}

fn create(page: &Element) {
    let Some((dialog, form)) = open_form(page, "ar-tpl-jam", dialog::LG) else { return };
    dialog.on("change", move |content, _| {
        let Some(form) = find::<Element>(content, "form") else { return };
        let on = voting(&form);
        if let Some(block) = find::<Element>(&form, "[data-voting]") {
            set_attr(&block, "hidden", (!on).then_some(""));
        }
        if let Some(plain) = find::<Element>(&form, "[data-plain-theme]") {
            set_attr(&plain, "hidden", on.then_some(""));
            if let Some(input) = find::<Element>(&plain, "input") {
                set_attr(&input, "disabled", on.then_some(""));
            }
        }
    });
    let (page, shown) = (page.clone(), dialog.clone());
    let _ = form;
    dialog.on("input", |content, _| settle_themes(content));
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(form) = find::<Element>(content, "form") else { return };
        let t = use_t("f-competitive");
        let failed = t.s("jam-create-failed", "Could not create the jam");
        let dates = ["startsAt", "submitEndsAt", "ratingEndsAt"].map(|n| iso(&value(&form, n)));
        let [Some(starts), Some(submit), Some(rating)] = dates else {
            toast::error(failed);
            return;
        };
        let candidates: Vec<String> = themes(&form).iter().map(HtmlInputElement::value).collect();
        let on = voting(&form);
        // A voting jam's theme stands in as its first candidate until the vote is counted.
        let theme = if on {
            candidates.first().map(|c| c.trim().to_owned()).unwrap_or_default()
        } else {
            find::<HtmlInputElement>(&form, "[data-plain-theme] input").map(|i| i.value()).unwrap_or_default()
        };
        let mut body = json!({
            "title": value(&form, "title"),
            "description": value(&form, "description"),
            "theme": theme,
            "startsAt": starts,
            "submitEndsAt": submit,
            "ratingEndsAt": rating,
        });
        if on {
            body["themeVoting"] = true.into();
            body["themeCandidates"] = candidates.into();
            if let Some(opens) = iso(&value(&form, "themeOpensAt")) {
                body["themeVoteOpensAt"] = opens.into();
            }
        }
        let page = page.clone();
        let done = move |_: &Value| {
            toast::success(use_t("f-competitive").s("jam-created", "Jam created"));
            refresh(&page);
        };
        save(&shown, &form, "POST", "/api/jams".to_owned(), body, done, failed);
    });
}

fn field_value(field: &Element) -> String {
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else {
        field.dyn_ref::<HtmlTextAreaElement>().map(HtmlTextAreaElement::value).unwrap_or_default()
    }
}

fn edit(page: &Element) {
    let Some((dialog, form)) = open_form(page, "ar-tpl-edit", dialog::MD) else { return };
    for input in all::<HtmlInputElement>(&form, "input[type=datetime-local]") {
        if let Some(at) = input.get_attribute("data-iso").and_then(|iso| local(&iso)) {
            input.set_value(&at);
            if input.has_attribute("data-later") {
                input.set_min(&at);
            }
        }
    }
    for field in all::<Element>(&form, "[name]") {
        set_attr(&field, "data-initial", Some(&field_value(&field)));
    }
    let (page, shown) = (page.clone(), dialog.clone());
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(form) = find::<Element>(content, "form") else { return };
        let t = use_t("jam-editing");
        let mut body = Map::new();
        for field in all::<Element>(&form, "[name]:not([disabled])") {
            let name = field.get_attribute("name").unwrap_or_default();
            let was = field.get_attribute("data-initial").unwrap_or_default();
            let now = field_value(&field);
            let sent = match name.as_str() {
                "title" | "description" => (now.trim() != was).then(|| now.trim().to_owned()),
                "theme" => (!now.trim().is_empty()).then(|| now.trim().to_owned()),
                // An untouched or emptied opening time is left as it is.
                "themeVoteOpensAt" if now.is_empty() => None,
                _ if now == was => None,
                _ => {
                    let Some(at) = iso(&now) else {
                        toast::error(t.s("bad-date", "Enter a valid date and time"));
                        return;
                    };
                    Some(at)
                }
            };
            if let Some(sent) = sent {
                body.insert(name, sent.into());
            }
        }
        if body.is_empty() {
            shown.close();
            return;
        }
        let title = body.get("title").and_then(Value::as_str).map(str::to_owned);
        let path = jam_path(&page);
        let page = page.clone();
        let done = move |_: &Value| {
            toast::success(use_t("jam-editing").s("saved", "Jam updated"));
            if let (Some(title), Some(head)) = (title, find::<Element>(&page, ".ar-title")) {
                head.set_text_content(Some(&title));
            }
            refresh(&page);
        };
        save(&shown, &form, "PATCH", path, body.into(), done, t.s("save-failed", "Could not update the jam"));
    });
}

fn edit_shortlist(page: &Element) {
    let Some((dialog, _)) = open_form(page, "ar-tpl-shortlist", dialog::MD) else { return };
    dialog.on("input", |content, _| {
        if let Some(problem) = find::<Element>(content, "[data-problem]") {
            set_attr(&problem, "hidden", Some(""));
        }
        settle_themes(content);
    });
    let (page, shown) = (page.clone(), dialog.clone());
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(form) = find::<Element>(content, "form") else { return };
        let t = use_t("jam-editing");
        let texts: Vec<String> = themes(&form).iter().map(HtmlInputElement::value).collect();
        let texts = match shortlist(&texts) {
            Ok(texts) => texts,
            Err(problem) => {
                let words = match problem {
                    "count" => t
                        .with("problem-count", "Offer {{min}} to {{max}} themes", &[("min", &3), ("max", &12)])
                        .into_owned(),
                    "empty" => t.s("problem-empty", "A theme cannot be empty").to_owned(),
                    "length" => t
                        .with("problem-length", "A theme can be at most {{max}} characters", &[("max", &120)])
                        .into_owned(),
                    _ => t.s("problem-duplicate", "Each theme must be different").to_owned(),
                };
                if let Some(shown) = find::<Element>(&form, "[data-problem]") {
                    shown.set_text_content(Some(&words));
                    set_attr(&shown, "hidden", None);
                }
                return;
            }
        };
        let page = page.clone();
        let path = [&jam_path(&page), "/theme-candidates"].concat();
        let done = move |_: &Value| {
            toast::success(use_t("jam-editing").s("shortlist-saved", "Shortlist updated"));
            refresh(&page);
        };
        let failed = t.s("shortlist-failed", "Could not update the shortlist");
        save(&shown, &form, "PUT", path, json!({ "candidates": texts }), done, failed);
    });
}

/// Only a jam that has not started, with no entries: the server refuses the rest.
fn delete(page: &Element) {
    let t = use_t("jam-suggestions");
    let question = Confirm {
        title: t.s("delete-title", "Delete this jam?").to_owned(),
        description: Some(
            t.s("delete-desc", "The jam, its shortlist, votes and suggestions are removed. This cannot be undone.")
                .to_owned(),
        ),
        confirm_label: Some(t.s("delete-confirm", "Delete jam").to_owned()),
        danger: true,
        ..Confirm::default()
    };
    let path = jam_path(page);
    spawn_local(async move {
        if !agreed(question).await {
            return;
        }
        match api::act::<Value>("DELETE", &path).await {
            Ok(_) => {
                toast::success(use_t("jam-suggestions").s("deleted", "Jam deleted"));
                stay::go("/jams");
            }
            Err(error) => {
                let said = error.message.filter(|m| !m.is_empty());
                let failed = use_t("jam-suggestions").s("delete-failed", "Could not delete the jam");
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
            }
        }
    });
}
