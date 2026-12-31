//! The thermal camera: choosing a cooling design, and reading a rack by pointer or keys.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent};

use super::{all, find, fixed, focus, listen, pressed, set_attr};
use crate::browser::motion::media;
use crate::calc::brand_datacenter::{
    HALL_RACKS, HALL_ROWS, hall_summary, hottest, inlet, iron_fraction, iron_rgb, percent, rack_kw, thermal_band,
};

const BANDS: [&str; 4] = ["cool", "warm", "hot", "over"];

#[derive(Clone, Copy)]
struct State {
    mode: usize,
    spot: Option<(usize, usize)>,
    focus: (usize, usize),
}

fn rack(cell: &Element) -> Option<(usize, usize)> {
    Some((cell.get_attribute("data-r")?.parse().ok()?, cell.get_attribute("data-c")?.parse().ok()?))
}

fn text(within: &Element, selector: &str, words: &str) {
    if let Some(element) = find::<Element>(within, selector) {
        element.set_text_content(Some(words));
    }
}

fn filled(within: &Element, selector: &str, vars: &[(&str, String)]) {
    if let Some(element) = find::<Element>(within, selector) {
        let mut words = element.get_attribute("data-words").unwrap_or_default();
        for (name, value) in vars {
            words = words.replace(name, value);
        }
        element.set_text_content(Some(&words));
    }
}

fn paint(camera: &Element, cells: &[Element], state: State) {
    let at = state.spot.unwrap_or_else(|| hottest(state.mode));
    let words = find::<Element>(camera, ".co-grid").and_then(|g| g.get_attribute("data-cell")).unwrap_or_default();
    for cell in cells {
        let Some((r, c)) = rack(cell) else { continue };
        let temp = inlet(state.mode, r, c);
        let kw = rack_kw(r, c);
        let mut class = ["co-cell is-", BANDS[thermal_band(temp)]].concat();
        if kw >= 40 {
            class.push_str(" is-dense");
        }
        if at == (r, c) {
            class.push_str(" is-spot");
        }
        set_attr(cell, "class", Some(&class));
        set_attr(cell, "tabindex", Some(if state.focus == (r, c) { "0" } else { "-1" }));
        let [red, green, blue] = iron_rgb(temp);
        set_attr(cell, "style", Some(&format!("--r:{r};--c:{c};--iron:rgb({red} {green} {blue})")));
        let shown = fixed(temp, 1);
        let label = words
            .replace("%r%", &(r + 1).to_string())
            .replace("%c%", &(c + 1).to_string())
            .replace("%temp%", &shown)
            .replace("%kw%", &kw.to_string());
        set_attr(cell, "aria-label", Some(&label));
        text(cell, ".co-fig", &shown);
    }
    let spot = inlet(state.mode, at.0, at.1);
    let (max, inside) = hall_summary(state.mode);
    let figures: Vec<Element> = all(camera, ".co-read dd");
    for (figure, words) in figures.iter().zip([[fixed(max, 1), " °C".into()].concat(), format!("{}%", percent(inside))])
    {
        figure.set_text_content(Some(&words));
    }
    if let Some(tick) = find::<Element>(camera, ".co-tick") {
        let at = crate::browser::dom::number(iron_fraction(spot) * 100.0);
        set_attr(&tick, "style", Some(&format!("inset-inline-start:{at}%")));
    }
    filled(camera, ".co-spot-id", &[("%r%", (at.0 + 1).to_string()), ("%c%", (at.1 + 1).to_string())]);
    text(camera, ".co-spot-t", &[fixed(spot, 1), " °C".into()].concat());
    filled(camera, ".co-spot-kw", &[("%kw%", rack_kw(at.0, at.1).to_string())]);
    if let Some(band) = find::<Element>(camera, ".co-spot-band") {
        let bands = band.get_attribute("data-bands").unwrap_or_default();
        band.set_text_content(bands.split('|').nth(thermal_band(spot)));
    }
    for button in all::<Element>(camera, ".co-mode") {
        let chosen = button.get_attribute("data-mode").and_then(|m| m.parse().ok()) == Some(state.mode);
        set_attr(&button, "aria-pressed", Some(if chosen { "true" } else { "false" }));
        if chosen {
            text(camera, ".co-desc", &button.get_attribute("data-desc").unwrap_or_default());
        }
    }
}

pub fn attach(root: &Element) {
    let Some(camera) = find::<Element>(root, ".co-cam") else { return };
    let Some(grid) = find::<Element>(&camera, ".co-grid") else { return };
    let cells: Rc<Vec<Element>> = Rc::new(all(&grid, ".co-cell"));
    let state = Rc::new(Cell::new(State { mode: 0, spot: None, focus: (2, 0) }));
    let change = {
        let (camera, cells, state) = (camera.clone(), cells.clone(), state.clone());
        Rc::new(move |edit: &dyn Fn(&mut State)| {
            let mut next = state.get();
            edit(&mut next);
            state.set(next);
            paint(&camera, &cells, next);
        })
    };
    for button in all::<Element>(&camera, ".co-mode") {
        let Some(mode) = button.get_attribute("data-mode").and_then(|m| m.parse::<usize>().ok()) else { continue };
        let change = change.clone();
        listen(&button, "click", false, move |_| change(&|s| s.mode = mode));
    }
    let over = change.clone();
    listen(&grid, "pointerover", false, move |event| {
        if let Some(at) = pressed(&event, ".co-cell").and_then(|c| rack(&c)) {
            over(&|s| s.spot = Some(at));
        }
    });
    let left = change.clone();
    listen(&grid, "pointerleave", false, move |_| left(&|s| s.spot = None));
    let focused = change.clone();
    listen(&grid, "focusin", false, move |event| {
        if let Some(at) = pressed(&event, ".co-cell").and_then(|c| rack(&c)) {
            focused(&|s| {
                s.focus = at;
                s.spot = Some(at);
            });
        }
    });
    let blurred = change.clone();
    listen(&grid, "focusout", false, move |_| blurred(&|s| s.spot = None));
    listen(&grid, "keydown", false, move |event| {
        let Some(e) = event.dyn_ref::<KeyboardEvent>() else { return };
        // Below 700px the hall is transposed: the screen's horizontal axis is the row.
        let tall = media("(max-width: 700px)");
        let (mut r, mut c) = state.get().focus;
        let mut step = |horizontal: bool, to: &dyn Fn(usize, usize) -> usize| {
            if horizontal == tall {
                r = to(r, HALL_ROWS - 1);
            } else {
                c = to(c, HALL_RACKS - 1);
            }
        };
        match e.key().as_str() {
            "ArrowRight" => step(true, &|v, max| (v + 1).min(max)),
            "ArrowLeft" => step(true, &|v, _| v.saturating_sub(1)),
            "ArrowDown" => step(false, &|v, max| (v + 1).min(max)),
            "ArrowUp" => step(false, &|v, _| v.saturating_sub(1)),
            "Home" => step(true, &|_, _| 0),
            "End" => step(true, &|_, max| max),
            _ => return,
        }
        e.prevent_default();
        change(&|s| {
            s.focus = (r, c);
            s.spot = Some((r, c));
        });
        if let Some(cell) = cells.iter().find(|cell| rack(cell) == Some((r, c))) {
            focus(cell);
        }
    });
}
