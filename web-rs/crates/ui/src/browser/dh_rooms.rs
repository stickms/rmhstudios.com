//! /im/join, an invite to a world, and the phone as a controller (`pages/dh_rooms.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlButtonElement, HtmlInputElement, PointerEvent};

use super::dom::{all, find, set_attr};
use super::socket::{Auth, Heard, Socket};
use super::{api, document, listen, stay};
use crate::calc::dh_codes;
use crate::i18n::use_t;
use crate::islands::toast;

pub fn attach() {
    if let Ok(Some(form)) = document().query_selector("[data-dh-join]") {
        join(form);
    }
    if let Ok(Some(form)) = document().query_selector("[data-dh-enter]") {
        enter(form);
    }
    if let Ok(Some(button)) = document().query_selector("[data-dh-copy]") {
        copy(button);
    }
    if let Ok(Some(root)) = document().query_selector("[data-dh-pad]") {
        pad(root);
    }
}

fn join(form: Element) {
    let Some(input) = find::<HtmlInputElement>(&form, "input") else { return };
    let Some(wrong) = find::<Element>(&form, "#join-code-error") else { return };
    let say = |input: &HtmlInputElement, error: &Element, bad: bool| {
        set_attr(error, "hidden", (!bad).then_some(""));
        set_attr(input, "aria-invalid", bad.then_some("true"));
        set_attr(input, "aria-describedby", bad.then_some("join-code-error"));
    };
    let (typed, error) = (input.clone(), wrong.clone());
    listen(&input, "input", false, move |_| say(&typed, &error, false));
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        match dh_codes::read(&input.value()) {
            Some(code) => stay::go(&["/im/join/", &dh_codes::show(&code)].concat()),
            None => say(&input, &wrong, true),
        }
    });
}

fn refusal(status: u16, code: &str) -> &'static str {
    let t = use_t("pages");
    match if status == 429 { "too_many" } else { code } {
        "password_needed" => t.s("world-invite-need-password", "This world has a password. Ask its owner for it."),
        "wrong_password" => t.s("world-invite-wrong-password", "That is not the password."),
        "banned" => t.s("world-invite-banned", "The owner has shut you out of this world."),
        "too_many" => t.s("world-invite-too-many", "Too many tries. Wait a few minutes."),
        _ => t.s("generic-error", "Something went wrong. Please try again."),
    }
}

fn enter(form: Element) {
    let code = form.get_attribute("data-dh-enter").unwrap_or_default();
    let within = form.clone();
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let form = within.clone();
        let Some(button) = find::<HtmlButtonElement>(&form, "button[type=submit]") else { return };
        let Some(error) = find::<Element>(&form, "#invite-error") else { return };
        if button.disabled() {
            return;
        }
        let password = find::<HtmlInputElement>(&form, "input");
        let mut body = json!({ "code": code });
        if let Some(word) = password.as_ref().map(HtmlInputElement::value).filter(|word| !word.is_empty()) {
            body["password"] = word.into();
        }
        button.set_disabled(true);
        set_attr(&button, "aria-busy", Some("true"));
        set_attr(&error, "hidden", Some(""));
        spawn_local(async move {
            let answer = api::raw(
                "POST",
                "/api/worlds/enter",
                Some(JsValue::from_str(&body.to_string())),
                &[("content-type", "application/json")],
                Some(15_000),
            )
            .await;
            button.set_disabled(false);
            set_attr(&button, "aria-busy", None);
            let why = match answer {
                Ok(answer) if answer.ok() => {
                    if let Ok(Some(inside)) = document().query_selector("[data-dh-inside]") {
                        set_attr(&inside, "hidden", None);
                    }
                    super::leave_behind();
                    form.remove();
                    return;
                }
                Ok(answer) => refusal(answer.status, answer.body["code"].as_str().unwrap_or_default()),
                Err(_) => refusal(0, ""),
            };
            error.set_text_content(Some(why));
            set_attr(&error, "hidden", None);
            if let Some(password) = &password {
                set_attr(password, "aria-invalid", Some("true"));
                set_attr(password, "aria-describedby", Some("invite-error"));
            }
        });
    });
}

fn copy(button: Element) {
    let code = button.get_attribute("data-dh-copy").unwrap_or_default();
    listen(&button, "click", false, move |_| {
        let written = window().navigator().clipboard().write_text(&code);
        spawn_local(async move {
            if wasm_bindgen_futures::JsFuture::from(written).await.is_ok() {
                toast::success(use_t("c-ui").s("copied", "Copied").to_owned());
            }
        });
    });
}

/// Shows one of the waiting words, or the buttons.
fn show(root: &Element, state: &str) {
    let ready = state == "ready";
    if let Some(wait) = find::<Element>(root, "[data-pad-wait]") {
        set_attr(&wait, "hidden", ready.then_some(""));
    }
    if let Some(play) = find::<Element>(root, "[data-pad-play]") {
        set_attr(&play, "hidden", (!ready).then_some(""));
    }
    for words in all::<Element>(root, "[data-pad-state]") {
        let this = words.get_attribute("data-pad-state").as_deref() == Some(state);
        set_attr(&words, "hidden", (!this).then_some(""));
    }
}

fn pad(root: Element) {
    let code = root.get_attribute("data-dh-pad").unwrap_or_default();
    let Some(body) = document().body() else { return };
    let (Some(origin), Some(protocol)) = (body.get_attribute("data-hub"), body.get_attribute("data-hub-protocol"))
    else {
        return;
    };
    let held: Rc<RefCell<Option<Socket>>> = Rc::default();
    for key in all::<Element>(&root, "[data-pad-key]") {
        let name = key.get_attribute("data-pad-key").unwrap_or_default();
        for (event, down) in [("pointerdown", true), ("pointerup", false), ("pointercancel", false)] {
            let (held, name, at) = (held.clone(), name.clone(), key.clone());
            listen(&key, event, false, move |event: Event| {
                if down {
                    if let Some(pointer) = event.dyn_ref::<PointerEvent>() {
                        let _ = at.set_pointer_capture(pointer.pointer_id());
                    }
                    let navigator: JsValue = window().navigator().into();
                    // Not in Safari.
                    if let Ok(vibrate) = js_sys::Reflect::get(&navigator, &"vibrate".into())
                        && let Ok(vibrate) = vibrate.dyn_into::<js_sys::Function>()
                    {
                        let _ = vibrate.call1(&navigator, &8.into());
                    }
                }
                if let Some(socket) = held.borrow().as_ref() {
                    socket.emit("controller:input", &json!({ "b": name, "down": down }));
                }
            });
        }
        listen(&key, "contextmenu", false, |event| event.prevent_default());
    }
    let auth: Auth = Box::new(|| {
        Box::pin(async {
            let session = api::get::<Value>("/api/auth/get-session").await.unwrap_or_default();
            let token = session["session"]["token"].clone();
            Map::from_iter(token.is_string().then(|| ("token".into(), token)))
        })
    });
    let socket = Socket::open(&origin, "/socket/", protocol, auth, move |socket, heard| match heard {
        Heard::Connected { .. } => {
            socket.emit("controller:join", &json!({ "code": code }));
        }
        Heard::Lost => {}
        Heard::Event(name, data) => match name.as_str() {
            "controller:joined" => {
                let slot = (data["slot"].as_u64().unwrap_or(0) + 1).to_string();
                if let Some(player) = find::<Element>(&root, "[data-pad-player]") {
                    let said = use_t("f-party").with("pad-player", "Player {{n}}", &[("n", &slot)]);
                    player.set_text_content(Some(&said));
                }
                show(&root, "ready");
            }
            "controller:error" => {
                show(&root, if data["code"].as_str() == Some("FULL") { "full" } else { "notfound" });
            }
            "controller:closed" => show(&root, "closed"),
            _ => {}
        },
    });
    *held.borrow_mut() = Some(socket);
}
