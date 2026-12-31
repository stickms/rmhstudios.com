//! `NeonDriftwayHud.tsx` and `NeonDriftwayTouchControls.tsx`: what stands over the road during a run. In a viewer the
//! panel is drawn once for each eye.
//!
//! The pad's buttons let presses through to the road, so that several fingers can hold several at once: where each
//! button is, is measured as it is drawn ([`zones`]).

use kit::js::short;
use kit::{Html, act, html, number, use_t};

use super::view::{clock, svg};
use super::{Driftway, Msg, Pad};
use crate::engine::constants::{BOOST_MAX, ICONS, KMH_PER_UNIT, STREAK_WINDOW_MS, V_MAX_NORMAL};
use crate::engine::game::{Phase, round};

const HP_PIPS: i32 = 3;
const ABILITY_PIPS: i32 = 3;
const SCOREBOARD_ROWS: usize = 6;
const POPUP_SLOTS: usize = 5;

/// The names of the pad's buttons, as `data-pad` writes them.
const PADS: [(&str, Pad); 5] =
    [("left", Pad::Left), ("right", Pad::Right), ("boost", Pad::Boost), ("up", Pad::Up), ("down", Pad::Down)];

#[cfg(target_arch = "wasm32")]
pub fn zones(canvas: &kit::browser::web_sys::HtmlCanvasElement) -> Vec<super::Zone> {
    let from = canvas.get_bounding_client_rect();
    let Some(around) = canvas.parent_element() else { return Vec::new() };
    let mut zones = Vec::new();
    for (name, pad) in PADS {
        let Ok(Some(found)) = around.query_selector(&["[data-pad=", name, "]"].concat()) else { continue };
        let at = found.get_bounding_client_rect();
        zones.push(super::Zone {
            pad,
            x: at.left() - from.left(),
            y: at.top() - from.top(),
            w: at.width(),
            h: at.height(),
        });
    }
    zones
}

fn panel(game: &Driftway) -> Html {
    let t = use_t("c-neon-driftway");
    let engine = &game.engine;
    let car = &engine.car;
    let running = matches!(engine.state, Phase::Playing | Phase::Paused);
    let online = engine.is_multiplayer;
    let size = if game.stereo() { "font-size:clamp(7px,1.55vmin,12px)" } else { "font-size:clamp(10px,2vmin,17px)" };
    let speed_colour = if car.speed > V_MAX_NORMAL { "color:#ff6b6b" } else { "color:#ffffff" };
    let streaking = engine.close_call_streak > 1 && engine.elapsed_ms - engine.last_close_call_time < STREAK_WINDOW_MS;
    let boost = format!(
        "width:{}%;background:{}",
        short(car.boost_meter / BOOST_MAX * 100.0),
        if car.boost_meter > BOOST_MAX * 0.3 { "#ff9d2e" } else { "#ff4d2e" }
    );
    html! {
        div class="relative h-full w-full overflow-hidden font-mono" style={ (size) ";padding-top:env(safe-area-inset-top,0px);padding-bottom:env(safe-area-inset-bottom,0px)" } {
            @if running {
                div class="absolute inset-0" {
                    div class="absolute rounded bg-black/45 backdrop-blur-[2px]" style="top:0.7em;left:0.7em;padding:0.45em 0.7em" {
                        div class="text-cyan-300 tabular-nums" style="font-size:1.15em;line-height:1.25" { (number(round(engine.score))) }
                        div class="text-zinc-300 tabular-nums" style="font-size:0.82em" { (number(round(engine.distance))) " m" }
                    }
                    div class="absolute -translate-x-1/2 rounded bg-black/45 text-zinc-200 tabular-nums" style="top:0.7em;left:50%;padding:0.3em 0.65em;font-size:0.95em" {
                        (clock(engine.elapsed_ms))
                    }
                    div class="absolute rounded bg-black/45 text-right" style="top:0.7em;right:0.7em;padding:0.45em 0.7em" {
                        div class="tabular-nums" style="font-size:1.15em;line-height:1.25" {
                            span style=(speed_colour) { (round(car.speed * KMH_PER_UNIT) as i64) }
                            span class="text-zinc-400" style="font-size:0.6em" { " km/h" }
                        }
                        div class="flex justify-end" style="gap:0.25em;margin-top:0.25em" {
                            @for i in 0..HP_PIPS.min(car.max_hp) {
                                span class="inline-block rounded-full bg-red-500" style={ "width:0.6em;height:0.6em;opacity:" (if i < car.hp { "1" } else { "0.22" }) } {}
                            }
                        }
                    }
                    @if online { (scoreboard(game)) }
                    div class="absolute -translate-x-1/2 text-center" style="top:3.4em;left:50%" {
                        @if streaking {
                            div data-key="streak" class="font-bold text-yellow-300" style="font-size:0.95em" {
                                (t.s("streak", "STREAK")) " ×" (engine.close_call_streak)
                            }
                        }
                        @if engine.level().grip_enabled && engine.grip < 1.0 {
                            div data-key="grip" class="font-bold text-red-400" style="font-size:0.9em" { (t.s("low-grip", "LOW GRIP")) }
                        }
                        @if engine.is_slowed {
                            div data-key="slowed" class="font-bold text-blue-300" style="font-size:0.9em" { (t.s("slowed", "SLOWED")) }
                        }
                    }
                    @for (i, popup) in engine.popups.iter().take(POPUP_SLOTS).enumerate() {
                        @let life = if popup.max_life > 0.0 { popup.life / popup.max_life } else { 0.0 };
                        div class="absolute whitespace-nowrap font-bold" style={
                            "top:" (short(34.0 + i as f64 * 2.6)) "%;left:" (short(50.0 + popup.anchor * 26.0))
                            "%;opacity:" (short((life * 2.5).min(1.0))) ";color:" (popup.color)
                            ";font-size:0.95em;transform:translate(-50%," (short((1.0 - life) * -2.4))
                            "em);text-shadow:0 0.1em 0.3em rgba(0,0,0,0.9)"
                        } { (popup.text) }
                    }
                    div class="absolute -translate-x-1/2" style="bottom:1.1em;left:50%;width:11em" {
                        div class="text-center text-zinc-400" style="font-size:0.62em;margin-bottom:0.25em" { (t.s("boost", "BOOST")) }
                        div class="overflow-hidden rounded-full bg-black/60" style="height:0.5em" {
                            div class="h-full" style=(boost) {}
                        }
                    }
                    @if online {
                        div class="absolute" style="bottom:1.1em;left:0.7em" {
                            div class="text-purple-300" style="font-size:0.62em" { (t.s("ability", "ABILITY")) }
                            div class="flex" style="gap:0.3em;margin-top:0.25em" {
                                @for i in 0..ABILITY_PIPS {
                                    span class="inline-block rounded-full bg-purple-400" style={ "width:0.55em;height:0.55em;opacity:" (if i < car.ability_charges { "1" } else { "0.2" }) } {}
                                }
                            }
                        }
                    }
                }
            }
            @if engine.state == Phase::Countdown {
                @let n = engine.countdown_timer.ceil();
                div data-key="countdown" class="absolute inset-0 flex items-center justify-center" {
                    span class="font-black text-white" style="font-size:4.5em;text-shadow:0 0.06em 0.25em rgba(0,0,0,0.85)" {
                        @if n > 0.0 { (n as i64) } @else { (t.s("countdown-go", "GO!")) }
                    }
                }
            }
            @if engine.state == Phase::Paused {
                div data-key="paused" class="absolute inset-0 flex flex-col items-center justify-center bg-black/55 text-center" {
                    span class="font-black text-white" style="font-size:2.2em" { (t.s("paused", "PAUSED")) }
                    span class="text-zinc-300" style="font-size:0.9em;margin-top:0.4em" { (t.s("paused-hint", "Tap the screen or press Esc to resume")) }
                    span class="text-zinc-300" style="font-size:0.75em;margin-top:0.3em" { (t.s("paused-photo-hint", "Press P for photo mode")) }
                }
            }
        }
    }
}

fn scoreboard(game: &Driftway) -> Html {
    if !matches!(game.engine.state, Phase::Playing | Phase::Paused) {
        return html! {};
    }
    let own = use_t("c-neon-driftway").s("you-label-short", "You");
    let mut rows: Vec<(&str, f64, bool)> = vec![(own, round(game.engine.score), true)];
    rows.extend(game.engine.remote.iter().map(|car| (car.name.as_str(), round(car.score), false)));
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    html! {
        div class="absolute rounded bg-black/45" style="top:4.6em;right:0.7em;padding:0.4em 0.6em;min-width:9em" {
            @for (i, (name, score, own)) in rows.iter().take(SCOREBOARD_ROWS).enumerate() {
                div class="flex justify-between tabular-nums" style={ "font-size:0.78em;gap:0.8em;color:" (if *own { "#22d3ee" } else { "#d4d4d8" }) } {
                    span { (i + 1) ". " (name) }
                    span { (number(*score)) }
                }
            }
        }
    }
}

pub fn hud(game: &Driftway) -> Html {
    html! {
        @if game.driving() && game.photo.is_none() {
            div data-key="hud" aria-hidden="true" class="pointer-events-none absolute inset-0 z-30 select-none" {
                @if game.stereo() {
                    div class="flex h-full w-full" dir="ltr" {
                        div class="h-full w-1/2" { (panel(game)) }
                        div class="h-full w-1/2" { (panel(game)) }
                    }
                } @else {
                    (panel(game))
                }
            }
        }
    }
}

const BUTTON: &str = "pointer-events-none select-none rounded-full flex items-center justify-center border backdrop-blur-[2px] transition-colors";

fn chevron(class: &str, path: &str) -> Html {
    html! {
        svg viewBox="0 0 24 24" class=(class) fill="currentColor" aria-hidden="true" {
            path d=(path) {}
        }
    }
}

fn pad(game: &Driftway, at: usize, small: bool, colours: [&str; 2], label: &str, content: Html) -> Html {
    let (name, which) = PADS[at];
    let held = game.holds(which);
    let size = if small {
        "width:clamp(44px,9vmin,68px);height:clamp(44px,9vmin,68px);touch-action:none"
    } else {
        "width:clamp(52px,11vmin,84px);height:clamp(52px,11vmin,84px);touch-action:none"
    };
    html! {
        button type="button" data-pad=(name) class={ (BUTTON) " " (colours[usize::from(held)]) } style=(size) aria-label=(label) aria-pressed=(if held { "true" } else { "false" }) {
            (content)
        }
    }
}

pub fn touch(game: &Driftway) -> Html {
    if !game.pad_shown() || game.photo.is_some() {
        return html! {};
    }
    let t = use_t("c-neon-driftway");
    // In a viewer the screen cannot be seen: the whole of it is the one button, boost.
    if game.stereo() {
        return html! {
            div data-key="blind" class="pointer-events-none absolute inset-0 z-20" role="button" aria-label=(t.s("boost", "BOOST")) {}
        };
    }
    let round_button = "pointer-events-auto flex min-h-11 min-w-11 items-center justify-center rounded-full border border-white/20 bg-black/50 backdrop-blur-[2px] active:bg-white/20";
    let small_icon = |markup: &str| svg(markup, "h-4 w-4 text-white/75");
    html! {
        div data-key="tools" class="pointer-events-none absolute z-40 flex gap-2" style="top:calc(var(--safe-top,0px) + 0.65rem);right:calc(var(--safe-right,0px) + 0.65rem)" {
            @if game.gyro == super::Gyro::Active {
                button type="button" data-do=(act(&Msg::Recenter)) class=(round_button) aria-label=(t.s("recenter-view", "Recenter view")) { (small_icon(&ICONS.rotate)) }
            }
            @if game.screen == super::Screen::Playing {
                button type="button" data-do=(act(&Msg::Photo(super::Photo::Open))) class=(round_button) aria-label=(t.s("photo-mode", "Photo mode")) { (small_icon(&ICONS.camera)) }
            }
            button type="button" data-do=(act(&Msg::TouchPause)) class=(round_button) aria-label=(t.s("pause", "Pause")) { (small_icon(&ICONS.pause)) }
        }
        div data-key="pad" dir="ltr" class="pointer-events-none absolute inset-x-0 bottom-0 z-30" style="touch-action:none;padding-bottom:calc(var(--safe-bottom,0px) + 0.75rem);padding-left:var(--safe-left,0px);padding-right:var(--safe-right,0px)" {
            div class="flex items-end justify-between px-4" {
                div class="flex items-center gap-3" {
                    (pad(game, 0, false, ["border-white/20 bg-white/10", "border-white/20 bg-white/25"], t.s("steer-left", "Steer left"),
                        chevron("h-7 w-7 text-white/70", "M15.41 7.41L14 6l-6 6 6 6 1.41-1.41L10.83 12z")))
                    (pad(game, 1, false, ["border-white/20 bg-white/10", "border-white/20 bg-white/25"], t.s("steer-right", "Steer right"),
                        chevron("h-7 w-7 text-white/70", "M10 6L8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6z")))
                }
                div style="margin-bottom:1.1rem" {
                    (pad(game, 2, true, ["border-orange-400/35 bg-orange-500/20", "border-orange-400/35 bg-orange-500/45"], t.s("boost", "BOOST"),
                        html! { span class="text-[11px] font-black tracking-wider text-orange-300" { "NOS" } }))
                }
                div class="flex flex-col gap-3" {
                    (pad(game, 3, false, ["border-green-400/25 bg-green-500/15", "border-green-400/25 bg-green-500/35"], t.s("accelerate", "Accelerate"),
                        chevron("h-7 w-7 text-green-300/75", "M7.41 15.41L12 10.83l4.59 4.58L18 14l-6-6-6 6z")))
                    (pad(game, 4, false, ["border-red-400/25 bg-red-500/15", "border-red-400/25 bg-red-500/35"], t.s("brake", "Brake"),
                        chevron("h-7 w-7 text-red-300/75", "M7.41 8.59L12 13.17l4.59-4.58L18 10l-6 6-6-6z")))
                }
            }
        }
    }
}
