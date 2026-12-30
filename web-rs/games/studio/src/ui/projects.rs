//! The Projects menu and its dialogs: open, the questions of the session, versions, sharing, a shared copy and the
//! report of one.

use kit::{Html, act, html, use_t};

use super::icons::{self, icon};
use super::parts::{self, fill};
use super::{Confirm, Msg, Panel, PopMenu, Studio, fmt};
use crate::engine::project::{MAX_PROJECT_NAME, SaveState, count_audio_clips};
use crate::engine::session::{Act, Ask, ConflictChoice, Loaded, OpenTab};

/// The reasons a report may give (`report-constants.ts`), with their words.
const REASONS: [(&str, &str, &str); 9] = [
    ("SPAM", "reason-spam", "Spam or scam"),
    ("HARASSMENT", "reason-harassment", "Harassment or bullying"),
    ("HATE", "reason-hate", "Hate speech"),
    ("VIOLENCE", "reason-violence", "Violence or threats"),
    ("SEXUAL", "reason-sexual", "Sexual or explicit content"),
    ("SELF_HARM", "reason-self-harm", "Self-harm"),
    ("MISINFORMATION", "reason-misinformation", "Misinformation"),
    ("ILLEGAL", "reason-illegal", "Illegal content"),
    ("OTHER", "reason-other", "Something else"),
];

const ROW: &str = "flex flex-wrap items-center gap-2 border-b border-app-border px-4 py-2 text-sm";

fn line(text: &str) -> Html {
    html! { p class="px-4 py-6 text-sm text-app-text-muted" { (text) } }
}

fn retry(message: &str, again: &str, msg: &Msg) -> Html {
    html! {
        div class="flex flex-col items-start gap-2 px-4 py-6 text-sm" {
            p class="text-app-text-muted" { (message) }
            (parts::button(parts::DEFAULT, parts::SM, msg, false, html! { (again) }))
        }
    }
}

fn save_word(state: SaveState) -> &'static str {
    let t = use_t("studio-projects");
    match state {
        SaveState::Saved => t.s("state-saved", "Saved"),
        SaveState::Unsaved => t.s("state-unsaved", "Unsaved changes"),
        SaveState::Saving => t.s("state-saving", "Saving…"),
        SaveState::Error => t.s("state-error", "Not saved"),
    }
}

impl Studio {
    pub(super) fn projects_menu(&self) -> Html {
        let t = use_t("studio-projects");
        let state = self.app.save_state();
        let open = self.ui.menu == Some(PopMenu::Projects);
        html! {
            div class="relative flex min-w-0 items-center gap-2" {
                span class="min-w-0 max-w-[9rem] truncate text-xs font-medium text-app-text xl:max-w-[14rem]" { (self.app.store.project_name) }
                span role="status" aria-live="polite" class={ "shrink-0 text-xs " (if state == SaveState::Error { "text-app-danger" } else { "text-app-text-muted" }) } { (save_word(state)) }
                button type="button" data-do=(act(&Msg::Menu(PopMenu::Projects))) aria-haspopup="menu" aria-expanded=(if open { "true" } else { "false" })
                    class="flex min-h-9 shrink-0 items-center gap-1 rounded-app-sm px-2 py-1 text-xs text-app-text-muted hover:bg-app-surface-hover hover:text-app-text pointer-coarse:min-h-11" {
                    (icon(icons::FOLDER_OPEN, "h-3.5 w-3.5"))
                    (t.s("menu-trigger", "Projects"))
                    (icon(icons::CHEVRON_DOWN, "h-3 w-3"))
                }
                @if open { (parts::popover("menu", t.s("menu-label", "Projects"), "end-0", self.menu_items())) }
            }
        }
    }

    fn menu_items(&self) -> Html {
        let t = use_t("studio-projects");
        let e = use_t("studio-export");
        let share = use_t("studio-share");
        let linked = self.app.linked();
        html! {
            (parts::menu_item(icons::FILE_PLUS, t.s("menu-new", "New project"), "", &Msg::NewProject, false, false))
            (parts::menu_item(icons::FOLDER_OPEN, t.s("menu-open", "Open…"), "", &Msg::Open(OpenTab::Device), false, false))
            (parts::menu_item(icons::SAVE, t.s("menu-save", "Save"), "Ctrl+S", &Msg::Save, false, false))
            (parts::menu_item(icons::SAVE_ALL, t.s("menu-save-as", "Save as…"), "Ctrl+Shift+S", &Msg::SaveAs, false, false))
            (parts::menu_item(icons::PENCIL, t.s("menu-rename", "Rename…"), "", &Msg::Rename, false, false))
            (parts::menu_item(icons::TRASH_2, t.s("menu-delete", "Delete…"), "", &Msg::DeleteCurrent, true, self.app.store.project_id.is_none()))
            (parts::menu_separator())
            (parts::menu_item(icons::AUDIO_LINES, e.s("menu-export-mix", "Export mix…"), "Ctrl+E", &Msg::OpenExport, false, false))
            (parts::menu_item(icons::FILE_DOWN, e.s("menu-export-midi", "Export MIDI"), "", &Msg::ExportMidi, false, false))
            (parts::menu_item(icons::FILE_UP, e.s("menu-import-midi", "Import MIDI…"), "", &Msg::OpenImport, false, false))
            (parts::menu_separator())
            @if self.app.signed_in() {
                (parts::menu_item(icons::CLOUD_UPLOAD, t.s("menu-save-account", "Save to account"), "", &Msg::SaveAccount, false, false))
                (parts::menu_item(icons::CLOUD_DOWNLOAD, t.s("menu-open-account", "Open from account"), "", &Msg::Open(OpenTab::Account), false, false))
                @if linked {
                    (parts::menu_item(icons::HISTORY, use_t("studio-history").s("menu-versions", "Versions…"), "", &Msg::Show(Panel::Versions), false, false))
                }
                (parts::menu_item(icons::SHARE_2, share.s("menu-share", "Share a copy…"), "", &Msg::Show(Panel::Share), false, false))
                (parts::menu_item(icons::LINK_2, share.s("menu-shared-links", "Shared links…"), "", &Msg::Show(Panel::Links), false, false))
                @if linked {
                    (parts::menu_item(icons::CLOUD_OFF, t.s("menu-delete-account", "Delete from account…"), "", &Msg::DeleteAccount, true, false))
                }
            } @else {
                (parts::menu_link(icons::LOG_IN, t.s("menu-sign-in", "Sign in to keep projects on your account"), "/login?callbackURL=%2Fstudio"))
            }
        }
    }

    pub(super) fn open_dialog(&self, tab: OpenTab) -> Html {
        let t = use_t("studio-projects");
        let session = &self.app.session;
        let loading = t.s("loading", "Loading…");
        let row = "flex min-h-11 w-full min-w-0 flex-1 items-center gap-3 border-b border-app-border px-3 py-2 text-start hover:bg-app-surface-hover";
        let trash = "shrink-0 self-center";
        let now = self.ui.now;
        let local_ids: Vec<&str> = match &session.local_projects {
            Loaded::Ready(list) => list.iter().map(|p| p.id.as_str()).collect(),
            _ => Vec::new(),
        };
        let body = html! {
            (parts::tabs(t.s("open-source", "Where to open from"), &[
                ("device", t.s("tab-device", "This device"), Msg::OpenTab(OpenTab::Device)),
                ("account", t.s("tab-account", "Your account"), Msg::OpenTab(OpenTab::Account)),
            ], if tab == OpenTab::Device { "device" } else { "account" }, "mx-4"))
            div class="pb-2 pt-3" {
                @if tab == OpenTab::Device {
                    @match &session.local_projects {
                        Loaded::Ready(list) if list.is_empty() => { (line(t.s("device-empty", "No projects are saved on this device yet."))) }
                        Loaded::Ready(list) => {
                            ul aria-label=(t.s("device-list", "Projects on this device")) {
                                @for p in list {
                                    li class="flex items-stretch" data-key=(p.id) {
                                        button type="button" class=(row) data-do=(act(&Msg::OpenLocal(p.id.clone()))) {
                                            span class="min-w-0 flex-1" {
                                                span class="block truncate font-medium" { (p.name) }
                                                span class="block text-xs text-app-text-muted" {
                                                    (fill(t.s("saved-when", "Saved {{when}}"), &[("when", &fmt::relative(p.updated_at, now))]))
                                                }
                                            }
                                        }
                                        (parts::icon_button(icons::TRASH_2, &fill(t.s("delete-row", "Delete {{name}} from this device"), &[("name", &p.name)]),
                                            &Msg::DeleteLocal(p.id.clone(), p.name.clone()), false, trash))
                                    }
                                }
                            }
                        }
                        Loaded::Failed(_) => { (retry(t.s("device-failed", "Could not read the projects on this device."), t.s("retry", "Try again"), &Msg::Open(OpenTab::Device))) }
                        _ => { (line(loading)) }
                    }
                } @else if !self.app.signed_in() {
                    p class="px-4 py-6 text-sm text-app-text-muted" {
                        a href="/login?callbackURL=%2Fstudio" class="underline" { (t.s("account-sign-in", "Sign in")) }
                        " " (t.s("account-sign-in-rest", "to open projects from your account."))
                    }
                } @else {
                    @match &session.cloud_projects {
                        Loaded::Ready((list, _)) if list.is_empty() => { (line(t.s("account-empty", "No projects are on your account yet. Use Save to account."))) }
                        Loaded::Ready((list, limit)) => {
                            p class="px-4 pb-2 text-xs text-app-text-muted" {
                                (fill(&t.count("account-count", "{{count}} of {{max}} projects", "{{count}} of {{max}} projects", list.len() as i64), &[("max", &limit.to_string())]))
                            }
                            ul aria-label=(t.s("account-list", "Projects on your account")) {
                                @for p in list {
                                    li class="flex items-stretch" data-key=(p.id) {
                                        button type="button" class=(row) data-do=(act(&Msg::OpenCloud(p.id.clone()))) {
                                            span class="min-w-0 flex-1" {
                                                span class="block truncate font-medium" { (p.name) }
                                                span class="block text-xs text-app-text-muted" {
                                                    (fill(t.s("account-meta", "Saved {{when}} · {{size}}"),
                                                        &[("when", &fmt::relative(fmt::parse(&p.updated_at), now)), ("size", &fmt::size(p.size_bytes))]))
                                                }
                                            }
                                            @if local_ids.contains(&p.id.as_str()) { span class="shrink-0 text-xs text-app-text-muted" { (t.s("on-device-too", "On this device too")) } }
                                        }
                                        (parts::icon_button(icons::TRASH_2, &fill(t.s("delete-account-row", "Delete {{name}} from your account"), &[("name", &p.name)]),
                                            &Msg::DeleteCloud(p.id.clone(), p.name.clone()), false, trash))
                                    }
                                }
                            }
                        }
                        Loaded::Failed(_) => { (retry(t.s("account-failed", "Could not load your account projects."), t.s("retry", "Try again"), &Msg::Open(OpenTab::Account))) }
                        _ => { (line(loading)) }
                    }
                }
            }
        };
        parts::dialog(parts::title(t.s("open-title", "Open project")), Some(&Msg::CloseOpen), "max-w-lg", body)
    }

    /// The session's question or name prompt.
    pub(super) fn ask_dialog(&self, ask: &Ask) -> Html {
        let t = use_t("studio-projects");
        let cancel = t.s("cancel", "Cancel");
        let confirm = |heading: String, description: &str, label: &str, keep: &str| {
            parts::question(
                &heading,
                description,
                &Msg::Answer(false),
                html! {
                    (parts::button(parts::DEFAULT, parts::SM, &Msg::Answer(false), false, html! { (keep) }))
                    (parts::button(parts::DANGER, parts::SM, &Msg::Answer(true), false, html! { (label) }))
                },
            )
        };
        let prompt = |heading: &str, label: &str| {
            let invalid = fill(
                &t.count(
                    "name-invalid",
                    "Enter a name of 1 to {{max}} character.",
                    "Enter a name of 1 to {{max}} characters.",
                    MAX_PROJECT_NAME as i64,
                ),
                &[("max", &MAX_PROJECT_NAME.to_string()), ("count", &MAX_PROJECT_NAME.to_string())],
            );
            parts::question(
                heading,
                "",
                &Msg::Name(false),
                html! {
                    div class="grid w-full gap-2" {
                        label for="studio-name" class="text-sm font-medium" { (t.s("name-label", "Project name")) }
                        input id="studio-name" data-enter="#studio-name-ok" autocomplete="off" value=(self.ui.prompt)
                            aria-invalid=[self.ui.prompt_error.then_some("true")] data-input=(act(&Msg::Prompt("$value".into())))
                            class="h-10 w-full rounded-app-sm border border-app-border bg-app-bg px-3 text-base sm:text-sm text-app-text";
                        @if self.ui.prompt_error { p role="alert" class="text-xs text-app-danger" { (invalid) } }
                        div class="flex justify-end gap-2" {
                            (parts::button(parts::DEFAULT, parts::SM, &Msg::Name(false), false, html! { (cancel) }))
                            button type="button" id="studio-name-ok" class=(parts::ACCENT) data-do=(act(&Msg::Name(true))) { (label) }
                        }
                    }
                },
            )
        };
        match ask {
            Ask::Confirm(Act::DeleteLocal(_, name)) => confirm(
                fill(t.s("delete-local-title", "Delete {{name}} from this device?"), &[("name", name)]),
                t.s("delete-local-description", "The copy on your account, if there is one, is not deleted."),
                t.s("delete-confirm", "Delete"),
                cancel,
            ),
            Ask::Confirm(Act::DeleteCloud(_, name)) => confirm(
                fill(t.s("delete-account-title", "Delete {{name}} from your account?"), &[("name", name)]),
                t.s(
                    "delete-account-description",
                    "It is removed from every device. A copy kept on this device is not deleted.",
                ),
                t.s("delete-confirm", "Delete"),
                cancel,
            ),
            Ask::Confirm(_) => confirm(
                t.s("discard-title", "Discard unsaved changes?").to_owned(),
                t.s("discard-description", "The project has changes that are not saved yet. They will be lost."),
                t.s("discard-confirm", "Discard"),
                t.s("discard-cancel", "Keep editing"),
            ),
            Ask::SaveAs { .. } => prompt(t.s("save-as-title", "Save a copy as"), t.s("save-as-confirm", "Save copy")),
            Ask::Rename { .. } => prompt(t.s("rename-title", "Rename project"), t.s("rename-confirm", "Rename")),
        }
    }

    pub(super) fn confirm_dialog(&self, confirm: &Confirm) -> Html {
        match confirm {
            Confirm::Restore(_, when) => {
                let h = use_t("studio-history");
                parts::question(
                    &fill(h.s("restore-title", "Restore the version from {{when}}?"), &[("when", when)]),
                    h.s("restore-description", "It is saved to your account as a new save. The current version is kept in this list first, so you can go back."),
                    &Msg::Sure(false),
                    html! {
                        (parts::button(parts::DEFAULT, parts::SM, &Msg::Sure(false), false, html! { (h.s("restore-cancel", "Cancel")) }))
                        (parts::button(parts::DEFAULT, parts::SM, &Msg::Sure(true), false, html! { (h.s("restore-confirm", "Restore")) }))
                    },
                )
            }
            Confirm::Stop(_, name) => {
                let t = use_t("studio-share");
                parts::question(
                    &fill(t.s("stop-title", "Stop sharing {{name}}?"), &[("name", name)]),
                    t.s(
                        "stop-description",
                        "The link stops working at once. Copies people already opened stay with them.",
                    ),
                    &Msg::Sure(false),
                    html! {
                        (parts::button(parts::DEFAULT, parts::SM, &Msg::Sure(false), false, html! { (t.s("cancel", "Cancel")) }))
                        (parts::button(parts::DANGER, parts::SM, &Msg::Sure(true), false, html! { (t.s("stop-confirm", "Stop sharing")) }))
                    },
                )
            }
        }
    }

    pub(super) fn conflict_dialog(&self, name: &str) -> Html {
        let t = use_t("studio-projects");
        let cancel = Msg::Conflict(2);
        parts::question(
            t.s("conflict-title", "This project changed on another device"),
            &fill(t.s("conflict-description", "The copy of {{name}} on your account is newer than the one this device last synced. Overwrite it with this version, or open the newer copy. Opening it replaces the project on this device."), &[("name", name)]),
            &cancel,
            html! {
                (parts::button(parts::DEFAULT, parts::SM, &cancel, false, html! { (t.s("conflict-cancel", "Cancel")) }))
                (parts::button(parts::DEFAULT, parts::SM, &Msg::Conflict(1), false, html! { (t.s("conflict-open-newer", "Open newer copy")) }))
                button type="button" class=(parts::ACCENT) data-do=(act(&Msg::Conflict(0))) { (t.s("conflict-overwrite", "Overwrite")) }
            },
        )
    }

    pub(super) fn versions_dialog(&self) -> Html {
        let h = use_t("studio-history");
        let body = html! {
            div class="border-t border-app-border" {
                @if !self.app.signed_in() {
                    (line(h.s("signed-out", "Sign in to see earlier versions of your account projects.")))
                } @else {
                    @match &self.app.session.versions {
                        Loaded::Failed(_) => { (retry(h.s("load-failed", "Could not load the versions."), h.s("retry", "Try again"), &Msg::Show(Panel::Versions))) }
                        Loaded::Ready(list) if list.is_empty() => { (line(h.s("empty", "No earlier versions yet. Versions are kept when you save, at most one every ten minutes."))) }
                        Loaded::Ready(list) => {
                            ul aria-label=(h.s("list", "Earlier versions")) {
                                @for v in list {
                                    li class=(ROW) data-key=(v.id) {
                                        span class="min-w-0 flex-1" {
                                            span class="block font-medium" { (fmt::date(&v.saved_at, fmt::Date::Full)) }
                                            span class="block text-xs text-app-text-muted" {
                                                (fill(&h.count("meta", "{{size}} · {{count}} track", "{{size}} · {{count}} tracks", v.track_count.into()), &[("size", &fmt::size(v.size_bytes))]))
                                            }
                                        }
                                        (parts::button(parts::DEFAULT, parts::SM, &Msg::Restore(v.id.clone(), fmt::date(&v.saved_at, fmt::Date::Full)), false, html! { (h.s("restore", "Restore")) }))
                                        (parts::button(parts::DEFAULT, parts::SM, &Msg::VersionCopy(v.id.clone(), fmt::date(&v.saved_at, fmt::Date::Short)), false, html! { (h.s("open-copy", "Open as copy")) }))
                                    }
                                }
                            }
                        }
                        _ => { (line(h.s("loading", "Loading…"))) }
                    }
                }
            }
        };
        parts::dialog(parts::title(h.s("title", "Versions")), Some(&Msg::ClosePanel), "max-w-lg", body)
    }

    pub(super) fn share_dialog(&self) -> Html {
        let t = use_t("studio-share");
        let session = &self.app.session;
        let working = self.ui.share_wait || matches!(session.new_share, Loaded::Loading);
        let missing = count_audio_clips(&self.app.store.clips);
        let body = html! {
            div class="border-t border-app-border" {
                @if !self.app.signed_in() {
                    (line(t.s("share-signed-out", "Sign in and save this project to your account to share a copy.")))
                } @else if let Loaded::Ready(share) = &session.new_share {
                    div class="flex flex-col gap-3 px-4 py-4 text-sm" {
                        p { (t.s("share-created", "Your link is ready. Anyone who has it can open a copy.")) }
                        input readonly dir="ltr" data-select aria-label=(t.s("share-link-label", "Link to the copy"))
                            value={ (self.ui.origin) "/studio?share=" (share.token) }
                            class="min-h-9 w-full rounded-app-sm border border-app-border bg-app-bg px-3 text-sm text-app-text";
                        div class="flex gap-2" {
                            (parts::button(parts::PRIMARY, parts::SM, &Msg::CopyLink(share.token.clone()), false, html! {
                                (icon(if self.ui.copied { icons::CHECK } else { icons::COPY }, "size-4"))
                                (t.s("copy-link", "Copy link"))
                            }))
                            (parts::button(parts::DEFAULT, parts::SM, &Msg::ClosePanel, false, html! { (t.s("done", "Done")) }))
                        }
                    }
                } @else {
                    div class="flex flex-col gap-3 px-4 py-4 text-sm" {
                        p { bdi dir="auto" class="font-medium" { (self.app.store.project_name) } }
                        p class="text-app-text-muted" {
                            (t.s("share-explain", "This makes a copy of the version saved on your account. Later changes do not reach the copy, and changes made to it do not reach your project. You can stop sharing at any time."))
                        }
                        p {
                            @if missing == 0 { (t.s("share-no-samples", "No clips use a sample of your own.")) }
                            @else {
                                (t.count("share-samples", "{{count}} clip needs a sample. Your samples stay on this device, so it plays silent in the copy.",
                                    "{{count}} clips need a sample. Your samples stay on this device, so they play silent in the copy.", missing as i64))
                            }
                        }
                        div class="flex gap-2" {
                            (parts::button(parts::PRIMARY, parts::SM, &Msg::MakeLink, working, html! {
                                @if working { (t.s("share-working", "Making the link…")) } @else { (t.s("share-confirm", "Make link")) }
                            }))
                            (parts::button(parts::DEFAULT, parts::SM, &Msg::ClosePanel, false, html! { (t.s("cancel", "Cancel")) }))
                        }
                    }
                }
            }
        };
        parts::dialog(parts::title(t.s("share-title", "Share a copy")), Some(&Msg::ClosePanel), "max-w-lg", body)
    }

    pub(super) fn links_dialog(&self) -> Html {
        let t = use_t("studio-share");
        let body = html! {
            div class="border-t border-app-border" {
                @if !self.app.signed_in() {
                    (line(t.s("links-signed-out", "Sign in to see the links you have shared.")))
                } @else {
                    @match &self.app.session.shares {
                        Loaded::Failed(_) => { (retry(t.s("links-failed", "Could not load your links."), t.s("retry", "Try again"), &Msg::Show(Panel::Links))) }
                        Loaded::Ready((list, _)) if list.is_empty() => { (line(t.s("links-empty", "You have not shared anything yet. Use Share a copy in the Projects menu."))) }
                        Loaded::Ready((list, _)) => {
                            ul aria-label=(t.s("links-list", "Your shared links")) {
                                @for share in list {
                                    li class=(ROW) data-key=(share.token) {
                                        span class="min-w-0 flex-1" {
                                            bdi dir="auto" class="block truncate font-medium" { (share.name) }
                                            span class="block text-xs text-app-text-muted" {
                                                @let date = fmt::date(&share.created_at, fmt::Date::Day);
                                                @if share.revoked { (fill(t.s("links-meta-stopped", "{{date}} · sharing stopped"), &[("date", &date)])) }
                                                @else {
                                                    (fill(&t.count("links-meta", "{{date}} · opened {{count}} time", "{{date}} · opened {{count}} times", share.open_count.into()), &[("date", &date)]))
                                                }
                                            }
                                        }
                                        @if !share.revoked {
                                            (parts::button(parts::DEFAULT, parts::SM, &Msg::CopyLink(share.token.clone()), false, html! { (t.s("copy-link", "Copy link")) }))
                                            (parts::button(parts::DEFAULT, parts::SM, &Msg::StopSharing(share.token.clone(), share.name.clone()), false, html! { (t.s("stop-sharing", "Stop sharing")) }))
                                        }
                                    }
                                }
                            }
                        }
                        _ => { (line(t.s("loading", "Loading…"))) }
                    }
                }
            }
        };
        parts::dialog(parts::title(t.s("links-title", "Shared links")), Some(&Msg::ClosePanel), "max-w-lg", body)
    }

    /// `OpenSharedDialog`: what `?share=` leads to. While it is being reported this one steps aside.
    pub(super) fn shared_dialog(&self) -> Html {
        let t = use_t("studio-share");
        let close = Msg::CloseShared;
        let body = html! {
            div class="border-t border-app-border" {
                @match &self.app.session.shared {
                    Loaded::Failed(404) => {
                        div class="flex flex-col items-start gap-3 px-4 py-6 text-sm" {
                            p { (t.s("gone", "This link no longer works.")) }
                            (parts::button(parts::DEFAULT, parts::SM, &close, false, html! { (t.s("close", "Close")) }))
                        }
                    }
                    Loaded::Failed(_) => { (retry(t.s("open-failed", "Could not load this link."), t.s("retry", "Try again"), &Msg::RetryShared)) }
                    Loaded::Ready(share) => {
                        div class="flex flex-col gap-3 px-4 py-4 text-sm" {
                            p dir="auto" class="text-base font-semibold" { (share.name) }
                            @if let Some(name) = share.sharer_name.as_deref().filter(|n| !n.is_empty()) {
                                p class="text-app-text-muted" { (fill(t.s("shared-by", "Shared by {{name}}"), &[("name", name)])) }
                            }
                            p { (t.count("tracks", "{{count}} track", "{{count}} tracks", share.track_count.into())) }
                            @if share.missing_samples > 0 {
                                p { (t.count("needs-samples", "{{count}} clip needs a sample", "{{count}} clips need a sample", share.missing_samples.into())) }
                            }
                            p class="text-app-text-muted" { (t.s("open-explain", "You get a copy of your own on this device. Changes you make do not reach the original.")) }
                            div class="flex flex-wrap gap-2" {
                                (parts::button(parts::PRIMARY, parts::SM, &Msg::OpenShared, false, html! { (t.s("open-copy", "Open a copy")) }))
                                (parts::button(parts::DEFAULT, parts::SM, &close, false, html! { (t.s("cancel", "Cancel")) }))
                                @if self.app.signed_in() {
                                    (parts::button(parts::DEFAULT, parts::SM, &Msg::Show(Panel::Report), false, html! { (t.s("report", "Report")) }))
                                }
                            }
                        }
                    }
                    _ => { (line(t.s("loading", "Loading…"))) }
                }
            }
        };
        parts::dialog(parts::title(t.s("open-title", "Shared project")), Some(&close), "max-w-lg", body)
    }

    pub(super) fn report_dialog(&self) -> Html {
        let t = use_t("c-moderation");
        let report = &self.ui.report;
        let body = html! {
            div class="space-y-3 px-4 pb-4" {
                p class="text-sm text-app-text-muted" { (t.s("dialog-description", "Tell us what's wrong. Reports are anonymous to the person you're reporting.")) }
                fieldset class="space-y-1.5" {
                    @for (value, key, english) in REASONS {
                        label class={ "flex min-h-11 cursor-pointer items-center gap-3 rounded-app-sm border px-3 py-2 text-sm "
                            (if report.reason == value { "border-app-accent bg-app-bg-subtle text-app-text" } else { "border-app-border text-app-text-muted hover:bg-app-surface-hover" }) } {
                            input type="radio" name="report-reason" value=(value) checked[report.reason == value] data-change=(act(&Msg::Reason(value.to_owned())));
                            (t.of(key, english))
                        }
                    }
                }
                textarea aria-label=(t.s("field-report-details", "Report details")) maxlength="1000" rows="3"
                    placeholder=(t.s("details-placeholder", "Add any details (optional)")) data-input=(act(&Msg::Details("$value".into())))
                    class="w-full resize-none rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-sm text-app-text" { (report.details) }
                div class="flex justify-end gap-2" {
                    (parts::button(parts::GHOST, parts::SM, &Msg::ClosePanel, report.sending, html! { (t.s("cancel", "Cancel")) }))
                    (parts::button(parts::DEFAULT, parts::SM, &Msg::SendReport, report.reason.is_empty() || report.sending, html! {
                        @if report.sending { (t.s("submitting", "Submitting…")) } @else { (t.s("submit-report", "Submit report")) }
                    }))
                }
            }
        };
        parts::dialog(parts::title(t.s("dialog-title", "Report content")), Some(&Msg::ClosePanel), "max-w-md", body)
    }

    pub(super) fn conflict_choice(n: u8) -> ConflictChoice {
        match n {
            0 => ConflictChoice::Overwrite,
            1 => ConflictChoice::OpenNewer,
            _ => ConflictChoice::Cancel,
        }
    }
}
