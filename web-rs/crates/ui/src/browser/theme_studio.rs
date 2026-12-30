//! The theme studio (`components/themes/`): wearing, trying, buying, mixing, saving and publishing a theme. The lists
//! are the server's to draw, again after a change; the desk a theme is mixed on is filled in here.

use std::cell::RefCell;

use leptos::prelude::*;
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement, HtmlInputElement};

use super::api::{self, ApiError};
use super::appearance::{self, USER_THEME};
use super::dom::{self, all, find, set_attr};
use super::{listen, shell_data, storage};
use crate::calc::theme::{self, Tokens};
use crate::calc::upkeep::THEME_DERIVATION;
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::toast;

/// The theme on the desk.
#[derive(Clone, Default)]
struct Draft {
    id: Option<String>,
    status: String,
    tokens: Tokens,
}

/// The theme being tried on the whole page. Nothing of it is kept.
#[derive(Clone)]
struct Trying {
    id: Option<String>,
    price: u32,
    tokens: Tokens,
    /// The draft on the desk, which the desk's changes repaint.
    draft: bool,
}

thread_local! {
    static DRAFT: RefCell<Draft> = RefCell::default();
    static TRYING: RefCell<Option<Trying>> = RefCell::default();
    static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-studio]") else { return };
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = at.closest("button[data-act]") else { return };
        let act = button.get_attribute("data-act").unwrap_or_default();
        pressed(&held, &act, button);
    });
    let held = root.clone();
    listen(&root, "input", false, move |event| {
        let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        if let Some(key) = input.get_attribute("data-token") {
            mixed(&held, &key, &input.value());
        }
    });
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if at.has_attribute("data-studio-sort") {
            let held = held.clone();
            leptos::task::spawn_local(async move { refresh(&held).await });
        }
    });
    mark(&root);
}

fn word(root: &Element, name: &str) -> String {
    find::<Element>(root, "[data-studio-said]").and_then(|words| words.get_attribute(name)).unwrap_or_default()
}

fn worn() -> Option<Value> {
    storage::read_json::<Value>(USER_THEME).filter(|theme| theme["vars"].is_object())
}

/// `deriveAppliedTheme`.
fn made(id: &str, tokens: &Tokens) -> (Value, Map<String, Value>) {
    let vars: Map<String, Value> =
        theme::css_vars(tokens).into_iter().map(|(name, value)| (name.to_owned(), Value::String(value))).collect();
    (json!({ "id": id, "bg": tokens.canvas_base, "vars": vars, "dv": THEME_DERIVATION }), vars)
}

/// Which card is on, and which buttons may be pressed.
fn mark(root: &Element) {
    let on = worn().and_then(|theme| theme["id"].as_str().map(str::to_owned));
    for card in all::<Element>(root, ".desk-tape") {
        let is = on.is_some() && card.get_attribute("data-theme") == on;
        for (selector, shown) in [("[data-act=apply]", !is), ("[data-act=remove]", is), ("[data-in-use]", is)] {
            if let Some(part) = find::<Element>(&card, selector) {
                set_attr(&part, "hidden", (!shown).then_some(""));
                let _ = part.remove_attribute("disabled");
            }
        }
        if let Some(buy) = find::<Element>(&card, "[data-act=buy]") {
            let _ = buy.remove_attribute("disabled");
        }
    }
}

/// The lists as the server draws them now.
async fn refresh(root: &Element) {
    let Some(shelves) = find::<Element>(root, "[data-shelves]") else { return };
    let order = find::<HtmlInputElement>(root, "[data-studio-sort]:checked").map(|i| i.value()).unwrap_or_default();
    let had = document().active_element().is_some_and(|at| at.has_attribute("data-studio-sort"));
    set_attr(&shelves, "aria-busy", Some("true"));
    let answer = api::part(&["/api/rs/theme-studio?sort=", &order].concat()).await;
    set_attr(&shelves, "aria-busy", None);
    match answer {
        Ok(html) => {
            shelves.set_inner_html(&html);
            mark(root);
            if had && let Some(chosen) = find::<HtmlElement>(&shelves, "[data-studio-sort]:checked") {
                let _ = chosen.focus();
            }
        }
        // What is shown stays.
        Err(_) => {
            toast::error(word(root, "data-error"));
        }
    }
}

/* ── Wearing and trying ──────────────────────────────────────────────────── */

fn paint(vars: &Map<String, Value>, bg: &str, kind: &str) {
    let Some(html) = appearance::root() else { return };
    set_attr(&html, "data-user-theme", Some(kind));
    appearance::paint_theme(&html, vars, bg);
}

/// What this device has chosen, back on the page.
fn restore(shown: &Tokens) {
    let Some(html) = appearance::root() else { return };
    appearance::unpaint(&html, &made("", shown).0);
    if let Some(kept) = worn()
        && let (Some(vars), Some(bg)) = (kept["vars"].as_object(), kept["bg"].as_str())
    {
        let official = kept["id"].as_str().is_some_and(|id| id.starts_with("official:"));
        return paint(vars, bg, if official { "official" } else { "community" });
    }
    let _ = html.remove_attribute("data-user-theme");
    leptos::task::spawn_local(async move {
        let Some(data) = shell_data::load().await else { return };
        let dark = super::motion::media("(prefers-color-scheme: dark)");
        let id = storage::read("rmh-style").unwrap_or_else(|| if dark { "graphite" } else { "default" }.to_owned());
        if let Some(style) = data.styles.iter().find(|s| s.id == id) {
            appearance::apply_style(style, &data.styles);
        }
    });
}

fn stop_trying(root: &Element) {
    let Some(tried) = TRYING.with_borrow_mut(Option::take) else { return };
    restore(&tried.tokens);
    if let Some(bar) = find::<Element>(root, "[data-trying]") {
        set_attr(&bar, "hidden", Some(""));
    }
}

/// `price` is what the card says it costs; none for a theme that is not for sale to them.
fn try_on(root: &Element, tried: Trying, name: &str, price: Option<String>) {
    let (value, vars) = made(tried.id.as_deref().unwrap_or("draft"), &tried.tokens);
    paint(&vars, value["bg"].as_str().unwrap_or_default(), "community");
    if let Some(bar) = find::<Element>(root, "[data-trying]") {
        set_attr(&bar, "hidden", None);
        if let Some(named) = find::<Element>(&bar, "[data-trying-name]") {
            named.set_text_content(Some(name));
        }
        if let Some(buy) = find::<Element>(&bar, "[data-act=buy-trying]") {
            set_attr(&buy, "hidden", price.is_none().then_some(""));
            if let Some(words) = find::<Element>(&buy, "[data-price-words]") {
                words.set_text_content(price.as_deref());
            }
        }
    }
    TRYING.set(Some(tried));
}

/// Puts a theme on this device to stay.
fn wear(root: &Element, id: &str, tokens: &Tokens) {
    TRYING.set(None);
    if let Some(bar) = find::<Element>(root, "[data-trying]") {
        set_attr(&bar, "hidden", Some(""));
    }
    let (value, vars) = made(id, tokens);
    storage::write_json(USER_THEME, &value);
    appearance::by_hand();
    paint(&vars, &tokens.canvas_base, "community");
    mark(root);
    let kept = worn().is_some_and(|theme| theme["id"].as_str() == Some(id));
    if kept {
        toast::success(word(root, "data-applied"));
    } else {
        toast::info(word(root, "data-applied"));
    }
}

fn take_off(root: &Element, tokens: &Tokens) {
    storage::remove(USER_THEME);
    appearance::by_hand();
    restore(tokens);
    mark(root);
    toast::success(word(root, "data-removed"));
}

/* ── The buttons ─────────────────────────────────────────────────────────── */

struct Card {
    element: Element,
    id: String,
    tokens: Tokens,
    name: String,
    price: u32,
}

fn card_of(button: &Element) -> Option<Card> {
    let element = button.closest(".desk-tape").ok().flatten()?;
    let id = element.get_attribute("data-theme")?;
    let tokens = serde_json::from_str(&element.get_attribute("data-tokens")?).ok()?;
    let name = find::<Element>(&element, ".desk-tape__name").and_then(|n| n.text_content()).unwrap_or_default();
    let price = element.get_attribute("data-price").and_then(|p| p.parse().ok()).unwrap_or(0);
    Some(Card { element, id, tokens, name, price })
}

fn pressed(root: &Element, act: &str, button: Element) {
    let root = root.clone();
    match act {
        "new" => open(&root, Draft { id: None, status: "DRAFT".to_owned(), tokens: Tokens::default() }, None, None),
        "done" => close(&root),
        "exit" => stop_trying(&root),
        "preview-draft" => {
            let draft = DRAFT.with_borrow(Draft::clone);
            let name = theme_name(&root);
            let tried = Trying { id: draft.id, price: 0, tokens: draft.tokens, draft: true };
            try_on(&root, tried, &name, None);
            toast::success(word(&root, "data-previewing"));
        }
        "save" => once(async move {
            if save(&root).await {
                toast::success(word(&root, "data-saved"));
            }
        }),
        "publish" => once(publish(root)),
        "buy-trying" => {
            let Some(Trying { id: Some(id), price, .. }) = TRYING.with_borrow(Clone::clone) else { return };
            once(buy(root, id, price));
        }
        _ => {
            let Some(card) = card_of(&button) else { return };
            match act {
                "apply" => wear(&root, &card.id, &card.tokens),
                "remove" => take_off(&root, &card.tokens),
                "preview" => {
                    let asking = find::<Element>(&card.element, "[data-price-words]").and_then(|p| p.text_content());
                    let tried = Trying { id: Some(card.id), price: card.price, tokens: card.tokens, draft: false };
                    try_on(&root, tried, &card.name, asking);
                }
                "buy" => once(buy(root, card.id, card.price)),
                "delete" => once(delete(root, card)),
                "edit" => {
                    let status = card.element.get_attribute("data-status").unwrap_or_default();
                    let draft = Draft { id: Some(card.id), status, tokens: card.tokens };
                    open(&root, draft, Some(&card.name), Some(card.price));
                }
                _ => {}
            }
        }
    }
}

/// One thing that writes at a time: a second press while it is away does nothing.
fn once(task: impl Future<Output = ()> + 'static) {
    if BUSY.replace(true) {
        return;
    }
    leptos::task::spawn_local(async move {
        task.await;
        BUSY.set(false);
    });
}

async fn buy(root: Element, id: String, price: u32) {
    let path = ["/api/themes/", &String::from(js_sys::encode_uri_component(&id)), "/buy"].concat();
    let body = json!({ "expectedPrice": price }).to_string();
    let json_type = [("content-type", "application/json")];
    let answer = api::raw("POST", &path, Some(JsValue::from_str(&body)), &json_type, Some(15_000)).await;
    match answer {
        Ok(answer) if answer.ok() => {
            toast::success(word(&root, "data-bought"));
            // It is theirs: the bar no longer sells it, and puts it on as React's does.
            let tried = TRYING.with_borrow(Clone::clone).filter(|t| t.id.as_deref() == Some(id.as_str()));
            if let Some(tried) = tried {
                wear(&root, &id, &tried.tokens);
            }
            refresh(&root).await;
        }
        Ok(answer) if answer.body["code"] == "PRICE_CHANGED" => {
            toast::error(word(&root, "data-price-changed"));
            stop_trying(&root);
            // The shop's list is kept for a while, so the card takes the price the refusal gave.
            match answer.body["price"].as_u64() {
                Some(now) => reprice(&root, &id, price, now),
                None => refresh(&root).await,
            }
        }
        Ok(answer) if answer.body["error"] == "INSUFFICIENT_COINS" => {
            toast::error(word(&root, "data-insufficient"));
        }
        _ => {
            toast::error(word(&root, "data-buy-error"));
        }
    }
}

fn reprice(root: &Element, id: &str, was: u32, now: u64) {
    for card in all::<Element>(root, ".desk-tape") {
        if card.get_attribute("data-theme").as_deref() != Some(id) {
            continue;
        }
        set_attr(&card, "data-price", Some(&now.to_string()));
        if let Some(words) = find::<Element>(&card, "[data-price-words]") {
            let said = words.text_content().unwrap_or_default();
            words.set_text_content(Some(&said.replace(&was.to_string(), &now.to_string())));
        }
    }
}

async fn delete(root: Element, card: Card) {
    let published = card.element.get_attribute("data-status").as_deref() == Some("PUBLISHED");
    let (title, body, label) = if published {
        ("data-delist-title", "data-delist-body", "data-delist")
    } else {
        ("data-delete-title", "data-delete-body", "data-delete")
    };
    let ask = Confirm {
        title: word(&root, title),
        description: Some(word(&root, body)),
        confirm_label: Some(word(&root, label)),
        cancel_label: None,
        danger: true,
    };
    if !confirm(ask).await {
        return;
    }
    let path = ["/api/themes/", &String::from(js_sys::encode_uri_component(&card.id))].concat();
    match api::act::<Value>("DELETE", &path).await {
        Ok(_) => {
            // A theme that is gone cannot stay on.
            if !published && worn().is_some_and(|theme| theme["id"].as_str() == Some(card.id.as_str())) {
                storage::remove(USER_THEME);
                restore(&card.tokens);
            }
            stop_trying(&root);
            toast::success(word(&root, if published { "data-delisted" } else { "data-deleted" }));
            refresh(&root).await;
        }
        Err(error) => refused(&root, &error),
    }
}

/// The server's code, in words.
fn refused(root: &Element, error: &ApiError) {
    let name = match error.message.as_deref() {
        Some("MEMBERS_ONLY") => "data-members",
        Some("CONTRAST_GATE") => "data-gate",
        Some("LIMIT") => "data-limit",
        _ => "data-error",
    };
    let text = word(root, name);
    if let Some(line) = find::<Element>(root, "[data-editor-said]") {
        line.set_text_content(Some(&text));
        set_attr(&line, "data-bad", Some(""));
    }
    toast::error(text);
}

/* ── The desk ────────────────────────────────────────────────────────────── */

fn input(root: &Element, selector: &str) -> Option<HtmlInputElement> {
    find(root, selector)
}

/// The name as it will be kept: trimmed, and the usual one for none.
fn theme_name(root: &Element) -> String {
    let Some(field) = input(root, "[data-theme-name]") else { return String::new() };
    let typed = field.value().trim().to_owned();
    if typed.is_empty() { field.get_attribute("data-default").unwrap_or_default() } else { typed }
}

fn open(root: &Element, draft: Draft, name: Option<&str>, price: Option<u32>) {
    let (Some(desk), Some(shelves)) = (find::<Element>(root, "[data-editor]"), find::<Element>(root, "[data-shelves]"))
    else {
        return;
    };
    stop_trying(root);
    if let Some(field) = input(root, "[data-theme-name]") {
        let usual = field.get_attribute("data-default").unwrap_or_default();
        field.set_value(name.unwrap_or(&usual));
    }
    if let Some(field) = input(root, "[data-theme-price]") {
        field.set_value(&price.filter(|p| *p > 0).unwrap_or(500).to_string());
    }
    DRAFT.set(draft);
    standing(root);
    fill(root);
    if let Some(line) = find::<Element>(root, "[data-editor-said]") {
        line.set_text_content(None);
    }
    set_attr(&shelves, "hidden", Some(""));
    set_attr(&desk, "hidden", None);
    if let Some(title) = find::<HtmlElement>(&desk, "[data-editor-title]") {
        let which = if name.is_some() { "data-edit" } else { "data-new" };
        title.set_text_content(title.get_attribute(which).as_deref());
        let _ = title.focus();
    }
}

/// What the theme's state lets them change.
fn standing(root: &Element) {
    let status = DRAFT.with_borrow(|d| d.status.clone());
    for (selector, hidden) in [
        ("[data-colours]", status != "DRAFT"),
        ("[data-locked]", status == "DRAFT"),
        ("[data-publish]", status == "PUBLISHED"),
    ] {
        if let Some(part) = find::<Element>(root, selector) {
            set_attr(&part, "hidden", hidden.then_some(""));
        }
    }
}

fn close(root: &Element) {
    stop_trying(root);
    if let Some(desk) = find::<Element>(root, "[data-editor]") {
        set_attr(&desk, "hidden", Some(""));
    }
    if let Some(shelves) = find::<Element>(root, "[data-shelves]") {
        set_attr(&shelves, "hidden", None);
    }
    let root = root.clone();
    leptos::task::spawn_local(async move {
        refresh(&root).await;
        if let Some(new) = find::<HtmlElement>(&root, "[data-act=new]") {
            let _ = new.focus();
        }
    });
}

fn colour<'a>(t: &'a mut Tokens, key: &str) -> Option<&'a mut String> {
    Some(match key {
        "canvasBase" => &mut t.canvas_base,
        "glow1" => &mut t.glow1,
        "glow2" => &mut t.glow2,
        "glow3" => &mut t.glow3,
        "tint" => &mut t.tint,
        "text" => &mut t.text,
        "textMuted" => &mut t.text_muted,
        "accent" => &mut t.accent,
        "accentFg" => &mut t.accent_fg,
        "border" => &mut t.border,
        _ => return None,
    })
}

fn mixed(root: &Element, key: &str, value: &str) {
    DRAFT.with_borrow_mut(|draft| {
        let t = &mut draft.tokens;
        let number = value.parse::<f64>().ok().filter(|n| n.is_finite());
        match (key, number) {
            ("tintAlpha", Some(n)) => t.tint_alpha = n,
            ("glintStrength", Some(n)) => t.glint_strength = n,
            ("radius", Some(n)) => t.radius = n.round(),
            _ => {
                if theme::is_colour(value)
                    && let Some(held) = colour(t, key)
                {
                    *held = value.to_owned();
                }
            }
        }
        // A lighter base takes more tint, a darker one less.
        t.tint_alpha = t.tint_alpha.clamp(theme::MIN_TINT, theme::max_tint(&t.canvas_base));
    });
    fill(root);
}

/// The desk as the draft is: the controls, the words beside them, the screen and the readings.
fn fill(root: &Element) {
    let tokens = DRAFT.with_borrow(|d| d.tokens.clone());
    let mut held = tokens.clone();
    for field in all::<HtmlInputElement>(root, "input[data-token]") {
        let key = field.get_attribute("data-token").unwrap_or_default();
        let value = match key.as_str() {
            "tintAlpha" => {
                field.set_max(&dom::number(theme::max_tint(&tokens.canvas_base)));
                dom::number((tokens.tint_alpha * 100.0).round() / 100.0)
            }
            "glintStrength" => dom::number(tokens.glint_strength),
            "radius" => dom::number(tokens.radius),
            _ => colour(&mut held, &key).map(|c| c.to_lowercase()).unwrap_or_default(),
        };
        if field.value() != value {
            field.set_value(&value);
        }
        if let Some(hex) = find::<Element>(root, &["[data-hex=", &key, "]"].concat()) {
            hex.set_text_content(Some(&value));
        }
        if let Some(shown) = find::<Element>(root, &["[data-value=", &key, "]"].concat()) {
            let unit = if key == "radius" { "px" } else { "" };
            shown.set_text_content(Some(&[value.as_str(), unit].concat()));
        }
    }
    let (value, vars) = made("draft", &tokens);
    if let Some(screen) = find::<Element>(root, "[data-studio-screen]") {
        let style: String = theme::css_vars(&tokens).into_iter().map(|(n, v)| [n, ":", &v, ";"].concat()).collect();
        set_attr(&screen, "style", Some(&style));
    }
    let checks = theme::check(&tokens);
    for reading in &checks {
        let Some(row) = find::<Element>(root, &["[data-pair=", reading.pair, "]"].concat()) else { continue };
        set_attr(&row, "data-bad", (!reading.passes()).then_some(""));
        if let Some(ratio) = find::<Element>(&row, "[data-ratio]") {
            ratio.set_text_content(Some(&[&dom::number(reading.ratio), ":1"].concat()));
        }
        // The mark in the middle of the meter is what is needed.
        if let Some(bar) = find::<HtmlElement>(&row, ".desk-read__meter i") {
            let part = (reading.ratio / (reading.need * 2.0)).min(1.0);
            let _ = bar.style().set_property("transform", &["scaleX(", &dom::number(part), ")"].concat());
        }
        for (selector, shown) in [("[data-pass]", reading.passes()), ("[data-fail]", !reading.passes())] {
            if let Some(word) = find::<Element>(&row, selector) {
                set_attr(&word, "hidden", (!shown).then_some(""));
            }
        }
    }
    if TRYING.with_borrow(|t| t.as_ref().is_some_and(|t| t.draft)) {
        TRYING.with_borrow_mut(|t| {
            if let Some(t) = t {
                t.tokens = tokens.clone();
            }
        });
        paint(&vars, value["bg"].as_str().unwrap_or_default(), "community");
    }
}

/// Keeps the draft. A theme that was published keeps its colours: only its name goes.
async fn save(root: &Element) -> bool {
    let draft = DRAFT.with_borrow(Draft::clone);
    let name = theme_name(root);
    let body =
        if draft.status == "DRAFT" { json!({ "name": name, "tokens": draft.tokens }) } else { json!({ "name": name }) };
    let answer = match &draft.id {
        Some(id) => {
            let path = ["/api/themes/", &String::from(js_sys::encode_uri_component(id))].concat();
            api::send::<Value>("PUT", &path, &body).await
        }
        None => api::send::<Value>("POST", "/api/themes", &body).await,
    };
    match answer {
        Ok(said) => {
            if let Some(id) = said["id"].as_str() {
                DRAFT.with_borrow_mut(|d| d.id = Some(id.to_owned()));
            }
            if let Some(line) = find::<Element>(root, "[data-editor-said]") {
                line.set_text_content(Some(&word(root, "data-saved")));
                set_attr(&line, "data-bad", None);
            }
            true
        }
        Err(error) => {
            refused(root, &error);
            false
        }
    }
}

/// Saves what is on the desk, then lists it: what is sold is what they see.
async fn publish(root: Element) {
    let draft = DRAFT.with_borrow(Draft::clone);
    let say = |name: &str| {
        let text = word(&root, name);
        if let Some(line) = find::<Element>(&root, "[data-editor-said]") {
            line.set_text_content(Some(&text));
            set_attr(&line, "data-bad", Some(""));
        }
        toast::error(text);
    };
    if theme::check(&draft.tokens).iter().any(|pair| !pair.passes()) {
        return say("data-gate");
    }
    let typed = input(&root, "[data-theme-price]").map(|i| i.value()).unwrap_or_default();
    let Some(price) = typed.trim().parse::<u32>().ok().filter(|p| (200..=5000).contains(p)) else {
        return say("data-price-range");
    };
    if !save(&root).await {
        return;
    }
    let Some(id) = DRAFT.with_borrow(|d| d.id.clone()) else { return };
    let path = ["/api/themes/", &String::from(js_sys::encode_uri_component(&id)), "/publish"].concat();
    match api::send::<Value>("POST", &path, &json!({ "priceCoins": price })).await {
        Ok(_) => {
            toast::success(word(&root, "data-published"));
            close(&root);
        }
        Err(error) => refused(&root, &error),
    }
}
