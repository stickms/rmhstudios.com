//! The drawer of /ventures (`components/hubs/use-drawer.ts`): the wheel, a swipe, the arrow keys, a tab, the row of
//! small folders and `#id` in the address turn it. Script only writes how many places back each folder stands and which
//! are shut; every movement is a transition in ventures.css. A longer trip turns the folders between one by one, shut.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{AddEventListenerOptions, Element, Event, FocusOptions, HtmlElement, KeyboardEvent, TouchEvent};

use super::dom::{all, find, set_attr, set_style};
use super::motion::computed;
use super::{field, listen};
use crate::calc::drawer::shut_on_the_way;

/// How far a wheel or a finger travels to turn one folder, CSS px, and the least time between two turns, ms.
const WHEEL_STEP: f64 = 80.0;
const SWIPE_STEP: f64 = 64.0;
const TURN_MS: u64 = 85;
/// How long a folder must stay in front before it opens: the one falling in front of it hides it longer than this.
const OPEN_MS: u64 = 160;
/// A pause this long ends a wheel gesture.
const WHEEL_REST_MS: f64 = 180.0;
/// How long after it comes to rest the address is written.
const ADDRESS_MS: u64 = 400;

struct Drawer {
    stage: Element,
    items: Vec<Element>,
    minis: Vec<Element>,
    ids: Vec<String>,
    at: Cell<usize>,
    goal: Cell<usize>,
    shut: Cell<u32>,
    timer: Cell<Option<TimeoutHandle>>,
    opening: Cell<Option<TimeoutHandle>>,
    address: Cell<Option<TimeoutHandle>>,
    wheel: Cell<(f64, f64)>,
    /// The finger: where the last turn was from, where it started sideways, and whether the swipe is the drawer's.
    touch: RefCell<(Option<f64>, f64, bool)>,
}

pub fn attach() {
    let Ok(Some(stage)) = document().query_selector(".hv-stage") else { return };
    let items: Vec<Element> = all(&stage, ".hv-item");
    let ids = items.iter().filter_map(|item| find::<Element>(item, ".hv-mark").map(|mark| mark.id())).collect();
    let drawer = Rc::new(Drawer {
        minis: all(&stage, ".hv-mini"),
        items,
        ids,
        stage,
        at: Cell::new(0),
        goal: Cell::new(0),
        shut: Cell::new(0),
        timer: Cell::new(None),
        opening: Cell::new(None),
        address: Cell::new(None),
        wheel: Cell::new((0.0, 0.0)),
        touch: RefCell::new((None, 0.0, false)),
    });
    for (at, item) in drawer.items.iter().enumerate() {
        let turned = drawer.clone();
        listen(item, "focusin", false, move |_| {
            go(&turned, at as isize);
        });
    }
    // A tab or a small folder is a link to its folder's `#id`; the drawer riffles there instead.
    let tabs: Vec<Element> = all(&drawer.stage, ".hv-tab");
    for links in [&tabs, &drawer.minis] {
        for (at, link) in links.iter().enumerate() {
            let turned = drawer.clone();
            listen(link, "click", false, move |event| {
                let held = |key| field(&event, key).as_bool() == Some(true);
                if ["metaKey", "ctrlKey", "shiftKey", "altKey"].into_iter().any(held) {
                    return;
                }
                if go(&turned, at as isize) || at == turned.at.get() {
                    event.prevent_default();
                }
            });
        }
    }
    gestures(&drawer);
    let keyed = drawer.clone();
    let _ = window_event_listener_untyped("keydown", move |event| key(&keyed, event.unchecked_into()));
    let read = drawer.clone();
    let _ = window_event_listener_untyped("hashchange", move |_| read_address(&read));
    read_address(&drawer);
    write_address(&drawer);
}

/// True where the stylesheet has stacked the folders; false for the plain list.
fn stacked(drawer: &Drawer) -> bool {
    computed(&drawer.stage, None, "position") == "relative"
}

/// Riffles to folder `to`. False when the drawer is already going there, or is a plain list.
fn go(drawer: &Rc<Drawer>, to: isize) -> bool {
    let to = to.clamp(0, drawer.items.len() as isize - 1) as usize;
    if !stacked(drawer) {
        return false;
    }
    let turning = drawer.timer.get().is_some();
    if to == drawer.goal.get() && (turning || to == drawer.at.get()) {
        return false;
    }
    drawer.goal.set(to);
    drawer.shut.set(shut_on_the_way(drawer.shut.get(), drawer.at.get(), to));
    draw(drawer);
    if !turning {
        turn(drawer);
    }
    true
}

fn after(ms: u64, then: impl FnOnce() + 'static) -> Option<TimeoutHandle> {
    set_timeout_with_handle(then, Duration::from_millis(ms)).ok()
}

fn turn(drawer: &Rc<Drawer>) {
    let (at, goal) = (drawer.at.get(), drawer.goal.get());
    if at == goal {
        drawer.timer.set(None);
        return;
    }
    drawer.at.set(if goal > at { at + 1 } else { at - 1 });
    draw(drawer);
    if let Some(old) = drawer.opening.take() {
        old.clear();
    }
    let opened = drawer.clone();
    drawer.opening.set(after(OPEN_MS, move || {
        opened.shut.set(opened.shut.get() & !(1 << opened.at.get()));
        draw(&opened);
    }));
    write_address(drawer);
    let next = drawer.clone();
    drawer.timer.set(after(TURN_MS, move || turn(&next)));
}

fn draw(drawer: &Drawer) {
    let front = drawer.at.get();
    for (at, item) in drawer.items.iter().enumerate() {
        let back = at.saturating_sub(front).to_string();
        set_attr(item, "data-d", Some(if at < front { "out" } else { &back }));
        set_style(item, "--d", Some(&back));
        set_attr(item, "data-shut", (drawer.shut.get() & (1 << at) != 0).then_some(""));
    }
    for (at, mini) in drawer.minis.iter().enumerate() {
        set_attr(mini, "aria-current", (at == front).then_some("true"));
    }
}

fn read_address(drawer: &Rc<Drawer>) {
    let hash = window().location().hash().unwrap_or_default();
    let id = hash.strip_prefix('#').unwrap_or_default();
    if let Some(at) = drawer.ids.iter().position(|had| had == id) {
        go(drawer, at as isize);
    }
}

/// Keeps the folder in front in the address (replaced, never pushed), so Back from a venture returns to it.
fn write_address(drawer: &Rc<Drawer>) {
    if let Some(old) = drawer.address.take() {
        old.clear();
    }
    let written = drawer.clone();
    drawer.address.set(after(ADDRESS_MS, move || {
        if !stacked(&written) {
            return;
        }
        let at = written.at.get();
        let hash = match written.ids.get(at).filter(|_| at > 0) {
            Some(id) => ["#", id].concat(),
            None => String::new(),
        };
        let location = window().location();
        if location.hash().unwrap_or_default() == hash {
            return;
        }
        let url = [location.pathname().unwrap_or_default(), location.search().unwrap_or_default(), hash].concat();
        if let Ok(history) = window().history() {
            let state = history.state().unwrap_or(JsValue::NULL);
            let _ = history.replace_state_with_url(&state, "", Some(&url));
        }
    }));
}

/// Where a finger is, `(x, y)`.
fn finger(event: &TouchEvent) -> (f64, f64, bool) {
    let touches = field(event, "touches");
    let first = field(&touches, "0");
    let of = |name| field(&first, name).as_f64().unwrap_or_default();
    (of("clientX"), of("clientY"), field(&touches, "length").as_f64() == Some(1.0))
}

fn gestures(drawer: &Rc<Drawer>) {
    let wheeled = drawer.clone();
    // On an element, not the window: not passive unless asked to be, so it can keep the page still.
    listen(&drawer.stage, "wheel", false, move |event| wheel(&wheeled, &event));
    let started = drawer.clone();
    let start = wasm_bindgen::closure::Closure::<dyn FnMut(TouchEvent)>::new(move |event: TouchEvent| {
        let (x, y, one) = finger(&event);
        *started.touch.borrow_mut() = (one.then_some(y), x, false);
    });
    let passive = AddEventListenerOptions::new();
    passive.set_passive(true);
    let _ = drawer.stage.add_event_listener_with_callback_and_add_event_listener_options(
        "touchstart",
        start.into_js_value().unchecked_ref(),
        &passive,
    );
    let moved = drawer.clone();
    listen(&drawer.stage, "touchmove", false, move |event| swipe(&moved, event.unchecked_into()));
}

fn wheel(drawer: &Rc<Drawer>, event: &Event) {
    let of = |name| field(event, name).as_f64().unwrap_or_default();
    let (x, y) = (of("deltaX"), of("deltaY"));
    if field(event, "ctrlKey").as_bool() == Some(true) || x.abs() > y.abs() || !stacked(drawer) {
        return;
    }
    let (mut sum, mut last) = drawer.wheel.get();
    let now = event.time_stamp();
    let fresh = now - last > WHEEL_REST_MS;
    if fresh || y.signum() != sum.signum() {
        sum = 0.0;
    }
    last = now;
    let goal = drawer.goal.get();
    let room = if y > 0.0 { goal + 1 < drawer.items.len() } else { goal > 0 };
    // At either end a new gesture is the page's; the tail of one that turned folders is still the drawer's.
    if !room {
        if fresh {
            last = 0.0;
        } else {
            event.prevent_default();
        }
        drawer.wheel.set((sum, last));
        return;
    }
    event.prevent_default();
    sum += if of("deltaMode") == 1.0 { y * 32.0 } else { y };
    let folders = (sum / WHEEL_STEP).trunc();
    // One notch of a wheel is one folder, however large the notch; a long flick is as many as it covers.
    if folders != 0.0 {
        sum = 0.0;
    }
    drawer.wheel.set((sum, last));
    if folders != 0.0 {
        go(drawer, goal as isize + folders.clamp(-2.0, 2.0) as isize);
    }
}

fn swipe(drawer: &Rc<Drawer>, event: TouchEvent) {
    let (from, side, mut owned) = *drawer.touch.borrow();
    let Some(from) = from else { return };
    if !stacked(drawer) {
        return;
    }
    let (x, y, _) = finger(&event);
    let dy = from - y;
    let goal = drawer.goal.get();
    if !owned {
        if dy.abs() < 6.0 || (x - side).abs() > dy.abs() {
            return;
        }
        // A swipe with nowhere to turn is the page's (and the browser's pull to refresh).
        if if dy > 0.0 { goal + 1 >= drawer.items.len() } else { goal == 0 } {
            drawer.touch.borrow_mut().0 = None;
            return;
        }
        owned = true;
        drawer.touch.borrow_mut().2 = owned;
    }
    if event.cancelable() {
        event.prevent_default();
    }
    if dy.abs() < SWIPE_STEP {
        return;
    }
    go(drawer, goal as isize + if dy > 0.0 { 1 } else { -1 });
    drawer.touch.borrow_mut().0 = Some(y);
}

fn key(drawer: &Rc<Drawer>, event: KeyboardEvent) {
    if event.alt_key() || event.ctrl_key() || event.meta_key() || event.shift_key() || event.default_prevented() {
        return;
    }
    let Some(from) = event.target().and_then(|target| target.dyn_into::<Element>().ok()) else { return };
    let inside = drawer.stage.contains(Some(&from));
    if !inside && from.tag_name() != "BODY" {
        return;
    }
    let pressed = event.key();
    let rtl = computed(&drawer.stage, None, "direction") == "rtl";
    let goal = drawer.goal.get() as isize;
    let to = match pressed.as_str() {
        "Home" => 0,
        "End" => drawer.items.len() as isize - 1,
        "ArrowDown" | "PageDown" => goal + 1,
        "ArrowUp" | "PageUp" => goal - 1,
        "ArrowRight" => goal + if rtl { -1 } else { 1 },
        "ArrowLeft" => goal + if rtl { 1 } else { -1 },
        _ => return,
    };
    if !go(drawer, to) {
        return;
    }
    event.prevent_default();
    // The focus goes with the drawer, so Enter opens the folder in front.
    let kind = match from.closest(".hv-lip") {
        Ok(Some(_)) => ".hv-mini",
        _ if inside => ".hv-open",
        _ => return,
    };
    if let Some(next) = all::<HtmlElement>(&drawer.stage, kind).get(drawer.goal.get()) {
        let still = FocusOptions::new();
        still.set_prevent_scroll(true);
        let _ = next.focus_with_options(&still);
    }
}
