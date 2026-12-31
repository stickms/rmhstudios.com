//! The landing page (`app/routes/rmhbox/index.tsx`) and the waiting room (`LobbyView`).

use kit::{Html, html};
use rmhbox_rules::types::{LobbyState, PlayerInfo};

use super::header::{Context, header};
use super::{act, avatar, link, switch};
use crate::app::{App, Modal, Msg, Status};
use crate::icons::icon;

const CARD: &str =
    "flex min-w-0 flex-col gap-3 rounded-app border border-app-border bg-app-surface px-4 py-4 md:px-6 md:py-5";
const PRIMARY: &str = "rounded-app-sm bg-app-accent px-6 py-3 font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover disabled:cursor-not-allowed disabled:opacity-50";

pub fn landing(app: &App) -> Html {
    let t = app.t_r();
    let connected = app.status == Status::Connected;
    let wide = "surface-card flex w-full items-center justify-center gap-2 rounded-app px-4 py-3 font-semibold transition-colors hover:bg-app-surface-hover";
    html! {
        div class="app-page" {
            (header(app, Context::Landing, None))
            main class="mx-auto flex w-full max-w-4xl flex-col gap-4 px-4 pt-4 pb-12 md:gap-6 md:px-8 md:pt-8" {
                div class="grid gap-4 md:grid-cols-2 md:gap-6" {
                    section class=(CARD) {
                        h2 class="text-xl font-semibold" { (t.s("create-lobby", "Create Lobby")) }
                        button type="button" data-do=(act(Msg::Create)) disabled[!connected] class={ "w-full " (PRIMARY) } {
                            (t.s("create-lobby", "Create Lobby"))
                        }
                    }
                    section class=(CARD) {
                        h2 class="text-xl font-semibold" { (t.s("join-lobby", "Join Lobby")) }
                        form data-submit=(act(Msg::Join)) class="flex gap-2" {
                            input id="joinCode" name="joinCode" type="text" maxlength="6" value=(app.join_code)
                                data-input=(act(Msg::JoinInput("$value".into()))) placeholder="ABCDEF"
                                aria-label=(t.s("room-code", "Room code")) autocapitalize="characters" autocomplete="off" spellcheck="false"
                                class="min-w-0 flex-1 rounded-app-sm border border-app-border bg-app-bg px-3 py-3 text-center font-mono text-lg uppercase tracking-widest text-app-text placeholder:text-app-text-dim";
                            button type="submit" disabled[!connected || app.join_code.trim().chars().count() != 6] class=(PRIMARY) {
                                (t.s("join", "Join"))
                            }
                        }
                    }
                }
                section class=(CARD) {
                    div class="flex items-center justify-between gap-3" {
                        h2 class="text-xl font-semibold" { (t.s("public-lobbies", "Public Lobbies")) }
                        button type="button" data-do=(act(Msg::Refresh))
                            class="min-h-11 rounded-app-sm bg-app-surface-hover px-3 py-2 text-sm text-app-text-muted transition-colors hover:text-app-text" {
                            (t.s("refresh", "Refresh"))
                        }
                    }
                    @if app.browse.is_empty() {
                        p class="py-4 text-center text-sm text-app-text-muted" { (t.s("no-public-lobbies", "No public lobbies available. Create one!")) }
                    } @else {
                        ul class="flex flex-col gap-2" {
                            @for lobby in &app.browse {
                                li data-key=(lobby.lobby_id) {
                                    button type="button" data-do=(act(Msg::JoinCode(lobby.lobby_id.clone())))
                                        class="flex w-full items-center justify-between gap-3 rounded-app-sm border border-app-border bg-app-bg px-3 py-3 text-start transition-colors hover:bg-app-surface-hover" {
                                        span class="min-w-0" {
                                            span class="font-mono font-bold" { (lobby.lobby_id) }
                                            span class="ms-3 text-sm text-app-text-muted" { (t.with("host-name", "Host: {{name}}", &[("name", &lobby.host_name)])) }
                                            @if let Some(game) = &lobby.selected_game {
                                                span class="ms-2 text-xs text-app-accent" { "· " (game) }
                                            }
                                        }
                                        span class="shrink-0 text-sm text-app-text-muted" {
                                            (t.count("player-count-of-max", "{{count}}/{{max}} players", "{{count}}/{{max}} players", (lobby.player_count) as i64).replace("{{max}}", &(lobby.max_players).to_string()))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                (link("/rmhbox/minigames", &[wide, " text-app-text hover:text-app-accent"].concat(), html! {
                    (icon("gamepad-2", "h-5 w-5")) (t.s("view-minigames", "View Minigames"))
                }))
                (app.pages.leaderboard_panel(app))
                button type="button" data-do=(act(Msg::Quit)) class={ (wide) " text-app-text-muted hover:text-app-text" } {
                    (icon("log-out", "h-5 w-5")) (t.s("quit", "Quit"))
                }
            }
        }
    }
}

fn players(app: &App, list: &[PlayerInfo], host_id: &str) -> Html {
    let t = &app.t;
    let host = app.is_host();
    let tool = "flex min-h-11 min-w-11 items-center justify-center rounded p-1.5 transition-colors";
    html! {
        ul class="space-y-2" {
            @for player in list {
                li data-key=(player.user_id) class="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-app-sm border border-app-border bg-app-bg px-4 py-3 transition-colors hover:bg-app-surface-hover" {
                    (avatar(player.avatar_url.as_deref(), &player.user_name, "h-9 w-9 text-sm"))
                    div class="flex min-w-[6rem] flex-1 items-center gap-2" {
                        (link(&["/rmhbox/players/", &player.user_id].concat(), "truncate font-medium text-app-text hover:text-app-accent hover:underline", html!((player.user_name))))
                        @if player.user_id == host_id {
                            span class="text-app-warning" {
                                (icon("crown", "h-4 w-4 shrink-0"))
                                span class="sr-only" { (t.s("host", "Host")) }
                            }
                        }
                    }
                    @if player.score > 0.0 {
                        span class="shrink-0 rounded-full bg-app-accent/15 px-2 py-0.5 text-xs font-bold tabular-nums text-app-accent" { (kit::number(player.score)) }
                    }
                    div class="flex shrink-0 items-center gap-2 max-sm:basis-full max-sm:justify-end" {
                        @if host && player.user_id != app.me() {
                            div class="flex gap-1" {
                                @if player.user_id != host_id {
                                    button type="button" data-do=(act(Msg::Transfer(player.user_id.clone()))) class={ (tool) " text-app-warning hover:bg-app-warning-dim" }
                                        aria-label=(t.s("transfer-host", "Transfer host")) title=(t.s("transfer-host", "Transfer host")) {
                                        (icon("arrow-right-left", "h-3.5 w-3.5"))
                                    }
                                }
                                button type="button" data-do=(act(Msg::Kick(player.user_id.clone()))) class={ (tool) " text-app-danger hover:bg-app-danger-dim" }
                                    aria-label=(t.s("kick-player", "Kick player")) title=(t.s("kick-player", "Kick player")) {
                                    (icon("user-minus", "h-3.5 w-3.5 -scale-x-100"))
                                }
                            }
                        }
                        span {
                            @if player.is_connected {
                                (icon("wifi", "h-4 w-4 text-app-success"))
                                span class="sr-only" { (t.s("connected", "Connected")) }
                            } @else {
                                (icon("wifi-off", "h-4 w-4 text-app-danger"))
                                span class="sr-only" { (t.s("disconnected", "Disconnected")) }
                            }
                        }
                        span class={ "rounded-full px-2 py-0.5 text-xs font-semibold " (if player.is_ready { "bg-app-success/20 text-app-success" } else { "bg-app-text-muted/20 text-app-text-muted" }) } {
                            (if player.is_ready { t.s("ready-player-list", "Ready") } else { t.s("not-ready", "Not Ready") })
                        }
                    }
                }
            }
        }
    }
}

fn ready_button(app: &App, is_ready: bool) -> Html {
    let t = &app.t;
    let picked = app.lobby().and_then(|l| l.selected_game.as_ref());
    let name = picked.map(|g| g.display_name.as_str());
    if app.is_host() {
        let can = app.all_ready() && picked.is_some();
        let look = if picked.is_none() {
            "bg-app-surface text-app-text-muted opacity-50 cursor-not-allowed"
        } else if can {
            "bg-app-success text-app-bg hover:brightness-110"
        } else if app.force_primed {
            "bg-app-warning text-app-bg hover:brightness-110"
        } else {
            "bg-app-success text-app-bg opacity-40"
        };
        return html! {
            div class="flex flex-col items-center gap-2" {
                button type="button" data-do=(act(Msg::Start)) disabled[picked.is_none()]
                    class={ "relative flex flex-col items-center rounded-app px-8 py-3 font-bold transition duration-200 " (look) } {
                    span class="flex items-center gap-2 text-lg" { (icon("play", "h-5 w-5")) (t.s("start-game", "Start Game")) }
                    @if let Some(name) = name { span class="mt-0.5 text-xs opacity-80" { (name) } }
                }
                @if picked.is_none() {
                    span class="text-center text-xs text-app-text-muted" { (t.s("pick-a-game-first", "Pick a game first")) }
                } @else if !can {
                    span class="text-center text-xs text-app-text-muted" role="status" {
                        (if app.force_primed {
                            t.s("force-start-prompt", "Not all players are ready. Press again to force start.")
                        } else {
                            t.s("waiting-for-players", "Waiting for all players to ready up…")
                        })
                    }
                }
            }
        };
    }
    let look = if picked.is_none() {
        "bg-app-surface text-app-text-muted opacity-50 cursor-not-allowed"
    } else if is_ready {
        "bg-app-success text-app-bg hover:brightness-110"
    } else {
        "bg-app-accent text-app-accent-fg hover:bg-app-accent-hover"
    };
    html! {
        button type="button" data-do=(act(Msg::Ready)) disabled[picked.is_none()] aria-pressed=(if is_ready { "true" } else { "false" })
            class={ "relative flex flex-col items-center rounded-app px-8 py-3 font-bold transition duration-200 " (look) } {
            span class="text-lg" { (if is_ready { t.s("ready", "✓ Ready!") } else { t.s("ready-up", "Ready Up") }) }
            @if let Some(name) = name {
                span class="mt-0.5 text-xs opacity-80" { (t.with("for-game", "for {{game}}", &[("game", &name)])) }
            } @else {
                span class="mt-0.5 text-xs opacity-60" { (t.s("waiting-for-host", "Waiting for host to pick…")) }
            }
        }
    }
}

fn host_controls(app: &App) -> Html {
    let t = &app.t;
    let Some(lobby) = app.lobby() else { return html!() };
    let s = &lobby.settings;
    let quiet = "flex min-h-11 items-center gap-2 rounded-app-sm bg-app-surface-hover px-4 py-2 text-sm font-semibold text-app-text transition-colors hover:brightness-110";
    let row = "flex items-center justify-between text-sm";
    html! {
        @if app.is_host() {
            div class="flex flex-col gap-3" {
                span class="w-full text-xs font-semibold uppercase tracking-wider text-app-text-muted" { (t.s("host-controls", "Host Controls")) }
                div class="flex flex-wrap justify-center gap-3" {
                    button type="button" data-do=(act(Msg::Open(Modal::Picker))) disabled[lobby.state != LobbyState::Waiting]
                        class="flex min-h-11 items-center gap-2 rounded-app-sm bg-app-accent px-4 py-2 text-sm font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover disabled:cursor-not-allowed disabled:opacity-40" {
                        (icon("gamepad-2", "h-4 w-4")) (t.s("pick-game", "Pick Game"))
                    }
                    @if app.store.settings.as_ref().is_some_and(|s| s.in_lobby) {
                        button type="button" data-do=(act(Msg::Open(Modal::GameSettings))) class=(quiet) {
                            (icon("sliders-horizontal", "h-4 w-4")) (t.s("game-settings", "Game Settings"))
                        }
                    }
                    button type="button" data-do=(act(Msg::LobbySettings)) class=(quiet) aria-expanded=(if app.lobby_settings_open { "true" } else { "false" }) {
                        (icon("settings", "h-4 w-4")) (t.s("lobby-settings", "Lobby Settings"))
                    }
                }
                @if app.lobby_settings_open {
                    div class="mt-2 space-y-3 rounded-app-sm border border-app-border bg-app-bg p-3" {
                        div class=(row) {
                            span class="text-app-text" { (t.s("public-lobby", "Public lobby")) }
                            (switch(s.is_public, Some(Msg::Public), t.s("public-lobby", "Public lobby")))
                        }
                        label class=(row) {
                            span class="text-app-text" { (t.s("max-players", "Max players")) }
                            select data-change=(act(Msg::MaxPlayers("$value".into())))
                                class="min-h-11 w-auto min-w-20 rounded-app-sm border border-app-border bg-app-bg px-2 text-app-text" {
                                @for n in 2..=16u32 {
                                    option value=(n) selected[n == s.max_players] { (n) }
                                }
                            }
                        }
                        div class=(row) {
                            span class="text-app-text" { (t.s("allow-mid-game-join", "Allow mid-game join")) }
                            (switch(s.allow_mid_game_join, Some(Msg::MidGame), t.s("allow-mid-game-join", "Allow mid-game join")))
                        }
                        div class=(row) {
                            span class="text-app-text" { (t.s("allow-spectator-promotion", "Allow spectator promotion")) }
                            (switch(s.allow_spectator_promotion, Some(Msg::AllowPromotion), t.s("allow-spectator-promotion", "Allow spectator promotion")))
                        }
                    }
                }
            }
        }
    }
}

fn chat(app: &App) -> Html {
    let t = &app.t;
    let Some(lobby) = app.lobby() else { return html!() };
    let folded = app.chat_folded;
    html! {
        div class="flex flex-col rounded-app app-glass lg:min-h-0 lg:flex-1" {
            button type="button" data-do=(act(Msg::ChatFold)) aria-expanded=(if folded { "false" } else { "true" })
                class={ "flex min-h-11 shrink-0 items-center justify-between px-3 py-2 lg:hidden " (if folded { "" } else { "border-b border-app-border" }) } {
                span class="flex items-center gap-2 text-sm font-semibold text-app-text" {
                    (icon("message-square", "h-4 w-4")) (t.s("chat", "Chat"))
                    @if folded && !lobby.chat.is_empty() {
                        span class="rounded-full bg-app-accent/20 px-1.5 text-xs text-app-accent" { (lobby.chat.len()) }
                    }
                }
                (icon(if folded { "chevron-up" } else { "chevron-down" }, "h-4 w-4 text-app-text-muted"))
            }
            div class={ "flex min-h-0 flex-1 flex-col max-lg:max-h-64 " (if folded { "hidden lg:flex" } else { "" }) } {
                // Newest first in a column turned over: it stays at the bottom by itself.
                div class="flex flex-1 flex-col-reverse gap-1 overflow-y-auto px-3 py-2" role="log" {
                    @for msg in lobby.chat.iter().rev() {
                        div data-key=(msg.id) class=(if msg.kind == "system" { "text-center" } else { "" }) {
                            @if msg.kind == "system" {
                                span class="text-xs italic text-app-text-muted" { (msg.content) }
                            } @else {
                                p class="text-sm text-app-text" {
                                    span class="font-semibold text-app-accent" { (msg.user_name) } " " (msg.content)
                                }
                            }
                        }
                    }
                }
                form data-submit=(act(Msg::Chat)) class="border-t border-app-border p-2" {
                    div class="flex gap-2" {
                        input type="text" value=(app.chat) data-input=(act(Msg::ChatInput("$value".into()))) maxlength="200"
                            aria-label=(t.s("field-chat-message", "Chat message")) placeholder=(t.s("type-a-message", "Type a message…")) autocomplete="off"
                            class="min-h-11 min-w-0 flex-1 rounded-app-sm bg-app-bg px-3 py-1.5 text-sm text-app-text placeholder:text-app-text-muted outline-none focus:ring-1 focus:ring-app-accent";
                        button type="submit" aria-label=(t.s("send-message", "Send message"))
                            class="flex min-h-11 min-w-11 items-center justify-center rounded-app-sm bg-app-accent p-2 text-app-accent-fg transition-colors hover:bg-app-accent-hover" {
                            (icon("send", "h-4 w-4"))
                        }
                    }
                    @if app.chat.chars().count() > 150 {
                        p class="mt-1 text-end text-xs text-app-text-muted" { (app.chat.chars().count()) "/200" }
                    }
                }
            }
        }
    }
}

pub fn waiting_room(app: &App) -> Html {
    let t = &app.t;
    let Some(lobby) = app.lobby() else { return html!() };
    let mine = lobby.players.iter().find(|p| p.user_id == lobby.my_user_id);
    let tool = "flex min-h-11 min-w-11 items-center justify-center rounded-app-sm p-2 transition-colors";
    let code = lobby.lobby_id.chars().map(String::from).collect::<Vec<_>>().join(" ");
    html! {
        div class="mx-auto flex w-full max-w-4xl flex-col p-4 lg:p-6" {
            div class="flex shrink-0 items-center justify-center pb-2" {
                div class="flex items-center gap-1 rounded-app app-glass px-3 py-4 sm:gap-3 sm:px-6" {
                    button type="button" data-do=(act(Msg::Leave)) class={ (tool) " text-app-danger hover:bg-app-danger/15" }
                        aria-label=(t.s("leave-lobby", "Leave lobby")) title=(t.s("leave-lobby", "Leave lobby")) {
                        (icon("log-out", "h-5 w-5 -scale-x-100"))
                    }
                    span class="wash-ring select-all font-mono text-2xl font-bold tracking-[0.2em] text-app-text sm:text-4xl sm:tracking-[0.3em]"
                        aria-label=(t.with("room-code-label", "Room code: {{code}}", &[("code", &code)])) {
                        (lobby.lobby_id)
                    }
                    button type="button" data-do=(act(Msg::CopyCode)) class={ (tool) " text-app-text-muted hover:bg-app-surface-hover hover:text-app-accent" }
                        aria-label=(if app.copied == 1 { t.s("copied", "Copied") } else { t.s("copy-room-code", "Copy room code") }) {
                        @if app.copied == 1 { (icon("check", "h-5 w-5 text-app-success")) } @else { (icon("copy", "h-5 w-5")) }
                    }
                    button type="button" data-do=(act(Msg::CopyLink)) class={ (tool) " text-app-text-muted hover:bg-app-surface-hover hover:text-app-accent" }
                        aria-label=(if app.copied == 2 { t.s("copied", "Copied") } else { t.s("copy-invite-link", "Copy invite link") })
                        title=(t.s("copy-invite-link", "Copy invite link")) {
                        @if app.copied == 2 { (icon("check", "h-5 w-5 text-app-success")) } @else { (icon("link-2", "h-5 w-5")) }
                    }
                }
            }
            div class="mt-4 flex flex-col gap-4 lg:grid lg:min-h-0 lg:flex-1 lg:grid-cols-[1fr_300px]" {
                div class="flex flex-col rounded-app app-glass lg:min-h-0" {
                    div class="p-4 lg:min-h-0 lg:flex-1 lg:overflow-y-auto" { (players(app, &lobby.players, &lobby.host_user_id)) }
                    div class="shrink-0 space-y-3 border-t border-app-border p-4 pb-[calc(1rem+var(--safe-bottom))]" {
                        div class="flex justify-center" { (ready_button(app, mine.is_some_and(|p| p.is_ready))) }
                        (host_controls(app))
                        @if !app.is_host() && app.store.settings.as_ref().is_some_and(|s| s.in_lobby) {
                            div class="flex justify-center" {
                                button type="button" data-do=(act(Msg::Open(Modal::GameSettings)))
                                    class="flex min-h-11 items-center gap-2 rounded-app-sm bg-app-surface-hover px-4 py-2 text-sm font-semibold text-app-text transition-colors hover:brightness-110" {
                                    (icon("sliders-horizontal", "h-4 w-4")) (t.s("view-game-settings", "View Game Settings"))
                                }
                            }
                        }
                    }
                }
                (chat(app))
            }
        }
    }
}
