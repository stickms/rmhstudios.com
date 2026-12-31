//! What moves on every page: the motion tier, the menu, the splash on leaving, tonight in the footer, the nav
//! strip's boil, the pause of what is out of sight, and the restless drift of pictures (`restless.rs`).
//!
//! The nav's strip and the three patches are drawn as React draws them without a boil worker: the strip's paths are
//! rewritten on the main thread on the full tier, the patches morph by their CSS.

mod restless;

// Pages' own scripts include it too (their `super::` paths expect it beside them).
#[allow(dead_code, clippy::duplicate_mod)]
#[path = "../data/hours.rs"]
pub mod hours;
#[path = "../data/intl.rs"]
#[allow(dead_code)]
pub mod intl;
#[path = "../data/menu.rs"]
#[allow(dead_code, unused_imports)]
mod menu;
#[path = "../data/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../data/prices.rs"]
#[allow(dead_code)]
mod prices;

pub(super) use crate::organic;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{all, document, html, later, on, one, set_attr, window, within};
use js_sys::{Array, Function, Reflect};
use organic::{Torn, torn_rect_path};
use wasm_bindgen::prelude::*;
use web_sys::{
    Element, Event, HtmlElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
    KeyboardEvent, MouseEvent, MutationObserver, MutationObserverInit,
};

/* ── JavaScript by name, for what web-sys is not asked for ── */

pub(super) fn get(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

pub(super) fn put(object: &JsValue, name: &str, value: &JsValue) {
    let _ = Reflect::set(object, &JsValue::from_str(name), value);
}

/// Calls `object.name(...args)`; undefined where there is no such method or it throws.
pub(super) fn call(object: &JsValue, name: &str, args: &[JsValue]) -> JsValue {
    let Ok(method) = get(object, name).dyn_into::<Function>() else { return JsValue::UNDEFINED };
    let list = Array::new();
    for arg in args {
        list.push(arg);
    }
    method.apply(object, &list).unwrap_or(JsValue::UNDEFINED)
}

/* ── the motion tier ── */

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    Still,
    Lite,
    Full,
}

/// `isLowEndCapability` (`lib/low-end.ts`), from stable facts about the machine.
pub fn low_end() -> bool {
    let navigator: JsValue = window().navigator().into();
    let connection = get(&navigator, "connection");
    if connection.is_object() {
        if get(&connection, "saveData").as_bool() == Some(true) {
            return true;
        }
        if matches!(get(&connection, "effectiveType").as_string().as_deref(), Some("2g" | "slow-2g")) {
            return true;
        }
    }
    let storage = get(&window(), "localStorage");
    let found = call(&storage, "getItem", &["rmh-soft-render".into()]).as_string().and_then(|s| s.parse::<f64>().ok());
    if found.is_some_and(|at| at > 0.0 && js_sys::Date::now() - at < 12.0 * 3_600_000.0) {
        return true;
    }
    let below = |name: &str, limit: f64| get(&navigator, name).as_f64().is_some_and(|n| n > 0.0 && n < limit);
    below("deviceMemory", 4.0) || below("hardwareConcurrency", 3.0)
}

type Listener = Rc<dyn Fn(Tier)>;

thread_local! {
    static TIER: Cell<Tier> = const { Cell::new(Tier::Still) };
    static ON_TIER: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
}

pub fn tier() -> Tier {
    TIER.get()
}

/// Calls `run` with the tier now, and again each time the Still setting changes it.
pub fn on_tier(run: impl Fn(Tier) + 'static) {
    let run: Rc<dyn Fn(Tier)> = Rc::new(run);
    ON_TIER.with_borrow_mut(|list| list.push(run.clone()));
    run(tier());
}

fn read_tier(low: bool) -> Tier {
    if brand::still() {
        Tier::Still
    } else if low {
        Tier::Lite
    } else {
        Tier::Full
    }
}

fn set_tier(next: Tier) {
    TIER.set(next);
    if let Some(root) = one(".rr-root") {
        let name = match next {
            Tier::Still => "still",
            Tier::Lite => "lite",
            Tier::Full => "full",
        };
        set_attr(&root, "data-rr-tier", Some(name));
    }
}

/// Watches attributes (and, with `tree`, everything added below).
pub(super) fn mutations(
    target: &Element,
    attributes: &[&str],
    tree: bool,
    run: impl FnMut(Array) + 'static,
) -> Option<MutationObserver> {
    let run = Closure::<dyn FnMut(Array)>::new(run);
    let observer = MutationObserver::new(run.as_ref().unchecked_ref()).ok()?;
    run.forget();
    let options = MutationObserverInit::new();
    options.set_attributes(true);
    let filter = Array::new();
    for name in attributes {
        filter.push(&JsValue::from_str(name));
    }
    options.set_attribute_filter(&filter);
    options.set_child_list(tree);
    options.set_subtree(tree);
    observer.observe_with_options(target, &options).ok()?;
    Some(observer)
}

/// An `IntersectionObserver` that can be given elements later and disconnected.
pub(super) fn watcher(margin: &str, mut seen: impl FnMut(Element, bool) + 'static) -> Option<IntersectionObserver> {
    let run = Closure::<dyn FnMut(Array)>::new(move |entries: Array| {
        for entry in entries.iter() {
            let entry: IntersectionObserverEntry = entry.unchecked_into();
            seen(entry.target(), entry.is_intersecting());
        }
    });
    let options = IntersectionObserverInit::new();
    options.set_root_margin(margin);
    let observer = IntersectionObserver::new_with_options(run.as_ref().unchecked_ref(), &options).ok()?;
    run.forget();
    Some(observer)
}

pub(super) fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

/* ── the one frame loop (`useLiveLoop`) ── */

type Tick = Box<dyn FnMut(f64, f64) -> bool>;

struct Loop {
    tick: RefCell<Tick>,
    still: Box<dyn Fn()>,
    fps: Option<f64>,
    scroll: bool,
    on_screen: Cell<bool>,
    waiting: Cell<bool>,
    settling: Cell<bool>,
    scroll_until: Cell<f64>,
    last: Cell<f64>,
    clock: Cell<f64>,
    round: Cell<u32>,
}

impl Loop {
    fn stop(&self) {
        self.round.set(self.round.get().wrapping_add(1));
        self.waiting.set(false);
        self.last.set(0.0);
    }

    fn schedule(self: &Rc<Self>) {
        if self.waiting.get() || !self.on_screen.get() || document().hidden() || tier() == Tier::Still {
            return;
        }
        let hot = (self.fps.is_none() && !self.scroll) || self.settling.get() || now() < self.scroll_until.get();
        let round = self.round.get();
        let this = self.clone();
        if hot {
            self.waiting.set(true);
            brand::frame(move |at| this.frame(at, round));
        } else if let Some(fps) = self.fps {
            // At rest the loop sleeps until its next drawing is due.
            let gap = if tier() == Tier::Lite { (1.0_f64 / 20.0).max(1.0 / fps) } else { 1.0 / fps };
            self.waiting.set(true);
            later((gap * 1000.0 - 4.0).max(0.0) as i32, move || {
                if this.round.get() == round {
                    brand::frame(move |at| this.frame(at, round));
                }
            });
        }
    }

    fn frame(self: Rc<Self>, at: f64, round: u32) {
        if self.round.get() != round {
            return;
        }
        self.waiting.set(false);
        if tier() == Tier::Still {
            return;
        }
        let s = at / 1000.0;
        // a long sleep counts as a tenth of a second, so a spring or a boil never jumps
        let dt = if self.last.get() > 0.0 { (s - self.last.get()).min(0.1) } else { 0.0 };
        let gap = if tier() == Tier::Lite { 1.0 / 20.0 } else { 0.0 };
        if dt == 0.0 || dt >= gap {
            self.last.set(s);
            self.clock.set(self.clock.get() + dt);
            let settling = (self.tick.borrow_mut())(self.clock.get(), dt);
            self.settling.set(settling);
        }
        self.schedule();
    }
}

/// Runs `tick(seconds, dt)` while `element` can be seen and motion is allowed; `still` puts the still pose back.
/// With `scroll` it also runs every frame while the page scrolls and while `tick` returns true.
pub fn live_loop(
    element: &Element,
    fps: Option<f64>,
    scroll: bool,
    still: impl Fn() + 'static,
    tick: impl FnMut(f64, f64) -> bool + 'static,
) {
    let state = Rc::new(Loop {
        tick: RefCell::new(Box::new(tick)),
        still: Box::new(still),
        fps,
        scroll,
        on_screen: Cell::new(false),
        waiting: Cell::new(false),
        settling: Cell::new(false),
        scroll_until: Cell::new(0.0),
        last: Cell::new(0.0),
        clock: Cell::new(0.0),
        round: Cell::new(0),
    });
    let seen = state.clone();
    brand::observe(std::slice::from_ref(element), "120px", move |_, yes| {
        seen.on_screen.set(yes);
        if yes {
            seen.settling.set(true);
            seen.schedule();
        } else {
            seen.stop();
        }
    });
    let hidden = state.clone();
    on(&document(), "visibilitychange", move |_| {
        if document().hidden() {
            hidden.stop();
        } else {
            hidden.schedule();
        }
    });
    if scroll {
        let scrolled = state.clone();
        brand::passive(&window(), "scroll", move |_| {
            scrolled.scroll_until.set(now() + 160.0);
            // a sleeping loop wakes at once
            scrolled.stop_timer();
            scrolled.schedule();
        });
    }
    on_tier(move |tier| {
        state.stop();
        if tier == Tier::Still {
            (state.still)();
        } else {
            state.settling.set(true);
            state.schedule();
        }
    });
}

impl Loop {
    /// Drops a pending sleep, keeping the clock running from the last frame.
    fn stop_timer(&self) {
        if self.waiting.get() && !self.settling.get() {
            self.round.set(self.round.get().wrapping_add(1));
            self.waiting.set(false);
        }
    }
}

/* ── the menu ── */

struct Menu {
    toggle: HtmlElement,
    menu: HtmlElement,
    label: Element,
    open: Cell<bool>,
    overflow: RefCell<String>,
}

impl Menu {
    fn set(&self, open: bool) {
        if self.open.replace(open) == open {
            return;
        }
        set_attr(&self.toggle, "aria-expanded", Some(if open { "true" } else { "false" }));
        let word = self.label.get_attribute(if open { "data-close" } else { "data-open" });
        self.label.set_text_content(word.as_deref());
        set_attr(&self.menu, "hidden", (!open).then_some(""));
        for behind in all(".rr-root main, .rr-root footer") {
            set_attr(&behind, "inert", open.then_some(""));
        }
        let Some(body) = document().body() else { return };
        if open {
            if let Some(first) = within(&self.menu, "a").first().and_then(|a| a.dyn_ref::<HtmlElement>()) {
                let _ = first.focus();
            }
            *self.overflow.borrow_mut() = body.style().get_property_value("overflow").unwrap_or_default();
            let _ = body.style().set_property("overflow", "hidden");
        } else {
            let _ = body.style().set_property("overflow", &self.overflow.borrow());
            let _ = self.toggle.focus();
        }
    }

    /// Escape closes; Tab stays among the toggle and the menu's links.
    fn key(&self, event: &KeyboardEvent) {
        if !self.open.get() {
            return;
        }
        if event.key() == "Escape" {
            self.set(false);
        }
        if event.key() != "Tab" || !self.open.get() {
            return;
        }
        let mut stops: Vec<Element> = vec![self.toggle.clone().into()];
        stops.extend(within(&self.menu, "a"));
        let (Some(first), Some(last)) = (stops.first(), stops.last()) else { return };
        let active = document().active_element();
        let to = if event.shift_key() && active.as_ref() == Some(first) {
            last
        } else if !event.shift_key() && active.as_ref() == Some(last) {
            first
        } else {
            return;
        };
        event.prevent_default();
        if let Some(to) = to.dyn_ref::<HtmlElement>() {
            let _ = to.focus();
        }
    }
}

fn menu_overlay() {
    let part = |selector: &str| one(selector).and_then(|e| e.dyn_into::<HtmlElement>().ok());
    let (Some(toggle), Some(menu), Some(label)) =
        (part(".rrx-toggle"), part("#rrx-menu"), one(".rrx-toggle .rrx-label"))
    else {
        return;
    };
    let state = Rc::new(Menu { toggle, menu, label, open: Cell::new(false), overflow: RefCell::new(String::new()) });
    let clicked = state.clone();
    on(&state.toggle, "click", move |_| clicked.set(!clicked.open.get()));
    for link in within(&state.menu, "a") {
        let chosen = state.clone();
        on(&link, "click", move |_| chosen.set(false));
    }
    let keyed = state.clone();
    on(&document(), "keydown", move |event| {
        if let Some(event) = event.dyn_ref::<KeyboardEvent>() {
            keyed.key(event);
        }
    });
    // Come back to by the back button, the page is as it was left: closed.
    on(&window(), "pageshow", move |_| state.set(false));
}

/* ── the splash on leaving ── */

const SPLAT_REACH: f64 = 0.24;
const SPLAT_PX: f64 = 240.0;

fn splats(inks: [&str; 3]) -> String {
    let paths = [
        organic::blob_path(organic::Blob {
            seed: 811,
            cx: 50.0,
            cy: 50.0,
            r: 40.0,
            roughness: 0.3,
            spikes: 0.16,
            points: 140,
            ..Default::default()
        }),
        torn_rect_path(Torn { seed: 812, w: 80.0, h: 80.0, tear: Some(7.0), per_side: 40, t: 0.0 }),
        organic::blob_path(organic::Blob {
            seed: 813,
            cx: 50.0,
            cy: 50.0,
            r: 42.0,
            roughness: 0.2,
            spikes: 0.05,
            points: 120,
            ..Default::default()
        }),
    ];
    paths
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let view = if i == 1 { "-10 -10 100 100" } else { "0 0 100 100" };
            format!(
                r#"<svg class="rrx-splat" data-i="{i}" viewBox="{view}" style="--ink:{}"><path d="{d}" fill="var(--ink)"></path></svg>"#,
                inks[i]
            )
        })
        .collect()
}

/// The pathname a link leads to, when the splash is for it.
fn leaving(event: &MouseEvent) -> Option<(Element, String)> {
    if event.default_prevented()
        || event.button() != 0
        || event.meta_key()
        || event.ctrl_key()
        || event.shift_key()
        || event.alt_key()
        || brand::still()
    {
        return None;
    }
    let link = event.target()?.dyn_into::<Element>().ok()?.closest("a[href]").ok()??;
    if link.get_attribute("target").is_some_and(|t| !t.is_empty() && t != "_self") || link.has_attribute("download") {
        return None;
    }
    let link_value: &JsValue = link.as_ref();
    let href = get(link_value, "href").as_string()?;
    let url = web_sys::Url::new(&href).ok()?;
    let location = window().location();
    let path = url.pathname();
    if url.origin() != location.origin().ok()? || !path.starts_with("/rebar-rutabaga") {
        return None;
    }
    // A file (a picture's credits) is not a page.
    let file =
        path.rsplit_once('.').is_some_and(|(_, ext)| !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric()));
    let here = location.pathname().ok()?;
    (!file && path.trim_end_matches('/') != here.trim_end_matches('/')).then_some((link, path))
}

fn splash(event: &MouseEvent) {
    let Some((link, path)) = leaving(event) else { return };
    let Some(body) = document().body() else { return };
    let size = |name: &str| get(&window(), name).as_f64().unwrap_or(0.0);
    let (width, height) = (size("innerWidth"), size("innerHeight"));
    let rect = link.get_bounding_client_rect();
    let keyboard = event.detail() == 0;
    let x = if keyboard { rect.left() + rect.width() / 2.0 } else { f64::from(event.client_x()) };
    let y = if keyboard { rect.top() + rect.height() / 2.0 } else { f64::from(event.client_y()) };
    let far = x.hypot(y).max((width - x).hypot(y)).max(x.hypot(height - y)).max((width - x).hypot(height - y));
    let grow = far / (SPLAT_PX * SPLAT_REACH) * 1.08;
    for old in all(".rrx-wipe") {
        old.remove();
    }
    let Ok(wipe) = document().create_element("div") else { return };
    set_attr(&wipe, "class", Some("rrx-wipe"));
    set_attr(&wipe, "data-phase", Some("in"));
    set_attr(&wipe, "aria-hidden", Some("true"));
    set_attr(&wipe, "style", Some(&format!("--x:{x}px;--y:{y}px;--s:{grow}")));
    wipe.set_inner_html(&splats(pages::wipe_inks_for(&path)));
    let _ = body.append_child(&wipe);
    later(1400, move || wipe.remove());
}

fn splash_wipe() {
    let run = Closure::<dyn FnMut(Event)>::new(|event: Event| {
        if let Some(event) = event.dyn_ref::<MouseEvent>() {
            splash(event);
        }
    });
    let _ = document().add_event_listener_with_callback_and_bool("click", run.as_ref().unchecked_ref(), true);
    run.forget();
    on(&window(), "pageshow", |_| {
        for old in all(".rrx-wipe") {
            old.remove();
        }
    });
}

/* ── tonight, in the footer ── */

fn tonight() {
    let Some(words) = one(".rrx-stamp-words") else { return };
    let tick = move || {
        if document().hidden() {
            return;
        }
        let lang = html().get_attribute("lang").unwrap_or_default();
        let lang = lang.split('-').next().unwrap_or("en").to_string();
        let say = |name: &str, day: Option<hours::Ymd>, time: u32| {
            let mut text = words.get_attribute(name).unwrap_or_default().replace("{{time}}", &hours::clock_text(time));
            if let Some(day) = day {
                let name = intl::day_name(&lang, hours::day_of_week(day), day.d, day.m);
                text = text.replace("{{day}}", &name);
            }
            text
        };
        use hours::Status;
        let text = match hours::status_at(js_sys::Date::now() as i64) {
            Status::Before { doors } => say("data-before", None, doors),
            Status::Doors { seating, start } => {
                say(if seating == 0 { "data-doors1" } else { "data-doors2" }, None, start)
            }
            Status::Seating { seating, .. } => {
                say(if seating == 0 { "data-seating1" } else { "data-seating2" }, None, 0)
            }
            Status::Done { next, doors } => say("data-done", Some(next), doors),
            Status::Private { next, doors } => say("data-private", Some(next), doors),
            Status::Closed { next, doors, .. } => say("data-shut", Some(next), doors),
        };
        words.set_text_content(Some(&text));
    };
    tick();
    on(&document(), "visibilitychange", move |_| tick());
}

/* ── the strip's boil ── */

const STRIP_FPS: f64 = 8.0;

fn strip() {
    let (Some(strip), Some(front), Some(back)) =
        (one("svg.rrx-strip"), one("path.rrx-strip-front"), one("path.rrx-strip-back"))
    else {
        return;
    };
    let draw = |front: &Element, back: &Element, t_front: f64, t_back: f64| {
        let path =
            |seed, h, tear, per_side, t| torn_rect_path(Torn { seed, w: 1200.0, h, tear: Some(tear), per_side, t });
        set_attr(front, "d", Some(&path(401, 96.0, 11.0, 56, t_front)));
        set_attr(back, "d", Some(&path(402, 112.0, 16.0, 44, t_back)));
    };
    let (still_front, still_back) = (front.clone(), back.clone());
    let mut drawn = 0.0;
    let mut boiled = false;
    let touched = Rc::new(Cell::new(false));
    let was = touched.clone();
    // React boils it 24 times a second in a worker. Here each drawing is a frame of the whole page's main thread, and the
    // strip is on screen on every page, so it is drawn on threes.
    live_loop(
        &strip,
        Some(STRIP_FPS),
        false,
        move || {
            // nothing to put back before the first boil
            if was.replace(false) {
                draw(&still_front, &still_back, 0.0, 0.0);
            }
        },
        move |s, _| {
            if tier() != Tier::Full || (boiled && s - drawn < 0.75 / STRIP_FPS) {
                return false;
            }
            boiled = true;
            drawn = s;
            touched.set(true);
            draw(&front, &back, s * 0.22, s * 0.17 + 3.0);
            false
        },
    );
}

/* ── what is out of sight holds still (`useOffscreenPause`) ── */

const BAND: &str = "section, header, footer";

fn style_of(element: &Element, name: &str) -> String {
    window()
        .get_computed_style(element)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value(name).ok())
        .unwrap_or_default()
}

fn children(element: &Element) -> Vec<Element> {
    let list = element.children();
    (0..list.length()).filter_map(|i| list.item(i)).collect()
}

fn pieces(node: &Element, watch: &dyn Fn(&Element), tall: &dyn Fn(&Element) -> bool) {
    for child in children(node) {
        if style_of(&child, "display") == "contents" {
            pieces(&child, watch, tall);
            continue;
        }
        watch(&child);
        if tall(&child) {
            pieces(&child, watch, tall);
        }
    }
}

fn cover(node: &Element, watch: &dyn Fn(&Element), tall: &dyn Fn(&Element) -> bool) {
    for child in children(node) {
        if style_of(&child, "display") == "contents" {
            cover(&child, watch, tall);
        } else if child.matches(BAND).unwrap_or(false) || child.query_selector(BAND).ok().flatten().is_none() {
            watch(&child);
            if tall(&child) {
                pieces(&child, watch, tall);
            }
        } else {
            cover(&child, watch, tall);
        }
    }
}

fn offscreen_pause(root: Element) {
    let observer: Rc<RefCell<Option<IntersectionObserver>>> = Rc::default();
    let watched: Rc<RefCell<Vec<Element>>> = Rc::default();
    on_tier(move |tier| {
        if let Some(old) = observer.borrow_mut().take() {
            old.disconnect();
        }
        for band in watched.borrow_mut().drain(..) {
            set_attr(&band, "data-rr-off", None);
        }
        if tier == Tier::Still {
            return;
        }
        let (root, observer, watched) = (root.clone(), observer.clone(), watched.clone());
        // after the page has painted, so the first answer is about where the bands really are
        later(0, move || {
            if self::tier() == Tier::Still || observer.borrow().is_some() {
                return;
            }
            let Some(io) = watcher("300px 0px", |band, seen| set_attr(&band, "data-rr-off", (!seen).then_some("")))
            else {
                return;
            };
            {
                let watch = |node: &Element| {
                    io.observe(node);
                    watched.borrow_mut().push(node.clone());
                };
                let screen = get(&window(), "innerHeight").as_f64().unwrap_or(0.0);
                let tall = |node: &Element| node.get_bounding_client_rect().height() > screen * 2.0;
                cover(&root, &watch, &tall);
                let seen = watched.borrow().clone();
                for inside in within(&root, "*") {
                    if !seen.contains(&inside) && style_of(&inside, "content-visibility") == "auto" {
                        watch(&inside);
                    }
                }
            }
            *observer.borrow_mut() = Some(io);
        });
    });
}

pub fn attach() {
    let Some(root) = one(".rr-root") else { return };
    let low = low_end();
    set_tier(read_tier(low));
    mutations(&html(), &["data-jelly-motion"], false, move |_| {
        let next = read_tier(low);
        if next != tier() {
            set_tier(next);
            let listeners = ON_TIER.with_borrow(Clone::clone);
            for run in listeners {
                run(next);
            }
        }
    });
    menu_overlay();
    splash_wipe();
    tonight();
    strip();
    offscreen_pause(root.clone());
    restless::attach(root);
}
