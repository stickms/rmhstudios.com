//! The navigation over the server's markup (`components/shell/GlobeNav.tsx`, `GlobeBar.tsx`): a press opens the globe,
//! Tab stays inside it, Escape, the veil or a pin closes it, a pull or a swipe answers a finger on a phone, and the
//! sidebar aims the planet. The pins and the bar are the server's links.

mod cosmos;
mod palette;
mod view;

use std::cell::{Cell, OnceCell, RefCell};
use std::time::Duration;

use leptos::prelude::*;
use leptos::reactive::owner::Owner;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, KeyboardEvent, MouseEvent};

use super::dom::{all, find, set_attr, set_style};
use super::{chrome, globe_home, inbox, listen, member, motion, when_idle};
use crate::globe::gesture::{pull_offset, pull_opens, swipe_step};
use crate::globe::keys::{KeyAction, globe_key_action};
use crate::i18n::use_t;
use crate::islands::sign_out;

/// The open globe's diameter, px, phone and desktop (globe-nav.css holds the same numbers).
const OPEN_D: [f64; 2] = [288.0, 440.0];

fn is_desktop() -> bool {
    motion::media("(min-width: 1024px)")
}

fn open_d() -> f64 {
    OPEN_D[usize::from(is_desktop())]
}

struct Globe {
    root: HtmlElement,
    button: HtmlElement,
    veil: HtmlElement,
    nav: HtmlElement,
    bar: Option<Element>,
    live: Option<Element>,
    bezel: Option<Element>,
    pins: Vec<HtmlElement>,
    labels: Vec<Option<HtmlElement>>,
    /// The button's words while closed.
    open_words: String,
    open: Cell<bool>,
    hole: RefCell<Option<cosmos::Hole>>,
    /// How far the pull under way has to travel to the middle of the screen.
    pull: Cell<Option<f64>>,
    /// The destination the sidebar last aimed the planet at.
    aimed: Cell<Option<usize>>,
    view: RefCell<Option<view::View>>,
}

type Ref = &'static Globe;

thread_local!(static GLOBE: OnceCell<Ref> = const { OnceCell::new() });

fn closest(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

/// `Number.toFixed`, without the float formatting code.
pub(super) fn fixed(value: f64, digits: u32) -> String {
    let mut out = String::with_capacity(12);
    push_fixed(&mut out, value, digits);
    out
}

fn push_fixed(out: &mut String, value: f64, digits: u32) {
    let scale = 10_u32.pow(digits);
    let n = (value.abs() * f64::from(scale)).round() as u64;
    if value < 0.0 && n != 0 {
        out.push('-');
    }
    push_number(out, n / u64::from(scale), 1);
    if digits > 0 {
        out.push('.');
        push_number(out, n % u64::from(scale), digits);
    }
}

fn push_number(out: &mut String, mut n: u64, width: u32) {
    let mut digits = [b'0'; 20];
    let mut at = digits.len();
    while n > 0 || (digits.len() - at) < width as usize {
        at -= 1;
        digits[at] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    out.extend(digits[at..].iter().map(|&d| char::from(d)));
}

/// Takes the server's globe over. Nothing to do on a signed-out page, where a link lies over it.
pub fn attach() {
    let Some(root) = document().query_selector(".globe-nav").ok().flatten() else { return };
    let (Some(button), Some(veil), Some(nav)) = (
        find::<HtmlElement>(&root, ".globe-nav__globe"),
        find(&root, ".globe-nav__veil"),
        find::<HtmlElement>(&root, ".globe-nav__pins"),
    ) else {
        return;
    };
    let pins: Vec<HtmlElement> = all(&nav, "a.globe-nav__pin");
    let globe: Ref = Box::leak(Box::new(Globe {
        labels: pins.iter().map(|pin| find(pin, ".globe-nav__pin-name")).collect(),
        open_words: button.get_attribute("aria-label").unwrap_or_default(),
        bar: find(&root, ".globe-nav__bar"),
        live: find(&nav, "[aria-live]"),
        bezel: find(&root, ".globe-nav__bezel"),
        root: root.unchecked_into(),
        button,
        veil,
        nav,
        pins,
        open: Cell::new(false),
        hole: RefCell::new(None),
        pull: Cell::new(None),
        aimed: Cell::new(None),
        view: RefCell::new(None),
    }));
    GLOBE.with(|g| {
        let _ = g.set(globe);
    });

    listen(&globe.root, "click", false, move |e| clicked(globe, &e));
    listen(&document(), "keydown", false, move |e| key(globe, e.unchecked_ref()));
    aim(globe);
    if member().is_some() {
        unread(globe);
    }
    // The physics and the planet's body wait for the browser to be idle.
    when_idle(move || view::start(globe));
}

fn clicked(globe: Ref, event: &Event) {
    if closest(event, ".globe-nav__globe").is_some() {
        // A pointer press on the open globe is a touch of the ball, not a close; the keyboard still toggles.
        let pointer = event.unchecked_ref::<MouseEvent>().detail() > 0;
        if !(globe.open.get() && pointer) {
            set_open(globe, !globe.open.get());
        }
        return;
    }
    if closest(event, ".globe-nav__veil, a.globe-nav__pin").is_some() {
        set_open(globe, false);
        return;
    }
    let Some(item) = closest(event, ".globe-nav__bar-item") else { return };
    set_open(globe, false);
    if item.tag_name() != "BUTTON" {
        return;
    }
    if item.has_attribute("data-sign-out") {
        sign_out::begin(None);
    } else {
        // The command palette is not ported: search is the Explore page.
        let explore = globe.pins.iter().filter_map(|p| p.get_attribute("href")).find(|h| h.ends_with("/explore"));
        go(explore.as_deref().unwrap_or("/explore"));
    }
}

fn go(href: &str) {
    let _ = window().location().assign(href);
}

/// The destination that is this page, or the first: the one a menu opens facing.
fn centre(globe: Ref) -> usize {
    globe.pins.iter().position(|p| p.get_attribute("data-pin").as_deref() == Some("current")).unwrap_or(0)
}

/// Opening is a supernova and closing a black hole at the dock. Nothing is held: the close happens at once and the
/// hole is decoration over it.
fn set_open(globe: Ref, next: bool) {
    let was = globe.open.get();
    if !next && was {
        // The hole is read from the ball while it still stands open.
        let old = globe.hole.take();
        if let Some(hole) = old {
            hole.cancel();
        }
        let hole = cosmos::black_hole(&globe.button, &globe.root);
        *globe.hole.borrow_mut() = hole;
    } else if next {
        if let Some(hole) = globe.hole.take() {
            hole.cancel();
        }
        if !was {
            cosmos::supernova(&globe.button);
        }
    }
    if was == next {
        return;
    }
    globe.open.set(next);
    // The renderer draws every frame of the 360ms move, then stops.
    chrome::animate(360.0);
    set_attr(&globe.root, "data-open", next.then_some(""));
    set_attr(&globe.button, "aria-expanded", Some(if next { "true" } else { "false" }));
    let close = || use_t("feed").s("shell-globe-close", "Close navigation");
    set_attr(&globe.button, "aria-label", Some(if next { close() } else { &globe.open_words }));
    set_attr(&globe.nav, "inert", (!next).then_some(""));
    if let Some(bar) = &globe.bar {
        set_attr(bar, "inert", (!next).then_some(""));
    }
    globe.aimed.set(None);
    let centre = centre(globe);
    if let Some(view) = globe.view.borrow_mut().as_mut() {
        view.set_open(globe, next, centre);
    }
    // Pressed on its way across, it is in its place before the opening's first frame. Focus goes into the nav, and
    // back to the button on close: outside any borrow, as focusing a pin turns the globe.
    if next {
        globe_home::land_globe(&globe.root);
        if let Some(pin) = globe.pins.get(centre) {
            let _ = pin.focus();
        }
    } else {
        say_lock(globe, None);
        let _ = globe.button.focus();
    }
    view::wake(globe);
}

/// The live region names the destination in the reticle.
fn say_lock(globe: Ref, lock: Option<usize>) {
    let name = lock.filter(|_| globe.open.get()).and_then(|i| globe.labels.get(i)?.as_ref()?.text_content());
    if let Some(live) = &globe.live {
        live.set_text_content(Some(name.as_deref().unwrap_or_default()));
    }
}

fn key(globe: Ref, event: &KeyboardEvent) {
    if !globe.open.get() {
        return;
    }
    let stops: Vec<HtmlElement> = all(&globe.root, "[data-pin], [data-globe-stop], [data-globe-button]");
    let focused = document().active_element();
    let active = stops.iter().position(|stop| focused.as_ref() == Some(stop.as_ref()));
    let action = globe_key_action(&event.key(), event.shift_key(), true, stops.len(), active);
    if action == KeyAction::None {
        return;
    }
    event.prevent_default();
    match action {
        KeyAction::Close => set_open(globe, false),
        KeyAction::Focus(i) => {
            if let Some(stop) = stops.get(i) {
                let _ = stop.focus();
            }
        }
        KeyAction::None => {}
    }
}

/// A fine pointer resting on a place in the sidebar, or focus reaching one, turns the docked globe until that place
/// faces you, so the list and the planet are one instrument.
fn aim(globe: Ref) {
    let Some(stem) = document().query_selector(".site-sidebar").ok().flatten() else { return };
    let turn = move |e: Event| {
        if globe.open.get() || !is_desktop() {
            return;
        }
        let Some(own) = closest(&e, "a[href]").and_then(|a| a.get_attribute("href")) else { return };
        let found = globe.pins.iter().position(|p| p.get_attribute("href").as_deref() == Some(&own));
        if found.is_none() || found == globe.aimed.get() {
            return;
        }
        globe.aimed.set(found);
        if let (Some(i), Some(view)) = (found, globe.view.borrow_mut().as_mut()) {
            view.face(i);
        }
        view::wake(globe);
    };
    listen(&stem, "pointerover", false, turn);
    listen(&stem, "focusin", false, turn);
    listen(&stem, "pointerleave", false, move |_| globe.aimed.set(None));
}

/// The dot on the docked globe and the count on the Inbox pin, while there is something unread.
fn unread(globe: Ref) {
    let count = inbox::unread();
    let owner = Owner::new();
    let inbox_pin = globe.pins.iter().find(|p| p.get_attribute("href").is_some_and(|h| h.ends_with("/messages")));
    owner.with(|| {
        Effect::new(move |_| {
            let n = count.get();
            for old in all::<Element>(&globe.root, ".globe-nav__dot, .globe-nav__count") {
                old.remove();
            }
            if n == 0 {
                return;
            }
            let said = use_t("feed").count("shell-unread-count", "{{count}} unread", "{{count}} unread", n);
            let span = |class: &str, text: Option<&str>| {
                let el = document().create_element("span").ok()?;
                el.set_class_name(class);
                el.set_text_content(text);
                Some(el)
            };
            let Some(dot) = span("globe-nav__dot", None) else { return };
            if let Some(words) = span("sr-only", Some(&said)) {
                let _ = dot.append_child(&words);
            }
            // Before the fallback link, as React orders the dock.
            if let Some(peek) = find::<Element>(&globe.root, ".globe-nav__peek") {
                let _ = peek.after_with_node_1(&dot);
            }
            let Some((pin, badge)) = inbox_pin.zip(span("globe-nav__count", None)) else { return };
            let shown = if n > 99 { "99+".to_owned() } else { n.to_string() };
            if let Some(figure) = span("", Some(&shown)) {
                let _ = figure.remove_attribute("class");
                let _ = figure.set_attribute("aria-hidden", "true");
                let _ = badge.append_child(&figure);
            }
            if let Some(words) = span("sr-only", Some(&said)) {
                let _ = badge.append_child(&words);
            }
            let _ = pin.append_child(&badge);
        });
    });
    // It lasts as long as the page.
    std::mem::forget(owner);
}

/// The docked ball goes up with the finger, growing as it goes, the veil coming with it.
fn pull(globe: Ref, dy: f64) {
    let Some(scene) = globe.root.parent_element().map(JsCast::unchecked_into::<HtmlElement>) else { return };
    let travel = globe.pull.get().unwrap_or_else(|| {
        let ball = globe.button.get_bounding_client_rect();
        let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
        set_attr(&globe.root, "data-pulling", Some(""));
        (ball.top() + ball.height() / 2.0 - height / 2.0).max(96.0)
    });
    globe.pull.set(Some(travel));
    let y = pull_offset(dy, travel);
    let mut px = fixed(y, 1);
    px.push_str("px");
    set_style(&scene, "--pull-y", Some(&px));
    set_style(&scene, "--pull", Some(&fixed((-y / travel).clamp(0.0, 1.0), 3)));
    chrome::animate(120.0);
}

fn rtl() -> bool {
    document().document_element().is_some_and(|html| html.get_attribute("dir").as_deref() == Some("rtl"))
}

fn peek(globe: Ref, side: &str) -> Option<String> {
    find::<Element>(&globe.root, &[".globe-nav__peek > [data-side='", side, "']"].concat())?.get_attribute("data-to")
}

/// A label at the ball's side names the section the sideways press heads to.
fn swipe(globe: Ref, dx: f64) {
    let side = if (dx < 0.0) != rtl() { "next" } else { "prev" };
    let mut px = fixed(dx.round(), 0);
    px.push_str("px");
    set_style(&globe.root, "--swipe-x", Some(&px));
    let shown = (dx.abs() > 16.0 && peek(globe, side).is_some()).then_some(side);
    set_attr(&globe.root, "data-swipe", shown);
}

/// The press let go: its offset on the gesture's axis and its velocity there, px per ms.
fn swipe_end(globe: Ref, offset: f64, velocity: f64) {
    set_attr(&globe.root, "data-swipe", None);
    set_style(&globe.root, "--swipe-x", None);
    let side = match swipe_step(offset, velocity, rtl()) {
        0 => return,
        1 => "next",
        _ => "prev",
    };
    if let Some(href) = peek(globe, side) {
        go(&href);
    }
}

fn pull_end(globe: Ref, offset: f64, velocity: f64) {
    let travel = globe.pull.take().unwrap_or(320.0);
    let opens = pull_opens(offset, velocity, travel);
    // The rest of the way at the speed the finger left it (the curve starts fast), within 140 to 380ms.
    let at = (-pull_offset(offset, travel) / travel).clamp(0.0, 1.0);
    let rest = (if opens { 1.0 - at } else { at }) * travel;
    let speed = velocity.abs();
    let ms = if speed > 0.05 { rest / speed * 1.8 } else { 120.0 + rest };
    let ms = (ms.clamp(140.0, 380.0) * motion::TEMPO).round();
    let mut duration = fixed(ms, 0);
    duration.push_str("ms");
    set_style(&globe.root, "--globe-dur", Some(&duration));
    if opens {
        set_attr(&globe.root, "data-open", Some(""));
    }
    set_attr(&globe.root, "data-pulling", None);
    if let Some(scene) = globe.root.parent_element().map(JsCast::unchecked_into::<HtmlElement>) {
        set_style(&scene, "--pull-y", None);
        set_style(&scene, "--pull", None);
    }
    chrome::animate(ms + 60.0);
    set_timeout(move || set_style(&globe.root, "--globe-dur", None), Duration::from_millis(ms as u64 + 80));
    if opens {
        set_open(globe, true);
    }
}
