//! The room before a race, and the list of open rooms.

use kit::{Html, act, html};

use super::parts::{GHOST, PLAIN, avatar, icon, legend, overlay, rules, t};
use super::{Laundry, Msg};
use crate::engine::protocol::{Lobby, Player};

/// A race of one is none.
const LEAST: usize = 2;

pub fn view(game: &Laundry, lobby: &Lobby) -> Html {
    let t = t();
    let myself = game.self_id.as_deref();
    let host = myself == Some(lobby.host_socket_id.as_str());
    let ready = lobby.players.iter().any(|p| Some(p.socket_id.as_str()) == myself && p.ready);
    let all_ready = lobby.players.iter().all(|p| p.is_host || p.ready);
    let enough = lobby.players.len() >= LEAST;
    let counting = game.countdown.is_some();
    overlay(
        "lobby",
        "bg-black/60",
        html! {
            div class="mx-auto grid min-h-full w-full content-center max-w-3xl gap-3 p-3 sm:p-6" {
                div class="ls-panel-strong space-y-4 p-4 sm:p-6" {
                    header class="flex flex-wrap items-center justify-between gap-3" {
                        div {
                            p class="ls-muted text-[11px] font-semibold uppercase tracking-widest" { (t.s("room-code", "Room code")) }
                            div class="flex items-center gap-2" {
                                span class="ls-numeric text-2xl font-black tracking-[0.3em]" { (lobby.code) }
                                (GHOST.size("icon").label(t.s("copy-code", "Copy room code"))
                                    .does(act(&Msg::CopyCode), icon("copy", "size-4", None)))
                                (GHOST.size("icon").label(t.s("copy-invite-link", "Copy invite link"))
                                    .does(act(&Msg::CopyLink), icon(if game.link_copied > 0 { "check" } else { "link" }, "size-4", None)))
                            }
                        }
                        (GHOST.does(act(&Msg::Leave), html! {
                            (icon("log-out", "size-4 rtl:-scale-x-100", None)) (t.s("leave-lobby", "Leave"))
                        }))
                    }
                    @if let Some(seconds) = game.countdown {
                        p class="ls-accent text-center text-4xl font-black" role="status" aria-live="assertive" { (seconds) }
                    }
                    ul class="space-y-1.5" { @for player in &lobby.players { (seat(player, myself, host)) } }
                    (rules((lobby.duration_sec, lobby.difficulty), !host, |s| act(&Msg::RoomSeconds(s)), |d| act(&Msg::RoomPace(d))))
                    (legend(true))
                    @if let Some(error) = &game.error {
                        p class="text-center text-xs text-[var(--ls-danger)]" role="alert" { (refusal(error)) }
                    }
                    @if host {
                        div class="space-y-2" {
                            (PLAIN.size("lg").class("w-full").off(!enough || !all_ready || counting).does(act(&Msg::Start), html! {
                                (icon("play", "size-4", None)) (t.s("start-race", "Start race"))
                            }))
                            @if !enough {
                                p class="ls-muted text-center text-xs" { (t.s("waiting-for-players", "Share the code — a race needs at least two people.")) }
                            } @else if !all_ready {
                                p class="ls-muted text-center text-xs" { (t.s("waiting-for-ready", "Waiting for everyone to ready up.")) }
                            }
                            (GHOST.class("w-full").does(act(&Msg::Public(!lobby.is_public)), html! {
                                @if lobby.is_public { (t.s("make-private", "Make private")) } @else { (t.s("make-public", "Make public")) }
                            }))
                        }
                    } @else {
                        (PLAIN.size("lg").class("w-full").off(counting).does(act(&Msg::Ready(!ready)), html! {
                            (icon("check", "size-4", None))
                            @if ready { (t.s("cancel-ready", "Not ready")) } @else { (t.s("ready-up", "Ready up")) }
                        }))
                    }
                }
            }
        },
    )
}

fn seat(player: &Player, myself: Option<&str>, host: bool) -> Html {
    let t = t();
    html! {
        li data-key=(player.socket_id) class="flex items-center gap-2 rounded-md bg-white/[0.04] px-2.5 py-2 text-sm" {
            (avatar(player.avatar_url.as_deref()))
            span class="min-w-0 flex-1 truncate font-semibold" {
                (player.name)
                @if Some(player.socket_id.as_str()) == myself {
                    span class="ls-muted ms-1 text-xs" { (t.s("you-suffix", "(you)")) }
                }
            }
            @if player.is_host {
                (icon("crown", "size-4 shrink-0 text-[var(--ls-warn)]", Some(t.s("host", "Host"))))
            } @else if player.ready {
                (icon("check", "size-4 shrink-0 text-[var(--ls-accent)]", Some(t.s("ready", "Ready"))))
            } @else {
                span class="ls-muted shrink-0 text-[11px]" { (t.s("not-ready", "Not ready")) }
            }
            @if host && !player.is_host {
                (GHOST.size("icon").label(&t.with("kick-player", "Remove {{name}}", &[("name", &player.name)]))
                    .does(act(&Msg::Kick(player.socket_id.clone())), icon("user-x", "size-4", None)))
            }
        }
    }
}

pub fn browse(game: &Laundry) -> Html {
    let t = t();
    overlay(
        "browse",
        "bg-black/60",
        html! {
            div class="mx-auto flex min-h-full w-full flex-col justify-center max-w-2xl p-3 sm:p-6" {
                div class="ls-panel-strong space-y-3 p-4 sm:p-6" {
                    header class="flex items-center justify-between gap-2" {
                        h2 class="text-lg font-black" { (t.s("open-lobbies", "Open lobbies")) }
                        div class="flex gap-1" {
                            (GHOST.size("icon").label(t.s("refresh", "Refresh")).does(act(&Msg::Refresh), icon("refresh", "size-4", None)))
                            (GHOST.does(act(&Msg::Back), html! { (t.s("back", "Back")) }))
                        }
                    }
                    @if game.lobbies.is_empty() {
                        p class="ls-muted py-6 text-center text-sm" {
                            @if game.browsing { (t.s("loading", "Loading…")) } @else {
                                (t.s("no-open-lobbies", "Nobody is waiting right now. Create one and share the code."))
                            }
                        }
                    } @else {
                        ul class="space-y-1.5 arrive" {
                            @for room in &game.lobbies {
                                li data-key=(room.code) {
                                    button type="button" data-do=(act(&Msg::Join(room.code.clone())))
                                        class="flex w-full items-center gap-3 rounded-md bg-white/[0.04] px-3 py-2 text-start text-sm transition hover:bg-white/[0.09] pointer-coarse:min-h-11" {
                                        span class="ls-numeric font-black tracking-[0.2em]" { (room.code) }
                                        span class="min-w-0 flex-1 truncate" { (room.host_name) }
                                        span class="ls-muted text-xs" { (room.player_count) "/" (room.max_players) }
                                        span class="ls-muted text-xs" { (room.duration_sec) "s" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    )
}

/// The hub refuses with a word that never changes; the page has the reader's language.
pub fn refusal(code: &str) -> &'static str {
    let t = t();
    match code {
        "lobby-full" => t.s("error-lobby-full", "That lobby is full."),
        "lobby-not-found" => t.s("error-lobby-not-found", "No lobby with that code."),
        "match-in-progress" => t.s("error-match-in-progress", "That race has already started."),
        "need-more-players" => t.s("error-need-more-players", "A race needs at least two players."),
        "not-everyone-ready" => t.s("error-not-ready", "Not everyone has readied up."),
        "sign-in-required" => t.s("error-sign-in", "Sign in to race."),
        "rate-limited" => t.s("error-rate-limited", "Slow down a moment."),
        "kicked" => t.s("error-kicked", "The host removed you from the lobby."),
        "invalid-ticket" => t.s("error-invalid-ticket", "That party invite has expired."),
        "lobby-capacity" => t.s("error-lobby-capacity", "The server is full. Try again shortly."),
        _ => t.s("error-generic", "Something went wrong."),
    }
}
