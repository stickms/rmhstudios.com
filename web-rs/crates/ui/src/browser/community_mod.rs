//! A community's mod tools in the browser (`ModPanel.tsx`'s panels). The server draws each tool; what is here sends what
//! a moderator does and draws the parts marked `data-live` again, as the server has them then.
//!
//! The member dialogs ([`sanction::dialog`], [`sanction::menu`], [`notes::open`]) are also for the page's list of
//! members, through `lazy.rs`.

mod editors;
pub mod notes;
mod plan;
pub mod sanction;
mod threads;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent};

use super::dom::{self, all, find, focus, set_attr};
use super::{api, field, lazy, listen, page_locale, stay};
use crate::address::segment;
use crate::calc::community_mod::{filled, list};
use crate::i18n::use_t;
use crate::islands::dialog::Dialog;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::history::{switch_class, thumb_class};

/// The open tool.
#[derive(Clone)]
struct Tool {
    root: Element,
    slug: String,
}

impl Tool {
    /// `/api/communities/<slug><rest>`.
    fn api(&self, rest: &str) -> String {
        community(&self.slug, rest)
    }

    fn live(&self, name: &str) -> Option<Element> {
        find(&self.root, &["[data-live='", name, "']"].concat())
    }
}

fn community(slug: &str, rest: &str) -> String {
    ["/api/communities/", &segment(slug), rest].concat()
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-community-mod]") else { return };
    let tool = Tool { slug: root.get_attribute("data-slug").unwrap_or_default(), root: root.clone() };
    arrived(&tool);
    let held = tool.clone();
    listen(&root, "click", false, move |event| click(&held, &event));
    let held = tool.clone();
    listen(&root, "change", false, move |event| change(&held, &event));
    let held = tool.clone();
    listen(&root, "input", false, move |event| typed(&held, &event));
    let held = tool.clone();
    listen(&root, "submit", false, move |event| submitted(&held, &event));
    listen(&root, "keydown", false, points_keys);
    for name in ["focusin", "pointerover"] {
        listen(&root, name, false, reading);
    }
    for name in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
        let held = tool.clone();
        listen(&root, name, false, move |event| editors::drag(&held, &event));
    }
    in_zone(&tool);
}

/// What the browser alone can write into what the server drew.
fn arrived(tool: &Tool) {
    localize(&tool.root);
    for input in all::<Element>(&tool.root, "[data-macros]") {
        set_value(&input, "");
    }
    previews(tool);
}

/* ── Dates, in the reader's own clock ────────────────────────────────────── */

fn date(at: &str, long: bool) -> Option<String> {
    let at = js_sys::Date::new(&at.into());
    if at.get_time().is_nan() {
        return None;
    }
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"dateStyle".into(), &"medium".into());
    if long {
        let _ = js_sys::Reflect::set(&options, &"timeStyle".into(), &"short".into());
    }
    Some(at.to_locale_string(page_locale().code, &options).into())
}

/// The moments, weekdays and long ages of what was drawn.
fn localize(root: &Element) {
    for time in all::<Element>(root, "time[data-at]") {
        let long = time.get_attribute("data-at").as_deref() == Some("datetime");
        if let Some(said) = time.get_attribute("datetime").and_then(|at| date(&at, long)) {
            time.set_text_content(Some(&said));
        }
    }
    for time in all::<Element>(root, "time[data-titled]") {
        if let Some(said) = time.get_attribute("datetime").and_then(|at| date(&at, true)) {
            set_attr(&time, "title", Some(&said));
        }
    }
    name_days(root);
    super::ago::tell();
}

/// The weekdays the server wrote in English.
fn name_days(root: &Element) {
    let code = page_locale().code;
    for day in all::<Element>(root, "[data-dow]") {
        let dow: u32 = day.get_attribute("data-dow").and_then(|d| d.parse().ok()).unwrap_or(0);
        let options = js_sys::Object::new();
        let width = if day.tag_name() == "TH" { "short" } else { "long" };
        let _ = js_sys::Reflect::set(&options, &"weekday".into(), &width.into());
        let _ = js_sys::Reflect::set(&options, &"timeZone".into(), &"UTC".into());
        // 2023-01-01 was a Sunday.
        let at = js_sys::Date::new(&JsValue::from_f64(f64::from(1_672_531_200_u32 + dow * 86_400) * 1000.0));
        day.set_text_content(Some(&String::from(at.to_locale_date_string(code, &options))));
    }
}

/// The reader's time zone, where the browser names one.
fn zone() -> Option<String> {
    let options = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new()).resolved_options();
    field(&options, "timeZone").as_string().filter(|zone| !zone.is_empty())
}

/// The numbers again in the reader's zone, where the server's were in another.
fn in_zone(tool: &Tool) {
    let Some(shown) = tool.live("insights") else { return };
    if shown.has_attribute("data-asked") {
        return;
    }
    let Some(zone) = zone() else { return };
    if shown.get_attribute("data-zone").is_none_or(|drawn| drawn == zone) {
        return;
    }
    let search = window().location().search().unwrap_or_default();
    let url = [&window().location().pathname().unwrap_or_default(), &search, "&tz=", &segment(&zone)].concat();
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&url));
    }
    let tool = tool.clone();
    spawn_local(async move { redraw(&tool).await });
}

/* ── Asking, and drawing again ───────────────────────────────────────────── */

/// A request that was not done.
struct Refused {
    status: u16,
    /// The server's words, in the page's language where it names the refusal.
    words: Option<String>,
    code: String,
}

impl Refused {
    /// The server's words, or `otherwise`.
    fn or(self, otherwise: String) -> String {
        self.words.filter(|words| !words.is_empty()).unwrap_or(otherwise)
    }

    /// The server's words only where it named the refusal (`useRefusalText`).
    fn coded(&self) -> Option<&str> {
        self.words.as_deref().filter(|_| !self.code.is_empty())
    }
}

async fn request(method: &str, path: &str, body: Option<Value>) -> Result<Value, Refused> {
    let lost = || Refused { status: 0, words: None, code: String::new() };
    let body = body.map(|body| JsValue::from_str(&body.to_string()));
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    let answer = api::raw(method, path, body, headers, Some(15_000)).await.map_err(|_| lost())?;
    if answer.ok() {
        return Ok(answer.body);
    }
    let said = |key: &str| answer.body[key].as_str().map(str::to_owned);
    Err(Refused { status: answer.status, words: said("error"), code: said("code").unwrap_or_default() })
}

/// Draws the `data-live` parts again from the page as the server draws it now. What a moderator is typing elsewhere
/// stays.
async fn redraw(tool: &Tool) {
    let location = window().location();
    let path = [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat();
    let Some(page) = dom::served(&path).await else { return };
    let Ok(Some(fresh)) = page.query_selector("[data-community-mod]") else {
        // The page is one React draws now.
        let _ = location.reload();
        return;
    };
    for part in all::<Element>(&tool.root, "[data-live]") {
        let name = part.get_attribute("data-live").unwrap_or_default();
        if let Some(new) = find::<Element>(&fresh, &["[data-live='", &name, "']"].concat()) {
            part.set_outer_html(&new.outer_html());
        }
    }
    arrived(tool);
}

fn value(element: &Element) -> String {
    field(element, "value").as_string().unwrap_or_default()
}

fn set_value(element: &Element, value: &str) {
    let _ = js_sys::Reflect::set(element, &"value".into(), &value.into());
}

fn value_of(root: &Element, selector: &str) -> String {
    find::<Element>(root, selector).map(|element| value(&element)).unwrap_or_default()
}

fn disable(element: &Element, yes: bool) {
    set_attr(element, "disabled", yes.then_some(""));
}

fn checked(switch: &Element) -> bool {
    switch.get_attribute("aria-checked").as_deref() == Some("true")
}

fn turn(switch: &Element, on: bool) {
    set_attr(switch, "aria-checked", Some(if on { "true" } else { "false" }));
    set_attr(switch, "class", Some(&switch_class(on)));
    if let Some(thumb) = switch.first_element_child() {
        set_attr(&thumb, "class", Some(thumb_class(on)));
    }
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}

/// What a button's `data-ask` asks, agreed or not.
async fn agreed(button: &Element) -> bool {
    let question = Confirm {
        title: attr(button, "data-ask"),
        description: button.get_attribute("data-ask-body"),
        confirm_label: button.get_attribute("data-ask-yes"),
        cancel_label: button.get_attribute("data-ask-no"),
        danger: button.has_attribute("data-danger"),
    };
    match lazy::confirm(question).await {
        Ok(answer) => answer.await,
        Err(_) => false,
    }
}

/// A row leaves its list, and the list is drawn again when it was the last. Focus stays in the list.
async fn dropped(tool: &Tool, row: &Element) {
    let list = closest(row, "ul");
    row.remove();
    let Some(list) = list else { return };
    if list.first_element_child().is_none() {
        redraw(tool).await;
    } else if let Some(next) = find::<Element>(&list, "button:not([disabled])") {
        focus(&next);
    }
    if let Some(count) = find::<Element>(&tool.root, "[data-count]:not([data-live])")
        && let Some(n) = count.text_content().and_then(|n| n.trim().parse::<u32>().ok())
    {
        count.set_text_content(Some(&n.saturating_sub(1).to_string()));
    }
}

/* ── Presses ─────────────────────────────────────────────────────────────── */

fn click(tool: &Tool, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(button) = closest(&target, "button, [data-act]") else { return };
    if button.has_attribute("disabled") {
        return;
    }
    let act = attr(&button, "data-act");
    if let Some(switch) = button.get_attribute("data-switch") {
        return switched(tool, &button, &switch);
    }
    let row = closest(&button, "li[data-id]");
    let id = row.as_ref().map(|row| attr(row, "data-id")).unwrap_or_default();
    let tool = tool.clone();
    match (act.as_str(), row) {
        ("approve" | "remove", Some(row)) => decide(tool, row, act == "approve"),
        ("macro-delete", Some(row)) => macro_delete(tool, row),
        ("macro-save-as", Some(row)) => {
            show(&row, "[data-macro-save]", false);
            show(&row, "[data-macro-name]", true);
            if let Some(name) = find::<Element>(&row, "[data-macro-name] input") {
                focus(&name);
            }
        }
        ("macro-save", Some(row)) => macro_save(tool, row, button),
        ("notes" | "all-notes", _) => {
            let Some(holder) = closest(&button, "li[data-member]") else { return };
            let (member, name) = (attr(&holder, "data-member"), attr(&holder, "data-name"));
            let again = tool.clone();
            notes::open(&tool.slug, &member, &name, Box::new(move |_| previews(&again)));
        }
        ("lift", Some(row)) => spawn_local(async move {
            if !agreed(&button).await {
                return;
            }
            match request("DELETE", &tool.api(&["/bans/", &segment(&id)].concat()), None).await {
                Ok(_) => dropped(&tool, &row).await,
                Err(refused) => {
                    let words = use_t("community-bans").s("action-failed", "Could not save that").to_owned();
                    toast::error(refused.coded().map_or(words, str::to_owned));
                }
            }
        }),
        ("admit" | "deny", Some(row)) => spawn_local(async move {
            let buttons = all::<Element>(&row, "button");
            buttons.iter().for_each(|b| disable(b, true));
            let decision = if act == "admit" { "approve" } else { "deny" };
            let path = tool.api(&["/join-requests/", &segment(&id)].concat());
            match request("POST", &path, Some(json!({ "decision": decision }))).await {
                // Somebody else decided it: the row is stale.
                Err(refused) if refused.status != 404 => {
                    buttons.iter().for_each(|b| disable(b, false));
                    let words = tool.live("requests").map(|live| attr(&live, "data-fail")).unwrap_or_default();
                    toast::error(words);
                }
                _ => dropped(&tool, &row).await,
            }
        }),
        ("copy", Some(row)) => {
            let path = find::<Element>(&row, "[data-link]").map(|code| attr(&code, "data-link")).unwrap_or_default();
            let link = [window().location().origin().unwrap_or_default(), path].concat();
            let write = window().navigator().clipboard().write_text(&link);
            let done = attr(&button, "data-done");
            spawn_local(async move {
                if wasm_bindgen_futures::JsFuture::from(write).await.is_ok() {
                    toast::success(done);
                }
            });
        }
        ("revoke", Some(row)) => spawn_local(async move {
            if !agreed(&button).await {
                return;
            }
            match request("DELETE", &tool.api(&["/invites/", &segment(&id)].concat()), None).await {
                Ok(_) => dropped(&tool, &row).await,
                Err(_) => {
                    toast::error(attr(&button, "data-fail"));
                }
            }
        }),
        ("rule-delete", Some(row)) => spawn_local(async move {
            row.remove();
            if request("DELETE", &tool.api(&["/automod/", &segment(&id)].concat()), None).await.is_ok() {
                redraw(&tool).await;
                ready(&tool);
            } else {
                redraw(&tool).await;
            }
        }),
        ("flair-delete", Some(_)) => spawn_local(async move {
            disable(&button, true);
            match request("DELETE", &tool.api(&["/flairs/", &segment(&id)].concat()), None).await {
                Ok(_) => redraw(&tool).await,
                Err(refused) => {
                    disable(&button, false);
                    let words = tool.live("flairs").map(|live| attr(&live, "data-fail")).unwrap_or_default();
                    toast::error(refused.or(words));
                }
            }
        }),
        ("more", _) => more(tool, button),
        ("table", _) => table(&tool, &button),
        ("up" | "down" | "rule-remove" | "rule-add" | "rules-save", _) => editors::rules(&tool, &button, &act),
        ("question-add" | "question-remove" | "option-add" | "option-remove" | "follow" | "onboarding-save", _) => {
            editors::onboarding(&tool, &button, &act)
        }
        ("thread-new", _) => threads::edit(&tool, None),
        ("thread-edit", Some(row)) => threads::edit(&tool, Some(row)),
        ("now" | "pause" | "thread-delete", Some(row)) => threads::act(&tool, row, button, &act),
        ("read-new", _) => plan::open(&tool),
        ("offer" | "offer-cancel", _) => handover(tool, button, act == "offer"),
        _ => {}
    }
}

fn show(root: &Element, selector: &str, yes: bool) {
    if let Some(element) = find::<Element>(root, selector) {
        set_attr(&element, "hidden", (!yes).then_some(""));
    }
}

fn switched(tool: &Tool, switch: &Element, name: &str) {
    let on = !checked(switch);
    turn(switch, on);
    match name {
        // AutoMod's rules are turned at once.
        "rule" => {
            let Some(id) = closest(switch, "li[data-id]").map(|row| attr(&row, "data-id")) else { return };
            let tool = tool.clone();
            spawn_local(async move {
                let path = tool.api(&["/automod/", &segment(&id)].concat());
                if request("PATCH", &path, Some(json!({ "enabled": on }))).await.is_err() {
                    redraw(&tool).await;
                }
            });
        }
        "agreement" => editors::changed(tool),
        "avatar" => ready(tool),
        _ => {}
    }
}

fn decide(tool: Tool, row: Element, approve: bool) {
    spawn_local(async move {
        let buttons = all::<Element>(&row, ".md-acts button");
        buttons.iter().for_each(|b| disable(b, true));
        let mut body = json!({ "decision": if approve { "approve" } else { "remove" } });
        if !approve {
            let message = value_of(&row, "[data-message]");
            if !message.trim().is_empty() {
                body["message"] = message.trim().into();
            }
            let cited = value_of(&row, "[data-cite]");
            if !cited.is_empty() {
                body["ruleId"] = cited.into();
            }
        }
        let path = tool.api(&["/modqueue/", &segment(&attr(&row, "data-id"))].concat());
        match request("POST", &path, Some(body)).await {
            Ok(_) => dropped(&tool, &row).await,
            Err(refused) => {
                buttons.iter().for_each(|b| disable(b, false));
                let words = use_t("f-communities-plus").s("queue-error", "Couldn't update the item");
                toast::error(refused.or(words.to_owned()));
            }
        }
    });
}

fn macro_delete(tool: Tool, row: Element) {
    let Some(select) = find::<Element>(&row, "[data-macros]") else { return };
    let id = value(&select);
    spawn_local(async move {
        if request("DELETE", &tool.api(&["/macros?id=", &segment(&id)].concat()), None).await.is_err() {
            return;
        }
        for option in all::<Element>(&tool.root, "[data-macros] option") {
            if option.get_attribute("value").as_deref() == Some(&id) {
                option.remove();
            }
        }
        show(&row, "[data-act=macro-delete]", false);
    });
}

fn macro_save(tool: Tool, row: Element, button: Element) {
    let title = value_of(&row, "[data-macro-name] input");
    let message = value_of(&row, "[data-message]");
    if title.trim().is_empty() {
        return;
    }
    disable(&button, true);
    spawn_local(async move {
        let answer = request("POST", &tool.api("/macros"), Some(json!({ "title": title, "body": message }))).await;
        disable(&button, false);
        let Ok(saved) = answer else {
            toast::error(use_t("f-safety").s("macro-save-failed", "Couldn't save the macro"));
            return;
        };
        for select in all::<Element>(&tool.root, "[data-macros]") {
            let Ok(option) = document().create_element("option") else { continue };
            set_attr(&option, "value", saved["id"].as_str());
            set_attr(&option, "data-body", saved["body"].as_str());
            option.set_text_content(saved["title"].as_str());
            let _ = select.insert_before(&option, select.first_element_child().and_then(|f| f.next_sibling()).as_ref());
        }
        show(&row, "[data-macro-name]", false);
        if let Some(input) = find::<Element>(&row, "[data-macro-name] input") {
            set_value(&input, "");
        }
    });
}

/// The next rows of the log, after those shown.
fn more(tool: Tool, button: Element) {
    let next = attr(&button, "data-next");
    disable(&button, true);
    spawn_local(async move {
        let page = dom::served(&next).await;
        let fresh = page.and_then(|page| page.query_selector("[data-community-mod]").ok().flatten());
        let (Some(fresh), Some(list)) = (fresh, find::<Element>(&tool.root, "[data-log]")) else {
            disable(&button, false);
            toast::error(use_t("community-modlog").s("load-error", "Couldn't load the moderation log."));
            return;
        };
        for row in all::<Element>(&fresh, "[data-log] > li") {
            let _ = list.append_child(&row);
        }
        localize(&list);
        let holder = closest(&button, "[data-more]");
        match (find::<Element>(&fresh, "[data-act=more]"), holder) {
            (Some(after), _) => {
                let _ = button.replace_with_with_node_1(&after);
                focus(&after);
            }
            (None, Some(holder)) => holder.remove(),
            (None, None) => button.remove(),
        }
    });
}

/* ── The members' line ───────────────────────────────────────────────────── */

fn table(tool: &Tool, button: &Element) {
    let on = button.get_attribute("aria-pressed").as_deref() != Some("true");
    set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    button.set_text_content(Some(&attr(button, if on { "data-chart" } else { "data-table" })));
    show(&tool.root, "[data-chart-drawn]", !on);
    show(&tool.root, "[data-chart-table]", on);
}

/// Says the day under the pointer or the keyboard.
fn reading(event: Event) {
    let Some(point) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if point.tag_name() != "circle" {
        return;
    }
    let Some(line) = closest(&point, "[data-chart-drawn]") else { return };
    if let Some(said) = find::<Element>(&line, "[data-reading]") {
        said.set_text_content(point.get_attribute("aria-label").as_deref());
    }
}

/// One tab stop, and the arrows move along the days.
fn points_keys(event: Event) {
    let Some(point) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if point.tag_name() != "circle" {
        return;
    }
    let Some(svg) = closest(&point, "svg") else { return };
    let points = all::<Element>(&svg, "circle");
    let Some(at) = points.iter().position(|p| *p == point) else { return };
    let last = points.len() - 1;
    let to = match event.unchecked_ref::<KeyboardEvent>().key().as_str() {
        "ArrowLeft" | "ArrowUp" => at.saturating_sub(1),
        "ArrowRight" | "ArrowDown" => (at + 1).min(last),
        "Home" => 0,
        "End" => last,
        _ => return,
    };
    event.prevent_default();
    set_attr(&point, "tabindex", Some("-1"));
    set_attr(&points[to], "tabindex", Some("0"));
    let _ = field(&points[to], "focus").dyn_into::<js_sys::Function>().map(|f| f.call0(&points[to]));
}

/* ── Choices, typing and forms ───────────────────────────────────────────── */

fn change(tool: &Tool, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let has = |name: &str| target.has_attribute(name);
    if has("data-actor") {
        let actor = value(&target);
        let mut url = attr(&target, "data-base");
        if !actor.is_empty() {
            url = [&url, "&actor=", &segment(&actor)].concat();
        }
        stay::go(&[&url, "#mod"].concat());
    } else if has("data-range") {
        let mut url = [&attr(&target, "data-base"), "&range=", &value(&target)].concat();
        if let Some(zone) = zone() {
            url = [&url, "&tz=", &segment(&zone)].concat();
        }
        stay::go(&[&url, "#mod"].concat());
    } else if has("data-macros") {
        let Some(row) = closest(&target, "li") else { return };
        let id = value(&target);
        show(&row, "[data-act=macro-delete]", !id.is_empty());
        let body = all::<Element>(&target, "option")
            .into_iter()
            .find(|option| !id.is_empty() && option.get_attribute("value").as_deref() == Some(&id))
            .and_then(|option| option.get_attribute("data-body"));
        let (Some(body), Some(around), Some(message)) =
            (body, closest(&target, ".md-macro"), find::<Element>(&row, "[data-message]"))
        else {
            return;
        };
        set_value(&message, &filled(&body, &attr(&around, "data-user"), &attr(&around, "data-reason")));
        show(&row, "[data-macro-save]", true);
    } else if has("data-to") {
        if let Some(offer) = find::<Element>(&tool.root, "[data-act=offer]") {
            disable(&offer, value(&target).is_empty());
        }
    } else if target.get_attribute("name").as_deref() == Some("level") {
        let level = value(&target);
        let days = level == "account_age";
        show(&tool.root, "[data-value]", days || level == "member_age");
        show(&tool.root, "[data-days]", days);
        show(&tool.root, "[data-minutes]", !days);
        if let Some(input) = find::<Element>(&tool.root, "[name=value]") {
            set_attr(&input, "max", Some(if days { "365" } else { "43200" }));
        }
    } else {
        ready(tool);
    }
}

fn typed(tool: &Tool, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if target.has_attribute("data-message") {
        let Some(row) = closest(&target, "li") else { return };
        let written = !value(&target).trim().is_empty();
        let naming = find::<HtmlElement>(&row, "[data-macro-name]").is_some_and(|e| !e.hidden());
        show(&row, "[data-macro-save]", written && !naming);
        if !written {
            show(&row, "[data-macro-name]", false);
        }
    } else if target.get_attribute("name").as_deref() == Some("uses") {
        let digits: String = value(&target).chars().filter(char::is_ascii_digit).collect();
        let clamped = match digits.parse::<u32>() {
            Ok(n) if n > 1000 => "1000".to_owned(),
            _ => digits,
        };
        set_value(&target, &clamped);
    } else if closest(&target, "[data-rules]").is_some() {
        editors::changed(tool);
    } else if closest(&target, "[data-onboarding]").is_some() {
        editors::onboarding_ready(tool);
    } else {
        ready(tool);
    }
}

/// The automod form as the server wants its conditions.
fn conditions(form: &Element) -> Value {
    let mut conditions = serde_json::Map::new();
    let age = value_of(form, "[name=age]").parse::<f64>().unwrap_or(0.0);
    if age >= 1.0 {
        conditions.insert("accountAgeLtDays".into(), (age.floor() as u32).into());
    }
    for (name, key) in [("keywords", "keywords"), ("domains", "linkDomains")] {
        let raw = value_of(form, &["[name=", name, "]"].concat());
        let items = list(&raw);
        if !items.is_empty() {
            conditions.insert(key.into(), items.into());
        }
    }
    let kinds: Vec<String> = all::<HtmlInputElement>(form, "[name=kind]")
        .into_iter()
        .filter(HtmlInputElement::checked)
        .map(|input| input.value())
        .collect();
    if !kinds.is_empty() {
        conditions.insert("postKinds".into(), kinds.into());
    }
    if find::<Element>(form, "[data-switch=avatar]").is_some_and(|s| checked(&s)) {
        conditions.insert("noAvatar".into(), true.into());
    }
    Value::Object(conditions)
}

/// Which forms can be sent.
fn ready(tool: &Tool) {
    if let Some(form) = find::<Element>(&tool.root, "[data-form=automod]")
        && let Some(send) = find::<Element>(&form, "button[type=submit]")
    {
        let count = find::<Element>(&form, "[data-count]").map(|c| attr(&c, "data-count"));
        let full = count.and_then(|c| c.parse::<u32>().ok()) >= attr(&form, "data-max").parse::<u32>().ok();
        let named = !value_of(&form, "[name=name]").trim().is_empty();
        disable(&send, !named || full || conditions(&form).as_object().is_none_or(serde_json::Map::is_empty));
    }
    if let Some(form) = find::<Element>(&tool.root, "[data-form=flair]")
        && let Some(send) = find::<Element>(&form, "button[type=submit]")
    {
        let name = value_of(&form, "[name=name]");
        disable(&send, name.trim().is_empty());
        for sample in all::<Element>(&form, "[data-sample]") {
            let label = attr(&sample, "data-sample");
            sample.set_text_content(Some(if name.trim().is_empty() { &label } else { name.trim() }));
        }
    }
}

fn submitted(tool: &Tool, event: &Event) {
    let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(kind) = form.get_attribute("data-form") else { return };
    event.prevent_default();
    let send = find::<Element>(&form, "button[type=submit]");
    if send.as_ref().is_some_and(|b| b.has_attribute("disabled")) {
        return;
    }
    let (method, path, body) = match kind.as_str() {
        "invite" => {
            let uses = value_of(&form, "[name=uses]").parse::<u32>().ok().filter(|n| *n > 0).map(|n| n.min(1000));
            let days = value_of(&form, "[name=expiry]").parse::<u32>().ok();
            ("POST", "/invites", json!({ "maxUses": uses, "expiresInDays": days }))
        }
        "automod" => (
            "POST",
            "/automod",
            json!({
                "name": value_of(&form, "[name=name]"),
                "enabled": true,
                "appliesTo": value_of(&form, "[name=applies]"),
                "action": value_of(&form, "[name=action]"),
                "conditions": conditions(&form),
            }),
        ),
        "flair" => {
            let colour = all::<HtmlInputElement>(&form, "[name=color]")
                .into_iter()
                .find(HtmlInputElement::checked)
                .map_or_else(|| "accent".to_owned(), |input| input.value());
            ("POST", "/flairs", json!({ "name": value_of(&form, "[name=name]"), "color": colour }))
        }
        "settings" => {
            let level = value_of(&form, "[name=level]");
            let timed = level == "account_age" || level == "member_age";
            let value = if timed { value_of(&form, "[name=value]").parse::<i64>().unwrap_or(1).max(1) } else { 0 };
            let threshold = value_of(&form, "[name=threshold]").parse::<i64>().unwrap_or(5).clamp(1, 100);
            let on = |name: &str| {
                find::<Element>(&form, &["[data-switch=", name, "]"].concat()).is_some_and(|s| checked(&s))
            };
            (
                "PATCH",
                "/settings",
                json!({
                    "verificationLevel": level,
                    "verificationValue": value,
                    "flairRequired": on("flairRequired"),
                    "publicModLog": on("publicModLog"),
                    "requireImageAlt": on("requireImageAlt"),
                    "starThreshold": threshold,
                }),
            )
        }
        "sisters" => {
            let slugs: Vec<String> = all::<HtmlInputElement>(&form, "[name=slug]")
                .into_iter()
                .map(|input| input.value().trim().to_lowercase())
                .filter(|slug| !slug.is_empty())
                .collect();
            ("PUT", "/sisters", json!({ "slugs": slugs }))
        }
        _ => return,
    };
    if let Some(send) = &send {
        disable(send, true);
    }
    let (tool, path) = (tool.clone(), tool.api(path));
    spawn_local(async move {
        let answer = request(method, &path, Some(body)).await;
        if let Some(send) = &send {
            disable(send, false);
        }
        match answer {
            Ok(_) => {
                if let Some(words) = form.get_attribute("data-saved") {
                    toast::success(words);
                }
                match kind.as_str() {
                    "automod" => {
                        for input in all::<Element>(&form, "input:not([type=checkbox]), textarea") {
                            set_value(&input, "");
                        }
                        for input in all::<HtmlInputElement>(&form, "[name=kind]") {
                            input.set_checked(false);
                        }
                        if let Some(switch) = find::<Element>(&form, "[data-switch=avatar]") {
                            turn(&switch, false);
                        }
                    }
                    "flair" => {
                        if let Some(name) = find::<Element>(&form, "[name=name]") {
                            set_value(&name, "");
                        }
                    }
                    _ => {}
                }
                // The other forms show what was just sent.
                if matches!(kind.as_str(), "invite" | "automod" | "flair") {
                    redraw(&tool).await;
                    ready(&tool);
                }
            }
            Err(refused) => {
                toast::error(refused.or(attr(&form, "data-fail")));
            }
        }
    });
}

fn handover(tool: Tool, button: Element, offering: bool) {
    let Some(section) = find::<Element>(&tool.root, "[data-handover]") else { return };
    spawn_local(async move {
        let mut body = None;
        if offering {
            let Some(select) = find::<Element>(&section, "[data-to]") else { return };
            let to = value(&select);
            if to.is_empty() {
                return;
            }
            let name = all::<Element>(&select, "option")
                .into_iter()
                .find(|o| o.get_attribute("value").as_deref() == Some(&to))
                .and_then(|o| o.text_content())
                .unwrap_or_default();
            let ask = attr(&button, "data-ask");
            set_attr(&button, "data-ask", Some(&ask.replace("{{name}}", name.trim())));
            let yes = agreed(&button).await;
            set_attr(&button, "data-ask", Some(&ask));
            if !yes {
                return;
            }
            body = Some(json!({ "toId": to }));
        }
        disable(&button, true);
        let method = if offering { "POST" } else { "DELETE" };
        match request(method, &tool.api("/handover"), body).await {
            Ok(_) => {
                toast::success(attr(&button, "data-done"));
            }
            Err(refused) => {
                disable(&button, false);
                let words = match refused.code.as_str() {
                    "pending-exists" => "data-pending",
                    "not-moderator" | "recipient-banned" | "blocked" => "data-recipient",
                    _ => "data-fail",
                };
                toast::error(attr(&section, words));
            }
        }
        redraw(&tool).await;
    });
}

/* ── The latest notes about a member, in the queue ───────────────────────── */

fn previews(tool: &Tool) {
    let mut members: Vec<String> =
        all::<Element>(&tool.root, "[data-notes]").iter().map(|e| attr(e, "data-notes")).collect();
    members.sort();
    members.dedup();
    for member in members {
        let tool = tool.clone();
        spawn_local(async move {
            // A preview is a convenience: a failed read shows nothing.
            let Ok(found) = api::get::<notes::Notes>(&tool.api(&["/notes/", &segment(&member)].concat())).await else {
                return;
            };
            let html = notes::preview(&found.notes);
            for holder in all::<Element>(&tool.root, "[data-notes]") {
                if attr(&holder, "data-notes") == member {
                    holder.set_inner_html(&html);
                }
            }
        });
    }
}

/// A dialog of the shared kit, drawn here.
async fn opened(look: &'static str, html: String) -> Option<Dialog> {
    lazy::dialog(crate::islands::dialog::Look::new(look), html, Box::new(|| {})).await.ok().flatten()
}
