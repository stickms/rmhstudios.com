//! Plinko: the drop is asked for once, and the ball is only drawn to where the server's answer puts it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement};

use super::morph::morph;
use crate::browser::api;
use crate::browser::dom::find;
use crate::browser::motion::motion_still;
use crate::calc::casino::plinko::{self, BALL, BINS, Ball, COLOURS, DIM, DT, GROUND, HEIGHT, PEG, State, WIDTH};
use crate::i18n::use_t;

/// What asks for the next frame holds itself until the ball is down.
type Frame = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

struct Inner {
    host: Element,
    state: RefCell<State>,
    pegs: Vec<(f64, f64)>,
    /// The bin the last ball is shown in, until the board is cleared.
    landed: Cell<Option<usize>>,
    over: Cell<bool>,
    coins: Rc<dyn Fn() -> i64>,
    balance: Rc<dyn Fn(i64)>,
}

#[derive(Clone)]
pub struct Plinko(Rc<Inner>);

fn dot(ctx: &CanvasRenderingContext2d, x: f64, y: f64, radius: f64, fill: &str) {
    ctx.begin_path();
    let _ = ctx.arc(x, y, radius, 0.0, std::f64::consts::TAU);
    ctx.set_fill_style_str(fill);
    ctx.fill();
}

impl Plinko {
    pub fn start(host: Element, coins: Rc<dyn Fn() -> i64>, balance: Rc<dyn Fn(i64)>) -> Self {
        let this = Self(Rc::new(Inner {
            host,
            state: RefCell::default(),
            pegs: plinko::pegs(),
            landed: Cell::new(None),
            over: Cell::new(false),
            coins,
            balance,
        }));
        this.draw();
        this
    }

    pub fn leave(&self) {
        self.0.over.set(true);
    }

    fn context(&self) -> Option<CanvasRenderingContext2d> {
        let canvas: HtmlCanvasElement = find(&self.0.host, "canvas")?;
        Some(canvas.get_context("2d").ok()??.unchecked_into())
    }

    fn board(&self, ctx: &CanvasRenderingContext2d, glow: Option<(f64, f64)>) {
        let selected = self.0.state.borrow().bin;
        let landed = self.0.landed.get();
        let ground = ctx.create_linear_gradient(0.0, 0.0, 0.0, HEIGHT);
        let _ = ground.add_color_stop(0.0, "#1a1b2e");
        let _ = ground.add_color_stop(1.0, "#0d0d1a");
        ctx.set_fill_style_canvas_gradient(&ground);
        ctx.fill_rect(0.0, 0.0, WIDTH, HEIGHT);
        for &(x, y) in &self.0.pegs {
            if glow == Some((x, y)) {
                dot(ctx, x, y, PEG * 3.0, "rgba(255, 215, 0, 0.15)");
                dot(ctx, x, y, PEG + 1.0, "#FFD700");
            } else {
                dot(ctx, x, y, PEG, "#4a4b54");
            }
        }
        let (high, wide) = (40.0, WIDTH / BINS as f64);
        let top = HEIGHT - high;
        for i in 0..BINS {
            let left = i as f64 * wide;
            let lit = selected == Some(i) || landed == Some(i);
            ctx.set_fill_style_str(if lit { COLOURS[i] } else { DIM[i] });
            ctx.fill_rect(left + 1.0, top, wide - 2.0, high);
            ctx.set_fill_style_str(if lit { "#ffffff" } else { "#9a9ba4" });
            ctx.set_font("bold 14px sans-serif");
            ctx.set_text_align("center");
            let _ = ctx.fill_text(&(i + 1).to_string(), left + wide / 2.0, top + 25.0);
            if selected == Some(i) && landed != Some(i) {
                ctx.set_stroke_style_str("#F5A623");
                ctx.set_line_width(2.0);
                ctx.stroke_rect(left + 1.0, top, wide - 2.0, high);
            }
        }
    }

    fn ball(&self, ctx: &CanvasRenderingContext2d, x: f64, y: f64) {
        dot(ctx, x + 2.0, y + 2.0, BALL, "rgba(0,0,0,0.3)");
        let Ok(gold) = ctx.create_radial_gradient(x - 2.0, y - 2.0, 1.0, x, y, BALL) else { return };
        let _ = gold.add_color_stop(0.0, "#FFD700");
        let _ = gold.add_color_stop(1.0, "#D4920B");
        ctx.begin_path();
        let _ = ctx.arc(x, y, BALL, 0.0, std::f64::consts::TAU);
        ctx.set_fill_style_canvas_gradient(&gold);
        ctx.fill();
    }

    pub fn draw(&self) {
        if self.0.over.get() {
            return;
        }
        let html = plinko::view(&self.0.state.borrow(), (self.0.coins)());
        morph(&self.0.host, &html);
        if !self.0.state.borrow().dropping
            && let Some(ctx) = self.context()
        {
            self.board(&ctx, None);
        }
    }

    pub fn press(&self, act: &str) {
        let (act, arg) = act.split_once(':').unwrap_or((act, ""));
        let coins = (self.0.coins)();
        match act {
            "bin" => {
                let mut state = self.0.state.borrow_mut();
                if state.idle() {
                    state.bin = arg.parse().ok();
                }
            }
            "stake" => self.0.state.borrow_mut().quick(crate::calc::casino::js_int(arg).unwrap_or(0), coins),
            "drop" => {
                let asked = self.0.state.borrow_mut().drop_ball(coins);
                if let Some((bin, amount)) = asked {
                    self.ask(bin, amount);
                }
            }
            _ => return,
        }
        self.draw();
    }

    pub fn typed(&self, value: &str) {
        self.0.state.borrow_mut().typed = value.to_owned();
    }

    pub fn left_field(&self) {
        let coins = (self.0.coins)();
        self.0.state.borrow_mut().settle(coins);
        self.draw();
    }

    /// Says `words` over the board for `ms`, then clears it.
    fn say(&self, words: String, won: bool, ms: u64) {
        {
            let mut state = self.0.state.borrow_mut();
            state.dropping = false;
            state.said = Some((words, won));
        }
        self.draw();
        let this = self.clone();
        set_timeout(
            move || {
                this.0.state.borrow_mut().said = None;
                this.0.landed.set(None);
                this.draw();
            },
            Duration::from_millis(ms),
        );
    }

    fn ask(&self, bin: usize, amount: i64) {
        let this = self.clone();
        spawn_local(async move {
            // Asked once: a drop whose answer is lost is not asked for again.
            let answer = api::send::<Value>("POST", "/api/coins/bet", &json!({ "bin": bin, "amount": amount })).await;
            this.0.state.borrow_mut().sending = false;
            let t = use_t("c-rmhcoins");
            match answer {
                Ok(data) => this.fall(&data, amount),
                Err(error) if error.status == 0 => {
                    this.say(t.s("error-network", "Network error").to_owned(), false, 2000)
                }
                Err(error) => {
                    let words = error.message.filter(|m| !m.is_empty() && error.status != 200);
                    let words = words.unwrap_or_else(|| t.s("error-generic", "Something went wrong").to_owned());
                    this.say(words, false, 2000);
                }
            }
        });
    }

    fn done(&self, won: bool, payout: i64, bin: usize, amount: i64, balance: i64) {
        self.0.landed.set(Some(bin));
        if let Some(ctx) = self.context() {
            self.0.state.borrow_mut().dropping = false;
            self.board(&ctx, None);
        }
        (self.0.balance)(balance);
        if won && !motion_still() {
            super::confetti::burst((bin as f64 + 0.5) / BINS as f64);
        }
        self.say(plinko::verdict(won, payout, bin, amount), won, 3000);
    }

    fn fall(&self, data: &Value, amount: i64) {
        let number = |key: &str| data[key].as_i64().unwrap_or_default();
        let (won, payout, balance) = (data["won"] == true, number("payout"), number("newBalance"));
        let bin = (number("landedBin").max(0) as usize).min(BINS - 1);
        // The server has paid already: a page that cannot draw the fall still says how it went.
        if self.0.over.get() || motion_still() || self.context().is_none() {
            (self.0.balance)(balance);
            self.done(won, payout, bin, amount, balance);
            return;
        }
        self.0.state.borrow_mut().dropping = true;
        self.0.landed.set(None);
        self.draw();

        let ball = RefCell::new(Ball::at(data["startX"].as_f64().unwrap_or(WIDTH / 2.0)));
        let trail: RefCell<Vec<(f64, f64)>> = RefCell::default();
        let struck: Cell<Option<((f64, f64), f64)>> = Cell::new(None);
        let (first, last, waiting) = (Cell::new(None), Cell::new(0.0), Cell::new(0.0));
        let before = Cell::new((ball.borrow().x, ball.borrow().y));
        let this = self.clone();
        let frame = Frame::default();
        let again = frame.clone();
        *frame.borrow_mut() = Some(Closure::new(move |time: f64| {
            let finish = || {
                let _ = again.borrow_mut().take();
            };
            if this.0.over.get() {
                (this.0.balance)(balance);
                return finish();
            }
            let began = first.get().unwrap_or(time);
            if first.get().is_none() {
                first.set(Some(time));
                last.set(time);
            }
            waiting.set(waiting.get() + ((time - last.get()) / 1000.0_f64).min(0.1));
            last.set(time);
            let mut landed = time - began > 8000.0;
            {
                let mut ball = ball.borrow_mut();
                while !landed && waiting.get() >= DT {
                    before.set((ball.x, ball.y));
                    if let Some(peg) = ball.tick(&this.0.pegs) {
                        struck.set(Some((peg, time)));
                    }
                    waiting.set(waiting.get() - DT);
                    if ball.y >= GROUND {
                        landed = true;
                    } else {
                        let mut trail = trail.borrow_mut();
                        trail.push((ball.x, ball.y));
                        if trail.len() > 6 {
                            trail.remove(0);
                        }
                    }
                }
            }
            if landed {
                this.done(won, payout, bin, amount, balance);
                return finish();
            }
            if let Some(ctx) = this.context() {
                let part = waiting.get() / DT;
                let (x, y) = before.get();
                let now = *ball.borrow();
                let (x, y) = (x + (now.x - x) * part, y + (now.y - y) * part);
                let glow = struck.get().filter(|(_, at)| time - at < 200.0).map(|(peg, _)| peg);
                this.board(&ctx, glow);
                let trail = trail.borrow();
                for (i, &(tx, ty)) in trail.iter().enumerate().take(trail.len().saturating_sub(1)) {
                    let share = (i + 1) as f64 / trail.len() as f64;
                    let alpha = crate::browser::dom::number(share * 0.25);
                    dot(&ctx, tx, ty, BALL * (0.4 + share * 0.4), &["rgba(255, 215, 0, ", &alpha, ")"].concat());
                }
                this.ball(&ctx, x, y);
            }
            if let Some(next) = again.borrow().as_ref() {
                let _ = window().request_animation_frame(next.as_ref().unchecked_ref());
            }
        }));
        if let Some(next) = frame.borrow().as_ref() {
            let _ = window().request_animation_frame(next.as_ref().unchecked_ref());
        }
    }
}
