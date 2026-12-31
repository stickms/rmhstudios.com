//! RMH Elections' microsite (`site/Layout.tsx`, `site/context.tsx`): the menu, the election switcher, the Briefing Room
//! button, the count kept live in the bar, menu, footer and tab title, the alerts a reader asked for, the string of
//! /elections/methodology and the chart of /elections/calendar. What a page shows of the count beyond the chrome is
//! asked for again from the server when it changes (`data-el-fresh`), so it is drawn in one place.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AudioContext, Element, Event, EventSource, HtmlElement, HtmlSelectElement, HtmlTemplateElement, KeyboardEvent,
    MessageEvent,
};

use super::dom::{all, find, set_attr};
use super::{field, listen, motion, stay, storage, visible};
use crate::calc::elections::{self as calc, AlertPrefs, Board, Words, night};
use crate::dates::Moment;

const PAPER: &str = "#ebebe6";
/// Poll fast while results are coming in, slowly otherwise (`components/elections/hooks.ts`).
const LIVE_POLL_MS: f64 = 20_000.0;
const IDLE_POLL_MS: f64 = 300_000.0;
/// An event asks for the numbers at once, but not more often than this.
const EVENT_GAP_MS: f64 = 4000.0;

#[derive(Deserialize)]
struct Config {
    param: String,
    date: String,
    phase: String,
    now: f64,
    board: Board,
    words: Words,
    print: String,
}

struct Page {
    root: Element,
    param: String,
    date: String,
    words: Words,
    phase: RefCell<String>,
    board: RefCell<Board>,
    /// The mark of what the page's live regions were drawn from.
    print: RefCell<String>,
    /// The app's clock less this device's.
    skew: Cell<f64>,
    fetched: Cell<f64>,
    refetched: Cell<f64>,
    waiting: Cell<bool>,
    seen: RefCell<HashSet<String>>,
    title: String,
    audio: RefCell<Option<AudioContext>>,
}

pub fn attach() {
    let Some(root) = document().query_selector(".el-root[data-el]").ok().flatten() else { return };
    theme_color();
    menu(&root);
    switches(&root);
    bar_height(&root);
    string(&root);
    presses(&root);
    chart(&root);
    arrange(&root, js_sys::Date::now());
    // The not-found page has no count.
    let Some(config) = root.get_attribute("data-el").and_then(|c| serde_json::from_str::<Config>(&c).ok()) else {
        return;
    };

    let page = Rc::new(Page {
        param: config.param,
        date: config.date,
        words: config.words,
        phase: RefCell::new(config.phase),
        skew: Cell::new(config.now - js_sys::Date::now()),
        fetched: Cell::new(js_sys::Date::now()),
        refetched: Cell::new(0.0),
        waiting: Cell::new(false),
        seen: RefCell::new(HashSet::new()),
        title: document().title(),
        audio: RefCell::new(None),
        board: RefCell::new(config.board),
        print: RefCell::new(config.print),
        root,
    });
    // The clock moves the days and the next closing; the count is asked for again when it is due.
    let tick = page.clone();
    set_interval(
        move || {
            tick.show();
            if visible() && js_sys::Date::now() - tick.fetched.get() >= tick.every() {
                tick.fetch();
            }
        },
        Duration::from_secs(5),
    );
    let back = page.clone();
    listen(&document(), "visibilitychange", false, move |_| {
        if visible() && js_sys::Date::now() - back.fetched.get() > 10_000.0 {
            back.fetch();
        }
    });
    page.show();
    // The tab's title carries the score while votes come in, from a whole snapshot.
    if page.board.borrow().live {
        page.fetch();
    }
    events(&page);
}

impl Page {
    fn every(&self) -> f64 {
        if self.board.borrow().quick() { LIVE_POLL_MS } else { IDLE_POLL_MS }
    }

    fn fetch(self: &Rc<Self>) {
        self.fetched.set(js_sys::Date::now());
        let page = self.clone();
        leptos::task::spawn_local(async move {
            let path = crate::address::href("/api/elections", &[("cycle", Some(&page.param))]);
            let Ok(response) = super::api::get::<calc::Response>(&path).await else { return };
            if let Some(server) = Moment::read(&response.server_time) {
                page.skew.set(server.ms() as f64 - js_sys::Date::now());
            }
            *page.phase.borrow_mut() = response.phase.clone();
            *page.board.borrow_mut() = Board::of(&response);
            document().set_title(&if response.snapshot.live {
                format!("{} | RMH Elections", calc::headline(&response.snapshot))
            } else {
                page.title.clone()
            });
            page.show();
            let print = calc::print(&response.snapshot);
            if *page.print.borrow() != print && page.redraw().await {
                *page.print.borrow_mut() = print;
            }
        });
    }

    /// Asks for this page again and takes its live regions. False leaves them for the next count to try.
    async fn redraw(&self) -> bool {
        if all::<Element>(&self.root, "[data-el-fresh]").is_empty() {
            return true;
        }
        let Some(html) = text(&window().location().href().unwrap_or_default()).await else { return false };
        let Some(holder) =
            document().create_element("template").ok().and_then(|t| t.dyn_into::<HtmlTemplateElement>().ok())
        else {
            return false;
        };
        holder.set_inner_html(&html);
        for region in all::<Element>(&self.root, "[data-el-fresh]") {
            let Some(name) = region.get_attribute("data-el-fresh") else { continue };
            let selector = format!("[data-el-fresh={name}]");
            let Ok(Some(new)) = holder.content().query_selector(&selector) else { continue };
            if new.inner_html() == region.inner_html() {
                continue;
            }
            // What has the focus is found again by what it is, after the swap.
            let held = document()
                .active_element()
                .filter(|at| region.contains(Some(at)))
                .and_then(|at| at.get_attribute("data-el-state"));
            region.set_inner_html(&new.inner_html());
            if let Some(held) = held
                && let Some(again) = find::<HtmlElement>(&region, &format!("[data-el-state={held}]"))
            {
                let _ = again.focus();
            }
        }
        arrange(&self.root, js_sys::Date::now() + self.skew.get());
        true
    }

    fn show(&self) {
        let now = (js_sys::Date::now() + self.skew.get()) as i64;
        let board = self.board.borrow();
        let counted = board.has_data().then_some(&*board);
        let (text, lit) = calc::lamp(counted, &self.date, &self.phase.borrow(), now, &self.words);
        if let Some(lamp) = find::<Element>(&self.root, ".el-lamp") {
            set_attr(&lamp, "data-on", lit.then_some(""));
            if let Some(span) = find::<Element>(&lamp, "span") {
                put(&span, &text);
            }
        }
        let [called, races, calendar] = calc::menu_lines(Some(&board), &Moment::from_ms(now).iso(), &self.words);
        for (slot, line) in [("called", called), ("races", races), ("calendar", calendar)] {
            for stat in all::<Element>(&self.root, &format!("[data-el-stat={slot}]")) {
                put(&stat, &line);
            }
        }
        if let Some(sources) = find::<Element>(&self.root, "[data-el-sources]") {
            put(&sources, &calc::sources(Some(&board), &self.words));
        }
        tick(&self.root, now as f64);
        for item in all::<Element>(&self.root, "[data-el-download]") {
            set_attr(&item, "hidden", (!board.has_data()).then_some(""));
        }
    }

    /// An event that arrived live: the numbers have changed, and the reader may have asked to hear of it.
    fn heard(self: &Rc<Self>, event: &calc::Event) {
        let prefs = AlertPrefs::parse(storage::read("rmh-elections-alerts").as_deref());
        if event.should_alert(&prefs) {
            if prefs.sound {
                self.chime();
            }
            notify(event);
        }
        if !self.waiting.replace(true) {
            let wait = (EVENT_GAP_MS - (js_sys::Date::now() - self.refetched.get())).max(0.0);
            let page = self.clone();
            set_timeout(
                move || {
                    page.waiting.set(false);
                    page.refetched.set(js_sys::Date::now());
                    page.fetch();
                },
                Duration::from_millis(wait as u64),
            );
        }
    }

    /// Two short notes. Silent where sound is unavailable or not yet unlocked.
    fn chime(&self) {
        let mut kept = self.audio.borrow_mut();
        if kept.is_none() {
            *kept = AudioContext::new().ok();
        }
        let Some(context) = kept.as_ref() else { return };
        let _ = context.resume();
        let start = context.current_time();
        for (i, hz) in [660.0, 880.0].into_iter().enumerate() {
            let (Ok(note), Ok(gain)) = (context.create_oscillator(), context.create_gain()) else { return };
            let at = start + i as f64 * 0.14;
            note.frequency().set_value(hz);
            let level = gain.gain();
            let _ = level.set_value_at_time(0.0001, at);
            let _ = level.exponential_ramp_to_value_at_time(0.12, at + 0.02);
            let _ = level.exponential_ramp_to_value_at_time(0.0001, at + 0.22);
            if note.connect_with_audio_node(&gain).is_err()
                || gain.connect_with_audio_node(&context.destination()).is_err()
            {
                return;
            }
            let _ = note.start_with_when(at);
            let _ = note.stop_with_when(at + 0.25);
        }
    }
}

/// A document's text, as this reader is sent it.
async fn text(url: &str) -> Option<String> {
    let answer = JsFuture::from(window().fetch_with_str(url)).await.ok()?;
    let answer: web_sys::Response = answer.unchecked_into();
    if !answer.ok() {
        return None;
    }
    JsFuture::from(answer.text().ok()?).await.ok()?.as_string()
}

/// The buttons that lead elsewhere: a state to its place on the map, a day to its election.
fn presses(root: &Element) {
    listen(root, "click", false, |event| {
        let Some(at) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(state)) = at.closest("[data-el-state]")
            && let Some(postal) = state.get_attribute("data-el-state")
        {
            open_state(&postal);
        } else if let Ok(Some(day)) = at.closest("[data-el-cycle]")
            && let Some(cycle) = day.get_attribute("data-el-cycle")
            && !day.has_attribute("disabled")
            && let Some(url) = with_query("cycle", &cycle, &["race", "p"])
        {
            let _ = window().location().replace(&url);
        }
    });
}

/// The map page, open at the state.
fn open_state(postal: &str) {
    let Ok(here) = window().location().search() else { return };
    let Ok(now) = web_sys::UrlSearchParams::new_with_str(&here) else { return };
    let cycle = now.get("cycle");
    stay::go(&crate::address::href("/elections/map", &[("cycle", cycle.as_deref()), ("state", Some(postal))]));
}

/// The closing chart's lines: hover and focus name the state below, and the arrows move between them.
fn chart(root: &Element) {
    let line = |event: &Event| {
        event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest(".cl-line[data-el-state]").ok()?)
    };
    let point = |line: &Element, on: bool| {
        set_attr(line, "data-hot", on.then_some("true"));
        let Ok(Some(figure)) = line.closest("figure") else { return };
        let Some(caption) = find::<Element>(&figure, "figcaption") else { return };
        let words = if on { line.get_attribute("data-cap") } else { caption.get_attribute("data-hint") };
        put(&caption, &words.unwrap_or_default());
    };
    for (name, on) in [("mouseover", true), ("mouseout", false), ("focusin", true), ("focusout", false)] {
        listen(root, name, false, move |event| {
            if let Some(line) = line(&event) {
                point(&line, on);
                if on {
                    rove(&line);
                }
            }
        });
    }
    listen(root, "keydown", false, move |event| {
        let Some(at) = line(&event) else { return };
        let Ok(Some(figure)) = at.closest("figure") else { return };
        let lines = all::<Element>(&figure, ".cl-line[data-el-state]");
        let Some(here) = lines.iter().position(|l| *l == at) else { return };
        let to = match event.unchecked_ref::<KeyboardEvent>().key().as_str() {
            "ArrowDown" => here + 1,
            "ArrowUp" => here.saturating_sub(1),
            "Home" => 0,
            "End" => lines.len() - 1,
            "Enter" | " " => {
                event.prevent_default();
                if let Some(postal) = at.get_attribute("data-el-state") {
                    open_state(&postal);
                }
                return;
            }
            _ => return,
        };
        event.prevent_default();
        if let Some(next) = lines.get(to.min(lines.len() - 1)) {
            // An SVG group takes focus, though web-sys has no `focus` for it under this name.
            if let Some(focus) = field(next, "focus").dyn_ref::<js_sys::Function>() {
                let _ = focus.call0(next);
            }
        }
    });
}

/// The one line of the chart Tab stops at.
fn rove(line: &Element) {
    let Ok(Some(figure)) = line.closest("figure") else { return };
    for other in all::<Element>(&figure, ".cl-line[data-el-state]") {
        set_attr(&other, "tabindex", Some(if other == *line { "0" } else { "-1" }));
    }
}

/// What the server could not know: the room the chart has, and the reader's own clock.
fn arrange(root: &Element, now: f64) {
    if find::<Element>(root, ".cl-marey__scroll").is_some() {
        lay_out(root);
        let measured = root.clone();
        let again = Closure::<dyn FnMut()>::new(move || lay_out(&measured));
        if let Ok(observer) = web_sys::ResizeObserver::new(again.into_js_value().unchecked_ref()) {
            for scroll in all::<Element>(root, ".cl-marey__scroll") {
                observer.observe(&scroll);
            }
        }
    }
    if let Some(table) = find::<Element>(root, "[data-el-yours]") {
        let template = table.get_attribute("data-el-yours").unwrap_or_default();
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"hour".into(), &"numeric".into());
        let _ = js_sys::Reflect::set(&options, &"minute".into(), &"2-digit".into());
        for row in all::<Element>(&table, "[data-el-closes]") {
            let Some(at) = row.get_attribute("data-el-closes").and_then(|iso| Moment::read(&iso)) else { continue };
            let Some(cell) = find::<Element>(&row, ".el-closing__t > span") else { continue };
            if find::<Element>(&cell, "[data-el-own]").is_some() {
                continue;
            }
            // `toLocaleTimeString([], options)`: the browser's own language and time zone.
            let date = js_sys::Date::new(&JsValue::from_f64(at.ms() as f64));
            let time = field(&date, "toLocaleTimeString")
                .dyn_ref::<js_sys::Function>()
                .and_then(|write| write.call2(&date, &js_sys::Array::new(), &options).ok()?.as_string());
            let (Some(time), Ok(small)) = (time, document().create_element("small")) else { continue };
            small.set_class_name("el-eyebrow");
            set_attr(&small, "style", Some("display:block"));
            set_attr(&small, "data-el-own", Some(""));
            small.set_text_content(Some(&template.replace("{{time}}", &time)));
            let _ = cell.append_child(&small);
        }
    }
    tick(root, now);
}

/// The chart drawn across the width it has, 720 at least.
fn lay_out(root: &Element) {
    for scroll in all::<Element>(root, ".cl-marey__scroll") {
        let Some(svg) = find::<Element>(&scroll, "svg") else { continue };
        let width = f64::from(scroll.client_width()).floor().max(night::LEAST);
        let x = |f: f64| night::LEFT + f * (width - night::LEFT - night::RIGHT);
        let height = svg.get_attribute("height").unwrap_or_default();
        set_attr(&svg, "width", Some(&width.to_string()));
        set_attr(&svg, "viewBox", Some(&format!("0 0 {width} {height}")));
        for part in all::<Element>(&svg, "[data-f]") {
            let Some(f) = part.get_attribute("data-f").and_then(|f| f.parse::<f64>().ok()) else { continue };
            let after = match part.class_list().contains("cl-letter") {
                true => 8.0,
                false if part.parent_element().is_some_and(|p| p.class_list().contains("cl-now")) => {
                    if part.tag_name() == "text" { 5.0 } else { 0.0 }
                }
                false => 0.0,
            };
            let at = (x(f) + after).to_string();
            let names: &[&str] = match part.tag_name().as_str() {
                "line" => &["x1", "x2"],
                "circle" => &["cx"],
                _ => &["x"],
            };
            for name in names {
                set_attr(&part, name, Some(&at));
            }
        }
        for hit in all::<Element>(&svg, ".cl-hit") {
            set_attr(&hit, "width", Some(&width.to_string()));
        }
        for rule in all::<Element>(&svg, ".cl-rule") {
            set_attr(&rule, "x2", Some(&(width - night::RIGHT + 12.0).to_string()));
        }
        if let Some(train) = find::<Element>(&svg, ".cl-train") {
            let mut path = String::new();
            for (i, dot) in all::<Element>(&svg, ".cl-dot").iter().enumerate() {
                let number = |name: &str| dot.get_attribute(name).and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0);
                let mark = if i == 0 { 'M' } else { 'L' };
                path.push_str(&format!("{mark}{:.1} {:.1} ", number("cx"), number("cy")));
            }
            set_attr(&train, "d", Some(path.trim_end()));
        }
    }
}

/// What the clock moves: the chart's line for now, and which hours have passed.
fn tick(root: &Element, now: f64) {
    let minute = (now / 60_000.0).floor() * 60_000.0;
    if let Some(line) = find::<Element>(root, ".cl-now") {
        let number = |name: &str| line.get_attribute(name).and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0);
        let (lo, hi) = (number("data-lo"), number("data-hi"));
        let shown = minute >= lo && minute <= hi;
        set_attr(&line, "display", (!shown).then_some("none"));
        if shown {
            let f = (minute - lo) / (hi - lo);
            for part in all::<Element>(&line, "[data-f]") {
                set_attr(&part, "data-f", Some(&f.to_string()));
            }
            if let Some(text) = find::<Element>(&line, "text") {
                let words = line.get_attribute("data-words").unwrap_or_default();
                put(&text, &words.replace("{{time}}", &night::et_clock(minute as i64)));
            }
            if let Ok(Some(scroll)) = line.closest(".cl-marey__scroll")
                && let Some(svg) = find::<Element>(&scroll, "svg")
            {
                let width = svg.get_attribute("width").and_then(|w| w.parse::<f64>().ok()).unwrap_or(night::SENT);
                let x = night::LEFT + f * (width - night::LEFT - night::RIGHT);
                if let Some(rule) = find::<Element>(&line, "line") {
                    set_attr(&rule, "x1", Some(&x.to_string()));
                    set_attr(&rule, "x2", Some(&x.to_string()));
                }
                if let Some(text) = find::<Element>(&line, "text") {
                    set_attr(&text, "x", Some(&(x + 5.0).to_string()));
                }
            }
        }
    }
    for row in all::<Element>(root, "[data-el-closes]") {
        let Some(at) = row.get_attribute("data-el-closes").and_then(|iso| Moment::read(&iso)) else { continue };
        let past = at.ms() as f64 <= now;
        set_attr(&row, "data-past", Some(if past { "true" } else { "false" }));
        if let Some(word) = find::<Element>(&row, "[data-el-past]") {
            let closed = word.get_attribute("data-el-past").unwrap_or_default();
            put(&word, if past { &closed } else { "ET" });
        }
    }
}

fn put(element: &Element, text: &str) {
    if element.text_content().as_deref() != Some(text) {
        element.set_text_content(Some(text));
    }
}

fn notify(event: &calc::Event) {
    let class = field(&window(), "Notification");
    if field(&class, "permission").as_string().as_deref() != Some("granted") {
        return;
    }
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"body".into(), &event.text.as_str().into());
    let _ = js_sys::Reflect::set(&options, &"tag".into(), &event.id.as_str().into());
    let arguments = js_sys::Array::of2(&JsValue::from_str(event.alert_title()), &options);
    // Some mobile browsers only allow notifications from a service worker, and refuse here.
    let _ = js_sys::Reflect::construct(class.unchecked_ref::<js_sys::Function>(), &arguments);
}

/// The day's events: `history` first, then each `event` as it happens. The browser reconnects by itself.
fn events(page: &Rc<Page>) {
    let path = crate::address::href("/api/elections/events/stream", &[("cycle", Some(&page.param))]);
    let Ok(source) = EventSource::new(&path) else { return };
    let text = |event: Event| event.unchecked_into::<MessageEvent>().data().as_string();
    let seen = page.clone();
    listen(&source, "history", false, move |event| {
        let Some(list) = text(event).and_then(|t| serde_json::from_str::<Vec<calc::Event>>(&t).ok()) else { return };
        seen.seen.borrow_mut().extend(list.into_iter().map(|e| e.id));
    });
    let live = page.clone();
    listen(&source, "event", false, move |event| {
        let Some(event) = text(event).and_then(|t| serde_json::from_str::<calc::Event>(&t).ok()) else { return };
        if live.seen.borrow_mut().insert(event.id.clone()) {
            live.heard(&event);
        }
    });
}

/// The browser bar takes the newsprint's colour, before the site theme's own.
fn theme_color() {
    let Some(head) = document().head() else { return };
    let Ok(meta) = document().create_element("meta") else { return };
    set_attr(&meta, "name", Some("theme-color"));
    set_attr(&meta, "content", Some(PAPER));
    let _ = head.insert_before(&meta, head.first_child().as_ref());
}

fn menu(root: &Element) {
    let (Some(button), Some(sheet)) = (find::<HtmlElement>(root, ".el-cb__menu"), find::<Element>(root, "#el-menu"))
    else {
        return;
    };
    let open = Rc::new(Cell::new(false));
    let set = {
        let (root, button, sheet, open) = (root.clone(), button.clone(), sheet.clone(), open.clone());
        Rc::new(move |yes: bool| {
            if open.replace(yes) == yes {
                return;
            }
            set_attr(&button, "aria-expanded", Some(if yes { "true" } else { "false" }));
            for (name, shown) in [("open", !yes), ("close", yes)] {
                if let Some(icon) = find::<Element>(&button, &format!("[data-el-icon={name}]")) {
                    set_attr(&icon, "hidden", (!shown).then_some(""));
                }
            }
            set_attr(&sheet, "data-open", yes.then_some(""));
            set_attr(&sheet, "hidden", (!yes).then_some(""));
            for behind in all::<Element>(&root, "main, footer") {
                set_attr(&behind, "inert", yes.then_some(""));
            }
            if yes {
                if let Some(first) = find::<HtmlElement>(&sheet, "a") {
                    let _ = first.focus();
                }
            } else {
                let _ = button.focus();
            }
        })
    };
    let (toggle, now) = (set.clone(), open.clone());
    listen(&button, "click", false, move |_| toggle(!now.get()));
    let leave = set.clone();
    listen(&window(), "keydown", false, move |event| {
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
            leave(false);
        }
    });
    listen(&sheet, "click", false, move |event| {
        let link = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest("a").ok()?);
        if link.is_some() {
            set(false);
        }
    });
}

/// This address with `name` as `value`, without `drop`.
fn with_query(name: &str, value: &str, drop: &[&str]) -> Option<String> {
    let url = web_sys::Url::new(&window().location().href().ok()?).ok()?;
    let search = url.search_params();
    for gone in drop {
        search.delete(gone);
    }
    search.set(name, value);
    Some(url.href())
}

/// The election switcher and the Briefing Room, which React draws over the page.
fn switches(root: &Element) {
    if let Some(select) = find::<HtmlSelectElement>(root, "#el-cycle") {
        let field = select.clone();
        listen(&select, "change", false, move |_| {
            if let Some(url) = with_query("cycle", &field.value(), &["race", "p"]) {
                let _ = window().location().replace(&url);
            }
        });
    }
    if let Some(room) = find::<Element>(root, ".el-cb__room") {
        listen(&room, "click", false, |_| {
            if let Some(url) = with_query("room", "solo", &[]) {
                stay::go(&url);
            }
        });
    }
}

/// The menu opens below the sticky bar, and pinned things start under it: both read `--el-bar-h`.
fn bar_height(root: &Element) {
    let Some(bar) = find::<HtmlElement>(root, ".el-cb") else { return };
    let (root, measured) = (root.clone(), bar.clone());
    let measure = Closure::<dyn FnMut()>::new(move || {
        let style = root.unchecked_ref::<HtmlElement>().style();
        let _ = style.set_property("--el-bar-h", &format!("{}px", measured.offset_height()));
    });
    if let Ok(observer) = web_sys::ResizeObserver::new(measure.into_js_value().unchecked_ref()) {
        observer.observe(&bar);
    }
}

/// The string through the five links, drawn as far as the reader has read: from the list's top at 62% of the window to
/// its foot there.
fn string(root: &Element) {
    if motion::motion_still() {
        return;
    }
    let (Some(tag), Some(steps)) = (find::<Element>(root, "[data-el-chain]"), find::<Element>(root, "#mt-steps"))
    else {
        return;
    };
    let Some(path) = find::<Element>(&tag, "[data-string]") else { return };
    let length = js_sys::Reflect::get(&path, &"getTotalLength".into())
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok()?.call0(&path).ok()?.as_f64());
    let Some(length) = length else { return };
    let knots = all::<Element>(&tag, "[data-knot]");
    let now = find::<Element>(&tag, "[data-now]");
    let template = tag.get_attribute("data-el-chain").unwrap_or_default();
    let foot = tag.get_attribute("data-foot").unwrap_or_default();
    let started = Cell::new(false);
    let draw = Rc::new(move || {
        let rect = steps.get_bounding_client_rect();
        let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default();
        let p = if rect.height() > 0.0 { ((height * 0.62 - rect.top()) / rect.height()).clamp(0.0, 1.0) } else { 0.0 };
        let style = path.unchecked_ref::<web_sys::SvgElement>().style();
        let _ = style.set_property("stroke-dasharray", &length.to_string());
        let _ = style.set_property("stroke-dashoffset", &(length * (1.0 - p)).to_string());
        // Until the reader has started, the knots stay as sent, all filled.
        if p <= 0.0 && !started.get() {
            return;
        }
        started.set(true);
        let mut last = 0;
        for (i, knot) in knots.iter().enumerate() {
            // Each knot's place down the string: the ends of the path are 61 above the first and at the last.
            let on = p >= (i as f64 * 64.0 + 61.0) / (256.0 + 61.0) - 0.001;
            if on {
                last = i + 1;
            }
            set_attr(knot, "data-on", on.then_some(""));
        }
        if let Some(now) = &now {
            put(now, &if last == 0 { foot.clone() } else { template.replace("{{n}}", &last.to_string()) });
        }
    });
    draw();
    for name in ["scroll", "resize"] {
        let draw = draw.clone();
        listen(&window(), name, false, move |_| draw());
    }
}
