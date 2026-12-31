//! The top bar, the menu (`chrome/TopBar.tsx`, `chrome/Menu.tsx`), the page's ground behind the section
//! (`Layout.tsx`), and the journey's one tape at four addresses (`tape/Chapter.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlTemplateElement, KeyboardEvent, MouseEvent};

use super::super::dom::{Listener, all, find, focus, on, set_attr};
use super::super::motion::{Play, animate, motion_still};
use super::Ctx;
use super::engine::{ChapterState, Handle, Mounted};

/// The journey's addresses, their chapters and the titles their documents have.
const JOURNEY: [(&str, &str, &str); 4] = [
    ("/rmh-capital", "opening", "RMH Capital"),
    ("/rmh-capital/businesses", "businesses", "Businesses — RMH Capital"),
    ("/rmh-capital/deals", "deals", "Transactions — RMH Capital"),
    ("/rmh-capital/firm", "firm", "Our firm — RMH Capital"),
];
/// How long the marker stays in another chapter before the address follows.
const ADDRESS_SETTLE: Duration = Duration::from_millis(150);
const FOCUSABLE: &str = "a[href], button:not([disabled]), [tabindex]:not([tabindex=\"-1\"])";

fn trimmed(path: &str) -> &str {
    if path.len() > 1 { path.trim_end_matches('/') } else { path }
}

fn here() -> String {
    trimmed(&window().location().pathname().unwrap_or_default()).to_owned()
}

/// The chapter this address opens the journey at.
pub fn journey_chapter() -> Option<String> {
    let path = here();
    JOURNEY.iter().find(|j| j.0 == path).map(|j| j.1.to_owned())
}

/// Where the tape stood when this history entry was left.
pub fn restored() -> Option<f64> {
    let state = window().history().ok()?.state().ok()?;
    js_sys::Reflect::get(&state, &"rcPos".into()).ok()?.as_f64()
}

fn placed(pos: f64) -> JsValue {
    let state = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&state, &"rcPos".into(), &pos.into());
    state.into()
}

/// Writes the tape's place into the current history entry.
fn keep_place(handle: &Handle) {
    if let Ok(history) = window().history() {
        let _ = history.replace_state(&placed(handle.position().abs()), "");
    }
}

/// The address becomes `path`, as a new entry or in place of this one, and the title follows.
fn go_to(path: &str, pos: f64, push: bool, hash: Option<&str>) {
    let Ok(history) = window().history() else { return };
    let url = match hash {
        Some(hash) => [path, "#", hash].concat(),
        None => path.to_owned(),
    };
    let state = placed(pos);
    let _ = if push {
        history.push_state_with_url(&state, "", Some(&url))
    } else {
        history.replace_state_with_url(&state, "", Some(&url))
    };
    if let Some(&(_, _, title)) = JOURNEY.iter().find(|j| j.0 == path) {
        document().set_title(title);
    }
}

/// `aria-current` for a link to `to`, on the page at `path`.
fn current(path: &str, chapter: Option<&str>, to: &str) -> Option<&'static str> {
    if let Some(chapter) = chapter {
        return (to == chapter).then_some("page");
    }
    if path == to {
        return Some("page");
    }
    (to != "/rmh-capital" && path.strip_prefix(to).is_some_and(|rest| rest.starts_with('/'))).then_some("true")
}

fn mark_links(within: &Element, selector: &str, chapter: Option<&str>) {
    let path = here();
    for a in all::<Element>(within, selector) {
        let to = a.get_attribute("href").unwrap_or_default();
        set_attr(&a, "aria-current", current(&path, chapter, &to));
    }
}

/// Focus moves to where the reader arrived, on the next turn.
fn focus_arrival(chapter: String, hash: Option<String>, visible: bool) {
    set_timeout(
        move || {
            let selector = ["[data-rc-chapter=\"", &chapter, "\"]"].concat();
            let Some(ch) = document().query_selector(&selector).ok().flatten() else { return };
            let on_screen = |h: &Element| {
                let r = h.get_bounding_client_rect();
                let size = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
                r.width() > 0.0
                    && r.right() > 0.0
                    && r.left() < size(window().inner_width())
                    && r.bottom() > 0.0
                    && r.top() < size(window().inner_height())
            };
            let shown = visible.then(|| all::<Element>(&ch, "h1, h2, h3").into_iter().find(on_screen)).flatten();
            let named = hash.as_ref().and_then(|h| document().get_element_by_id(h)).filter(|n| ch.contains(Some(n)));
            let el = shown.or_else(|| match named {
                Some(named) => Some(find::<Element>(&named, "h1, h2, h3").unwrap_or(named)),
                None => find::<Element>(&ch, "h1, h2"),
            });
            let Some(el) = el else { return };
            if !el.has_attribute("tabindex") && !el.matches("a[href], button, input, select, textarea").unwrap_or(false)
            {
                set_attr(&el, "tabindex", Some("-1"));
            }
            set_attr(&el, "data-rc-arrival", Some(""));
            let options = web_sys::FocusOptions::new();
            options.set_prevent_scroll(true);
            if let Some(el) = el.dyn_ref::<HtmlElement>() {
                let _ = el.focus_with_options(&options);
            }
        },
        Duration::ZERO,
    );
}

/// The open menu; dropping it takes it away and gives the page back.
struct Menu {
    element: HtmlElement,
    behind: Vec<Element>,
    toggle: HtmlElement,
    listeners: Vec<Listener>,
}

impl Drop for Menu {
    fn drop(&mut self) {
        self.listeners.clear();
        for el in &self.behind {
            set_attr(el, "inert", None);
        }
        set_attr(&self.toggle, "aria-expanded", Some("false"));
        self.element.remove();
        focus(&self.toggle);
    }
}

type Open = Rc<RefCell<Option<Menu>>>;

fn close_menu(open: &Open) {
    // Outside the borrow: taking it away gives focus back, which runs other listeners.
    let menu = open.try_borrow_mut().ok().and_then(|mut m| m.take());
    drop(menu);
}

fn fade_out(open: &Open) {
    let Some(element) = open.borrow().as_ref().map(|m| m.element.clone()) else { return };
    if motion_still() {
        // On the next turn: the menu takes its own listeners with it, and one of them is running.
        let open = open.clone();
        set_timeout(move || close_menu(&open), Duration::ZERO);
        return;
    }
    let play = Play { ms: 180.0, easing: "cubic-bezier(0.55, 0.085, 0.68, 0.53)", fill: "forwards", ..Play::default() };
    animate(&element, &[&[("opacity", "1")], &[("opacity", "0")]], play);
    let open = open.clone();
    set_timeout(move || close_menu(&open), Duration::from_millis(180));
}

fn open_menu(open: &Open, root: &HtmlElement, toggle: &HtmlElement, chapter: Option<&str>) {
    if open.borrow().is_some() {
        return;
    }
    let Some(template) = find::<HtmlTemplateElement>(root, ":scope > template[data-rc-menu]") else { return };
    let Some(element) = template
        .content()
        .first_element_child()
        .and_then(|menu| menu.clone_node_with_deep(true).ok())
        .map(JsCast::unchecked_into::<HtmlElement>)
    else {
        return;
    };
    let children = root.children();
    let behind: Vec<Element> = (0..children.length()).filter_map(|i| children.item(i)).collect();
    let header: Option<Element> = find(root, ":scope > header.rc-top");
    let after = header.and_then(|h| h.next_sibling());
    if root.insert_before(&element, after.as_ref()).is_err() {
        return;
    }
    for el in &behind {
        set_attr(el, "inert", Some(""));
    }
    set_attr(toggle, "aria-expanded", Some("true"));
    mark_links(&element, ".rc-menu-row", chapter);
    if let Some(row) = find::<Element>(&element, ".rc-menu-row") {
        focus(&row);
    }
    let mut listeners = Vec::new();
    {
        let (open, menu) = (open.clone(), element.clone());
        listeners.push(on(&document(), "keydown", move |e| {
            let Some(key) = e.dyn_ref::<KeyboardEvent>() else { return };
            if key.key() == "Escape" {
                e.prevent_default();
                fade_out(&open);
                return;
            }
            if key.key() != "Tab" {
                return;
            }
            let items = all::<Element>(&menu, FOCUSABLE);
            let (Some(first), Some(last)) = (items.first(), items.last()) else { return };
            let active = document().active_element();
            if key.shift_key() && active.as_ref() == Some(first) {
                e.prevent_default();
                focus(last);
            } else if !key.shift_key() && active.as_ref() == Some(last) {
                e.prevent_default();
                focus(first);
            }
        }));
    }
    if let Some(button) = find::<Element>(&element, ".rc-menu-bar button") {
        let open = open.clone();
        listeners.push(on(&button, "click", move |_| fade_out(&open)));
    }
    if !motion_still() {
        let wipe = Play { ms: 550.0, easing: "cubic-bezier(0.77, 0, 0.175, 1)", fill: "backwards", ..Play::default() };
        animate(&element, &[&[("clipPath", "inset(0 0 100% 0)")], &[("clipPath", "inset(0 0 0% 0)")]], wipe);
        for (i, row) in all::<Element>(&element, ".rc-menu-row").iter().enumerate() {
            let rise = Play {
                ms: 600.0,
                delay: 180.0 + 35.0 * i as f64,
                easing: "cubic-bezier(0.215, 0.61, 0.355, 1)",
                fill: "backwards",
                ..Play::default()
            };
            animate(
                row,
                &[&[("transform", "translateY(60%)"), ("opacity", "0")], &[("transform", "none"), ("opacity", "1")]],
                rise,
            );
        }
    }
    *open.borrow_mut() = Some(Menu { element, behind, toggle: toggle.clone(), listeners });
}

/// The paper or deep ground under the middle of the screen, on `<html>` and in the browser's own chrome.
fn ground(deep: bool) {
    let Some(html) = document().document_element() else { return };
    set_attr(&html, "data-rc-ground", Some(if deep { "deep" } else { "paper" }));
    let meta = document().query_selector("meta[name=\"theme-color\"][data-rmh-theme]").ok().flatten().or_else(|| {
        let meta = document().create_element("meta").ok()?;
        set_attr(&meta, "name", Some("theme-color"));
        set_attr(&meta, "data-rmh-theme", Some(""));
        document().head()?.append_child(&meta).ok()?;
        Some(meta)
    });
    if let Some(meta) = meta {
        set_attr(&meta, "content", Some(if deep { "#0a1f1a" } else { "#eef0eb" }));
    }
}

fn chapter_path<'a>(chapters: &'a [ChapterState], id: &str) -> Option<&'a str> {
    chapters.iter().find(|c| c.id == id).map(|c| c.path.as_str())
}

/// A plain click that the browser would follow in this tab.
fn plain(e: &MouseEvent) -> bool {
    !(e.default_prevented() || e.button() != 0 || e.meta_key() || e.ctrl_key() || e.shift_key() || e.alt_key())
}

pub fn attach(_ctx: &Rc<Ctx>, root: &HtmlElement, tape: &Mounted, listeners: &mut Vec<Listener>) {
    let journey = !tape.state().chapters.is_empty();
    let chapter = Rc::new(RefCell::new(String::new()));
    {
        let root = root.clone();
        let chapter = chapter.clone();
        let deep = Cell::new(None);
        tape.follow(move |state| {
            if deep.replace(Some(state.ground_deep)) != Some(state.ground_deep) {
                ground(state.ground_deep);
            }
            if *chapter.borrow() != state.chapter {
                *chapter.borrow_mut() = state.chapter.clone();
                mark_links(&root, ".rc-top-link", chapter_path(&state.chapters, &state.chapter));
            }
        });
    }
    let chapters = Rc::new(tape.state().chapters);

    // The menu.
    let open: Open = Rc::default();
    if let Some(toggle) = find::<HtmlElement>(root, ".rc-menu-btn") {
        let (open, root, chapter, chapters, button) =
            (open.clone(), root.clone(), chapter.clone(), chapters.clone(), toggle.clone());
        listeners.push(on(&toggle, "click", move |_| {
            open_menu(&open, &root, &button, chapter_path(&chapters, &chapter.borrow()));
        }));
    }

    // Links: a chapter's travels the tape there; any other keeps the tape's place in this entry first.
    {
        let (handle, chapters, open) = (tape.handle(), chapters.clone(), open.clone());
        listeners.push(on(root, "click", move |e: Event| {
            let Some(click) = e.dyn_ref::<MouseEvent>() else { return };
            let Some(a) =
                e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest("a[href]").ok().flatten())
            else {
                return;
            };
            let href = a.get_attribute("href").unwrap_or_default();
            if href.starts_with('#') || !plain(click) || a.has_attribute("target") {
                return;
            }
            let (path, hash) = match href.split_once('#') {
                Some((path, hash)) => (path.to_owned(), Some(hash.to_owned())),
                None => (href.clone(), None),
            };
            let chapter = journey.then(|| chapters.iter().find(|c| c.path == path)).flatten().map(|c| c.id.clone());
            let Some(chapter) = chapter else {
                keep_place(&handle);
                return;
            };
            e.prevent_default();
            close_menu(&open);
            keep_place(&handle);
            let arrived = handle.clone();
            let (id, hash_) = (chapter.clone(), hash.clone());
            handle.travel(
                &chapter,
                hash.as_deref(),
                Box::new(move || {
                    if path != here() || hash_.is_some() {
                        go_to(&path, arrived.position().abs(), true, hash_.as_deref());
                    }
                    focus_arrival(id, hash_, false);
                }),
            );
        }));
    }
    {
        let handle = tape.handle();
        listeners.push(on(&window(), "pagehide", move |_| keep_place(&handle)));
    }

    // The skip link: on the journey, to the heading of the chapter the reader is in.
    if journey && let Some(skip) = find::<Element>(root, ".rc-skip") {
        let chapter = chapter.clone();
        listeners.push(on(&skip, "click", move |e| {
            let id = chapter.borrow().clone();
            if !id.is_empty() {
                e.prevent_default();
                focus_arrival(id, None, true);
            }
        }));
    }
    if !journey {
        return;
    }

    // Tab out of the top bar continues from the chapter the reader is in.
    {
        let chapter = chapter.clone();
        listeners.push(on(&document(), "keydown", move |e| {
            let Some(key) = e.dyn_ref::<KeyboardEvent>() else { return };
            if key.key() != "Tab" || key.shift_key() {
                return;
            }
            let id = chapter.borrow().clone();
            let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            let bar = target.closest("header.rc-top").ok().flatten();
            let expanded = target.get_attribute("aria-expanded").as_deref() == Some("true");
            let Some(bar) = bar.filter(|_| !id.is_empty() && id != "opening" && !expanded) else { return };
            let tabbable = all::<Element>(&bar, FOCUSABLE);
            if tabbable.last() != Some(&target) {
                return;
            }
            e.prevent_default();
            focus_arrival(id, None, true);
        }));
    }

    // The address follows the tape.
    {
        let handle = tape.handle();
        let scheduled = Rc::new(RefCell::new(String::new()));
        let timer: Rc<Cell<Option<TimeoutHandle>>> = Rc::default();
        let first = Cell::new(true);
        tape.follow(move |state| {
            if state.chapter.is_empty() || *scheduled.borrow() == state.chapter {
                return;
            }
            *scheduled.borrow_mut() = state.chapter.clone();
            if first.replace(false) && journey_chapter().as_deref() == Some(state.chapter.as_str()) {
                return;
            }
            if let Some(old) = timer.take() {
                old.clear();
            }
            let Some(path) = chapter_path(&state.chapters, &state.chapter).map(str::to_owned) else { return };
            let (handle, scheduled) = (handle.clone(), scheduled.clone());
            let run = move || {
                if handle.travelling() {
                    // A link's travel changes the address itself on arrival.
                    scheduled.borrow_mut().clear();
                } else if path != here() {
                    go_to(&path, handle.position().abs(), false, None);
                }
            };
            timer.set(set_timeout_with_handle(run, ADDRESS_SETTLE).ok());
        });
    }

    // Back and Forward between two of the journey's addresses.
    {
        let handle = tape.handle();
        listeners.push(on(&window(), "popstate", move |_| {
            if let Some(pos) = restored() {
                handle.jump(pos);
            } else if let Some(id) = journey_chapter() {
                handle.travel(&id, None, Box::new(|| {}));
            }
        }));
    }
}
