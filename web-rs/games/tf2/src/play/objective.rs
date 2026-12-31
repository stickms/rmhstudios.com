//! The objective by mode (`ObjectiveStatus.tsx`): the round timer, the hill's clocks, the points, the flags and the
//! cart. Colour is never the only signal.

use std::f64::consts::PI;

use kit::{Html, html};
use tf2_client::hud::state::{ControlPoint, Flag, FlagStatus, Match, Mode, Payload, clock};

use super::layout::Panels;
use super::words;
use crate::t;

pub fn view(round: &Match, team: i32, panels: &Panels) -> Html {
    html! {
        div class="tf2g-panel" data-key="objective" style=(panels.style("HudObjectiveStatus")) {
            (timer(round, team))
            @match round.mode {
                Mode::Pl => { @for (i, cart) in round.payloads.iter().enumerate() { (payload(i, cart)) } }
                Mode::Ctf => { (flags(round, team)) }
                _ => { (points(&round.control_points)) }
            }
        }
        (koth(round, panels))
    }
}

fn timer(round: &Match, team: i32) -> Html {
    let Some(timer) = round.timer.as_ref().filter(|_| round.mode != Mode::Koth) else { return html! {} };
    let t = t();
    let frac = if timer.length > 0.0 { (timer.remaining / timer.length).clamp(0.0, 1.0) } else { 1.0 };
    let full = 2.0 * PI * 8.0;
    let dash = [(full * frac).to_string(), full.to_string()].join(" ");
    html! {
        div class={ "tf2g-timer tf2g-team-" (team) } data-key="timer" data-urgent=(!timer.setup && timer.remaining <= 30.0)
            role="timer" {
            div class="tf2g-timer-box" {
                span class="tf2g-timer-value tf2g-shadow" {
                    @if timer.overtime { (t.s("overtime_short", "OT")) } @else { (clock(timer.remaining)) }
                }
                svg class="tf2g-timer-ring" viewBox="0 0 20 20" aria-hidden="true" {
                    circle class="bg" cx="10" cy="10" r="8" {}
                    circle class="fg" cx="10" cy="10" r="8" stroke-dasharray=(dash) transform="rotate(-90 10 10)" {}
                }
            }
            @if timer.setup {
                span class="tf2g-timer-tag" data-kind="setup" { (t.s("setup", "Setup")) }
            } @else if timer.overtime {
                span class="tf2g-timer-tag" data-kind="overtime" { (t.s("overtime", "Overtime")) }
            }
        }
    }
}

fn koth(round: &Match, panels: &Panels) -> Html {
    let Some(k) = &round.koth else { return html! {} };
    let t = t();
    let (blue, red) = (clock(k.blue), clock(k.red));
    html! {
        div class="tf2g-panel" data-key="koth" style=(panels.style("HudKothTimeStatus")) role="timer" {
            div class="tf2g-koth" {
                div class="tf2g-koth-clock tf2g-team-3 tf2g-shadow" data-active=(k.active == 3)
                    aria-label=(t.with("koth_blu", "BLU clock {{time}}", &[("time", &blue)])) { (blue) }
                div class="tf2g-koth-clock tf2g-team-2 tf2g-shadow" data-active=(k.active == 2)
                    aria-label=(t.with("koth_red", "RED clock {{time}}", &[("time", &red)])) { (red) }
            }
        }
    }
}

fn fill(team: i32) -> &'static str {
    match team {
        2 => "rgb(184 56 59)",
        3 => "rgb(88 133 162)",
        _ => "rgb(124 124 124)",
    }
}

fn points(all: &[ControlPoint]) -> Html {
    html! {
        @if !all.is_empty() {
            ul class="tf2g-cps" data-key="points" aria-label=(t().s("cps_aria", "Control points")) {
                @for cp in all { (point(cp)) }
            }
        }
    }
}

fn point(cp: &ControlPoint) -> Html {
    let t = t();
    let owner = if cp.owner != 0 { words::team(cp.owner) } else { t.s("cp_neutral", "nobody") };
    let n = cp.index + 1;
    let mut desc = t.with("cp_aria", "Point {{n}}, owned by {{owner}}", &[("n", &n), ("owner", &owner)]).into_owned();
    if cp.capping_team != 0 {
        let team = words::team(cp.capping_team);
        let pct = (cp.progress * 100.0).round();
        desc += ". ";
        desc += &t.with("cp_aria_capping", "{{team}} capturing, {{pct}}%", &[("team", &team), ("pct", &pct)]);
    }
    if cp.locked {
        desc += ". ";
        desc += t.s("cp_aria_locked", "Locked");
    }
    if cp.blocked {
        desc += ". ";
        desc += t.s("cp_aria_blocked", "Blocked");
    }
    let h = 24.0 * cp.progress;
    let shown = if cp.capping_team != 0 { cp.capping_team } else { cp.owner };
    html! {
        li class={ "tf2g-cp tf2g-team-" (shown) } data-key=(cp.index) aria-label=(desc) {
            svg viewBox="0 0 28 28" aria-hidden="true" {
                rect x="1" y="1" width="26" height="26" rx="3" fill=(fill(cp.owner)) stroke="rgb(0 0 0 / 0.6)"
                    stroke-width="1.5" {}
                @if cp.capping_team != 0 {
                    rect x="2" y=(26.0 - h) width="24" height=(h) fill=(fill(cp.capping_team)) opacity="0.95" {}
                }
                @if cp.locked {
                    g fill="rgb(235 226 202)" opacity="0.9" {
                        rect x="9" y="13" width="10" height="8" rx="1" {}
                        path d="M11 13v-3a3 3 0 0 1 6 0v3" fill="none" stroke="rgb(235 226 202)" stroke-width="1.6" {}
                    }
                }
                @if cp.blocked { path d="M5 5L23 23M23 5L5 23" stroke="rgb(255 230 120)" stroke-width="2" {} }
            }
            @if !cp.locked { span class="tf2g-cp-label tf2g-shadow" { (n) } }
            @if cp.capping_team != 0 && cp.cappers > 0.0 { span class="tf2g-cp-cappers" { "×" (cp.cappers) } }
            @if let Some(wait) = cp.unlocks_in { span class="tf2g-cp-timer tf2g-shadow" { (wait.ceil()) } }
        }
    }
}

fn glyph(status: FlagStatus) -> Html {
    html! {
        svg viewBox="0 0 24 24" aria-hidden="true" {
            path d="M5 3v19" stroke="rgb(235 226 202)" stroke-width="2" {}
            path d="M6 4h12l-3 4 3 4H6z" fill="rgb(235 226 202)" opacity=(if status == FlagStatus::Home { "1" } else { "0.55" }) {}
            @if status == FlagStatus::Stolen { path d="M14 15l5 3-5 3z" fill="rgb(255 230 120)" {} }
            @if status == FlagStatus::Dropped { path d="M13 21h9" stroke="rgb(255 230 120)" stroke-width="2.4" {} }
        }
    }
}

fn flag(of: Option<&Flag>, team: i32, score: f64) -> Html {
    let t = t();
    html! {
        div class={ "tf2g-flag tf2g-team-" (team) } {
            span class="tf2g-flag-score tf2g-shadow" { (score) }
            @if let Some(f) = of {
                (glyph(f.status))
                span class="tf2g-flag-status" {
                    @match (f.status, f.returns_in) {
                        (FlagStatus::Home, _) => { (t.s("flag_home", "At base")) }
                        (FlagStatus::Stolen, _) => { (t.with("flag_taken", "Taken by {{name}}", &[("name", &f.carrier_name)])) }
                        (FlagStatus::Dropped, Some(wait)) => {
                            (t.with("flag_dropped_returns", "Dropped, returns in {{s}}", &[("s", &wait.ceil())]))
                        }
                        (FlagStatus::Dropped, None) => { (t.s("flag_dropped", "Dropped")) }
                    }
                }
            }
        }
    }
}

/// BLU's panel on the left and RED's on the right, as the game has them.
fn flags(round: &Match, team: i32) -> Html {
    if round.flags.is_empty() {
        return html! {};
    }
    let t = t();
    let of = |team| round.flags.iter().find(|f| f.team == team);
    html! {
        @if round.flags.iter().any(|f| f.carried_by_local) {
            div class="tf2g-flag-carried tf2g-shadow" data-key="carried" role="status" {
                (t.s("flag_you_have", "You have the enemy intelligence!"))
            }
        }
        div class="tf2g-flags" data-key="flags" role="status" data-local-team=(team) {
            (flag(of(3), 3, round.blue_flag_caps))
            div class="tf2g-flag-to" { (t.with("flag_playing_to", "Playing to {{n}}", &[("n", &round.flag_cap_limit)])) }
            (flag(of(2), 2, round.red_flag_caps))
        }
    }
}

fn payload(i: usize, p: &Payload) -> Html {
    let t = t();
    let pct = (p.progress * 100.0).round();
    let aria =
        t.with("payload_aria", "Payload {{pct}}% of the way, {{n}} pushing", &[("pct", &pct), ("n", &p.pushers)]);
    html! {
        div class={ "tf2g-payload tf2g-team-" (p.team) } data-key={ "cart-" (i) } role="meter" aria-valuemin="0"
            aria-valuemax="100" aria-valuenow=(pct) aria-label=(aria) {
            div class="tf2g-payload-track" { div class="tf2g-payload-done" style={ "width:" (pct) "%" } {} }
            @for c in &p.checkpoints {
                span class="tf2g-payload-point" data-captured=(c.captured) style={ "left:" (c.at * 100.0) "%" }
                    aria-hidden="true" {}
            }
            div class="tf2g-payload-cart" style={ "left:" (pct) "%" } aria-hidden="true" {
                svg viewBox="0 0 26 26" {
                    rect x="3" y="7" width="20" height="12" rx="2" fill="rgb(235 226 202)" stroke="rgb(0 0 0 / 0.6)" {}
                    circle cx="8" cy="21" r="3" fill="rgb(46 43 42)" {}
                    circle cx="18" cy="21" r="3" fill="rgb(46 43 42)" {}
                }
                @if p.pushers > 0.0 { span class="tf2g-payload-pushers tf2g-shadow" { "×" (p.pushers) } }
                @if p.receding { span class="tf2g-payload-pushers" { (t.s("payload_receding", "Rolling back")) } }
                @if p.blocked { span class="tf2g-payload-pushers" { (t.s("payload_blocked", "Blocked")) } }
            }
        }
    }
}
