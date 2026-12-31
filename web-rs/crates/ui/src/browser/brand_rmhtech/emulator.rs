//! /adaptive-intelligence/emulator: the second seed, run when the page is at rest and laid over the first, and the step
//! the reader has come to.

use std::time::Duration;

use leptos::prelude::*;
use web_sys::Element;

use super::super::dom::{all, find, set_attr, set_style};
use super::super::when_idle;
use super::observer;
use crate::calc::rmhtech::neuro::{Brunel, Raster, brunel_raster};
use crate::calc::rmhtech::plot::tenth;
use crate::i18n::use_t;

pub(super) fn attach(page: &Element) {
    spy(page);
    let page = page.clone();
    set_timeout(
        move || {
            let page = page.clone();
            when_idle(move || second(&page));
        },
        Duration::from_millis(300),
    );
}

/// The check's pen for the population rate of the last 100 ms in 2 ms bins, Hz per neuron.
fn pen(run: &Raster) -> String {
    let from = Brunel::MINI.total - 100.0;
    let mut bins = [0u32; 50];
    for &(t, _) in run.spikes.iter().filter(|(t, _)| *t >= from && *t < Brunel::MINI.total) {
        bins[(((t - from) / 2.0).floor() as usize).min(49)] += 1;
    }
    let mut d = String::new();
    for (k, count) in bins.iter().enumerate() {
        let hz = f64::from(*count) / run.n as f64 / 0.002;
        let x = tenth(44.0 + (hz.min(40.0) / 40.0) * 410.0);
        let y = tenth(34.0 + (((k as f64 + 0.5) * 2.0) / 100.0) * 300.0);
        d.push_str(&[if k == 0 { "M" } else { "L" }, &x, " ", &y].concat());
    }
    d
}

fn second(page: &Element) {
    let Some(step) = page.query_selector("#emu-check").ok().flatten() else { return };
    let Some(first) = find::<Element>(&step, ".em-penline--0") else { return };
    // The typed record's line for the seeds holds what the first run measured: "2000 11.6 Hz CV 0.49".
    let line = all::<Element>(&step, ".em-typed-line")
        .into_iter()
        .find(|l| find::<Element>(l, ".em-typed-k").and_then(|k| k.text_content()).is_some_and(|k| k.trim() == "seed"));
    let Some(record) = line.as_ref().and_then(|line| line.last_child()) else { return };
    let value = record.text_content().unwrap_or_default();
    let mut words_of = value.split_whitespace();
    let (Some(ra), Some(ca)) = (words_of.nth(1), words_of.nth(2)) else { return };
    let run = brunel_raster(Brunel { seed: Brunel::MINI.seed + 1, ..Brunel::MINI });
    let path = ["<path class=\"em-penline em-penline--1\" d=\"", &pen(&run), "\"></path>"].concat();
    let _ = first.insert_adjacent_html("afterend", &path);
    let fixed = |v: f64, digits: u8| js_sys::Number::from(v).to_fixed(digits).map(String::from).unwrap_or_default();
    let (rb, cb) = (fixed(run.rate, 1), fixed(run.cv, 2));
    if let Some(caption) = find::<Element>(&step, ".em-cap[role=status]") {
        let said = use_t("c-rmhtech").with(
            "emu.check.cap",
            "The same miniature with a second seed, laid over the first. Rates {{ra}} and {{rb}} Hz, irregularity {{ca}} and {{cb}}. The half-step run is not drawn here.",
            &[("ra", &ra), ("rb", &rb), ("ca", &ca), ("cb", &cb)],
        );
        caption.set_text_content(Some(&said));
    }
    let both = [value.as_str(), " · 2001 ", &rb, " Hz CV ", &cb].concat();
    record.set_text_content(Some(&both));
    if let Some(line) = line {
        set_style(&line, "--n", Some(&(7 + both.encode_utf16().count()).to_string()));
    }
}

/// The last chapter whose top has passed the upper third of the window.
fn spy(page: &Element) {
    let at = page.clone();
    let Some(watch) = observer("-30% 0px -60% 0px", &[], move |entry, _| {
        if !entry.is_intersecting() {
            return;
        }
        let Some(stage) = entry.target().get_attribute("data-stage") else { return };
        let current = ["#emu-", &stage].concat();
        for link in all::<Element>(&at, "a[href^='#emu-']") {
            let Some(arrow) = find::<Element>(&link, ".em-key-arrow") else { continue };
            let on = link.get_attribute("href").as_deref() == Some(current.as_str());
            set_attr(&link, "aria-current", on.then_some("step"));
            arrow.set_text_content(Some(if on { "▸" } else { " " }));
        }
    }) else {
        return;
    };
    for step in all::<Element>(page, "[data-stage]") {
        watch.observe(&step);
    }
}
