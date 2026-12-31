//! The player's frame and what stands under it (`VideoPlayer`, `HostControls`, `SeekBar`, `HeatStrip`, `SyncStatus`,
//! `VoteSkipIndicator`, `ReactionOverlay`).

use kit::{Html, html, number, use_t};

use super::super::Stage;
use super::super::icons::icon;
use super::{Msg, REACTIONS, RoomUi, SPEEDS, act, kind};
use crate::engine::sync::health;
use crate::engine::text::duration;
use crate::engine::types::{Mode, Room};

/// The video, or the words that stand where none is.
pub fn player(ui: &RoomUi, app_: &Stage, room: &Room) -> Html {
    let t = use_t("c-rmhtube");
    let Some(item) = &room.current_item else {
        return html! {
            div data-key="player-none" class="relative w-full aspect-video rounded-app overflow-hidden bg-app-surface flex items-center justify-center" {
                div class="text-center" {
                    p class="text-lg font-medium text-app-text-muted" { (t.s("no-video-playing", "No video playing")) }
                    p class="text-sm text-app-text-dim mt-1" {
                        (if room.is_leader() {
                            t.s("add-video-to-queue", "Add a video to the queue to get started")
                        } else {
                            t.s("waiting-for-host-video", "Waiting for the host to play a video")
                        })
                    }
                }
            }
        };
    };
    let url = crate::engine::media::playable(&item.url);
    let size = match ui.subtitle_size.as_str() {
        "small" => "text-sm",
        "large" => "text-2xl",
        _ => "text-lg",
    };
    html! {
        div data-key="player" id="tube-player" class="relative w-full aspect-video rounded-app overflow-hidden bg-black" {
            // The page's own side puts the video in here, and nothing of it is drawn from the state.
            div id="tube-stage" data-key={ "stage-" (url) } class="h-full w-full" data-src=(url) data-kind=(kind(&url))
                data-captions[app_.own.captions_enabled] {}
            @if let Some(cue) = &ui.cue {
                div data-key="cue" class="pointer-events-none absolute inset-x-0 bottom-14 z-10 flex justify-center px-4" data-testid="subtitle-cue" {
                    p dir="auto" class={ "max-w-[90%] whitespace-pre-line rounded-app-sm bg-black px-3 py-1.5 text-center font-medium leading-snug text-white " (size) } { (cue) }
                }
            }
            @if room.video_state.mode == Mode::Live {
                div data-key="live" class="absolute top-2 left-2 z-10 flex items-center gap-1.5 rounded-full bg-black/70 px-2 py-1 text-xs font-semibold uppercase tracking-wide text-app-text" {
                    (icon("radio", "h-3 w-3 text-app-danger"))
                    (t.s("live", "Live"))
                }
            }
            @if ui.ticker.needs_gesture {
                button data-key="gesture" type="button" data-do=(act(Msg::Gesture))
                    class="absolute inset-0 z-20 flex flex-col items-center justify-center gap-2 bg-black/60 text-app-text backdrop-blur-sm" {
                    span class="flex h-14 w-14 items-center justify-center rounded-full bg-app-accent" { (icon("play", "h-7 w-7 text-app-accent-fg")) }
                    span class="text-sm font-medium" { (t.s("paused-tap-to-resync", "Paused — tap to resync")) }
                }
            }
        }
    }
}

const PLAIN: &str = "shrink-0 rounded-app-sm p-2 transition-colors text-app-text-muted hover:text-app-text hover:bg-app-surface-hover";
const LIT: &str = "text-app-accent bg-app-accent-dim";
const UNLIT: &str = "text-app-text-muted hover:text-app-text hover:bg-app-surface-hover";

/// `HostControls`: everything to see for everybody, what moves the room for the leader.
pub fn bar(ui: &RoomUi, app_: &Stage, room: &Room, now: f64) -> Html {
    let t = use_t("c-rmhtube");
    let Some(item) = &room.current_item else { return html! {} };
    let state = &room.video_state;
    let (leader, host) = (room.is_leader(), room.is_host());
    let live = state.mode == Mode::Live;
    let playing = state.playing;
    let own = &app_.own;
    let volume = if own.muted { 0.0 } else { own.master_volume };
    let volume_icon = if volume == 0.0 {
        "volume-x"
    } else if own.master_volume < 0.5 {
        "volume-1"
    } else {
        "volume-2"
    };
    let speed = kit::js::short(state.playback_rate);
    let take = if host { t.s("take-control", "Take control") } else { t.s("request-control", "Request control") };
    let length = item.duration.filter(|d| *d > 0.0);
    html! {
        div data-key="bar" class="border-b border-app-border" {
            div class="flex items-center gap-3 px-4 py-2 bg-app-bg-subtle" {
                button type="button" data-do=(act(Msg::PlayPause)) aria-label=(if playing { t.s("pause", "Pause") } else { t.s("play", "Play") })
                    class="shrink-0 rounded-full p-2 transition-colors bg-app-accent text-app-accent-fg hover:bg-app-accent-hover" {
                    (icon(if playing { "pause" } else { "play" }, "h-4 w-4"))
                }
                @if leader && !live {
                    button data-key="back" type="button" data-do=(act(Msg::Jump(-10.0))) class=(PLAIN)
                        title=(t.s("back-10", "Back 10 seconds")) aria-label=(t.s("back-10", "Back 10 seconds")) { (icon("rotate-ccw", "h-4 w-4")) }
                    button data-key="forward" type="button" data-do=(act(Msg::Jump(10.0))) class=(PLAIN)
                        title=(t.s("forward-10", "Forward 10 seconds")) aria-label=(t.s("forward-10", "Forward 10 seconds")) { (icon("rotate-cw", "h-4 w-4")) }
                }
                @if !leader {
                    button data-key="control" type="button" data-do=(act(Msg::Control)) title=(take)
                        class="shrink-0 flex items-center gap-1 rounded-app-sm px-2 py-1.5 text-xs font-medium transition-colors text-app-info hover:bg-app-info-dim" {
                        (icon(if host { "star" } else { "hand" }, "h-3.5 w-3.5"))
                        span class="hidden sm:inline" { (take) }
                    }
                }
                div data-key="title" class="flex-1 min-w-0" {
                    p class="text-sm font-medium truncate text-app-text" { (item.title) }
                    @if live {
                        p class="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-app-danger" {
                            span class="inline-block h-1.5 w-1.5 rounded-full bg-app-danger" aria-hidden="true" {}
                            (t.s("live", "Live"))
                        }
                    } @else {
                        p class="text-xs text-app-text-dim" { (duration(length.or(Some(state.current_time)))) }
                    }
                }
                (sync_status(ui, live, now))
                div data-key="volume" class="shrink-0 flex items-center gap-1.5" {
                    button type="button" data-do=(act(Msg::Mute)) class=(PLAIN) title=(if own.muted { t.s("unmute", "Unmute") } else { t.s("mute", "Mute") })
                        aria-label=(if own.muted { t.s("unmute", "Unmute") } else { t.s("mute", "Mute") }) {
                        (icon(volume_icon, "h-4 w-4"))
                    }
                    input aria-label=(t.s("field-volume", "Volume")) type="range" min="0" max="1" step="0.05" value=(kit::js::short(volume))
                        data-input=(act(Msg::Volume("$value".into()))) class="w-20 h-1 accent-app-accent cursor-pointer"
                        title=(t.with("volume-pct", "Volume: {{pct}}%", &[("pct", &((volume * 100.0).round() as i64))]));
                }
                button data-key="captions" type="button" data-do=(act(Msg::Captions)) aria-pressed=(own.captions_enabled.to_string())
                    class={ "shrink-0 rounded-app-sm p-2 transition-colors " (if own.captions_enabled { LIT } else { UNLIT }) }
                    title=(if own.captions_enabled { t.s("disable-captions", "Disable captions") } else { t.s("enable-captions", "Enable captions") })
                    aria-label=(if own.captions_enabled { t.s("disable-captions", "Disable captions") } else { t.s("enable-captions", "Enable captions") }) {
                    (icon("captions", "h-4 w-4"))
                }
                div data-key="speed" data-menu="speed" class={ "relative shrink-0 " (if live { "hidden" } else { "" }) } {
                    @let title = if leader {
                        t.with("speed-title-leader", "Playback speed: {{speed}}x (click to change)", &[("speed", &speed)])
                    } else {
                        t.with("speed-title", "Playback speed: {{speed}}x", &[("speed", &speed)])
                    };
                    button type="button" data-do=(act(Msg::SpeedMenu)) title=(title) aria-expanded=(ui.speed_menu.to_string())
                        class={ "rounded-app-sm p-2 transition-colors flex items-center gap-1 " (if state.playback_rate != 1.0 { LIT } else { UNLIT }) } {
                        (icon("gauge", "h-4 w-4"))
                        span class="text-xs font-medium" { (speed) "x" }
                    }
                    @if ui.speed_menu {
                        div data-motion="pop" data-state="open" class="absolute bottom-full mb-1 right-0 origin-bottom-right z-50 rounded-app-sm app-glass py-1 min-w-25" {
                            @for choice in SPEEDS {
                                button type="button" data-do=(act(Msg::Speed(choice)))
                                    class={ "w-full text-left px-3 py-1.5 text-sm transition-colors " (if choice == state.playback_rate { "text-app-accent bg-app-accent-dim font-medium" } else { "text-app-text hover:bg-app-surface-hover" }) } {
                                    (kit::js::short(choice)) "x"
                                }
                            }
                        }
                    }
                }
                @if ui.pip_supported {
                    button data-key="pip" type="button" data-do=(act(Msg::Pip)) class=(PLAIN) title=(t.s("picture-in-picture", "Picture-in-Picture"))
                        aria-label=(t.s("picture-in-picture", "Picture-in-Picture")) { (icon("picture-in-picture-2", "h-4 w-4")) }
                }
                @let full = if ui.fullscreen { t.s("exit-fullscreen", "Exit fullscreen") } else { t.s("fullscreen", "Fullscreen") };
                button data-key="full" type="button" data-do=(act(Msg::Fullscreen)) class=(PLAIN) title=(full) aria-label=(full) {
                    (icon(if ui.fullscreen { "minimize" } else { "maximize" }, "h-4 w-4"))
                }
                button data-key="skip" type="button" data-do=(act(Msg::Skip)) class=(PLAIN) title=(t.s("skip-to-next", "Skip to next"))
                    aria-label=(t.s("skip-to-next", "Skip to next")) { (icon("skip-forward", "h-4 w-4")) }
            }
            @if let Some(length) = length.filter(|_| !live) {
                (seek(ui, length, leader, now))
            }
        }
    }
}

fn seek(ui: &RoomUi, length: f64, leader: bool, now: f64) -> Html {
    let t = use_t("c-rmhtube");
    let at = ui.drag.unwrap_or_else(|| ui.position(now).clamp(0.0, length));
    let tenth = kit::js::short((at * 10.0).round() / 10.0);
    html! {
        div data-key="seek" class="flex items-center gap-2 px-4 pb-2 pt-1 bg-app-bg-subtle" {
            span class="w-12 shrink-0 text-right text-xs tabular-nums text-app-text-dim" { (duration(Some(at))) }
            div class="relative flex flex-1 items-center" {
                @if leader {
                    input data-key="range" type="range" min="0" max=(kit::js::short(length)) step="0.1" value=(tenth)
                        aria-label=(t.s("seek-bar", "Seek")) aria-valuetext=(duration(Some(at))) class="h-1 w-full cursor-pointer accent-app-accent"
                        data-input=(act(Msg::Drag("$value".into()))) data-change=(act(Msg::Seek("$value".into())));
                } @else {
                    div data-key="progress" role="progressbar" aria-label=(t.s("seek-bar-readonly", "Playback position")) aria-valuemin="0"
                        aria-valuemax=(length.round()) aria-valuenow=(at.round()) class="relative h-1 w-full overflow-hidden rounded-full bg-app-surface-active" {
                        div class="absolute inset-y-0 left-0 bg-app-accent" style={ "width:" (kit::js::short(at / length * 100.0)) "%" } {}
                    }
                }
                (heat(ui, length))
            }
            span class="w-12 shrink-0 text-xs tabular-nums text-app-text-dim" { (duration(Some(length))) }
        }
    }
}

const HEAT_BUCKET_SEC: f64 = 10.0;

/// The "most replayed" strip.
fn heat(ui: &RoomUi, length: f64) -> Html {
    if ui.heat.is_empty() || length <= 0.0 {
        return html! {};
    }
    let columns = (length / HEAT_BUCKET_SEC).ceil().min(120.0) as usize;
    let mut sums = vec![0.0; columns.max(1)];
    for bucket in &ui.heat {
        let at = ((bucket.b * HEAT_BUCKET_SEC / length) * columns as f64).floor();
        if at >= 0.0 {
            sums[(at as usize).min(columns.saturating_sub(1))] += bucket.n;
        }
    }
    let max = sums.iter().fold(0.0_f64, |a, b| a.max(*b));
    if max <= 0.0 {
        return html! {};
    }
    let stops: Vec<String> = sums
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let colour = if *v > 0.0 {
                format!("color-mix(in srgb, var(--app-accent) {}%, transparent)", (25.0 + v / max * 75.0).round())
            } else {
                "transparent".into()
            };
            let edge = |i: usize| kit::js::short(i as f64 / columns as f64 * 100.0);
            format!("{colour} {}% {}%", edge(i), edge(i + 1))
        })
        .collect();
    html! {
        div aria-hidden="true" class="pointer-events-none absolute inset-x-0 -bottom-1.5 h-1" style={ "background-image:linear-gradient(to right, " (stops.join(",")) ")" } {}
    }
}

/// "Am I in sync?", with the numbers behind it.
fn sync_status(ui: &RoomUi, live: bool, now: f64) -> Html {
    let t = use_t("c-rmhtube");
    let word = health(&ui.ticker.stats, now);
    if word == "idle" && !ui.sync_panel {
        return html! {};
    }
    let (dot, label) = match word {
        "leader" => ("bg-app-info", t.s("sync-leader", "You lead")),
        "paused" => ("bg-app-warning", t.s("sync-paused-local", "You paused")),
        "buffering" => ("bg-app-warning", t.s("sync-buffering", "Buffering")),
        "synced" => ("bg-app-success", t.s("sync-synced", "In sync")),
        "catching-up" => ("bg-app-warning", t.s("sync-catching-up", "Catching up")),
        _ => ("bg-app-text-dim", t.s("sync-idle", "Not playing")),
    };
    let stats = &ui.ticker.stats;
    let ms = |seconds: Option<f64>| {
        seconds.map_or_else(
            || "—".to_owned(),
            |s| format!("{}{} ms", if s >= 0.0 { "+" } else { "" }, (s * 1000.0).round()),
        )
    };
    let title = t.s("sync-status-title", "Sync status");
    let rows = [
        (t.s("sync-stat-offset", "Offset from room"), ms(stats.drift_s)),
        (t.s("sync-stat-rate", "Playback rate"), format!("{:.2}x", stats.rate)),
        (t.s("sync-stat-seeks", "Correction seeks"), stats.seeks.to_string()),
        (t.s("sync-stat-seek-cost", "Seek cost"), ms(Some(stats.seek_lead_s).filter(|s| *s != 0.0))),
        (t.s("sync-stat-clock", "Clock offset"), format!("{} ms", ui.clock.offset.round())),
        (t.s("sync-stat-rtt", "Round trip"), ui.clock.best.map_or_else(|| "—".into(), |r| format!("{} ms", r.round()))),
    ];
    let dot = html! { span class={ "inline-block h-2 w-2 rounded-full " (dot) } aria-hidden="true" {} };
    html! {
        div data-key="sync" data-menu="sync" class="relative shrink-0" {
            button type="button" data-do=(act(Msg::SyncPanel)) aria-expanded=(ui.sync_panel.to_string()) title=(title)
                class="flex items-center gap-1.5 rounded-app-sm px-2 py-1.5 text-xs font-medium transition-colors text-app-text-muted hover:text-app-text hover:bg-app-surface-hover" {
                (dot)
                span class="hidden md:inline" { (label) }
                span class="sr-only md:hidden" { (label) }
            }
            @if ui.sync_panel {
                div role="group" aria-label=(title) data-motion="pop" data-state="open"
                    class="absolute bottom-full right-0 z-50 mb-1 w-60 origin-bottom-right rounded-app-sm app-glass p-3" {
                    p class="mb-2 flex items-center gap-1.5 text-sm font-medium text-app-text" { (dot) (label) }
                    dl class="grid grid-cols-[1fr_auto] gap-x-3 gap-y-1 text-xs" {
                        @for (name, value) in rows {
                            div class="contents" {
                                dt class="text-app-text-dim" { (name) }
                                dd class="text-right tabular-nums text-app-text-muted" { (value) }
                            }
                        }
                    }
                    button type="button" data-do=(act(Msg::Resync))
                        class="mt-3 flex w-full items-center justify-center gap-1.5 rounded-app-sm py-1.5 text-xs font-medium transition-colors bg-app-accent-dim text-app-accent hover:bg-app-surface-hover" {
                        (icon("refresh-cw", "h-3.5 w-3.5"))
                        (if live { t.s("sync-jump-live", "Jump to live") } else { t.s("sync-resync", "Resync now") })
                    }
                }
            }
        }
    }
}

pub fn vote_skip(room: &Room) -> Html {
    let t = use_t("c-rmhtube");
    if room.current_item.is_none() || room.is_host() || !room.settings.allow_member_skip {
        return html! {};
    }
    let voted = room.skip_votes.contains(&room.my_user_id);
    let needed = room.members.iter().filter(|m| m.is_connected).count().div_ceil(2);
    html! {
        div data-key="vote" class="flex items-center gap-2 px-3 py-1.5" {
            button type="button" data-do=(act(Msg::VoteSkip)) disabled[voted]
                class={ "flex items-center gap-1.5 text-xs px-2.5 py-1 rounded-app-sm transition-colors " (if voted { "bg-app-surface-active text-app-text-dim cursor-not-allowed" } else { "bg-app-surface-hover text-app-text-muted hover:text-app-text" }) } {
                (icon("skip-forward", "h-3 w-3"))
                (if voted { t.s("voted", "Voted") } else { t.s("vote-skip", "Vote Skip") })
            }
            span class="text-xs text-app-text-dim" { (number(room.skip_votes.len() as f64)) "/" (number(needed as f64)) }
        }
    }
}

/// The floating emoji and the bar that sends them.
pub fn reactions(ui: &RoomUi, room: &Room) -> Html {
    let custom = room.settings.custom_reactions.as_ref().filter(|c| !c.is_empty());
    let available: Vec<&str> =
        custom.map_or_else(|| REACTIONS.to_vec(), |c| c.iter().map(String::as_str).collect());
    html! {
        div class="absolute inset-0 pointer-events-none overflow-hidden" {
            @for (id, emoji, x) in &ui.floating {
                span data-key={ "float-" (id) } class="absolute bottom-4 text-2xl rmhtube-reaction-float" style={ "left:" (kit::js::short(*x)) "%" } { (emoji) }
            }
        }
        div class="flex items-center gap-1 px-2" {
            @for emoji in available {
                button type="button" data-do=(act(Msg::React(emoji.to_owned())))
                    class="rounded-app-sm p-1.5 text-lg transition-transform hover:scale-125 active:scale-90" { (emoji) }
            }
        }
    }
}

