//! Who is here (`MemberList`), with its status menu and the ban it asks about.

use kit::{Cx, Html, html, use_t};
use serde::{Deserialize, Serialize};

use super::super::Msg as App;
use super::super::icons::icon;
use super::{Field, Msg, RoomUi, Sheet, act};
use crate::engine::types::{Member, Room};

#[derive(Default)]
pub struct State {
    /// The status menu, and where its corner is.
    pub menu: bool,
    at: (f64, f64),
}

#[derive(Serialize, Deserialize)]
pub enum Act {
    Menu,
    Status(String),
    Kick(String),
    Transfer(String),
    Lead(String),
    AskBan(String),
    Ban,
    Unban(String),
}

fn on(act_: Act) -> String {
    act(Msg::Members(act_))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Target<'a> {
    target_user_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'a str>,
}

pub fn target(cx: &mut Cx<App>, event: &str, user: &str) {
    cx.emit(event, &Target { target_user_id: user, reason: None });
}

pub fn update(ui: &mut RoomUi, cx: &mut Cx<App>, what: Act) {
    match what {
        Act::Menu => {
            ui.members.menu = !ui.members.menu;
            if ui.members.menu {
                let at = super::super::bridge::call("corner", &["#tube-status"]);
                let mut parts = at.split('|').map(|n| n.parse().unwrap_or(0.0));
                ui.members.at = (parts.next().unwrap_or(0.0), parts.next().unwrap_or(0.0));
            }
        }
        Act::Status(status) => {
            RoomUi::set_status(cx, &status);
            ui.members.menu = false;
        }
        Act::Kick(user) => target(cx, "rmhtube:room:kick", &user),
        Act::Transfer(user) => target(cx, "rmhtube:room:transfer_host", &user),
        Act::Lead(user) => target(cx, "rmhtube:room:set_leader", &user),
        Act::AskBan(user) => {
            let found = ui.room.as_ref().and_then(|r| r.members.iter().find(|m| m.user_id == user));
            if let Some(name) = found.map(|m| m.user_name.clone()) {
                ui.sheet = Some(Sheet::Ban { user, name, reason: String::new() });
            }
        }
        Act::Ban => {
            if let Some(Sheet::Ban { user, reason, .. }) = &ui.sheet {
                let reason = Some(reason.as_str()).filter(|r| !r.is_empty());
                cx.emit("rmhtube:room:ban", &Target { target_user_id: user, reason });
                ui.sheet = None;
            }
        }
        Act::Unban(user) => target(cx, "rmhtube:room:unban", &user),
    }
}

/// Host first, then leader; here before away; then by name.
fn sorted(room: &Room) -> Vec<&Member> {
    let mut members: Vec<&Member> = room.members.iter().collect();
    members.sort_by_key(|m| {
        let rank = if m.is_host {
            0
        } else if m.is_leader {
            1
        } else {
            2
        };
        (rank, !m.is_connected, m.user_name.to_lowercase())
    });
    members
}

fn status_word(status: &str) -> &'static str {
    let t = use_t("c-rmhtube");
    match status {
        "afk" => t.s("status-afk", "AFK"),
        "brb" => t.s("status-brb", "BRB"),
        _ => t.s("status-watching", "Watching"),
    }
}

fn status_icon(status: &str) -> &'static str {
    match status {
        "afk" => "coffee",
        "brb" => "clock",
        _ => "eye",
    }
}

const BADGE: &str = "inline-flex items-center gap-0.5 rounded-app-sm px-1 py-0.5 text-xs font-semibold leading-none";

fn member(room: &Room, member: &Member) -> Html {
    let t = use_t("c-rmhtube");
    let me = member.user_id == room.my_user_id;
    let (host, leader) = (room.is_host(), room.is_leader());
    let make_leader = (host || leader) && !me && !member.is_leader && member.is_connected;
    let wants = room.control_requests.contains(&member.user_id) && !member.is_leader;
    let controls = host && !me;
    let initial: String = member.user_name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let button = "rounded-app-sm p-1 transition-colors text-app-text-dim";
    let id = &member.user_id;
    html! {
        div data-key=(id) class={ "flex items-center gap-2 p-2 rounded-app-sm transition-colors hover:bg-app-surface-hover " (if member.is_connected { "" } else { "opacity-50" }) } {
            @if let Some(avatar) = member.avatar_url.as_deref().filter(|a| !a.is_empty()) {
                img src=(avatar) alt="" class="shrink-0 w-8 h-8 rounded-full object-cover" data-fallback="/images/social/default_avatar.png";
            } @else {
                div class="shrink-0 w-8 h-8 rounded-full bg-app-surface-active flex items-center justify-center text-xs font-bold text-app-text-muted" { (initial) }
            }
            div class="flex-1 min-w-0" {
                div class="flex items-center gap-1.5 flex-wrap" {
                    span class={ "text-sm font-medium truncate " (if member.is_host { "text-app-accent" } else { "text-app-text" }) } { (member.user_name) }
                    @if member.is_host { span class={ (BADGE) " bg-app-warning/20 text-app-warning" } { (icon("crown", "h-2.5 w-2.5")) (t.s("role-host", "Host")) } }
                    @if member.is_leader { span class={ (BADGE) " bg-app-info/20 text-app-info" } { (icon("star", "h-2.5 w-2.5")) (t.s("role-leader", "Leader")) } }
                    @if me { span class="text-xs text-app-text-dim" { (t.s("you-label", "(you)")) } }
                    @if wants { span class="rounded-full bg-app-info-dim px-1.5 py-0.5 text-xs font-semibold text-app-info" { (t.s("wants-control", "Wants control")) } }
                }
                @if member.status == "afk" || member.status == "brb" {
                    div class="mt-0.5" {
                        span class={ (BADGE) " " (if member.status == "afk" { "bg-app-warning-dim text-app-warning" } else { "bg-app-info-dim text-app-info" }) } {
                            (icon(status_icon(&member.status), "h-2.5 w-2.5")) (status_word(&member.status))
                        }
                    }
                }
            }
            div class="shrink-0" {
                @if member.is_connected { (icon("wifi", "h-3.5 w-3.5 text-app-success")) } @else { (icon("wifi-off", "h-3.5 w-3.5 text-app-danger")) }
            }
            @if controls || make_leader {
                div class="shrink-0 flex gap-1" {
                    @if controls {
                        button type="button" data-do=(on(Act::Transfer(id.clone()))) class={ (button) " hover:text-app-warning hover:bg-app-warning-dim" }
                            title=(t.s("transfer-host", "Transfer host")) aria-label=(t.s("transfer-host", "Transfer host")) { (icon("arrow-right-left", "h-3 w-3")) }
                    }
                    @if make_leader {
                        button type="button" data-do=(on(Act::Lead(id.clone()))) class={ "rounded-app-sm p-1 transition-colors hover:text-app-info hover:bg-app-info-dim " (if wants { "text-app-info bg-app-info-dim" } else { "text-app-text-dim" }) }
                            title=(t.s("make-leader", "Make leader")) aria-label=(t.with("make-leader-named", "Make {{name}} the leader", &[("name", &member.user_name)])) { (icon("star", "h-3 w-3")) }
                    }
                    @if controls {
                        button type="button" data-do=(on(Act::Kick(id.clone()))) class={ (button) " hover:text-app-danger hover:bg-app-danger-dim" }
                            title=(t.s("kick", "Kick")) aria-label=(t.s("kick", "Kick")) { (icon("user-x", "h-3 w-3")) }
                        button type="button" data-do=(on(Act::AskBan(id.clone()))) class={ (button) " hover:text-app-danger hover:bg-app-danger-dim" }
                            title=(t.s("ban", "Ban")) aria-label=(t.s("ban", "Ban")) { (icon("ban", "h-3 w-3")) }
                    }
                }
            }
        }
    }
}

pub fn view(ui: &RoomUi, room: &Room) -> Html {
    let t = use_t("c-rmhtube");
    let mine = room.me().map(|m| m.status.as_str());
    let (top, right) = ui.members.at;
    html! {
        div class="flex flex-col h-full" {
            div class="px-3 py-2 border-b border-app-border flex items-center justify-between" {
                h3 class="text-sm font-semibold text-app-text-muted" { (t.count("members-header", "Members ({{count}})", "Members ({{count}})", room.members.len() as i64)) }
                div class="flex items-center gap-1.5" {
                    @if room.is_host() && !room.is_leader() {
                        button data-key="take" type="button" data-do=(on(Act::Lead(room.my_user_id.clone())))
                            class="flex items-center gap-1 rounded-app-sm px-2 py-1 text-xs font-medium transition-colors text-app-info hover:bg-app-info-dim" {
                            (icon("star", "h-3 w-3")) (t.s("take-control", "Take control"))
                        }
                    }
                    @if let Some(mine) = mine {
                        div data-key="status" data-menu="status" {
                            button id="tube-status" type="button" data-do=(on(Act::Menu)) title=(t.s("change-your-status", "Change your status")) aria-expanded=(ui.members.menu.to_string())
                                class="flex items-center gap-1 rounded-app-sm px-1.5 py-0.5 text-xs font-medium transition-colors text-app-text-dim hover:text-app-text hover:bg-app-surface-hover" {
                                (icon(status_icon(mine), "h-3 w-3"))
                                @if mine == "watching" { (status_word(mine)) } @else { (mine.to_uppercase()) }
                            }
                            @if ui.members.menu {
                                div data-motion="pop" data-state="open" class="fixed z-50 min-w-27.5 origin-top-right rounded-app-sm app-glass py-1"
                                    style={ "top:" (kit::js::short(top)) "px;right:" (kit::js::short(right)) "px" } {
                                    @for (value, tone) in [("watching", "h-3 w-3 text-app-success"), ("afk", "h-3 w-3 text-app-warning"), ("brb", "h-3 w-3 text-app-info")] {
                                        button type="button" data-do=(on(Act::Status(value.to_owned())))
                                            class={ "flex w-full items-center gap-2 px-3 py-1.5 text-xs transition-colors hover:bg-app-surface-hover " (if value == mine { "text-app-accent font-semibold" } else { "text-app-text" }) } {
                                            (icon(status_icon(value), tone)) (status_word(value))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div class="flex-1 overflow-y-auto p-2 space-y-1" {
                @for one in sorted(room) { (member(room, one)) }
            }
        }
    }
}

pub fn ban_dialog(name: &str, reason: &str) -> Html {
    let t = use_t("c-rmhtube");
    let title = t.with("ban-dialog-title", "Ban {{name}}?", &[("name", &name)]).into_owned();
    html! {
        div class="fixed inset-0 z-50 app-scrim" data-do=(act(Msg::Close)) {}
        div class="fixed inset-0 z-50 flex items-center justify-center pointer-events-none" {
            div role="dialog" aria-modal="true" aria-label=(title) class="pointer-events-auto w-80 rounded-app-sm app-glass p-4" {
                h4 class="text-sm font-semibold text-app-text mb-2" { (title) }
                p class="text-xs text-app-text-muted mb-3" { (t.s("ban-dialog-description", "This will remove them from the room and prevent them from rejoining.")) }
                input aria-label=(t.s("field-remove-reason", "Reason for removing this member")) type="text" value=(reason)
                    data-input=(act(Msg::Field(Field::BanReason, "$value".into()))) placeholder=(t.s("ban-reason-placeholder", "Reason (optional)"))
                    class="w-full rounded-app-sm border border-app-border bg-app-bg px-2 py-1.5 text-xs text-app-text placeholder:text-app-text-dim focus:outline-none focus:border-app-accent mb-3";
                div class="flex justify-end gap-2" {
                    button type="button" data-do=(act(Msg::Close)) class="rounded-app-sm px-3 py-1.5 text-xs font-medium text-app-text-muted hover:bg-app-surface-hover transition-colors" { (t.s("cancel", "Cancel")) }
                    button type="button" data-do=(on(Act::Ban)) class="rounded-app-sm px-3 py-1.5 text-xs font-medium bg-app-danger text-app-bg hover:opacity-90 transition-opacity" { (t.s("ban-confirm", "Ban")) }
                }
            }
        }
    }
}
