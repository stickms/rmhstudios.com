//! /advent, /exchange, /exchange/$id and a shared trade: doors opened, exchanges made and run, gifts sent, the mixtape,
//! the times written in the reader's own zone, and the trade's link copied.

use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlButtonElement, HtmlInputElement};

use super::dom::{act, all, esc, find, set_attr};
use super::{api, document, listen};
use crate::address::segment;
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, markup};
use crate::islands::toast;

const MAX_TRACKS: usize = 10;

pub fn attach() {
    let Some(body) = document().body() else { return };
    times(&body);
    for root in all::<Element>(&body, "[data-gift]") {
        bind(root);
    }
}

fn bind(root: Element) {
    picked(&root);
    // What was typed before this part arrived counts.
    check(&root);
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        let Some(name) = act(&event) else { return };
        let Some(button) = closest(event.target(), "[data-act]") else { return };
        match name.as_str() {
            "open-door" => open_door(held.clone(), button),
            "copy-link" => copy(&button),
            "join" => change(&held, "POST", "/join", None),
            "leave" => change(&held, "DELETE", "/join", None),
            "draw" => change(&held, "POST", "/draw", None),
            "cancel" => change(&held, "DELETE", "", None),
            "exclude" => exclude(&held),
            "save-tracks" => save_tracks(held.clone(), button),
            "add-track" => add_track(&held, &button),
            "drop-track" => drop_track(&held, &button),
            _ => {}
        }
    });
    let held = root.clone();
    listen(&root, "input", false, move |_| check(&held));
    let held = root.clone();
    listen(&root, "change", false, move |_| check(&held));
    let held = root.clone();
    listen(&root, "submit", true, move |event| {
        event.prevent_default();
        let Some(form) = closest(event.target(), "form") else { return };
        if form.has_attribute("data-create") {
            create(&form);
        } else if form.has_attribute("data-give") {
            give(held.clone(), &form);
        } else if form.has_attribute("data-search") {
            search(&held, &form);
        }
    });
}

fn closest(target: Option<web_sys::EventTarget>, selector: &str) -> Option<Element> {
    target?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn value(within: &Element, selector: &str) -> String {
    let Some(control) = find::<Element>(within, selector) else { return String::new() };
    js_sys::Reflect::get(&control, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
}

fn disable(button: &Element, yes: bool) {
    set_attr(button, "disabled", yes.then_some(""));
}

/// The server writes times in UTC; here they become the reader's.
fn times(within: &Element) {
    let lang = Locale::current().code;
    for time in all::<Element>(within, "time[data-at]") {
        let Some(at) = time.get_attribute("datetime") else { continue };
        let date = js_sys::Date::new(&at.into());
        if date.get_time().is_nan() {
            continue;
        }
        let pairs: &[(&str, &str)] = if time.get_attribute("data-at").as_deref() == Some("short") {
            &[("month", "short"), ("day", "numeric"), ("hour", "2-digit"), ("minute", "2-digit"), ("hourCycle", "h23")]
        } else {
            &[("dateStyle", "medium"), ("timeStyle", "short")]
        };
        let options = js_sys::Object::new();
        for (key, value) in pairs {
            let _ = js_sys::Reflect::set(&options, &(*key).into(), &(*value).into());
        }
        time.set_text_content(Some(&String::from(date.to_locale_string(lang, &options))));
    }
}

fn copy(button: &Element) {
    let text = button.get_attribute("data-copy").unwrap_or_default();
    let done = button.get_attribute("data-done").unwrap_or_default();
    let failed = button.get_attribute("data-fail").unwrap_or_default();
    let write = leptos::prelude::window().navigator().clipboard().write_text(&text);
    spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(write).await {
            Ok(_) => toast::success(done),
            Err(_) => toast::error(failed),
        };
    });
}

/// The body as the server draws it now.
async fn again(root: &Element) {
    let Some(part) = root.get_attribute("data-part") else { return };
    let Ok(html) = api::part(&part).await else { return };
    // Songs picked and not saved yet stay picked.
    let tracks = find::<Element>(root, "[data-tracks]").and_then(|e| e.get_attribute("data-tracks"));
    root.set_inner_html(&html);
    if let (Some(editor), Some(tracks)) = (find::<Element>(root, "[data-tracks]"), tracks) {
        set_attr(&editor, "data-tracks", Some(&tracks));
    }
    picked(root);
    times(root);
}

#[derive(Deserialize)]
struct Opened {
    door: u32,
    coins: u32,
}

fn open_door(root: Element, button: Element) {
    if button.has_attribute("disabled") {
        return;
    }
    disable(&button, true);
    spawn_local(async move {
        let t = use_t("f-gifting");
        match api::act::<Opened>("POST", "/api/advent").await {
            Ok(got) => {
                let said = t.count(
                    "advent-opened",
                    "Door {{door}} opened: +{{coins}} coin",
                    "Door {{door}} opened: +{{coins}} coins",
                    got.coins as usize,
                );
                toast::success(
                    said.replace("{{door}}", &got.door.to_string()).replace("{{coins}}", &got.coins.to_string()),
                );
            }
            Err(refused) => {
                toast::error(if refused.message.as_deref() == Some("already-opened") {
                    t.s("advent-already", "You've already opened today's door")
                } else {
                    t.s("advent-error", "Couldn't open that door right now")
                });
                disable(&button, false);
            }
        }
        again(&root).await;
    });
}

/// Whether the forms can be sent, and what the gift button says it costs.
fn check(root: &Element) {
    if let Some(form) = find::<Element>(root, "form[data-create]") {
        let mixtape = value(&form, "input[name=kind]:checked") == "MIXTAPE";
        set_attr(&form, "data-kind", Some(if mixtape { "MIXTAPE" } else { "GIFT" }));
        if let Some(send) = find::<Element>(&form, "button[type=submit]") {
            let busy = send.has_attribute("data-busy");
            disable(&send, busy || made(&form).is_none());
        }
    }
    if let Some(form) = find::<Element>(root, "form[data-give]") {
        let amount = value(&form, "input[name=amount]").parse::<u32>().ok();
        let max = find::<HtmlInputElement>(&form, "input").and_then(|i| i.max().parse::<u32>().ok()).unwrap_or(10_000);
        let good = amount.filter(|n| (10..=max).contains(n));
        let Some(send) = find::<Element>(&form, "button[type=submit]") else { return };
        disable(&send, good.is_none() || send.has_attribute("data-busy"));
        let Some(label) = find::<Element>(&send, "span") else { return };
        let t = use_t("f-gifting");
        let said = match good {
            Some(n) => {
                t.count("result-send-amount", "Send {{count}} coin", "Send {{count}} coins", n as usize).into_owned()
            }
            None => t.s("result-send", "Send gift").to_owned(),
        };
        label.set_text_content(Some(&said));
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct New {
    kind: &'static str,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    budget: Option<i64>,
    draw_at: String,
    reveal_at: String,
}

/// The exchange the form describes, when it is one.
fn made(form: &Element) -> Option<New> {
    let mixtape = value(form, "input[name=kind]:checked") == "MIXTAPE";
    let title = value(form, "input[name=title]").trim().to_owned();
    let theme = value(form, "input[name=theme]").trim().to_owned();
    let budget = value(form, "input[name=budget]").parse::<i64>().ok();
    let moment = |name: &str| {
        let date = js_sys::Date::new(&JsValue::from_str(&value(form, name)));
        (!date.get_time().is_nan()).then_some(date)
    };
    let (draw, reveal) = (moment("input[name=drawAt]")?, moment("input[name=revealAt]")?);
    let good = title.chars().count() >= 3
        && reveal.get_time() > draw.get_time()
        && (mixtape || budget.is_some_and(|b| b >= 10));
    good.then(|| New {
        kind: if mixtape { "MIXTAPE" } else { "GIFT" },
        title,
        theme: (mixtape && !theme.is_empty()).then_some(theme),
        budget: if mixtape { None } else { budget },
        draw_at: draw.to_iso_string().into(),
        reveal_at: reveal.to_iso_string().into(),
    })
}

fn create(form: &Element) {
    let Some(send) = find::<Element>(form, "button[type=submit]") else { return };
    let Some(body) = made(form) else { return };
    if send.has_attribute("data-busy") {
        return;
    }
    set_attr(&send, "data-busy", Some(""));
    disable(&send, true);
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/gift-exchanges", &body).await {
            Ok(made) => {
                let id = made["id"].as_str().unwrap_or_default();
                super::go(&["/exchange/", &segment(id)].concat());
            }
            Err(refused) => {
                let t = use_t("f-gifting");
                toast::error(
                    refused.message.unwrap_or_else(|| t.s("create-error", "Couldn't create the exchange").to_owned()),
                );
                set_attr(&send, "data-busy", None);
                disable(&send, false);
            }
        }
    });
}

fn told(refused: api::ApiError) {
    let t = use_t("f-gifting");
    let lost = || t.s("exchange-failed", "That did not go through. Try again.").to_owned();
    // A gift's refusals come as codes, not words.
    toast::error(match refused.message.filter(|_| refused.status > 0) {
        Some(code) if code == "INSUFFICIENT_COINS" => t.s("gift-short", "You do not have enough coins.").to_owned(),
        Some(code) if code == "CAP" => t.s("gift-capped", "You have reached the gift limit for today.").to_owned(),
        said => said.unwrap_or_else(lost),
    });
}

/// One change to the exchange, and the page again after it. Nothing else can be pressed while it is under way.
fn change(root: &Element, method: &'static str, tail: &'static str, body: Option<Value>) {
    let Some(id) = root.get_attribute("data-id") else { return };
    if root.has_attribute("data-busy") {
        return;
    }
    set_attr(root, "data-busy", Some(""));
    let root = root.clone();
    spawn_local(async move {
        let path = ["/api/gift-exchanges/", &segment(&id), tail].concat();
        let answer = match &body {
            Some(body) => api::send::<Value>(method, &path, body).await,
            None => api::act::<Value>(method, &path).await,
        };
        match answer {
            Ok(_) => again(&root).await,
            Err(refused) => told(refused),
        }
        set_attr(&root, "data-busy", None);
    });
}

fn exclude(root: &Element) {
    let handles: Vec<String> = value(root, "#ex-excl")
        .split(',')
        .map(|h| h.trim().trim_start_matches('@').to_owned())
        .filter(|h| !h.is_empty())
        .collect();
    change(root, "PUT", "/me", Some(json!({ "excludeHandles": handles })));
}

fn give(root: Element, form: &Element) {
    let Ok(amount) = value(form, "input[name=amount]").parse::<u32>() else { return };
    let Some(send) = find::<Element>(form, "button[type=submit]") else { return };
    if send.has_attribute("disabled") {
        return;
    }
    set_attr(&send, "data-busy", Some(""));
    disable(&send, true);
    let Some(id) = root.get_attribute("data-id") else { return };
    spawn_local(async move {
        let path = ["/api/gift-exchanges/", &segment(&id), "/gift"].concat();
        match api::send::<Value>("POST", &path, &json!({ "amount": amount })).await {
            Ok(_) => again(&root).await,
            Err(refused) => {
                told(refused);
                set_attr(&send, "data-busy", None);
                disable(&send, false);
            }
        }
    });
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Track {
    id: String,
    title: String,
    artist: String,
    album_art: Option<String>,
    preview_url: Option<String>,
}

fn held(editor: &Element) -> Vec<Track> {
    editor.get_attribute("data-tracks").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn song(name: &str, label: &str, mark: Icon, track: &Track, off: bool) -> String {
    [
        "<li><span><bdi>",
        &esc(&track.title),
        "</bdi> <span class=\"gft-quiet\">\u{b7} ",
        &esc(&track.artist),
        "</span></span><button type=\"button\" class=\"gft-icon\" data-act=\"",
        name,
        "\" data-id=\"",
        &esc(&track.id),
        "\" aria-label=\"",
        &esc(label),
        "\"",
        if off { " disabled" } else { "" },
        ">",
        &markup(mark, "size-4"),
        "</button></li>",
    ]
    .concat()
}

/// The chosen songs, their count, and which of the found ones can still be added.
fn picked(root: &Element) {
    let Some(editor) = find::<Element>(root, "[data-tracks]") else { return };
    let t = use_t("f-gifting");
    let tracks = held(&editor);
    let rows: String = tracks
        .iter()
        .map(|track| song("drop-track", t.s("mixtape-remove", "Remove track"), Icon::X, track, false))
        .collect();
    if let Some(list) = find::<Element>(&editor, ".exc-picked") {
        list.set_inner_html(&rows);
    }
    if let Some(title) = find::<Element>(&editor, "h2") {
        let said = t.s("mixtape-title", "Your mixtape ({{count}}/{{max}})");
        let said = said.replace("{{count}}", &tracks.len().to_string()).replace("{{max}}", &MAX_TRACKS.to_string());
        title.set_text_content(Some(&said));
    }
    for button in all::<HtmlButtonElement>(&editor, "[data-act=add-track]") {
        let id = button.get_attribute("data-id").unwrap_or_default();
        button.set_disabled(tracks.len() >= MAX_TRACKS || tracks.iter().any(|t| t.id == id));
    }
}

fn search(root: &Element, form: &Element) {
    let asked = value(form, "input[name=q]").trim().to_owned();
    let Some(send) = find::<Element>(form, "button[type=submit]") else { return };
    if asked.is_empty() || send.has_attribute("disabled") {
        return;
    }
    disable(&send, true);
    let root = root.clone();
    spawn_local(async move {
        let path = ["/api/spotify/search?q=", &segment(&asked)].concat();
        let found = api::get::<Value>(&path).await;
        disable(&send, false);
        let Some(editor) = find::<Element>(&root, "[data-tracks]") else { return };
        let t = use_t("f-gifting");
        let Ok(found) = found else {
            toast::error(t.s("mixtape-search-off", "Track search is not available right now"));
            return;
        };
        let hits: Vec<Track> = serde_json::from_value(found["tracks"].clone()).unwrap_or_default();
        let rows: String = hits
            .iter()
            .take(8)
            .map(|hit| song("add-track", t.s("mixtape-add", "Add to mixtape"), Icon::Plus, hit, false))
            .collect();
        if let Some(list) = find::<Element>(&editor, ".exc-hits") {
            list.set_inner_html(&rows);
            // Kept on the list, for the press that adds one.
            set_attr(&list, "data-found", serde_json::to_string(&hits).ok().as_deref());
        }
        picked(&root);
    });
}

fn add_track(root: &Element, button: &Element) {
    let Some(editor) = find::<Element>(root, "[data-tracks]") else { return };
    let id = button.get_attribute("data-id").unwrap_or_default();
    let found: Vec<Track> = find::<Element>(&editor, ".exc-hits")
        .and_then(|l| l.get_attribute("data-found"))
        .and_then(|f| serde_json::from_str(&f).ok())
        .unwrap_or_default();
    let mut tracks = held(&editor);
    if tracks.len() < MAX_TRACKS && !tracks.iter().any(|t| t.id == id) {
        tracks.extend(found.into_iter().find(|t| t.id == id));
    }
    set_attr(&editor, "data-tracks", serde_json::to_string(&tracks).ok().as_deref());
    picked(root);
}

fn drop_track(root: &Element, button: &Element) {
    let Some(editor) = find::<Element>(root, "[data-tracks]") else { return };
    let id = button.get_attribute("data-id").unwrap_or_default();
    let mut tracks = held(&editor);
    tracks.retain(|t| t.id != id);
    set_attr(&editor, "data-tracks", serde_json::to_string(&tracks).ok().as_deref());
    picked(root);
}

fn save_tracks(root: Element, button: Element) {
    let Some(editor) = find::<Element>(&root, "[data-tracks]") else { return };
    let Some(id) = root.get_attribute("data-id") else { return };
    if button.has_attribute("disabled") {
        return;
    }
    disable(&button, true);
    let tracks = held(&editor);
    spawn_local(async move {
        let t = use_t("f-gifting");
        let path = ["/api/gift-exchanges/", &segment(&id), "/me"].concat();
        match api::send::<Value>("PUT", &path, &json!({ "tracks": tracks })).await {
            Ok(_) => toast::success(t.s("mixtape-saved", "Mixtape saved")),
            Err(_) => toast::error(t.s("mixtape-save-error", "Couldn't save your mixtape")),
        };
        disable(&button, false);
    });
}
