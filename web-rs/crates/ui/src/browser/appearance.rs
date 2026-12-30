//! The reader's look on this device and on their account (`components/Providers.tsx`, `lib/appearance`). The pre-paint
//! script has already set the page from this browser's copy; what is here takes the account's word, and saves a change.

use crate::calc::upkeep::THEME_DERIVATION;
use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlDocument, HtmlElement};

use super::dom::set_attr;
use super::shell_data::{self, ShellData, Style};
use super::{api, storage};

const STYLE_KEY: &str = "rmh-style";
const SYNC_KEY: &str = "rmh-appearance-sync";
pub(super) const PREFS: &str = "/api/preferences/appearance";
pub(super) const CHANGED_AT: &str = "rmh-appearance-changed-at";
/// `lib/appearance/night-key.ts`.
const NIGHT: &str = "rmh-appearance-night";

/// The page is in Night because something else darkens light pages here, whatever is saved (`lib/appearance/overpaint.ts`).
pub(super) fn night_for_now() -> bool {
    storage::read(NIGHT).and_then(|until| until.parse::<f64>().ok()).is_some_and(|until| until > js_sys::Date::now())
}

/// The reader picked an edition or a theme: for a day it is shown, whatever else is at work on the page.
pub(super) fn by_hand() {
    storage::write(NIGHT, &super::dom::number(-js_sys::Date::now() - 864e5));
}

pub(super) fn root() -> Option<HtmlElement> {
    document().document_element().map(JsCast::unchecked_into)
}

pub(super) fn synced() -> bool {
    super::member().is_some() && storage::read(SYNC_KEY).as_deref() != Some("0")
}

/// `#rrggbb` is dark when it is under half as bright as white (`colorSchemeForBackground`).
fn dark(bg: &str) -> bool {
    let channel = |at: usize| {
        let value = bg.get(at..at + 2).and_then(|hex| u8::from_str_radix(hex, 16).ok()).unwrap_or(255);
        let part = f64::from(value) / 255.0;
        if part <= 0.040_45 { part / 12.92 } else { js_sys::Math::pow((part + 0.055) / 1.055, 2.4) }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5) < 0.5
}

/// Light is meant to be light: without `only` a browser that darkens light pages does so (`lib/prepaint/theme.ts`). One
/// that does not know the word keeps the plain value.
fn scheme(css: &web_sys::CssStyleDeclaration, dark: bool) {
    let _ = css.set_property("color-scheme", if dark { "dark" } else { "light" });
    if !dark {
        let _ = css.set_property("color-scheme", "light only");
    }
}

/// Puts an edition on the page. A bought theme stays on top of it, and so does [`night_for_now`].
pub(super) fn apply_style(style: &Style, all: &[Style]) {
    let Some(html) = root() else { return };
    if html.has_attribute("data-user-theme") || night_for_now() {
        return;
    }
    let classes = html.class_list();
    for other in all {
        let _ = classes.remove_1(&["style-", &other.id].concat());
    }
    if style.id != "default" {
        let _ = classes.add_1(&["style-", &style.id].concat());
    }
    let css = html.style();
    let _ = css.set_property("background-color", &style.bg);
    scheme(&css, dark(&style.bg));
    let _ = html.remove_attribute("data-app-dark");
    if let Some(body) = document().body() {
        let _ = body.style().set_property("background-color", "");
    }
    // The page's ground, mixed from the edition's (`sheets/ground.css`).
    let ground =
        window().get_computed_style(&html).ok().flatten().and_then(|s| s.get_property_value("background-color").ok());
    paint_bar(ground.as_deref().unwrap_or(&style.bg), classes.contains("ios-webkit"));
}

/// The browser's own chrome takes the ground's colour, except on iOS, where it would cover the page's.
fn paint_bar(bg: &str, ios: bool) {
    let marked = document().query_selector(r#"meta[name="theme-color"][data-rmh-theme]"#).ok().flatten();
    match marked {
        Some(meta) if ios => meta.remove(),
        Some(meta) => set_attr(&meta, "content", Some(bg)),
        None if ios => {}
        None => {
            let (Ok(meta), Some(head)) = (document().create_element("meta"), document().head()) else { return };
            set_attr(&meta, "name", Some("theme-color"));
            set_attr(&meta, "content", Some(bg));
            set_attr(&meta, "data-rmh-theme", Some(""));
            let _ = head.append_child(&meta);
        }
    }
}

fn save(style: &str) {
    let body = json!({ "style": style });
    leptos::task::spawn_local(async move {
        let _ = api::send::<Value>("PUT", PREFS, &body).await;
    });
}

/// The reader chose an edition here.
pub fn choose(data: &ShellData, id: &str) {
    let Some(style) = data.styles.iter().find(|s| s.id == id) else { return };
    storage::write(CHANGED_AT, &super::dom::number(js_sys::Date::now()));
    storage::write(STYLE_KEY, &style.id);
    by_hand();
    apply_style(style, &data.styles);
    if synced() {
        save(&style.id);
    }
}

/// A device with no choice of its own turns with the system's light and dark.
pub fn follow_device() {
    let Ok(Some(dark)) = window().match_media("(prefers-color-scheme: dark)") else { return };
    let system = dark.clone();
    crate::browser::listen(&dark, "change", false, move |_| {
        if storage::read(STYLE_KEY).is_some() {
            return;
        }
        let id = if system.matches() { "graphite" } else { "default" };
        leptos::task::spawn_local(async move {
            let Some(data) = shell_data::load().await else { return };
            if let Some(style) = data.styles.iter().find(|s| s.id == id) {
                apply_style(style, &data.styles);
            }
        });
    });
}

pub(super) fn cookie(value: &str) {
    let _ = document().unchecked_into::<HtmlDocument>().set_cookie(value);
}

fn toggle_key(key: &str, value: Option<&str>) {
    match value {
        Some(value) => storage::write(key, value),
        None => storage::remove(key),
    }
}

fn fonts(html: &Element, data: &ShellData, account: &Value) {
    let mut chosen = Vec::new();
    for (slot, column) in [("main", "fontMain"), ("reading", "fontReading"), ("mono", "fontMono")] {
        let attr = ["data-font-", slot].concat();
        let key = ["rmh-font-", slot].concat();
        let fallback = data.fonts.defaults.get(slot).cloned().unwrap_or_default();
        let fits = |id: &str| {
            let list = if slot == "mono" { &data.fonts.mono } else { &data.fonts.text };
            list.iter().any(|f| f == id) || (slot == "reading" && id == "same")
        };
        // The account's choice, else this device's.
        let value = account[column]
            .as_str()
            .map(str::to_owned)
            .filter(|id| fits(id))
            .or_else(|| html.get_attribute(&attr).filter(|id| fits(id)))
            .unwrap_or_else(|| fallback.clone());
        let own = (value != fallback).then_some(value.as_str());
        set_attr(html, &attr, own);
        toggle_key(&key, own);
        chosen.push((slot, value, fallback));
    }
    let main = chosen[0].1.clone();
    for (_, value, _) in &chosen {
        let id = if value == "same" { &main } else { value };
        if let Some(href) = data.sheets.get(id).filter(|href| !href.is_empty()) {
            sheet(href);
        }
    }
    let written = if chosen.iter().all(|(_, value, fallback)| value == fallback) {
        "rmh-fonts=; Max-Age=0; Path=/; SameSite=Lax".to_owned()
    } else {
        // `formatFontsCookie`.
        let ids: Vec<&str> = chosen.iter().map(|(_, value, _)| value.as_str()).collect();
        ["rmh-fonts=", &ids.join("."), "; Max-Age=31536000; Path=/; SameSite=Lax"].concat()
    };
    cookie(&written);
}

pub(super) fn sheet(href: &str) {
    let selector = [r#"link[rel="stylesheet"][href=""#, href, r#""]"#].concat();
    if document().query_selector(&selector).ok().flatten().is_some() {
        return;
    }
    let (Ok(link), Some(head)) = (document().create_element("link"), document().head()) else { return };
    set_attr(&link, "rel", Some("stylesheet"));
    set_attr(&link, "href", Some(href));
    let _ = head.append_child(&link);
}

/// Takes what the account has saved. A device that has chosen an edition the account has none for gives it that one.
pub async fn pull() {
    if !synced() {
        return;
    }
    let before = storage::read(CHANGED_AT);
    let Ok(account) = api::get::<Value>(PREFS).await else { return };
    let Some(data) = shell_data::load().await else { return };
    let Some(html) = root() else { return };
    // A choice made while the account was asked is newer than its answer.
    if storage::read(CHANGED_AT) != before {
        return;
    }
    let remote = account["style"].as_str().and_then(|id| data.styles.iter().find(|s| s.id == id));
    let local = storage::read(STYLE_KEY);
    match remote {
        Some(style) if local.as_deref() != Some(&style.id) => {
            storage::write(STYLE_KEY, &style.id);
            apply_style(style, &data.styles);
        }
        Some(_) => {}
        None => {
            if let Some(local) = local {
                save(&local);
            }
        }
    }
    if let Some(on) = account["readableFont"].as_bool() {
        let _ = html.class_list().toggle_with_force("readable-font", on);
        toggle_key("rmh-readable-font", on.then_some("1"));
    }
    if let Some(mode @ ("none" | "deuteranopia" | "protanopia" | "tritanopia")) = account["colorVision"].as_str() {
        let own = (mode != "none").then_some(mode);
        set_attr(&html, "data-color-vision", own);
        toggle_key("rmh-color-vision", own);
    }
    if let Some(level @ ("lively" | "still")) = account["jellyMotion"].as_str() {
        let own = (level != "lively").then_some(level);
        set_attr(&html, "data-jelly-motion", own);
        toggle_key("rmh-jelly-motion", own);
    }
    fonts(&html, &data, &account);
    // Settings shows what is on the page.
    if let Ok(event) = web_sys::Event::new("rmh:appearance") {
        let _ = window().dispatch_event(&event);
    }
}

pub(super) const USER_THEME: &str = "rmh-user-theme";

/// A bought theme cached by an older derivation is derived afresh and painted. A theme that is gone, or no answer,
/// leaves the cache: the old look beats no look.
pub async fn refresh_theme() {
    let Some(kept) = storage::read_json::<Value>(USER_THEME) else { return };
    if kept["dv"].as_u64() == Some(THEME_DERIVATION) || !kept["vars"].is_object() {
        return;
    }
    let Some(id) = kept["id"].as_str() else { return };
    let path = ["/api/themes/", &String::from(js_sys::encode_uri_component(id)), "/applied"].concat();
    let Ok(made) = api::get::<Value>(&path).await else { return };
    // It may have been switched or taken off meanwhile.
    if storage::read_json::<Value>(USER_THEME).is_none_or(|now| now["id"] != kept["id"]) {
        return;
    }
    let (Some(vars), Some(bg), Some(html)) = (made["vars"].as_object(), made["bg"].as_str(), root()) else { return };
    storage::write_json(USER_THEME, &made);
    // Painted only where the cached one is: an app's own screen keeps its palette.
    if !html.has_attribute("data-user-theme") {
        return;
    }
    unpaint(&html, &kept);
    paint_theme(&html, vars, bg);
}

/// Takes a bought theme's colours off the root.
pub(super) fn unpaint(html: &HtmlElement, theme: &Value) {
    let css = html.style();
    for name in theme["vars"].as_object().into_iter().flat_map(|old| old.keys()) {
        let _ = css.remove_property(name);
    }
}

pub(super) fn paint_theme(html: &HtmlElement, vars: &serde_json::Map<String, Value>, bg: &str) {
    let css = html.style();
    for (name, value) in vars {
        let _ = css.set_property(name, value.as_str().unwrap_or_default());
    }
    let _ = css.set_property("background-color", bg);
    scheme(&css, dark(bg));
    let _ = html.class_list().toggle_with_force("style-graphite", dark(bg));
    paint_bar(bg, html.class_list().contains("ios-webkit"));
}
