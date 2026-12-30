//! Writing: the field and its draft, what goes with a message, sending with a row that shows where it stands, editing,
//! and files pasted or dropped.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    ClipboardEvent, DragEvent, Element, Event, FileList, FormData, HtmlInputElement, HtmlTextAreaElement, KeyboardEvent,
};

use super::{Held, ai, bottom, find, group, refresh, rich, row_of, set_attr, slash, target, text_of, writing};
use crate::browser::dom::{all, esc, set_style};
use crate::browser::{api, document, storage, window};
use crate::icons::{Icon, markup};
use crate::islands::toast;

/// `MAX_DM_IMAGES` and `MESSAGE_MAX_LENGTH`.
const IMAGES: usize = 4;
const LENGTH: usize = 2000;

fn key_of(talk: &Held) -> String {
    ["rmh-dm-draft:", &talk.id()].concat()
}

fn grow(field: &HtmlTextAreaElement) {
    set_style(field, "height", Some("auto"));
    let height = f64::from(field.scroll_height() + 2);
    set_style(field, "height", Some(&crate::browser::dom::px(height)));
}

/// The draft kept for this conversation.
pub fn restore(talk: &Held) {
    if let Some(field) = talk.field()
        && let Some(draft) = storage::read(&key_of(talk))
    {
        field.set_value(&draft);
        grow(&field);
    }
    changed(talk);
}

/// The field's value was set by a suggestion.
pub fn after(talk: &Held) {
    let Some(field) = talk.field() else { return };
    grow(&field);
    keep(talk);
    changed(talk);
}

/// The send button and the counter follow what there is to send.
pub fn changed(talk: &Held) {
    let Some(field) = talk.field() else { return };
    let value = field.value();
    let (images, gif, uploading) = {
        let state = talk.state.borrow();
        (state.images.len(), state.gif.is_some(), state.uploading)
    };
    let ready = (!value.trim().is_empty() || images > 0 || gif) && uploading == 0;
    if value.is_empty() && !talk.group() {
        ai::replies(talk);
    }
    if let Some(send) = talk.within("[data-act=send]") {
        set_attr(&send, "disabled", (!ready).then_some(""));
    }
    if let Some(count) = talk.within(".talk-count") {
        let used = value.encode_utf16().count();
        let said =
            if used > LENGTH * 9 / 10 { [used.to_string(), LENGTH.to_string()].join("/") } else { String::new() };
        count.set_text_content(Some(&said));
    }
}

/// Puts `text` in the field and leaves the caret after it.
pub fn fill(talk: &Held, text: &str) {
    let Some(field) = talk.field() else { return };
    field.set_value(text);
    ai::forget(talk);
    grow(&field);
    let _ = field.focus();
    keep(talk);
    changed(talk);
}

/// Puts `text` where the caret is.
pub fn insert(talk: &Held, text: &str) {
    let Some(field) = talk.field() else { return };
    let start = field.selection_start().ok().flatten().unwrap_or_default();
    let end = field.selection_end().ok().flatten().unwrap_or(start);
    if field.set_range_text_with_start_and_end(text, start, end).is_ok() {
        let caret = start + text.encode_utf16().count() as u32;
        let _ = field.set_selection_range(caret, caret);
    }
    grow(&field);
    let _ = field.focus();
    keep(talk);
    changed(talk);
}

fn keep(talk: &Held) {
    if talk.state.borrow().editing.is_some() {
        return;
    }
    let Some(field) = talk.field() else { return };
    let value = field.value();
    if value.is_empty() {
        storage::remove(&key_of(talk));
    } else {
        storage::write(&key_of(talk), &value);
    }
}

pub fn typed(talk: &Held, event: &Event) {
    let Some(at) = target(event) else { return };
    if let Ok(field) = at.clone().dyn_into::<HtmlTextAreaElement>() {
        grow(&field);
        keep(talk);
        changed(talk);
        slash::typed(talk);
        group::typed(talk);
        if !talk.group() {
            ai::typed(talk);
            ai::replies(talk);
        }
        if talk.state.borrow().editing.is_none() {
            writing(talk, !field.value().trim().is_empty());
        }
    } else if let Ok(input) = at.dyn_into::<HtmlInputElement>()
        && let Some(which) = input.get_attribute("data-alt")
    {
        let mut state = talk.state.borrow_mut();
        if which == "gif" {
            if let Some(gif) = &mut state.gif {
                gif.1 = input.value();
            }
        } else if let Some(image) = which.parse::<usize>().ok().and_then(|i| state.images.get_mut(i)) {
            image.1 = input.value();
        }
    }
}

pub fn key(talk: &Held, event: KeyboardEvent) {
    let Some(at) = target(&event) else { return };
    // What a suggestion list took is done with.
    if !at.class_list().contains("talk-field")
        || event.default_prevented()
        || group::key(talk, &event)
        || slash::key(talk, &event)
        || ai::key(talk, &event)
    {
        return;
    }
    // An input method's Enter chooses a word; it does not send.
    if event.key() == "Enter" && !event.shift_key() && !event.is_composing() {
        event.prevent_default();
        send(talk);
    } else if event.key() == "Escape" && talk.state.borrow().editing.is_some() {
        event.prevent_default();
        stop_editing(talk);
    }
}

pub fn chose(talk: &Held, event: &Event) {
    if let Some(input) = target(event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        && input.type_() == "file"
        && let Some(files) = input.files()
    {
        upload(talk, &files);
        input.set_value("");
    }
}

/// Files pasted into the field or dropped on the conversation.
pub fn brought(talk: &Held, event: &Event) {
    if talk.within("[data-act=attach]").is_none() {
        return;
    }
    let files = match event.type_().as_str() {
        "paste" => event.unchecked_ref::<ClipboardEvent>().clipboard_data().and_then(|d| d.files()),
        "drop" => event.unchecked_ref::<DragEvent>().data_transfer().and_then(|d| d.files()),
        _ => {
            // Without this a drop opens the file in the tab.
            let types = event.unchecked_ref::<DragEvent>().data_transfer().map(|d| d.types());
            if types.is_some_and(|t| t.includes(&JsValue::from_str("Files"), 0)) {
                event.prevent_default();
            }
            return;
        }
    };
    if let Some(files) = files.filter(|f| f.length() > 0) {
        event.prevent_default();
        upload(talk, &files);
    }
}

fn upload(talk: &Held, files: &FileList) {
    let Ok(form) = FormData::new() else { return };
    let room = IMAGES.saturating_sub(talk.state.borrow().images.len());
    let mut added = 0;
    for i in 0..files.length() {
        if added < room
            && let Some(file) = files.get(i)
            && file.type_().starts_with("image/")
        {
            let _ = form.append_with_blob_and_filename("images", &file, &file.name());
            added += 1;
        }
    }
    if added == 0 {
        return;
    }
    talk.state.borrow_mut().uploading += 1;
    pending(talk);
    let talk = talk.clone();
    let turn = talk.turn.get();
    spawn_local(async move {
        let answer = api::raw("POST", "/api/rmharks/image", Some(form.into()), &[], Some(60_000)).await;
        if talk.turn.get() != turn {
            return;
        }
        talk.state.borrow_mut().uploading -= 1;
        match answer {
            Ok(said) if said.ok() => {
                let urls = said.body["urls"].as_array().cloned().unwrap_or_default();
                let mut state = talk.state.borrow_mut();
                state.images.extend(urls.iter().filter_map(Value::as_str).map(|u| (u.to_owned(), String::new())));
                state.images.truncate(IMAGES);
            }
            answer => {
                let said = answer.ok().and_then(|a| a.body["error"].as_str().map(str::to_owned));
                error(&talk, &said.unwrap_or_else(|| talk.word("upload-failed")));
            }
        }
        pending(&talk);
    });
}

fn error(talk: &Held, said: &str) {
    if let Some(line) = talk.within(".talk-error") {
        line.set_text_content(Some(said));
        set_attr(&line, "hidden", said.is_empty().then_some(""));
    }
}

/// What goes with the next message, each with its description.
pub fn pending(talk: &Held) {
    let Some(holder) = talk.within(".talk-pending") else { return };
    let (images, gif, uploading) = {
        let state = talk.state.borrow();
        (state.images.clone(), state.gif.clone(), state.uploading)
    };
    let describe = esc(&talk.word("describe"));
    let remove = esc(&talk.word("remove"));
    let one = |url: &str, alt: &str, which: &str| {
        [
            "<div class=\"talk-chip\"><img src=\"",
            &esc(url),
            "\" alt=\"\"><input type=\"text\" class=\"surface-field\" dir=\"auto\" maxlength=\"1000\" data-alt=\"",
            which,
            "\" placeholder=\"",
            &describe,
            "\" aria-label=\"",
            &describe,
            "\" value=\"",
            &esc(alt),
            "\"><button type=\"button\" class=\"talk-icon\" data-act=\"remove\" data-which=\"",
            which,
            "\" aria-label=\"",
            &remove,
            "\">",
            &markup(Icon::X, "size-4"),
            "</button></div>",
        ]
        .concat()
    };
    let mut html: String = images.iter().enumerate().map(|(i, (u, a))| one(u, a, &i.to_string())).collect();
    if let Some((url, alt)) = &gif {
        html += &one(url, alt, "gif");
    }
    if uploading > 0 {
        html += "<div class=\"talk-chip talk-chip--waiting\" role=\"status\"></div>";
    }
    holder.set_inner_html(&html);
    set_attr(&holder, "hidden", html.is_empty().then_some(""));
    error(talk, "");
    changed(talk);
}

pub fn remove(talk: &Held, button: &Element) {
    let which = button.get_attribute("data-which").unwrap_or_default();
    {
        let mut state = talk.state.borrow_mut();
        if which == "gif" {
            state.gif = None;
        } else if let Ok(i) = which.parse::<usize>()
            && i < state.images.len()
        {
            state.images.remove(i);
        }
    }
    pending(talk);
    if let Some(field) = talk.field() {
        let _ = field.focus();
    }
}

fn context(talk: &Held, said: Option<&str>) {
    if let Some(line) = talk.within(".talk-context") {
        let html = said.map_or_else(String::new, |said| {
            [
                "<span>",
                &esc(said),
                "</span><button type=\"button\" class=\"talk-icon\" data-act=\"stop-editing\" aria-label=\"",
                &esc(&talk.word("cancel")),
                "\">",
                &markup(Icon::X, "size-4"),
                "</button>",
            ]
            .concat()
        });
        line.set_inner_html(&html);
        set_attr(&line, "hidden", said.is_none().then_some(""));
    }
}

pub fn edit(talk: &Held, id: String) {
    let Some(row) = row_of(talk, &id) else { return };
    let aside = talk.field().map(|f| f.value()).unwrap_or_default();
    {
        let mut state = talk.state.borrow_mut();
        if state.editing.is_none() {
            state.aside = aside;
        }
        state.editing = Some(id);
    }
    context(talk, Some(&talk.word("editing")));
    fill(talk, &text_of(&row));
}

pub fn stop_editing(talk: &Held) {
    let aside = {
        let mut state = talk.state.borrow_mut();
        state.editing = None;
        std::mem::take(&mut state.aside)
    };
    context(talk, None);
    fill(talk, &aside);
}

/// `quotePrefix`: a reply quotes the message above what is being written.
pub fn quote(talk: &Held, content: &str) {
    let line = content.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut quoted: String = line.chars().take(80).collect();
    if line.chars().count() > 80 {
        quoted.push('…');
    }
    let draft = talk.field().map(|f| f.value()).unwrap_or_default();
    fill(talk, &["> ", &quoted, "\n", &draft].concat());
}

pub fn send(talk: &Held) {
    let Some(field) = talk.field() else { return };
    let text = field.value().trim().to_owned();
    let editing = talk.state.borrow().editing.clone();
    if let Some(id) = editing {
        return save(talk, id, text);
    }
    let (images, gif, uploading) = {
        let state = talk.state.borrow();
        (state.images.clone(), state.gif.clone(), state.uploading)
    };
    if (text.is_empty() && images.is_empty() && gif.is_none()) || uploading > 0 {
        return;
    }
    // A request is one line of text to a stranger.
    let asking = talk.within(".talk-composer .talk-notice").is_some();
    if !asking && images.is_empty() && gif.is_none() && slash::run(talk, &text) {
        return;
    }
    let mut body = json!({ "content": text });
    if let Some((url, alt)) = &gif {
        body["gifUrl"] = json!(url);
        if !alt.trim().is_empty() {
            body["gifAlt"] = json!(alt.trim());
        }
    }
    if !images.is_empty() {
        body["imageUrls"] = json!(images.iter().map(|i| &i.0).collect::<Vec<_>>());
        body["imageAlts"] = json!(images.iter().map(|i| &i.1).collect::<Vec<_>>());
    }
    let temp = {
        let mut state = talk.state.borrow_mut();
        state.temp += 1;
        state.images.clear();
        state.gif = None;
        state.temp
    };
    field.set_value("");
    ai::forget(talk);
    storage::remove(&key_of(talk));
    grow(&field);
    pending(talk);
    writing(talk, false);
    let _ = field.focus();
    let Some(list) = talk.within(".talk-rows") else { return };
    let Ok(row) = document().create_element("li") else { return };
    row.set_class_name("talk-msg talk-msg--mine");
    let _ = row.set_attribute("data-temp", &temp.to_string());
    let _ = row.set_attribute("data-body", &body.to_string());
    let mut slip = String::new();
    if !text.is_empty() {
        slip += &["<p class=\"talk-words\" dir=\"auto\">", &esc(&text), "</p>"].concat();
    }
    for url in images.iter().map(|i| &i.0).chain(gif.iter().map(|g| &g.0)) {
        slip += &["<img class=\"talk-gif\" src=\"", &esc(url), "\" alt=\"\" height=\"120\">"].concat();
    }
    row.set_inner_html(&["<div class=\"talk-slip\">", &slip, "</div><p class=\"talk-meta\"></p>"].concat());
    for empty in all::<Element>(&list, ".talk-empty") {
        empty.remove();
    }
    let _ = list.append_child(&row);
    bottom(talk);
    deliver(talk, row);
}

/// Sends what a row on its way holds, and says on it how that went.
fn deliver(talk: &Held, row: Element) {
    let Some(meta) = find::<Element>(&row, ".talk-meta") else { return };
    meta.set_text_content(Some(&talk.word("sending")));
    set_attr(&row, "data-failed", None);
    let body: Value = serde_json::from_str(&row.get_attribute("data-body").unwrap_or_default()).unwrap_or_default();
    let path = talk.path(if talk.group() { "/messages" } else { "" });
    let talk = talk.clone();
    spawn_local(async move {
        match api::send::<Value>("POST", &path, &body).await {
            Ok(_) => {
                row.remove();
                // The first message to someone who takes requests is one now, and there is nothing more to write.
                if talk.within(".talk-composer .talk-notice").is_some() {
                    let _ = window().location().reload();
                    return;
                }
                refresh(talk.clone()).await;
                bottom(&talk);
            }
            Err(failure) => {
                let said = failure.message.filter(|_| failure.status >= 400 && failure.status < 500);
                let said = said.unwrap_or_else(|| talk.word("failed"));
                let _ = row.set_attribute("data-failed", "");
                let button = |act: &str, label: String| {
                    ["<button type=\"button\" class=\"talk-again\" data-act=\"", act, "\">", &esc(&label), "</button>"]
                        .concat()
                };
                meta.set_inner_html(
                    &[
                        markup(Icon::AlertTriangle, "size-4"),
                        ["<span role=\"alert\">", &esc(&said), "</span>"].concat(),
                        button("retry", talk.word("retry")),
                        button("discard", talk.word("discard")),
                    ]
                    .concat(),
                );
                bottom(&talk);
            }
        }
    });
}

pub fn retry(talk: &Held, row: Element) {
    deliver(talk, row);
}

fn save(talk: &Held, id: String, text: String) {
    let was = row_of(talk, &id).map(|r| text_of(&r)).unwrap_or_default();
    if text == was.trim() {
        return stop_editing(talk);
    }
    let path = talk.path("/edit");
    let (talk, next) = (talk.clone(), rich::after(talk, &id));
    spawn_local(async move {
        match api::send::<Value>("POST", &path, &json!({ "messageId": id, "content": text })).await {
            Ok(_) => {
                stop_editing(&talk);
                rich::changed(talk, id, next).await;
            }
            Err(failure) => {
                toast::error(failure.message.unwrap_or_else(|| talk.word("edit-failed")));
            }
        }
    });
}
