//! The calculator of /adaptive-intelligence/compute: its keys, the logarithmic ruler whose bars can be dragged, the
//! readout, and the rungs that load themselves into the keys.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, PointerEvent};

use super::super::dom::{all, find, number};
use super::super::listen;
use crate::calc::html::esc;
use crate::calc::rmhtech::compute::{Input, estimate, si};
use crate::i18n::use_t;

/// The keys by their `name`, with the exponents their log sliders span.
const KEYS: [(&str, Option<(f64, f64)>); 10] = [
    ("neurons", Some((0.0, 11.0))),
    ("synapsesPerNeuron", Some((0.0, 5.0))),
    ("rateHz", Some((-1.0, 2.0))),
    ("dtMs", Some((-2.0, 0.0))),
    ("flopPerUpdate", None),
    ("flopPerEvent", None),
    ("bytesPerSynapse", None),
    ("bytesPerNeuron", None),
    ("bytesPerSpike", None),
    ("ranks", None),
];
const NEURONS: usize = 0;
const SYNAPSES: usize = 1;
const RATE: usize = 2;
const DT: usize = 3;
const FLOP_UPDATE: usize = 4;
const FLOP_EVENT: usize = 5;

/// The network, K and rate of each rung of the table (`RUNGS`).
const RUNGS: [(f64, f64, f64); 7] = [
    (1.0, 0.0, 10.0),
    (12_500.0, 1_250.0, 5.0),
    (77_169.0, 3_900.0, 3.0),
    (302.0, 20.0, 5.0),
    (139_255.0, 360.0, 5.0),
    (7e7, 1_000.0, 5.0),
    (8.6e10, 1_000.0, 1.0),
];

/// Each bar of the ruler: its class, and the key its handle sets.
const BARS: [(&str, Option<usize>); 7] = [
    ("n", Some(NEURONS)),
    ("k", Some(SYNAPSES)),
    ("r", Some(RATE)),
    ("fs", None),
    ("n2", Some(NEURONS)),
    ("u", Some(DT)),
    ("fn", None),
];

struct Calculator {
    page: Element,
    values: RefCell<[f64; 10]>,
    labels: Vec<String>,
    sum: String,
    nomograms: Option<Element>,
    readout: Option<Element>,
    /// What stands in the page for the ruler and the readout while the keys make no sense.
    foot: Option<Element>,
    dragged: Cell<Option<usize>>,
}

fn lg(v: f64) -> f64 {
    if v > 0.0 && v.is_finite() { v.log10() } else { 0.0 }
}

fn three_figures(n: f64) -> f64 {
    js_sys::Number::from(n).to_precision(3).map_or(n, |s| crate::browser::dom::parsed(&String::from(s)))
}

pub(super) fn attach(page: &Element) {
    let field = |name: &str| find::<HtmlInputElement>(page, &["input[type=number][name=", name, "]"].concat());
    let values = KEYS.map(|(name, _)| field(name).map_or(f64::NAN, |input| input.value_as_number()));
    let text = |e: &Element| e.text_content().unwrap_or_default();
    let labels = all::<Element>(page, ".cp-nomo--wide .cp-lab").iter().map(text).collect();
    let total = find::<Element>(page, ".cp-total-t").map(|e| text(&e)).unwrap_or_default();
    let sum = total.rsplitn(3, ' ').last().unwrap_or_default().to_owned();
    let calculator = Rc::new(Calculator {
        page: page.clone(),
        values: RefCell::new(values),
        labels,
        sum,
        nomograms: find(page, ".cp-nomo-box"),
        readout: find(page, ".cp-outs"),
        foot: find(page, ".cp-foot"),
        dragged: Cell::new(None),
    });

    if let Some(keys) = find::<Element>(page, ".cp-keys") {
        let at = calculator.clone();
        listen(&keys, "input", false, move |event| {
            let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            let slider = input.type_() == "range";
            let name = if slider {
                input
                    .closest(".cp-field")
                    .ok()
                    .flatten()
                    .and_then(|f| find::<Element>(&f, "input[name]"))
                    .and_then(|i| i.get_attribute("name"))
            } else {
                input.get_attribute("name")
            };
            let Some(key) = KEYS.iter().position(|k| Some(k.0) == name.as_deref()) else { return };
            let value = if slider {
                three_figures(10f64.powf(input.value_as_number()))
            } else if input.value().is_empty() {
                f64::NAN
            } else {
                input.value_as_number()
            };
            at.values.borrow_mut()[key] = value;
            at.keys(Some(&input));
            at.draw();
        });
    }
    for (i, button) in all::<Element>(page, ".cp-key").iter().enumerate() {
        let at = calculator.clone();
        listen(button, "click", false, move |_| {
            let Some(&(neurons, synapses, rate)) = RUNGS.get(i) else { return };
            {
                let mut v = at.values.borrow_mut();
                (v[NEURONS], v[SYNAPSES], v[RATE], v[DT], v[9]) = (neurons, synapses, rate, 0.1, 1.0);
            }
            at.keys(None);
            at.draw();
        });
    }
    if let Some(nomograms) = &calculator.nomograms {
        for svg in all::<Element>(nomograms, "svg") {
            drags(&calculator, &svg);
        }
    }
}

fn drags(calculator: &Rc<Calculator>, svg: &Element) {
    let (at, on) = (calculator.clone(), svg.clone());
    listen(svg, "pointerdown", false, move |event| {
        let event: PointerEvent = event.unchecked_into();
        let Some(handle) = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest(".cp-handle").ok()?)
        else {
            return;
        };
        let bar = handle.get_attribute("data-bar").and_then(|b| b.parse().ok()).or_else(|| {
            // The server's handles are in the order of the bars that have one.
            let i = all::<Element>(&on, ".cp-handle").iter().position(|h| *h == handle)?;
            BARS.iter().enumerate().filter(|(_, b)| b.1.is_some()).nth(i).map(|(bar, _)| bar)
        });
        // Held by the drawing, which stays while what is in it is drawn again.
        let _ = on.set_pointer_capture(event.pointer_id());
        at.dragged.set(bar);
    });
    let (at, on) = (calculator.clone(), svg.clone());
    listen(svg, "pointermove", false, move |event| {
        let event: PointerEvent = event.unchecked_into();
        let Some(key) = at.dragged.get().and_then(|bar| BARS.get(bar)).and_then(|b| b.1) else { return };
        let wide = on.class_list().contains("cp-nomo--wide");
        let (width, left, right) = if wide { (760.0, 20.0, 24.0) } else { (360.0, 12.0, 14.0) };
        let r = on.get_bounding_client_rect();
        let height = 430.0;
        let scale = (r.width() / width).min(r.height() / height);
        if scale <= 0.0 {
            return;
        }
        let x = (f64::from(event.client_x()) - r.left() - (r.width() - width * scale) / 2.0) / scale;
        let e = (-2.0 + ((x - left) / (width - left - right)) * 20.0).clamp(-2.0, 18.0);
        let v = *at.values.borrow();
        let (n, k) = (lg(v[NEURONS]), lg(v[SYNAPSES]));
        let value = match key {
            NEURONS => 10f64.powf(e.clamp(0.0, 11.0)),
            SYNAPSES => 10f64.powf((e - n).clamp(0.0, 5.0)),
            RATE => 10f64.powf((e - n - k).clamp(-1.0, 2.0)),
            _ => 1000.0 / 10f64.powf((e - n).clamp(1.0, 5.0)),
        };
        let value = if key == NEURONS || key == SYNAPSES {
            let whole = value.round();
            if whole == 0.0 { 1.0 } else { whole }
        } else {
            value
        };
        at.values.borrow_mut()[key] = three_figures(value);
        at.keys(None);
        at.draw();
    });
    for name in ["pointerup", "pointercancel"] {
        let at = calculator.clone();
        listen(svg, name, false, move |_| at.dragged.set(None));
    }
}

impl Calculator {
    /// Writes the values into the fields and sliders, but the one being used.
    fn keys(&self, used: Option<&HtmlInputElement>) {
        let values = *self.values.borrow();
        for ((name, slider), value) in KEYS.iter().zip(values) {
            let Some(field) = find::<HtmlInputElement>(&self.page, &["input[type=number][name=", name, "]"].concat())
            else {
                continue;
            };
            if used != Some(&field) {
                field.set_value(&if value.is_finite() { number(value) } else { String::new() });
            }
            let Some((min, max)) = slider else { continue };
            let range = field.parent_element().and_then(|p| find::<HtmlInputElement>(&p, "input[type=range]"));
            if let Some(range) = range.filter(|r| used != Some(r)) {
                range.set_value(&number(lg(value).clamp(*min, *max)));
            }
        }
    }

    fn input(&self) -> Input {
        let v = *self.values.borrow();
        Input {
            neurons: v[0],
            synapses_per_neuron: v[1],
            rate_hz: v[2],
            dt_ms: v[3],
            flop_per_update: v[4],
            flop_per_event: v[5],
            bytes_per_synapse: v[6],
            bytes_per_neuron: v[7],
            bytes_per_spike: v[8],
            ranks: v[9],
        }
    }

    fn draw(&self) {
        let v = *self.values.borrow();
        let valid = v.iter().all(|x| x.is_finite() && *x >= 0.0) && v[DT] > 0.0 && v[NEURONS] > 0.0;
        let section = self.readout.as_ref().and_then(|_| find::<Element>(&self.page, ".cp-readout"));
        let e = estimate(&self.input());
        if let (Some(nomograms), Some(foot)) = (&self.nomograms, &self.foot) {
            if !valid {
                nomograms.remove();
            } else {
                if !nomograms.is_connected() {
                    let _ = foot.before_with_node_1(nomograms);
                }
                for svg in all::<Element>(nomograms, "svg") {
                    let wide = svg.class_list().contains("cp-nomo--wide");
                    svg.set_inner_html(&self.ruler(wide));
                }
            }
        }
        let (Some(section), Some(readout)) = (section, &self.readout) else { return };
        let said = find::<Element>(&section, ".cp-invalid");
        if valid {
            if let Some(said) = said {
                said.remove();
            }
            if !readout.is_connected() {
                let _ = section.append_child(readout);
            }
            for (id, value) in [
                ("f", si(e.flop, "FLOP/s")),
                ("m", si(e.memory_bytes, "B")),
                ("s", si(e.synapses, "")),
                ("u", si(e.updates, "/s")),
                ("e", si(e.events, "/s")),
                ("k", si(e.spikes, "/s")),
                ("c", si(e.comm_bytes, "B/s")),
            ] {
                if let Some(out) = find::<Element>(readout, &["[data-out=", id, "] dd"].concat()) {
                    out.set_text_content(Some(&value));
                }
            }
        } else if said.is_none() {
            readout.remove();
            let message =
                use_t("c-rmhtech").s("compute.invalid", "Enter non-negative numbers, and a time step above zero.");
            let _ = section.insert_adjacent_html(
                "beforeend",
                &["<p role=\"status\" class=\"cp-invalid\">", &esc(message), "</p>"].concat(),
            );
        }
    }

    /// What is inside one of the two drawings of the ruler.
    fn ruler(&self, wide: bool) -> String {
        const ROW: f64 = 46.0;
        let v = *self.values.borrow();
        let e = estimate(&self.input());
        let (w, ml, mr) = if wide { (760.0, 20.0, 24.0) } else { (360.0, 12.0, 14.0) };
        let x = |at: f64| ml + ((at + 2.0) / 20.0) * (w - ml - mr);
        let row = |i: usize| 30.0 + i as f64 * ROW + if i >= 4 { 18.0 } else { 0.0 };
        let axis = row(7) + 6.0;
        let (n, k, r) = (lg(v[NEURONS]), lg(v[SYNAPSES]), lg(v[RATE]));
        let (fs, upd, f_n) = (lg(v[FLOP_EVENT]), lg(1000.0 / v[DT]), lg(v[FLOP_UPDATE]));
        let events = v[SYNAPSES] > 0.0 && v[RATE] > 0.0;
        // From where each bar starts, and how long it is, in decades.
        let spans = [(0.0, n), (n, k), (n + k, r), (n + k + r, fs), (0.0, n), (n, upd), (n + upd, f_n)];
        let n_ = number;
        let mut out = String::new();
        for d in -2..=18 {
            let class = if d % 3 == 0 { "cp-gl cp-gl--major" } else { "cp-gl" };
            let at = n_(x(f64::from(d)));
            out.push_str(
                &[
                    "<line class=\"",
                    class,
                    "\" x1=\"",
                    &at,
                    "\" x2=\"",
                    &at,
                    "\" y1=\"14\" y2=\"",
                    &n_(axis),
                    "\"></line>",
                ]
                .concat(),
            );
        }
        for (i, ((id, _), (from, len))) in BARS.iter().zip(spans).enumerate() {
            let a = x(from.min(from + len));
            let b = x(from.max(from + len));
            let y = row(i);
            let flip = b > w - 170.0;
            let dead = matches!(*id, "k" | "r" | "fs") && !events;
            let label = self.labels.get(i).map_or("", String::as_str);
            let tx = if flip { b.max(8.0 + label.encode_utf16().count() as f64 * 8.0) } else { a };
            let bar = if *id == "n2" { "n" } else { id };
            out.push_str(
                &[
                    "<g class=\"",
                    if dead { "cp-seg cp-seg--dead" } else { "cp-seg" },
                    "\"><text class=\"cp-lab\" x=\"",
                    &n_(tx),
                    "\" y=\"",
                    &n_(y - 7.0),
                    "\" text-anchor=\"",
                    if flip { "end" } else { "start" },
                    "\">",
                    &esc(label),
                    "</text><rect class=\"cp-bar cp-bar--",
                    bar,
                    "\" x=\"",
                    &n_(a),
                    "\" y=\"",
                    &n_(y),
                    "\" width=\"",
                    &n_((b - a).max(2.0)),
                    "\" height=\"14\"></rect></g>",
                ]
                .concat(),
            );
        }
        for (i, ((_, key), (from, len))) in BARS.iter().zip(spans).enumerate() {
            if key.is_some() {
                out.push_str(&[
                    "<g class=\"cp-handle\" data-bar=\"", &i.to_string(), "\" transform=\"translate(", &n_(x(from + len)),
                    " ", &n_(row(i) + 7.0),
                    ")\"><circle class=\"cp-hit\" r=\"22\"></circle><circle class=\"cp-knob\" r=\"8\"></circle></g>",
                ]
                .concat());
            }
        }
        let (end_events, end_updates, total) = (n + k + r + fs, n + upd + f_n, lg(e.flop));
        let lead = |at: f64, from: f64| {
            let at = n_(x(at));
            [
                "<line class=\"cp-lead\" x1=\"",
                &at,
                "\" x2=\"",
                &at,
                "\" y1=\"",
                &n_(from),
                "\" y2=\"",
                &n_(axis),
                "\"></line>",
            ]
            .concat()
        };
        if events {
            out.push_str(&lead(end_events, row(3) + 14.0));
        }
        out.push_str(&lead(end_updates, row(6) + 14.0));
        out.push_str(
            &[
                "<line class=\"cp-axis\" x1=\"",
                &n_(x(-2.0)),
                "\" x2=\"",
                &n_(x(18.0)),
                "\" y1=\"",
                &n_(axis),
                "\" y2=\"",
                &n_(axis),
                "\"></line>",
            ]
            .concat(),
        );
        for d in (0..=18).step_by(3) {
            out.push_str(
                &[
                    "<text class=\"cp-tick\" x=\"",
                    &n_(x(f64::from(d))),
                    "\" y=\"",
                    &n_(axis + 17.0),
                    "\" text-anchor=\"middle\">10<tspan dy=\"-0.45em\" font-size=\"0.8em\">",
                    &d.to_string(),
                    "</tspan></text>",
                ]
                .concat(),
            );
        }
        out.push_str(
            &[
                "<path class=\"cp-total\" d=\"M",
                &n_(x(total)),
                " ",
                &n_(axis + 1.0),
                " l-7 12 h14 z\"></path>",
                "<text class=\"cp-total-t\" x=\"",
                &n_(x(total).max(90.0).min(w - 90.0)),
                "\" y=\"",
                &n_(axis + 40.0),
                "\" text-anchor=\"middle\">",
                &esc(&self.sum),
                " ",
                &si(e.flop, "FLOP/s"),
                "</text>",
            ]
            .concat(),
        );
        let part = |end: f64, y: f64, value: f64| {
            let at = x(end);
            [
                "<text class=\"cp-part\" x=\"",
                &n_(at.min(w - 4.0)),
                "\" y=\"",
                &n_(y),
                "\" text-anchor=\"",
                if at > w - 120.0 { "end" } else { "middle" },
                "\">",
                &si(value, "FLOP/s"),
                "</text>",
            ]
            .concat()
        };
        if events {
            out.push_str(&part(end_events, row(3) + 32.0, e.events * v[FLOP_EVENT]));
        }
        out.push_str(&part(end_updates, row(6) + 32.0, e.updates * v[FLOP_UPDATE]));
        out
    }
}
