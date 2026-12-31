//! /homes. The address holds the search; a change rewrites it and takes the redrawn parts from the server.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::{api, dom, motion, stay};
use site_ui::icons::{Icon, markup};
use site_ui::islands::dialog::{self, Dialog, Look};
use site_ui::islands::toast;
use site_ui::ui::button::PRIMARY;
use wasm_bindgen::JsCast;
use web_sys::{CustomEvent, Element, KeyboardEvent, PointerEvent, UrlSearchParams};

use super::location::{self, Calls, Place};
use super::{after, attr, common, field, here, on, pressed, set_hidden, set_text, swap, value, word, words};

const DETENTS: [&str; 3] = ["peek", "half", "full"];

struct Page {
    root: Element,
    words: Value,
    /// Which search is the newest.
    asked: Cell<u32>,
    /// The field was typed in since its place was picked, so its coordinates no longer count.
    typed: Cell<bool>,
    /// What the map last said its frame holds.
    seen: RefCell<Value>,
}

fn params() -> Option<UrlSearchParams> {
    UrlSearchParams::new_with_str(&window().location().search().unwrap_or_default()).ok()
}

fn narrow() -> bool {
    motion::media("(max-width: 1023px)")
}

impl Page {
    fn plat(&self) -> Option<Element> {
        dom::find(&self.root, "[data-homes-plat]")
    }

    fn active(&self, id: &str) {
        if let Some(plat) = self.plat() {
            dom::set_attr(&plat, "data-active", Some(id));
        }
        for row in dom::all::<Element>(&self.root, "li[data-lot-row]") {
            let on = attr(&row, "data-lot-row") == id && !id.is_empty();
            dom::set_attr(&row, "data-active", on.then_some("true"));
        }
    }

    fn view(&self) -> String {
        attr(&self.root, "data-view")
    }

    fn set_view(&self, view: &str) {
        let _ = self.root.set_attribute("data-view", view);
        let grid = view == "grid";
        if let Some(plat) = self.plat() {
            set_hidden(&plat, grid);
        }
        super::show(&self.root, ".ix-gridpane", grid);
        if grid {
            self.plate(None);
        }
        if let Some(stage) = dom::find::<Element>(&self.root, ".ix-stage") {
            let label = attr(&stage, if grid { "data-grid-label" } else { "data-map-label" });
            dom::set_attr(&stage, "aria-label", Some(&label));
        }
        self.facts();
    }

    /// The radios of the view and the median of the frame, which a redrawn block of facts has lost.
    fn facts(&self) {
        let view = self.view();
        for radio in dom::all::<Element>(&self.root, "[data-view-to]") {
            let on = attr(&radio, "data-view-to") == view;
            dom::set_attr(&radio, "aria-checked", Some(if on { "true" } else { "false" }));
        }
        let seen = self.seen.borrow().clone();
        let typed = params().and_then(|p| p.get("type")).is_some_and(|t| t != "any");
        let count = seen["count"].as_u64().unwrap_or(0);
        super::show(&self.root, ".ix-median-fact", typed && view == "map" && count > 0);
        set_text(&self.root, ".ix-median-fact b", seen["text"].as_str().unwrap_or_default());
        let Some(ruler) = dom::find::<Element>(&self.root, ".ix-ruler[data-min]") else { return };
        let Some(track) = dom::find::<Element>(&ruler, ".ix-ruler-track") else { return };
        if let Some(old) = dom::find::<Element>(&track, ".ix-median") {
            old.remove();
        }
        let (min, max) = (dom::parsed(&attr(&ruler, "data-min")), dom::parsed(&attr(&ruler, "data-max")));
        let median = seen["median"].as_f64().unwrap_or(0.0);
        if typed && !ruler.has_attribute("data-flat") && median > 0.0 {
            let said = attr(&ruler, "data-median-word").replace("{{price}}", seen["text"].as_str().unwrap_or_default());
            let at = dom::number((median - min) / (max - min) * 100.0);
            let html = format!(
                r#"<span class="ix-median" style="inset-inline-start:{at}%" aria-hidden="true"><b>{}</b></span>"#,
                dom::esc(&said)
            );
            if let Some(mark) = dom::build(&html) {
                let _ = track.append_child(&mark);
            }
        }
    }

    /// The card of the chosen lot, over the map.
    fn plate(&self, id: Option<&str>) {
        let Some(stage) = dom::find::<Element>(&self.root, ".ix-stage") else { return };
        if let Some(old) = dom::find::<Element>(&stage, ".ix-plate") {
            old.remove();
        }
        let Some(template) = id.and_then(|id| {
            dom::find::<web_sys::HtmlTemplateElement>(&self.root, &format!("li[data-lot-row=\"{id}\"] [data-plate]"))
        }) else {
            return;
        };
        if let Some(plate) = template.content().first_element_child().and_then(|p| p.clone_node_with_deep(true).ok()) {
            let _ = stage.append_child(&plate);
        }
    }

    fn inset(&self) {
        let Some(plat) = self.plat() else { return };
        let stage = self.root.client_height() as f64;
        let inset = match attr(&self.root, "data-detent").as_str() {
            "peek" if narrow() => 100.0,
            "half" if narrow() => (stage * 0.54).round(),
            _ => 0.0,
        };
        dom::set_attr(&plat, "data-inset", Some(&dom::number(inset)));
    }

    fn detent(&self, to: &str) {
        let _ = self.root.set_attribute("data-detent", to);
        if let Some(grab) = dom::find::<Element>(&self.root, ".ix-grab") {
            dom::set_attr(&grab, "aria-expanded", Some(if to == "peek" { "false" } else { "true" }));
            let label = attr(&grab, "data-label").replace("{{detent}}", to);
            dom::set_attr(&grab, "aria-label", Some(&label));
        }
        self.inset();
    }

    /// Writes the change in the address and takes the answer. A change of anything but the page starts at the first.
    fn search(self: &Rc<Self>, change: &[(&str, Option<&str>)]) {
        let Some(params) = params() else { return };
        params.delete("page");
        if self.typed.get() {
            params.delete("lat");
            params.delete("lng");
        }
        for (name, to) in change {
            match to {
                Some(to) if !to.is_empty() => params.set(name, to),
                _ => params.delete(name),
            }
        }
        let query = String::from(params.to_string());
        let path = if query.is_empty() { "/homes".to_owned() } else { format!("/homes?{query}") };
        if let Ok(history) = window().history() {
            let _ = history.replace_state_with_url(&super::null(), "", Some(&path));
        }
        self.asked.set(self.asked.get() + 1);
        let (page, mine) = (self.clone(), self.asked.get());
        set_text(&self.root, ".ix-count", &word(&self.words, "searching"));
        if let Some(lots) = dom::find::<Element>(&self.root, "[data-swap=\"lots\"]") {
            let row = r#"<li class="ix-lot is-skel" aria-hidden="true"><span></span><span></span><span></span></li>"#;
            lots.set_inner_html(&format!(r#"<ol class="ix-lots" aria-busy="true">{}</ol>"#, row.repeat(5)));
        }
        leptos::task::spawn_local(async move {
            let served = dom::served(&here()).await;
            if page.asked.get() != mine {
                return;
            }
            match served.filter(|s| s.query_selector("[data-homes-index]").ok().flatten().is_some()) {
                Some(served) => {
                    swap(&page.root, &served, &["peek", "ruler", "lots", "grid", "title"]);
                    if let (Some(plat), Ok(Some(new))) = (page.plat(), served.query_selector("[data-homes-plat]")) {
                        for name in ["data-center", "data-points"] {
                            dom::set_attr(&plat, name, new.get_attribute(name).as_deref());
                        }
                    }
                    page.plate(None);
                    page.facts();
                }
                None => {
                    toast::error(word(&page.words, "failed"));
                    set_text(&page.root, "[data-swap=\"lots\"]", "");
                }
            }
        });
    }
}

fn usd(value: f64) -> String {
    format!("${}", String::from(js_sys::Number::from(value.round()).to_locale_string("en-US")))
}

/// The ruler's two handles, while they are dragged or keyed and before the search they end in.
struct Range {
    min: f64,
    max: f64,
    step: f64,
    lo: f64,
    hi: f64,
}

impl Range {
    fn of(ruler: &Element) -> Option<Self> {
        let number = |name: &str| dom::parsed(&attr(ruler, name));
        let at = |which: &str| {
            dom::find::<Element>(ruler, &format!(".ix-handle[data-which=\"{which}\"]"))
                .map(|h| dom::parsed(&attr(&h, "aria-valuenow")))
        };
        Some(Self {
            min: number("data-min"),
            max: number("data-max"),
            step: number("data-step"),
            lo: at("lo")?,
            hi: at("hi")?,
        })
    }

    fn to(&mut self, which: &str, target: f64) {
        if which == "lo" {
            self.lo = target.min(self.hi - self.step).max(self.min);
        } else {
            self.hi = target.max(self.lo + self.step).min(self.max);
        }
    }

    fn paint(&self, ruler: &Element) {
        let pct = |v: f64| (v - self.min) / (self.max - self.min) * 100.0;
        for (which, v) in [("lo", self.lo), ("hi", self.hi)] {
            if let Some(handle) = dom::find::<Element>(ruler, &format!(".ix-handle[data-which=\"{which}\"]")) {
                dom::set_style(&handle, "inset-inline-start", Some(&format!("{}%", dom::number(pct(v)))));
                dom::set_attr(&handle, "aria-valuenow", Some(&dom::number(v)));
                let said = format!("{} {}", usd(v), attr(ruler, "data-word"));
                dom::set_attr(&handle, "aria-valuetext", Some(&said));
            }
        }
        if let Some(shade) = dom::find::<Element>(ruler, ".ix-shade") {
            dom::set_style(&shade, "inset-inline-start", Some(&format!("{}%", dom::number(pct(self.lo)))));
            dom::set_style(&shade, "inset-inline-end", Some(&format!("{}%", dom::number(100.0 - pct(self.hi)))));
        }
        let plus = if self.hi >= self.max { "+" } else { "" };
        set_text(ruler, ".ix-ruler-out", &format!("{} – {}{plus}", usd(self.lo), usd(self.hi)));
        let bars = dom::all::<Element>(ruler, "rect");
        let width = (self.max - self.min) / bars.len().max(1) as f64;
        for (i, bar) in bars.iter().enumerate() {
            let centre = self.min + width * (i as f64 + 0.5);
            let inside = centre >= self.lo && centre <= self.hi;
            dom::set_attr(bar, "class", Some(if inside { "is-in" } else { "is-out" }));
        }
    }

    fn commit(&self, page: &Rc<Page>) {
        let lo = (self.lo > self.min).then(|| dom::number(self.lo));
        let hi = (self.hi < self.max).then(|| dom::number(self.hi));
        page.search(&[("minPrice", lo.as_deref()), ("maxPrice", hi.as_deref())]);
    }
}

fn ruler(page: &Rc<Page>) {
    let dragging: Rc<RefCell<Option<(Element, String)>>> = Rc::default();
    let held = dragging.clone();
    on(&page.root, "pointerdown", move |event| {
        let Some(handle) = pressed(&event, ".ix-handle") else { return };
        let _ = handle.set_pointer_capture(event.unchecked_ref::<PointerEvent>().pointer_id());
        let which = attr(&handle, "data-which");
        *held.borrow_mut() = Some((handle, which));
    });
    let held = dragging.clone();
    on(&page.root, "pointermove", move |event| {
        let Some((handle, which)) = held.borrow().clone() else { return };
        let Ok(Some(ruler)) = handle.closest(".ix-ruler") else { return };
        let (Some(mut range), Some(track)) = (Range::of(&ruler), dom::find::<Element>(&ruler, ".ix-ruler-track"))
        else {
            return;
        };
        let rect = track.get_bounding_client_rect();
        let x = f64::from(event.unchecked_ref::<PointerEvent>().client_x());
        let rtl = motion::computed(&track, None, "direction") == "rtl";
        let along = (if rtl { rect.right() - x } else { x - rect.left() } / rect.width()).clamp(0.0, 1.0);
        let target = ((range.min + along * (range.max - range.min)) / range.step).round() * range.step;
        range.to(&which, target);
        range.paint(&ruler);
    });
    for name in ["pointerup", "pointercancel"] {
        let (held, page) = (dragging.clone(), page.clone());
        on(&page.root.clone(), name, move |_| {
            let Some((handle, _)) = held.borrow_mut().take() else { return };
            if let Some(range) = handle.closest(".ix-ruler").ok().flatten().and_then(|r| Range::of(&r)) {
                range.commit(&page);
            }
        });
    }
    let timer: Rc<Cell<Option<TimeoutHandle>>> = Rc::default();
    let at = page.clone();
    on(&page.root, "keydown", move |event| {
        let Some(handle) = pressed(&event, ".ix-handle") else { return };
        let Ok(Some(ruler)) = handle.closest(".ix-ruler") else { return };
        let Some(mut range) = Range::of(&ruler) else { return };
        let which = attr(&handle, "data-which");
        let key: &KeyboardEvent = event.unchecked_ref();
        let rtl = motion::computed(&handle, None, "direction") == "rtl";
        let unit = range.step * if key.shift_key() { 5.0 } else { 1.0 };
        let now = if which == "lo" { range.lo } else { range.hi };
        let target = match key.key().as_str() {
            "ArrowRight" => now + if rtl { -unit } else { unit },
            "ArrowLeft" => now + if rtl { unit } else { -unit },
            "ArrowUp" => now + unit,
            "ArrowDown" => now - unit,
            "Home" if which == "lo" => range.min,
            "Home" => range.lo + range.step,
            "End" if which == "hi" => range.max,
            "End" => range.hi - range.step,
            _ => return,
        };
        event.prevent_default();
        range.to(&which, target);
        range.paint(&ruler);
        if let Some(timer) = timer.take() {
            timer.clear();
        }
        let page = at.clone();
        timer.set(after(400, move || range.commit(&page)));
    });
}

/// "Create an alert": a name, and what it watches for.
fn watch(button: &Element) {
    let input: Value = words(button, "data-watch");
    let fallback = attr(button, "data-label");
    let badges: String = words(button, "data-criteria")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|c| {
            format!(
                r#"<span data-slot="badge" class="inline-flex shrink-0 items-center gap-1 rounded-site-sm border px-1.5 py-px text-caption font-medium whitespace-nowrap border-site-border text-site-text-muted">{}</span>"#,
                dom::esc(c)
            )
        })
        .collect();
    let body = format!(
        r##"<div class="{header}"><h2 data-dialog-title class="t-heading">Create an alert</h2></div><div class="space-y-4 py-2"><div class="space-y-2"><label for="watch-label" class="text-sm font-medium text-site-text">Name</label><input data-slot="input" id="watch-label" maxlength="120" class="{input_class}" placeholder="{placeholder}"></div><div class="flex flex-wrap gap-2">{badges}</div></div><div class="{footer}"><a href="/homes/manage?tab=alerts" class="inline-flex min-h-11 items-center text-sm text-site-text-muted hover:text-site-text sm:mr-auto">Manage alerts</a><button type="button" data-slot="button" class="{button_class}" data-act="create">{bell}<span data-slot="button-label" class="contents">Create alert</span></button></div>"##,
        header = dialog::HEADER,
        footer = dialog::FOOTER,
        input_class = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text",
        placeholder = dom::esc(&fallback),
        button_class = PRIMARY,
        bell = markup(Icon::Bell, "h-4 w-4"),
    );
    let look = Look { described: false, ..Look::new(dialog::SM) };
    let Some(open) = Dialog::open(look, &body, || {}) else { return };
    let shut = open.clone();
    let saving = Rc::new(Cell::new(false));
    open.on("click", move |root, event| {
        if dom::act(&event).as_deref() != Some("create") || saving.replace(true) {
            return;
        }
        let name = dom::find::<Element>(root, "#watch-label").map(|i| value(&i)).unwrap_or_default();
        let name = if name.trim().is_empty() { fallback.clone() } else { name.trim().to_owned() };
        let mut input = input.clone();
        input["label"] = json!(name.chars().take(120).collect::<String>());
        let (shut, saving) = (shut.clone(), saving.clone());
        leptos::task::spawn_local(async move {
            match api::send::<Value>("POST", "/api/homes/watches", &input).await {
                Ok(_) => {
                    toast::success("Alert created — we’ll notify you on new matches");
                    shut.close();
                }
                Err(error) => super::failed(&error, "Could not create alert"),
            }
            saving.set(false);
        });
    });
}

pub fn run(root: Element) {
    let page = Rc::new(Page {
        words: words(&root, "data-words"),
        root: root.clone(),
        asked: Cell::new(0),
        typed: Cell::new(false),
        seen: RefCell::default(),
    });
    page.inset();
    common::run(&root, Rc::new(|_, _| {}));
    ruler(&page);

    let Some(find) = dom::find::<Element>(&root, ".ix-find") else { return };
    let typed_location = {
        let (page, find) = (page.clone(), find.clone());
        Rc::new(move || {
            let location = dom::find::<Element>(&find, "input").map(|i| value(&i)).unwrap_or_default();
            page.search(&[("location", Some(location.trim()))]);
        })
    };
    if let Some(host) = dom::find::<Element>(&find, "[data-location]") {
        let (typed, chosen, submit) = (page.clone(), page.clone(), typed_location.clone());
        location::wire(
            host,
            Calls {
                typed: Box::new(move || typed.typed.set(true)),
                chosen: Box::new(move |place: &Place| {
                    chosen.typed.set(false);
                    let (lat, lng) = (dom::number(place.lat), dom::number(place.lng));
                    chosen.search(&[("location", Some(&place.label)), ("lat", Some(&lat)), ("lng", Some(&lng))]);
                }),
                submit: Box::new(move || submit()),
            },
        );
    }
    on(&find, "submit", move |event| {
        event.prevent_default();
        typed_location();
    });

    let start: Rc<Cell<Option<i32>>> = Rc::default();
    let down = start.clone();
    on(&root, "pointerdown", move |event| {
        if pressed(&event, ".ix-grab").is_some() {
            down.set(Some(event.unchecked_ref::<PointerEvent>().client_y()));
        }
    });
    let swiped = Rc::new(Cell::new(false));
    let (at, up) = (page.clone(), swiped.clone());
    on(&root, "pointerup", move |event| {
        let Some(from) = start.take() else { return };
        let moved = event.unchecked_ref::<PointerEvent>().client_y() - from;
        if moved.abs() > 36 {
            up.set(true);
            let now = DETENTS.iter().position(|d| *d == attr(&at.root, "data-detent")).unwrap_or(1);
            let to = if moved < 0 { (now + 1).min(2) } else { now.saturating_sub(1) };
            at.detent(DETENTS[to]);
        }
    });

    let at = page.clone();
    on(&root, "click", move |event| {
        if pressed(&event, ".ix-grab").is_some() {
            if !swiped.replace(false) {
                let next = match attr(&at.root, "data-detent").as_str() {
                    "peek" => "half",
                    "half" => "full",
                    _ => "peek",
                };
                at.detent(next);
            }
        } else if let Some(radio) = pressed(&event, "[data-type]") {
            let kind = attr(&radio, "data-type");
            for other in dom::all::<Element>(&at.root, "[data-type]") {
                let on = other == radio;
                dom::set_attr(&other, "aria-checked", Some(if on { "true" } else { "false" }));
            }
            at.search(&[("type", Some(if kind == "any" { "" } else { &kind }))]);
        } else if let Some(chip) = pressed(&event, "[data-chip]") {
            let on = attr(&chip, "aria-pressed") != "true";
            dom::set_attr(&chip, "aria-pressed", Some(if on { "true" } else { "false" }));
            let types: Vec<String> = dom::all::<Element>(&at.root, "[data-chip][aria-pressed=\"true\"]")
                .iter()
                .map(|c| attr(c, "data-chip"))
                .collect();
            at.search(&[("propertyTypes", Some(&types.join(",")))]);
        } else if let Some(button) = pressed(&event, "[data-page]") {
            let to = attr(&button, "data-page");
            at.search(&[("page", Some(if to == "1" { "" } else { &to }))]);
        } else if let Some(radio) = pressed(&event, "[data-view-to]") {
            at.set_view(&attr(&radio, "data-view-to"));
        } else if let Some(button) = pressed(&event, "[data-show]") {
            let id = attr(&button, "data-show");
            at.set_view("map");
            at.active(&id);
            at.plate(Some(&id));
            if narrow() {
                at.detent("peek");
            }
            let root = at.root.clone();
            after(60, move || {
                if let Some(pin) = dom::find::<Element>(&root, &format!("[data-lot=\"{id}\"]")) {
                    dom::focus(&pin);
                }
            });
        } else if pressed(&event, ".ix-plate-x").is_some() {
            at.plate(None);
        } else if let Some(button) = pressed(&event, "[data-watch]") {
            watch(&button);
        } else if let Some(link) = pressed(&event, ".ix-empty a") {
            event.prevent_default();
            stay::go(&attr(&link, "href"));
        }
    });

    let at = page.clone();
    on(&root, "change", move |event| {
        let Some(control) = pressed(&event, "[data-param]") else { return };
        let name = attr(&control, "data-param");
        let kind = attr(&control, "type");
        let to = match kind.as_str() {
            "checkbox" => {
                if super::checked(&control) {
                    "1".to_owned()
                } else {
                    String::new()
                }
            }
            "range" if value(&control) == "40" => String::new(),
            _ => value(&control),
        };
        let to = if name == "sort" && to == "newest" { String::new() } else { to };
        at.search(&[(&name, Some(&to))]);
    });
    let at = page.clone();
    on(&root, "input", move |event| {
        let Some(range) = pressed(&event, "input[type=\"range\"]") else { return };
        let said = word(&at.words, "radius").replace("{{km}}", &value(&range));
        set_text(&at.root, "[data-radius-label]", &said);
    });
    for (name, over) in [("pointerover", true), ("pointerout", false)] {
        let at = page.clone();
        on(&root, name, move |event| {
            let Some(row) = pressed(&event, "[data-lot-row]") else { return };
            let related = field(&event, "relatedTarget").dyn_into::<web_sys::Node>().ok();
            if row.contains(related.as_ref()) {
                return;
            }
            at.active(&if over { attr(&row, "data-lot-row") } else { String::new() });
        });
    }
    let at = page.clone();
    on(&root, "homes:view", move |event| {
        let detail = event.unchecked_ref::<CustomEvent>().detail().as_string().unwrap_or_default();
        *at.seen.borrow_mut() = serde_json::from_str(&detail).unwrap_or_default();
        at.facts();
    });
    let at = page.clone();
    on(&root, "homes:select", move |event| {
        let id = event.unchecked_ref::<CustomEvent>().detail().as_string().unwrap_or_default();
        at.active(&id);
        at.plate(Some(&id));
    });
    let at = page.clone();
    on(&root, "homes:active", move |event| {
        let id = event.unchecked_ref::<CustomEvent>().detail().as_string().unwrap_or_default();
        for row in dom::all::<Element>(&at.root, "li[data-lot-row]") {
            let on = attr(&row, "data-lot-row") == id && !id.is_empty();
            dom::set_attr(&row, "data-active", on.then_some("true"));
        }
    });
}
