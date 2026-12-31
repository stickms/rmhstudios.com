//! Tap timing against a metronome (`CalibrationScreen.tsx`): the same sums, to the millisecond.

use kit::js::round;
use kit::sound::{Sound, To, Wave};
use kit::{Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::{Msg as Root, Shared, menu};

const BEAT_MS: f64 = 60000.0 / 120.0;
/// Above this the delay is a wireless link, and no offset makes it feel right.
const BLUETOOTH_HINT_MS: f64 = 80.0;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Start,
    Stop,
    Tap,
    Reset,
    UseDetected,
    Save,
    Cancel,
    Beat(u32),
    Unflash(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Said {
    Tap,
    Stopped,
    Average(i32),
}

pub struct State {
    pub playing: bool,
    pub beats: Vec<f64>,
    /// The offset on the screen, which Save keeps.
    pub offset: f64,
    said: Said,
    flash: bool,
    /// When the last click is heard, on the page's clock.
    last_beat: f64,
    next_at: f64,
    /// Beats of an older run are dropped.
    run: u32,
    /// What the audio stack says it delays, read once as the screen opens.
    detected: Option<f64>,
}

impl State {
    pub fn new(shared: &Shared, latency_ms: f64) -> Self {
        Self {
            playing: false,
            beats: Vec::new(),
            offset: shared.settings.audio_offset,
            said: Said::Tap,
            flash: false,
            last_beat: 0.0,
            next_at: 0.0,
            run: 0,
            detected: (latency_ms > 0.0).then_some(latency_ms),
        }
    }
}

fn own(msg: Msg) -> Root {
    Root::Menu(menu::Msg::Calibration(msg))
}

fn wrap(msg: Msg) -> String {
    act(&own(msg))
}

fn click(state: &mut State, cx: &mut Cx<Root>) {
    cx.play(vec![Sound {
        wave: Wave::Sine,
        at: 0.0,
        secs: 0.1,
        pitch: vec![(0.0, 800.0, To::Set)],
        gain: vec![(0.0, 0.5, To::Set), (0.1, 0.01, To::Curve)],
        filter: None,
    }]);
    // The click is heard an output latency after it is asked for: a tap is measured against that moment, so the offset
    // is the player's own and not their headphones'. Without Web Audio there is no such clock.
    state.last_beat = if cx.music.heard_ms > 0.0 { cx.music.heard_ms } else { cx.now };
    state.flash = true;
    cx.later(80.0, own(Msg::Unflash(state.run)));
    // Each beat is due from the one before, so that waits do not add up.
    state.next_at += BEAT_MS;
    cx.later((state.next_at - cx.now).max(0.0), own(Msg::Beat(state.run)));
}

/// False when the screen is left.
pub fn update(state: &mut State, shared: &mut Shared, msg: Msg, cx: &mut Cx<Root>) -> bool {
    match msg {
        Msg::Start => {
            if !state.playing {
                state.playing = true;
                state.beats.clear();
                state.run += 1;
                state.next_at = cx.now;
                click(state, cx);
            }
        }
        Msg::Stop => {
            if state.playing {
                state.playing = false;
                state.run += 1;
                state.said = Said::Stopped;
            }
        }
        Msg::Tap => {
            if state.playing {
                let mut delta = cx.now - state.last_beat;
                // Early for the next beat rather than late for the last.
                if delta > BEAT_MS / 2.0 {
                    delta -= BEAT_MS;
                }
                let sum: f64 = state.beats.iter().sum::<f64>() + delta;
                let average = round(sum / (state.beats.len() + 1) as f64);
                let over = state.beats.len().saturating_sub(19);
                state.beats.drain(..over);
                state.beats.push(delta);
                state.offset = f64::from(average);
                state.said = Said::Average(average);
            }
        }
        Msg::Reset => {
            state.offset = 0.0;
            state.beats.clear();
        }
        Msg::UseDetected => {
            if let Some(latency) = state.detected {
                state.offset = f64::from(round(-latency)).clamp(-500.0, 500.0);
            }
        }
        Msg::Save => {
            shared.settings.set_audio_offset(state.offset);
            shared.settings.save(cx);
            return false;
        }
        Msg::Cancel => return false,
        Msg::Beat(run) => {
            if run == state.run && state.playing {
                click(state, cx);
            }
        }
        Msg::Unflash(run) => {
            if run == state.run {
                state.flash = false;
            }
        }
    }
    true
}

/// The space bar taps; Enter too, on the pad or nowhere.
pub fn key(state: &State, key: &kit::Key) -> Option<Root> {
    let space = key.code == "Space" || key.key == " ";
    if state.playing && (space || key.key == "Enter") {
        Some(own(Msg::Tap))
    } else if !state.playing && key.key == "Enter" {
        Some(own(Msg::Start))
    } else {
        None
    }
}

const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap border text-sm transition-[background-color,border-color,color,opacity] disabled:pointer-events-none disabled:opacity-45";

pub fn view(state: &State) -> Html {
    let t = use_t("c-game");
    let said = match state.said {
        Said::Tap => t.s("tap-to-beat", "Tap the button or SPACE to the beat!").into(),
        Said::Stopped => t.s("calibration-stopped", "Calibration stopped.").into(),
        Said::Average(avg) => t.with("average-offset", "Average Offset: {{avg}}ms", &[("avg", &avg)]),
    };
    let ghost = "h-9 px-4 pointer-coarse:h-11 font-medium";
    html! {
        div data-key="calibration" class="slice-screen absolute inset-0 z-60 flex items-center-safe justify-center-safe overflow-y-auto overscroll-contain bg-slice-bg p-4" {
            div data-slot="card" class="flex flex-col gap-5 py-5 sm:gap-6 sm:py-6 w-full max-w-md bg-slice-bg text-slice-text border border-slice-border" {
                div data-slot="card-header" class="grid auto-rows-min grid-rows-[auto_auto] items-start gap-2 px-5 sm:px-6" {
                    div data-slot="card-title" class="leading-snug tracking-tight text-2xl font-black text-center text-slice-text-darker" {
                        (t.s("audio-calibration", "AUDIO CALIBRATION"))
                    }
                }
                div data-slot="card-content" class="px-5 sm:px-6 space-y-6 text-center" {
                    p class="text-slice-text-muted text-sm" {
                        (t.s("listen-instruction", "Listen to the beat and tap SPACE or the button exactly when you hear it."))
                    }
                    div class="bg-slice-bg p-8 rounded-full w-48 h-48 mx-auto flex items-center justify-center transition duration-75 border border-slice-border" {
                        // No `button`: the space bar would press it as it is let go, and the tap is its going down.
                        span role="button" tabindex="0" data-slot="button" data-variant="default"
                            data-do=(wrap(if state.playing { Msg::Tap } else { Msg::Start }))
                            class={ (BUTTON) " cursor-pointer w-32 h-32 rounded-full font-bold text-xl border-slice-border "
                                (if state.playing { "bg-blue-500 text-white " } else { "bg-slice-bg text-slice-text-muted " })
                                (if state.flash { "scale-95" } else { "scale-100" }) } {
                            (if state.playing { t.s("tap", "TAP!") } else { t.s("start", "START") })
                        }
                    }
                    div class="space-y-2" {
                        div class="text-3xl font-mono font-bold text-slice-text" { (round(state.offset)) " ms" }
                        div class="text-xs text-slice-text-light font-bold uppercase" role="status" { (said) }
                    }
                    @if let Some(latency) = state.detected {
                        div class="neumorphic-inset px-4 py-3 text-start text-xs space-y-2" {
                            div class="flex items-baseline justify-between gap-3" {
                                span class="text-slice-text-muted" { (t.s("detected-output-latency", "Detected audio output delay")) }
                                span class="font-mono font-bold text-slice-text" { (round(latency)) " ms" }
                            }
                            @if latency > BLUETOOTH_HINT_MS {
                                p class="text-slice-text-light" {
                                    (t.s("bluetooth-latency-hint", "That is wireless-headphone territory. Wired output will feel much tighter than any offset can compensate for."))
                                }
                            }
                            button type="button" class="neumorphic-sm w-full px-3 py-2 font-bold text-slice-primary" data-do=(wrap(Msg::UseDetected)) {
                                (t.with("use-detected-latency", "Start from this ({{ms}} ms)", &[("ms", &(-round(latency)))]))
                            }
                        }
                    }
                    div class="flex gap-4" {
                        button type="button" data-slot="button" data-variant="ghost" disabled[!state.playing] data-do=(wrap(Msg::Stop))
                            class={ (BUTTON) " " (ghost) " flex-1 bg-slice-bg text-slice-text-muted border-slice-border rounded-xl" } { (t.s("stop", "STOP")) }
                        button type="button" data-slot="button" data-variant="ghost" data-do=(wrap(Msg::Reset))
                            class={ (BUTTON) " " (ghost) " flex-1 bg-slice-bg text-slice-text-muted border-slice-border rounded-xl" } { (t.s("reset", "RESET")) }
                    }
                    div class="flex gap-4 pt-4 border-t border-slice-shadow-dark/30" {
                        button type="button" data-slot="button" data-variant="ghost" data-do=(wrap(Msg::Cancel))
                            class={ (BUTTON) " " (ghost) " border-transparent flex-1 text-slice-text-muted" } { (t.s("cancel", "CANCEL")) }
                        button type="button" data-slot="button" data-variant="default" data-do=(wrap(Msg::Save))
                            class={ (BUTTON) " h-9 px-4 pointer-coarse:h-11 flex-1 border-transparent bg-blue-500 hover:bg-blue-600 text-white font-bold rounded-xl" } {
                            (t.s("save-and-exit", "SAVE & EXIT"))
                        }
                    }
                }
            }
        }
    }
}
