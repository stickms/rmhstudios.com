//! "Time out…" and "Ban…" (`SanctionDialog.tsx`): the menu on a member, and the dialog a moderator fills in. The page's
//! list of members opens them through `lazy.rs`.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement};

use super::notes::{self, Notes, button};
use super::{checked, community, disable, opened, request, turn, value, value_of};
use crate::address::segment;
use crate::browser::api;
use crate::browser::dom::{self, esc, find, set_attr};
use crate::browser::listen;
use crate::browser::menu::{self, Open, Options};
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog};
use crate::islands::toast;
use crate::ui::history::{switch_class, thumb_class};
use crate::ui::{Size, Variant};

/// `SANCTION_REASON_MAX`.
const MAX: usize = 300;

/// Hears which was done: `"ban"` or `"timeout"`.
pub type Done = Rc<dyn Fn(&'static str)>;

thread_local! {
    static MENU: RefCell<Option<(Open, HtmlElement)>> = const { RefCell::new(None) };
}

fn close() {
    if let Some((open, panel)) = MENU.with_borrow_mut(Option::take) {
        panel.remove();
        drop(open);
    }
}

/// The row menu a moderator sees on a member, under `trigger`.
pub fn menu(trigger: &Element, slug: &str, member: &str, name: &str, done: Done) {
    close();
    let t = use_t("community-bans");
    let row = |act: &str, tone: &str, ink: &str, words: &str| {
        [
            r#"<button type="button" data-menu-item="" data-slot="menu-item" role="menuitem" data-tone=""#,
            tone,
            r#"" class="flex min-h-11 w-full items-center px-3 text-start text-sm "#,
            ink,
            r#"" data-act=""#,
            act,
            "\">",
            &esc(words),
            "</button>",
        ]
        .concat()
    };
    let html = [
        r#"<div role="menu" aria-label=""#,
        &esc(t.s("menu-title", "Moderation")),
        r#"" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-align="end" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 w-44" style="top:0;left:0;visibility:hidden">"#,
        &row("timeout", "default", "text-site-text", t.s("menu-timeout", "Time out…")),
        &row("ban", "danger", "text-site-danger", t.s("menu-ban", "Ban…")),
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    let options = Options { side: Side::Bottom, align: Align::End, over: None, focus: true };
    let held = menu::open(panel.clone(), trigger.clone(), options, Rc::new(close));
    let (slug, member, name) = (slug.to_owned(), member.to_owned(), name.to_owned());
    listen(&panel, "click", false, move |event| {
        if let Some(act) = dom::act(&event) {
            close();
            open(if act == "ban" { "ban" } else { "timeout" }, &slug, &member, &name, done.clone());
        }
    });
    MENU.with_borrow_mut(|open| *open = Some((held, panel)));
}

#[derive(Deserialize)]
struct Rule {
    id: String,
    title: String,
    position: u32,
}

#[derive(Deserialize)]
struct Rules {
    rules: Vec<Rule>,
}

struct Form {
    dialog: Dialog,
    kind: &'static str,
    slug: String,
    member: String,
    name: String,
    done: Done,
}

fn counted(text: &str) -> String {
    use_t("community-bans")
        .s("reason-count", "{{used}} of {{max}}")
        .replace("{{used}}", &text.encode_utf16().count().to_string())
        .replace("{{max}}", &MAX.to_string())
}

/// The dialog for `kind` (`"ban"` or `"timeout"`) against `member`.
pub fn open(kind: &'static str, slug: &str, member: &str, name: &str, done: Done) {
    let (slug, member, name) = (slug.to_owned(), member.to_owned(), name.to_owned());
    spawn_local(async move {
        let t = use_t("community-bans");
        let ban = kind == "ban";
        let title = if ban {
            t.with("ban-title", "Ban {{name}}", &[("name", &name)])
        } else {
            t.with("timeout-title", "Time out {{name}}", &[("name", &name)])
        };
        let hint = if ban {
            t.s("ban-hint", "They are removed from the community and cannot rejoin, post or comment.")
        } else {
            t.s("timeout-hint", "They stay a member and can read, but cannot post or comment.")
        };
        let durations: &[(&str, &str)] = &if ban {
            [
                ("1d", t.s("duration-1d", "1 day")),
                ("7d", t.s("duration-7d", "7 days")),
                ("30d", t.s("duration-30d", "30 days")),
                ("forever", t.s("duration-forever", "Until a moderator lifts it")),
            ]
        } else {
            [
                ("1h", t.s("duration-1h", "1 hour")),
                ("1d", t.s("duration-1d", "1 day")),
                ("3d", t.s("duration-3d", "3 days")),
                ("7d", t.s("duration-7d", "7 days")),
            ]
        };
        let chosen = if ban { "7d" } else { "1d" };
        let options: String = durations
            .iter()
            .map(|(value, words)| {
                let selected = if *value == chosen { " selected" } else { "" };
                [r#"<option value=""#, value, "\"", selected, ">", &esc(words), "</option>"].concat()
            })
            .collect();
        let submit = if ban { t.s("ban-button", "Ban") } else { t.s("timeout-button", "Time out") };
        let notes_words = use_t("community-notes");
        let body = [
            r#"<div class=""#,
            dialog::HEADER,
            r#""><h2 data-dialog-title class="t-heading">"#,
            &esc(&title),
            r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
            &esc(hint),
            r#"</p></div><div class="md-form md-form--dialog"><label class="md-label">"#,
            &esc(t.s("duration-label", "Length")),
            r#"<select data-slot="select" class="md-field" data-duration>"#,
            &options,
            r#"</select></label><label class="md-label">"#,
            &esc(t.s("rule-label", "Rule broken (optional)")),
            r#"<select data-slot="select" class="md-field" data-rule><option value="">"#,
            &esc(t.s("rule-none", "No rule")),
            r#"</option></select></label><label class="md-label">"#,
            &esc(t.s("reason-label", "Private note (moderators only)")),
            r#"<textarea data-slot="textarea" class="md-field" data-reason rows="3" maxlength="300" dir="auto"></textarea></label><p class="t-meta" data-used>"#,
            &esc(&counted("")),
            r#"</p><div class="md-inline"><button type="button" role="switch" aria-checked="false" data-slot="switch" data-also disabled id="md-also-note" aria-label=""#,
            &esc(notes_words.s("also-note", "Also save the reason as a note")),
            r#"" class=""#,
            &switch_class(false),
            r#""><span aria-hidden="true" class=""#,
            thumb_class(false),
            r#""></span></button><span>"#,
            &esc(notes_words.s("also-note", "Also save the reason as a note")),
            r#"</span></div><div class="md-notes" data-preview></div></div><div class=""#,
            dialog::FOOTER,
            "\">",
            &button(Variant::Ghost, Size::Default, "dismiss", t.s("cancel", "Cancel"), ""),
            &button(Variant::Default, Size::Default, "submit", submit, ""),
            "</div>",
        ]
        .concat();
        let Some(dialog) = opened(dialog::SM_MD, body).await else { return };
        let form = Rc::new(Form { dialog: dialog.clone(), kind, slug, member, name, done });
        let held = form.clone();
        dialog.on("click", move |_, event| press(&held, &event));
        dialog.on("input", move |content, event| {
            let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            if !target.has_attribute("data-reason") {
                return;
            }
            let text = value(&target);
            if let Some(used) = find::<Element>(content, "[data-used]") {
                used.set_text_content(Some(&counted(&text)));
            }
            if let Some(also) = find::<Element>(content, "[data-also]") {
                disable(&also, text.trim().is_empty());
            }
        });
        rules(&form).await;
        preview(&form).await;
    });
}

/// No rules to cite on a failed read: the field simply offers none.
async fn rules(form: &Form) {
    let Ok(found) = api::get::<Rules>(&community(&form.slug, "/rules")).await else { return };
    let Some(select) = find::<Element>(form.dialog.content(), "[data-rule]") else { return };
    let options: String = found
        .rules
        .iter()
        .map(|rule| {
            let words = [&rule.position.to_string(), ". ", &rule.title].concat();
            [r#"<option value=""#, &esc(&rule.id), "\">", &esc(&words), "</option>"].concat()
        })
        .collect();
    let _ = select.insert_adjacent_html("beforeend", &options);
}

async fn preview(form: &Rc<Form>) {
    let path = community(&form.slug, &["/notes/", &segment(&form.member)].concat());
    let Ok(found) = api::get::<Notes>(&path).await else { return };
    if let Some(holder) = find::<Element>(form.dialog.content(), "[data-preview]") {
        holder.set_inner_html(&notes::preview(&found.notes));
    }
}

fn press(form: &Rc<Form>, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if let Ok(Some(also)) = target.closest("[data-also]") {
        if !also.has_attribute("disabled") {
            turn(&also, !checked(&also));
        }
        return;
    }
    match dom::act(event).as_deref() {
        Some("all-notes") => {
            let again = form.clone();
            notes::open(
                &form.slug,
                &form.member,
                &form.name,
                Box::new(move |_| {
                    let again = again.clone();
                    spawn_local(async move { preview(&again).await });
                }),
            );
        }
        Some("submit") => submit(form.clone()),
        _ => {}
    }
}

fn submit(form: Rc<Form>) {
    let content = form.dialog.content().clone();
    let Some(send) = find::<Element>(&content, "[data-act=submit]") else { return };
    if send.has_attribute("disabled") {
        return;
    }
    let reason = value_of(&content, "[data-reason]").trim().to_owned();
    let rule = value_of(&content, "[data-rule]");
    let also = find::<Element>(&content, "[data-also]").is_some_and(|s| checked(&s) && !s.has_attribute("disabled"));
    let mut body = json!({
        "userId": form.member,
        "kind": form.kind,
        "duration": value_of(&content, "[data-duration]"),
    });
    if !rule.is_empty() {
        body["ruleId"] = rule.into();
    }
    if !reason.is_empty() {
        body["reason"] = reason.clone().into();
    }
    disable(&send, true);
    set_attr(&content, "data-busy", Some(""));
    spawn_local(async move {
        let t = use_t("community-bans");
        let answer = request("POST", &community(&form.slug, "/bans"), Some(body)).await;
        set_attr(&content, "data-busy", None);
        let created: Value = match answer {
            Ok(created) => created,
            Err(refused) => {
                disable(&send, false);
                toast::error(refused.coded().unwrap_or(t.s("action-failed", "Could not save that")));
                return;
            }
        };
        if also && !reason.is_empty() {
            let path = community(&form.slug, &["/notes/", &segment(&form.member)].concat());
            let note = json!({ "body": reason, "banId": created["id"] });
            if request("POST", &path, Some(note)).await.is_err() {
                let words = use_t("community-notes")
                    .s("note-not-saved", "The sanction was applied, but the note could not be saved");
                toast::error(words);
            }
        }
        let words = if form.kind == "ban" {
            t.with("banned-toast", "{{name}} was banned", &[("name", &form.name)])
        } else {
            t.with("timed-out-toast", "{{name}} was timed out", &[("name", &form.name)])
        };
        toast::success(words.into_owned());
        (form.done)(form.kind);
        form.dialog.close();
    });
}
