//! Plinko (`PlinkoGame.tsx`). The server says where the ball lands and where it starts; the same sums draw its fall,
//! played as keyframes of `transform` alone, with each touched peg's glow as one of `opacity`. Still shows the end.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement, HtmlInputElement};

use crate::browser::dom::{all, find, set_attr};
use crate::browser::motion::{Play, animate, motion_still};
use crate::browser::{api, document, listen};
use crate::calc::casino::plinko::{BALL, BINS, STEP_MS, WIDTH, fall};
use crate::i18n::use_t;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Drop {
    won: bool,
    payout: i64,
    new_balance: i64,
    #[serde(rename = "startX")]
    start: f64,
    landed_bin: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum At {
    Idle,
    Asking,
    Falling,
    Told,
}

struct Board {
    root: Element,
    bin: Cell<Option<usize>>,
    at: Cell<At>,
    /// The last stake that was a number.
    stake: Cell<i64>,
}

impl Board {
    fn input(&self) -> Option<HtmlInputElement> {
        find(&self.root, "#cs-bet")
    }

    fn typed(&self) -> Option<i64> {
        self.input()?.value().trim().parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| n.trunc() as i64)
    }

    fn set_stake(&self, stake: i64) {
        self.stake.set(stake);
        if let Some(input) = self.input() {
            input.set_value(&stake.to_string());
        }
    }

    /// Enables what can be pressed as things stand.
    fn controls(&self) {
        let (at, t) = (self.at.get(), use_t("c-rmhcoins"));
        let idle = at == At::Idle;
        for button in all::<HtmlButtonElement>(&self.root, "[data-cs=bin], [data-cs=quick]") {
            button.set_disabled(!idle);
        }
        if let Some(input) = self.input() {
            input.set_disabled(!idle);
        }
        if let Some(drop) = find::<HtmlButtonElement>(&self.root, "[data-cs=drop]") {
            drop.set_disabled(!idle || self.bin.get().is_none());
            set_attr(&drop, "aria-busy", (at == At::Asking).then_some("true"));
            if let Some(label) = find::<Element>(&drop, "[data-slot=button-label]") {
                let words =
                    if at == At::Falling { t.s("dropping", "Dropping...") } else { t.s("drop-ball", "Drop Ball") };
                label.set_text_content(Some(words));
            }
        }
        if let Some(broke) = find::<Element>(&self.root, ".cs-broke") {
            set_attr(&broke, "hidden", (!(idle && super::coins() == 0)).then_some(""));
        }
    }

    fn pick(&self, bin: usize) {
        self.bin.set(Some(bin));
        for button in all::<Element>(&self.root, "[data-cs=bin]") {
            let on = button.get_attribute("data-bin").is_some_and(|b| b == bin.to_string());
            set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
        }
        self.controls();
    }

    /// What happened, over the board, for `ms`.
    fn tell(self: &Rc<Self>, words: &str, won: bool, ms: u64) {
        self.at.set(At::Told);
        if let Some(result) = find::<Element>(&self.root, ".cs-result") {
            result.set_text_content(Some(&[if won { "✓ " } else { "✕ " }, words].concat()));
            set_attr(&result, "data-won", Some(if won { "true" } else { "false" }));
        }
        self.controls();
        let board = self.clone();
        set_timeout(
            move || {
                if let Some(result) = find::<Element>(&board.root, ".cs-result") {
                    result.set_text_content(None);
                    set_attr(&result, "data-won", None);
                }
                if let Some(ball) = find::<Element>(&board.root, ".cs-ball") {
                    set_attr(&ball, "hidden", Some(""));
                }
                for bin in all::<Element>(&board.root, "[data-landed]") {
                    set_attr(&bin, "data-landed", None);
                }
                board.at.set(At::Idle);
                board.controls();
            },
            Duration::from_millis(ms),
        );
    }

    fn land(self: &Rc<Self>, drop: &Drop, stake: i64) {
        // The server's bin is the word, whatever the sums here say.
        if let Some(bin) = find::<Element>(&self.root, &format!("[data-bin=\"{}\"]", drop.landed_bin)) {
            set_attr(&bin, "data-landed", Some(""));
        }
        let t = use_t("c-rmhcoins");
        let words = if drop.won {
            confetti(&self.root);
            t.with("result-won", "You won {{payout}} coins!", &[("payout", &drop.payout)]).into_owned()
        } else {
            t.count(
                "result-lost",
                "Ball landed in bin {{bin}}. You lost {{amount}} coin.",
                "Ball landed in bin {{bin}}. You lost {{amount}} coins.",
                usize::try_from(stake).unwrap_or_default(),
            )
            .replace("{{bin}}", &(drop.landed_bin.min(BINS - 1) + 1).to_string())
            .replace("{{amount}}", &stake.to_string())
        };
        self.tell(&words, drop.won, 3000);
        // Last: the games' balance line reads what the board is doing.
        crate::browser::predictions::balance(drop.new_balance);
    }

    fn fall(self: &Rc<Self>, drop: Drop, stake: i64) {
        self.at.set(At::Falling);
        self.controls();
        let (path, hits) = fall(drop.start);
        let place = |(x, y): (f64, f64)| {
            let part = |v: f64| crate::browser::dom::number((v - BALL) / WIDTH * 100.0);
            format!("translate({}cqw, {}cqw)", part(x), part(y))
        };
        let Some(ball) = find::<Element>(&self.root, ".cs-ball") else { return self.land(&drop, stake) };
        set_attr(&ball, "hidden", None);
        let last = path.last().copied().map(place).unwrap_or_default();
        set_attr(&ball, "style", Some(&["transform:", &last].concat()));
        if motion_still() {
            return self.land(&drop, stake);
        }
        let ms = path.len().saturating_sub(1) as f64 * STEP_MS;
        let moves: Vec<String> = path.into_iter().map(place).collect();
        let frames: Vec<[(&str, &str); 1]> = moves.iter().map(|m| [("transform", m.as_str())]).collect();
        let frames: Vec<&[(&str, &str)]> = frames.iter().map(<[_; 1]>::as_slice).collect();
        animate(&ball, &frames, Play { ms, ..Play::default() });
        let glows = all::<Element>(&self.root, ".cs-glow");
        for (peg, step) in hits {
            if let Some(glow) = glows.get(peg) {
                let play = Play { ms: 200.0, delay: step as f64 * STEP_MS, ..Play::default() };
                animate(glow, &[&[("opacity", "1")], &[("opacity", "0")]], play);
            }
        }
        let board = self.clone();
        set_timeout(move || board.land(&drop, stake), Duration::from_secs_f64(ms / 1000.0));
    }

    fn drop_ball(self: &Rc<Self>) {
        if self.at.get() != At::Idle {
            return;
        }
        let coins = super::coins();
        let stake = self.typed().map_or(self.stake.get(), |n| n.min(coins).max(1));
        self.set_stake(stake);
        let Some(bin) = self.bin.get() else { return };
        if stake < 1 || stake > coins {
            return;
        }
        self.at.set(At::Asking);
        self.controls();
        let board = self.clone();
        spawn_local(async move {
            let t = use_t("c-rmhcoins");
            match api::send::<Drop>("POST", "/api/coins/bet", &json!({ "bin": bin, "amount": stake })).await {
                Ok(drop) => board.fall(drop, stake),
                Err(error) if error.status == 0 => board.tell(t.s("error-network", "Network error"), false, 2000),
                Err(error) => {
                    let said = error.message.filter(|m| !m.is_empty());
                    let words = said.as_deref().unwrap_or(t.s("error-generic", "Something went wrong"));
                    board.tell(words, false, 2000);
                }
            }
        });
    }
}

/// A win's burst from the bins, on the compositor alone.
fn confetti(root: &Element) {
    let Some(stage) = find::<Element>(root, ".cs-stage") else { return };
    if motion_still() {
        return;
    }
    for n in 0..36u32 {
        let Ok(piece) = document().create_element("i") else { return };
        set_attr(&piece, "class", Some("cs-confetti"));
        set_attr(&piece, "aria-hidden", Some("true"));
        let _ = stage.append_child(&piece);
        let x = (js_sys::Math::random() - 0.5) * 320.0;
        let y = -80.0 - js_sys::Math::random() * 240.0;
        let to = format!("translate({}px, {}px) rotate({}deg)", x as i32, y as i32, n * 47);
        let play = Play { ms: 900.0, easing: "cubic-bezier(.15,.7,.4,1)", fill: "forwards", ..Play::default() };
        animate(&piece, &[&[("transform", "none"), ("opacity", "1")], &[("transform", &to), ("opacity", "0")]], play);
        set_timeout(move || piece.remove(), Duration::from_secs(1));
    }
}

pub fn attach() {
    let Some(root) = super::root("plinko") else { return };
    let board = Rc::new(Board { root, bin: Cell::new(None), at: Cell::new(At::Idle), stake: Cell::new(1) });
    let held = board.clone();
    listen(&board.root, "click", false, move |event| {
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let Some(pressed) = target.and_then(|t| t.closest("[data-cs]").ok().flatten()) else { return };
        match pressed.get_attribute("data-cs").as_deref() {
            Some("bin") => {
                if let Some(bin) = pressed.get_attribute("data-bin").and_then(|b| b.parse().ok())
                    && held.at.get() == At::Idle
                {
                    held.pick(bin);
                }
            }
            Some("quick") if held.at.get() == At::Idle => {
                let coins = super::coins();
                let asked = pressed.get_attribute("data-amount").and_then(|a| a.parse().ok()).unwrap_or(coins);
                held.set_stake(asked.min(coins));
            }
            Some("drop") => held.drop_ball(),
            _ => {}
        }
    });
    let held = board.clone();
    listen(&board.root, "focusout", false, move |event| {
        let ours = event.target().is_some_and(|t| t.dyn_ref::<HtmlInputElement>().is_some());
        if ours {
            let stake = held.typed().filter(|&n| n >= 1).map_or(1, |n| n.min(super::coins()));
            held.set_stake(stake);
        }
    });
    let held = board.clone();
    listen(&document(), "rmh:coins", false, move |_| held.controls());
    board.controls();
}
