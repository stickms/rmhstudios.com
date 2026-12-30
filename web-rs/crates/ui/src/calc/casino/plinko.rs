//! Plinko: the board's physics (`lib/plinko-physics.ts`), for drawing the ball the server has already placed, and the
//! controls of `PlinkoGame.tsx`.

use std::fmt::Write as _;

use super::js_int;
use super::view::{button, cn, coin, label, off};
use crate::calc::html::esc;
use crate::i18n::use_t;

pub const WIDTH: f64 = 390.0;
pub const HEIGHT: f64 = 420.0;
pub const BINS: usize = 5;
pub const BALL: f64 = 8.0;
pub const PEG: f64 = 4.0;
pub const GROUND: f64 = HEIGHT - 40.0;
pub const DT: f64 = 1.0 / 60.0;
const ROWS: usize = 6;
const GRAVITY: f64 = 900.0;
const DAMPING: f64 = 0.55;
const FASTEST: f64 = 500.0;
const STEPS: usize = 3;
pub const START_Y: f64 = 20.0;
pub const START_VY: f64 = 30.0;

pub fn pegs() -> Vec<(f64, f64)> {
    let mut pegs = Vec::new();
    for row in 0..ROWS {
        let count = if row % 2 == 0 { 7 } else { 8 };
        let y = (row + 1) as f64 / (ROWS + 1) as f64 * (HEIGHT - 60.0) + 20.0;
        pegs.push((PEG, y));
        pegs.push((WIDTH - PEG, y));
        for i in 0..count {
            let across = if row % 2 == 0 { (i + 1) as f64 / 8.0 } else { (f64::from(i) + 0.5) / 8.0 };
            pegs.push((across * WIDTH, y));
        }
    }
    pegs
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}

impl Ball {
    pub fn at(x: f64) -> Self {
        Self { x, y: START_Y, vx: 0.0, vy: START_VY }
    }

    /// One fixed step (`physicsTick`). The peg it last struck, if any.
    pub fn tick(&mut self, pegs: &[(f64, f64)]) -> Option<(f64, f64)> {
        let dt = DT / STEPS as f64;
        let reach = BALL + PEG;
        let mut struck = None;
        for _ in 0..STEPS {
            self.vy = (self.vy + GRAVITY * dt).min(FASTEST);
            self.x += self.vx * dt;
            self.y += self.vy * dt;
            if self.x < BALL {
                self.x = BALL;
                self.vx = self.vx.abs() * 0.5;
            }
            if self.x > WIDTH - BALL {
                self.x = WIDTH - BALL;
                self.vx = -self.vx.abs() * 0.5;
            }
            for &(px, py) in pegs {
                let (dx, dy) = (self.x - px, self.y - py);
                let squared = dx * dx + dy * dy;
                if squared < reach * reach && squared > 0.01 {
                    let distance = squared.sqrt();
                    let (nx, ny) = (dx / distance, dy / distance);
                    let towards = self.vx * nx + self.vy * ny;
                    if towards >= 0.0 {
                        continue;
                    }
                    self.x = px + nx * (reach + 0.5);
                    self.y = py + ny * (reach + 0.5);
                    self.vx -= 2.0 * towards * nx;
                    self.vy -= 2.0 * towards * ny;
                    self.vx *= DAMPING;
                    self.vy *= DAMPING;
                    struck = Some((px, py));
                    break;
                }
            }
        }
        struck
    }
}

/// The bin a ball from `x` lands in, and after how many steps (`simulateFull`).
pub fn fall(x: f64) -> (usize, usize) {
    let pegs = pegs();
    let mut ball = Ball::at(x);
    let mut ticks = 0;
    while ball.y < GROUND && ticks < 600 {
        ball.tick(&pegs);
        ticks += 1;
    }
    let bin = (ball.x / (WIDTH / BINS as f64)).floor().clamp(0.0, (BINS - 1) as f64) as usize;
    (bin, ticks)
}

pub const COLOURS: [&str; BINS] = ["#ef4444", "#f59e0b", "#22c55e", "#3b82f6", "#a855f7"];
pub const DIM: [&str; BINS] = ["#7f1d1d", "#78350f", "#14532d", "#1e3a5f", "#581c87"];

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub bin: Option<usize>,
    pub amount: i64,
    pub typed: String,
    /// Waiting for the server's answer.
    pub sending: bool,
    pub dropping: bool,
    /// What is said over the board, and whether it is a win.
    pub said: Option<(String, bool)>,
}

impl Default for State {
    fn default() -> Self {
        Self { bin: None, amount: 1, typed: "1".into(), sending: false, dropping: false, said: None }
    }
}

impl State {
    pub fn idle(&self) -> bool {
        !self.dropping && self.said.is_none()
    }

    /// `handleBetBlur`.
    pub fn settle(&mut self, coins: i64) {
        self.amount = match js_int(&self.typed) {
            Some(n) if n >= 1 => n.min(coins),
            _ => 1,
        };
        self.typed = self.amount.to_string();
    }

    pub fn quick(&mut self, amount: i64, coins: i64) {
        if self.idle() {
            self.amount = amount.min(coins);
            self.typed = self.amount.to_string();
        }
    }

    /// `handleSubmit`: the bin and stake to send, when a drop may be asked for. It is then `sending`, and asks no more.
    pub fn drop_ball(&mut self, coins: i64) -> Option<(usize, i64)> {
        if !self.idle() || self.sending {
            return None;
        }
        if let Some(n) = js_int(&self.typed) {
            self.amount = n.min(coins).max(1);
        }
        self.typed = self.amount.to_string();
        let bin = self.bin?;
        if self.amount < 1 || self.amount > coins {
            return None;
        }
        self.sending = true;
        Some((bin, self.amount))
    }
}

/// What the board says once the ball is down.
pub fn verdict(won: bool, payout: i64, bin: usize, amount: i64) -> String {
    let t = use_t("c-rmhcoins");
    if won {
        return t.with("result-won", "You won {{payout}} coins!", &[("payout", &payout)]).into_owned();
    }
    t.count(
        "result-lost",
        "Ball landed in bin {{bin}}. You lost {{amount}} coin.",
        "Ball landed in bin {{bin}}. You lost {{amount}} coins.",
        amount.max(0) as usize,
    )
    .replace("{{bin}}", &(bin + 1).to_string())
    .replace("{{amount}}", &amount.to_string())
}

/// The board's two sides. The canvas is left to what draws on it.
pub fn view(state: &State, coins: i64) -> String {
    let t = use_t("c-rmhcoins");
    let idle = state.idle();
    let mut out = String::from(
        r#"<div class="@container"><div class="flex flex-col @3xl:flex-row @3xl:items-start @3xl:justify-center gap-4 sm:gap-6 py-4 sm:py-6"><div data-key="board" class="w-full max-w-[390px] mx-auto @3xl:mx-0 aspect-390/420 relative shrink-0 rounded-site border border-site-border overflow-hidden">"#,
    );
    let _ = write!(
        out,
        r#"<div data-own data-key="canvas" class="w-full h-full"><canvas width="{WIDTH}" height="{HEIGHT}" class="w-full h-full" role="img" aria-label="Plinko"></canvas></div>"#
    );
    out += r#"<div data-key="said" role="status" class="absolute inset-0 flex items-center justify-center pointer-events-none">"#;
    if let Some((text, won)) = &state.said {
        let tone = if *won { "bg-site-success" } else { "bg-site-danger" };
        let _ = write!(
            out,
            r#"<div class="{tone} rounded-site px-4 py-2.5 mx-2 font-semibold text-sm sm:text-lg text-center">{}</div>"#,
            esc(text)
        );
    }
    let _ = write!(
        out,
        r#"</div></div><div data-key="controls" class="w-full @3xl:max-w-md mx-auto @3xl:mx-0 flex flex-col gap-4"><div class="w-full"><p class="text-sm text-site-text-muted mb-2">{}</p><div class="flex gap-1.5 sm:gap-2" dir="ltr">"#,
        esc(t.s("select-a-bin", "Select a bin:"))
    );
    for i in 0..BINS {
        let on = state.bin == Some(i);
        // Light on every bin in every theme: the bins are dark by Day too.
        let look = if on { "ring-2 ring-site-accent text-casino-ink scale-105" } else { "text-casino-ink" };
        let colour = if on { COLOURS[i] } else { DIM[i] };
        out += &button(
            &format!("bin:{i}"),
            &format!(
                "flex-1 min-h-11 py-2 rounded-site text-sm font-semibold transition active:scale-95 {look} disabled:opacity-50"
            ),
            &format!(r#"style="background-color:{colour}" aria-pressed="{on}" {}"#, off(!idle)),
            &(i + 1).to_string(),
        );
    }
    let field = esc(t.s("field-bet-amount", "Bet amount"));
    let _ = write!(
        out,
        r#"</div></div><div class="w-full"><p class="text-sm text-site-text-muted mb-2">{}</p><div class="flex flex-col gap-2"><div class="relative"><input aria-label="{field}" type="number" dir="ltr" inputmode="numeric" min="1" max="{coins}" value="{}" data-field="stake" {} class="surface-field border w-full px-3 py-2.5 text-site-text text-sm focus:outline-none focus:ring-2 focus:ring-site-accent/40 disabled:opacity-50">{}</div><div class="grid grid-cols-4 gap-1.5">"#,
        esc(t.s("bet-amount", "Bet amount:")),
        esc(&state.typed),
        off(!idle),
        coin("absolute right-3 top-1/2 -translate-y-1/2 w-4 h-4 pointer-events-none"),
    );
    let quick = cn(
        "h-9 px-4 text-sm font-medium text-site-text",
        "h-auto min-h-10 px-0 text-xs font-semibold text-site-text-muted hover:text-site-text",
    );
    for amount in [1, 5, 10] {
        out += &button(&format!("stake:{amount}"), &quick, off(!idle), &label(&amount.to_string()));
    }
    let all = cn(
        "h-9 px-4 text-sm font-medium text-site-text",
        "h-auto min-h-10 px-0 text-xs font-semibold text-site-accent",
    );
    out += &button(&format!("stake:{coins}"), &all, off(!idle), &label(t.s("bet-all", "All")));
    let words = if state.dropping { t.s("dropping", "Dropping...") } else { t.s("drop-ball", "Drop Ball") };
    let go = cn("shrink-0 text-sm font-medium", "shrink-0 w-full min-h-11 font-semibold rounded-site text-base");
    let busy = if state.sending { r#"aria-busy="true""# } else { "" };
    let _ = write!(
        out,
        "</div></div></div>{}",
        button("drop", &go, &[off(!idle || state.bin.is_none() || state.sending), busy].join(" "), &label(words))
    );
    if coins == 0 && idle {
        let _ = write!(
            out,
            r#"<p class="text-sm text-site-text-muted text-center">{} <span class="text-site-accent">{}</span> {}</p>"#,
            esc(t.s("out-of-coins", "You're out of coins! Visit the")),
            esc(t.s("shop-tab", "Shop")),
            esc(t.s("out-of-coins-suffix", "tab to get more.")),
        );
    }
    out + "</div></div></div>"
}
