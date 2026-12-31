//! A puzzle in play (`useDoctrinePuzzleState` and `PuzzlePlayer`). The board keeps its own state: what is chosen, how
//! often it was sent and when it began. Whether an answer is right, and what it earns, is the server's word.

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::{api, dom};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlButtonElement};

use super::run::{call, clipboard, closest, member_of, one, plural, set_hidden};
use super::sound;

fn player() -> Option<Element> {
    one("[data-player]")
}

fn part(player: &Element, selector: &str) -> Option<Element> {
    dom::find(player, selector)
}

fn show(player: &Element, selector: &str, shown: bool) {
    for element in dom::all::<Element>(player, selector) {
        set_hidden(&element, !shown);
        dom::set_style(&element, "display", None);
    }
}

fn phase(player: &Element) -> String {
    player.get_attribute("data-phase").unwrap_or_default()
}

pub(super) fn begin() {
    let Some(player) = player() else { return };
    let _ = player.set_attribute("data-phase", "playing");
    let _ = player.set_attribute("data-start", &dom::number(js_sys::Date::now()));
    // Chainlink's first order is an answer already.
    if player.get_attribute("data-mode").as_deref() == Some("chainlink") {
        order(&player);
    }
}

fn answered(player: &Element, answer: &Value) {
    let _ = player.set_attribute("data-answer", &answer.to_string());
    if phase(player) == "playing" {
        show(player, "[data-submit]", true);
    }
}

pub(super) fn choose(button: &Element) {
    let (Some(player), Some(choice)) = (player(), button.get_attribute("data-choice")) else { return };
    for other in dom::all::<Element>(&player, "[data-choice]") {
        let chosen = other == *button;
        let _ = other.set_attribute("aria-pressed", if chosen { "true" } else { "false" });
        let _ = other.class_list().toggle_with_force("ring-2", chosen);
        let tone = if chosen { "var(--doctrine-accent-muted)" } else { "var(--doctrine-bg-secondary)" };
        dom::set_style(&other, "background", Some(tone));
    }
    answered(&player, &choice.into());
}

fn rows(list: &Element) -> Vec<Element> {
    dom::all(list, "[data-row]")
}

/// Numbers the rows, closes the arrows at both ends and takes the order as the answer.
fn order(player: &Element) {
    let Some(list) = part(player, "[data-order]") else { return };
    let rows = rows(&list);
    let mut words: Vec<String> = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        words.extend(row.get_attribute("data-row"));
        if let Some(place) = dom::find::<Element>(row, "[data-place]") {
            place.set_text_content(Some(&(at + 1).to_string()));
        }
        for arrow in dom::all::<HtmlButtonElement>(row, "[data-move]") {
            let up = arrow.get_attribute("data-move").as_deref() == Some("-1");
            arrow.set_disabled(if up { at == 0 } else { at + 1 == rows.len() });
        }
    }
    if let (Some(first), Some(last)) = (list.get_attribute("data-first"), list.get_attribute("data-last")) {
        words.insert(0, first);
        words.push(last);
    }
    answered(player, &words.into());
}

/// Puts `row` where `onto` is.
pub(super) fn move_onto(row: &Element, onto: &Element) {
    let (Some(player), Some(list)) = (player(), row.parent_element()) else { return };
    let all = rows(&list);
    let (Some(from), Some(to)) = (all.iter().position(|r| r == row), all.iter().position(|r| r == onto)) else {
        return;
    };
    let before = if to > from { onto.next_element_sibling() } else { Some(onto.clone()) };
    if list.insert_before(row, before.as_deref()).is_ok() {
        order(&player);
    }
}

/// An arrow: one place up or down.
pub(super) fn step(button: &Element) {
    let Some(row) = closest(button, "[data-row]") else { return };
    let onto = match button.get_attribute("data-move").as_deref() {
        Some("-1") => row.previous_element_sibling(),
        _ => row.next_element_sibling(),
    };
    if let Some(onto) = onto {
        move_onto(&row, &onto);
        // Moving a row lets go of the focus in it.
        if !button.has_attribute("disabled") {
            dom::focus(button);
        }
    }
}

fn refuse(player: &Element, message: &str) {
    if let Some(error) = part(player, "[data-error]") {
        error.set_text_content(Some(message));
        set_hidden(&error, false);
    }
}

fn finish(player: &Element) {
    let _ = player.set_attribute("data-phase", "complete");
    show(player, "[data-content]", false);
    show(player, "[data-complete]", true);
}

pub(super) fn submit() {
    let Some(player) = player() else { return };
    let answer = player.get_attribute("data-answer").and_then(|a| serde_json::from_str::<Value>(&a).ok());
    let (Some(answer), Some(id)) = (answer, player.get_attribute("data-player")) else { return };
    if phase(&player) != "playing" {
        return;
    }
    if one(".doctrine-layout").and_then(|l| l.get_attribute("data-doctrine")).as_deref() == Some("1") {
        sound::tung();
    }
    let _ = player.set_attribute("data-phase", "submitting");
    show(&player, "[data-submit]", false);
    show(&player, "[data-submitting]", true);
    let attempts = player.get_attribute("data-tries").and_then(|a| a.parse::<i64>().ok()).unwrap_or(0) + 1;
    let _ = player.set_attribute("data-tries", &attempts.to_string());
    if let Some(count) = part(&player, "[data-attempts]") {
        count.set_text_content(Some(&plural(&count.get_attribute("data-attempts").unwrap_or_default(), attempts)));
        set_hidden(&count, false);
    }
    let began = player.get_attribute("data-start").and_then(|a| a.parse::<f64>().ok()).unwrap_or(0.0);
    let took = (js_sys::Date::now() - began).max(0.0) as u64;
    let body = json!({ "puzzleId": id, "answer": answer, "timeMs": took, "attempts": attempts }).to_string();
    let endpoint = if player.has_attribute("data-replay") {
        "/api/doctrine/puzzles/replay"
    } else {
        "/api/doctrine/puzzles/submit"
    };
    leptos::task::spawn_local(async move {
        let headers = [("content-type", "application/json")];
        let said = api::raw("POST", endpoint, Some(JsValue::from_str(&body)), &headers, None).await;
        show(&player, "[data-submitting]", false);
        let said = match said {
            Ok(said) => said,
            Err(error) => {
                let _ = player.set_attribute("data-phase", "failed");
                refuse(&player, error.message.as_deref().unwrap_or("Unknown error"));
                return;
            }
        };
        let message = said.body["error"].as_str();
        match said.status {
            410 => {
                let _ = player.set_attribute("data-phase", "expired");
                show(&player, "[data-content]", false);
                show(&player, "[data-over]", true);
                refuse(&player, message.unwrap_or_default());
            }
            409 => {
                finish(&player);
                refuse(&player, "Already completed today. Try playing again for reduced XP!");
            }
            _ if !said.ok() => {
                let _ = player.set_attribute("data-phase", "failed");
                refuse(&player, message.unwrap_or("Submission failed"));
            }
            _ if said.body["submission"]["correct"] == true => {
                finish(&player);
                sound::success();
                if let Some(score) = part(&player, "[data-score]") {
                    score.set_text_content(Some(&said.body["submission"]["score"].to_string()));
                }
                if let Some(tried) = part(&player, "[data-tried]") {
                    tried.set_text_content(Some(&attempts.to_string()));
                }
                show(&player, "[data-result]", true);
                show(&player, "[data-after]", true);
            }
            // Wrong: try again.
            _ => {
                let _ = player.set_attribute("data-phase", "playing");
                show(&player, "[data-submit]", true);
            }
        }
    });
}

/// "Play Again": a practice puzzle drawn by the server in this one's place, or today's again where there is none.
pub(super) fn again() {
    let Some(old) = player() else { return };
    if old.has_attribute("data-loading") {
        return;
    }
    let _ = old.set_attribute("data-loading", "");
    let path = window().location().pathname().unwrap_or_default();
    leptos::task::spawn_local(async move {
        let mut fresh = dom::served(&[&path, "?replay=1"].concat())
            .await
            .and_then(|f| f.query_selector("[data-player][data-replay]").ok().flatten());
        if fresh.is_none() {
            fresh = dom::served(&path).await.and_then(|f| f.query_selector("[data-player]").ok().flatten());
        }
        match fresh {
            Some(fresh) if old.replace_with_with_node_1(&fresh).is_ok() => begin(),
            _ => {
                let _ = window().location().reload();
            }
        }
    });
}

pub(super) fn share() {
    let Some(player) = player() else { return };
    let mode = player.get_attribute("data-mode").unwrap_or_default().to_uppercase();
    let difficulty = player.get_attribute("data-difficulty").and_then(|d| d.parse().ok()).unwrap_or(0);
    let score = part(&player, "[data-score]").and_then(|s| s.text_content()).unwrap_or_default();
    let today: String = js_sys::Date::new_0().to_iso_string().into();
    let text = [
        "RMH Strategies \u{2014} ",
        &mode,
        "\n\u{2705} Score: ",
        &score,
        " | Time: 0.0s | Difficulty: ",
        &"\u{2605}".repeat(difficulty),
        "\n",
        today.get(..10).unwrap_or_default(),
        "\nrmhstudios.com/strategies/puzzles",
    ]
    .concat();
    let navigator: JsValue = window().navigator().into();
    if member_of(&navigator, "share").is_undefined() {
        clipboard(&text);
        return;
    }
    let shared = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&shared, &"text".into(), &text.into());
    if let Some(promise) = call(&navigator, "share", &[shared.into()]) {
        // A share the reader closes is no failure.
        leptos::task::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(promise.unchecked_into::<js_sys::Promise>()).await;
        });
    }
}
