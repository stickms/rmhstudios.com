//! Comparing: what only this device keeps (the place, the unit, the income) is put into the sheet the server drew, and
//! the tools work: the unit, the place search, removing a home and, on a narrow screen, the two readings.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::dom::{self, Listener, capture, on};
use site_ui::browser::menu::{self, Open, Options};
use site_ui::browser::motion::media;
use site_ui::browser::{api, storage};
use site_ui::calc::placement::{Align, Side};
use site_ui::icons::{Icon, markup};
use site_ui::islands::tooltip::tooltip;
use site_ui::ui::button::GHOST_ICON_SM;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent};

use super::compare::{self, Data, Income, Look, Place};
use super::say::Words;

const PREFS: &str = "rmh:homes:compare-place";
const PROFILE: &str = "rmh-homes-affordability";
const NARROW: &str = "(max-width: 719px)";

struct Page {
    root: Element,
    words: Words,
    lang: String,
    /// None while there is no sheet: signed out, nothing chosen, refused.
    data: Option<Data>,
    ids: Vec<String>,
    place: Option<Place>,
    miles: bool,
    income: Income,
    /// The reading they chose on a narrow screen.
    by_row: Option<bool>,
    today: String,
}

type Shared = Rc<RefCell<Page>>;

#[derive(Default)]
struct Search {
    results: Vec<(String, f64, f64)>,
    menu: Option<(Open, Element, Vec<Listener>)>,
    wait: Option<TimeoutHandle>,
    clear: Vec<Listener>,
    turn: u32,
}

fn stored() -> (Option<Place>, bool) {
    let prefs: Value = storage::read_json(PREFS).unwrap_or_default();
    let place = &prefs["place"];
    let place = match (place["label"].as_str(), place["lat"].as_f64(), place["lng"].as_f64()) {
        (Some(label), Some(lat), Some(lng)) if lat.abs() <= 90.0 && lng.abs() <= 180.0 => {
            Some(Place { label: label.chars().take(200).collect(), lat, lng })
        }
        _ => None,
    };
    (place, prefs["unit"] != "km")
}

fn keep(page: &Page) {
    let place = page.place.as_ref().map(|p| json!({ "label": p.label, "lat": p.lat, "lng": p.lng }));
    storage::write_json(PREFS, &json!({ "place": place, "unit": if page.miles { "mi" } else { "km" } }));
}

pub fn start(root: Element, words: Words, lang: String) {
    let (place, miles) = stored();
    let data = root.get_attribute("data-sheet").and_then(|d| serde_json::from_str(&d).ok());
    let ids = compare::parse_ids(&root.get_attribute("data-ids").unwrap_or_default());
    let income = storage::read(PROFILE).map(|raw| Income::parse(&raw)).unwrap_or_default();
    let today = super::day(&lang, &js_sys::Date::new_0());
    if let Some(field) = dom::find::<HtmlInputElement>(&root, "[data-place] input") {
        field.set_value(place.as_ref().map_or("", |p| &p.label));
    }
    let page = Rc::new(RefCell::new(Page {
        root: root.clone(),
        words,
        lang,
        data,
        ids,
        place,
        miles,
        income,
        by_row: None,
        today,
    }));
    let search = Rc::new(RefCell::new(Search::default()));
    units(&page.borrow());
    paint(&page);
    clear_button(&page, &search, false);

    let target: web_sys::EventTarget = root.clone().into();
    let mut listeners = Vec::new();
    {
        let (page, search) = (page.clone(), search.clone());
        listeners.push(on(&target, "click", move |event| pressed(&page, &search, &event)));
    }
    {
        let page = page.clone();
        listeners.push(on(&target, "keydown", move |event| key(&page, &event)));
    }
    {
        let (page, search) = (page.clone(), search.clone());
        listeners.push(on(&target, "input", move |event| typed(&page, &search, &event)));
    }
    {
        let search = search.clone();
        listeners.push(on(&target, "keydown", move |event| {
            let event = event.unchecked_into::<KeyboardEvent>();
            let field = event.target().is_some_and(|t| t.dyn_ref::<HtmlInputElement>().is_some());
            if field && event.key() == "Enter" {
                event.prevent_default();
                close(&search);
            }
        }));
    }
    {
        let (page, search) = (page.clone(), search.clone());
        listeners.push(on(&target, "focusin", move |event| {
            let field = event.target().is_some_and(|t| t.dyn_ref::<HtmlInputElement>().is_some());
            if field && !search.borrow().results.is_empty() {
                open(&page, &search);
            }
        }));
    }
    // A photo that fails is never left to the browser's broken picture.
    {
        listeners.push(capture(&target, "error", |event| {
            if let Some(img) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
                fallen(&img);
            }
        }));
    }
    if let Ok(Some(list)) = window().match_media(NARROW) {
        let page = page.clone();
        listeners.push(on(&list, "change", move |_| paint(&page)));
    }
    std::mem::forget(listeners);
}

fn fallen(img: &Element) {
    if img.tag_name() != "IMG" {
        return;
    }
    let kind = img.get_attribute("data-type").unwrap_or_default();
    if let Some(drawing) = dom::build(&compare::elevation(&kind)) {
        let _ = img.replace_with_with_node_1(&drawing);
    }
}

/// Marks the chosen unit on its strip.
fn units(page: &Page) {
    let chosen = if page.miles { "mi" } else { "km" };
    for tab in dom::all::<Element>(&page.root, "[data-unit]") {
        let on = tab.get_attribute("data-unit").as_deref() == Some(chosen);
        let said = if on { "true" } else { "false" };
        let _ = tab.set_attribute("aria-selected", said);
        let _ = tab.set_attribute("data-tab-active", said);
        let _ = tab.set_attribute("tabindex", if on { "0" } else { "-1" });
        let _ = tab.set_attribute("class", &compare::tab_class(on));
    }
    if let Some(strip) = dom::find::<Element>(&page.root, ".cs-unit [role=tablist]") {
        dom::set_style(&strip, "--tab-i", Some(if page.miles { "0" } else { "1" }));
    }
}

/// Writes the headline, the sheet line and the sheet itself.
fn paint(page: &Shared) {
    let p = page.borrow();
    let w = &p.words;
    let day = |iso: &str| super::day(&p.lang, &js_sys::Date::new(&iso.into()));
    let model = p.data.as_ref().map(|d| compare::build(d, p.place.as_ref(), p.income));
    let count = model.as_ref().map_or(0, |m| m.columns.len());
    if let Some(line) = dom::find::<Element>(&p.root, ".hm-sheetref") {
        line.set_inner_html(&compare::sheet_line(w, count, &p.today));
    }
    let Some(model) = model.filter(|m| !m.columns.is_empty()) else { return };
    let said = compare::summary(w, &p.lang, &model, p.place.as_ref());
    if let Some(headline) = dom::find::<Element>(&p.root, ".cs-headline") {
        headline.set_text_content(Some(said.as_deref().unwrap_or(w.get("page-title"))));
    }
    let Some(old) = dom::find::<Element>(&p.root, ".cs-arrive > .cs") else { return };
    let narrow = media(NARROW);
    // A phone reads the sheet row by row until told otherwise.
    let view = narrow.then(|| p.by_row.unwrap_or(true));
    let look =
        Look { words: w, lang: &p.lang, miles: p.miles, place: p.place.as_ref().map(|p| p.label.as_str()), day: &day };
    let focused = document().active_element().filter(|a| old.contains(Some(a)));
    let held = focused.and_then(|a| {
        ["data-view", "data-remove"].iter().find_map(|name| a.get_attribute(name).map(|v| format!("[{name}=\"{v}\"]")))
    });
    let Some(new) = dom::build(&look.table(&model, view)) else { return };
    let _ = old.replace_with_with_node_1(&new);
    if let Some(again) = held.and_then(|s| dom::find::<Element>(&new, &s)) {
        dom::focus(&again);
    }
    for img in dom::all::<web_sys::HtmlImageElement>(&new, "img") {
        if img.complete() && img.natural_width() == 0 {
            fallen(&img);
        }
    }
}

fn set_unit(page: &Shared, miles: bool) {
    {
        let mut p = page.borrow_mut();
        p.miles = miles;
        keep(&p);
        units(&p);
    }
    paint(page);
}

fn pressed(page: &Shared, search: &Rc<RefCell<Search>>, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(button)) = target.closest("button") else { return };
    if let Some(unit) = button.get_attribute("data-unit") {
        set_unit(page, unit == "mi");
    } else if let Some(view) = button.get_attribute("data-view") {
        page.borrow_mut().by_row = Some(view == "rows");
        paint(page);
    } else if let Some(id) = button.get_attribute("data-remove") {
        remove(page, &id);
    } else if button.has_attribute("data-clear") {
        if let Some(field) = dom::find::<HtmlInputElement>(&page.borrow().root, "[data-place] input") {
            field.set_value("");
        }
        search.borrow_mut().results.clear();
        close(search);
        forget_place(page);
        clear_button(page, search, false);
    }
}

/// Left and right move along a strip and choose.
fn key(page: &Shared, event: &Event) {
    let event = event.unchecked_ref::<KeyboardEvent>();
    let Some(tab) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if tab.get_attribute("role").as_deref() != Some("tab") {
        return;
    }
    let ahead = match event.key().as_str() {
        "ArrowRight" | "ArrowLeft" => true,
        "Home" | "End" => false,
        _ => return,
    };
    event.prevent_default();
    let unit = tab.has_attribute("data-unit");
    let second = tab.get_attribute("data-unit").as_deref() == Some("km")
        || tab.get_attribute("data-view").as_deref() == Some("rows");
    let to_second = if ahead { !second } else { event.key() == "End" };
    if unit {
        set_unit(page, !to_second);
    } else {
        page.borrow_mut().by_row = Some(to_second);
        paint(page);
    }
    let chosen = match (unit, to_second) {
        (true, true) => "[data-unit=km]",
        (true, false) => "[data-unit=mi]",
        (false, true) => "[data-view=rows]",
        (false, false) => "[data-view=columns]",
    };
    if let Some(next) = dom::find::<Element>(&page.borrow().root, chosen) {
        dom::focus(&next);
    }
}

/// Takes a home out of the comparison and out of the address.
fn remove(page: &Shared, id: &str) {
    {
        let mut p = page.borrow_mut();
        p.ids.retain(|x| x != id);
        let url = if p.ids.is_empty() {
            "/homes/compare".to_owned()
        } else {
            format!("/homes/compare?ids={}", String::from(js_sys::encode_uri_component(&p.ids.join(","))))
        };
        if let Ok(history) = window().history() {
            let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url));
        }
        if let Some(data) = p.data.as_mut() {
            data.listings.retain(|l| l.id != id);
            data.missing = 0;
        }
        if let Some(line) = dom::find::<Element>(&p.root, ".cs-missing") {
            line.remove();
        }
        if p.data.as_ref().is_some_and(|d| d.listings.is_empty()) {
            p.data = None;
            if let (Some(sheet), Some(empty)) =
                (dom::find::<Element>(&p.root, ".cs-arrive"), dom::build(&compare::empty(&p.words)))
            {
                let _ = sheet.replace_with_with_node_1(&empty);
            }
            if let Some(headline) = dom::find::<Element>(&p.root, ".cs-headline") {
                headline.set_text_content(Some(p.words.get("page-title")));
            }
        }
    }
    paint(page);
}

fn forget_place(page: &Shared) {
    if page.borrow().place.is_none() {
        return;
    }
    {
        let mut p = page.borrow_mut();
        p.place = None;
        keep(&p);
    }
    paint(page);
}

/// The end of the field: a spinner while looking, else a button that empties it.
fn clear_button(page: &Shared, search: &Rc<RefCell<Search>>, loading: bool) {
    let root = page.borrow().root.clone();
    let Some(field) = dom::find::<HtmlInputElement>(&root, "[data-place] input") else { return };
    let Some(holder) = field.parent_element() else { return };
    search.borrow_mut().clear.clear();
    if let Some(old) = dom::find::<Element>(&holder, "[data-end]") {
        old.remove();
    }
    let html = if loading {
        let spin = markup(
            Icon::LoaderCircle,
            "absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 animate-spin text-site-text-muted",
        );
        format!(r#"<span data-end>{spin}</span>"#)
    } else if !field.value().is_empty() {
        format!(
            r#"<span data-end role="presentation" class="inline-flex"><button type="button" class="{} absolute end-2.5 top-1/2" data-slot="button" data-clear aria-label="Clear location">{}</button></span>"#,
            dom::esc(GHOST_ICON_SM),
            markup(Icon::X, "")
        )
    } else {
        return;
    };
    let _ = holder.insert_adjacent_html("beforeend", &html);
    if let Some(wrapper) = dom::find::<Element>(&holder, "span[data-end].inline-flex") {
        let held = tooltip(&wrapper, "Clear location");
        search.borrow_mut().clear = held;
    }
}

fn typed(page: &Shared, search: &Rc<RefCell<Search>>, event: &Event) {
    let Some(field) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
    let text = field.value();
    if text.is_empty() {
        forget_place(page);
    }
    clear_button(page, search, false);
    let turn = {
        let mut s = search.borrow_mut();
        if let Some(wait) = s.wait.take() {
            wait.clear();
        }
        s.turn += 1;
        s.turn
    };
    let asked = text.trim().to_owned();
    if asked.chars().count() < 3 {
        search.borrow_mut().results.clear();
        close(search);
        return;
    }
    let (page, held) = (page.clone(), search.clone());
    let wait = set_timeout_with_handle(
        move || {
            clear_button(&page, &held, true);
            leptos::task::spawn_local(async move {
                let path = format!("/api/homes/geocode?q={}", String::from(js_sys::encode_uri_component(&asked)));
                // A passing error is left: they can type again.
                let found = api::get::<Value>(&path).await.ok();
                if held.borrow().turn != turn {
                    return;
                }
                clear_button(&page, &held, false);
                let Some(found) = found else { return };
                held.borrow_mut().results = found["results"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|r| Some((r["label"].as_str()?.to_owned(), r["lat"].as_f64()?, r["lng"].as_f64()?)))
                    .collect();
                open(&page, &held);
            });
        },
        Duration::from_millis(300),
    );
    search.borrow_mut().wait = wait.ok();
}

fn close(search: &Rc<RefCell<Search>>) {
    let menu = search.borrow_mut().menu.take();
    if let Some((open, panel, listeners)) = menu {
        drop(listeners);
        panel.remove();
        // Dropping it may hand focus back to the field, which must not find the search borrowed.
        drop(open);
    }
}

/// The suggestions, hung under the field.
fn open(page: &Shared, search: &Rc<RefCell<Search>>) {
    close(search);
    let root = page.borrow().root.clone();
    let Some(anchor) = dom::find::<Element>(&root, "[data-place]") else { return };
    let results = search.borrow().results.clone();
    if results.is_empty() {
        return;
    }
    let label = dom::esc(page.borrow().words.get("place-placeholder"));
    let pin = markup(Icon::MapPin, "mt-0.5 h-4 w-4 shrink-0 text-site-text-muted");
    let rows: String = results
        .iter()
        .enumerate()
        .map(|(i, (label, ..))| {
            format!(
                r#"<button type="button" data-slot="list-row" class="flex min-h-11 w-full gap-2.5 py-2 text-start text-site-text transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50 items-start" role="option" aria-selected="false" data-pick="{i}" data-evert="" data-row-glow="">{pin}<span class="line-clamp-2">{}</span></button>"#,
                dom::esc(label)
            )
        })
        .collect();
    let Some(panel) = dom::append(&format!(
        r#"<div role="listbox" aria-label="{label}" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-align="start" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 w-[var(--anchored-menu-anchor-w)] max-h-72">{rows}</div>"#
    )) else {
        return;
    };
    let mut listeners = Vec::new();
    {
        let (page, held) = (page.clone(), search.clone());
        let target: web_sys::EventTarget = panel.clone().into();
        listeners.push(on(&target, "click", move |event| {
            let row = event.target().and_then(|t| t.dyn_into::<Element>().ok());
            let row = row.and_then(|t| t.closest("[data-pick]").ok().flatten());
            let Some(at) = row.and_then(|r| r.get_attribute("data-pick")?.parse::<usize>().ok()) else { return };
            let (page, held) = (page.clone(), held.clone());
            // Out of the panel's own listener before the panel goes.
            set_timeout(move || choose(&page, &held, at), Duration::ZERO);
        }));
    }
    let closing = Rc::new(Cell::new(false));
    let held = search.clone();
    let options = Options { side: Side::Bottom, align: Align::Start, over: None, focus: false };
    let menu = menu::open(
        panel.clone().unchecked_into::<HtmlElement>(),
        anchor,
        options,
        Rc::new(move || {
            if !closing.replace(true) {
                let held = held.clone();
                set_timeout(move || close(&held), Duration::ZERO);
            }
        }),
    );
    search.borrow_mut().menu = Some((menu, panel, listeners));
}

fn choose(page: &Shared, search: &Rc<RefCell<Search>>, at: usize) {
    let Some((label, lat, lng)) = search.borrow().results.get(at).cloned() else { return };
    close(search);
    if let Some(field) = dom::find::<HtmlInputElement>(&page.borrow().root, "[data-place] input") {
        field.set_value(&label);
    }
    {
        let mut p = page.borrow_mut();
        p.place = Some(Place { label, lat, lng });
        keep(&p);
    }
    clear_button(page, search, false);
    paint(page);
}
