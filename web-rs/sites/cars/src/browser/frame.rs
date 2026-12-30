//! The door menu and the coach door (`shared.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{all, document, later, on, one, set_attr, still, window};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent, MouseEvent};

use super::{attr, closest, first, make, set_style, text};

/// How long the doors stay shut for a page that does not come.
const HOLD_MAX_MS: i32 = 2500;

pub fn start() {
    menu();
    arrive();
    leaving();
    // A page brought back from the back-forward cache comes as it was left.
    on(&window(), "pageshow", |_| {
        for wipe in all(".rmhc-wipe[data-phase]") {
            wipe.remove();
        }
    });
}

fn focus(element: &Element) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.focus();
    }
}

fn menu() {
    let (Some(toggle), Some(menu)) = (one(".rmhc-nav-toggle"), one("#rmhc-menu")) else { return };
    let Some(body) = document().body() else { return };
    let open = Rc::new(Cell::new(false));
    let overflow = Rc::new(RefCell::new(String::new()));
    let set: Rc<dyn Fn(bool)> = {
        let (toggle, menu, open) = (toggle.clone(), menu.clone(), open.clone());
        Rc::new(move |to: bool| {
            if open.replace(to) == to {
                return;
            }
            set_attr(&toggle, "aria-expanded", Some(if to { "true" } else { "false" }));
            text(&toggle, &attr(&toggle, if to { "data-close" } else { "data-open" }));
            set_attr(&menu, "hidden", (!to).then_some(""));
            for behind in all(".rmhc-root main, .rmhc-root footer") {
                set_attr(&behind, "inert", to.then_some(""));
            }
            if to {
                if let Some(link) = first(&menu, "a") {
                    focus(&link);
                }
                *overflow.borrow_mut() = body.style().get_property_value("overflow").unwrap_or_default();
                set_style(&body, "overflow", "hidden");
            } else {
                set_style(&body, "overflow", &overflow.borrow());
                focus(&toggle);
            }
        })
    };
    on(&toggle, "click", {
        let (set, open) = (set.clone(), open.clone());
        move |_| set(!open.get())
    });
    on(&document(), "keydown", {
        let set = set.clone();
        move |event| {
            if event.dyn_ref::<KeyboardEvent>().is_some_and(|key| key.key() == "Escape") {
                set(false);
            }
        }
    });
    on(&menu, "click", {
        let set = set.clone();
        move |event| {
            if closest(&event, "a").is_some() {
                set(false);
            }
        }
    });
    on(&window(), "pageshow", move |_| set(false));
}

fn animation_name(event: &web_sys::Event) -> String {
    js_sys::Reflect::get(event, &"animationName".into()).ok().and_then(|name| name.as_string()).unwrap_or_default()
}

/// The server's doors stand shut and part by their own animation; they are taken away when they have.
fn arrive() {
    let Some(wipe) = one(".rmhc-arrive") else { return };
    if still() {
        wipe.remove();
        return;
    }
    let parted = wipe.clone();
    on(&wipe, "animationend", move |event| {
        if animation_name(&event) == "rmhc-wipe-open" {
            parted.remove();
        }
    });
    later(900, move || wipe.remove());
}

/// The first half of a move inside the site: the doors close, and the next document arrives behind shut doors of its
/// own.
fn leaving() {
    on(&document(), "click", |event| {
        let Some(click) = event.dyn_ref::<MouseEvent>() else { return };
        let modified = click.meta_key() || click.ctrl_key() || click.shift_key() || click.alt_key();
        if event.default_prevented() || click.button() != 0 || modified || still() {
            return;
        }
        let Some(link) = closest(&event, "a[href]") else { return };
        let href = attr(&link, "href");
        if !(href == "/rmh-cars" || href.starts_with("/rmh-cars/")) || link.has_attribute("target") {
            return;
        }
        if window().location().pathname().is_ok_and(|path| path == href) {
            return;
        }
        let (Some(root), Some(wipe)) = (one(".rmhc-root"), make("div", "rmhc-wipe")) else { return };
        set_attr(&wipe, "data-phase", Some("close"));
        set_attr(&wipe, "aria-hidden", Some("true"));
        for side in ["rmhc-wipe-door rmhc-wipe-door-s", "rmhc-wipe-door rmhc-wipe-door-e"] {
            let Some(door) = make("span", side) else { return };
            let _ = wipe.append_child(&door);
        }
        if root.append_child(&wipe).is_err() {
            return;
        }
        event.prevent_default();
        let gone = Rc::new(Cell::new(false));
        let go = Rc::new(move || {
            if !gone.replace(true) {
                let _ = window().location().assign(&href);
            }
        });
        on(&wipe, "animationend", {
            let (go, wipe) = (go.clone(), wipe.clone());
            move |event| match animation_name(&event).as_str() {
                "rmhc-wipe-close" => go(),
                "rmhc-wipe-open" => wipe.remove(),
                _ => {}
            }
        });
        later(250, move || go());
        later(HOLD_MAX_MS, move || {
            set_attr(&wipe, "data-phase", Some("open"));
            later(600, move || wipe.remove());
        });
    });
}
