//! The tape's behaviour on the server's markup (`components/rmh-capital/tape/useTape.ts`, which says what each rule is
//! for). The document never scrolls; the tape's scroller does, sideways, and every ordinary input moves it.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    DomRect, Element, Event, FocusEvent, HtmlElement, IntersectionObserver, IntersectionObserverEntry,
    IntersectionObserverInit, KeyboardEvent, MouseEvent, MutationObserver, MutationObserverInit, ResizeObserver,
    ScrollBehavior, ScrollToOptions, WheelEvent,
};

use super::super::dom::{self, Listener, all, find, number, on, parsed, passive, px, set_attr, set_style};
use super::super::motion::{computed, media, motion_still};
use super::Ctx;
use crate::calc::capital::tape::{self as t, Block, Move, Pages, clamp};

type Followers = RefCell<Vec<Rc<dyn Fn(&State)>>>;

pub const COARSE: &str = "(pointer: coarse)";
const FIELD: &str = "input, textarea, select, [contenteditable=\"\"], [contenteditable=\"true\"], [role=\"dialog\"]";
const ARROW_OWNERS: &str = "[role=\"tablist\"], [role=\"listbox\"], [role=\"radiogroup\"], [role=\"slider\"], [role=\"menu\"], [role=\"grid\"]";
const PANEL_STEP: f64 = 64.0;
const FOCUS_MARGIN: f64 = 32.0;
const STACK_FOCUS_MARGIN: f64 = 72.0;
const STACK_FOOT: f64 = 32.0;
const WHEEL_IDLE: i32 = 150;
const NOT_READ: &str = "[aria-hidden=\"true\"], .rc-tick, .rc-visually-hidden, script, style";
const READING_BOXES: &str = ":is(img, figure, [data-rc-scene], [data-rc-block], .rc-deals-slip)";
const TICKET: &str = ".rc-deals-slip";
const BLOCK_JOIN: f64 = 12.0;

/// A stack as the rail and the scenes follow it.
#[derive(Clone, PartialEq)]
pub struct StackState {
    pub id: String,
    pub current: usize,
}

#[derive(Clone, PartialEq)]
pub struct ChapterState {
    pub id: String,
    pub path: String,
    pub label: String,
    pub start: f64,
    pub end: f64,
}

/// The tape's state, told to everything that follows it on every update.
#[derive(Clone, Default)]
pub struct State {
    pub pos: f64,
    pub max: f64,
    pub progress: f64,
    pub viewport: f64,
    pub at_end: bool,
    pub stacks: Vec<StackState>,
    pub chapter: String,
    pub chapters: Vec<ChapterState>,
    pub stops: Vec<f64>,
    /// The marker's offset from the screen's inline start.
    pub mark: f64,
    pub readout: String,
    pub stop: usize,
    pub stop_count: usize,
    /// Grows each time the tape is measured anew.
    pub measured: u32,
    pub ground_deep: bool,
}

struct ChapterRef {
    el: HtmlElement,
    id: String,
    path: String,
    label: String,
    tone: String,
    start: f64,
    end: f64,
    /// Where the marker enters it.
    mark: f64,
}

struct StackRef {
    el: HtmlElement,
    id: String,
    win: Option<HtmlElement>,
    col: Option<HtmlElement>,
    items: Vec<HtmlElement>,
    links: Vec<Element>,
    ylabel: String,
    cards: bool,
    mark: t::Stack,
    pinned: bool,
    heights: Vec<f64>,
    ntops: Vec<f64>,
    npad: f64,
    /// Native mode: each item's own blocks, as (top, bottom) from the item's top.
    nparts: Vec<Vec<(f64, f64)>>,
    nslack: f64,
    nroom: f64,
    want_top: f64,
    want: Option<usize>,
    sp: f64,
    current: Option<usize>,
    cut: f64,
    head_cut: f64,
}

struct NativeRest {
    top: f64,
    item: usize,
    until: Option<usize>,
}

struct Tween {
    from: f64,
    to: f64,
    started: Option<f64>,
    ms: f64,
    /// A link's travel eases in and out and then calls back.
    travel: bool,
    done: Option<Box<dyn FnOnce()>>,
    id: u32,
}

/// Where the reader is, in terms that survive a re-layout.
enum Place {
    Item { el: HtmlElement, item: usize, d: f64, pinned: bool },
    Stop { el: HtmlElement },
    Share { el: HtmlElement, f: f64 },
}

#[derive(Default)]
struct Geometry {
    panel_els: Vec<HtmlElement>,
    panels: Vec<t::Panel>,
    stops: Vec<f64>,
    panel_stops: Vec<f64>,
    inner_snaps: Vec<f64>,
    counted: Vec<f64>,
    rests: Option<Vec<f64>>,
    pages: Vec<Pages>,
    blocks: Vec<Block>,
    tickets: Vec<(f64, f64, f64)>,
    tall_spans: Vec<(HtmlElement, Vec<Block>)>,
    /// Each panel's ground: 0 paper, 1 tint, 2 deep.
    tones: Vec<u8>,
}

pub struct Engine {
    ctx: Rc<Ctx>,
    tape: HtmlElement,
    scroller: HtmlElement,
    track: HtmlElement,
    root: HtmlElement,
    rail: Option<HtmlElement>,
    mark_el: Option<HtmlElement>,
    out: Option<Element>,
    count_el: Option<Element>,
    counts: bool,
    back_el: Option<Element>,
    fwd_el: Option<Element>,
    sign: f64,
    max: f64,
    mark_px: f64,
    viewport: f64,
    track_left: f64,
    track_right: f64,
    g: Geometry,
    stacks: Vec<StackRef>,
    end_el: Option<HtmlElement>,
    end_start: f64,
    chapters: Vec<ChapterRef>,
    coarse: bool,
    tween: Option<Tween>,
    tweens: u32,
    target: f64,
    focus_aim: Option<(f64, f64)>,
    hold: Option<String>,
    wrote: f64,
    last_ground: Option<bool>,
    last_pinned: bool,
    last_end: bool,
    last_chapter: String,
    wheel_dir: f64,
    idle: Option<i32>,
    measured: u32,
    listening_native: Vec<(HtmlElement, Listener)>,
}

/// The mounted tape: it lives while this does.
pub struct Mounted {
    engine: Rc<RefCell<Engine>>,
    listeners: Vec<Listener>,
    resize: Option<ResizeObserver>,
    mutations: Vec<MutationObserver>,
    seen: Vec<IntersectionObserver>,
    alive: Rc<Cell<bool>>,
    followers: Rc<Followers>,
    last: Rc<RefCell<State>>,
}

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn styled(el: &Element, property: &str) -> String {
    computed(el, None, property)
}

fn css_px(el: &Element, property: &str) -> f64 {
    parsed(&styled(el, property))
}

fn rect(el: &Element) -> DomRect {
    el.get_bounding_client_rect()
}

fn fixed(v: f64, scale: f64) -> String {
    number(t::round(v * scale) / scale)
}

fn attr_num(el: &Element, name: &str) -> Option<f64> {
    let value = el.get_attribute(name).filter(|v| !v.is_empty())?;
    let n = js_sys::Number::from(JsValue::from_str(&value)).value_of();
    n.is_finite().then_some(n)
}

fn attr_text(el: &Element, name: &str) -> Option<String> {
    el.get_attribute(name).filter(|v| !v.is_empty())
}

fn child(el: &Element, class: &str) -> Option<HtmlElement> {
    find(el, &[":scope > ", class].concat())
}

fn holds(outer: &Element, inner: &Element) -> bool {
    outer.contains(Some(inner.unchecked_ref()))
}

fn same(a: &Element, b: &Element) -> bool {
    a == b
}

fn inside(el: &Element, selector: &str) -> bool {
    el.closest(selector).ok().flatten().is_some()
}

fn text_of(node: &web_sys::Node) -> bool {
    node.text_content().is_some_and(|text| !text.trim().is_empty())
}

/// Every non-empty text node under `el` with its parent element.
fn texts(el: &Element) -> Vec<(web_sys::Node, Element)> {
    let mut out = Vec::new();
    // 4 is NodeFilter.SHOW_TEXT.
    let Ok(walker) = document().create_tree_walker_with_what_to_show(el, 4) else { return out };
    while let Ok(Some(node)) = walker.next_node() {
        if let Some(parent) = node.parent_element()
            && text_of(&node)
        {
            out.push((node, parent));
        }
    }
    out
}

fn line_rects(range: &web_sys::Range, node: &web_sys::Node) -> Vec<DomRect> {
    let _ = range.select_node_contents(node);
    let Some(rects) = range.get_client_rects() else { return Vec::new() };
    (0..rects.length()).filter_map(|i| rects.get(i)).collect()
}

/// Whether something between `el` and `stop` can scroll vertically by `dy`.
fn inner_scrolls(el: Option<Element>, stop: &Element, dy: f64, skip: impl Fn(&Element) -> bool) -> bool {
    let mut at = el;
    while let Some(n) = at.filter(|n| !same(n, stop)) {
        if !skip(&n) && scrolls(&n, dy) {
            return true;
        }
        at = n.parent_element();
    }
    false
}

fn scrolls(el: &Element, dy: f64) -> bool {
    let overflow = styled(el, "overflow-y");
    (overflow == "auto" || overflow == "scroll")
        && t::can_scroll_by(
            f64::from(el.scroll_top()),
            f64::from(el.client_height()),
            f64::from(el.scroll_height()),
            dy,
        )
}

fn scroll_top_to(el: &Element, top: f64, smooth: bool) {
    let options = ScrollToOptions::new();
    options.set_top(top);
    options.set_behavior(if smooth { ScrollBehavior::Smooth } else { ScrollBehavior::Instant });
    el.scroll_to_with_scroll_to_options(&options);
}

impl Engine {
    fn pos(&self) -> f64 {
        t::to_logical(f64::from(self.scroller.scroll_left()), self.sign)
    }

    /// An element's inline start, logical px from the track's.
    fn start_of(&self, r: &DomRect) -> f64 {
        if self.sign > 0.0 { r.left() - self.track_left } else { self.track_right - r.right() }
    }

    fn put(&mut self, left: f64) {
        let options = ScrollToOptions::new();
        options.set_left(left);
        options.set_behavior(ScrollBehavior::Instant);
        self.scroller.scroll_to_with_scroll_to_options(&options);
        self.wrote = if self.sign > 0.0 { clamp(left, 0.0, self.max) } else { clamp(left, -self.max, 0.0) };
    }

    fn put_logical(&mut self, pos: f64) {
        self.put(pos * self.sign);
    }

    fn live_stacks(&self) -> Vec<t::Stack> {
        self.stacks.iter().map(|s| s.mark.clone()).collect()
    }

    fn read_stacks(&mut self) {
        let mut old: Vec<StackRef> = std::mem::take(&mut self.stacks);
        let els: Vec<HtmlElement> = all(&self.track, "[data-rc-stack]");
        for el in els {
            let previous = old.iter().position(|s| same(&s.el, &el)).map(|i| old.swap_remove(i));
            let frame = child(&el, ".rc-stack-frame");
            let win: Option<HtmlElement> = find(&el, ".rc-stack-window");
            let col: Option<HtmlElement> = find(&el, ".rc-stack-col");
            let items: Vec<HtmlElement> = col.as_ref().map_or_else(Vec::new, |c| all(c, ":scope > [data-rc-item]"));
            let links: Vec<Element> = all(&el, ".rc-stack-index a");
            let marks: Vec<HtmlElement> = all(&el, ".rc-stack-y > i");
            let kind = el.get_attribute("data-rc-stack").unwrap_or_default();
            let cards = kind == "cards";
            // CSS decides the mode: pinned when the frame is sticky, native vertical scroll otherwise.
            let sticky =
                frame.as_ref().is_some_and(|f| styled(f, "position") == "sticky") && win.is_some() && col.is_some();
            let mut mark = t::Stack { cards, ..t::Stack::default() };
            let win_h = win.as_ref().map_or(0.0, |w| f64::from(w.client_height()));
            let stage = kind == "scenes"
                || el
                    .query_selector(".rc-stack-head :is(svg, canvas, img, picture, [data-rc-scene])")
                    .ok()
                    .flatten()
                    .is_some();
            let mut run = 0.0;
            if sticky && let Some(col) = &col {
                if cards {
                    if items.len() > 1 {
                        mark.over = t::round((items.len() - 1) as f64 * (self.viewport * 0.5).max(480.0));
                    }
                    run = mark.over;
                } else {
                    let geo: Vec<t::Item> = items
                        .iter()
                        .map(|it| t::Item {
                            top: f64::from(it.offset_top()),
                            h: Some(f64::from(it.offset_height())),
                            ..t::Item::default()
                        })
                        .collect();
                    let col_h = f64::from(col.offset_height());
                    let shifts = t::shifts(&geo, col_h, win_h, STACK_FOOT);
                    mark.over = t::over(col_h, win_h, shifts.last().copied().unwrap_or(0.0), t::held(&shifts));
                    run = t::round(mark.over);
                    mark.tail = t::tail(&shifts);
                    if !stage {
                        mark.keep = Some(t::keeps(&geo, &shifts, win_h, STACK_FOOT));
                    }
                    mark.shifts = Some(shifts);
                }
                if run > 0.0 {
                    let pitch = match (el.get_attribute("data-rc-pace").as_deref(), items.first(), items.last()) {
                        (Some("rows"), Some(first), Some(last)) if items.len() > 1 => {
                            f64::from(last.offset_top() - first.offset_top()) / (items.len() - 1) as f64
                        }
                        _ => 0.0,
                    };
                    let none = el.get_attribute("data-rc-hold").as_deref() == Some("none");
                    (mark.hold, mark.gap) = t::hold(mark.tail, self.viewport, stage, pitch, none);
                    run += mark.hold;
                }
            }
            if run > 0.0 {
                set_style(&el, "--rc-run", Some(&px(run)));
                set_style(&el, "--rc-over", Some(&px(mark.over)));
            } else {
                for name in ["--rc-run", "--rc-over", "--rc-sp"] {
                    set_style(&el, name, None);
                }
            }
            mark.run = run;
            mark.win = win_h;
            mark.stage = stage;
            mark.items = items
                .iter()
                .enumerate()
                .map(|(i, it)| t::Item {
                    top: if cards {
                        let n = items.len();
                        (if n > 1 { i as f64 / (n - 1) as f64 * mark.over } else { 0.0 }) + t::ITEM_LEAD
                    } else {
                        f64::from(it.offset_top())
                    },
                    h: (!cards).then(|| f64::from(it.offset_height())),
                    tick: attr_text(it, "data-tick"),
                    x: attr_num(it, "data-x"),
                })
                .collect();
            for (i, m) in marks.iter().enumerate() {
                if i < mark.items.len() && mark.over > 0.0 {
                    let f = fixed(t::item_translate(&mark, i) / mark.over, 1e4);
                    set_style(m, "--f", Some(&f));
                }
            }
            // Native mode: the items' places in the stack's own scroll box.
            let frame_top = frame.as_ref().map_or(0.0, |f| f64::from(f.offset_top()));
            let ntops: Vec<f64> = if sticky {
                Vec::new()
            } else {
                items.iter().map(|it| frame_top + f64::from(it.offset_top())).collect()
            };
            let native_frame = frame.as_ref().filter(|_| !sticky);
            let stuck = native_frame.is_some()
                && stage
                && items.len() > 1
                && styled(&find::<Element>(&el, ".rc-stack-aside").unwrap_or_else(|| el.clone().into()), "position")
                    == "sticky";
            let npad = if stuck {
                ntops.first().copied().unwrap_or(0.0)
            } else {
                native_frame.map_or(0.0, |f| css_px(f, "padding-block-start"))
            };
            let nslack = match native_frame {
                Some(f) if !stuck => (npad - parsed(&styled(f, "--rc-bt")) - 24.0).max(0.0),
                _ => 0.0,
            };
            let nroom =
                native_frame.map_or(0.0, |f| f64::from(el.client_height()) - css_px(f, "padding-block-end") - 20.0);
            let nparts = if sticky {
                Vec::new()
            } else {
                items
                    .iter()
                    .map(|it| {
                        let t0 = rect(it).top();
                        let children = it.children();
                        (0..children.length())
                            .filter_map(|i| children.item(i))
                            .map(|c| {
                                let r = rect(&c);
                                (r.top() - t0, r.bottom() - t0)
                            })
                            .collect()
                    })
                    .collect()
            };
            let heights = items.iter().map(|it| f64::from(it.offset_height())).collect();
            let ylabel = attr_text(&el, "data-ylabel").or_else(|| attr_text(&el, "data-tick")).unwrap_or_default();
            let p = previous;
            self.stacks.push(StackRef {
                id: el.id(),
                win,
                col,
                items,
                links,
                ylabel,
                cards,
                pinned: run > 0.0,
                mark,
                heights,
                ntops,
                npad,
                nparts,
                nslack,
                nroom,
                want_top: p.as_ref().map_or(-1.0, |p| p.want_top),
                want: p.as_ref().and_then(|p| p.want),
                sp: p.as_ref().map_or(-1.0, |p| p.sp),
                current: p.as_ref().and_then(|p| p.current),
                cut: p.as_ref().map_or(-1.0, |p| p.cut),
                head_cut: p.as_ref().map_or(-1.0, |p| p.head_cut),
                el,
            });
        }
        // Native mode: tail room under the column so the last rests can head the box too.
        for s in &self.stacks {
            let had = parsed(&s.el.style().get_property_value("--rc-tail").unwrap_or_default());
            let mut tail = 0.0;
            if !s.pinned && s.ntops.len() > 1 {
                let need = native_rests(s, f64::INFINITY).iter().fold(0.0_f64, |m, r| m.max(r.top));
                tail = (need - (native_max(s) - had)).ceil().max(0.0);
            }
            if tail != had {
                set_style(&s.el, "--rc-tail", (tail > 0.0).then(|| px(tail)).as_deref());
            }
        }
    }

    /// The logical extents of reading blocks: text by its lines, pictures and tickets by their boxes.
    fn read_blocks(&mut self) -> Vec<Block> {
        let mut out: Vec<Block> = Vec::new();
        let Ok(range) = document().create_range() else { return out };
        let track: Element = self.track.clone().into();
        // A box that scrolls sideways inside a panel shows only its own width.
        let clip = |el: &Element| -> Option<Block> {
            let mut at = el.parent_element();
            while let Some(up) = at.filter(|up| !same(up, &track) && holds(&track, up)) {
                if styled(&up, "overflow-x") != "visible"
                    && !up.matches("[data-rc-panel], .rc-stack-window").unwrap_or(false)
                {
                    let r = rect(&up);
                    let a = self.start_of(&r);
                    return Some((a, a + r.width()));
                }
                at = up.parent_element();
            }
            None
        };
        let held = |el: &Element, a: f64, b: f64| -> Option<Block> {
            let Some((lo, hi)) = clip(el) else { return Some((a, b)) };
            let (lo, hi) = (a.max(lo), b.min(hi));
            (hi - lo >= 2.0).then_some((lo, hi))
        };
        // Inside a stack the frame moves with the tape, so its blocks are put where the frame is at the run's ends.
        let place = |out: &mut Vec<Block>, el: &Element, a: f64, b: f64| {
            let stack = el
                .closest("[data-rc-stack]")
                .ok()
                .flatten()
                .and_then(|st| self.stacks.iter().find(|s| same(&s.el, &st)));
            let Some(s) = stack else {
                out.push((a, b));
                return;
            };
            let f0 = child(&s.el, ".rc-stack-frame").map_or(s.mark.start, |f| self.start_of(&rect(&f)));
            let o = s.mark.start - f0;
            out.push((a + o, b + o));
            let travel = t::travel(&s.mark);
            if s.mark.run > 0.0 && (s.mark.hold == 0.0 || (s.mark.tail > 0 && s.mark.stage)) {
                out.push((a + o + s.mark.run, b + o + s.mark.run));
            }
            if s.mark.hold > 0.0 && travel > 0.0 {
                out.push((a + o + travel, b + o + travel));
            }
        };
        let mut tickets = Vec::new();
        for el in all::<Element>(&self.track, READING_BOXES) {
            if inside(&el, "[aria-hidden=\"true\"], .rc-tick") {
                continue;
            }
            let r = rect(&el);
            if r.width() < 2.0 || r.height() < 2.0 {
                continue;
            }
            let a = self.start_of(&r);
            let Some((lo, hi)) = held(&el, a, a + r.width()) else { continue };
            let before = out.len();
            place(&mut out, &el, lo, hi);
            if el.matches(TICKET).unwrap_or(false) {
                let panel = el.closest("[data-rc-panel]").ok().flatten().unwrap_or_else(|| el.clone());
                let pad = css_px(&panel, "padding-inline-start");
                tickets.extend(out[before..].iter().map(|&(a, b)| (a, b, pad)));
            }
        }
        for (node, el) in texts(&track) {
            if inside(&el, NOT_READ) {
                continue;
            }
            let mut spans: Vec<Block> = line_rects(&range, &node)
                .into_iter()
                .filter(|r| r.width() >= 2.0 && r.height() >= 2.0)
                .map(|r| {
                    let a = self.start_of(&r);
                    (a, a + r.width())
                })
                .collect();
            spans.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut joined: Vec<Block> = Vec::new();
            for sp in spans {
                match joined.last_mut() {
                    Some(cur) if sp.0 <= cur.1 + BLOCK_JOIN => cur.1 = cur.1.max(sp.1),
                    _ => joined.push(sp),
                }
            }
            for (a, b) in joined {
                if let Some((lo, hi)) = held(&el, a, b) {
                    place(&mut out, &el, lo, hi);
                }
            }
        }
        self.g.tickets = tickets;
        out
    }

    /// The logical extent of a panel's own reading, or None where it has none or it is wider than a screen.
    fn own_extent(&self, el: &Element) -> Option<Block> {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let mut take = |r: DomRect| {
            if r.width() >= 2.0 && r.height() >= 2.0 {
                let a = self.start_of(&r);
                lo = lo.min(a);
                hi = hi.max(a + r.width());
            }
        };
        for b in all::<Element>(el, READING_BOXES) {
            if !inside(&b, NOT_READ) {
                take(rect(&b));
            }
        }
        let range = document().create_range().ok()?;
        for (node, parent) in texts(el) {
            if !inside(&parent, NOT_READ) {
                line_rects(&range, &node).into_iter().for_each(&mut take);
            }
        }
        (lo.is_finite() && hi - lo <= self.viewport - 2.0 * t::EDGE_GUTTER).then_some((lo, hi))
    }

    fn ground_of(&self, el: &Element) -> u8 {
        let has = |name: &str| el.class_list().contains(name);
        if has("rc-tone-deep") {
            return 2;
        }
        if has("rc-tone-tint") {
            return 1;
        }
        let tone = el.closest("[data-rc-chapter]").ok().flatten().and_then(|c| c.get_attribute("data-rc-tone"));
        let tone = match tone.as_deref() {
            Some("deep") => 2,
            Some("tint") => 1,
            _ => return 0,
        };
        let bg = styled(el, "background-color");
        if bg == "transparent" || (bg.starts_with("rgba(") && bg.ends_with(", 0)")) { tone } else { 0 }
    }

    fn place_at(&self, p: f64) -> Option<Place> {
        let g = &self.g;
        let i = t::panel_at(&g.panels, p + self.mark_px)?;
        let el = g.panel_els.get(i).filter(|el| el.is_connected())?.clone();
        if let Some(s) = self.stacks.iter().find(|s| same(&s.el, &el) && s.items.len() > 1) {
            let item = if s.pinned { t::stack_current(&s.mark, p) } else { s.mark.at.unwrap_or(0) };
            let d = if s.pinned {
                t::stack_progress(p, &s.mark) * s.mark.over - t::item_translate(&s.mark, item)
            } else {
                0.0
            };
            if !s.pinned || (p >= s.mark.start - t::STOP_EPS && p <= s.mark.start + s.mark.run + t::STOP_EPS) {
                return Some(Place::Item { el, item, d, pinned: s.pinned });
            }
        }
        if let Some(st) = g.panel_stops.get(i)
            && st.is_finite()
            && (st - p).abs() <= t::STOP_EPS
        {
            return Some(Place::Stop { el });
        }
        let pm = g.panels.get(i)?;
        Some(Place::Share { el, f: (p + self.mark_px - pm.start) / pm.width.max(1.0) })
    }

    fn place_target(&mut self, place: &Place) -> Option<f64> {
        let el = match place {
            Place::Item { el, .. } | Place::Stop { el } | Place::Share { el, .. } => el,
        };
        let i = self.g.panel_els.iter().position(|p| same(p, el))?;
        let start = self.g.panels.get(i)?.start;
        let stop = self.g.panel_stops.get(i).copied().filter(|v| v.is_finite());
        Some(match *place {
            Place::Item { ref el, item, d, pinned } => {
                let s = self.stacks.iter_mut().find(|s| same(&s.el, el))?;
                let item = item.min(s.items.len().saturating_sub(1));
                if s.pinned && pinned && s.mark.over > 0.0 {
                    let to = s.mark.start
                        + clamp((t::item_translate(&s.mark, item) + d) / s.mark.over, 0.0, 1.0) * t::travel(&s.mark);
                    let own = t::item_stop(&s.mark, item);
                    return Some(if item > 0 && own > to + 0.5 && d <= 0.5 { own } else { to });
                }
                if s.pinned {
                    return Some(t::item_stop(&s.mark, item));
                }
                if pinned {
                    let top = native_top(s, item);
                    scroll_native_to(s, item, top, true);
                }
                stop.unwrap_or(start)
            }
            Place::Stop { .. } => stop.unwrap_or(start),
            Place::Share { f, .. } => start + f * self.g.panels.get(i)?.width - self.mark_px,
        })
    }

    fn overflow_off(&self, el: &Element, dy: f64) -> bool {
        if dy <= 0.0 {
            return false;
        }
        let Some((_, spans)) = self.g.tall_spans.iter().find(|(n, _)| same(n, el)) else { return false };
        let p = self.pos();
        !spans.iter().any(|&(a, b)| b > p + 8.0 && a < p + self.viewport - 8.0)
    }

    pub fn measure(&mut self) {
        // Where the reader is, read against the geometry as it was: a resize must not move them off their place.
        let before = self.pos();
        let place = if before > 0.0 { self.place_at(before) } else { None };
        self.sign = if styled(&self.scroller, "direction") == "rtl" { -1.0 } else { 1.0 };
        self.viewport = f64::from(self.scroller.client_width());
        let sr = rect(&self.scroller);
        self.mark_px = match &self.mark_el {
            Some(m) => {
                let mr = rect(m);
                if self.sign > 0.0 { mr.left() - sr.left() } else { sr.right() - mr.right() }
            }
            None => self.viewport * 0.3,
        };
        self.read_stacks();
        // Stacks first, then the panels: writing --rc-run changed every later panel's start.
        self.max = (f64::from(self.scroller.scroll_width()) - self.viewport).max(0.0);
        let tr = rect(&self.track);
        (self.track_left, self.track_right) = (tr.left(), tr.right());
        // A panel with no width is a layer laid over the tape, not a place on it.
        let els: Vec<HtmlElement> = all::<HtmlElement>(&self.track, "[data-rc-panel]")
            .into_iter()
            .filter(|el| el.offset_width() >= 1)
            .collect();
        self.end_el = find(&self.track, "[data-rc-end-panel]");
        let mut panels = Vec::with_capacity(els.len());
        for el in &els {
            let r = rect(el);
            let start = self.start_of(&r);
            let pad = css_px(el, "padding-inline-start");
            let stack = self.stacks.iter().position(|s| same(&s.el, el));
            if let Some(s) = stack.and_then(|i| self.stacks.get_mut(i)) {
                s.mark.start = start;
            }
            panels.push(t::Panel {
                start,
                anchor: start + pad,
                width: r.width(),
                tick: attr_text(el, "data-tick"),
                x: attr_num(el, "data-x"),
                x_end: attr_num(el, "data-x-end"),
                stop: el.get_attribute("data-stop").as_deref() == Some("1"),
                stack,
                edge: el.get_attribute("data-rc-rest").as_deref() == Some("edge"),
            });
        }
        self.g.panels = panels;
        self.g.panel_els = els;
        self.end_start = self
            .end_el
            .as_ref()
            .and_then(|end| self.g.panel_els.iter().position(|p| same(p, end)))
            .map_or(f64::INFINITY, |i| self.g.panels[i].start);
        self.chapters = all::<HtmlElement>(&self.track, "[data-rc-chapter]")
            .into_iter()
            .map(|el| {
                let r = rect(&el);
                let start = self.start_of(&r);
                let mark =
                    self.g.panel_els.iter().position(|p| holds(&el, p)).map_or(start, |i| self.g.panels[i].anchor);
                let data = |name: &str| el.get_attribute(name).unwrap_or_default();
                ChapterRef {
                    id: data("data-rc-chapter"),
                    path: data("data-path"),
                    label: data("data-label"),
                    tone: el.get_attribute("data-rc-tone").unwrap_or_else(|| "paper".into()),
                    start,
                    end: start + r.width(),
                    mark,
                    el,
                }
            })
            .collect();
        // A panel whose content runs past its content box is marked tall; on a short screen it scrolls down.
        let mut tall_spans = Vec::new();
        for (i, el) in self.g.panel_els.iter().enumerate() {
            if self.g.panels[i].stack.is_some() {
                continue;
            }
            let pb = css_px(el, "padding-block-end");
            let height = f64::from(el.client_height());
            let tall = el.scroll_height() > el.client_height() + 2 || content_bottom(el) > height - pb + 2.0;
            if tall != el.has_attribute("data-rc-tall") {
                let _ = el.toggle_attribute("data-rc-tall");
            }
            if tall && rect(el).width() > self.viewport + 2.0 {
                tall_spans.push((el.clone(), self.overflow_spans(el, pb)));
            }
        }
        self.g.tall_spans = tall_spans;
        self.g.tones = self.g.panel_els.iter().map(|el| self.ground_of(el)).collect();
        self.g.blocks = self.read_blocks();
        self.coarse = media(COARSE);
        self.place_stops();
        self.g.rests = None;
        self.measured += 1;
        // Moved by something else since the engine last wrote: let go.
        if self.hold.is_some()
            && !self.wrote.is_nan()
            && !t::engine_scrolled(f64::from(self.scroller.scroll_left()), self.wrote)
        {
            self.hold = None;
        }
        let held = self.hold.as_ref().and_then(|id| self.chapters.iter().find(|c| &c.id == id)).map(|c| c.start);
        if let Some(start) = held {
            let to = clamp(start, 0.0, self.max);
            if (to - self.pos()).abs() > 0.5 {
                self.put_logical(to);
            }
        } else if let Some(place) = place.filter(|_| self.tween.is_none())
            && let Some(want) = self.place_target(&place)
        {
            let to = clamp(want, 0.0, self.max);
            if (to - self.pos()).abs() > 1.0 {
                self.put_logical(to);
            }
        }
    }

    fn overflow_spans(&self, el: &HtmlElement, pb: f64) -> Vec<Block> {
        let top = rect(el).top();
        let foot = f64::from(el.client_height()) - pb + 2.0;
        let scrolled = f64::from(el.scroll_top());
        all::<Element>(el, "*")
            .into_iter()
            .filter_map(|c| {
                if c.child_element_count() > 0 && !c.matches("img, svg, canvas, figure").unwrap_or(false) {
                    return None;
                }
                if inside(&c, "svg") && !c.matches("svg").unwrap_or(false) {
                    return None;
                }
                let r = rect(&c);
                if r.width() < 1.0 || r.height() < 1.0 || r.bottom() - top + scrolled <= foot {
                    return None;
                }
                let a = self.start_of(&r);
                Some((a, a + r.width()))
            })
            .collect()
    }

    /// The stops, from the panels, the stacks and the reading blocks.
    fn place_stops(&mut self) {
        let viewport = self.viewport;
        let mark = self.mark_px;
        let max = self.max;
        let coarse = self.coarse;
        let lead = if coarse { 0.0 } else { mark };
        let stacks = self.live_stacks();
        let n = self.g.panels.len();
        let mut panel_stops = vec![f64::NAN; n];
        // Each panel's stop stays an eighth of a screen past the one before it.
        let mut last = f64::NEG_INFINITY;
        let min_hop = viewport * 0.12;
        let panels = self.g.panels.clone();
        let mut stops = t::stop_targets(&panels, viewport, lead, max, &stacks, |at, p, i| {
            let tones = &self.g.tones;
            let previous = if i > 0 { tones.get(i - 1) } else { tones.get(i) };
            let want = if coarse || p.edge || previous != tones.get(i) || (i > 0 && panels[i - 1].stack.is_some()) {
                p.start
            } else {
                at
            };
            let slack = if coarse {
                viewport
            } else if p.x.is_some() {
                mark * 0.5
            } else {
                0.0
            };
            let s_lo = slack.min((p.anchor - p.start - 1.0).max(0.0));
            let s_hi = slack.min((p.width - mark - 1.0).max(0.0));
            let touch_lo = if coarse { p.start - viewport * 0.4 } else { f64::INFINITY };
            let lo = (at.min(p.anchor - mark).min(touch_lo) - s_lo).max(last + min_hop).max(0.0).min(max);
            let hi = lo.max(p.start + s_hi).min(max);
            let blocks = &self.g.blocks;
            let end = blocks
                .iter()
                .filter(|&&(a, b)| a >= p.start - 0.5 && b <= p.start + p.width + 0.5)
                .fold(f64::NEG_INFINITY, |m, &(_, b)| m.max(b));
            let whole = ((if end.is_finite() { end + t::EDGE_GUTTER } else { p.start + p.width }) - viewport).max(0.0);
            let wide_hi = max.min(p.start);
            let mut st = t::panel_stop(want, lo, hi, whole.max(last + min_hop), wide_hi, viewport, blocks, p.start);
            if coarse
                && let Some(own) = self.g.panel_els.get(i).and_then(|el| self.own_extent(el))
                && (own.0 < st + t::EDGE_GUTTER - 0.5 || own.1 > st + viewport - t::EDGE_GUTTER + 0.5)
            {
                let o_lo = (own.1 + t::EDGE_GUTTER - viewport).max(last + min_hop).max(0.0);
                let o_hi = max.min(own.0 - t::EDGE_GUTTER);
                if o_lo <= o_hi {
                    let shown = t::clean_stop(st, o_lo, o_hi, viewport, blocks);
                    if t::edge_cost(shown, viewport, blocks) == 0 {
                        last = shown;
                        panel_stops[i] = last;
                        return last;
                    }
                    st = st.min(o_hi).max(0.0);
                }
            }
            // Still cut, while the stop before is clean and shows this panel whole: the panel is read there.
            if last.is_finite()
                && t::edge_cost(st, viewport, blocks) != 0
                && last >= whole - 0.5
                && last <= wide_hi + 0.5
                && t::edge_cost(last, viewport, blocks) == 0
            {
                panel_stops[i] = last;
                return last;
            }
            last = st;
            panel_stops[i] = last;
            last
        });
        // A stack's own stop is its start.
        for (i, p) in panels.iter().enumerate() {
            if p.stop && p.stack.is_some() {
                panel_stops[i] = clamp(p.start, 0.0, max);
            }
        }
        let mut fixed_stops: Vec<f64> =
            panels.iter().filter(|p| p.stop && p.stack.is_some()).map(|p| clamp(p.start, 0.0, max)).collect();
        for s in &stacks {
            fixed_stops.extend(t::item_stops(s).into_iter().map(|x| clamp(x, 0.0, max)));
        }
        let boxes: Vec<Block> = Vec::new();
        let merged = t::merge_stops(&stops, &fixed_stops, viewport, &self.g.blocks, &boxes);
        let kept = t::rest_padding(&merged, &fixed_stops, viewport, &self.g.blocks, &boxes, &self.g.tickets);
        if merged.len() != stops.len() || kept != merged {
            for x in panel_stops.iter_mut().filter(|x| x.is_finite()) {
                let near = t::nearest_stop(&merged, *x);
                if let Some(to) = merged.iter().position(|&m| m == near).and_then(|i| kept.get(i)) {
                    *x = *to;
                }
            }
            stops = kept;
        }
        // Touch snaps to the stops themselves.
        for (i, el) in self.g.panel_els.iter().enumerate() {
            let st = panel_stops[i];
            let off = if coarse && st.is_finite() && panels[i].stack.is_none() {
                t::round(panels[i].start - st)
            } else {
                0.0
            };
            set_style(el, "scroll-margin-inline-start", (off != 0.0).then(|| px(off)).as_deref());
        }
        let mut snaps: Vec<f64> = Vec::new();
        if coarse {
            for el in all::<Element>(&self.track, "[data-rc-panel] *") {
                let align = styled(&el, "scroll-snap-align");
                if align == "none" || align.is_empty() || inside(&el, "[data-rc-stack]") {
                    continue;
                }
                // A row that scrolls sideways inside a panel snaps its own items, not the tape.
                let mut in_row = false;
                let mut a = el.parent_element();
                while let Some(up) = a {
                    if same(&up, &self.track) || up.has_attribute("data-rc-panel") {
                        break;
                    }
                    let ox = styled(&up, "overflow-x");
                    if ox == "auto" || ox == "scroll" {
                        in_row = true;
                        break;
                    }
                    a = up.parent_element();
                }
                let r = rect(&el);
                if in_row || r.width() < 1.0 {
                    continue;
                }
                let at = self.start_of(&r) - css_px(&el, "scroll-margin-inline-start");
                if at > 0.0 && at < max && !stops.iter().any(|st| (st - at).abs() < min_hop) {
                    snaps.push(at);
                }
            }
            // A panel wider than the screen rests at each of its screenfuls.
            for (i, p) in panels.iter().enumerate() {
                let end_panel = self.g.panel_els.get(i).is_some_and(|el| el.has_attribute("data-rc-end-panel"));
                if p.stack.is_some() || end_panel || p.width <= viewport * 1.2 {
                    continue;
                }
                let end = p.start + p.width;
                let own: Vec<f64> = snaps.iter().copied().filter(|&x| x > p.start && x < end).collect();
                let mut from = p.start;
                for _ in 0..12 {
                    let known = own.iter().copied().find(|&x| x > from + viewport * 0.25 && x <= from + viewport + 1.0);
                    let mut at = known.unwrap_or_else(|| (from + viewport).min(end - viewport));
                    if known.is_none() {
                        let blocks = &self.g.blocks;
                        if t::edge_cost(at, viewport, blocks) != 0 {
                            let lo = (from + viewport * 0.4).max(at - viewport / 3.0);
                            let clean = t::clean_stop(at, lo, at, viewport, blocks);
                            if t::edge_cost(clean, viewport, blocks) == 0 {
                                at = clean;
                            }
                        }
                        at = clamp(at, 0.0, max);
                        if at <= from + viewport * 0.25 {
                            break;
                        }
                        if !stops.iter().any(|st| (st - at).abs() < min_hop)
                            && !snaps.iter().any(|x| (x - at).abs() < min_hop)
                        {
                            snaps.push(at);
                        }
                    }
                    from = at;
                    if from + viewport >= end - 1.0 {
                        break;
                    }
                }
            }
        }
        snaps.sort_by(f64::total_cmp);
        let mut counted = stops.clone();
        if !snaps.is_empty() {
            counted.extend_from_slice(&snaps);
            counted.sort_by(f64::total_cmp);
        }
        // Paginated columns: where column 0 rests, and the distance between two columns.
        let pages = self
            .g
            .panel_els
            .iter()
            .enumerate()
            .filter_map(|(i, el)| {
                let pe: Element = find(el, "[data-rc-pitch]")?;
                let pitch = attr_num(&pe, "data-rc-pitch").filter(|&p| p > 0.0)?;
                let p = &panels[i];
                let origin = self.start_of(&rect(&pe)) - (p.anchor - p.start);
                Some(Pages { origin, pitch, end: p.start + p.width })
            })
            .collect();
        self.g.pages = pages;
        self.g.stops = stops;
        self.g.panel_stops = panel_stops;
        self.g.inner_snaps = snaps;
        self.g.counted = counted;
    }

    fn chapter_of(&self, p: f64) -> Option<usize> {
        let starts: Vec<f64> = self.chapters.iter().map(|c| c.mark).collect();
        t::chapter_at(&starts, p + self.mark_px)
    }

    fn update_stack(&mut self, i: usize, p: f64) -> (usize, bool) {
        let resting = self.tween.is_none() && self.g.stops.iter().any(|x| (x - p).abs() <= t::STOP_EPS);
        let viewport = self.viewport;
        let Some(s) = self.stacks.get_mut(i) else { return (0, false) };
        if !(s.mark.run > 0.0) {
            for it in &s.items {
                if !it.has_attribute("data-rc-seen") {
                    set_attr(it, "data-rc-seen", Some(""));
                }
            }
            if let Some(at) = s.mark.at {
                native_cut(s);
                set_current(s, Some(at));
                return (at, false);
            }
            set_current(s, None);
            return (0, false);
        }
        s.mark.at = None;
        let sp = t::stack_progress(p, &s.mark);
        if (sp - s.sp).abs() > 0.0001 {
            set_style(&s.el, "--rc-sp", Some(&fixed(sp, 1e4)));
            s.sp = sp;
        }
        let cur = t::stack_current(&s.mark, p);
        set_current(s, Some(cur));
        let on_screen = p > s.mark.start - viewport && p < s.mark.start + s.mark.run + viewport;
        if on_screen
            && !s.mark.cards
            && let Some(win) = &s.win
        {
            // The foot cut, only where the tape rests at a stop.
            let c = if resting {
                let geo: Vec<(f64, f64)> = s.mark.items.iter().zip(&s.heights).map(|(it, &h)| (it.top, h)).collect();
                t::foot_cut(&geo, sp * s.mark.over, s.mark.win, STACK_FOOT).unwrap_or(-1.0)
            } else {
                -1.0
            };
            if c != s.cut {
                s.cut = c;
                set_style(win, "--rc-cut", (c >= 0.0).then(|| px(c)).as_deref());
            }
        }
        if on_screen {
            let shown = sp * s.mark.over;
            for (k, it) in s.items.iter().enumerate() {
                if it.has_attribute("data-rc-seen") {
                    continue;
                }
                let top =
                    if s.mark.cards { if k == cur { 0.0 } else { f64::INFINITY } } else { s.mark.items[k].top - shown };
                if top < s.mark.win - 8.0 && top + s.heights.get(k).copied().unwrap_or(0.0) > 0.0 {
                    set_attr(it, "data-rc-seen", Some(""));
                }
            }
        }
        let held = p > s.mark.start + 0.5 && p < s.mark.start + s.mark.run - 0.5;
        (cur, held)
    }

    /// Native stacks: the item each one's own vertical scroll shows.
    fn read_native(&mut self) {
        for s in &mut self.stacks {
            if s.pinned || s.ntops.len() < 2 {
                if !s.pinned {
                    s.mark.at = None;
                }
                continue;
            }
            let tops: Vec<f64> = (0..s.ntops.len()).map(|i| native_top(s, i)).collect();
            let top = f64::from(s.el.scroll_top());
            s.mark.at = match s.want {
                Some(want) if (s.want_top - top).abs() < 2.0 => Some(want),
                _ => Some(t::current_at(&tops, top)),
            };
        }
    }

    fn count_at(&mut self, p: f64) -> (usize, usize) {
        if self.g.rests.is_none() {
            self.g.rests = Some(self.forward_rests());
        }
        let Some(rests) = &self.g.rests else { return (1, 0) };
        let mut at = t::stop_index(rests, p);
        let mut total = rests.len();
        for s in &self.stacks {
            let m = &s.mark;
            if s.pinned && m.stage && m.tail > 0 {
                for k in s.items.len().saturating_sub(m.tail)..s.items.len() {
                    let b = t::item_stop(m, k);
                    if k > 0 && p >= (t::item_stop(m, k - 1) + b) / 2.0 - 0.5 && p < b - t::STOP_EPS {
                        at += 1;
                    }
                }
            }
            if s.pinned || s.items.len() < 2 {
                continue;
            }
            let own = native_rests(s, native_max(s));
            total += own.len() - 1;
            if p > m.start + t::STOP_EPS {
                at += own.len() - 1;
            } else if p >= m.start - t::STOP_EPS {
                let top = f64::from(s.el.scroll_top());
                at += own.iter().skip(1).filter(|r| r.top <= top + 2.0).count();
            }
        }
        (at, total)
    }

    fn update(&mut self) -> State {
        self.read_native();
        let p = self.pos();
        let m = p + self.mark_px;
        let live = self.live_stacks();
        let chapter = self.chapter_of(p);
        let mut chapter_id = String::new();
        if let Some(c) = chapter.and_then(|i| self.chapters.get(i)) {
            chapter_id = c.id.clone();
            if c.id != self.last_chapter {
                self.last_chapter = c.id.clone();
                set_attr(&self.tape, "data-tone", Some(if c.tone == "deep" { "deep" } else { "paper" }));
            }
        }
        // At rest on a panel's stop, with the marker over that panel, the readout says the panel's own value.
        let mut mr = m;
        let mut near = f64::INFINITY;
        for (k, pk) in self.g.panels.iter().enumerate() {
            let st = self.g.panel_stops.get(k).copied().unwrap_or(f64::NAN);
            if !st.is_finite() || (st - p).abs() > t::STOP_EPS || pk.stack.is_some() {
                continue;
            }
            let over = m >= pk.start - 1.0 && m <= pk.start + pk.width + 1.0;
            let d = if over { -1.0 } else { (pk.anchor - m).abs() };
            if d < near {
                near = d;
                mr = pk.anchor;
            }
        }
        let read = self.ctx.readout(&chapter_id);
        let text = t::readout_at(&self.g.panels, mr, read.as_deref(), &live, self.mark_px);
        if let Some(out) = &self.out
            && !text.is_empty()
            && out.text_content().as_deref() != Some(text.as_str())
        {
            out.set_text_content(Some(&text));
        }
        let progress = t::progress(p, self.max);
        if let Some(rail) = &self.rail {
            set_style(rail, "--rc-progress", Some(&fixed(progress, 1e4)));
        }
        let deep =
            t::panel_under(&self.g.panels, p + self.viewport / 2.0).and_then(|i| self.g.tones.get(i)) == Some(&2);
        if self.last_ground != Some(deep) {
            self.last_ground = Some(deep);
            if let Some(rail) = &self.rail {
                set_attr(rail, "data-rc-ground", Some(if deep { "deep" } else { "paper" }));
            }
        }
        let (at, total) = self.count_at(p);
        if let Some(count) = self.count_el.as_ref().filter(|_| self.counts && total > 0) {
            let said =
                self.ctx.word("count").replace("{{n}}", &number(at as f64)).replace("{{total}}", &number(total as f64));
            if count.text_content().as_deref() != Some(said.as_str()) {
                count.set_text_content(Some(&said));
            }
        }
        for (el, off) in [(&self.back_el, p <= 1.0), (&self.fwd_el, p >= self.max - 1.0)] {
            if let Some(el) = el {
                set_attr(el, "aria-disabled", Some(if off { "true" } else { "false" }));
            }
        }
        let mut states = Vec::new();
        let mut pinned_label = None;
        for i in 0..self.stacks.len() {
            let (current, mid_run) = self.update_stack(i, p);
            let s = &self.stacks[i];
            states.push(StackState { id: s.id.clone(), current });
            let held = s.pinned && p >= s.mark.start - 1.0 && p <= s.mark.start + s.mark.run + 1.0;
            if held != s.el.has_attribute("data-rc-held") {
                let _ = s.el.toggle_attribute("data-rc-held");
            }
            if mid_run || held {
                pinned_label = Some(s.ylabel.clone());
            }
        }
        if pinned_label.is_some() != self.last_pinned {
            self.last_pinned = pinned_label.is_some();
            set_attr(&self.tape, "data-rc-pinned", self.last_pinned.then_some(""));
        }
        if let (Some(label), Some(el)) = (&pinned_label, find::<Element>(&self.tape, "[data-rc-ylabel]")) {
            el.set_text_content(Some(label));
        }
        let at_end = self.end_el.is_some() && m >= self.end_start - 1.0;
        if at_end != self.last_end {
            self.last_end = at_end;
            set_attr(&self.tape, "data-rc-end", at_end.then_some(""));
        }
        State {
            pos: p,
            max: self.max,
            progress,
            viewport: self.viewport,
            at_end,
            stacks: states,
            chapter: chapter_id,
            chapters: self
                .chapters
                .iter()
                .map(|c| ChapterState {
                    id: c.id.clone(),
                    path: c.path.clone(),
                    label: c.label.clone(),
                    start: c.start,
                    end: c.end,
                })
                .collect(),
            stops: self.g.stops.clone(),
            mark: self.mark_px,
            readout: text,
            stop: at,
            stop_count: total,
            measured: self.measured,
            ground_deep: deep,
        }
    }

    fn clear_idle(&mut self) {
        if let Some(id) = self.idle.take() {
            window().clear_timeout_with_handle(id);
        }
    }

    fn snap_off(&self, off: bool) {
        set_style(&self.scroller, "scroll-snap-type", off.then_some("none"));
    }

    fn stop_tween(&mut self) {
        self.clear_idle();
        self.snap_off(false);
        self.hold = None;
        self.tween = None;
        set_attr(&self.tape, "data-moving", None);
    }

    fn base(&self) -> f64 {
        if self.tween.is_some() { self.target } else { self.pos() }
    }

    fn forward_rests(&mut self) -> Vec<f64> {
        if !(self.max > 0.0) {
            return self.g.counted.clone();
        }
        let mut out = self.g.counted.clone();
        let mut b = 0.0;
        for _ in 0..1000 {
            if b >= self.max - t::STOP_EPS {
                break;
            }
            let to = self.tape_target(Move::Next, b);
            if !(to > b + 0.5) {
                break;
            }
            if !out.iter().any(|x| (x - to).abs() <= t::STOP_EPS) {
                out.push(to);
            }
            b = to;
        }
        out.sort_by(f64::total_cmp);
        out
    }

    /// Where one tape move from `b` rests.
    fn tape_target(&self, kind: Move, b: f64) -> f64 {
        let g = &self.g;
        let viewport = self.viewport;
        let plain = t::key_target(kind, b, &g.stops, self.max, f64::INFINITY, None);
        let dir = match kind {
            Move::Next => Some(1.0),
            Move::Previous => Some(-1.0),
            _ => None,
        };
        if self.coarse && dir.is_some() {
            let inner = if kind == Move::Next {
                g.inner_snaps.iter().copied().find(|&x| x > b + t::STOP_EPS && x < plain - t::STOP_EPS)
            } else {
                g.inner_snaps.iter().rev().copied().find(|&x| x < b - t::STOP_EPS && x > plain + t::STOP_EPS)
            };
            if let Some(inner) = inner {
                return inner;
            }
        }
        if !self.coarse
            && let Some(dir) = dir
        {
            let pg = g.pages.iter().find(|p| b >= p.origin - t::STOP_EPS && b <= p.end + t::STOP_EPS);
            if let Some(pg) = pg {
                return match t::page_hop(dir, b, t::page_reach(viewport), viewport, pg) {
                    Some(hop) if (hop - plain) * dir < -t::STOP_EPS => hop,
                    _ => plain,
                };
            }
        }
        let reach = if !self.coarse && dir.is_some() && t::skips_blocks(&g.blocks, b, plain, viewport) {
            t::page_reach(viewport)
        } else {
            f64::INFINITY
        };
        let mut to = t::key_target(kind, b, &g.stops, self.max, reach, Some((viewport, &g.blocks)));
        // A move cut short never leaves the end panel part on screen.
        let cap = self.end_start - viewport;
        let held_cap = self.stacks.iter().any(|s| {
            s.pinned && (s.mark.start + s.mark.run - cap).abs() <= t::STOP_EPS && b >= s.mark.start - t::STOP_EPS
        });
        if !held_cap && to > cap + t::STOP_EPS && to < self.end_start - t::STOP_EPS {
            to = if kind == Move::Next {
                if b < cap - t::STOP_EPS { cap } else { self.end_start }
            } else if b > self.end_start + t::STOP_EPS {
                self.end_start
            } else {
                cap.max(0.0)
            };
        }
        to
    }
}

fn set_current(s: &mut StackRef, cur: Option<usize>) {
    if cur == s.current {
        return;
    }
    for (i, it) in s.items.iter().enumerate() {
        set_attr(it, "data-rc-current", (Some(i) == cur).then_some(""));
    }
    for (i, a) in s.links.iter().enumerate() {
        set_attr(a, "aria-current", (Some(i) == cur).then_some("step"));
    }
    set_attr(&s.el, "data-rc-current", cur.map(|c| number(c as f64)).as_deref());
    s.current = cur;
}

fn content_bottom(el: &Element) -> f64 {
    let top = rect(el).top();
    let scrolled = f64::from(el.scroll_top());
    let children = el.children();
    let mut bottom: f64 = 0.0;
    for c in (0..children.length()).filter_map(|i| children.item(i)) {
        if c.class_list().contains("rc-tick") {
            continue;
        }
        let pos = styled(&c, "position");
        if pos == "absolute" || pos == "fixed" {
            continue;
        }
        let r = rect(&c);
        if r.height() > 0.0 {
            bottom = bottom.max(r.bottom() - top + scrolled);
        }
    }
    bottom
}

fn native_max(s: &StackRef) -> f64 {
    f64::from(s.el.scroll_height() - s.el.client_height()).max(0.0)
}

fn native_rest(s: &StackRef, i: usize, cap: f64) -> f64 {
    let Some(&top) = s.ntops.get(i) else { return 0.0 };
    let over = s.npad + s.heights.get(i).copied().unwrap_or(0.0) - s.nroom;
    let lift = if over > 0.0 { over.min(s.nslack) } else { 0.0 };
    clamp(top - s.npad + lift, 0.0, cap)
}

fn native_top(s: &StackRef, i: usize) -> f64 {
    if i == 0 { 0.0 } else { native_rest(s, i, native_max(s)) }
}

/// Native mode: every rest of the stack's own box, in order, from its start.
fn native_rests(s: &StackRef, cap: f64) -> Vec<NativeRest> {
    let mut out = vec![NativeRest { top: 0.0, item: 0, until: None }];
    let clear = (s.npad - s.nslack).max(0.0);
    let n = s.ntops.len();
    let add = |out: &mut Vec<NativeRest>, to: f64, item: usize| {
        let top = clamp(to, 0.0, cap);
        if let Some(last) = out.last_mut() {
            if (top - last.top).abs() < 2.0 {
                last.item = last.item.max(item);
            } else if top > last.top {
                out.push(NativeRest { top, item, until: None });
            }
        }
    };
    let height = |i: usize| s.heights.get(i).copied().unwrap_or(0.0);
    let end = |i: usize| s.ntops[i] + height(i);
    let cut_part = |u: usize, at: f64| {
        let start = s.ntops[u];
        s.nparts
            .get(u)
            .and_then(|parts| {
                parts.iter().find(|(t, b)| start + t - at > clear + 1.0 && start + b - at > s.nroom + 1.0)
            })
            .copied()
    };
    if s.mark.stage {
        // A drawing that follows the current item: every item rests at the top in turn.
        for i in 0..n {
            let start = s.ntops[i];
            let h = height(i);
            if i > 0 || start + h > s.nroom + 1.0 {
                add(&mut out, native_rest(s, i, cap), i);
            }
            let mut at = native_rest(s, i, f64::INFINITY);
            for _ in 0..8 {
                if start + h - at <= s.nroom + 8.0 {
                    break;
                }
                let Some(part) = cut_part(i, at) else { break };
                at = start + part.0 - clear;
                add(&mut out, at, i);
            }
        }
        return out;
    }
    let mut head = 0;
    let mut at = 0.0;
    let mut headed = false;
    for _ in 0..n * 8 {
        if head >= n {
            break;
        }
        let Some(u) = (head..n).find(|&i| end(i) - at > s.nroom + 8.0) else { break };
        if u == head && headed {
            if let Some(part) = cut_part(u, at) {
                at = s.ntops[u] + part.0 - clear;
                add(&mut out, at, u);
            } else {
                head = u + 1;
                headed = false;
            }
            continue;
        }
        at = native_rest(s, u, f64::INFINITY);
        add(&mut out, at, u);
        head = u;
        headed = true;
    }
    // The last rest alone would leave the box mostly empty.
    let room = s.nroom - clear;
    let fill = |b: usize, at: f64| (end(b) - at - clear) / room;
    for _ in 0..n {
        let len = out.len();
        if len < 2 {
            break;
        }
        let (l_item, p_item, p_top) = (out[len - 1].item, out[len - 2].item, out[len - 2].top);
        if l_item == 0 || l_item - 1 <= p_item || l_item == p_item {
            break;
        }
        let hd = l_item - 1;
        let at_l = native_rest(s, hd, f64::INFINITY);
        if end(n - 1) - at_l > s.nroom + 8.0 || at_l <= p_top + 2.0 {
            break;
        }
        let before = fill(hd, p_top).min(fill(n - 1, native_rest(s, l_item, f64::INFINITY)));
        let after = fill(hd - 1, p_top).min(fill(n - 1, at_l));
        if after <= before + 0.02 {
            break;
        }
        out[len - 1].item = hd;
        out[len - 1].top = clamp(at_l, 0.0, cap);
    }
    for k in 0..out.len().saturating_sub(1) {
        if out[k + 1].item > out[k].item {
            out[k].until = Some(out[k + 1].item);
        }
    }
    out
}

/// The box-relative top of the first block inside `el` that ends past `limit`.
fn first_cut(el: &Element, box_top: f64, limit: f64) -> Option<f64> {
    let children = el.children();
    for c in (0..children.length()).filter_map(|i| children.item(i)) {
        let r = rect(&c);
        if r.height() < 1.0 || r.bottom() - box_top <= limit + 1.0 {
            continue;
        }
        let inner = c.children();
        let holds_blocks =
            (0..inner.length()).filter_map(|i| inner.item(i)).any(|k| !styled(&k, "display").starts_with("inline"));
        let found = if holds_blocks { first_cut(&c, box_top, limit) } else { None };
        return Some(found.filter(|&v| v >= 0.0).unwrap_or(r.top() - box_top));
    }
    None
}

/// Native mode, at rest: where the foot's fade would cut text, the box is masked from there.
fn native_cut(s: &mut StackRef) {
    let mut c = -1.0;
    let mut hc = -1.0;
    let top = f64::from(s.el.scroll_top());
    let at_want = s.want.is_some() && (s.want_top - top).abs() < 2.0;
    let want = s.want.unwrap_or(0);
    if at_want
        && want > 0
        && top >= 1.0
        && !s.mark.stage
        && let Some(t) = s.ntops.get(want).map(|v| v - top)
        && t >= (s.npad - s.nslack).max(0.0) - 1.0
    {
        hc = t::round(t) - 8.0;
    }
    if hc != s.head_cut {
        s.head_cut = hc;
        set_style(&s.el, "--rc-head", (hc >= 0.0).then(|| px(hc)).as_deref());
    }
    if at_want || top < 1.0 {
        let read = if at_want { want } else { 0 };
        let clear = (s.npad - s.nslack).max(0.0);
        for i in 0..s.ntops.len() {
            let t0 = s.ntops[i] - top;
            let h = s.heights.get(i).copied().unwrap_or(0.0);
            if t0 >= f64::from(s.el.client_height()) {
                break;
            }
            if t0 + h <= s.nroom + 8.0 {
                continue;
            }
            if at_want && i <= read {
                break;
            }
            if i > read && h <= s.nroom - clear {
                c = t::round(t0);
            } else if let Some(item) = s.items.get(i) {
                let at = first_cut(item, rect(&s.el).top(), s.nroom).unwrap_or(-1.0);
                if at > t0.max(clear) + 1.0 {
                    c = t::round(at);
                }
            }
            break;
        }
        // An item that belongs to the next rest is not shown at this one.
        let own = native_rests(s, native_max(s));
        if let Some(until) = own.iter().find(|x| (x.top - top).abs() < 2.0).and_then(|r| r.until)
            && let Some(start) = s.ntops.get(until)
        {
            let at = t::round(start - top);
            if at > 0.0 && at < f64::from(s.el.client_height()) && (c < 0.0 || at < c) {
                c = at;
            }
        }
    }
    if c == s.cut {
        return;
    }
    s.cut = c;
    set_style(&s.el, "--rc-cut", (c >= 0.0).then(|| px(c)).as_deref());
}

fn scroll_native_to(s: &mut StackRef, i: usize, to: f64, instant: bool) {
    s.want = Some(i);
    s.want_top = to;
    if (f64::from(s.el.scroll_top()) - to).abs() < 1.0 {
        return;
    }
    scroll_top_to(&s.el, to, !(instant || motion_still()));
}

/// The things a tape does that reach outside the engine's borrow: told to followers, and the frames of a move.
impl Mounted {
    pub fn state(&self) -> State {
        self.last.borrow().clone()
    }

    pub fn follow(&self, run: impl Fn(&State) + 'static) {
        run(&self.state());
        self.followers.borrow_mut().push(Rc::new(run));
    }

    pub fn handle(&self) -> Handle {
        Handle {
            engine: Rc::downgrade(&self.engine),
            followers: Rc::downgrade(&self.followers),
            last: Rc::downgrade(&self.last),
            alive: self.alive.clone(),
        }
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.alive.set(false);
        self.listeners.clear();
        if let Some(r) = &self.resize {
            r.disconnect();
        }
        for m in &self.mutations {
            m.disconnect();
        }
        for s in &self.seen {
            s.disconnect();
        }
        if let Ok(mut e) = self.engine.try_borrow_mut() {
            e.stop_tween();
            e.listening_native.clear();
        }
    }
}

/// The tape's controls, for what moves it.
#[derive(Clone)]
pub struct Handle {
    engine: Weak<RefCell<Engine>>,
    followers: Weak<Followers>,
    last: Weak<RefCell<State>>,
    alive: Rc<Cell<bool>>,
}

impl Handle {
    /// Runs on the engine, if nothing else is running on it (an event its own write caused).
    fn with<R>(&self, run: impl FnOnce(&mut Engine) -> R) -> Option<R> {
        if !self.alive.get() {
            return None;
        }
        let engine = self.engine.upgrade()?;
        let mut engine = engine.try_borrow_mut().ok()?;
        Some(run(&mut engine))
    }

    pub fn update(&self) {
        let Some(state) = self.with(Engine::update) else { return };
        if let Some(last) = self.last.upgrade() {
            *last.borrow_mut() = state.clone();
        }
        let Some(followers) = self.followers.upgrade() else { return };
        let run = followers.borrow().clone();
        for follower in run {
            follower(&state);
        }
    }

    pub fn measure(&self) {
        self.with(|e| {
            e.measure();
            e.listen_native(self.clone());
        });
    }

    fn frame(&self, id: u32) {
        let handle = self.clone();
        request_animation_frame(move || handle.step_tween(id));
    }

    fn step_tween(&self, id: u32) {
        let step = self.with(|e| {
            let tween = e.tween.as_mut().filter(|t| t.id == id)?;
            let at = now();
            let started = *tween.started.get_or_insert(at);
            let f = clamp((at - started) / tween.ms, 0.0, 1.0);
            let eased = if tween.travel {
                if f < 0.5 { 8.0 * f * f * f * f } else { 1.0 - (-2.0 * f + 2.0).powi(4) / 2.0 }
            } else {
                1.0 - (1.0 - f).powi(4)
            };
            let pos = tween.from + (tween.to - tween.from) * eased;
            let done = f >= 1.0;
            let after = if done { e.tween.take() } else { None };
            e.put_logical(pos);
            if let Some(t) = &after {
                set_attr(&e.tape, "data-moving", None);
                if t.travel {
                    e.snap_off(false);
                }
            }
            Some((done, after.and_then(|t| t.done)))
        });
        match step.flatten() {
            Some((false, _)) => self.frame(id),
            Some((true, done)) => {
                self.update();
                if let Some(done) = done {
                    done();
                }
            }
            None => {}
        }
    }

    pub fn go(&self, to: f64) {
        let next = self.with(|e| {
            e.clear_idle();
            e.hold = None;
            e.target = clamp(to, 0.0, e.max);
            let still = motion_still();
            if media(COARSE) {
                // Native smooth scrolling keeps touch's scroll snapping intact.
                e.stop_tween();
                let options = ScrollToOptions::new();
                options.set_left(e.target * e.sign);
                options.set_behavior(if still { ScrollBehavior::Instant } else { ScrollBehavior::Smooth });
                e.scroller.scroll_to_with_scroll_to_options(&options);
                return None;
            }
            if still {
                e.stop_tween();
                let target = e.target;
                e.put_logical(target);
                return None;
            }
            let from = e.pos();
            e.tweens += 1;
            set_attr(&e.tape, "data-moving", Some(""));
            e.tween =
                Some(Tween { from, to: e.target, started: None, ms: 500.0, travel: false, done: None, id: e.tweens });
            Some(e.tweens)
        });
        if let Some(id) = next.flatten() {
            self.frame(id);
        }
    }

    /// A link's travel: one eased move, then `done`.
    pub fn travel_to(&self, to: f64, done: Box<dyn FnOnce()>) {
        let mut done = Some(done);
        let next = self.with(|e| {
            e.stop_tween();
            let dest = clamp(to, 0.0, e.max);
            e.target = dest;
            let from = e.pos();
            let seconds = if motion_still() { 0.0 } else { t::travel_duration(dest - from, e.viewport) };
            e.snap_off(true);
            if seconds == 0.0 {
                e.put_logical(dest);
                e.snap_off(false);
                return None;
            }
            e.tweens += 1;
            set_attr(&e.tape, "data-moving", Some(""));
            e.tween = Some(Tween {
                from,
                to: dest,
                started: None,
                ms: seconds * 1000.0,
                travel: true,
                done: done.take(),
                id: e.tweens,
            });
            Some(e.tweens)
        });
        match next.flatten() {
            Some(id) => self.frame(id),
            None => {
                self.update();
                if let Some(done) = done {
                    done();
                }
            }
        }
    }

    /// Eases to a chapter, or to the element `hash` names in it. False when the tape has no such chapter.
    pub fn travel(&self, chapter: &str, hash: Option<&str>, done: Box<dyn FnOnce()>) -> bool {
        let to = self.with(|e| {
            let c = e.chapters.iter().find(|c| c.id == chapter)?;
            let (el, start) = (c.el.clone(), c.start);
            let named = hash
                .and_then(|h| document().get_element_by_id(h))
                .filter(|n| holds(&el, n))
                .and_then(|n| n.dyn_into::<HtmlElement>().ok());
            Some(match named {
                Some(named) => target_of(e, &named),
                None => clamp(start, 0.0, e.max),
            })
        });
        match to.flatten() {
            Some(to) => {
                self.travel_to(to, done);
                true
            }
            None => false,
        }
    }

    pub fn travelling(&self) -> bool {
        self.with(|e| e.tween.as_ref().is_some_and(|t| t.travel)).unwrap_or(false)
    }

    pub fn position(&self) -> f64 {
        self.with(|e| e.pos()).unwrap_or(0.0)
    }

    /// Puts the tape at a logical position at once.
    pub fn jump(&self, pos: f64) {
        self.with(|e| {
            e.stop_tween();
            let to = clamp(pos, 0.0, e.max);
            e.put_logical(to);
            e.target = e.pos();
        });
        self.update();
    }

    pub fn to(&self, pos: f64, instant: bool) {
        if !instant {
            self.go(pos);
            return;
        }
        self.with(|e| {
            e.stop_tween();
            let to = clamp(pos, 0.0, e.max);
            e.put_logical(to);
            e.target = e.pos();
        });
    }

    pub fn nearest(&self, pos: f64) -> f64 {
        self.with(|e| {
            if e.g.rests.is_none() {
                e.g.rests = Some(e.forward_rests());
            }
            let at = clamp(pos, 0.0, e.max);
            match &e.g.rests {
                Some(rests) if !rests.is_empty() => t::nearest_stop(rests, at),
                _ => at,
            }
        })
        .unwrap_or(pos)
    }

    /// One stop on or back, or an end. A native stack on screen steps through its own items first.
    pub fn step(&self, kind: Move) {
        let stepping = kind == Move::Next || kind == Move::Previous;
        let inside_box =
            self.with(|e| {
                if !stepping {
                    return false;
                }
                let b = e.base();
                let max = e.max;
                let Some(s) = e.stacks.iter_mut().find(|s| {
                    !s.pinned && s.ntops.len() > 1 && (clamp(s.mark.start, 0.0, max) - b).abs() <= t::STOP_EPS
                }) else {
                    return false;
                };
                let top = f64::from(s.el.scroll_top());
                let own = native_rests(s, native_max(s));
                let r = if kind == Move::Next {
                    own.iter().find(|x| x.top > top + 1.0)
                } else {
                    own.iter().rev().find(|x| x.top < top - 1.0)
                };
                match r {
                    Some(r) => {
                        let (item, to) = (r.item, r.top);
                        scroll_native_to(s, item, to, false);
                        true
                    }
                    None => false,
                }
            });
        if inside_box == Some(true) {
            self.update();
            return;
        }
        let to = self.with(|e| {
            if !(e.max > 0.0) {
                return None;
            }
            let from = e.base();
            let to = e.tape_target(kind, from);
            let max = e.max;
            // Arriving at a native stack's start, its own box is set where the move leaves it.
            if stepping
                && (to - from).abs() > t::STOP_EPS
                && let Some(s) = e.stacks.iter_mut().find(|s| {
                    !s.pinned && s.ntops.len() > 1 && (clamp(s.mark.start, 0.0, max) - to).abs() <= t::STOP_EPS
                })
            {
                let own = native_rests(s, native_max(s));
                let r = if kind == Move::Previous { own.last() } else { own.first() };
                if let Some(r) = r {
                    let (item, top) = (r.item, r.top);
                    scroll_native_to(s, item, top, true);
                }
            }
            Some(to)
        });
        if let Some(to) = to.flatten() {
            self.go(to);
        }
    }

    fn settle_ground(&self) {
        let to = self.with(|e| {
            e.idle = None;
            if e.tween.as_ref().is_some_and(|t| t.travel) || e.max <= 0.0 {
                return None;
            }
            let at = e.base();
            if at >= e.max - 1.0 || e.g.stops.iter().any(|x| (x - at).abs() <= t::STOP_EPS) {
                return None;
            }
            if let Some(finish) = t::end_settle(at, e.viewport, e.end_start, &e.g.stops, e.wheel_dir) {
                return Some(finish);
            }
            let deep: Vec<bool> = e.g.tones.iter().map(|&t| t == 2).collect();
            let starts: Vec<f64> = e.g.panels.iter().map(|p| p.start).collect();
            let edges = t::ground_edges(&starts, &deep);
            let cost = t::edge_cost(at, e.viewport, &e.g.blocks);
            t::ground_snaps(at, e.viewport, &edges, e.max, e.wheel_dir)
                .into_iter()
                .find(|&c| t::edge_cost(c, e.viewport, &e.g.blocks) <= cost)
        });
        if let Some(to) = to.flatten() {
            self.go(to);
        }
    }

    fn on_scroll(&self) {
        let aim = self.with(|e| {
            if e.scroller.scroll_top() != 0 {
                e.scroller.set_scroll_top(0);
            }
            let mut again = None;
            if !t::engine_scrolled(f64::from(e.scroller.scroll_left()), e.wrote) {
                e.hold = None;
                if let Some((to, until)) = e.focus_aim.take()
                    && now() < until
                {
                    again = Some((to - e.pos()).abs() > 1.0).map(|far| far.then_some(to));
                } else if e.tween.is_some() {
                    // A running move would write its next frame over the reader's own scroll.
                    e.stop_tween();
                }
            }
            if e.tween.is_none() {
                e.target = e.pos();
            }
            again.flatten()
        });
        if let Some(to) = aim.flatten() {
            self.go(to);
        }
        self.update();
    }

    fn on_wheel(&self, event: &WheelEvent) {
        if event.default_prevented() || event.ctrl_key() {
            return;
        }
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if target.as_ref().is_some_and(|el| inside(el, "[role=\"dialog\"]")) {
            return;
        }
        let to = self.with(|e| {
            let mode = event.delta_mode();
            let dy = t::wheel_pixels(event.delta_y(), mode, e.viewport);
            let dx = t::wheel_pixels(event.delta_x(), mode, e.viewport);
            let root: Element = e.root.clone().into();
            let inner = inner_scrolls(target, &root, dy, |n| e.overflow_off(n, dy));
            if !t::takes_wheel(dx, dy, event.ctrl_key(), inner) {
                if dx.abs() > dy.abs() {
                    e.stop_tween();
                }
                return None;
            }
            if e.max <= 0.0 {
                return None;
            }
            event.prevent_default();
            e.wheel_dir = if dy < 0.0 { -1.0 } else { 1.0 };
            Some(e.base() + dy)
        });
        let Some(to) = to.flatten() else { return };
        self.go(to);
        // No wheel event for a moment: a strip of the ground the tape left, at a screen edge, is eased away.
        let handle = self.clone();
        self.with(|e| {
            if !e.coarse {
                let run = Closure::once_into_js(move || handle.settle_ground());
                e.idle = window()
                    .set_timeout_with_callback_and_timeout_and_arguments_0(run.unchecked_ref(), WHEEL_IDLE)
                    .ok();
            }
        });
    }

    fn on_key(&self, event: &KeyboardEvent) {
        if event.default_prevented() || event.alt_key() || event.ctrl_key() || event.meta_key() {
            return;
        }
        let el = event.target().and_then(|t| t.dyn_into::<HtmlElement>().ok());
        let Some((root, track)) = self.with(|e| (e.root.clone(), e.track.clone())) else { return };
        let loose = el.as_ref().is_none_or(|el| {
            let tag = el.tag_name();
            tag == "BODY" || tag == "HTML"
        });
        if !loose && !el.as_ref().is_some_and(|el| holds(&root, el)) {
            return;
        }
        if root.query_selector("[role=\"dialog\"]").ok().flatten().is_some() {
            return;
        }
        if el.as_ref().is_some_and(|el| el.is_content_editable() || inside(el, FIELD)) {
            return;
        }
        let key = event.key();
        let space = key == " " || key == "Spacebar";
        if event.shift_key() && !space {
            return;
        }
        if space && el.as_ref().is_some_and(|el| inside(el, "button, summary, [role=\"button\"]")) {
            return;
        }
        if key.starts_with("Arrow") && el.as_ref().is_some_and(|el| inside(el, ARROW_OWNERS)) {
            return;
        }
        // Up and down read a tall panel before they move the tape.
        if key == "ArrowDown" || key == "ArrowUp" {
            let dy = if key == "ArrowDown" { PANEL_STEP } else { -PANEL_STEP };
            let panel = self.with(|e| {
                let own: Option<Element> = el
                    .as_ref()
                    .filter(|el| holds(&track, el))
                    .and_then(|el| el.closest("[data-rc-panel]").ok().flatten());
                let panel = own.or_else(|| {
                    let i = t::panel_at(&e.g.panels, e.pos() + e.mark_px)?;
                    e.g.panel_els.get(i).map(|p| p.clone().into())
                })?;
                (scrolls(&panel, dy) && !e.overflow_off(&panel, dy)).then_some(panel)
            });
            if let Some(panel) = panel.flatten() {
                event.prevent_default();
                let options = ScrollToOptions::new();
                options.set_top(dy);
                options.set_behavior(if motion_still() { ScrollBehavior::Instant } else { ScrollBehavior::Smooth });
                panel.scroll_by_with_scroll_to_options(&options);
                return;
            }
        }
        let Some((sign, max, base, stops)) = self.with(|e| (e.sign, e.max, e.base(), e.g.stops.clone())) else {
            return;
        };
        let Some(mv) = t::key_move(&key, event.shift_key(), sign) else { return };
        if max <= 0.0 {
            return;
        }
        event.prevent_default();
        match mv {
            Move::By(_) => self.go(t::key_target(mv, base, &stops, max, f64::INFINITY, None)),
            other => self.step(other),
        }
    }

    /// Keyboard focus brings the tape to the nearest stop that shows the focused element whole.
    fn on_focus(&self, event: &FocusEvent) {
        let Some(el) = event.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) else { return };
        let Some(track) = self.with(|e| e.track.clone()) else { return };
        if !holds(&track, &el) || el.has_attribute("data-rc-arrival") || !el.matches(":focus-visible").unwrap_or(true) {
            return;
        }
        let aimed = self.with(|e| focus_target(e, &el));
        let Some(Some(to)) = aimed else { return };
        match to {
            Aim::Go(to) => {
                let Some(at) = self.with(|e| {
                    let at = clamp(to, 0.0, e.max);
                    e.focus_aim = Some((at, now() + 400.0));
                    at
                }) else {
                    return;
                };
                self.go(at);
            }
            Aim::Stay => {
                self.with(|e| e.focus_aim = Some((e.base(), now() + 400.0)));
            }
        }
    }

    fn on_click(&self, event: &MouseEvent) {
        if event.default_prevented()
            || event.button() != 0
            || event.meta_key()
            || event.ctrl_key()
            || event.shift_key()
            || event.alt_key()
        {
            return;
        }
        let Some(a) = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest(".rc-stack-index a[href^=\"#\"]").ok().flatten())
        else {
            return;
        };
        let id = a.get_attribute("href").unwrap_or_default();
        let id = id.trim_start_matches('#');
        let to = self.with(|e| {
            let si = e.stacks.iter().position(|s| s.links.iter().any(|l| same(l, &a)))?;
            let i = e.stacks[si].items.iter().position(|it| it.id() == id)?;
            event.prevent_default();
            let max = e.max;
            let s = &mut e.stacks[si];
            if s.mark.run > 0.0 {
                Some(t::item_stop(&s.mark, i))
            } else {
                let top = native_top(s, i);
                scroll_native_to(s, i, top, false);
                Some(clamp(s.mark.start, 0.0, max))
            }
        });
        if let Some(to) = to.flatten() {
            self.go(to);
        }
    }
}

enum Aim {
    Go(f64),
    Stay,
}

fn focus_target(e: &mut Engine, el: &HtmlElement) -> Option<Aim> {
    let p = e.pos();
    let tweening = e.tween.is_some();
    let keep = |to: f64, p: f64| if tweening || (to - p).abs() > 1.0 { Aim::Go(to) } else { Aim::Stay };
    // Inside a pinned stack's column: move the run so the element shows in the window.
    if let Some(s) = e.stacks.iter().find(|s| s.col.as_ref().is_some_and(|c| holds(c, el)))
        && s.mark.run > 0.0
        && let Some(col) = &s.col
    {
        if s.cards {
            let i = s.items.iter().position(|it| holds(it, el))?;
            return Some(Aim::Go(t::item_stop(&s.mark, i)));
        }
        let cr = rect(col);
        let r = rect(el);
        return Some(Aim::Go(t::reveal_in_stack(
            r.top() - cr.top(),
            r.bottom() - cr.top(),
            &s.mark,
            p,
            STACK_FOCUS_MARGIN,
        )));
    }
    // Elsewhere in a stack: the stack shows whole at its own stop, or anywhere in its run.
    if let Some(s) = e.stacks.iter().find(|s| holds(&s.el, el)) {
        let a = clamp(s.mark.start, 0.0, e.max);
        let b = clamp(s.mark.start + s.mark.run, 0.0, e.max);
        return Some(if p < a - 1.0 || p > b + 1.0 || tweening {
            Aim::Go(if p < a {
                a
            } else if p > b {
                b
            } else {
                p
            })
        } else {
            Aim::Stay
        });
    }
    // A panel itself: its stop, else its start at the screen's edge.
    if let Some(i) = e.g.panel_els.iter().position(|x| same(x, el)) {
        let own = e.g.panel_stops.get(i).copied().filter(|v| v.is_finite());
        return Some(keep(clamp(own.unwrap_or(e.g.panels[i].start), 0.0, e.max), p));
    }
    if let Some(panel) = el.closest("[data-rc-panel]").ok().flatten()
        && (scrolls(&panel, 1.0) || scrolls(&panel, -1.0))
    {
        let pr = rect(&panel);
        let r = rect(el);
        let pb = css_px(&panel, "padding-block-end");
        let foot = pr.top() + f64::from(panel.client_top()) + f64::from(panel.client_height()) - pb;
        if r.bottom() > foot {
            panel.set_scroll_top(panel.scroll_top() + (r.bottom() - foot + 8.0) as i32);
        } else if r.top() < pr.top() {
            panel.set_scroll_top(panel.scroll_top() - (pr.top() - r.top() + 8.0) as i32);
        }
    }
    let r = rect(el);
    let sr = rect(&e.scroller);
    let start = if e.sign > 0.0 { r.left() - sr.left() } else { sr.right() - r.right() };
    let abs = p + start;
    let chapter = e.chapters.iter().position(|c| holds(&c.el, el));
    let mut best: Option<f64> = None;
    if r.width() <= e.viewport - 2.0 * FOCUS_MARGIN {
        for &st in &e.g.stops {
            if abs - st < FOCUS_MARGIN || abs + r.width() - st > e.viewport - FOCUS_MARGIN {
                continue;
            }
            if chapter.is_some() && e.chapter_of(st) != chapter {
                continue;
            }
            if best.is_none_or(|b| (st - p).abs() < (b - p).abs()) {
                best = Some(st);
            }
        }
    }
    if let Some(best) = best {
        return Some(keep(best, p));
    }
    let d = t::reveal_by(start, start + r.width(), e.viewport, FOCUS_MARGIN);
    Some(if tweening || d.abs() > 1.0 { Aim::Go(p + d) } else { Aim::Stay })
}

/// Where the tape goes to show an element: its stop in a pinned stack's run, else its panel stop.
fn target_of(e: &mut Engine, named: &HtmlElement) -> f64 {
    if let Some(s) = e.stacks.iter().find(|s| s.col.as_ref().is_some_and(|c| holds(c, named)) && s.mark.run > 0.0)
        && let Some(col) = &s.col
    {
        if let Some(i) = s.items.iter().position(|it| same(it, named)) {
            return clamp(t::item_stop(&s.mark, i), 0.0, e.max);
        }
        let cr = rect(col);
        let r = rect(named);
        let at = t::reveal_in_stack(r.top() - cr.top(), r.bottom() - cr.top(), &s.mark, s.mark.start, FOCUS_MARGIN);
        return clamp(at, 0.0, e.max);
    }
    let max = e.max;
    if let Some(s) = e.stacks.iter_mut().find(|s| !s.pinned && holds(&s.el, named)) {
        if let Some(i) = s.items.iter().position(|it| holds(it, named)) {
            let top = native_top(s, i);
            scroll_native_to(s, i, top, true);
        }
        return clamp(s.mark.start, 0.0, max);
    }
    let own = e.g.panel_els.iter().position(|x| same(x, named)).and_then(|i| e.g.panel_stops.get(i).copied());
    if let Some(own) = own.filter(|v| v.is_finite()) {
        return own;
    }
    let r = rect(named);
    let tr = rect(&e.track);
    let start = if e.sign > 0.0 { r.left() - tr.left() } else { tr.right() - r.right() };
    let lead = if e.coarse { 0.0 } else { e.mark_px };
    let to = clamp(t::stop_target(start, r.width(), e.viewport, lead, 0.0), 0.0, e.max);
    if e.coarse {
        return to;
    }
    clamp(t::clean_stop(to, to - 0.4 * lead, to + 0.4 * lead, e.viewport, &e.g.blocks), 0.0, e.max)
}

impl Engine {
    fn listen_native(&mut self, handle: Handle) {
        for s in &self.stacks {
            if !s.pinned && s.ntops.len() > 1 && !self.listening_native.iter().any(|(el, _)| same(el, &s.el)) {
                let handle = handle.clone();
                let listener = passive(&s.el, "scroll", move |_| handle.update());
                self.listening_native.push((s.el.clone(), listener));
            }
        }
    }
}

fn watch_seen(scroller: &Element, threshold: f64) -> Option<IntersectionObserver> {
    let run = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    set_attr(&entry.target(), "data-rc-seen", Some(""));
                    observer.unobserve(&entry.target());
                }
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root(Some(scroller));
    options.set_threshold(&JsValue::from_f64(threshold));
    IntersectionObserver::new_with_options(run.into_js_value().unchecked_ref(), &options).ok()
}

/// Where a tape opens: at a history entry's place, else at the chapter its address names.
pub struct Opening {
    pub restore: Option<f64>,
    pub chapter: Option<String>,
}

pub fn mount(ctx: Rc<Ctx>, root: &HtmlElement, opening: Opening) -> Option<Mounted> {
    let tape: HtmlElement = find(root, ".rc-tape")?;
    let scroller: HtmlElement = find(&tape, "[data-rc-scroller]")?;
    let track: HtmlElement = find(&tape, "[data-rc-track]")?;
    let count_el: Option<Element> = find(&tape, "[data-rc-count]");
    let counts = count_el.as_ref().and_then(|c| c.text_content()).is_some_and(|c| !c.trim().is_empty());
    let engine = Rc::new(RefCell::new(Engine {
        ctx,
        root: root.clone(),
        rail: find(&tape, ".rc-rail"),
        mark_el: find(&tape, "[data-rc-mark]"),
        out: find(&tape, "[data-rc-readout]"),
        count_el,
        counts,
        back_el: find(&tape, "[data-rc-back]"),
        fwd_el: find(&tape, "[data-rc-forward]"),
        tape: tape.clone(),
        scroller: scroller.clone(),
        track: track.clone(),
        sign: 1.0,
        max: 0.0,
        mark_px: 0.0,
        viewport: 0.0,
        track_left: 0.0,
        track_right: 0.0,
        g: Geometry::default(),
        stacks: Vec::new(),
        end_el: None,
        end_start: f64::INFINITY,
        chapters: Vec::new(),
        coarse: false,
        tween: None,
        tweens: 0,
        target: 0.0,
        focus_aim: None,
        hold: None,
        wrote: f64::NAN,
        last_ground: None,
        last_pinned: false,
        last_end: false,
        last_chapter: String::new(),
        wheel_dir: 1.0,
        idle: None,
        measured: 0,
        listening_native: Vec::new(),
    }));
    let followers = Rc::new(RefCell::new(Vec::new()));
    let last = Rc::new(RefCell::new(State::default()));
    let alive = Rc::new(Cell::new(true));
    let handle = Handle {
        engine: Rc::downgrade(&engine),
        followers: Rc::downgrade(&followers),
        last: Rc::downgrade(&last),
        alive: alive.clone(),
    };

    // Live first: the stylesheet pins stacks only on a live tape, and measuring reads the pin from the frame.
    set_attr(&tape, "data-live", Some(""));
    handle.measure();
    // Measured: a #hash names the place; else the place this history entry was left at; else the chapter.
    let hash = window().location().hash().unwrap_or_default();
    let hash = js_sys::decode_uri_component(hash.trim_start_matches('#'))
        .map(String::from)
        .unwrap_or_else(|_| hash.trim_start_matches('#').to_owned());
    handle.with(|e| {
        let named = (!hash.is_empty())
            .then(|| document().get_element_by_id(&hash))
            .flatten()
            .filter(|n| holds(&e.track, n))
            .and_then(|n| n.dyn_into::<HtmlElement>().ok());
        let chapter = opening
            .chapter
            .as_ref()
            .and_then(|id| e.chapters.iter().find(|c| &c.id == id))
            .map(|c| (c.id.clone(), c.start));
        if let Some(named) = named {
            let to = target_of(e, &named);
            e.put_logical(to);
        } else if let Some(restore) = opening.restore {
            let to = clamp(restore, 0.0, e.max);
            e.put_logical(to);
        } else if let Some((id, start)) = chapter {
            let to = clamp(start, 0.0, e.max);
            e.put_logical(to);
            e.hold = Some(id);
        } else {
            e.wrote = f64::from(e.scroller.scroll_left());
        }
        e.target = e.pos();
    });
    handle.update();
    // Entrances only from now on: what the server's page already showed stays put.
    set_attr(&tape, "data-rc-entrance", Some(""));

    let again = {
        let handle = handle.clone();
        move || {
            handle.measure();
            handle.with(|e| {
                if e.tween.is_none() {
                    e.target = e.pos();
                }
            });
            handle.update();
        }
    };
    let resize = {
        let again = again.clone();
        let run = Closure::<dyn FnMut()>::new(move || {
            // On the next frame, so that what the measuring writes is not a size change inside its own report.
            let again = again.clone();
            request_animation_frame(again);
        });
        let observer = ResizeObserver::new(run.into_js_value().unchecked_ref()).ok();
        if let Some(observer) = &observer {
            observer.observe(&scroller);
            observer.observe(&track);
            for col in all::<Element>(&track, ".rc-stack-col") {
                observer.observe(&col);
            }
        }
        observer
    };
    let mut seen = Vec::new();
    let part = watch_seen(&scroller, 0.3);
    let edge = watch_seen(&scroller, 0.0);
    if let (Some(part), Some(edge)) = (part, edge) {
        for el in all::<Element>(&track, ".rc-draw, [data-rc-watch]") {
            if el.get_attribute("data-rc-watch").as_deref() == Some("edge") {
                edge.observe(&el);
            } else {
                part.observe(&el);
            }
        }
        seen = vec![part, edge];
    }
    let mut mutations = Vec::new();
    let observed = |target: &Element, filter: &[&str], subtree: bool, run: Box<dyn Fn()>| {
        let run = Closure::<dyn FnMut()>::new(run);
        let observer = MutationObserver::new(run.into_js_value().unchecked_ref()).ok()?;
        let init = MutationObserverInit::new();
        init.set_attributes(true);
        init.set_subtree(subtree);
        let names: js_sys::Array = filter.iter().map(|n| JsValue::from_str(n)).collect();
        init.set_attribute_filter(&names);
        observer.observe_with_options(target, &init).ok()?;
        Some(observer)
    };
    // The writing direction can change without a resize; a page may change which panels are stops.
    if let Some(html) = document().document_element() {
        mutations.extend(observed(&html, &["dir"], false, Box::new(again.clone())));
    }
    mutations.extend(observed(&track, &["data-stop", "data-rc-rest", "data-rc-pitch"], true, Box::new(again.clone())));
    {
        let (again, alive) = (again.clone(), alive.clone());
        super::when_fonts_ready(move || {
            if alive.get() {
                again();
            }
        });
    }

    let mut listeners = Vec::new();
    {
        let h = handle.clone();
        listeners.push(passive(&scroller, "scroll", move |_| h.on_scroll()));
        for name in ["pointerdown", "touchstart"] {
            let h = handle.clone();
            listeners.push(passive(&scroller, name, move |_| {
                h.with(Engine::stop_tween);
            }));
        }
        let h = handle.clone();
        listeners.push(on(&track, "focusin", move |e| {
            if let Some(e) = e.dyn_ref::<FocusEvent>() {
                h.on_focus(e);
            }
        }));
        let h = handle.clone();
        listeners.push(on(&track, "click", move |e| {
            if let Some(e) = e.dyn_ref::<MouseEvent>() {
                h.on_click(e);
            }
        }));
        let h = handle.clone();
        // Not passive: the tape takes the wheel.
        listeners.push(on(root, "wheel", move |e: Event| {
            if let Some(e) = e.dyn_ref::<WheelEvent>() {
                h.on_wheel(e);
            }
        }));
        let h = handle.clone();
        listeners.push(dom::on(&document(), "keydown", move |e| {
            if let Some(e) = e.dyn_ref::<KeyboardEvent>() {
                h.on_key(e);
            }
        }));
    }
    Some(Mounted { engine, listeners, resize, mutations, seen, alive, followers, last })
}
