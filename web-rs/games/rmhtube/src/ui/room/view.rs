//! The room's page (`RmhTubeRoomPage`): the bar, the two layouts, and what lies over them.

use kit::{Html, html, use_t};

use super::super::icons::icon;
use super::super::{Stage, Status};
use super::{Msg, Panel, RoomUi, Sheet, Tab, act, chat, controls, members, panels, party_slot, queue};
use crate::engine::types::Room;

const ICON_BUTTON: &str =
    "rounded-app-sm p-2 transition-colors text-app-text-muted hover:text-app-text hover:bg-app-surface-hover";

/// `RmhTubeHeader` with a room's code.
fn header(ui: &RoomUi, app_: &Stage, host: bool) -> Html {
    let t = use_t("c-rmhtube");
    let shared = use_t("shared");
    let (tone, label) = match app_.status {
        Status::Idle => ("text-app-text-dim", shared.s("not-connected", "Not connected")),
        Status::Connecting => ("text-app-warning", shared.s("connecting", "Connecting…")),
        Status::Connected => ("text-app-success", shared.s("connected", "Connected")),
        Status::Reconnecting => ("text-app-warning", shared.s("reconnecting", "Reconnecting…")),
    };
    let report = use_t("tube-room-reports").s("report-room", "Report this room");
    let leave = t.s("leave", "Leave");
    html! {
        header data-liquid-surface="true" class="grid h-16 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 px-3 sm:px-4 " {
            div class="flex min-w-0 items-center gap-2" {
                button type="button" data-do=(act(Msg::Leave)) class="flex items-center gap-1.5 text-sm font-medium text-app-text-muted transition-colors hover:text-app-text" {
                    (icon("arrow-left", "h-4 w-4 shrink-0 rtl-flip"))
                    span class="hidden truncate xs:inline" { (leave) }
                    span class="sr-only xs:hidden" { (leave) }
                }
            }
            h1 class="hidden truncate px-2 text-lg font-bold tracking-tight sm:block" style="font-family:var(--app-font-display)" { "RMH Tube" }
            div class="flex min-w-0 items-center justify-end gap-2" {
                // A member alone reaches this page; a room of one's own has nothing to report.
                @if ui.room.is_some() && !host {
                    button type="button" data-do=(act(Msg::Open(Panel::Report))) class=(ICON_BUTTON) title=(report) aria-label=(report) {
                        (icon("flag", "h-5 w-5"))
                    }
                }
                button type="button" data-do=(act(Msg::CopyCode)) title=(shared.s("copy-room-code", "Copy room code"))
                    class="flex items-center gap-1.5 rounded-app-sm bg-app-surface px-2 py-1 font-mono text-sm font-bold tracking-widest text-app-text transition-colors hover:bg-app-surface-hover" {
                    span class="truncate" { (ui.code) }
                    (icon("copy", "h-3 w-3 shrink-0 opacity-60"))
                }
                span class={ "shrink-0 " (tone) } title=(label) role="img" aria-label=(label) { (icon("circle", "h-3 w-3 fill-current")) }
            }
        }
    }
}

fn joining(ui: &RoomUi, app_: &Stage) -> Html {
    let t = use_t("c-rmhtube");
    html! {
        div data-key="joining" class={ "app-viewport " (density(app_)) } {
            div class="border-b border-app-border" { (header(ui, app_, false)) }
            div class="flex-1 min-h-0 overflow-hidden" {
                div class={ "h-full " (if ui.wide { "grid grid-cols-[1fr_320px]" } else { "" }) } {
                    div class={ "min-h-0 " (if ui.wide { "border-r border-app-border p-4 pb-2" } else { "p-3 pb-0" }) } {
                        div class="relative flex aspect-video w-full items-center justify-center overflow-hidden rounded-app bg-app-surface" {
                            p role="status" class="text-app-text-muted" {
                                (if app_.status == Status::Connecting { t.s("connecting", "Connecting...") } else { t.s("joining-room", "Joining room...") })
                            }
                        }
                    }
                    @if ui.wide {
                        div aria-hidden="true" class="flex min-h-0 flex-col" {
                            div class="h-24 shrink-0 border-b border-app-border" {}
                            div class="flex-1" {}
                            div class="h-10 shrink-0 border-t border-app-border" {}
                        }
                    }
                }
            }
        }
    }
}

fn density(app_: &Stage) -> &'static str {
    match app_.own.layout_density.as_str() {
        "compact" => "app-compact",
        "spacious" => "app-spacious",
        _ => "",
    }
}

fn side(ui: &RoomUi, app_: &Stage, room: &Room, members_class: &str) -> Html {
    html! {
        div data-key="members" class={ "shrink-0 overflow-hidden border-b border-app-border " (members_class) } { (members::view(ui, room)) }
        div data-key="chat" class="flex-1 min-h-0 overflow-hidden" { (chat::view(ui, app_, room)) }
        div data-key="reactions" class="shrink-0 border-t border-app-border py-1" { (controls::reactions(ui, room)) }
    }
}

fn page(ui: &RoomUi, app_: &Stage, room: &Room, now: f64) -> Html {
    let t = use_t("c-rmhtube");
    let theater = app_.own.theater_mode;
    let host = room.is_host();
    let player = html! {
        (controls::player(ui, app_, room))
        (party_slot::overlay(&ui.party))
    };
    let ban = t.s("ban-list", "Ban List");
    let invite = t.s("create-invite", "Create Invite");
    let settings = t.s("settings", "Settings");
    html! {
        div data-key="room" class={ "app-viewport " (density(app_)) " " (if theater { "rmhtube-theater-mode" } else { "" }) } {
            div class="flex items-center border-b border-app-border" {
                div class="flex-1" { (header(ui, app_, host)) }
                div class="pr-3 flex items-center gap-2" {
                    @if host {
                        button data-key="ban" type="button" data-do=(act(Msg::Open(Panel::BanList))) class=(ICON_BUTTON) title=(ban) aria-label=(ban) { (icon("ban", "h-5 w-5")) }
                        button data-key="invite" type="button" data-do=(act(Msg::Open(Panel::Invite))) class=(ICON_BUTTON) title=(invite) aria-label=(invite) { (icon("link-2", "h-5 w-5")) }
                    }
                    (party_slot::launcher(&ui.party, room))
                    button data-key="settings" type="button" data-do=(act(Msg::Open(Panel::Settings))) class=(ICON_BUTTON) title=(settings) aria-label=(settings) { (icon("settings", "h-5 w-5")) }
                }
            }
            div class="flex-1 min-h-0 overflow-hidden" {
                @if ui.wide {
                    div data-key="wide" class={ "grid h-full " (if theater { "grid-cols-1" } else { "grid-cols-[1fr_320px]" }) } {
                        div data-key="left" class={ "flex flex-col min-h-0 overflow-hidden " (if theater { "" } else { "border-r border-app-border" }) } {
                            div data-key="video" class={ "relative shrink-0 p-4 pb-2 *:max-h-full rmhtube-video-container " (if theater { "max-h-[85%]" } else { "max-h-[70%]" }) } { (player) }
                            div data-key="controls" class="shrink-0" { (controls::bar(ui, app_, room, now)) }
                            div data-key="votes" class="shrink-0" { (controls::vote_skip(room)) }
                            div data-key="queue" class="flex-1 min-h-0 overflow-hidden" { (queue::view(ui, app_, room)) }
                        }
                        @if !theater {
                            div data-key="right" class="flex flex-col min-h-0 overflow-hidden" { (side(ui, app_, room, "max-h-60")) }
                        } @else {
                            button data-key="toggle" type="button" data-do=(act(Msg::Sidebar))
                                class="fixed right-4 top-20 z-40 rounded-app-sm app-glass px-3 py-1.5 text-xs font-medium transition-colors text-app-text-muted hover:text-app-text" {
                                (if ui.sidebar { t.s("hide-chat", "Hide Chat") } else { t.s("show-chat", "Show Chat") })
                            }
                            div data-key="drawer" class={ "rmhtube-sidebar " (if ui.sidebar { "rmhtube-sidebar-open" } else { "" }) } {
                                div class="flex flex-col h-full" { (side(ui, app_, room, "max-h-48")) }
                            }
                        }
                    }
                } @else {
                    div data-key="narrow" class="flex flex-col h-full min-h-0" {
                        div data-key="video" class="relative shrink-0 p-3 pb-0" { (player) }
                        div data-key="controls" class="shrink-0" { (controls::bar(ui, app_, room, now)) }
                        div data-key="votes" class="shrink-0" { (controls::vote_skip(room)) }
                        div data-key="tabs" class="shrink-0 flex border-b border-app-border" {
                            @for tab in [Tab::Queue, Tab::Chat, Tab::Members] {
                                button type="button" data-do=(act(Msg::Tab(tab))) aria-pressed=((ui.tab == tab).to_string())
                                    class={ "flex-1 py-2.5 text-sm font-medium transition-colors " (if ui.tab == tab { "text-app-accent border-b-2 border-app-accent" } else { "text-app-text-muted" }) } {
                                    @match tab {
                                        Tab::Queue => (t.count("queue-count", "Queue ({{count}})", "Queue ({{count}})", room.queue.len() as i64)),
                                        Tab::Chat => (t.s("chat", "Chat")),
                                        Tab::Members => (t.count("members-count", "Members ({{count}})", "Members ({{count}})", room.members.len() as i64)),
                                    }
                                }
                            }
                        }
                        div data-key="body" class="flex-1 min-h-0 overflow-hidden" {
                            @match ui.tab {
                                Tab::Queue => div data-key="q" class="h-full" { (queue::view(ui, app_, room)) },
                                Tab::Chat => div data-key="c" class="h-full" { (chat::view(ui, app_, room)) },
                                Tab::Members => div data-key="m" class="h-full" { (members::view(ui, room)) },
                            }
                        }
                    }
                }
            }
        }
    }
}

/// `PeerWaitOverlay`: the room holds for somebody.
fn waiting(ui: &RoomUi, now: f64) -> Html {
    let Some(waiting) = &ui.waiting else { return html! {} };
    let t = use_t("shared");
    let names: Vec<String> = waiting.peers.iter().map(|p| p.name.clone()).collect();
    let who = super::super::bridge::list(&names);
    let remaining = ((waiting.kick_at - now) / 1000.0).ceil().max(0.0);
    let percent = kit::js::short((remaining / 15.0 * 100.0).min(100.0));
    html! {
        div role="alertdialog" aria-modal="true" aria-labelledby="peer-wait-title" class="app-overlay fixed inset-0 z-90 flex items-center justify-center p-6"
            style="background:var(--app-scrim, rgb(0 0 0 / 0.72))" {
            div class="app-modal flex w-full max-w-sm flex-col items-center gap-4 p-6 text-center" tabindex="0"
                style="background:var(--app-surface, #27282c);color:var(--app-text, #e8e8ec);border:1px solid var(--app-border, #3a3b42);border-radius:var(--app-radius, 12px);box-shadow:var(--app-shadow, 0 4px 24px rgb(0 0 0 / 0.3))" {
                (icon("wifi-off", "h-8 w-8 text-app-warning"))
                div class="space-y-1" {
                    h2 id="peer-wait-title" class="text-base font-semibold" { (t.s("game-paused", "Game paused")) }
                    p class="text-sm" style="color:var(--app-text-muted, #9a9ba4)" { (t.with("waiting-for-peer", "Waiting for {{name}} to reconnect…", &[("name", &who)])) }
                }
                div class="flex w-full flex-col items-center gap-2" {
                    div class="h-1.5 w-full overflow-hidden rounded-full" style="background:var(--app-surface-active, #3a3b42)" {
                        div class="h-full rounded-full transition-[width] duration-250 ease-linear " style={ "width:" (percent) "%;background:var(--app-warning, #d9c36e)" } {}
                    }
                    p class="text-xs tabular-nums" style="color:var(--app-text-dim, #6a6b74)" {
                        @if remaining > 0.0 {
                            (t.with("resuming-in", "Continuing without them in {{seconds}}s", &[("seconds", &remaining)]))
                        } @else {
                            (t.s("resuming-now", "Continuing…"))
                        }
                    }
                }
            }
        }
    }
}

pub fn view(ui: &RoomUi, app_: &Stage) -> Html {
    let now = app_.clock;
    let room = ui.room.as_ref();
    html! {
        @match room {
            Some(room) => (page(ui, app_, room, now)),
            None => (joining(ui, app_)),
        }
        @if let Some(room) = room {
            @if ui.sheet.is_some() {
                div data-key="sheet" { (panels::sheet(ui, app_, room)) }
            }
            @if !app_.own.has_seen_tour && !matches!(ui.sheet, Some(Sheet::Shortcuts)) {
                div data-key="tour" { (panels::tour(ui)) }
            }
        }
        (waiting(ui, now))
        // The page's own side speaks through this.
        input type="hidden" id="tube-port" data-input=(act(Msg::Port("$value".into())));
    }
}
