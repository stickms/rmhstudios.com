//! The windows: settings, the host's controls, the game picker, a game's settings and a leaderboard.

use kit::{Html, html};
use rmhbox_rules::types::Setting;

use super::{act, avatar, dialog, in_game, switch};
use crate::app::{App, Modal, Msg};
use crate::icons::icon;
use crate::wire::Val;

/// A minigame's icon; a registry entry whose icon is a character shows the character.
pub fn game_icon(name: &str, class: &str) -> Html {
    html! {
        @if name.chars().next().is_some_and(|c| !c.is_ascii()) {
            span class=(class) aria-hidden="true" { (name) }
        } @else {
            (icon(name, class))
        }
    }
}

pub fn modals(app: &App) -> Html {
    let t = &app.t;
    let Some(modal) = &app.modal else { return html!() };
    match modal {
        Modal::Settings => {
            let title = t.s("settings", "Settings");
            dialog(app, title, html!((title)), "max-w-sm", settings(app))
        }
        Modal::Host => {
            let title = t.s("host-controls-host-control-modal", "Host controls");
            let heading = html!((icon("shield", "h-5 w-5 text-app-warning"))(title));
            dialog(app, title, heading, "max-w-md", host(app))
        }
        Modal::Picker => {
            let title = t.s("pick-a-game", "Pick a Game");
            let heading = html!((icon("gamepad-2", "h-5 w-5 text-app-accent"))(title));
            dialog(app, title, heading, "max-w-md", picker(app))
        }
        Modal::GameSettings => {
            let Some(settings) = &app.store.settings else { return html!() };
            let title =
                t.with("game-settings-title", "{{displayName}} Settings", &[("displayName", &settings.display_name)]);
            let heading = html!((icon("settings", "h-5 w-5 text-app-accent"))(title));
            let body = html! {
                @if !app.is_host() {
                    p class="mb-3 text-xs text-app-text-muted" { (t.s("host-only-settings", "Only the host can change game settings.")) }
                }
                (settings_form(app, app.is_host()))
            };
            dialog(app, &title, heading, "max-w-md", body)
        }
        Modal::Board(id) => {
            let name = rmhbox_rules::minigame(id).map_or(id.as_str(), |g| g.display_name);
            let title = t.with("leaderboard-title", "{{displayName}} Leaderboard", &[("displayName", &name)]);
            let heading = html!((icon("trophy", "h-5 w-5 text-app-accent"))(title));
            dialog(app, &title, heading, "max-w-md", app.pages.board_view(app))
        }
    }
}

fn settings(app: &App) -> Html {
    let t = &app.t;
    let prefs = &app.prefs;
    let dark = prefs.theme == "dark";
    let volumes = [
        (0u8, t.s("master", "Master"), prefs.master_volume),
        (1, t.s("sfx", "SFX"), prefs.sfx_volume),
        (2, t.s("music", "Music"), prefs.music_volume),
    ];
    html! {
        div class="space-y-4" {
            div class="flex items-center justify-between" {
                span class="text-sm font-medium text-app-text" { (t.s("theme", "Theme")) }
                button type="button" data-do=(act(Msg::Theme))
                    class="flex min-h-11 items-center gap-2 rounded-app-sm border border-app-border bg-app-bg px-3 py-1.5 text-xs font-semibold text-app-text" {
                    @if dark {
                        (icon("moon", "h-3.5 w-3.5")) (t.s("dark", "Dark"))
                    } @else {
                        (icon("sun", "h-3.5 w-3.5")) (t.s("light", "Light"))
                    }
                }
            }
            hr class="border-app-border";
            div class="space-y-3" {
                div class="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-app-text-muted" {
                    (icon(if prefs.master_volume == 0.0 { "volume-x" } else { "volume-2" }, "h-3.5 w-3.5"))
                    (t.s("audio", "Audio"))
                }
                @for (which, label, value) in volumes {
                    label class="flex min-h-11 items-center gap-3" {
                        span class="w-12 text-xs text-app-text" { (label) }
                        input type="range" min="0" max="1" step="0.05" value=(kit::js::short(value))
                            data-input=(act(Msg::Volume(which, "$value".into()))) class="flex-1 accent-app-accent";
                        span class="w-8 text-end text-xs tabular-nums text-app-text-muted" { (kit::js::round(value * 100.0)) }
                    }
                }
            }
            hr class="border-app-border";
            (app.presets.manage(app))
        }
    }
}

fn host(app: &App) -> Html {
    let t = &app.t;
    let Some(lobby) = app.lobby() else { return html!() };
    let others: Vec<_> = lobby.players.iter().filter(|p| p.user_id != lobby.my_user_id).collect();
    let playing = in_game(lobby.state);
    let promote =
        matches!(lobby.state, rmhbox_rules::types::LobbyState::Waiting | rmhbox_rules::types::LobbyState::RoundResults);
    let row = "flex items-center gap-2 rounded-app-sm border border-app-border bg-app-bg px-3 py-2";
    let tool = "flex min-h-11 min-w-11 items-center justify-center rounded p-1.5 transition-colors";
    let heading = "mb-2 text-xs font-semibold uppercase tracking-wider text-app-text-muted";
    html! {
        @if playing {
            div class="mb-4" {
                button type="button" data-do=(act(Msg::ForceEnd))
                    class="flex min-h-11 w-full items-center justify-center gap-2 rounded-app-sm bg-app-danger px-4 py-2.5 text-sm font-semibold text-app-bg transition-colors hover:brightness-110" {
                    (icon("stop-circle", "h-4 w-4")) (t.s("force-end", "Force End"))
                }
            }
        }
        @if !others.is_empty() {
            div class="mb-4" {
                h3 class=(heading) { (t.with("players-count-host-control-modal", "Players ({{count}})", &[("count", &others.len())])) }
                div class="max-h-48 space-y-1 overflow-y-auto" {
                    @for player in &others {
                        div data-key=(player.user_id) class=(row) {
                            (avatar(player.avatar_url.as_deref(), &player.user_name, "h-7 w-7 text-xs"))
                            span class="flex-1 truncate text-sm font-medium text-app-text" { (player.user_name) }
                            div class="flex gap-1" {
                                button type="button" data-do=(act(Msg::Transfer(player.user_id.clone()))) class={ (tool) " text-app-warning hover:bg-app-warning-dim" }
                                    aria-label=(t.s("transfer-host", "Transfer host")) title=(t.s("transfer-host", "Transfer host")) {
                                    (icon("arrow-right-left", "h-3.5 w-3.5"))
                                }
                                button type="button" data-do=(act(Msg::Kick(player.user_id.clone()))) class={ (tool) " text-app-danger hover:bg-app-danger-dim" }
                                    aria-label=(t.s("kick-player", "Kick player")) title=(t.s("kick-player", "Kick player")) {
                                    (icon("user-minus", "h-3.5 w-3.5 -scale-x-100"))
                                }
                            }
                        }
                    }
                }
            }
        }
        @if !lobby.spectators.is_empty() {
            div {
                h3 class=(heading) { (t.with("spectators-count", "Spectators ({{count}})", &[("count", &lobby.spectators.len())])) }
                div class="max-h-32 space-y-1 overflow-y-auto" {
                    @for spec in &lobby.spectators {
                        div data-key=(spec.user_id) class=(row) {
                            (avatar(spec.avatar_url.as_deref(), &spec.user_name, "h-7 w-7 text-xs"))
                            span class="flex-1 truncate text-sm text-app-text-muted" { (spec.user_name) }
                            @if promote {
                                button type="button" data-do=(act(Msg::Promote(spec.user_id.clone()))) class={ (tool) " text-app-success hover:bg-app-success-dim" }
                                    aria-label=(t.s("promote-to-player-btn", "Promote to player")) title=(t.s("promote-to-player-btn", "Promote to player")) {
                                    (icon("user-plus", "h-3.5 w-3.5"))
                                }
                            }
                        }
                    }
                }
            }
        }
        @if others.is_empty() && lobby.spectators.is_empty() && !playing {
            p class="text-center text-sm text-app-text-muted" { (t.s("no-other-players", "No other players or spectators in the lobby.")) }
        }
    }
}

fn picker(app: &App) -> Html {
    let t = &app.t;
    let players = app.lobby().map_or(0, |l| l.players.len());
    let current = app.lobby().and_then(|l| l.selected_game.as_ref()).map(|g| g.minigame_id.as_str());
    let vote = current == Some("__vote__");
    let row = "flex min-h-11 w-full items-center gap-2 rounded-app-sm border px-3 py-2 transition-colors";
    html! {
        div class="mb-3" {
            button type="button" data-do=(act(Msg::Pick("__vote__".into())))
                class={ (row) " " (if vote { "border-app-border bg-app-accent text-app-accent-fg" } else { "border-app-border bg-app-bg text-app-text" }) } {
                span class="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-app-accent text-app-accent-fg" { (icon("vote", "h-3.5 w-3.5")) }
                span class="flex-1 truncate text-start text-sm font-medium" { (t.s("let-players-vote", "Let Players Vote")) }
                @if vote { span class="shrink-0 text-xs font-semibold" { "✓" } }
            }
        }
        h3 class="mb-2 text-xs font-semibold uppercase tracking-wider text-app-text-muted" {
            (t.with("games-count", "Games ({{count}})", &[("count", &rmhbox_rules::MINIGAMES.len())]))
        }
        div class="space-y-1" {
            @for game in rmhbox_rules::MINIGAMES {
                @let fits = (game.min_players..=game.max_players).contains(&players);
                @let chosen = current == Some(game.id);
                @let asking = app.confirm_pick.as_deref() == Some(game.id);
                button type="button" data-key=(game.id) data-do=(act(Msg::Pick(game.id.into())))
                    class={ (row) " " (if chosen { "border-app-border bg-app-accent text-app-accent-fg" } else if asking { "border-app-warning bg-app-bg" } else { "border-app-border bg-app-bg" }) } {
                    span class={ "flex h-7 w-7 shrink-0 items-center justify-center rounded-full " (if chosen { "bg-app-accent-hover text-app-accent-fg" } else { "bg-app-bg-subtle text-app-text-muted" }) } {
                        (game_icon(game.icon, "h-3.5 w-3.5"))
                    }
                    div class="min-w-0 flex-1 text-start" {
                        div class="flex items-center gap-2" {
                            span class={ "text-sm font-medium " (if chosen { "text-app-accent-fg" } else { "text-app-text" }) } { (game.display_name) }
                            @if !fits && !chosen { (icon("alert-circle", "h-3.5 w-3.5 shrink-0 text-app-warning")) }
                        }
                        div class={ "text-xs " (if chosen { "text-app-accent-fg/70" } else { "text-app-text-muted" }) } {
                            (t.with("game-player-range", "{{category}} · {{min}}–{{max}} players", &[("category", &game.category), ("min", &game.min_players), ("max", &game.max_players)]))
                        }
                        @if asking {
                            div class="mt-0.5 text-xs font-semibold text-app-warning" role="alert" {
                                (t.with("confirm-incompatible", "Requires {{min}}–{{max}} players (you have {{playerCount}}). Tap again to pick anyway.", &[("min", &game.min_players), ("max", &game.max_players), ("playerCount", &players)]))
                            }
                        }
                    }
                    @if chosen { span class="shrink-0 text-xs font-semibold" { "✓" } }
                }
            }
        }
    }
}

fn control(app: &App, def: &Setting, value: &Val, editable: bool) -> Html {
    let key = def.key.to_owned();
    let on = matches!(value, Val::Bool(true));
    let number = match value {
        Val::Num(n) => *n,
        _ => 0.0,
    };
    let text = value.to_string();
    let change = || act(Msg::Setting(key.clone(), "$value".into()));
    let min = def.min.unwrap_or(0.0);
    let max = def.max.unwrap_or(if def.kind == "float" { 1.0 } else { 100.0 });
    let step = def.step.unwrap_or(if def.kind == "float" { 0.1 } else { 1.0 });
    let small = "flex h-11 w-11 items-center justify-center rounded border border-app-border bg-app-bg text-app-text transition-colors hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-40";
    let field = "h-11 rounded border border-app-border bg-app-bg px-2 text-center text-sm font-semibold text-app-text disabled:opacity-60";
    let t = &app.t;
    html! {
        @match def.kind {
            "boolean" => {
                (switch(on, editable.then(|| Msg::Toggle(key.clone(), !on)), def.label))
            }
            "integer" if (max - min) / step <= 20.0 => {
                div class="flex items-center gap-2" {
                    button type="button" class=(small) disabled[!editable || number <= min] aria-label={ (t.s("decrease", "Decrease")) ": " (def.label) }
                        data-do=(act(Msg::Setting(key.clone(), kit::js::short((number - step).max(min))))) { (icon("minus", "h-3 w-3")) }
                    span class="min-w-[2ch] text-center text-sm font-semibold text-app-text" { (text) }
                    button type="button" class=(small) disabled[!editable || number >= max] aria-label={ (t.s("increase", "Increase")) ": " (def.label) }
                        data-do=(act(Msg::Setting(key.clone(), kit::js::short((number + step).min(max))))) { (icon("plus", "h-3 w-3")) }
                }
            }
            "integer" | "float" => {
                div class="flex items-center gap-2" {
                    input type="range" min=(kit::js::short(min)) max=(kit::js::short(max)) step=(kit::js::short(step)) value=(text)
                        disabled[!editable] data-change=(change()) aria-label=(def.label) class="min-h-11 w-28 flex-1 accent-app-accent disabled:opacity-60";
                    span class="min-w-[3ch] text-end text-sm font-semibold text-app-text" { (text) }
                }
            }
            "select" => {
                select data-change=(change()) disabled[!editable] aria-label=(def.label) class={ "w-auto min-w-28 " (field) } {
                    @for option in def.options {
                        @let mut letters = option.chars();
                        option value=(option) selected[*option == text] {
                            (letters.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()) (letters.as_str())
                        }
                    }
                }
            }
            _ => {
                input type="text" value=(text) maxlength=(kit::js::short(def.max_length.unwrap_or(16.0))) disabled[!editable]
                    data-change=(change()) aria-label=(def.label) autocomplete="off" class={ "w-24 font-mono uppercase " (field) };
            }
        }
    }
}

/// `GameSettingsForm`, the host's presets above it.
pub fn settings_form(app: &App, editable: bool) -> Html {
    let t = &app.t;
    let Some(settings) = &app.store.settings else { return html!() };
    let Some(game) = rmhbox_rules::minigame(&settings.minigame_id) else { return html!() };
    html! {
        @if editable { (app.presets.bar(app)) }
        div class="space-y-1 divide-y divide-app-border" {
            @for def in game.settings {
                @let value = settings.values.get(def.key).cloned().unwrap_or_else(|| Val::of(&def.default));
                div class="flex items-center justify-between gap-4 py-2" data-key=(def.key) {
                    div class="min-w-0 flex-1" {
                        div class="text-sm font-medium text-app-text" { (def.label) }
                        div class="text-xs leading-tight text-app-text-muted" { (def.description) }
                    }
                    div class="shrink-0" { (control(app, def, &value, editable)) }
                }
            }
            @if editable {
                div class="pt-3" {
                    button type="button" data-do=(act(Msg::ResetSettings))
                        class="flex min-h-11 items-center gap-1.5 text-xs font-medium text-app-text-muted transition-colors hover:text-app-text" {
                        (icon("rotate-ccw", "h-3 w-3")) (t.s("reset-to-defaults", "Reset to Defaults"))
                    }
                }
            }
        }
    }
}
