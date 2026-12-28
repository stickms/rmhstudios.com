//! Motion started from script: whether there may be any, how fast the site moves, and playing keyframes on an element.

use js_sys::{Array, Function, Object, Reflect};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Animation, Element};

/// The site's one motion speed (`lib/tempo.ts`): a script-driven length in ms is multiplied by it.
pub const TEMPO: f64 = 0.6;

/// The reader chose Still (`lib/core/motion-still.ts`).
pub fn motion_still() -> bool {
    document()
        .document_element()
        .is_some_and(|html| html.get_attribute("data-jelly-motion").as_deref() == Some("still"))
}

/// Whether a media query matches now.
pub fn media(query: &str) -> bool {
    window().match_media(query).ok().flatten().is_some_and(|list| list.matches())
}

/// How keyframes play. `ms` and `delay` are as long as they are on screen: multiply by [`TEMPO`] first.
#[derive(Clone, Copy)]
pub struct Play {
    pub ms: f64,
    pub delay: f64,
    pub easing: &'static str,
    /// `none`, `backwards`, `forwards` or `both`.
    pub fill: &'static str,
    pub pseudo: Option<&'static str>,
}

impl Default for Play {
    fn default() -> Self {
        Self { ms: 0.0, delay: 0.0, easing: "linear", fill: "none", pseudo: None }
    }
}

/// `element.animate()`: each frame is a list of properties, named as in script (`insetBlockEnd`), with their values.
pub fn animate(element: &Element, frames: &[&[(&str, &str)]], play: Play) -> Animation {
    let frames: Array = frames
        .iter()
        .map(|frame| {
            let object = Object::new();
            for (name, value) in *frame {
                set(&object, name, &JsValue::from_str(value));
            }
            JsValue::from(object)
        })
        .collect();
    let options = Object::new();
    set(&options, "duration", &play.ms.into());
    set(&options, "delay", &play.delay.into());
    set(&options, "easing", &play.easing.into());
    set(&options, "fill", &play.fill.into());
    if let Some(pseudo) = play.pseudo {
        set(&options, "pseudoElement", &pseudo.into());
    }
    // web-sys does not have `animate` yet. Every browser the site supports does.
    let animate = Reflect::get(element, &"animate".into()).expect("a property to read").unchecked_into::<Function>();
    animate.call2(element, &frames, &options).expect("frames and options the browser accepts").unchecked_into()
}

fn set(object: &Object, name: &str, value: &JsValue) {
    // A plain object takes any property.
    let _ = Reflect::set(object, &name.into(), value);
}

/// A computed property of an element, or of its `pseudo`. Empty when there is none.
pub fn computed(element: &Element, pseudo: Option<&str>, property: &str) -> String {
    let style = match pseudo {
        Some(pseudo) => window().get_computed_style_with_pseudo_elt(element, pseudo),
        None => window().get_computed_style(element),
    };
    style.ok().flatten().and_then(|style| style.get_property_value(property).ok()).unwrap_or_default()
}
