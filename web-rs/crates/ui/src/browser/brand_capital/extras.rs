//! What single pages do: the arc's ball and the tickets' lean on the journey, the offices' clocks and pictures, the
//! Insights subjects, an article's pages, and the pointer in the large ink.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, Event, HtmlElement, IntersectionObserver, IntersectionObserverEntry, MouseEvent, PointerEvent,
    ResizeObserver,
};

use super::super::dom::{Listener, all, find, number, on, parsed, passive, px, set_attr, set_style};
use super::super::motion::{computed, media, motion_still};
use super::engine::{COARSE, Mounted, State};
use super::{Ctx, forms, lang};
use crate::calc::capital::art;
use crate::calc::capital::tape::{self as t, clamp};

/// The offices' time zones, west to east, as every list of them on the site is.
const ZONES: [&str; 12] = [
    "America/Los_Angeles",
    "America/Chicago",
    "America/New_York",
    "Europe/London",
    "Europe/Zurich",
    "Asia/Jerusalem",
    "Asia/Riyadh",
    "Asia/Dubai",
    "Asia/Singapore",
    "Asia/Hong_Kong",
    "Asia/Shanghai",
    "Asia/Tokyo",
];
const OFFICES: [&str; 12] =
    ["la", "chicago", "ny", "london", "zurich", "telaviv", "riyadh", "dubai", "sg", "hk", "shanghai", "tokyo"];

/// Keeps something alive with a wiring and puts it away with it.
pub struct OnDrop(Option<Box<dyn FnOnce()>>);

impl OnDrop {
    pub fn new(run: impl FnOnce() + 'static) -> Box<OnDrop> {
        Box::new(OnDrop(Some(Box::new(run))))
    }
}

impl Drop for OnDrop {
    fn drop(&mut self) {
        if let Some(run) = self.0.take() {
            run();
        }
    }
}

type Held = Vec<Box<dyn std::any::Any>>;

pub fn resize_of(elements: &[&Element], run: impl Fn() + Clone + 'static, held: &mut Held) {
    let changed = Closure::<dyn FnMut()>::new(move || {
        let run = run.clone();
        request_animation_frame(run);
    });
    if let Ok(observer) = ResizeObserver::new(changed.into_js_value().unchecked_ref()) {
        for element in elements {
            observer.observe(element);
        }
        held.push(OnDrop::new(move || observer.disconnect()));
    }
}

/// Contact's axis is longitude: the rail names the office whose meridian is nearest the marker.
pub fn contact_readout(ctx: &Rc<Ctx>, root: &Element) {
    let offices: Vec<(f64, String)> = all::<Element>(root, ".rc-contact-office")
        .iter()
        .map(|o| {
            (parsed(&o.get_attribute("data-x").unwrap_or_default()), o.get_attribute("data-tick").unwrap_or_default())
        })
        .collect();
    if offices.is_empty() {
        return;
    }
    let (write, message) = (ctx.word("write"), ctx.word("message"));
    let panel: Option<Element> = find(root, ".rc-contact-formpanel");
    ctx.set_readout(
        "",
        Rc::new(move |x| {
            // The form's place on the axis on a short phone, where it is two screens wide.
            if x >= 150.0 {
                if let Some(panel) = &panel
                    && let Some(scroller) = panel.closest("[data-rc-scroller]").ok().flatten()
                {
                    let pr = panel.get_bounding_client_rect();
                    let sr = scroller.get_bounding_client_rect();
                    let rtl = computed(&scroller, None, "direction") == "rtl";
                    let into = if rtl { pr.right() - sr.right() } else { sr.left() - pr.left() };
                    if into > sr.width() * 0.5 {
                        return message.clone();
                    }
                }
                return write.clone();
            }
            offices
                .iter()
                .min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()))
                .map(|o| o.1.clone())
                .unwrap_or_default()
        }),
    );
}

/// Where the article's pages are: the pitch from one page to the next, and the article's box.
fn pages_of(article: &Element) -> Option<(f64, web_sys::DomRect, bool)> {
    let head = article.first_element_child()?;
    let gap = parsed(&computed(article, None, "column-gap"));
    let step = head.get_bounding_client_rect().width() + gap;
    let rtl = computed(article, None, "direction") == "rtl";
    (step > 0.0).then(|| (step, article.get_bounding_client_rect(), rtl))
}

fn along(page: &web_sys::DomRect, rtl: bool, r: &web_sys::DomRect) -> f64 {
    (if rtl { page.right() - r.right() } else { r.left() - page.left() }).max(0.0)
}

/// The rail names the page under its marker: the title, then the heading that starts a page, else its number.
pub fn article_readout(ctx: &Rc<Ctx>, root: &Element) {
    let Some(article) = find::<Element>(root, ".rc-art") else { return };
    // The page's short name, which the server printed on the rail.
    let title = find::<Element>(root, "[data-rc-readout]").and_then(|e| e.text_content()).unwrap_or_default();
    let numbered = ctx.word("page");
    let mark: Option<Element> = find(root, "[data-rc-mark]");
    ctx.set_readout(
        "",
        Rc::new(move |_| {
            let (Some((step, bounds, rtl)), Some(mark)) = (pages_of(&article), &mark) else { return title.clone() };
            let page = (along(&bounds, rtl, &mark.get_bounding_client_rect()) / step).floor();
            if page <= 0.0 {
                return title.clone();
            }
            for h in all::<Element>(&article, ".rc-art-h2") {
                if ((along(&bounds, rtl, &h.get_bounding_client_rect()) + 1.0) / step).floor() == page {
                    return h.text_content().unwrap_or_else(|| title.clone());
                }
            }
            numbered.replace("{{n}}", &number(page + 1.0))
        }),
    );
}

const CUT: &str = "data-rc-cut";
const MIN_PAGE: f64 = 330.0;

fn page_index(el: &Element, pitch: f64, rtl: bool, r: &web_sys::DomRect) -> i64 {
    let b = el.get_bounding_client_rect();
    ((if rtl { b.right() - r.right() } else { r.left() - b.left() } + 2.0) / pitch).floor() as i64
}

fn rects(el: &Element) -> Vec<web_sys::DomRect> {
    let list = el.get_client_rects();
    (0..list.length()).filter_map(|i| list.get(i)).collect()
}

/// Phones only: a page ends at the end of a paragraph, or of a sentence in one longer than a page.
struct Cutter {
    el: Element,
    pitch: f64,
    rtl: bool,
    room: f64,
    paras: Vec<Element>,
}

impl Cutter {
    fn pages(&self, n: &Element) -> Vec<i64> {
        let mut out: Vec<i64> = rects(n)
            .iter()
            .filter(|r| r.width() > 1.0 && r.height() > 1.0)
            .map(|r| page_index(&self.el, self.pitch, self.rtl, r))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn straddles(&self, n: &Element) -> bool {
        self.pages(n).len() > 1
    }

    /// A mark on a sentence that opens a paragraph under a heading goes on the whole opening, so the heading goes too.
    fn mark(&self, n: &Element) -> bool {
        let p = if n.tag_name() == "P" { Some(n.clone()) } else { n.closest("p").ok().flatten() };
        let target = p
            .and_then(|p| {
                let parent = p.parent_element().filter(|x| x.class_list().contains("rc-art-opening"))?;
                p.previous_element_sibling().filter(|x| x.class_list().contains("rc-art-h2"))?;
                let first = n == &p || find::<Element>(&p, ".rc-art-s").as_ref() == Some(n);
                first.then_some(parent)
            })
            .unwrap_or_else(|| n.clone());
        if target.has_attribute(CUT) {
            return false;
        }
        set_attr(&target, CUT, Some(""));
        true
    }

    /// Marks the first sentence or paragraph a page would cut; false when none can be.
    fn cut_one(&self) -> bool {
        for p in &self.paras {
            if !self.straddles(p) {
                continue;
            }
            let mine = all::<Element>(p, ".rc-art-s");
            let tall: f64 = rects(p).iter().map(web_sys::DomRect::height).sum();
            if tall <= self.room * 0.9 && self.mark(p) {
                return true;
            }
            let hit = if mine.is_empty() { Some(p) } else { mine.iter().find(|x| self.straddles(x)) };
            let Some(hit) = hit else { continue };
            if Some(hit) != mine.first() {
                return self.mark(hit);
            }
            if let Some(second) = mine.get(1).filter(|s| !s.has_attribute(CUT)) {
                set_attr(second, CUT, Some(""));
                if !self.straddles(hit) {
                    return true;
                }
                set_attr(second, CUT, None);
            }
            return self.mark(p);
        }
        false
    }

    fn resolve(&self) {
        for _ in 0..60 {
            if !self.cut_one() {
                break;
            }
        }
    }

    /// How full each page is.
    fn fills(&self) -> Vec<f64> {
        let top = self.el.get_bounding_client_rect().top();
        let mut out: Vec<f64> = Vec::new();
        let items = ".rc-art-head, .rc-art-h2, .rc-art-section p, .rc-art-sign, .rc-art-next, .rc-art-pull";
        for n in all::<Element>(&self.el, items) {
            for r in rects(&n) {
                if r.width() < 2.0 || r.height() < 2.0 {
                    continue;
                }
                let page = page_index(&self.el, self.pitch, self.rtl, &r).clamp(0, 400) as usize;
                if out.len() <= page {
                    out.resize(page + 1, 0.0);
                }
                out[page] = out[page].max((r.bottom() - top) / self.room);
            }
        }
        out
    }

    fn marked(&self) -> Vec<Element> {
        all(&self.el, "[data-rc-cut]")
    }
}

fn cut_at_sentences(el: &Element) {
    for m in all::<Element>(el, "[data-rc-cut]") {
        set_attr(&m, CUT, None);
    }
    if !media("(max-width: 819px)") {
        return;
    }
    let Some(head) = el.first_element_child() else { return };
    let pitch = head.get_bounding_client_rect().width() + parsed(&computed(el, None, "column-gap"));
    if !(pitch > 0.0) {
        return;
    }
    let cutter = Cutter {
        el: el.clone(),
        pitch,
        rtl: computed(el, None, "direction") == "rtl",
        room: el.get_bounding_client_rect().height(),
        paras: all(el, ".rc-art-section p"),
    };
    cutter.resolve();
    // A page under half full takes the last whole paragraph of the page before it.
    for _ in 0..8 {
        let f = cutter.fills();
        let low = f.iter().copied().fold(f64::INFINITY, f64::min);
        let Some(at) = f.iter().position(|&v| v < 0.5).filter(|&at| at >= 1) else { break };
        let candidate = cutter.paras.iter().rev().find(|x| cutter.pages(x) == [at as i64 - 1]);
        let Some(candidate) = candidate else { break };
        let before = cutter.marked();
        if !cutter.mark(candidate) {
            break;
        }
        cutter.resolve();
        let g = cutter.fills();
        if g.len() > f.len() || g.iter().copied().fold(f64::INFINITY, f64::min) <= low + 0.005 {
            for m in cutter.marked() {
                set_attr(&m, CUT, None);
            }
            for m in &before {
                set_attr(m, CUT, Some(""));
            }
            break;
        }
    }
}

/// Counts the columns the article really fills and writes the number back, so it is as wide as its pages.
fn columns(el: &Element) {
    cut_at_sentences(el);
    let (Some(end), Some(head)) = (find::<Element>(el, ".rc-art-end"), el.first_element_child()) else { return };
    let rtl = computed(el, None, "direction") == "rtl";
    let width = || head.get_bounding_client_rect().width();
    let mut col = width();
    let gap = parsed(&computed(el, None, "column-gap"));
    if col == 0.0 {
        return;
    }
    let count = |col: f64| {
        let b = el.get_bounding_client_rect();
        let er = end.get_bounding_client_rect();
        let w = Some(width()).filter(|&w| w > 0.0).unwrap_or(col);
        let offset = if rtl { b.right() - er.right() } else { er.left() - b.left() };
        ((offset.max(0.0) / (w + gap) + 1e-3).floor() + 1.0).max(1.0)
    };
    let fit = || Some(t::round(parsed(&computed(el, None, "--rc-art-k")))).filter(|&v| v != 0.0).unwrap_or(1.0);
    let set = |name: &str, v: f64| set_style(el, name, Some(&number(v)));
    // A short article fills its screen: the pages widen to meet it.
    set_style(el, "--rc-art-k", None);
    let mut n = count(col);
    let mut k = fit();
    while k > 2.0 && n < k {
        k = n.max(2.0);
        set("--rc-art-k", k);
        set("--rc-art-n", n);
        n = count(col);
    }
    // An article one page over a screen ends on one whole screen with one more page on it.
    let per = fit();
    if per >= 2.0 && n == per + 1.0 {
        let now = Some(width()).filter(|&w| w > 0.0).unwrap_or(col);
        let wider = (now * per + gap * (per - 1.0) - gap * per) / (per + 1.0);
        if wider >= MIN_PAGE {
            set("--rc-art-k", per + 1.0);
            set("--rc-art-n", n);
            let m = count(col);
            if m > per + 1.0 {
                set("--rc-art-k", per);
                set("--rc-art-n", n);
            } else {
                n = m;
            }
        }
    }
    col = Some(width()).filter(|&w| w > 0.0).unwrap_or(col);
    // The stops Forward really makes: a screen shows k pages.
    let k = fit().max(1.0);
    let viewport = el.closest("[data-rc-scroller]").ok().flatten().map_or(0.0, |s| f64::from(s.client_width()));
    let pitch = col + gap;
    let step = if media(COARSE) { 1.0 } else { ((t::PAGE_SHARE * viewport) / pitch).floor().max(1.0) };
    set_attr(el, "data-rc-stops", Some(&number(art::stops_of(n, k, step))));
    set_attr(el, "data-rc-step", Some(&number(step)));
    set_attr(el, "data-rc-pitch", Some(&number(t::round(pitch * 100.0) / 100.0)));
    set("--rc-art-n", n);
}

/// The company arc's one ball: its place is a pure function of the tape's position.
fn arc_ball(root: &HtmlElement, tape: &Mounted, held: &mut Held) {
    let Some(ball) = find::<HtmlElement>(root, ".rc-arc-ball") else { return };
    let Some(chapter) = ball.closest("[data-rc-chapter]").ok().flatten() else { return };
    let dots: Vec<Element> = all(&chapter, "[data-arc-dot]");
    let inks: Vec<Element> = all(&chapter, "[data-arc-ink]");
    if dots.len() < 2 {
        return;
    }
    struct Geo {
        stations: Vec<f64>,
        stops: Vec<f64>,
        height: f64,
        rtl: bool,
        measured: u32,
    }
    let count = (dots.len() - 1) as f64;
    let geo: Rc<RefCell<Option<Geo>>> = Rc::default();
    let last: Rc<RefCell<State>> = Rc::default();
    let measure = {
        let (ball, chapter, geo, dots) = (ball.clone(), chapter.clone(), geo.clone(), dots.clone());
        Rc::new(move |s: &State| {
            let (Some(band), Some(first), Some(track)) = (
                ball.parent_element(),
                dots.first().and_then(|d| d.closest("[data-rc-panel]").ok().flatten()),
                chapter.parent_element(),
            ) else {
                return;
            };
            let rtl = computed(&chapter, None, "direction") == "rtl";
            let c = chapter.get_bounding_client_rect();
            let tr = track.get_bounding_client_rect();
            let along = |x: f64| if rtl { c.right() - x } else { x - c.left() };
            let stations: Vec<f64> = dots
                .iter()
                .map(|d| {
                    let r = d.get_bounding_client_rect();
                    along((r.left() + r.right()) / 2.0)
                })
                .collect();
            let start = if rtl { tr.right() - c.right() } else { c.left() - tr.left() };
            let fr = first.get_bounding_client_rect();
            let first_at = start + along(if rtl { fr.right() } else { fr.left() });
            let last_at = start + c.width() - s.viewport;
            let nearest = |at: f64| if s.stops.is_empty() { at } else { t::nearest_stop(&s.stops, at) };
            let from = nearest(first_at);
            let mut to = nearest(last_at);
            if !(to > from) {
                to = (from + 1.0).max(last_at);
            }
            let n = dots.len();
            *geo.borrow_mut() = Some(Geo {
                stations,
                stops: (0..n).map(|i| from + (to - from) * i as f64 / (n - 1) as f64).collect(),
                height: band.get_bounding_client_rect().height(),
                rtl,
                measured: s.measured,
            });
        })
    };
    let apply = {
        let (geo, ball) = (geo.clone(), ball.clone());
        Rc::new(move |s: &State| {
            let geo = geo.borrow();
            let Some(g) = geo.as_ref() else { return };
            let place = art::station_place(s.pos, &g.stops);
            let i = (place.floor() as usize).min(g.stations.len().saturating_sub(2));
            let f = place - i as f64;
            let x = g.stations[i] + f * (g.stations[i + 1] - g.stations[i]) - g.stations[0];
            let y = (art::arc_curve_y(place, count) - art::arc_y(0.0, count)) / 100.0 * g.height;
            let shown = |v: f64| px(t::round(v * 100.0) / 100.0);
            let moved = ["translate3d(", &shown(if g.rtl { -x } else { x }), ",", &shown(y), ",0)"].concat();
            set_style(&ball, "transform", Some(&moved));
            set_style(&ball, "--rc-arc-c", Some(&art::arc_color(place, count)));
            for ink in &inks {
                let j = parsed(&ink.get_attribute("data-arc-ink").unwrap_or_default());
                set_style(ink, "--f", Some(&number(t::round(clamp(place - j, 0.0, 1.0) * 1e4) / 1e4)));
            }
            let here = (place + 1e-3).floor();
            for d in &dots {
                let at = parsed(&d.get_attribute("data-arc-dot").unwrap_or_default());
                set_attr(d, "data-on", (at <= here).then_some(""));
            }
        })
    };
    {
        let (geo, measure, apply, last) = (geo.clone(), measure.clone(), apply.clone(), last.clone());
        tape.follow(move |s| {
            *last.borrow_mut() = s.clone();
            if geo.borrow().as_ref().is_none_or(|g| g.measured != s.measured) {
                measure(s);
            }
            apply(s);
        });
    }
    resize_of(
        &[&chapter],
        move || {
            let s = last.borrow().clone();
            measure(&s);
            apply(&s);
        },
        held,
    );
}

/// The tickets lean with the tape's speed, on a spring, while it moves (fine pointers).
fn lean(root: &HtmlElement, listeners: &mut Vec<Listener>, held: &mut Held) {
    let slips: Vec<Element> = all(root, ".rc-deals-slip");
    let (Some(chapter), Some(scroller)) =
        (find::<Element>(root, "[data-rc-chapter=\"deals\"]"), find::<Element>(root, "[data-rc-scroller]"))
    else {
        return;
    };
    if slips.is_empty() || !media("(pointer: fine)") {
        return;
    }
    struct Spring {
        running: bool,
        state: (f64, f64),
        left: f64,
        scrolled: f64,
        time: f64,
        sign: f64,
    }
    let spring = Rc::new(RefCell::new(Spring {
        running: false,
        state: (0.0, 0.0),
        left: f64::from(scroller.scroll_left()),
        scrolled: 0.0,
        time: 0.0,
        sign: 1.0,
    }));
    let visible = Rc::new(Cell::new(true));
    let alive = Rc::new(Cell::new(true));
    let slips = Rc::new(slips);
    {
        let alive = alive.clone();
        held.push(OnDrop::new(move || alive.set(false)));
    }
    let run = {
        let visible = visible.clone();
        Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
            for entry in entries.iter() {
                visible.set(entry.unchecked_into::<IntersectionObserverEntry>().is_intersecting());
            }
        })
    };
    if let Ok(observer) = IntersectionObserver::new(run.into_js_value().unchecked_ref()) {
        observer.observe(&chapter);
        held.push(OnDrop::new(move || observer.disconnect()));
    }
    let clock = || window().performance().map_or(0.0, |p| p.now());

    #[derive(Clone)]
    struct Frames {
        spring: Rc<RefCell<Spring>>,
        visible: Rc<Cell<bool>>,
        alive: Rc<Cell<bool>>,
        scroller: Element,
        slips: Rc<Vec<Element>>,
    }
    fn step(f: Frames) {
        if !f.alive.get() {
            return;
        }
        let at = window().performance().map_or(0.0, |p| p.now());
        let mut s = f.spring.borrow_mut();
        let left = f64::from(f.scroller.scroll_left());
        let delta = (left - s.left) * s.sign;
        let dt = at - s.time;
        (s.left, s.time) = (left, at);
        s.state = art::step_lean(s.state, art::lean_target(delta, f64::from(f.scroller.client_width()), dt), dt);
        let quiet = at - s.scrolled > 120.0;
        if !f.visible.get() || (quiet && s.state.0.abs() < 0.004 && s.state.1.abs() < 0.02) {
            s.running = false;
            s.state = (0.0, 0.0);
            for slip in f.slips.iter() {
                set_style(slip, "--rc-lean", None);
            }
            return;
        }
        let value = number(t::round(s.state.0 * 1000.0) / 1000.0);
        for slip in f.slips.iter() {
            set_style(slip, "--rc-lean", Some(&value));
        }
        drop(s);
        request_animation_frame(move || step(f));
    }
    let frames = Frames { spring, visible, alive, scroller: scroller.clone(), slips };
    listeners.push(passive(&scroller, "scroll", move |_| {
        if motion_still() {
            return;
        }
        let at = clock();
        let mut s = frames.spring.borrow_mut();
        s.scrolled = at;
        if !frames.visible.get() {
            s.left = f64::from(frames.scroller.scroll_left());
            return;
        }
        if s.running {
            return;
        }
        s.sign = if computed(&frames.scroller, None, "direction") == "rtl" { -1.0 } else { 1.0 };
        s.running = true;
        s.time = at;
        let frames = frames.clone();
        drop(s);
        request_animation_frame(move || step(frames));
    }));
}

/// The time in a zone, in the reader's language.
fn time_in(zone: &str) -> String {
    let options = js_sys::Object::new();
    for (name, value) in [("hour", "numeric"), ("minute", "2-digit"), ("timeZone", zone)] {
        let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
    }
    js_sys::Date::new_0().to_locale_string(&lang(), &options).into()
}

/// The offices' clocks, filled in now and every half minute.
fn clocks(root: &HtmlElement, held: &mut Held) {
    let lists: Vec<Vec<Element>> = [".rc-firm-office-time", ".rc-firm-city-time", ".rc-contact-time"]
        .iter()
        .map(|selector| all(root, selector))
        .filter(|list: &Vec<Element>| !list.is_empty())
        .collect();
    if lists.is_empty() {
        return;
    }
    let tick = move || {
        for list in &lists {
            for (el, zone) in list.iter().zip(ZONES) {
                el.set_text_content(Some(&time_in(zone)));
            }
        }
    };
    tick();
    if let Ok(interval) = set_interval_with_handle(tick, Duration::from_secs(30)) {
        held.push(OnDrop::new(move || interval.clear()));
    }
}

/// Our firm: the current row's city picture shows, and a phone's twelve cities are pressed one at a time.
fn offices(ctx: &Rc<Ctx>, root: &HtmlElement, tape: &Mounted, listeners: &mut Vec<Listener>) {
    let pictures: Vec<Element> = all(root, ".rc-firm-city-plate");
    if !pictures.is_empty() {
        let ctx = ctx.clone();
        let shown = Cell::new(0);
        tape.follow(move |state| {
            let current = state.stacks.iter().find(|s| s.id == "firm-offices").map_or(0, |s| s.current);
            if shown.replace(current) == current {
                return;
            }
            for (i, (picture, office)) in pictures.iter().zip(OFFICES).enumerate() {
                let on = i == current;
                set_attr(
                    picture,
                    "class",
                    Some(if on {
                        "rc-plate rc-firm-city-plate rc-firm-city-plate--on"
                    } else {
                        "rc-plate rc-firm-city-plate"
                    }),
                );
                let alt = if on { ctx.word(&["alt-", office].concat()) } else { String::new() };
                set_attr(picture, "alt", Some(&alt));
            }
        });
    }
    let cities: Rc<Vec<Element>> = Rc::new(all(root, ".rc-firm-city"));
    for city in cities.iter() {
        for name in ["click", "focus", "pointerenter"] {
            let (cities, this) = (cities.clone(), city.clone());
            listeners.push(on(city, name, move |e| {
                if name == "pointerenter" && e.dyn_ref::<PointerEvent>().is_none_or(|p| p.pointer_type() != "mouse") {
                    return;
                }
                for other in cities.iter() {
                    set_attr(other, "aria-pressed", Some(if other == &this { "true" } else { "false" }));
                }
            }));
        }
    }
}

/// Insights: the subjects mark their pieces and take the tape to the first; the drawing previews a subject.
fn insights(ctx: &Rc<Ctx>, root: &HtmlElement, tape: &Mounted, listeners: &mut Vec<Listener>, held: &mut Held) {
    let Some(drawing) = find::<Element>(root, ".rc-ins-time-draw") else { return };
    let timer =
        set_timeout_with_handle(move || set_attr(&drawing, "data-rc-drawn", Some("")), Duration::from_millis(120));
    if let Ok(timer) = timer {
        held.push(OnDrop::new(move || timer.clear()));
    }
    // The months at the drawing's ends, in the reader's language.
    let cards: Vec<Element> = all(root, ".rc-ins-card time[datetime]");
    let dates: Vec<String> = cards.iter().filter_map(|c| c.get_attribute("datetime")).collect();
    let ends = all::<Element>(root, ".rc-ins-time-ends span");
    if lang() != "en" {
        let options = js_sys::Object::new();
        for (name, value) in [("year", "numeric"), ("month", "long"), ("timeZone", "UTC")] {
            let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
        }
        for (end, date) in ends.iter().zip([dates.iter().min(), dates.iter().max()]) {
            if let Some(date) = date {
                let day = js_sys::Date::new(&JsValue::from_str(date));
                end.set_text_content(Some(&String::from(day.to_locale_date_string(&lang(), &options))));
            }
        }
    }
    let chips: Vec<Element> = all(root, ".rc-ins-chip");
    let pieces: Vec<Element> = all(root, ".rc-ins-time-piece");
    let marked: Vec<Element> = all(root, ".rc-ins-card:not(.rc-ins-letter)");
    let category =
        |el: &Element, selector: &str| find::<Element>(el, selector).and_then(|c| c.text_content()).unwrap_or_default();
    let subjects: Vec<String> = marked.iter().map(|c| category(c, ".rc-ins-cat")).collect();
    // Each drawn piece's subject is the one of the card with the same address.
    let piece_subjects: Vec<String> = pieces
        .iter()
        .map(|p| {
            let href = find::<Element>(p, "a").and_then(|a| a.get_attribute("href")).unwrap_or_default();
            marked
                .iter()
                .position(|c| {
                    find::<Element>(c, ".rc-ins-link").and_then(|a| a.get_attribute("href")).as_ref() == Some(&href)
                })
                .and_then(|i| subjects.get(i).cloned())
                .unwrap_or_default()
        })
        .collect();
    // The subject chosen and the one previewed; None is all of them.
    let chosen: Rc<RefCell<Option<String>>> = Rc::default();
    let preview: Rc<RefCell<Option<Option<String>>>> = Rc::default();
    let draw = {
        let (chosen, preview, pieces) = (chosen.clone(), preview.clone(), pieces.clone());
        Rc::new(move || {
            let shown = preview.borrow().clone().unwrap_or_else(|| chosen.borrow().clone());
            for (piece, subject) in pieces.iter().zip(&piece_subjects) {
                let state = shown.as_ref().map(|s| if s == subject { "on" } else { "off" });
                set_attr(piece, "data-rc-match", state);
            }
        })
    };
    let status: Option<Element> = find(root, ".rc-ins-lead [role=\"status\"]");
    for (i, chip) in chips.iter().enumerate() {
        let subject = (i > 0).then(|| category(chip, ".rc-ins-chip-label"));
        for name in ["pointerenter", "focus", "pointerleave", "blur"] {
            let (preview, draw, subject) = (preview.clone(), draw.clone(), subject.clone());
            listeners.push(on(chip, name, move |_| {
                if name == "pointerenter" || name == "focus" {
                    *preview.borrow_mut() = Some(subject.clone());
                } else if preview.borrow().as_ref() == Some(&subject) {
                    *preview.borrow_mut() = None;
                }
                draw();
            }));
        }
        let (ctx, chosen, draw, subject) = (ctx.clone(), chosen.clone(), draw.clone(), subject.clone());
        let (chips, marked, subjects) = (chips.clone(), marked.clone(), subjects.clone());
        let (handle, status, this) = (tape.handle(), status.clone(), chip.clone());
        let last: Rc<RefCell<State>> = Rc::default();
        {
            let last = last.clone();
            tape.follow(move |s| *last.borrow_mut() = s.clone());
        }
        listeners.push(on(chip, "click", move |_: Event| {
            *chosen.borrow_mut() = subject.clone();
            for other in &chips {
                set_attr(other, "aria-pressed", Some(if other == &this { "true" } else { "false" }));
            }
            for (card, own) in marked.iter().zip(&subjects) {
                let state = subject.as_ref().map(|s| if s == own { "on" } else { "off" });
                set_attr(card, "data-rc-match", state);
            }
            draw();
            if let Some(status) = &status {
                status.set_text_content(Some(""));
            }
            let found: Vec<usize> =
                (0..marked.len()).filter(|&i| subject.as_ref().is_none_or(|s| subjects.get(i) == Some(s))).collect();
            let count = found.len();
            let said =
                ctx.word(if count == 1 { "found-one" } else { "found" }).replace("{{count}}", &number(count as f64));
            let target = match &subject {
                None => this.closest("[data-rc-panel]").ok().flatten(),
                Some(_) => found.first().and_then(|&i| marked.get(i).cloned()),
            };
            let Some(target) = target else { return };
            let focus_on = subject.is_some().then(|| find::<Element>(&target, ".rc-ins-link")).flatten();
            let status = status.clone();
            let done = move || {
                if let Some(status) = &status {
                    status.set_text_content(Some(&said));
                }
                if let Some(link) = &focus_on
                    && let Some(link) = link.dyn_ref::<HtmlElement>()
                {
                    let options = web_sys::FocusOptions::new();
                    options.set_prevent_scroll(true);
                    let _ = link.focus_with_options(&options);
                }
            };
            let to = piece_stop(&target, &last.borrow());
            match to {
                Some(to) => handle.travel_to(to, Box::new(done)),
                None => done(),
            }
        }));
    }
}

/// Where the tape goes for a piece: None when it is whole on screen already.
fn piece_stop(el: &Element, state: &State) -> Option<f64> {
    let tape = el.closest(".rc-tape").ok().flatten()?;
    let scroller: Element = find(&tape, "[data-rc-scroller]")?;
    let track: Element = find(&tape, "[data-rc-track]")?;
    let rtl = computed(&scroller, None, "direction") == "rtl";
    let viewport = f64::from(scroller.client_width());
    let panel = el.closest("[data-rc-panel]").ok().flatten().unwrap_or_else(|| el.clone());
    let pr = panel.get_bounding_client_rect();
    let tr = track.get_bounding_client_rect();
    let start = if rtl { tr.right() - pr.right() } else { pr.left() - tr.left() };
    let pad = parsed(&computed(&panel, None, "padding-inline-start"));
    let from = state.pos;
    if start >= from && start + pr.width() <= from + viewport {
        return None;
    }
    let whole = state.stops.iter().rev().find(|&&s| s <= start + pad + 1.0 && s + viewport >= start + pr.width() - 1.0);
    let before = state.stops.iter().rev().find(|&&s| s <= start + pad + 1.0);
    let mark = if media(COARSE) { 0.0 } else { state.mark };
    Some(
        whole
            .or(before)
            .copied()
            .unwrap_or_else(|| clamp(t::stop_target(start, pr.width(), viewport, mark, pad), 0.0, state.max)),
    )
}

/// The large ink follows a fine pointer: a layer of its gradient centres on it and fades 2.5 s after the last move.
fn ink(root: &HtmlElement, listeners: &mut Vec<Listener>) {
    if !media("(pointer: fine)") {
        return;
    }
    let timer: Rc<Cell<Option<TimeoutHandle>>> = Rc::default();
    let host = root.clone();
    listeners.push(passive(root, "pointermove", move |e| {
        let Some(e) = e.dyn_ref::<MouseEvent>() else { return };
        if motion_still() {
            return;
        }
        let width = window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(1280.0);
        set_style(&host, "--rc-px", Some(&px(f64::from(e.client_x()))));
        set_style(&host, "--rc-py", Some(&px(f64::from(e.client_y()))));
        set_style(&host, "--rc-pr", Some(&px(t::round(clamp(width * 0.22, 180.0, 420.0)))));
        set_style(&host, "--rc-pa", Some("1"));
        if let Some(old) = timer.take() {
            old.clear();
        }
        let host = host.clone();
        timer.set(set_timeout_with_handle(move || set_style(&host, "--rc-pa", None), Duration::from_millis(2500)).ok());
    }));
}

pub fn attach(ctx: &Rc<Ctx>, root: &HtmlElement, tape: &Mounted, listeners: &mut Vec<Listener>, held: &mut Held) {
    arc_ball(root, tape, held);
    lean(root, listeners, held);
    clocks(root, held);
    offices(ctx, root, tape, listeners);
    insights(ctx, root, tape, listeners, held);
    forms::contact(ctx, root, listeners, held);
    forms::apply(ctx, root, listeners, held);
    ink(root, listeners);
    if let Some(article) = find::<Element>(root, ".rc-art") {
        let handle = tape.handle();
        let measure = {
            let article = article.clone();
            move || {
                columns(&article);
                // The rail's readout names the page under its marker: ask it again.
                handle.update();
            }
        };
        measure();
        resize_of(&[&article], measure.clone(), held);
        super::when_fonts_ready(measure);
    }
}
