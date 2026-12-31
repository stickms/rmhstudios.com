//! What stands over and around the canvas, with React's markup and classes.

use kit::js::short;
use kit::{Html, T, act, html, number, use_t};

use super::{Msg, State, flow};
use crate::engine::constants::{Difficulty, HEALTH_MAX, HitResult, JUDGEMENT_ORDER, MAX_LANE_COVER, MIN_LANE_COVER};
use crate::engine::modifiers::{UnrankedReason, unranked_reason};
use crate::engine::run::SubmitStatus;
use crate::engine::scoring::{calculate_score_multiplier, grade_for};
use crate::engine::settings::{ComboPosition, GameStatus, approach_seconds, reaction_window_ms};
use crate::engine::timing_advice::offset_advice;
use crate::engine::types::{FailReason, Modifiers};
use crate::ui::{Msg as Root, Shared};

/// Shorter than this and a top bar cannot hold the song, the score and the groove.
const TOP_BAR_MIN: f64 = 92.0;
/// Shorter than this and a bottom bar cannot hold the tally.
const BOTTOM_BAR_MIN: f64 = 56.0;

fn on(msg: Msg) -> String {
    act(&Root::Play(msg))
}

/// `toFixed`. `{:.2}` of an `f64` is 20 KB.
pub fn fixed(value: f64, places: u32) -> String {
    let scale = 10f64.powi(places as i32);
    let units = (value.abs() * scale).round() as i64;
    let scale = scale as i64;
    let mut out = String::from(if value < 0.0 && units > 0 { "-" } else { "" });
    out.push_str(&(units / scale).to_string());
    if places > 0 {
        out.push('.');
        out.push_str(&(scale + units % scale).to_string()[1..]);
    }
    out
}

/// `m:ss`.
fn clock(seconds: f64) -> String {
    let whole = seconds.max(0.0) as i64;
    let rest = (100 + whole % 60).to_string();
    [&(whole / 60).to_string(), ":", &rest[1..]].concat()
}

/// A bind as it is printed.
pub fn bind_name(code: &str) -> String {
    [
        ("Mouse0", "LMB"),
        ("Mouse1", "MMB"),
        ("Mouse2", "RMB"),
        ("ArrowUp", "\u{2191}"),
        ("ArrowDown", "\u{2193}"),
        ("ArrowLeft", "\u{2190}"),
        ("ArrowRight", "\u{2192}"),
        ("Key", ""),
    ]
    .iter()
    .fold(code.to_owned(), |out, (from, to)| out.replacen(from, to, 1))
}

/// A Lucide icon, hidden from who cannot see it.
fn icon(shapes: Html, class: &str) -> Html {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            class=(class) aria-hidden="true" { (shapes) }
    }
}

fn paths(of: &[&str]) -> Html {
    html! { @for d in of { path d=(d) {} } }
}

const GEAR: &str = "M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915";

fn gear() -> Html {
    html! { path d=(GEAR) {} circle cx="12" cy="12" r="3" {} }
}

const SKIP_FORWARD: [&str; 2] =
    ["M21 4v16", "M6.029 4.285A2 2 0 0 0 3 6v12a2 2 0 0 0 3.029 1.715l9.997-5.998a2 2 0 0 0 .003-3.432z"];
const ROTATE_CCW: [&str; 2] = ["M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8", "M3 3v5h5"];
const X: [&str; 2] = ["M18 6 6 18", "m6 6 12 12"];
const WAND: [&str; 8] = [
    "m21.64 3.64-1.28-1.28a1.21 1.21 0 0 0-1.72 0L2.36 18.64a1.21 1.21 0 0 0 0 1.72l1.28 1.28a1.2 1.2 0 0 0 1.72 0L21.64 5.36a1.2 1.2 0 0 0 0-1.72",
    "m14 7 3 3",
    "M5 6v4",
    "M19 14v4",
    "M10 2v2",
    "M7 8H3",
    "M21 16h-4",
    "M11 3H9",
];
const WARNING: [&str; 3] = [
    "M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z",
    "M12 9v4",
    "M12 17h.01",
];

/// What every `Button` has (`button.tsx`), with the default size.
macro_rules! button {
    ($own:literal) => {
        concat!(
            "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 h-9 px-4 pointer-coarse:h-11 ",
            $own
        )
    };
}

pub fn view(state: &State, shared: &Shared) -> Html {
    view_with(state, shared, html! {}, html! {})
}

/// The run's screen. `beside` stands next to the stage (a match's board), `over` on the field (its pause and results).
pub fn view_with(state: &State, shared: &Shared, beside: Html, over: Html) -> Html {
    let run = &state.run;
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    let lock = run.status != GameStatus::Menu;
    let playing = run.status == GameStatus::Playing;
    let portrait = state.place.portrait;
    let room = state.place.room.filter(|room| playing && lock && !portrait && room.0 >= TOP_BAR_MIN);
    let mods = flow::modifiers(state, shared.settings.modifiers);
    let stage = match (lock, portrait) {
        (false, _) => "slice-canvas-stage relative z-10 w-full min-w-0 flex-1 ",
        (true, true) => {
            "slice-canvas-stage relative z-10 w-full min-w-0 flex-1 bg-slice-shadow-dark/30 flex items-center justify-center p-1"
        }
        (true, false) => {
            "slice-canvas-stage relative z-10 w-full min-w-0 flex-1 bg-slice-shadow-dark/30 app-stage-fit mx-auto max-w-[1400px] p-4"
        }
    };
    let wrapper = match (lock, portrait) {
        (false, _) => "slice-canvas-wrapper relative bg-slice-bg overflow-hidden h-full w-full",
        (true, true) => {
            "slice-canvas-wrapper relative bg-slice-bg overflow-hidden border border-slice-border h-full w-full"
        }
        (true, false) => {
            "slice-canvas-wrapper relative bg-slice-bg overflow-hidden border border-slice-border app-stage"
        }
    };
    html! {
        div class="slice-canvas-root relative flex flex-col lg:flex-row w-full h-full bg-slice-bg" data-key="si-run" {
            // The margins either side of the field, filled with the music.
            canvas class="pointer-events-none absolute inset-0 z-0 size-full" data-key="si-waves" data-waves aria-hidden="true" data-jelly-zone="playfield" {}
            @if let Some(room) = room { (margins(state, &mods, room)) }
            div class=(stage) data-key="si-stage" {
                div class=(wrapper) {
                    canvas class="slice-canvas-el absolute inset-0 w-full h-full cursor-pointer block touch-none select-none"
                        data-key="si-field" data-canvas data-jelly-zone="playfield" role="img" aria-label="Slice It!" {}
                    @if playing && state.place.touch && !run.is_paused && run.countdown == 0 {
                        div data-key="si-pads" data-mobile-btn class="absolute inset-0 pointer-events-none flex flex-row" aria-hidden="true" {
                            @for lane in ["si-lane-0", "si-lane-1"] {
                                div data-mobile-btn class="pointer-events-auto touch-none select-none flex-1 h-full" style="touch-action:none" data-touch=(lane) {}
                            }
                        }
                    }
                    @if playing && !run.is_loading_song && run.countdown == 0 {
                        button type="button" data-key="si-gear" data-mobile-btn data-do=(on(Msg::Gear))
                            class="absolute top-3 right-3 z-50 w-9 h-9 bg-slice-bg border border-slice-border flex items-center justify-center text-slice-text-muted hover:text-slice-text transition-colors"
                            aria-label=(t.s("settings", "Settings")) { (icon(gear(), "w-4 h-4")) }
                    }
                    @if playing && state.skip && run.countdown == 0 && !run.is_paused {
                        button type="button" data-key="si-skip" data-mobile-btn data-do=(on(Msg::Skip))
                            class="absolute top-14 right-3 z-50 h-8 px-3 bg-slice-bg border border-slice-border flex items-center gap-1.5 text-[11px] font-black uppercase tracking-wide text-slice-text-muted hover:text-slice-text transition-colors" {
                            (icon(paths(&SKIP_FORWARD), "w-3.5 h-3.5"))
                            (ts.s("skip-intro", "Skip"))
                        }
                    }
                    @if state.holding.is_some() {
                        div data-key="si-restarting" class="absolute top-3 left-1/2 -translate-x-1/2 z-50 flex items-center gap-2 bg-slice-bg px-4 py-2 border border-slice-border" role="status" aria-live="polite" {
                            (icon(paths(&ROTATE_CCW), "w-3.5 h-3.5 text-amber-500 animate-spin"))
                            span class="text-xs font-black uppercase tracking-wide text-slice-text" { (ts.s("restarting", "Restarting\u{2026}")) }
                        }
                    }
                    @if run.is_paused && playing && !state.multiplayer { (paused(state, shared)) }
                    @if state.panel && playing && state.multiplayer { (panel(state, shared)) }
                    @if playing { (hud(state, shared, &mods, room.is_some())) }
                    @if playing && run.is_loading_song { (loading(state, t)) }
                    @if (playing || (run.status == GameStatus::Finished && !state.multiplayer)) && run.countdown > 0 {
                        div data-key="si-countdown" class="absolute inset-0 z-70 flex items-center justify-center pointer-events-none" {
                            div data-key=(run.countdown) role="status" {
                                span class="slice-display text-[7rem] sm:text-[12rem] text-slice-text soft-glow-text" { (run.countdown) }
                            }
                        }
                    }
                    (over)
                    @if run.status == GameStatus::Finished && !state.multiplayer && run.countdown == 0 { (results(state, shared, &mods)) }
                    @if !state.place.keyboard && !state.place.gamepad && !state.place.touch { (no_input(t)) }
                }
            }
            (beside)
        }
    }
}

fn no_input(t: T) -> Html {
    html! {
        div data-key="si-no-input" class="absolute bottom-4 left-1/2 -translate-x-1/2 z-90 max-w-md w-[90%]" {
            div class="bg-slice-label border-2 border-slice-accent px-5 py-4 flex items-start gap-3" {
                (icon(paths(&WARNING), "text-slice-accent shrink-0 mt-0.5"))
                div {
                    p class="text-sm font-black text-slice-text uppercase tracking-wide" { (t.s("no-input-device", "No Input Device Detected")) }
                    p class="text-xs text-slice-text-muted mt-1 leading-relaxed" {
                        (t.s("no-input-device-desc", "Connect a keyboard or controller to play. The game requires physical input to hit notes."))
                    }
                }
            }
        }
    }
}

/// React's slider as it looks, under a range input nobody sees, which the finger and the keys work.
fn slider(label: &str, value: f64, min: f64, max: f64, step: f64, msg: Msg) -> Html {
    let percent = ((value.clamp(min, max) - min) / (max - min)) * 100.0;
    let offset = 8.0 - percent / 50.0 * 8.0;
    html! {
        span data-slot="slider" class="relative flex h-11 w-full touch-none items-center select-none" {
            span data-slot="slider-track" class="bg-site-border relative grow overflow-hidden rounded-full h-1 w-full" {
                span data-slot="slider-range" class="bg-site-accent absolute" style={ "top:0;bottom:0;left:0%;right:" (short(100.0 - percent)) "%" } {}
            }
            input class="si-range" type="range" min=(short(min)) max=(short(max)) step=(short(step)) value=(short(value))
                aria-label=(label) data-input=(on(msg));
            span class="pointer-events-none" style={ "position:absolute;left:calc(" (short(percent)) "% + " (short(offset)) "px);transform:translateX(-50%)" } {
                span data-slot="slider-thumb" class="bg-site-accent block size-4 shrink-0 rounded-full border-2 border-site-bg shadow-sm" {}
            }
        }
    }
}

/// Volume, offset, lane cover and keys: what both in-run menus hold.
fn controls(state: &State, shared: &Shared, compact: bool) -> Html {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    let settings = &shared.settings;
    let (name, figure) = if compact {
        ("text-[10px] font-black text-slice-text-muted uppercase tracking-wider", "text-xs font-bold text-blue-500")
    } else {
        ("text-[11px] font-black text-slice-text-muted uppercase tracking-wider", "text-sm font-bold text-blue-500")
    };
    let rows = [
        (t.s("master", "Master"), settings.volume),
        (t.s("music", "Music"), settings.music_volume),
        (t.s("effects", "Effects"), settings.sfx_volume),
    ];
    let bpm = state.engine.active_map().map(|map| map.bpm).filter(|bpm| *bpm > 0.0).unwrap_or(120.0);
    let speed = flow::modifiers(state, settings.modifiers).speed;
    let approach =
        approach_seconds(bpm, settings.scroll_speed, settings.scroll_mode) / if speed > 0.0 { speed } else { 1.0 };
    let reaction = reaction_window_ms(approach, settings.lane_cover_height);
    let (step, value) = if compact {
        (
            "w-6 h-6 rounded-md bg-slice-bg border border-slice-border text-slice-text-darker font-bold text-xs flex items-center justify-center pointer-coarse:w-11 pointer-coarse:h-11",
            "text-xs font-bold text-slice-text-darker w-14 text-center font-mono",
        )
    } else {
        (
            "w-7 h-7 rounded-lg bg-slice-bg border border-slice-border text-slice-text-darker font-bold text-sm flex items-center justify-center pointer-coarse:w-11 pointer-coarse:h-11",
            "text-sm font-bold text-slice-text-darker w-16 text-center font-mono",
        )
    };
    let offset = settings.audio_offset as i64;
    html! {
        @for (which, (label, level)) in rows.into_iter().enumerate() {
            div class="flex flex-col gap-1.5" data-key={ "si-vol-" (which) } {
                div class="flex justify-between items-center" {
                    span class=(name) { (label) }
                    span class=(figure) { (short(level)) "%" }
                }
                (slider(label, level, 0.0, 100.0, 1.0, Msg::Volume(which as u8, "$value".into())))
            }
        }
        div class="flex items-center justify-between gap-2" {
            span class=(name) { (t.s("audio-offset", "Audio Offset")) }
            div class=(if compact { "flex items-center gap-1.5" } else { "flex items-center gap-2" }) {
                button type="button" class=(step) aria-label={ (t.s("audio-offset", "Audio Offset")) " \u{2212}5" } data-do=(on(Msg::Offset(-5))) { "\u{2212}" }
                span class=(value) { (if offset > 0 { "+" } else { "" }) (offset) "ms" }
                button type="button" class=(step) aria-label={ (t.s("audio-offset", "Audio Offset")) " +5" } data-do=(on(Msg::Offset(5))) { "+" }
            }
        }
        div class="flex flex-col gap-1.5" {
            div class="flex justify-between items-center" {
                span class=(name) { (ts.s("lane-cover", "Lane Cover")) }
                span class=(if compact { "text-xs font-bold text-blue-500 font-mono" } else { "text-sm font-bold text-blue-500 font-mono" }) {
                    (ts.with("lane-cover-reaction", "{{ms}}ms", &[("ms", &(reaction as i64))]))
                }
            }
            (slider(t.s("field-lane-cover-height", "Lane cover height"), settings.lane_cover_height, MIN_LANE_COVER, MAX_LANE_COVER, 0.01, Msg::LaneCover("$value".into())))
        }
        div class=(if compact { "flex flex-col gap-1.5" } else { "flex flex-col gap-2" }) {
            span class=(name) { (t.s("keybinds", "Keybinds")) }
            @for (lane, bind) in [&settings.keybinds.lane1, &settings.keybinds.lane2].into_iter().enumerate() {
                div class="flex items-center justify-between" data-key={ "si-lane-row-" (lane) } {
                    span class=(if compact { "text-[10px] font-bold text-slice-text-muted" } else { "text-xs font-bold text-slice-text-muted" }) {
                        (t.with("lane-n", "Lane {{n}}", &[("n", &(lane + 1))]))
                    }
                    @let listening = state.listening == Some(lane as u8);
                    @let class = match (compact, listening) {
                        (false, true) => "px-3 py-1.5 rounded-lg text-xs font-black font-mono transition-colors pointer-coarse:min-h-11 bg-blue-500 text-white animate-pulse",
                        (false, false) => "px-3 py-1.5 rounded-lg text-xs font-black font-mono transition-colors pointer-coarse:min-h-11 bg-slice-bg text-slice-text border border-slice-border",
                        (true, true) => "px-2 py-1 rounded-md text-[10px] font-black font-mono transition-colors pointer-coarse:min-h-11 bg-blue-500 text-white animate-pulse",
                        (true, false) => "px-2 py-1 rounded-md text-[10px] font-black font-mono transition-colors pointer-coarse:min-h-11 bg-slice-bg text-slice-text border border-slice-border",
                    };
                    @if listening {
                        // No button, so that the Space bar and Enter can be bound.
                        span id="si-run-capture" data-key="si-capture" tabindex="0" role="status" class=(class) { (t.s("press-key-btn", "press key / btn...")) }
                    } @else {
                        button type="button" data-key="si-bind" class=(class) data-do=(on(Msg::Listen(lane as u8))) { (bind_name(bind)) }
                    }
                }
            }
        }
    }
}

fn paused(state: &State, shared: &Shared) -> Html {
    let t = use_t("c-game");
    html! {
        div data-key="si-paused" class="absolute inset-0 z-50 bg-black/20 flex items-center-safe justify-center-safe overflow-y-auto" {
            div class="bg-slice-bg p-6 rounded-[30px] border border-slice-border flex flex-col gap-4 items-center w-full max-w-sm mx-4 my-4" {
                h2 class="text-3xl font-black text-slice-text" { (t.s("paused", "PAUSED")) }
                div class="w-full bg-slice-shadow-dark/30 rounded-2xl p-4 border border-slice-border flex flex-col gap-4" {
                    (controls(state, shared, false))
                }
                button type="button" id="si-resume" data-do=(on(Msg::Resume))
                    class=(button!("w-full border-slice-border bg-slice-bg text-slice-text hover:bg-slice-shadow-dark/20")) {
                    (t.s("resume", "RESUME"))
                }
                button type="button" data-do=(on(Msg::Restart))
                    class=(button!("w-full text-slice-text-muted hover:text-slice-text hover:bg-transparent border-slice-border")) {
                    (t.s("retry-game-canvas", "RETRY"))
                }
                button type="button" data-do=(on(Msg::Quit))
                    class=(button!("w-full border-transparent text-red-400 hover:text-red-500 hover:bg-transparent")) {
                    (t.s("quit", "QUIT"))
                }
            }
        }
    }
}

/// A match's settings: the song plays on behind.
fn panel(state: &State, shared: &Shared) -> Html {
    let t = use_t("c-game");
    html! {
        div data-key="si-panel" data-settings-panel
            class="absolute top-14 right-3 z-50 w-[min(18rem,calc(100vw-1.5rem))] max-h-[calc(100%-4rem)] overflow-y-auto bg-slice-bg rounded-[20px] border border-slice-border flex flex-col gap-3 p-4 duration-200" {
            div class="flex items-center justify-between" {
                h2 class="text-sm font-black text-slice-text-darker uppercase tracking-widest" { (t.s("settings", "Settings")) }
                button type="button" id="si-panel-close" data-do=(on(Msg::CloseSettings)) aria-label=(t.s("close", "Close"))
                    class="w-7 h-7 rounded-full bg-slice-bg border border-slice-border flex items-center justify-center text-slice-text-muted hover:text-slice-text pointer-coarse:w-11 pointer-coarse:h-11" {
                    (icon(paths(&X), "w-3.5 h-3.5"))
                }
            }
            div class="bg-slice-shadow-dark/30 rounded-xl p-3 border border-slice-border flex flex-col gap-3" {
                (controls(state, shared, true))
            }
            button type="button" data-do=(on(Msg::Quit))
                class=(button!("w-full border-transparent text-red-400 hover:text-red-500 hover:bg-transparent text-xs font-black")) {
                (t.s("exit-game", "EXIT GAME"))
            }
        }
    }
}

fn loading(state: &State, t: T) -> Html {
    let run = &state.run;
    let seats = &state.seats;
    let ready = seats.iter().filter(|seat| seat.loaded).count();
    let share = if seats.is_empty() { 0.0 } else { ready as f64 / seats.len() as f64 };
    let text = if run.loading_progress_text.is_empty() {
        t.s("loading-assets", "Loading Assets")
    } else {
        &run.loading_progress_text
    };
    html! {
        div data-key="si-loading" class="absolute inset-0 z-60 flex flex-col items-center justify-center bg-slice-bg/95 p-10" role="status" {
            div class="slice-load" {
                div class="slice-load__head" {
                    span class="slice-label" { (text) }
                    span class="slice-load__pct" { (short(run.loading_progress.round())) "%" }
                }
                div class="slice-load__track" { span style={ "transform:scaleX(" (short(run.loading_progress / 100.0)) ")" } {} }
                @if state.multiplayer && !seats.is_empty() {
                    div class="slice-load__players" {
                        p class="slice-label" { (t.s("waiting-for-players-game-canvas", "Waiting for players...")) }
                        div class="slice-load__track slice-load__track--thin" { span style={ "transform:scaleX(" (short(share)) ")" } {} }
                        ol class="slice-load__list" {
                            @for seat in seats {
                                li class="slice-load__row" data-key=(seat.socket_id) data-ready=[seat.loaded.then_some("true")] {
                                    span class="slice-load__name" { (seat.name) }
                                    span class="slice-load__state" {
                                        (if seat.loaded { t.s("player-ready", "Ready \u{2713}") } else { t.s("loading-game-canvas", "Loading") })
                                    }
                                }
                            }
                        }
                    }
                }
                @if !state.multiplayer {
                    p class="slice-label animate-pulse" { (t.s("synchronizing", "Synchronizing with group...")) }
                }
            }
        }
    }
}

/* ── The readouts ─────────────────────────────────────────────────────── */

fn combo_anchor(position: ComboPosition) -> &'static str {
    match position {
        ComboPosition::Left => "left-0",
        ComboPosition::Right => "right-0",
        ComboPosition::Center | ComboPosition::Hidden => "left-1/2 -translate-x-1/2",
    }
}

fn progress(state: &State) -> Html {
    let duration = state.music.duration;
    let at = state.music.at;
    let share = if duration > 0.0 { (at / duration).clamp(0.0, 1.0) * 100.0 } else { 0.0 };
    html! {
        div class="slice-hud-groove" {
            @for start in state.artefacts.sections.iter().filter(|start| **start > 0.0) {
                span class="slice-hud-groove__tick" style={ "left:" (short((start / duration * 100.0).min(100.0))) "%" } {}
            }
            div class="slice-hud-groove__fill" style={ "width:" (short(share)) "%" } {}
            div class="slice-hud-groove__needle" style={ "left:" (short(share)) "%" } {}
        }
    }
}

fn gauge(state: &State, class: &str) -> Html {
    let ts = use_t("r-slice-it");
    let sample = state.engine.state(&state.music);
    let ratio = (sample.health / HEALTH_MAX).clamp(0.0, 1.0);
    let fill = if sample.gauge_broken {
        "h-full origin-left transition-transform duration-150 bg-slice-text-light"
    } else if ratio < 0.5 {
        "h-full origin-left transition-transform duration-150 bg-slice-accent"
    } else {
        "h-full origin-left transition-transform duration-150 bg-slice-primary"
    };
    html! {
        div class="flex items-center gap-2" {
            span class="slice-label shrink-0" {
                (if sample.gauge_broken { ts.s("gauge-broken", "Gauge broken") } else { ts.s("gauge", "Gauge") })
            }
            div class=(class) role="meter" aria-valuemin="0" aria-valuemax="100" aria-valuenow=((ratio * 100.0).round() as i64) aria-label=(ts.s("gauge", "Gauge")) {
                div class=(fill) style={ "width:100%;transform:scaleX(" (short(ratio)) ")" } {}
            }
        }
    }
}

fn lamp(state: &State) -> Option<(&'static str, &'static str)> {
    let ts = use_t("r-slice-it");
    let sample = state.engine.state(&state.music);
    // Only news once the run has something to be full-combo about.
    (sample.notes_resolved >= 8 && sample.is_full_combo).then(|| {
        if sample.is_perfect {
            (ts.s("lamp-perfect", "Perfect"), "slice-label text-slice-primary")
        } else {
            (ts.s("lamp-full-combo", "Full Combo"), "slice-label text-slice-text-muted")
        }
    })
}

/// `margins`: the readouts are in the band above the field, and the field keeps the combo alone.
fn hud(state: &State, shared: &Shared, mods: &Modifiers, margins: bool) -> Html {
    let t = use_t("c-game");
    let position = shared.settings.combo_position;
    let combo = state.run.combo;
    let counter = |top: &str| {
        html! {
            @if combo > 5 && position != ComboPosition::Hidden {
                div data-key="si-combo" class={ (top) " text-center " (combo_anchor(position)) } {
                    div class="slice-hud-combo" { span { "\u{d7}" } (combo) }
                    div class="slice-label mt-0.5 hidden sm:block" { (t.s("combo-label", "Combo")) }
                }
            }
        }
    };
    if margins {
        return html! {
            div data-key="si-hud-slim" class="absolute top-0 left-0 right-0 pointer-events-none z-40 px-3 pt-2 sm:px-6 sm:pt-3" {
                div class="relative" { (counter("absolute top-0")) }
            }
        };
    }
    let sample = state.engine.state(&state.music);
    let duration = state.music.duration;
    html! {
        div data-key="si-hud" class="absolute top-0 left-0 right-0 pointer-events-none z-40 px-3 pt-2 sm:px-6 sm:pt-3 flex flex-col gap-2" {
            @if duration > 0.0 {
                div class="pointer-events-none pr-11 sm:pr-12" data-key="si-progress" {
                    div class="flex items-center gap-2 sm:gap-3" {
                        span class="slice-label w-10 text-right shrink-0" { (clock(state.music.at)) }
                        (progress(state))
                        span class="slice-label w-10 shrink-0" { (clock(duration)) }
                    }
                }
            }
            div class="flex justify-between items-start relative" {
                div class="flex flex-col gap-1.5 items-start" {
                    div {
                        div class="flex items-center gap-3 sm:gap-5" {
                            span class="slice-hud-score" { (number(state.run.score)) }
                            span class="slice-hud-stamp" { (grade_for(sample.accuracy)) }
                        }
                    }
                    span class="slice-figure text-[13px] text-slice-text" { (fixed(sample.accuracy * 100.0, 2)) "%" }
                }
                div class="text-right mr-10 sm:mr-12" {
                    div class="slice-figure text-xl sm:text-3xl font-medium text-slice-text leading-none" { (fixed(mods.speed, 1)) "\u{d7}" }
                }
                (counter("absolute top-0 sm:top-1"))
                @if let Some((word, class)) = lamp(state) {
                    div data-key="si-lamp" class={ "absolute top-16 sm:top-[8.5rem] flex flex-col items-center " (combo_anchor(position)) } {
                        span class=(class) { (word) }
                    }
                }
            }
            @if mods.health_gauge { (gauge(state, "slice-hud-groove")) }
        }
    }
}

fn pressing(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Easy => "EZ",
        Difficulty::Normal => "NM",
        Difficulty::Hard => "HD",
        Difficulty::Expert => "EX",
    }
}

/// The readouts in the room a window taller than 16:9 leaves around the field. Print alone: no pointer events.
fn margins(state: &State, mods: &Modifiers, room: (f64, f64, f64, f64)) -> Html {
    let t = use_t("c-game");
    let (top, bottom, left, width) = room;
    let sample = state.engine.state(&state.music);
    let stats = state.engine.run_stats();
    let playing = state.run.now_playing.as_ref();
    let geometry = ["left:", &short(left), "px;width:", &short(width), "px;height:"].concat();
    let duration = state.music.duration;
    html! {
        div data-key="si-mh-top" class="slice-mh slice-mh--top" style={ (geometry) (short(top)) "px" } {
            div class="slice-mh__row" {
                div class="slice-mh__song" {
                    div class="slice-mh__cover slice-duotone" {
                        @if let Some(url) = playing.and_then(|song| song.cover_url.as_deref()).filter(|url| !url.is_empty()) {
                            img src=(url) alt="";
                        } @else {
                            span class="slice-dots-cyan absolute inset-0" aria-hidden="true" {}
                        }
                    }
                    div class="min-w-0" {
                        div class="slice-label" { (t.s("now-playing", "Now playing")) " \u{b7} " (pressing(mods.difficulty)) }
                        div class="slice-mh__title" { (playing.map_or("\u{2014}", |song| song.title.as_str())) }
                        div class="slice-mh__artist" { (playing.map_or("", |song| song.artist.as_str())) }
                    }
                }
                div class="slice-mh__score" {
                    div class="flex items-center gap-4" {
                        span class="slice-mh__figure" { (number(state.run.score)) }
                        span class="slice-hud-stamp" { (grade_for(sample.accuracy)) }
                    }
                    span class="slice-figure text-[13px] text-slice-text" { (fixed(sample.accuracy * 100.0, 2)) "%" }
                }
                div class="slice-mh__aside" {
                    div class="slice-mh__speed" { (fixed(mods.speed, 1)) "\u{d7}" }
                    div class="slice-label" { "\u{d7}" (fixed(calculate_score_multiplier(mods, false), 2)) }
                }
            }
            @if duration > 0.0 {
                div class="slice-mh__progress" {
                    span class="slice-label w-10 text-right shrink-0" { (clock(state.music.at)) }
                    (progress(state))
                    span class="slice-label w-10 shrink-0" { (clock(duration)) }
                }
            }
        }
        @if bottom >= BOTTOM_BAR_MIN {
            div data-key="si-mh-bottom" class="slice-mh slice-mh--bottom" style={ (geometry) (short(bottom)) "px" } {
                dl class="slice-mh__tally" {
                    @for judgement in JUDGEMENT_ORDER {
                        @let count = stats.judgements.get(judgement);
                        div {
                            dt class="slice-label" { (judgement.word()) }
                            dd class=[tally_class(judgement, count)] { (count) }
                        }
                    }
                    div {
                        dt class="slice-label" { (t.s("max-chain", "Max Chain")) }
                        dd { @if stats.max_combo > 0 { (stats.max_combo) "\u{d7}" } @else { "--" } }
                    }
                }
                div class="slice-mh__lamp" {
                    @if let Some((word, class)) = lamp(state) { span class=(class) { (word) } }
                    @if mods.health_gauge { (gauge(state, "slice-hud-groove w-40")) }
                }
            }
        }
    }
}

fn tally_class(judgement: HitResult, count: u32) -> Option<&'static str> {
    match judgement {
        HitResult::Miss if count > 0 => Some("text-slice-accent"),
        HitResult::Marvelous | HitResult::Perfect => Some("text-slice-primary"),
        _ => None,
    }
}

/* ── The results ──────────────────────────────────────────────────────── */

fn results(state: &State, shared: &Shared, mods: &Modifiers) -> Html {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    let run = &state.run;
    let submit = &state.submit.result;
    let practice = shared.settings.metronome || shared.settings.assist_tick;
    let stats = state.engine.run_stats();
    let timing = state.engine.timing_stats();
    let title = state.engine.active_map().map(|map| map.name.as_str());
    let suggested =
        offset_advice(Some(&timing)).filter(|advice| advice.confident).map(|advice| advice.suggested_delta_ms as i64);
    let delta = submit.previous_best.map(|best| run.score - best);
    let grade = grade_for(run.accuracy);
    let failed = stats.failed.then(|| {
        if stats.fail_reason == Some(FailReason::Perfectionist) {
            ts.s("perfectionist-failed", "NOT PERFECT")
        } else {
            ts.s("gauge-failed", "GAUGE EMPTY")
        }
    });
    html! {
        div data-key="si-results" class="slice-results absolute inset-0 z-50 overflow-y-auto overscroll-contain bg-slice-bg" data-status=(submit.status.word()) {
            div class="slice-results__grid" {
                div class="slice-results__grade" {
                    div class="slice-grade" aria-hidden="true" {
                        span class="slice-grade__half slice-grade__half--top" { (grade) }
                        span class="slice-grade__half slice-grade__half--bot" { (grade) }
                    }
                    span class="sr-only" { (t.with("grade-label", "Grade {{grade}}", &[("grade", &grade)])) }
                    @if submit.status == SubmitStatus::Ok && submit.is_new_best {
                        div class="slice-results__best" role="status" {
                            span class="slice-stamp text-pink-500" { (t.s("new-best", "NEW BEST!")) }
                        }
                    }
                }
                div class="slice-results__notes" {
                    h2 class="slice-display slice-results__title" { (failed.or(title).unwrap_or_else(|| t.s("complete", "COMPLETE"))) }
                    @if let (Some(_), Some(title)) = (failed, title) { div class="slice-serif text-2xl" { (title) } }
                    @if let Some(reason) = unranked_reason(mods, practice) {
                        div class="slice-label mt-3 text-slice-accent" {
                            (t.s("unranked", "Unranked")) " \u{b7} "
                            (match reason {
                                UnrankedReason::Speed => t.s("speed-below", "Speed below 1.0x"),
                                UnrankedReason::Lenient => t.s("unranked-lenient", "Lenient timing"),
                                UnrankedReason::Assist => t.s("unranked-assist", "Assists on"),
                                UnrankedReason::Practice => t.s("unranked-practice", "Practice aids on"),
                            })
                            " \u{b7} " (t.s("not-uploaded", "Score not uploaded"))
                        }
                    }
                    @if let Some(chart) = &run.playing_chart {
                        div class="slice-label mt-3" role="note" {
                            (if chart.status == "draft" {
                                use_t("chart-misses").with("played-draft", "Played on {{chart}} (a draft) \u{2014} not submitted", &[("chart", &chart.name)])
                            } else {
                                use_t("chart-misses").with("played-on-chart", "Played on {{chart}} \u{2014} not on the song's board", &[("chart", &chart.name)])
                            })
                        }
                    }
                    @if stats.notes_resolved > 0 && (stats.is_full_combo || stats.is_perfect) {
                        div class="slice-label mt-3 text-slice-primary" {
                            (if stats.is_perfect { ts.s("lamp-perfect", "Perfect") } else { ts.s("lamp-full-combo", "Full Combo") })
                        }
                    }
                    @if stats.gauge_broken && !stats.failed {
                        div class="slice-label mt-3" { (ts.s("gauge-bonus-lost", "Gauge broke \u{2014} bonus forfeited")) }
                    }
                    div class="slice-results__score" {
                        div class="slice-label" { (t.s("final-score", "Final Score")) }
                        div class="slice-results__figure" { (number(run.score)) }
                        @if let Some(delta) = delta {
                            div class=(if delta > 0.0 { "slice-figure text-sm text-slice-primary" } else { "slice-figure text-sm text-slice-text-muted" }) {
                                @if delta > 0.0 {
                                    (ts.with("best-delta-up", "+{{delta}} on your best", &[("delta", &number(delta))]))
                                } @else {
                                    (ts.with("best-delta-down", "{{delta}} from your best", &[("delta", &number(delta.abs()))]))
                                }
                            }
                        }
                    }
                    dl class="slice-results__tally" {
                        @if stats.notes_resolved > 0 {
                            @for judgement in JUDGEMENT_ORDER {
                                @let count = stats.judgements.get(judgement);
                                div class="slice-leader" {
                                    dt { (judgement.word()) }
                                    i aria-hidden="true" {}
                                    dd class=[tally_class(judgement, count)] { (count) }
                                }
                            }
                        }
                        div class="slice-leader" {
                            dt { (t.s("max-chain", "Max Chain")) } i aria-hidden="true" {}
                            dd { @if run.max_combo > 0 { (run.max_combo) "\u{d7}" } @else { "--" } }
                        }
                        div class="slice-leader" {
                            dt { (t.s("accuracy", "Accuracy")) } i aria-hidden="true" {}
                            dd { (fixed(run.accuracy * 100.0, 2)) "%" }
                        }
                        div class="slice-leader" {
                            dt { (t.s("speed", "Speed")) } i aria-hidden="true" {}
                            dd class="text-slice-text-muted" { (fixed(run.multiplier, 1)) "\u{d7}" }
                        }
                    }
                    @if timing.samples > 0 {
                        div class="slice-results__timing" {
                            dl class="slice-results__timing-list" {
                                dt { (ts.s("unstable-rate", "Unstable rate")) }
                                dd { (fixed(timing.std_dev_ms * 10.0, 0)) }
                                dt { (ts.s("timing-bias", "Bias")) }
                                dd {
                                    (fixed(timing.mean_ms.abs(), 1)) " ms "
                                    (if timing.mean_ms < 0.0 { ts.s("timing-early", "early") } else { ts.s("timing-late", "late") })
                                }
                            }
                            @if let Some(ms) = suggested {
                                button type="button" data-do=(on(Msg::ApplyOffset))
                                    class=(button!("border-transparent slice-btn-alt mt-3 h-auto w-full whitespace-normal py-2.5 text-[11px] normal-case tracking-normal")) {
                                    (icon(paths(&WAND), "w-3.5 h-3.5 shrink-0"))
                                    @if ms > 0 {
                                        (ts.with("apply-offset-late", "You hit late by {{ms}} ms on average \u{2014} apply offset?", &[("ms", &ms.abs())]))
                                    } @else {
                                        (ts.with("apply-offset-early", "You hit early by {{ms}} ms on average \u{2014} apply offset?", &[("ms", &ms.abs())]))
                                    }
                                }
                            }
                        }
                    }
                    div class="slice-results__actions" {
                        button type="button" class=(button!("border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle slice-btn-primary")) data-do=(on(Msg::Again)) {
                            (t.s("retry", "Retry"))
                        }
                        button type="button" class=(button!("border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle slice-btn-alt")) data-do=(on(Msg::Menu)) {
                            (t.s("menu", "Menu"))
                        }
                    }
                }
            }
        }
    }
}
