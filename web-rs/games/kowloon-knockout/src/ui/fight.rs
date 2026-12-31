//! `HUD.tsx`, `MobileControls.tsx`, the training panel of `TrainingRoom.tsx` and the frame of `GameView.tsx`, with the
//! pure decisions of `render/hudModel.ts`.

use kit::{Html, T, act, html, use_t};

use super::{App, Msg, NS};
use crate::engine::Punch;
use crate::engine::fighter_def;
use crate::engine::training::{Contact, Dummy, Training};
use crate::engine::world::{Mode, Phase, TEAM_COLORS};
use crate::net::session::{Hud, HudFighter, Session};

const SEAT_KANJI: [&str; 4] = ["龍", "武", "港", "夜"];
const HP_WARN: f64 = 0.5;
const HP_LOW: f64 = 0.25;
const SEGMENTS: f64 = 10.0;
const STICK_DEADZONE: f64 = 0.14;

pub fn hp_fraction(health: f64, max: f64) -> f64 {
    if max > 0.0 { (health / max).clamp(0.0, 1.0) } else { 0.0 }
}

pub fn hp_tone(part: f64) -> &'static str {
    if part > HP_WARN {
        "ok"
    } else if part > HP_LOW {
        "warn"
    } else {
        "low"
    }
}

/// Any health at all keeps one cell lit.
pub fn lit_segments(part: f64) -> i32 {
    if part <= 0.0 { 0 } else { ((part * SEGMENTS).ceil().clamp(1.0, SEGMENTS)) as i32 }
}

pub fn seconds_left(frames: i32) -> i32 {
    (frames.max(0) + 59) / 60
}

/// The local fighter first, then by seat, dealt to two columns.
pub fn columns(fighters: &[HudFighter]) -> [Vec<&HudFighter>; 2] {
    let mut ordered: Vec<&HudFighter> = fighters.iter().collect();
    kit::js::sort_few(&mut ordered, |f| (!f.local, f.seat));
    let mut columns = [Vec::new(), Vec::new()];
    for (i, f) in ordered.into_iter().take(4).enumerate() {
        columns[i % 2].push(f);
    }
    columns
}

/// A thumb's place from the stick's middle, as the knob's offset and the move.
pub fn stick_vector(dx: f64, dy: f64, radius: f64) -> ((f64, f64), (f64, f64)) {
    let mag = crate::engine::maths::hypot(dx, dy);
    if radius <= 0.0 || mag == 0.0 {
        return ((0.0, 0.0), (0.0, 0.0));
    }
    let (ux, uy) = (dx / mag, dy / mag);
    let clamped = mag.min(radius);
    let n = clamped / radius;
    let scaled = if n < STICK_DEADZONE { 0.0 } else { (n - STICK_DEADZONE) / (1.0 - STICK_DEADZONE) };
    ((ux * clamped, uy * clamped), (ux * scaled, uy * scaled))
}

/// What a player can usefully be told depends on who dropped: the fight is the host's.
pub fn net_notice(app: &App) -> Option<&'static str> {
    if app.screen != super::Screen::Fight {
        return None;
    }
    let t = use_t(NS);
    let own = app.session.as_ref().map_or(0, |session| session.local_seat);
    if app.reconnecting {
        Some(t.s("net-reconnecting", "Connection lost. Reconnecting to the match..."))
    } else if app.offline.contains(&0) && own != 0 {
        Some(t.s("net-host-offline", "The host lost connection. Waiting for them to return..."))
    } else if app.offline.iter().any(|seat| *seat != own) {
        Some(t.s("net-peer-offline", "A player lost connection. A CPU takes their place if they do not return."))
    } else {
        None
    }
}

fn panel(t: T, f: &HudFighter, side: &str, mode: Mode) -> Html {
    let hp = hp_fraction(f.health, f.max_health);
    let stamina = hp_fraction(f.stamina, f.max_stamina);
    let low = f.alive && hp <= HP_LOW;
    let color = fighter_def(f.class).color;
    let color =
        if mode == Mode::Teams { TEAM_COLORS.get(usize::from(f.team)).copied().unwrap_or(&color) } else { &color };
    let wins = f.round_wins as usize;
    let class = [
        "kk-fp kk-fp--",
        side,
        if f.local { " is-local" } else { "" },
        if f.alive { "" } else { " is-down" },
        if low { " is-low" } else { "" },
    ]
    .concat();
    html! {
        article class=(class) style={ "--seat:" (color) } data-key=(f.seat) {
            span.kk-fp__kanji aria-hidden="true" { (SEAT_KANJI[usize::from(f.seat % 4)]) }
            header.kk-fp__head {
                span.kk-fp__tag { "P" (f.seat + 1) }
                @if f.local { span.kk-fp__you aria-hidden="true" { "▶" } }
                span.kk-fp__name { (f.name) }
                span.kk-fp__pips role="img" aria-label=(t.with("hud-round-wins", "Round wins: {{n}}", &[("n", &wins)])) {
                    ("◆".repeat(wins)) ("◇".repeat(2_usize.saturating_sub(wins)))
                }
            }
            div.kk-bar.kk-bar--hp data-tone=(hp_tone(hp)) role="meter" aria-valuemin="0" aria-valuemax="100"
                aria-valuenow=(kit::js::round(hp * 100.0))
                aria-label=(t.with("hud-health", "{{name}} health", &[("name", &f.name)])) {
                i style={ "--lit:" (lit_segments(hp)) ";--cells:10" } {}
            }
            div.kk-bar.kk-bar--st role="meter" aria-valuemin="0" aria-valuemax="100"
                aria-valuenow=(kit::js::round(stamina * 100.0))
                aria-label=(t.with("hud-stamina", "{{name}} stamina", &[("name", &f.name)])) {
                i style={ "width:" (kit::js::short(stamina * 100.0)) "%" } {}
            }
        }
    }
}

fn hud(hud: &Hud) -> Html {
    let t = use_t(NS);
    let seconds = seconds_left(hud.round_time);
    let [left, right] = columns(&hud.fighters);
    let text = hud.round_end_text.as_str();
    let (kind, end) = match text {
        "K.O." => ("ko", t.s("hud-ko", "K.O.").to_owned()),
        "DRAW" => ("draw", t.s("hud-draw", "DRAW").to_owned()),
        "DECISION" => ("decision", t.s("hud-decision", "DECISION").to_owned()),
        _ => match text.strip_suffix(" WINS") {
            Some(name) => ("wins", t.with("hud-wins", "{{name}} WINS", &[("name", &name)]).into_owned()),
            None => ("other", text.to_owned()),
        },
    };
    let kanji = match kind {
        "ko" => "擊倒",
        "draw" => "平手",
        _ => "勝利",
    };
    let color = hud.fighters.iter().find(|f| f.seat == hud.combo_seat).map(|f| fighter_def(f.class).accent);
    html! {
        div.app-hud.kk-hud {
            div.kk-hud__bar {
                div.kk-hud__col.kk-hud__col--l { @for f in left { (panel(t, f, "l", hud.mode)) } }
                div class={ "kk-plate" (if seconds <= 10 { " is-urgent" } else { "" }) } role="timer"
                    aria-label=(t.with("hud-time-left", "Seconds left: {{n}}", &[("n", &seconds)])) {
                    div.kk-plate__round { (t.with("hud-round", "ROUND {{n}}", &[("n", &hud.round)])) }
                    div.kk-plate__time aria-hidden="true" { (seconds) }
                    div.kk-plate__mode {
                        (if hud.mode == Mode::Teams { t.s("hud-teams", "TEAMS") } else { t.s("hud-ffa", "FREE-FOR-ALL") })
                    }
                }
                div.kk-hud__col.kk-hud__col--r { @for f in right { (panel(t, f, "r", hud.mode)) } }
            }
            @if !hud.combo.is_empty() {
                div.kk-callout data-key=(hud.combo) style={ "--c:" (color.map_or("#ffcc00", |c| c.0)) } role="status" {
                    (hud.combo)
                }
            }
            @if hud.phase == Phase::Countdown {
                div.kk-banner-layer {
                    div class={ "kk-banner kk-banner--slam " (if hud.countdown > 0 { "kk-banner--count" } else { "kk-banner--fight" }) }
                        data-key=(hud.countdown) {
                        @if hud.countdown > 0 { (hud.countdown) } @else { (t.s("hud-fight", "FIGHT!")) }
                    }
                }
            }
            @if hud.phase == Phase::RoundEnd {
                div.kk-banner-layer.kk-banner-layer--end data-key="end" {
                    div class={ "kk-banner-band kk-banner-band--" (kind) } aria-hidden="true" {}
                    div.kk-banner-stack {
                        div class={ "kk-banner kk-banner--slam kk-banner--end kk-banner--" (kind) } role="status" { (end) }
                        div.kk-banner-kanji aria-hidden="true" { (kanji) }
                    }
                }
            }
        }
    }
}

/// The stick (the canvas under it hears the thumb) and the pad.
fn touch(app: &App) -> Html {
    let t = use_t(NS);
    let pad = [
        (Punch::Jab, "j", "#3de8ff", t.s("pad-jab", "JAB"), t.s("pad-jab-full", "Jab")),
        (Punch::Hook, "l", "#ffd23f", t.s("pad-hook", "HOK"), t.s("pad-hook-full", "Hook")),
        (Punch::Cross, "k", "#ff2d95", t.s("pad-cross", "CRS"), t.s("pad-cross-full", "Cross")),
        (Punch::Uppercut, "u", "#ff7a3d", t.s("pad-uppercut", "UPR"), t.s("pad-uppercut-full", "Uppercut")),
    ];
    let held = app.controls.block;
    let knob = app.stick.map_or((0.0, 0.0), |stick| stick.knob);
    let short = kit::js::short;
    html! {
        div class={ "app-hud kk-controls" (if app.lefty { " kk-controls--lefty" } else { "" }) } {
            div.kk-stick-zone role="group" aria-label=(t.s("pad-stick", "Movement stick")) style="pointer-events:none" {
                div class={ "kk-stick" (if app.stick.is_some() { " is-active" } else { "" }) }
                    style=[app.stick.map(|s| ["position:fixed;left:", &short(s.origin.0), "px;top:", &short(s.origin.1), "px"].concat())] {
                    div.kk-stick__knob style={ "transform:translate(calc(-50% + " (short(knob.0)) "px), calc(-50% + " (short(knob.1)) "px))" } {}
                }
            }
            div.kk-pad {
                button.kk-swap type="button" aria-label=(t.s("pad-swap", "Swap control sides")) data-do=(act(&Msg::Swap)) { "⇄" }
                @for (punch, cell, color, word, full) in pad {
                    button class={ "kk-btn kk-btn--" (cell) } type="button" style={ "--c:" (color) } aria-label=(full)
                        data-down=(act(&Msg::Punch(punch))) { (word) }
                }
                button class={ "kk-btn kk-btn--b" (if held { " is-down" } else { "" }) } type="button" style="--c:#a66bff"
                    aria-label=(t.s("pad-block-full", "Block (hold)")) data-down=(act(&Msg::Block(true)))
                    data-up=[held.then(|| act(&Msg::Block(false)))] { (t.s("pad-block", "BLK")) }
            }
        }
    }
}

fn held_label(x: f64, z: f64) -> String {
    let across = if x > 0.3 {
        "→"
    } else if x < -0.3 {
        "←"
    } else {
        ""
    };
    let along = if z > 0.3 {
        "↓"
    } else if z < -0.3 {
        "↑"
    } else {
        ""
    };
    if across.is_empty() && along.is_empty() { "·".to_owned() } else { [across, along].concat() }
}

fn training(room: &Training) -> Html {
    let t = use_t("f-action");
    let frames = t.s("kk-train-frame-data", "Frame data");
    let inputs = t.s("kk-train-inputs", "Inputs");
    let dummy = t.s("kk-train-dummy", "Dummy");
    let length = room.slot_length();
    let history: Vec<String> = room.inputs.iter().map(|punch| punch.word().to_uppercase()).collect();
    let button = |msg: Msg, off: bool, word: &str| {
        html! { button type="button" disabled[off] data-do=(act(&msg)) { (word) } }
    };
    html! {
        div.kk-training-panel data-floating="feature-overlay" {
            h2 { (t.s("kk-train-title", "Training room")) }
            section aria-label=(frames) {
                h3 { (frames) }
                @if let Some(fd) = room.frames {
                    dl {
                        dt { (t.s("kk-train-move", "Move")) } dd { (fd.punch.word()) }
                        dt { (t.s("kk-train-startup", "Startup")) } dd { (fd.startup) "f" }
                        dt { (t.s("kk-train-active", "Active")) } dd { (fd.active) "f" }
                        dt { (t.s("kk-train-recovery", "Recovery")) } dd { (fd.recovery) "f" }
                        dt { (t.s("kk-train-total", "Total")) } dd { (fd.total) "f" }
                        dt { (t.s("kk-train-result", "Result")) }
                        dd {
                            (match fd.result {
                                Contact::Pending => t.s("kk-train-pending", "..."),
                                Contact::Whiff => t.s("kk-train-whiff", "Whiff"),
                                Contact::Hit => t.s("kk-train-hit", "Hit"),
                                Contact::Block => t.s("kk-train-block", "Blocked"),
                            })
                        }
                        @if matches!(fd.result, Contact::Hit | Contact::Block) {
                            dt { (t.s("kk-train-advantage", "Advantage")) }
                            dd {
                                @match fd.advantage {
                                    Some(n) => { (if n > 0 { "+" } else { "" }) (n) "f" }
                                    None => "...",
                                }
                            }
                        }
                    }
                } @else {
                    p { (t.s("kk-train-no-move", "Throw a punch (J K L U).")) }
                }
            }
            section aria-label=(inputs) {
                h3 { (inputs) }
                p.kk-train-held aria-live="off" {
                    (held_label(room.held.move_x, room.held.move_z))
                    @if room.held.block { " " (t.s("kk-train-block-held", "BLOCK")) }
                }
                p.kk-train-history { (if history.is_empty() { "·".to_owned() } else { history.join(" ") }) }
            }
            section aria-label=(dummy) {
                h3 { (dummy) }
                p {
                    @match room.dummy {
                        Dummy::Recording => (t.s("kk-train-recording", "Recording: you control the dummy")),
                        Dummy::Playing => (t.count("kk-train-playing", "Replaying {{n}} frame", "Replaying {{n}} frames", length as i64).replace("{{n}}", &length.to_string())),
                        Dummy::Idle if length > 0 => (t.count("kk-train-saved", "Slot holds {{n}} frame", "Slot holds {{n}} frames", length as i64).replace("{{n}}", &length.to_string())),
                        Dummy::Idle => (t.s("kk-train-empty", "Slot empty")),
                    }
                }
                div.kk-train-row {
                    (button(Msg::Record, room.dummy == Dummy::Recording, t.s("kk-train-record", "Record")))
                    (button(Msg::Stop, room.dummy == Dummy::Idle, t.s("kk-train-stop", "Stop")))
                    (button(Msg::Play, length == 0 || room.dummy == Dummy::Recording, t.s("kk-train-play", "Play")))
                    (button(Msg::Clear, length == 0, t.s("kk-train-clear", "Clear")))
                }
            }
            div.kk-train-row {
                button type="button" aria-pressed=(room.show_hitbox) data-do=(act(&Msg::Hitbox)) {
                    (t.s("kk-train-hitbox", "Hitboxes"))
                }
                (button(Msg::Spacing, false, t.s("kk-train-reset", "Reset spacing")))
                (button(Msg::Exit, false, t.s("kk-train-exit", "Exit")))
            }
        }
    }
}

/// The floating ▼ and P-number over each head.
fn nameplates(app: &App, session: &Session) -> Html {
    html! {
        div aria-hidden="true" style="position:absolute;inset:0;overflow:hidden;pointer-events:none" {
            @for plate in app.show.plates() {
                @if let Some(info) = session.seats.iter().find(|s| s.seat == plate.seat) {
                    @let color = if plate.seat == session.local_seat { "#ffcc00" } else { &fighter_def(info.class).accent };
                    div data-key=(plate.seat) style={ "position:absolute;left:" (kit::js::short(plate.x))
                        "%;top:" (kit::js::short(plate.y)) "%;transform:translate(-50%,-50%) scale(" (kit::js::short(plate.scale)) ")" } {
                        div.kk-nameplate style={ "color:" (color) ";--plate:" (color) } {
                            div.kk-nameplate-tag { "P" (plate.seat + 1) }
                            div.kk-nameplate-tri { "▼" }
                        }
                    }
                }
            }
        }
    }
}

pub fn arena(app: &App) -> Html {
    let t = use_t(NS);
    let session = app.session.as_ref();
    let room = session.and_then(|session| match &session.kind {
        crate::net::session::Kind::Sim(sim) => sim.training.as_ref(),
        crate::net::session::Kind::Guest(_) => None,
    });
    html! {
        div class={ "kk-arena" (if app.touch() { " kk-arena--touch" } else { "" }) } data-key="arena"
            style="position:absolute;inset:0;overflow:hidden" {
            div.kk-canvas-host {
                canvas data-canvas data-pointer="canvas" data-jelly-zone="playfield" style="width:100%;height:100%;touch-action:none" {}
                @if let Some(session) = session { (nameplates(app, session)) }
            }
            (app.show.notice())
            @if let Some(session) = session { (hud(&session.hud())) }
            @if let Some(room) = room { (training(room)) }
            @if app.touch() {
                (touch(app))
            } @else {
                div.kk-controls-hint {
                    span { kbd { "WASD" } " " (t.s("move", "Move")) }
                    span { kbd { "Space" } " " (t.s("block", "Block")) }
                    span { kbd { "J K L U" } " " (t.s("punches-game-view", "Punches")) }
                }
            }
        }
    }
}
