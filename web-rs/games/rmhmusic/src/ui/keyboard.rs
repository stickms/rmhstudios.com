//! `OnScreenKeyboard.tsx`: two octaves of piano, of which the CSS shows as many white keys as fit. The device makes
//! its notes (`Command::Press`), so a screen hears them as it hears any other input.
//!
//! A finger holds its key until it is lifted; a mouse held down slides from key to key. Space and Enter give a short
//! note. The keyboard holds one set of keys: the lifting of the first finger lets go of them all.

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};

use super::shell::{BARE, Icon, icon, t};
use super::{Msg as App, Shared, env};
use crate::device::Command;
use crate::engine::notes::midi_to_name;

const DEFAULT_OCTAVE: i32 = 4;
const MIN_OCTAVE: i32 = 2;
const MAX_OCTAVE: i32 = 6;
const BLACK_SHARE: f64 = 0.62;
/// How long a note pressed from the keyboard sounds.
const TAP_MS: f64 = 300.0;

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Down(i32),
    Over(i32),
    Up,
    Tap(i32),
    Let(i32),
    Octave(i32),
    Measure,
}

pub struct Keys {
    octave: i32,
    held: Vec<i32>,
    down: bool,
    lifted: f64,
    /// White keys in view, for the tab order.
    whites: i32,
}

impl Default for Keys {
    fn default() -> Self {
        Self { octave: DEFAULT_OCTAVE, held: Vec::new(), down: false, lifted: -1000.0, whites: 14 }
    }
}

impl Keys {
    fn press(&mut self, midi: i32, cx: &mut Cx<App>) {
        if !self.held.contains(&midi) {
            self.held.push(midi);
            Command::Press(midi).send(cx);
        }
    }

    pub fn release_all(&mut self, cx: &mut Cx<App>) {
        for midi in self.held.drain(..) {
            Command::Release(midi).send(cx);
        }
        self.down = false;
    }

    pub fn update(&mut self, msg: Msg, cx: &mut Cx<App>) {
        match msg {
            Msg::Down(midi) => {
                Command::Wake.send(cx);
                self.down = true;
                self.press(midi, cx);
            }
            Msg::Over(midi) => {
                if self.down && !self.held.contains(&midi) {
                    self.release_all(cx);
                    self.down = true;
                    self.press(midi, cx);
                }
            }
            Msg::Up => {
                self.release_all(cx);
                self.lifted = cx.now;
            }
            Msg::Tap(midi) => {
                // The click that follows a finger's own press says nothing more.
                if !self.down && cx.now - self.lifted > 80.0 {
                    Command::Wake.send(cx);
                    Command::Press(midi).send(cx);
                    cx.later(TAP_MS, App::Keys(Msg::Let(midi)));
                }
            }
            Msg::Let(midi) => Command::Release(midi).send(cx),
            Msg::Octave(by) => {
                let next = (self.octave + by).clamp(MIN_OCTAVE, MAX_OCTAVE);
                if next != self.octave {
                    self.release_all(cx);
                    self.octave = next;
                }
            }
            Msg::Measure => {
                if let Some(width) = env::width(".rmm-keys__bed") {
                    self.whites = ((width / 44.0).floor() as i32).clamp(7, 14);
                }
            }
        }
    }

    pub fn view(&self, s: &Shared, class: &str) -> Html {
        self.view_marked(s, class, None, None, false)
    }

    /// With a note marked as the right one, and perhaps one as the wrong one. A right note out of view brings its
    /// octave into view.
    /// `find`: the tall keys with no letters on them, for a lesson that asks where a key is.
    pub fn view_marked(&self, s: &Shared, class: &str, right: Option<i32>, wrong: Option<i32>, find: bool) -> Html {
        let t = t();
        let shown_whites = |first: i32| {
            (first..first + 24)
                .filter(|m| !matches!(m.rem_euclid(12), 1 | 3 | 6 | 8 | 10))
                .nth(self.whites.max(1) as usize - 1)
                .unwrap_or(first + 23)
        };
        let mut octave = self.octave;
        if let Some(right) = right
            && !(12 * (octave + 1)..=shown_whites(12 * (octave + 1))).contains(&right)
        {
            octave = (right.div_euclid(12) - 1).clamp(MIN_OCTAVE, MAX_OCTAVE);
        }
        let first = 12 * (octave + 1);
        let from = midi_to_name(f64::from(first), false);
        let mut before = 0;
        let keys: Vec<(i32, bool, i32)> = (first..first + 24)
            .map(|midi| {
                let black = matches!(midi.rem_euclid(12), 1 | 3 | 6 | 8 | 10);
                let at = (midi, black, before);
                before += i32::from(!black);
                at
            })
            .collect();
        let octave = "w-11 shrink-0 border-app-border-bright px-0 aria-disabled:opacity-50";
        let outer = format!("rmm-keys {class}");
        html! {
            div class=(outer) data-jelly-zone="playfield" data-key="keys" data-up=[self.down.then(|| act(&App::Keys(Msg::Up)))] {
                div dir="ltr" class="mb-2 flex items-center gap-2" {
                    button type="button" data-do=(act(&App::Keys(Msg::Octave(-1)))) aria-disabled=[(self.octave <= MIN_OCTAVE).then_some("true")]
                        aria-label=(t.s("keyboard-octave-down", "Lower octave")) class={ (BARE) " " (octave) } {
                        (icon(Icon::Minus, "h-4 w-4"))
                    }
                    div aria-hidden="true" class="rmm-keys__strip flex h-11 min-w-0 flex-1 items-center justify-center select-none" {
                        span class="rmm-display rounded-app-sm bg-app-bg px-2 text-base text-app-text-muted" { (from) }
                    }
                    button type="button" data-do=(act(&App::Keys(Msg::Octave(1)))) aria-disabled=[(self.octave >= MAX_OCTAVE).then_some("true")]
                        aria-label=(t.s("keyboard-octave-up", "Higher octave")) class={ (BARE) " " (octave) } {
                        (icon(Icon::Plus, "h-4 w-4"))
                    }
                }
                p class="sr-only" aria-live="polite" { (t.with("keyboard-from", "Keyboard from {{note}}", &[("note", &from)])) }
                div dir="ltr" role="group" aria-label=(t.with("keyboard-label-from", "Piano keyboard from {{note}}", &[("note", &from)]))
                    class=(if find { "rmm-keys__bed relative flex rounded-app-sm select-none rmm-keys__bed--tall" } else { "rmm-keys__bed relative flex rounded-app-sm select-none h-40 sm:h-48" }) {
                    @for (midi, black, white_before) in keys {
                        @let lit = s.devices.sounding(midi);
                        @let name = midi_to_name(f64::from(midi), false);
                        @let shown = white_before < self.whites;
                        @let class = if black {
                            if lit { "rmm-keys__black absolute top-0 z-10 h-[60%] border border-(--rmm-key-black) transition-colors bg-(--rmm-key-lit)" }
                            else { "rmm-keys__black absolute top-0 z-10 h-[60%] border border-(--rmm-key-black) transition-colors bg-(--rmm-key-black)" }
                        } else if lit {
                            "rmm-keys__white relative flex h-full items-end justify-center border border-app-border-bright pb-2 text-xs font-medium transition-colors bg-(--rmm-key-lit) text-(--rmm-key-lit-ink)"
                        } else {
                            "rmm-keys__white relative flex h-full items-end justify-center border border-app-border-bright pb-2 text-xs font-medium transition-colors bg-(--rmm-key-white) text-(--rmm-key-white-ink)"
                        };
                        @let style = if black {
                            format!("touch-action:none;--rmm-at:{};--rmm-wb:{white_before};--rmm-share:{}", kit::js::short(f64::from(white_before) - BLACK_SHARE / 2.0), kit::js::short(BLACK_SHARE))
                        } else {
                            "touch-action:none".to_owned()
                        };
                        button type="button" data-key={ "k" (midi) } aria-label=(name) aria-pressed=(if lit { "true" } else { "false" })
                            aria-hidden=[(!shown).then_some("true")] tabindex=[(!shown).then_some("-1")] class=(class) style=(style)
                            data-do=(act(&App::Keys(Msg::Tap(midi)))) data-down=(act(&App::Keys(Msg::Down(midi))))
                            data-over=(act(&App::Keys(Msg::Over(midi)))) {
                            @if right == Some(midi) || wrong == Some(midi) {
                                // Wider than a black key, so it must not take the neighbouring keys' presses.
                                svg viewBox="0 0 28 20" aria-hidden="true"
                                    class={ "pointer-events-none absolute left-1/2 h-4 w-5 -translate-x-1/2 "
                                        (if black { "bottom-3 " } else { "bottom-8 " })
                                        (if right == Some(midi) { "text-app-accent" } else if black { "text-(--rmm-key-white)" } else { "text-app-danger" }) } {
                                    ellipse cx="14" cy="10" rx="9.5" ry="6.5" transform="rotate(-20 14 10)"
                                        fill=(if right == Some(midi) { "currentColor" } else { "none" }) stroke="currentColor" stroke-width="1.6" {}
                                }
                            }
                            @if !black && !find {
                                span aria-hidden="true" {
                                    @if midi % 12 == 0 { (name) } @else { (name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-')) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
