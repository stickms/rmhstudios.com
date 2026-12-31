//! /adaptive-intelligence/open-problems: a numeral chosen brings the works that bear on its problem to the top.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::Element;

use super::super::dom::{all, find, px, set_attr};
use super::super::listen;
use super::super::motion::{Play, animate, media, motion_still};
use crate::calc::html::esc;
use crate::i18n::use_t;

/// Each reference, in the order of `components/rmhtech/references.ts`, and the problems it bears on.
const REFERENCES: [(&str, &[u32]); 14] = [
    ("hodgkin-huxley-1952", &[3]),
    ("izhikevich-2003", &[2, 3]),
    ("brunel-2000", &[2, 4]),
    ("potjans-diesmann-2014", &[3, 5]),
    ("markram-2015", &[2, 3]),
    ("white-1986", &[1, 6]),
    ("dorkenwald-2024", &[1, 6]),
    ("azevedo-2009", &[5, 6]),
    ("furber-2014", &[5]),
    ("merolla-2014", &[5]),
    ("davies-2018", &[5]),
    ("stimberg-2019", &[4]),
    ("gewaltig-2007", &[4, 5]),
    ("sandberg-bostrom-2008", &[3, 4, 6]),
];

pub(super) fn attach(page: &Element) {
    let chosen = Rc::new(Cell::new(0u32));
    let heard = page.clone();
    listen(page, "click", false, move |event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if at.closest(".op-clear").ok().flatten().is_some() {
            chosen.set(0);
            show(&heard, 0);
            return;
        }
        let Some(button) = at.closest(".op-num").ok().flatten() else { return };
        let buttons = all::<Element>(&heard, ".op-num");
        let Some(n) = buttons.iter().position(|b| *b == button) else { return };
        let n = u32::try_from(n + 1).unwrap_or(0);
        chosen.set(if chosen.get() == n { 0 } else { n });
        show(&heard, chosen.get());
    });
}

/// `n` is the problem chosen, 0 for none.
fn show(page: &Element, n: u32) {
    let t = use_t("c-rmhtech");
    for (i, item) in all::<Element>(page, ".op-problem").iter().enumerate() {
        let on = u32::try_from(i + 1).ok() == Some(n);
        let _ = item.class_list().toggle_with_force("is-on", on);
        set_attr(item, "data-tone", on.then_some("stage"));
        let Some(button) = find::<Element>(item, ".op-num") else { continue };
        set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
        match (on, find::<Element>(item, ".op-num-tag")) {
            (true, None) => {
                let tag = esc(t.s("open.selected-2", "Selected"));
                let _ =
                    button.insert_adjacent_html("afterend", &["<span class=\"op-num-tag\">", &tag, "</span>"].concat());
            }
            (false, Some(tag)) => tag.remove(),
            _ => {}
        }
    }

    let Some(list) = find::<Element>(page, ".op-refs") else { return };
    let was: Vec<(Element, f64)> = all::<Element>(&list, "[data-ref]")
        .into_iter()
        .map(|e| {
            let top = e.get_bounding_client_rect().top();
            (e, top)
        })
        .collect();
    let bears = |problems: &[u32]| n != 0 && problems.contains(&n);
    let first = REFERENCES.iter().filter(|r| bears(r.1));
    let rest = REFERENCES.iter().filter(|r| !bears(r.1));
    let mark = t.with("open.bears", "Bears on problem {{p}}", &[("p", &n)]);
    let mut hits = 0;
    for (id, problems) in first.chain(rest) {
        let Some((item, _)) = was.iter().find(|(e, _)| e.get_attribute("data-ref").as_deref() == Some(*id)) else {
            continue;
        };
        let hit = bears(problems);
        hits += u32::from(hit);
        set_attr(item, "data-dim", (n != 0 && !hit).then_some(""));
        if let Some(old) = find::<Element>(item, "[data-part=mark]") {
            old.remove();
        }
        if hit {
            let _ = item
                .insert_adjacent_html("afterbegin", &["<span data-part=\"mark\">", &esc(&mark), "</span>"].concat());
        }
        let _ = list.append_child(item);
    }

    if let Some(status) = find::<Element>(page, ".op-status") {
        let html = if n == 0 {
            String::new()
        } else {
            let said = t.with(
                "open.filter.status",
                "Problem {{p}} selected: the {{n}} works that bear on it come first.",
                &[("p", &n), ("n", &hits)],
            );
            [
                "<span>",
                &esc(&said),
                "</span><button type=\"button\" class=\"op-clear\">",
                &esc(t.s("open.filter.all", "Show every work in order")),
                "</button>",
            ]
            .concat()
        };
        status.set_inner_html(&html);
    }

    if motion_still() || media("(prefers-reduced-motion: reduce)") {
        return;
    }
    for (item, top) in was {
        let dy = top - item.get_bounding_client_rect().top();
        if dy.abs() >= 1.0 {
            let from = ["translateY(", &px(dy), ")"].concat();
            animate(
                item.unchecked_ref(),
                &[&[("transform", from.as_str())], &[("transform", "none")]],
                Play { ms: 400.0, easing: "cubic-bezier(0.22, 1, 0.36, 1)", ..Play::default() },
            );
        }
    }
}
