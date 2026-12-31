//! The campus's hall turns by dragging, by the arrow keys and by its three buttons.

use std::cell::Cell;
use std::fmt::Write;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, PointerEvent};

use super::{all, find, fixed, listen};
use crate::calc::brand_datacenter::{Campus, HOME_PITCH, HOME_YAW, campus, model, wireframe};

const STEP: f64 = std::f64::consts::PI * 15.0 / 180.0;

fn points(of: &[(f64, f64)]) -> String {
    of.iter().map(|&(x, y)| [fixed(x, 1), fixed(y, 1)].join(",")).collect::<Vec<_>>().join(" ")
}

fn draw(svg: &Element, c: &Campus, yaw: f64, pitch: f64) {
    let wf = wireframe(&c.hall, yaw, pitch, 4, 4);
    let lines = model(c, &wf);
    let mut out = String::new();
    for wire in &wf.wires {
        let _ = write!(
            out,
            "<polyline points=\"{}\" fill=\"none\" class=\"cm-wire\" stroke-opacity=\"{}\"></polyline>",
            points(&wire.points),
            fixed(0.35 + 0.5 * wire.depth, 2),
        );
    }
    for [a, b, end] in &lines.racks {
        for (class, from, to) in [("cm-rack-dim", b, end), ("cm-rack-lit", a, b)] {
            let _ = write!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" class=\"{class}\"></line>",
                fixed(from.0, 2),
                fixed(from.1, 2),
                fixed(to.0, 2),
                fixed(to.1, 2),
            );
        }
    }
    for fibre in &lines.fibres {
        let _ = write!(out, "<polyline points=\"{}\" fill=\"none\" class=\"cm-fibre\"></polyline>", points(fibre));
    }
    let view = lines.view.map(|v| fixed(v, 1)).join(" ");
    let _ = svg.set_attribute("viewBox", &view);
    svg.set_inner_html(&out);
}

pub fn attach(root: &Element) {
    let Some(stage) = find::<Element>(root, ".cm-stage") else { return };
    let Some(svg) = find::<Element>(&stage, ".cm-svg") else { return };
    let Some(c) = stage.get_attribute("data-campus").and_then(|id| campus(&id)) else { return };
    let view = Rc::new(Cell::new((HOME_YAW, HOME_PITCH)));
    let apply = {
        let view = view.clone();
        Rc::new(move |yaw: f64, pitch: f64| {
            let pitch = pitch.clamp(0.08, 1.2);
            view.set((yaw, pitch));
            draw(&svg, c, yaw, pitch);
        })
    };
    // Where a drag began: the pointer and the view.
    let drag = Rc::new(Cell::new(None::<(i32, i32, f64, f64)>));
    let (from, at, target) = (drag.clone(), view.clone(), stage.clone());
    listen(&stage, "pointerdown", false, move |event| {
        let Some(e) = event.dyn_ref::<PointerEvent>() else { return };
        let (yaw, pitch) = at.get();
        from.set(Some((e.client_x(), e.client_y(), yaw, pitch)));
        let _ = target.set_pointer_capture(e.pointer_id());
    });
    let (from, turn) = (drag.clone(), apply.clone());
    listen(&stage, "pointermove", false, move |event| {
        let Some(e) = event.dyn_ref::<PointerEvent>() else { return };
        let Some((x, y, yaw, pitch)) = from.get() else { return };
        turn(yaw + f64::from(e.client_x() - x) * 0.008, pitch + f64::from(e.client_y() - y) * 0.005);
    });
    for end in ["pointerup", "pointercancel"] {
        let drag = drag.clone();
        listen(&stage, end, false, move |_| drag.set(None));
    }
    let home = apply.clone();
    listen(&stage, "dblclick", false, move |_| home(HOME_YAW, HOME_PITCH));
    let (at, turn) = (view.clone(), apply.clone());
    listen(&stage, "keydown", false, move |event| {
        let Some(e) = event.dyn_ref::<KeyboardEvent>() else { return };
        let (yaw, pitch) = at.get();
        match e.key().as_str() {
            "ArrowLeft" => turn(yaw - STEP, pitch),
            "ArrowRight" => turn(yaw + STEP, pitch),
            "ArrowUp" => turn(yaw, pitch + STEP / 2.0),
            "ArrowDown" => turn(yaw, pitch - STEP / 2.0),
            "Home" => turn(HOME_YAW, HOME_PITCH),
            _ => return,
        }
        e.prevent_default();
    });
    for button in all::<Element>(root, ".cm-btn") {
        let (at, turn) = (view.clone(), apply.clone());
        let way = button.get_attribute("data-turn").unwrap_or_default();
        listen(&button, "click", false, move |_| {
            let (yaw, pitch) = at.get();
            match way.as_str() {
                "left" => turn(yaw - STEP, pitch),
                "right" => turn(yaw + STEP, pitch),
                _ => turn(HOME_YAW, HOME_PITCH),
            }
        });
    }
}
