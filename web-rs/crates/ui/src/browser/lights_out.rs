//! The boards of /lights-out: more of the wall, making a board, and playing one.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlButtonElement, HtmlInputElement, HtmlSelectElement};

use super::dom::{act, all, find, set_attr};
use super::{api, document, lazy, listen, post, stay};
use crate::calc::lights::{MAX_PRESSES, Shape, verdict};
use crate::i18n::use_t;
use crate::islands::dialogs::{self, Confirm};
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".lo-page") else { return };
    if find::<Element>(&root, ".lo-wall").is_some() {
        wall(&root);
    }
    if let Some(stage) = find::<Element>(&root, "[data-maker]") {
        maker(stage);
    }
    if let Some(stage) = find::<Element>(&root, "[data-play]") {
        play(stage);
    }
}

fn failed(error: &api::ApiError) {
    let t = use_t("lights-out-maker");
    let words = error.message.clone().filter(|m| !m.is_empty());
    toast::error(words.unwrap_or_else(|| t.s("failed", "That did not work. Try again.").to_owned()));
}

fn busy(button: &Element, on: bool) {
    if let Some(button) = button.dyn_ref::<HtmlButtonElement>() {
        button.set_disabled(on);
    }
    set_attr(button, "aria-busy", on.then_some("true"));
}

fn pressed(event: &Event) -> Option<(String, Element)> {
    let name = act(event)?;
    let at = event.target()?.dyn_into::<Element>().ok()?.closest("[data-act]").ok()??;
    Some((name, at))
}

/// "Show more": the next boards are put at the end of the wall.
fn wall(root: &Element) {
    let within = root.clone();
    listen(root, "click", false, move |event| {
        let Some((name, button)) = pressed(&event) else { return };
        if name != "more" || button.has_attribute("aria-busy") {
            return;
        }
        let tab = button.get_attribute("data-tab").unwrap_or_default();
        let cursor = button.get_attribute("data-cursor").unwrap_or_default();
        let path =
            ["/api/rs/lights-out-boards?tab=", &tab, "&cursor=", &String::from(js_sys::encode_uri_component(&cursor))]
                .concat();
        busy(&button, true);
        let root = within.clone();
        spawn_local(async move {
            let Ok(html) = api::part(&path).await else {
                busy(&button, false);
                toast::error(use_t("lights-out-maker").s("boards-error", "Could not load the boards."));
                return;
            };
            let Some(fresh) = super::dom::build(&html) else { return };
            let (Some(wall), Some(place)) = (find::<Element>(&root, ".lo-wall"), find::<Element>(&root, ".lo-more"))
            else {
                return;
            };
            for card in all::<Element>(&fresh, ".lo-wall > li") {
                let _ = wall.append_child(&card);
            }
            place.set_inner_html("");
            if let Some(next) = find::<Element>(&fresh, "[data-act=more]") {
                let _ = place.append_child(&next);
            }
        });
    });
}

/// The board as its attributes say it stands.
fn read(stage: &Element) -> Option<(Shape, u64)> {
    let grid = find::<Element>(stage, ".lo-grid")?;
    let shape = Shape::from_value(&grid.get_attribute("data-shape")?)?;
    let lit = shape.decode(&grid.get_attribute("data-lit")?)?;
    Some((shape, lit))
}

/// Shows `lit` on the lamps that are there, so that focus stays on the one pressed.
fn show(stage: &Element, shape: Shape, lit: u64) {
    let Some(grid) = find::<Element>(stage, ".lo-grid") else { return };
    set_attr(&grid, "data-lit", Some(&shape.encode(lit)));
    for (cell, (r, c)) in all::<Element>(&grid, ".lo-cell").iter().zip(shape.cells()) {
        set_attr(cell, "aria-pressed", Some(if lit & shape.bit(r, c) != 0 { "true" } else { "false" }));
    }
}

fn place_of(button: &Element) -> Option<(usize, usize)> {
    let at = |name: &str| button.get_attribute(name)?.parse().ok();
    Some((at("data-r")?, at("data-c")?))
}

#[derive(Serialize)]
struct StoredShape<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    rows: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cols: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<&'a str>,
}

#[derive(Deserialize)]
struct Made {
    id: String,
}

fn stored(shape: Shape) -> StoredShape<'static> {
    use crate::calc::lights::Kind;
    let none = StoredShape { kind: "rect", rows: None, cols: None, size: None, label: None };
    match shape.kind {
        Kind::Rect => StoredShape { rows: Some(shape.rows), cols: Some(shape.cols), ..none },
        Kind::Triangle => StoredShape { kind: "triangle", size: Some(shape.rows), ..none },
        Kind::Custom => StoredShape { kind: "custom", label: Some(shape.label), ..none },
    }
}

fn title_of(stage: &Element) -> String {
    find::<HtmlInputElement>(stage, "[name=title]").map(|i| i.value().trim().to_owned()).unwrap_or_default()
}

/// The verdict, and whether Publish may be pressed.
fn judge(stage: &Element) {
    let Some((shape, lit)) = read(stage) else { return };
    let (words, fine) = verdict(shape, lit);
    if let Some(line) = find::<Element>(stage, ".lo-verdict")
        && line.text_content().as_deref() != Some(&words)
    {
        line.set_text_content(Some(&words));
    }
    if let Some(publish) = find::<HtmlButtonElement>(stage, "[data-act=publish]") {
        publish.set_disabled(!fine || title_of(stage).is_empty() || publish.has_attribute("aria-busy"));
    }
}

fn redraw(stage: &Element, shape: Shape, lit: u64) {
    if let Some(field) = find::<Element>(stage, ".lo-field-board") {
        field.set_inner_html(&shape.board(lit, false));
    }
    judge(stage);
}

fn chosen(stage: &Element) -> Option<Shape> {
    let value = |name: &str| {
        find::<HtmlSelectElement>(stage, &["[name=", name, "]"].concat()).map(|s| s.value()).unwrap_or_default()
    };
    let shape = value("shape");
    if shape == "rect" {
        Shape::rect(value("rows").parse().ok()?, value("cols").parse().ok()?)
    } else {
        Shape::from_value(&shape)
    }
}

fn maker(stage: Element) {
    let within = stage.clone();
    listen(&stage, "change", false, move |event| {
        if event.target().is_some_and(|t| t.dyn_ref::<HtmlSelectElement>().is_some())
            && let Some(shape) = chosen(&within)
        {
            // The sides are a rectangle's alone.
            let rect = find::<HtmlSelectElement>(&within, "[name=shape]").is_some_and(|s| s.value() == "rect");
            for field in all::<Element>(&within, ".lo-field--rows, .lo-field--cols") {
                set_attr(&field, "hidden", (!rect).then_some(""));
            }
            redraw(&within, shape, 0);
        }
    });
    let within = stage.clone();
    listen(&stage, "input", false, move |_| judge(&within));
    let within = stage.clone();
    listen(&stage, "click", false, move |event| {
        let Some((name, button)) = pressed(&event) else { return };
        let Some((shape, lit)) = read(&within) else { return };
        match name.as_str() {
            // Setting the starting lights: a press flips that one light, not its neighbours.
            "cell" => {
                let Some((r, c)) = place_of(&button) else { return };
                show(&within, shape, lit ^ shape.bit(r, c));
                judge(&within);
            }
            "scramble" => {
                show(&within, shape, shape.scramble(js_sys::Math::random));
                judge(&within);
            }
            "clear" => {
                show(&within, shape, 0);
                judge(&within);
            }
            "publish" => {
                let title = title_of(&within);
                if button.has_attribute("aria-busy") || title.is_empty() || !verdict(shape, lit).1 {
                    return;
                }
                busy(&button, true);
                let body = json!({ "title": title, "shape": stored(shape), "cells": shape.encode(lit) });
                spawn_local(async move {
                    match api::send::<Made>("POST", "/api/lights-out/b", &body).await {
                        Ok(made) => {
                            toast::success(use_t("lights-out-maker").s("published", "Board published"));
                            stay::go(
                                &["/lights-out/b/", &String::from(js_sys::encode_uri_component(&made.id))].concat(),
                            );
                        }
                        Err(error) => {
                            failed(&error);
                            busy(&button, false);
                        }
                    }
                });
            }
            _ => {}
        }
    });
}

#[derive(Deserialize)]
struct Recorded {
    moves: usize,
    best: usize,
    improved: bool,
}

struct Attempt {
    stage: Element,
    id: String,
    start: (Shape, u64),
    presses: RefCell<Vec<(usize, usize)>>,
    /// Counts restarts, so that an answer to an attempt given up is not shown on the next.
    round: Cell<u32>,
}

impl Attempt {
    fn signed_in(&self) -> bool {
        self.stage.has_attribute("data-signed")
    }

    fn count(&self, moves: usize, solved: bool) {
        let t = use_t("lights-out-maker");
        if let Some(n) = find::<Element>(&self.stage, ".lo-count__n") {
            n.set_text_content(Some(&moves.to_string()));
        }
        let words = if solved {
            t.count("solved-line", "Solved in {{count}} move", "Solved in {{count}} moves", moves)
        } else {
            t.count("moves-line", "{{count}} move", "{{count}} moves", moves)
        };
        if let Some(line) = find::<Element>(&self.stage, ".lo-count__words") {
            line.set_text_content(Some(&words));
        }
        set_attr(&self.stage, "data-solved", solved.then_some(""));
        for cell in all::<HtmlButtonElement>(&self.stage, ".lo-cell") {
            cell.set_disabled(solved);
        }
        if let Some(record) = find::<Element>(&self.stage, ".lo-record") {
            set_attr(&record, "hidden", (!solved).then_some(""));
        }
    }

    fn outcome(&self, words: Option<&str>) {
        let Some(line) = find::<Element>(&self.stage, ".lo-outcome") else { return };
        line.set_text_content(words);
        set_attr(&line, "hidden", words.is_none().then_some(""));
    }
}

fn press(attempt: &Rc<Attempt>, r: usize, c: usize) {
    let Some((shape, lit)) = read(&attempt.stage) else { return };
    if lit == 0 || attempt.presses.borrow().len() >= MAX_PRESSES {
        return;
    }
    let next = lit ^ shape.footprint(r, c);
    attempt.presses.borrow_mut().push((r, c));
    let moves = attempt.presses.borrow().len();
    show(&attempt.stage, shape, next);
    attempt.count(moves, next == 0);
    if !attempt.signed_in() {
        return;
    }
    let path = ["/api/lights-out/b/", &attempt.id].concat();
    // The first press counts as a play; the server ignores every later one.
    if moves == 1 {
        let path = [&path, "/play"].concat();
        spawn_local(async move {
            let _ = api::act::<Value>("POST", &path).await;
        });
    }
    if next != 0 {
        return;
    }
    let body = json!({ "presses": *attempt.presses.borrow() });
    let (attempt, round) = (attempt.clone(), attempt.round.get());
    spawn_local(async move {
        match api::send::<Recorded>("POST", &[&path, "/solve"].concat(), &body).await {
            Ok(said) => {
                if attempt.round.get() == round {
                    attempt.count(said.moves, true);
                    let t = use_t("lights-out-maker");
                    let words = if said.improved {
                        t.count("new-best", "New best: {{count}}", "New best: {{count}}", said.best)
                    } else {
                        t.count("your-best", "Your best: {{count}}", "Your best: {{count}}", said.best)
                    };
                    attempt.outcome(Some(&words));
                }
                if let Ok(html) = api::part(&["/api/rs/lights-out-fewest/", &attempt.id].concat()).await
                    && let Some(fresh) = super::dom::build(&html)
                    && let Some(list) = find::<Element>(&attempt.stage, ".lo-fewest")
                {
                    list.set_inner_html(&fresh.inner_html());
                }
            }
            Err(error) => failed(&error),
        }
    });
}

fn address() -> String {
    let location = window().location();
    [location.origin().unwrap_or_default(), location.pathname().unwrap_or_default()].concat()
}

fn remove(id: String, button: Element) {
    let t = use_t("lights-out-maker");
    let ask = Confirm {
        title: t.s("delete-title", "Delete this board?").to_owned(),
        description: Some(t.s("delete-description", "Its link stops working and its moves are lost.").to_owned()),
        confirm_label: Some(t.s("delete-confirm", "Delete board").to_owned()),
        danger: true,
        ..Confirm::default()
    };
    spawn_local(async move {
        if !dialogs::confirm(ask).await || button.has_attribute("aria-busy") {
            return;
        }
        busy(&button, true);
        match api::act::<Value>("DELETE", &["/api/lights-out/b/", &id].concat()).await {
            Ok(_) => stay::go("/lights-out/boards"),
            Err(error) => {
                failed(&error);
                busy(&button, false);
            }
        }
    });
}

fn play(stage: Element) {
    let Some(start) = read(&stage) else { return };
    let id = stage.get_attribute("data-play").unwrap_or_default();
    let attempt =
        Rc::new(Attempt { stage: stage.clone(), id, start, presses: RefCell::default(), round: Cell::new(0) });
    // A page kept by the browser may come back half played; what is counted is what was pressed here.
    listen(&stage, "click", false, move |event| {
        let Some((name, button)) = pressed(&event) else { return };
        match name.as_str() {
            "cell" => {
                if let Some((r, c)) = place_of(&button) {
                    press(&attempt, r, c);
                }
            }
            "restart" => {
                attempt.round.set(attempt.round.get().wrapping_add(1));
                attempt.presses.borrow_mut().clear();
                show(&attempt.stage, attempt.start.0, attempt.start.1);
                attempt.count(0, false);
                attempt.outcome(None);
            }
            "copy" => post::copy(&address()),
            "post" => {
                let text = attempt.stage.get_attribute("data-share-text").unwrap_or_default();
                let encoded = |s: &str| String::from(js_sys::encode_uri_component(s));
                stay::go(
                    &["/share?title=&text=", &encoded(&text), "&url=", &encoded(&address()), "&pending="].concat(),
                );
            }
            "delete" => remove(attempt.id.clone(), button),
            "report" => {
                let id = attempt.id.clone();
                spawn_local(async move {
                    let _ = lazy::report("lights-out-board", id).await;
                });
            }
            _ => {}
        }
    });
}
