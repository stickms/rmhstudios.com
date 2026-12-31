//! A community's tabs and the directory's events and spaces in the browser: what a press or a form does, after which
//! the server draws the panel again. It also says the server's moments in the reader's zone and language. Events are
//! `community_tabs_events.rs`.

use std::cell::Cell;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement};

use super::dom::{all, find, focus, set_attr};
use super::{api, community_tabs_events as events, lazy, listen};
use crate::i18n::use_t;
use crate::islands::toast;

const ROOT: &str = "[data-ctabs]";

pub fn attach() {
    let Some(body) = super::dom::body() else { return };
    localize(&body);
    let Ok(Some(root)) = document().query_selector(ROOT) else { return };
    let page = root.clone();
    listen(&root, "click", false, move |event| click(&page, &event));
    let page = root.clone();
    listen(&root, "input", false, move |event| input(&page, &event));
    let page = root.clone();
    listen(&root, "change", false, move |event| change(&page, &event));
    let page = root.clone();
    listen(&root, "keydown", false, move |event| events::suggest_keys(&page, &event.unchecked_into()));
    let page = root.clone();
    listen(&root, "submit", false, move |event| submit(&page, &event));
    // A challenge entry is posted from the composer in this panel.
    let page = root.clone();
    listen(&root, "rmh:posted-here", false, move |event| entered(&page, &event));
    let page = document();
    listen(&page, "keydown", false, |event| shut_menus(&event));
    listen(&page, "click", false, |event| shut_menus(&event));
    prepare(&root);
}

/// What a newly drawn panel needs before it is used.
fn prepare(root: &Element) {
    localize(root);
    for field in all::<HtmlInputElement>(root, "input[data-hours]") {
        let hours: f64 = field.get_attribute("data-hours").and_then(|h| h.parse().ok()).unwrap_or_default();
        field.set_value(&local_input(js_sys::Date::now() + hours * 3_600_000.0));
    }
    events::outward(root);
    if find::<Element>(root, "[data-composer]").is_some() {
        leptos::task::spawn_local(async {
            let _ = lazy::composer_row().await;
        });
    }
}

/// Draws the panel again from the server, keeping what was unfolded and, where it still stands, the focus.
pub async fn refresh(root: &Element) {
    let location = window().location();
    let url = [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat();
    let fresh = super::dom::served(&url).await.and_then(|page| page.query_selector(ROOT).ok().flatten());
    let Some(fresh) = fresh else { return super::stay::go(&url) };
    let open: Vec<String> = all::<Element>(root, "[data-fold]:not([hidden])").iter().map(Element::id).collect();
    let focused = focus_path(root);
    root.set_inner_html(&fresh.inner_html());
    prepare(root);
    for id in open {
        let button = ["[data-for='", &id, "']"].concat();
        if let Some(button) = find::<Element>(root, &button) {
            events::fold(root, &button);
        }
    }
    if let Some(element) = focused.and_then(|path| find::<Element>(root, &path)) {
        focus(&element);
    }
}

/// Where the focused control will be found again.
fn focus_path(root: &Element) -> Option<String> {
    let at = document().active_element().filter(|at| root.contains(Some(at)))?;
    let act = at.get_attribute("data-act")?;
    let mut path = String::new();
    for name in ["data-event", "data-date"] {
        if let Some(value) = at.closest(&["[", name, "]"].concat()).ok().flatten().and_then(|e| e.get_attribute(name)) {
            path += &["[", name, "='", &value, "'] "].concat();
        }
    }
    path += &["[data-act='", &act, "']"].concat();
    for name in ["data-status", "data-entry"] {
        if let Some(value) = at.get_attribute(name) {
            path += &["[", name, "='", &value, "']"].concat();
        }
    }
    Some(path)
}

/// What the server refused, with its words (in the reader's language where the site has them).
pub struct Refusal {
    pub status: u16,
    pub body: Value,
}

impl Refusal {
    pub fn said(&self) -> Option<String> {
        self.body["error"].as_str().map(str::to_owned)
    }

    pub fn code(&self) -> &str {
        self.body["code"].as_str().unwrap_or_default()
    }
}

pub async fn call(method: &str, path: &str, body: Option<Value>) -> Result<Value, Refusal> {
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    let body = body.map(|body| JsValue::from_str(&body.to_string()));
    match api::raw(method, path, body, headers, Some(15_000)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => Err(Refusal { status: answer.status, body: answer.body }),
        Err(_) => Err(Refusal { status: 0, body: Value::Null }),
    }
}

pub fn of_community(root: &Element, rest: &str) -> String {
    ["/api/communities/", &crate::address::segment(&root.get_attribute("data-slug").unwrap_or_default()), rest].concat()
}

/// One press at a time: the button waits for its answer.
pub fn once(root: &Element, button: &Element, method: &'static str, path: String, body: Option<Value>, failed: String) {
    once_then(root, button, method, path, body, failed, None);
}

/// [`once`], saying `done` when it went well.
pub fn once_then(
    root: &Element,
    button: &Element,
    method: &'static str,
    path: String,
    body: Option<Value>,
    failed: String,
    done: Option<String>,
) {
    set_attr(button, "disabled", Some(""));
    let (root, button) = (root.clone(), button.clone());
    leptos::task::spawn_local(async move {
        match call(method, &path, body).await {
            Ok(_) => {
                if let Some(done) = done {
                    toast::success(done);
                }
                refresh(&root).await;
            }
            Err(refusal) => {
                toast::error(refusal.said().unwrap_or(failed));
                set_attr(&button, "disabled", None);
            }
        }
    });
}

fn click(root: &Element, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(button) = target.closest("[data-act]").ok().flatten() else { return };
    let act = button.get_attribute("data-act").unwrap_or_default();
    let t = use_t("f-communities-plus");
    match act.as_str() {
        "vote" => {
            let body = json!({ "entryId": button.get_attribute("data-entry") });
            let failed = t.s("challenge-vote-error", "Couldn't record your vote").to_owned();
            let done = t.s("challenge-voted", "Vote recorded").to_owned();
            let path = of_community(root, "/challenge/vote");
            once_then(root, &button, "POST", path, Some(body), failed, Some(done));
        }
        "challenge-cancel" => {
            let id = button.closest("[data-challenge]").ok().flatten().and_then(|c| c.get_attribute("data-challenge"));
            let path = of_community(root, &["/challenge/", &id.unwrap_or_default()].concat());
            let failed = t.s("challenge-cancel-error", "Couldn't cancel the challenge").to_owned();
            once(root, &button, "DELETE", path, None, failed);
        }
        "census-close" => {
            let id = button.closest("[data-census]").ok().flatten().and_then(|c| c.get_attribute("data-census"));
            let path = of_community(root, &["/census/", &id.unwrap_or_default(), "/close"].concat());
            let failed = t.s("census-close-error", "Couldn't close the census").to_owned();
            once(root, &button, "POST", path, None, failed);
        }
        "census-new" => {
            if let Some(form) = find::<Element>(root, "#census-create") {
                set_attr(&form, "hidden", None);
                if let Some(title) = find::<Element>(&form, "[name=title]") {
                    focus(&title);
                }
                set_attr(&button, "hidden", Some(""));
            }
        }
        "question-add" => question_add(&button),
        "question-remove" => question_remove(&button),
        "more" => more(root, &button),
        _ => events::click(root, &button, &act),
    }
}

/// `CENSUS_MAX_QUESTIONS`.
const MAX_QUESTIONS: usize = 10;

fn question_add(button: &Element) {
    let Some(form) = button.closest("form").ok().flatten() else { return };
    let drafts = all::<Element>(&form, "[data-draft]");
    let Some(last) = drafts.last().filter(|_| drafts.len() < MAX_QUESTIONS) else { return };
    let Some(copy) = last.clone_node_with_deep(true).ok().and_then(|n| n.dyn_into::<Element>().ok()) else { return };
    for field in all::<Element>(&copy, "input, textarea") {
        let _ = js_sys::Reflect::set(&field, &"value".into(), &"".into());
    }
    let _ = last.after_with_node_1(&copy);
    number_questions(&form);
    if let Some(field) = find::<Element>(&copy, "[name=prompt]") {
        focus(&field);
    }
}

fn question_remove(button: &Element) {
    let Some(form) = button.closest("form").ok().flatten() else { return };
    let Some(draft) = button.closest("[data-draft]").ok().flatten() else { return };
    draft.remove();
    number_questions(&form);
    if let Some(add) = find::<Element>(&form, "[data-act=question-add]") {
        focus(&add);
    }
}

fn number_questions(form: &Element) {
    let drafts = all::<Element>(form, "[data-draft]");
    let count = drafts.len();
    for (at, draft) in drafts.into_iter().enumerate() {
        let line = draft.get_attribute("data-line").unwrap_or_default().replace("{{n}}", &(at + 1).to_string());
        if let Some(prompt) = find::<Element>(&draft, "[name=prompt]") {
            set_attr(&prompt, "placeholder", Some(&line));
            set_attr(&prompt, "aria-label", Some(&line));
        }
        if let Some(remove) = find::<Element>(&draft, "[data-act=question-remove]") {
            set_attr(&remove, "hidden", (count == 1).then_some(""));
        }
    }
    if let Some(add) = find::<Element>(form, "[data-act=question-add]") {
        set_attr(&add, "disabled", (count >= MAX_QUESTIONS).then_some(""));
    }
}

/// The next page of the hall of fame.
fn more(root: &Element, button: &Element) {
    let Some(holder) = button.closest("[data-cursor]").ok().flatten() else { return };
    let cursor = holder.get_attribute("data-cursor").unwrap_or_default();
    set_attr(button, "disabled", Some(""));
    let (root, button) = (root.clone(), button.clone());
    leptos::task::spawn_local(async move {
        let path = window().location().pathname().unwrap_or_default();
        let cursor = String::from(js_sys::encode_uri_component(&cursor));
        let page = super::dom::served(&[&path, "?tab=fame&cursor=", &cursor].concat()).await;
        let found = page.and_then(|page| {
            let list = page.query_selector("[data-fame]").ok().flatten()?;
            let next = page.query_selector("[data-cursor]").ok().flatten();
            Some((list, next.and_then(|next| next.get_attribute("data-cursor"))))
        });
        let (Some((list, next)), Some(there)) = (found, find::<Element>(&root, "[data-fame]")) else {
            return set_attr(&button, "disabled", None);
        };
        let _ = there.insert_adjacent_html("beforeend", &list.inner_html());
        match next {
            Some(next) => {
                set_attr(&holder, "data-cursor", Some(&next));
                set_attr(&button, "disabled", None);
            }
            None => holder.remove(),
        }
    });
}

fn value(of: &Element, selector: &str) -> String {
    let found = find::<Element>(of, selector);
    let value = found.and_then(|element| js_sys::Reflect::get(&element, &"value".into()).ok());
    value.and_then(|value| value.as_string()).unwrap_or_default().trim().to_owned()
}

/// Whether the form says enough to be sent.
fn ready(form: &Element) -> bool {
    match form.get_attribute("data-form").as_deref() {
        Some("census-answer") => all::<Element>(form, "[data-question]")
            .iter()
            .all(|question| find::<Element>(question, "input:checked").is_some()),
        Some("challenge-create") => !value(form, "[name=title]").is_empty() && !value(form, "[name=prompt]").is_empty(),
        _ => !value(form, "[name=title]").is_empty(),
    }
}

fn gate(event: &Event) {
    let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(form) = at.closest("form[data-form]").ok().flatten() else { return };
    if let Some(button) = find::<Element>(&form, "button[type=submit]") {
        set_attr(&button, "disabled", (!ready(&form)).then_some(""));
    }
}

fn input(root: &Element, event: &Event) {
    gate(event);
    events::input(root, event);
}

fn change(root: &Element, event: &Event) {
    gate(event);
    events::change(root, event);
}

/// The ISO instant a `datetime-local` field's words mean, here.
pub fn instant(words: &str) -> Option<String> {
    let at = js_sys::Date::new(&words.into());
    (!words.is_empty() && !at.get_time().is_nan()).then(|| String::from(at.to_iso_string()))
}

/// An instant as a `datetime-local` field takes it.
pub fn local_input(ms: f64) -> String {
    let at = js_sys::Date::new(&ms.into());
    let pad = |n: u32| format!("{n:02}");
    [
        at.get_full_year().to_string(),
        "-".into(),
        pad(at.get_month() + 1),
        "-".into(),
        pad(at.get_date()),
        "T".into(),
        pad(at.get_hours()),
        ":".into(),
        pad(at.get_minutes()),
    ]
    .concat()
}

fn submit(root: &Element, event: &Event) {
    let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(kind) = form.get_attribute("data-form") else { return };
    event.prevent_default();
    let Some(button) = find::<Element>(&form, "button[type=submit]") else { return };
    if !ready(&form) || button.has_attribute("disabled") {
        return;
    }
    let t = use_t("f-communities-plus");
    match kind.as_str() {
        "census-answer" => {
            let answers: Vec<Value> = all::<Element>(&form, "[data-question]")
                .iter()
                .map(|question| {
                    let picked: Vec<String> = all::<HtmlInputElement>(question, "input:checked")
                        .iter()
                        .map(HtmlInputElement::value)
                        .collect();
                    json!({ "questionId": question.get_attribute("data-question"), "optionIds": picked })
                })
                .collect();
            let id = form.get_attribute("data-census").unwrap_or_default();
            let path = of_community(root, &["/census/", &id, "/answer"].concat());
            let failed = t.s("census-answer-error", "Couldn't save your answers").to_owned();
            let done = t.s("census-answered-toast", "Thanks for answering").to_owned();
            once_then(root, &button, "POST", path, Some(json!({ "answers": answers })), failed, Some(done));
        }
        "census-create" => {
            let questions: Vec<Value> = all::<Element>(&form, "[data-draft]")
                .iter()
                .map(|draft| {
                    let options = value(draft, "[name=options]");
                    let options: Vec<&str> = options.lines().map(str::trim).filter(|o| !o.is_empty()).collect();
                    json!({
                        "prompt": value(draft, "[name=prompt]"),
                        "kind": value(draft, "[name=kind]"),
                        "options": options,
                    })
                })
                .collect();
            let mut body = json!({ "title": value(&form, "[name=title]"), "questions": questions });
            let description = value(&form, "[name=description]");
            if !description.is_empty() {
                body["description"] = description.into();
            }
            if let Some(at) = instant(&value(&form, "[name=closesAt]")) {
                body["closesAt"] = at.into();
            }
            let failed = t.s("census-create-error", "Couldn't open the census").to_owned();
            once(root, &button, "POST", of_community(root, "/census"), Some(body), failed);
        }
        "challenge-create" => {
            let body = json!({
                "title": value(&form, "[name=title]"),
                "prompt": value(&form, "[name=prompt]"),
                "submitEndsAt": instant(&value(&form, "[name=submitEndsAt]")),
                "voteEndsAt": instant(&value(&form, "[name=voteEndsAt]")),
            });
            let failed = t.s("challenge-create-error", "Couldn't start the challenge").to_owned();
            once(root, &button, "POST", of_community(root, "/challenge"), Some(body), failed);
        }
        "space" => {
            set_attr(&button, "disabled", Some(""));
            let failed = form.get_attribute("data-say-failed").unwrap_or_default();
            let title = value(&form, "[name=title]");
            leptos::task::spawn_local(async move {
                match call("POST", "/api/spaces", Some(json!({ "title": title }))).await {
                    Ok(made) => {
                        let here = window().location().pathname().unwrap_or_default();
                        let id = made["space"]["id"].as_str().unwrap_or_default();
                        // Keeps the address's language.
                        super::stay::go(&here.replace("/communities", &["/spaces/", id].concat()));
                    }
                    Err(refusal) => {
                        toast::error(refusal.said().unwrap_or(failed));
                        set_attr(&button, "disabled", None);
                    }
                }
            });
        }
        _ => {}
    }
}

/// The composer posted an entry: held for review, or in.
fn entered(root: &Element, event: &Event) {
    let detail = event.dyn_ref::<web_sys::CustomEvent>().map(|e| e.detail()).unwrap_or(JsValue::NULL);
    let detail = js_sys::JSON::stringify(&detail).ok().and_then(|text| text.as_string()).unwrap_or_default();
    let detail: Value = serde_json::from_str(&detail).unwrap_or_default();
    let t = use_t("f-communities-plus");
    if detail["held"] == true {
        let said = detail["message"].as_str();
        let words = t.s("post-held", "Your post is being held for review by the community moderators.");
        toast::info(said.unwrap_or(words).to_owned());
    } else {
        toast::success(t.s("challenge-entry-posted", "Entry submitted").to_owned());
    }
    let root = root.clone();
    leptos::task::spawn_local(async move { refresh(&root).await });
}

/// Closes the open calendar and date menus on Escape and on a press outside them.
fn shut_menus(event: &Event) {
    let escape = event.dyn_ref::<web_sys::KeyboardEvent>().map(|key| key.key() == "Escape");
    if escape == Some(false) {
        return;
    }
    let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
    let Some(body) = super::dom::body() else { return };
    for menu in all::<Element>(&body, "details.ct-menu[open]") {
        let inside = target.as_ref().is_some_and(|target| menu.contains(Some(target)));
        // A choice made in the menu closes it too; its own summary toggles it by itself.
        let chosen = target.as_ref().is_some_and(|t| t.closest(".ct-pop > *").ok().flatten().is_some());
        if escape == Some(true) || !inside || chosen {
            let _ = menu.remove_attribute("open");
            if escape == Some(true)
                && inside
                && let Some(summary) = find::<HtmlElement>(&menu, "summary")
            {
                let _ = summary.focus();
            }
        }
    }
}

// ─── Moments ─────────────────────────────────────────────────────────────

fn lang() -> String {
    document().document_element().and_then(|page| page.get_attribute("lang")).unwrap_or_default()
}

fn object(pairs: &[(&str, &str)]) -> js_sys::Object {
    let object = js_sys::Object::new();
    for (name, value) in pairs {
        let _ = js_sys::Reflect::set(&object, &(*name).into(), &(*value).into());
    }
    object
}

/// `new Intl[name](lang, options)[method](…args)`, for the formatters `web-sys` has no types for.
fn formatted(name: &str, options: &[(&str, &str)], args: &[JsValue]) -> Option<String> {
    let intl = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
    let kind: js_sys::Function = js_sys::Reflect::get(&intl, &name.into()).ok()?.dyn_into().ok()?;
    let with = js_sys::Array::of2(&lang().into(), &object(options));
    let format = js_sys::Reflect::construct(&kind, &with).ok()?;
    let method = js_sys::Reflect::get(&format, &"format".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
    let given = args.iter().collect::<js_sys::Array>();
    js_sys::Reflect::apply(&method, &format, &given).ok()?.as_string()
}

/// How a moment of `style` is said (`pages/community_tabs.rs::timed`).
pub fn moment(iso: &str, style: &str, zone: Option<&str>) -> Option<String> {
    let at = js_sys::Date::new(&iso.into());
    if at.get_time().is_nan() {
        return None;
    }
    if style == "ago" {
        let seconds = (at.get_time() - js_sys::Date::now()) / 1000.0;
        let (size, unit) =
            [(31_536_000.0, "year"), (2_592_000.0, "month"), (86_400.0, "day"), (3600.0, "hour"), (60.0, "minute")]
                .into_iter()
                .find(|(size, _)| seconds.abs() >= *size)
                .unwrap_or((1.0, "second"));
        return formatted(
            "RelativeTimeFormat",
            &[("numeric", "auto")],
            &[(seconds / size).round().into(), unit.into()],
        );
    }
    let mut options: Vec<(&str, &str)> = match style {
        "date" => vec![("dateStyle", "medium")],
        "datetime" => vec![("dateStyle", "medium"), ("timeStyle", "short")],
        "day" => vec![("weekday", "short"), ("day", "numeric"), ("month", "short")],
        "daytime" => vec![
            ("weekday", "short"),
            ("day", "numeric"),
            ("month", "short"),
            ("hour", "numeric"),
            ("minute", "2-digit"),
        ],
        _ => vec![
            ("weekday", "short"),
            ("month", "short"),
            ("day", "numeric"),
            ("hour", "numeric"),
            ("minute", "2-digit"),
            ("timeZoneName", "short"),
        ],
    };
    if let Some(zone) = zone {
        options.push(("timeZone", zone));
    }
    formatted("DateTimeFormat", &options, &[at.into()])
}

/// Says the server's UTC moments, lists and waits as the reader writes them.
pub fn localize(root: &Element) {
    for line in all::<Element>(root, "[data-when]") {
        let when = line.get_attribute("data-when").unwrap_or_default();
        let zone = line.get_attribute("data-tz");
        let aria = line.get_attribute("data-aria");
        let mut said = aria.clone().or_else(|| line.get_attribute("data-line")).unwrap_or_default();
        for part in when.split(';') {
            let mut part = part.splitn(3, '|');
            let (Some(name), Some(style), Some(iso)) = (part.next(), part.next(), part.next()) else { continue };
            let Some(words) = moment(iso, style, zone.as_deref()) else { continue };
            said = said.replace(&["{{", name, "}}"].concat(), &words);
        }
        match aria {
            Some(_) => set_attr(&line, "aria-label", Some(&said)),
            None => line.set_text_content(Some(&said)),
        }
    }
    for line in all::<Element>(root, "[data-list]") {
        let names: Vec<String> =
            serde_json::from_str(&line.get_attribute("data-list").unwrap_or_default()).unwrap_or_default();
        let names: js_sys::Array = names.iter().map(|name| JsValue::from_str(name)).collect();
        if let Some(list) = formatted("ListFormat", &[("type", "conjunction")], &[names.into()]) {
            let said = line.get_attribute("data-line").unwrap_or_default().replace("{{others}}", &list);
            line.set_text_content(Some(&said));
        }
    }
    for line in all::<Element>(root, "[data-wait]") {
        let ms: f64 = line.get_attribute("data-wait").and_then(|ms| ms.parse().ok()).unwrap_or_default();
        let (size, unit) = [(86_400_000.0, "day"), (3_600_000.0, "hour"), (60_000.0, "minute")]
            .into_iter()
            .find(|(size, _)| ms >= *size)
            .unwrap_or((1000.0, "second"));
        let options = [("style", "unit"), ("unit", unit), ("unitDisplay", "long")];
        if ms > 0.0
            && let Some(wait) = formatted("NumberFormat", &options, &[(ms / size).round().into()])
        {
            let said = line.get_attribute("data-line").unwrap_or_default().replace("{{wait}}", &wait);
            line.set_text_content(Some(&said));
        }
    }
}

/// A live region that outlasts the panel being drawn again.
pub fn announce(words: &str) {
    thread_local!(static REGION: Cell<bool> = const { Cell::new(false) });
    if !REGION.replace(true) {
        let _ = super::dom::append(r#"<p class="sr-only" role="status" aria-live="polite" data-ct-live></p>"#);
    }
    if let Ok(Some(region)) = document().query_selector("[data-ct-live]") {
        region.set_text_content(Some(words));
    }
}
