//! The settings pages (`components/settings/`): the desk's search, and Appearance. A choice is put on the page at once
//! and kept in this browser; where it follows the account, a save that fails puts it back and says why.

use std::cell::RefCell;
use std::collections::HashMap;

use leptos::prelude::*;
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement};

use super::api::{self, ApiError};
use super::appearance::{self, CHANGED_AT, PREFS, USER_THEME};
use super::dom::{self, all, find, set_attr};
use super::shell_data::{self, ShellData};
use super::{field, lazy, listen, storage};
use crate::calc::access;
use crate::islands::toast;

const ACCESS: &str = "rmh-access";
const SYNC: &str = "rmh-appearance-sync";

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-desk]") else { return };
    search(&root);
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        let Some(control) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(key) = control.get_attribute("data-pref") {
            let value = if let Some(select) = control.dyn_ref::<HtmlSelectElement>() {
                select.value()
            } else {
                control.unchecked_ref::<HtmlInputElement>().value()
            };
            chosen(&held, &key, value);
        }
    });
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if at.closest("[data-desk-feedback]").ok().flatten().is_some() {
            return super::fetch(lazy::feedback());
        }
        let Ok(Some(switch)) = at.closest("[role=switch][data-pref]") else { return };
        let Some(key) = switch.get_attribute("data-pref") else { return };
        let on = switch.get_attribute("aria-checked").as_deref() != Some("true");
        chosen(&held, &key, if on { "on" } else { "off" }.to_owned());
    });
    show(&root);
    // Filling the controls in is no change of theirs: they move only once it has been drawn.
    let held = root.clone();
    let settled = Closure::once_into_js(move || set_attr(&held, "data-ready", Some("")));
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(settled.unchecked_ref(), 100);
    // The account's word, when it arrives after the page was read.
    let held = root.clone();
    listen(&window(), "rmh:appearance", false, move |_| show(&held));
    // Another tab.
    listen(&window(), "storage", false, move |_| show(&root));
}

/* ── The search ──────────────────────────────────────────────────────────── */

fn search(root: &Element) {
    let Some(input) = find::<HtmlInputElement>(root, "[data-desk-find]") else { return };
    let (held, typed) = (root.clone(), input.clone());
    let run = move || filter(&held, &typed.value());
    // A browser puts typed words back on a way back.
    run();
    listen(&input, "input", false, move |_| run());
}

fn filter(root: &Element, query: &str) {
    let terms: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_owned).collect();
    let fits = |words: &str| terms.iter().all(|term| words.contains(term.as_str()));
    set_attr(root, "data-searching", (!terms.is_empty()).then_some(""));
    let mut left = 0;
    for item in all::<Element>(root, "[data-desk-words]") {
        let found = fits(&item.get_attribute("data-desk-words").unwrap_or_default());
        set_attr(&item, "hidden", (!found).then_some(""));
        left += u32::from(found);
    }
    for group in all::<Element>(root, ".desk-bus[data-desk-group]") {
        let empty = group.query_selector("li:not([hidden])").ok().flatten().is_none();
        set_attr(&group, "hidden", empty.then_some(""));
    }
    for extra in all::<Element>(root, "[data-desk-extras], [data-desk-signin]") {
        set_attr(&extra, "hidden", (!terms.is_empty()).then_some(""));
    }
    if let Some(empty) = find::<Element>(root, "[data-desk-empty]") {
        set_attr(&empty, "hidden", (left > 0 || terms.is_empty()).then_some(""));
        let words = empty.get_attribute("data-words").unwrap_or_default();
        empty.set_text_content(Some(&words.replace("%s", query)));
    }
}

/* ── What is chosen ──────────────────────────────────────────────────────── */

fn prefs_dark() -> bool {
    super::motion::media("(prefers-color-scheme: dark)")
}

fn user_theme() -> Option<Value> {
    storage::read_json::<Value>(USER_THEME).filter(|theme| theme["vars"].is_object())
}

fn access_prefs() -> Map<String, Value> {
    access::parsed(&storage::read_json::<Value>(ACCESS).unwrap_or_default())
}

/// What a control should show: this device's copy, which the account's has been written over.
fn current(key: &str) -> String {
    let stored = |name: &str, fallback: &str| storage::read(name).unwrap_or_else(|| fallback.to_owned());
    let on = |yes: bool| if yes { "on" } else { "off" }.to_owned();
    match key {
        "theme" if appearance::night_for_now() => "graphite".to_owned(),
        "theme" => match user_theme() {
            Some(theme) => theme["id"].as_str().unwrap_or_default().to_owned(),
            None => stored("rmh-style", if prefs_dark() { "graphite" } else { "default" }),
        },
        "sync" => on(storage::read(SYNC).as_deref() != Some("0")),
        "color" => stored("rmh-color-vision", "none"),
        "readable" => on(storage::read("rmh-readable-font").as_deref() == Some("1")),
        "main" => stored("rmh-font-main", "neue-montreal"),
        "reading" => stored("rmh-font-reading", "same"),
        "mono" => stored("rmh-font-mono", "dm-mono"),
        "motion" => stored("rmh-jelly-motion", "lively"),
        "saver" => stored("rmh-data-saver", "auto"),
        "tilt" => on(storage::read("rmh-motion-ok").as_deref() == Some("1")),
        "shake" | "activity" | "bedtime" => on(access_prefs().get(key) == Some(&Value::Bool(true))),
        "badge" => on(storage::read("rmh-tab-badge").as_deref() != Some("0")),
        _ => access_prefs().get(key).and_then(Value::as_str).unwrap_or_default().to_owned(),
    }
}

fn put(root: &Element, key: &str, value: &str) {
    for control in all::<Element>(root, &["[data-pref=\"", key, "\"]"].concat()) {
        if let Some(select) = control.dyn_ref::<HtmlSelectElement>() {
            select.set_value(value);
        } else if let Some(radio) = control.dyn_ref::<HtmlInputElement>() {
            radio.set_checked(radio.value() == value);
        } else {
            turn_switch(&control, value == "on");
        }
        let _ = control.remove_attribute("disabled");
    }
    if key == "color" {
        for hint in all::<Element>(root, "[data-hint-for]") {
            set_attr(&hint, "hidden", (hint.get_attribute("data-hint-for").as_deref() != Some(value)).then_some(""));
        }
    }
}

/// Turns a switch and the word beside it.
pub(super) fn turn_switch(control: &Element, on: bool) {
    set_attr(control, "aria-checked", Some(if on { "true" } else { "false" }));
    set_attr(control, "class", Some(&crate::ui::history::switch_class(on)));
    if let Some(thumb) = control.first_element_child() {
        set_attr(&thumb, "class", Some(crate::ui::history::thumb_class(on)));
    }
    if let Some(word) = control.previous_element_sibling() {
        let said = word.get_attribute(if on { "data-on" } else { "data-off" });
        word.set_text_content(said.as_deref());
    }
}

const KEYS: [&str; 20] = [
    "badge",
    "bedtime",
    "theme",
    "sync",
    "color",
    "readable",
    "main",
    "reading",
    "mono",
    "motion",
    "saver",
    "tilt",
    "spacing",
    "weekStart",
    "numberFormat",
    "captionSize",
    "captionBg",
    "shake",
    "activity",
    "language",
];

fn show(root: &Element) {
    for key in KEYS {
        if key != "language" {
            put(root, key, &current(key));
        }
    }
    number_preview(root);
    only(root);
}

/// Rows only some devices have.
fn only(root: &Element) {
    let has = |object: &str, method: &str| {
        let kind = field(&window(), object);
        !kind.is_undefined() && field(&kind, method).is_function()
    };
    let phone = !field(&window(), "DeviceMotionEvent").is_undefined()
        && super::motion::media("(pointer: coarse) and (hover: none)");
    let activity = !field(&window(), "Notification").is_undefined()
        && !field(&window().navigator(), "serviceWorker").is_undefined();
    let open = [
        ("tilt", has("DeviceOrientationEvent", "requestPermission")),
        ("shake", phone),
        ("activity", activity),
        ("comfort", phone || activity),
    ];
    for (name, there) in open {
        for row in all::<Element>(root, &["[data-only=", name, "]"].concat()) {
            set_attr(&row, "hidden", (!there).then_some(""));
        }
    }
}

fn number_preview(root: &Element) {
    let Some(line) = find::<Element>(root, "[data-number-preview]") else { return };
    let chosen = current("numberFormat");
    let locale = if chosen == "auto" { super::page_locale().code.to_owned() } else { chosen };
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"maximumFractionDigits".into(), &JsValue::from_f64(1.0));
    let format = js_sys::Intl::NumberFormat::new(&js_sys::Array::of1(&locale.into()), &options).format();
    let number = format.call1(&JsValue::NULL, &JsValue::from_f64(1_234_567.8)).ok().and_then(|v| v.as_string());
    let words = line.get_attribute("data-number-preview").unwrap_or_default();
    line.set_text_content(Some(&words.replace("%s", &number.unwrap_or_default())));
}

/* ── A choice ────────────────────────────────────────────────────────────── */

thread_local! {
    /// How many times each setting has been changed here, so a late failure does not undo a newer choice.
    static TURNS: RefCell<HashMap<String, u32>> = RefCell::default();
}

fn turn(key: &str) -> u32 {
    TURNS.with_borrow_mut(|turns| {
        let turn = turns.entry(key.to_owned()).or_default();
        *turn += 1;
        *turn
    })
}

fn latest(key: &str) -> u32 {
    TURNS.with_borrow(|turns| turns.get(key).copied().unwrap_or(0))
}

/// The words the form keeps for what it says.
fn word(root: &Element, name: &str) -> String {
    find::<Element>(root, "[data-desk-said]").and_then(|words| words.get_attribute(name)).unwrap_or_default()
}

fn say(root: &Element, key: &str, text: &str, bad: bool) {
    let selector = ["[data-row=\"", key, "\"] [data-said]"].concat();
    for line in all::<Element>(root, &selector) {
        line.set_text_content(Some(text));
        set_attr(&line, "data-bad", bad.then_some(""));
    }
}

fn why(root: &Element, error: &ApiError) -> String {
    match &error.message {
        Some(message) if error.status > 0 => message.clone(),
        _ if error.status > 0 => error.status.to_string(),
        _ => word(root, "data-lost"),
    }
}

fn failed(root: &Element, key: &str, reason: &str) {
    let text = word(root, "data-failed").replace("%s", reason);
    say(root, key, &text, true);
    toast::error(text);
}

fn chosen(root: &Element, key: &str, value: String) {
    let before = current(key);
    if key == "language" {
        return super::overlays::language::switch(&value);
    }
    if before == value && key != "theme" {
        return;
    }
    let mine = turn(key);
    say(root, key, "", false);
    match key {
        "theme" => theme(root.clone(), before, value, mine),
        "sync" => sync(root.clone(), value == "on", mine),
        "main" | "reading" | "mono" | "color" | "readable" | "motion" => {
            look(root.clone(), key.to_owned(), before, value, mine)
        }
        "tilt" | "shake" | "activity" => asked(root.clone(), key.to_owned(), value == "on"),
        _ => {
            device(key, &value);
            put(root, key, &value);
            if key == "numberFormat" {
                number_preview(root);
            }
            kept(root, key, &value);
        }
    }
}

/// A device's own setting: saved unless the browser keeps nothing.
fn kept(root: &Element, key: &str, value: &str) {
    let ok = current(key) == value;
    say(root, key, &word(root, if ok { "data-saved" } else { "data-unkept" }), !ok);
}

/// Data saver and the access settings, which no account holds.
fn device(key: &str, value: &str) {
    let Some(html) = appearance::root() else { return };
    if key == "badge" {
        if value == "on" {
            storage::remove("rmh-tab-badge");
        } else {
            storage::write("rmh-tab-badge", "0");
        }
        announce("rmh:tab-badge-pref");
        return;
    }
    if key == "saver" {
        if value == "auto" {
            storage::remove("rmh-data-saver");
            // `auto` is the absence of a choice: no cookie.
            appearance::cookie("rmh-data-saver=; path=/; max-age=0; samesite=lax");
        } else {
            storage::write("rmh-data-saver", value);
            appearance::cookie(&["rmh-data-saver=", value, "; path=/; max-age=31536000; samesite=lax"].concat());
        }
        announce("rmh:data-saver");
        return;
    }
    let mut prefs = access_prefs();
    let new = if matches!(key, "shake" | "activity" | "bedtime") { json!(value == "on") } else { json!(value) };
    prefs.insert(key.to_owned(), new);
    let text = |name: &str| prefs.get(name).and_then(Value::as_str).unwrap_or_default().to_owned();
    let (level, size, back) = (text("spacing"), text("captionSize"), text("captionBg"));
    storage::write_json(ACCESS, &prefs);
    // `applyAccessPrefs`; bedtime is the notifications page's and stays as the page found it.
    let css = html.unchecked_ref::<HtmlElement>().style();
    let spaced = access::spacing(&level);
    set_attr(&html, "data-text-spacing", spaced.is_some().then_some(level.as_str()));
    for (at, name) in ["--rmh-ts-lh", "--rmh-ts-ls", "--rmh-ts-ws"].into_iter().enumerate() {
        let _ = match spaced {
            Some(values) => css.set_property(name, values[at]),
            None => css.remove_property(name).map(|_| ()),
        };
    }
    let _ = css.set_property("--rmh-cue-scale", access::cue_scale(&size));
    let _ = css.set_property("--rmh-cue-bg", access::cue_back(&back));
    if key == "bedtime" {
        if value == "on" {
            super::bedtime::check();
        } else {
            let _ = html.remove_attribute("data-bedtime");
        }
    }
    announce("rmh:access-prefs");
}

fn announce(name: &str) {
    if let Ok(event) = Event::new(name) {
        let _ = window().dispatch_event(&event);
    }
}

/// Puts one of the account's columns on the page and in this browser (`Providers.tsx`).
fn apply(key: &str, value: &str, data: Option<&ShellData>) {
    let Some(html) = appearance::root() else { return };
    let keep = |name: &str, own: Option<&str>| match own {
        Some(own) => storage::write(name, own),
        None => storage::remove(name),
    };
    match key {
        "readable" => {
            let on = value == "on";
            let _ = html.class_list().toggle_with_force("readable-font", on);
            keep("rmh-readable-font", on.then_some("1"));
        }
        "color" => {
            let own = (value != "none").then_some(value);
            set_attr(&html, "data-color-vision", own);
            keep("rmh-color-vision", own);
        }
        "motion" => {
            let own = (value != "lively").then_some(value);
            set_attr(&html, "data-jelly-motion", own);
            keep("rmh-jelly-motion", own);
        }
        _ => {
            let fallback = match key {
                "main" => "neue-montreal",
                "mono" => "dm-mono",
                _ => "same",
            };
            let own = (value != fallback).then_some(value);
            set_attr(&html, &["data-font-", key].concat(), own);
            keep(&["rmh-font-", key].concat(), own);
            fonts_cookie();
            let id = if value == "same" { current("main") } else { value.to_owned() };
            if let Some(href) = data.and_then(|d| d.sheets.get(&id)).filter(|href| !href.is_empty()) {
                appearance::sheet(href);
            }
        }
    }
}

/// `formatFontsCookie`: the server draws the same faces next time.
fn fonts_cookie() {
    let ids = [current("main"), current("reading"), current("mono")];
    appearance::cookie(&if ids == ["neue-montreal", "same", "dm-mono"] {
        "rmh-fonts=; Max-Age=0; Path=/; SameSite=Lax".to_owned()
    } else {
        ["rmh-fonts=", &ids.join("."), "; Max-Age=31536000; Path=/; SameSite=Lax"].concat()
    });
}

fn column(key: &str) -> &'static str {
    match key {
        "color" => "colorVision",
        "readable" => "readableFont",
        "motion" => "jellyMotion",
        "main" => "fontMain",
        "reading" => "fontReading",
        "mono" => "fontMono",
        _ => "style",
    }
}

async fn send(key: &str, value: &str) -> Result<(), ApiError> {
    let value = if key == "readable" { json!(value == "on") } else { json!(value) };
    api::send::<Value>("PUT", PREFS, &json!({ column(key): value })).await.map(|_| ())
}

fn look(root: Element, key: String, before: String, value: String, mine: u32) {
    let stamped = storage::read(CHANGED_AT);
    put(&root, &key, &value);
    leptos::task::spawn_local(async move {
        let fonts = matches!(key.as_str(), "main" | "reading" | "mono");
        let data = if fonts { shell_data::load().await } else { None };
        if fonts {
            face(&root, &value, data.as_deref()).await;
        }
        if latest(&key) != mine {
            return;
        }
        storage::write(CHANGED_AT, &dom::number(js_sys::Date::now()));
        apply(&key, &value, data.as_deref());
        if !appearance::synced() {
            return kept(&root, &key, &value);
        }
        match send(&key, &value).await {
            Ok(()) => say(&root, &key, &word(&root, "data-saved"), false),
            Err(error) if latest(&key) == mine => {
                apply(&key, &before, data.as_deref());
                match stamped {
                    Some(at) => storage::write(CHANGED_AT, &at),
                    None => storage::remove(CHANGED_AT),
                }
                put(&root, &key, &before);
                failed(&root, &key, &why(&root, &error));
            }
            Err(_) => {}
        }
    });
}

/// The face's files, before the page changes to it (`loadFontFace`): three seconds, then regardless.
async fn face(root: &Element, id: &str, data: Option<&ShellData>) {
    let Some(data) = data else { return };
    let Some(href) = data.sheets.get(id).filter(|href| !href.is_empty()) else { return };
    appearance::sheet(href);
    // The families' names are the ones the list shows, but for two.
    let family = match id {
        "charter" => Some("Charis SIL".to_owned()),
        "neue-montreal" => Some("PP Neue Montreal".to_owned()),
        _ => find::<Element>(root, &["option[value=\"", id, "\"]"].concat()).and_then(|o| o.text_content()),
    };
    let Some(family) = family else { return };
    let fonts = field(&document(), "fonts");
    let load = field(&fonts, "load");
    let Some(load) = load.dyn_ref::<js_sys::Function>() else { return };
    let Ok(loading) = load.call1(&fonts, &["1em \"", &family, "\""].concat().into()) else { return };
    let late = js_sys::Promise::new(&mut |done, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, 3000);
    });
    let _ = JsFuture::from(js_sys::Promise::race(&js_sys::Array::of2(&loading, &late))).await;
}

/* ── The theme ───────────────────────────────────────────────────────────── */

fn edition(id: &str, data: &ShellData) {
    let (Some(html), Some(style)) = (appearance::root(), data.styles.iter().find(|s| s.id == id)) else { return };
    if let Some(theme) = user_theme() {
        appearance::unpaint(&html, &theme);
    }
    storage::remove(USER_THEME);
    let _ = html.remove_attribute("data-user-theme");
    storage::write("rmh-style", id);
    appearance::by_hand();
    appearance::apply_style(style, &data.styles);
}

/// An owned theme, derived by the server and worn on this device alone.
async fn wear(id: &str) -> Result<(), ApiError> {
    let path = ["/api/themes/", &String::from(js_sys::encode_uri_component(id)), "/applied"].concat();
    let made = api::get::<Value>(&path).await?;
    let (Some(vars), Some(bg), Some(html)) = (made["vars"].as_object(), made["bg"].as_str(), appearance::root()) else {
        return Err(ApiError { status: 200, message: None });
    };
    if let Some(old) = user_theme() {
        appearance::unpaint(&html, &old);
    }
    storage::write_json(USER_THEME, &made);
    appearance::by_hand();
    let kind = if id.starts_with("official:") { "official" } else { "community" };
    set_attr(&html, "data-user-theme", Some(kind));
    appearance::paint_theme(&html, vars, bg);
    Ok(())
}

fn theme(root: Element, before: String, value: String, mine: u32) {
    if before == value && storage::read("rmh-style").is_some() && !appearance::night_for_now() {
        return;
    }
    let stamped = storage::read(CHANGED_AT);
    put(&root, "theme", &value);
    leptos::task::spawn_local(async move {
        let Some(data) = shell_data::load().await else {
            put(&root, "theme", &before);
            return failed(&root, "theme", &word(&root, "data-lost"));
        };
        let builtin = data.styles.iter().any(|s| s.id == value);
        if !builtin {
            match wear(&value).await {
                Ok(()) => say(&root, "theme", &word(&root, "data-saved"), false),
                Err(error) => {
                    put(&root, "theme", &current("theme"));
                    failed(&root, "theme", &why(&root, &error));
                }
            }
            return;
        }
        let was = user_theme();
        let chosen_style = storage::read("rmh-style");
        storage::write(CHANGED_AT, &dom::number(js_sys::Date::now()));
        edition(&value, &data);
        if !appearance::synced() {
            return say(&root, "theme", &word(&root, "data-saved"), false);
        }
        match send("style", &value).await {
            Ok(()) => say(&root, "theme", &word(&root, "data-saved"), false),
            Err(error) if latest("theme") == mine => {
                match stamped {
                    Some(at) => storage::write(CHANGED_AT, &at),
                    None => storage::remove(CHANGED_AT),
                }
                if let Some(theme) = was {
                    let _ = wear(theme["id"].as_str().unwrap_or_default()).await;
                } else {
                    edition(&before, &data);
                }
                // A device that had chosen nothing has chosen nothing still.
                if chosen_style.is_none() {
                    storage::remove("rmh-style");
                }
                put(&root, "theme", &current("theme"));
                failed(&root, "theme", &why(&root, &error));
            }
            Err(_) => {}
        }
    });
}

/* ── Sync ────────────────────────────────────────────────────────────────── */

fn set_sync(on: bool) {
    if on {
        storage::remove(SYNC);
        appearance::cookie("rmh-appearance-sync=; Max-Age=0; Path=/; SameSite=Lax");
    } else {
        storage::write(SYNC, "0");
        appearance::cookie("rmh-appearance-sync=0; Max-Age=31536000; Path=/; SameSite=Lax");
    }
}

/// Turning sync on settles the two sides first, newest wins, and stays off if either half fails
/// (`enableAppearanceSync`).
fn sync(root: Element, on: bool, mine: u32) {
    put(&root, "sync", if on { "on" } else { "off" });
    if !on {
        set_sync(false);
        return kept(&root, "sync", "off");
    }
    if let Some(switch) = find::<Element>(&root, "[data-pref=sync]") {
        set_attr(&switch, "disabled", Some(""));
    }
    leptos::task::spawn_local(async move {
        let done = settle().await;
        if latest("sync") != mine {
            return;
        }
        match done {
            Ok(()) => {
                set_sync(true);
                show(&root);
                say(&root, "sync", &word(&root, "data-saved"), false);
            }
            Err(()) => {
                put(&root, "sync", "off");
                let text = word(&root, "data-sync-failed");
                say(&root, "sync", &text, true);
                toast::error(text);
            }
        }
    });
}

async fn settle() -> Result<(), ()> {
    let account = api::get::<Value>(PREFS).await.map_err(drop)?;
    let account = account.is_object().then_some(account);
    let data = shell_data::load().await.ok_or(())?;
    // Only what this browser has stored: sending a default would reset what other devices chose.
    let mut device = Map::new();
    let pairs = [
        ("style", "rmh-style"),
        ("colorVision", "rmh-color-vision"),
        ("jellyMotion", "rmh-jelly-motion"),
        ("fontMain", "rmh-font-main"),
        ("fontReading", "rmh-font-reading"),
        ("fontMono", "rmh-font-mono"),
    ];
    for (column, key) in pairs {
        if let Some(value) = storage::read(key) {
            device.insert(column.to_owned(), json!(value));
        }
    }
    device.insert("readableFont".to_owned(), json!(current("readable") == "on"));
    let time = |value: &Value| value.as_str().map(js_sys::Date::parse).filter(|at| at.is_finite());
    let account_at = account.as_ref().and_then(|a| time(&a["updatedAt"]));
    let changed = storage::read(CHANGED_AT).and_then(|at| at.parse::<f64>().ok()).filter(|&at| at > 0.0);
    let newer = matches!((changed, account_at), (Some(mine), Some(theirs)) if mine > theirs);
    let (push, take) = access::merge(&device, newer, account.as_ref().filter(|_| account_at.is_some()));
    if !push.is_empty() {
        api::send::<Value>("PUT", PREFS, &push).await.map_err(drop)?;
    }
    for (name, value) in &take {
        let text = value.as_str().unwrap_or_default();
        match name.as_str() {
            "style" if data.styles.iter().any(|s| s.id == text) && user_theme().is_none() => edition(text, &data),
            "readableFont" => apply("readable", if *value == Value::Bool(true) { "on" } else { "off" }, None),
            "colorVision" => apply("color", text, None),
            "jellyMotion" => apply("motion", text, None),
            "fontMain" => apply("main", text, Some(&data)),
            "fontReading" => apply("reading", text, Some(&data)),
            "fontMono" => apply("mono", text, Some(&data)),
            _ => {}
        }
    }
    Ok(())
}

/* ── What the system asks about first ────────────────────────────────────── */

/// `requestPermission()` of a browser object: whether it was granted, or there is nothing to ask.
async fn granted(object: &str) -> bool {
    let kind = field(&window(), object);
    let ask = field(&kind, "requestPermission");
    let Some(ask) = ask.dyn_ref::<js_sys::Function>() else { return true };
    let Ok(answer) = ask.call0(&kind) else { return false };
    let answer = JsFuture::from(js_sys::Promise::resolve(&answer)).await;
    answer.ok().and_then(|a| a.as_string()).as_deref() == Some("granted")
}

fn asked(root: Element, key: String, on: bool) {
    leptos::task::spawn_local(async move {
        let object = match key.as_str() {
            "tilt" => "DeviceOrientationEvent",
            "shake" => "DeviceMotionEvent",
            _ => "Notification",
        };
        let only = find::<Element>(&root, &["[data-only=", &key, "]"].concat());
        let told = |name: &str| only.as_ref().and_then(|row| row.get_attribute(name)).unwrap_or_default();
        let held = key == "activity"
            && field(&field(&window(), "Notification"), "permission").as_string().as_deref() == Some("granted");
        if on && !held && !granted(object).await {
            toast::error(told("data-denied"));
            return;
        }
        let value = if on { "on" } else { "off" };
        match key.as_str() {
            "tilt" => {
                if on {
                    storage::write("rmh-motion-ok", "1");
                    toast::success(told("data-enabled"));
                } else {
                    storage::remove("rmh-motion-ok");
                }
                // A game already running listens or stops.
                let detail = web_sys::CustomEventInit::new();
                detail.set_detail(&JsValue::from_bool(on));
                if let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict("rmh:tilt-consent", &detail) {
                    let _ = window().dispatch_event(&event);
                }
            }
            _ => {
                if key == "shake"
                    && on
                    && !field(&field(&window(), "DeviceMotionEvent"), "requestPermission").is_undefined()
                {
                    storage::write("rmh-shake-ok", "1");
                }
                device(&key, value);
            }
        }
        put(&root, &key, value);
        kept(&root, &key, value);
    });
}
