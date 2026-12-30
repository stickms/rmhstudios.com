//! The replies beside a group's message (`components/chat-plus/ThreadSheet.tsx`): the message, what was said under it,
//! and a line to add. Replies stay out of the main chat.

use std::cell::RefCell;

use leptos::task::spawn_local;
use serde_json::{Value, json};
use web_sys::{Element, HtmlTextAreaElement};

use super::{Done, button, failed, pressed, sheet, value};
use crate::address::segment;
use crate::browser::dom::{self, Listener, esc};
use crate::browser::lazy::Chat;
use crate::browser::{api, window};
use crate::i18n::use_t;

thread_local! {
    /// What the open thread hears new replies by; the next one opened takes its place.
    static HEARD: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

fn row(message: &Value, viewer: &str) -> String {
    let t = use_t("f-messaging");
    let sender = &message["sender"];
    let text = |v: &'static str| sender[v].as_str().filter(|s| !s.is_empty());
    let name = if sender["id"] == viewer {
        t.s("you", "You")
    } else {
        text("name").or_else(|| text("handle")).unwrap_or_else(|| t.s("member", "Member"))
    };
    let mut pictures = String::new();
    let urls = message["imageUrls"].as_array().into_iter().flatten().chain([&message["gifUrl"]]);
    for (at, url) in urls.filter_map(Value::as_str).enumerate() {
        let alt = message["imageAlts"][at].as_str().or_else(|| message["gifAlt"].as_str()).unwrap_or_default();
        pictures +=
            &["<img class=\"talk-gif\" src=\"", &esc(url), "\" alt=\"", &esc(alt), "\" height=\"120\">"].concat();
    }
    [
        "<li><p class=\"talk-from\"><bdi>",
        &esc(name),
        "</bdi></p><p class=\"talk-words\" dir=\"auto\">",
        &esc(message["content"].as_str().unwrap_or_default()),
        "</p>",
        &pictures,
        "</li>",
    ]
    .concat()
}

async fn load(path: String, holder: Element) {
    let t = use_t("f-messaging");
    let viewer = crate::browser::document()
        .query_selector(".talk-pane")
        .ok()
        .flatten()
        .and_then(|p| p.get_attribute("data-viewer"))
        .unwrap_or_default();
    let Ok(said) = api::get::<Value>(&path).await else {
        let gone = t.s("thread-missing", "This thread is no longer available.");
        holder.set_inner_html(&["<p>", &esc(gone), "</p>"].concat());
        return;
    };
    let replies = said["replies"].as_array().cloned().unwrap_or_default();
    let count = t.count("thread-reply-count", "{{count}} reply", "{{count}} replies", replies.len());
    let rows: String = replies.iter().map(|r| row(r, &viewer)).collect();
    holder.set_inner_html(
        &[
            "<ul class=\"talk-thread-parent\">",
            &row(&said["parent"], &viewer),
            "</ul><p class=\"talk-card__note\">",
            &esc(&count),
            "</p><ul>",
            &rows,
            "</ul>",
        ]
        .concat(),
    );
}

pub fn open(chat: Chat, message: String, done: Done) {
    let t = use_t("f-messaging");
    let label = t.s("thread-reply-label", "Reply in thread");
    let body = [
        "<div class=\"talk-replies-list\" aria-live=\"polite\"></div><label class=\"talk-form-field\"><span>",
        &esc(label),
        "</span><textarea class=\"surface-field\" rows=\"2\" dir=\"auto\" maxlength=\"2000\"></textarea></label><div class=\"talk-sheet-foot\">",
        &button(true, "reply", use_t("feed").s("conversation-send", "Send")),
        "</div>",
    ]
    .concat();
    let title = t.s("thread-title", "Thread");
    let about = t.s("thread-description", "Replies here stay out of the main chat.");
    let Some(dialog) = sheet(title, about, &body) else { return };
    let Some(holder) = dom::find::<Element>(dialog.content(), ".talk-replies-list") else { return };
    let path = chat.path(&["/thread/", &segment(&message)].concat());
    spawn_local(load(path.clone(), holder.clone()));

    let (at, again, list, parent) = (dialog.clone(), path.clone(), holder.clone(), message);
    let heard = dom::on(&window(), "rmh:thread", move |event| {
        let detail = wasm_bindgen::JsCast::dyn_ref::<web_sys::CustomEvent>(&event).and_then(|e| e.detail().as_string());
        if at.is_open() && detail.as_deref() == Some(&parent) {
            spawn_local(load(again.clone(), list.clone()));
        }
    });
    HEARD.with_borrow_mut(|h| *h = Some(heard));

    dialog.on("click", move |content, event| {
        let Some((act, button)) = pressed(&event) else { return };
        let text = value(content, "textarea").trim().to_owned();
        if act != "reply" || text.is_empty() || button.has_attribute("disabled") {
            return;
        }
        let _ = button.set_attribute("disabled", "");
        let field = dom::find::<HtmlTextAreaElement>(content, "textarea");
        let (path, holder, done) = (path.clone(), holder.clone(), done.clone());
        spawn_local(async move {
            match api::send::<Value>("POST", &path, &json!({ "content": text })).await {
                Ok(_) => {
                    if let Some(field) = field {
                        field.set_value("");
                    }
                    load(path, holder).await;
                    done();
                }
                // What was written stays, to be sent again.
                Err(error) => failed(error, use_t("f-messaging").s("thread-reply-failed", "Could not send your reply")),
            }
            let _ = button.remove_attribute("disabled");
        });
    });
}
