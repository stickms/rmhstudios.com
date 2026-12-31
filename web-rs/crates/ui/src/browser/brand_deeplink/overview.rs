//! `/deeplink/overview`: the strip chart behind the headline's plate (`HeroRaster.tsx`), a 2D canvas, and the decoder
//! that can be run on a new seed (`pages/HomePage.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlElement, PointerEvent};

use super::{Said, frame, sized, watch, write};
use crate::browser::dom::{all, find, set_attr};
use crate::browser::motion::{computed, media, motion_still};
use crate::browser::{listen, when_idle};
use crate::calc::brand_deeplink::{fixed, kalman, raster};

const TRAVEL_S: f64 = 20.0;
const SPEED: f64 = 24.0;
const REVEAL_MS: f64 = 900.0;
const PAD: f64 = 10.0;
const NEAR: f64 = 96.0;

#[derive(Default)]
struct Chart {
    field: Vec<Vec<f32>>,
    off: Option<HtmlCanvasElement>,
    w: f64,
    h: f64,
    dpr: f64,
    per_s: f64,
    /// Where the words of the plate are: no tick is drawn there.
    holes: Vec<[f64; 4]>,
    offset: f64,
    reveal: f64,
    pointer: Option<(f64, f64)>,
    start: Option<f64>,
    last: f64,
    travelled: f64,
    running: bool,
    in_view: bool,
}

fn context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

struct Strip {
    host: Element,
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    ink: String,
    hot: String,
    reduced: bool,
    chart: RefCell<Chart>,
    waiting: Cell<bool>,
}

impl Strip {
    fn measure(&self, chart: &mut Chart) {
        let bounds = self.host.get_bounding_client_rect();
        chart.w = bounds.width().round();
        chart.h = bounds.height().round();
        let coarse =
            media("(pointer: coarse)") || window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(0.0) < 700.0;
        chart.dpr = window().device_pixel_ratio().max(1.0).min(if coarse { 1.0 } else { 1.5 });
        chart.per_s = if chart.w < 700.0 { 70.0 } else { 100.0 };
        self.canvas.set_width((chart.w * chart.dpr).round() as u32);
        self.canvas.set_height((chart.h * chart.dpr).round() as u32);
        chart.holes = all::<Element>(&self.host, "[data-mask]")
            .iter()
            .flat_map(|el| {
                let rects = el.get_client_rects();
                (0..rects.length()).filter_map(move |i| rects.get(i))
            })
            .map(|c| {
                [
                    c.left() - bounds.left() - PAD,
                    c.top() - bounds.top() - PAD,
                    c.width() + 2.0 * PAD,
                    c.height() + 2.0 * PAD,
                ]
            })
            .collect();
    }

    /// Ticks as tall as the channels leave room for.
    fn ticks(chart: &Chart) -> (f64, f64) {
        let pitch = chart.h / chart.field.len().max(1) as f64;
        (pitch, (pitch - 3.0).clamp(3.0, 14.0))
    }

    fn field(&self, chart: &mut Chart) {
        chart.field = raster::spike_field(7, 64, ((chart.w + TRAVEL_S * SPEED) / chart.per_s).ceil() + 1.0);
        let travel = TRAVEL_S * SPEED;
        let Ok(off) = document().create_element("canvas") else { return };
        let off: HtmlCanvasElement = off.unchecked_into();
        off.set_width(((chart.w + travel) * chart.dpr).round() as u32);
        off.set_height((chart.h * chart.dpr).round() as u32);
        let Some(o) = context(&off) else { return };
        let _ = o.scale(chart.dpr, chart.dpr);
        o.set_fill_style_str(&self.ink);
        let (pitch, tick) = Self::ticks(chart);
        for (c, times) in chart.field.iter().enumerate() {
            let y = c as f64 * pitch + (pitch - tick) / 2.0;
            for &t in times {
                let x = f64::from(t) * chart.per_s;
                if x > chart.w + travel {
                    break;
                }
                o.fill_rect(x.round(), y, 1.0, tick);
            }
        }
        chart.off = Some(off);
    }

    fn draw(&self) {
        let chart = self.chart.borrow();
        let Some(off) = &chart.off else { return };
        let ctx = &self.ctx;
        let _ = ctx.set_transform(chart.dpr, 0.0, 0.0, chart.dpr, 0.0, 0.0);
        ctx.clear_rect(0.0, 0.0, chart.w, chart.h);
        let shown = (chart.w * chart.reveal).round().max(1.0);
        let _ = ctx.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            off,
            (chart.offset * chart.dpr).round(),
            0.0,
            (shown * chart.dpr).round(),
            f64::from(off.height()),
            0.0,
            0.0,
            shown,
            chart.h,
        );
        if let Some((px, py)) = chart.pointer.filter(|_| !self.reduced) {
            let (pitch, tick) = Self::ticks(&chart);
            ctx.set_fill_style_str(&self.hot);
            let first = ((py - NEAR) / pitch).floor().max(0.0) as usize;
            let last = ((py + NEAR) / pitch).ceil().max(0.0) as usize;
            for c in first..=last.min(chart.field.len().saturating_sub(1)) {
                let Some(times) = chart.field.get(c) else { continue };
                let y = c as f64 * pitch + (pitch - tick) / 2.0;
                let low = (chart.offset + px - NEAR) / chart.per_s;
                let high = (chart.offset + px + NEAR) / chart.per_s;
                let from = times.partition_point(|&t| f64::from(t) < low);
                for &t in times[from..].iter().take_while(|&&t| f64::from(t) <= high) {
                    let x = (f64::from(t) * chart.per_s - chart.offset).round();
                    if x < shown && (x - px).hypot(y + tick / 2.0 - py) <= NEAR {
                        ctx.fill_rect(x, y, 1.0, tick);
                    }
                }
            }
        }
        for [x, y, w, h] in &chart.holes {
            ctx.clear_rect(*x, *y, *w, *h);
        }
    }

    /// One frame later, once.
    fn request(self: &Rc<Self>) {
        if self.waiting.replace(true) {
            return;
        }
        let strip = self.clone();
        frame(move || {
            strip.waiting.set(false);
            strip.draw();
        });
    }

    /// The strip scrolls for at most twenty seconds while it is seen, then rests.
    fn go(self: &Rc<Self>) {
        {
            let mut chart = self.chart.borrow_mut();
            let spent = chart.offset >= TRAVEL_S * SPEED;
            if self.reduced || chart.running || !chart.in_view || document().hidden() || spent || chart.off.is_none() {
                return;
            }
            chart.running = true;
            chart.last = now();
        }
        self.tick();
    }

    fn tick(self: &Rc<Self>) {
        let strip = self.clone();
        let run = Closure::once_into_js(move |at: f64| {
            {
                let mut chart = strip.chart.borrow_mut();
                if !chart.running {
                    return;
                }
                let start = *chart.start.get_or_insert(at);
                let passed = (at - chart.last).clamp(0.0, 64.0);
                chart.last = at;
                // Eased out: the ticks fill in from the start.
                chart.reveal = 1.0 - (1.0 - ((at - start) / REVEAL_MS).min(1.0)).powi(3);
                if chart.reveal >= 1.0 {
                    chart.travelled += passed / 1000.0 * SPEED;
                    chart.offset = chart.travelled.min(TRAVEL_S * SPEED);
                }
            }
            strip.draw();
            let done = strip.chart.borrow().offset >= TRAVEL_S * SPEED;
            if done {
                strip.chart.borrow_mut().running = false;
            } else {
                strip.tick();
            }
        });
        let _ = window().request_animation_frame(run.unchecked_ref());
    }
}

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn strip(root: &Element) {
    let Some(host) = find::<Element>(root, ".ix-raster-box") else { return };
    let Some(canvas) = find::<HtmlCanvasElement>(&host, "canvas.ix-raster") else { return };
    let Some(ctx) = context(&canvas) else { return };
    let token = |name: &str, or: &str| {
        let value = computed(&host, None, name).trim().to_owned();
        if value.is_empty() { or.to_owned() } else { value }
    };
    let reduced = motion_still();
    let strip = Rc::new(Strip {
        ink: token("--ix-tick", "#8a8374"),
        hot: token("--ix-hot", "#b92d14"),
        reduced,
        chart: RefCell::new(Chart { reveal: if reduced { 1.0 } else { 0.0 }, in_view: true, ..Chart::default() }),
        waiting: Cell::new(false),
        host: host.clone(),
        canvas,
        ctx,
    });
    let built = strip.clone();
    when_idle(move || {
        {
            let mut chart = built.chart.borrow_mut();
            built.measure(&mut chart);
            built.field(&mut chart);
        }
        if built.reduced {
            built.draw();
        } else {
            built.go();
        }
    });

    if !reduced {
        let moved = strip.clone();
        listen(&host, "pointermove", false, move |event| {
            let at = event.unchecked_ref::<PointerEvent>();
            let bounds = moved.host.get_bounding_client_rect();
            moved.chart.borrow_mut().pointer =
                Some((f64::from(at.client_x()) - bounds.left(), f64::from(at.client_y()) - bounds.top()));
            if !moved.chart.borrow().running {
                moved.request();
            }
        });
        let left = strip.clone();
        listen(&host, "pointerleave", false, move |_| {
            left.chart.borrow_mut().pointer = None;
            if !left.chart.borrow().running {
                left.request();
            }
        });
    }
    let hidden = strip.clone();
    listen(&document(), "visibilitychange", false, move |_| {
        if document().hidden() {
            hidden.chart.borrow_mut().running = false;
        } else {
            hidden.go();
        }
    });
    let seen = strip.clone();
    watch(std::slice::from_ref(&host), "", move |changes| {
        let Some(&(_, on)) = changes.first() else { return };
        seen.chart.borrow_mut().in_view = on;
        if on {
            seen.go();
        } else {
            seen.chart.borrow_mut().running = false;
        }
    });
    let pending = Rc::new(Cell::new(0_u32));
    sized(&host, move || {
        let turn = pending.get().wrapping_add(1);
        pending.set(turn);
        let (strip, pending) = (strip.clone(), pending.clone());
        set_timeout(
            move || {
                if pending.get() != turn {
                    return;
                }
                {
                    let mut chart = strip.chart.borrow_mut();
                    if chart.off.is_none() {
                        return;
                    }
                    let before = chart.w;
                    strip.measure(&mut chart);
                    if (chart.w - before).abs() > 1.0 {
                        strip.field(&mut chart);
                    }
                    chart.reveal = 1.0;
                }
                strip.request();
            },
            Duration::from_millis(120),
        );
    });
}

/// The two traces on the plot's axes, as the page draws them.
fn traces(truth: &[f64], decoded: &[f64]) -> [String; 2] {
    let (w, h, left, right, top, bottom) = (720.0, 220.0, 36.0, 8.0, 12.0, 26.0);
    let high = truth.iter().chain(decoded).fold(0.0, |m: f64, v| m.max(v.abs()));
    let last = truth.len().saturating_sub(1).max(1) as f64;
    [truth, decoded].map(|series| {
        series
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let x = left + i as f64 / last * (w - left - right);
                let y = top + (1.0 - (v / high + 1.0) / 2.0) * (h - top - bottom);
                [if i == 0 { "M" } else { "L" }, &fixed(x, 1), " ", &fixed(y, 1)].concat()
            })
            .collect()
    })
}

fn decoder(root: &Element, said: Rc<Said>) {
    let Some(section) = find::<Element>(root, ".ix-decoder") else { return };
    let lines: Vec<Element> = all(&section, ".ix-reading-line");
    let [spread, seeded] = lines.as_slice() else { return };
    let (spread, seeded) = (spread.clone(), seeded.clone());
    let across = said.clone();
    // The interval over twelve other sessions.
    when_idle(move || {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for seed in 1..=12 {
            let r2 = kalman::demo(seed, 32).r2;
            (low, high) = (low.min(r2), high.max(r2));
        }
        spread.set_text_content(Some(&across.with("spread", &[("lo", &fixed(low, 2)), ("hi", &fixed(high, 2))])));
    });
    let Some(button) = find::<HtmlElement>(&section, ".ix-seed") else { return };
    let seed = Cell::new(7);
    let held = section.clone();
    listen(&button, "click", false, move |_| {
        seed.set(seed.get() % 999 + 1);
        let demo = kalman::demo(seed.get(), 32);
        let [truth, decoded] = traces(&demo.truth, &demo.decoded);
        for (selector, d) in [(".ix-true", truth), (".ix-decoded", decoded)] {
            if let Some(path) = find::<Element>(&held, selector) {
                set_attr(&path, "d", Some(&d));
            }
        }
        write(&held, ".ix-r2-value", &fixed(demo.r2, 2));
        seeded.set_text_content(Some(&said.with("seed", &[("seed", &seed.get().to_string())])));
    });
}

pub fn attach(root: &Element, said: Rc<Said>) {
    strip(root);
    decoder(root, said);
}
