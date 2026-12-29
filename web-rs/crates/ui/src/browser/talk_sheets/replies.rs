//! The member's saved replies: new, edited, moved and deleted (`components/messages/SavedRepliesDialog.tsx`).

use std::cell::RefCell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde_json::{Value, json};
use web_sys::Element;

use super::{button, failed, pressed, sheet, value};
use crate::address::segment;
use crate::browser::api;
use crate::browser::dom::{self, esc};
use crate::browser::lazy;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::Dialog;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

/// `MAX_SAVED_REPLIES`, `TITLE_MAX` and `BODY_MAX`.
const MOST: usize = 50;
const TITLE: usize = 60;
const BODY: usize = 2000;

struct Held {
    dialog: Dialog,
    replies: RefCell<Vec<Value>>,
    /// Opened from a message: saving or leaving the form closes it.
    from: bool,
}

type State = Rc<Held>;

fn text<'a>(reply: &'a Value, key: &str) -> &'a str {
    reply[key].as_str().unwrap_or_default()
}

fn holder(state: &State) -> Option<Element> {
    dom::find(state.dialog.content(), ".talk-sheet")
}

fn heading(state: &State, said: &str) {
    if let Some(title) = dom::find::<Element>(state.dialog.content(), "h2") {
        title.set_text_content(Some(said));
    }
}

fn row_button(act: &str, at: usize, icon: Icon, label: &str, off: bool) -> String {
    [
        "<button type=\"button\" class=\"talk-icon\" data-act=\"",
        act,
        "\" data-at=\"",
        &at.to_string(),
        "\" aria-label=\"",
        &esc(label),
        "\" title=\"",
        &esc(label),
        if off { "\" disabled>" } else { "\">" },
        &markup(icon, "size-4"),
        "</button>",
    ]
    .concat()
}

fn list(state: &State) {
    let t = use_t("saved-replies");
    let Some(holder) = holder(state) else { return };
    heading(state, t.s("manage-title", "Saved replies"));
    let replies = state.replies.borrow();
    let count = t
        .count("count", "{{used}} of {{max}} reply", "{{used}} of {{max}} replies", MOST)
        .replace("{{used}}", &replies.len().to_string())
        .replace("{{max}}", &MOST.to_string());
    let rows: String = replies
        .iter()
        .enumerate()
        .map(|(at, reply)| {
            let title = text(reply, "title");
            let up = t.with("move-up", "Move {{title}} up", &[("title", &title)]);
            let down = t.with("move-down", "Move {{title}} down", &[("title", &title)]);
            let change = t.with("edit", "Edit {{title}}", &[("title", &title)]);
            let gone = t.with("delete-reply", "Delete {{title}}", &[("title", &title)]);
            [
                "<li><p><strong dir=\"auto\">",
                &esc(title),
                "</strong><span dir=\"auto\">",
                &esc(text(reply, "body").lines().next().unwrap_or_default()),
                "</span></p><span class=\"talk-reply-acts\">",
                &row_button("up", at, Icon::ArrowUp, &up, at == 0),
                &row_button("down", at, Icon::ArrowDown, &down, at + 1 == replies.len()),
                &row_button("edit", at, Icon::Pencil, &change, false),
                &row_button("drop", at, Icon::Trash2, &gone, false),
                "</span></li>",
            ]
            .concat()
        })
        .collect();
    let body = if rows.is_empty() {
        ["<p>", &esc(t.s("empty-title", "No saved replies yet")), "</p>"].concat()
    } else {
        ["<ul class=\"talk-replies\">", &rows, "</ul>"].concat()
    };
    let new = button(true, "new", t.s("new", "New reply"));
    holder.set_inner_html(&["<div class=\"talk-sheet-top\"><p>", &esc(&count), "</p>", &new, "</div>", &body].concat());
    if replies.len() >= MOST
        && let Some(new) = dom::find::<Element>(&holder, "[data-act=new]")
    {
        let _ = new.set_attribute("disabled", "");
    }
}

fn form(state: &State, id: &str, title: &str, words: &str) {
    let t = use_t("saved-replies");
    let Some(holder) = holder(state) else { return };
    heading(state, if id.is_empty() { t.s("new-title", "New reply") } else { t.s("edit-title", "Edit reply") });
    holder.set_inner_html(
        &[
            "<form class=\"talk-reply-form\" data-id=\"",
            &esc(id),
            "\"><label class=\"talk-form-field\"><span>",
            &esc(t.s("title-label", "Title")),
            "</span><input type=\"text\" dir=\"auto\" class=\"surface-field\" maxlength=\"",
            &TITLE.to_string(),
            "\" value=\"",
            &esc(title),
            "\"></label><label class=\"talk-form-field\"><span>",
            &esc(t.s("body-label", "Reply")),
            "</span><textarea class=\"surface-field\" dir=\"auto\" rows=\"6\" maxlength=\"",
            &BODY.to_string(),
            "\">",
            &esc(words),
            "</textarea></label><p class=\"text-sm text-site-text-muted\"><code dir=\"ltr\">{{name}}</code> ",
            &esc(t.s("name-hint", "becomes the other person’s name in a direct message.")),
            "</p><div class=\"talk-sheet-foot\">",
            &button(false, "back", t.s("cancel", "Cancel")),
            &button(true, "save", t.s("save", "Save")),
            "</div></form>",
        ]
        .concat(),
    );
    if let Some(input) = dom::find::<Element>(&holder, "input") {
        dom::focus(&input);
    }
}

async fn load(state: State) {
    match api::get::<Value>("/api/saved-replies").await {
        Ok(said) => {
            *state.replies.borrow_mut() = said["replies"].as_array().cloned().unwrap_or_default();
            list(&state);
        }
        Err(error) => failed(error, use_t("saved-replies").s("load-failed", "Could not load your saved replies")),
    }
}

/// The first line, cut to what a title holds.
fn title_of(words: &str) -> String {
    words.trim().lines().next().unwrap_or_default().chars().take(TITLE).collect()
}

pub fn open(from: Option<String>) {
    let t = use_t("saved-replies");
    let about = t
        .s("limits", "Private to you. Up to {{max}} replies, a title of up to {{titleMax}} characters and text of up to {{bodyMax}}. Choosing one puts it in the message box; it is never sent for you.")
        .replace("{{max}}", &MOST.to_string())
        .replace("{{titleMax}}", &TITLE.to_string())
        .replace("{{bodyMax}}", &BODY.to_string());
    let waiting = ["<p>", &esc(t.s("loading", "Loading…")), "</p>"].concat();
    let Some(dialog) = sheet(t.s("manage-title", "Saved replies"), &about, &waiting) else { return };
    let state = Rc::new(Held { dialog: dialog.clone(), replies: RefCell::default(), from: from.is_some() });
    match &from {
        Some(words) => {
            let cut: String = words.chars().take(BODY).collect();
            form(&state, "", &title_of(words), &cut);
        }
        None => spawn_local(load(state.clone())),
    }
    let held = state.clone();
    // Enter in the title sends the form.
    dialog.on("submit", move |_, event| {
        event.prevent_default();
        save(&held);
    });
    let held = state;
    dialog.on("click", move |_, event| {
        let Some((act, button)) = pressed(&event) else { return };
        let at = button.get_attribute("data-at").and_then(|a| a.parse::<usize>().ok()).unwrap_or_default();
        let reply = held.replies.borrow().get(at).cloned().unwrap_or_default();
        match act.as_str() {
            "new" => form(&held, "", "", ""),
            "edit" => form(&held, text(&reply, "id"), text(&reply, "title"), text(&reply, "body")),
            "back" if held.from => held.dialog.close(),
            "back" => list(&held),
            "save" => {
                event.prevent_default();
                save(&held);
            }
            "up" => swap(&held, at, at.saturating_sub(1)),
            "down" => swap(&held, at, at + 1),
            "drop" => drop_one(&held, reply),
            _ => {}
        }
    });
}

fn save(state: &State) {
    let t = use_t("saved-replies");
    let Some(form) = dom::find::<Element>(state.dialog.content(), ".talk-reply-form") else { return };
    let id = form.get_attribute("data-id").unwrap_or_default();
    let title = value(&form, "input").trim().to_owned();
    let words = value(&form, "textarea").trim().to_owned();
    if title.is_empty() || words.is_empty() {
        let empty = if title.is_empty() { "input" } else { "textarea" };
        if let Some(at) = dom::find::<Element>(&form, empty) {
            dom::focus(&at);
        }
        return;
    }
    let body = json!({ "title": title, "body": words });
    let state = state.clone();
    spawn_local(async move {
        let answer = if id.is_empty() {
            api::send::<Value>("POST", "/api/saved-replies", &body).await
        } else {
            api::send::<Value>("PATCH", &["/api/saved-replies/", &segment(&id)].concat(), &body).await
        };
        match answer {
            Ok(_) => {
                toast::success(t.s("saved", "Reply saved"));
                if state.from {
                    state.dialog.close();
                } else {
                    load(state).await;
                }
            }
            Err(error) => failed(error, t.s("save-failed", "Could not save that reply")),
        }
    });
}

fn swap(state: &State, from: usize, to: usize) {
    let mut ids: Vec<String> = state.replies.borrow().iter().map(|r| text(r, "id").to_owned()).collect();
    if to >= ids.len() || from >= ids.len() || from == to {
        return;
    }
    ids.swap(from, to);
    let state = state.clone();
    spawn_local(async move {
        let body = json!({ "ids": ids.join(",") });
        if let Err(error) = api::send::<Value>("PUT", "/api/saved-replies/order", &body).await {
            failed(error, use_t("saved-replies").s("reorder-failed", "Could not move that reply"));
        }
        load(state.clone()).await;
        // The arrow pressed, or the other one at an end of the list.
        let way = if to < from { ["up", "down"] } else { ["down", "up"] };
        for act in way {
            let selector = ["[data-act=", act, "][data-at=\"", &to.to_string(), "\"]:not([disabled])"].concat();
            if let Some(button) = dom::find::<Element>(state.dialog.content(), &selector) {
                dom::focus(&button);
                break;
            }
        }
    });
}

fn drop_one(state: &State, reply: Value) {
    let t = use_t("saved-replies");
    let state = state.clone();
    spawn_local(async move {
        let title = text(&reply, "title");
        let about = "“{{title}}” will be removed. Messages already sent are not changed.";
        let question = Confirm {
            title: t.s("delete-title", "Delete this reply?").into(),
            description: Some(t.with("delete-description", about, &[("title", &title)]).into_owned()),
            confirm_label: Some(t.s("delete", "Delete").into()),
            cancel_label: Some(t.s("cancel", "Cancel").into()),
            danger: true,
        };
        let agreed = match lazy::confirm(question).await {
            Ok(answer) => answer.await,
            Err(_) => false,
        };
        if !agreed {
            return;
        }
        let path = ["/api/saved-replies/", &segment(text(&reply, "id"))].concat();
        match api::act::<Value>("DELETE", &path).await {
            Ok(_) => {
                toast::success(t.s("deleted", "Reply deleted"));
            }
            Err(error) => failed(error, t.s("delete-failed", "Could not delete that reply")),
        }
        load(state).await;
    });
}
