//! The bench of /adaptive-intelligence/method: a reference run of the miniature network and a second run beside it,
//! computed here and compared.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use web_sys::{Element, HtmlInputElement};

use super::super::dom::{all, find, number, parsed, set_attr};
use super::super::listen;
use crate::calc::html::esc;
use crate::calc::rmhtech::agreement::*;
use crate::calc::rmhtech::neuro::{Brunel, Raster, brunel_raster};
use crate::i18n::use_t;

type Run = Option<Rc<Vec<(f64, usize)>>>;

#[derive(Default)]
struct Bench {
    page: Option<Element>,
    reference: Option<Rc<Raster>>,
    runs: [Run; 3],
    kind: usize,
    jitter: f64,
}

const KINDS: [&str; 3] = ["copy", "half", "seed"];

/// A number with so many decimals, as `toFixed` writes it.
fn fixed(value: f64, digits: u8) -> String {
    js_sys::Number::from(value).to_fixed(digits).map(String::from).unwrap_or_default()
}

/// The spikes of every fifth neuron as one path of ticks.
fn ticks(spikes: &[(f64, usize)], keep: impl Fn(usize) -> bool) -> String {
    let mut d = String::new();
    for (k, &(t, i)) in spikes.iter().enumerate() {
        if i % 5 != 0 || !keep(k) {
            continue;
        }
        d.push('M');
        d.push_str(&fixed(t, 2));
        d.push(' ');
        d.push_str(&fixed((i / 5) as f64 * 0.5, 2));
        d.push_str("v0.4");
    }
    d
}

pub(super) fn attach(page: &Element) {
    let bench = Rc::new(RefCell::new(Bench { page: Some(page.clone()), kind: 1, ..Bench::default() }));
    for input in all::<HtmlInputElement>(page, "input[name=mt-kind]") {
        let (bench, at) = (bench.clone(), input.clone());
        listen(&input, "change", false, move |_| {
            let kind = KINDS.iter().position(|k| *k == at.value()).unwrap_or(1);
            bench.borrow_mut().kind = kind;
            label(&bench.borrow());
            draw(&bench.borrow());
            later(&bench);
        });
    }
    if let Some(slider) = find::<HtmlInputElement>(page, ".mt-jitter input") {
        let (bench, at) = (bench.clone(), slider.clone());
        listen(&slider, "input", false, move |_| {
            let jitter = parsed(&at.value());
            bench.borrow_mut().jitter = jitter;
            let shown = [fixed(jitter, 1).as_str(), " ms"].concat();
            set_attr(&at, "aria-valuetext", Some(&shown));
            if let Some(out) = bench.borrow().page.as_ref().and_then(|p| find::<Element>(p, ".mt-jitter-v")) {
                out.set_text_content(Some(&shown));
            }
            draw(&bench.borrow());
        });
    }
    later(&bench);
}

/// Computes what the chosen comparison still lacks, after the next paint: the reference first, then the candidate.
fn later(bench: &Rc<RefCell<Bench>>) {
    let bench = bench.clone();
    set_timeout(
        move || {
            let (reference, kind) = {
                let bench = bench.borrow();
                (bench.reference.clone(), bench.kind)
            };
            if reference.is_none() {
                let run = brunel_raster(Brunel::MINI);
                let mut b = bench.borrow_mut();
                b.runs[0] = Some(Rc::new(run.spikes.clone()));
                b.reference = Some(Rc::new(run));
            }
            if bench.borrow().runs.get(kind).is_some_and(Option::is_none) {
                let p = match kind {
                    1 => Brunel { dt: Brunel::MINI.dt / 2.0, ..Brunel::MINI },
                    _ => Brunel { seed: 2001, ..Brunel::MINI },
                };
                let spikes = Rc::new(brunel_raster(p).spikes);
                bench.borrow_mut().runs[kind] = Some(spikes);
            }
            draw(&bench.borrow());
        },
        Duration::ZERO,
    );
}

/// The second strip is named by the chosen run.
fn label(bench: &Bench) {
    let Some(page) = &bench.page else { return };
    let name = all::<Element>(page, ".mt-kind span").get(bench.kind).and_then(|s| s.text_content());
    if let Some(caption) = all::<Element>(page, ".mt-raster figcaption").get(1) {
        caption.set_text_content(name.as_deref());
    }
}

fn percent(x: f64) -> String {
    [fixed(x * 100.0, u8::from(!(x > 0.995 || x < 0.005))).as_str(), "%"].concat()
}

fn draw(bench: &Bench) {
    let (Some(page), Some(reference)) = (&bench.page, &bench.reference) else { return };
    let strips = all::<Element>(page, ".mt-raster svg");
    let [first, second] = strips.as_slice() else { return };
    let paths = |svg: &Element, ink: &str, miss: &str| {
        let mut html = ["<path d=\"", ink, "\" class=\"mt-ink\"></path>"].concat();
        if !miss.is_empty() {
            html.push_str(&["<path d=\"", miss, "\" class=\"mt-miss\"></path>"].concat());
        }
        svg.set_inner_html(&html);
    };
    paths(first, &ticks(&reference.spikes, |_| true), "");
    let verdicts = bench.runs.get(bench.kind).and_then(Option::as_ref).map(|base| {
        let moved;
        let spikes: &[(f64, usize)] = if bench.jitter > 0.0 {
            moved = jitter_spikes(base, bench.jitter, Brunel::MINI.total);
            &moved
        } else {
            base
        };
        let v = judge(reference, Brunel::MINI.total, spikes);
        let matched = |k: usize| v.matched.get(k).copied().unwrap_or_default();
        paths(second, &ticks(spikes, matched), &ticks(spikes, |k| !matched(k)));
        v
    });
    if verdicts.is_none() {
        paths(second, "", "");
    }

    let t = use_t("c-rmhtech");
    let notes = verdicts.as_ref().map(|v| {
        [
            (v.bit, t.s("method.bench.v.bit.n", "Every spike identical to the last digit").to_owned()),
            (
                v.spike_ok,
                t.with(
                    "method.bench.v.spike.n",
                    "{{share}} of spikes have a partner within {{ms}} ms; {{need}} needed",
                    &[
                        ("share", &percent(v.share)),
                        ("ms", &number(COINCIDENCE_MS)),
                        ("need", &percent(SPIKE_TIME_SHARE)),
                    ],
                )
                .into_owned(),
            ),
            (
                v.stat_ok,
                t.with(
                    "method.bench.v.stat.n",
                    "Rate {{r1}} against {{r2}} Hz (within {{rt}}), CV {{c1}} against {{c2}} (within {{ct}})",
                    &[
                        ("r1", &fixed(v.rates.0, 1)),
                        ("r2", &fixed(v.rates.1, 1)),
                        ("rt", &percent(RATE_TOLERANCE)),
                        ("c1", &fixed(v.cvs.0, 2)),
                        ("c2", &fixed(v.cvs.1, 2)),
                        ("ct", &fixed(CV_TOLERANCE, 1)),
                    ],
                )
                .into_owned(),
            ),
        ]
    });
    let same = t.s("method.bench.same", "same");
    let differs = t.s("method.bench.differs", "differs");
    let running = t.s("method.bench.running", "Running the simulations in your browser");
    for (i, tile) in all::<Element>(page, ".mt-verdict").iter().enumerate() {
        let at = notes.as_ref().and_then(|n| n.get(i));
        let ok = at.map(|(ok, _)| *ok);
        let classes = tile.class_list();
        let _ = classes.toggle_with_force("is-ok", ok == Some(true));
        let _ = classes.toggle_with_force("is-no", ok == Some(false));
        let set = |selector: &str, text: &str| {
            if let Some(element) = find::<Element>(tile, selector) {
                element.set_inner_html(&esc(text));
            }
        };
        set(".mt-v-glyph", ok.map_or("·", |ok| if ok { "=" } else { "≠" }));
        set(".mt-v-word", ok.map_or("…", |ok| if ok { same } else { differs }));
        set(".mt-v-note", at.map_or(running, |(_, note)| note.as_str()));
    }
}
