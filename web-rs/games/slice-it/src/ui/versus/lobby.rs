//! The lobby (`MultiplayerLobby.tsx`): outside a room, and in one.

use std::fmt::Display;

use kit::{Html, html, use_t};

use super::parts::{self as p, DEFAULT, GHOST, button, fixed, icon, on, team_name, team_word};
use super::{Connection, Msg, State, watch};
use crate::engine::constants::{
    CHAT_MAX_LENGTH, DIFFICULTIES, Difficulty, MAX_LOBBY_PLAYERS, MAX_SPEED, MULTIPLAYER_MIN_SPEED,
};
use crate::engine::net::events::{self as ev, LobbyState, TeamId, normalize_lobby_code};
use crate::engine::scoring::calculate_score_multiplier;
use crate::engine::types::Modifiers;
use crate::ui::Shared;

const HEADING: &str = "font-bold text-xs text-slice-text-light uppercase tracking-widest";
const SHELL: &str = "slice-screen absolute inset-0 z-60 flex items-center-safe justify-center-safe overflow-y-auto overscroll-contain bg-slice-bg p-4 text-slice-text";
const HEADER: &str = "@container/card-header grid auto-rows-min grid-rows-[auto_auto] items-start gap-2 px-5 sm:px-6";

/// A sentence that says what happened, for a moment (the site's toast).
fn notice(state: &State) -> Html {
    html! {
        div class="slice-tokens pointer-events-none fixed inset-x-0 bottom-4 z-200 flex justify-center px-4" role="status" {
            @if let Some(text) = &state.notice {
                p class="surface-overlay bg-slice-card-bg text-slice-text rounded-lg px-4 py-2 text-sm font-bold" { (text) }
            }
        }
    }
}

/// The multiplayer screen.
pub fn view(state: &State, shared: &Shared) -> Html {
    html! {
        @if shared.user.is_none() {
            (signed_out())
        } @else if let Some(code) = &state.spectating {
            (watch::view(state, code))
        } @else if let Some(lobby) = &state.lobby {
            (room(state, shared, lobby))
        } @else {
            (outside(state, shared))
        }
        (notice(state))
    }
}

/// The song list, for the lobby to choose from. `menu` hands it the library's stage.
pub fn picker(state: &State, library: Html) -> Html {
    let t = use_t("c-game");
    let voting = state.lobby.as_ref().is_some_and(|lobby| lobby.vote.is_some());
    html! {
        div class="absolute inset-0 z-60 bg-slice-bg p-4 flex flex-col" {
            div class="flex justify-between items-center mb-4" {
                h2 class="text-xl font-bold text-slice-text-darker" {
                    @if voting {
                        (use_t("r-slice-it").s("mp-nominate-a-song", "NOMINATE A SONG"))
                    } @else {
                        (t.s("select-a-song", "SELECT A SONG"))
                    }
                }
                button type="button" class=(GHOST) data-do=(on(Msg::ClosePicker)) { (t.s("cancel", "CANCEL")) }
            }
            div class="flex-1 min-h-0 overflow-hidden rounded-2xl border border-slice-border" { (library) }
        }
        (notice(state))
    }
}

fn signed_out() -> Html {
    let t = use_t("c-game");
    html! {
        div class=(SHELL) {
            div class="flex flex-col gap-5 py-5 sm:gap-6 w-full max-w-md bg-slice-bg border border-slice-border p-8 text-center text-slice-text" {
                h2 class="text-2xl font-black text-slice-text-darker mb-4" { (t.s("multiplayer", "MULTIPLAYER")) }
                p class="text-slice-text-muted mb-6 font-medium" {
                    (t.s("sign-in-prompt", "To play online and track your stats, you need to sign in with your account."))
                }
                a class=(button!("border-transparent w-full py-6 bg-blue-500 hover:bg-blue-600 text-white font-bold rounded-xl text-lg mb-4"))
                    href="/login?callbackURL=%2Fslice-it" { (t.s("sign-in-sign-up", "SIGN IN / SIGN UP")) }
                button type="button" class=(button!("rounded-site border-transparent hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 text-slice-text-light"))
                    data-do=(on(Msg::Back)) { (t.s("cancel", "CANCEL")) }
            }
        }
    }
}

fn pill(connection: Connection) -> Html {
    let t = use_t("c-game");
    if connection == Connection::Connected {
        return html! {
            span class="inline-flex items-center gap-1.5 text-[10px] font-black uppercase tracking-widest text-green-600" {
                span class="w-2 h-2 rounded-full bg-green-500" aria-hidden="true" {}
                (t.s("conn-live", "Live"))
            }
        };
    }
    let trying = matches!(connection, Connection::Connecting | Connection::Reconnecting);
    html! {
        span class={ "inline-flex items-center gap-1.5 text-[10px] font-black uppercase tracking-widest " (if trying { "text-amber-500" } else { "text-red-500" }) }
            role="status" {
            (icon(p::LOADER, if trying { "w-3 h-3 animate-spin" } else { "w-3 h-3" }))
            @if trying { (t.s("conn-reconnecting", "Reconnecting…")) } @else { (t.s("conn-offline", "Offline")) }
        }
    }
}

fn outside(state: &State, shared: &Shared) -> Html {
    let t = use_t("c-game");
    let live = state.connection == Connection::Connected;
    let code_ok = normalize_lobby_code(&state.code_input).is_some();
    let watch = use_t("r-slice-it").s("mp-watch", "Watch");
    let name = shared.user.as_ref().and_then(|user| user.name.as_deref()).unwrap_or_default();
    html! {
        div class=(SHELL) {
            div class="flex flex-col gap-5 py-5 sm:gap-6 sm:py-6 text-site-text w-full max-w-lg bg-slice-bg border border-slice-border" {
                div class=(HEADER) {
                    div class="flex justify-center mb-1" { (pill(state.connection)) }
                    h2 class="leading-snug tracking-tight text-2xl font-black text-center text-slice-text-darker" { (t.s("multiplayer", "MULTIPLAYER")) }
                }
                div class="px-5 sm:px-6 space-y-5" {
                    div class="text-center" {
                        div class="text-xs font-bold text-slice-text-light uppercase mb-1" { (t.s("signed-in-as", "Signed in as")) }
                        div class="font-bold text-lg text-slice-text" { (name) }
                    }
                    button type="button" disabled[!live] data-do=(on(Msg::QuickPlay))
                        class=(button!("border-transparent w-full py-6 bg-blue-500 hover:bg-blue-600 text-white font-bold rounded-xl text-lg")) {
                        @if state.connection == Connection::Connecting {
                            (t.s("connecting", "CONNECTING…"))
                        } @else {
                            (t.s("quick-play", "QUICK PLAY"))
                        }
                    }
                    // A form that goes nowhere, so that Enter presses its first button.
                    form class="flex gap-2" method="dialog" {
                        button type="submit" class="hidden" tabindex="-1" aria-hidden="true" data-do=(on(Msg::EnterCode)) {}
                        input type="text" value=(state.code_input) data-input=(on(Msg::CodeInput("$value".into())))
                            autocomplete="off" placeholder=(t.s("lobby-code-placeholder", "Lobby Code"))
                            class="flex w-full px-3 text-base sm:text-sm text-slice-text bg-(--slice-input-bg) border border-slice-border rounded-xl uppercase text-center font-mono tracking-widest h-12"
                            aria-label=(t.s("lobby-code", "LOBBY CODE"));
                        button type="button" disabled[!code_ok || !live] data-do=(on(Msg::Join(state.code_input.clone())))
                            class=(button!("bg-slice-bg text-blue-500 font-bold border-slice-border rounded-xl px-6 h-12")) { (t.s("join", "JOIN")) }
                    }
                    button type="button" disabled[!live] data-do=(on(Msg::Create))
                        class=(button!("bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 w-full rounded-xl border-slice-border")) {
                        (t.s("create-lobby", "CREATE PRIVATE LOBBY"))
                    }
                    @if !state.public.is_empty() {
                        section class="space-y-2" {
                            h3 class=(HEADING) { (t.s("open-lobbies", "Open Lobbies")) }
                            ul class="space-y-2 max-h-48 overflow-y-auto pe-1" {
                                @for row in &state.public {
                                    li class="flex items-stretch gap-2" data-key=(row.code) {
                                        button type="button" data-do=(on(Msg::Join(row.code.clone())))
                                            class="flex-1 flex items-center justify-between gap-3 p-3 rounded-xl bg-slice-bg border border-slice-border hover:text-blue-500 text-start" {
                                            span class="min-w-0" {
                                                span class="font-mono font-black tracking-widest" { (row.code) }
                                                span class="block text-xs text-slice-text-muted truncate" {
                                                    (row.host_name)
                                                    @if let Some(song) = &row.song_title { " · " (song) }
                                                }
                                            }
                                            span class="text-xs font-bold text-slice-text-light shrink-0" { (row.player_count) "/" (row.max_players) }
                                        }
                                        button type="button" data-do=(on(Msg::Watch(row.code.clone()))) title=(watch) aria-label=(watch)
                                            class=(button!("border-slice-border hover:bg-site-bg-subtle size-9 pointer-coarse:size-11 h-auto w-11 rounded-xl")) {
                                            (icon(p::EYE, "w-4 h-4 text-slice-text-muted"))
                                        }
                                    }
                                }
                            }
                        }
                    }
                    button type="button" data-do=(on(Msg::Back))
                        class=(button!("rounded-site border-transparent hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 w-full text-slice-text-light")) {
                        (t.s("back-to-menu", "BACK TO MENU"))
                    }
                }
            }
        }
    }
}

fn mode_toggle(on_now: bool, msg: Msg, body: &'static str, label: &str) -> Html {
    html! {
        button type="button" data-do=(on(msg)) aria-pressed=(if on_now { "true" } else { "false" })
            class={ "text-[11px] font-bold uppercase tracking-widest flex items-center gap-1.5 " (if on_now { "text-blue-500" } else { "text-slice-text-muted hover:text-blue-500" }) } {
            (icon(body, "w-3 h-3"))
            (label)
        }
    }
}

fn room(state: &State, shared: &Shared, lobby: &ev::LobbySnapshot) -> Html {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    let me = state.me();
    let host = state.is_host();
    let live = state.connection == Connection::Connected;
    // Only connected seats, as the server counts them.
    let present: Vec<_> = lobby.players.iter().filter(|p| !p.disconnected).collect();
    let ready = present.iter().filter(|p| p.is_host || p.ready).count();
    let sides =
        !lobby.teams_enabled || [TeamId::A, TeamId::B].iter().all(|team| present.iter().any(|p| p.team == Some(*team)));
    let can_start = lobby.song.is_some() && ready == present.len() && sides;
    let invite = t.s("copy-invite-link", "Copy Invite Link");
    let spectator_link = ts.s("mp-copy-watch-link", "Copy Spectator Link");
    let square =
        button!("border-slice-border hover:bg-site-bg-subtle size-9 pointer-coarse:size-11 h-12 w-12 rounded-2xl");
    let modifiers = shared.settings.modifiers;
    let players = lobby.players.len();
    html! {
        div class="slice-screen absolute inset-0 z-60 flex items-center-safe justify-center-safe overflow-y-auto bg-slice-bg p-4 text-slice-text" {
            div class="flex flex-col gap-5 py-5 sm:gap-6 sm:py-6 text-site-text w-full max-w-2xl bg-slice-card-bg border border-slice-border rounded-[10px] shadow-none my-auto" {
                div class=(HEADER) {
                    div class="flex justify-between items-center gap-2 mb-2" {
                        (pill(state.connection))
                        div class="flex items-center gap-2" {
                            button type="button" data-do=(on(Msg::OpenSettings)) title=(t.s("settings", "Settings")) aria-label=(t.s("settings", "Settings"))
                                class=(button!("border-transparent hover:bg-site-bg-subtle h-10 w-10 pointer-coarse:size-11 text-slice-text-muted hover:text-slice-text rounded-lg")) {
                                (icon(p::SETTINGS, "w-5 h-5"))
                            }
                        }
                    }
                    div class="leading-snug tracking-tight text-2xl font-black text-center text-slice-text-darker flex flex-col items-center gap-2" {
                        span { (t.s("lobby-code", "LOBBY CODE")) }
                        span class="flex items-center gap-3" {
                            span class="text-3xl sm:text-4xl tracking-widest text-blue-500 bg-slice-bg px-3 sm:px-4 py-2 rounded-2xl border border-slice-border font-mono" { (lobby.code) }
                            button type="button" class=(square) data-do=(on(Msg::Copy(false))) title=(invite) aria-label=(invite) {
                                @if state.copied {
                                    (icon(p::CHECK, "w-6 h-6 text-green-500"))
                                } @else {
                                    (icon(p::SHARE, "w-6 h-6 text-slice-text-darker"))
                                }
                            }
                            // Once a match is under way the only link worth sending is one that watches it.
                            button type="button" class=(square) data-do=(on(Msg::Copy(true))) title=(spectator_link) aria-label=(spectator_link) {
                                (icon(p::EYE, "w-6 h-6 text-slice-text-darker"))
                            }
                        }
                        @if host {
                            span class="flex flex-wrap items-center justify-center gap-x-4 gap-y-1" {
                                button type="button" data-do=(on(Msg::TogglePublic))
                                    class="text-[11px] font-bold uppercase tracking-widest text-slice-text-muted hover:text-blue-500 flex items-center gap-1.5" {
                                    @if lobby.is_public {
                                        (icon(p::GLOBE, "w-3 h-3"))
                                        (t.s("lobby-public", "Public — listed in Quick Play"))
                                    } @else {
                                        (icon(p::LOCK, "w-3 h-3"))
                                        (t.s("lobby-private", "Private — invite only"))
                                    }
                                }
                                (mode_toggle(lobby.teams_enabled, Msg::ToggleTeams, p::USERS,
                                    if lobby.teams_enabled { ts.s("mp-teams-on", "Teams — on") } else { ts.s("mp-teams-off", "Teams — off") }))
                                (mode_toggle(lobby.voting_enabled, Msg::ToggleVoting, p::VOTE,
                                    if lobby.voting_enabled { ts.s("mp-voting-on", "Song vote — on") } else { ts.s("mp-voting-off", "Song vote — off") }))
                            }
                        }
                    }
                }
                div class="px-5 sm:px-6 space-y-5" {
                    section class="space-y-2" {
                        h3 class=(HEADING) {
                            (t.count("players-count", "Players ({{count}}/{{max}})", "Players ({{count}}/{{max}})", players as i64).replace("{{max}}", &MAX_LOBBY_PLAYERS.to_string()))
                        }
                        ul class="max-h-56 overflow-y-auto space-y-2 pe-1" {
                            @for player in &lobby.players {
                                (player_row(player, player.socket_id == state.self_id, host && player.socket_id != state.self_id))
                            }
                        }
                        @if lobby.teams_enabled {
                            (team_controls(me.and_then(|me| me.team), host, &lobby.players, !live || lobby.state != LobbyState::Waiting))
                        }
                    }
                    @if let Some(vote) = &lobby.vote {
                        (vote_panel(vote, &state.self_id, !live, state.now))
                    }
                    section class="space-y-2" {
                        h3 class=(HEADING) { (t.s("selected-song", "Selected Song")) }
                        div class="bg-slice-bg p-4 rounded-xl border border-slice-border flex justify-between items-center gap-3" {
                            @if let Some(song) = &lobby.song {
                                span class="min-w-0" {
                                    span class="block font-bold truncate" { (song.title) }
                                    span class="block text-xs text-slice-text-muted truncate" {
                                        (song.artist) " · " (p::clock(song.duration))
                                        @if song.bpm > 0.0 { " · " (fixed(song.bpm, 0)) " BPM" }
                                    }
                                }
                            } @else {
                                span class="text-slice-text-light italic" { (t.s("no-song-selected", "No song selected")) }
                            }
                            button type="button" disabled[!host && lobby.vote.is_none()] data-do=(on(Msg::PickSong)) class=(DEFAULT) {
                                @if lobby.vote.is_some() {
                                    (ts.s("mp-nominate", "NOMINATE"))
                                } @else if host {
                                    (t.s("change-multiplayer-lobby", "CHANGE"))
                                } @else {
                                    (t.s("host-picks", "HOST PICKS"))
                                }
                            }
                        }
                    }
                    section class="space-y-2" {
                        button type="button" data-do=(on(Msg::ToggleMods)) aria-expanded=(if state.show_mods { "true" } else { "false" })
                            class="flex items-center gap-2 font-bold text-sm text-slice-text-darker uppercase tracking-widest hover:text-blue-500 w-full bg-slice-bg p-3 rounded-xl border border-slice-border" {
                            (icon(p::ZAP, "w-4 h-4"))
                            (t.s("my-difficulty-modifiers", "My Difficulty & Modifiers"))
                            (icon(if state.show_mods { p::CHEVRON_UP } else { p::CHEVRON_DOWN }, "w-4 h-4 ms-auto"))
                            (multiplier(calculate_score_multiplier(&modifiers, false)))
                        }
                        @if state.show_mods { (modifier_panel(&modifiers)) }
                    }
                    (chat(state))
                    div class="flex gap-3 pt-1" {
                        button type="button" data-do=(on(Msg::Back))
                            class=(button!("rounded-site border-transparent hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 flex-1 text-slice-text-muted hover:text-red-500")) {
                            (t.s("leave", "LEAVE"))
                        }
                        @if host {
                            button type="button" disabled[!can_start || !live] data-do=(on(Msg::Start))
                                class=(button!("border-transparent h-9 px-4 pointer-coarse:h-11 flex-1 bg-blue-500 hover:bg-blue-600 text-white font-bold rounded-xl disabled:opacity-50")) {
                                @if lobby.song.is_none() {
                                    (t.s("select-a-song", "SELECT A SONG"))
                                } @else if !sides {
                                    (ts.s("mp-both-teams-needed", "BOTH TEAMS NEED A PLAYER"))
                                } @else if !can_start {
                                    (t.with("waiting-ready", "WAITING ({{ready}}/{{total}} READY)", &[("ready", &ready as &dyn Display), ("total", &present.len())]))
                                } @else {
                                    (t.s("start-game-multiplayer-lobby", "START GAME"))
                                }
                            }
                        } @else {
                            @let is_ready = me.is_some_and(|me| me.ready);
                            button type="button" disabled[!live] data-do=(on(Msg::Ready(!is_ready)))
                                class={ (button!("border-transparent h-9 px-4 pointer-coarse:h-11 flex-1 font-bold rounded-xl text-white "))
                                    (if is_ready { "bg-green-500 hover:bg-green-600" } else { "bg-orange-500 hover:bg-orange-600" }) } {
                                @if is_ready { (t.s("ready-check", "✔ READY")) } @else { (t.s("ready-up", "READY UP")) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn multiplier(value: f64) -> Html {
    html! {
        @if (value - 1.0).abs() >= 0.005 {
            span class={ "text-[10px] font-black px-2 py-0.5 rounded-full " (if value > 1.0 { "text-green-600 bg-green-500/15" } else { "text-orange-600 bg-orange-500/15" }) } {
                (fixed(value, 2)) "x"
            }
        }
    }
}

const MODIFIER_ICONS: [(&str, &str, &str); 6] = [
    ("bombs", p::BOMB, "w-3 h-3 text-red-400"),
    ("switching", p::SHUFFLE, "w-3 h-3 text-blue-400"),
    ("invisible", p::EYE_OFF, "w-3 h-3 text-slice-text-muted"),
    ("spin", p::ROTATE_CW, "w-3 h-3 text-cyan-400"),
    ("strictTiming", p::TARGET, "w-3 h-3 text-red-500"),
    ("oneTrack", p::MINUS, "w-3 h-3 text-violet-400"),
];

fn badges(modifiers: &Modifiers) -> Html {
    html! {
        span class="flex items-center gap-1" {
            @if modifiers.difficulty != Difficulty::Normal {
                span class="text-[9px] font-black uppercase px-1.5 py-0.5 rounded-full bg-slice-shadow-dark/40 text-slice-text-darker" { (modifiers.difficulty.word()) }
            }
            @if modifiers.speed != 1.0 { span class="text-[9px] font-bold text-purple-500" { (fixed(modifiers.speed, 1)) "x" } }
            @for (key, body, class) in MODIFIER_ICONS {
                @if modifiers.flag(key) { (icon(body, class)) }
            }
        }
    }
}

fn team_classes(team: TeamId) -> &'static str {
    match team {
        TeamId::A => "bg-blue-500/20 text-blue-500",
        TeamId::B => "bg-orange-500/20 text-orange-500",
    }
}

fn player_row(player: &ev::LobbyPlayer, me: bool, can_kick: bool) -> Html {
    let t = use_t("c-game");
    let kick = t.s("kick-player", "Remove from lobby");
    let (dot, said) = if player.disconnected {
        ("bg-amber-500 animate-pulse", t.s("player-reconnecting", "Reconnecting…"))
    } else {
        (
            if player.ready || player.is_host { "bg-green-500" } else { "bg-slice-shadow-dark" },
            if player.ready { t.s("ready", "Ready") } else { t.s("not-ready", "Not ready") },
        )
    };
    let key = player.user_id.as_deref().unwrap_or(&player.socket_id);
    html! {
        li data-key=(key) class={ "flex justify-between items-center gap-2 p-3 rounded-xl bg-slice-bg border border-slice-border " (if player.disconnected { "opacity-50" } else { "" }) } {
            span class="flex items-center gap-2 min-w-0" {
                span class={ "w-2.5 h-2.5 rounded-full shrink-0 " (dot) } title=(said) role="img" aria-label=(said) {}
                span class="font-bold text-slice-text-darker truncate" { (player.name) }
                @if me {
                    span class="text-[9px] font-black bg-blue-500 text-white px-1.5 py-0.5 rounded-full shrink-0" { (t.s("you-label", "YOU")) }
                }
                @if player.is_host { (icon(p::CROWN, "w-3.5 h-3.5 text-yellow-500 shrink-0")) }
                @if let Some(team) = player.team {
                    span class={ "text-[9px] font-black uppercase tracking-widest px-1.5 py-0.5 rounded-full shrink-0 " (team_classes(team)) } { (team_name(team)) }
                }
                @if player.spectating {
                    span class="text-[9px] font-bold text-slice-text-light uppercase shrink-0" { (t.s("spectating", "Spectating")) }
                }
            }
            span class="flex items-center gap-1.5 shrink-0" {
                (badges(&player.modifiers))
                (multiplier(player.score_multiplier))
                @if can_kick {
                    button type="button" data-do=(on(Msg::Kick(player.socket_id.clone()))) title=(kick) aria-label=(kick)
                        class=(button!("rounded-site border-transparent hover:bg-site-bg-subtle size-9 pointer-coarse:size-11 h-7 w-7 touch-target text-slice-text-light hover:text-red-500")) {
                        (icon(p::USER_X, "w-4 h-4"))
                    }
                }
            }
        }
    }
}

/// Pick a side, and for the host even the sides out.
fn team_controls(mine: Option<TeamId>, host: bool, players: &[ev::LobbyPlayer], disabled: bool) -> Html {
    let t = use_t("r-slice-it");
    html! {
        div class="flex flex-wrap items-center gap-2 pt-1" {
            @for team in [TeamId::A, TeamId::B] {
                button type="button" data-do=(on(Msg::Team(team))) disabled[disabled] data-team=(team_word(team))
                    aria-pressed=(if mine == Some(team) { "true" } else { "false" })
                    class={ "flex items-center gap-2 px-3 py-2 rounded-xl text-xs font-black uppercase tracking-widest disabled:opacity-50 border border-slice-border "
                        (if mine == Some(team) { team_classes(team) } else { "bg-slice-bg text-slice-text-muted" }) } {
                    (team_name(team))
                    span class="tabular-nums opacity-70" { (players.iter().filter(|p| p.team == Some(team)).count()) }
                }
            }
            @if host {
                button type="button" data-do=(on(Msg::Balance)) disabled[disabled]
                    class=(button!("rounded-site border-transparent hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 ms-auto text-xs font-bold text-slice-text-muted")) {
                    (icon(p::SCALE, "w-3.5 h-3.5 me-1.5"))
                    (t.s("mp-balance-teams", "Balance"))
                }
            }
        }
    }
}

/// The open ballot, counted down to the server's moment so that every seat sees it shut together.
fn vote_panel(vote: &ev::VoteState, me: &str, disabled: bool, now: f64) -> Html {
    let t = use_t("r-slice-it");
    let left = ((vote.closes_at - now) / 1000.0).ceil().max(0.0) as u64;
    html! {
        section class="space-y-2" {
            div class="flex items-center justify-between gap-2" {
                h3 class="flex items-center gap-2 font-bold text-xs text-slice-text-light uppercase tracking-widest" {
                    (icon(p::VOTE, "w-3.5 h-3.5"))
                    (t.s("mp-vote-title", "Song vote"))
                }
                span class="text-xs font-black tabular-nums text-blue-500" role="timer" {
                    (t.with("mp-vote-closes-in", "{{seconds}}s left", &[("seconds", &left as &dyn Display)]))
                }
            }
            ul class="space-y-2" {
                @if vote.nominations.is_empty() {
                    li class="text-xs text-slice-text-light italic" { (t.s("mp-vote-empty", "Nothing nominated yet.")) }
                }
                @for nomination in &vote.nominations {
                    @let mine = !me.is_empty() && nomination.voters.iter().any(|voter| voter == me);
                    li data-key=(nomination.song.id) {
                        button type="button" data-do=(on(Msg::Vote(nomination.song.id.clone()))) disabled[disabled]
                            aria-pressed=(if mine { "true" } else { "false" })
                            class={ "w-full flex items-center justify-between gap-3 p-3 rounded-xl text-start disabled:opacity-50 border border-slice-border "
                                (if mine { "bg-blue-500/10" } else { "bg-slice-bg" }) } {
                            span class="min-w-0" {
                                span class="block font-bold truncate" { (nomination.song.title) }
                                span class="block text-[11px] text-slice-text-muted truncate" {
                                    (t.with("mp-vote-nominated-by", "by {{name}}", &[("name", &nomination.nominated_by as &dyn Display)]))
                                }
                            }
                            span class="text-sm font-black tabular-nums text-blue-500 shrink-0" { (nomination.voters.len()) }
                        }
                    }
                }
            }
            button type="button" data-do=(on(Msg::PickSong)) disabled[disabled]
                class=(button!("border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 w-full rounded-xl")) {
                (t.s("mp-nominate-a-track", "Nominate a track"))
            }
        }
    }
}

/// React's slider as it looks, under a range input nobody sees, which the finger and the keys work.
fn speed_slider(label: &str, value: f64) -> Html {
    let (min, max) = (MULTIPLAYER_MIN_SPEED, MAX_SPEED);
    let percent = ((value - min) / (max - min) * 100.0).clamp(0.0, 100.0);
    html! {
        span data-slot="slider" class="relative flex h-11 w-full touch-none items-center select-none" {
            span data-slot="slider-track" class="bg-site-border relative grow overflow-hidden rounded-full h-1 w-full" {
                span data-slot="slider-range" class="bg-site-accent absolute" style={ "top:0;bottom:0;left:0%;right:" (fixed(100.0 - percent, 3)) "%" } {}
            }
            input class="si-range" type="range" min=(fixed(min, 1)) max=(fixed(max, 1)) step="0.1" value=(fixed(value, 1))
                aria-label=(label) data-input=(on(Msg::Speed("$value".into())));
            span class="pointer-events-none" style={ "position:absolute;left:calc(" (fixed(percent, 3)) "% + " (fixed(8.0 - percent / 50.0 * 8.0, 3)) "px);transform:translateX(-50%)" } {
                span data-slot="slider-thumb" class="bg-site-accent block size-4 shrink-0 rounded-full border-2 border-site-bg shadow-sm" {}
            }
        }
    }
}

fn modifier_panel(modifiers: &Modifiers) -> Html {
    let t = use_t("c-game");
    let speed = t.s("speed", "Speed");
    let toggles = [
        ("bombs", p::BOMB, t.s("bombs", "Bombs"), t.s("desc-bombs", "Adds bomb notes to avoid")),
        ("switching", p::SHUFFLE, t.s("switching", "Switching"), t.s("desc-switching", "Adds lane-switch notes")),
        ("invisible", p::EYE_OFF, t.s("invisible", "Invisible"), t.s("desc-invisible", "Notes fade before hit line")),
        ("spin", p::ROTATE_CW, t.s("spin", "Spin"), t.s("desc-spin", "Playfield rotates during gameplay")),
        (
            "strictTiming",
            p::TARGET,
            t.s("strict-timing", "Strict Timing"),
            t.s("desc-strict-timing", "Tighter hit windows"),
        ),
        ("oneTrack", p::MINUS, t.s("one-track", "One Track"), t.s("desc-one-track", "All notes on a single lane")),
    ];
    html! {
        div class="bg-slice-bg p-4 rounded-xl border border-slice-border space-y-3" {
            div class="space-y-1.5" {
                span class="text-xs font-bold text-slice-text-darker" { (t.s("note-density", "Note Density")) }
                div class="grid grid-cols-4 gap-1" {
                    @for level in DIFFICULTIES {
                        @let (label, notes, color) = match level {
                            Difficulty::Easy => (t.s("easy", "Easy"), "70%", "#22c55e"),
                            Difficulty::Normal => (t.s("normal", "Normal"), "100%", "#2db3f0"),
                            Difficulty::Hard => (t.s("hard", "Hard"), "150%", "#f97316"),
                            Difficulty::Expert => (t.s("expert", "Expert"), "200%", "#f4509f"),
                        };
                        @let active = modifiers.difficulty == level;
                        button type="button" data-do=(on(Msg::Level(level))) aria-pressed=(if active { "true" } else { "false" })
                            class={ "px-1.5 py-1.5 rounded-lg text-[10px] font-bold uppercase tracking-wide border "
                                (if active { "text-white" } else { "bg-slice-bg text-slice-text-light border-slice-border" }) }
                            style=[active.then(|| ["background-color:", color, ";border-color:", color].concat())] {
                            span class="block" { (label) }
                            span class={ "block text-[9px] font-normal mt-0.5 " (if active { "text-white/80" } else { "text-slice-text-muted" }) } { (notes) }
                        }
                    }
                }
            }
            div class="space-y-1.5" {
                div class="flex items-center justify-between" {
                    span class="flex items-center gap-2 text-xs font-bold text-slice-text-darker" {
                        (icon(p::ZAP, "w-4 h-4 text-purple-500"))
                        (speed)
                    }
                    span class="text-sm font-bold text-purple-500 font-mono" { (fixed(modifiers.speed, 1)) "x" }
                }
                (speed_slider(speed, modifiers.speed))
            }
            @for (key, body, label, description) in toggles {
                @let active = modifiers.flag(key);
                button type="button" data-do=(on(Msg::Flag(key.to_owned()))) aria-pressed=(if active { "true" } else { "false" })
                    class={ "flex items-center justify-between w-full p-2 rounded-lg border border-slice-border " (if active { "bg-blue-500/10" } else { "bg-slice-bg" }) } {
                    span class="flex items-center gap-2" {
                        (icon(body, "w-4 h-4 text-slice-text-muted"))
                        span class="text-xs font-bold text-slice-text-darker" { (label) }
                        span class="text-slice-text-light" title=(description) { (icon(p::INFO, "w-3 h-3")) }
                    }
                    span class={ "w-8 h-5 shrink-0 rounded-full relative " (if active { "bg-blue-500" } else { "bg-slice-shadow-dark" }) } aria-hidden="true" {
                        span class={ "absolute top-0.5 start-0.5 w-4 h-4 bg-white rounded-full shadow transition-transform "
                            (if active { "translate-x-3 rtl:-translate-x-3" } else { "translate-x-0" }) } {}
                    }
                }
            }
        }
    }
}

fn chat(state: &State) -> Html {
    let t = use_t("c-game");
    let name = t.s("lobby-chat", "Chat");
    html! {
        section class="space-y-2" {
            h3 class=(HEADING) { (name) }
            // Upside down twice, so that the newest line is what stands in view.
            div class="h-28 overflow-y-auto rounded-xl bg-slice-bg p-3 border border-slice-border flex flex-col-reverse" role="log" aria-label=(name) tabindex="0" {
                div class="space-y-1 mb-auto" {
                    @if state.chat.is_empty() {
                        p class="text-xs text-slice-text-light italic" { (t.s("chat-empty", "Say hello…")) }
                    }
                    @for message in &state.chat {
                        p class="text-xs" data-key=(message.id) {
                            span class="font-bold text-slice-text-darker" { (message.name) }
                            span class="text-slice-text-muted" { " " (message.text) }
                        }
                    }
                }
            }
            form class="flex gap-2" method="dialog" {
                input type="text" value=(state.draft) data-input=(on(Msg::ChatDraft("$value".into()))) maxlength=(CHAT_MAX_LENGTH)
                    autocomplete="off" placeholder=(t.s("chat-placeholder", "Message the lobby…"))
                    class="flex w-full px-3 text-slice-text border border-slice-border h-9 text-sm bg-(--slice-input-bg) rounded-lg"
                    aria-label=(name);
                button type="submit" disabled[state.draft.trim().is_empty()] data-do=(on(Msg::SendChat)) aria-label=(t.s("send", "Send"))
                    class=(button!("border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle size-9 pointer-coarse:size-11 h-9 w-9 rounded-lg")) {
                    (icon(p::SEND, "w-4 h-4"))
                }
            }
        }
    }
}
