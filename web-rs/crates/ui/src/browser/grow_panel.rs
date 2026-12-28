//! A round trigger that grows into its panel as one shape (`components/ui/grow-panel.ts`; the maths is `pure::grow`).
//! The panel stands over the trigger. `[data-grow='shape']` is the surface, which starts as the trigger's circle,
//! `[data-grow='body']` the content, cut to the same outline, and each `[data-grow='row']` fades in where it stands. It
//! runs for about half a second on one small box and nothing runs once it has settled. Under Still the panel is simply
//! there.

use js_sys::{Array, Function, Object, Reflect};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Animation, Element};

use super::motion::{TEMPO, motion_still};
use crate::calc::grow::{Grown, Shape, grown_at, outline};

const OPEN_MS: f64 = 800.0;
const CLOSE_MS: f64 = 560.0;
const STEPS: u32 = 40;

/// How long the close takes on screen: what the menu holds the panel for.
pub const CLOSE_HOLD_MS: f64 = CLOSE_MS * TEMPO;

/// One mounted panel's shape. `play` goes to open or closed from wherever it is.
pub struct Growth {
    pub panel: Element,
    pub shape: Shape,
    from: Grown,
    to: Grown,
    playing: Vec<Animation>,
}

impl Growth {
    pub fn new(panel: Element, shape: Shape) -> Self {
        Self { panel, shape, from: Grown::default(), to: Grown::default(), playing: Vec::new() }
    }

    fn part(&self, selector: &str) -> Vec<Element> {
        let Ok(found) = self.panel.query_selector_all(selector) else { return Vec::new() };
        (0..found.length()).filter_map(|i| found.item(i)).map(JsCast::unchecked_into).collect()
    }

    fn now(&self) -> Grown {
        let Some(first) = self.playing.first() else { return self.to };
        // `currentTime` over the duration it was started with.
        let Some(time) = first.current_time() else { return self.to };
        let ms = if self.to.w > self.from.w { OPEN_MS } else { CLOSE_MS } * TEMPO;
        grown_at(self.from, self.to, time / ms)
    }

    pub fn play(&mut self, open: bool) {
        let shape = self.part("[data-grow='shape']");
        let body = self.part("[data-grow='body']");
        let (Some(shape), Some(body)) = (shape.first(), body.first()) else { return };
        if motion_still() {
            return;
        }
        let rows = self.part("[data-grow='row']");
        let seen: Vec<String> = rows
            .iter()
            .map(|row| {
                if self.playing.is_empty() {
                    return "0".to_owned();
                }
                let style = window().get_computed_style(row).ok().flatten();
                style.and_then(|s| s.get_property_value("opacity").ok()).unwrap_or_default()
            })
            .collect();
        self.from = self.now();
        self.to = if open { Grown { w: 1.0, h: 1.0 } } else { Grown::default() };
        self.stop();

        let ms = if open { OPEN_MS } else { CLOSE_MS } * TEMPO;
        let boxes = Array::new();
        let clips = Array::new();
        for step in 0..=STEPS {
            let at = grown_at(self.from, self.to, f64::from(step) / f64::from(STEPS));
            let (inset, round) = outline(at, self.shape);
            clips.push(&object(&[("clipPath", &["inset(", &inset, " round ", &round, ")"].concat())]));
            boxes.push(&object(&[("inset", &inset), ("borderRadius", &round)]));
        }
        // The circle is drawn on the page's ground and the panel is a raised sheet: one becomes the other on the way.
        let flat = [("backgroundColor", "var(--site-bg)"), ("boxShadow", "0 0 0 transparent")];
        let sheet = [("backgroundColor", "var(--lq-sheet)"), ("boxShadow", "var(--site-depth-lift)")];
        let (from, to) = if open { (flat, sheet) } else { (sheet, flat) };
        let paint = Array::of2(&object(&from), &object(&to));
        self.playing = vec![
            start(shape, &boxes, ms, 0.0, "linear"),
            start(body, &clips, ms, 0.0, "linear"),
            start(shape, &paint, ms, 0.0, "ease-out"),
        ];
        for (i, (row, seen)) in rows.iter().zip(&seen).enumerate() {
            let frames =
                Array::of2(&object(&[("opacity", seen)]), &object(&[("opacity", if open { "1" } else { "0" })]));
            self.playing.push(if open {
                let delay = (230.0 + i as f64 * 35.0) * TEMPO;
                start(row, &frames, 340.0 * TEMPO, delay, "cubic-bezier(0.2, 0.8, 0.2, 1)")
            } else {
                start(row, &frames, 170.0 * TEMPO, 0.0, "ease-out")
            });
        }
    }

    /// Lets go of the panel, which is then as the stylesheet has it.
    pub fn stop(&mut self) {
        for movement in self.playing.drain(..) {
            movement.cancel();
        }
    }
}

fn object(properties: &[(&str, &str)]) -> JsValue {
    let object = Object::new();
    for (name, value) in properties {
        // A plain object takes any property.
        let _ = Reflect::set(&object, &(*name).into(), &(*value).into());
    }
    object.into()
}

/// `element.animate()` with its frames ready made (`motion::animate` builds only lists of pairs known up front).
fn start(element: &Element, frames: &Array, ms: f64, delay: f64, easing: &str) -> Animation {
    let options = object(&[("fill", "both"), ("easing", easing)]);
    let _ = Reflect::set(&options, &"duration".into(), &ms.into());
    let _ = Reflect::set(&options, &"delay".into(), &delay.into());
    // web-sys does not have `animate` yet. Every browser the site supports does.
    let animate = Reflect::get(element, &"animate".into()).expect("a property to read").unchecked_into::<Function>();
    animate.call2(element, frames, &options).expect("frames and options the browser accepts").unchecked_into()
}
