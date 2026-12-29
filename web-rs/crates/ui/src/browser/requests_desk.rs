//! /messages/requests: accept, decline, block or report the person who asked.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::dom::{find, set_attr};
use super::{api, document, lazy, listen, window};
use crate::address::segment;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

pub fn attach() {
    let Some(root) = document().query_selector(".mail-requests").ok().flatten() else { return };
    let Some(template) = find::<web_sys::HtmlTemplateElement>(&root, ".talk-t-words") else { return };
    let Some(words) = template.content().first_element_child() else { return };
    let desk = root.clone();
    listen(&root, "click", false, move |event| {
        let Some(button) = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest("[data-act]").ok().flatten())
        else {
            return;
        };
        let Some(row) = button.closest("li[data-id]").ok().flatten() else { return };
        let act = button.get_attribute("data-act").unwrap_or_default();
        decide(desk.clone(), words.clone(), row, act);
    });
}

fn decide(desk: Element, words: Element, row: Element, act: String) {
    let attr = |name: &str| row.get_attribute(name).unwrap_or_default();
    let (id, sender, name) = (attr("data-id"), attr("data-sender"), attr("data-name"));
    if act == "report" {
        spawn_local(async move {
            let _ = lazy::report("user", sender).await;
        });
        return;
    }
    if row.has_attribute("data-busy") {
        return;
    }
    let word =
        move |key: &str| words.get_attribute(&["data-", key].concat()).unwrap_or_default().replace("{{name}}", &name);
    spawn_local(async move {
        if act == "block" {
            let question = Confirm {
                title: word("block-title"),
                description: Some(word("block-about")),
                confirm_label: Some(word("block")),
                danger: true,
                ..Confirm::default()
            };
            let agreed = match lazy::confirm(question).await {
                Ok(answer) => answer.await,
                Err(_) => false,
            };
            if !agreed {
                return;
            }
        }
        let _ = row.set_attribute("data-busy", "");
        // Declined first: a failure between the two leaves a declined request, never a blocked sender still waiting.
        let decision = if act == "accept" { "accept" } else { "decline" };
        let path = ["/api/messages/requests/", &segment(&id)].concat();
        let mut answer = api::send::<Value>("POST", &path, &json!({ "action": decision })).await;
        if act == "block" && answer.is_ok() {
            let blocked = api::send::<Value>("POST", "/api/moderation/block", &json!({ "targetUserId": sender })).await;
            answer = blocked.and(answer);
        }
        match answer {
            Ok(done) => {
                row.remove();
                if find::<Element>(&desk, "li[data-id]").is_none() {
                    for (part, shown) in [(".mail-rows", false), (".mail-ask__empty", true)] {
                        if let Some(part) = find::<Element>(&desk, part) {
                            set_attr(&part, "hidden", (!shown).then_some(""));
                        }
                    }
                }
                match act.as_str() {
                    "accept" => {
                        let _ = toast::success(word("accepted"));
                        if let Some(chat) = done["conversationId"].as_str() {
                            let _ = window().location().assign(&["/messages/", &segment(chat)].concat());
                        }
                    }
                    "block" => {
                        toast::success(word("blocked"));
                    }
                    _ => {
                        toast::success(word("declined"));
                    }
                }
            }
            Err(failure) => {
                let _ = row.remove_attribute("data-busy");
                toast::error(failure.message.unwrap_or_else(|| word("failed")));
            }
        }
    });
}
