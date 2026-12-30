//! Passing a message on (`components/chat-plus/ForwardSheet.tsx`): Saved Messages first, then the conversations and
//! the groups.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

use super::{button, failed, pressed, sheet};
use crate::browser::api;
use crate::browser::dom::{self, esc};
use crate::browser::lazy::Chat;
use crate::i18n::use_t;
use crate::islands::toast;

fn choice(kind: &str, id: &str, name: &str, one: bool) -> String {
    [
        "<li><label class=\"talk-pick\"><input type=\"",
        if one { "radio" } else { "checkbox" },
        "\" name=\"to\" data-kind=\"",
        kind,
        "\" value=\"",
        &esc(id),
        "\"><bdi>",
        &esc(name),
        "</bdi></label></li>",
    ]
    .concat()
}

fn chosen(within: &Element) -> Vec<HtmlInputElement> {
    dom::all::<HtmlInputElement>(within, ".talk-picks input:checked")
}

fn count(within: &Element) {
    let many = chosen(within).len();
    if let Some(send) = dom::find::<Element>(within, "[data-act=forward]") {
        let t = use_t("f-messaging");
        let said = if many == 0 {
            use_t("notifications-inbox").s("talk-forward-pick", "Choose a chat first").into()
        } else {
            t.count("forward-send", "Send to {{count}} chat(s)", "Send to {{count}} chat(s)", many)
        };
        send.set_text_content(Some(&said));
        let _ = send.toggle_attribute_with_force("disabled", many == 0);
    }
}

pub fn open(chat: Chat, message: String, many: bool) {
    let t = use_t("f-messaging");
    let limit = if many { 1 } else { 5 };
    let about = if many {
        t.s("forward-many-note", "This message has been forwarded many times, so it can only go to one chat at a time.")
            .into()
    } else {
        t.count("forward-note", "Choose up to {{max}} chat.", "Choose up to {{max}} chats.", limit)
            .replace("{{max}}", &limit.to_string())
    };
    let waiting = ["<p>", &esc(t.s("loading", "Loading…")), "</p>"].concat();
    let Some(dialog) = sheet(t.s("forward-title", "Forward message"), &about, &waiting) else { return };
    spawn_local(async move {
        let saved = api::get::<Value>("/api/messages/saved").await.unwrap_or_default();
        let direct = api::get::<Value>("/api/messages").await;
        let groups = api::get::<Value>("/api/group-chats").await;
        let Some(holder) = dom::find::<Element>(dialog.content(), ".talk-sheet") else { return };
        let (Ok(direct), Ok(groups)) = (direct, groups) else {
            let said = t.s("media-error", "Could not load this right now.");
            holder.set_inner_html(&["<p role=\"alert\">", &esc(said), "</p>"].concat());
            return;
        };
        let own = saved["saved"]["conversationId"].as_str().unwrap_or_default();
        let mut rows = String::new();
        if !own.is_empty() {
            rows += &choice("dm", own, t.s("saved-messages", "Saved Messages"), many);
        }
        for c in direct["conversations"].as_array().into_iter().flatten() {
            let id = c["id"].as_str().unwrap_or_default();
            let other = &c["otherUser"];
            let name = other["name"].as_str().filter(|n| !n.is_empty()).or_else(|| other["username"].as_str());
            if id != own {
                rows += &choice("dm", id, name.unwrap_or_default(), many);
            }
        }
        for g in groups["groups"].as_array().into_iter().flatten() {
            let id = g["id"].as_str().unwrap_or_default();
            rows += &choice("group", id, g["name"].as_str().unwrap_or_default(), many);
        }
        if rows.is_empty() {
            let said = t.s("forward-empty", "You have no chats to forward to yet.");
            holder.set_inner_html(&["<p>", &esc(said), "</p>"].concat());
            return;
        }
        holder.set_inner_html(
            &[
                "<ul class=\"talk-picks\" aria-label=\"",
                &esc(t.s("forward-chats", "Chats")),
                "\">",
                &rows,
                "</ul><div class=\"talk-sheet-foot\">",
                &button(true, "forward", ""),
                "</div>",
            ]
            .concat(),
        );
        count(dialog.content());
        dialog.on("change", move |content, event| {
            // Over the limit, the box just ticked is left unticked.
            if chosen(content).len() > limit
                && let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            {
                input.set_checked(false);
            }
            count(content);
        });
        let held = dialog.clone();
        dialog.on("click", move |content, event| {
            if pressed(&event).is_none_or(|(act, _)| act != "forward") {
                return;
            }
            let targets: Vec<Value> = chosen(content)
                .iter()
                .map(|i| json!({ "kind": i.get_attribute("data-kind"), "id": i.value() }))
                .collect();
            if targets.is_empty() {
                return;
            }
            let body =
                json!({ "source": { "kind": chat.kind(), "id": chat.id }, "messageId": message, "targets": targets });
            let held = held.clone();
            spawn_local(async move {
                match api::send::<Value>("POST", "/api/chats/forward", &body).await {
                    Ok(said) => {
                        let lost = said["failed"].as_array().map_or(0, Vec::len);
                        if lost > 0 {
                            let words = "Forwarded, but {{failed}} chat(s) could not receive it";
                            toast::error(t.with("forward-partial", words, &[("failed", &lost)]).into_owned());
                        } else {
                            toast::success(t.s("forward-sent", "Forwarded"));
                        }
                        held.close();
                    }
                    Err(error) => failed(error, t.s("forward-failed", "Could not forward that message")),
                }
            });
        });
    });
}
