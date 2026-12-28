//! Toasts (`lib/toast.ts`): the elements and behaviour of sonner 2's `<Toaster>` as `site-toaster.tsx` sets it up
//! (bottom right, three showing, 4s, expanding and pausing under the pointer, swiped away down or right).
//! `toast::success("Saved")`, or [`Toast`] for an action, a description, a length or an id to update.

use std::cell::RefCell;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, KeyboardEvent, PointerEvent};

use crate::browser::dom::{self, Listener, on, px};
use crate::browser::visible;

const GAP: f64 = 14.0;
const LIFETIME: f64 = 4000.0;
const SHOWN: usize = 3;
const EXIT: Duration = Duration::from_millis(200);

const PALETTE: &str = "--normal-bg: var(--site-surface); --normal-bg-hover: var(--site-bg-subtle); \
    --normal-text: var(--site-text); --normal-border: var(--site-border); \
    --normal-border-hover: var(--site-border); --success-bg: var(--site-surface); \
    --success-text: var(--site-success); --success-border: var(--site-border); \
    --info-bg: var(--site-surface); --info-text: var(--site-text); --info-border: var(--site-border); \
    --warning-bg: var(--site-surface); --warning-text: var(--site-text); \
    --warning-border: var(--site-border); --error-bg: var(--site-surface); \
    --error-text: var(--site-danger); --error-border: var(--site-border); --width: 356px; --gap: 14px; \
    --offset-top: 24px; --offset-right: 1rem; --offset-bottom: var(--toast-bottom); --offset-left: 24px; \
    --mobile-offset-top: 16px; --mobile-offset-right: 0.75rem; \
    --mobile-offset-bottom: var(--site-floating-reserve); --mobile-offset-left: 0.75rem; \
    --front-toast-height: ";

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    Success,
    Error,
    Info,
    Warning,
}

/// One toast before it is shown.
pub struct Toast {
    kind: Kind,
    title: String,
    description: Option<String>,
    action: Option<Button>,
    cancel: Option<Button>,
    duration: f64,
    id: Option<String>,
}

type Button = (String, Box<dyn Fn()>);

impl Toast {
    pub fn new(kind: Kind, title: impl Into<String>) -> Self {
        Self { kind, title: title.into(), description: None, action: None, cancel: None, duration: LIFETIME, id: None }
    }

    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// A button (Undo, View) that runs `run` and takes the toast away.
    pub fn action(mut self, label: impl Into<String>, run: impl Fn() + 'static) -> Self {
        self.action = Some((label.into(), Box::new(run)));
        self
    }

    pub fn cancel(mut self, label: impl Into<String>, run: impl Fn() + 'static) -> Self {
        self.cancel = Some((label.into(), Box::new(run)));
        self
    }

    /// How long it stays, in ms; `f64::INFINITY` until dismissed.
    pub fn duration(mut self, ms: f64) -> Self {
        self.duration = ms;
        self
    }

    /// A toast already showing under this id is updated instead.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn show(self) -> String {
        TOASTER.with_borrow_mut(|t| t.show(self))
    }
}

pub fn success(message: impl Into<String>) -> String {
    Toast::new(Kind::Success, message).show()
}

pub fn error(message: impl Into<String>) -> String {
    Toast::new(Kind::Error, message).show()
}

pub fn info(message: impl Into<String>) -> String {
    Toast::new(Kind::Info, message).show()
}

pub fn dismiss(id: &str) {
    let found = TOASTER.with_borrow(|t| t.items.iter().find(|i| i.id == id).map(|i| i.number));
    if let Some(number) = found {
        remove(number);
    }
}

struct Item {
    number: u32,
    id: String,
    element: Element,
    actions: [Option<Button>; 2],
    /// Time left, and when the running timer started.
    left: f64,
    since: f64,
    timer: Option<TimeoutHandle>,
    height: f64,
    removed: bool,
}

#[derive(Default)]
struct Toaster {
    /// The live region stays once made; the list is there while there are toasts.
    region: Option<Element>,
    list: Option<Element>,
    /// Newest first.
    items: Vec<Item>,
    expanded: bool,
    interacting: bool,
    /// The press being dragged: the toast, where it began, when, and along which axis.
    swipe: Option<(u32, i32, i32, f64, Option<bool>)>,
    /// Where focus was before it came into the list.
    returns_to: Option<HtmlElement>,
    listeners: Vec<Listener>,
    numbers: u32,
}

thread_local!(static TOASTER: RefCell<Toaster> = RefCell::default());

impl Toaster {
    fn show(&mut self, toast: Toast) -> String {
        if self.region.is_none() {
            // sonner's own sheet, which it too puts in the page itself.
            if let (Some(head), Ok(style)) = (document().head(), document().create_element("style")) {
                style.set_text_content(Some(include_str!("toast.css")));
                let _ = head.append_child(&style);
            }
            self.region = dom::append(
                r#"<section aria-label="Notifications alt+T" tabindex="-1" aria-live="polite" aria-relevant="additions text" aria-atomic="false" data-react-aria-top-layer="true"></section>"#,
            );
            let page: web_sys::EventTarget = document().into();
            self.listeners.push(on(&page, "keydown", |event| hotkey(event.unchecked_into())));
            self.listeners.push(on(&page, "visibilitychange", |_| retime()));
        }
        let existing = toast.id.as_deref().and_then(|id| self.items.iter().position(|i| i.id == id && !i.removed));
        self.numbers += 1;
        let number = self.numbers;
        let id = toast.id.clone().unwrap_or_else(|| ["site-toast-", &number.to_string()].concat());
        let Some(element) = element(&toast) else { return id };
        let actions = [toast.action, toast.cancel];
        let item = Item {
            number,
            id: id.clone(),
            element,
            actions,
            left: toast.duration,
            since: 0.0,
            timer: None,
            height: 0.0,
            removed: false,
        };
        match existing {
            Some(at) => {
                let old = std::mem::replace(&mut self.items[at], item);
                if let Some(timer) = old.timer {
                    timer.clear();
                }
                let new = &self.items[at].element;
                let _ = new.set_attribute("data-mounted", "true");
                let _ = old.element.replace_with_with_node_1(new);
            }
            None => {
                self.items.insert(0, item);
                if self.list.is_none() {
                    self.open_list();
                }
                if let Some(list) = &self.list {
                    let _ = list.prepend_with_node_1(&self.items[0].element);
                }
                // The enter transition needs one frame as it was.
                let element = self.items[0].element.clone();
                request_animation_frame(move || {
                    let _ = element.set_attribute("data-mounted", "true");
                });
            }
        }
        let at = existing.unwrap_or(0);
        self.items[at].height = measure(&self.items[at].element);
        self.layout();
        self.retime();
        id
    }

    fn open_list(&mut self) {
        let Some(region) = &self.region else { return };
        let dir = document().document_element().and_then(|h| h.get_attribute("dir")).unwrap_or_else(|| "ltr".into());
        let Some(list) = dom::build(
            &[
                r#"<ol dir=""#,
                &dom::esc(&dir),
                r#"" tabindex="-1" data-sonner-toaster="true" data-sonner-theme=""#,
                theme(),
                r#"" data-y-position="bottom" data-x-position="right"></ol>"#,
            ]
            .concat(),
        ) else {
            return;
        };
        // The width is in there, and a new toast is measured inside it.
        let _ = list.set_attribute("style", &[PALETTE, "0px"].concat());
        let _ = region.append_child(&list);
        let target: web_sys::EventTarget = list.clone().into();
        for name in ["mouseenter", "mousemove"] {
            self.listeners.push(on(&target, name, |_| expand(true)));
        }
        self.listeners.push(on(&target, "mouseleave", |_| {
            if !TOASTER.with_borrow(|t| t.interacting) {
                expand(false);
            }
        }));
        self.listeners.push(on(&target, "pointerdown", |event| press(event.unchecked_into())));
        self.listeners.push(on(&target, "pointermove", |event| drag(event.unchecked_into())));
        self.listeners.push(on(&target, "pointerup", |_| lift()));
        self.listeners.push(on(&target, "click", clicked));
        self.listeners.push(on(&target, "focusin", |event| {
            let from = event.unchecked_into::<web_sys::FocusEvent>().related_target();
            let from = from.and_then(|t| t.dyn_into::<HtmlElement>().ok());
            TOASTER.with_borrow_mut(|t| {
                if t.returns_to.is_none() {
                    t.returns_to = from;
                }
            });
        }));
        self.listeners.push(on(&target, "focusout", |event| {
            let to = event.unchecked_into::<web_sys::FocusEvent>().related_target();
            let to = to.and_then(|t| t.dyn_into::<web_sys::Node>().ok());
            let back = TOASTER.with_borrow_mut(|t| {
                let inside = t.list.as_ref().is_some_and(|l| l.contains(to.as_ref()));
                if inside { None } else { t.returns_to.take() }
            });
            if let Some(back) = back {
                let _ = back.focus();
            }
        }));
        self.list = Some(list);
    }

    /// The stacking: each toast's place, and the list's height.
    fn layout(&mut self) {
        let count = self.items.len();
        if count <= 1 {
            self.expanded = false;
        }
        let mut before = 0.0;
        let mut at = 0.0;
        let mut front = 0.0;
        for (index, item) in self.items.iter().enumerate() {
            let element = &item.element;
            let set = |name: &str, value: bool| {
                let _ = element.set_attribute(name, if value { "true" } else { "false" });
            };
            set("data-front", index == 0);
            set("data-visible", index < SHOWN);
            set("data-expanded", self.expanded);
            let _ = element.set_attribute("data-index", &index.to_string());
            if item.removed {
                continue;
            }
            if front == 0.0 {
                front = item.height;
            }
            let index_text = index.to_string();
            for (name, value) in [
                ("--index", index_text.clone()),
                ("--toasts-before", index_text),
                ("--z-index", (count - index).to_string()),
                ("--offset", px(at * GAP + before)),
                ("--initial-height", px(item.height)),
            ] {
                style(element, name, &value);
            }
            before += item.height;
            at += 1.0;
        }
        if let Some(list) = &self.list {
            let _ = list.set_attribute("style", &[PALETTE, &px(front)].concat());
        }
    }

    /// Runs the timers, or holds them while the list is open, pressed or unseen.
    fn retime(&mut self) {
        let now = js_sys::Date::now();
        let hold = self.expanded || self.interacting || !visible();
        for item in &mut self.items {
            if item.removed || !item.left.is_finite() {
                continue;
            }
            if hold {
                if let Some(timer) = item.timer.take() {
                    timer.clear();
                    item.left -= now - item.since;
                }
            } else if item.timer.is_none() {
                item.since = now;
                let number = item.number;
                let wait = Duration::from_millis(item.left.max(0.0) as u64);
                item.timer = set_timeout_with_handle(move || remove(number), wait).ok();
            }
        }
    }
}

fn retime() {
    TOASTER.with_borrow_mut(Toaster::retime);
}

fn style(element: &Element, name: &str, value: &str) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.style().set_property(name, value);
    }
}

fn measure(element: &Element) -> f64 {
    style(element, "height", "auto");
    let height = element.get_bounding_client_rect().height();
    style(element, "height", "");
    height
}

fn theme() -> &'static str {
    let dark = document().document_element().is_some_and(|h| h.class_list().contains("style-graphite"));
    if dark { "dark" } else { "light" }
}

fn element(toast: &Toast) -> Option<Element> {
    let (kind, icon) = match toast.kind {
        Kind::Plain => ("", ""),
        Kind::Success => (
            "success",
            r#"0 0 20 20" fill="currentColor" height="20" width="20" aria-hidden="true"><path fill-rule="evenodd" d="M10 18a8 8 0 100-16 8 8 0 000 16zm3.857-9.809a.75.75 0 00-1.214-.882l-3.483 4.79-1.88-1.88a.75.75 0 10-1.06 1.061l2.5 2.5a.75.75 0 001.137-.089l4-5.5z" clip-rule="evenodd""#,
        ),
        Kind::Error => (
            "error",
            r#"0 0 20 20" fill="currentColor" height="20" width="20" aria-hidden="true"><path fill-rule="evenodd" d="M18 10a8 8 0 11-16 0 8 8 0 0116 0zm-8-5a.75.75 0 01.75.75v4.5a.75.75 0 01-1.5 0v-4.5A.75.75 0 0110 5zm0 10a1 1 0 100-2 1 1 0 000 2z" clip-rule="evenodd""#,
        ),
        Kind::Info => (
            "info",
            r#"0 0 20 20" fill="currentColor" height="20" width="20" aria-hidden="true"><path fill-rule="evenodd" d="M18 10a8 8 0 11-16 0 8 8 0 0116 0zm-7-4a1 1 0 11-2 0 1 1 0 012 0zM9 9a.75.75 0 000 1.5h.253a.25.25 0 01.244.304l-.459 2.066A1.75 1.75 0 0010.747 15H11a.75.75 0 000-1.5h-.253a.25.25 0 01-.244-.304l.459-2.066A1.75 1.75 0 009.253 9H9z" clip-rule="evenodd""#,
        ),
        Kind::Warning => (
            "warning",
            r#"0 0 24 24" fill="currentColor" height="20" width="20" aria-hidden="true"><path fill-rule="evenodd" d="M9.401 3.003c1.155-2 4.043-2 5.197 0l7.355 12.748c1.154 2-.29 4.5-2.599 4.5H4.645c-2.309 0-3.752-2.5-2.598-4.5L9.4 3.003zM12 8.25a.75.75 0 01.75.75v3.75a.75.75 0 01-1.5 0V9a.75.75 0 01.75-.75zm0 8.25a.75.75 0 100-1.5.75.75 0 000 1.5z" clip-rule="evenodd""#,
        ),
    };
    let shade = if theme() == "dark" { "0.5" } else { "0.12" };
    let mut html = [
        r#"<li tabindex="0" data-sonner-toast="" data-styled="true" data-mounted="false" data-promise="false" data-swiped="false" data-removed="false" data-y-position="bottom" data-x-position="right" data-swiping="false" data-dismissible="true" data-swipe-out="false" data-type=""#,
        kind,
        r#"" style="background-color: var(--site-surface); box-shadow: 0 8px 24px rgba(0, 0, 0, "#,
        shade,
        r#"); border: 1px solid var(--site-border); border-radius: var(--site-radius); color: var(--site-text);">"#,
    ]
    .concat();
    if !icon.is_empty() {
        html += r#"<div data-icon=""><svg xmlns="http://www.w3.org/2000/svg" viewBox=""#;
        html += icon;
        html += "></path></svg></div>";
    }
    html += r#"<div data-content=""><div data-title="">"#;
    html += &dom::esc(&toast.title);
    html += "</div>";
    if let Some(description) = &toast.description {
        html += r#"<div data-description="">"#;
        html += &dom::esc(description);
        html += "</div>";
    }
    html += "</div>";
    for (button, name) in [(&toast.cancel, "cancel"), (&toast.action, "action")] {
        if let Some((label, _)) = button {
            html += &[r#"<button data-button="true" data-act=""#, name, r#"" data-"#, name, r#"="true">"#].concat();
            html += &dom::esc(label);
            html += "</button>";
        }
    }
    html += "</li>";
    dom::build(&html)
}

/// The toast a press or a click is in.
fn under(event: &Event) -> Option<u32> {
    let target = event.target()?.dyn_into::<Element>().ok()?.closest("[data-sonner-toast]").ok()??;
    TOASTER.with_borrow(|t| t.items.iter().find(|i| i.element == target).map(|i| i.number))
}

fn expand(open: bool) {
    TOASTER.with_borrow_mut(|t| {
        if t.expanded != open {
            t.expanded = open;
            t.layout();
            t.retime();
        }
    });
}

/// Alt+T opens the list and focuses it, Escape in it closes it.
fn hotkey(event: KeyboardEvent) {
    let list = TOASTER.with_borrow(|t| t.list.clone());
    let Some(list) = list else { return };
    if event.alt_key() && event.code() == "KeyT" {
        expand(true);
        dom::focus(&list);
    } else if event.code() == "Escape" && list.contains(document().active_element().as_deref()) {
        expand(false);
    }
}

fn press(event: PointerEvent) {
    let number = under(&event);
    let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
    TOASTER.with_borrow_mut(|t| {
        t.interacting = true;
        t.retime();
        let (Some(number), Some(target)) = (number, target) else { return };
        if event.button() == 2 || target.closest("button").ok().flatten().is_some() {
            return;
        }
        let _ = target.set_pointer_capture(event.pointer_id());
        t.swipe = Some((number, event.client_x(), event.client_y(), event.time_stamp(), None));
        if let Some(item) = t.items.iter().find(|i| i.number == number) {
            let _ = item.element.set_attribute("data-swiping", "true");
        }
    });
}

/// How far a drag of `delta` shows: in full toward an allowed side, held back the other way.
fn travel(delta: f64) -> f64 {
    if delta > 0.0 {
        return delta;
    }
    let damped = delta / (1.5 + delta.abs() / 20.0);
    if damped.abs() < delta.abs() { damped } else { delta }
}

fn drag(event: PointerEvent) {
    if window().get_selection().ok().flatten().is_some_and(|s| !String::from(s.to_string()).is_empty()) {
        return;
    }
    TOASTER.with_borrow_mut(|t| {
        let Some((number, x, y, _, axis)) = &mut t.swipe else { return };
        let (dx, dy) = (f64::from(event.client_x() - *x), f64::from(event.client_y() - *y));
        if axis.is_none() && (dx.abs() > 1.0 || dy.abs() > 1.0) {
            *axis = Some(dx.abs() > dy.abs());
        }
        let (number, axis) = (*number, *axis);
        let Some(item) = t.items.iter().find(|i| i.number == number) else { return };
        let (x, y) = match axis {
            Some(true) => (travel(dx), 0.0),
            Some(false) => (0.0, travel(dy)),
            None => return,
        };
        if x != 0.0 || y != 0.0 {
            let _ = item.element.set_attribute("data-swiped", "true");
        }
        style(&item.element, "--swipe-amount-x", &px(x));
        style(&item.element, "--swipe-amount-y", &px(y));
    });
}

fn lift() {
    let gone = TOASTER.with_borrow_mut(|t| {
        t.interacting = false;
        let swipe = t.swipe.take();
        t.retime();
        let (number, _, _, at, axis) = swipe?;
        let element = t.items.iter().find(|i| i.number == number)?.element.clone();
        let amount = |name: &str| {
            let style = element.dyn_ref::<HtmlElement>()?.style();
            style.get_property_value(name).ok().map(|v| dom::parsed(&v))
        };
        let sideways = axis == Some(true);
        let by = amount(if sideways { "--swipe-amount-x" } else { "--swipe-amount-y" }).unwrap_or(0.0);
        let _ = element.set_attribute("data-swiping", "false");
        let took = window().performance().map_or(1.0, |p| p.now()) - at;
        // Down and right are the ways out, whatever the speed of a drag the other way.
        if by > 0.0 && (by >= 45.0 || by / took.max(1.0) > 0.11) {
            let _ = element.set_attribute("data-swipe-out", "true");
            let _ = element.set_attribute("data-swipe-direction", if sideways { "right" } else { "down" });
            return Some(number);
        }
        let _ = element.set_attribute("data-swiped", "false");
        style(&element, "--swipe-amount-x", "0px");
        style(&element, "--swipe-amount-y", "0px");
        None
    });
    if let Some(number) = gone {
        remove(number);
    }
}

fn clicked(event: Event) {
    let (Some(number), Some(act)) = (under(&event), dom::act(&event)) else { return };
    let which = usize::from(act == "cancel");
    // Taken out so that it runs with the toaster free to take another toast.
    let button = TOASTER
        .with_borrow_mut(|t| t.items.iter_mut().find(|i| i.number == number).and_then(|i| i.actions[which].take()));
    if let Some((_, run)) = button {
        run();
        remove(number);
    }
}

fn remove(number: u32) {
    let found = TOASTER.with_borrow_mut(|t| {
        let item = t.items.iter_mut().find(|i| i.number == number && !i.removed)?;
        item.removed = true;
        if let Some(timer) = item.timer.take() {
            timer.clear();
        }
        let _ = item.element.set_attribute("data-removed", "true");
        t.layout();
        Some(())
    });
    if found.is_some() {
        set_timeout(move || drop_item(number), EXIT);
    }
}

fn drop_item(number: u32) {
    // Focus may be on what goes: take it out after the borrow, so that the focus events find the toaster free.
    let gone = TOASTER.with_borrow_mut(|t| {
        let at = t.items.iter().position(|i| i.number == number)?;
        let item = t.items.remove(at);
        t.layout();
        let list = t.items.is_empty().then(|| {
            t.expanded = false;
            t.interacting = false;
            // The region's two listeners stay.
            let listeners = t.listeners.split_off(2);
            (t.list.take(), listeners, t.returns_to.take())
        });
        Some((item.element, list))
    });
    let Some((element, list)) = gone else { return };
    element.remove();
    if let Some((list, listeners, returns_to)) = list {
        drop(listeners);
        if let Some(list) = list {
            list.remove();
        }
        if let Some(back) = returns_to {
            let _ = back.focus();
        }
    }
}
