//! The small games a clash can ask for: a press in the zone, a hold against the drift, a quick choice. Chaos plays foul
//! in the first two. The keyboard can play all three.

use kit::js::short;
use kit::{Cx, Html, act, html};

use super::names::t;
use super::{Hand, Msg};
use crate::engine::clash::{Minigame, MinigameKind};

const BAR_MS: f64 = 950.0;
const HIDDEN_MS: f64 = 120.0;
const HOLD_MS: f64 = 1200.0;
const DRIFT_MS: f64 = 45.0;
const BRACES: i64 = 3;
const BRACE_PULL: f64 = 0.07;
const REVEAL_MS: f64 = 180.0;
const CHOICE_MS: f64 = 750.0;

/// How Chaos plays foul.
#[derive(Clone, Copy, PartialEq)]
enum Foul {
    No,
    Reverse,
    Jitter,
    Shrink,
    Hide,
}

pub struct Playing {
    kind: MinigameKind,
    foul: Foul,
    began: f64,
    now: f64,
    /// Where the mark is, from 0 to 1.
    at: f64,
    result: Option<bool>,
    // The hold.
    held: Option<f64>,
    drifted: f64,
    braces: i64,
    // The choice.
    better: usize,
    chosen: Option<usize>,
}

impl Playing {
    pub fn new(game: Minigame, cx: &mut Cx<Msg>) -> Self {
        let fouls = [Foul::Reverse, Foul::Jitter, Foul::Shrink, Foul::Hide];
        let foul = if game.chaos_distort { fouls[(cx.random() * 4.0) as usize] } else { Foul::No };
        cx.focus(".cl-mini button");
        Self {
            kind: game.kind,
            foul,
            began: cx.now,
            now: cx.now,
            at: if game.kind == MinigameKind::Hold { 0.5 } else { 0.0 },
            result: None,
            held: None,
            drifted: 0.0,
            braces: BRACES,
            better: usize::from(cx.random() >= 0.5),
            chosen: None,
        }
    }

    /// The zone's two ends.
    fn zone(&self) -> (f64, f64) {
        match (self.kind, self.foul == Foul::Shrink) {
            (MinigameKind::Hold, true) => (0.32, 0.68),
            (MinigameKind::Hold, false) => (0.26, 0.74),
            (_, true) => (0.44, 0.56),
            (_, false) => (0.41, 0.59),
        }
    }

    fn in_zone(&self) -> bool {
        let (from, to) = self.zone();
        (from..=to).contains(&self.at)
    }

    /// The hand's own sway: nothing moves by itself once it is over.
    pub fn moving(&self) -> bool {
        self.result.is_none()
    }

    fn end(&mut self, won: bool, ms: f64, cx: &mut Cx<Msg>) {
        self.result = Some(won);
        cx.later(ms, Msg::Settled(won));
    }

    pub fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.now = cx.now;
        if self.result.is_some() {
            return;
        }
        match (self.kind, self.held) {
            (MinigameKind::Press, _) => {
                let gone = (cx.now - self.began) / BAR_MS;
                if gone >= 1.0 {
                    return self.end(false, 400.0, cx);
                }
                if self.foul == Foul::Hide && !self.shown() {
                    return;
                }
                let jitter = if self.foul == Foul::Jitter { (cx.random() - 0.5) * 0.1 } else { 0.0 };
                let at = if self.foul == Foul::Reverse { 1.0 - gone } else { gone };
                self.at = (at + jitter).clamp(0.0, 1.0);
            }
            (MinigameKind::Hold, Some(from)) => {
                while self.drifted + DRIFT_MS <= cx.now {
                    self.drifted += DRIFT_MS;
                    let drift = (cx.random() - 0.5) * 0.2 * if self.foul == Foul::Jitter { 1.6 } else { 1.0 };
                    self.at = (self.at + drift).clamp(0.0, 1.0);
                    if !self.in_zone() {
                        return self.end(false, 300.0, cx);
                    }
                }
                if cx.now - from >= HOLD_MS {
                    self.end(true, 300.0, cx);
                }
            }
            (MinigameKind::Choice, _) if cx.now - self.began >= REVEAL_MS + CHOICE_MS => self.end(false, 350.0, cx),
            _ => {}
        }
    }

    pub fn hand(&mut self, hand: Hand, cx: &mut Cx<Msg>) {
        if self.result.is_some() {
            return;
        }
        match hand {
            Hand::Press => self.end(self.in_zone(), 400.0, cx),
            Hand::Grip if self.held.is_none() => {
                self.held = Some(cx.now);
                self.drifted = cx.now;
            }
            // A key on the held button braces too.
            Hand::Grip | Hand::Brace if self.held.is_some() && self.braces > 0 => {
                self.at += (0.5 - self.at) * BRACE_PULL;
                self.braces -= 1;
            }
            Hand::Let if self.held.is_some() => self.end(false, 300.0, cx),
            Hand::Choose(which) => {
                self.chosen = Some(which);
                self.end(which == self.better, 400.0, cx);
            }
            _ => {}
        }
    }

    /// What the space bar does, wherever the keyboard is.
    pub fn space(&self) -> Option<Hand> {
        match self.kind {
            MinigameKind::Press => Some(Hand::Press),
            MinigameKind::Hold => Some(Hand::Grip),
            MinigameKind::Choice => None,
        }
    }

    fn shown(&self) -> bool {
        self.foul != Foul::Hide || self.now - self.began >= HIDDEN_MS
    }

    pub fn view(&self) -> Html {
        match self.kind {
            MinigameKind::Press => self.press(),
            MinigameKind::Hold => self.hold(),
            MinigameKind::Choice => self.choice(),
        }
    }

    fn band(&self) -> Html {
        let (from, to) = self.zone();
        html! {
            div class="absolute inset-y-0 bg-[#b6ff3c]/25 border border-[#b6ff3c]"
                style={ "left:" (short(from * 100.0)) "%;width:" (short((to - from) * 100.0)) "%" } {}
        }
    }

    fn press(&self) -> Html {
        let t = t();
        html! {
            div class="cl-mini fixed inset-0 z-60" data-key="press" {
                button type="button" data-do=(act(&Msg::Hand(Hand::Press)))
                    class="w-full h-full flex flex-col items-center justify-center gap-4 bg-[#06040a]/85"
                    aria-label=(t.s("press-zone-aria", "Press when the indicator is in the zone")) {
                    span class="cl-display text-sm text-[#b6ff3c]" { (t.s("press-zone-hint", "Press when in the zone")) }
                    span class="block w-full max-w-xs h-10 bg-[#0f0a18] border border-[#5d4590] relative overflow-hidden" {
                        (self.band())
                        @if self.shown() {
                            span class="absolute top-1 bottom-1 left-0 w-1.5 bg-[#a970ff]"
                                style={ "left:calc(" (short(self.at * 100.0)) "% - 3px)" } {}
                        }
                    }
                    @match self.result {
                        Some(true) => span class="cl-display text-[#b6ff3c]" { (t.s("result-hit", "Hit!")) },
                        Some(false) => span class="cl-display text-[#ff4f6e]" { (t.s("result-miss", "Miss")) },
                        None => {}
                    }
                }
            }
        }
    }

    fn hold(&self) -> Html {
        let t = t();
        let gone = self.held.map_or(0.0, |from| ((self.now - from) / HOLD_MS).clamp(0.0, 1.0));
        let holding = self.held.is_some() && self.result.is_none();
        html! {
            div class="cl-mini fixed inset-0 z-60 flex flex-col items-center justify-center gap-6 bg-[#06040a]/85 select-none"
                data-key="hold" data-up=[holding.then(|| act(&Msg::Hand(Hand::Let)))] {
                p class="cl-display text-sm text-[#b6ff3c]" { (t.s("hold-hint", "Hold — Brace to correct drift")) }
                div class="w-full max-w-xs h-12 bg-[#0f0a18] border border-[#5d4590] relative overflow-hidden" {
                    (self.band())
                    div class="pointer-events-none absolute inset-y-1 left-0 w-full"
                        style={ "transform:translateX(" (short(self.at * 100.0)) "%)" } {
                        div class="absolute inset-y-0 -ml-1 w-2 bg-[#a970ff]" {}
                    }
                }
                div class="flex gap-3 items-center" {
                    button type="button" data-down=(act(&Msg::Hand(Hand::Grip))) data-do=(act(&Msg::Hand(Hand::Grip)))
                        class="min-h-12 touch-none select-none border border-[#b6ff3c] bg-[#b6ff3c]/15 px-6 py-3 cl-display text-[#b6ff3c]" {
                        @if holding { (t.s("hold-active", "Holding…")) } @else { (t.s("hold-idle", "Hold")) }
                    }
                    // The finger that comes down braces: a second one makes no click while the first is held.
                    button type="button" data-down=(act(&Msg::Hand(Hand::Brace))) disabled[!holding || self.braces == 0]
                        class="min-h-12 touch-manipulation border border-[#a970ff] bg-[#a970ff]/10 px-4 py-3 cl-display text-[#a970ff] disabled:opacity-40" {
                        (t.count("brace-btn", "Brace ({{count}})", "Brace ({{count}})", self.braces))
                    }
                }
                p class="text-[#a9c49a] text-xs" { (t.s("nudge-hint", "Space or Brace to nudge toward center")) }
                @if gone > 0.0 && self.result.is_none() {
                    div class="w-48 h-1.5 bg-[#241838] overflow-hidden" {
                        div class="h-full bg-[#b6ff3c] w-full origin-left" style={ "transform:scaleX(" (short(gone)) ")" } {}
                    }
                }
                @if self.result == Some(false) {
                    p class="cl-display text-[#ff4f6e]" { (t.s("hold-failed", "Lost grip")) }
                }
            }
        }
    }

    fn choice(&self) -> Html {
        let t = t();
        let ready = self.now - self.began >= REVEAL_MS || self.result.is_some();
        let button = |which: usize, class: &str, name: &str| {
            html! {
                button type="button" data-do=(act(&Msg::Hand(Hand::Choose(which)))) disabled[self.result.is_some()]
                    class={ "border bg-[#0f0a18] px-6 py-4 cl-display disabled:opacity-50 " (class) } { (name) }
            }
        };
        html! {
            div class="cl-mini fixed inset-0 z-60 flex flex-col items-center justify-center gap-6 bg-[#06040a]/85"
                data-key="choice" {
                p class="cl-display text-sm text-[#b6ff3c]" {
                    @if ready { (t.s("choose-quickly", "Choose quickly")) } @else { "…" }
                }
                @if ready {
                    div class="flex gap-4" {
                        (button(0, "border-[#b6ff3c] text-[#b6ff3c] hover:bg-[#b6ff3c]/15", t.s("choice-absorb", "Absorb")))
                        (button(1, "border-[#a970ff] text-[#a970ff] hover:bg-[#a970ff]/15", t.s("choice-deflect", "Deflect")))
                    }
                }
                @match (self.chosen, self.result) {
                    (None, None) => { @if ready { p class="text-[#a9c49a] text-xs" { "~0.7s" } } },
                    (None, _) => p class="cl-display text-[#ff4f6e] text-sm" { (t.s("rapid-too-slow", "Too slow")) },
                    (_, Some(true)) => p class="text-[#e8ffd2] text-sm" { (t.s("rapid-recovered", "Recovered")) },
                    _ => p class="text-[#e8ffd2] text-sm" { (t.s("rapid-staggered", "Staggered")) },
                }
            }
        }
    }
}
