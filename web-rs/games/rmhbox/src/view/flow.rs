//! The lobby page by its state (`app/routes/rmhbox/$lobbyId.tsx`): voting, settings, instructions, loading, countdown,
//! the game in its shell, and results.

use kit::{Html, html, number};
use rmhbox_rules::types::LobbyState;

use super::header::{Context, header};
use super::{act, in_game, link, lobby, modals, spinner, waiting};
use crate::app::{App, Msg, Status};
use crate::icons::icon;

pub fn page(app: &App, code: &str) -> Html {
    let t = app.t_r();
    if matches!(app.status, Status::Connecting | Status::Disconnected) && app.lobby().is_none() {
        return html! {
            div class="app-viewport" {
                (header(app, Context::Lobby, None))
                (waiting(app, t.s("connecting", "Connecting...")))
            }
        };
    }
    if app.status == Status::Error {
        return html! {
            div class="app-viewport" {
                (header(app, Context::Lobby, None))
                div class="flex flex-1 flex-col items-center justify-center-safe gap-4 overflow-y-auto p-4 text-center" {
                    div class="text-2xl text-app-danger" { (t.s("connection-error", "Connection error")) }
                    (link("/rmhbox", "rounded-app-sm bg-app-accent px-6 py-3 font-semibold text-app-accent-fg", html!((t.s("back-to-lobby", "Back to Lobby")))))
                }
            }
        };
    }
    let Some(lobby) = app.lobby() else {
        return html! {
            div class="app-viewport" {
                (header(app, Context::Lobby, None))
                (waiting(app, &t.with("joining-lobby", "Joining lobby {{lobbyId}}...", &[("lobbyId", &code)])))
            }
        };
    };
    let context = if in_game(lobby.state) { Context::Game } else { Context::Lobby };
    let title = lobby.current_game.as_ref().map(|g| g.display_name.as_str());
    let spectator = lobby.my_role == "spectator";
    html! {
        div class="app-viewport relative" {
            (header(app, context, title))
            div class="relative min-h-0 flex-1 overflow-y-auto" {
                @if spectator { (spectator_banner(app)) }
                @match lobby.state {
                    LobbyState::Waiting => (lobby::waiting_room(app)),
                    LobbyState::SessionResults => (session_results(app)),
                    _ => (phase(app)),
                }
            }
        }
    }
}

/// A game's phase, the same on the lobby's page and inside Discord.
pub(crate) fn phase(app: &App) -> Html {
    html! {
        @match app.lobby().map(|l| l.state) {
            Some(LobbyState::Voting) => (voting(app)),
            Some(LobbyState::GameSettings) => (settings_phase(app)),
            Some(LobbyState::Instructions) => (instructions(app)),
            Some(LobbyState::Preloading) => (preload(app)),
            Some(LobbyState::Countdown) => (countdown(app)),
            Some(LobbyState::Playing) => (playing(app)),
            Some(LobbyState::RoundResults) => (round_results(app)),
            _ => {},
        }
    }
}

pub(crate) fn spectator_banner(app: &App) -> Html {
    let t = &app.t;
    let Some(lobby) = app.lobby() else { return html!() };
    let mode = lobby.current_game.as_ref().and_then(|g| g.spectator_mode);
    let target = app.store.target.as_ref().filter(|target| {
        mode == Some(rmhbox_rules::types::SpectatorMode::CompetitiveIndividual)
            && !target.available_players.is_empty()
            && lobby.state == LobbyState::Playing
    });
    let join = matches!(lobby.state, LobbyState::Waiting | LobbyState::RoundResults);
    html! {
        div class="sticky top-0 z-30 flex min-h-12 flex-wrap items-center justify-center gap-4 border-b border-app-border bg-app-surface/50 px-4" {
            span class="flex items-center gap-1.5 text-sm font-medium text-app-text" {
                (icon("eye", "h-4 w-4")) (t.s("you-are-spectating", "You are spectating"))
            }
            @if let Some(target) = target {
                div class="relative" {
                    button type="button" data-do=(act(Msg::Spectators)) aria-expanded=(if app.spectators_open { "true" } else { "false" })
                        class="surface-card flex min-h-11 items-center gap-1.5 rounded-app-sm px-3 py-1 text-xs font-semibold text-app-text transition-colors hover:bg-app-surface-hover" {
                        (t.with("viewing-player", "Viewing: {{name}}", &[("name", &target.target_player_name)]))
                        (icon("chevron-down", "h-3 w-3"))
                    }
                    @if app.spectators_open {
                        div class="absolute top-full start-0 mt-1 min-w-40 rounded-app-sm app-glass py-1" {
                            @for player in &target.available_players {
                                button type="button" data-do=(act(Msg::Watch(player.user_id.clone())))
                                    class={ "block min-h-11 w-full px-3 py-1.5 text-start text-xs transition-colors hover:bg-app-surface-hover " (if player.user_id == target.target_player_id { "font-bold text-app-accent" } else { "text-app-text" }) } {
                                    (player.user_name)
                                    @if player.user_id == target.target_player_id { " ✓" }
                                }
                            }
                        }
                    }
                }
            }
            @if join {
                button type="button" data-do=(act(Msg::Join2))
                    class="min-h-11 rounded-app-sm bg-app-accent px-3 py-1 text-xs font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover" {
                    (t.s("join-as-player", "Join as Player"))
                }
            }
        }
    }
}

fn voting(app: &App) -> Html {
    let vote = &app.vote;
    let remaining =
        if vote.ends_at > 0.0 { ((vote.ends_at - app.clock) / 1000.0).ceil().max(0.0) } else { vote.duration };
    let most = vote.tallies.values().copied().fold(1.0, f64::max);
    html! {
        div class="mx-auto flex w-full max-w-2xl flex-col gap-6 p-4" {
            div class="flex items-center justify-center gap-2 text-lg font-bold text-app-text" role="timer" {
                (icon("timer", "h-5 w-5 text-app-accent"))
                span class=(if remaining <= 10.0 { "text-app-danger" } else { "" }) { (remaining as i64) "s" }
            }
            div class="grid gap-3" {
                @for c in &vote.candidates {
                    @let chosen = vote.selected.as_deref() == Some(c.minigame_id.as_str());
                    @let tally = vote.tallies.get(&c.minigame_id).copied().unwrap_or(0.0);
                    button type="button" data-key=(c.minigame_id) data-do=(act(Msg::Vote(c.minigame_id.clone())))
                        aria-pressed=(if chosen { "true" } else { "false" })
                        class={ "surface-card relative overflow-hidden rounded-app border p-4 text-start transition-colors " (if chosen { "border-app-accent bg-app-accent/10 ring-2 ring-app-accent" } else { "border-app-border hover:bg-app-surface-hover" }) } {
                        div class="flex items-start gap-3" {
                            (modals::game_icon(&c.icon, "h-6 w-6 shrink-0 text-app-accent"))
                            div class="min-w-0 flex-1" {
                                div class="flex items-center gap-2" {
                                    span class="font-semibold text-app-text" { (c.display_name) }
                                    span class={ "rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase " (match c.category.as_str() {
                                        "word" => "bg-app-info/20 text-app-info",
                                        "trivia" => "bg-app-success/20 text-app-success",
                                        "action" => "bg-app-danger/20 text-app-danger",
                                        "creative" => "bg-app-rare/20 text-app-rare",
                                        _ => "bg-app-surface-hover/20 text-app-text-muted",
                                    }) } { (c.category) }
                                }
                                p class="mt-0.5 text-xs text-app-text-muted" { (c.description) }
                            }
                            @if tally > 0.0 {
                                span class="shrink-0 rounded-full bg-app-accent/20 px-2 py-0.5 text-xs font-bold text-app-accent" { (tally as i64) }
                            }
                        }
                        div class="mt-2 h-1 w-full overflow-hidden rounded-full bg-app-border" {
                            div class="h-full w-full origin-left bg-app-accent transition-transform duration-300"
                                style={ "transform:scaleX(" (kit::js::short(tally / most)) ")" } {}
                        }
                    }
                }
            }
        }
    }
}

fn settings_phase(app: &App) -> Html {
    let t = &app.t;
    let Some(settings) = &app.store.settings else {
        return html! {
            div class="flex h-full items-center justify-center" {
                div class="text-center" {
                    div class="mb-3 text-xl text-app-text" { (t.s("loading-settings", "Loading settings…")) }
                    (spinner(t.s("loading-settings", "Loading settings…")))
                }
            }
        };
    };
    let host = app.is_host();
    let remaining = app.store.timer.map(|timer| timer.remaining).filter(|r| *r > 0);
    html! {
        div class="mx-auto flex min-h-full w-full max-w-lg flex-col items-center justify-center-safe gap-6 p-6" {
            div class="text-center" {
                h1 class="text-3xl font-bold text-app-text" style="font-family:var(--app-font-display)" {
                    (icon("settings", "me-2 inline h-7 w-7 text-app-accent"))
                    (settings.display_name)
                }
                p class="mt-2 text-sm text-app-text-muted" {
                    (if host {
                        t.s("host-adjust-settings", "Adjust settings before the game starts.")
                    } else {
                        t.s("guest-host-configuring", "The host is configuring game settings.")
                    })
                }
            }
            @if let Some(remaining) = remaining {
                div class={ "rounded-full border border-app-border px-4 py-1.5 text-sm font-bold " (if remaining <= 5 { "bg-app-danger text-app-bg" } else { "bg-app-surface text-app-text" }) } {
                    (t.with("starting-in", "Starting in {{remaining}}s", &[("remaining", &remaining)]))
                }
            }
            div class="w-full rounded-app app-glass p-4" { (modals::settings_form(app, host)) }
            @if host {
                button type="button" data-do=(act(Msg::ConfirmSettings))
                    class="flex min-h-11 items-center gap-2 rounded-app-sm bg-app-accent px-6 py-3 text-sm font-bold text-app-accent-fg transition-colors hover:bg-app-accent-hover" {
                    (icon("play", "h-4 w-4")) (t.s("confirm-and-start", "Confirm & Start"))
                }
            }
        }
    }
}

fn instructions(app: &App) -> Html {
    let t = &app.t;
    let Some(said) = &app.instructions else { return html!() };
    let timer = app.store.timer;
    let remaining = timer.map_or(said.duration_seconds, |t| t.remaining as f64);
    let total = timer.map_or(said.duration_seconds, |t| t.total as f64);
    let paused = timer.is_some_and(|t| t.paused);
    let heading = "mb-2 flex items-center gap-2 text-sm font-semibold uppercase tracking-wider text-app-text-muted";
    html! {
        div class="mx-auto flex w-full max-w-xl flex-col gap-6 p-6 text-app-text" {
            div class="h-1.5 w-full overflow-hidden rounded-full bg-app-border" {
                div class={ "h-full w-full origin-left " (if paused { "bg-app-warning" } else { "bg-app-accent transition-transform duration-1000 ease-linear" }) }
                    style={ "transform:scaleX(" (kit::js::short((remaining.max(0.0) / if total > 0.0 { total } else { 1.0 }).min(1.0))) ")" } {}
            }
            div class="text-center" {
                h2 class="text-3xl font-bold" { (said.title) }
                p class="mt-2 text-app-text-muted" { (said.description) }
            }
            @if !said.rules.is_empty() {
                div {
                    h3 class=(heading) { (icon("book-open", "h-4 w-4")) (t.s("rules", "Rules")) }
                    ul class="list-inside list-disc space-y-1 text-sm" { @for rule in &said.rules { li { (rule) } } }
                }
            }
            @if !said.tips.is_empty() {
                div {
                    h3 class=(heading) { (icon("lightbulb", "h-4 w-4")) (t.s("tips", "Tips")) }
                    ul class="list-inside list-disc space-y-1 text-sm text-app-text-muted" { @for tip in &said.tips { li { (tip) } } }
                }
            }
            @if app.is_host() {
                button type="button" data-do=(act(Msg::Skip))
                    class="surface-card mx-auto flex min-h-11 items-center gap-2 rounded-app-sm px-4 py-2 text-sm font-medium text-app-text-muted transition-colors hover:bg-app-surface-hover hover:text-app-text" {
                    (icon("skip-forward", "h-4 w-4")) (t.s("skip-instructions", "Skip Instructions"))
                }
            }
        }
    }
}

fn preload(app: &App) -> Html {
    let t = &app.t;
    let ready = app.preload.iter().filter(|p| p.ready).count();
    let total = app.preload.len();
    let progress = if total > 0 { ready as f64 / total as f64 } else { 0.0 };
    let said = t.count(
        "players-ready",
        "{{readyCount}} / {{total}} player ready",
        "{{readyCount}} / {{total}} players ready",
        total as i64,
    );
    let said = said.replace("{{readyCount}}", &ready.to_string()).replace("{{total}}", &total.to_string());
    html! {
        div class="mx-auto flex w-full max-w-md flex-col items-center gap-6 p-6 text-app-text" role="status" {
            (icon("loader-2", "h-10 w-10 animate-spin text-app-accent"))
            h2 class="text-xl font-bold" { (t.s("loading-game", "Loading Game…")) }
            div class="h-2 w-full overflow-hidden rounded-full bg-app-border" {
                div class="h-full w-full origin-left bg-app-accent transition-transform duration-500" style={ "transform:scaleX(" (kit::js::short(progress)) ")" } {}
            }
            span class="text-sm text-app-text-muted" { (said) }
            ul class="w-full space-y-1" {
                @for p in &app.preload {
                    li data-key=(p.user_id) class="flex items-center gap-2 text-sm" {
                        @if p.ready { (icon("check-circle-2", "h-4 w-4 text-app-success")) } @else { (icon("circle", "h-4 w-4 text-app-text-muted")) }
                        span class=(if p.ready { "text-app-text" } else { "text-app-text-muted" }) { (p.user_name) }
                    }
                }
            }
        }
    }
}

fn countdown(app: &App) -> Html {
    let value = app.store.timer.filter(|t| !t.infinite).map_or(app.countdown as i64, |t| t.remaining.max(0));
    html! {
        div class="flex h-full items-center justify-center" role="timer" aria-live="assertive" {
            div class="animate-pulse text-9xl font-bold text-app-accent" style="font-family:var(--app-font-display)" { (value) }
        }
    }
}

/// `GameShell` around the minigame.
fn playing(app: &App) -> Html {
    let t = &app.t;
    let Some(lobby) = app.lobby() else { return html!() };
    let seen = app.seen();
    let (Some(active), Some(seen)) = (&app.active, seen) else {
        let starting = app.t_r().s("starting-game", "Starting game...");
        return html! {
            div class="flex h-full items-center-safe justify-center-safe p-4" {
                div class="flex flex-col items-center gap-3 text-center" {
                    @if lobby.current_game.is_some() && app.active.is_none() && lobby.current_game.as_ref().is_some_and(|g| crate::games::Active::new(&g.minigame_id).is_none()) {
                        (icon("alert-circle", "h-10 w-10 text-app-danger"))
                        h3 class="text-lg font-bold text-app-danger" { (t.s("unknown-minigame", "Unknown Minigame")) }
                    } @else {
                        div class="text-xl text-app-text" { (starting) }
                        (spinner(app.t_r().s("loading", "Loading…")))
                    }
                }
            }
        };
    };
    let score = app
        .store
        .score
        .unwrap_or_else(|| lobby.players.iter().find(|p| p.user_id == lobby.my_user_id).map_or(0.0, |p| p.score));
    let next = app.is_host() && app.store.timer.is_some_and(|t| t.show_skip);
    let round = app.store.round.map(|(current, total)| {
        if total > 0 {
            t.with("round-current-of-total", "Round {{current}}/{{total}}", &[("current", &current), ("total", &total)])
        } else {
            t.with("turn-current", "Turn {{current}}", &[("current", &current)])
        }
    });
    html! {
        div class="flex h-full flex-col overflow-hidden bg-app-bg text-app-text" {
            main class="flex-1 overflow-y-auto p-4" style="scrollbar-gutter:stable both-edges" {
                div class="flex min-h-full items-start justify-center" data-key=(active.id()) { (active.view(&seen)) }
            }
            footer class="relative flex shrink-0 items-center border-t border-app-border px-4 py-1.5 pb-[calc(0.375rem+var(--safe-bottom))] ps-[calc(1rem+var(--safe-left))] pe-[calc(1rem+var(--safe-right))] text-sm" {
                span class="font-mono font-semibold" { (t.s("score-label", "Score:")) " " span class="text-app-accent" { (number(score)) } }
                div class="pointer-events-none absolute inset-0 flex items-center justify-center" {
                    @if next {
                        button type="button" data-do=(act(Msg::Skip))
                            class="pointer-events-auto flex min-h-11 animate-pulse items-center gap-1 rounded-full bg-app-accent px-4 py-1 text-xs font-semibold text-app-accent-fg transition hover:brightness-110 active:scale-95" {
                            (t.s("next", "Next")) (icon("chevron-right", "h-3.5 w-3.5"))
                        }
                    } @else if let Some(round) = round {
                        span class="rounded-full bg-app-surface px-2 py-0.5 text-xs font-medium text-app-text-muted" { (round) }
                    }
                }
                span class="ms-auto flex items-center gap-1 text-app-text-muted" { (icon("users", "h-4 w-4")) (lobby.players.len()) }
            }
        }
    }
}

fn player_link(user_id: &str, name: &str, class: &str) -> Html {
    link(&["/rmhbox/players/", user_id].concat(), class, html!((name)))
}

fn round_results(app: &App) -> Html {
    let t = &app.t;
    let Some(results) = &app.results else { return html!() };
    let top: Vec<_> = results.rankings.iter().take(3).collect();
    // Second, first, third.
    let order: Vec<(usize, _)> = if top.len() >= 3 {
        vec![(1, top[1]), (0, top[0]), (2, top[2])]
    } else {
        top.iter().copied().enumerate().collect()
    };
    let part = "mb-6 rounded-app app-glass p-4";
    let heading = "mb-2 text-sm font-semibold uppercase tracking-wider text-app-text-muted";
    let recipient = |id: &str| {
        results
            .rankings
            .iter()
            .find(|r| r.user_id == id)
            .map(|r| r.user_name.clone())
            .or_else(|| results.session_standings.iter().find(|s| s.user_id == id).map(|s| s.user_name.clone()))
            .unwrap_or_else(|| id.to_owned())
    };
    html! {
        div class="mx-auto flex w-full max-w-2xl flex-col p-6 text-app-text" data-key="results" {
            h2 class="mb-6 text-center text-2xl font-bold" { (t.s("results", "Results")) }
            div class="mb-6 flex items-end justify-center gap-4" {
                @for (place, player) in order {
                    div class="flex flex-col items-center gap-1" data-key=(player.user_id) {
                        span class={ "text-2xl font-bold " (if place == 1 { "text-app-text-muted" } else { "text-app-warning" }) } {
                            @if place == 0 { (icon("trophy", "h-6 w-6")) } @else { (icon("medal", "h-5 w-5")) }
                        }
                        (player_link(&player.user_id, &player.user_name, "text-sm font-semibold hover:text-app-accent hover:underline"))
                        span class="text-xs text-app-text-muted" {
                            (t.count("score-pts", "{{count}} pts", "{{count}} pts", player.score as i64))
                        }
                        div class={ "w-20 rounded-t-app-sm bg-app-accent " (["h-28", "h-20", "h-14"][place.min(2)]) " " (["opacity-100", "opacity-80", "opacity-60"][place.min(2)]) } {}
                    }
                }
            }
            @if !results.rankings.is_empty() {
                div class=(part) {
                    h3 class=(heading) { (t.s("all-players", "All Players")) }
                    ul class="space-y-1" {
                        @for p in &results.rankings {
                            li class="flex items-center justify-between text-sm" {
                                span {
                                    span class="me-2 font-mono text-app-text-muted" { (p.rank) "." }
                                    (player_link(&p.user_id, &p.user_name, "hover:text-app-accent hover:underline"))
                                }
                                span class="font-mono" { (number(p.score)) }
                            }
                        }
                    }
                }
            }
            @if !results.awards.is_empty() {
                div class=(part) {
                    h3 class={ "flex items-center gap-2 " (heading) } { (icon("award", "h-4 w-4")) (t.s("awards", "Awards")) }
                    ul class="space-y-2" {
                        @for award in &results.awards {
                            li class="flex items-center gap-3" {
                                (icon(&award.icon, "h-5 w-5"))
                                div {
                                    span class="font-semibold" { (award.title) }
                                    span class="mx-1 text-app-text-muted" { "—" }
                                    span class="text-sm text-app-accent" { (recipient(&award.user_id)) }
                                    p class="text-xs text-app-text-muted" { (award.description) }
                                }
                            }
                        }
                    }
                }
            }
            @if !results.session_standings.is_empty() {
                div class=(part) {
                    h3 class=(heading) { (t.s("session-standings", "Session Standings")) }
                    table class="w-full text-sm" {
                        thead {
                            tr class="text-start text-app-text-muted" {
                                th class="pb-1 text-start font-medium" { "#" }
                                th class="pb-1 text-start font-medium" { (t.s("player", "Player")) }
                                th class="pb-1 text-end font-medium" { (t.s("total", "Total")) }
                                th class="pb-1 text-end font-medium" { (t.s("wins", "Wins")) }
                            }
                        }
                        tbody {
                            @for s in &results.session_standings {
                                tr data-key=(s.user_id) class="border-t border-app-border" {
                                    td class="py-1 font-bold text-app-accent" { (s.rank) }
                                    td class="py-1" { (player_link(&s.user_id, &s.user_name, "hover:text-app-accent hover:underline")) }
                                    td class="py-1 text-end font-mono" { (number(s.total_score)) }
                                    td class="py-1 text-end font-mono" { (s.wins) }
                                }
                            }
                        }
                    }
                }
            }
            @if app.is_host() {
                div class="flex justify-center pt-2 pb-4" {
                    button type="button" data-do=(act(Msg::Skip))
                        class="flex min-h-11 animate-pulse items-center gap-2 rounded-app-sm bg-app-accent px-8 py-3 text-base font-semibold text-app-accent-fg transition hover:brightness-110 active:scale-95" {
                        (t.s("continue-to-lobby", "Continue to Lobby")) (icon("chevron-right", "h-5 w-5"))
                    }
                }
            }
        }
    }
}

fn session_results(app: &App) -> Html {
    let t = app.t_r();
    let session = app.session.as_ref();
    let part = "app-glass w-full rounded-app px-4 py-4";
    let row = "flex items-center justify-between rounded-app-sm bg-app-bg px-4 py-2";
    html! {
        div class="mx-auto flex min-h-full w-full max-w-2xl flex-col items-center justify-center-safe gap-4 px-4 py-6 md:gap-6 md:px-8" {
            h1 class="text-4xl font-bold" style="font-family:var(--app-font-display)" {
                (t.s("session-complete", "Session Complete!")) " " (icon("party-popper", "inline h-8 w-8"))
            }
            @if let Some(session) = session.filter(|s| !s.standings.is_empty()) {
                section class=(part) {
                    h2 class="mb-3 text-lg font-semibold text-app-accent" { (t.s("final-standings", "Final Standings")) }
                    div class="space-y-2" {
                        @for s in &session.standings {
                            div class=(row) {
                                div class="flex items-center gap-3" {
                                    span class="text-xl font-bold" style={ "color:" (match s.rank {
                                        1 => "var(--app-warning)",
                                        2 => "var(--site-podium-silver)",
                                        3 => "var(--site-podium-bronze)",
                                        _ => "var(--app-text-muted)",
                                    }) } { "#" (s.rank) }
                                    span class="font-semibold" { (s.user_name) }
                                }
                                div class="flex items-center gap-4 text-sm" {
                                    span class="text-app-text-muted" { (s.wins) " " (if s.wins == 1 { "win" } else { "wins" }) }
                                    span class="font-bold text-app-accent" { (number(s.total_score)) " " (t.s("pts", "pts")) }
                                }
                            }
                        }
                    }
                }
            }
            @if let Some(session) = session.filter(|s| !s.match_history.is_empty()) {
                section class=(part) {
                    h2 class="mb-3 text-lg font-semibold text-app-accent" { (t.s("match-history", "Match History")) }
                    div class="space-y-2" {
                        @for m in &session.match_history {
                            div class={ (row) " text-sm" } {
                                div {
                                    span class="font-semibold" { (m.minigame_display_name) }
                                    span class="ms-2 text-app-text-muted" { "· " (t.count("player-count", "{{count}} player", "{{count}} players", m.player_count)) }
                                }
                                span class="flex items-center gap-1 text-app-success" {
                                    (icon("trophy", "h-3.5 w-3.5")) " " (m.winner_user_name.as_deref().unwrap_or("N/A"))
                                }
                            }
                        }
                    }
                }
            }
            button type="button" data-do=(act(Msg::BackToLobby))
                class="rounded-app-sm bg-app-accent px-8 py-3 font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover" {
                (t.s("back-to-lobby", "Back to Lobby"))
            }
        }
    }
}
