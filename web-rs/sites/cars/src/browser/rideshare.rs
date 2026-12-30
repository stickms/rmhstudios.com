//! The kerb meter and the bays (`RidesharePage.tsx`).

use std::cell::Cell;
use std::rc::Rc;

use brand::{all, on, one};
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;

use super::{attr, controls, copy_of, fill, first, language, text};
use crate::data::{self, BODIES};

pub fn start() {
    let bays = Rc::new(all(".rk-bay"));
    let chosen = Rc::new(Cell::new(0usize));
    let pick = {
        let (bays, chosen) = (bays.clone(), chosen.clone());
        move |to: usize| {
            if chosen.replace(to) == to {
                return;
            }
            for (i, bay) in bays.iter().enumerate() {
                let _ = bay.set_attribute("data-on", if i == to { "yes" } else { "no" });
                if let Some(mark) = first(bay, ".rk-bay-pick") {
                    text(&mark, if i == to { "▲" } else { "" });
                }
            }
            let slug = BODIES.get(to).map_or("", |body| body.slug);
            if let (Some(detail), Some(said)) = (one(".rk-detail"), copy_of(&format!("template[data-detail='{slug}']")))
            {
                detail.set_text_content(None);
                let _ = detail.append_child(&said);
            }
        }
    };
    for (i, bay) in bays.iter().enumerate() {
        let Some(radio) = first(bay, "input").and_then(|radio| radio.dyn_into::<HtmlInputElement>().ok()) else {
            continue;
        };
        on(&radio, "change", {
            let pick = pick.clone();
            move |_| pick(i)
        });
        // The browser may have put back what was picked before.
        if radio.checked() {
            pick(i);
        }
    }

    controls::slider("rk-km", move |km| {
        let language = language();
        if let Some(output) = one(".rk-meter-km") {
            let km = data::number(&language, f64::from(km));
            text(&output, &fill(&attr(&output, "data-words"), &[("km", &km)]));
        }
        let seconds = data::round(f64::from(km) / data::RANK_KMH * 3600.0);
        for (bay, body) in bays.iter().zip(&BODIES) {
            if let Some(fare) = first(bay, ".rk-bay-fare") {
                text(&fare, &data::usd(data::fare(f64::from(km) * 1000.0, seconds, body.multiplier)));
            }
        }
    });
}
