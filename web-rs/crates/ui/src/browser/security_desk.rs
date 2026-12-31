//! What the controls of /settings/security do (`pages/settings_security.rs`). The sign-in library's endpoints are asked
//! as React's client asks them; after a change the panel is drawn again by the server. Sentences come from the page
//! (`data-words`), so they are in its language.

use std::collections::HashMap;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlTextAreaElement, KeyboardEvent};

use super::dom::{self, all, find, set_attr};
use super::security_passkey as passkey;
use super::{ago, api, field, listen, stay, storage};
use crate::calc::qr;
use crate::i18n::Locale;
use crate::islands::dialogs::{Confirm, Prompt, confirm, prompt};
use crate::islands::toast;

const RETURN: &str = "/settings/security";
const NOT_FRESH: &str = "SESSION_NOT_FRESH";

struct Page {
    root: Element,
    words: HashMap<String, String>,
}

impl Page {
    fn word(&self, key: &str) -> String {
        self.words.get(key).cloned().unwrap_or_default()
    }

    /// A sentence with its one gap filled.
    fn filled(&self, key: &str, name: &str, value: &str) -> String {
        self.word(key).replace(&["%{", name, "}"].concat(), value)
    }

    fn panel(&self, name: &str) -> Option<Element> {
        find(&self.root, &["[data-panel=\"", name, "\"]"].concat())
    }
}

/// What the server or the network would not do.
struct Refused {
    code: Option<String>,
    message: Option<String>,
}

async fn call(method: &str, path: &str, body: Option<Value>) -> Result<Value, Refused> {
    let sent = body.map(|body| JsValue::from_str(&body.to_string()));
    let headers: &[(&str, &str)] = if sent.is_some() { &[("content-type", "application/json")] } else { &[] };
    match api::raw(method, path, sent, headers, Some(15_000)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => {
            let said = |name: &str| answer.body[name].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
            Err(Refused { code: said("code"), message: said("error").or_else(|| said("message")) })
        }
        Err(_) => Err(Refused { code: None, message: None }),
    }
}

async fn post(path: &str, body: Value) -> Result<Value, Refused> {
    call("POST", path, Some(body)).await
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-secure]") else { return };
    let words = root.get_attribute("data-words").and_then(|w| serde_json::from_str(&w).ok()).unwrap_or_default();
    let page = Rc::new(Page { root: root.clone(), words });
    dress(&root);
    link_error(&page);
    let held = page.clone();
    listen(&root, "click", false, move |event| {
        let Some(at) = target(&event) else { return };
        if let Ok(Some(button)) = at.closest("button[data-s]") {
            press(held.clone(), button);
        }
    });
    let held = page.clone();
    listen(&root, "submit", false, move |event| {
        let Some(form) = target(&event).filter(|f| f.has_attribute("data-form")) else { return };
        event.prevent_default();
        submit(held.clone(), form);
    });
    listen(&root, "input", false, move |event| {
        let Some(control) = target(&event) else { return };
        if let Ok(Some(form)) = control.closest("form[data-kind=appeal]") {
            counted(&form);
        }
    });
    listen(&root, "keydown", false, move |event| {
        let Some(tab) = target(&event).filter(|t| t.get_attribute("role").as_deref() == Some("tab")) else { return };
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        let step = match key.as_str() {
            "ArrowRight" => 1,
            "ArrowLeft" => -1,
            _ => return,
        };
        let Ok(Some(list)) = tab.closest("[role=tablist]") else { return };
        let tabs: Vec<Element> = all(&list, "[role=tab]");
        let Some(at) = tabs.iter().position(|t| *t == tab) else { return };
        let rtl = dom::body().and_then(|b| b.closest("[dir=rtl]").ok().flatten()).is_some();
        let step = if rtl { -step } else { step };
        let next = (at as i32 + step).rem_euclid(tabs.len() as i32) as usize;
        event.prevent_default();
        dom::focus(&tabs[next]);
        press(page.clone(), tabs[next].clone());
    });
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

/// What only the browser knows about what the server drew: how long ago, in which clock, and what it can do.
fn dress(within: &Element) {
    let lang = Locale::current().code;
    for time in all::<Element>(within, "time[data-rel]") {
        let Some(at) = time.get_attribute("datetime") else { continue };
        let at = js_sys::Date::new(&at.into()).get_time();
        if at.is_nan() {
            continue;
        }
        if let Some(text) = relative(lang, ((at - js_sys::Date::now()) / 1000.0).round()) {
            time.set_text_content(Some(&text));
        }
        let options = js_sys::Object::new();
        for (key, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
            let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
        }
        let whole: String = js_sys::Date::new(&at.into()).to_locale_string(lang, &options).into();
        set_attr(&time, "title", Some(&whole));
    }
    ago::tell();
    if !passkey::supported() {
        for note in all::<Element>(within, "[data-unsupported]") {
            set_attr(&note, "hidden", None);
        }
        for button in all::<Element>(within, "[data-s=add-passkey]") {
            set_attr(&button, "disabled", Some(""));
        }
    }
}

/// `formatRelativeTime`: "3 days ago", "in 2 hours".
fn relative(lang: &str, seconds: f64) -> Option<String> {
    const UNITS: [(&str, f64); 5] =
        [("year", 31_536_000.0), ("month", 2_592_000.0), ("day", 86_400.0), ("hour", 3_600.0), ("minute", 60.0)];
    let (value, unit) = UNITS
        .iter()
        .find(|(_, size)| seconds.abs() >= *size)
        .map_or((seconds, "second"), |(unit, size)| ((seconds / size).round(), *unit));
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"numeric".into(), &"auto".into());
    let intl = field(&js_sys::global(), "Intl");
    let made = field(&intl, "RelativeTimeFormat").dyn_into::<js_sys::Function>().ok()?;
    let format = js_sys::Reflect::construct(&made, &js_sys::Array::of2(&lang.into(), &options)).ok()?;
    let say = field(&format, "format").dyn_into::<js_sys::Function>().ok()?;
    say.call2(&format, &value.into(), &unit.into()).ok()?.as_string()
}

/// A provider sent the reader back with why it would not be joined.
fn link_error(page: &Page) {
    let search = window().location().search().unwrap_or_default();
    let error = search.trim_start_matches('?').split('&').find_map(|pair| pair.strip_prefix("error="));
    if let Some(error) = error.filter(|e| !e.is_empty()) {
        let key = if error == "account_already_linked_to_different_user" { "linkTaken" } else { "linkFailed" };
        toast::error(page.word(key));
    }
}

/// The panel again, as it now stands. A tabbed panel keeps its tab.
async fn redraw(page: &Page, name: &str) {
    let Some(panel) = page.panel(name) else { return };
    let filter = find::<Element>(&panel, "[role=tab][aria-selected=true]").and_then(|t| t.get_attribute("data-filter"));
    let mut path = ["/api/rs/desk-security?panel=", name].concat();
    if let Some(filter) = filter {
        path.push_str("&filter=");
        path.push_str(&filter);
    }
    let Ok(html) = api::part(&path).await else { return };
    // Its buttons are dressed while still outside the page.
    let held = document().active_element().filter(|a| panel.contains(Some(a)));
    let tab = held.and_then(|a| a.get_attribute("data-filter"));
    panel.set_outer_html(&html);
    let Some(panel) = page.panel(name) else { return };
    dress(&panel);
    if let Some(tab) = tab
        && let Some(tab) = find::<Element>(&panel, &["[role=tab][data-filter=\"", &tab, "\"]"].concat())
    {
        dom::focus(&tab);
    }
}

/// Marks a panel as under way; a second press while it is does nothing.
struct Busy {
    panel: Element,
    button: Element,
}

impl Busy {
    fn hold(button: &Element) -> Option<Self> {
        let panel = button.closest("[data-panel]").ok()??;
        if panel.has_attribute("data-busy") {
            return None;
        }
        set_attr(&panel, "data-busy", Some(""));
        set_attr(button, "aria-busy", Some("true"));
        set_attr(button, "disabled", Some(""));
        Some(Self { panel, button: button.clone() })
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        set_attr(&self.panel, "data-busy", None);
        set_attr(&self.button, "aria-busy", None);
        set_attr(&self.button, "disabled", None);
    }
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

/// A refusal of the sign-in methods: a session too old to change them is offered a new sign-in, anything else is said.
fn refused(page: &Page, error: &Refused, fallback: &str) {
    if error.code.as_deref() == Some(NOT_FRESH) {
        if let Some(row) = find::<Element>(&page.root, "[data-fresh]") {
            set_attr(&row, "hidden", None);
            row.scroll_into_view_with_bool(false);
        }
        return;
    }
    toast::error(error.message.clone().unwrap_or_else(|| page.word(fallback)));
}

async fn ask(title: String, body: String, ok: String, danger: bool) -> bool {
    confirm(Confirm { title, description: Some(body), confirm_label: Some(ok), cancel_label: None, danger }).await
}

fn copy(page: &Rc<Page>, text: &str) {
    let write = window().navigator().clipboard().write_text(text);
    let page = page.clone();
    spawn_local(async move {
        if JsFuture::from(write).await.is_ok() {
            toast::success(page.word("copied"));
        }
    });
}

fn codes_of(list: &Element) -> String {
    all::<Element>(list, "li").iter().filter_map(|li| li.text_content()).collect::<Vec<_>>().join("\n")
}

fn save(text: &str) {
    let parts = js_sys::Array::of1(&["RMH Studios backup codes\n\n", text, "\n"].concat().into());
    let kind = web_sys::BlobPropertyBag::new();
    kind.set_type("text/plain");
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &kind) else { return };
    let Ok(href) = web_sys::Url::create_object_url_with_blob(&blob) else { return };
    if let Some(link) = document().create_element("a").ok().and_then(|a| a.dyn_into::<HtmlElement>().ok()) {
        set_attr(&link, "href", Some(&href));
        set_attr(&link, "download", Some("rmh-studios-backup-codes.txt"));
        link.click();
    }
    let _ = web_sys::Url::revoke_object_url(&href);
}

/// Opens one form of a panel, taking the buttons that opened it out of the way.
fn open(button: &Element) {
    let Ok(Some(panel)) = button.closest("[data-panel]") else { return };
    let name = attr(button, "data-open");
    let Some(form) = find::<Element>(&panel, &["[data-form=\"", &name, "\"]"].concat()) else { return };
    let opener = attr(button, "data-opener");
    for other in all::<Element>(&panel, &["[data-opener=\"", &opener, "\"]"].concat()) {
        set_attr(&other, "hidden", Some(""));
    }
    set_attr(&form, "hidden", None);
    set_attr(&form, "data-opener-of", Some(&opener));
    if let Some(first) = find::<Element>(&form, "input:not([hidden]), textarea") {
        dom::focus(&first);
    }
}

/// Puts a form away as it was, and its buttons back.
fn close(form: &Element) {
    if let Some(form) = form.dyn_ref::<web_sys::HtmlFormElement>() {
        form.reset();
    }
    set_attr(form, "hidden", Some(""));
    problem(form, "");
    let Ok(Some(panel)) = form.closest("[data-panel]") else { return };
    let opener = form.get_attribute("data-opener-of").unwrap_or_else(|| "twofactor".to_owned());
    for button in all::<Element>(&panel, &["[data-opener=\"", &opener, "\"]"].concat()) {
        set_attr(&button, "hidden", None);
    }
    if let Some(button) = find::<Element>(&panel, &["[data-opener=\"", &opener, "\"]"].concat()) {
        dom::focus(&button);
    }
}

/// What a form says is wrong, in place of its hint. Empty takes it away.
fn problem(form: &Element, words: &str) {
    let Some(line) = find::<Element>(form, "[data-error]") else { return };
    line.set_text_content(Some(words));
    set_attr(&line, "hidden", words.is_empty().then_some(""));
    if let Some(hint) = find::<Element>(form, "[data-hint]") {
        set_attr(&hint, "hidden", (!words.is_empty()).then_some(""));
    }
    for input in all::<Element>(form, "input:not([hidden])") {
        set_attr(&input, "aria-invalid", (!words.is_empty()).then_some("true"));
    }
}

fn value(form: &Element, name: &str) -> String {
    let at = ["[name=\"", name, "\"]"].concat();
    if let Some(input) = find::<HtmlInputElement>(form, &["input", &at].concat()) {
        return input.value();
    }
    find::<HtmlTextAreaElement>(form, &["textarea", &at].concat()).map(|t| t.value()).unwrap_or_default()
}

fn counted(form: &Element) {
    let n = value(form, "text").trim().chars().count();
    if let Some(count) = find::<Element>(form, "[data-count]") {
        let words = attr(&count, "data-count");
        count.set_text_content(Some(&words.replace("%s", &n.to_string())));
    }
    if let Some(send) = find::<Element>(form, "button[type=submit]") {
        set_attr(&send, "disabled", (n < 20).then_some(""));
    }
}

fn valid_email(text: &str) -> bool {
    !text.chars().any(char::is_whitespace)
        && text.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty()
                && !host.contains('@')
                && host.char_indices().any(|(i, c)| c == '.' && i > 0 && i + 1 < host.len())
        })
        && !text.to_lowercase().ends_with(".placeholder.invalid")
}

fn show_codes(form: &Element, which: &str, codes: &Value) {
    let Ok(Some(panel)) = form.closest("[data-panel]") else { return };
    let Some(shown) = find::<Element>(&panel, &["[data-codes=\"", which, "\"]"].concat()) else { return };
    let Some(list) = find::<Element>(&shown, "ul") else { return };
    let items: String = codes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|code| ["<li dir=\"ltr\">", &dom::esc(code), "</li>"].concat())
        .collect();
    list.set_inner_html(&items);
    set_attr(form, "hidden", Some(""));
    set_attr(&shown, "hidden", None);
    if let Some(first) = find::<Element>(&shown, "button") {
        dom::focus(&first);
    }
}

/// The square of an authenticator's secret, black on white whatever the theme.
fn square(uri: &str) -> String {
    let Some(code) = qr::encode(uri) else { return String::new() };
    let side = code.size + 4;
    let mut path = String::new();
    for row in 0..code.size {
        for col in 0..code.size {
            if code.dark(row, col) {
                path.push_str(&["M", &(col + 2).to_string(), " ", &(row + 2).to_string(), "h1v1h-1z"].concat());
            }
        }
    }
    let side = side.to_string();
    ["<svg viewBox=\"0 0 ", &side, " ", &side, "\" width=\"176\" height=\"176\" shape-rendering=\"crispEdges\" aria-hidden=\"true\"><rect width=\"100%\" height=\"100%\" fill=\"#fff\"/><path fill=\"#000\" d=\"", &path, "\"/></svg>"].concat()
}

/// The secret inside an `otpauth://` address, in groups of four.
fn secret_of(uri: &str) -> (String, String) {
    let secret = uri
        .split_once('?')
        .and_then(|(_, query)| query.split('&').find_map(|pair| pair.strip_prefix("secret=")))
        .unwrap_or_default()
        .to_owned();
    let grouped: Vec<String> = secret.chars().collect::<Vec<_>>().chunks(4).map(|c| c.iter().collect()).collect();
    (secret, grouped.join(" "))
}

/* ── A press ─────────────────────────────────────────────────────────────── */

fn press(page: Rc<Page>, button: Element) {
    let action = attr(&button, "data-s");
    match action.as_str() {
        "open" => return open(&button),
        "cancel" => {
            if let Ok(Some(form)) = button.closest("form[data-form]") {
                close(&form);
            }
            return;
        }
        "copy-key" => {
            let form = button.closest("form").ok().flatten();
            let secret = form.map(|f| attr(&f, "data-secret")).unwrap_or_default();
            return copy(&page, &secret);
        }
        "copy-codes" | "save-codes" => {
            let shown = button.closest("[data-codes]").ok().flatten();
            let text = shown.map(|s| codes_of(&s)).unwrap_or_default();
            if action == "copy-codes" {
                return copy(&page, &text);
            }
            return save(&text);
        }
        "done-codes" => return spawn_local(async move { redraw(&page, "twofactor").await }),
        "tab" => {
            let Ok(Some(panel)) = button.closest("[data-panel]") else { return };
            let name = attr(&panel, "data-panel");
            for tab in all::<Element>(&panel, "[role=tab]") {
                let on = tab == button;
                set_attr(&tab, "aria-selected", Some(if on { "true" } else { "false" }));
                set_attr(&tab, "aria-current", on.then_some("true"));
                set_attr(&tab, "tabindex", Some(if on { "0" } else { "-1" }));
            }
            return spawn_local(async move { redraw(&page, &name).await });
        }
        _ => {}
    }
    let Some(busy) = Busy::hold(&button) else { return };
    spawn_local(async move {
        let _busy = busy;
        act(&page, &action, &button).await;
    });
}

async fn act(page: &Rc<Page>, action: &str, button: &Element) {
    match action {
        "signin-again" => {
            // A sign-out in name only: this device is left as it is.
            if post("/api/auth/sign-out", json!({})).await.is_ok() {
                let seconds = ((js_sys::Date::now() / 1000.0) as u64).to_string();
                let told = [r#"{"event":"session","data":{"trigger":"signout"},"timestamp":"#, &seconds, "}"].concat();
                storage::write("better-auth.message", &told);
                stay::go("/login?callbackURL=%2Fsettings%2Fsecurity");
            }
        }
        "connect" => {
            let provider = attr(button, "data-provider");
            let answer = if provider == "steam" {
                post("/api/auth/link/steam", json!({ "callbackURL": RETURN, "errorCallbackURL": RETURN })).await
            } else {
                let body = json!({ "provider": provider, "callbackURL": RETURN, "errorCallbackURL": RETURN });
                post("/api/auth/link-social", body).await
            };
            match answer {
                Ok(said) => match said["url"].as_str() {
                    Some(url) => stay::go(url),
                    None => {
                        toast::error(page.word("linkFailed"));
                    }
                },
                Err(error) => refused(page, &error, "linkFailed"),
            }
        }
        "disconnect" => {
            let (id, name) = (attr(button, "data-account"), attr(button, "data-name"));
            let title = page.filled("disconnectTitle", "name", &name);
            let body = page.filled("disconnectBody", "name", &name);
            if !ask(title, body, page.word("disconnect"), true).await {
                return;
            }
            match post("/api/auth/unlink-account", json!({ "accountId": id })).await {
                Ok(_) => {
                    toast::success(page.filled("disconnected", "name", &name));
                    redraw(page, "signin").await;
                }
                Err(error) => refused(page, &error, "disconnectFailed"),
            }
        }
        "verify" => {
            let email = attr(button, "data-email");
            match post("/api/auth/send-verification-email", json!({ "email": email, "callbackURL": RETURN })).await {
                Ok(_) => {
                    toast::success(page.filled("verifySent", "email", &email));
                }
                Err(error) => refused(page, &error, "verifyFailed"),
            }
        }
        "merge" => {
            if !ask(page.word("mergeTitle"), page.word("mergeBody"), page.word("mergeContinue"), false).await {
                return;
            }
            match post("/api/auth/account-merge/start", json!({})).await {
                Ok(_) => stay::go("/login?callbackURL=%2Faccount%2Fconnect"),
                Err(error) => refused(page, &error, "mergeFailed"),
            }
        }
        "add-passkey" => add_passkey(page).await,
        "rename-passkey" => {
            let (id, before) = (attr(button, "data-id"), attr(button, "data-name"));
            let name = prompt(Prompt {
                title: page.word("renamePrompt"),
                label: None,
                initial_value: before.clone(),
                confirm_label: None,
                cancel_label: None,
                validate: None,
            })
            .await;
            let Some(name) = name.filter(|n| !n.is_empty() && *n != before) else { return };
            let name: String = name.chars().take(64).collect();
            match post("/api/auth/passkey/update-passkey", json!({ "id": id, "name": name })).await {
                Ok(_) => redraw(page, "passkeys").await,
                Err(error) => {
                    toast::error(error.message.unwrap_or_else(|| page.word("renameFailed")));
                }
            }
        }
        "delete-passkey" => {
            let id = attr(button, "data-id");
            if !ask(page.word("deleteTitle"), page.word("deleteBody"), page.word("deleteOk"), true).await {
                return;
            }
            match post("/api/auth/passkey/delete-passkey", json!({ "id": id })).await {
                Ok(_) => {
                    toast::success(page.word("deleted"));
                    redraw(page, "passkeys").await;
                }
                Err(error) => {
                    toast::error(error.message.unwrap_or_else(|| page.word("deleteFailed")));
                }
            }
        }
        "revoke" => {
            let id = attr(button, "data-id");
            if !ask(page.word("revokeTitle"), page.word("revokeBody"), page.word("revokeOk"), true).await {
                return;
            }
            // The token is asked for now: the page never held it.
            let token = call("GET", "/api/auth/list-sessions", None).await.ok().and_then(|list| {
                let found = list.as_array()?.iter().find(|s| s["id"].as_str() == Some(&id))?;
                found["token"].as_str().map(str::to_owned)
            });
            let done = match token {
                Some(token) => post("/api/auth/revoke-session", json!({ "token": token })).await.is_ok(),
                None => false,
            };
            if done {
                toast::success(page.word("revoked"));
                redraw(page, "sessions").await;
            } else {
                toast::error(page.word("revokeFailed"));
            }
        }
        "revoke-others" => {
            if !ask(page.word("othersTitle"), page.word("othersBody"), page.word("othersOk"), true).await {
                return;
            }
            match post("/api/auth/revoke-other-sessions", json!({})).await {
                Ok(_) => {
                    toast::success(page.word("othersDone"));
                    redraw(page, "sessions").await;
                }
                Err(_) => {
                    toast::error(page.word("othersFailed"));
                }
            }
        }
        "end-app" => {
            let (id, name) = (attr(button, "data-id"), attr(button, "data-name"));
            let title = page.filled("endTitle", "app", &name);
            if !ask(title, page.word("endBody"), page.word("endOk"), true).await {
                return;
            }
            let path = ["/api/account/apps/", &String::from(js_sys::encode_uri_component(&id))].concat();
            match call("DELETE", &path, None).await {
                Ok(_) => redraw(page, "apps").await,
                Err(_) => {
                    toast::error(page.word("endFailed"));
                }
            }
        }
        "retry" => {
            if let Ok(Some(panel)) = button.closest("[data-panel]") {
                redraw(page, &attr(&panel, "data-panel")).await;
            }
        }
        "more" => more(button).await,
        "withdraw" => {
            let id = attr(button, "data-id");
            if !ask(page.word("withdrawTitle"), page.word("withdrawBody"), page.word("withdrawOk"), false).await {
                return;
            }
            match post(&["/api/account/reports/", &id, "/withdraw"].concat(), json!({})).await {
                Ok(_) => {
                    toast::success(page.word("withdrawnDone"));
                }
                Err(error) => {
                    toast::error(error.message.unwrap_or_else(|| page.word("withdrawFailed")));
                }
            }
            // A moderator may have moved first: show where it stands now.
            redraw(page, "reports").await;
        }
        _ => {}
    }
}

/// The next rows of the log or of the reports, joined to those shown.
async fn more(button: &Element) {
    let Ok(Some(panel)) = button.closest("[data-panel]") else { return };
    let Ok(html) = api::part(&attr(button, "data-more")).await else { return };
    let Some(next) = dom::build(&html) else { return };
    let (Some(list), Ok(Some(row))) = (find::<Element>(&panel, "ul"), button.closest("[data-more-row]")) else {
        return;
    };
    for item in all::<Element>(&next, "ul > li") {
        let _ = list.append_child(&item);
    }
    match find::<Element>(&next, "[data-more-row]") {
        Some(again) => {
            let _ = row.replace_with_with_node_1(&again);
        }
        None => row.remove(),
    }
    dress(&panel);
}

async fn add_passkey(page: &Rc<Page>) {
    let mobile = window().navigator().user_agent().unwrap_or_default().contains("Mobile");
    let name = page.word(if mobile { "nameMobile" } else { "nameDesktop" });
    let failed = |message: Option<String>, fallback: &str| {
        toast::error(message.unwrap_or_else(|| page.word(fallback)));
    };
    let path =
        ["/api/auth/passkey/generate-register-options?name=", &String::from(js_sys::encode_uri_component(&name))]
            .concat();
    let options = match call("GET", &path, None).await {
        Ok(options) => options,
        Err(error) => return failed(error.message, "passkeyAddFailed"),
    };
    let response = match passkey::create(&options).await {
        Ok(response) => response,
        Err(declined) => return failed(declined.message, "passkeyCancelled"),
    };
    match post("/api/auth/passkey/verify-registration", json!({ "response": response, "name": name })).await {
        Ok(_) => {
            toast::success(page.word("passkeyAdded"));
            redraw(page, "passkeys").await;
        }
        Err(error) => failed(error.message, "passkeyAddFailed"),
    }
}

/* ── A form ──────────────────────────────────────────────────────────────── */

fn submit(page: Rc<Page>, form: Element) {
    let Some(send) = find::<Element>(&form, "button[type=submit]") else { return };
    if send.has_attribute("disabled") {
        return;
    }
    let name = attr(&form, "data-form");
    let kind = attr(&form, "data-kind");
    // What can be said at once is said before anything is asked.
    match name.as_str() {
        "email" => {
            if !valid_email(value(&form, "email").trim()) {
                toast::error(page.word("badEmail"));
                return;
            }
        }
        "password" => {
            let (current, next, again) = (value(&form, "current"), value(&form, "next"), value(&form, "again"));
            let length = next.encode_utf16().count();
            let wrong = if current.is_empty() {
                Some("currentMissing")
            } else if !(8..=128).contains(&length) {
                Some("passwordLength")
            } else if next != again {
                Some("passwordMismatch")
            } else if next == current {
                Some("passwordSame")
            } else {
                None
            };
            if let Some(key) = wrong {
                return problem(&form, &page.word(key));
            }
        }
        "setup" | "disable" | "new-codes" => {
            if value(&form, "password").is_empty() {
                return problem(&form, &page.word("enterPassword"));
            }
        }
        "code" => {
            let code: String = value(&form, "code").chars().filter(|c| !c.is_whitespace()).collect();
            if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
                return problem(&form, &page.word("codeFormat"));
            }
        }
        _ => {}
    }
    problem(&form, "");
    let Some(busy) = Busy::hold(&send) else { return };
    let sending = send.get_attribute("data-sending");
    let before = send.text_content();
    if let Some(sending) = &sending {
        send.set_text_content(Some(sending));
    }
    spawn_local(async move {
        let _busy = busy;
        sent(&page, &form, &name, &kind).await;
        if sending.is_some() {
            send.set_text_content(before.as_deref());
        }
    });
}

/// The password was not taken: say that, or the server's own words.
fn wrong_password(page: &Page, form: &Element, error: Refused, fallback: &str) {
    let words = if error.code.as_deref() == Some("INVALID_PASSWORD") {
        page.word(if fallback == "passwordFailed" { "passwordWrong" } else { "wrongPassword" })
    } else {
        error.message.unwrap_or_else(|| page.word(fallback))
    };
    problem(form, &words);
}

async fn sent(page: &Rc<Page>, form: &Element, name: &str, kind: &str) {
    match (name, kind) {
        ("email", _) => {
            let next = value(form, "email").trim().to_owned();
            match post("/api/auth/change-email", json!({ "newEmail": next, "callbackURL": RETURN })).await {
                Ok(_) => {
                    let panel = form.closest("[data-panel]").ok().flatten();
                    let change = panel.and_then(|p| find::<Element>(&p, "[data-open=email]"));
                    close(form);
                    let approve = change
                        .as_ref()
                        .is_some_and(|c| c.has_attribute("data-verified") && c.has_attribute("data-real"));
                    let now = change.map(|c| attr(&c, "data-email")).unwrap_or_default();
                    toast::success(if approve {
                        page.filled("emailApprove", "email", &now)
                    } else {
                        page.filled("emailConfirm", "email", &next)
                    });
                }
                Err(error) => refused(page, &error, "emailFailed"),
            }
        }
        ("password", _) => {
            let body = json!({
                "currentPassword": value(form, "current"),
                "newPassword": value(form, "next"),
                "revokeOtherSessions": true,
            });
            match post("/api/auth/change-password", body).await {
                Ok(_) => {
                    toast::success(page.word("passwordDone"));
                    close(form);
                    redraw(page, "sessions").await;
                }
                Err(error) => wrong_password(page, form, error, "passwordFailed"),
            }
        }
        ("setup", _) => {
            let body = json!({ "password": value(form, "password"), "issuer": "RMH Studios" });
            match post("/api/auth/two-factor/enable", body).await {
                Ok(said) => {
                    let Some(uri) = said["totpURI"].as_str().filter(|u| !u.is_empty()) else {
                        return problem(form, &page.word("startFailed"));
                    };
                    let panel = form.closest("[data-panel]").ok().flatten();
                    let Some(next) = panel.and_then(|p| find::<Element>(&p, "[data-form=code]")) else { return };
                    let (secret, grouped) = secret_of(uri);
                    if let Some(holder) = find::<Element>(&next, "[data-qr]") {
                        holder.set_inner_html(&square(uri));
                    }
                    if let Some(line) = find::<Element>(&next, "[data-key-text]") {
                        line.set_text_content(Some(&grouped));
                    }
                    set_attr(&next, "data-secret", Some(&secret));
                    set_attr(&next, "data-backup", Some(&said["backupCodes"].to_string()));
                    set_attr(&next, "data-opener-of", Some("twofactor"));
                    if let Some(form) = form.dyn_ref::<web_sys::HtmlFormElement>() {
                        form.reset();
                    }
                    set_attr(form, "hidden", Some(""));
                    set_attr(&next, "hidden", None);
                    if let Some(input) = find::<Element>(&next, "input[name=code]") {
                        dom::focus(&input);
                    }
                }
                Err(error) => wrong_password(page, form, error, "startFailed"),
            }
        }
        ("code", _) => {
            let code: String = value(form, "code").chars().filter(|c| !c.is_whitespace()).collect();
            match post("/api/auth/two-factor/verify-totp", json!({ "code": code })).await {
                Ok(_) => {
                    let codes = serde_json::from_str(&attr(form, "data-backup")).unwrap_or_default();
                    set_attr(form, "data-backup", None);
                    set_attr(form, "data-secret", None);
                    show_codes(form, "enabled", &codes);
                }
                Err(error) if error.code.is_none() && error.message.is_none() => {
                    problem(form, &page.word("confirmFailed"));
                }
                Err(_) => problem(form, &page.word("codeWrong")),
            }
        }
        ("disable", _) => {
            match post("/api/auth/two-factor/disable", json!({ "password": value(form, "password") })).await {
                Ok(_) => {
                    toast::success(page.word("disabled"));
                    redraw(page, "twofactor").await;
                }
                Err(error) if error.code.is_none() && error.message.is_none() => problem(form, &page.word("generic")),
                Err(error) => wrong_password(page, form, error, "disableFailed"),
            }
        }
        ("new-codes", _) => {
            let body = json!({ "password": value(form, "password") });
            match post("/api/auth/two-factor/generate-backup-codes", body).await {
                Ok(said) if said["backupCodes"].is_array() => {
                    if let Some(form) = form.dyn_ref::<web_sys::HtmlFormElement>() {
                        form.reset();
                    }
                    show_codes(form, "replaced", &said["backupCodes"]);
                }
                Ok(_) => problem(form, &page.word("codesFailed")),
                Err(error) if error.code.is_none() && error.message.is_none() => problem(form, &page.word("generic")),
                Err(error) => wrong_password(page, form, error, "codesFailed"),
            }
        }
        (_, "appeal") => {
            let id = attr(form, "data-id");
            let text = value(form, "text").trim().to_owned();
            match post(&["/api/account/strikes/", &id, "/appeal"].concat(), json!({ "text": text })).await {
                Ok(_) => {
                    toast::success(page.word("appealDone"));
                    redraw(page, "standing").await;
                }
                Err(error) => {
                    toast::error(error.message.unwrap_or_else(|| page.word("appealFailed")));
                }
            }
        }
        (_, "removal") => {
            let id = attr(form, "data-id");
            let note = value(form, "note").trim().to_owned();
            let body = if note.is_empty() { json!({}) } else { json!({ "note": note }) };
            match post(&["/api/moderation/removals/", &id, "/review"].concat(), body).await {
                Ok(_) => {
                    toast::success(page.word("askedDone"));
                }
                Err(error) => {
                    toast::error(error.message.unwrap_or_else(|| page.word("askFailed")));
                }
            }
            // A refusal means the list on screen is out of date: show what is true now.
            redraw(page, "removals").await;
        }
        _ => {}
    }
}
