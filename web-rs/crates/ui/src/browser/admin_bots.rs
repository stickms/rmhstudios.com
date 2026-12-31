//! The estimate under the bot worker's settings, as they are typed (`projectPosting` in `lib/rmhark-ai/bot-stats.ts`).

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlFormElement, HtmlInputElement};

use super::dom::{find, number, parsed};
use super::{document, listen};

pub fn attach() {
    let Ok(Some(preview)) = document().query_selector("[data-bots-preview]") else { return };
    let Some(form) = preview.closest("form").ok().flatten() else { return };
    say(&form, &preview);
    for event in ["input", "reset"] {
        let (form_, preview_) = (form.clone(), preview.clone());
        listen(&form, event, false, move |_| {
            let (form, preview) = (form_.clone(), preview_.clone());
            // A reset has put the values back only after this.
            leptos::prelude::set_timeout(move || say(&form, &preview), std::time::Duration::ZERO);
        });
    }
}

fn say(form: &Element, preview: &Element) {
    let Some(out) = find::<Element>(preview, "[aria-live]") else { return };
    let word = |name: &str| preview.get_attribute(name).unwrap_or_default();
    let line = |text: String| ["<p>", &crate::calc::html::esc(&text), "</p>"].concat();
    let valid = form.unchecked_ref::<HtmlFormElement>().check_validity();
    if !valid {
        out.set_inner_html(&line(word("data-invalid")));
        return;
    }
    let field = |name: &str| {
        find::<HtmlInputElement>(form, &["[name=", name, "]"].concat()).map_or(0.0, |i| parsed(&i.value()))
    };
    let of = |name: &str| parsed(&word(name));
    let (base, bots, tick, average) = (of("data-base"), of("data-bots"), of("data-tick").max(1.0), of("data-average"));
    let (target, batch, interval) = (field("targetBotCount"), field("createBatch"), field("createIntervalMin"));
    let (rate, most) = (field("postRateMultiplier"), field("maxPostsPerTick"));
    let capacity = most * (1440.0 / tick);
    let posts = |base: f64| (base * rate).min(capacity).round();
    let extra = (target - bots).max(0.0);
    let demand = (base + extra * average) * rate;
    let per_hour = batch * (60.0 / interval.max(1.0));
    let filled = |text: String, pairs: &[(&str, f64)]| {
        pairs.iter().fold(text, |text, (name, value)| text.replace(&["{{", name, "}}"].concat(), &number(*value)))
    };
    let mut lines = line(filled(word("data-now"), &[("bots", bots), ("posts", posts(base))]));
    lines += &line(filled(word("data-target"), &[("bots", target), ("posts", posts(base + extra * average))]));
    lines += &line(if extra > 0.0 {
        let hours = if per_hour > 0.0 { (extra / per_hour).ceil() } else { 0.0 };
        filled(word("data-mint"), &[("perHour", (per_hour * 10.0).round() / 10.0), ("hours", hours)])
    } else {
        word("data-idle")
    });
    if demand > capacity * 0.8 {
        lines += &line(["! ", &filled(word("data-capped"), &[("cap", capacity.round())])].concat());
    }
    out.set_inner_html(&lines);
}
