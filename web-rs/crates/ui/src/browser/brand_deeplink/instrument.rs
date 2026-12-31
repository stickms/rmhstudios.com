//! `/deeplink/instrument` (`pages/InstrumentPage.tsx`): the dials, the readouts, the screen and its waterfall, and the
//! decoder explorer's figure. The server's page holds every value at its default; this answers the dials.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlInputElement};

use super::{Said, flag, pressed, sized, write};
use crate::browser::dom::{all, find, number, set_attr};
use crate::browser::listen;
use crate::browser::motion::{computed, media, motion_still};
use crate::calc::brand_deeplink::scene::{Module, Params, Scene, build};
use crate::calc::brand_deeplink::signal::{
    alias_frequency, bits_per_minute, chance_accuracy, chance_threshold, satisfies_nyquist, thermal_noise_vrms,
    wolpaw_bits,
};
use crate::calc::brand_deeplink::{fixed, kalman, round};
use crate::calc::html::esc;

const HISTORY: usize = 40;
const MODULES: [Module; 5] = [Module::Itr, Module::Nyq, Module::Noise, Module::Chance, Module::Dec];
const NAMES: [&str; 5] = ["itr", "nyq", "noise", "chance", "dec"];

struct State {
    active: usize,
    params: Params,
    /// The module whose traces the waterfall holds.
    held: usize,
    rows: Vec<Vec<f32>>,
    scene: Scene,
}

struct Bench {
    page: Element,
    said: Rc<Said>,
    state: RefCell<State>,
}

/// The canvas at the screen's pixel ratio, up to two, and its size in CSS pixels.
fn sized_canvas(canvas: &HtmlCanvasElement) -> Option<(CanvasRenderingContext2d, f64, f64, f64)> {
    let dpr = window().device_pixel_ratio().clamp(1.0, 2.0);
    let (w, h) = (f64::from(canvas.client_width()), f64::from(canvas.client_height()));
    if w == 0.0 || h == 0.0 {
        return None;
    }
    if canvas.width() != (w * dpr).round() as u32 {
        canvas.set_width((w * dpr).round() as u32);
        canvas.set_height((h * dpr).round() as u32);
    }
    let g = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    Some((g, dpr, w, h))
}

fn dash(g: &CanvasRenderingContext2d, pattern: &[f64]) {
    let list: js_sys::Array = pattern.iter().map(|&v| wasm_bindgen::JsValue::from_f64(v)).collect();
    let _ = g.set_line_dash(&list);
}

fn segment(g: &CanvasRenderingContext2d, from: (f64, f64), to: (f64, f64)) {
    g.move_to(from.0, from.1);
    g.line_to(to.0, to.1);
}

fn paint_scope(canvas: &HtmlCanvasElement, scene: &Scene) {
    let Some((g, dpr, w, h)) = sized_canvas(canvas) else { return };
    let _ = g.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    let css = |name: &str| computed(canvas, None, name).trim().to_owned();
    let [ink, mute, trace, second, grid] =
        ["--pg-ink", "--pg-mute", "--in-trace", "--in-trace-2", "--in-grid"].map(css);
    g.clear_rect(0.0, 0.0, w, h);
    let (ml, mr, mt, mb) = (12.0, 12.0, 16.0, 26.0);
    let (pw, ph) = (w - ml - mr, h - mt - mb);
    g.set_line_width(1.0);
    g.set_stroke_style_str(&grid);
    for f in [0.25, 0.5, 0.75] {
        let x = round(ml + pw * f) + 0.5;
        let y = round(mt + ph * f) + 0.5;
        g.begin_path();
        segment(&g, (x, mt), (x, mt + ph));
        segment(&g, (ml, y), (ml + pw, y));
        g.stroke();
    }
    for i in 0..=20 {
        let len = if i % 5 == 0 { 8.0 } else { 4.0 };
        let x = round(ml + pw * f64::from(i) / 20.0) + 0.5;
        let y = round(mt + ph * f64::from(i) / 20.0) + 0.5;
        g.begin_path();
        segment(&g, (x, mt + ph), (x, mt + ph - len));
        segment(&g, (ml, y), (ml + len, y));
        g.stroke();
    }
    g.set_stroke_style_str(&mute);
    g.stroke_rect(ml + 0.5, mt + 0.5, pw, ph);
    let line = |ys: &[f32], colour: &str, width: f64, pattern: &[f64]| {
        g.begin_path();
        dash(&g, pattern);
        g.set_stroke_style_str(colour);
        g.set_line_width(width);
        g.set_line_join("round");
        for (i, &v) in ys.iter().enumerate() {
            let x = ml + i as f64 / (ys.len() - 1) as f64 * pw;
            let y = mt + ph - f64::from(v) * ph;
            if i > 0 { g.line_to(x, y) } else { g.move_to(x, y) }
        }
        g.stroke();
        dash(&g, &[]);
    };
    if let Some(reference) = &scene.reference {
        line(reference, &second, 1.5, &[6.0, 4.0]);
    }
    line(&scene.main, &trace, 2.0, &[]);
    g.set_font("12px \"Geist Mono\", ui-monospace, monospace");
    g.set_text_baseline("alphabetic");
    g.set_fill_style_str(&ink);
    for (at, label) in &scene.x_ticks {
        g.set_text_align(if *at < 0.04 {
            "left"
        } else if *at > 0.96 {
            "right"
        } else {
            "center"
        });
        let _ = g.fill_text(label, ml + at * pw, h - 8.0);
    }
    g.set_stroke_style_str(&mute);
    dash(&g, &[3.0, 3.0]);
    for (i, (at, label)) in scene.cursors.iter().enumerate() {
        let x = round(ml + at * pw) + 0.5;
        g.begin_path();
        segment(&g, (x, mt), (x, mt + ph));
        g.stroke();
        dash(&g, &[]);
        let right = *at > 0.7;
        g.set_text_align(if right { "right" } else { "left" });
        let _ = g.fill_text(label, x + if right { -5.0 } else { 5.0 }, mt + 13.0 + i as f64 * 15.0);
        dash(&g, &[3.0, 3.0]);
    }
    dash(&g, &[]);
}

/// Dark to green to pale: one row a past setting, newest on top.
fn paint_waterfall(canvas: &HtmlCanvasElement, rows: &[Vec<f32>]) {
    let Some((g, ..)) = sized_canvas(canvas) else { return };
    let _ = g.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
    let (width, height) = (f64::from(canvas.width()), f64::from(canvas.height()));
    g.set_fill_style_str(computed(canvas, None, "--in-screen").trim());
    g.fill_rect(0.0, 0.0, width, height);
    let row_height = height / HISTORY as f64;
    let (low, high) = ([8.0, 16.0, 31.0], [170.0, 240.0, 230.0]);
    for (r, row) in rows.iter().enumerate() {
        let age = 1.0 - r as f64 / HISTORY as f64;
        let cell = width / row.len().max(1) as f64;
        for (i, &value) in row.iter().enumerate() {
            let v = f64::from(value).powf(0.8) * (0.45 + 0.55 * age);
            let [red, green, blue] = [0, 1, 2].map(|k| round(low[k] + (high[k] - low[k]) * v));
            g.set_fill_style_str(&["rgb(", &number(red), ",", &number(green), ",", &number(blue), ")"].concat());
            g.fill_rect(i as f64 * cell, r as f64 * row_height, cell.ceil() + 0.5, row_height.ceil());
        }
    }
}

/// The decoder explorer's figure for so many units.
fn explorer(module: &Element, said: &Said, units: usize) {
    let demo = kalman::demo(3, units);
    let points = super::super::dom::number;
    let x = |t: f64| 64.0 + t / 24.0 * (640.0 - 64.0 - 24.0);
    let y = |v: f64| 308.0 + (v + 1.4) / 2.8 * (24.0 - 308.0);
    let path = |series: &[f64]| -> String {
        series
            .iter()
            .take(240)
            .enumerate()
            .map(|(i, &v)| {
                let px = round(x(i as f64 * kalman::DT) * 10.0) / 10.0;
                let py = round(y(v) * 10.0) / 10.0;
                [if i == 0 { "M" } else { "L" }, &points(px), " ", &points(py)].concat()
            })
            .collect()
    };
    for (line, series) in all::<Element>(module, ".dl-figure path.dl-series").iter().zip([&demo.truth, &demo.decoded]) {
        set_attr(line, "d", Some(&path(series)));
    }
    let caption = said.with("caption", &[("units", &units.to_string()), ("r2", &fixed(demo.r2, 2))]);
    write(module, ".dl-figure-caption", &caption);
}

impl Bench {
    /// The big reading over the screen, and each module's readouts.
    fn read(&self) {
        let state = self.state.borrow();
        let p = &state.params;
        let said = &self.said;
        let modules: Vec<Element> = all(&self.page, ".in-module");
        let bits = wolpaw_bits(p.targets, p.accuracy);
        let per_minute = fixed(bits_per_minute(p.targets, p.accuracy, p.secs), 1);
        let noise = fixed(thermal_noise_vrms(p.r * 1e3, p.temp, p.bw * 1e3) * 1e6, 2);
        let threshold = fixed(chance_threshold(p.trials as u32, p.classes as u32) * 100.0, 1);
        let alias = fixed(alias_frequency(p.f, p.fs), 2);
        let fits = satisfies_nyquist(p.fs, p.f);

        // Each readout's value, and its note when it has one.
        let readouts: [Vec<(String, Option<&str>)>; 4] = [
            vec![
                (fixed(bits, 3), None),
                (per_minute.clone(), None),
                (
                    [&fixed(chance_accuracy(p.targets) * 100.0, 1), "%"].concat(),
                    (p.accuracy <= chance_accuracy(p.targets)).then(|| said.get("itrWarn")),
                ),
            ],
            vec![
                (said.get(if fits { "yes" } else { "no" }).to_owned(), (!fits).then(|| said.get("nyqWarn"))),
                ([alias.as_str(), " kHz"].concat(), None),
            ],
            vec![([noise.as_str(), " µV"].concat(), None)],
            vec![([&fixed(100.0 / p.classes, 1), "%"].concat(), None), ([threshold.as_str(), "%"].concat(), None)],
        ];
        for (module, values) in modules.iter().zip(&readouts) {
            for (cell, (value, note)) in all::<Element>(module, ".in-readout dd").iter().zip(values) {
                let note = note.map(|n| ["<span class=\"in-readout-note\">", &esc(n), "</span>"].concat());
                cell.set_inner_html(&["<bdi dir=\"ltr\">", &esc(value), "</bdi>", &note.unwrap_or_default()].concat());
            }
        }

        let (value, unit) = match state.active {
            0 => (per_minute, "bit/min".to_owned()),
            1 => (alias, "kHz".to_owned()),
            2 => (noise, "µV rms".to_owned()),
            3 => (threshold, "%".to_owned()),
            _ => (number(p.units), said.get("units").to_owned()),
        };
        write(&self.page, ".in-mode", said.get(NAMES[state.active]));
        if let Some(big) = find::<Element>(&self.page, ".in-big bdi") {
            big.set_inner_html(&[&esc(&value), "<span class=\"in-big-unit\"> ", &esc(&unit), "</span>"].concat());
        }
        write(&self.page, ".in-axes", &said.with("axes", &[("x", state.scene.x_unit), ("y", state.scene.y_unit)]));
        for (i, module) in modules.iter().enumerate() {
            let on = i == state.active;
            flag(module, "data-active", on);
            if let Some(select) = find::<Element>(module, ".in-select") {
                pressed(&select, on);
                select.set_text_content(Some(said.get(if on { "onScreen" } else { "show" })));
            }
        }
    }

    fn paint(&self) {
        let state = self.state.borrow();
        if let Some(scope) = find::<HtmlCanvasElement>(&self.page, "canvas.in-scope") {
            paint_scope(&scope, &state.scene);
        }
        if let Some(waterfall) = find::<HtmlCanvasElement>(&self.page, "canvas.in-waterfall") {
            paint_waterfall(&waterfall, &state.rows);
        }
    }

    /// A setting or the module on the screen changed: its trace goes on top of the waterfall.
    fn changed(&self) {
        {
            let mut state = self.state.borrow_mut();
            state.scene = build(MODULES[state.active], &state.params);
            if state.held != state.active {
                state.held = state.active;
                state.rows.clear();
            }
            let top = state.scene.main.clone();
            state.rows.insert(0, top);
            state.rows.truncate(HISTORY);
        }
        self.read();
        self.paint();
    }

    fn select(&self, module: usize) {
        if self.state.borrow().active == module {
            return;
        }
        self.state.borrow_mut().active = module;
        self.changed();
    }
}

/// The dial at `at`, in the page's order, sets its value.
fn set(params: &mut Params, at: usize, value: f64) {
    let slot = match at {
        0 => &mut params.targets,
        1 => &mut params.accuracy,
        2 => &mut params.secs,
        3 => &mut params.fs,
        4 => &mut params.f,
        5 => &mut params.r,
        6 => &mut params.temp,
        7 => &mut params.bw,
        8 => &mut params.trials,
        9 => &mut params.classes,
        _ => &mut params.units,
    };
    *slot = value;
}

pub fn attach(root: &Element, said: Rc<Said>) {
    let Some(page) = find::<Element>(root, ".in") else { return };
    let params = Params::default();
    // The waterfall opens with the rate curve as accuracy was brought up from chance, newest on top.
    let run_in =
        (0..HISTORY - 1).map(|i| build(Module::Itr, &Params { accuracy: 0.86 - i as f64 * 0.014, ..params }).main);
    let scene = build(Module::Itr, &params);
    let rows = std::iter::once(scene.main.clone()).chain(run_in).collect();
    let bench = Rc::new(Bench {
        page: page.clone(),
        said,
        state: RefCell::new(State { active: 0, params, held: 0, rows, scene }),
    });

    for (at, dial) in all::<HtmlInputElement>(&page, ".in-dial-input").into_iter().enumerate() {
        let bench = bench.clone();
        let held = dial.clone();
        listen(&dial, "input", false, move |_| {
            let Ok(value) = held.value().parse::<f64>() else { return };
            set(&mut bench.state.borrow_mut().params, at, value);
            if let Some(shown) = held.closest(".in-dial").ok().flatten().and_then(|d| find::<Element>(&d, "output bdi"))
            {
                let unit = find::<Element>(&shown, ".in-dial-unit").map(|u| u.outer_html()).unwrap_or_default();
                let text = if at == 1 { [&number(round(value * 100.0)), "%"].concat() } else { number(value) };
                shown.set_inner_html(&[esc(&text), unit].concat());
            }
            if at == 10
                && let Some(module) = held.closest(".in-module").ok().flatten()
            {
                explorer(&module, &bench.said, value as usize);
            }
            bench.changed();
        });
    }
    for (i, module) in all::<Element>(&page, ".in-module").iter().enumerate() {
        let focused = bench.clone();
        listen(module, "focusin", false, move |_| focused.select(i));
        let Some(select) = find::<Element>(module, ".in-select") else { continue };
        let (bench, page) = (bench.clone(), page.clone());
        listen(&select, "click", false, move |_| {
            bench.select(i);
            // Under 900px the screen is above the panels: it is brought into view so the result is seen.
            if media("(max-width: 899px)")
                && let Some(stage) = find::<Element>(&page, ".in-stage")
            {
                let options = web_sys::ScrollIntoViewOptions::new();
                options.set_block(web_sys::ScrollLogicalPosition::Nearest);
                options.set_behavior(if motion_still() {
                    web_sys::ScrollBehavior::Auto
                } else {
                    web_sys::ScrollBehavior::Smooth
                });
                stage.scroll_into_view_with_scroll_into_view_options(&options);
            }
        });
    }
    bench.paint();
    if let Some(scope) = find::<Element>(&page, "canvas.in-scope") {
        let held = bench.clone();
        sized(&scope, move || held.paint());
    }
}
