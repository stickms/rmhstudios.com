//! The home page (`components/rmhtech/pages/HomePage.tsx`): the odometer beside the ladder, and the miniature network's
//! raster, run here once the page is at rest.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

use super::super::dom::{all, find, number, set_attr, set_style};
use super::super::motion::motion_still;
use super::super::{listen, when_idle};
use crate::calc::html::esc;
use crate::calc::rmhtech::neuro::{Brunel, brunel_raster};
use crate::i18n::use_t;

/// The rungs' neuron counts, smallest first.
const RUNGS: [f64; 7] = [1.0, 302.0, 12_500.0, 77_169.0, 139_255.0, 7e7, 8.6e10];
const WHEELS: u32 = 11;

pub(super) fn attach(page: &Element) {
    odometer(page);
    let page = page.clone();
    set_timeout(
        move || {
            let page = page.clone();
            when_idle(move || raster(&page));
        },
        Duration::from_millis(200),
    );
}

/// Writes `value` (1 to 99,999,999,999) onto the odometer's eleven wheels.
fn set_odometer(odometer: &Element, value: f64) {
    let v = value.clamp(1.0, 10f64.powi(WHEELS as i32) - 1.0);
    let shown = v.log10().floor() as u32 + 1;
    let wheels = odometer.children();
    for k in 0..WHEELS {
        let Some(wheel) = wheels.item(WHEELS - 1 - k) else { continue };
        let visible = k < shown;
        set_attr(&wheel, "hidden", (!visible).then_some(""));
        if !visible {
            continue;
        }
        let x = v / 10f64.powi(k as i32);
        let fraction = x - x.floor();
        let turn = if k == 0 { fraction } else { ((fraction - 0.9) / 0.1).clamp(0.0, 1.0) };
        let position = (x.floor() % 10.0) + turn;
        let Some(strip) = wheel.first_element_child() else { continue };
        // A wrap (9 to 0 or back) jumps instead of rolling the whole strip the long way round.
        let before = wheel.get_attribute("data-d").and_then(|d| d.parse::<f64>().ok()).unwrap_or(position);
        let jump = (before - position).abs() > 4.0;
        set_attr(&wheel, "data-d", Some(&number(position)));
        if jump {
            set_style(&strip, "transition", Some("none"));
        }
        set_style(&strip, "transform", Some(&["translateY(", &number(-position), "em)"].concat()));
        if jump {
            let _ = strip.unchecked_ref::<HtmlElement>().offset_height();
            set_style(&strip, "transition", None);
        }
    }
}

/// The odometer follows the rung names as they pass 45% of the window's height.
fn odometer(page: &Element) {
    let Some(home) = find::<Element>(page, ".ai-home") else { return };
    let Some(odometer) = find::<Element>(&home, ".ai-odo") else { return };
    let heads = Rc::new(all::<Element>(&home, ".ai-rung-name"));
    let update = Rc::new(move || {
        if motion_still() {
            set_attr(&home, "data-still", Some(""));
            set_odometer(&odometer, RUNGS[6]);
            return;
        }
        set_attr(&home, "data-still", None);
        let line = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0) * 0.45;
        let ys: Vec<f64> = heads.iter().map(|h| h.get_bounding_client_rect().top() + 10.0).collect();
        let logs = RUNGS.map(f64::log10);
        let (Some(&first), Some(&last)) = (ys.first(), ys.last()) else { return };
        let mut at = logs[0];
        if line >= last {
            at = logs[6];
        } else if line > first {
            let mut i = 0;
            while i + 2 < ys.len() && line >= ys[i + 1] {
                i += 1;
            }
            let t = (((line - ys[i]) / (ys[i + 1] - ys[i]) - 0.2) / 0.6).clamp(0.0, 1.0);
            if let (Some(a), Some(b)) = (logs.get(i), logs.get(i + 1)) {
                at = a + (b - a) * t * t * (3.0 - 2.0 * t);
            }
        }
        set_odometer(&odometer, 10f64.powf(at).round());
    });
    update();
    let framed = Rc::new(Cell::new(false));
    let queue = Rc::new({
        let update = update.clone();
        move || {
            if motion_still() || framed.replace(true) {
                return;
            }
            let (framed, update) = (framed.clone(), update.clone());
            request_animation_frame(move || {
                framed.set(false);
                update();
            });
        }
    });
    for event in ["scroll", "resize"] {
        let queue = queue.clone();
        listen(&window(), event, false, move |_| queue());
    }
    super::on_still_change(move || update());
}

fn raster(page: &Element) {
    let Some(waiting) = find::<Element>(page, ".ai-raster-wait") else { return };
    let run = brunel_raster(Brunel::MINI);
    let t = use_t("c-rmhtech");
    const W: f64 = 520.0;
    const H: f64 = 240.0;
    let total = Brunel::MINI.total;
    let from = total - 200.0;
    let fixed = |v: f64| js_sys::Number::from(v).to_fixed(1).map(String::from).unwrap_or_default();
    let (mut exc, mut inh) = (String::new(), String::new());
    for &(time, i) in &run.spikes {
        if time < from || i % 3 != 0 {
            continue;
        }
        let x = 46.0 + ((time - from) / 200.0) * (W - 46.0 - 12.0);
        let y = 12.0 + (i as f64 / run.n as f64) * (H - 12.0 - 36.0);
        // The inhibitory cells are the second pen, with a longer tick.
        let (into, tick) = if i >= Brunel::MINI.ne { (&mut inh, "v3.4") } else { (&mut exc, "v1.6") };
        for part in ["M", &fixed(x), " ", &fixed(y), tick] {
            into.push_str(part);
        }
    }
    let alt = t
        .s("home.raster.alt", "A spike raster: each tick is one spike of one simulated neuron, over 200 milliseconds.");
    let ticks: String = [0.0, 100.0, 200.0]
        .iter()
        .map(|v| {
            [
                "<text x=\"",
                &number(46.0 + (v / 200.0) * (W - 58.0)),
                "\" y=\"220\" text-anchor=\"middle\">",
                &number(*v),
                "</text>",
            ]
            .concat()
        })
        .collect();
    let html = [
        "<svg class=\"ai-plot\" viewBox=\"0 0 520 240\" role=\"img\" aria-label=\"",
        &esc(alt),
        "\"><g class=\"ai-plot-axis\" aria-hidden=\"true\"><line x1=\"46\" x2=\"508\" y1=\"204\" y2=\"204\"></line>",
        "<line x1=\"46\" x2=\"46\" y1=\"12\" y2=\"204\"></line>",
        &ticks,
        "<text class=\"ai-plot-unit\" x=\"277\" y=\"236\" text-anchor=\"middle\">",
        &esc(t.s("home.raster.x", "time (ms)")),
        "</text><text class=\"ai-plot-unit\" transform=\"translate(11 100) rotate(-90)\" text-anchor=\"middle\">",
        &esc(t.s("home.raster.y", "neuron")),
        "</text></g><path class=\"ai-raster\" d=\"",
        &exc,
        "\"></path><path class=\"ai-raster ai-raster--inh\" d=\"",
        &inh,
        "\"></path><g class=\"ai-plot-axis\" aria-hidden=\"true\">",
        "<text x=\"508\" y=\"9\" text-anchor=\"end\" class=\"ai-raster-key\">",
        &esc(t.s("home.raster.key-2", "excitatory · inhibitory (long ticks)")),
        "</text></g></svg>",
    ]
    .concat();
    let _ = waiting.insert_adjacent_html("afterend", &html);
    waiting.remove();
}
