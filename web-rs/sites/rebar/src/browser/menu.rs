//! What moves and is chosen on `/rebar-rutabaga/menu` (`MenuPage.tsx`, `Plate.tsx`, `useLiveLoop.ts`): the motion
//! tier, the boards that lean with the scroll, a course lit in all three places, the plate's sorts and vernier, and
//! the strokes that boil.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use brand::{all, document, every, frame, html, observe, on, one, passive, set_attr, still, window, within};
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlInputElement, MutationObserver, MutationObserverInit};

use crate::organic::{Blob, Wobble, blob_path, wobble_line};

/// `still`, `lite` (a weak device or Data Saver: `lib/low-end.ts`) or `full`.
pub(super) fn tier() -> &'static str {
    if still() {
        "still"
    } else if low_end() {
        "lite"
    } else {
        "full"
    }
}

fn property(of: &JsValue, name: &str) -> JsValue {
    js_sys::Reflect::get(of, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

fn low_end() -> bool {
    let navigator = property(&window(), "navigator");
    let connection = property(&navigator, "connection");
    if connection.is_object() {
        if property(&connection, "saveData").as_bool() == Some(true) {
            return true;
        }
        if matches!(property(&connection, "effectiveType").as_string().as_deref(), Some("2g" | "slow-2g")) {
            return true;
        }
    }
    let soft = window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|store| store.get_item("rmh-soft-render").ok().flatten())
        .and_then(|at| at.parse::<f64>().ok())
        .is_some_and(|at| at > 0.0 && js_sys::Date::now() - at < 12.0 * 3_600_000.0);
    let under = |name: &str, limit: f64| property(&navigator, name).as_f64().is_some_and(|n| n > 0.0 && n < limit);
    soft || under("deviceMemory", 4.0) || under("hardwareConcurrency", 3.0)
}

/// Calls `changed` with the tier now and again whenever the motion setting changes.
pub(super) fn tiers(mut changed: impl FnMut(&'static str) + 'static) {
    changed(tier());
    let run = Closure::<dyn FnMut()>::new(move || changed(tier()));
    let Ok(observer) = MutationObserver::new(run.as_ref().unchecked_ref()) else { return };
    let options = MutationObserverInit::new();
    options.set_attributes(true);
    options.set_attribute_filter(&js_sys::Array::of1(&JsValue::from_str("data-jelly-motion")));
    let _ = observer.observe_with_options(&html(), &options);
    run.forget();
}

/// Whether `element` is on screen (or within 120px of it), kept current.
pub(super) fn seen(element: &Element) -> Rc<Cell<bool>> {
    let flag = Rc::new(Cell::new(false));
    let set = flag.clone();
    observe(std::slice::from_ref(element), "120px", move |_, on_screen| set.set(on_screen));
    flag
}

fn number(element: &Element, name: &str) -> f64 {
    element.get_attribute(name).and_then(|v| v.parse().ok()).unwrap_or_default()
}

const PX: f64 = 3.78;

fn line(seed: u32, x1: f64, y1: f64, x2: f64, y2: f64, amp: f64, step: Option<f64>, t: f64) -> String {
    wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step, t })
}

/// The ground line and the ruler's line, at a phase of the boil.
fn ground_line(t: f64) -> String {
    line(57, 18.0, 340.0, 910.0, 340.0, 1.6, Some(8.0), t)
}

fn ruler_line(t: f64) -> String {
    let end = 28.0 + 230.0 * PX;
    line(91, 24.0, 346.0, end + 4.0, 346.0, 2.2, Some(9.0), t)
}

/// Redraws the ground, the ruler and each sphere's skin at a phase.
fn boil(discs: &[Element], phase: f64) {
    if let Some(ground) = one(".rp-plate-svg > path") {
        set_attr(&ground, "d", Some(&ground_line(phase * 1.3)));
    }
    if let Some(ruler) = one(".rp-ruler > path") {
        set_attr(&ruler, "d", Some(&ruler_line(phase)));
    }
    for disc in discs {
        let (no, mm) = (number(disc, "data-no") as u32, number(disc, "data-mm"));
        let seed = no * 101;
        let d = blob_path(Blob {
            seed,
            cx: 0.0,
            cy: 0.0,
            r: mm * PX / 2.0,
            points: 96,
            roughness: 0.085,
            spikes: 0.018,
            aspect: 0.94 + f64::from(seed % 7) * 0.02,
            t: phase * 1.7,
        });
        for skin in within(disc, ".rp-disc-skin") {
            set_attr(&skin, "d", Some(&d));
        }
    }
}

struct Menu {
    hot: RefCell<Option<String>>,
    near: RefCell<HashSet<String>>,
    discs: Vec<Element>,
    labels: Vec<Element>,
    rows: Vec<(Element, String, String)>,
}

/// The course a link leads to.
fn course_of(link: &Element) -> String {
    link.get_attribute("href").and_then(|h| h.rsplit('/').next().map(str::to_owned)).unwrap_or_default()
}

impl Menu {
    fn light(&self, id: Option<String>) {
        *self.hot.borrow_mut() = id;
        self.paint();
    }

    fn paint(&self) {
        let hot = self.hot.borrow();
        let hot = hot.as_deref();
        let near = self.near.borrow();
        let said = |lit: bool| Some(if lit { "true" } else { "false" });
        for disc in &self.discs {
            let id = course_of(disc);
            set_attr(disc, "data-hot", said(hot == Some(&id) || near.contains(&id)));
        }
        for label in &self.labels {
            set_attr(label, "data-hot", said(label.get_attribute("data-specimen").as_deref() == hot));
        }
        for (row, id, style) in &self.rows {
            let lit = hot == Some(id);
            if row.get_attribute("data-hot").as_deref() == said(lit) {
                continue;
            }
            set_attr(row, "data-hot", said(lit));
            let mut style = style.clone();
            // the strip's fill, the first in its drawing, turns magenta
            const FILL: &str = "fill%3D'%23";
            if lit && let Some(at) = style.find(FILL) {
                let from = at + FILL.len();
                style.replace_range(from..from + 6, "c8106a");
            }
            set_attr(row, "style", Some(&style));
        }
    }
}

/// Entering and focusing `element` lights a course; leaving puts it out.
fn lights(menu: &Rc<Menu>, element: &Element, id: &str, events: (&str, &str)) {
    let (state, lit) = (menu.clone(), id.to_owned());
    on(element, events.0, move |_| state.light(Some(lit.clone())));
    let state = menu.clone();
    on(element, events.1, move |_| state.light(None));
}

const HOVER: (&str, &str) = ("mouseenter", "mouseleave");
const FOCUS: (&str, &str) = ("focus", "blur");

/// The temperature axis, drawn only while the plate is sorted by temperature.
fn temp_axis() -> Option<Element> {
    let doc = document();
    let make = |name: &str, attrs: &[(&str, &str)]| {
        let element = doc.create_element_ns(Some("http://www.w3.org/2000/svg"), name).ok()?;
        for (key, value) in attrs {
            set_attr(&element, key, Some(value));
        }
        Some(element)
    };
    let axis = make("g", &[("class", "rp-temp-axis"), ("fill", "currentColor"), ("aria-hidden", "true")])?;
    for c in (0..=70_u32).step_by(10) {
        let y = 340.0 - 8.0 - f64::from(c) * 3.9;
        let group = make("g", &[])?;
        let d = line(600 + c, 28.0, y, 928.0 - 28.0 - 52.0, y, 2.5, Some(10.0), 0.0);
        let stroke = make(
            "path",
            &[
                ("d", &d),
                ("stroke", "currentColor"),
                ("stroke-width", "1"),
                ("fill", "none"),
                ("stroke-dasharray", "3 6"),
                ("opacity", ".55"),
            ],
        )?;
        let text =
            make("text", &[("x", "900"), ("y", &(y + 4.0).to_string()), ("text-anchor", "end"), ("font-size", "12")])?;
        text.set_text_content(Some(&format!("{c} °C")));
        let _ = group.append_child(&stroke);
        let _ = group.append_child(&text);
        let _ = axis.append_child(&group);
    }
    Some(axis)
}

fn sorts(discs: Vec<Element>) {
    let buttons = all(".rp-sort-btn");
    let axis: Rc<RefCell<Option<Element>>> = Rc::default();
    for (mode, button) in buttons.iter().enumerate() {
        let (buttons, discs, axis) = (buttons.clone(), discs.clone(), axis.clone());
        on(button, "click", move |_| {
            for (i, other) in buttons.iter().enumerate() {
                set_attr(other, "aria-pressed", Some(if i == mode { "true" } else { "false" }));
                for mark in within(other, ".rp-sort-mark") {
                    mark.set_text_content(Some(if i == mode { "■" } else { "□" }));
                }
            }
            if let Some(clip) = one(".rp-plate-clip") {
                set_attr(&clip, "style", Some(if mode == 2 { "--clip:448px" } else { "--clip:306px" }));
            }
            if let Some(old) = axis.borrow_mut().take() {
                old.remove();
            }
            if mode == 2
                && let (Some(svg), Some(drawn)) = (one(".rp-plate-svg"), temp_axis())
            {
                let _ = svg.insert_before(&drawn, svg.first_child().as_ref());
                *axis.borrow_mut() = Some(drawn);
            }
            let place = ["data-order", "data-diameter", "data-temp"][mode.min(2)];
            for disc in &discs {
                let wait = (number(disc, "data-no") as u32).saturating_sub(1) * 30;
                for g in within(disc, ".rp-disc-g") {
                    let at = g.get_attribute(place).unwrap_or_default();
                    let Some((x, y)) = at.split_once(' ') else { continue };
                    let style = format!("transform:translate({x}px, {y}px);transition-delay:{wait}ms");
                    set_attr(&g, "style", Some(&style));
                }
            }
        });
    }
}

/// Opens the calliper where the slider stands and names the courses within a millimetre of it.
fn measure(menu: &Menu, input: &HtmlInputElement) {
    let mm: i32 = input.value().parse().unwrap_or(26);
    let jaw = f64::from(mm) * PX;
    let mut near: Vec<&Element> = menu.discs.iter().filter(|d| (number(d, "data-mm") as i32 - mm).abs() <= 1).collect();
    near.sort_by_key(|d| number(d, "data-no") as u32);
    *menu.near.borrow_mut() = near.iter().map(|d| course_of(d)).collect();
    if let Some(out) = one(".rp-vernier-out") {
        let names: Vec<String> = near.iter().filter_map(|d| d.get_attribute("data-name")).collect();
        let template = out.get_attribute(if near.is_empty() { "data-none" } else { "data-near" }).unwrap_or_default();
        out.set_text_content(Some(
            &template.replace("{{mm}}", &mm.to_string()).replace("{{names}}", &names.join("; ")),
        ));
    }
    if let Some(path) = one(".rp-calliper > path") {
        let d = [
            line(21, 0.0, 0.0, 0.0, 26.0, 1.2, None, 0.0),
            line(22, jaw, 0.0, jaw, 26.0, 1.2, None, 0.0),
            line(23, 0.0, 13.0, jaw.max(2.0), 13.0, 1.6, None, 0.0),
        ]
        .concat();
        set_attr(&path, "d", Some(&d));
    }
    if let Some(text) = one(".rp-calliper > text") {
        set_attr(&text, "x", Some(&(jaw + 8.0).to_string()));
        text.set_text_content(Some(&format!("{mm} mm")));
    }
    menu.paint();
}

/// Scroll speed leans the three specimen boards, and they spring back when the scroll stops.
fn lean(on_screen: Rc<Cell<bool>>) {
    struct Lean {
        running: Cell<bool>,
        until: Cell<f64>,
        last: Cell<f64>,
        last_y: Cell<Option<f64>>,
        lean: Cell<f64>,
    }
    fn tick(state: Rc<Lean>, now: f64) {
        let boards = all(".rm-boards > .rm-board");
        let seconds = now / 1000.0;
        let dt = if state.last.get() == 0.0 { 0.0 } else { (seconds - state.last.get()).min(0.1) };
        state.last.set(seconds);
        let y = window().scroll_y().unwrap_or_default();
        let speed = match state.last_y.get() {
            Some(last) if dt != 0.0 => (y - last) / dt,
            _ => 0.0,
        };
        state.last_y.set(Some(y));
        let target = (speed / 260.0).clamp(-6.0, 6.0);
        let next = state.lean.get() + (target - state.lean.get()) * (dt * 6.0).min(1.0);
        let settling = !((next - state.lean.get()).abs() < 0.005 && next.abs() < 0.01);
        if settling && !still() {
            state.lean.set(next);
            for board in &boards {
                set_attr(board, "style", Some(&format!("transform:skewY({next:.2}deg)")));
            }
        }
        if !still() && (settling || js_sys::Date::now() < state.until.get()) {
            frame(move |now| tick(state, now));
        } else {
            state.running.set(false);
            state.last.set(0.0);
        }
    }
    let state = Rc::new(Lean {
        running: Cell::new(false),
        until: Cell::new(0.0),
        last: Cell::new(0.0),
        last_y: Cell::new(None),
        lean: Cell::new(0.0),
    });
    passive(&window(), "scroll", move |_| {
        if tier() != "full" || !on_screen.get() {
            return;
        }
        state.until.set(js_sys::Date::now() + 160.0);
        if !state.running.replace(true) {
            let state = state.clone();
            frame(move |now| tick(state, now));
        }
    });
}

pub fn attach() {
    let Some(page) = one(".rp-p-menu") else { return };
    let menu = Rc::new(Menu {
        hot: RefCell::new(None),
        near: RefCell::default(),
        discs: all("a.rp-disc"),
        labels: all(".rm-label"),
        rows: all(".rm-table tbody tr")
            .into_iter()
            .map(|row| {
                let id = within(&row, "a").first().map(course_of).unwrap_or_default();
                let style = row.get_attribute("style").unwrap_or_default();
                (row, id, style)
            })
            .collect(),
    });

    for disc in &menu.discs {
        let id = course_of(disc);
        lights(&menu, disc, &id, HOVER);
        lights(&menu, disc, &id, FOCUS);
    }
    for label in &menu.labels {
        let id = label.get_attribute("data-specimen").unwrap_or_default();
        lights(&menu, label, &id, HOVER);
        for link in within(label, ".rm-label-name a") {
            lights(&menu, &link, &id, FOCUS);
        }
    }
    for (row, id, _) in &menu.rows {
        lights(&menu, row, id, HOVER);
        for link in within(row, "a") {
            lights(&menu, &link, id, FOCUS);
        }
    }

    sorts(menu.discs.clone());
    if let Some(input) = one(".rp-vernier input").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
        // a browser may bring the slider back where it was left
        measure(&menu, &input);
        let (state, target) = (menu.clone(), input.clone());
        on(&input, "input", move |_| measure(&state, &target));
    }

    let discs = menu.discs.clone();
    tiers(move |tier| {
        set_attr(&page, "data-tier", Some(tier));
        if tier == "still" {
            for board in all(".rm-boards > .rm-board") {
                set_attr(&board, "style", None);
            }
            boil(&discs, 0.0);
        }
    });
    if let Some(boards) = one(".rm-boards") {
        lean(seen(&boards));
    }
    if let Some(plate) = one(".rp-plate") {
        // a hand-drawn boil is drawn on threes: about 12 new drawings a second
        let (on_screen, discs) = (seen(&plate), menu.discs.clone());
        let mut step = 0_u32;
        every(83, move || {
            if on_screen.get() && !document().hidden() && tier() == "full" {
                step = step.wrapping_add(1);
                boil(&discs, f64::from(step) / 12.0 * 0.35);
            }
        });
    }
}
