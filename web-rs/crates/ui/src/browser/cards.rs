//! The presses of the card pages: the market, a card's book, the inventory, trade offers and the marketplace. What an
//! element sends is in its attributes (`pages/cards_common.rs`). One press at a time, held until the page's part has
//! been read again, so that nothing is bought, sold or traded twice. The endpoints are React's, called as React calls
//! them.

use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event};

use super::dom::{all, find, set_attr};
use super::{api, document, field, listen};
use crate::calc::cards::{price, proceeds};
use crate::i18n::Locale;
use crate::islands::toast;

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

/// The attribute on the element, or on the nearest above it that has one.
fn inherited(element: &Element, name: &str) -> Option<String> {
    element.closest(&["[", name, "]"].concat()).ok().flatten().and_then(|at| at.get_attribute(name))
}

fn value(element: &Element) -> String {
    field(element, "value").as_string().unwrap_or_default()
}

fn disable(element: &Element, yes: bool) {
    set_attr(element, "disabled", yes.then_some(""));
}

fn hide(element: &Element, yes: bool) {
    set_attr(element, "hidden", yes.then_some(""));
}

fn write(within: &Element, selector: &str, words: &str) {
    if let Some(at) = find::<Element>(within, selector) {
        at.set_text_content(Some(words));
    }
}

/// How many of this card are offered.
fn count(tile: &Element) -> u64 {
    find::<Element>(tile, "[data-n]").and_then(|n| n.text_content()).and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// The plural form of a count in the page's language.
fn form_of(n: i64) -> String {
    let languages = js_sys::Array::of1(&Locale::current().code.into());
    js_sys::Intl::PluralRules::new(&languages, &js_sys::Object::new()).select(n as f64).into()
}

/// The price typed into a form, and what it then says and lets be pressed.
fn priced(form: &Element) {
    let Some(input) = find::<Element>(form, "input[name=price]") else { return };
    let Some(submit) = find::<Element>(form, "button[type=submit]") else { return };
    let typed = price(&value(&input));
    disable(&submit, typed.is_none());
    let Some(range) = form.get_attribute("data-range") else { return };
    let words = typed.map_or(range, |n| {
        let kept = proceeds(n);
        let forms: Value = serde_json::from_str(&attr(form, "data-receive")).unwrap_or_default();
        let said = forms[form_of(kept).as_str()].as_str().or_else(|| forms["other"].as_str()).unwrap_or_default();
        said.replace("{{n}}", &kept.to_string())
    });
    write(form, "[data-note]", &words);
}

/// What depends on what has been typed or chosen.
fn sync(root: &Element) {
    for form in all::<Element>(root, "form[data-price]") {
        priced(&form);
    }
    for form in all::<Element>(root, "form[data-coins]") {
        let Some(select) = find::<Element>(&form, "select") else { continue };
        let chosen = value(&select);
        let Some(option) = find::<Element>(&select, &["option[value=\"", &chosen, "\"]"].concat()) else { continue };
        set_attr(&form, "data-ok", option.get_attribute("data-said").as_deref());
        let cost = attr(&option, "data-cost").parse::<i64>().unwrap_or(i64::MAX);
        let coins = attr(&form, "data-coins").parse::<i64>().unwrap_or(0);
        if let Some(submit) = find::<Element>(&form, "button[type=submit]") {
            disable(&submit, coins < cost);
        }
    }
    if let Some(filter) = find::<Element>(root, "select[data-filter]") {
        let title = value(&filter);
        let mut shown = 0;
        for tile in all::<Element>(root, "li[data-game]") {
            let keep = title.is_empty() || attr(&tile, "data-game") == title;
            hide(&tile, !keep);
            shown += usize::from(keep);
        }
        if let Some(none) = find::<Element>(root, ".cx-none") {
            hide(&none, shown > 0);
        }
    }
    offer(root);
}

/// The composer's steppers, its totals and whether there is anything to send.
fn offer(root: &Element) {
    let Some(form) = find::<Element>(root, "form[data-offer]") else { return };
    let mut total = 0;
    for tray in all::<Element>(&form, "[data-side]") {
        let tiles = all::<Element>(&tray, "li[data-item]");
        let distinct = tiles.iter().filter(|tile| count(tile) > 0).count() as u64;
        let most = attr(&tray, "data-most").parse::<u64>().unwrap_or(0);
        let mut side = 0;
        for tile in &tiles {
            let n = count(tile);
            let cap = attr(tile, "data-cap").parse::<u64>().unwrap_or(0);
            side += n;
            set_attr(tile, "data-picked", (n > 0).then_some("true"));
            if let Some(less) = find::<Element>(tile, "[data-step=\"-1\"]") {
                disable(&less, n == 0);
            }
            if let Some(more) = find::<Element>(tile, "[data-step=\"1\"]") {
                disable(&more, n >= cap || (n == 0 && distinct >= most));
            }
        }
        total += side;
        write(&tray, "[data-distinct]", &distinct.to_string());
        write(&form, &["[data-total=", &attr(&tray, "data-side"), "]"].concat(), &side.to_string());
    }
    if let Some(submit) = find::<Element>(&form, "button[type=submit]") {
        disable(&submit, total == 0);
    }
}

fn step(root: &Element, button: &Element) {
    let Some(tile) = button.closest("li[data-item]").ok().flatten() else { return };
    let now = count(&tile);
    let next = if attr(button, "data-step") == "1" { now + 1 } else { now.saturating_sub(1) };
    write(&tile, "[data-n]", &next.to_string());
    offer(root);
}

/// The cards picked on one side, as `proposeTradeBody` takes them.
fn picked(form: &Element, side: &str) -> Vec<Value> {
    all::<Element>(form, &["[data-side=", side, "] li[data-item]"].concat())
        .iter()
        .filter(|tile| count(tile) > 0)
        .filter_map(|tile| {
            let mut item: Value = serde_json::from_str(&attr(tile, "data-item")).ok()?;
            item["qty"] = count(tile).into();
            Some(item)
        })
        .collect()
}

/// What the press says, as the body of its request. None for a press that says nothing.
fn body_of(element: &Element) -> Option<Value> {
    if let Some(partner) = element.get_attribute("data-offer") {
        return Some(json!({"toId": partner, "give": picked(element, "give"), "ask": picked(element, "ask")}));
    }
    let mut body = element
        .get_attribute("data-body")
        .and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok())
        .unwrap_or_default();
    if let Some(name) = element.get_attribute("data-price") {
        let typed = find::<Element>(element, "input[name=price]").and_then(|input| price(&value(&input)));
        body.insert(name, typed?.into());
    }
    if element.matches("form").unwrap_or(false) {
        let int = attr(element, "data-int-field");
        for select in all::<Element>(element, "select[name]") {
            let name = attr(&select, "name");
            let chosen = value(&select);
            let sent = if name == int { chosen.parse::<i64>().ok()?.into() } else { Value::from(chosen) };
            body.insert(name, sent);
        }
    }
    (!body.is_empty()).then_some(Value::Object(body))
}

/// The badge of offers waiting, after an offer was answered.
fn badges(root: &Element) {
    let Some(pending) = find::<Element>(root, "[data-pending]") else { return };
    let Some(page) = document().query_selector(".cx").ok().flatten() else { return };
    let n = attr(&pending, "data-pending").parse::<u64>().unwrap_or(0);
    for badge in all::<Element>(&page, ".mq-badge") {
        if n == 0 {
            badge.remove();
        } else {
            badge.set_text_content(Some(&if n > 9 { "9+".to_owned() } else { n.to_string() }));
            set_attr(&badge, "aria-label", pending.get_attribute("data-label").as_deref());
        }
    }
}

/// Reads the page's part again and puts it where the old one was, keeping the title filtered by.
async fn reread(root: &Element) {
    let Some(path) = root.get_attribute("data-part") else { return };
    let Ok(html) = api::part(&path).await else { return };
    let filter = find::<Element>(root, "select[data-filter]").map(|f| value(&f)).unwrap_or_default();
    root.set_inner_html(&html);
    if !filter.is_empty()
        && let Some(select) = find::<Element>(root, "select[data-filter]")
        && find::<Element>(&select, &["option[value=\"", &filter, "\"]"].concat()).is_some()
    {
        let _ = js_sys::Reflect::set(&select, &"value".into(), &filter.into());
    }
    sync(root);
    badges(root);
}

/// A card's Sell or Gems button and what it unfolds, the one in place of the other.
fn fold(from: &Element, open: bool) {
    let Some(two) = from.closest(".cx-two").ok().flatten() else { return };
    let (Some(button), Some(folded)) = (find::<Element>(&two, "[data-unfold]"), find::<Element>(&two, ".cx-fold"))
    else {
        return;
    };
    hide(&button, open);
    hide(&folded, !open);
    let next = if open { find::<Element>(&folded, "input, button") } else { Some(button) };
    if let Some(next) = next {
        super::dom::focus(&next);
    }
}

async fn send(root: Element, element: Element) {
    // One write at a time: a second press while the first is out says nothing.
    if root.has_attribute("data-busy") {
        return;
    }
    let body = body_of(&element);
    let button = if element.matches("form").unwrap_or(false) {
        find::<Element>(&element, "button[type=submit]")
    } else {
        Some(element.clone())
    };
    set_attr(&root, "data-busy", Some(""));
    if let Some(button) = &button {
        disable(button, true);
        set_attr(button, "aria-busy", Some("true"));
    }
    let wait = attr(&element, "data-wait").parse::<u32>().ok();
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    let text = body.map(|b| JsValue::from_str(&b.to_string()));
    let answer = api::raw("POST", &attr(&element, "data-post"), text, headers, wait).await;

    let release = || {
        let _ = root.remove_attribute("data-busy");
        if let Some(button) = &button {
            disable(button, false);
            let _ = button.remove_attribute("aria-busy");
        }
    };
    match answer {
        Ok(answer) if answer.ok() => {
            super::leave_behind();
            // A card's form closes once it is done with, whether or not the page can be read again.
            fold(&element, false);
            if let Some(words) = element.get_attribute("data-held")
                && answer.body["status"] == json!("HELD")
            {
                toast::info(answer.body["message"].as_str().map_or(words, str::to_owned));
                release();
                return;
            }
            if let Some(words) = element.get_attribute("data-pack") {
                let foil = attr(&element, "data-foil");
                let names: Vec<String> = answer.body["cards"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|card| {
                        let name = card["name"].as_str().unwrap_or_default();
                        match card["foil"] == json!(true) {
                            true => [name, " (", &foil, ")"].concat(),
                            false => name.to_owned(),
                        }
                    })
                    .collect();
                toast::success(words.replace("{{cards}}", &names.join(", ")));
            } else {
                let flagged = element.get_attribute("data-flag").is_some_and(|flag| answer.body[&flag] == json!(true));
                if let Some(words) = element.get_attribute(if flagged { "data-flag-ok" } else { "data-ok" }) {
                    toast::success(words);
                }
            }
            // An offer sent goes to the offers. The page stays held, so it cannot be sent again.
            if let Some(to) = element.get_attribute("data-then") {
                super::stay::go(&to);
                return;
            }
            // A marketplace listing bought leaves the shelf; the button goes with it.
            if element.has_attribute("data-takes") {
                if let Some(stall) = element.closest("li").ok().flatten() {
                    stall.remove();
                }
                if find::<Element>(&root, "li").is_none()
                    && let Some(empty) = find::<Element>(&root, "[data-empty]")
                {
                    hide(&empty, false);
                }
                release();
                return;
            }
            reread(&root).await;
            release();
            sync(&root);
        }
        answer => {
            let heard = answer.map(|a| a.body).unwrap_or_default();
            let codes: Value =
                serde_json::from_str(&inherited(&element, "data-codes").unwrap_or_default()).unwrap_or_default();
            let code = heard["error"].as_str().and_then(|e| codes[e].as_str());
            // With no table of codes (the marketplace), what the app says is the message.
            let said = codes.is_null().then(|| heard["error"].as_str()).flatten();
            if let Some(message) = code.or(said).map(str::to_owned).or_else(|| inherited(&element, "data-fail")) {
                toast::error(message);
            }
            if element.has_attribute("data-reread") {
                reread(&root).await;
            }
            release();
            sync(&root);
            // The Gems button goes back to asking.
            if element.has_attribute("data-fold-after") {
                fold(&element, false);
            }
        }
    }
}

fn clicked(root: &Element, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(button)) = target.closest("button") else { return };
    if button.has_attribute("disabled") {
        return;
    }
    if button.has_attribute("data-unfold") {
        fold(&button, true);
    } else if button.has_attribute("data-fold") {
        fold(&button, false);
    } else if button.has_attribute("data-step") {
        step(root, &button);
    } else if button.has_attribute("data-post") {
        wasm_bindgen_futures::spawn_local(send(root.clone(), button));
    }
}

pub fn attach() {
    let Some(root) = document().query_selector("[data-cards]").ok().flatten() else { return };
    let at = root.clone();
    listen(&root, "click", false, move |event| clicked(&at, &event));
    let at = root.clone();
    listen(&root, "submit", false, move |event| {
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if !form.has_attribute("data-post") {
            return;
        }
        event.prevent_default();
        if find::<Element>(&form, "button[type=submit]:not([disabled])").is_some() {
            wasm_bindgen_futures::spawn_local(send(at.clone(), form));
        }
    });
    for name in ["input", "change"] {
        let at = root.clone();
        listen(&root, name, false, move |_| {
            // Nothing is let be pressed again while a press is out.
            if !at.has_attribute("data-busy") {
                sync(&at);
            }
        });
    }
    sync(&root);
}
