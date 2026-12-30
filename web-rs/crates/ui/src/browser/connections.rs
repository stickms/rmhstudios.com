//! The Connections pages: playing a grid, making and changing one, and trying your own before anyone else does.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement, HtmlInputElement};

use super::dom::{all, esc, find, set_attr};
use super::{api, lazy, listen};
use crate::address::segment;
use crate::calc::connections::{Group, Judged, MISTAKES, Play, complete, judge, stable_order};
use crate::i18n::use_t;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::button::{DEFAULT, GHOST, PRIMARY};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guessed {
    correct: bool,
    one_away: bool,
}

#[derive(Deserialize)]
struct Made {
    id: String,
}

#[derive(Deserialize)]
struct Board {
    title: String,
    status: String,
    mistakes: usize,
    found: Vec<usize>,
}

#[derive(Clone)]
struct Page {
    root: Element,
    id: String,
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-connections]") else { return };
    // The grid's id is the end of the address of its page; the other two pages have none.
    let at = window().location().pathname().unwrap_or_default();
    let id = at.split("/connections/u/").nth(1).map(|rest| rest.trim_end_matches('/').to_owned()).unwrap_or_default();
    let page = Page { root: root.clone(), id };
    if let Some(form) = find::<Element>(&root, "[data-editor]") {
        editor(form);
    }
    let held = page.clone();
    listen(&root, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button") else { return };
        // Practice has buttons of its own, and draws itself again as they are pressed: a button that has left the
        // page was one of them.
        if !button.is_connected() || button.closest("[data-try]").is_ok_and(|t| t.is_some()) {
            return;
        }
        if button.has_attribute("data-tile") {
            return pick(&held.root, &button);
        }
        if let Some(stars) = button.get_attribute("data-rate") {
            return rate(&held, stars.parse().unwrap_or(0));
        }
        match button.get_attribute("data-act").as_deref() {
            Some("deselect") => {
                for tile in picked(&held.root) {
                    set_attr(&tile, "aria-pressed", Some("false"));
                }
                chosen(&held.root);
            }
            Some("submit") => guess(&held, button),
            Some("share") => share(&held),
            Some("unschedule") => schedule(&held, None),
            Some("delete") => delete(&held, button),
            Some("report") => {
                let id = held.id.clone();
                spawn_local(async move {
                    let _ = lazy::report("connections-grid", id).await;
                });
            }
            Some("edit") => editing(&held.root, true),
            Some("cancel-edit") => editing(&held.root, false),
            Some("publish-now") => publish_now(&held, button),
            Some("try") => try_it(&held),
            _ => {}
        }
    });
    let held = page.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if form.has_attribute("data-schedule") {
            if let Some(date) = find::<HtmlInputElement>(&form, "input").map(|i| i.value()) {
                schedule(&held, Some(date));
            }
        }
    });
    let held = page.clone();
    listen(&root, "input", false, move |_| {
        if let Some(date) = find::<HtmlInputElement>(&held.root, "[data-schedule] input") {
            if let Some(send) = find::<Element>(&held.root, "[data-act=schedule]") {
                disable(&send, date.value().is_empty());
            }
        }
    });
    // The server's button says nothing about its kind: in the schedule form it sends.
    if let Some(send) = find::<Element>(&root, "[data-act=schedule]") {
        set_attr(&send, "type", Some("submit"));
    }
}

fn disable(button: &Element, yes: bool) {
    button.unchecked_ref::<HtmlButtonElement>().set_disabled(yes);
}

fn picked(root: &Element) -> Vec<Element> {
    all(root, "[data-board] [data-tile][aria-pressed=true]")
}

fn chosen(root: &Element) {
    let count = picked(root).len();
    if let Some(submit) = find::<Element>(root, "[data-act=submit]") {
        disable(&submit, count != 4);
    }
    if let Some(deselect) = find::<Element>(root, "[data-act=deselect]") {
        disable(&deselect, count == 0);
    }
}

fn pick(root: &Element, tile: &Element) {
    let on = tile.get_attribute("aria-pressed").as_deref() == Some("true");
    if on || picked(root).len() < 4 {
        set_attr(tile, "aria-pressed", Some(if on { "false" } else { "true" }));
        chosen(root);
    }
}

fn path(page: &Page, rest: &str) -> String {
    ["/api/connections/grids/", &segment(&page.id), rest].concat()
}

/// Asks for the board as the server now draws it.
async fn redraw(page: &Page) {
    let asked = ["/api/rs/connections-board?id=", &segment(&page.id)].concat();
    let Ok(html) = api::part(&asked).await else { return };
    let Some(board) = find::<Element>(&page.root, "[data-board]") else { return };
    let Some(next) = super::dom::build(&html) else { return };
    let _ = board.replace_with_with_node_1(&next);
    if let Some(send) = find::<Element>(&next, "[data-act=schedule]") {
        set_attr(&send, "type", Some("submit"));
    }
}

fn guess(page: &Page, button: Element) {
    let items: Vec<String> = picked(&page.root).iter().filter_map(|t| t.get_attribute("data-tile")).collect();
    if items.len() != 4 {
        return;
    }
    disable(&button, true);
    let page = page.clone();
    spawn_local(async move {
        let t = use_t("f-party");
        match api::send::<Guessed>("POST", &path(&page, "/guess"), &json!({ "items": items })).await {
            Ok(guessed) => {
                redraw(&page).await;
                if !guessed.correct
                    && let Some(said) = find::<Element>(&page.root, "[data-said]")
                {
                    let words = if guessed.one_away {
                        t.s("one-away", "One away!")
                    } else {
                        t.s("not-a-group", "Not a group.")
                    };
                    said.set_text_content(Some(words));
                }
            }
            Err(error) => {
                disable(&button, false);
                let words = t.s("guess-failed", "Could not check that guess.");
                toast::error(error.message.unwrap_or_else(|| words.to_owned()));
            }
        }
    });
}

fn rate(page: &Page, stars: usize) {
    let page = page.clone();
    spawn_local(async move {
        let body = json!({ "rating": stars });
        if api::send::<serde::de::IgnoredAny>("POST", &path(&page, "/rate"), &body).await.is_ok() {
            toast::success(use_t("f-party").s("rated", "Thanks for rating."));
            redraw(&page).await;
        }
    });
}

fn schedule(page: &Page, date: Option<String>) {
    let page = page.clone();
    spawn_local(async move {
        let t = use_t("f-party");
        let body = json!({ "date": date });
        match api::send::<serde::de::IgnoredAny>("POST", &path(&page, "/schedule"), &body).await {
            Ok(_) => {
                toast::success(match &date {
                    Some(d) => t.s("scheduled", "Scheduled as the daily for {{d}}.").replace("{{d}}", d),
                    None => t.s("unscheduled", "Daily cleared.").to_owned(),
                });
                redraw(&page).await;
            }
            Err(_) => {
                toast::error(t.s("schedule-failed", "Could not schedule (past date?)."));
            }
        }
    });
}

/// The result as squares, one row a group (`shareText`).
fn share(page: &Page) {
    let Some(board) = find::<Element>(&page.root, "[data-board]") else { return };
    let Some(board) = board.get_attribute("data-board").and_then(|b| serde_json::from_str::<Board>(&b).ok()) else {
        return;
    };
    let squares = ["🟨", "🟩", "🟦", "🟪"];
    let rows: Vec<String> = board.found.iter().map(|at| squares[at % 4].repeat(4)).collect();
    let missed = "❌".repeat(board.mistakes);
    let mark = if board.status == "solved" { "✅" } else { "💀" };
    let mut text = format!("RMHConnections \"{}\" {mark}\n{}", board.title, rows.join("\n"));
    if !missed.is_empty() {
        text = [&text, "\n", &missed].concat();
    }
    text = [&text, "\n", &window().location().href().unwrap_or_default()].concat();
    let promise = window().navigator().clipboard().write_text(&text);
    spawn_local(async move {
        let t = use_t("f-party");
        if wasm_bindgen_futures::JsFuture::from(promise).await.is_ok() {
            toast::success(t.s("copied", "Result copied"));
        } else {
            crate::islands::dialogs::copy_fallback(t.s("copy-result", "Copy your result:"), &text);
        }
    });
}

fn delete(page: &Page, button: Element) {
    let page = page.clone();
    spawn_local(async move {
        let t = use_t("f-party");
        let question = Confirm {
            title: t.s("delete-grid", "Delete this grid?").to_owned(),
            danger: true,
            ..Confirm::default()
        };
        let Ok(asked) = lazy::confirm(question).await else { return };
        if !asked.await {
            return;
        }
        disable(&button, true);
        if api::act::<serde::de::IgnoredAny>("DELETE", &path(&page, "")).await.is_ok() {
            super::stay::go(&super::localized("/daily?tab=connections"));
        } else {
            disable(&button, false);
        }
    });
}

fn publish_now(page: &Page, button: Element) {
    disable(&button, true);
    let page = page.clone();
    spawn_local(async move {
        let t = use_t("connections-maker");
        match api::act::<serde::de::IgnoredAny>("POST", &path(&page, "/publish")).await {
            Ok(_) => {
                toast::success(t.s("grid-published", "Grid published."));
                let _ = window().location().reload();
            }
            Err(error) => {
                disable(&button, false);
                let words = t.s("publish-failed", "Could not publish the grid.");
                toast::error(error.message.unwrap_or_else(|| words.to_owned()));
            }
        }
    });
}

fn show(root: &Element, selector: &str, on: bool) {
    for found in all::<Element>(root, selector) {
        set_attr(&found, "hidden", (!on).then_some(""));
    }
}

fn editing(root: &Element, on: bool) {
    show(root, "[data-editor]", on);
    show(root, "[data-board], .cn-author, .cn-foot", !on);
    if on {
        if let Some(input) = find::<HtmlInputElement>(root, "[data-editor] [data-title]") {
            let _ = input.focus();
        }
    }
}

/// The form as it is now: the title and the four groups, trimmed.
fn written(form: &Element) -> (String, Vec<Group>) {
    let value = |input: &Element| input.unchecked_ref::<HtmlInputElement>().value().trim().to_owned();
    let title = find::<Element>(form, "[data-title]").map(|i| value(&i)).unwrap_or_default();
    let groups = all::<Element>(form, "fieldset")
        .iter()
        .map(|set| Group {
            label: find::<Element>(set, "[data-label]").map(|i| value(&i)).unwrap_or_default(),
            items: all::<Element>(set, "[data-item]").iter().map(value).collect(),
        })
        .collect();
    (title, groups)
}

fn check(form: &Element) {
    let (title, groups) = written(form);
    let done = complete(&title, &groups);
    let items: Vec<String> = groups.iter().flat_map(|g| g.items.iter().map(|i| i.to_lowercase())).collect();
    let filled = items.iter().all(|i| !i.is_empty()) && groups.iter().all(|g| g.label.chars().count() >= 2);
    let mut unlike = items.clone();
    unlike.sort();
    unlike.dedup();
    show(form, "[data-dupes]", filled && unlike.len() != 16);
    for (act, off) in [("publish", !done), ("save", !done), ("try", !done), ("draft", title.is_empty())] {
        if let Some(button) = find::<Element>(form, &["[data-act=", act, "]"].concat()) {
            disable(&button, off);
        }
    }
}

fn body(title: &str, groups: &[Group]) -> Value {
    let groups: Vec<Value> = groups.iter().map(|g| json!({ "label": g.label, "items": g.items })).collect();
    json!({ "title": title, "groups": groups })
}

fn editor(form: Element) {
    check(&form);
    let held = form.clone();
    listen(&form, "input", false, move |_| check(&held));
    let id = form.get_attribute("data-editor").unwrap_or_default();
    let draft = form.get_attribute("data-draft").as_deref() == Some("true");
    let held = form.clone();
    listen(&form, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button[data-act]") else { return };
        let act = button.get_attribute("data-act").unwrap_or_default();
        if !matches!(act.as_str(), "publish" | "draft" | "save") {
            return;
        }
        let (title, groups) = written(&held);
        let body = body(&title, &groups);
        let id = id.clone();
        disable(&button, true);
        spawn_local(async move {
            let t = use_t("connections-maker");
            let publish = act == "publish";
            let done = match (id.is_empty(), publish) {
                (true, _) => {
                    let mut body = body;
                    if act == "draft" {
                        body["draft"] = true.into();
                    }
                    api::send::<Made>("POST", "/api/connections/grids", &body).await.map(|made| Some(made.id))
                }
                (false, _) => {
                    let base = ["/api/connections/grids/", &segment(&id)].concat();
                    let mut done = api::send::<serde::de::IgnoredAny>("PATCH", &base, &body).await.map(|_| None);
                    if done.is_ok() && publish {
                        let to = [&base, "/publish"].concat();
                        done = api::act::<serde::de::IgnoredAny>("POST", &to).await.map(|_| None);
                    }
                    done
                }
            };
            match done {
                Ok(made) => {
                    toast::success(match (publish, draft) {
                        (true, _) => t.s("grid-published", "Grid published."),
                        (false, true) => t.s("draft-saved", "Draft saved."),
                        (false, false) => t.s("changes-saved", "Changes saved."),
                    });
                    match made {
                        Some(made) => {
                            super::stay::go(&super::localized(&["/connections/u/", &segment(&made)].concat()));
                        }
                        None => {
                            let _ = window().location().reload();
                        }
                    }
                }
                Err(error) => {
                    disable(&button, false);
                    let words = match act.as_str() {
                        "publish" => t.s("publish-failed", "Could not publish the grid."),
                        "draft" => t.s("draft-failed", "Could not save the draft."),
                        _ => t.s("save-failed", "Could not save the changes."),
                    };
                    toast::error(error.message.unwrap_or_else(|| words.to_owned()));
                }
            }
        });
    });
}

struct Practice {
    groups: Vec<Group>,
    order: Vec<String>,
    play: Play,
    picked: Vec<String>,
    said: String,
}

#[derive(Deserialize)]
struct Held {
    groups: Vec<(String, Vec<String>)>,
}

/// "Try it": the author plays their own grid here, as a player would. Nothing is sent.
fn try_it(page: &Page) {
    let root = page.root.clone();
    let form = find::<Element>(&root, "[data-editor]:not([hidden])");
    let groups: Vec<Group> = match &form {
        Some(form) => written(form).1,
        None => find::<Element>(&root, "[data-author]")
            .and_then(|a| a.get_attribute("data-author"))
            .and_then(|a| serde_json::from_str::<Held>(&a).ok())
            .map(|held| held.groups.into_iter().map(|(label, items)| Group { label, items }).collect())
            .unwrap_or_default(),
    };
    let seed = if page.id.is_empty() { "draft" } else { &page.id };
    let order = stable_order(seed, groups.iter().flat_map(|g| g.items.clone()).collect());
    let Some(held) = find::<Element>(&root, "[data-try]") else { return };
    let editing_now = form.is_some();
    show(&root, "[data-board], .cn-author, .cn-foot, [data-editor]", false);
    let state = Rc::new(RefCell::new(Practice {
        groups,
        order,
        play: Play::default(),
        picked: Vec::new(),
        said: String::new(),
    }));
    let stage = document().create_element("div");
    let Ok(stage) = stage else { return };
    stage.set_class_name("cn-play");
    held.set_inner_html("");
    let _ = held.append_child(&stage);
    practice_draw(&stage, &state.borrow());
    let drawn = stage.clone();
    listen(&stage, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button") else { return };
        let tile = button.get_attribute("data-tile");
        match (button.get_attribute("data-act").as_deref(), tile) {
            (_, Some(tile)) => {
                let mut state = state.borrow_mut();
                if let Some(at) = state.picked.iter().position(|p| *p == tile) {
                    state.picked.remove(at);
                } else if state.picked.len() < 4 {
                    state.picked.push(tile.clone());
                }
                practice_draw(&drawn, &state);
                // The tile was drawn again: focus stays where the reader was.
                for again in all::<web_sys::HtmlElement>(&drawn, "[data-tile]") {
                    if again.get_attribute("data-tile").as_deref() == Some(&tile) {
                        let _ = again.focus();
                    }
                }
            }
            (Some("deselect"), None) => {
                state.borrow_mut().picked.clear();
                practice_draw(&drawn, &state.borrow());
            }
            (Some("submit"), None) => {
                let t = use_t("connections-maker");
                let mut state = state.borrow_mut();
                let state = &mut *state;
                let judged = judge(&state.groups, &mut state.play, &state.picked);
                state.said = match judged {
                    Judged::Invalid => t.s("practice-bad-pick", "Pick four different items."),
                    Judged::Hit if state.play.solved() => t.s("practice-solved-msg", "Solved. Nothing was saved."),
                    Judged::Hit => t.s("practice-found", "You found a group."),
                    Judged::Miss { .. } if state.play.failed() => {
                        t.s("practice-failed-msg", "Out of mistakes. Nothing was saved.")
                    }
                    Judged::Miss { one_away: true } => t.s("practice-one-away", "One away."),
                    Judged::Miss { one_away: false } => t.s("practice-not-group", "Not a group."),
                }
                .to_owned();
                if judged != Judged::Invalid {
                    state.picked.clear();
                }
                practice_draw(&drawn, state);
            }
            (Some("again"), None) => {
                let mut state = state.borrow_mut();
                state.play = Play::default();
                state.picked.clear();
                state.said.clear();
                practice_draw(&drawn, &state);
            }
            (Some("exit"), None) => {
                held.set_inner_html("");
                show(&root, "[data-board], .cn-author, .cn-foot", !editing_now);
                show(&root, "[data-editor]", editing_now);
            }
            _ => {}
        }
    });
}

fn practice_button(act: &str, variant: &str, class: &str, words: &str, off: bool) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant,
        r#"" class=""#,
        class,
        r#"" data-act=""#,
        act,
        "\"",
        if off { " disabled" } else { "" },
        ">",
        &esc(words),
        "</button>",
    ]
    .concat()
}

fn practice_draw(stage: &Element, state: &Practice) {
    let t = use_t("connections-maker");
    let done = state.play.solved() || state.play.failed();
    let band = |at: usize, group: &Group, missed: bool| {
        [
            r#"<li class="cn-band band-"#,
            &(at % 4).to_string(),
            if missed { " cn-missed" } else { "" },
            r#""><b dir="auto">"#,
            &esc(&group.label),
            r#"</b><span dir="auto">"#,
            &esc(&group.items.join(", ")),
            "</span></li>",
        ]
        .concat()
    };
    let mut bands: String =
        state.play.found.iter().map(|&at| band(at, &state.groups[at], false)).collect();
    if done {
        let had = state.play.found.len();
        let rest = (0..state.groups.len()).filter(|at| !state.play.found.contains(at));
        bands.extend(rest.enumerate().map(|(i, at)| band(had + i, &state.groups[at], true)));
    }
    let solved: Vec<&String> = state.play.found.iter().flat_map(|&at| state.groups[at].items.iter()).collect();
    let tiles: String = state
        .order
        .iter()
        .filter(|item| !done && !solved.contains(item))
        .map(|item| {
            [
                r#"<button type="button" dir="auto" data-tile=""#,
                &esc(item),
                r#"" aria-pressed=""#,
                if state.picked.contains(item) { "true" } else { "false" },
                if item.chars().count() > 8 { "\" class=\"cn-long\">" } else { "\">" },
                &esc(item),
                "</button>",
            ]
            .concat()
        })
        .collect();
    let left = MISTAKES.saturating_sub(state.play.mistakes).to_string();
    let count = t.s("practice-mistakes-left", "Mistakes left: {{n}}").replace("{{n}}", &left);
    let said = match (done, state.said.is_empty()) {
        (true, _) => state.said.clone(),
        (false, true) => count,
        (false, false) => [&count, " · ", &state.said].concat(),
    };
    let acts = if done {
        practice_button("again", "primary", PRIMARY, t.s("practice-again", "Try again"), false)
    } else {
        [
            practice_button(
                "deselect",
                "default",
                DEFAULT,
                t.s("practice-deselect", "Deselect"),
                state.picked.is_empty(),
            ),
            practice_button("submit", "primary", PRIMARY, t.s("practice-submit", "Submit"), state.picked.len() != 4),
        ]
        .concat()
    };
    let note = t.s("practice-note", "You are trying your own grid. Guesses are checked here and nothing is saved.");
    stage.set_inner_html(
        &[
            r#"<p class="cn-note">"#,
            &esc(note),
            r#"</p><ul class="cn-bands">"#,
            &bands,
            r#"</ul><div class="cn-tiles">"#,
            &tiles,
            r#"</div><p class="cn-left" aria-live="polite">"#,
            &esc(&said),
            r#"</p><div class="cn-acts">"#,
            &acts,
            &practice_button("exit", "ghost", GHOST, t.s("practice-exit", "Stop trying it"), false),
            "</div>",
        ]
        .concat(),
    );
}
