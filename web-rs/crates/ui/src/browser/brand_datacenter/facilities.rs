//! The plan sheets: put in another order with each gliding to its place, and drawn in as they are first reached.

use wasm_bindgen::JsCast;
use web_sys::Element;

use super::{all, find, listen, set_attr, viewport_height, watch};
use crate::browser::motion::{Play, animate, motion_still};
use crate::calc::brand_datacenter::CAMPUSES;

pub fn attach(root: &Element) {
    let Some(list) = find::<Element>(root, ".fs-grid") else { return };
    let sheets: Vec<Element> = all(&list, ".fs-sheet");
    if !motion_still() {
        let below: Vec<Element> =
            sheets.iter().filter(|s| s.get_bounding_client_rect().top() >= viewport_height()).cloned().collect();
        for sheet in &below {
            set_attr(sheet, "data-draw", Some("armed"));
        }
        watch(&below, "0px 0px -10% 0px", 0.0, |sheet, showing, observer| {
            if showing {
                set_attr(&sheet, "data-draw", Some("in"));
                observer.unobserve(&sheet);
            }
        });
    }

    let buttons: Vec<Element> = all(root, ".fs-sort");
    for button in &buttons {
        let (pressed, buttons, list, mut sheets) = (button.clone(), buttons.clone(), list.clone(), sheets.clone());
        listen(button, "click", false, move |_| {
            let Some(key) = pressed.get_attribute("data-sort") else { return };
            for other in &buttons {
                set_attr(other, "aria-pressed", Some(if *other == pressed { "true" } else { "false" }));
            }
            let value = |sheet: &Element| {
                let value =
                    sheet.get_attribute(&format!("data-{key}")).and_then(|v| v.parse::<f64>().ok()).unwrap_or_default();
                // The largest and the fullest first.
                if key == "size" || key == "committed" { -value } else { value }
            };
            let place = |sheet: &Element| CAMPUSES.iter().position(|c| c.id == sheet.id());
            sheets.sort_by(|a, b| value(a).total_cmp(&value(b)).then(place(a).cmp(&place(b))));
            let before: Vec<_> = sheets.iter().map(|s| s.get_bounding_client_rect()).collect();
            for sheet in &sheets {
                let _ = list.append_child(sheet);
            }
            if motion_still() {
                return;
            }
            for (sheet, was) in sheets.iter().zip(before) {
                let now = sheet.get_bounding_client_rect();
                if was.left() != now.left() || was.top() != now.top() {
                    let from = format!("translate({}px, {}px)", was.left() - now.left(), was.top() - now.top());
                    let play = Play { ms: 240.0, easing: "cubic-bezier(0.2, 0, 0, 1)", ..Play::default() };
                    let _ = animate(sheet.unchecked_ref(), &[&[("transform", &from)], &[("transform", "none")]], play);
                }
            }
        });
    }
}
