//! The margin's sections (`components/shell/MarginLists.tsx`, `MarginToday.tsx`): the rows take the place
//! of the room the server drew, once the page is idle and only where the margin is displayed (1280px). Asked for again
//! when what they say has aged (5 minutes) and the reader is back, and after a follow.

use std::cell::{Cell, RefCell};

use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{BroadcastChannel, Element, HtmlElement, HtmlTemplateElement, MessageEvent};

use super::motion::media;
use super::{api, field, listen, member, page_locale, storage, visible, when_idle};
use crate::avatar::UserAvatar;
use crate::calc::margin::{Row, SECTIONS, counts, lists, tasks, title, words};
use crate::i18n::use_t;

const WIDE: &str = "(min-width: 1280px)";
const STALE_MS: f64 = 300_000.0;
/// What this device last saw, for the pre-paint script of the next page.
const KEY: &str = "rmh-margin-lists";
const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3";

/// A section on the page: its element, its list, and the rows in it.
struct Drawn {
    section: Element,
    list: Element,
    rows: Vec<(Row, Element)>,
}

thread_local! {
    static DRAWN: RefCell<[Option<Drawn>; 6]> = RefCell::default();
    /// The room still held for Today, and for the other five.
    static ROOM: RefCell<[Option<Element>; 2]> = RefCell::default();
    static DAY: RefCell<Option<Value>> = const { RefCell::new(None) };
    static RISK_HIDDEN: Cell<bool> = const { Cell::new(false) };
    static ASKED: Cell<[f64; 2]> = const { Cell::new([0.0; 2]) };
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

pub fn attach() {
    let Ok(Some(wide)) = window().match_media(WIDE) else { return };
    if wide.matches() {
        show();
    } else {
        let changed = Closure::<dyn FnMut()>::new(|| {
            if media(WIDE) {
                show();
            }
        });
        wide.set_onchange(Some(changed.into_js_value().unchecked_ref()));
    }
}

fn find(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

fn show() {
    if STARTED.replace(true) {
        return;
    }
    // The room splits in two, as the two requests land apart.
    let Some(room) = find(".site-margin__notes > .site-margin__reserve") else { return };
    let Ok(today) = room.clone_node() else { return };
    let today: Element = today.unchecked_into();
    if let Some(first) = room.first_element_child() {
        let _ = today.append_child(&first);
    }
    if room.before_with_node_1(&today).is_err() {
        return;
    }
    ROOM.with_borrow_mut(|r| *r = [Some(today), Some(room)]);
    when_idle(begin);
}

fn leave_room(at: usize) {
    if let Some(room) = ROOM.with_borrow_mut(|r| r[at].take()) {
        room.remove();
    }
}

fn begin() {
    if member().is_some() {
        risk();
        day();
    } else {
        // A signed-out reader has no Today.
        remember(&[Some(0), None, None, None, None, None]);
        leave_room(0);
    }
    explore();
    let aged = |at: usize| (at != 0 || member().is_some()) && js_sys::Date::now() - ASKED.get()[at] >= STALE_MS;
    // The listeners last as long as the page.
    let _ = window_event_listener_untyped("visibilitychange", move |_| {
        if visible() && aged(0) {
            day();
        }
    });
    let _ = window_event_listener_untyped("online", move |_| {
        if aged(0) {
            day();
        }
        if aged(1) {
            explore();
        }
    });
}

fn answered(at: usize) {
    let mut asked = ASKED.get();
    asked[at] = js_sys::Date::now();
    ASKED.set(asked);
}

fn day() {
    leptos::task::spawn_local(async {
        match api::get::<Value>("/api/today").await {
            Ok(day) => {
                answered(0);
                DAY.set(Some(day));
                draw_day();
            }
            // What was there stays; with nothing there, the room goes.
            Err(_) => leave_room(0),
        }
    });
}

fn draw_day() {
    let Some(rows) = DAY.with_borrow(|day| day.as_ref().map(|day| tasks(words(), day, RISK_HIDDEN.get(), number)))
    else {
        return;
    };
    remember(&[Some(rows.len()), None, None, None, None, None]);
    draw(0, rows);
    leave_room(0);
}

fn explore() {
    leptos::task::spawn_local(async {
        match api::get::<Value>("/api/explore").await {
            Ok(data) => {
                answered(1);
                let lists = lists(words(), &data, number);
                let mut counted = [None; 6];
                for (at, rows) in lists.iter().enumerate() {
                    counted[at + 1] = Some(rows.len());
                }
                remember(&counted);
                for (at, rows) in lists.into_iter().enumerate() {
                    draw(at + 1, rows);
                }
                leave_room(1);
            }
            Err(_) => leave_room(1),
        }
    });
}

/// Whether the coin wheel is hidden from them, and hearing another tab change it.
fn risk() {
    fn hidden(is: bool) {
        if RISK_HIDDEN.replace(is) != is {
            draw_day();
        }
    }
    leptos::task::spawn_local(async {
        if let Ok(said) = api::get::<Value>("/api/settings/play-limits/surfaces").await {
            hidden(said.get("hidden").and_then(Value::as_bool) == Some(true));
        }
    });
    let Ok(channel) = BroadcastChannel::new("rmh-play-limits") else { return };
    let heard = Closure::<dyn FnMut(MessageEvent)>::new(|event: MessageEvent| {
        if let Some(is) = field(&event.data(), "hidden").as_bool() {
            hidden(is);
        }
    });
    channel.set_onmessage(Some(heard.into_js_value().unchecked_ref()));
}

/// Keeps each section's row count, for this page and the next.
fn remember(rows: &[Option<usize>; 6]) {
    let next = counts(&storage::read(KEY).unwrap_or_default(), rows);
    if let Some(html) = document().document_element() {
        let style = html.unchecked_into::<HtmlElement>().style();
        for ((id, most), rows) in SECTIONS.iter().zip(rows) {
            if let Some(rows) = rows {
                let _ = style.set_property(&["--margin-", id].concat(), &(*rows.min(most)).to_string());
            }
        }
    }
    storage::write(KEY, &next);
}

pub(super) fn number(n: usize, short: bool) -> String {
    let options = js_sys::Object::new();
    if short {
        let _ = js_sys::Reflect::set(&options, &"notation".into(), &"compact".into());
        let _ = js_sys::Reflect::set(&options, &"maximumFractionDigits".into(), &1.into());
    }
    let format = js_sys::Intl::NumberFormat::new(&js_sys::Array::of1(&page_locale().code.into()), &options);
    let said = format.format().call1(&format, &(n as u32).into());
    said.ok().and_then(|s| s.as_string()).unwrap_or_else(|| n.to_string())
}

fn element(tag: &str, class: &str) -> Element {
    let element = document().create_element(tag).expect("a tag name");
    if !class.is_empty() {
        let _ = element.set_attribute("class", class);
    }
    element
}

fn set(element: &Element, name: &str, value: &str) {
    let _ = element.set_attribute(name, value);
}

/// Adds `<tag class>words</tag>` to `parent`.
fn add(parent: &Element, tag: &str, class: &str, words: &str) -> Element {
    let child = element(tag, class);
    if !words.is_empty() {
        child.set_text_content(Some(words));
    }
    let _ = parent.append_child(&child);
    child
}

fn icon(parent: &Element, name: &str) {
    let template = document().get_element_by_id("margin-icons").and_then(|t| t.dyn_into::<HtmlTemplateElement>().ok());
    let icon = template.and_then(|t| t.content().query_selector(name).ok().flatten());
    if let Some(icon) = icon.and_then(|i| i.clone_node_with_deep(true).ok()) {
        let _ = parent.append_child(&icon);
    }
}

/// A new section, its title leading to the page it is a sample of if there is one.
fn section(at: usize) -> Drawn {
    let section = element("section", "site-margin__group");
    let head = add(&section, "h2", "site-margin__head", "");
    let name = title(words(), at);
    // The library has an address in each language; this one is the page's.
    let library = find(".site-margin__foot-link")
        .and_then(|link| link.get_attribute("href"))
        .and_then(|href| href.strip_suffix("/tools").map(|language| [language, "/library"].concat()));
    let to = match at {
        0 => Some("/progress?tab=today".to_owned()),
        4 => Some("/communities".to_owned()),
        5 => Some(library.unwrap_or_else(|| "/library".to_owned())),
        _ => None,
    };
    match to {
        Some(to) => {
            let link = add(&head, "a", "site-margin__head-link", name);
            set(&link, "href", &to);
            icon(&link, ".lucide-chevron-right");
        }
        None => head.set_text_content(Some(name)),
    }
    // It fades in: the reader saw its room first.
    let list = add(&section, "ul", "arrive", "");
    Drawn { section, list, rows: Vec::new() }
}

/// Puts `rows` in section `at`, keeping the elements of the rows it already has, so that focus stays where it is.
fn draw(at: usize, rows: Vec<Row>) {
    let Some(notes) = find(".site-margin__notes") else { return };
    DRAWN.with_borrow_mut(|all| {
        if rows.is_empty() && at != 0 {
            if let Some(gone) = all[at].take() {
                gone.section.remove();
            }
            return;
        }
        if all[at].is_none() {
            let drawn = section(at);
            // Before the first section that comes after it, or the room still held for those.
            let next = all[at + 1..].iter().flatten().map(|d| d.section.clone()).next();
            let next = next.or_else(|| (at == 0).then(|| ROOM.with_borrow(|r| r[1].clone())).flatten());
            let _ = notes.insert_before(&drawn.section, next.as_deref());
            all[at] = Some(drawn);
        }
        let Some(drawn) = &mut all[at] else { return };
        let mut old = std::mem::take(&mut drawn.rows);
        for row in rows {
            let item = match old.iter().position(|(was, _)| *was == row) {
                Some(found) => old.swap_remove(found).1,
                None => {
                    let item = element("li", "");
                    fill(&item, at, &row);
                    item
                }
            };
            drawn.rows.push((row, item));
        }
        for (_, gone) in old {
            gone.remove();
        }
        for (place, (_, item)) in drawn.rows.iter().enumerate() {
            let there = drawn.list.children().item(place as u32);
            if there.as_ref() != Some(item) {
                let _ = drawn.list.insert_before(item, there.as_deref());
            }
        }
    });
}

/// A link that is a row, `tall` when it has two lines.
fn link(item: &Element, href: &str, tall: bool) -> Element {
    let link = add(item, "a", "site-margin__row", "");
    set(&link, "href", href);
    if tall {
        set(&link, "data-tall", "");
    }
    link
}

fn fill(item: &Element, at: usize, row: &[String]) {
    match (at, row) {
        (0, [href, done, label, meta]) => {
            let a = link(item, href, false);
            let done = !done.is_empty();
            if done {
                set(&a, "data-done", "true");
            }
            icon(&a, if done { ".lucide-circle-check" } else { ".lucide-circle" });
            add(&a, "span", "site-margin__row-title", label);
            // Said, so that the state is never colour alone.
            if done {
                add(&a, "span", "sr-only", words().s("margin-today-done", "Done"));
            }
            if !meta.is_empty() {
                add(&a, "bdi", "site-margin__row-meta", meta);
            }
        }
        (1, [tag, posts]) => {
            let a = link(item, &["/tag/", tag].concat(), false);
            // Isolated: a tag keeps its own direction, "#photography" in Arabic, not "photography#".
            add(&a, "bdi", "site-margin__row-title", &["#", tag].concat());
            add(&a, "span", "site-margin__row-meta", posts);
        }
        (2, [href, said, by]) => {
            let a = link(item, href, true);
            let text = add(&a, "span", "site-margin__row-text", "");
            add(&text, "bdi", "site-margin__row-title", said);
            add(&text, "bdi", "site-margin__row-meta", by);
        }
        (3, [id, href, image, name, why, meta]) => {
            let row = add(item, "div", "site-margin__row site-margin__person", "");
            set(&row, "data-tall", "");
            let a = add(&row, "a", "site-margin__person-link", "");
            set(&a, "href", href);
            if !why.is_empty() {
                set(&a, "title", why);
            }
            let (src, name_) = ((!image.is_empty()).then(|| image.clone()), name.clone());
            leptos::mount::mount_to(a.clone().unchecked_into(), move || {
                view! { <UserAvatar src=src alt="" size=32 fallback_name=name_ initials=true /> }
            })
            .forget();
            let text = add(&a, "span", "site-margin__row-text", "");
            // Isolated, so that a Latin name keeps its own order in Arabic.
            add(&text, "bdi", "site-margin__row-title", name);
            if !meta.is_empty() {
                add(&text, "bdi", "site-margin__row-meta", meta);
            }
            follow(&row, id.clone());
        }
        (4, [href, mark, name, short, members]) => {
            let a = link(item, href, false);
            set(&add(&a, "span", "site-margin__row-icon", mark), "aria-hidden", "true");
            add(&a, "bdi", "site-margin__row-title", name);
            set(&add(&a, "span", "site-margin__row-meta", short), "aria-hidden", "true");
            add(&a, "span", "sr-only", members);
        }
        (5, [href, name]) => {
            let a = link(item, href, false);
            icon(&a, ".lucide-book-open");
            add(&a, "bdi", "site-margin__row-title", name);
        }
        _ => {}
    }
}

/// `{}`, what React posts to follow.
#[derive(serde::Serialize)]
struct Nothing {}

/// Follow, beside the row that links to the person: optimistic, undone if the request fails.
fn follow(row: &Element, id: String) {
    if member().is_none() {
        // After `callbackURL` it is as the router writes it.
        let link = add(row, "a", BUTTON, use_t("feed").s("follow", "Follow"));
        set(&link, "href", "/login?callbackURL=%2F");
        return;
    }
    let button = add(row, "button", BUTTON, "");
    for (name, value) in [("data-slot", "button"), ("data-variant", "default"), ("data-size", "sm")] {
        set(&button, name, value);
    }
    let label = add(&button, "span", "contents", "");
    set(&label, "data-slot", "button-label");
    let show = move |button: &Element, on: bool| {
        set(button, "aria-pressed", if on { "true" } else { "false" });
        // Named here too: `build.rs` carries a file's words under the namespaces the file names.
        let t = use_t("feed");
        label.set_text_content(Some(if on { t.s("following", "Following") } else { t.s("follow", "Follow") }));
    };
    show(&button, false);
    let pressed = button.clone();
    listen(&button, "click", false, move |_| {
        let was = pressed.get_attribute("aria-pressed").as_deref() == Some("true");
        show(&pressed, !was);
        set(&pressed, "disabled", "");
        let (button, show, path) = (pressed.clone(), show.clone(), ["/api/profile/", &id, "/follow"].concat());
        leptos::task::spawn_local(async move {
            let sent = api::send::<Value>("POST", &path, &Nothing {}).await;
            let _ = button.remove_attribute("disabled");
            match sent {
                // Who is suggested leaves out whom they follow.
                Ok(_) => explore(),
                Err(_) => show(&button, was),
            }
        });
    });
}
