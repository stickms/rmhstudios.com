//! The games library in the browser (`components/steam/LibraryList.tsx`, `SteamShell.tsx`, `tilt.ts`): its search,
//! filters, folds, favourites, drawer and the tilt of a cover. The server draws every title; this shows and hides them.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent, Node, PointerEvent};

use super::dom::{all, find, set_attr, set_style};
use super::{listen, storage};

const FOLDS: &str = "rmh-library-folds";
/// A signed-out reader's favourites, kept on this device (`hooks/useLibraryCollections.ts`).
const FAVORITES: &str = "rmh-library-favorites";

struct List {
    side: Element,
    main: Element,
    rows: Vec<Element>,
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
    let list = Rc::new(List {
        rows: all(&side, "li[data-id]"),
        side,
        main,
        folds: RefCell::new(storage::read_json(FOLDS).unwrap_or_default()),
        favorites: RefCell::new(storage::read_json(FAVORITES).unwrap_or_default()),
    });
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

    fn click(&self, event: &Event) {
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
            {
                let mut favorites = self.favorites.borrow_mut();
                if let Some(at) = favorites.iter().position(|favorite| *favorite == id) {
                    favorites.remove(at);
                } else {
                    favorites.push(id);
                }
                storage::write_json(FAVORITES, &*favorites);
            }
            let focused = document().active_element().is_some_and(|active| active == button);
            self.draw();
            // The row moved to another section, and moving it dropped the focus.
            if focused {
                let _ = button.unchecked_ref::<HtmlElement>().focus();
            }
        }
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
            if let Some(button) = find::<Element>(row, ".stm-fav") {
                set_attr(&button, "aria-pressed", Some(if favorite { "true" } else { "false" }));
                let template = if favorite { "data-remove" } else { "data-add" };
                let title = find::<Element>(row, "a > span:last-child").and_then(|span| span.text_content());
                let words = self.side.get_attribute(template).unwrap_or_default();
                set_attr(&button, "aria-label", Some(&words.replace("%s", &title.unwrap_or_default())));
            }
        }
        // A search or a filter shows what it found, folded or not.
        let searching = !needle.is_empty() || filtering;
        let folds = self.folds.borrow();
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
            let count = rows.iter().filter(|(_, row)| !row.has_attribute("hidden")).count();
            set_attr(&section, "hidden", (count == 0).then_some(""));
            let open = searching || !folds.iter().any(|fold| fold == name);
            set_attr(&ul, "hidden", (!open).then_some(""));
            if let Some(span) = find::<Element>(&section, ".stm-fold span") {
                span.set_text_content(Some(&["(", &count.to_string(), ")"].concat()));
            }
            if let Some(button) = find::<Element>(&section, ".stm-fold") {
                set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
                sign(&button, open);
            }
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
