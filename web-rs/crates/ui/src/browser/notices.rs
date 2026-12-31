//! The notifications tape: read on opening, torn off a row at a time, filtered, carried on, dismissed with a way back,
//! and pushed to this device. The server draws every row; a change of view asks it again.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Function, Object, Reflect, Uint8Array};
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, HtmlElement};

use super::dom::{all, find, focus, set_attr};
use super::{api, document, inbox, listen, window};
use crate::address::segment;
use crate::islands::toast::{self, Kind, Toast};

/// How long a dismissed row can be taken back.
const UNDO_MS: i32 = 8_000;
/// How many ids one request may name (`MAX_NOTIFICATION_BATCH`).
const BATCH: usize = 100;

#[derive(Default)]
struct Tape {
    filter: String,
    only: bool,
    /// What was unread when the page opened: the Unread view keeps showing it.
    kept: Vec<String>,
    /// Hidden rows not yet told to the server.
    dismissing: Vec<Vec<String>>,
}

type State = Rc<RefCell<Tape>>;

struct Page {
    root: Element,
    body: Element,
    words: Element,
    state: State,
}

pub fn attach() {
    let Some(root) = document().query_selector(".tape-page").ok().flatten() else { return };
    let (Some(body), Some(template)) = (find::<Element>(&root, ".tape-body"), find::<Element>(&root, ".tape-words"))
    else {
        return;
    };
    let template: web_sys::HtmlTemplateElement = template.unchecked_into();
    let Some(words) = template.content().first_element_child() else { return };
    let page = Rc::new(Page { root: root.clone(), body, words, state: State::default() });
    localise(&page);
    // A visitor's page has no controls.
    if find::<Element>(&root, ".tape-head").is_none() {
        return;
    }
    {
        let mut tape = page.state.borrow_mut();
        let query = window().location().search().unwrap_or_default();
        let query = web_sys::UrlSearchParams::new_with_str(&query).ok();
        tape.filter = query.as_ref().and_then(|q| q.get("filter")).unwrap_or_else(|| "all".into());
        tape.only = query.is_some_and(|q| q.get("unread").as_deref() == Some("true"));
    }
    show_controls(&page);
    opened(&page);
    let held = page.clone();
    listen(&root, "click", false, move |event| clicked(&held, &event));
    let held = page.clone();
    listen(&window(), "pagehide", false, move |_| flush(&held));
    push_ready(page);
}

impl Page {
    fn word(&self, name: &str) -> String {
        self.words.get_attribute(name).unwrap_or_default()
    }

    fn status(&self, text: &str) {
        if let Some(status) = find::<Element>(&self.root, ".tape-status") {
            status.set_text_content(Some(text));
        }
    }
}

fn ids_of(row: &Element) -> Vec<String> {
    row.get_attribute("data-ids").unwrap_or_default().split(',').filter(|i| !i.is_empty()).map(str::to_owned).collect()
}

/// Marks the unread rows read on the server. They keep their new look until the reader tears them off.
fn opened(page: &Rc<Page>) {
    let fresh: Vec<Element> = all(&page.body, ".notice[data-read='false']");
    let ids: Vec<String> = fresh.iter().flat_map(ids_of).collect();
    if ids.is_empty() {
        return;
    }
    page.state.borrow_mut().kept.extend(ids.iter().cloned());
    for row in fresh {
        set_read(page, &row, true);
    }
    let held = page.clone();
    spawn_local(async move {
        // Asked before they are read: there may be more new than this page holds.
        let all = json!({ "want": ["notifications"] });
        if let Ok(pulse) = api::send::<Value>("POST", "/api/pulse", &all).await
            && let Some(unread) = pulse["notifications"].as_u64()
        {
            count(&held, |shown| shown.max(u32::try_from(unread).unwrap_or(u32::MAX)));
        }
        if send_read(&ids, true).await {
            inbox::pulse();
        }
    });
}

async fn send_read(ids: &[String], read: bool) -> bool {
    for chunk in ids.chunks(BATCH) {
        let body = json!({ "ids": chunk, "read": read });
        if api::send::<Value>("POST", "/api/notifications/read", &body).await.is_err() {
            return false;
        }
    }
    true
}

fn set_read(page: &Page, row: &Element, read: bool) {
    set_attr(row, "data-read", Some(if read { "true" } else { "false" }));
    let Some(button) = find::<Element>(row, "[data-notice='read']") else { return };
    let label = page.word(if read { "data-unread" } else { "data-read" });
    let summary = button.get_attribute("aria-label").unwrap_or_default();
    let summary = summary.split_once(": ").map_or("", |(_, rest)| rest);
    set_attr(&button, "title", Some(&label));
    set_attr(&button, "aria-label", Some(&[&label, ": ", summary].concat()));
}

fn count(page: &Page, to: impl Fn(u32) -> u32) {
    let Some(reel) = find::<Element>(&page.root, ".tape-reel__count") else { return };
    let now = reel.text_content().and_then(|n| n.parse().ok()).unwrap_or(0);
    let next = to(now);
    reel.set_text_content(Some(&next.to_string()));
    if let Some(reel) = find::<Element>(&page.root, ".tape-reel") {
        set_attr(&reel, "data-none", (next == 0).then_some(""));
    }
}

fn clicked(page: &Rc<Page>, event: &Event) {
    let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if let Ok(Some(chip)) = at.closest("[data-filter]") {
        page.state.borrow_mut().filter = chip.get_attribute("data-filter").unwrap_or_default();
        show_controls(page);
        return redraw(page.clone(), None);
    }
    if at.closest("[data-only]").is_ok_and(|found| found.is_some()) {
        let only = !page.state.borrow().only;
        page.state.borrow_mut().only = only;
        show_controls(page);
        return redraw(page.clone(), None);
    }
    let Ok(Some(button)) = at.closest("[data-notice]") else { return };
    let row = button.closest(".notice").ok().flatten();
    match (button.get_attribute("data-notice").unwrap_or_default().as_str(), row) {
        ("all", _) => mark_all(page.clone()),
        ("more", _) => {
            let next = find::<Element>(&page.body, ".tape-days").and_then(|d| d.get_attribute("data-next"));
            set_attr(&button, "disabled", Some(""));
            redraw(page.clone(), next);
        }
        ("push", _) => push_toggle(page.clone(), button),
        ("again", _) => redraw(page.clone(), None),
        ("read", Some(row)) => mark(page.clone(), row),
        ("dismiss", Some(row)) => dismiss(page, row),
        ("later", Some(row)) => later(&row),
        _ => {}
    }
}

fn show_controls(page: &Page) {
    let tape = page.state.borrow();
    for chip in all::<Element>(&page.root, "[data-filter]") {
        let on = chip.get_attribute("data-filter").as_deref() == Some(&tape.filter);
        set_attr(&chip, "aria-pressed", Some(if on { "true" } else { "false" }));
    }
    if let Some(only) = find::<Element>(&page.root, "[data-only]") {
        set_attr(&only, "aria-pressed", Some(if tape.only { "true" } else { "false" }));
    }
    if let Some(all) = find::<Element>(&page.root, "[data-notice='all']") {
        label(&all, &page.word(if tape.filter == "all" { "data-mark-all" } else { "data-mark-these" }));
    }
}

/// A button of the kit holds its words one deep.
fn label(button: &Element, words: &str) {
    let holder = find::<Element>(button, "[data-slot='button-content'] > span").unwrap_or_else(|| button.clone());
    holder.set_text_content(Some(words));
}

/// Asks for the view again, or with `cursor` for what comes after it.
fn redraw(page: Rc<Page>, cursor: Option<String>) {
    let (path, address) = {
        let tape = page.state.borrow();
        let mut view = String::from("/messages?tab=notifications");
        let mut path = String::from("/api/rs/inbox?tab=notifications");
        if tape.filter != "all" {
            view += &["&filter=", &tape.filter].concat();
        }
        path += &["&filter=", &tape.filter].concat();
        if tape.only {
            view += "&unread=true";
            path += "&unread=true";
            if !tape.kept.is_empty() {
                let kept = &tape.kept[..tape.kept.len().min(BATCH)];
                path += &["&unreadIds=", &segment(&kept.join(","))].concat();
            }
        }
        if let Some(cursor) = &cursor {
            path += &["&cursor=", &segment(cursor)].concat();
        }
        (path, view)
    };
    if cursor.is_none()
        && let Ok(history) = window().history()
    {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&address));
    }
    set_attr(&page.body, "aria-busy", Some("true"));
    spawn_local(async move {
        let asked = api::part(&path).await;
        set_attr(&page.body, "aria-busy", None);
        let holder = asked.ok().and_then(|html| {
            let holder = document().create_element("div").ok()?;
            holder.set_inner_html(&html);
            find::<Element>(&holder, ".tape-days")
        });
        let Some(days) = holder else {
            if let Some(more) = find::<Element>(&page.body, "[data-notice='more']") {
                set_attr(&more, "disabled", None);
                toast::error(page.word("data-load-failed"));
            } else {
                failed(&page);
            }
            return;
        };
        if cursor.is_some() {
            carry_on(&page, &days);
        } else {
            page.body.set_inner_html("");
            let _ = page.body.append_child(&days);
        }
        localise(&page);
        // Rows already dismissed stay gone.
        let gone: Vec<String> = page.state.borrow().dismissing.iter().flatten().cloned().collect();
        for row in all::<Element>(&page.body, ".notice") {
            if ids_of(&row).iter().any(|id| gone.contains(id)) {
                set_attr(&row, "hidden", Some(""));
            }
        }
        let shown = all::<Element>(&page.body, ".notice").iter().map(|row| ids_of(row).len()).sum::<usize>();
        let word = page.word(if shown == 1 { "data-shown-one" } else { "data-shown-other" });
        page.status(&word.replace("{{count}}", &shown.to_string()));
        opened(&page);
    });
}

fn failed(page: &Page) {
    let Ok(note) = document().create_element("div") else { return };
    note.set_class_name("tape-note");
    let title = page.word("data-view-failed");
    note.set_inner_html(
        "<p class=\"t-heading\"></p><button type=\"button\" class=\"tape-again\" data-notice=\"again\"></button>",
    );
    if let Some(p) = find::<Element>(&note, "p") {
        p.set_text_content(Some(&title));
    }
    if let Some(button) = find::<Element>(&note, "button") {
        button.set_text_content(Some(&page.word("data-retry")));
    }
    page.body.set_inner_html("");
    let _ = page.body.append_child(&note);
}

/// Adds a further page's rows: a like of something already on the tape joins its row, and a day already headed gains
/// rows under the same head.
fn carry_on(page: &Page, days: &Element) {
    let Some(here) = find::<Element>(&page.body, ".tape-days") else { return };
    let Some(sections) = find::<Element>(&here, ".tape-sections") else { return };
    for row in all::<Element>(days, ".notice") {
        let group = row.get_attribute("data-group").unwrap_or_default();
        let same = all::<Element>(&sections, ".notice").into_iter().find(|other| {
            !group.starts_with("single:") && other.get_attribute("data-group").as_deref() == Some(&group)
        });
        if let Some(same) = same {
            let mut ids = ids_of(&same);
            ids.extend(ids_of(&row));
            set_attr(&same, "data-ids", Some(&ids.join(",")));
            let others = ids.len() - 1;
            let word = page.word(if others == 1 { "data-grouped-one" } else { "data-grouped-other" });
            let who = word
                .replace("{{count}}", &others.to_string())
                .replace("{{name}}", &same.get_attribute("data-who").unwrap_or_default());
            if let Some(name) = find::<Element>(&same, ".notice-who") {
                name.set_text_content(Some(&who));
            }
            if row.get_attribute("data-read").as_deref() == Some("false") {
                set_read(page, &same, false);
                set_attr(&same, "data-new", Some(""));
            }
            row.remove();
        }
    }
    for section in all::<Element>(days, ".tape-day") {
        if find::<Element>(&section, ".notice").is_some() {
            let _ = sections.append_child(&section);
        }
    }
    let order: Vec<String> = [&here, days].iter().filter_map(|d| d.get_attribute("data-order")).collect();
    set_attr(&here, "data-order", Some(&order.join(",")));
    set_attr(&here, "data-next", days.get_attribute("data-next").as_deref());
    if let (Some(old), Some(new)) = (find::<Element>(&here, ".tape-more"), find::<Element>(days, ".tape-more")) {
        let _ = old.replace_with_with_node_1(&new);
    }
}

/// `Date.prototype.<method>(language, options)`.
fn said(date: &js_sys::Date, method: &str, options: &[(&str, &str)]) -> String {
    let wanted = Object::new();
    for (name, value) in options {
        let _ = Reflect::set(&wanted, &(*name).into(), &(*value).into());
    }
    let language = document().document_element().and_then(|e| e.get_attribute("lang")).unwrap_or_else(|| "en".into());
    Reflect::get(date, &method.into())
        .ok()
        .and_then(|f| f.dyn_into::<Function>().ok()?.call2(date, &language.into(), &wanted).ok()?.as_string())
        .unwrap_or_default()
}

fn midnight(of: &js_sys::Date) -> f64 {
    let day = js_sys::Date::new(&of.get_time().into());
    day.set_hours(0);
    day.set_minutes(0);
    day.set_seconds(0);
    day.set_milliseconds(0);
    day.get_time()
}

/// Times in the reader's own, and the rows under the reader's own days.
fn localise(page: &Page) {
    for time in all::<Element>(&page.body, "time[data-clock], time[data-instant]") {
        let Some(at) = time.get_attribute("datetime") else { continue };
        let at = js_sys::Date::new(&at.into());
        let options: &[(&str, &str)] = if time.has_attribute("data-clock") {
            &[("hour", "numeric"), ("minute", "2-digit")]
        } else {
            &[("month", "long"), ("day", "numeric"), ("hour", "2-digit"), ("minute", "2-digit")]
        };
        time.set_text_content(Some(&said(&at, "toLocaleString", options)));
    }
    let Some(sections) = find::<Element>(&page.body, ".tape-sections") else { return };
    let today = midnight(&js_sys::Date::new_0());
    let mut days: Vec<(f64, Element)> = Vec::new();
    let mut moved = Vec::new();
    for row in all::<Element>(&sections, ".notice") {
        let at = find::<Element>(&row, ".notice-when time").and_then(|t| t.get_attribute("datetime"));
        let Some(at) = at else { continue };
        moved.push((midnight(&js_sys::Date::new(&at.into())), row));
    }
    if moved.is_empty() {
        return;
    }
    for (day, row) in moved {
        if days.last().is_none_or(|(last, _)| *last != day) {
            let Ok(section) = document().create_element("section") else { return };
            section.set_class_name("tape-day");
            section.set_inner_html("<h2 class=\"tape-day__head\"></h2><ul class=\"tape-rows\"></ul>");
            let ago = ((today - day) / 86_400_000.0).round();
            let head = if ago == 0.0 {
                page.word("data-today")
            } else if ago == 1.0 {
                page.word("data-yesterday")
            } else {
                let options = [("weekday", "long"), ("month", "long"), ("day", "numeric")];
                said(&js_sys::Date::new(&day.into()), "toLocaleDateString", &options)
            };
            if let Some(h) = section.first_element_child() {
                h.set_text_content(Some(&head));
            }
            days.push((day, section));
        }
        if let Some((_, section)) = days.last()
            && let Some(list) = find::<Element>(section, "ul")
        {
            let _ = list.append_child(&row);
        }
    }
    sections.set_inner_html("");
    for (_, section) in days {
        let _ = sections.append_child(&section);
    }
}

fn mark(page: Rc<Page>, row: Element) {
    let read = row.get_attribute("data-read").as_deref() != Some("true");
    let was_new = row.has_attribute("data-new");
    let ids = ids_of(&row);
    set_read(&page, &row, read);
    set_attr(&row, "data-new", (!read).then_some(""));
    set_attr(&row, "data-torn", read.then_some(""));
    count(&page, |n| if read { n.saturating_sub(u32::from(was_new)) } else { n + u32::from(!was_new) });
    spawn_local(async move {
        let sent = if let [id] = ids.as_slice() {
            let path = format!("/api/notifications/{}", segment(id));
            api::send::<Value>("PATCH", &path, &json!({ "read": read })).await.is_ok()
        } else {
            send_read(&ids, read).await
        };
        if sent {
            inbox::pulse();
        } else {
            set_read(&page, &row, !read);
            set_attr(&row, "data-new", was_new.then_some(""));
            set_attr(&row, "data-torn", None);
            toast::error(page.word("data-update-failed"));
        }
    });
}

fn mark_all(page: Rc<Page>) {
    let filter = page.state.borrow().filter.clone();
    let body = if filter == "all" { json!({ "all": true }) } else { json!({ "all": true, "filter": filter }) };
    spawn_local(async move {
        if api::send::<Value>("POST", "/api/notifications/read", &body).await.is_err() {
            toast::error(page.word("data-update-failed"));
            return;
        }
        page.state.borrow_mut().kept.clear();
        for row in all::<Element>(&page.body, ".notice") {
            if row.has_attribute("data-new") {
                let _ = row.remove_attribute("data-new");
                set_attr(&row, "data-torn", Some(""));
            }
            set_read(&page, &row, true);
        }
        if filter == "all" {
            count(&page, |_| 0);
        }
        inbox::pulse();
    });
}

/// Hides the row at once; the server is told when the way back has gone.
fn dismiss(page: &Rc<Page>, row: Element) {
    let ids = ids_of(&row);
    // Where the keyboard goes when its row leaves.
    let near = row
        .next_element_sibling()
        .or_else(|| row.previous_element_sibling())
        .and_then(|next| find::<HtmlElement>(&next, "a.notice-main, button"));
    set_attr(&row, "hidden", Some(""));
    if let Some(near) = near {
        focus(&near);
    }
    page.state.borrow_mut().dismissing.push(ids.clone());
    let held = page.clone();
    let waiting = ids.clone();
    let commit = wasm_bindgen::closure::Closure::once_into_js(move || {
        let page = held;
        if !take(&page, &waiting) {
            return;
        }
        spawn_local(async move {
            for chunk in waiting.chunks(BATCH) {
                let body = json!({ "ids": chunk });
                if api::send::<Value>("POST", "/api/notifications/dismiss", &body).await.is_err() {
                    set_attr(&row, "hidden", None);
                    toast::error(page.word("data-dismiss-failed"));
                    return;
                }
                forget(&page, chunk);
            }
            row.remove();
            inbox::pulse();
        });
    });
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(commit.unchecked_ref(), UNDO_MS);
    let held = page.clone();
    Toast::new(Kind::Plain, page.word("data-dismissed"))
        .duration(f64::from(UNDO_MS))
        .action(page.word("data-undo"), move || {
            if take(&held, &ids) {
                for row in all::<Element>(&held.body, ".notice[hidden]") {
                    if ids_of(&row) == ids {
                        set_attr(&row, "hidden", None);
                    }
                }
            }
        })
        .show();
}

/// Takes deleted notices out of the order they came in. The next page is asked for after a notice that is still there:
/// after a deleted one the server finds nothing.
fn forget(page: &Page, ids: &[String]) {
    let Some(days) = find::<Element>(&page.body, ".tape-days") else { return };
    let gone = |id: &str| ids.iter().any(|other| other == id);
    let order = days.get_attribute("data-order").unwrap_or_default();
    let kept: Vec<&str> = order.split(',').filter(|id| !id.is_empty() && !gone(id)).collect();
    set_attr(&days, "data-order", Some(&kept.join(",")));
    if days.get_attribute("data-next").is_some_and(|next| gone(&next)) {
        set_attr(&days, "data-next", kept.last().copied());
    }
}

/// Removes one dismissal from those waiting. False when it was not among them.
fn take(page: &Page, ids: &[String]) -> bool {
    let mut tape = page.state.borrow_mut();
    let at = tape.dismissing.iter().position(|waiting| waiting == ids);
    at.map(|at| tape.dismissing.remove(at)).is_some()
}

/// The page is going: what waited to be taken back is told now.
fn flush(page: &Page) {
    for ids in std::mem::take(&mut page.state.borrow_mut().dismissing) {
        for chunk in ids.chunks(BATCH) {
            let body = Object::new();
            let named: Array = chunk.iter().map(|id| JsValue::from(id.as_str())).collect();
            let _ = Reflect::set(&body, &"ids".into(), &named);
            api::beacon("/api/notifications/dismiss", &body);
        }
    }
}

fn later(row: &Element) {
    let Some(id) = ids_of(row).into_iter().next() else { return };
    let preview = find::<Element>(row, ".notice-preview").or_else(|| find::<Element>(row, ".notice-said"));
    let label: String = preview.and_then(|p| p.text_content()).unwrap_or_default().chars().take(120).collect();
    let url = find::<Element>(row, "a.notice-main").and_then(|a| a.get_attribute("href"));
    let url = url.unwrap_or_else(|| "/notifications".into());
    super::post_menu::remind("notification", &id, label, &url);
}

// Push to this device (`hooks/usePushNotifications.ts`).

fn get(of: &JsValue, name: &str) -> JsValue {
    Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

fn call(of: &JsValue, name: &str, argument: &JsValue) -> Option<js_sys::Promise> {
    let function: Function = get(of, name).dyn_into().ok()?;
    function.call1(of, argument).ok()?.dyn_into().ok()
}

async fn wait(promise: Option<js_sys::Promise>) -> Option<JsValue> {
    JsFuture::from(promise?).await.ok()
}

/// The browser's workers, where it can push.
fn workers() -> Option<JsValue> {
    let window: JsValue = window().into();
    let can = |name: &str| !get(&window, name).is_undefined();
    let workers = get(&get(&window, "navigator"), "serviceWorker");
    (can("PushManager") && can("Notification") && !workers.is_undefined()).then_some(workers)
}

/// The push manager of the registered worker. None on a first visit, until `sw.rs` has registered it.
async fn manager() -> Option<JsValue> {
    let registration = wait(call(&workers()?, "getRegistration", &JsValue::UNDEFINED)).await?;
    if registration.is_undefined() {
        return None;
    }
    Some(get(&registration, "pushManager")).filter(|m| !m.is_undefined())
}

async fn subscription() -> Option<JsValue> {
    let manager = manager().await?;
    wait(call(&manager, "getSubscription", &JsValue::UNDEFINED)).await.filter(|s| !s.is_null() && !s.is_undefined())
}

/// What the browser signs up with (`lib/push/public-key.contract.ts`). None where this site sends no push.
async fn push_key() -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Site {
        key: String,
    }
    api::get::<Site>("/api/push/public-key").await.ok().map(|site| site.key).filter(|key| !key.is_empty())
}

/// Shows the button where this browser and this site can push.
fn push_ready(page: Rc<Page>) {
    spawn_local(async move {
        if workers().is_none() || push_key().await.is_none() {
            return;
        }
        let on = subscription().await.is_some();
        if let Some(button) = find::<Element>(&page.root, "[data-notice='push']") {
            pushed(&page, &button, on);
            set_attr(&button, "hidden", None);
        }
    });
}

fn pushed(page: &Page, button: &Element, on: bool) {
    set_attr(button, "data-on", on.then_some(""));
    label(button, &page.word(if on { "data-push-off" } else { "data-push-on" }));
}

fn push_toggle(page: Rc<Page>, button: Element) {
    set_attr(&button, "disabled", Some(""));
    spawn_local(async move {
        if button.has_attribute("data-on") {
            if let Some(subscription) = subscription().await {
                let body = json!({ "endpoint": get(&subscription, "endpoint").as_string() });
                let _ = api::send::<Value>("DELETE", "/api/push/subscribe", &body).await;
                let _ = wait(call(&subscription, "unsubscribe", &JsValue::UNDEFINED)).await;
            }
            pushed(&page, &button, false);
            toast::success(page.word("data-push-disabled"));
        } else if subscribe().await.is_some() {
            pushed(&page, &button, true);
            toast::success(page.word("data-push-enabled"));
        } else {
            toast::error(page.word("data-push-failed"));
        }
        set_attr(&button, "disabled", None);
    });
}

async fn subscribe() -> Option<()> {
    let notification = get(&window(), "Notification");
    let allowed = wait(call(&notification, "requestPermission", &JsValue::UNDEFINED)).await?;
    if allowed.as_string().as_deref() != Some("granted") {
        return None;
    }
    let key = push_key().await?;
    let mut text = key.replace('-', "+").replace('_', "/");
    text += &"=".repeat((4 - text.len() % 4) % 4);
    let bytes: Vec<u8> = window().atob(&text).ok()?.chars().map(|c| c as u8).collect();
    let options = Object::new();
    Reflect::set(&options, &"userVisibleOnly".into(), &true.into()).ok()?;
    Reflect::set(&options, &"applicationServerKey".into(), &Uint8Array::from(bytes.as_slice())).ok()?;
    // By a press the worker is there or nearly: `ready` waits for it.
    let registration = wait(get(&workers()?, "ready").dyn_into().ok()).await?;
    let subscription = wait(call(&get(&registration, "pushManager"), "subscribe", &options)).await?;
    // Its JSON is the browser's own `{ endpoint, keys: { p256dh, auth } }`.
    let text = js_sys::JSON::stringify(&subscription).ok()?.as_string()?;
    let whole: Value = serde_json::from_str(&text).ok()?;
    let body = json!({ "endpoint": whole["endpoint"], "keys": whole["keys"] });
    api::send::<Value>("POST", "/api/push/subscribe", &body).await.ok().map(drop)
}
