//! What plays when it comes into view: `Aperture`, `Rise`, `Counter`, `RedactReveal`, `Lines` and the hero's words.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, HtmlElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

use super::{finished, next_frame};
use crate::browser::dom::{self, all};
use crate::browser::listen;
use crate::browser::motion::{Play, animate};
use crate::calc::brand_pmc::group_lines;

const OUT_QUART: &str = "cubic-bezier(0.165, 0.84, 0.44, 1)";
const OUT_QUINT: &str = "cubic-bezier(0.23, 1, 0.32, 1)";
const IN_OUT_QUINT: &str = "cubic-bezier(0.86, 0, 0.07, 1)";

/// Tells `run` whether `element` is on screen, for as long as the page lives.
pub(super) fn watch(element: &Element, run: impl Fn(bool) + 'static) {
    observe(element, "0px", move |shown, _| run(shown));
}

/// Runs `run` once, when the top of `element` is above `line` of the window's height, or already past.
fn once(element: &Element, line: f64, run: impl FnOnce() + 'static) {
    // Everything above the line counts as seen, so a jump past it opens it too.
    let margin = format!("100000px 0px -{}px 0px", ((1.0 - line) * height()).round());
    let run = RefCell::new(Some(run));
    observe(element, &margin, move |shown, observer| {
        if shown {
            observer.disconnect();
            if let Some(run) = run.borrow_mut().take() {
                run();
            }
        }
    });
}

fn observe(element: &Element, margin: &str, run: impl Fn(bool, &IntersectionObserver) + 'static) {
    let heard = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: IntersectionObserver| {
            let last = entries.length().checked_sub(1).map(|i| entries.get(i));
            if let Some(entry) = last {
                run(entry.unchecked_into::<IntersectionObserverEntry>().is_intersecting(), &observer);
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(margin);
    if let Ok(observer) = IntersectionObserver::new_with_options(heard.into_js_value().unchecked_ref(), &options) {
        observer.observe(element);
    }
}

fn height() -> f64 {
    window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default()
}

pub(super) fn attach(root: &Element) {
    apertures(root);
    rises(root);
    counters(root);
    redactions(root);
    headings(root);
    hero_words(root);
}

/// The shutter: a slit that opens to the whole frame while the picture settles.
fn apertures(root: &Element) {
    for frame in all::<Element>(root, ".ap") {
        let class = frame.class_list();
        let _ = class.add_1("ap-armed");
        if class.contains("ap-open") {
            continue;
        }
        let held = frame.clone();
        once(&frame, 0.92, move || {
            let play = Play { ms: 900.0, easing: IN_OUT_QUINT, fill: "both", ..Play::default() };
            if let Some(inner) = held.first_element_child() {
                animate(&inner, &[&[("transform", "scale(1.15)")], &[("transform", "scale(1)")]], play);
            }
            let opening =
                animate(&held, &[&[("clipPath", "inset(47% 0% 47% 0%)")], &[("clipPath", "inset(0% 0% 0% 0%)")]], play);
            let (done, running) = (held.clone(), opening.clone());
            finished(&opening, move || {
                let _ = done.class_list().add_1("ap-open");
                running.cancel();
            });
        });
    }
}

/// What is still below the fold rises and fades in as it arrives. What the reader already sees stays put.
fn rises(root: &Element) {
    let line = height() * 0.9;
    for block in all::<Element>(root, "[data-rise]") {
        if block.get_bounding_client_rect().top() < line {
            continue;
        }
        dom::set_style(&block, "opacity", Some("0"));
        let held = block.clone();
        once(&block, 0.9, move || {
            dom::set_style(&held, "opacity", None);
            animate(
                &held,
                &[&[("opacity", "0"), ("translate", "0 24px")], &[("opacity", "1"), ("translate", "0 0")]],
                Play { ms: 800.0, easing: OUT_QUART, ..Play::default() },
            );
        });
    }
}

fn counters(root: &Element) {
    for counter in all::<Element>(root, ".counter") {
        let Some(number) = dom::find::<Element>(&counter, ".counter-n") else { continue };
        let Some(value) = number.text_content().and_then(|text| text.parse::<u32>().ok()) else { continue };
        number.set_text_content(Some("0"));
        once(&counter, 0.9, move || {
            leptos::task::spawn_local(async move {
                let start = next_frame().await;
                loop {
                    let p = ((next_frame().await - start) / 1200.0).clamp(0.0, 1.0);
                    let at = (f64::from(value) * (1.0 - (1.0 - p).powi(3))).round() as u32;
                    number.set_text_content(Some(&at.to_string()));
                    if p >= 1.0 {
                        break;
                    }
                }
            });
        });
    }
}

/// White bars over each line of a statement, sliding off one after another.
fn redactions(root: &Element) {
    for statement in all::<Element>(root, ".rx") {
        let bars: Vec<Element> = all::<Element>(&statement, ".rx-line")
            .into_iter()
            .filter_map(|line| {
                let bar = document().create_element("span").ok()?;
                bar.set_class_name("rx-bar");
                dom::set_attr(&bar, "aria-hidden", Some("true"));
                line.append_child(&bar).ok()?;
                Some(bar)
            })
            .collect();
        let rtl = crate::browser::motion::computed(&statement, None, "direction") == "rtl";
        once(&statement, 0.85, move || {
            let to = if rtl { "translateX(-101%)" } else { "translateX(101%)" };
            for (i, bar) in bars.iter().enumerate() {
                let play =
                    Play { ms: 600.0, delay: 90.0 * i as f64, easing: OUT_QUART, fill: "both", ..Play::default() };
                animate(bar, &[&[("transform", "translateX(0)")], &[("transform", to)]], play);
            }
        });
    }
}

struct Heading {
    element: HtmlElement,
    text: String,
    width: Cell<i32>,
    lines: RefCell<Vec<Element>>,
    started: Cell<bool>,
}

impl Heading {
    fn unsplit(&self) {
        self.element.set_text_content(Some(&self.text));
        let _ = self.element.remove_attribute("aria-label");
        self.lines.borrow_mut().clear();
    }

    fn span(text: &str) -> Option<HtmlElement> {
        let span = document().create_element("span").ok()?;
        span.set_text_content(Some(text));
        Some(span.unchecked_into())
    }

    /// The heading in the lines the browser wraps it into, each under a mask. Plain text again if a word wraps
    /// inside itself.
    fn split(&self) {
        let words: Vec<&str> = self.text.split_whitespace().collect();
        self.element.set_text_content(None);
        let mut spans = Vec::with_capacity(words.len());
        for (i, word) in words.iter().enumerate() {
            let Some(span) = Self::span(word) else { return self.unsplit() };
            let _ = self.element.append_child(&span);
            if i + 1 < words.len() {
                let _ = self.element.append_child(&document().create_text_node(" "));
            }
            spans.push(span);
        }
        // A word broken over two lines is taller than one that is not.
        let shortest = spans.iter().map(|s| s.get_bounding_client_rect().height()).fold(f64::MAX, f64::min);
        if spans.iter().any(|s| s.get_bounding_client_rect().height() > shortest * 1.5) {
            return self.unsplit();
        }
        let tops: Vec<f64> = spans.iter().map(|s| f64::from(s.offset_top())).collect();
        self.element.set_text_content(None);
        let mut lines = Vec::new();
        for group in group_lines(&tops) {
            let line = group.iter().filter_map(|&i| words.get(i).copied()).collect::<Vec<_>>().join(" ");
            let (Some(mask), Some(inner)) = (Self::span(""), Self::span(&line)) else { return self.unsplit() };
            mask.set_class_name("rmhp-line");
            dom::set_attr(&mask, "aria-hidden", Some("true"));
            inner.set_class_name("rmhp-line-in");
            dom::set_style(&inner, "transform", Some("translateY(110%)"));
            let _ = mask.append_child(&inner);
            let _ = self.element.append_child(&mask);
            lines.push(inner.into());
        }
        dom::set_attr(&self.element, "aria-label", Some(&self.text));
        *self.lines.borrow_mut() = lines;
    }

    fn play(self: Rc<Self>) {
        self.started.set(true);
        let lines = self.lines.borrow().clone();
        let mut last = None;
        for (i, line) in lines.iter().enumerate() {
            dom::set_style(line, "transform", None);
            let play =
                Play { ms: 900.0, delay: 80.0 * i as f64, easing: OUT_QUINT, fill: "backwards", ..Play::default() };
            last =
                Some(animate(line, &[&[("transform", "translateY(110%)")], &[("transform", "translateY(0)")]], play));
        }
        if let Some(last) = last {
            finished(&last, move || self.unsplit());
        }
    }
}

/// `Lines`: a heading below the fold rises line by line. One the reader already sees is left alone.
fn headings(root: &Element) {
    let line = height() * 0.88;
    for element in all::<HtmlElement>(root, "[data-lines]") {
        if element.get_bounding_client_rect().top() < line {
            continue;
        }
        let text = element.text_content().unwrap_or_default();
        let width = Cell::new(element.client_width());
        let heading = Rc::new(Heading { element, text, width, lines: RefCell::default(), started: Cell::new(false) });
        heading.split();
        if heading.lines.borrow().is_empty() {
            continue;
        }
        let held = heading.clone();
        listen(&window(), "resize", false, move |_| {
            let width = held.element.client_width();
            if !held.started.get() && width != held.width.replace(width) {
                held.split();
            }
        });
        let element = heading.element.clone();
        once(&element, 0.88, move || heading.play());
    }
}

/// The home page's line arrives word by word.
fn hero_words(root: &Element) {
    for (i, word) in all::<Element>(root, ".hero-word").iter().enumerate() {
        let play = Play {
            ms: 700.0,
            delay: 250.0 + 110.0 * i as f64,
            easing: OUT_QUART,
            fill: "backwards",
            ..Play::default()
        };
        animate(word, &[&[("opacity", "0"), ("translate", "0 28px")], &[("opacity", "1"), ("translate", "0 0")]], play);
    }
}
