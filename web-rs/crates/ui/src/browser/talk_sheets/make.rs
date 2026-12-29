//! A new poll or a new checklist. A poll goes as the `/poll` line the server reads; a checklist has its own address.

use std::rc::Rc;

use leptos::task::spawn_local;
use serde_json::{Value, json};
use web_sys::{Element, HtmlInputElement};

use super::{Done, button, failed, pressed, sheet, value};
use crate::address::segment;
use crate::browser::api;
use crate::browser::dom::{self, esc};
use crate::i18n::use_t;

fn field(label: &str, class: &str, max: &str) -> String {
    [
        "<label class=\"talk-form-field\"><span>",
        &esc(label),
        "</span><input type=\"text\" dir=\"auto\" class=\"surface-field ",
        class,
        "\" maxlength=\"",
        max,
        "\" autocomplete=\"off\"></label>",
    ]
    .concat()
}

struct Form {
    title: &'static str,
    about: &'static str,
    first: &'static str,
    /// The label of the line numbered `{{index}}`.
    line: &'static str,
    first_max: &'static str,
    most: usize,
    add: &'static str,
    post: &'static str,
    /// Said when there is not enough to post.
    wrong: &'static str,
}

/// Where the two halves of the form go, if they are enough.
type Posting = Rc<dyn Fn(String, Vec<String>) -> Option<(String, Value)>>;

fn form(form: Form, posting: Posting, done: Done) {
    let (word, most, wrong) = (form.line, form.most, form.wrong);
    let line = move |n: usize| field(&word.replace("{{index}}", &n.to_string()), "talk-line-field", "100");
    let body = [
        &field(form.first, "talk-first-field", form.first_max),
        "<div class=\"talk-lines\">",
        &line(1),
        &line(2),
        "</div><p class=\"talk-form-error\" role=\"alert\" hidden></p><div class=\"talk-sheet-foot\">",
        &button(false, "add", form.add),
        &button(true, "post", form.post),
        "</div>",
    ]
    .concat();
    let Some(dialog) = sheet(form.title, form.about, &body) else { return };
    if let Some(first) = dom::find::<Element>(dialog.content(), "input") {
        dom::focus(&first);
    }
    let held = dialog.clone();
    dialog.on("click", move |content, event| {
        let Some((act, at)) = pressed(&event) else { return };
        let lines = dom::all::<HtmlInputElement>(content, ".talk-line-field");
        if act == "add" {
            let Some(holder) = dom::find::<Element>(content, ".talk-lines") else { return };
            if lines.len() < most
                && let Some(next) = dom::build(&line(lines.len() + 1))
            {
                let _ = holder.append_child(&next);
                if let Some(input) = dom::find::<Element>(&next, "input") {
                    dom::focus(&input);
                }
            }
            if lines.len() + 1 >= most {
                let _ = at.set_attribute("disabled", "");
            }
            return;
        }
        if act != "post" || at.has_attribute("disabled") {
            return;
        }
        let first = value(content, ".talk-first-field").trim().to_owned();
        let rest: Vec<String> = lines.iter().map(|l| l.value().trim().to_owned()).filter(|l| !l.is_empty()).collect();
        let Some((path, body)) = posting(first, rest) else {
            if let Some(error) = dom::find::<Element>(content, ".talk-form-error") {
                error.set_text_content(Some(wrong));
                let _ = error.remove_attribute("hidden");
            }
            return;
        };
        let _ = at.set_attribute("disabled", "");
        let (held, done) = (held.clone(), done.clone());
        spawn_local(async move {
            match api::send::<Value>("POST", &path, &body).await {
                Ok(_) => {
                    held.close();
                    done();
                }
                Err(error) => {
                    let _ = at.remove_attribute("disabled");
                    failed(error, use_t("f-messaging").s("command-failed", "That command did not work"));
                }
            }
        });
    });
}

pub fn poll(chat: String, done: Done) {
    let n = use_t("notifications-inbox");
    let posting: Posting = Rc::new(move |question, options| {
        // `|` parts the line the server reads.
        let plain = |s: &String| !s.contains('|');
        if question.is_empty() || options.len() < 2 || !plain(&question) || !options.iter().all(plain) {
            return None;
        }
        let text = ["/poll ", &question, " | ", &options.join(" | ")].concat();
        Some((["/api/chats/dm/", &segment(&chat), "/command"].concat(), json!({ "text": text })))
    });
    let shape = Form {
        title: n.s("talk-poll-title", "New poll"),
        about: "",
        first: n.s("talk-poll-question", "Question"),
        line: n.s("talk-poll-option", "Option {{index}}"),
        first_max: "300",
        most: 6,
        add: n.s("talk-poll-add", "Add option"),
        post: n.s("talk-poll-post", "Post poll"),
        wrong: n.s("talk-poll-need", "Give a question and at least two options, with no | in them."),
    };
    form(shape, posting, done);
}

pub fn checklist(chat: String, done: Done) {
    let t = use_t("f-messaging");
    let posting: Posting = Rc::new(move |title, items| {
        if title.is_empty() || items.is_empty() {
            return None;
        }
        let path = ["/api/chats/dm/", &segment(&chat), "/checklist"].concat();
        Some((path, json!({ "title": title, "items": items })))
    });
    let shape = Form {
        title: t.s("checklist-new", "New checklist"),
        about: t.s("checklist-shared", "Everyone in this chat can tick items off."),
        first: t.s("checklist-title-label", "Checklist title"),
        line: t.s("checklist-item-label", "Item {{index}}"),
        first_max: "80",
        most: 20,
        add: t.s("checklist-add-item", "Add item"),
        post: t.s("checklist-post", "Post checklist"),
        wrong: use_t("notifications-inbox").s("talk-checklist-need", "Give a title and at least one item."),
    };
    form(shape, posting, done);
}
