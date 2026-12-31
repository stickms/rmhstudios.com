//! Watching (`SpectatorView.tsx`): no chart, no engine; the room and its scores as the hub says them.

use kit::{Html, html, number, use_t};

use super::parts::{self as p, GHOST, fixed, icon, on, team_name, team_word};
use super::{Connection, Msg, State};
use crate::engine::net::events::{LobbyState, TeamId};

fn badge(team: TeamId, compact: bool) -> Html {
    let color = if team == TeamId::A { "bg-blue-500/20 text-blue-500" } else { "bg-orange-500/20 text-orange-500" };
    let size = if compact { "text-[9px] px-1.5 py-0.5" } else { "text-[10px] px-2 py-0.5" };
    html! {
        span class={ "inline-block font-black uppercase tracking-widest rounded-full shrink-0 " (size) " " (color) } data-team=(team_word(team)) {
            (team_name(team))
        }
    }
}

fn where_it_is(state: &State) -> Html {
    let t = use_t("r-slice-it");
    if state.connection != Connection::Connected {
        return html! {
            span class="inline-flex items-center gap-1.5 text-[10px] font-black uppercase tracking-widest text-amber-500" role="status" {
                (icon(p::LOADER, "w-3 h-3 animate-spin"))
                (t.s("mp-spec-reconnecting", "Reconnecting…"))
            }
        };
    }
    let label = match state.lobby.as_ref().map(|lobby| lobby.state) {
        Some(LobbyState::Playing) => t.s("mp-spec-state-playing", "Racing"),
        Some(LobbyState::Countdown) => t.s("mp-spec-state-countdown", "Starting"),
        Some(LobbyState::Loading) => t.s("mp-spec-state-loading", "Loading"),
        Some(LobbyState::Results) => t.s("mp-spec-state-results", "Results"),
        _ => t.s("mp-spec-state-waiting", "In lobby"),
    };
    html! { span class="text-[10px] font-black uppercase tracking-widest text-slice-text-light" { (label) } }
}

pub fn view(state: &State, code: &str) -> Html {
    let t = use_t("r-slice-it");
    let lobby = state.lobby.as_ref();
    let playing = lobby.is_some_and(|lobby| lobby.state == LobbyState::Playing);
    let mut rows: Vec<_> = lobby
        .map(|lobby| lobby.players.iter().filter(|player| !player.spectating))
        .into_iter()
        .flatten()
        .map(|player| (player, state.live.iter().find(|score| score.socket_id == player.socket_id)))
        .collect();
    if playing {
        kit::js::sort_few(&mut rows, |(_, score)| -(score.map_or(0.0, |s| s.score) as i64));
    }
    let total = |team| {
        rows.iter()
            .filter(|(player, _)| player.team == Some(team))
            .map(|(_, s)| s.map_or(0.0, |s| s.score))
            .sum::<f64>()
    };
    let results = lobby.filter(|lobby| lobby.state == LobbyState::Results).and(state.standings.as_ref());
    html! {
        div class="absolute inset-0 z-60 flex flex-col bg-slice-bg text-slice-text" {
            header class="flex items-center justify-between gap-3 px-4 py-3 border-b border-slice-shadow-dark/30 shrink-0" {
                span class="flex items-center gap-2 min-w-0" {
                    (icon(p::EYE, "w-5 h-5 text-blue-500 shrink-0"))
                    span class="min-w-0" {
                        span class="block font-black uppercase tracking-widest text-xs text-slice-text-light" { (t.s("mp-spectating-lobby", "Spectating")) }
                        span class="block font-mono font-black tracking-widest text-blue-500 truncate" { (code) }
                    }
                }
                span class="flex items-center gap-3 shrink-0" {
                    (where_it_is(state))
                    button type="button" class={ (GHOST) " text-slice-text-muted" } data-do=(on(Msg::StopWatching)) { (t.s("mp-stop-watching", "Stop watching")) }
                }
            }
            div class="flex-1 min-h-0 overflow-y-auto p-4 space-y-4" {
                section class="bg-slice-bg p-4 rounded-2xl border border-slice-border" {
                    @if let Some(song) = lobby.and_then(|lobby| lobby.song.as_ref()) {
                        h2 class="font-black text-lg truncate" { (song.title) }
                        p class="text-xs text-slice-text-muted truncate" { (song.artist) }
                    } @else {
                        p class="text-slice-text-light italic text-sm" { (t.s("mp-spec-no-song", "The host has not picked a track yet.")) }
                    }
                }
                @if lobby.is_some_and(|lobby| lobby.teams_enabled) {
                    section class="grid grid-cols-2 gap-3" {
                        @for team in [TeamId::A, TeamId::B] {
                            div class="p-4 rounded-2xl bg-slice-bg border border-slice-border" {
                                (badge(team, false))
                                span class="block mt-1 text-2xl font-black tabular-nums text-slice-text" { (number(total(team))) }
                            }
                        }
                    }
                }
                section class="space-y-2" {
                    h3 class="flex items-center gap-2 font-bold text-xs text-slice-text-light uppercase tracking-widest" {
                        (icon(p::USERS, "w-3.5 h-3.5"))
                        @if playing { (t.s("mp-spec-board", "Live scores")) } @else { (t.s("mp-spec-roster", "In the lobby")) }
                    }
                    @if rows.is_empty() {
                        p class="text-sm text-slice-text-light italic py-6 text-center" { (t.s("mp-spec-empty", "Nobody is racing yet.")) }
                    } @else {
                        ol class="space-y-2" {
                            @for (index, (player, score)) in rows.iter().enumerate() {
                                li data-key=(if player.socket_id.is_empty() { &player.name } else { &player.socket_id })
                                    class={ "flex items-center gap-3 p-3 rounded-xl bg-slice-bg border border-slice-border " (if player.disconnected { "opacity-50" } else { "" }) } {
                                    @if playing {
                                        span class="w-6 shrink-0 text-center text-sm font-black text-slice-text-light" { "#" (index + 1) }
                                    }
                                    span class="flex-1 min-w-0" {
                                        span class="flex items-center gap-2" {
                                            span class="font-bold truncate" { (player.name) }
                                            @if player.is_host { (icon(p::CROWN, "w-3.5 h-3.5 text-yellow-500 shrink-0")) }
                                            @if let Some(team) = player.team { (badge(team, true)) }
                                            @if score.is_some_and(|score| score.done) { (icon(p::CIRCLE_CHECK, "w-3.5 h-3.5 text-green-500 shrink-0")) }
                                        }
                                        @if playing {
                                            span class="block text-[11px] font-bold text-slice-text-muted font-mono" {
                                                (fixed(score.map_or(0.0, |s| s.combo), 0)) "x · " (fixed(score.map_or(0.0, |s| s.accuracy) * 100.0, 1)) "%"
                                            }
                                        } @else {
                                            span class="block text-[11px] font-bold text-slice-text-light uppercase tracking-widest" {
                                                @if player.ready || player.is_host { (t.s("mp-spec-ready", "Ready")) } @else { (t.s("mp-spec-not-ready", "Not ready")) }
                                            }
                                        }
                                    }
                                    @if playing {
                                        span class="text-lg font-black text-blue-600 tabular-nums shrink-0" { (number(score.map_or(0.0, |s| s.score))) }
                                    }
                                }
                            }
                        }
                    }
                }
                @if let Some(results) = results {
                    section class="space-y-2" {
                        h3 class="font-bold text-xs text-slice-text-light uppercase tracking-widest" { (t.s("mp-spec-results", "Final standings")) }
                        @if let Some(teams) = &results.teams {
                            ul class="grid grid-cols-2 gap-3 mb-2" {
                                @for total in teams {
                                    li class={ "p-3 rounded-xl bg-slice-bg border border-slice-border " (if total.place == 1 { "ring-2 ring-yellow-500/50" } else { "" }) } {
                                        (badge(total.team, false))
                                        span class="block text-xl font-black tabular-nums" { (number(total.score)) }
                                        span class="block text-[10px] font-bold text-slice-text-light font-mono" {
                                            (fixed(total.accuracy * 100.0, 1)) "% · "
                                            (t.count("mp-team-players", "{{count}} player", "{{count}} players", i64::from(total.players)))
                                        }
                                    }
                                }
                            }
                        }
                        ol class="space-y-1" {
                            @for standing in &results.standings {
                                li class="flex items-center gap-3 px-3 py-2 rounded-xl bg-slice-bg border border-slice-border" {
                                    span class="w-6 text-center text-sm font-black text-slice-text-light" { "#" (standing.place) }
                                    span class="flex-1 min-w-0 font-bold truncate" { (standing.name) }
                                    span class="font-black tabular-nums" { (number(standing.score)) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
