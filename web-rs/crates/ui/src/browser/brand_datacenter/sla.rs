//! The credit calculator, and the month drawn one dot a minute. Nothing is sent.

use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlInputElement, HtmlSelectElement};

use super::{all, find, fixed, listen, set_attr};
use crate::calc::brand_datacenter::{POWER_COOLING_SLA, allowance, availability, credit_for, percent};

/// Minutes to a row of the month.
const COLS: u32 = 240;

fn format(value: f64, fraction: u32) -> String {
    let locale = js_sys::Array::of1(&crate::browser::page_locale().code.into());
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"maximumFractionDigits".into(), &fraction.into());
    let format = js_sys::Intl::NumberFormat::new(&locale, &options).format();
    format.call1(&JsValue::UNDEFINED, &value.into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
}

fn context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

/// The sheet's ink and the colour of a blot.
fn inks(canvas: &HtmlCanvasElement) -> (String, String) {
    let style = window().get_computed_style(canvas).ok().flatten();
    let read = |name: &str, fallback: &str| {
        let value = style.as_ref().and_then(|s| s.get_property_value(name).ok()).unwrap_or_default();
        match value.trim() {
            "" => fallback.to_string(),
            value => value.to_string(),
        }
    };
    (read("--sl-ink", "#eef1f3"), read("--sl-red", "#ffb347"))
}

/// How much of minute `i` the downtime blots, 0 to 1.
fn blot(down: f64, i: u32) -> f64 {
    (down - f64::from(i)).clamp(0.0, 1.0)
}

/// Two canvas pixels to a minute: the dot is the first pixel of its cell, a blot fills the cell.
fn month(canvas: &HtmlCanvasElement, down: f64, rows: u32) {
    let Some(ctx) = context(canvas) else { return };
    let (ink, red) = inks(canvas);
    ctx.clear_rect(0.0, 0.0, f64::from(canvas.width()), f64::from(canvas.height()));
    ctx.set_global_alpha(0.34);
    ctx.set_fill_style_str(&ink);
    for r in 0..rows {
        for c in 0..COLS {
            ctx.fill_rect(f64::from(c * 2), f64::from(r * 2), 1.0, 1.0);
        }
    }
    ctx.set_fill_style_str(&red);
    ctx.set_global_alpha(1.0);
    let whole = down.floor() as u32;
    let cell = |i: u32| ctx.fill_rect(f64::from(i % COLS * 2), f64::from(i / COLS * 2), 2.0, 2.0);
    for i in 0..whole.min(COLS * rows) {
        cell(i);
    }
    let part = blot(down, whole);
    if part > 0.0 && whole < COLS * rows {
        ctx.set_global_alpha(part);
        cell(whole);
    }
    ctx.set_global_alpha(1.0);
}

/// The first 144 minutes, 24 to a row, each large enough to see.
fn loupe(canvas: &HtmlCanvasElement, down: f64) {
    let Some(ctx) = context(canvas) else { return };
    let (ink, red) = inks(canvas);
    ctx.clear_rect(0.0, 0.0, f64::from(canvas.width()), f64::from(canvas.height()));
    for i in 0..144u32 {
        let (x, y) = (f64::from(i % 24 * 12 + 1), f64::from(i / 24 * 12 + 1));
        ctx.set_global_alpha(0.3);
        ctx.set_fill_style_str(&ink);
        ctx.fill_rect(x, y, 9.0, 9.0);
        let b = blot(down, i);
        if b > 0.0 {
            ctx.set_global_alpha(b);
            ctx.set_fill_style_str(&red);
            ctx.fill_rect(x, y, 9.0, 9.0);
        }
    }
    ctx.set_global_alpha(1.0);
}

fn words(element: &Element, vars: &[(&str, &str)]) -> String {
    let mut words = element.get_attribute("data-words").unwrap_or_default();
    for (name, value) in vars {
        words = words.replace(name, value);
    }
    words
}

pub fn attach(root: &Element) {
    let Some(stub) = find::<Element>(root, ".sl-stub") else { return };
    let Some(minutes) = find::<HtmlInputElement>(&stub, "#sl-minutes") else { return };
    let Some(range) = find::<HtmlInputElement>(&stub, "#sl-range") else { return };
    let Some(days) = find::<HtmlSelectElement>(&stub, "#sl-days") else { return };
    let update = {
        let (stub, minutes, range, days) = (stub.clone(), minutes.clone(), range.clone(), days.clone());
        Rc::new(move || {
            let count: f64 = days.value().parse().unwrap_or(30.0);
            // A number field's value is a number or nothing.
            let typed: f64 = minutes.value().parse().unwrap_or(0.0);
            let down_minutes = typed.max(0.0);
            let seconds = down_minutes * 60.0;
            let available = availability(seconds, count);
            let credit = credit_for(available);
            range.set_value(&crate::browser::dom::number(down_minutes.min(240.0)));
            let total = count * 1440.0;
            let all_words = format(total, 3);
            let down = seconds.min(count * 86400.0) / 60.0;
            let rows = (total as u32) / COLS;
            if let Some(canvas) = find::<HtmlCanvasElement>(&stub, ".sl-month canvas") {
                canvas.set_height(rows * 2);
                let label = words(&canvas, &[("%n%", &format(total, 2))]);
                set_attr(&canvas, "aria-label", Some(&label));
                month(&canvas, down, rows);
            }
            if let Some(canvas) = find::<HtmlCanvasElement>(&stub, ".sl-loupe canvas") {
                loupe(&canvas, down);
            }
            if let Some(caption) = find::<Element>(&stub, ".sl-month figcaption") {
                caption.set_text_content(Some(&words(&caption, &[("%n%", &all_words)])));
            }
            if let Some(note) = find::<Element>(&stub, ".sl-loupe-note") {
                let allowed = allowance(POWER_COOLING_SLA, count).round().to_string();
                note.set_text_content(Some(&words(&note, &[("%s%", &allowed)])));
            }
            let figures: Vec<Element> = all(&stub, ".sl-out dd");
            if let [share, credited, blotted] = figures.as_slice() {
                let text = fixed(available * 100.0, 4);
                share.set_text_content(Some(&[text.trim_end_matches('0').trim_end_matches('.'), "%"].concat()));
                credited.set_text_content(Some(&[percent(credit).to_string().as_str(), "%"].concat()));
                set_attr(credited, "data-credit", (credit > 0.0).then_some("true"));
                let n = format((seconds / 60.0).min(total), 2);
                blotted.set_text_content(Some(&words(blotted, &[("%n%", &n), ("%total%", &format(total, 2))])));
            }
        })
    };
    update();
    let typed = update.clone();
    listen(&minutes, "input", false, move |_| typed());
    let chosen = update.clone();
    listen(&days, "change", false, move |_| chosen());
    let (slid, box_) = (range.clone(), minutes.clone());
    listen(&range, "input", false, move |_| {
        box_.set_value(&slid.value());
        update();
    });
}
