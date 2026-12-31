//! RMH Elections' microsite (`site/Layout.tsx`, `site/context.tsx`): the menu, the election switcher, the Briefing Room
//! button, the count kept live in the bar, menu, footer and tab title, the alerts a reader asked for, and the string of
//! /elections/methodology.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{AudioContext, Element, Event, EventSource, HtmlElement, HtmlSelectElement, KeyboardEvent, MessageEvent};

use super::dom::{all, find, set_attr};
use super::{field, listen, motion, stay, storage, visible};
use crate::calc::elections::{self as calc, AlertPrefs, Board, Words};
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
}

struct Page {
    root: Element,
    param: String,
    date: String,
    words: Words,
    phase: RefCell<String>,
    board: RefCell<Board>,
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
    let Some(config) = root.get_attribute("data-el").and_then(|c| serde_json::from_str::<Config>(&c).ok()) else {
        return;
    };
    theme_color();
    menu(&root);
    switches(&root);
    bar_height(&root);
    string(&root);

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
        });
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
