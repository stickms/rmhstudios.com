//! `motion/useRestless.ts`: every picture and shape keeps drifting, erratically and without repeating, while the
//! reader sits still. Text never moves. Web Animations on `translate`, `rotate` and `scale`, or on `transform`
//! where something else drives those; at most 240 walks at once (110 on a weak device).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{document, later, on, passive, set_attr, window};
use js_sys::{Array, Math, Object};
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlElement, IntersectionObserver, MutationObserver};

use super::{Tier, call, children, get, mutations, on_tier, put, tier, watcher};

const SKIP_TAGS: [&str; 17] = [
    "A", "BUTTON", "INPUT", "SELECT", "TEXTAREA", "LABEL", "SUMMARY", "OPTION", "IFRAME", "SCRIPT", "STYLE",
    "NOSCRIPT", "SOURCE", "BR", "HR", "DIALOG", "TEMPLATE",
];
/// Never moved themselves, only looked inside.
const FRAME: [&str; 17] = [
    "MAIN", "SECTION", "FOOTER", "ARTICLE", "FORM", "TABLE", "THEAD", "TBODY", "TFOOT", "TR", "TD", "TH", "UL", "OL",
    "LI", "DL", "FIGURE",
];
const MEDIA: [&str; 5] = ["IMG", "SVG", "PICTURE", "CANVAS", "VIDEO"];
const FOCUSABLE: &str =
    "a[href], button, input, select, textarea, summary, [tabindex]:not([tabindex=\"-1\"]), [contenteditable]";
const EASE: [&str; 6] = [
    "ease-in-out",
    "cubic-bezier(.45,0,.2,1)",
    "cubic-bezier(.7,0,.3,1)",
    "linear",
    "cubic-bezier(.6,-0.35,.35,1.35)",
    "cubic-bezier(.2,.8,.3,1)",
];
/// translate, rotate, scale, transform.
const PROPS: [&str; 4] = ["translate", "rotate", "scale", "transform"];

#[derive(Clone, Copy)]
struct Reach {
    px: f64,
    deg: f64,
    grow: f64,
    slow: (f64, f64),
    twitch: f64,
}

const fn reach(px: f64, deg: f64, grow: f64, slow: (f64, f64), twitch: f64) -> Reach {
    Reach { px, deg, grow, slow, twitch }
}

#[derive(Clone, Copy, Default)]
struct Pose {
    x: f64,
    y: f64,
    r: f64,
    s: f64,
}

fn layout_size(element: &Element) -> (f64, f64) {
    match element.dyn_ref::<HtmlElement>() {
        Some(html) => (f64::from(html.offset_width()), f64::from(html.offset_height())),
        None => (f64::from(element.client_width()), f64::from(element.client_height())),
    }
}

fn words(element: &Element) -> bool {
    element.text_content().is_some_and(|text| !text.trim().is_empty())
}

/// The bigger the element, the less it moves.
fn reach_for(element: &Element, w: f64, h: f64, vw: f64) -> Reach {
    let phone = if vw < 640.0 { 0.7 } else { 1.0 };
    // The paper behind words: it fills its parent, and the parent holds text.
    if let Some(parent) = element.parent_element()
        && words(&parent)
        && !words(element)
    {
        let (pw, ph) = layout_size(&parent);
        if (pw - w).abs() < 24.0 && (ph - h).abs() < 24.0 {
            return reach(2.5 * phone, 0.7, 0.01, (1.0, 2.4), 0.05);
        }
    }
    let small = w.min(h);
    if w > vw * 0.7 || small > 520.0 {
        reach(7.0 * phone, 0.6, 0.018, (1.2, 2.8), 0.06)
    } else if small > 220.0 {
        reach(11.0 * phone, 3.0, 0.035, (0.9, 2.6), 0.14)
    } else if small > 90.0 {
        reach(14.0 * phone, 7.0, 0.06, (0.6, 2.2), 0.22)
    } else {
        reach(16.0 * phone, 12.0, 0.09, (0.4, 1.8), 0.3)
    }
}

fn between(lo: f64, hi: f64) -> f64 {
    lo + Math::random() * (hi - lo)
}

/// A pose near `from`, inside the reach: a biased random walk, pulled back towards home.
fn step(from: Pose, reach: Reach, far: f64) -> Pose {
    let walk = |v: f64, limit: f64| {
        let push = between(0.35, 1.0) * if Math::random() < 0.5 { -1.0 } else { 1.0 };
        let next = v + push * limit * 0.9 * far;
        (next - v * Math::random() * 0.5).clamp(-limit, limit)
    };
    Pose {
        x: walk(from.x, reach.px),
        y: walk(from.y, reach.px),
        r: walk(from.r, reach.deg),
        s: walk(from.s, reach.grow),
    }
}

/// Which property each part of the walk rides on (`false` is `transform`), and the element's own still values.
#[derive(Clone, Default)]
struct Plan {
    t: Option<bool>,
    r: Option<bool>,
    s: Option<bool>,
    translate: String,
    rotate: String,
    scale: String,
    transform: String,
}

/// Splits a computed value at its top-level spaces.
fn split_top(value: &str) -> Vec<String> {
    if value.is_empty() || value == "none" {
        return Vec::new();
    }
    let mut out = Vec::new();
    let (mut depth, mut part) = (0, String::new());
    for c in value.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if c == ' ' && depth == 0 {
            if !part.is_empty() {
                out.push(std::mem::take(&mut part));
            }
        } else {
            part.push(c);
        }
    }
    if !part.is_empty() {
        out.push(part);
    }
    out
}

/// `parseFloat`: the number a value starts with.
fn leading(value: &str) -> f64 {
    let end = value.find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e'))).unwrap_or(value.len());
    value[..end].parse().unwrap_or(0.0)
}

fn pose_frame(plan: &Plan, p: Pose, easing: &str, offset: f64) -> JsValue {
    let frame: JsValue = Object::new().into();
    put(&frame, "easing", &easing.into());
    put(&frame, "offset", &offset.into());
    let mut tail = Vec::new();
    match plan.t {
        Some(true) => {
            let parts = split_top(&plan.translate);
            let part = |i: usize| parts.get(i).map_or("0px", String::as_str);
            let z = parts.get(2).map_or(String::new(), |z| format!(" {z}"));
            let value = format!("calc({} + {:.2}px) calc({} + {:.2}px){z}", part(0), p.x, part(1), p.y);
            put(&frame, "translate", &value.into());
        }
        Some(false) => tail.push(format!("translate({:.2}px, {:.2}px)", p.x, p.y)),
        None => {}
    }
    match plan.r {
        Some(true) => put(&frame, "rotate", &format!("{}deg", leading(&plan.rotate) + p.r).into()),
        Some(false) => tail.push(format!("rotate({:.3}deg)", p.r)),
        None => {}
    }
    match plan.s {
        Some(true) => {
            let parts = split_top(&plan.scale);
            let sx = parts.first().map_or("1", String::as_str);
            let sy = parts.get(1).map_or(sx, String::as_str);
            let z = parts.get(2).map_or(String::new(), |z| format!(" {z}"));
            let k = 1.0 + p.s;
            put(&frame, "scale", &format!("{:.4} {:.4}{z}", leading(sx) * k, leading(sy) * k).into());
        }
        Some(false) => tail.push(format!("scale({:.4})", 1.0 + p.s)),
        None => {}
    }
    if !tail.is_empty() {
        let own = if plan.transform.is_empty() { String::new() } else { format!("{} ", plan.transform) };
        put(&frame, "transform", &format!("{own}{}", tail.join(" ")).into());
    }
    frame
}

/// Does a declared value use any of these custom properties?
fn refers_to(value: &str, vars: &[String]) -> bool {
    value.split("var(").skip(1).any(|rest| {
        let name: String =
            rest.trim_start().chars().take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).collect();
        vars.contains(&name)
    })
}

/// The inline style of an element, HTML or SVG.
fn inline(element: &Element) -> JsValue {
    let element: &JsValue = element.as_ref();
    get(element, "style")
}

fn declared(style: &JsValue) -> Vec<String> {
    let n = get(style, "length").as_f64().unwrap_or(0.0) as u32;
    (0..n).filter_map(|i| call(style, "item", &[i.into()]).as_string()).collect()
}

fn value_of(style: &JsValue, name: &str) -> String {
    call(style, "getPropertyValue", &[name.into()]).as_string().unwrap_or_default()
}

/// The inline declarations other than custom properties.
fn own_sig(element: &Element) -> String {
    let style = inline(element);
    declared(&style)
        .iter()
        .filter(|name| !name.starts_with("--"))
        .map(|name| format!("{name}:{};", value_of(&style, name)))
        .collect()
}

struct Drift {
    el: Element,
    reach: Reach,
    anim: RefCell<JsValue>,
    pose: Cell<Pose>,
    on: Cell<bool>,
    held: Cell<bool>,
    stale: Cell<bool>,
    plan: RefCell<Option<Plan>>,
    /// The version of the live custom properties the plan was made with.
    planned: Cell<u32>,
    /// The running link's waypoints and their times.
    track: RefCell<Vec<(f64, Pose)>>,
    sig: RefCell<String>,
}

/// The rules that build a transform-family value from a custom property a script writes.
#[derive(Default)]
struct Live {
    version: u32,
    vars: Vec<String>,
    selectors: [Vec<String>; 4],
}

#[derive(Default)]
struct State {
    drifts: Vec<Rc<Drift>>,
    near: Vec<Rc<Drift>>,
    due: Vec<Rc<Drift>>,
    flushing: bool,
    /// Custom properties seen written on elements while the page runs.
    live_vars: Vec<String>,
    live_version: u32,
    live: Option<Rc<Live>>,
    io: Option<IntersectionObserver>,
    mo: Option<MutationObserver>,
    scrolling: bool,
    scrolls: u32,
    cap: usize,
    /// Changes when everything is torn down, so late timers do nothing.
    round: u32,
}

type Walks = Rc<RefCell<State>>;

fn find(walks: &Walks, element: &Element) -> Option<Rc<Drift>> {
    walks.borrow().drifts.iter().find(|d| d.el == *element).cloned()
}

fn cancel(drift: &Drift) {
    let anim = drift.anim.replace(JsValue::NULL);
    if anim.is_object() {
        call(&anim, "cancel", &[]);
    }
}

fn start(walks: &Walks, drift: &Rc<Drift>) {
    if drift.on.replace(true) {
        return;
    }
    // Declares the walk ahead of its first link (the sheet gives it `will-change`).
    set_attr(&drift.el, "data-rr-walk", Some(""));
    drift.stale.set(true);
    drift.pose.set(Pose::default());
    queue(walks, drift);
}

fn stop(drift: &Drift) {
    drift.on.set(false);
    drift.held.set(false);
    cancel(drift);
    set_attr(&drift.el, "data-rr-walk", None);
}

/// Lets go during a scroll on a weak device, then sets off again from home.
fn hold(walks: &Walks, drift: &Rc<Drift>, yes: bool) {
    if yes {
        if drift.on.get() {
            stop(drift);
        }
        drift.held.set(true);
    } else if drift.held.replace(false) {
        start(walks, drift);
    }
}

fn rebase(walks: &Walks, drift: &Rc<Drift>) {
    drift.stale.set(true);
    if drift.on.get() {
        queue(walks, drift);
    }
}

/// Where the element is now along the running link.
fn where_now(drift: &Drift) -> Pose {
    let t = get(&drift.anim.borrow(), "currentTime").as_f64().unwrap_or(0.0);
    let track = drift.track.borrow();
    for pair in track.windows(2) {
        let ((from, a), (to, b)) = (pair[0], pair[1]);
        if t <= to {
            let k = (t - from) / (to - from).max(1.0);
            return Pose {
                x: a.x + (b.x - a.x) * k,
                y: a.y + (b.y - a.y) * k,
                r: a.r + (b.r - a.r) * k,
                s: a.s + (b.s - a.s) * k,
            };
        }
    }
    drift.pose.get()
}

/// The next link of the chain: sixty to a hundred and twenty waypoints, one to three minutes long.
fn link(walks: &Walks, drift: &Rc<Drift>) {
    let Some(plan) = drift.plan.borrow().clone() else { return };
    if !drift.on.get() || !drift.el.is_connected() {
        return;
    }
    let reach = drift.reach;
    let mut legs: Vec<(Pose, f64, &str)> = Vec::new();
    let mut at = drift.pose.get();
    let count = 60 + (Math::random() * 61.0).floor() as usize;
    for _ in 0..count {
        if Math::random() < reach.twitch {
            // a twitch: a sudden jump, then a hold that is never quite still
            at = step(at, reach, 1.6);
            legs.push((at, between(90.0, 220.0), "cubic-bezier(.2,.9,.3,1.4)"));
            at = Pose {
                x: at.x + between(-1.0, 1.0),
                y: at.y + between(-1.0, 1.0),
                r: at.r + between(-0.4, 0.4),
                s: at.s,
            };
            legs.push((at, between(160.0, 420.0), "linear"));
        } else {
            at = step(at, reach, 1.0);
            let ease = EASE[(Math::random() * EASE.len() as f64).floor() as usize % EASE.len()];
            legs.push((at, between(reach.slow.0, reach.slow.1) * 1000.0, ease));
        }
    }
    let total: f64 = legs.iter().map(|leg| leg.1).sum();
    let start_at = drift.pose.get();
    let frames = Array::new();
    frames.push(&pose_frame(&plan, start_at, legs[0].2, 0.0));
    let mut t = 0.0;
    let mut track = vec![(0.0, start_at)];
    for (i, &(pose, ms, _)) in legs.iter().enumerate() {
        t += ms;
        let easing = legs.get(i + 1).map_or("linear", |next| next.2);
        frames.push(&pose_frame(&plan, pose, easing, (t / total).min(1.0)));
        track.push((t, pose));
    }
    // The old link goes first, so the new one can run on the compositor.
    cancel(drift);
    let options: JsValue = Object::new().into();
    put(&options, "duration", &total.into());
    put(&options, "fill", &"forwards".into());
    let element: &JsValue = drift.el.as_ref();
    let anim = call(element, "animate", &[frames.into(), options]);
    if anim.is_object() {
        let (walks, again) = (walks.clone(), drift.clone());
        let finish = Closure::once_into_js(move || {
            if again.anim.borrow().is_object() {
                queue(&walks, &again);
            }
        });
        put(&anim, "onfinish", &finish);
    }
    *drift.anim.borrow_mut() = anim;
    *drift.track.borrow_mut() = track;
    drift.pose.set(at);
}

/// New links start in batches, a tenth of a second apart.
fn queue(walks: &Walks, drift: &Rc<Drift>) {
    let mut state = walks.borrow_mut();
    if !state.due.iter().any(|d| Rc::ptr_eq(d, drift)) {
        state.due.push(drift.clone());
    }
    if !state.flushing {
        state.flushing = true;
        let (walks, round) = (walks.clone(), state.round);
        later(100, move || {
            if walks.borrow().round == round {
                flush(&walks);
            }
        });
    }
}

fn flush(walks: &Walks) {
    let (batch, version) = {
        let mut state = walks.borrow_mut();
        state.flushing = false;
        let batch: Vec<Rc<Drift>> =
            std::mem::take(&mut state.due).into_iter().filter(|d| d.on.get() && d.el.is_connected()).collect();
        (batch, state.live_version)
    };
    let stale: Vec<&Rc<Drift>> = batch
        .iter()
        .filter(|d| d.stale.get() || d.plan.borrow().is_none() || d.planned.get() != version)
        .collect();
    if !stale.is_empty() {
        plan(walks, &stale);
    }
    for drift in &batch {
        link(walks, drift);
    }
}

/// Matches nested rules with their parents' selectors spelled out.
fn collect(rules: &JsValue, parent: Option<&str>, out: &mut Vec<(JsValue, String)>) {
    let n = get(rules, "length").as_f64().unwrap_or(0.0) as u32;
    for i in 0..n {
        let rule = call(rules, "item", &[i.into()]);
        let inner = get(&rule, "cssRules");
        if let Some(own) = get(&rule, "selectorText").as_string() {
            let selector = match parent {
                None => own,
                Some(parent) if own.contains('&') => own.replace('&', &format!(":is({parent})")),
                Some(parent) => format!(":is({parent}) {own}"),
            };
            out.push((get(&rule, "style"), selector.clone()));
            if get(&inner, "length").as_f64().is_some_and(|n| n > 0.0) {
                collect(&inner, Some(&selector), out);
            }
        } else if inner.is_object() && get(&rule, "name").is_undefined() {
            // (`@keyframes` has a name; its frames drive nothing by themselves)
            collect(&inner, parent, out);
        }
    }
}

fn live_rules(walks: &Walks) -> Rc<Live> {
    let (version, mut vars) = {
        let state = walks.borrow();
        if let Some(live) = state.live.as_ref().filter(|live| live.version == state.live_version) {
            return live.clone();
        }
        (state.live_version, state.live_vars.clone())
    };
    let mut rules = Vec::new();
    let document: JsValue = document().into();
    let sheets = get(&document, "styleSheets");
    for i in 0..get(&sheets, "length").as_f64().unwrap_or(0.0) as u32 {
        // (a sheet from another origin has no `cssRules` to read)
        let list = get(&call(&sheets, "item", &[i.into()]), "cssRules");
        collect(&list, None, &mut rules);
    }
    let names: Vec<Vec<String>> = rules.iter().map(|(style, _)| declared(style)).collect();
    for _ in 0..6 {
        let mut grew = false;
        for ((style, _), names) in rules.iter().zip(&names) {
            for name in names {
                if name.starts_with("--") && !vars.contains(name) && refers_to(&value_of(style, name), &vars) {
                    vars.push(name.clone());
                    grew = true;
                }
            }
        }
        if !grew {
            break;
        }
    }
    let mut live = Live { version, vars, selectors: Default::default() };
    for (style, selector) in &rules {
        for (at, prop) in PROPS.iter().enumerate() {
            if refers_to(&value_of(style, prop), &live.vars) {
                live.selectors[at].push(selector.clone());
            }
        }
    }
    let live = Rc::new(live);
    walks.borrow_mut().live = Some(live.clone());
    live
}

/// Which properties something else already drives on each element, and the still values of the rest.
fn plan(walks: &Walks, batch: &[&Rc<Drift>]) {
    let mut busy: Vec<[bool; 4]> = batch
        .iter()
        .map(|drift| {
            let mut set = [false; 4];
            let element: &JsValue = drift.el.as_ref();
            let own = drift.anim.borrow().clone();
            for anim in Array::from(&call(element, "getAnimations", &[])).iter() {
                if anim == own {
                    continue;
                }
                let effect = get(&anim, "effect");
                if get(&effect, "target") != *element || get(&effect, "pseudoElement").is_truthy() {
                    continue;
                }
                for frame in Array::from(&call(&effect, "getKeyframes", &[])).iter() {
                    for (at, prop) in PROPS.iter().enumerate() {
                        if !get(&frame, prop).is_undefined() {
                            set[at] = true;
                        }
                    }
                }
            }
            set
        })
        .collect();
    // A walk's own effect hides the values underneath; the next link starts in this same task.
    for drift in batch {
        if drift.anim.borrow().is_object() {
            drift.pose.set(where_now(drift));
        }
        cancel(drift);
    }
    let before: Vec<[String; 4]> = batch
        .iter()
        .map(|drift| {
            let style = window().get_computed_style(&drift.el).ok().flatten();
            PROPS.map(|prop| style.as_ref().and_then(|s| s.get_property_value(prop).ok()).unwrap_or_default())
        })
        .collect();
    if !walks.borrow().live_vars.is_empty() {
        let live = live_rules(walks);
        for (drift, busy) in batch.iter().zip(&mut busy) {
            let style = inline(&drift.el);
            for (at, prop) in PROPS.iter().enumerate() {
                if refers_to(&value_of(&style, prop), &live.vars)
                    || live.selectors[at].iter().any(|selector| drift.el.matches(selector).unwrap_or(false))
                {
                    busy[at] = true;
                }
            }
        }
    }
    let version = walks.borrow().live_version;
    for ((drift, busy), was) in batch.iter().zip(busy).zip(before) {
        let [translate, rotate, scale, transform] = was;
        // A rotation about another axis (`x 10deg`) is not a plain angle to add to.
        let plain = rotate == "none"
            || rotate
                .strip_suffix("deg")
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.')));
        let via_transform = !busy[3];
        let element: &JsValue = drift.el.as_ref();
        // On an SVG element only `transform` runs on the compositor.
        let svg = get(element, "ownerSVGElement") != JsValue::UNDEFINED;
        let part = |at: usize, ok: bool| {
            if !(svg && via_transform) && !busy[at] && ok { Some(true) } else { via_transform.then_some(false) }
        };
        let mut plan = Plan { t: part(0, true), r: part(1, plain), s: part(2, true), ..Plan::default() };
        if plan.t == Some(true) {
            plan.translate = translate;
        }
        if plan.r == Some(true) {
            plan.rotate = if rotate == "none" { "0deg".to_string() } else { rotate };
        }
        if plan.s == Some(true) {
            plan.scale = scale;
        }
        if [plan.t, plan.r, plan.s].contains(&Some(false)) && transform != "none" {
            plan.transform = transform;
        }
        let any = plan.t.is_some() || plan.r.is_some() || plan.s.is_some();
        *drift.plan.borrow_mut() = any.then_some(plan);
        drift.stale.set(false);
        drift.planned.set(version);
    }
}

/// Is there anything to see on the element itself? A filter counts.
fn visible(tag: &str, style: &web_sys::CssStyleDeclaration) -> bool {
    let value = |name: &str| style.get_property_value(name).unwrap_or_default();
    let color = value("background-color");
    MEDIA.contains(&tag)
        || value("filter") != "none"
        || value("background-image") != "none"
        || !(color.contains("rgba(0, 0, 0, 0)") || color.contains("transparent"))
        || value("clip-path") != "none"
        || value("mask-image") != "none"
        || value("border-style") != "none"
}

fn visit(walks: &Walks, el: &Element, vw: f64) {
    if find(walks, el).is_some() {
        return;
    }
    let tag = el.tag_name().to_uppercase();
    let tag = tag.as_str();
    let classes = el.class_list();
    if SKIP_TAGS.contains(&tag) || classes.contains("rrx-nav") || classes.contains("rr-skip") {
        return;
    }
    let inside = || {
        for child in children(el) {
            visit(walks, &child, vw);
        }
    };
    let (width, height) = layout_size(el);
    if width < 14.0 || height < 14.0 {
        // a zero-size wrapper can still hold pieces
        if width == 0.0 || height == 0.0 {
            inside();
        }
        return;
    }
    let media = MEDIA.contains(&tag);
    let handles = el.matches(FOCUSABLE).unwrap_or(false) || el.query_selector(FOCUSABLE).ok().flatten().is_some();
    if words(el) || handles || FRAME.contains(&tag) {
        if !media {
            inside();
        }
        return;
    }
    let Some(style) = window().get_computed_style(el).ok().flatten() else { return };
    let value = |name: &str| style.get_property_value(name).unwrap_or_default();
    if value("position") == "fixed" || value("display") == "none" {
        return;
    }
    // A transform does nothing on a plain inline box.
    if value("display") == "inline" && el.dyn_ref::<HtmlElement>().is_some() && !media {
        inside();
        return;
    }
    let own = visible(tag, &style);
    if !own && !media {
        inside();
        return;
    }
    let holds = media || el.query_selector("img, svg, picture, canvas, video").ok().flatten().is_some();
    if !own && !holds {
        return;
    }
    let reach = reach_for(el, width, height, vw);
    // On a weak device a sheet wider than half the screen holds still, and so do the pieces laid inside it.
    let screen = get(&window(), "innerHeight").as_f64().unwrap_or(0.0);
    let sheet = tier() == Tier::Lite && (width > vw * 0.5 || height > screen * 0.6);
    if !sheet {
        let drift = Rc::new(Drift {
            el: el.clone(),
            reach,
            anim: RefCell::new(JsValue::NULL),
            pose: Cell::new(Pose::default()),
            on: Cell::new(false),
            held: Cell::new(false),
            stale: Cell::new(true),
            plan: RefCell::new(None),
            planned: Cell::new(0),
            track: RefCell::new(Vec::new()),
            sig: RefCell::new(own_sig(el)),
        });
        let io = {
            let mut state = walks.borrow_mut();
            state.drifts.push(drift);
            state.io.clone()
        };
        if let Some(io) = io {
            io.observe(el);
        }
    }
    // A ground or a sheet of paper only breathes, so the pieces laid on it get walks of their own on top.
    if reach.px <= 7.0 && !sheet && !media && value("filter") == "none" {
        inside();
    }
}

fn scan(walks: &Walks, host: &Element) {
    let vw = get(&window(), "innerWidth").as_f64().unwrap_or(0.0);
    for child in children(host) {
        visit(walks, &child, vw);
    }
}

fn seen(walks: &Walks, element: &Element, yes: bool) {
    let Some(drift) = find(walks, element) else { return };
    let (near, cap, scrolling) = {
        let mut state = walks.borrow_mut();
        let at = state.near.iter().position(|d| Rc::ptr_eq(d, &drift));
        if yes {
            if at.is_none() {
                state.near.push(drift.clone());
            }
        } else if let Some(at) = at {
            state.near.remove(at);
        }
        (state.near.clone(), state.cap, state.scrolling)
    };
    if !yes {
        stop(&drift);
    }
    for (n, drift) in near.iter().enumerate() {
        if n >= cap {
            stop(drift);
        } else if scrolling {
            hold(walks, drift, true);
        } else {
            start(walks, drift);
        }
    }
}

fn teardown(walks: &Walks) {
    let drifts = {
        let mut state = walks.borrow_mut();
        state.round += 1;
        state.flushing = false;
        state.scrolling = false;
        state.near.clear();
        state.due.clear();
        if let Some(io) = state.io.take() {
            io.disconnect();
        }
        if let Some(mo) = state.mo.take() {
            mo.disconnect();
        }
        std::mem::take(&mut state.drifts)
    };
    for drift in drifts {
        stop(&drift);
    }
}

/// An element's style or class changed, or something was added.
fn changed(walks: &Walks, host: &Element, records: Array) {
    let mut added = Vec::new();
    for record in records.iter() {
        if get(&record, "type").as_string().as_deref() == Some("attributes") {
            let Ok(el) = get(&record, "target").dyn_into::<Element>() else { continue };
            let drift = find(walks, &el);
            if get(&record, "attributeName").as_string().as_deref() == Some("style") {
                let names = declared(&inline(&el));
                let mut state = walks.borrow_mut();
                for name in names.into_iter().filter(|name| name.starts_with("--")) {
                    if !state.live_vars.contains(&name) {
                        state.live_vars.push(name);
                        state.live_version += 1;
                    }
                }
                drop(state);
                if let Some(drift) = drift {
                    let sig = own_sig(&el);
                    if sig != *drift.sig.borrow() {
                        *drift.sig.borrow_mut() = sig;
                        rebase(walks, &drift);
                    }
                }
            } else if let Some(drift) = drift {
                rebase(walks, &drift);
            }
            continue;
        }
        let nodes = get(&record, "addedNodes");
        for i in 0..get(&nodes, "length").as_f64().unwrap_or(0.0) as u32 {
            if let Ok(el) = call(&nodes, "item", &[i.into()]).dyn_into::<Element>() {
                added.push(el);
            }
        }
    }
    if added.is_empty() {
        return;
    }
    let (walks, host, round) = (walks.clone(), host.clone(), walks.borrow().round);
    later(600, move || {
        if walks.borrow().round != round {
            return;
        }
        let vw = get(&window(), "innerWidth").as_f64().unwrap_or(0.0);
        for el in added {
            let parent_focus = el.parent_element().and_then(|p| p.closest(FOCUSABLE).ok().flatten()).is_some();
            if el.is_connected() && el.closest(".rrx-nav").ok().flatten().is_none() && !parent_focus {
                if host.contains(Some(&el)) {
                    visit(&walks, &el, vw);
                }
            }
        }
    });
}

fn setup(walks: &Walks, host: &Element) {
    let watching = walks.clone();
    let io = watcher("80px 0px", move |element, yes| seen(&watching, &element, yes));
    let (observing, root) = (walks.clone(), host.clone());
    let mo = mutations(host, &["class", "style"], true, move |records| changed(&observing, &root, records));
    let round = {
        let mut state = walks.borrow_mut();
        state.io = io;
        state.mo = mo;
        state.cap = if tier() == Tier::Lite { 110 } else { 240 };
        state.round
    };
    for ms in [300, 2500] {
        let (walks, host) = (walks.clone(), host.clone());
        later(ms, move || {
            if walks.borrow().round == round {
                scan(&walks, &host);
            }
        });
    }
}

pub fn attach(host: Element) {
    let element: &JsValue = host.as_ref();
    if get(element, "animate").is_undefined() {
        return;
    }
    let walks: Walks = Rc::default();
    // The element's own values change under a walk: read them again before the next link.
    for name in
        ["transitionrun", "transitionend", "transitioncancel", "animationstart", "animationend", "animationcancel"]
    {
        let walks = walks.clone();
        on(&host, name, move |event| {
            let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            if let Some(drift) = find(&walks, &target) {
                rebase(&walks, &drift);
            }
        });
    }
    // On a weak device a scroll is the motion: every walk lets go and sets off again after it stops.
    let scrolled = walks.clone();
    passive(&window(), "scroll", move |_| {
        if tier() != Tier::Lite {
            return;
        }
        let (starting, near, scrolls) = {
            let mut state = scrolled.borrow_mut();
            let starting = !state.scrolling;
            state.scrolling = true;
            state.scrolls += 1;
            (starting, state.near.clone(), state.scrolls)
        };
        if starting {
            for drift in &near {
                hold(&scrolled, drift, true);
            }
        }
        let walks = scrolled.clone();
        later(180, move || {
            let near = {
                let mut state = walks.borrow_mut();
                if state.scrolls != scrolls {
                    return;
                }
                state.scrolling = false;
                state.near.clone()
            };
            for drift in &near {
                hold(&walks, drift, false);
            }
        });
    });
    on_tier(move |tier| {
        teardown(&walks);
        if tier != Tier::Still {
            setup(&walks, &host);
        }
    });
}
