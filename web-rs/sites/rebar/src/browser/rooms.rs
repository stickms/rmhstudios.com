//! What moves or is chosen on `/rebar-rutabaga/rooms`: choosing a room glides the plan to it (a panned region on a
//! phone), dims the rest and draws its dimensions; the ink boils; the pointer's metres are read out; and the sun at
//! seven is the reader's day's.

#[path = "../data/plan.rs"]
#[allow(dead_code)]
mod plan;
#[path = "../data/rooms_ink.rs"]
#[allow(dead_code)]
mod rooms_ink;
#[path = "../data/rooms_sky.rs"]
#[allow(dead_code)]
mod rooms_sky;

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{Element, MouseEvent, ResizeObserver, ScrollBehavior, ScrollToOptions};

use super::kitchen::{kitchen_pass, on_motion_change, tier};
use crate::organic::{Jitter, jitter_polygon_css};
use plan::{ROOM_ORDER, Rect};
use rooms_ink::{barb, ink_line, ink_rect, splat};

struct Glide {
    from: Rect,
    to: Rect,
    /// The loop's clock when it began; none before the first frame.
    start: Option<f64>,
}

struct Sheet {
    root: Element,
    svg: Element,
    pan: Element,
    sel: Option<&'static str>,
    narrow: bool,
    cur: Rect,
    glide: Option<Glide>,
    /// The chosen room's strokes are still to shake loose, or did at this time.
    bloom: (bool, Option<f64>),
    seen: bool,
    waiting: bool,
    clock: f64,
    last: f64,
    drawn: f64,
}

type Shared = Rc<RefCell<Sheet>>;

pub fn attach() {
    let Some(root) = brand::one(".ro") else { return };
    sun(&root);
    {
        let root = root.clone();
        brand::every(600_000, move || sun(&root));
    }
    strokes();
    let (Some(svg), Some(pan)) = (brand::one(".ro-plan"), brand::one(".ro-sheet-draw")) else { return };
    brand::set_attr(&root, "data-tier", Some(tier()));
    let sheet: Shared = Rc::new(RefCell::new(Sheet {
        root,
        svg: svg.clone(),
        pan: pan.clone(),
        sel: None,
        narrow: brand::matches("(max-width: 640px)"),
        cur: plan::SHEET,
        glide: None,
        bloom: (false, None),
        seen: false,
        waiting: false,
        clock: 0.0,
        last: 0.0,
        drawn: -1.0,
    }));
    narrow(&sheet);
    if let Ok(Some(query)) = brand::window().match_media("(max-width: 640px)") {
        let sheet = sheet.clone();
        let media = query.clone();
        brand::on(&query, "change", move |_| {
            sheet.borrow_mut().narrow = media.matches();
            narrow(&sheet);
            place(&sheet);
        });
    }
    for button in brand::all(".ro-pick") {
        let Some(id) = ROOM_ORDER.into_iter().find(|id| button.get_attribute("data-room").as_deref() == Some(*id))
        else {
            continue;
        };
        let sheet = sheet.clone();
        brand::on(&button, "click", move |_| {
            let next = (sheet.borrow().sel != Some(id)).then_some(id);
            choose(&sheet, next);
        });
    }
    readout(&pan, &svg);
    let resized = sheet.clone();
    resize(&svg, move || {
        let mut s = resized.borrow_mut();
        let cur = s.cur;
        apply(&mut s, cur);
    });
    let watched = sheet.clone();
    brand::observe(std::slice::from_ref(&pan), "120px", move |_, seen| {
        watched.borrow_mut().seen = seen;
        watched.borrow_mut().last = 0.0;
        schedule(&watched);
    });
    let shown = sheet.clone();
    brand::on(&brand::document(), "visibilitychange", move |_| schedule(&shown));
    on_motion_change(move || {
        let now = tier();
        {
            let mut s = sheet.borrow_mut();
            brand::set_attr(&s.root, "data-tier", Some(now));
            if now == "still"
                && let Some(glide) = s.glide.take()
            {
                apply(&mut s, glide.to);
            }
        }
        if now != "full" {
            reset_ink();
        }
        schedule(&sheet);
    });
}

fn resize(of: &Element, run: impl FnMut() + 'static) {
    let called = Closure::<dyn FnMut()>::new(run);
    let Ok(observer) = ResizeObserver::new(called.as_ref().unchecked_ref()) else { return };
    observer.observe(of);
    called.forget();
}

/// `--u`, the svg's pixels per unit of its view box, so drifting strokes keep a fixed width on the screen.
fn strokes() {
    for svg in brand::all(".ro-plansky, .ro-foot-sky") {
        let at = svg.clone();
        resize(&svg, move || {
            let width = at.get_attribute("viewBox").and_then(|v| v.split(' ').nth(2)?.parse::<f64>().ok());
            if let Some(width) = width
                && at.client_width() > 0
            {
                set_style(&at, "--u", &format!("{:.4}", f64::from(at.client_width()) / width));
            }
        });
    }
}

fn set_style(of: &Element, name: &str, value: &str) {
    // An SVG element has no `HtmlElement::style`, and both have the property.
    let Ok(style) = js_sys::Reflect::get(of, &"style".into()) else { return };
    let _ = style.unchecked_into::<web_sys::CssStyleDeclaration>().set_property(name, value);
}

fn apply(s: &mut Sheet, r: Rect) {
    s.cur = r;
    brand::set_attr(&s.svg, "viewBox", Some(&format!("{:.3} {:.3} {:.3} {:.3}", r.x, r.y, r.w, r.h)));
    // Metres per screen pixel.
    let k = r.w / f64::from(s.svg.client_width().max(1));
    set_style(&s.svg, "--k", &format!("{k:.5}"));
    if let Some(bar) = brand::one(".ro-scalebar") {
        set_style(&bar, "inline-size", &format!("{:.1}px", 10.0 / k));
    }
}

/// On a phone the sheet's holder is a region to pan.
fn narrow(sheet: &Shared) {
    let s = sheet.borrow();
    let label = s.root.get_attribute("data-w-pan");
    brand::set_attr(&s.pan, "role", s.narrow.then_some("region"));
    brand::set_attr(&s.pan, "tabindex", s.narrow.then_some("0"));
    brand::set_attr(&s.pan, "aria-label", label.as_deref().filter(|_| s.narrow));
}

/// Takes the view to the chosen room: a glide (a snap under Still), or on a phone a slide of the panned region.
fn place(sheet: &Shared) {
    {
        let mut s = sheet.borrow_mut();
        let still = brand::still();
        if s.narrow {
            s.glide = None;
            apply(&mut s, plan::view_for(None));
            let w = f64::from(s.svg.client_width());
            let seen = f64::from(s.pan.client_width());
            let left = match s.sel {
                Some(id) => {
                    let r = plan::room(id);
                    (r.x + r.w / 2.0 - plan::SHEET.x) / plan::SHEET.w * w - seen / 2.0
                }
                None => ((plan::HALL.x - plan::SHEET.x) / plan::SHEET.w * w - 24.0).max(0.0),
            };
            let clamped = left.min(w - seen).max(0.0);
            let rtl = brand::window()
                .get_computed_style(&s.pan)
                .ok()
                .flatten()
                .and_then(|style| style.get_property_value("direction").ok())
                .is_some_and(|d| d == "rtl");
            let options = ScrollToOptions::new();
            options.set_left(if rtl { -(w - seen - clamped) } else { clamped });
            options.set_behavior(if still { ScrollBehavior::Auto } else { ScrollBehavior::Smooth });
            s.pan.scroll_to_with_scroll_to_options(&options);
        } else if still {
            s.glide = None;
            let to = plan::view_for(s.sel);
            apply(&mut s, to);
        } else {
            s.glide = Some(Glide { from: s.cur, to: plan::view_for(s.sel), start: None });
        }
    }
    schedule(sheet);
}

fn choose(sheet: &Shared, sel: Option<&'static str>) {
    {
        let mut s = sheet.borrow_mut();
        s.sel = sel;
        s.bloom.0 = sel.is_some();
    }
    for button in brand::all(".ro-pick") {
        let on = button.get_attribute("data-room").as_deref() == sel && sel.is_some();
        brand::set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
        if let Ok(Some(star)) = button.query_selector(".ro-pick-state") {
            star.set_text_content(Some(if on { "★" } else { "☆" }));
        }
    }
    draw_choice(sheet);
    place(sheet);
}

/// An SVG element with these attributes, put into `parent` before `before`.
fn svg_child(parent: &Element, before: Option<&Element>, tag: &str, attributes: &[(&str, &str)]) -> Option<Element> {
    let element = brand::document().create_element_ns(Some("http://www.w3.org/2000/svg"), tag).ok()?;
    for (name, value) in attributes {
        brand::set_attr(&element, name, Some(value));
    }
    let _ = parent.insert_before(&element, before.map(|b| b.unchecked_ref()));
    Some(element)
}

/// The marks of the choice: the rooms lit, the looser outline that blooms, the dimension lines and the way back.
fn draw_choice(sheet: &Shared) {
    let (svg, pan, root, sel) = {
        let s = sheet.borrow();
        (s.svg.clone(), s.pan.clone(), s.root.clone(), s.sel)
    };
    brand::set_attr(&svg, "data-sel", Some(sel.unwrap_or_default()));
    let groups = brand::all(".ro-room-g");
    for (group, id) in groups.iter().zip(ROOM_ORDER) {
        let on = sel == Some(id) || (id == "bath" && sel == Some("hall"));
        brand::set_attr(group, "data-on", Some(if on { "true" } else { "false" }));
    }
    for gone in brand::all(".ro-bloom, .ro-dims") {
        gone.remove();
    }
    let button = brand::one(".ro-whole");
    let Some(id) = sel else {
        if let Some(button) = button {
            button.remove();
        }
        return;
    };
    let r = plan::room(id);
    let index = ROOM_ORDER.iter().position(|o| *o == id).unwrap_or_default() as u32;
    let looser = Rect { x: r.x - 0.35, y: r.y - 0.35, w: r.w + 0.7, h: r.h + 0.7 };
    let bloom = ink_rect(looser, 900 + index, 0.0, 0.22, 0.5, 0.35);
    svg_child(&svg, groups.first(), "path", &[("class", "ro-bloom"), ("d", &bloom)]);
    // The class is only how the next choice finds the group again.
    if let Some(dims) = svg_child(&svg, None, "g", &[("class", "ro-dims"), ("aria-hidden", "true")]) {
        let below = r.y + r.h + if id == "bath" { 2.6 } else { 2.4 };
        dimension(&dims, (r.x, below), (r.x + r.w, below), r.w, true, 300);
        dimension(&dims, (r.x - 1.4, r.y), (r.x - 1.4, r.y + r.h), r.h, false, 310);
    }
    if button.is_none() {
        let document = brand::document();
        let (Ok(button), Ok(shape), Ok(label)) =
            (document.create_element("button"), document.create_element("span"), document.create_element("span"))
        else {
            return;
        };
        brand::set_attr(&button, "type", Some("button"));
        brand::set_attr(&button, "class", Some("ro-whole"));
        brand::set_attr(&shape, "class", Some("ro-btn-shape"));
        brand::set_attr(&shape, "aria-hidden", Some("true"));
        let torn = jitter_polygon_css(Jitter { seed: 1607, tear: 7.0, per_side: 16, t: 0.0 });
        brand::set_attr(&shape, "style", Some(&format!("clip-path:{torn}")));
        brand::set_attr(&label, "class", Some("ro-btn-label"));
        label.set_text_content(root.get_attribute("data-w-whole").as_deref());
        let _ = button.append_child(&shape);
        let _ = button.append_child(&label);
        let _ = pan.append_child(&button);
        let sheet = sheet.clone();
        brand::on(&button, "click", move |_| choose(&sheet, None));
    }
}

/// `Dim`: a dimension line with its ticks, barbs and length.
fn dimension(into: &Element, (x1, y1): (f64, f64), (x2, y2): (f64, f64), length: f64, across: bool, seed: u32) {
    let Some(g) = svg_child(into, None, "g", &[("class", "ro-dim")]) else { return };
    let line = |d: String| {
        svg_child(&g, None, "path", &[("d", &d)]);
    };
    line(ink_line(x1, y1, x2, y2, seed, 0.12, 0.35));
    if across {
        line(ink_line(x1, y1 - 0.6, x1 + 0.05, y1 + 0.6, seed + 1, 0.04, 0.12));
        line(ink_line(x2, y2 - 0.6, x2 - 0.05, y2 + 0.6, seed + 2, 0.04, 0.12));
    } else {
        line(ink_line(x1 - 0.6, y1, x1 + 0.6, y1 + 0.05, seed + 1, 0.04, 0.12));
        line(ink_line(x2 - 0.6, y2, x2 + 0.6, y2 - 0.05, seed + 2, 0.04, 0.12));
    }
    let angle = (y2 - y1).atan2(x2 - x1);
    for d in [barb(x2, y2, angle, 0.75, seed + 3), barb(x1, y1, angle + std::f64::consts::PI, 0.75, seed + 4)] {
        svg_child(&g, None, "path", &[("class", "ro-dim-head"), ("d", &d)]);
    }
    let (x, y) = if across { ((x1 + x2) / 2.0, y1 - 0.5) } else { (x1 - 0.7, (y1 + y2) / 2.0) };
    let (x, y) = (x.to_string(), y.to_string());
    let mut attributes = vec![("x", x.as_str()), ("y", y.as_str())];
    if across {
        attributes.push(("text-anchor", "middle"));
    } else {
        attributes.extend([("text-anchor", "end"), ("dominant-baseline", "middle")]);
    }
    if let Some(text) = svg_child(&g, None, "text", &attributes) {
        text.set_text_content(Some(&format!("{} m", (length * 10.0 + 0.5).floor() / 10.0)));
    }
}

// ── the loop ─────────────────────────────────────────────────────────────

fn reset_ink() {
    for ink in rooms_ink::plan_inks() {
        if let Some(path) = brand::one(&format!("[data-ink=\"{}\"]", ink.key)) {
            brand::set_attr(&path, "d", Some(&rooms_ink::wall(ink.r, ink.seed, 0.0, ink.amp)));
        }
    }
}

/// Asks for the next drawing while the sheet is on screen: every frame of a glide, else about 15 times a second on the
/// full tier.
fn schedule(sheet: &Shared) {
    let gliding = {
        let mut s = sheet.borrow_mut();
        let gliding = s.glide.is_some();
        if s.waiting || !s.seen || brand::document().hidden() || (!gliding && tier() != "full") {
            return;
        }
        s.waiting = true;
        gliding
    };
    let sheet = sheet.clone();
    let run = move || brand::frame(move |now| tick(&sheet, now / 1000.0));
    if gliding {
        run();
    } else {
        brand::later(62, run);
    }
}

fn tick(sheet: &Shared, now: f64) {
    {
        let mut s = sheet.borrow_mut();
        s.waiting = false;
        let dt = if s.last > 0.0 { (now - s.last).min(0.1) } else { 0.0 };
        s.last = now;
        s.clock += dt;
        let clock = s.clock;
        if let Some(mut g) = s.glide.take() {
            let p = ((clock - *g.start.get_or_insert(clock)) / 0.7).min(1.0);
            let e = if p < 0.5 { 4.0 * p * p * p } else { 1.0 - (-2.0 * p + 2.0).powi(3) / 2.0 };
            let at = |a: f64, b: f64| a + (b - a) * e;
            let r = Rect {
                x: at(g.from.x, g.to.x),
                y: at(g.from.y, g.to.y),
                w: at(g.from.w, g.to.w),
                h: at(g.from.h, g.to.h),
            };
            apply(&mut s, r);
            if p < 1.0 {
                s.glide = Some(g);
            }
        }
        if tier() == "full" {
            if s.bloom.0 {
                s.bloom = (false, Some(clock));
            }
            // The ink boils; the chosen room's strokes shake loose for a moment, then settle.
            if !(clock - s.drawn < 0.75 / 15.0 && clock >= s.drawn) {
                s.drawn = clock;
                let swell = s.bloom.1.map_or(0.0, |at| (1.0 - (clock - at) / 1.6).max(0.0));
                for ink in rooms_ink::plan_inks() {
                    let boost = if s.sel == Some(ink.room) { 1.0 + swell * 3.5 } else { 1.0 };
                    if let Ok(Some(path)) = s.svg.query_selector(&format!("[data-ink=\"{}\"]", ink.key)) {
                        let d = rooms_ink::wall(ink.r, ink.seed, clock * 0.09, ink.amp * boost);
                        brand::set_attr(&path, "d", Some(&d));
                    }
                }
            }
        }
    }
    schedule(sheet);
}

// ── the pointer's metres ─────────────────────────────────────────────────

fn readout(pan: &Element, svg: &Element) {
    let Some(at) = brand::one(".ro-tb-read .ro-tb-v") else { return };
    let (svg, out) = (svg.clone(), at.clone());
    brand::passive(pan, "pointermove", move |event| {
        let Ok(event) = event.dyn_into::<MouseEvent>() else { return };
        let Some(view) = svg.get_attribute("viewBox") else { return };
        let v: Vec<f64> = view.split(' ').filter_map(|n| n.parse().ok()).collect();
        let rect = svg.get_bounding_client_rect();
        let [vx, vy, vw, vh] = v[..] else { return };
        // As `preserveAspectRatio`'s default lays the view box in the element.
        let scale = (rect.width() / vw).min(rect.height() / vh);
        if scale <= 0.0 {
            return;
        }
        let x = vx + (f64::from(event.client_x()) - rect.left() - (rect.width() - vw * scale) / 2.0) / scale;
        let y = vy + (f64::from(event.client_y()) - rect.top() - (rect.height() - vh * scale) / 2.0) / scale;
        out.set_text_content(Some(&format!("x {x:.2} m   y {y:.2} m")));
    });
    brand::passive(pan, "pointerleave", move |_| at.set_text_content(Some("x —   y —")));
}

// ── the sun at seven ─────────────────────────────────────────────────────

/// One decimal, always, in the page's language.
fn deg(n: f64) -> String {
    let lang = brand::html().get_attribute("lang").filter(|l| !l.is_empty()).unwrap_or_else(|| "en".to_owned());
    let options = js_sys::Object::new();
    for key in ["minimumFractionDigits", "maximumFractionDigits"] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &1.into());
    }
    let format = js_sys::Intl::NumberFormat::new(&js_sys::Array::of1(&lang.into()), &options).format();
    format.call1(&JsValue::UNDEFINED, &n.abs().into()).ok().and_then(|said| said.as_string()).unwrap_or_default()
}

fn signed(n: f64) -> String {
    format!("{}{}", if n < 0.0 { "−" } else { "+" }, deg(n))
}

fn fill(template: Option<String>, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(template.unwrap_or_default(), |out, (var, value)| out.replace(&format!("{{{{{var}}}}}"), value))
}

fn text(selector: &str, value: &str) {
    if let Some(at) = brand::one(selector) {
        at.set_text_content(Some(value));
    }
}

/// Rewrites what says where the sun stands, when the reader's day is not the one the page was drawn for.
fn sun(root: &Element) {
    let sky = rooms_sky::seven_pm(js_sys::Date::now() as i64);
    if root.get_attribute("data-alt").and_then(|v| v.parse::<f64>().ok()) == Some(sky.alt) {
        return;
    }
    brand::set_attr(root, "data-alt", Some(&sky.alt.to_string()));
    let word = |name: &str| root.get_attribute(&format!("data-w-{name}"));
    let below = sky.alt < 0.0;
    let band = word(&format!("band{}", rooms_sky::light(sky.alt))).unwrap_or_default();
    let alt = deg(sky.alt);
    text(".ro-numeral-sun", &format!("{}°", signed(sky.alt)));
    text(".ro-seven-today", &fill(word(if below { "below" } else { "above" }), &[("deg", &alt), ("band", &band)]));
    let short = fill(word(if below { "shortbelow" } else { "shortabove" }), &[("deg", &alt)]);
    for dd in brand::all(".ro-fact-light dd") {
        let Some(span) = dd.first_element_child() else { continue };
        span.set_text_content(Some(&short));
        while let Some(after) = span.next_sibling() {
            let _ = dd.remove_child(&after);
        }
        let note = dd.get_attribute(if below { "data-down" } else { "data-up" }).unwrap_or_default();
        let _ = dd.append_child(&brand::document().create_text_node(&format!(" {note}")));
    }
    if let Some(year) = brand::one(".ro-frag-year p") {
        let words = year.get_attribute("data-w-year");
        year.set_text_content(Some(&fill(words, &[("june", &deg(sky.june)), ("dec", &deg(sky.december))])));
    }
    let Some(chart) = brand::one(".ro-sun") else { return };
    let (today, june, dec) = (signed(sky.alt), signed(sky.june), signed(sky.december));
    let label = fill(chart.get_attribute("data-w-label"), &[("today", &today), ("june", &june), ("dec", &dec)]);
    brand::set_attr(&chart, "aria-label", Some(&label));
    let y_of = |alt: f64| 96.0 - alt * 2.7;
    let marks = brand::within(&chart, ".ro-sun-mark");
    let spots = [(110.0, y_of(sky.june), 841), (470.0, y_of(sky.december), 842)];
    for (mark, (x, y, seed)) in marks.iter().zip(spots) {
        brand::set_attr(mark, "d", Some(&splat(x, y, 9.0, seed, 7)));
        if let Some(label) = mark.next_element_sibling() {
            brand::set_attr(&label, "y", Some(&(y + 4.0).to_string()));
        }
    }
    if let Some(now) = brand::within(&chart, ".ro-sun-now").first() {
        brand::set_attr(now, "d", Some(&splat(300.0, y_of(sky.alt), 17.0, 843, 9)));
    }
    if let Some(label) = brand::within(&chart, ".ro-sun-label-now").first() {
        let y = y_of(sky.alt) + if sky.alt > -20.0 { 34.0 } else { -24.0 };
        brand::set_attr(label, "y", Some(&y.to_string()));
        label.set_text_content(Some(&fill(chart.get_attribute("data-w-today"), &[("deg", &today)])));
    }
}
