//! Beside and after a match: the live board (`MultiplayerSidebar.tsx`), the hold for a dropped player
//! (`PauseOverlay`) and the results (`MatchResults.tsx`).

use std::fmt::Display;

use kit::{Html, html, number, use_t};

use super::parts::{button, fixed, on, player_link, team_name, team_word};
use super::{Connection, Msg, State};
use crate::engine::net::events::{self as ev, TeamId};
use crate::engine::scoring::grade_for;
use crate::engine::types::Modifiers;
use crate::ui::Shared;

/// One racer on the live board.
pub(super) struct Row<'a> {
    pub socket_id: String,
    seat: Option<&'a ev::LobbyPlayer>,
    score: f64,
    combo: f64,
    accuracy: f64,
    done: bool,
    me: bool,
}

/// Everyone racing, this player among them, highest first. Their own row is their own run, not the hub's echo of it.
pub(super) fn rows(state: &State) -> Vec<Row<'_>> {
    let seat = |socket_id: &str| {
        let seats = state.lobby.as_ref().and_then(|lobby| lobby.players.iter().find(|p| p.socket_id == socket_id));
        seats.or_else(|| state.seats.iter().find(|(id, _)| id == socket_id).map(|(_, seat)| seat))
    };
    let mine = state.run.as_ref().and_then(|run| run.mine).unwrap_or_default();
    let mut rows: Vec<Row> = state
        .live
        .iter()
        .filter(|entry| entry.socket_id != state.self_id)
        .map(|entry| Row {
            socket_id: entry.socket_id.clone(),
            seat: seat(&entry.socket_id),
            score: entry.score,
            combo: entry.combo,
            accuracy: entry.accuracy,
            done: entry.done,
            me: false,
        })
        .collect();
    rows.push(Row {
        socket_id: if state.self_id.is_empty() { "self".to_owned() } else { state.self_id.clone() },
        seat: if state.self_id.is_empty() { None } else { seat(&state.self_id) },
        score: mine.score,
        combo: mine.combo,
        accuracy: mine.accuracy,
        done: state.live.iter().any(|entry| entry.socket_id == state.self_id && entry.done),
        me: true,
    });
    // Equal scores keep one order instead of swapping every tick.
    kit::js::sort_few(&mut rows, |row| (-(row.score as i64), row.socket_id.clone()));
    rows
}

/// The live board, while a match is on the stage.
pub fn sidebar(state: &State, _shared: &Shared) -> Html {
    if state.run.is_none() {
        return html! {};
    }
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    let rows = rows(state);
    let top = rows.first().map_or(1.0, |row| row.score).max(1.0);
    let name = t.s("leaderboard", "Leaderboard");
    let you = t.s("you-badge", "YOU");
    let named = |row: &Row| row.seat.map_or(if row.me { you } else { "Player" }, |seat| seat.name.as_str()).to_owned();
    let user = |row: &Row| row.seat.and_then(|seat| seat.user_id.clone());
    let moved = |row: &Row| {
        let up = state.moves.iter().find(|(id, _)| *id == row.socket_id).map(|(_, up)| *up);
        html! {
            @if let Some(up) = up {
                span class="slice-lb__move" data-dir=(if up { "up" } else { "down" }) aria-hidden="true" { (if up { "▲" } else { "▼" }) }
            }
        }
    };
    html! {
        // Phones and small tablets: one line above the playfield.
        ol class="slice-lb-strip order-first" aria-label=(name) {
            @for (index, row) in rows.iter().enumerate() {
                li data-key=(row.socket_id) class={ "slice-lb-chip " (if row.me { "is-self" } else { "" }) } {
                    span class="slice-lb-chip__top" {
                        span class="slice-lb__rank" { (index + 1) }
                        (player_link(user(row).as_deref(), &named(row), "slice-lb-chip__name"))
                        (moved(row))
                        @if row.done { span class="slice-lb__done" { "✓" } }
                    }
                    span class="slice-lb-chip__score" { (number(row.score)) }
                }
            }
        }
        aside class="slice-lb" aria-label=(name) {
            h3 class="slice-label slice-lb__title" { (name) }
            ol class="slice-lb__list" {
                @for (index, row) in rows.iter().enumerate() {
                    li data-key=(row.socket_id) class={ "slice-lb__row " (if row.me { "is-self" } else { "" }) } {
                        span class="slice-lb__rank" data-top=[(index == 0).then_some("true")] { (index + 1) }
                        span class="slice-lb__who" {
                            span class="slice-lb__name" title=(named(row)) {
                                (player_link(user(row).as_deref(), &named(row), ""))
                                @if row.me && row.seat.is_some() { span class="slice-lb__you" { (you) } }
                                @if let Some(team) = row.seat.and_then(|seat| seat.team) {
                                    span class="slice-lb__team" data-team=(team_word(team)) {
                                        @if team == TeamId::A { (ts.s("mp-team-a-short", "A")) } @else { (ts.s("mp-team-b-short", "B")) }
                                    }
                                }
                            }
                            span class="slice-lb__meta" {
                                @if row.done {
                                    span class="slice-lb__done" { (t.s("finished", "Finished")) }
                                } @else {
                                    (fixed(row.combo, 0)) "x · " (fixed(row.accuracy * 100.0, 1)) "%"
                                }
                            }
                        }
                        span class="slice-lb__score" { span { (number(row.score)) } }
                        (moved(row))
                        // The score as a share of the leader's.
                        span class="slice-lb__bar" style={ "transform:scaleX(" (fixed((row.score / top).min(1.0), 3)) ")" } aria-hidden="true" {}
                    }
                }
            }
            @if rows.len() <= 1 { p class="slice-lb__alone" { (t.s("no-active-opponents", "No active opponents")) } }
        }
    }
}

/// The room holds for someone who dropped. Over the playfield, while the match is on the stage.
pub fn pause_overlay(state: &State) -> Html {
    let Some(pause) = state.pause.as_ref().filter(|_| state.run.as_ref().is_some_and(|run| !run.finished)) else {
        return html! {};
    };
    let t = use_t("c-game");
    let left = ((pause.kick_at - state.now) / 1000.0).ceil().max(0.0) as u64;
    let names = pause.peers.iter().map(|peer| peer.user_name.as_str()).collect::<Vec<_>>().join(", ");
    let names = if names.is_empty() { t.s("a-player", "a player").to_owned() } else { names };
    html! {
        div class="absolute inset-0 z-80 flex items-center-safe justify-center-safe bg-slice-bg/85 p-6" role="status" aria-live="polite" {
            div class="text-center max-w-sm" {
                p class="text-xs font-black uppercase tracking-[0.3em] text-amber-500 mb-3" { (t.s("match-paused", "Match Paused")) }
                h2 class="text-2xl font-black text-slice-text-darker mb-2" {
                    (t.with("waiting-for-player", "Waiting for {{names}} to reconnect", &[("names", &names as &dyn Display)]))
                }
                // The number is not read out as it changes.
                p class="text-4xl sm:text-5xl font-black font-mono text-slice-text tabular-nums" aria-live="off" { (left) "s" }
                p class="text-xs text-slice-text-muted mt-4" {
                    (t.s("pause-resume-hint", "The match resumes as soon as they are back, or when the timer runs out."))
                }
                @if pause.pauses_left <= 1 {
                    p class="text-[10px] font-bold uppercase tracking-widest text-orange-400 mt-3" {
                        @if pause.pauses_left == 0 {
                            (t.s("pauses-exhausted", "No pauses left after this one"))
                        } @else {
                            (t.s("pauses-left", "1 pause left"))
                        }
                    }
                }
            }
        }
    }
}

fn badge(team: TeamId) -> Html {
    html! { span class="slice-mr__team" data-team=(team_word(team)) { (team_name(team)) } }
}

fn modifier_words(modifiers: &Modifiers, multiplier: f64) -> Html {
    html! {
        @if modifiers.difficulty != crate::engine::constants::Difficulty::Normal { " · " (modifiers.difficulty.word()) }
        @if modifiers.speed != 1.0 { " · " (fixed(modifiers.speed, 1)) "x" }
        @if multiplier != 1.0 { " · ×" (fixed(multiplier, 2)) }
    }
}

/// Who won, in team mode: every number as the server sent it.
fn team_board(teams: &[ev::TeamTotal]) -> Html {
    let t = use_t("r-slice-it");
    let drawn = teams.iter().all(|team| team.place == 1);
    html! {
        section class="slice-mr__teams" {
            ul class="slice-mr__team-grid" {
                @for team in teams {
                    li class="slice-mr__team-card" data-win=[(team.place == 1 && !drawn).then_some("true")] {
                        (badge(team.team))
                        span class="slice-mr__team-score" { (number(team.score)) }
                        span class="slice-mr__meta" {
                            (fixed(team.accuracy * 100.0, 1)) "% · "
                            (t.count("mp-team-players", "{{count}} player", "{{count}} players", i64::from(team.players)))
                        }
                    }
                }
            }
            @if drawn { p class="slice-label slice-mr__drawn" { (t.s("mp-team-draw", "Drawn")) } }
        }
    }
}

/// The match's results, once this player's own run has ended: the server's standings as they are.
pub fn results(state: &State, _shared: &Shared) -> Html {
    if !state.run.as_ref().is_some_and(|run| run.finished) {
        return html! {};
    }
    let t = use_t("c-game");
    let results = state.standings.as_ref();
    let standings = results.map_or(&[][..], |results| &results.standings[..]);
    let pending = standings.iter().filter(|standing| !standing.finished).count() as i64;
    html! {
        div class="slice-results slice-mr absolute inset-0 z-70 flex items-center-safe justify-center-safe overflow-y-auto overscroll-contain bg-slice-bg/95 p-4" {
            div class="slice-mr__panel my-auto" {
                header class="slice-mr__head" {
                    h2 class="slice-display slice-mr__title" {
                        @if results.is_some() {
                            (t.s("match-results", "Match Results"))
                        } @else {
                            (t.s("waiting-for-players", "Waiting for Players…"))
                        }
                    }
                    @if pending > 0 {
                        p class="slice-label" { (t.count("players-did-not-finish", "{{count}} did not finish", "{{count}} did not finish", pending)) }
                    }
                }
                @if let Some(teams) = results.and_then(|results| results.teams.as_deref()) { (team_board(teams)) }
                ol class="slice-mr__list" {
                    @for standing in standings {
                        @let mine = standing.socket_id == state.self_id;
                        li data-key=(standing.user_id.as_deref().unwrap_or(&standing.socket_id)) class={ "slice-mr__row " (if mine { "is-self" } else { "" }) } {
                            span class="slice-mr__place" data-first=[(standing.finished && standing.place == 1).then_some("true")] {
                                @if standing.finished { (standing.place) } @else { (t.s("dnf", "DNF")) }
                            }
                            span class="slice-mr__who" {
                                span class="slice-mr__name" {
                                    (player_link(standing.user_id.as_deref(), &standing.name, ""))
                                    @if mine { span class="slice-mr__you" { (t.s("you-badge", "YOU")) } }
                                    @if let Some(team) = standing.team { (badge(team)) }
                                }
                                span class="slice-mr__meta" {
                                    @if standing.finished { (t.s("finished", "Finished")) } @else { (t.s("did-not-finish", "Did not finish")) }
                                    (modifier_words(&standing.modifiers, standing.score_multiplier))
                                }
                            }
                            span class="slice-mr__score" {
                                span class="slice-mr__figure" { (number(standing.score)) }
                                span class="slice-mr__meta" {
                                    (grade_for(standing.accuracy)) " · " (fixed(standing.accuracy * 100.0, 1)) "% · " (fixed(standing.max_combo, 0)) "x"
                                }
                            }
                        }
                    }
                    @if standings.is_empty() {
                        li class="slice-mr__empty" { (t.s("waiting-for-results", "Waiting for results…")) }
                    }
                }
                footer class="slice-mr__foot" {
                    button type="button" data-do=(on(Msg::LeaveMatch))
                        class=(button!("rounded-site border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 slice-btn-alt")) {
                        (t.s("leave", "LEAVE"))
                    }
                    @if state.is_host() {
                        button type="button" data-do=(on(Msg::Rematch)) disabled[state.connection != Connection::Connected]
                            class=(button!("rounded-site border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 slice-btn-primary")) {
                            (t.s("return-to-lobby", "Return to Lobby"))
                        }
                    } @else {
                        p class="slice-label slice-mr__wait" { (t.s("waiting-for-host", "Waiting for host to return to lobby…")) }
                    }
                }
            }
        }
    }
}
