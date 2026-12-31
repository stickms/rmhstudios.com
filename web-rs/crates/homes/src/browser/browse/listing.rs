//! A listing: the film roll, the owner's controls, the message, the report, the roommate quiz and the rent split.

use std::rc::Rc;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::{api, dom, lazy, listen, motion, stay};
use site_ui::islands::{dialogs, toast};
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent};

use super::{
    attr, common, confirmed, encoded, failed, here, on, pressed, set_hidden, set_text, split, swap, toast_next, value,
    word, words,
};

fn frames(roll: &Element) -> Vec<Element> {
    dom::all(roll, "[data-i]")
}

/// The frame in view: the one that shows the most of itself in the strip.
fn lit(strip: &Element) -> usize {
    let view = strip.get_bounding_client_rect();
    let shown = |frame: &Element| {
        let rect = frame.get_bounding_client_rect();
        (rect.right().min(view.right()) - rect.left().max(view.left())).max(0.0) / rect.width().max(1.0)
    };
    let current = attr(strip, "data-lit").parse::<usize>().unwrap_or(0);
    let all = frames(strip);
    if all.get(current).is_some_and(|f| shown(f) > 0.6) {
        return current;
    }
    all.iter().position(|f| shown(f) > 0.6).unwrap_or(current)
}

fn light(root: &Element, strip: &Element, at: usize) {
    let _ = strip.set_attribute("data-lit", &at.to_string());
    let all = frames(strip);
    for (i, frame) in all.iter().enumerate() {
        let _ = frame.class_list().toggle_with_force("is-lit", i == at);
    }
    for (i, tick) in dom::all::<Element>(root, ".lp-ruler i").iter().enumerate() {
        let _ = tick.class_list().toggle_with_force("is-on", i == at);
    }
    if let Some(ruler) = dom::find::<Element>(root, ".lp-ruler") {
        let said = attr(&ruler, "data-label")
            .replace("{{n}}", &(at + 1).to_string())
            .replace("{{count}}", &all.len().to_string());
        dom::set_attr(&ruler, "aria-label", Some(&said));
    }
    for button in dom::all::<Element>(root, ".lp-step") {
        let end = if attr(&button, "data-step") == "-1" { at == 0 } else { at + 1 >= all.len() };
        dom::set_attr(&button, "disabled", end.then_some(""));
    }
}

fn go(strip: &Element, by: isize) {
    let all = frames(strip);
    let at = (lit(strip) as isize + by).clamp(0, all.len() as isize - 1).max(0) as usize;
    let Some(target) = all.get(at) else { return };
    let options = web_sys::ScrollIntoViewOptions::new();
    options.set_behavior(if motion::motion_still() {
        web_sys::ScrollBehavior::Auto
    } else {
        web_sys::ScrollBehavior::Smooth
    });
    options.set_inline(web_sys::ScrollLogicalPosition::Center);
    options.set_block(web_sys::ScrollLogicalPosition::Nearest);
    target.scroll_into_view_with_scroll_into_view_options(&options);
}

/// A photo that does not load is the lot's elevation, with a line that says why.
fn broken(img: &Element) {
    let Ok(Some(roll)) = img.closest("[data-roll]") else { return };
    let Some(template) = dom::find::<web_sys::HtmlTemplateElement>(&roll, "[data-elev]") else { return };
    let Some(drawing) = template.content().first_element_child().and_then(|d| d.clone_node_with_deep(true).ok()) else {
        return;
    };
    let drawing: Element = drawing.unchecked_into();
    let alt = attr(img, "alt");
    if alt.is_empty() {
        dom::set_attr(&drawing, "aria-hidden", Some("true"));
    } else {
        dom::set_attr(&drawing, "role", Some("img"));
        dom::set_attr(&drawing, "aria-label", Some(&alt));
    }
    let _ = img.replace_with_with_node_1(&drawing);
}

fn photos(root: &Element) {
    for img in dom::all::<Element>(root, ".lp-img img") {
        let complete = super::field(&img, "complete").is_truthy();
        if complete && super::field(&img, "naturalWidth").as_f64() == Some(0.0) {
            broken(&img);
        } else {
            let failed = img.clone();
            on(&img, "error", move |_| broken(&failed));
        }
    }
    if let Some(strip) = dom::find::<Element>(root, ".lp-strip") {
        let (root, at) = (root.clone(), strip.clone());
        on(&strip, "scroll", move |_| light(&root, &at, lit(&at)));
        let at = strip.clone();
        on(&strip, "keydown", move |event| {
            let rtl = document().document_element().is_some_and(|h| attr(&h, "dir") == "rtl");
            let key = event.unchecked_ref::<KeyboardEvent>().key();
            let next = key == if rtl { "ArrowLeft" } else { "ArrowRight" };
            let prev = key == if rtl { "ArrowRight" } else { "ArrowLeft" };
            if next || prev {
                event.prevent_default();
                go(&at, if next { 1 } else { -1 });
            }
        });
    }
}

fn path(id: &str) -> String {
    format!("/api/homes/listings/{}", encoded(id))
}

/// After the owner changed the status: the stamp, the price line and the controls as the server draws them now.
fn redraw(root: Element) {
    leptos::task::spawn_local(async move {
        if let Some(served) = dom::served(&here()).await {
            swap(&root, &served, &["owner", "roll", "head"]);
            photos(&root);
        }
    });
}

pub fn run(root: Element) {
    let id = attr(&root, "data-homes-listing");
    let words = Rc::new(words(&root, "data-words"));
    common::run(&root, Rc::new(|_, _| {}));
    photos(&root);
    {
        // The viewing, counted as React's read of the listing counts it: from a browser.
        let path = path(&id);
        leptos::task::spawn_local(async move {
            let _ = api::get::<Value>(&path).await;
        });
    }

    {
        let (root, id, words) = (root.clone(), id.clone(), words.clone());
        on(&root.clone(), "change", move |event| {
            let Some(select) = pressed(&event, "[data-status]") else { return };
            let status = value(&select);
            dom::set_attr(&select, "disabled", Some(""));
            let (root, id, words) = (root.clone(), id.clone(), words.clone());
            leptos::task::spawn_local(async move {
                match api::send::<Value>("PATCH", &path(&id), &json!({ "status": status })).await {
                    Ok(_) => {
                        let label = match status.as_str() {
                            "ACTIVE" => "active",
                            "RENTED" => "rented",
                            "SOLD" => "sold",
                            _ => "removed",
                        };
                        toast::success(word(&words, "marked").replace("{{status}}", label));
                        redraw(root);
                    }
                    Err(error) => {
                        dom::set_attr(&select, "disabled", None);
                        failed(&error, &word(&words, "errStatus"));
                    }
                }
            });
        });
    }

    let (at, id_of, said) = (root.clone(), id.clone(), words.clone());
    on(&root, "click", move |event| {
        if let Some(button) = pressed(&event, ".lp-step") {
            if let Some(strip) = dom::find::<Element>(&at, ".lp-strip") {
                go(&strip, attr(&button, "data-step").parse().unwrap_or(1));
            }
        } else if pressed(&event, "[data-delete]").is_some() {
            let (id, words) = (id_of.clone(), said.clone());
            leptos::task::spawn_local(async move {
                let question =
                    dialogs::Confirm { title: word(&words, "deleteTitle"), danger: true, ..Default::default() };
                if !confirmed(question).await {
                    return;
                }
                match api::act::<Value>("DELETE", &path(&id)).await {
                    Ok(_) => {
                        toast_next(&word(&words, "deleted"));
                        stay::go("/homes/manage");
                    }
                    Err(_) => {
                        toast::error(word(&words, "errDelete"));
                    }
                }
            });
        } else if let Some(button) = pressed(&event, "[data-message]") {
            if button.has_attribute("data-login") {
                stay::go(&attr(&button, "data-login"));
                return;
            }
            dom::set_attr(&button, "disabled", Some(""));
            let (to, words) = (attr(&button, "data-message"), said.clone());
            leptos::task::spawn_local(async move {
                match api::send::<Value>("POST", "/api/messages", &json!({ "recipientId": to })).await {
                    Ok(answer) => {
                        let conversation = answer["conversationId"].as_str().unwrap_or_default();
                        stay::go(&format!("/messages/{}", encoded(conversation)));
                    }
                    Err(error) => {
                        dom::set_attr(&button, "disabled", None);
                        let fallback = if error.status == 0 { "errMessage" } else { "errConversation" };
                        failed(&error, &word(&words, fallback));
                    }
                }
            });
        } else if pressed(&event, "[data-report]").is_some() {
            let id = id_of.clone();
            leptos::task::spawn_local(async move {
                let _ = lazy::report("home-listing", id).await;
            });
        } else if let Some(button) = pressed(&event, "[data-quiz-toggle]") {
            let open = attr(&button, "aria-expanded") != "true";
            dom::set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
            if let Some(quiz) = dom::find::<Element>(&at, "[data-quiz]") {
                set_hidden(&quiz, !open);
            }
        } else if let Some(button) = pressed(&event, "[data-split-toggle]") {
            let open = attr(&button, "aria-expanded") != "true";
            dom::set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
            button.set_text_content(Some(&attr(&button, if open { "data-hide" } else { "data-show" })));
            let Some(panel) = dom::find::<Element>(&at, "[data-split]") else { return };
            let Some(host) = dom::find::<Element>(&panel, "[data-split-host]") else { return };
            if open {
                split::mount(&panel, &host);
            } else {
                host.set_inner_html("");
            }
        }
    });

    listen(&root.clone(), "submit", false, move |event| {
        let Some(form) = pressed(&event, "[data-quiz]") else { return };
        event.prevent_default();
        let answer = |name: &str| {
            dom::find::<Element>(&form, &format!("[name=\"{name}\"]")).map(|s| value(&s)).unwrap_or_default()
        };
        let number = |name: &str| answer(name).parse::<u8>().unwrap_or(3);
        let body = json!({
            "sleep": number("sleep"),
            "guests": number("guests"),
            "cleanliness": number("cleanliness"),
            "noise": number("noise"),
            "pets": answer("pets"),
        });
        let (root, id, form) = (root.clone(), id.clone(), form.clone());
        leptos::task::spawn_local(async move {
            if let Err(error) = api::send::<Value>("PUT", "/api/homes/roommate", &body).await {
                failed(&error, "Something went wrong");
                return;
            }
            let Some(section) = dom::find::<Element>(&root, "[data-roommate]") else { return };
            toast::success(attr(&section, "data-saved"));
            set_hidden(&form, true);
            let toggle = dom::find::<Element>(&section, "[data-quiz-toggle]");
            if let Some(toggle) = &toggle {
                dom::set_attr(toggle, "aria-expanded", Some("false"));
            }
            let Ok(found) = api::get::<Value>(&format!("{}/roommate", path(&id))).await else { return };
            let status = found["status"].as_str().unwrap_or_default();
            for line in dom::all::<Element>(&section, "[data-rm]") {
                set_hidden(&line, attr(&line, "data-rm") != status);
            }
            set_text(&section, "[data-rm-percent]", &found["percent"].as_u64().unwrap_or(0).to_string());
            if let Some(toggle) = &toggle {
                let words = attr(toggle, if status == "no-quiz" { "data-start" } else { "data-retake" });
                toggle.set_text_content(Some(&words));
            }
        });
    });
}
