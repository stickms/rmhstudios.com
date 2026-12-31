//! `MultiplayerLobby.tsx` and `ResultScreen.tsx`.

use kit::{Html, T, act, html, use_t};

use super::menu::{chip, model_picker, row};
use super::{App, Msg, NS};
use crate::engine::fighter_def;
use crate::engine::world::{Mode, TEAM_COLORS};
use crate::net::client::Lobby;

/// The hub and the client say fixed English phrases: these are theirs in the reader's language.
fn error_text(t: T, message: &str) -> &str {
    match message {
        "Disconnected" => t.s("err-disconnected", "Connection lost. The match could not be resumed."),
        "Host left the room" => t.s("err-host-left", "The host left, so the match has ended."),
        "Room closed" => t.s("err-room-closed", "That match has already ended."),
        "Room not found" => t.s("err-room-not-found", "Room not found."),
        "Room is full" => t.s("err-room-full", "That room is full."),
        "Match already in progress" => t.s("err-in-progress", "That match has already started."),
        _ => message,
    }
}

fn team_letter(team: u8) -> char {
    char::from(b'A' + team.min(25))
}

fn browser(app: &App, t: T) -> Html {
    let open = t.s("open-lobbies", "OPEN LOBBIES");
    let connecting = !app.client.connected;
    html! {
        div.kk-lobby__col data-key="browse" {
            section.kk-panel.kk-panel--yellow aria-label=(open) {
                h2.kk-panel-label { (open) }
                div.kk-lobby-list {
                    @if app.lobbies.is_empty() {
                        div.lobby-status {
                            (if connecting { t.s("connecting", "CONNECTING...") } else { t.s("no-lobbies", "NO OPEN LOBBIES — CREATE ONE!") })
                        }
                    } @else {
                        @for listing in &app.lobbies {
                            @let def = fighter_def(listing.class());
                            button.lobby-list-row type="button" data-key=(listing.code) style={ "--seat:" (def.color) }
                                data-do=(act(&Msg::Join(listing.code.clone()))) {
                                span.kk-row-name { (def.name) }
                                span.kk-row-meta { (if listing.mode == Mode::Teams { "TEAMS" } else { "FFA" }) }
                                span.kk-row-count { (listing.players) "/" (listing.arena_size) }
                                span.lobby-list-join { (t.s("join", "JOIN")) }
                            }
                        }
                    }
                }
            }
            @if app.joining {
                form.kk-join-row data-submit=(act(&Msg::JoinCode)) {
                    input.lobby-input type="text" maxlength="6" aria-label=(t.s("code-placeholder", "CODE"))
                        autocapitalize="characters" autocorrect="off" spellcheck="false"
                        placeholder=(t.s("code-placeholder", "CODE")) value=(app.code)
                        data-input=(act(&Msg::Code("$value".to_owned())));
                    button.neon-button.neon-button-fight type="submit" { (t.s("join", "JOIN")) }
                }
            } @else {
                div.lobby-buttons {
                    button.neon-button.neon-button-fight type="button" data-do=(act(&Msg::Create)) {
                        (t.s("create-room", "CREATE ROOM"))
                    }
                    button.neon-button.neon-button-versus type="button" data-do=(act(&Msg::ShowCode)) {
                        (t.s("join-by-code", "JOIN BY CODE"))
                    }
                }
            }
            label.lobby-toggle {
                input type="checkbox" checked[app.create_public] data-change=(act(&Msg::Public(!app.create_public)));
                span { (t.s("public-room", "PUBLIC ROOM (listed for anyone)")) }
            }
        }
    }
}

fn room(app: &App, lobby: &Lobby, t: T) -> Html {
    let selected = fighter_def(app.class());
    let copied = |link: bool| app.copied.is_some_and(|(was, _)| was == link);
    let public = t.s("public", "PUBLIC");
    let private = t.s("private", "PRIVATE");
    html! {
        div.kk-lobby__col data-key="room" {
            @if !lobby.code.is_empty() {
                div.kk-room {
                    div.lobby-room-code { (lobby.code) }
                    button.neon-button.neon-button-controls type="button" data-do=(act(&Msg::CopyCode)) {
                        (if copied(false) { t.s("copied", "COPIED!") } else { t.s("copy-code", "COPY CODE") })
                    }
                    button.neon-button.neon-button-controls type="button" data-do=(act(&Msg::CopyLink)) {
                        (if copied(true) { t.s("copied", "COPIED!") } else { t.s("copy-link", "COPY LINK") })
                    }
                    span.lobby-visibility style={ "color:" (if lobby.is_public { "#2cff9a" } else { "#d0a3be" }) } {
                        (if lobby.is_public { public } else { private })
                    }
                }
            }
            div.lobby-seats {
                @for seat in &lobby.seats {
                    @let def = fighter_def(seat.class());
                    @let color = if lobby.mode == Mode::Teams { TEAM_COLORS.get(usize::from(seat.team)).copied().unwrap_or(&def.color) } else { &def.color };
                    div class={ "lobby-seat" (if seat.seat == lobby.you { " lobby-seat-you" } else { "" }) }
                        data-key=(seat.seat) style={ "--seat:" (color) } {
                        span.kk-seat__tag {
                            @if !seat.human { "CPU" } @else if seat.seat == lobby.you { "YOU" } @else { "P" (seat.seat + 1) }
                        }
                        span.kk-seat__class { (def.name) }
                        @if lobby.mode == Mode::Teams { span.kk-seat__team { "TEAM " (team_letter(seat.team)) } }
                    }
                }
            }
            section.kk-panel.kk-panel--violet aria-label=(t.s("your-fighter", "Your fighter")) {
                div.kk-fighter-pick {
                    button.carousel-arrow type="button" aria-label=(t.s("previous-fighter", "Previous fighter"))
                        data-do=(act(&Msg::Step(-1))) { "◀" }
                    span.kk-fighter-pick__name style={ "color:" (selected.accent) ";text-shadow:0 0 10px " (selected.color) } {
                        (selected.name)
                    }
                    button.carousel-arrow type="button" aria-label=(t.s("next-fighter", "Next fighter"))
                        data-do=(act(&Msg::Step(1))) { "▶" }
                }
                (model_picker(app))
            }
            @if lobby.you == lobby.host_seat {
                section.kk-panel.kk-panel--cyan.match-options aria-label=(t.s("match-options", "Match options")) {
                    (row(t.s("fighters", "FIGHTERS"), html! {
                        @for n in 2..=4u8 { (chip(lobby.arena_size == n, false, &Msg::Arena(n), ["2", "3", "4"][usize::from(n - 2)])) }
                    }))
                    (row(t.s("mode", "MODE"), html! {
                        (chip(lobby.mode == Mode::Ffa, false, &Msg::RoomMode(Mode::Ffa), t.s("ffa", "FREE-FOR-ALL")))
                        (chip(lobby.mode == Mode::Teams, !lobby.arena_size.is_multiple_of(2), &Msg::RoomMode(Mode::Teams), t.s("teams", "TEAMS")))
                    }))
                    (row(t.s("visibility", "VISIBILITY"), html! {
                        (chip(lobby.is_public, false, &Msg::RoomPublic(true), public))
                        (chip(!lobby.is_public, false, &Msg::RoomPublic(false), private))
                    }))
                }
                button.neon-button.neon-button-fight.fight-button-large type="button" data-do=(act(&Msg::Start)) {
                    (t.s("start-match", "START MATCH"))
                }
            } @else {
                div.lobby-status role="status" { (t.s("waiting-host", "WAITING FOR HOST TO START...")) }
            }
            button.neon-button.neon-button-back type="button" data-do=(act(&Msg::Leave)) { (t.s("leave", "LEAVE")) }
        }
    }
}

pub fn lobby(app: &App) -> Html {
    let t = use_t(NS);
    let inside = app.lobby.as_ref().filter(|lobby| !lobby.seats.is_empty());
    html! {
        div.kk-screen.kk-lobby data-key="lobby" {
            div.kk-head { h1.kk-title.kk-title--yellow { (t.s("versus-mode", "VERSUS MODE")) } }
            @match inside {
                Some(lobby) => (room(app, lobby, t)),
                None => (browser(app, t)),
            }
            @if let Some(error) = &app.error {
                div.lobby-error role="alert" { (error_text(t, error)) }
            }
            @if inside.is_none() {
                button.neon-button.neon-button-back type="button" data-do=(act(&Msg::Back)) { (t.s("back", "BACK")) }
            }
        }
    }
}

pub fn result(app: &App) -> Html {
    let t = use_t(NS);
    let main_menu = html! {
        button.neon-button.neon-button-back type="button" data-do=(act(&Msg::MainMenu)) {
            (t.s("main-menu", "MAIN MENU"))
        }
    };
    let Some(result) = &app.result else {
        return html! { div.kk-screen.kk-result { (main_menu) } };
    };
    let teams = result.mode == Mode::Teams;
    let local = result.fighters.iter().find(|f| f.local);
    let won = local.is_some_and(|f| Some(if teams { f.team } else { f.seat }) == result.winner);
    let winner = if teams {
        format!("{} {}", t.s("team", "TEAM"), team_letter(result.winner.unwrap_or(0)))
    } else {
        let champion = result.fighters.iter().find(|f| Some(f.seat) == result.winner);
        champion.map_or_else(|| t.s("draw", "DRAW").to_owned(), |f| f.name.clone())
    };
    let text = match (result.winner, local) {
        (None, _) => t.s("draw", "DRAW").to_owned(),
        (_, Some(_)) if won => t.s("you-win", "YOU WIN!").to_owned(),
        (_, Some(_)) => t.s("you-lose", "YOU LOSE").to_owned(),
        _ => format!("{winner} {}", t.s("wins", "WINS")),
    };
    let (tone, flash) = match result.winner {
        None => ("draw", "#ffc400"),
        Some(_) if won => ("win", "#2cff9a"),
        Some(_) => ("lose", "#ff2e88"),
    };
    let mut ranked: Vec<_> = result.fighters.iter().collect();
    ranked.sort_by(|a, b| b.round_wins.cmp(&a.round_wins).then(b.health.total_cmp(&a.health)));
    html! {
        div class={ "kk-screen kk-result kk-result--" (tone) } data-key="result" {
            div.ko-flash aria-hidden="true" style={ "background-color:" (flash) } {}
            div.kk-result__banner {
                span.kk-ticket aria-hidden="true" { "REEL 07 · FINAL FRAME" }
                h1.result-title { (text) }
                @if result.winner.is_some() {
                    div.result-sub { (t.with("champion", "CHAMPION: {{name}}", &[("name", &winner)])) }
                }
            }
            ol.result-scoreboard style="list-style:none;margin:0;padding:0" {
                @for (i, f) in ranked.iter().enumerate() {
                    @let color = fighter_def(f.class).color;
                    li.result-row data-key=(f.seat) style={ "--seat:" (color) } {
                        span.result-rank { (i + 1) }
                        span.kk-row-name { (f.name) (if f.local { " ◀" } else { "" }) }
                        @if teams {
                            span.kk-row-team style={ "color:" (TEAM_COLORS.get(usize::from(f.team)).copied().unwrap_or(&color)) } {
                                (team_letter(f.team))
                            }
                        }
                        span.kk-row-wins aria-label=(f.round_wins) { ("●".repeat(f.round_wins as usize)) }
                        span class={ "kk-row-hp " (if f.health > 0.0 { "kk-row-hp--alive" } else { "kk-row-hp--down" }) } {
                            (kit::js::round(f.health / f.max_health * 100.0)) "%"
                        }
                    }
                }
            }
            div.kk-actions {
                (main_menu)
                button.neon-button.neon-button-fight.fight-button-large type="button" data-do=(act(&Msg::Again)) {
                    (if app.multiplayer { t.s("back-to-lobby", "BACK TO LOBBY") } else { t.s("fight-again", "FIGHT AGAIN") })
                }
            }
        }
    }
}
