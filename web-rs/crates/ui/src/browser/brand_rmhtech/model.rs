//! A model's datasheet: the slider of "Characteristics" (`components/rmhtech/Characteristics.tsx`), whose curves are
//! computed again at every position, and the chapter the reader is in.

use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlInputElement};

use super::super::dom::{all, find, number, set_attr};
use super::super::listen;
use super::observer;
use crate::calc::rmhtech::neuro::*;
use crate::calc::rmhtech::plot::{Plot, tenth};
use crate::i18n::use_t;

pub(super) fn attach(page: &Element) {
    spy(page);
    let Some(input) = find::<HtmlInputElement>(page, ".ai-slider input") else { return };
    // Which model it is, as the address says.
    let path = leptos::prelude::window().location().pathname().unwrap_or_default();
    let id = path.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_owned();
    let (page, at) = (page.clone(), input.clone());
    listen(&input, "input", false, move |_| {
        let x = crate::browser::dom::parsed(&at.value());
        if let Some(out) = find::<Element>(&page, ".ai-slider output") {
            let unit = out.text_content().unwrap_or_default();
            let unit = unit.split_once(' ').map_or("", |(_, unit)| unit).to_owned();
            out.set_text_content(Some(&[&number((x * 100.0).round() / 100.0), " ", &unit].concat()));
        }
        let figures = all::<Element>(&page, ".ai-fig-grid .ai-fig");
        match id.as_str() {
            "lif" => lif(&figures, x),
            "izhikevich" => izh(&figures, x),
            "hodgkin-huxley" => hh(&figures, x),
            "multicompartment" => mc(&figures, x),
            "rate" => rate(&figures, x),
            _ => {}
        }
    });
}

fn lines(figure: &Element, paths: &[String]) {
    for (line, d) in all::<Element>(figure, ".ai-plot-line").iter().zip(paths) {
        set_attr(line, "d", Some(d));
    }
}

/// The number a note begins with, replaced.
fn count(figure: &Element, n: usize) {
    let Some(note) = find::<Element>(figure, "figcaption .ai-fig-note") else { return };
    let text = note.text_content().unwrap_or_default();
    let Some(from) = text.find(|c: char| c.is_ascii_digit()) else { return };
    let to = text[from..].find(|c: char| !c.is_ascii_digit()).map_or(text.len(), |i| from + i);
    note.set_text_content(Some(&[&text[..from], &n.to_string(), &text[to..]].concat()));
}

fn lif(figures: &[Element], x: f64) {
    let [volts, fi] = figures else { return };
    let trace = lif_trace(x, 100.0, 0.1);
    let plot = Plot { width: 520.0, height: 240.0, x: (0.0, 100.0), y: (-75.0, -45.0) };
    lines(volts, &[plot.path(&trace.t, &trace.v)]);
    count(volts, trace.spikes.len());
    let hz = lif_rate(x).round();
    count(fi, hz.max(0.0) as usize);
    let plot = Plot { width: 520.0, height: 240.0, x: (0.0, 2.0), y: (0.0, 160.0) };
    let (px, py) = (plot.px(x), plot.py(lif_rate(x)));
    if let Some(dot) = find::<Element>(fi, ".ai-plot-mark circle") {
        set_attr(&dot, "cx", Some(&px));
        set_attr(&dot, "cy", Some(&py));
    }
    if let Some(label) = find::<Element>(fi, ".ai-plot-mark text") {
        set_attr(&label, "x", Some(&tenth(crate::browser::dom::parsed(&px) - 9.0)));
        set_attr(&label, "y", Some(&tenth(crate::browser::dom::parsed(&py) + 4.0)));
        label.set_text_content(Some(&[&number(hz), " Hz"].concat()));
    }
}

fn izh(figures: &[Element], current: f64) {
    let plot = Plot { width: 420.0, height: 190.0, x: (0.0, 200.0), y: (-80.0, 40.0) };
    for (figure, kind) in figures.iter().zip(IZHIKEVICH_KINDS) {
        let run = izhikevich(kind, current, 200.0);
        lines(figure, &[plot.path(&run.trace.t, &run.trace.v)]);
    }
    let Some(phase) = figures.get(4) else { return };
    let kind = IZHIKEVICH_KINDS[0];
    let run = izhikevich(kind, current, 200.0);
    let grid: Vec<f64> = (0..41).map(|i| -80.0 + f64::from(i) * 2.5).collect();
    let clip = |of: &dyn Fn(f64) -> f64| -> (Vec<f64>, Vec<f64>) {
        grid.iter().map(|&x| (x, of(x))).filter(|(_, y)| *y >= -25.0 && *y <= 45.0).unzip()
    };
    let (vx, vy) = clip(&|x| 0.04 * x * x + 5.0 * x + 140.0 + current);
    let (ux, uy) = clip(&|x| kind[1] * x);
    let plot = Plot { width: 420.0, height: 260.0, x: (-80.0, 40.0), y: (-25.0, 45.0) };
    lines(phase, &[plot.path(&run.phase_v, &run.phase_u), plot.path(&vx, &vy), plot.path(&ux, &uy)]);
}

fn hh(figures: &[Element], current: f64) {
    let [volts, gates, ..] = figures else { return };
    let g = hh_gates(current, 40.0, 0.025);
    let plot = Plot { width: 520.0, height: 240.0, x: (0.0, 40.0), y: (-80.0, 40.0) };
    lines(volts, &[plot.path(&g.t, &g.v)]);
    count(volts, g.spikes.len());
    let plot = Plot { width: 520.0, height: 240.0, x: (0.0, 40.0), y: (0.0, 1.0) };
    lines(gates, &[plot.path(&g.t, &g.m), plot.path(&g.t, &g.h), plot.path(&g.t, &g.n)]);
}

fn mc(figures: &[Element], current: f64) {
    let [volts, rheobase] = figures else { return };
    let run = two_compartment_run(current, 100.0);
    let plot = Plot { width: 520.0, height: 240.0, x: (0.0, 100.0), y: (-74.0, -44.0) };
    lines(volts, &[plot.path(&run.t, &run.dendrite), plot.path(&run.t, &run.soma)]);
    count(volts, run.spikes.len());
    if let Some(said) = find::<Element>(rheobase, "p.ai-fig-note") {
        let t = use_t("c-rmhtech");
        let text = if current < two_compartment_rheobase() {
            t.s("chars.mc.below", "The chosen current is below it: the soma never reaches threshold.")
        } else {
            t.s("chars.mc.above", "The chosen current is above it: the soma fires.")
        };
        said.set_text_content(Some(text));
    }
}

fn rate(figures: &[Element], h: f64) {
    let [points, time] = figures else { return };
    let plot = Plot { width: 520.0, height: 240.0, x: (0.0, 100.0), y: (0.0, 100.0) };
    let rs: Vec<f64> = (0..=100).map(f64::from).collect();
    let curve: Vec<f64> = rs.iter().map(|r| rate_phi(RATE_W * r + h)).collect();
    lines(points, &[plot.path(&rs, &rs), plot.path(&rs, &curve)]);
    let fixed = rate_fixed_points(h);
    count(points, fixed.len());
    for old in all::<Element>(points, ".ai-plot-mark") {
        old.remove();
    }
    if let Some(svg) = find::<Element>(points, "svg") {
        for (r, stable) in &fixed {
            let class = if *stable { "" } else { " class=\"is-hollow\"" };
            let mark = [
                "<g class=\"ai-plot-mark\"><circle cx=\"",
                &plot.px(*r),
                "\" cy=\"",
                &plot.py(*r),
                "\" r=\"4.5\"",
                class,
                "></circle></g>",
            ]
            .concat();
            let _ = svg.insert_adjacent_html("beforeend", &mark);
        }
    }
    let (t, low) = rate_trace(h, 0.0, 100.0);
    let (_, high) = rate_trace(h, 100.0, 100.0);
    lines(time, &[plot.path(&t, &low), plot.path(&t, &high)]);
}

/// The chapter whose top has passed the upper third; on the cable page the paragraph in view picks the compartment the
/// tree beside it lights.
fn spy(page: &Element) {
    let root = Rc::new(page.clone());
    let at = root.clone();
    let Some(watch) = observer("-25% 0px -65% 0px", &[], move |entry, _| {
        if !entry.is_intersecting() {
            return;
        }
        let Ok(target) = entry.target().dyn_into::<HtmlElement>() else { return };
        if let Some(section) = target.get_attribute("data-sec") {
            let current = ["#ds-", &section].concat();
            for link in all::<Element>(&at, ".ai-ds-index a") {
                let on = link.get_attribute("href").as_deref() == Some(current.as_str());
                set_attr(&link, "aria-current", on.then_some("location"));
            }
        }
        if let Some(part) = target.get_attribute("data-comp").and_then(|c| c.parse::<usize>().ok()) {
            let nodes = all::<Element>(&at, ".ai-tree-node");
            if !nodes.is_empty() {
                for (i, node) in nodes.iter().enumerate() {
                    let _ = node.class_list().toggle_with_force("is-on", i == part % nodes.len());
                }
            }
        }
    }) else {
        return;
    };
    for part in all::<Element>(&root, "[data-sec], [data-comp]") {
        watch.observe(&part);
    }
}
