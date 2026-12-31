//! The rent split: the fields, the plan's 240ms glide, the address and the copy button.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use site_ui::browser::dom::{self, on};
use site_ui::browser::motion::motion_still;
use site_ui::icons::{Icon, markup};
use site_ui::islands::toast;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement};

use super::say::{Words, js_number};
use super::split::{self, MAX_ROOMS, Rect, Room, State};

struct Page {
    root: Element,
    words: Words,
    lang: String,
    state: State,
    /// Where the rectangles are now, which is on the way to where they go.
    shown: Vec<Rect>,
    goal: Vec<Rect>,
    top: Vec<bool>,
    active: Option<usize>,
}

type Shared = Rc<RefCell<Page>>;

pub fn start(root: Element, words: Words, lang: String) {
    let address = window().location().search().unwrap_or_default();
    let query = web_sys::UrlSearchParams::new_with_str(&address).ok();
    let value = |name: &str| query.as_ref().and_then(|q| q.get(name)).map(|v| split::plain(&v));
    let state = split::parse(value("rent").as_deref(), value("shared").as_deref(), value("rooms").as_deref());
    let (goal, top) = split::target(&state, &split::model(&state));
    if let Some(today) = dom::find::<Element>(&root, "[data-today]") {
        today.set_text_content(Some(&super::day(&lang, &js_sys::Date::new_0())));
    }
    write_address(&state);
    let page = Rc::new(RefCell::new(Page {
        root: root.clone(),
        words,
        lang,
        state,
        shown: goal.clone(),
        goal,
        top,
        active: None,
    }));
    let target: web_sys::EventTarget = root.into();
    let turn = Rc::new(Cell::new(0u32));
    let mut listeners = Vec::new();
    {
        let (page, turn) = (page.clone(), turn.clone());
        listeners.push(on(&target, "input", move |event| typed(&page, &turn, &event)));
    }
    {
        let (page, turn) = (page.clone(), turn.clone());
        listeners.push(on(&target, "click", move |event| pressed(&page, &turn, &event)));
    }
    for (name, entering) in [("mouseover", true), ("focusin", true), ("mouseout", false), ("focusout", false)] {
        let page = page.clone();
        listeners.push(on(&target, name, move |event| {
            let row = |t: Option<web_sys::EventTarget>| {
                let element = t?.dyn_into::<Element>().ok()?;
                element.closest("[data-row]").ok()??.get_attribute("data-row")?.parse::<usize>().ok()
            };
            let at = if entering {
                row(event.target())
            } else {
                let to = js_sys::Reflect::get(&event, &"relatedTarget".into()).ok();
                row(to.and_then(|t| t.dyn_into::<web_sys::EventTarget>().ok()))
            };
            light(&page, at);
        }));
    }
    // For the life of the page.
    std::mem::forget(listeners);
}

/// Marks the room a row and the plan speak of.
fn light(page: &Shared, at: Option<usize>) {
    // Writing the rows again takes the focused one away, which is heard while the page is being written.
    let Ok(mut page) = page.try_borrow_mut() else { return };
    if page.active == at {
        return;
    }
    page.active = at;
    for (selector, key) in [("[data-row]", "data-row"), ("[data-room]", "data-room")] {
        for element in dom::all::<Element>(&page.root, selector) {
            let on = element.get_attribute(key).and_then(|v| v.parse::<usize>().ok()) == at;
            let _ = element.class_list().toggle_with_force("is-active", on);
        }
    }
}

fn typed(page: &Shared, turn: &Rc<Cell<u32>>, event: &Event) {
    let Some(field) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
    let row = field.closest("[data-row]").ok().flatten();
    let row = row.and_then(|r| r.get_attribute("data-row")).and_then(|r| r.parse::<usize>().ok());
    {
        let state = &mut page.borrow_mut().state;
        if field.has_attribute("data-rent") {
            state.rent = field.value();
        } else if field.has_attribute("data-shared") {
            state.shared = js_number(Some(&field.value()));
        } else if let Some(room) = row.and_then(|i| state.rooms.get_mut(i)) {
            if field.has_attribute("data-name") {
                room.name = field.value();
            } else if field.has_attribute("data-area") {
                let typed = js_number(Some(&field.value()));
                room.area = if typed.is_nan() || typed == 0.0 { 1.0 } else { typed.max(1.0) };
                if field.value().is_empty() || room.area != typed {
                    field.set_value(&room.area.to_string());
                }
            }
        } else {
            return;
        }
    }
    update(page, turn, false);
}

fn pressed(page: &Shared, turn: &Rc<Cell<u32>>, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(button)) = target.closest("button") else { return };
    if button.has_attribute("data-copy") {
        copy(page, button);
        return;
    }
    let row = button.closest("[data-row]").ok().flatten();
    let row = row.and_then(|r| r.get_attribute("data-row")).and_then(|r| r.parse::<usize>().ok());
    let feature = button.get_attribute("data-feat").and_then(|f| f.parse::<usize>().ok());
    let whole = {
        let state = &mut page.borrow_mut().state;
        if button.has_attribute("data-add") && state.rooms.len() < MAX_ROOMS {
            let name = format!("Room {}", state.rooms.len() + 1);
            state.rooms.push(Room { name, area: 120.0, features: Vec::new() });
            true
        } else if button.has_attribute("data-remove") && state.rooms.len() > 2 {
            let Some(at) = row.filter(|i| *i < state.rooms.len()) else { return };
            state.rooms.remove(at);
            true
        } else if let (Some(f), Some(room)) = (feature, row.and_then(|i| state.rooms.get_mut(i))) {
            match room.features.iter().position(|x| *x == f) {
                Some(at) => drop(room.features.remove(at)),
                None => room.features.push(f),
            }
            false
        } else {
            return;
        }
    };
    if whole {
        light(page, None);
    }
    update(page, turn, whole);
}

/// Writes everything that follows from the fields. `whole` when the rooms themselves changed.
fn update(page: &Shared, turn: &Rc<Cell<u32>>, whole: bool) {
    let adding = document().active_element().is_some_and(|a| a.has_attribute("data-add"));
    let glide = {
        let mut p = page.borrow_mut();
        let m = split::model(&p.state);
        let (goal, top) = split::target(&p.state, &m);
        let changed = goal != p.goal;
        let glide = changed && goal.len() == p.shown.len() && !motion_still();
        if !glide && (changed || goal.len() != p.shown.len()) {
            p.shown = goal.clone();
        }
        p.goal = goal;
        p.top = top;
        let Page { root, words, lang, state, .. } = &*p;
        if let Some(svg) = dom::find::<Element>(root, ".sp-svg") {
            let _ = svg.set_attribute("aria-label", &split::plan_alt(words, state));
        }
        if let Some(scale) = dom::find::<Element>(root, ".sp-tb-row") {
            scale.set_inner_html(&split::scale(words, lang, &m));
        }
        let pct = state.shared.to_string();
        if let Some(label) = dom::find::<Element>(root, "#sp-shared-l") {
            label.set_text_content(Some(&words.fill("rs-shared", &[("pct", &pct)])));
        }
        if let Some(range) = dom::find::<Element>(root, "[data-shared]") {
            let _ = range.set_attribute("aria-valuetext", &format!("{pct}%"));
        }
        if let Some(list) = dom::find::<Element>(root, ".sp-rows") {
            if whole {
                list.set_inner_html(&split::rows(words, lang, state, &m));
            } else {
                for (i, row) in dom::all::<Element>(&list, "[data-row]").into_iter().enumerate() {
                    if let Some(old) = dom::find::<Element>(&row, ".sp-calc") {
                        old.remove();
                    }
                    let _ = row.insert_adjacent_html("beforeend", &split::calc(words, lang, state, &m, i));
                    for button in dom::all::<Element>(&row, "[data-feat]") {
                        let f = button.get_attribute("data-feat").and_then(|f| f.parse::<usize>().ok());
                        let on = f.is_some_and(|f| state.rooms.get(i).is_some_and(|r| r.features.contains(&f)));
                        let _ = button.set_attribute("aria-pressed", if on { "true" } else { "false" });
                        if let Some(mark) = dom::find::<Element>(&button, "b") {
                            mark.set_text_content(Some(if on { "✓" } else { "" }));
                        }
                    }
                }
            }
        }
        if let Some(scroll) = dom::find::<Element>(root, ".sp-led-scroll") {
            for old in dom::all::<Element>(&scroll, ".sp-add, .sp-note") {
                old.remove();
            }
            let _ = scroll.insert_adjacent_html("beforeend", &split::tail(words, lang, state, &m));
        }
        if let Some(total) = dom::find::<Element>(root, ".sp-foot > div") {
            total.set_inner_html(&split::total(words, lang, &m));
        }
        write_address(state);
        glide
    };
    draw(page);
    if adding {
        let add = dom::find::<Element>(&page.borrow().root, "[data-add]");
        if let Some(add) = add {
            dom::focus(&add);
        }
    }
    // A new turn ends the glide before it, whether or not another begins.
    let goal_moved = page.borrow().shown != page.borrow().goal;
    if glide || !goal_moved {
        turn.set(turn.get().wrapping_add(1));
    }
    if goal_moved {
        let from = page.borrow().shown.clone();
        step(page.clone(), turn.clone(), turn.get(), from, js_sys::Date::now());
    }
}

fn draw(page: &Shared) {
    let p = page.borrow();
    if let Some(svg) = dom::find::<Element>(&p.root, ".sp-svg") {
        let m = split::model(&p.state);
        svg.set_inner_html(&split::svg(&p.words, &p.lang, &p.state, &m, &p.shown, &p.top, p.active));
    }
}

/// `cubic-bezier(0.2, 0, 0, 1)`.
fn ease(x: f64) -> f64 {
    let at = |a: f64, b: f64, t: f64| 3.0 * (1.0 - t).powi(2) * t * a + 3.0 * (1.0 - t) * t * t * b + t * t * t;
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..20 {
        let mid = (low + high) / 2.0;
        if at(0.2, 0.0, mid) < x { low = mid } else { high = mid }
    }
    at(0.0, 1.0, low)
}

fn step(page: Shared, turn: Rc<Cell<u32>>, own: u32, from: Vec<Rect>, begun: f64) {
    request_animation_frame(move || {
        if turn.get() != own {
            return;
        }
        let k = ((js_sys::Date::now() - begun) / 240.0).clamp(0.0, 1.0);
        let done = k >= 1.0;
        {
            let mut p = page.borrow_mut();
            let e = ease(k);
            let mix = |a: f64, b: f64| a + (b - a) * e;
            p.shown = if done || from.len() != p.goal.len() {
                p.goal.clone()
            } else {
                from.iter()
                    .zip(&p.goal)
                    .map(|(a, b)| Rect { x: mix(a.x, b.x), y: mix(a.y, b.y), w: mix(a.w, b.w), h: mix(a.h, b.h) })
                    .collect()
            };
        }
        draw(&page);
        if !done {
            step(page, turn, own, from, begun);
        }
    });
}

fn query(state: &State) -> String {
    let Ok(params) = web_sys::UrlSearchParams::new() else { return String::new() };
    for (name, value) in split::serialize(state) {
        params.append(name, &value);
    }
    String::from(params.to_string())
}

/// The split rides in the address, so it can be sent.
fn write_address(state: &State) {
    if !split::valid(state) {
        return;
    }
    let path = window().location().pathname().unwrap_or_default();
    if let Ok(history) = window().history() {
        let url = format!("{path}?{}", query(state));
        let state = history.state().unwrap_or(wasm_bindgen::JsValue::NULL);
        let _ = history.replace_state_with_url(&state, "", Some(&url));
    }
}

fn copy(page: &Shared, button: Element) {
    let (url, copied, idle) = {
        let p = page.borrow();
        let origin = window().location().origin().unwrap_or_default();
        let url = format!("{origin}/homes/rent-split?{}", query(&p.state));
        (url, p.words.get("copied").to_owned(), p.words.get("rs-copy").to_owned())
    };
    leptos::task::spawn_local(async move {
        let written = window().navigator().clipboard().write_text(&url);
        if wasm_bindgen_futures::JsFuture::from(written).await.is_err() {
            return;
        }
        show(&button, Some(&copied), &idle);
        toast::success(copied.clone());
        set_timeout(move || show(&button, None, &idle), Duration::from_secs(2));
    });
}

/// The copy button, saying it has copied or waiting to.
fn show(button: &Element, copied: Option<&str>, idle: &str) {
    dom::set_attr(button, "data-copied", copied.map(|_| "true"));
    let icon = match copied {
        Some(_) => markup(Icon::Check, "text-site-success"),
        None => markup(Icon::Copy, ""),
    };
    button.set_inner_html(&format!(
        r#"{icon}<span><span class="sp-copy-t">{}</span></span><span class="sr-only" role="status" aria-live="polite">{}</span>"#,
        dom::esc(copied.unwrap_or(idle)),
        dom::esc(copied.unwrap_or_default())
    ));
}
