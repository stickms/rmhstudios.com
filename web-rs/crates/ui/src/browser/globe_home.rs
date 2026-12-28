//! Where the docked globe lives on desktop (`components/shell/globe-home.ts`): the bulb at the stem's foot, or, while
//! the places need that room, the margin's head. The state is `data-globe="margin"` on the shell's frame, which the
//! stylesheets read; only the two ends of the move are measured here.

use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Animation, Element, HtmlElement};

use super::calm::{hold_until_calm, when_calm};
use super::dom::{all, find};
use super::motion::{Play, TEMPO, animate, motion_still};
use super::slide::{slid_offset, slide_from};
use crate::stem::crossing;

/// How long the globe takes to cross, ms, before the site's tempo: longer than the rows, so it lands last.
const CROSS_MS: f64 = 900.0;
/// How long the margin's sections wait before they follow a globe that leaves, ms: until it is clear of them.
const CLEAR_MS: f64 = 220.0;
/// What fades or reshapes by a CSS transition when `data-globe` changes.
const FADES: &str = ".site-sidebar__globe-space, .site-sidebar__surface, .site-margin__pin";

fn height(element: &Element) -> f64 {
    element.dyn_ref::<HtmlElement>().map_or(0.0, |e| f64::from(e.offset_height()))
}

/// `element.getAnimations()`, which web-sys does not have.
fn animations(element: &Element, subtree: bool) -> Vec<Animation> {
    let Ok(get) = Reflect::get(element, &"getAnimations".into()).and_then(JsCast::dyn_into::<Function>) else {
        return Vec::new();
    };
    let options = Object::new();
    let _ = Reflect::set(&options, &"subtree".into(), &subtree.into());
    let list = get.call1(element, &options).map(|list| Array::from(&list)).unwrap_or_default();
    list.iter().map(JsCast::unchecked_into).collect()
}

/// Whether the margin is displayed (from 1280px, and not on a page without one), so the globe can go there.
pub fn has_margin(frame: &Element) -> bool {
    find(frame, ".site-margin__pin").is_some_and(|pin| height(&pin) > 0.0)
}

/// A CSS transition of one of [`FADES`].
fn fades(animation: &Animation) -> bool {
    let get = |of: &JsValue, name: &str| Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED);
    if get(animation, "transitionProperty").is_undefined() {
        return false;
    }
    let effect = get(animation, "effect");
    !effect.is_null()
        && get(&effect, "target").dyn_into::<Element>().is_ok_and(|target| target.matches(FADES).unwrap_or(false))
}

fn path(dx: f64, dy: f64, scale: f64) -> Vec<String> {
    let number =
        |value: f64, digits| js_sys::Number::from(value).to_fixed(digits).map(String::from).unwrap_or_default();
    crossing(dx, dy, scale, js_sys::Math::sin)
        .map(|step| {
            [
                "translate(",
                &number(step.x, 1),
                "px, ",
                &number(step.y, 1),
                "px) scale(",
                &number(step.scale_x, 3),
                ", ",
                &number(step.scale_y, 3),
                ")",
            ]
            .concat()
        })
        .collect()
}

/// Puts the globe in the margin or back in the stem. `live` moves it there; otherwise (the page's first fit, or under
/// Still) it is simply there. Safe to call on every fit: in the same home it does nothing.
pub fn set_globe_home(frame: &Element, margin: bool, live: bool) {
    let Some(nav) = find(frame, ".globe-nav") else { return };
    let Some(dock) = find::<Element>(&nav, ".globe-nav__dock") else { return };
    if (frame.get_attribute("data-globe").as_deref() == Some("margin")) == margin {
        return;
    }
    let pin = find(frame, ".site-margin__pin");
    let riders: Vec<Element> = all(frame, ".site-margin__notes, .site-margin__dock");
    // From where each is on screen, so a move that is turned round halfway starts there.
    let from = dock.get_bounding_client_rect();
    let were: Vec<_> = riders.iter().map(|e| e.get_bounding_client_rect().top()).collect();
    let edge = pin.as_ref().map_or(0.0, |pin| height(pin) + slid_offset(pin, Some("::before")));

    if margin {
        let _ = frame.set_attribute("data-globe", "margin");
    } else {
        let _ = frame.remove_attribute("data-globe");
    }

    for animation in animations(&dock, false) {
        animation.cancel();
    }
    if motion_still() || nav.has_attribute("data-open") {
        return;
    }
    if !live {
        let play = Play { ms: 240.0, easing: "ease", ..Play::default() };
        animate(&dock, &[&[("opacity", "0")], &[("opacity", "1")]], play);
        return;
    }
    let to = dock.get_bounding_client_rect();
    if from.width() == 0.0 || to.width() == 0.0 {
        return;
    }
    let ms = CROSS_MS * TEMPO;
    let steps = path(
        from.left() + from.width() / 2.0 - to.left() - to.width() / 2.0,
        from.top() + from.height() / 2.0 - to.top() - to.height() / 2.0,
        from.width() / to.width(),
    );
    let frames: Vec<[(&str, &str); 1]> = steps.iter().map(|step| [("transform", step.as_str())]).collect();
    let frames: Vec<&[(&str, &str)]> = frames.iter().map(|frame| frame.as_slice()).collect();
    let crossing = animate(&dock, &frames, Play { ms, ..Play::default() });
    hold_until_calm(&crossing);
    let _ = frame.set_attribute("data-globe-moves", "");
    if let Ok(finished) = crossing.finished() {
        let (frame, dock) = (frame.clone(), dock.clone());
        leptos::task::spawn_local(async move {
            // Cancelled is over too.
            let _ = JsFuture::from(finished).await;
            if animations(&dock, false).is_empty() {
                let _ = frame.remove_attribute("data-globe-moves");
            }
        });
    }
    // The bulb and the margin's pool fade as the globe goes and comes (site-shell.css), so they wait with it.
    for place in [find(frame, ".site-sidebar__inner"), pin.clone()].into_iter().flatten() {
        for fade in animations(&place, true).iter().filter(|a| fades(a)) {
            hold_until_calm(fade);
        }
    }
    when_calm(move || super::chrome::animate(ms));
    let Some(pin) = pin else { return };
    let tall = height(&pin);
    if tall == 0.0 {
        return;
    }
    // The sections wait for a globe that leaves the margin.
    let wait = if margin { 0.0 } else { CLEAR_MS };
    slide_from(&pin, edge - tall, Some("::before"), wait);
    for (rider, was) in riders.iter().zip(were) {
        let dy = was - (rider.get_bounding_client_rect().top() - slid_offset(rider, None));
        if dy.abs() > 0.5 {
            slide_from(rider, dy, None, wait);
        }
    }
}

/// Lands a globe that is still crossing, so it opens from its place.
pub fn land_globe(nav: &Element) {
    if let Some(dock) = find(nav, ".globe-nav__dock") {
        for animation in animations(&dock, false) {
            let _ = animation.finish();
        }
    }
}
