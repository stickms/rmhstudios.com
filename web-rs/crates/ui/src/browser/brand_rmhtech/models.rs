//! The order of the rack on /adaptive-intelligence/models.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

use super::super::dom::{all, find, px, set_attr};
use super::super::listen;
use super::super::motion::{Play, animate, media, motion_still};
use crate::i18n::use_t;

/// Each model, its FLOP per step per cell and its detail per cell (`components/rmhtech/rack.ts`), in catalogue order.
const CHANNELS: [(&str, u32, u32); 5] =
    [("lif", 10, 1), ("izhikevich", 13, 2), ("hodgkin-huxley", 100, 4), ("multicompartment", 500, 5), ("rate", 1, 0)];

pub(super) fn attach(page: &Element) {
    let said = Rc::new(Cell::new(0u32));
    for input in all::<HtmlInputElement>(page, "input[name=ai-order]") {
        let (page, at, said) = (page.clone(), input.clone(), said.clone());
        listen(&input, "change", false, move |_| choose(&page, &at.value(), &said));
    }
}

fn channel(item: &Element) -> (usize, u32, u32) {
    let href = find::<Element>(item, "a.ai-ch").and_then(|a| a.get_attribute("href")).unwrap_or_default();
    let id = href.rsplit('/').next().unwrap_or_default();
    CHANNELS.iter().enumerate().find(|(_, c)| c.0 == id).map_or((0, 0, 0), |(i, c)| (i, c.1, c.2))
}

fn choose(page: &Element, order: &str, said: &Rc<Cell<u32>>) {
    let Some(rack) = find::<Element>(page, ".ai-rack") else { return };
    let t = use_t("c-rmhtech");
    let note = match order {
        "cheap" => t.s("models.sort.say.cheap", "Rack ordered by cost per step, cheapest first."),
        "detail" => t.s("models.sort.say.detail", "Rack ordered by detail per cell, most detailed first."),
        _ => t.s("models.sort.say.catalogue", "Rack in catalogue order."),
    };
    for option in all::<Element>(page, ".ai-sort-opt") {
        let on = find::<HtmlInputElement>(&option, "input").is_some_and(|i| i.value() == order);
        set_attr(&option, "data-on", on.then_some(""));
    }
    let mut items = all::<Element>(&rack, ".ai-rack-item");
    let was: Vec<(Element, f64)> = items.iter().map(|i| (i.clone(), i.get_bounding_client_rect().top())).collect();
    items.sort_by_key(|item| {
        let (at, flop, detail) = channel(item);
        match order {
            "cheap" => (flop, at),
            "detail" => (u32::MAX - detail, at),
            _ => (0, at),
        }
    });
    for (i, item) in items.iter().enumerate() {
        let _ = rack.append_child(item);
        let number = find::<Element>(item, ".ai-ch-no").and_then(|p| p.first_child());
        if let Some(number) = number {
            let text = t.with("models.ch.channel-2", "Channel {{n}}", &[("n", &(i + 1))]);
            number.set_text_content(Some(&text));
        }
    }
    // Each channel slides from where it was to where it is now.
    if !motion_still() && !media("(prefers-reduced-motion: reduce)") {
        for (item, top) in was {
            let dy = top - item.get_bounding_client_rect().top();
            if dy != 0.0 {
                let from = ["translateY(", &px(dy), ")"].concat();
                animate(
                    item.unchecked_ref(),
                    &[&[("transform", from.as_str())], &[("transform", "none")]],
                    Play { ms: 300.0, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)", ..Play::default() },
                );
            }
        }
    }
    let turn = said.get().wrapping_add(1);
    said.set(turn);
    if let Some(status) = find::<Element>(page, "p.ai-sr[role=status]") {
        status.set_text_content(Some(note));
        let said = said.clone();
        set_timeout(
            move || {
                if said.get() == turn {
                    status.set_text_content(None);
                }
            },
            Duration::from_secs(4),
        );
    }
}
