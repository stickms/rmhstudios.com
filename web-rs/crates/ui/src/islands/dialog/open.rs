//! [`Dialog`] in the browser.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, KeyboardEvent, PointerEvent};

use super::{Close, Look};
use crate::browser::dom::{self, Listener, capture, on};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

const CLOSE: &str = "absolute right-3 inline-flex size-11 items-center justify-center rounded-site text-site-text-muted \
    transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle hover:text-site-text disabled:pointer-events-none ";
const TABBABLE: &str = "a[href],area[href],button,input:not([type=\"hidden\"]),select,textarea,iframe,audio[controls],\
    video[controls],summary,[contenteditable]:not([contenteditable=\"false\"]),[tabindex]";

/// An open dialog. Clones are the same dialog.
#[derive(Clone)]
pub struct Dialog(Rc<State>);

struct State {
    scrim: Element,
    content: Element,
    close: Option<Element>,
    id: u32,
    opener: Option<HtmlElement>,
    hidden: RefCell<Vec<Element>>,
    closing: Cell<bool>,
    since: f64,
    listeners: RefCell<Vec<Listener>>,
    dismissed: RefCell<Option<Box<dyn Fn()>>>,
    closed: RefCell<Vec<Box<dyn FnOnce()>>>,
    guard: RefCell<Option<Rc<dyn Fn() -> bool>>>,
}

#[derive(Default)]
struct Page {
    stack: Vec<Dialog>,
    listeners: Vec<Listener>,
    /// The body's own `overflow`, `padding-right` and `pointer-events`, while it is locked.
    body: Option<[String; 3]>,
    ids: u32,
}

thread_local!(static PAGE: RefCell<Page> = RefCell::default());

const LOCKED: [&str; 3] = ["overflow", "padding-right", "pointer-events"];

impl Dialog {
    /// Opens a dialog whose body is `html`. `dismissed` runs when the reader closes it (Escape, a press outside, a
    /// close button or a `data-act="dismiss"`), not when [`Dialog::close`] does.
    pub fn open(look: Look, html: &str, dismissed: impl Fn() + 'static) -> Option<Self> {
        let id = PAGE.with_borrow_mut(|p| {
            p.ids += 1;
            p.ids
        });
        let opener = document()
            .active_element()
            .filter(|e| e.tag_name() != "BODY")
            .and_then(|e| e.dyn_into::<HtmlElement>().ok());
        let part = |name: &str| {
            if look.bare { String::new() } else { [r#" data-slot="dialog-"#, name, "\""].concat() }
        };
        // On a page of the site the controls in here are the site's (components/ui/liquid.css), though this stands
        // outside it.
        let on_site = !look.bare && document().query_selector(".site-shell").ok().flatten().is_some();
        let motion = |name: &str| {
            if look.bare { [r#" data-motion=""#, name, "\""].concat() } else { String::new() }
        };
        let scrim = dom::build(
            &[
                r#"<div data-state="open""#,
                &part("overlay"),
                &motion("fade"),
                r#" class=""#,
                look.scrim,
                r#"" style="pointer-events: auto;"></div>"#,
            ]
            .concat(),
        )?;
        let id_text = id.to_string();
        let content = dom::build(
            &[
                r#"<div role="dialog" id="dialog-"#,
                &id_text,
                r#"" data-state="open" tabindex="-1""#,
                &part("content"),
                &motion("rise"),
                if on_site { r#" data-orbit-scope="true""# } else { "" },
                if look.fullscreen { r#" data-mobile-fullscreen="true""# } else { "" },
                r#" class=""#,
                look.class,
                r#"" style="pointer-events: auto;"></div>"#,
            ]
            .concat(),
        )?;
        let close = (!look.bare).then(|| close_button(&look)).flatten();
        if let Some(close) = &close {
            let _ = content.append_child(close);
        }
        let dialog = Dialog(Rc::new(State {
            scrim,
            content,
            close,
            id,
            opener,
            hidden: RefCell::default(),
            closing: Cell::new(false),
            since: window().performance().map_or(0.0, |p| p.now()),
            listeners: RefCell::default(),
            dismissed: RefCell::new(Some(Box::new(dismissed))),
            closed: RefCell::default(),
            guard: RefCell::default(),
        }));
        if look.described {
            let _ = dialog.0.content.set_attribute("aria-describedby", &["dialog-", &id_text, "-description"].concat());
        }
        dialog.fill(html);

        let body = dom::body()?;
        lock();
        body.append_child(&dialog.0.scrim).ok()?;
        body.append_child(&dialog.0.content).ok()?;
        hide_outside(&dialog.0.content, &mut dialog.0.hidden.borrow_mut());
        push(dialog.clone());

        let this = dialog.clone();
        dialog.on("click", move |_, event| {
            if dom::act(&event).as_deref() == Some("dismiss") {
                this.dismiss();
            }
        });
        let this = dialog.clone();
        dialog.on("keydown", move |_, event| this.tab(event.unchecked_into()));
        if look.fullscreen && crate::browser::motion::media("(max-width: 639px) and (pointer: coarse)") {
            dialog.grab_handle();
        }

        let target = dom::find(&dialog.0.content, "[data-autofocus]");
        if look.focus_self {
            dom::focus(&dialog.0.content);
        } else if let Some(target) = target {
            dom::focus(&target);
        } else {
            focus_first(&dialog.0.content);
        }
        Some(dialog)
    }

    /// Opens a dialog and mounts `view` in it, for islands.
    pub fn view<N: IntoView + 'static>(
        look: Look,
        view: impl FnOnce() -> N + 'static,
        dismissed: impl Fn() + 'static,
    ) -> Option<Self> {
        let dialog = Self::open(look, "", dismissed)?;
        let handle = leptos::mount::mount_to(dialog.0.content.clone().unchecked_into(), view);
        if let Some(close) = &dialog.0.close {
            let _ = dialog.0.content.append_child(close);
        }
        focus_first(&dialog.0.content);
        dialog.on_closed(move || drop(handle));
        Some(dialog)
    }

    /// The dialog's element: what is found and listened to.
    pub fn content(&self) -> &Element {
        &self.0.content
    }

    /// Replaces the body, keeping the close button.
    pub fn fill(&self, html: &str) {
        let content = &self.0.content;
        content.set_inner_html(html);
        if let Some(close) = &self.0.close {
            let _ = content.append_child(close);
        }
        let id = self.0.id.to_string();
        for (marker, end) in [("[data-dialog-title]", "-title"), ("[data-dialog-description]", "-description")] {
            let name = ["dialog-", &id, end].concat();
            if let Some(element) = dom::find::<Element>(content, marker) {
                let _ = element.remove_attribute(marker.trim_matches(['[', ']']));
                element.set_id(&name);
            }
            if end == "-title" {
                let _ = content.set_attribute("aria-labelledby", &name);
            }
        }
        let active = document().active_element();
        if content.is_connected() && !content.contains(active.as_deref()) {
            dom::focus(content);
        }
    }

    /// Listens on the dialog for as long as it is open.
    pub fn on(&self, event: &'static str, mut run: impl FnMut(&Element, Event) + 'static) {
        let content = self.0.content.clone();
        let listener = on(&self.0.content, event, move |event| run(&content, event));
        self.0.listeners.borrow_mut().push(listener);
    }

    /// Runs once the dialog has left the page.
    pub fn on_closed(&self, run: impl FnOnce() + 'static) {
        self.0.closed.borrow_mut().push(Box::new(run));
    }

    /// Asked before the reader closes it: `false` holds it open, for a dialog that would lose what was typed. The
    /// guard may then ask them and [`Dialog::close`] it itself.
    pub fn guard(&self, may: impl Fn() -> bool + 'static) {
        *self.0.guard.borrow_mut() = Some(Rc::new(may));
    }

    pub fn is_open(&self) -> bool {
        !self.0.closing.get()
    }

    /// Closes it as the reader would.
    pub fn dismiss(&self) {
        // A send that must not be lost sight of holds the dialog open.
        let guard = self.0.guard.borrow().clone();
        if self.is_open() && !self.0.content.has_attribute("data-busy") && guard.is_none_or(|may| may()) {
            self.close();
            let dismissed = self.0.dismissed.borrow_mut().take();
            if let Some(dismissed) = dismissed {
                dismissed();
            }
        }
    }

    /// Starts the exit, then takes it off the page and hands focus back.
    pub fn close(&self) {
        if self.0.closing.replace(true) {
            return;
        }
        for element in [&self.0.scrim, &self.0.content] {
            let _ = element.set_attribute("data-state", "closed");
        }
        // The exit is whatever animation the closed state declares (dialog.css); with none it goes at once.
        let style = window().get_computed_style(&self.0.content).ok().flatten();
        let said = |name: &str| style.as_ref().and_then(|s| s.get_property_value(name).ok()).unwrap_or_default();
        let mut wait = 0.0;
        if said("animation-name") != "none" && said("display") != "none" {
            let duration = said("animation-duration");
            let seconds = dom::parsed(&duration);
            wait = seconds * if duration.ends_with("ms") { 1.0 } else { 1000.0 } + 100.0;
            let this = self.clone();
            self.on("animationend", move |content, event| {
                if event.target().as_ref() == Some(content.as_ref()) {
                    this.later(0.0);
                }
            });
        }
        self.later(wait);
    }

    fn later(&self, ms: f64) {
        let this = self.clone();
        set_timeout(move || this.remove(), Duration::from_millis(ms as u64));
    }

    fn remove(&self) {
        let state = &self.0;
        if !state.content.is_connected() {
            return;
        }
        state.scrim.remove();
        state.content.remove();
        for element in state.hidden.take() {
            let _ = element.remove_attribute("aria-hidden");
        }
        pop(state.id);
        unlock();
        state.listeners.take();
        state.dismissed.take();
        state.guard.take();
        if let Some(opener) = &state.opener
            && opener.is_connected()
        {
            let _ = opener.focus();
        }
        for closed in state.closed.take() {
            closed();
        }
    }

    /// Tab stays inside.
    fn tab(&self, event: KeyboardEvent) {
        if event.default_prevented() || event.key() != "Tab" || event.alt_key() || event.ctrl_key() || event.meta_key()
        {
            return;
        }
        let items = tabbables(&self.0.content);
        let active = document().active_element();
        let content: &Element = &self.0.content;
        let (Some(first), Some(last)) = (items.first(), items.last()) else {
            if active.as_ref() == Some(content) {
                event.prevent_default();
            }
            return;
        };
        let at = |e: &HtmlElement| active.as_ref() == Some(e.as_ref());
        let to = if !event.shift_key() && at(last) {
            first
        } else if event.shift_key() && (at(first) || active.as_ref() == Some(content)) {
            last
        } else {
            return;
        };
        event.prevent_default();
        let _ = to.focus();
    }

    /// The strip at the top of a phone's sheet: dragged far or fast enough, it dismisses (`useFluidDrag`).
    fn grab_handle(&self) {
        const HEIGHT: &str = "calc(max(0.5rem, env(safe-area-inset-top)) + 1.75rem)";
        let Some(handle) = dom::build(
            r#"<div class="absolute inset-x-14 top-0 z-10 flex cursor-grab items-end justify-center pb-2 active:cursor-grabbing" aria-hidden="true"><span class="h-1 w-9 rounded-full bg-site-text-muted/45"></span></div>"#,
        ) else {
            return;
        };
        let _ = handle.set_attribute("style", &["touch-action: none; height: ", HEIGHT].concat());
        let _ = self.0.content.insert_adjacent_element("afterbegin", &handle);
        style(&self.0.content, "padding-top", HEIGHT);
        // Where the finger went down, and when.
        let from = Rc::new(Cell::new(None::<(i32, f64)>));
        let (down, up) = (from.clone(), from.clone());
        let target = handle.clone();
        let content = self.0.content.clone();
        let this = self.clone();
        let mut listeners = self.0.listeners.borrow_mut();
        listeners.push(on(&handle, "pointerdown", move |event| {
            let event: PointerEvent = event.unchecked_into();
            let _ = target.set_pointer_capture(event.pointer_id());
            down.set(Some((event.client_y(), event.time_stamp())));
        }));
        listeners.push(on(&handle, "pointermove", move |event| {
            let event: PointerEvent = event.unchecked_into();
            if let Some((start, _)) = from.get() {
                let by = (event.client_y() - start).max(0);
                style(&content, "translate", &["0 ", &dom::number(by.into()), "px"].concat());
            }
        }));
        for name in ["pointerup", "pointercancel"] {
            let (from, this) = (up.clone(), this.clone());
            listeners.push(on(&handle, name, move |event| {
                let event: PointerEvent = event.unchecked_into();
                let Some((start, at)) = from.take() else { return };
                let by = f64::from((event.client_y() - start).max(0));
                let speed = by / (event.time_stamp() - at).max(1.0);
                let height = f64::from(this.0.content.client_height());
                if event.type_() == "pointerup" && by + speed * 200.0 > height * 0.5 {
                    this.dismiss();
                } else {
                    style(&this.0.content, "translate", "");
                }
            }));
        }
    }
}

fn close_button(look: &Look) -> Option<Element> {
    let top = if look.fullscreen { "top-[max(0.5rem,env(safe-area-inset-top))] sm:top-3" } else { "top-2.5 sm:top-3" };
    let hidden = look.close == Close::Hidden;
    dom::build(
        &[
            r#"<button type="button" data-act="dismiss" class=""#,
            CLOSE,
            top,
            if hidden { " hidden\" hidden>" } else { "\">" },
            &markup(Icon::X, "h-4 w-4"),
            r#"<span class="sr-only">"#,
            &dom::esc(use_t("c-ui").s("close", "Close")),
            "</span></button>",
        ]
        .concat(),
    )
}

fn style(element: &Element, name: &str, value: &str) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.style().set_property(name, value);
    }
}

fn top() -> Option<Dialog> {
    PAGE.with_borrow(|p| p.stack.last().cloned())
}

fn push(dialog: Dialog) {
    PAGE.with_borrow_mut(|p| {
        if p.stack.is_empty() {
            let page: web_sys::EventTarget = document().into();
            p.listeners = vec![
                capture(&page, "keydown", |event| {
                    let event: KeyboardEvent = event.unchecked_into();
                    // A menu open in the dialog has claimed its Escape by now.
                    if event.key() == "Escape"
                        && !event.default_prevented()
                        && let Some(dialog) = top()
                    {
                        event.prevent_default();
                        dialog.dismiss();
                    }
                }),
                on(&page, "pointerdown", |event| pressed(event.unchecked_into())),
                // Focus that leaves the top dialog goes back to it.
                on(&page, "focusin", |event| {
                    let target = event.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
                    if let Some(dialog) = top()
                        && dialog.is_open()
                        && !dialog.0.content.contains(target.as_ref())
                        && !in_menu(target.as_ref())
                    {
                        dom::focus(&dialog.0.content);
                    }
                }),
                // A touch scroll must not move the page behind.
                add_touch(&page),
            ];
        }
        p.stack.push(dialog);
    });
}

fn add_touch(page: &web_sys::EventTarget) -> Listener {
    on(page, "touchmove", |event| {
        let target = event.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
        let inside = PAGE.with_borrow(|p| p.stack.iter().any(|d| d.0.content.contains(target.as_ref())));
        let touches = event.dyn_ref::<web_sys::TouchEvent>().map_or(1, |e| e.touches().length());
        if !inside && !in_menu(target.as_ref()) && touches < 2 {
            event.prevent_default();
        }
    })
}

/// A menu put on `<body>` from inside a dialog is part of it (`use-focus-branch.ts`).
fn in_menu(node: Option<&web_sys::Node>) -> bool {
    let element = node.and_then(|n| n.dyn_ref::<Element>().cloned().or_else(|| n.parent_element()));
    element.and_then(|e| e.closest("[data-slot='anchored-menu'][data-in-dialog]").ok().flatten()).is_some()
}

fn pop(id: u32) {
    // The listeners are dropped outside the borrow; none of them is running (removal is on a timer).
    let _listeners = PAGE.with_borrow_mut(|p| {
        p.stack.retain(|d| d.0.id != id);
        p.stack.is_empty().then(|| std::mem::take(&mut p.listeners))
    });
}

/// A press outside the top dialog dismisses it.
fn pressed(event: PointerEvent) {
    let Some(dialog) = top() else { return };
    // A right click behind a dialog is not a request to leave, nor is a press that began before it opened.
    if event.button() == 2 || (event.button() == 0 && event.ctrl_key()) || event.time_stamp() < dialog.0.since {
        return;
    }
    let target = event.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
    if dialog.0.content.contains(target.as_ref()) || in_menu(target.as_ref()) {
        return;
    }
    if event.pointer_type() != "touch" {
        return dialog.dismiss();
    }
    // A touch may be the start of a scroll: wait for the click it becomes.
    let once = Rc::new(Cell::new(false));
    let listener = capture(&document().into(), "click", move |_| {
        if !once.replace(true) && top().is_some_and(|t| t.0.id == dialog.0.id) {
            dialog.dismiss();
        }
    });
    PAGE.with_borrow_mut(|p| {
        p.listeners.truncate(4);
        p.listeners.push(listener);
    });
}

fn lock() {
    PAGE.with_borrow_mut(|p| {
        if !p.stack.is_empty() || p.body.is_some() {
            return;
        }
        let (Some(body), Some(root)) = (dom::body(), document().document_element()) else { return };
        let css = body.style();
        p.body = Some(LOCKED.map(|name| css.get_property_value(name).unwrap_or_default()));
        // A root that keeps its gutter already holds still; another gets the scrollbar's width back.
        let computed = |element: &Element, name: &str| {
            let style = window().get_computed_style(element).ok().flatten();
            style.and_then(|s| s.get_property_value(name).ok()).unwrap_or_default()
        };
        if !computed(&root, "scrollbar-gutter").starts_with("stable") {
            let bar =
                window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(0.0) - f64::from(root.client_width());
            if bar > 0.0 {
                let had = dom::parsed(&computed(&body, "padding-right"));
                let _ = css.set_property("padding-right", &dom::px(had + bar));
            }
        }
        let _ = css.set_property("overflow", "hidden");
        let _ = css.set_property("pointer-events", "none");
    });
}

fn unlock() {
    PAGE.with_borrow_mut(|p| {
        if !p.stack.is_empty() {
            return;
        }
        let (Some(saved), Some(body)) = (p.body.take(), dom::body()) else { return };
        for (name, value) in LOCKED.iter().zip(saved) {
            let _ = body.style().set_property(name, &value);
        }
    });
}

/// `aria-hidden` on everything beside the dialog and beside each of its ancestors, live regions aside.
fn hide_outside(target: &Element, hidden: &mut Vec<Element>) {
    let mut node = target.clone();
    while let Some(parent) = node.parent_element() {
        let children = parent.children();
        for sibling in (0..children.length()).filter_map(|at| children.item(at)) {
            if sibling == node
                || sibling.tag_name() == "SCRIPT"
                || sibling.has_attribute("aria-live")
                || sibling.get_attribute("aria-hidden").as_deref() == Some("true")
            {
                continue;
            }
            let _ = sibling.set_attribute("aria-hidden", "true");
            hidden.push(sibling);
        }
        if parent.tag_name() == "BODY" {
            break;
        }
        node = parent;
    }
}

/// What Tab can land on inside `root`, in order.
pub fn tabbables(root: &Element) -> Vec<HtmlElement> {
    let Ok(all) = root.query_selector_all(TABBABLE) else { return Vec::new() };
    (0..all.length())
        .filter_map(|at| all.item(at)?.dyn_into::<HtmlElement>().ok())
        .filter(|e| {
            e.tab_index() >= 0
                && !e.hidden()
                && !e.has_attribute("disabled")
                && e.closest("[inert]").ok().flatten().is_none()
                && e.get_client_rects().length() > 0
                && window()
                    .get_computed_style(e)
                    .ok()
                    .flatten()
                    .is_none_or(|s| s.get_property_value("visibility").unwrap_or_default() != "hidden")
        })
        .collect()
}

/// Focus the first control, preferring one over a link.
fn focus_first(root: &Element) {
    let all = tabbables(root);
    match all.iter().find(|e| e.tag_name() != "A").or_else(|| all.first()) {
        Some(element) => {
            let _ = element.focus();
        }
        None => dom::focus(root),
    }
}
