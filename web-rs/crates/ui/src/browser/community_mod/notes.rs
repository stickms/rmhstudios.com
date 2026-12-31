//! The notes a community's moderators keep on one member (`MemberNotesDialog.tsx`, `MemberNotesPreview.tsx`).

use std::cell::RefCell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event};

use super::{Refused, attr, closest, community, date, disable, opened, request, set_value, value_of};
use crate::address::segment;
use crate::browser::api;
use crate::browser::dom::{self, all, esc, find, focus, set_attr};
use crate::browser::lazy;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::{Size, Variant};

/// `NOTE_MAX_LENGTH`.
const MAX: usize = 500;

#[derive(Deserialize, Clone)]
pub struct Author {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    id: String,
    author: Option<Author>,
    body: String,
    created_at: String,
    edited_at: Option<String>,
    #[serde(default)]
    can_edit: bool,
}

#[derive(Deserialize, Default)]
pub struct Notes {
    pub notes: Vec<Note>,
}

/// A button, as html.
pub(super) fn button(variant: Variant, size: Size, act: &str, words: &str, more: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant.name(),
        r#"" class=""#,
        variant.class(size),
        r#"" data-act=""#,
        act,
        "\"",
        more,
        ">",
        &esc(words),
        "</button>",
    ]
    .concat()
}

/// The latest two, with the way to all of them. Nothing when there are none.
pub(super) fn preview(notes: &[Note]) -> String {
    if notes.is_empty() {
        return String::new();
    }
    let t = use_t("community-notes");
    let mut html = [r#"<p class="t-label">"#, &esc(t.s("preview-title", "Moderator notes")), "</p>"].concat();
    for note in notes.iter().take(2) {
        let on = date(&note.created_at, false).unwrap_or_default();
        html += &[
            r#"<div class="md-note"><p dir="auto" class="md-text">"#,
            &esc(&note.body),
            r#"</p><p class="t-meta">"#,
            &esc(&on),
            "</p></div>",
        ]
        .concat();
    }
    html + &button(Variant::Ghost, Size::Sm, "all-notes", t.s("all-notes", "All notes"), "")
}

fn counted(text: &str) -> String {
    use_t("community-notes")
        .s("count", "{{used}} of {{max}}")
        .replace("{{used}}", &text.encode_utf16().count().to_string())
        .replace("{{max}}", &MAX.to_string())
}

fn author(note: &Note) -> String {
    let t = use_t("community-notes");
    match &note.author {
        Some(author) => author
            .name
            .clone()
            .or_else(|| author.handle.as_ref().map(|handle| ["@", handle].concat()))
            .unwrap_or_else(|| t.s("moderator", "A moderator").to_owned()),
        None => t.s("former-moderator", "A former moderator").to_owned(),
    }
}

fn icon_button(act: &str, icon: Icon, label: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant="ghost" class=""#,
        Variant::Ghost.class(Size::IconSm),
        r#"" data-act=""#,
        act,
        r#"" aria-label=""#,
        &esc(label),
        r#"" title=""#,
        &esc(label),
        "\">",
        &markup(icon, "h-4 w-4"),
        "</button>",
    ]
    .concat()
}

fn row(note: &Note) -> String {
    let t = use_t("community-notes");
    let mut facts = [author(note), date(&note.created_at, true).unwrap_or_default()].join(" · ");
    if note.edited_at.is_some() {
        facts = [&facts, " · ", t.s("edited", "Edited")].concat();
    }
    let edit = if note.can_edit { icon_button("edit", Icon::Pencil, t.s("edit", "Edit")) } else { String::new() };
    [
        r#"<li class="md-row" data-id=""#,
        &esc(&note.id),
        r#""><p class="t-meta">"#,
        &esc(&facts),
        r#"</p><p dir="auto" class="md-text" data-body>"#,
        &esc(&note.body),
        r#"</p><div class="md-inline" data-tools>"#,
        &edit,
        &icon_button("delete", Icon::Trash2, t.s("delete", "Delete")),
        "</div></li>",
    ]
    .concat()
}

struct Open {
    dialog: Dialog,
    path: String,
    notes: RefCell<Vec<Note>>,
    changed: Box<dyn Fn(usize)>,
}

impl Open {
    fn part(&self, selector: &str) -> Option<Element> {
        find(self.dialog.content(), selector)
    }

    fn draw(&self) {
        let t = use_t("community-notes");
        let Some(list) = self.part("[data-notes-list]") else { return };
        let notes = self.notes.borrow();
        let html = if notes.is_empty() {
            [
                r#"<li class="md-empty"><p class="t-heading">"#,
                &esc(t.s("empty", "No notes yet")),
                r#"</p><p class="t-meta">"#,
                &esc(t.s("empty-hint", "Write one so the other moderators know what happened.")),
                "</p></li>",
            ]
            .concat()
        } else {
            notes.iter().map(row).collect()
        };
        list.set_inner_html(&html);
    }

    fn count(&self) {
        (self.changed)(self.notes.borrow().len());
    }
}

fn failed(refused: &Refused) {
    let words = use_t("community-notes").s("action-failed", "Could not save that");
    toast::error(refused.coded().unwrap_or(words));
}

/// Opens the notes about `member`. `changed` hears how many there are, when it is known and whenever it changes.
pub fn open(slug: &str, member: &str, name: &str, changed: Box<dyn Fn(usize)>) {
    let path = community(slug, &["/notes/", &segment(member)].concat());
    let name = name.to_owned();
    spawn_local(async move {
        let t = use_t("community-notes");
        let body = [
            r#"<div class=""#,
            dialog::HEADER,
            r#""><h2 data-dialog-title class="t-heading">"#,
            &esc(&t.with("title", "Notes about {{name}}", &[("name", &name)])),
            r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
            &esc(t.s("hint", "Only this community’s moderators can see these. The member never does.")),
            r#"</p></div><div class="md-form md-form--dialog"><label class="md-label">"#,
            &esc(t.s("add-label", "Add note")),
            r#"<textarea data-slot="textarea" class="md-field" data-draft rows="3" maxlength="500" dir="auto"></textarea></label><p class="t-meta" role="status" aria-live="polite" data-used>"#,
            &esc(&counted("")),
            r#"</p><div class="md-acts">"#,
            &button(Variant::Primary, Size::Default, "save", t.s("save", "Save note"), " disabled"),
            r#"</div><ul class="md-rows md-notes-list" data-notes-list aria-busy="true"><li class="md-still"></li><li class="md-still"></li></ul></div>"#,
        ]
        .concat();
        let Some(dialog) = opened(dialog::SM_MD, body).await else { return };
        let open = Rc::new(Open { dialog: dialog.clone(), path, notes: RefCell::default(), changed });
        let held = open.clone();
        dialog.on("click", move |_, event| press(&held, &event));
        let held = open.clone();
        dialog.on("input", move |_, event| typed(&held, &event));
        let found = api::get::<Notes>(&open.path).await;
        if let Some(list) = open.part("[data-notes-list]") {
            set_attr(&list, "aria-busy", None);
        }
        match found {
            Ok(found) => {
                *open.notes.borrow_mut() = found.notes;
                open.draw();
                open.count();
            }
            Err(_) => {
                if let Some(list) = open.part("[data-notes-list]") {
                    let words = t.s("load-failed", "Could not load the notes.");
                    list.set_inner_html(&[r#"<li class="md-failed" role="alert">"#, &esc(words), "</li>"].concat());
                }
            }
        }
    });
}

fn typed(open: &Open, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let text = super::value(&target);
    let empty = text.trim().is_empty();
    if target.has_attribute("data-draft") {
        if let Some(used) = open.part("[data-used]") {
            used.set_text_content(Some(&counted(&text)));
        }
        if let Some(save) = open.part("[data-act=save]") {
            disable(&save, empty);
        }
    } else if let Some(save) = closest(&target, "li").and_then(|row| find::<Element>(&row, "[data-act=save-edit]")) {
        disable(&save, empty);
    }
}

fn press(open: &Rc<Open>, event: &Event) {
    let Some(act) = dom::act(event) else { return };
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(button) = closest(&target, "[data-act]") else { return };
    let row = closest(&button, "li[data-id]");
    let id = row.as_ref().map(|row| attr(row, "data-id")).unwrap_or_default();
    let one = [&open.path, "/", &segment(&id)].concat();
    let open = open.clone();
    match (act.as_str(), row) {
        ("save", _) => {
            let body = value_of(open.dialog.content(), "[data-draft]").trim().to_owned();
            if body.is_empty() {
                return;
            }
            disable(&button, true);
            spawn_local(async move {
                match request("POST", &open.path, Some(json!({ "body": body }))).await {
                    Ok(answer) => {
                        let Ok(note) = Note::deserialize(&answer["note"]) else { return };
                        open.notes.borrow_mut().insert(0, note);
                        open.draw();
                        open.count();
                        if let Some(draft) = open.part("[data-draft]") {
                            set_value(&draft, "");
                            focus(&draft);
                        }
                        if let Some(used) = open.part("[data-used]") {
                            used.set_text_content(Some(&counted("")));
                        }
                    }
                    Err(refused) => {
                        disable(&button, false);
                        failed(&refused);
                    }
                }
            });
        }
        ("edit", Some(row)) => {
            let t = use_t("community-notes");
            let Some(body) = find::<Element>(&row, "[data-body]") else { return };
            let text = body.text_content().unwrap_or_default();
            let form = [
                r#"<div data-editing><textarea data-slot="textarea" class="md-field" rows="3" maxlength="500" dir="auto" aria-label=""#,
                &esc(t.s("edit-label", "Edit note")),
                "\">",
                &esc(&text),
                r#"</textarea><div class="md-acts">"#,
                &self::button(Variant::Ghost, Size::Sm, "cancel-edit", t.s("cancel", "Cancel"), ""),
                &self::button(Variant::Default, Size::Sm, "save-edit", t.s("save-edit", "Save changes"), ""),
                "</div></div>",
            ]
            .concat();
            set_attr(&body, "hidden", Some(""));
            for tools in all::<Element>(&row, "[data-tools]") {
                set_attr(&tools, "hidden", Some(""));
            }
            let _ = row.insert_adjacent_html("beforeend", &form);
            if let Some(area) = find::<Element>(&row, "textarea") {
                focus(&area);
            }
        }
        ("cancel-edit", Some(_)) => open.draw(),
        ("save-edit", Some(row)) => {
            let body = value_of(&row, "textarea").trim().to_owned();
            if body.is_empty() {
                return;
            }
            disable(&button, true);
            spawn_local(async move {
                match request("PATCH", &one, Some(json!({ "body": body }))).await {
                    Ok(answer) => {
                        let Ok(note) = Note::deserialize(&answer["note"]) else { return };
                        if let Some(held) = open.notes.borrow_mut().iter_mut().find(|n| n.id == id) {
                            *held = note;
                        }
                        open.draw();
                    }
                    Err(refused) => {
                        disable(&button, false);
                        failed(&refused);
                    }
                }
            });
        }
        ("delete", Some(_)) => spawn_local(async move {
            let t = use_t("community-notes");
            let question = Confirm {
                title: t.s("delete-confirm", "Delete this note?").to_owned(),
                description: Some(
                    t.s("delete-confirm-hint", "Other moderators will no longer see it. The deletion is logged.")
                        .to_owned(),
                ),
                confirm_label: Some(t.s("delete", "Delete").to_owned()),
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
            match request("DELETE", &one, None).await.map(|_: Value| ()) {
                Ok(()) => {
                    open.notes.borrow_mut().retain(|n| n.id != id);
                    open.draw();
                    open.count();
                }
                Err(refused) => failed(&refused),
            }
        }),
        _ => {}
    }
}
