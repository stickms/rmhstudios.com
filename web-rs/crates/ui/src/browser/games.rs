//! The games page in the browser: its search, filters, folds and favourites (`components/steam/LibraryList.tsx`), and
//! the stage, which takes the title of the poster pointed at or focused. The server draws every title; this shows and hides them. A member's favourites are on their account, their
//! notice is dismissed there, and their friends' days are dated here.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Element, Event, HtmlElement, HtmlImageElement, HtmlInputElement, IntersectionObserver, IntersectionObserverEntry,
    IntersectionObserverInit, KeyboardEvent, Node, PointerEvent,
};

use super::dom::{all, build, esc, find, set_attr, set_style};
use super::motion::motion_still;
use super::{api, listen, storage};
use crate::calc::marquee;
use crate::islands::toast;

const FOLDS: &str = "rmh-library-folds";
/// A signed-out reader's favourites, kept on this device (`hooks/useLibraryCollections.ts`).
const FAVORITES: &str = "rmh-library-favorites";

struct List {
    root: Element,
    /// One per title, in Games and Apps. Favorites, the recent ones and a member's own collections hold copies.
    rows: Vec<Element>,
    member: bool,
    folds: RefCell<Vec<String>>,
    favorites: RefCell<Vec<String>>,
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".mq-page") else { return };
    let Some(hall) = find::<Element>(&root, ".mq-hall") else { return };
    marquee(&root);
    let member = hall.has_attribute("data-member");
    if member {
        member_home(&root, &hall);
    }
    let account = || {
        let rows = all::<Element>(&root, "[data-section=favorites] li");
        rows.iter().filter_map(|row| row.get_attribute("data-id")).collect()
    };
    let list = Rc::new(List {
        rows: all(&root, "[data-section=games] li, [data-section=apps] li"),
        favorites: RefCell::new(if member { account() } else { storage::read_json(FAVORITES).unwrap_or_default() }),
        member,
        folds: RefCell::new(storage::read_json(FOLDS).unwrap_or_default()),
        root,
    });
    if member {
        import(&list);
    }
    menus(&list);
    let heard = list.clone();
    listen(&list.root, "input", false, move |_| heard.draw());
    let heard = list.clone();
    listen(&list.root, "change", false, move |event| {
        if target(&event).is_some_and(|input| input.matches("[type=checkbox]").unwrap_or(false)) {
            heard.draw();
            heard.address();
        }
    });
    let heard = list.clone();
    listen(&list.root, "click", false, move |event| heard.click(&event));
    list.draw();
}

fn target(event: &Event) -> Option<Element> {
    event.target().and_then(|t| t.dyn_into::<Element>().ok())
}

/// `element` or the nearest above it that matches.
fn above(event: &Event, selector: &str) -> Option<Element> {
    target(event)?.closest(selector).ok().flatten()
}

impl List {
    fn kind(&self) -> String {
        find::<Element>(&self.root, "[data-kind][aria-pressed=true]")
            .and_then(|button| button.get_attribute("data-kind"))
            .unwrap_or_default()
    }

    fn chosen(&self, name: &str) -> Vec<String> {
        let selector = ["[data-name=", name, "] input:checked"].concat();
        all::<Element>(&self.root, &selector).iter().filter_map(|input| input.get_attribute("data-value")).collect()
    }

    fn click(self: &Rc<Self>, event: &Event) {
        if let Some(button) = above(event, "[data-kind]") {
            for other in all::<Element>(&self.root, "[data-kind]") {
                set_attr(&other, "aria-pressed", Some(if other == button { "true" } else { "false" }));
            }
            self.draw();
            self.address();
        } else if let Some(button) = above(event, ".mq-clear") {
            if let Ok(Some(menu)) = button.closest("details.mq-menu") {
                for input in all::<HtmlInputElement>(&menu, "input") {
                    input.set_checked(false);
                }
            }
            self.draw();
            self.address();
        } else if let Some(button) = above(event, ".mq-fold") {
            let Some(key) = button.closest("section").ok().flatten().and_then(|s| s.get_attribute("data-section"))
            else {
                return;
            };
            {
                let mut folds = self.folds.borrow_mut();
                if let Some(at) = folds.iter().position(|fold| *fold == key) {
                    folds.remove(at);
                } else {
                    folds.push(key);
                }
                storage::write_json(FOLDS, &*folds);
            }
            self.draw();
        } else if let Some(button) = above(event, ".mq-fav") {
            let Some(id) = button.closest("li").ok().flatten().and_then(|li| li.get_attribute("data-id")) else {
                return;
            };
            let on = !self.favorites.borrow().contains(&id);
            self.favor(&id, on);
            let focused = document().active_element().is_some_and(|active| active == button);
            self.draw();
            // A copy in Favorites that goes takes the focus with it: its title's own star gets it.
            if focused && !button.is_connected() {
                let own = self.rows.iter().find(|row| row.get_attribute("data-id").as_deref() == Some(&id));
                if let Some(star) = own.and_then(|row| find::<HtmlElement>(row, ".mq-fav")) {
                    let _ = star.focus();
                }
            }
            if self.member {
                self.save(id, on);
            } else {
                storage::write_json(FAVORITES, &*self.favorites.borrow());
            }
        }
    }

    fn favor(&self, id: &str, on: bool) {
        let mut favorites = self.favorites.borrow_mut();
        favorites.retain(|favorite| favorite != id);
        if on {
            favorites.push(id.to_owned());
        }
    }

    /// Tells the account. A refusal puts the star back.
    fn save(self: &Rc<Self>, id: String, on: bool) {
        let list = self.clone();
        leptos::task::spawn_local(async move {
            let body = json!({ "collection": "favorites", "gameId": id, "on": on });
            if api::send::<IgnoredAny>("POST", "/api/games/collections/item", &body).await.is_err() {
                list.favor(&id, !on);
                list.draw();
                toast::error("Could not update your collections.");
            }
        });
    }

    /// Shows what the search and filters leave, each title where it belongs.
    fn draw(&self) {
        let needle = find::<HtmlInputElement>(&self.root, "input[type=search]")
            .map(|input| input.value().trim().to_lowercase())
            .unwrap_or_default();
        let kind = self.kind();
        let (play, access) = (self.chosen("play"), self.chosen("access"));
        let filtering = !play.is_empty() || !access.is_empty();
        let mut matches = 0;
        let mut left_out = Vec::new();
        for row in &self.rows {
            let get = |name| row.get_attribute(name).unwrap_or_default();
            let game = row.has_attribute("data-game");
            let has = |wanted: &[String], name| {
                let met = get(name);
                wanted.iter().all(|option| met.split(' ').any(|one| one == option))
            };
            let shown = (kind.is_empty() || (kind == "game") == game)
                && has(&play, "data-play")
                && has(&access, "data-access")
                && (needle.is_empty() || get("data-words").split('\n').any(|word| word.contains(&needle)));
            matches += usize::from(shown);
            if !shown {
                left_out.push(get("data-id"));
            }
            set_attr(row, "hidden", (!shown).then_some(""));
        }
        self.keep();
        // The copies show as their titles do.
        for section in all::<Element>(&self.root, "[data-section]") {
            let name = section.get_attribute("data-section").unwrap_or_default();
            if name == "games" || name == "apps" {
                continue;
            }
            let mut left = section.get_attribute("data-most").and_then(|most| most.parse().ok()).unwrap_or(usize::MAX);
            for copy in all::<Element>(&section, "li") {
                let show = left > 0 && !left_out.contains(&copy.get_attribute("data-id").unwrap_or_default());
                left -= usize::from(show);
                set_attr(&copy, "hidden", (!show).then_some(""));
            }
        }
        let favorites = self.favorites.borrow();
        for row in all::<Element>(&self.root, "li[data-id]") {
            let Some(button) = find::<Element>(&row, ".mq-fav") else { continue };
            let favorite = favorites.contains(&row.get_attribute("data-id").unwrap_or_default());
            set_attr(&button, "aria-pressed", Some(if favorite { "true" } else { "false" }));
            let template = if favorite { "data-remove" } else { "data-add" };
            let title = find::<Element>(&row, ".mq-name").and_then(|name| name.text_content());
            let words = find::<Element>(&self.root, ".mq-hall").and_then(|hall| hall.get_attribute(template));
            let label = words.unwrap_or_default().replace("%s", &title.unwrap_or_default());
            set_attr(&button, "aria-label", Some(&label));
        }
        // A search or a filter shows what it found, folded or not.
        let searching = !needle.is_empty() || filtering;
        for section in all::<Element>(&self.root, "[data-section]") {
            self.section(&section, searching);
        }
        if let Some(empty) = find::<Element>(&self.root, ".mq-empty") {
            set_attr(&empty, "hidden", (matches > 0).then_some(""));
            let words = empty.get_attribute(if filtering { "data-access" } else { "data-search" });
            empty.set_text_content(words.as_deref());
        }
        if let Some(status) = find::<Element>(&self.root, "[role=status].mq-count") {
            let words = status.get_attribute("data-template").unwrap_or_default();
            let words = if filtering { words.replace("%s", &matches.to_string()) } else { String::new() };
            status.set_text_content(Some(&words));
        }
        for menu in all::<Element>(&self.root, "details.mq-menu") {
            badge(&menu);
        }
    }

    /// Favorites holds a copy of each title kept, in the catalog's order. Only what changed is touched, so that focus
    /// stays where it is.
    fn keep(&self) {
        let Some(ul) = find::<Element>(&self.root, "[data-section=favorites] ul") else { return };
        let favorites = self.favorites.borrow();
        let id = |row: &Element| row.get_attribute("data-id").unwrap_or_default();
        let at = |row: &Element| row.get_attribute("data-at").and_then(|at| at.parse::<usize>().ok()).unwrap_or(0);
        for copy in all::<Element>(&ul, "li") {
            if !favorites.contains(&id(&copy)) {
                copy.remove();
            }
        }
        let mut wanted: Vec<&Element> = self.rows.iter().filter(|row| favorites.contains(&id(row))).collect();
        wanted.sort_by_key(|row| at(row));
        for (place, row) in wanted.into_iter().enumerate() {
            let there = ul.children().item(u32::try_from(place).unwrap_or(u32::MAX));
            if there.as_ref().is_some_and(|there| id(there) == id(row)) {
                continue;
            }
            let Ok(copy) = row.clone_node_with_deep(true) else { continue };
            set_attr(copy.unchecked_ref(), "data-on", None);
            let _ = ul.insert_before(&copy, there.as_ref().map(AsRef::<Node>::as_ref));
        }
    }

    /// A section's count, fold and whether it is there at all.
    fn section(&self, section: &Element, searching: bool) {
        let Some(ul) = find::<Element>(section, "ul") else { return };
        let count = all::<Element>(&ul, "li:not([hidden])").len();
        set_attr(section, "hidden", (count == 0).then_some(""));
        let Some(button) = find::<Element>(section, ".mq-fold") else { return };
        let name = section.get_attribute("data-section").unwrap_or_default();
        let open = searching || !self.folds.borrow().contains(&name);
        set_attr(&ul, "hidden", (!open).then_some(""));
        if let Some(span) = find::<Element>(&button, "span") {
            span.set_text_content(Some(&["(", &count.to_string(), ")"].concat()));
        }
        set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
        sign(&button, open);
    }

    /// The filters go into the address, so that it can be shared and reloaded.
    fn address(&self) {
        let location = window().location();
        let (Ok(path), Ok(history)) = (location.pathname(), window().history()) else { return };
        let mut query = Vec::new();
        let kind = self.kind();
        if !kind.is_empty() {
            query.push(["kind=", &kind].concat());
        }
        for name in ["play", "access"] {
            let chosen = self.chosen(name);
            if !chosen.is_empty() {
                query.push([name, "=", &chosen.join("%2C")].concat());
            }
        }
        let url = if query.is_empty() { path } else { [&path, "?", &query.join("&")].concat() };
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&url));
    }
}

/// Favourites a member had kept in this browser move to their account, once.
fn import(list: &Rc<List>) {
    let ids: Vec<String> = storage::read_json(FAVORITES).unwrap_or_default();
    if ids.is_empty() {
        return;
    }
    let list = list.clone();
    leptos::task::spawn_local(async move {
        if api::send::<IgnoredAny>("POST", "/api/games/collections/import", &json!({ "ids": ids })).await.is_ok() {
            // The import is idempotent, so a failed removal only repeats it.
            storage::remove(FAVORITES);
            for id in &ids {
                list.favor(id, true);
            }
            list.draw();
        }
    });
}

/// The home page's parts that are a member's: the notice, the friends' days, and what the next visit should expect.
fn member_home(root: &Element, hall: &Element) {
    let own = root.clone();
    listen(root, "click", false, move |event| {
        if above(&event, ".mq-notice button").is_none() {
            return;
        }
        if let Some(notice) = find::<Element>(&own, ".mq-notice") {
            notice.remove();
        }
        leptos::task::spawn_local(async {
            let body = json!({ "dismissNotice": true });
            let _ = api::send::<IgnoredAny>("POST", "/api/settings/playtime-privacy", &body).await;
        });
    });
    for (name, key) in [("data-has-recents", "rmh-games-has-recents"), ("data-follows", "rmh-games-follows-anyone")] {
        if let Some(value) = hall.get_attribute(name) {
            storage::write(key, &value);
        }
    }
    days(root);
}

/// Lists what the friends did under the day it was where the reader is (`groupEventsByDay`).
fn days(root: &Element) {
    let Some(flat) = find::<Element>(root, "[data-days]") else { return };
    let Some(holder) = flat.parent_element() else { return };
    let lang = document().document_element().and_then(|page| page.get_attribute("lang")).unwrap_or_default();
    let options = js_sys::Object::new();
    for (key, value) in [("dateStyle", "full"), ("timeZone", "UTC")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::of1(&lang.into()), &options).format();
    let mut lists: Vec<(String, Element)> = Vec::new();
    for item in all::<Element>(&flat, "li") {
        let at = js_sys::Date::new(&item.get_attribute("data-at").unwrap_or_default().into());
        if at.get_time().is_nan() {
            continue;
        }
        // Noon UTC of the reader's day, so that the formatter's zone cannot move it.
        let noon = js_sys::Date::new_0();
        noon.set_utc_full_year_with_month_date(at.get_full_year(), at.get_month() as i32, at.get_date() as i32);
        noon.set_utc_hours(12);
        let day = format.call1(&JsValue::NULL, &noon).ok().and_then(|day| day.as_string()).unwrap_or_default();
        let list = match lists.iter().position(|(there, _)| *there == day) {
            Some(at) => lists[at].1.clone(),
            None => {
                let html =
                    [r#"<div><h3 class="mq-note">"#, &esc(&day), r#"</h3><ul class="mq-people"></ul></div>"#].concat();
                let Some(made) = build(&html) else { continue };
                let _ = holder.append_child(&made);
                let Some(list) = find::<Element>(&made, "ul") else { continue };
                lists.push((day, list.clone()));
                list
            }
        };
        let _ = list.append_child(&item);
    }
    flat.remove();
}

/// The fold's minus, or its plus: the same line with an upright through it.
fn sign(button: &Element, open: bool) {
    let Some(svg) = find::<Element>(button, "svg") else { return };
    let upright = find::<Element>(&svg, "[d='M12 5v14']");
    match (open, upright) {
        (true, Some(path)) => path.remove(),
        (false, None) => {
            if let Ok(path) = document().create_element_ns(Some("http://www.w3.org/2000/svg"), "path") {
                set_attr(&path, "d", Some("M12 5v14"));
                let _ = svg.append_child(&path);
            }
        }
        _ => return,
    }
    set_attr(&svg, "class", Some(if open { "lucide lucide-minus" } else { "lucide lucide-plus" }));
}

/// A filter button's count of what is ticked, and the button that unticks them.
fn badge(menu: &Element) {
    let count = all::<Element>(menu, "input:checked").len();
    set_attr(menu, "data-active", (count > 0).then_some("true"));
    let badge = find::<Element>(menu, ".mq-menu-count");
    let clear = find::<Element>(menu, ".mq-clear");
    if count == 0 {
        for gone in badge.into_iter().chain(clear) {
            gone.remove();
        }
        return;
    }
    let made = |tag: &str, class: &str| {
        let element = document().create_element(tag).ok()?;
        set_attr(&element, "class", Some(class));
        Some(element)
    };
    let badge = badge.or_else(|| {
        let span = made("span", "mq-menu-count")?;
        let summary = find::<Element>(menu, "summary")?;
        let chevron = find::<Element>(&summary, "svg");
        let _ = summary.insert_before(&span, chevron.as_ref().map(AsRef::<Node>::as_ref));
        Some(span)
    });
    if let Some(badge) = badge {
        badge.set_text_content(Some(&count.to_string()));
    }
    if clear.is_none()
        && let Some(button) = made("button", "mq-clear")
        && let Some(panel) = find::<Element>(menu, ".mq-panel")
    {
        set_attr(&button, "type", Some("button"));
        button.set_text_content(menu.get_attribute("data-clear").as_deref());
        let _ = panel.append_child(&button);
    }
}

/// A `details` does not close itself: it does on a press outside it and on Escape, which gives its button the focus.
fn menus(list: &Rc<List>) {
    let menus = all::<Element>(&list.root, "details.mq-menu");
    for menu in &menus {
        let own = menu.clone();
        listen(menu, "keydown", false, move |event| {
            if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" && own.has_attribute("open") {
                set_attr(&own, "open", None);
                if let Some(summary) = find::<HtmlElement>(&own, "summary") {
                    let _ = summary.focus();
                }
            }
        });
    }
    listen(&document(), "pointerdown", false, move |event| {
        let pressed = event.target().and_then(|t| t.dyn_into::<Node>().ok());
        for menu in &menus {
            if menu.has_attribute("open") && !menu.contains(pressed.as_ref()) {
                set_attr(menu, "open", None);
            }
        }
    });
}

/// What the marquee announces, and the poster whose light is on.
struct Marquee {
    root: Element,
    canopy: Element,
    lit: RefCell<Option<Element>>,
    /// The name on the board.
    on: RefCell<String>,
    /// Rises with every change: a waiting one that is out of date does nothing.
    turn: Cell<u32>,
    /// The last turn whose words are on the stage.
    applied: Cell<u32>,
}

impl Marquee {
    /// After `wait`, unless the reader has moved on by then. A pointer crossing a poster changes nothing.
    fn ask(self: &Rc<Self>, poster: Element, wait: u64) {
        let turn = self.turn.get().wrapping_add(1);
        self.turn.set(turn);
        if wait == 0 {
            return self.show(&poster);
        }
        let own = self.clone();
        set_timeout(
            move || {
                if own.turn.get() == turn {
                    own.show(&poster);
                }
            },
            Duration::from_millis(wait),
        );
    }

    fn show(self: &Rc<Self>, poster: &Element) {
        if let Some(before) = self.lit.borrow_mut().replace(poster.clone()) {
            set_attr(&before, "data-on", None);
        }
        set_attr(poster, "data-on", Some(""));
        let Some(name) = find::<Element>(poster, ".mq-name").and_then(|name| name.text_content()) else { return };
        if *self.on.borrow() == name {
            return;
        }
        *self.on.borrow_mut() = name.clone();
        let get = |attr| poster.get_attribute(attr).unwrap_or_default();
        let art = marquee::key_art(&get("data-art"), &get("data-widths"));
        let Some(arts) = find::<Element>(&self.canopy, ".mq-arts") else { return };
        let _ = arts.insert_adjacent_html("beforeend", &[r#"<span class="mq-art">"#, &art, "</span>"].concat());
        let Some(layer) = arts.last_element_child() else { return };
        let turn = self.turn.get();
        // The old picture stays until the new one is ready to be painted, and so does the rest of the stage, unless the
        // picture is slow: then the words go first.
        let decoded = find::<HtmlImageElement>(&layer, "img").map(|img| img.decode());
        let (own, at) = (self.clone(), poster.clone());
        set_timeout(move || own.apply(&at, turn), Duration::from_millis(250));
        let (own, at) = (self.clone(), poster.clone());
        leptos::task::spawn_local(async move {
            if let Some(decoded) = decoded {
                let _ = JsFuture::from(decoded).await;
            }
            if own.turn.get() != turn {
                return layer.remove();
            }
            own.apply(&at, turn);
            let _ = layer.class_list().add_1("mq-on");
            set_timeout(
                move || {
                    while let Some(older) = layer.previous_element_sibling() {
                        older.remove();
                    }
                },
                Duration::from_millis(300),
            );
        });
    }

    /// Puts a title's words, colour and letters on the stage, once.
    fn apply(&self, poster: &Element, turn: u32) {
        if self.turn.get() != turn || self.applied.replace(turn) == turn {
            return;
        }
        let name = self.on.borrow().clone();
        let get = |attr| poster.get_attribute(attr).unwrap_or_default();
        let canopy = &self.canopy;
        set_style(&self.root, "--h", Some(&get("data-h")));
        let text = |root: &Element, selector, words: &str| {
            if let Some(element) = find::<Element>(root, selector) {
                element.set_text_content(Some(words));
            }
        };
        text(canopy, ".mq-facts b", &name);
        text(canopy, ".mq-facts span", &get("data-facts"));
        text(canopy, ".mq-about", &get("data-about"));
        text(&self.root, ".mq-slim-name", &name);
        let (said, word) = if poster.has_attribute("data-get") {
            ("data-get", "data-get-word")
        } else if poster.has_attribute("data-game") {
            ("data-play", "data-play-word")
        } else {
            ("data-open", "data-open-word")
        };
        let own = |attr| canopy.get_attribute(attr).unwrap_or_default();
        let said = own(said).replace("%s", &name);
        for link in all::<Element>(&self.root, ".mq-go") {
            link.set_text_content(Some(&own(word)));
            set_attr(&link, "aria-label", Some(&said));
            set_attr(&link, "href", Some(&get("data-href")));
        }
        // Moved to where it already is, the lamp lights again.
        if let Some(lamp) = find::<Element>(canopy, ".mq-lamp") {
            let _ = canopy.append_child(&lamp);
        }
        self.letters(&name);
    }

    /// The old letters are lifted off while the new ones are slid on, both laid over the board, so nothing moves around.
    fn letters(&self, name: &str) {
        let Some(board) = find::<Element>(&self.canopy, ".mq-board") else { return };
        let still = motion_still();
        for old in all::<Element>(&board, ".mq-set") {
            if still || old.class_list().contains("mq-off") {
                old.remove();
            } else {
                let _ = old.class_list().add_1("mq-off");
                set_timeout(move || old.remove(), Duration::from_millis(180));
            }
        }
        let _ = board.insert_adjacent_html("beforeend", &marquee::letters(name));
    }
}

fn marquee(root: &Element) {
    let Some(canopy) = find::<Element>(root, ".mq-canopy") else { return };
    let lit = find::<Element>(root, ".mq-poster[data-on]");
    let on = find::<Element>(&canopy, ".mq-facts b").and_then(|name| name.text_content()).unwrap_or_default();
    let marquee = Rc::new(Marquee {
        root: root.clone(),
        canopy,
        lit: RefCell::new(lit),
        on: RefCell::new(on),
        turn: Cell::new(0),
        applied: Cell::new(0),
    });
    slim(root, &marquee.canopy);
    let poster = |event: &Event| above(event, ".mq-poster");
    // The poster the pointer last asked for. A movement asks, not a page that scrolls under a still pointer.
    let pointed: Rc<RefCell<Option<Element>>> = Rc::default();
    let (own, last) = (marquee.clone(), pointed.clone());
    listen(root, "pointermove", false, move |event| {
        if event.unchecked_ref::<PointerEvent>().pointer_type() == "mouse"
            && let Some(poster) = poster(&event)
            && last.borrow().as_ref() != Some(&poster)
        {
            *last.borrow_mut() = Some(poster.clone());
            own.ask(poster, 90);
        }
    });
    listen(root, "focusin", false, move |event| {
        if let Some(poster) = poster(&event) {
            pointed.borrow_mut().take();
            marquee.ask(poster, 0);
        }
    });
}

/// Once the stage has scrolled away its slim bar comes down.
fn slim(root: &Element, canopy: &Element) {
    let Some(bar) = find::<Element>(root, ".mq-slim") else { return };
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, _: IntersectionObserver| {
            let Ok(entry) = entries.get(0).dyn_into::<IntersectionObserverEntry>() else { return };
            let away = !entry.is_intersecting() && entry.bounding_client_rect().top() < 0.0;
            set_attr(&bar, "data-away", away.then_some(""));
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin("-72px 0px 0px 0px");
    if let Ok(observer) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) {
        observer.observe(canopy);
    }
}
