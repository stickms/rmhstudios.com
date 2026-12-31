//! The markup of `BalatroPage.tsx` and `mp/*.tsx`, with the same classes, so their sheets serve it.

use kit::{Html, T, act, html, use_t};

use super::{Balatro, Failure, Friend, Msg, Notice, Stage};
use crate::engine::entry::{HubState, Invited};
use crate::engine::pack::Phase;

/// A lucide icon, as `lucide-react` draws it.
fn icon(class: &str, body: &'static str) -> Html {
    html! {
        svg class=(class) xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            (Html::from_already_escaped_const(body))
        }
    }
}

const LOG_OUT: &str = r#"<path d="m16 17 5-5-5-5"></path><path d="M21 12H9"></path><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"></path>"#;
const MAXIMIZE: &str = r#"<path d="M8 3H5a2 2 0 0 0-2 2v3"></path><path d="M21 8V5a2 2 0 0 0-2-2h-3"></path><path d="M3 16v3a2 2 0 0 0 2 2h3"></path><path d="M16 21h3a2 2 0 0 0 2-2v-3"></path>"#;
const MINIMIZE: &str = r#"<path d="M8 3v3a2 2 0 0 1-2 2H3"></path><path d="M21 8h-3a2 2 0 0 1-2-2V3"></path><path d="M3 16h3a2 2 0 0 1 2 2v3"></path><path d="M16 21v-3a2 2 0 0 1 2-2h3"></path>"#;
const DOWNLOAD: &str = r#"<path d="M12 15V3"></path><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path><path d="m7 10 5 5 5-5"></path>"#;
const UPLOAD: &str = r#"<path d="M12 3v12"></path><path d="m17 8-5-5-5 5"></path><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path>"#;
const USER_PLUS: &str = r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"></path><circle cx="9" cy="7" r="4"></circle><line x1="19" x2="19" y1="8" y2="14"></line><line x1="22" x2="16" y1="11" y2="11"></line>"#;
const X: &str = r#"<path d="M18 6 6 18"></path><path d="m6 6 12 12"></path>"#;
const ROTATE: &str =
    r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"></path><path d="M21 3v5h-5"></path>"#;
const WIFI: &str = r#"<path d="M12 20h.01"></path><path d="M2 8.82a15 15 0 0 1 20 0"></path><path d="M5 12.859a10 10 0 0 1 14 0"></path><path d="M8.5 16.429a5 5 0 0 1 7 0"></path>"#;
const WIFI_OFF: &str = r#"<path d="M12 20h.01"></path><path d="M8.5 16.429a5 5 0 0 1 7 0"></path><path d="M5 12.859a10 10 0 0 1 5.17-2.69"></path><path d="M19 12.859a10 10 0 0 0-2.007-1.523"></path><path d="M2 8.82a15 15 0 0 1 4.177-2.643"></path><path d="M22 8.82a15 15 0 0 0-11.288-3.764"></path><path d="m2 2 20 20"></path>"#;
const LOADER: &str = r#"<path d="M21 12a9 9 0 1 1-6.219-8.56"></path>"#;
const CHECK: &str = r#"<path d="M20 6 9 17l-5-5"></path>"#;
const COPY: &str = r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"></rect><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"></path>"#;

fn meter(progress: f64) -> Html {
    let scale = ["transform:scaleX(", &kit::js::short(progress), ")"].concat();
    html! { span class="balatro-meter" aria-hidden="true" { span style=(scale) {} } }
}

pub fn cover() -> Html {
    html! {
        main class="balatro-page app-page min-h-dvh bg-app-bg text-app-text" {
            div class="balatro-frame" data-jelly-zone="playfield" {
                canvas data-key="canvas" id="canvas" class="balatro-canvas" tabindex="0" {}
                div class="balatro-boot" role="status" { (meter(0.0)) }
            }
        }
    }
}

/// A toolbar button and what it says of itself when pointed at or focused.
fn tip(id: &str, words: &str, button: Html) -> Html {
    html! {
        span class="balatro-tip" data-key=(id) {
            (button)
            span class="balatro-tooltip surface-overlay" role="tooltip" id=(id) { (words) }
        }
    }
}

fn boot(t: T, phase: Phase, progress: f64) -> Html {
    let words = match phase {
        Phase::Download => t.s("phase_download", "Downloading"),
        Phase::Unpack => t.s("phase_unpacking", "Unpacking"),
        Phase::Start => t.s("phase_starting", "Starting"),
    };
    html! {
        div class="balatro-boot" role="status" {
            span class="font-mono text-xs uppercase tracking-widest text-app-text-dim" { (words) }
            (meter(if phase == Phase::Start { 1.0 } else { progress }))
        }
    }
}

fn failed(t: T, failure: Failure) -> Html {
    let words = match failure {
        Failure::WebGl => t.s("error_webgl", "This browser has WebGL turned off, and the game needs it to draw."),
        Failure::SignedOut => t.s("error_signed_out", "Your session ended. Sign in again to play."),
        Failure::Boot => t.s("error_start", "The game could not start. Reload the page to try again."),
    };
    html! {
        div class="balatro-boot" role="alert" data-key="failed" {
            p class="max-w-sm px-4 text-center text-sm" { (words) }
            a href="/games" class="balatro-action" { (icon("size-4 rtl-flip", LOG_OUT)) (t.s("quit", "Quit")) }
        }
    }
}

fn chip(t: T, hub: HubState) -> Html {
    let (state, label, class, body) = match hub {
        HubState::Connected => ("connected", t.s("mp_hub_connected", "Online"), "size-3.5", WIFI),
        HubState::Connecting => ("connecting", t.s("mp_hub_connecting", "Connecting"), "app-spin size-3.5", LOADER),
        HubState::Offline => ("offline", t.s("mp_hub_offline", "Offline"), "size-3.5", WIFI_OFF),
    };
    html! {
        span class="balatro-mp-chip" data-key="chip" data-state=(state) role="status" aria-live="polite" {
            (icon(class, body))
            span class="font-mono text-xs uppercase tracking-widest" { (label) }
        }
    }
}

fn toolbar(game: &Balatro, t: T) -> Html {
    let running = game.stage == Stage::Running;
    let fullscreen_words = if game.fullscreen {
        t.s("fullscreen_exit_hint", "Exit fullscreen (Esc)")
    } else {
        t.s("fullscreen_hint", "Play fullscreen")
    };
    html! {
        div class="balatro-toolbar" data-key="toolbar" role="toolbar" aria-label=(t.s("toolbar", "Game controls")) {
            (tip("balatro-tip-quit", t.s("quit_hint", "Quit the game. Your progress is saved."), html! {
                button type="button" data-leave="" data-do=(act(&Msg::Quit)) aria-label=(t.s("quit", "Quit"))
                    aria-describedby="balatro-tip-quit" { (icon("size-4 rtl-flip", LOG_OUT)) }
            }))
            (tip("balatro-tip-fullscreen", fullscreen_words, html! {
                button type="button" data-do=(act(&Msg::Fullscreen))
                    aria-pressed=(if game.fullscreen { "true" } else { "false" })
                    aria-label=(t.s("fullscreen", "Fullscreen")) aria-describedby="balatro-tip-fullscreen" {
                    (icon("size-4", if game.fullscreen { MINIMIZE } else { MAXIMIZE }))
                }
            }))
            (tip("balatro-tip-export", t.s(
                "export_hint",
                "Download your saves as a zip, in the same layout as the desktop game\u{2019}s save folder.",
            ), html! {
                button type="button" data-do=(act(&Msg::Export)) disabled[!running]
                    aria-label=(t.s("export_saves", "Export saves")) aria-describedby="balatro-tip-export" {
                    (icon("size-4", DOWNLOAD))
                }
            }))
            (tip("balatro-tip-import", t.s(
                "import_hint",
                "Replace your saves with a zip of a Balatro save folder, such as one from the desktop game.",
            ), html! {
                button type="button" data-do=(act(&Msg::Import)) disabled[!running]
                    aria-label=(t.s("import_saves", "Import saves")) aria-describedby="balatro-tip-import" {
                    (icon("size-4", UPLOAD))
                }
            }))
            @if running && game.mp.active {
                @if let Some(hub) = game.mp.hub { (chip(t, hub)) }
                @if game.mp.code.is_some() {
                    (tip("balatro-tip-invite", t.s("mp_invite_hint", "Invite players to this lobby"), html! {
                        button type="button" data-do=(act(&Msg::InviteToggle))
                            aria-expanded=(if game.mp.invite_open { "true" } else { "false" })
                            aria-label=(t.s("mp_invite", "Invite")) aria-describedby="balatro-tip-invite" {
                            (icon("size-4", USER_PLUS))
                        }
                    }))
                }
            }
            input class="balatro-file hidden" data-key="file" type="file" accept=".zip,application/zip"
                aria-label=(t.s("field-save-file", "Save file")) data-change=(act(&Msg::ImportPicked));
        }
    }
}

fn friend(game: &Balatro, t: T, friend: &Friend) -> Html {
    let user = &friend.user;
    let said = game.mp.invited.iter().find(|(id, _)| *id == user.id).map(|(_, said)| *said);
    let filled = |name: &Option<String>| name.clone().filter(|name| !name.is_empty());
    let name = filled(&user.name).or_else(|| filled(&user.username)).or_else(|| filled(&user.handle));
    let name = name.unwrap_or_else(|| "?".to_owned());
    let label = match said {
        Some(Invited::Sending) => t.s("mp_invite_sending", "Sending\u{2026}"),
        Some(Invited::Sent) => t.s("mp_invite_sent", "Invited"),
        Some(Invited::NotFriends) => t.s("mp_invite_not_mutual", "Mutual follows only"),
        Some(Invited::RateLimited) => t.s("mp_invite_slow_down", "Too many invites. Try again in a minute."),
        Some(Invited::Offline) => t.s("mp_invite_offline", "Offline"),
        Some(Invited::NotFound | Invited::AuthRequired | Invited::Failed) => {
            t.s("mp_invite_failed", "Could not invite")
        }
        None => t.s("mp_invite_send", "Invite"),
    };
    let busy = said == Some(Invited::Sending);
    let done = said == Some(Invited::Sent);
    let drawn = match said {
        Some(Invited::Sending) => icon("size-4 animate-spin", LOADER),
        Some(Invited::Sent) => icon("size-4", CHECK),
        _ => icon("size-4", USER_PLUS),
    };
    let aria = t.with("mp_invite_friend", "Invite {{name}}", &[("name", &name)]);
    html! {
        li class="balatro-invite-friend" data-key=(user.id) {
            @match filled(&user.image) {
                Some(image) => img src=(image) alt="" class="balatro-invite-friend-avatar" loading="lazy";,
                None => span class="balatro-invite-friend-avatar" aria-hidden="true" {},
            }
            span class="balatro-invite-friend-name" { (name) }
            button type="button" class="balatro-action" disabled[busy || done]
                data-do=(act(&Msg::Invite(user.id.clone()))) aria-label=(aria) { (drawn) (label) }
        }
    }
}

fn invite(game: &Balatro, t: T, code: &str) -> Html {
    let copy = if game.copied.is_some() {
        (icon("size-4", CHECK), t.s("mp_invite_copied", "Link copied"))
    } else {
        (icon("size-4", COPY), t.s("mp_invite_copy", "Copy invite link"))
    };
    html! {
        div class="balatro-dialog" data-key="invite" {
            div class="balatro-scrim" data-do=(act(&Msg::InviteClose)) aria-hidden="true" {}
            div class="balatro-dialog-box surface-overlay" role="dialog" aria-modal="true"
                aria-labelledby="balatro-invite-title" {
                h2 id="balatro-invite-title" { (t.s("mp_invite_title", "Invite to lobby")) }
                p class="font-mono text-2xl tracking-widest" aria-label=(t.s("mp_invite_code", "Lobby code")) { (code) }
                button type="button" class="balatro-action" data-do=(act(&Msg::Copy)) { (copy.0) (copy.1) }
                section class="balatro-invite-friends" aria-labelledby="balatro-invite-friends-title" {
                    h3 id="balatro-invite-friends-title" class="balatro-invite-friends-title" {
                        (t.s("mp_invite_friends", "Friends online"))
                    }
                    @match &game.friends {
                        None => p class="balatro-invite-friends-empty" {
                            (t.s("mp_invite_friends_loading", "Loading friends\u{2026}"))
                        },
                        Some(friends) if friends.is_empty() => p class="balatro-invite-friends-empty" {
                            (t.s("mp_invite_friends_none", "No mutual follows online right now."))
                        },
                        Some(friends) => ul class="balatro-invite-friends-list" {
                            @for one in friends { (friend(game, t, one)) }
                        },
                    }
                }
                button type="button" class="balatro-dialog-close" data-do=(act(&Msg::InviteClose))
                    aria-label=(use_t("c-ui").of("close", "Close")) { (icon("size-4", X)) }
            }
        }
    }
}

fn notice(t: T, notice: &Notice) -> Html {
    let (kind, words) = match notice {
        Notice::TooLarge => ("error", t.s("cloud_too_large", "Your saves are too large to back up to your account.")),
        Notice::Audio => ("error", t.s("audio_failed", "The sound could not load. Reload the page to try again.")),
        Notice::ImportEmpty => ("error", t.s("import_empty", "No Balatro saves (.jkr files) in that zip.")),
        Notice::ImportFailed => ("error", t.s("import_failed", "That file is not a zip.")),
        Notice::ImportDone => ("success", t.s("import_done", "Saves imported. Reloading\u{2026}")),
        Notice::Link(link) => ("message", link.as_str()),
    };
    html! { p class="balatro-toast surface-overlay" data-kind=(kind) { (words) } }
}

pub fn page(game: &Balatro) -> Html {
    let t = use_t("c-balatro");
    html! {
        main class="balatro-page app-page min-h-dvh bg-app-bg text-app-text" {
            div class="balatro-frame" data-jelly-zone="playfield" {
                // love.js owns it: its element is never made anew.
                canvas data-key="canvas" id="canvas" class="balatro-canvas" tabindex="0"
                    aria-label=(t.s("canvas_label", "Balatro")) {}
                @match game.stage {
                    Stage::Booting(phase, progress) => (boot(t, phase, progress)),
                    Stage::Failed(failure) => (failed(t, failure)),
                    Stage::Running => {},
                }
                @if game.stage == Stage::Running && !game.hint_gone {
                    div class="balatro-hint" data-key="hint" role="status" {
                        (icon("size-4 shrink-0", ROTATE))
                        span { (t.s("rotate_hint", "Turn your phone sideways for a bigger table.")) }
                        button type="button" data-do=(act(&Msg::DismissHint))
                            aria-label=(t.s("rotate_hint_dismiss", "Dismiss")) { (icon("size-4", X)) }
                    }
                }
                @if !matches!(game.stage, Stage::Failed(_)) { (toolbar(game, t)) }
                // The phone keyboard's field (`host::text_input`): it never holds text.
                input class="balatro-text-input" data-key="text" type="text" aria-hidden="true" tabindex="-1"
                    autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" inputmode="text"
                    enterkeyhint="done" data-lpignore="true";
                @if game.inviting() {
                    @if let Some(code) = &game.mp.code { (invite(game, t, code)) }
                }
                div class="balatro-toasts" data-key="toasts" aria-live="polite" {
                    @for (id, one) in &game.notices {
                        div data-key=(id) { (notice(t, one)) }
                    }
                }
            }
        }
    }
}
