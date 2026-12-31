//! The list of a `Select` (`components/ui/select.tsx`) over the trigger the server drew. The value chosen is the
//! trigger's `data-value`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent, Node};

use super::dom::{self, Listener, all, capture, on};
use super::listen;
use crate::calc::placement::{Align, Input, Rect, Side, place};
use crate::icons::{Icon, markup};

/// The value of an entry that is a group's heading (`<optgroup>`), not a choice.
pub const HEADING: &str = "\u{1}group";
/// A trigger of the app tier (`data-select-tier="app"`) has its list inside the app's shell, where `--app-*` lives.
const APP_PANEL: &str =
    "rounded-app-sm border border-app-border bg-app-surface text-app-text shadow-[var(--app-shadow)]";
const APP_ROW: &str = "rounded-none text-sm text-app-text [--evert-tint:var(--app-surface-hover)] [--evert-rest-opacity:1] data-[state=checked]:text-app-accent";
const SITE_PANEL: &str = "surface-overlay text-site-text";
const SITE_ROW: &str =
    "rounded-none text-sm text-site-text data-[highlighted]:bg-site-bg-subtle data-[state=checked]:font-semibold";

/// How long typed letters keep adding to one search.
const TYPEAHEAD_MS: f64 = 1000.0;
/// As long as the list fades out.
const LEAVE_MS: u64 = 160;

struct Open {
    panel: HtmlElement,
    trigger: HtmlElement,
    _listeners: Vec<Listener>,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    static LISTS: Cell<u32> = const { Cell::new(0) };
}

/// Makes `trigger` open a list of `options`: each a value and its label. A choice that changes the value is a `change`
/// event on the trigger.
pub fn wire(trigger: HtmlElement, options: Rc<Vec<(String, String)>>) {
    wire_with(trigger, move || options.clone());
}

/// [`wire`] for a list that changes: it is asked for each time it opens.
pub fn wire_with(trigger: HtmlElement, options: impl Fn() -> Rc<Vec<(String, String)>> + 'static) {
    let options = Rc::new(options);
    let (held, list) = (trigger.clone(), options.clone());
    listen(&trigger, "click", false, move |_| {
        if close() != Some(true) {
            open(&held, &list(), false);
        }
    });
    let held = trigger.clone();
    listen(&trigger, "keydown", false, move |event| {
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        if matches!(key.as_str(), "ArrowDown" | "ArrowUp" | "Enter" | " ") {
            event.prevent_default();
            close();
            open(&held, &options(), key == "ArrowUp");
        }
    });
}

/// Shuts the open list, if any. Says whether there was one.
fn close() -> Option<bool> {
    let open = OPEN.with(|open| open.borrow_mut().take())?;
    let _ = open.trigger.set_attribute("aria-expanded", "false");
    let _ = open.trigger.set_attribute("data-state", "closed");
    let _ = open.trigger.remove_attribute("aria-controls");
    let _ = open.panel.set_attribute("data-state", "closed");
    let panel = open.panel;
    set_timeout(move || panel.remove(), std::time::Duration::from_millis(LEAVE_MS));
    Some(true)
}

fn choose(trigger: &HtmlElement, value: &str, label: &str) {
    let changed = trigger.get_attribute("data-value").as_deref() != Some(value);
    let _ = trigger.set_attribute("data-value", value);
    let _ = trigger.remove_attribute("data-placeholder");
    if let Some(shown) = trigger.first_element_child() {
        shown.set_text_content(Some(label));
    }
    close();
    let _ = trigger.focus();
    let init = web_sys::CustomEventInit::new();
    init.set_bubbles(true);
    if let Some(event) = changed.then(|| web_sys::CustomEvent::new_with_event_init_dict("change", &init).ok()).flatten()
    {
        let _ = trigger.dispatch_event(&event);
    }
}

fn open(trigger: &HtmlElement, options: &Rc<Vec<(String, String)>>, last: bool) {
    let id = LISTS.with(|n| {
        n.set(n.get() + 1);
        format!("select-list-{}", n.get())
    });
    let app = trigger.get_attribute("data-select-tier").as_deref() == Some("app");
    let (panel_class, row_class) = if app { (APP_PANEL, APP_ROW) } else { (SITE_PANEL, SITE_ROW) };
    let chosen = trigger.get_attribute("data-value");
    let choices: Vec<(String, String)> = options.iter().filter(|(value, _)| value != HEADING).cloned().collect();
    let selected = choices.iter().position(|(value, _)| Some(value) == chosen.as_ref());
    let mut rows = String::new();
    let mut i = 0;
    for (value, label) in options.iter() {
        if value == HEADING {
            rows.push_str(&format!(
                r#"<div aria-hidden="true" class="px-3 pb-1 pt-2 text-xs font-semibold {}">{}</div>"#,
                if app { "text-app-text-dim" } else { "text-site-text-muted" },
                dom::esc(label),
            ));
            continue;
        }
        let is = selected == Some(i);
        rows.push_str(&format!(
            r#"<div role="option" id="{id}-{i}" aria-selected="{is}" tabindex="-1" data-slot="select-item" data-state="{}" class="relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center gap-2.5 py-2 ps-4 pe-9 outline-none data-[disabled]:pointer-events-none data-[disabled]:opacity-50 {row_class}"><span>{}</span>{}</div>"#,
            if is { "checked" } else { "unchecked" },
            dom::esc(label),
            if is {
                [r#"<span class="absolute end-2.5 flex items-center">"#, &markup(Icon::Check, "h-3.5 w-3.5"), "</span>"].concat()
            } else {
                String::new()
            },
        ));
        i += 1;
    }
    let options = Rc::new(choices);
    let html = format!(
        r#"<div id="{id}" role="listbox" data-slot="select-content" data-motion="pop" data-state="open" style="position:fixed;top:0;left:0;pointer-events:auto" class="z-topbar flex max-h-[min(22rem,var(--popper-available-height))] min-w-[var(--popper-anchor-width)] flex-col overflow-hidden py-1.5 {panel_class}"><div class="min-h-0 overflow-y-auto overscroll-contain p-0.5">{rows}</div></div>"#
    );
    let Some(panel) = dom::append(&html).map(JsCast::unchecked_into::<HtmlElement>) else { return };
    if app && let Ok(Some(shell)) = trigger.closest(".app-theme") {
        let _ = shell.append_child(&panel);
    }
    let _ = trigger.set_attribute("aria-expanded", "true");
    let _ = trigger.set_attribute("data-state", "open");
    let _ = trigger.set_attribute("aria-controls", &id);
    position(&panel, trigger);

    let rows: Rc<Vec<HtmlElement>> = Rc::new(all(&panel, "[role=option]"));
    let at = Rc::new(Cell::new(if last { options.len().saturating_sub(1) } else { selected.unwrap_or(0) }));
    highlight(&rows, at.get());

    let mut listeners = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let (held, moved) = (rows.clone(), at.clone());
        listeners.push(on(row, "pointermove", move |_| {
            if moved.replace(i) != i {
                highlight(&held, i);
            }
        }));
        let (trigger, options) = (trigger.clone(), options.clone());
        listeners.push(on(row, "click", move |_| choose(&trigger, &options[i].0, &options[i].1)));
    }
    let (held, options, button) = (rows.clone(), options.clone(), trigger.clone());
    let typed = RefCell::new((String::new(), 0.0));
    listeners.push(on(&panel, "keydown", move |event| {
        let event = event.unchecked_into::<KeyboardEvent>();
        let (now, end) = (at.get(), held.len().saturating_sub(1));
        let go = |to: usize| {
            event.prevent_default();
            at.set(to);
            highlight(&held, to);
        };
        let key = event.key();
        match key.as_str() {
            "ArrowDown" => return go((now + 1).min(end)),
            "ArrowUp" => return go(now.saturating_sub(1)),
            "Home" | "PageUp" => return go(0),
            "End" | "PageDown" => return go(end),
            "Tab" => return event.prevent_default(),
            "Enter" => {
                event.prevent_default();
                return choose(&button, &options[now].0, &options[now].1);
            }
            _ => {}
        }
        let time = js_sys::Date::now();
        let mut typed = typed.borrow_mut();
        if time - typed.1 > TYPEAHEAD_MS {
            typed.0.clear();
        }
        if key == " " && typed.0.is_empty() {
            event.prevent_default();
            return choose(&button, &options[now].0, &options[now].1);
        }
        if key.chars().count() != 1 || event.ctrl_key() || event.meta_key() || event.alt_key() {
            return;
        }
        typed.0.push_str(&key.to_lowercase());
        typed.1 = time;
        // The next row from the highlighted one whose words start so; one letter repeated goes round its rows.
        let first = typed.0.chars().next();
        let repeated = typed.0.len() > 1 && typed.0.chars().all(|c| Some(c) == first);
        let query = if repeated { first.map(String::from).unwrap_or_default() } else { typed.0.clone() };
        let found = (1..=held.len())
            .map(|step| (now + step) % held.len())
            .find(|i| options[*i].1.to_lowercase().starts_with(&query));
        if let Some(found) = found {
            go(found);
        }
    }));
    listeners.push(capture(&document(), "keydown", |event| {
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
            event.prevent_default();
            event.stop_propagation();
            let trigger = OPEN.with(|open| open.borrow().as_ref().map(|open| open.trigger.clone()));
            close();
            if let Some(trigger) = trigger {
                let _ = trigger.focus();
            }
        }
    }));
    let (inside, anchor) = (panel.clone(), trigger.clone());
    listeners.push(capture(&document(), "pointerdown", move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Node>().ok()) else { return };
        if !inside.contains(Some(&target)) && !anchor.contains(Some(&target)) {
            close();
        }
    }));
    let (held, anchor) = (panel.clone(), trigger.clone());
    listeners.push(capture(&window(), "scroll", move |_| position(&held, &anchor)));
    let (held, anchor) = (panel.clone(), trigger.clone());
    listeners.push(capture(&window(), "resize", move |_| position(&held, &anchor)));
    OPEN.with(|open| {
        *open.borrow_mut() = Some(Open { panel, trigger: trigger.clone(), _listeners: listeners });
    });
}

fn highlight(rows: &[HtmlElement], at: usize) {
    for (i, row) in rows.iter().enumerate() {
        dom::set_attr(row, "data-highlighted", (i == at).then_some(""));
    }
    if let Some(row) = rows.get(at) {
        dom::focus(row);
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_block(web_sys::ScrollLogicalPosition::Nearest);
        row.scroll_into_view_with_scroll_into_view_options(&options);
    }
}

/// Under the trigger, or over it when there is no room.
fn position(panel: &HtmlElement, trigger: &Element) {
    let rect = trigger.get_bounding_client_rect();
    let width = window().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or_default();
    let height = window().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or_default();
    let style = panel.style();
    let rtl = document().document_element().and_then(|root| root.get_attribute("dir")).is_some_and(|dir| dir == "rtl");
    let _ = style.set_property("--popper-anchor-width", &dom::px(rect.width()));
    let _ = style.set_property("--popper-available-height", "22rem");
    let placed = place(Input {
        anchor: Rect { top: rect.top(), bottom: rect.bottom(), left: rect.left(), right: rect.right() },
        panel_height: f64::from(panel.offset_height()),
        bounds: Rect { top: 8.0, bottom: height - 8.0, left: 8.0, right: width - 8.0 },
        width,
        height,
        side: Side::Bottom,
        // From the trigger's right edge on a right-to-left page.
        align: if rtl { Align::End } else { Align::Start },
        gap: 6.0,
        panel_width: Some(f64::from(panel.offset_width())),
    });
    let _ = style.set_property("--popper-available-height", &dom::px(placed.max_height));
    let (on, off) = if placed.side == Side::Top { ("bottom", "top") } else { ("top", "bottom") };
    let _ = style.set_property(off, "auto");
    let _ = style.set_property(on, &dom::px(placed.offset));
    let (on, off) = if rtl { ("right", "left") } else { ("left", "right") };
    let _ = style.set_property(off, "auto");
    let _ = style.set_property(on, &dom::px(placed.inset));
    let _ = panel.set_attribute("data-side", placed.side.name());
}
