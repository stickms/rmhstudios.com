//! The games library in the browser (`components/steam/LibraryList.tsx`, `SteamShell.tsx`, `tilt.ts`): its search,
//! filters, folds, favourites, drawer and the tilt of a cover. The server draws every title; this shows and hides them.
//! A member's favourites are on their account, their notice is dismissed there, and their friends' days are dated here.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent, Node, PointerEvent};

use super::dom::{all, build, esc, find, set_attr, set_style};
use super::{api, listen, storage};
use crate::islands::toast;

const FOLDS: &str = "rmh-library-folds";
/// A signed-out reader's favourites, kept on this device (`hooks/useLibraryCollections.ts`).
const FAVORITES: &str = "rmh-library-favorites";

struct List {
    side: Element,
    main: Element,
    /// One per title, in Favorites, Games and Apps. A member's own collections hold copies.
    rows: Vec<Element>,
    member: bool,
    folds: RefCell<Vec<String>>,
    favorites: RefCell<Vec<String>>,
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".steam") else { return };
    drawer(&root);
    for capsule in all::<Element>(&root, ".stm-capsule") {
        tilt(capsule);
    }
    let (Some(side), Some(main)) = (find::<Element>(&root, ".stm-side"), find::<Element>(&root, ".stm-main")) else {
        return;
    };
    let member = side.has_attribute("data-member");
    if member {
        member_home(&main);
    }
    let account = || {
        let rows = all::<Element>(&side, "[data-section=favorites] li");
        rows.iter().filter_map(|row| row.get_attribute("data-id")).collect()
    };
    let list = Rc::new(List {
        rows: all(&side, "section:not([data-custom]) li[data-id]"),
        favorites: RefCell::new(if member { account() } else { storage::read_json(FAVORITES).unwrap_or_default() }),
        member,
        side,
        main,
        folds: RefCell::new(storage::read_json(FOLDS).unwrap_or_default()),
    });
    if member {
        import(&list);
    }
    menus(&list);
    let heard = list.clone();
    listen(&list.side, "input", false, move |_| heard.draw());
    let heard = list.clone();
    listen(&list.side, "change", false, move |event| {
        if target(&event).is_some_and(|input| input.matches("[type=checkbox]").unwrap_or(false)) {
            heard.draw();
            heard.address();
        }
    });
    let heard = list.clone();
    listen(&list.side, "click", false, move |event| heard.click(&event));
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
        find::<Element>(&self.side, "[data-kind][aria-pressed=true]")
            .and_then(|button| button.get_attribute("data-kind"))
            .unwrap_or_default()
    }

    fn chosen(&self, name: &str) -> Vec<String> {
        let selector = ["[data-name=", name, "] input:checked"].concat();
        all::<Element>(&self.side, &selector).iter().filter_map(|input| input.get_attribute("data-value")).collect()
    }

    fn click(self: &Rc<Self>, event: &Event) {
        if let Some(button) = above(event, "[data-kind]") {
            for other in all::<Element>(&self.side, "[data-kind]") {
                set_attr(&other, "aria-pressed", Some(if other == button { "true" } else { "false" }));
            }
            self.draw();
            self.address();
        } else if let Some(button) = above(event, ".stm-filtermenu-clear") {
            if let Ok(Some(menu)) = button.closest("details") {
                for input in all::<HtmlInputElement>(&menu, "input") {
                    input.set_checked(false);
                }
            }
            self.draw();
            self.address();
        } else if let Some(button) = above(event, ".stm-fold") {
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
        } else if let Some(button) = above(event, ".stm-fav") {
            let Some(id) = button.closest("li").ok().flatten().and_then(|li| li.get_attribute("data-id")) else {
                return;
            };
            let on = !self.favorites.borrow().contains(&id);
            self.favor(&id, on);
            let focused = document().active_element().is_some_and(|active| active == button);
            self.draw();
            // The row moved to another section, and moving it dropped the focus.
            if focused {
                let _ = button.unchecked_ref::<HtmlElement>().focus();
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

    /// Shows what the search and filters leave, each title in its section.
    fn draw(&self) {
        let needle = find::<HtmlInputElement>(&self.side, "input[type=search]")
            .map(|input| input.value().trim().to_lowercase())
            .unwrap_or_default();
        let kind = self.kind();
        let (play, access) = (self.chosen("play"), self.chosen("access"));
        let filtering = !play.is_empty() || !access.is_empty();
        let favorites = self.favorites.borrow();
        let mut sections: [Vec<(usize, &Element)>; 3] = Default::default();
        let mut matches = 0;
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
            set_attr(row, "hidden", (!shown).then_some(""));
            let favorite = favorites.contains(&get("data-id"));
            let section = if favorite {
                0
            } else if game {
                1
            } else {
                2
            };
            let order = get(if favorite { "data-at" } else { "data-i" }).parse().unwrap_or(0);
            sections[section].push((order, row));
        }
        // Their own collections hold the same titles again: shown as above, never moved.
        let custom = all::<Element>(&self.side, "section[data-custom]");
        for copy in custom.iter().flat_map(|section| all::<Element>(section, "li")) {
            let id = copy.get_attribute("data-id");
            let hidden = self.rows.iter().any(|row| row.get_attribute("data-id") == id && row.has_attribute("hidden"));
            set_attr(&copy, "hidden", hidden.then_some(""));
        }
        for row in all::<Element>(&self.side, "li[data-id]") {
            let Some(button) = find::<Element>(&row, ".stm-fav") else { continue };
            let favorite = favorites.contains(&row.get_attribute("data-id").unwrap_or_default());
            set_attr(&button, "aria-pressed", Some(if favorite { "true" } else { "false" }));
            let template = if favorite { "data-remove" } else { "data-add" };
            let title = find::<Element>(&row, "a > span:last-child").and_then(|span| span.text_content());
            let words = self.side.get_attribute(template).unwrap_or_default();
            set_attr(&button, "aria-label", Some(&words.replace("%s", &title.unwrap_or_default())));
        }
        // A search or a filter shows what it found, folded or not.
        let searching = !needle.is_empty() || filtering;
        for (name, rows) in ["favorites", "games", "apps"].into_iter().zip(&mut sections) {
            let selector = ["[data-section=", name, "]"].concat();
            let Some(section) = find::<Element>(&self.side, &selector) else { continue };
            let Some(ul) = find::<Element>(&section, "ul") else { continue };
            rows.sort_by_key(|(order, _)| *order);
            for (at, (_, row)) in rows.iter().enumerate() {
                // Only what is out of place moves, so that focus and scrolling stay.
                let there = ul.children().item(u32::try_from(at).unwrap_or(u32::MAX));
                if there.as_ref() != Some(*row) {
                    let _ = ul.insert_before(row, there.as_ref().map(AsRef::<Node>::as_ref));
                }
            }
            self.section(&section, searching);
        }
        for section in &custom {
            self.section(section, searching);
        }
        if let Some(empty) = find::<Element>(&self.side, ".stm-empty") {
            set_attr(&empty, "hidden", (matches > 0).then_some(""));
            let words = empty.get_attribute(if filtering { "data-access" } else { "data-search" });
            empty.set_text_content(words.as_deref());
        }
        if let Some(status) = find::<Element>(&self.side, "[role=status]") {
            let words = status.get_attribute("data-template").unwrap_or_default();
            let words = if filtering { words.replace("%s", &matches.to_string()) } else { String::new() };
            status.set_text_content(Some(&words));
        }
        for menu in all::<Element>(&self.side, "details") {
            badge(&menu);
        }
        for shelf in all::<Element>(&self.main, "[data-shelf]") {
            let hidden = !kind.is_empty() && shelf.get_attribute("data-shelf").as_deref() != Some(&kind);
            set_attr(&shelf, "hidden", hidden.then_some(""));
        }
        if let Some(recent) = find::<Element>(&self.main, "[data-recent]") {
            let most = recent.get_attribute("data-recent").and_then(|most| most.parse().ok()).unwrap_or(0);
            let mut shown = 0;
            for item in all::<Element>(&recent, "li") {
                let of_kind = kind.is_empty() || (kind == "game") == item.has_attribute("data-game");
                let show = of_kind && shown < most;
                shown += usize::from(show);
                set_attr(&item, "hidden", (!show).then_some(""));
            }
            set_attr(&recent, "hidden", (shown == 0).then_some(""));
        }
    }

    /// A section's count, fold and whether it is there at all.
    fn section(&self, section: &Element, searching: bool) {
        let Some(ul) = find::<Element>(section, "ul") else { return };
        let count = all::<Element>(&ul, "li:not([hidden])").len();
        set_attr(section, "hidden", (count == 0).then_some(""));
        let name = section.get_attribute("data-section").unwrap_or_default();
        let open = searching || !self.folds.borrow().contains(&name);
        set_attr(&ul, "hidden", (!open).then_some(""));
        if let Some(span) = find::<Element>(section, ".stm-fold span") {
            span.set_text_content(Some(&["(", &count.to_string(), ")"].concat()));
        }
        if let Some(button) = find::<Element>(section, ".stm-fold") {
            set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
            sign(&button, open);
        }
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
fn member_home(main: &Element) {
    let own = main.clone();
    listen(main, "click", false, move |event| {
        if above(&event, ".stm-notice button").is_none() {
            return;
        }
        if let Some(notice) = find::<Element>(&own, ".stm-notice") {
            notice.remove();
        }
        leptos::task::spawn_local(async {
            let body = json!({ "dismissNotice": true });
            let _ = api::send::<IgnoredAny>("POST", "/api/settings/playtime-privacy", &body).await;
        });
    });
    for (name, key) in [("data-has-recents", "rmh-games-has-recents"), ("data-follows", "rmh-games-follows-anyone")] {
        if let Some(value) = find::<Element>(main, &["[", name, "]"].concat()).and_then(|at| at.get_attribute(name)) {
            storage::write(key, &value);
        }
    }
    days(main);
}

/// Lists what the friends did under the day it was where the reader is (`groupEventsByDay`).
fn days(main: &Element) {
    let Some(flat) = find::<Element>(main, "[data-days]") else { return };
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
                let html = [
                    r#"<div><h3 class="stm-card-note stm-muted">"#,
                    &esc(&day),
                    r#"</h3><ul class="stm-people"></ul></div>"#,
                ]
                .concat();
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
    let badge = find::<Element>(menu, ".stm-filtermenu-count");
    let clear = find::<Element>(menu, ".stm-filtermenu-clear");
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
        let span = made("span", "stm-filtermenu-count")?;
        let summary = find::<Element>(menu, "summary")?;
        let chevron = find::<Element>(&summary, "svg");
        let _ = summary.insert_before(&span, chevron.as_ref().map(AsRef::<Node>::as_ref));
        Some(span)
    });
    if let Some(badge) = badge {
        badge.set_text_content(Some(&count.to_string()));
    }
    if clear.is_none()
        && let Some(button) = made("button", "stm-btn stm-filtermenu-clear")
        && let Some(panel) = find::<Element>(menu, ".stm-collmenu-panel")
    {
        set_attr(&button, "type", Some("button"));
        button.set_text_content(menu.get_attribute("data-clear").as_deref());
        let _ = panel.append_child(&button);
    }
}

/// A `details` does not close itself: it does on a press outside it and on Escape, which gives its button the focus.
fn menus(list: &Rc<List>) {
    let menus = all::<Element>(&list.side, "details");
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

/// The phone's menu.
fn drawer(root: &Element) {
    let (Some(button), Some(drawer)) = (find::<HtmlElement>(root, ".stm-burger"), find::<Element>(root, "#stm-drawer"))
    else {
        return;
    };
    // What the page's overflow was before the drawer locked it.
    let before: Rc<RefCell<Option<String>>> = Rc::default();
    let set = {
        let (button, drawer) = (button.clone(), drawer.clone());
        Rc::new(move |open: bool| {
            if open == before.borrow().is_some() {
                return;
            }
            let value = if open { "true" } else { "false" };
            set_attr(&button, "aria-expanded", Some(value));
            set_attr(&drawer, "data-open", Some(value));
            set_attr(&drawer, "inert", (!open).then_some(""));
            let Some(page) = document().document_element() else { return };
            if open {
                let style = page.unchecked_ref::<HtmlElement>().style();
                *before.borrow_mut() = Some(style.get_property_value("overflow").unwrap_or_default());
                set_style(&page, "overflow", Some("hidden"));
                if let Some(first) = find::<HtmlElement>(&drawer, ".stm-drawer-panel > a") {
                    let _ = first.focus();
                }
            } else {
                let old = before.borrow_mut().take().filter(|old| !old.is_empty());
                set_style(&page, "overflow", old.as_deref());
            }
        })
    };
    let toggle = set.clone();
    let expanded = button.clone();
    listen(&button, "click", false, move |_| {
        toggle(expanded.get_attribute("aria-expanded").as_deref() != Some("true"));
    });
    let close = set.clone();
    let back = button.clone();
    listen(&drawer, "click", false, move |event| {
        if above(&event, ".stm-drawer-backdrop, .stm-drawer .stm-logo").is_some() {
            close(false);
        } else if above(&event, ".stm-drawer .stm-burger").is_some() {
            close(false);
            let _ = back.focus();
        }
    });
    listen(&window(), "keydown", false, move |event| {
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape"
            && button.get_attribute("aria-expanded").as_deref() == Some("true")
        {
            set(false);
            let _ = button.focus();
        }
    });
}

/// A mouse tilts a cover and moves its glare: `steam.css` draws both from these.
fn tilt(capsule: Element) {
    const MOST: f64 = 11.0;
    let own = capsule.clone();
    listen(&capsule, "pointermove", false, move |event| {
        let pointer: &PointerEvent = event.unchecked_ref();
        let place = own.get_bounding_client_rect();
        if pointer.pointer_type() != "mouse" || place.width() == 0.0 || place.height() == 0.0 {
            return;
        }
        let x = ((f64::from(pointer.client_x()) - place.left()) / place.width()).clamp(0.0, 1.0);
        let y = ((f64::from(pointer.client_y()) - place.top()) / place.height()).clamp(0.0, 1.0);
        let fixed = |value: f64, digits, unit| {
            let number = js_sys::Number::from(value).to_fixed(digits).ok()?;
            Some(String::from(number) + unit)
        };
        let deg = |from_middle: f64| fixed(from_middle * 2.0 * MOST, 2, "deg");
        let share = |at: f64| fixed(at * 100.0, 1, "%");
        set_style(&own, "--tilt-x", deg(0.5 - y).as_deref());
        set_style(&own, "--tilt-y", deg(x - 0.5).as_deref());
        set_style(&own, "--glare-x", share(x).as_deref());
        set_style(&own, "--glare-y", share(y).as_deref());
    });
    let own = capsule.clone();
    listen(&capsule, "pointerleave", false, move |_| {
        for name in ["--tilt-x", "--tilt-y", "--glare-x", "--glare-y"] {
            set_style(&own, name, None);
        }
    });
}
