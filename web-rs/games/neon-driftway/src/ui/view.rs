//! `NeonDriftwayUI.tsx` and the parts of `NeonDriftwayGame.tsx` that are markup: the menu, the tracks, the results, the
//! friend picker.

use kit::{Html, act, html, number, use_t};

use super::device::Gyro;
use super::{Driftway, Msg, Screen, View, hud, livery_editor, lobby, moment, photo};
use crate::engine::constants::{ICONS, KMH_PER_UNIT, level};
use crate::engine::game::{RunStats, round};
use crate::engine::ghost::Mode;

/// One of the React page's icons, with its class.
pub fn svg(markup: &str, class: &str) -> Html {
    Html::from_already_escaped(markup.replace("@class@", class))
}

/// `m:ss`.
pub fn clock(ms: f64) -> String {
    let seconds = (ms / 1000.0).floor() as i64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// `formatDurationMs`.
fn duration(ms: f64) -> String {
    let seconds = round(ms / 1000.0) as i64;
    let minutes = seconds / 60;
    if minutes > 0 { format!("{minutes}m {}s", seconds % 60) } else { format!("{}s", seconds % 60) }
}

pub const OVERLAY: &str = "app-safe-pad absolute inset-0 flex items-center-safe justify-center-safe z-40 pointer-events-auto backdrop-blur-sm overflow-y-auto overscroll-contain";
pub const BUTTON: &str = "inline-flex min-h-11 items-center justify-center gap-2 rounded-md px-4 py-2 text-sm font-bold transition-colors disabled:opacity-50";

pub fn page(game: &Driftway) -> Html {
    let t = use_t("c-neon-driftway");
    if !game.device.webgl {
        return html! {
            div data-key="no-webgl" class="flex h-dvh w-full items-center justify-center bg-black px-6 text-center" {
                div class="max-w-sm space-y-3" {
                    h2 class="text-xl font-black tracking-tight text-cyan-400" { (t.s("webgl-required-title", "3D not available")) }
                    p class="text-sm text-zinc-400" { (t.s("webgl-required-body", "Neon Driftway needs WebGL, and this browser could not start it. Try a different browser, or enable hardware acceleration in your settings.")) }
                    a href="/games" class={ (BUTTON) " bg-zinc-800 text-white" } { (t.s("quit", "Quit")) }
                }
            }
        };
    }
    html! {
        div class="relative flex h-dvh w-full flex-col overflow-hidden bg-black" {
            canvas data-canvas data-pointer="canvas" data-key="road" class="absolute inset-0 block h-full w-full touch-none" {}
            (hud::hud(game))
            @if game.stereo() {
                button type="button" data-key="exit-vr" data-do=(act(&Msg::SelectView(View::Gyro))) class="absolute left-1/2 top-2 z-50 min-h-11 -translate-x-1/2 rounded-full border border-white/25 bg-black/70 px-3 py-1 text-[11px] font-bold tracking-wider text-white/80 backdrop-blur-sm" {
                    (t.s("exit-vr", "EXIT VR"))
                }
            }
            (hud::touch(game))
            (photo::panel(game))
            @if game.lost {
                div data-key="lost" role="alert" class="absolute inset-0 z-[70] flex flex-col items-center justify-center gap-3 bg-black/80 px-6 text-center" {
                    p class="max-w-xs text-sm text-white/80" { (t.s("context-lost", "The browser reset the graphics. They should come back on their own.")) }
                    button type="button" data-do=(act(&Msg::Reload)) class="min-h-11 rounded bg-white/15 px-4 py-2 text-sm font-bold text-white" { (t.s("context-lost-reload", "Reload")) }
                }
            }
            @if game.driving() && game.assist.active { (assist_line(game)) }
            (match game.screen {
                Screen::Menu => menu(game),
                Screen::LevelSelect => level_select(game),
                Screen::GameOver => result(game, false),
                Screen::LevelComplete => result(game, true),
                Screen::Multiplayer => lobby::view(game),
                Screen::RaceOver => lobby::race_over(game),
                Screen::Playing | Screen::Racing => html! {},
            })
            (picker(game))
            (livery_editor::view(&game.livery, game.signed_in()))
            @if let Some((said, n)) = &game.notice {
                p data-key={ "notice-" (n) } role="status" class="pointer-events-none absolute inset-x-0 bottom-4 z-[70] mx-auto w-fit max-w-[90%] rounded-md border border-zinc-600 bg-zinc-900 px-4 py-2 text-center text-sm text-white" { (said) }
            }
        }
    }
}

fn assist_line(game: &Driftway) -> Html {
    let t = use_t("driftway-laundry-assists");
    let flags = game.assist;
    html! {
        p data-key="assist" role="status" aria-live="polite" class="pointer-events-none absolute inset-x-0 bottom-3 z-30 px-4 text-center font-mono text-[11px] text-zinc-300" {
            @if game.screen == Screen::Racing {
                (t.s("driftway-online-line", "Assists on for what you see. Races are not ranked either way."))
            } @else if flags.speed_scale < 1.0 {
                (t.with("driftway-run-line-slow", "Assisted, not ranked. Speed floor {{percent}}%.", &[("percent", &(round(flags.speed_scale * 100.0) as i64))]))
            } @else {
                (t.s("driftway-run-line", "Assisted, not ranked."))
            }
        }
    }
}

fn view_panel(game: &Driftway) -> Html {
    // Without a motion sensor there is one mode, and nothing to choose.
    if !game.device.motion {
        return html! {};
    }
    let t = use_t("c-neon-driftway");
    let modes = [
        (
            View::Gyro,
            t.s("mode-gyro", "Gyro"),
            t.s("mode-gyro-hint", "One screen. Move your device to look around as you drive."),
            ICONS.compass,
        ),
        (
            View::Vr,
            t.s("mode-vr", "VR"),
            t.s("mode-vr-hint", "Split screen for a headset or phone viewer. Turn your head to steer; tap to boost."),
            ICONS.glasses,
        ),
        (
            View::Fixed,
            t.s("mode-fixed", "Fixed"),
            t.s("mode-fixed-hint", "Camera locked straight ahead. No motion needed."),
            ICONS.eye,
        ),
    ];
    let hint = modes.iter().find(|mode| mode.0 == game.view_mode).map_or(modes[2].2, |mode| mode.2);
    let status = if game.view_mode == View::Fixed {
        t.s("gyro-off", "Head look is off — the camera stays locked forward.")
    } else {
        match game.gyro {
            Gyro::Active => t.s("gyro-active", "Motion sensor live. Press C or tap recenter to face forward again."),
            Gyro::Denied => t.s("gyro-denied", "Motion access was declined, so the camera stays locked forward. You can allow it in your browser settings."),
            Gyro::Unavailable => t.s("gyro-unavailable", "No motion sensor here — the camera stays locked forward."),
            _ => t.s("gyro-waiting", "Waiting for the motion sensor…"),
        }
    };
    html! {
        div data-key="views" class="space-y-2 rounded-lg border border-zinc-700 bg-black/60 p-3 text-start" {
            div class="flex items-center justify-between gap-2" {
                span class="text-xs font-bold uppercase tracking-wider text-zinc-400" { (t.s("view-mode", "View")) }
                @if game.headset {
                    span class="rounded-full bg-purple-500/25 px-2 py-0.5 text-[10px] font-bold tracking-wider text-purple-200" { (t.s("headset-detected", "HEADSET DETECTED")) }
                }
            }
            div role="radiogroup" aria-label=(t.s("view-mode", "View")) class="flex gap-1.5" {
                @for (id, label, _, mark) in modes {
                    @let on = id == game.view_mode;
                    button type="button" role="radio" aria-checked=(if on { "true" } else { "false" }) data-do=(act(&Msg::SelectView(id)))
                        class={ "flex min-h-11 flex-1 flex-col items-center gap-1 rounded border px-2 py-2 transition-colors " (if on { "border-cyan-400 bg-cyan-500/20 text-cyan-200" } else { "border-zinc-700 bg-zinc-900/70 text-zinc-400 hover:border-zinc-500" }) } {
                        (svg(&mark, "h-4 w-4"))
                        span class="text-xs font-bold" { (label) }
                    }
                }
            }
            p class="text-[11px] text-zinc-400" { (hint) }
            p class="flex items-start gap-1.5 text-[11px] text-zinc-400" {
                (svg(&ICONS.compass, "mt-0.5 h-3 w-3 shrink-0"))
                span { (status) }
            }
        }
    }
}

fn board(game: &Driftway, title: &str, most: usize) -> Html {
    html! {
        @if !game.board.is_empty() {
            div data-key="board" class="rounded-lg border border-zinc-700 bg-black/60 p-3" {
                div class="mb-2 flex items-center gap-2" {
                    (svg(&ICONS.trophy, "w-4 h-4 text-yellow-400"))
                    span class="text-xs font-bold uppercase tracking-wider text-zinc-400" { (title) }
                }
                ol class="max-h-32 space-y-1 overflow-y-auto" {
                    @for (i, row) in game.board.iter().take(most).enumerate() {
                        li class="flex justify-between text-xs" {
                            span class="text-zinc-400" { "#" (i + 1) " " bdi { (row.username) } }
                            span class="font-bold text-cyan-300 tabular-nums" { (number(row.high_score)) }
                        }
                    }
                }
            }
        }
    }
}

fn menu(game: &Driftway) -> Html {
    let t = use_t("c-neon-driftway");
    html! {
        div data-key="menu" class={ (OVERLAY) " bg-black/70" } {
            div class="max-w-md space-y-4 px-4 py-6 text-center sm:space-y-6" {
                h1 class="text-3xl font-black tracking-tighter text-transparent bg-clip-text bg-linear-to-r from-cyan-400 via-white to-red-500 sm:text-5xl" { "NEON DRIFTWAY" }
                p class="text-xs text-zinc-400 sm:text-sm" { (t.s("menu-tagline", "First-person highway survival racer. Take the wheel, look around the cockpit as you drive, and chase the leaderboard.")) }
                div class="flex flex-col gap-3" {
                    @if !game.signed_in() {
                        button type="button" data-do=(act(&Msg::SignIn)) class={ (BUTTON) " w-full bg-zinc-800 text-white hover:bg-zinc-700" } { (t.s("sign-in-to-play", "Sign In to Play")) }
                    } @else {
                        button type="button" data-do=(act(&Msg::ToLevels)) class={ (BUTTON) " w-full bg-linear-to-r from-cyan-500 to-red-500 py-3 text-lg text-black" } {
                            (svg(&ICONS.play, "w-5 h-5")) (t.s("play", "Play"))
                        }
                        button type="button" data-do=(act(&Msg::Livery(livery_editor::Msg::Open))) class={ (BUTTON) " w-full border border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle" } {
                            (svg(&ICONS.palette, "w-4 h-4")) (use_t("f-action").s("ndw-livery-open", "Livery"))
                        }
                        (assist_menu(game))
                        @if game.has_hub {
                            button type="button" data-do=(act(&Msg::MultiplayerMenu)) class={ (BUTTON) " w-full border border-site-border bg-linear-to-r from-purple-500 to-cyan-500 py-3 text-white" } {
                                (svg(&ICONS.users, "w-5 h-5")) (t.s("multiplayer", "Multiplayer"))
                            }
                        }
                    }
                    a href="/games" class={ (BUTTON) " w-full border border-site-border bg-zinc-800 py-3 text-white hover:bg-zinc-700" } {
                        (svg(&ICONS.log_out, "w-5 h-5")) (t.s("quit", "Quit"))
                    }
                }
                (view_panel(game))
                (board(game, t.s("top-scores", "Top Scores"), 5))
                div class="space-y-1 text-[11px] text-zinc-400 sm:text-xs" {
                    p class="hidden sm:block" { (t.s("keyboard-controls", "W/↑ accelerate · A/D or ←/→ steer · S/↓ brake · Shift boost · C recenter view · Esc pause")) }
                    p class="sm:hidden" { (t.s("touch-controls-hint", "Touch controls appear during gameplay")) }
                }
            }
        }
    }
}

fn assist_menu(game: &Driftway) -> Html {
    let t = use_t("game-assists");
    html! {
        div class="space-y-1 text-xs text-zinc-300" {
            @if game.assists_on {
                p role="status" {
                    (t.s("start-notice", "Assists on: this run will not be ranked.")) " "
                    a href="/settings/game-assists" class="underline" { (t.s("start-notice-link", "Change assists")) }
                }
            }
            p { a href="/settings/game-assists" class="underline hover:text-white" { (use_t("driftway-laundry-assists").s("settings-link", "Game assists")) } }
        }
    }
}

fn level_select(game: &Driftway) -> Html {
    let t = use_t("c-neon-driftway");
    let ghost = match game.ghost_mode {
        Mode::Pb => t.s("ghost-mode-pb", "Ghost: your best"),
        Mode::Top => t.s("ghost-mode-top", "Ghost: world #1"),
        Mode::Friend => use_t("friend-ghosts").s("ghost-mode", "Ghost: a friend"),
        Mode::Off => t.s("ghost-mode-off", "Ghost: off"),
    };
    html! {
        div data-key="levels" class={ (OVERLAY) " bg-black/70" } {
            div class="w-full max-w-lg space-y-3 px-4 py-6 sm:space-y-4" {
                button type="button" data-do=(act(&Msg::ToMenu)) class="flex min-h-11 items-center gap-1 text-xs text-zinc-400 transition-colors hover:text-white sm:text-sm" {
                    (svg(&ICONS.arrow_left, "w-4 h-4 rtl:rotate-180")) (t.s("back", "Back"))
                }
                h2 class="text-center text-2xl font-black tracking-tight text-white sm:text-3xl" { (t.s("select-level", "SELECT LEVEL")) }
                button type="button" data-do=(act(&Msg::CycleGhost)) class="mx-auto flex min-h-11 items-center gap-2 rounded-full border border-zinc-600 bg-zinc-900/80 px-3 py-1.5 text-xs text-zinc-300 transition-colors hover:border-cyan-500 hover:text-white" aria-label={ (t.s("ghost-toggle-aria", "Change race ghost")) ": " (ghost) } {
                    (svg(&ICONS.ghost, "h-3.5 w-3.5")) (ghost)
                }
                div class="grid gap-3" {
                    @for id in [1_u8, 2, 3] {
                        @let track = level(id);
                        @let open = game.unlocked.has(id);
                        button type="button" data-do=(act(&Msg::StartLevel(id))) disabled[!open]
                            class={ "relative rounded-lg border p-4 text-start transition-colors " (if open { "cursor-pointer border-zinc-600 bg-zinc-900/80 hover:border-cyan-500" } else { "cursor-not-allowed border-zinc-800 bg-zinc-900/40 opacity-50" }) } {
                            div class="flex items-center justify-between gap-3" {
                                div {
                                    div class="text-lg font-bold text-white" { (t.with("level-name", "Level {{id}}: {{name}}", &[("id", &id), ("name", &track.name)])) }
                                    div class="mt-0.5 text-xs text-zinc-400" { (track.subtitle) }
                                    div class="mt-1 text-xs text-zinc-400" {
                                        "HP: " (track.hp) " · "
                                        @if track.grip_enabled { (t.s("grip-system", "Grip system")) }
                                        @else if track.headlights_enabled { (t.s("headlights", "Headlights")) }
                                        @else { (t.s("standard", "Standard")) }
                                    }
                                }
                                @if open {
                                    div class="rounded-full bg-cyan-500 px-3 py-1 text-xs font-bold text-black" { (t.s("go", "GO")) }
                                } @else {
                                    (svg(&ICONS.lock, "w-5 h-5 text-zinc-500"))
                                }
                            }
                        }
                    }
                }
                p class="text-center text-[10px] text-zinc-400 sm:text-xs" { (t.s("unlock-hint", "Drive 1,500m on a level to complete it and unlock the next")) }
            }
        }
    }
}

fn figures(stats: &RunStats) -> Html {
    let t = use_t("c-neon-driftway");
    let cell = |label: &str, value: String, colour: &str| {
        html! {
            div {
                div class="text-xs text-zinc-400" { (label) }
                div class={ "text-lg font-bold " (colour) } { (value) }
            }
        }
    };
    let track = level(stats.level);
    html! {
        div class="space-y-3 rounded-lg border border-zinc-700 bg-zinc-900/80 p-5" {
            div class="text-center" {
                div class="text-xs uppercase tracking-wider text-zinc-400" { (t.s("score", "Score")) }
                div class="text-3xl font-black text-cyan-400 tabular-nums" { (number(stats.score)) }
            }
            div class="grid grid-cols-2 gap-3 text-center" {
                (cell(t.s("distance", "Distance"), format!("{}m", number(stats.distance)), "text-white"))
                (cell(t.s("time", "Time"), clock(stats.time_survived_ms), "text-white"))
                (cell(t.s("top-speed", "Top Speed"), format!("{} km/h", round(stats.max_speed * KMH_PER_UNIT) as i64), "text-white"))
                (cell(t.s("close-calls", "Close Calls"), stats.close_calls.to_string(), "text-yellow-400"))
            }
            div class="text-center text-xs text-zinc-400" { (t.with("level-name", "Level {{id}}: {{name}}", &[("id", &stats.level), ("name", &track.name)])) }
        }
    }
}

/// `SessionHighlight`: the run's best moment, and what the score means against the player's own.
fn highlight(game: &Driftway, stats: &RunStats) -> Html {
    let t = use_t("c-neon-driftway");
    let said = use_t("c-game");
    let (label, value) = if stats.close_calls > 0 {
        (t.s("close-calls", "Close Calls"), stats.close_calls.to_string())
    } else {
        (t.s("top-speed", "Top Speed"), format!("{} km/h", round(stats.max_speed * KMH_PER_UNIT) as i64))
    };
    let record =
        game.moment.as_ref().map(|moment| match (moment.kind.as_str(), moment.previous.number, moment.score.number) {
            ("first-score", ..) => said.s("session-first-score", "Your first score on the board.").to_owned(),
            (_, Some(previous), Some(score)) => said
                .with(
                    "session-new-best",
                    "A new personal best, {{delta}} past your last one.",
                    &[("delta", &number((score - previous).abs()))],
                )
                .into_owned(),
            _ => said.s("session-new-best-plain", "A new personal best.").to_owned(),
        });
    html! {
        div class="space-y-1 text-center text-white" {
            p {
                span class="block text-xs opacity-70" { (said.s("session-best-moment", "Best moment")) }
                span class="block text-lg font-semibold tabular-nums" { (label) ": " (value) }
            }
            @if let Some(record) = record { p class="text-sm opacity-80" { (record) } }
        }
    }
}

fn result(game: &Driftway, complete: bool) -> Html {
    let t = use_t("c-neon-driftway");
    let Some(stats) = &game.stats else { return html! {} };
    let first = if complete {
        (Msg::Continue, t.s("continue-endless", "Continue Endless"), "bg-linear-to-r from-purple-600 to-pink-600", None)
    } else {
        (Msg::Restart, t.s("restart", "Restart"), "bg-cyan-600 hover:bg-cyan-700", Some(ICONS.rotate))
    };
    html! {
        (moment::card(game))
        (moment::sheet(game))
        div data-key=(if complete { "complete" } else { "crashed" }) role="region" aria-live="polite" class={ (OVERLAY) " bg-black/80" } {
            div class="w-full max-w-md space-y-3 px-4 py-6 sm:space-y-4" {
                h2 class={ "text-center text-3xl font-black tracking-tight sm:text-4xl " (if complete { "text-green-400" } else { "text-red-500" }) } {
                    (if complete { t.s("level-complete", "LEVEL COMPLETE!") } else { t.s("crashed", "CRASHED") })
                }
                @if !complete { (highlight(game, stats)) }
                (figures(stats))
                @if !game.signed_in() {
                    button type="button" data-do=(act(&Msg::SignIn)) class={ (BUTTON) " w-full bg-blue-600 text-white hover:bg-blue-700" } { (t.s("sign-in-to-submit", "Sign In to Submit Score")) }
                } @else if game.ranked != Some(false) {
                    p class="text-center text-xs text-green-400" {
                        @if game.submitted { (t.s("score-submitted", "Score submitted!")) } @else { (t.s("submitting-score", "Submitting score…")) }
                    }
                }
                @if game.ranked == Some(false) {
                    p role="status" class="text-center text-xs text-amber-300" { (use_t("driftway-laundry-assists").s("assisted-not-ranked", "Assisted, not ranked")) }
                }
                div class="flex gap-2" {
                    button type="button" data-do=(act(&first.0)) class={ (BUTTON) " flex-1 text-white " (first.2) } {
                        @if let Some(mark) = first.3 { (svg(&mark, "w-4 h-4")) }
                        (first.1)
                    }
                    button type="button" data-do=(act(&Msg::ToLevels)) class={ (BUTTON) " flex-1 border border-zinc-600 text-zinc-300 hover:bg-zinc-800" } { (t.s("level-select", "Level Select")) }
                }
                @if complete {
                    p class="text-center text-xs text-zinc-400" { (t.s("endless-mode-hint", "Endless mode ramps difficulty beyond the normal cap")) }
                } @else {
                    (board(game, t.s("leaderboard", "Leaderboard"), 10))
                }
            }
        }
    }
}

fn picker(game: &Driftway) -> Html {
    let Some(picker) = &game.picker else { return html! {} };
    let t = use_t("friend-ghosts");
    let current = game.friends.get(picker.level);
    html! {
        div data-key="picker" class="absolute inset-0 z-50 flex items-center justify-center bg-black/70 p-4" {
            div role="dialog" aria-modal="true" aria-labelledby="picker-title" class="max-h-[90dvh] w-full max-w-md space-y-3 overflow-y-auto rounded-lg border border-zinc-700 bg-zinc-900 p-4 text-white" {
                div class="flex items-start justify-between gap-3" {
                    h2 id="picker-title" class="text-lg font-bold" { (t.s("title", "Race a friend")) }
                    button type="button" data-do=(act(&Msg::ClosePicker)) class="min-h-11 min-w-11 rounded text-xl text-zinc-400 hover:text-white" aria-label=(use_t("c-neon-driftway").s("back", "Back")) { "×" }
                }
                p class="text-sm text-zinc-400" { (t.with("description", "Friends who follow you back and have a ghost on level {{level}}, fastest first.", &[("level", &picker.level)])) }
                @if !game.signed_in() {
                    p class="text-center text-sm" { (t.s("signed-out", "Sign in to race friends")) }
                } @else {
                    @match &picker.list {
                        None => {
                            p role="status" class="text-center text-sm text-zinc-400" { (t.s("loading", "Loading friends")) "…" }
                        }
                        Some(Err(())) => {
                            div class="space-y-2 text-center" {
                                p class="text-sm" { (t.s("error", "Friends could not be loaded")) }
                                button type="button" data-do=(act(&Msg::RetryFriends)) class={ (BUTTON) " bg-zinc-700" } { (t.s("retry", "Try again")) }
                            }
                        }
                        Some(Ok(friends)) => {
                            @if let Some(gone) = current.filter(|c| !friends.iter().any(|f| f.user_id == c.user_id)) {
                                p dir="auto" class="text-xs text-zinc-400" { (t.with("missing", "No ghost from {{name}} on this level", &[("name", &gone.name)])) }
                            }
                            @if friends.is_empty() {
                                div class="text-center" {
                                    p class="text-sm font-bold" { (t.s("empty", "No friend has a ghost on this level yet")) }
                                    p class="text-xs text-zinc-400" { (t.s("empty-hint", "Friends appear here when you follow each other and they have driven this level.")) }
                                }
                            } @else {
                                ul class="max-h-[60vh] overflow-y-auto" {
                                    @for (at, friend) in friends.iter().enumerate() {
                                        @let name = friend.name.as_deref().filter(|n| !n.is_empty()).or(friend.handle.as_deref()).unwrap_or("");
                                        li class="border-b border-zinc-700" {
                                            button type="button" data-do=(act(&Msg::ChooseFriend(at))) aria-current=(if current.is_some_and(|c| c.user_id == friend.user_id) { "true" } else { "false" }) class="flex min-h-11 w-full items-center justify-between gap-3 py-2 text-start hover:bg-zinc-800" {
                                                span class="min-w-0 truncate text-sm" {
                                                    bdi { (name) }
                                                    @if let (Some(full), Some(handle)) = (&friend.name, &friend.handle) {
                                                        @if !full.is_empty() && !handle.is_empty() {
                                                            span class="ms-2 text-xs text-zinc-400" { bdi { "@" (handle) } }
                                                        }
                                                    }
                                                }
                                                span class="shrink-0 text-xs text-zinc-400" { (duration(friend.time_ms)) }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
