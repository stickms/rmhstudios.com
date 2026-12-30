//! What /settings/privacy does beyond the desk's switches and choices (`pages/settings_privacy.rs`): the cookie choice,
//! close friends, muted words, staking limits, the copy of one's data and the account's deletion.

use std::cell::Cell;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    CustomEvent, CustomEventInit, Element, Event, HtmlAnchorElement, HtmlElement, HtmlInputElement, HtmlSelectElement,
    HtmlTextAreaElement, KeyboardEvent,
};

use super::api::{self, ApiError};
use super::dom::{all, find, set_attr};
use super::{desk_saves, device_data, listen, storage};
use crate::calc::privacy as sums;
use crate::i18n::use_t;
use crate::islands::dialogs::{Confirm, confirm, unsent_work};
use crate::islands::toast;

const PART: &str = "/api/rs/desk-privacy";
const COOKIE: &str = "rmh-cookie-consent";

thread_local! {
    /// A save of the muted words or of a limit is under way.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-acts][data-part=\"/api/rs/desk-privacy\"]") else { return };
    BUSY.set(false);
    paint(&root);
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        let Some(at) = target(&event) else { return };
        let Ok(Some(button)) = at.closest("button, input") else { return };
        if !button.has_attribute("disabled") {
            pressed(held.clone(), button);
        }
    });
    let held = root.clone();
    listen(&root, "input", false, move |event| {
        let Some(control) = target(&event) else { return };
        if control.has_attribute("data-circle-find") {
            sift(&held, &value(&control));
        } else if control.has_attribute("data-word") {
            paint_add(&held);
        } else if control.has_attribute("data-cap") {
            paint_cap(&held, &control);
        } else if control.has_attribute("data-delete-word") {
            paint_delete(&held);
        }
    });
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        let Some(control) = target(&event) else { return };
        if control.has_attribute("data-words-file") {
            import(held.clone(), control.unchecked_into());
        } else if control.has_attribute("data-save") {
            follow(&held, &control);
        }
    });
    let held = root.clone();
    listen(&root, "rmh:put-back", false, move |event| {
        if let Some(control) = target(&event) {
            follow(&held, &control);
        }
    });
    let held = root.clone();
    listen(&root, "keydown", false, move |event| {
        if !target(&event).is_some_and(|c| c.has_attribute("data-word")) {
            return;
        }
        let Some(key) = event.dyn_ref::<KeyboardEvent>() else { return };
        if key.key() == "Enter" && !key.is_composing() {
            event.prevent_default();
            add(held.clone());
        }
    });
    let held = root.clone();
    listen(&root, "focusout", false, move |event| {
        if let Some(note) = target(&event).filter(|c| c.has_attribute("data-busy-note")) {
            keep_note(&held, note.unchecked_into());
        }
    });
    // Another tab's choice, or the notice's.
    for name in ["rmh:cookie-consent", "rmh:cookie-consent-reset"] {
        let held = root.clone();
        listen(&window(), name, false, move |_| paint_cookies(&held));
    }
    let held = root.clone();
    listen(&window(), "rmh:appearance", false, move |_| paint(&held));
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn value(control: &Element) -> String {
    if let Some(input) = control.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = control.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        control.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

fn word(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn disable(root: &Element, selector: &str, off: bool) {
    for control in all::<Element>(root, selector) {
        set_attr(&control, "disabled", off.then_some(""));
    }
}

/// What only the browser knows, put on what the server drew.
fn paint(root: &Element) {
    paint_cookies(root);
    paint_add(root);
    for cap in all::<Element>(root, "[data-cap]") {
        paint_cap(root, &cap);
    }
}

fn pressed(root: Element, button: Element) {
    let has = |name: &str| button.has_attribute(name);
    if has("data-cookie") {
        cookie(&root, &word(&button, "data-cookie"));
    } else if button.class_list().contains("desk-pick") {
        pick(&root, &button);
    } else if has("data-circle-save") {
        save_circle(root, button);
    } else if has("data-add-word") {
        add(root);
    } else if has("data-unword") {
        remove(root, word(&button, "data-unword"));
    } else if has("data-words-out") {
        export_words(&root);
    } else if has("data-words-in") {
        if let Some(input) = find::<HtmlElement>(&root, "[data-words-file]") {
            input.click();
        }
    } else if has("data-limit") {
        limit(root, button);
    } else if has("data-unmute") {
        unmute(button);
    } else if has("data-export") {
        export(button);
    } else if has("data-delete-open") {
        open_delete(root, true);
    } else if has("data-delete-cancel") {
        open_delete(root, false);
    } else if has("data-delete-do") {
        delete(root, button);
    }
}

/* ── Choices the rows follow ─────────────────────────────────────────────── */

fn follow(root: &Element, control: &Element) {
    let Ok(Some(row)) = control.closest(".desk-row") else { return };
    let chosen = value(control);
    if let Some(why) = find::<Element>(control, "option:checked").and_then(|o| o.get_attribute("data-why"))
        && let Some(hint) = find::<Element>(&row, ".desk-row__hint")
    {
        hint.set_text_content(Some(&why));
    }
    match word(&row, "data-row").as_str() {
        "answer" => {
            if let Some(field) = find::<Element>(root, ".desk-row[data-row=busy]") {
                set_attr(&field, "hidden", (chosen == "ring").then_some(""));
            }
        }
        "presence" => disable(root, ".desk-row[data-row=detail] [role=switch]", chosen == "nobody"),
        _ => {}
    }
}

/// The note that goes with the reply, saved as it is left.
fn keep_note(root: &Element, note: HtmlTextAreaElement) {
    let written = note.value();
    let was = word(&note, "data-was");
    if written == was {
        return;
    }
    let mode = find::<HtmlSelectElement>(root, ".desk-row[data-row=answer] select").map(|s| s.value());
    let Some(mode) = mode else { return };
    set_attr(&note, "data-was", Some(&written));
    let body = json!({ "mode": mode, "note": written });
    spawn_local(async move {
        if api::send::<Value>("PUT", "/api/calls/answer", &body).await.is_err() {
            if note.value() == written {
                note.set_value(&was);
            }
            set_attr(&note, "data-was", Some(&was));
            toast::error(word(&note, "data-failed"));
        }
    });
}

fn unmute(button: Element) {
    set_attr(&button, "disabled", Some(""));
    let body = json!({ "targetUserId": word(&button, "data-unmute") });
    spawn_local(async move {
        if api::send::<Value>("DELETE", "/api/calls/mute", &body).await.is_ok() {
            let Ok(Some(row)) = button.closest("li") else { return };
            let list = row.closest("[data-mutes]").ok().flatten();
            row.remove();
            if let Some(list) = list.filter(|list| find::<Element>(list, "li").is_none()) {
                list.remove();
            }
        } else {
            set_attr(&button, "disabled", None);
            toast::error(word(&button, "data-failed"));
        }
    });
}

/* ── Cookies ─────────────────────────────────────────────────────────────── */

fn choice() -> Option<String> {
    storage::read(COOKIE).filter(|c| c == "all" || c == "essential")
}

fn paint_cookies(root: &Element) {
    let Some(row) = find::<Element>(root, "[data-cookies]") else { return };
    let chosen = choice();
    let name = match chosen.as_deref() {
        Some("all") => "data-all",
        Some(_) => "data-essential",
        None => "data-none",
    };
    if let Some(now) = find::<Element>(&row, "[data-cookie-now]") {
        now.set_text_content(Some(&word(&row, name)));
    }
    for button in all::<Element>(&row, "button[data-cookie]") {
        let shut = word(&button, "data-cookie") == "reset" && chosen.is_none();
        set_attr(&button, "disabled", shut.then_some(""));
    }
}

fn cookie(root: &Element, chosen: &str) {
    let Some(row) = find::<Element>(root, "[data-cookies]") else { return };
    let reset = chosen == "reset";
    let event = if reset {
        storage::remove(COOKIE);
        CustomEvent::new("rmh:cookie-consent-reset")
    } else {
        storage::write(COOKIE, chosen);
        let init = CustomEventInit::new();
        init.set_detail(&chosen.into());
        CustomEvent::new_with_event_init_dict("rmh:cookie-consent", &init)
    };
    if let Ok(event) = event {
        let _ = window().dispatch_event(&event);
    }
    paint_cookies(root);
    toast::success(word(&row, if reset { "data-cleared" } else { "data-saved" }));
}

/* ── Close friends ───────────────────────────────────────────────────────── */

fn sift(root: &Element, query: &str) {
    let query = query.trim().to_lowercase();
    let mut left = 0;
    for row in all::<Element>(root, "[data-friend]") {
        let found = word(&row, "data-words").contains(&query);
        set_attr(&row, "hidden", (!found).then_some(""));
        left += u32::from(found);
    }
    if let Some(none) = find::<Element>(root, "[data-circle-none]") {
        set_attr(&none, "hidden", (left > 0).then_some(""));
    }
}

fn chosen(root: &Element) -> Vec<String> {
    all::<Element>(root, "[data-friend]")
        .into_iter()
        .filter(|row| find::<Element>(row, "[aria-pressed=true]").is_some())
        .map(|row| word(&row, "data-friend"))
        .collect()
}

fn pick(root: &Element, button: &Element) {
    let Ok(Some(holder)) = button.closest("[data-circle]") else { return };
    let on = button.get_attribute("aria-pressed").as_deref() != Some("true");
    let most = word(&holder, "data-circle");
    if on && chosen(root).len() >= most.parse().unwrap_or(150) {
        toast::error(word(&holder, "data-limit").replace("%{max}", &most));
        return;
    }
    set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    if let Some(count) = find::<Element>(&holder, "[data-circle-count]") {
        count.set_text_content(Some(&chosen(root).len().to_string()));
    }
}

fn save_circle(root: Element, button: Element) {
    let Ok(Some(holder)) = button.closest("[data-circle]") else { return };
    set_attr(&button, "disabled", Some(""));
    let body = json!({ "userIds": chosen(&root) });
    spawn_local(async move {
        match api::send::<Value>("PUT", "/api/circle", &body).await {
            Ok(_) => toast::success(word(&holder, "data-saved")),
            Err(_) => toast::error(word(&holder, "data-failed")),
        };
        set_attr(&button, "disabled", None);
    });
}

/* ── Sections drawn again ────────────────────────────────────────────────── */

/// Draws what `selector` holds as the server has it now, and leaves the focus where it was.
async fn redraw(root: &Element, selector: &str) {
    let Ok(html) = api::part(PART).await else { return };
    let Some(next) = super::dom::build(&["<div>", &html, "</div>"].concat()) else { return };
    let (Some(old), Some(new)) = (find::<Element>(root, selector), find::<Element>(&next, selector)) else { return };
    let key = document()
        .active_element()
        .filter(|at| old.contains(Some(at)))
        .and_then(|at| at.get_attribute("data-key"));
    let lasts = find::<HtmlSelectElement>(&old, "[data-lasts]").map(|s| s.value());
    old.set_inner_html(&new.inner_html());
    if let Some(state) = new.get_attribute("data-muted") {
        set_attr(&old, "data-muted", Some(&state));
    }
    if let (Some(select), Some(lasts)) = (find::<HtmlSelectElement>(&old, "[data-lasts]"), lasts) {
        select.set_value(&lasts);
    }
    desk_saves::times(&old);
    paint(root);
    if let Some(key) = key {
        let at = find::<HtmlElement>(&old, &["[data-key=\"", &key, "\"]"].concat())
            .filter(|at| !at.has_attribute("disabled"))
            .or_else(|| find(&old, "input:not([disabled])"));
        if let Some(at) = at {
            let _ = at.focus();
        }
    }
}

/* ── Muted words ─────────────────────────────────────────────────────────── */

struct Muted {
    holder: Element,
    words: Vec<String>,
    expiries: serde_json::Map<String, Value>,
}

fn muted(root: &Element) -> Option<Muted> {
    let holder = find::<Element>(root, "[data-muted]")?;
    let state: Value = serde_json::from_str(&word(&holder, "data-muted")).ok()?;
    let words = state["words"].as_array()?.iter().filter_map(|w| w.as_str().map(str::to_owned)).collect();
    let expiries = state["expiries"].as_object().cloned().unwrap_or_default();
    Some(Muted { holder, words, expiries })
}

fn paint_add(root: &Element) {
    let typed = find::<HtmlInputElement>(root, "[data-word]").is_some_and(|i| !i.value().trim().is_empty());
    disable(root, "[data-add-word]", !typed || BUSY.get());
}

fn keep_words(root: Element, holder: Element, words: Vec<String>, expiries: serde_json::Map<String, Value>) {
    BUSY.set(true);
    disable(&holder, "[data-add-word], [data-words-in], [data-unword]", true);
    spawn_local(async move {
        let body = json!({ "words": words, "expiries": expiries });
        let saved = api::send::<Value>("PUT", "/api/preferences/muted-words", &body).await;
        BUSY.set(false);
        disable(&holder, "[data-words-in], [data-unword]", false);
        match saved {
            Ok(_) => redraw(&root, "[data-muted]").await,
            Err(_) => {
                paint_add(&root);
                toast::error(word(&holder, "data-failed"));
            }
        }
    });
}

fn add(root: Element) {
    if BUSY.get() {
        return;
    }
    let Some(input) = find::<HtmlInputElement>(&root, "[data-word]") else { return };
    let Some(Muted { holder, mut words, mut expiries }) = muted(&root) else { return };
    let new = sums::word(&input.value());
    input.set_value("");
    paint_add(&root);
    if new.is_empty() || words.contains(&new) {
        return;
    }
    if words.len() >= sums::MOST {
        toast::error(word(&holder, "data-limit"));
        return;
    }
    let lasts = find::<HtmlSelectElement>(&holder, "[data-lasts]").map(|s| s.value()).unwrap_or_default();
    if let Some(ms) = sums::lasts(&lasts) {
        expiries.insert(new.clone(), json!(js_sys::Date::now() as i64 + ms));
    }
    words.push(new);
    keep_words(root, holder, words, expiries);
}

fn remove(root: Element, gone: String) {
    if BUSY.get() {
        return;
    }
    let Some(Muted { holder, mut words, mut expiries }) = muted(&root) else { return };
    words.retain(|w| *w != gone);
    expiries.remove(&gone);
    keep_words(root, holder, words, expiries);
}

fn import(root: Element, input: HtmlInputElement) {
    let Some(file) = input.files().and_then(|files| files.get(0)) else { return };
    let read = JsFuture::from(file.text());
    input.set_value("");
    spawn_local(async move {
        let Some(Muted { holder, words, expiries }) = muted(&root) else { return };
        let Some(text) = read.await.ok().and_then(|text| text.as_string()) else {
            toast::error(word(&holder, "data-unread"));
            return;
        };
        let (merged, added) = sums::merged(&words, &text);
        if added == 0 {
            toast::info(word(&holder, "data-nothing"));
            return;
        }
        toast::success(word(&holder, "data-imported").replace("%{added}", &added.to_string()));
        keep_words(root, holder, merged, expiries);
    });
}

/// Saves `blob` under `name`.
fn save_file(blob: &web_sys::Blob, name: &str) {
    let Ok(url) = web_sys::Url::create_object_url_with_blob(blob) else { return };
    if let Some(link) = document().create_element("a").ok().and_then(|a| a.dyn_into::<HtmlAnchorElement>().ok()) {
        link.set_href(&url);
        link.set_download(name);
        if let Some(body) = document().body() {
            let _ = body.append_child(&link);
            link.click();
            link.remove();
        }
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

fn export_words(root: &Element) {
    let Some(muted) = muted(root) else { return };
    let kind = web_sys::BlobPropertyBag::new();
    kind.set_type("text/plain");
    let parts = js_sys::Array::of1(&sums::file(&muted.words).into());
    if let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &kind) {
        save_file(&blob, "muted-words.txt");
    }
}

/* ── Staking limits ──────────────────────────────────────────────────────── */

/// The number a field holds, `Some(None)` when it is empty, and `None` when it is neither.
fn number(text: &str) -> Option<Option<f64>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(None);
    }
    text.parse::<f64>().ok().filter(|n| n.is_finite()).map(Some)
}

/// What a cap's field asks for, if it can be asked, and whether that gives more room.
fn asked(input: &HtmlInputElement) -> Option<(Option<i64>, bool)> {
    let bound = |name: &str| word(input, name).parse::<f64>().unwrap_or_default();
    let next = number(&input.value())?;
    let was = number(&word(input, "data-was")).flatten();
    if next.is_some_and(|n| n.fract() != 0.0 || n < bound("data-least") || n > bound("data-most")) || next == was {
        return None;
    }
    let looser = was.is_some_and(|was| next.is_none_or(|next| next > was));
    Some((next.map(|n| n as i64), looser))
}

fn paint_cap(root: &Element, cap: &Element) {
    let which = word(cap, "data-cap");
    let input: &HtmlInputElement = cap.unchecked_ref();
    let asked = asked(input);
    let busy = BUSY.get();
    disable(root, &["button[data-limit=\"", &which, "\"]"].concat(), asked.is_none() || busy);
    if let Some(warning) = find::<Element>(root, &["[data-defer=\"", &which, "\"]"].concat()) {
        set_attr(&warning, "hidden", (!asked.is_some_and(|a| a.1)).then_some(""));
    }
}

fn limit(root: Element, button: Element) {
    if BUSY.get() {
        return;
    }
    let Ok(Some(holder)) = button.closest("[data-limits]") else { return };
    let which = word(&button, "data-limit");
    let days: i64 = word(&button, "data-days").parse().unwrap_or(1);
    let cap = |name: &str| find::<HtmlInputElement>(&holder, &["[data-cap=\"", name, "\"]"].concat());
    let body = match which.as_str() {
        "stake" => match cap("stake").as_ref().and_then(asked) {
            Some((next, _)) => json!({ "dailyCoinCap": next }),
            None => return,
        },
        "spend" => match cap("spend").as_ref().and_then(asked) {
            Some((next, _)) => json!({ "monthlySpendCap": next }),
            None => return,
        },
        "cancel" => json!({ "cancelPendingSpendCap": true }),
        "break" => json!({ "coolOffForDays": days }),
        "exclude" => json!({ "excludeForDays": days }),
        _ => return,
    };
    spawn_local(async move {
        if which == "exclude" {
            let agreed = confirm(Confirm {
                title: word(&button, "data-ask"),
                description: Some(word(&holder, "data-ask-body")),
                confirm_label: Some(word(&holder, "data-ask-ok")),
                cancel_label: None,
                danger: true,
            })
            .await;
            if !agreed {
                super::dom::focus(&button);
                return;
            }
        }
        BUSY.set(true);
        disable(&holder, "button[data-limit]", true);
        let answer = api::send::<Value>("POST", "/api/settings/play-limits", &body).await;
        BUSY.set(false);
        let spending = matches!(which.as_str(), "spend" | "cancel");
        match answer {
            Ok(view) => {
                announce(view["surfacesHidden"].as_bool().unwrap_or_default());
                let pending = if spending {
                    view["spendBudget"]["pendingSpendCapAt"].as_str()
                } else {
                    view["pendingCapAt"].as_str()
                };
                let said = match (which.as_str(), pending) {
                    ("cancel", _) => word(&holder, "data-spend-cancelled"),
                    ("spend", Some(at)) => {
                        word(&holder, "data-spend-deferred").replace("%{when}", &desk_saves::said(at))
                    }
                    ("spend", None) => word(&holder, "data-spend-saved"),
                    (_, Some(at)) => word(&holder, "data-deferred").replace("%{when}", &desk_saves::said(at)),
                    _ => word(&holder, "data-saved"),
                };
                toast::success(said);
                redraw(&root, "[data-limits]").await;
            }
            Err(_) => {
                let text = word(&holder, if spending { "data-spend-failed" } else { "data-failed" });
                if spending && let Some(line) = find::<Element>(&holder, ".desk-row[data-row=budget] [data-said]") {
                    line.set_text_content(Some(&text));
                }
                toast::error(text);
                disable(&holder, "button[data-limit]", false);
                for cap in all::<Element>(&holder, "[data-cap]") {
                    paint_cap(&root, &cap);
                }
            }
        }
    });
}

/// Tells the member's other tabs whether the coin games are hidden (`announceRiskSurfaces`).
fn announce(hidden: bool) {
    let Ok(channel) = web_sys::BroadcastChannel::new("rmh-play-limits") else { return };
    let message = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&message, &"hidden".into(), &hidden.into());
    let _ = channel.post_message(&message);
    channel.close();
}

/* ── The data ────────────────────────────────────────────────────────────── */

fn export(button: Element) {
    set_attr(&button, "disabled", Some(""));
    let label = find::<Element>(&button, "span");
    let say = move |label: &Option<Element>, text: String| {
        if let Some(label) = label {
            label.set_text_content(Some(&text));
        }
    };
    say(&label, word(&button, "data-busy"));
    spawn_local(async move {
        match download().await {
            Ok(blob) => {
                let day: String = String::from(js_sys::Date::new_0().to_iso_string()).chars().take(10).collect();
                save_file(&blob, &["rmhstudios-data-", &day, ".json"].concat());
                toast::success(word(&button, "data-ready"));
            }
            Err(status) => {
                toast::error(word(&button, if status == 429 { "data-wait" } else { "data-failed" }));
            }
        }
        say(&label, word(&button, "data-label"));
        set_attr(&button, "disabled", None);
    });
}

/// The account's data as the server writes it, or the status it refused with.
async fn download() -> Result<web_sys::Blob, u16> {
    let answer = JsFuture::from(window().fetch_with_str("/api/account/export")).await.map_err(|_| 0_u16)?;
    let answer: web_sys::Response = answer.unchecked_into();
    if !answer.ok() {
        return Err(answer.status());
    }
    let blob = JsFuture::from(answer.blob().map_err(|_| 0_u16)?).await.map_err(|_| 0_u16)?;
    Ok(blob.unchecked_into())
}

/* ── The account ─────────────────────────────────────────────────────────── */

fn matches(root: &Element) -> Option<String> {
    let holder = find::<Element>(root, "[data-delete]")?;
    let expected = word(&holder, "data-delete");
    let typed = find::<HtmlInputElement>(&holder, "[data-delete-word]")?.value();
    let typed = typed.trim().to_owned();
    let bare = typed.strip_prefix('@').unwrap_or(&typed);
    (!expected.is_empty() && bare.to_lowercase() == expected.to_lowercase()).then_some(typed)
}

fn paint_delete(root: &Element) {
    let fits = matches(root).is_some();
    disable(root, "[data-delete-do]", !fits || BUSY.get());
    if let Some(input) = find::<HtmlInputElement>(root, "[data-delete-word]") {
        let wrong = !input.value().is_empty() && !fits;
        set_attr(&input, "aria-invalid", Some(if wrong { "true" } else { "false" }));
    }
}

fn open_delete(root: Element, open: bool) {
    let Some(holder) = find::<Element>(&root, "[data-delete]") else { return };
    let (Some(shut), Some(panel)) =
        (find::<Element>(&holder, "[data-delete-shut]"), find::<Element>(&holder, "[data-delete-panel]"))
    else {
        return;
    };
    set_attr(&shut, "hidden", open.then_some(""));
    set_attr(&panel, "hidden", (!open).then_some(""));
    if !open {
        if let Some(input) = find::<HtmlInputElement>(&holder, "[data-delete-word]") {
            input.set_value("");
        }
        paint_delete(&root);
        if let Some(button) = find::<Element>(&shut, "button") {
            super::dom::focus(&button);
        }
        return;
    }
    if let Some(input) = find::<Element>(&holder, "[data-delete-word]") {
        super::dom::focus(&input);
    }
    stops(holder);
}

/// The plan as the member knows it (`TIER_LABELS`): the plan `pro` is "Max".
fn plan_name(plan: &str) -> String {
    match plan {
        "free" => "Free".to_owned(),
        "starter" => "Pro".to_owned(),
        "pro" => "Max".to_owned(),
        "enterprise" => "Enterprise".to_owned(),
        _ => {
            let mut chars = plan.chars();
            chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
        }
    }
}

fn long_day(at: &str) -> String {
    let date = js_sys::Date::new(&JsValue::from_str(at));
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"dateStyle".into(), &"long".into());
    let locales = js_sys::Array::of1(&super::page_locale().code.into());
    let format = js_sys::Intl::DateTimeFormat::new(&locales, &options).format();
    format.call1(&JsValue::NULL, &date).ok().and_then(|text| text.as_string()).unwrap_or_else(|| at.to_owned())
}

/// What the request would stop, counted by the server: asked each time the step is opened.
fn stops(holder: Element) {
    let part = |name: &str| find::<Element>(&holder, name);
    let (Some(wait), Some(list), Some(failed)) =
        (part("[data-stops-wait]"), part("[data-stops]"), part("[data-stops-error]"))
    else {
        return;
    };
    set_attr(&wait, "hidden", None);
    set_attr(&list, "hidden", Some(""));
    set_attr(&failed, "hidden", Some(""));
    let words: Value = serde_json::from_str(&word(&holder, "data-words")).unwrap_or_default();
    spawn_local(async move {
        let found = api::get::<Value>("/api/account/delete/preview").await;
        let said = |name: &str| words[name].as_str().unwrap_or_default().to_owned();
        let mut lines = vec![said("signout")];
        match &found {
            Ok(preview) => {
                let count = |name: &str, key: &str| {
                    let n = preview[name].as_u64().unwrap_or_default();
                    let form = &words[key][usize::from(n != 1)];
                    (n > 0).then(|| form.as_str().unwrap_or_default().replace("%{n}", &n.to_string()))
                };
                lines.extend(count("apiKeys", "keys"));
                lines.extend(count("webhooks", "webhooks"));
                for membership in preview["subscriptions"].as_array().into_iter().flatten() {
                    let plan = plan_name(membership["plan"].as_str().unwrap_or_default());
                    let line = match membership["periodEnd"].as_str() {
                        Some(end) => said("on").replace("%{date}", &long_day(end)),
                        None => said("open"),
                    };
                    lines.push(line.replace("%{plan}", &plan));
                }
                lines.extend(count("scheduledPosts", "scheduled"));
            }
            Err(_) => set_attr(&failed, "hidden", None),
        }
        set_attr(&wait, "hidden", Some(""));
        set_attr(&list, "hidden", None);
        list.set_text_content(None);
        for line in lines {
            if let Ok(item) = document().create_element("li") {
                item.set_class_name("desk-item");
                item.set_text_content(Some(&line));
                let _ = list.append_child(&item);
            }
        }
    });
}

fn delete(root: Element, button: Element) {
    let Some(confirmation) = matches(&root) else { return };
    let Some(holder) = find::<Element>(&root, "[data-delete]") else { return };
    BUSY.set(true);
    button.set_text_content(Some(&word(&holder, "data-working")));
    disable(&holder, "[data-delete-do], [data-delete-cancel]", true);
    spawn_local(async move {
        let body = json!({ "confirm": confirmation });
        if let Err(ApiError { status, message }) = api::send::<Value>("POST", "/api/account/delete", &body).await {
            let text = message.filter(|_| status > 0).unwrap_or_else(|| word(&holder, "data-failed"));
            toast::error(text);
            BUSY.set(false);
            button.set_text_content(Some(&word(&holder, "data-label")));
            disable(&holder, "[data-delete-cancel]", false);
            paint_delete(&root);
            return;
        }
        toast::success(word(&holder, "data-done"));
        end().await;
    });
}

/// The deletion is done, so this device's personal data goes with it, whatever the sign-out switch says. Work that is
/// only here is asked about first; turning that question away keeps it, since the sign-out cannot be undone.
async fn end() {
    let unsent = device_data::unsent().await;
    let mut delete = false;
    if unsent.any() {
        let t = use_t("device-data");
        let (projects, samples, drafts) = (unsent.projects, unsent.samples, unsent.drafts);
        let lines = [
            (projects > 0)
                .then(|| t.count("unsent-projects", "{{count}} Studio project", "{{count}} Studio projects", projects)),
            (samples > 0)
                .then(|| t.count("unsent-samples", "{{count}} Studio sample", "{{count}} Studio samples", samples)),
            (drafts > 0).then(|| t.count("unsent-drafts", "{{count}} unsent draft", "{{count}} unsent drafts", drafts)),
        ];
        let lines = lines.into_iter().flatten().map(String::from).collect();
        delete = unsent_work(lines).await == Some(true);
    }
    device_data::clear(delete).await;
    let _ = api::send::<Value>("POST", "/api/auth/sign-out", &json!({})).await;
    // Other tabs are told as Better Auth tells them.
    let seconds = ((js_sys::Date::now() / 1000.0) as u64).to_string();
    let told = [r#"{"event":"session","data":{"trigger":"signout"},"timestamp":"#, &seconds, "}"].concat();
    storage::write("better-auth.message", &told);
    let _ = window().location().assign("/");
}
