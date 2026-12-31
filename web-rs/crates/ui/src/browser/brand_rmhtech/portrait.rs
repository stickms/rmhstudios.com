//! The memorial's portrait gathering out of a cloud of neurons (`components/rmhtech/keynote/NeuronPortrait.tsx`), on
//! the 2D canvas over the photograph. Under Still the photograph is simply there.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlImageElement};

use super::super::dom::{find, set_attr};
use super::super::motion::motion_still;
use super::super::{field, listen};
use super::observer;
use crate::calc::rmhtech::neuro::mulberry32;

const ASSEMBLE_MS: f64 = 2600.0;
const DEVELOP_MS: f64 = 800.0;
const DISSOLVE_MS: f64 = 800.0;
const TOTAL_MS: f64 = ASSEMBLE_MS + DEVELOP_MS + DISSOLVE_MS;

struct Dot {
    /// Where it settles, in units of the portrait's width, centred; darker cells sit further back while it turns.
    to: [f64; 3],
    /// Where it starts, on a loose shell.
    from: [f64; 3],
    radius: f64,
    delay: f64,
}

struct Portrait {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    dots: RefCell<Vec<Dot>>,
    aspect: Cell<f64>,
    cols: f64,
    ratio_cap: f64,
    ratio: Cell<f64>,
    size: Cell<(f64, f64)>,
    elapsed: Cell<f64>,
    last: Cell<f64>,
    seen: Cell<bool>,
    framed: Cell<bool>,
    done: Cell<bool>,
}

fn developed(section: &Element) {
    set_attr(section, "data-developed", Some(""));
}

/// `isLowEndCapability` of `lib/low-end.ts`.
fn low_end() -> bool {
    let navigator: JsValue = window().navigator().into();
    let connection = field(&navigator, "connection");
    if connection.is_object() {
        if field(&connection, "saveData").is_truthy() {
            return true;
        }
        if matches!(field(&connection, "effectiveType").as_string().as_deref(), Some("2g" | "slow-2g")) {
            return true;
        }
    }
    let soft = window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item("rmh-soft-render").ok().flatten())
        .and_then(|at| at.parse::<f64>().ok())
        .is_some_and(|at| at > 0.0 && js_sys::Date::now() - at < 12.0 * 60.0 * 60.0 * 1000.0);
    soft || field(&navigator, "deviceMemory").as_f64().is_some_and(|gb| gb > 0.0 && gb < 4.0)
        || field(&navigator, "hardwareConcurrency").as_f64().is_some_and(|n| n > 0.0 && n <= 2.0)
}

pub(super) fn attach(root: &Element) {
    let Some(section) = find::<Element>(root, ".kn-memorial") else { return };
    let canvas = find::<HtmlCanvasElement>(&section, "canvas.kn-neurons");
    let photo = find::<HtmlImageElement>(&section, ".kn-mem-photo");
    let (Some(canvas), Some(photo)) = (canvas, photo) else {
        developed(&section);
        return;
    };
    let context = canvas.get_context("2d").ok().flatten();
    let Some(context) = context.map(JsCast::unchecked_into::<CanvasRenderingContext2d>).filter(|_| !motion_still())
    else {
        canvas.remove();
        developed(&section);
        return;
    };
    let low = low_end();
    let portrait = Rc::new(Portrait {
        canvas,
        context,
        dots: RefCell::default(),
        aspect: Cell::new(1.0),
        cols: if low { 48.0 } else { 72.0 },
        ratio_cap: if low { 1.0 } else { 2.0 },
        ratio: Cell::new(1.0),
        size: Cell::new((0.0, 0.0)),
        elapsed: Cell::new(0.0),
        last: Cell::new(0.0),
        seen: Cell::new(true),
        framed: Cell::new(false),
        done: Cell::new(false),
    });
    let image = HtmlImageElement::new().ok();
    let Some(image) = image else { return };
    image.set_src("/adaptive-intelligence/keynote/memorial-600.webp");
    let (at, held, told) = (portrait.clone(), image.clone(), section.clone());
    let ready = Closure::<dyn FnMut(JsValue)>::new(move |_| {
        if !at.sample(&held) {
            developed(&told);
            at.canvas.remove();
            return;
        }
        at.resize();
        at.start(&told);
    });
    let (at, told) = (portrait.clone(), section.clone());
    let failed = Closure::<dyn FnMut(JsValue)>::new(move |_| {
        developed(&told);
        at.canvas.remove();
    });
    let _ = image.decode().then2(&ready, &failed);
    ready.forget();
    failed.forget();
    drop(photo);

    let (at, told) = (portrait.clone(), section.clone());
    if let Some(watch) = observer("0px", &[], move |entry, _| {
        at.seen.set(entry.is_intersecting() && !document().hidden());
        at.start(&told);
    }) {
        watch.observe(&portrait.canvas);
    }
    let (at, told) = (portrait.clone(), section.clone());
    listen(&document(), "visibilitychange", false, move |_| {
        at.seen.set(!document().hidden());
        at.start(&told);
    });
    let at = portrait.clone();
    listen(&window(), "resize", false, move |_| {
        at.resize();
        at.draw();
    });
}

impl Portrait {
    /// The photograph read into dots. False where the browser will not say what is in it.
    fn sample(&self, image: &HtmlImageElement) -> bool {
        let aspect = f64::from(image.natural_height()) / f64::from(image.natural_width().max(1));
        let cols = self.cols;
        let rows = (cols * aspect).round();
        let Ok(canvas) = document().create_element("canvas") else { return false };
        let canvas: HtmlCanvasElement = canvas.unchecked_into();
        canvas.set_width(cols as u32);
        canvas.set_height(rows as u32);
        let Some(context) = canvas.get_context("2d").ok().flatten() else { return false };
        let context: CanvasRenderingContext2d = context.unchecked_into();
        if context.draw_image_with_html_image_element_and_dw_and_dh(image, 0.0, 0.0, cols, rows).is_err() {
            return false;
        }
        let Ok(data) = context.get_image_data(0.0, 0.0, cols, rows) else { return false };
        let data = data.data().0;
        let width = cols as usize;
        let mut state = 1955;
        let reach = 0.5f64.hypot(aspect / 2.0);
        let dots = data
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter_map(|(cell, px)| {
                let [r, g, b] = [px[0], px[1], px[2]].map(f64::from);
                let dark = 1.0 - (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0;
                // A highlight: paper shows through.
                (dark >= 0.1).then_some((cell, dark))
            })
            .map(|(cell, dark)| {
                let x = ((cell % width) as f64 + 0.5) / cols - 0.5;
                let y = ((cell / width) as f64 + 0.5) / cols - aspect / 2.0;
                let u = mulberry32(&mut state) * 2.0 - 1.0;
                let turn = mulberry32(&mut state) * PI * 2.0;
                let out = 0.75 + mulberry32(&mut state) * 0.6;
                let s = (1.0 - u * u).sqrt();
                Dot {
                    to: [x, y, (dark - 0.5) * 0.28],
                    from: [out * s * turn.cos(), out * u * 0.9, out * s * turn.sin()],
                    radius: 0.5 * dark.sqrt() * 1.08,
                    delay: (x.hypot(y) / reach).min(1.0) * 0.55 + mulberry32(&mut state) * 0.15,
                }
            })
            .collect();
        self.aspect.set(aspect);
        *self.dots.borrow_mut() = dots;
        true
    }

    fn resize(&self) {
        let r = self.canvas.get_bounding_client_rect();
        let ratio = window().device_pixel_ratio().min(self.ratio_cap);
        self.ratio.set(ratio);
        self.size.set((r.width(), r.height()));
        let (w, h) = ((r.width() * ratio).round().max(1.0) as u32, (r.height() * ratio).round().max(1.0) as u32);
        if self.canvas.width() != w || self.canvas.height() != h {
            self.canvas.set_width(w);
            self.canvas.set_height(h);
        }
    }

    fn start(self: &Rc<Self>, section: &Element) {
        if self.done.get() || !self.seen.get() || self.dots.borrow().is_empty() || self.framed.replace(true) {
            return;
        }
        self.last.set(0.0);
        self.frame(section.clone());
    }

    fn frame(self: &Rc<Self>, section: Element) {
        let at = self.clone();
        request_animation_frame(move || {
            if !at.seen.get() {
                at.framed.set(false);
                return;
            }
            let now = window().performance().map_or(0.0, |p| p.now());
            let last = if at.last.get() == 0.0 { now } else { at.last.get() };
            at.elapsed.set(at.elapsed.get() + (now - last).min(64.0));
            at.last.set(now);
            if at.elapsed.get() >= ASSEMBLE_MS {
                developed(&section);
            }
            at.draw();
            if at.elapsed.get() >= TOTAL_MS || motion_still() {
                at.done.set(true);
                developed(&section);
                at.canvas.remove();
                return;
            }
            at.frame(section);
        });
    }

    fn draw(&self) {
        let (width, height) = self.size.get();
        let (ratio, t, ctx) = (self.ratio.get(), self.elapsed.get(), &self.context);
        let _ = ctx.set_transform(ratio, 0.0, 0.0, ratio, 0.0, 0.0);
        ctx.clear_rect(0.0, 0.0, width, height);
        // The portrait covers the box as the picture does (`object-fit: cover`, centred).
        let scale = width.max(height / self.aspect.get());
        let cell = scale / self.cols;
        let a = (t / ASSEMBLE_MS).clamp(0.0, 1.0);
        let ease_out = 1.0 - (1.0 - a).powi(3);
        // It turns to face the reader as it gathers, and its relief flattens to the print's plane at the end.
        let (syw, cyw) = ((1.0 - ease_out) * 1.1).sin_cos();
        let (sp, cp) = ((1.0 - ease_out) * -0.35).sin_cos();
        let relief = (PI * a).sin();
        let fade = 1.0 - ((t - ASSEMBLE_MS - DEVELOP_MS) / DISSOLVE_MS).clamp(0.0, 1.0);
        ctx.set_global_alpha(fade);
        ctx.set_fill_style_str("#050505");
        ctx.begin_path();
        for dot in self.dots.borrow().iter() {
            let q = ((a - dot.delay * 0.6) / 0.4).clamp(0.0, 1.0);
            let p = if q < 0.5 { 4.0 * q * q * q } else { 1.0 - (-2.0 * q + 2.0).powi(3) / 2.0 };
            let x0 = dot.from[0] + (dot.to[0] - dot.from[0]) * p;
            let y0 = dot.from[1] + (dot.to[1] - dot.from[1]) * p;
            let z0 = dot.from[2] + (dot.to[2] * relief - dot.from[2]) * p;
            let x1 = x0 * cyw + z0 * syw;
            let z1 = -x0 * syw + z0 * cyw;
            let y1 = y0 * cp - z1 * sp;
            let z2 = y0 * sp + z1 * cp;
            let depth = 2.4 / (2.4 + z2);
            let r = dot.radius * cell * depth * (0.55 + 0.45 * p);
            if r < 0.35 {
                continue;
            }
            let (px, py) = (width / 2.0 + x1 * scale * depth, height / 2.0 + y1 * scale * depth);
            ctx.move_to(px + r, py);
            let _ = ctx.arc(px, py, r, 0.0, std::f64::consts::TAU);
        }
        ctx.fill();
        ctx.set_global_alpha(1.0);
    }
}
