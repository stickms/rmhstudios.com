//! The in-run readouts (`NightrailHud.tsx`) and the touch pad (`NightrailTouchControls.tsx`). Markup from the run; the
//! kit touches only what changed. Sizes are `em` off one size taken from the viewport.

use kit::js::short;
use kit::{Html, T, act, html, number};

use super::Msg;
use super::screens::{fixed, icon};
use crate::engine::MAX_MULTIPLIER;
use crate::engine::game::{Mode, Phase, Run};

const CARGO_PIPS: i32 = 8;
const POPUP_SLOTS: usize = 6;
const CHAIN_SLOTS: usize = 5;
/// Past this the grind is about to bail.
const BALANCE_DANGER: f64 = 0.68;

fn scale(amount: f64) -> String {
    ["transform:scaleX(", &short(amount.clamp(0.0, 1.0)), ")"].concat()
}

pub(super) fn hud(t: T, run: &Run) -> Html {
    let train = &run.train;
    let combo = &run.combo;
    let phase = run.phase;
    let live = matches!(phase, Phase::Playing | Phase::Countdown | Phase::Paused);
    let balance = train.grind_balance.clamp(-1.0, 1.0);
    let hot = balance.abs() > BALANCE_DANGER;
    let counting = run.countdown.ceil();
    html! {
        div class="pointer-events-none absolute inset-0 z-30 select-none" data-key="hud" aria-hidden="true" {
            div class="relative h-full w-full overflow-hidden font-mono"
                style="font-size:clamp(10px, 2vmin, 17px);padding-top:env(safe-area-inset-top, 0px);padding-bottom:env(safe-area-inset-bottom, 0px)" {
                @if live {
                    div data-hud="run" data-key="run" class="absolute inset-0" {
                        div class="absolute" style="top:0.7em;left:0.7em" {
                            div class="rounded bg-slate-950/55 backdrop-blur-[2px]" style="padding:0.4em 0.7em" {
                                div class="text-[0.6em] font-bold uppercase tracking-[0.18em] text-sky-300/70" style="line-height:1.4" {
                                    (t.s("score", "Score"))
                                }
                                div class="text-cyan-200 tabular-nums" style="font-size:1.25em;line-height:1.2" {
                                    span data-hud="score" { (number((run.score + 0.5).floor())) }
                                }
                            }
                            // A combo that is not running leaves no trace.
                            @if !combo.chain.is_empty() || combo.pending > 0.0 {
                                div data-hud="combo" data-key="combo" class="rounded bg-slate-950/55 backdrop-blur-[2px]"
                                    style="margin-top:0.4em;padding:0.4em 0.7em;min-width:8.5em" {
                                    div class="flex items-baseline" style="gap:0.45em" {
                                        span data-hud="combo-mult" class="font-black text-purple-200 tabular-nums"
                                            style=(["font-size:1.35em;line-height:1;color:", if combo.multiplier >= MAX_MULTIPLIER { "#fde047" } else { "#e9d5ff" }].concat()) {
                                            "×" (fixed(combo.multiplier, 1))
                                        }
                                        span class="text-fuchsia-300/90 tabular-nums" style="font-size:0.8em" {
                                            "+" span data-hud="combo-pending" { (number((combo.pending + 0.5).floor())) }
                                        }
                                    }
                                    div class="overflow-hidden rounded-full bg-slate-800/80" style="height:0.22em;margin-top:0.3em" {
                                        div data-hud="combo-fill" class="h-full origin-left bg-linear-to-r from-fuchsia-500 to-amber-300"
                                            style=(scale(combo.multiplier / MAX_MULTIPLIER)) {}
                                    }
                                    div style="margin-top:0.35em" {
                                        @for (i, name) in combo.chain.iter().rev().take(CHAIN_SLOTS).enumerate() {
                                            div data-hud="chain-row" class="whitespace-nowrap text-fuchsia-100"
                                                style=(["font-size:0.72em;line-height:1.5;opacity:", &short((1.0 - i as f64 * 0.19).max(0.25))].concat()) {
                                                (name)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div class="absolute -translate-x-1/2" style="top:0.8em;left:50%;width:13em" {
                            div class="text-center text-[0.58em] font-bold uppercase tracking-[0.22em] text-slate-400" style="margin-bottom:0.35em" {
                                (t.s("line", "Line"))
                            }
                            div class="overflow-hidden rounded-full bg-slate-950/70" style="height:0.32em" {
                                div data-hud="progress-fill" class="h-full origin-left bg-linear-to-r from-sky-400 to-cyan-200"
                                    style=(scale(run.progress())) {}
                            }
                        }
                        div class="absolute rounded bg-slate-950/55 text-right backdrop-blur-[2px]" style="top:0.7em;right:0.7em;padding:0.4em 0.7em" {
                            div class="tabular-nums" style="font-size:1.25em;line-height:1.2" {
                                span data-hud="speed" class="text-white"
                                    style=(if train.boost_time > 0.0 { "color:#fbbf24" } else { "color:#ffffff" }) {
                                    ((train.speed * 3.6 + 0.5).floor() as i64)
                                }
                                span class="text-slate-400" style="font-size:0.55em" { " " (t.s("kmh", "km/h")) }
                            }
                            // Crates are what a crash costs.
                            div class="flex justify-end" style="gap:0.22em;margin-top:0.35em" {
                                @for i in 0..train.max_cargo.min(CARGO_PIPS) {
                                    span data-hud="cargo-pip" class="inline-block rounded-[2px] bg-amber-400"
                                        style=(if i < train.cargo { "width:0.52em;height:0.62em;opacity:1" } else { "width:0.52em;height:0.62em;opacity:0.18" }) {}
                                }
                            }
                            div class="text-[0.55em] font-bold uppercase tracking-[0.18em] text-amber-300/70" style="margin-top:0.25em" {
                                (t.s("cargo", "Cargo"))
                            }
                        }
                        @for i in 0..POPUP_SLOTS {
                            @let popup = run.popups.get(i);
                            @let life = popup.filter(|p| p.max_life > 0.0).map_or(0.0, |p| p.life / p.max_life);
                            div data-hud="popup" class="absolute whitespace-nowrap font-black"
                                style=([
                                    "top:", &short(32.0 + i as f64 * 2.8),
                                    "%;left:", &short(50.0 + popup.map_or(0.0, |p| p.anchor) * 40.0),
                                    "%;opacity:", &short((life * 2.6).min(1.0)),
                                    ";font-size:", &short(popup.map_or(0.95, |p| 0.95 * p.emphasis.clamp(1.0, 2.0))),
                                    "em;color:", popup.map_or("inherit", |p| p.color.0),
                                    ";transform:translate(-50%, ", &short(if popup.is_some() { (1.0 - life) * -2.6 } else { 0.0 }),
                                    "em);text-shadow:0 0.1em 0.3em rgba(2,6,23,0.95)",
                                ].concat()) {
                                @if let Some(popup) = popup { (popup.text) }
                            }
                        }
                        // Balance has the middle of the screen: it is a failure that is a second away.
                        @if train.mode == Mode::Grinding {
                            div data-hud="grind" data-key="grind" class="absolute -translate-x-1/2 text-center" style="bottom:5.6em;left:50%;width:20em" {
                                div class="flex items-baseline justify-center" style="gap:0.5em" {
                                    span data-hud="grind-label" class="font-bold uppercase tracking-[0.25em] text-emerald-200"
                                        style=(if hot { "font-size:0.7em;color:#fb7185" } else { "font-size:0.7em;color:#a7f3d0" }) {
                                        (t.s("balance", "Balance"))
                                    }
                                    span data-hud="grind-time" class="text-emerald-300/80 tabular-nums" style="font-size:0.7em" {
                                        (fixed(train.grind_time, 1)) "s"
                                    }
                                }
                                div class="relative rounded-full bg-linear-to-r from-rose-600/60 via-slate-900/80 to-rose-600/60" style="height:0.55em;margin-top:0.3em" {
                                    span class="absolute top-0 h-full -translate-x-1/2 bg-white/25" style="left:50%;width:0.1em" {}
                                    span data-hud="grind-needle" class="absolute rounded-full bg-emerald-400"
                                        style=([
                                            "left:", &short(50.0 + balance * 46.0), "%;top:-0.18em;width:0.42em;height:0.91em;transform:translate(-50%, 0);background:",
                                            if hot { "#fb7185" } else { "#34d399" },
                                        ].concat()) {}
                                }
                            }
                        }
                        div class="absolute -translate-x-1/2 text-center" style="bottom:1.1em;left:50%;width:13em" {
                            @if train.mode == Mode::Drifting {
                                div data-hud="drift" data-key="drift" style="margin-bottom:0.5em" {
                                    div data-hud="drift-label" class="font-bold uppercase tracking-[0.25em] text-cyan-300"
                                        style=(["font-size:0.6em;margin-bottom:0.22em;color:", if train.drift_charge >= 1.0 { "#fde047" } else { "#67e8f9" }].concat()) {
                                        (t.s("drift", "Drift"))
                                    }
                                    div class="overflow-hidden rounded-full bg-slate-950/70" style="height:0.4em" {
                                        div data-hud="drift-fill" class="h-full origin-left bg-linear-to-r from-cyan-400 to-yellow-200"
                                            style=(scale(train.drift_charge)) {}
                                    }
                                }
                            }
                            div class="font-bold uppercase tracking-[0.25em] text-orange-300/80" style="font-size:0.58em;margin-bottom:0.22em" {
                                (t.s("boost", "Boost"))
                            }
                            div class="overflow-hidden rounded-full bg-slate-950/70" style="height:0.45em" {
                                div data-hud="boost-fill" class="h-full origin-left bg-linear-to-r from-orange-500 to-amber-300"
                                    style=(scale(train.boost_meter)) {}
                            }
                        }
                    }
                }
                @if phase == Phase::Countdown {
                    div data-hud="countdown" data-key="countdown" class="absolute inset-0 flex items-center justify-center" {
                        span data-hud="countdown-value" class="font-black text-white"
                            style="font-size:4.5em;text-shadow:0 0.06em 0.28em rgba(2,6,23,0.9)" {
                            @if counting > 0.0 { (counting as i64) } @else { (t.s("countdown-go", "GO!")) }
                        }
                    }
                }
                @if phase == Phase::Paused {
                    div data-hud="paused" data-key="paused" class="absolute inset-0 flex flex-col items-center justify-center bg-slate-950/60 text-center" {
                        span class="font-black text-white" style="font-size:2.2em" { (t.s("paused", "PAUSED")) }
                        span class="text-slate-300" style="font-size:0.9em;margin-top:0.4em" {
                            (t.s("paused-hint", "Tap the screen or press Esc to resume"))
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn touch(t: T) -> Html {
    let base = "pointer-events-auto flex select-none items-center justify-center rounded-full border backdrop-blur-[2px] transition-colors";
    let size = "width:clamp(52px, 11vmin, 84px);height:clamp(52px, 11vmin, 84px);touch-action:none";
    let drift = t.s("drift", "Drift");
    let button = |hold: &str, colors: &str, style: &str, label: &str, inner: Html| {
        html! {
            button type="button" class=([base, " ", colors].concat()) style=(style) aria-label=(label) data-hold=(hold) {
                (inner)
            }
        }
    };
    let plain = "border-white/20 bg-white/10 active:bg-white/25";
    html! {
        div class="pointer-events-none absolute inset-x-0 bottom-0 z-30" data-key="touch"
            style="touch-action:none;padding-bottom:calc(var(--safe-bottom) + 0.75rem);padding-top:var(--safe-top);padding-left:var(--safe-left);padding-right:var(--safe-right)" {
            div class="flex items-end justify-between px-4" {
                // Left thumb: drift and the rails.
                div class="pointer-events-auto flex flex-col items-start gap-2" {
                    (button("drift", "border-cyan-400/35 bg-cyan-500/20 px-4 active:bg-cyan-500/45", "height:clamp(44px, 7.5vmin, 56px);touch-action:none", drift, html! {
                        (icon("Wind", "me-1.5 h-4 w-4 text-cyan-200"))
                        span class="text-[11px] font-black tracking-wider text-cyan-200" { (drift) }
                    }))
                    div class="flex gap-3" dir="ltr" {
                        (button("left", plain, size, t.s("rail-left", "Switch to the left rail"), icon("ArrowLeft", "h-7 w-7 text-white/75")))
                        (button("right", plain, size, t.s("rail-right", "Switch to the right rail"), icon("ArrowRight", "h-7 w-7 text-white/75")))
                    }
                }
                // Right thumb: boost, jump and the trick pad.
                div class="pointer-events-auto flex items-end gap-3" {
                    div class="flex flex-col items-center gap-2" {
                        (button("boost", "border-orange-400/35 bg-orange-500/20 active:bg-orange-500/45", "width:clamp(44px, 9vmin, 68px);height:clamp(44px, 9vmin, 68px);touch-action:none", t.s("boost", "Boost"), icon("Flame", "h-5 w-5 text-orange-300")))
                        (button("jump", "border-emerald-400/30 bg-emerald-500/18 active:bg-emerald-500/40", size, t.s("jump", "Jump — hold to charge"), icon("ChevronsUp", "h-7 w-7 text-emerald-200")))
                    }
                    // A surface to flick on: eight buttons this size could not be hit while the ground comes up.
                    button type="button" class="pointer-events-auto relative select-none rounded-full border border-fuchsia-400/35 bg-fuchsia-500/12 backdrop-blur-[2px] transition-colors active:bg-fuchsia-500/25"
                        style="width:clamp(84px, 20vmin, 148px);height:clamp(84px, 20vmin, 148px);touch-action:none" data-hold="pad"
                        aria-label=(t.s("trick-pad", "Trick pad — flick a direction to trick")) {
                        span class="pointer-events-none absolute inset-0 flex items-center justify-center text-[10px] font-black uppercase tracking-[0.2em] text-fuchsia-200/70" aria-hidden="true" {
                            (t.s("trick", "Trick"))
                        }
                        span class="pointer-events-none absolute inset-[22%] rounded-full border border-dashed border-fuchsia-300/25" aria-hidden="true" {}
                    }
                }
            }
        }
    }
}

pub(super) fn photo_button(t: T) -> Html {
    html! {
        button type="button" data-key="photo-button" data-do=(act(&Msg::PhotoOpen))
            aria-label=(t.s("photo-mode", "Photo mode")) title=(t.s("photo-mode-key", "Photo mode (P)"))
            class="absolute z-30 flex h-11 w-11 items-center justify-center rounded-full bg-black/50 text-white/75 backdrop-blur-sm transition-colors hover:text-white"
            style="top:calc(var(--safe-top) + 5.6rem);right:calc(var(--safe-right) + 0.65rem)" {
            (icon("Camera", "h-4 w-4"))
        }
    }
}
