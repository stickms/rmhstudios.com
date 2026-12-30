//! The drawing office sorts itself, stacks the fleet and turns what is picked (`ShowroomPage.tsx`).

use std::rc::Rc;

use brand::{all, on, one, set_attr, within};
use wasm_bindgen::JsCast;
use web_sys::DocumentFragment;

use super::{attr, controls, copy_of, first, text, turntable};

const ZONES: [&str; 7] = ["A", "B", "C", "D", "E", "F", "G"];

pub fn start() {
    sheet();
    room();
}

fn sheet() {
    let Some(rows) = one(".ms-rows") else { return };
    let sorted = rows.clone();
    controls::tabs("sort", move |id| {
        let axis = ["length", "seats", "pickup", "fare"].iter().position(|axis| *axis == id).unwrap_or_default();
        for row in within(&sorted, ".ms-row") {
            let said = attr(&row, "data-said");
            let Some(line) = said.lines().nth(axis) else { continue };
            let mut parts = line.split('\t');
            let (Some(rank), Some(bar), Some(figure)) = (parts.next(), parts.next(), parts.next()) else { continue };
            set_attr(&row, "style", Some(&format!("--ms-i:{rank};--ms-bar:{bar}")));
            let zone = rank.parse::<usize>().ok().and_then(|rank| ZONES.get(rank));
            if let (Some(zone), Some(place)) = (zone, first(&row, ".ms-zone")) {
                text(&place, zone);
            }
            if let Some(value) = first(&row, ".ms-value") {
                text(&value, figure);
            }
        }
    });

    // The template holds one element.
    let overlay = copy_of("template[data-overlay]")
        .and_then(|held| held.dyn_into::<DocumentFragment>().ok())
        .and_then(|held| held.first_element_child());
    let Some(overlay) = overlay else { return };
    controls::switch(".ms-overlay-toggle [role='switch']", move |on| {
        let _ = if on { rows.replace_with_with_node_1(&overlay) } else { overlay.replace_with_with_node_1(&rows) };
    });
}

fn room() {
    let Some(stage) = one("[data-stage]") else { return };
    let stage_of = turntable::mount(stage);
    let picks = Rc::new(all(".ms-pick"));
    for pick in picks.iter() {
        let (this, picks, stage_of) = (pick.clone(), picks.clone(), stage_of.clone());
        on(pick, "click", move |_| {
            if attr(&this, "aria-checked") == "true" {
                return;
            }
            for other in picks.iter() {
                let is = *other == this;
                set_attr(other, "aria-checked", Some(if is { "true" } else { "false" }));
                if let Some(tick) = first(other, ".ms-pick-tick") {
                    text(&tick, if is { "■" } else { "□" });
                }
            }
            let slug = attr(&this, "data-slug");
            if let (Some(block), Some(said)) = (one(".ms-block"), copy_of(&format!("template[data-block='{slug}']"))) {
                block.set_text_content(None);
                let _ = block.append_child(&said);
            }
            stage_of.show(&this);
        });
    }
}
