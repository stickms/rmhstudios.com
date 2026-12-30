//! The dialogs: the shared `Dialog`'s shell, the confirmations and the one prompt.

use kit::{Cx, act, use_t};
use maud::{Html, html};
use serde::{Deserialize, Serialize};

use super::widgets::{self, S, V, tc};
use super::{App, Msg as Top, Route, editor, icons, party, roster};

pub enum Dialog {
    DeleteCharacter(String),
    /// A player is taken out of the party: their id and name.
    RemoveMember(String, String),
    RotateCode,
    DeleteParty,
    LeaveParty,
    /// The party's new name, and what is wrong with it.
    Rename(String, Option<String>),
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Close,
    Ok,
    Name(String),
    RenameSend,
}

/// `DialogContent`: the scrim, the box and its way out.
pub fn shell(max: &str, labelledby: &str, body: Html) -> Html {
    html! {
        div data-slot="dialog-overlay" class="glass-scrim fixed inset-0 z-50" data-do=(act(&Top::Dialog(Msg::Close))) data-key="scrim" {}
        div role="dialog" aria-modal="true" aria-labelledby=(labelledby) data-slot="dialog-content" data-key="dialog" tabindex="-1"
            class={ "surface-overlay fixed left-1/2 top-1/2 z-50 grid max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-32px)] w-[calc(100dvw-32px)] -translate-x-1/2 -translate-y-1/2 gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 " (max) } {
            (body)
            button type="button" class="absolute right-3 top-2.5 sm:top-3 inline-flex size-11 items-center justify-center rounded-site text-site-text-muted transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle hover:text-site-text"
                data-do=(act(&Top::Dialog(Msg::Close))) {
                (icons::x("h-4 w-4"))
                span class="sr-only" { (use_t("c-ui").s("close", "Close")) }
            }
        }
    }
}

pub fn header(title: &str, description: Option<&str>) -> Html {
    html! {
        div class="flex flex-col gap-2 pr-11 text-left" {
            h2 id="rmhc-dialog-title" class="t-heading" { (title) }
            @if let Some(d) = description { p class="text-sm text-site-text-muted" { (d) } }
        }
    }
}

pub fn footer(body: Html) -> Html {
    html! { div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" { (body) } }
}

fn confirm(title: &str, description: &str, label: &str, danger: bool) -> Html {
    let cancel = use_t("c-ui").s("cancel", "Cancel");
    shell(
        "max-w-sm",
        "rmhc-dialog-title",
        html! {
            div class="flex flex-col gap-2 pr-11 text-left" {
                h2 id="rmhc-dialog-title" class="t-heading flex items-center gap-2" {
                    @if danger { (icons::alert_triangle("h-5 w-5 shrink-0 text-site-danger")) }
                    (title)
                }
                p class="text-sm text-site-text-muted" { (description) }
            }
            (footer(html! {
                (widgets::button(V::Default, S::Default, &Top::Dialog(Msg::Close), html! { (cancel) }))
                (widgets::button(if danger { V::Danger } else { V::Default }, S::Default, &Top::Dialog(Msg::Ok), html! { (label) }))
            }))
        },
    )
}

pub fn view(app: &App) -> Html {
    let p = use_t("character-party");
    let t = tc();
    html! {
        @match &app.dialog {
            Some(Dialog::DeleteCharacter(_)) => (confirm(
                t.s("roster.deleteTitle", "Delete this character?"),
                t.s("roster.deleteBody", "It is removed from this browser. Export it first if you want a copy."),
                t.s("roster.deleteConfirm", "Delete"), true)),
            Some(Dialog::RemoveMember(_, name)) => (confirm(
                p.s("view.removeTitle", "Remove this player?"),
                &p.with("view.removeBody", "{{name}} leaves the party and you can no longer open their sheet.", &[("name", name)]),
                p.s("view.removeConfirm", "Remove"), true)),
            Some(Dialog::RotateCode) => (confirm(
                p.s("invite.rotateTitle", "Change the invite code?"),
                p.s("invite.rotateBody", "Links you already sent stop working."),
                p.s("invite.rotateConfirm", "Change code"), false)),
            Some(Dialog::DeleteParty) => (confirm(
                p.s("manage.deleteTitle", "Delete this party?"),
                p.s("manage.deleteBody", "The party and its turn order are removed. Your players keep their characters."),
                p.s("manage.deleteConfirm", "Delete party"), true)),
            Some(Dialog::LeaveParty) => (confirm(
                p.s("player.leaveTitle", "Leave this party?"),
                p.s("player.leaveBody", "The party stops seeing your character and the game master loses access to your sheet."),
                p.s("player.leaveConfirm", "Leave party"), true)),
            Some(Dialog::Rename(value, error)) => (rename(value, error.as_deref())),
            None => {
                @if app.import.is_some() {
                    (roster::import_dialog(app))
                } @else {
                    (editor::dialogs(app))
                }
            }
        }
    }
}

fn rename(value: &str, error: Option<&str>) -> Html {
    let t = use_t("character-party");
    let ui = use_t("c-ui");
    let title = t.s("manage.renameTitle", "Rename the party");
    shell(
        "max-w-sm",
        "rmhc-dialog-title",
        html! {
            form class="grid gap-5 sm:gap-6" {
                (header(title, None))
                div class="grid gap-2" {
                    input data-slot="input" class=(widgets::INPUT) value=(value) autocomplete="off" aria-label=(title)
                        aria-invalid=[error.map(|_| "true")] data-input=(act(&Top::Dialog(Msg::Name("$value".into()))));
                    @if let Some(e) = error { p role="alert" class="t-meta text-site-danger" { (e) } }
                }
                (footer(html! {
                    (widgets::button(V::Default, S::Default, &Top::Dialog(Msg::Close), html! { (ui.s("cancel", "Cancel")) }))
                    (widgets::submit(V::Primary, &Top::Dialog(Msg::RenameSend), false, html! { (ui.s("confirm", "Confirm")) }))
                }))
            }
        },
    )
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Top>) {
    match msg {
        Msg::Close => {
            if app.dialog.is_some() {
                app.dialog = None;
            } else if app.import.is_some() {
                app.import = None;
            } else {
                editor::close_dialogs(app);
            }
        }
        Msg::Name(name) => {
            if let Some(Dialog::Rename(value, error)) = &mut app.dialog {
                *value = name;
                *error = None;
            }
        }
        Msg::RenameSend => {
            let Some(Dialog::Rename(value, error)) = &mut app.dialog else { return };
            let name = value.trim().to_owned();
            let max = crate::engine::party::PARTY_NAME_MAX;
            if name.encode_utf16().count() > max {
                *error = Some(
                    use_t("character-party")
                        .with("manage.nameTooLong", "Use at most {{max}} characters.", &[("max", &max)])
                        .into_owned(),
                );
                return;
            }
            app.dialog = None;
            if !name.is_empty() {
                party::rename(app, name, cx);
            }
        }
        Msg::Ok => match app.dialog.take() {
            Some(Dialog::DeleteCharacter(id)) => {
                let before = app.roster.remove(&id);
                if app.character().is_none() && matches!(app.route, Route::Character { .. }) {
                    app.go(Route::Roster, cx);
                }
                let path = crate::engine::store::character_path(&id);
                cx.send("DELETE", &path, None::<&()>, move |a| Top::Deleted(id, before, a.ok()));
            }
            Some(Dialog::RemoveMember(user, _)) => party::remove(app, user, cx),
            Some(Dialog::RotateCode) => party::rotate(app, cx),
            Some(Dialog::DeleteParty) => party::delete(app, cx),
            Some(Dialog::LeaveParty) => party::leave(app, cx),
            other => app.dialog = other,
        },
    }
}
