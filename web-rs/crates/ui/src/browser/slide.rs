//! One move for the shell (`components/shell/slide.ts`): layout changes at once, and each element is drawn from where it
//! was and slid home, on `transform` and `opacity`, so nothing lays out on the way. One turned round halfway starts from
//! where it is on screen. Every move waits at its first frame for the page to settle (`calm`).

use js_sys::WeakMap;
use web_sys::{Animation, AnimationPlayState, Element};

use super::calm::hold_until_calm;
use super::dom::{parsed, px};
use super::motion::{Play, TEMPO, animate, computed};
use crate::stem::translate_y;

/// How long a move takes, ms, before the site's tempo. site-shell.css gives the bulb and the pool the same.
const MOVE_MS: f64 = 700.0;
/// `--ease-orbit`: fast away, a soft landing.
const MOVE_EASE: &str = "cubic-bezier(0.2, 0.8, 0.2, 1)";
/// A row that gives way is gone before the next one crosses it.
const LEAVE_MS: f64 = 240.0;

thread_local!(static MOVING: WeakMap = WeakMap::new());

fn moving(element: &Element) -> Option<Animation> {
    let value = MOVING.with(|moving| moving.get(element));
    (!value.is_undefined()).then(|| wasm_bindgen::JsCast::unchecked_into(value))
}

/// How far from its place an element is drawn right now, px down.
pub fn slid_offset(element: &Element, pseudo: Option<&str>) -> f64 {
    if pseudo.is_none() && moving(element).is_none_or(|a| a.play_state() == AnimationPlayState::Finished) {
        return 0.0;
    }
    parsed(translate_y(&computed(element, pseudo, "transform")))
}

/// Plays `frames` on an element in place of whatever move it was making.
fn play(element: &Element, frames: &[&[(&str, &str)]], ms: f64, pseudo: Option<&'static str>, wait: f64) {
    if pseudo.is_none()
        && let Some(was) = moving(element)
    {
        was.cancel();
    }
    let animation = animate(
        element,
        frames,
        Play { ms: ms * TEMPO, delay: wait * TEMPO, easing: MOVE_EASE, fill: "backwards", pseudo },
    );
    hold_until_calm(&animation);
    if pseudo.is_none() {
        MOVING.with(|moving| moving.set(element, &animation));
    }
}

fn translate(dy: f64) -> String {
    let mut out = String::from("translateY(");
    out.push_str(&px(dy));
    out.push(')');
    out
}

/// Slides an element home from `dy` px below its place, after `wait` ms there.
pub fn slide_from(element: &Element, dy: f64, pseudo: Option<&'static str>, wait: f64) {
    play(element, &[&[("transform", &translate(dy))], &[("transform", "none")]], MOVE_MS, pseudo, wait);
}

/// A row that has just been given room: it comes up in its place.
pub fn come_in(element: &Element) {
    let from = [("opacity", "0"), ("transform", "translateY(-6px)")];
    play(element, &[&from, &[("opacity", "1"), ("transform", "none")]], MOVE_MS, None, 0.0);
}

/// A row that has just given its room up (it is hidden, and takes none): it fades where it was.
pub fn go_out(element: &Element, dy: f64) {
    let at = translate(dy);
    let frame = |opacity| [("opacity", opacity), ("visibility", "visible"), ("transform", at.as_str())];
    play(element, &[&frame("1"), &frame("0")], LEAVE_MS, None, 0.0);
}

/// Uncovers an element from its top as what is under it moves down out of its way.
pub fn unfold(element: &Element, hidden: f64) {
    let mut from = String::from("inset(0 0 ");
    from.push_str(&px(hidden));
    from.push_str(" 0)");
    play(element, &[&[("clipPath", &from)], &[("clipPath", "inset(0)")]], MOVE_MS, None, 0.0);
}

/// Runs the foot of the stem's surface from `from` px above the box's to `to`. An inset and not a transform, which would
/// squash its corners.
pub fn foot_from(element: &Element, from: f64, to: f64) {
    let (from, to) = (px(from), px(to));
    play(element, &[&[("insetBlockEnd", &from)], &[("insetBlockEnd", &to)]], MOVE_MS, None, 0.0);
}
