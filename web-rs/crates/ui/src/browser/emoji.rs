//! The emoji picker (`components/shared/EmojiPickerPanel.tsx`): search, the site's categories, installed packs and
//! the ones used most. Fetched as a part of its own.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::Deserialize;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement};

use super::dom::{self, Listener, esc, on};
use super::{api, emoji_table, storage};
use crate::calc::shortcode::{self, FREQUENT_KEY, Table, Used};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

const CELL: &str = "flex h-11 w-11 items-center justify-center rounded-site-sm text-2xl leading-none \
    transition-colors hover:bg-site-surface-hover focus-visible:bg-site-surface-hover sm:h-9 sm:w-9 sm:text-xl";
const GRID: &str = "grid grid-cols-6 gap-0.5 sm:grid-cols-8";

/// Frequently used, packs, then the table's nine.
const CATEGORIES: [(&str, &str, Icon); 11] = [
    ("emoji-cat-frequent", "Frequently used", Icon::Clock),
    ("emoji-cat-custom", "Your packs", Icon::Sticker),
    ("emoji-cat-smileys", "Smileys & emotion", Icon::Smile),
    ("emoji-cat-people", "People & body", Icon::User),
    ("emoji-cat-nature", "Animals & nature", Icon::Leaf),
    ("emoji-cat-food", "Food & drink", Icon::Coffee),
    ("emoji-cat-activity", "Activities", Icon::Trophy),
    ("emoji-cat-travel", "Travel & places", Icon::Plane),
    ("emoji-cat-objects", "Objects", Icon::Lightbulb),
    ("emoji-cat-symbols", "Symbols", Icon::Hash),
    ("emoji-cat-flags", "Flags", Icon::Flag),
];
const FREQUENT: usize = 0;
const CUSTOM: usize = 1;
const SMILEYS: usize = 2;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Packs {
    installed: Vec<Pack>,
}

#[derive(Deserialize)]
struct Pack {
    name: String,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    name: String,
    url: String,
    alt: Option<String>,
}

struct Picker {
    scroll: Element,
    nav: Element,
    table: RefCell<Option<Rc<Table>>>,
    packs: RefCell<Vec<Pack>>,
    used: RefCell<Vec<Used>>,
    query: RefCell<String>,
    category: Cell<usize>,
    pick: Rc<dyn Fn(String)>,
}

fn word(key: &str, english: &'static str) -> &'static str {
    use_t("feed").s(key, english)
}

fn cell(html: &mut String, key: &str, title: &str, label: &str, face: &str) {
    html.extend([r#"<button type="button" class=""#, CELL, r#"" data-key=""#, &esc(key), r#"" title=""#]);
    html.extend([&esc(title), r#"" aria-label=""#, &esc(label), "\">", face, "</button>"]);
}

fn unicode(html: &mut String, emoji: &str, name: &str) {
    let title = [":", name, ":"].concat();
    cell(html, emoji, &title, name, &esc(emoji));
}

fn custom(html: &mut String, item: &Item) {
    let title = [":", &item.name, ":"].concat();
    let key = ["custom:", &item.id].concat();
    let face = [
        r#"<img src=""#,
        &esc(&item.url),
        r#"" alt="" loading="lazy" decoding="async" class="h-7 w-7 object-contain sm:h-6 sm:w-6">"#,
    ]
    .concat();
    cell(html, &key, &title, item.alt.as_deref().filter(|a| !a.is_empty()).unwrap_or(&item.name), &face);
}

fn heading(html: &mut String, text: &str) {
    html.extend([r#"<p class="px-1 pt-2 pb-1 text-xs font-semibold text-site-text-muted">"#, &esc(text), "</p>"]);
}

fn note(text: &str) -> String {
    [r#"<p class="px-1 py-8 text-center text-sm text-site-text-muted">"#, &esc(text), "</p>"].concat()
}

impl Picker {
    fn draw(&self) {
        self.rail();
        let Some(table) = self.table.borrow().clone() else {
            self.scroll.set_inner_html(&note(word("emoji-picker-loading", "Loading…")));
            return;
        };
        let packs = self.packs.borrow();
        let items = || packs.iter().flat_map(|p| &p.items);
        let query = self.query.borrow().trim().to_lowercase();
        let category = self.category.get();
        let mut html = String::new();
        let grid = |html: &mut String, fill: &mut dyn FnMut(&mut String)| {
            html.extend([r#"<div class=""#, GRID, "\">"]);
            fill(html);
            html.push_str("</div>");
        };
        if !query.is_empty() {
            let own: Vec<_> = items().filter(|i| i.name.contains(&query)).take(24).collect();
            let catalog = table.catalog();
            let found = shortcode::search(&catalog, &query, 60);
            if own.is_empty() && found.is_empty() {
                html = note(word("emoji-picker-no-results", "No emoji found"));
            }
            if !own.is_empty() {
                heading(&mut html, word(CATEGORIES[CUSTOM].0, CATEGORIES[CUSTOM].1));
                grid(&mut html, &mut |html| own.iter().for_each(|item| custom(html, item)));
            }
            if !found.is_empty() {
                grid(&mut html, &mut |html| found.iter().for_each(|e| unicode(html, e.emoji, e.name)));
            }
        } else if category == FREQUENT {
            grid(&mut html, &mut |html| {
                for used in self.used.borrow().iter().take(24) {
                    match used.key.strip_prefix("custom:") {
                        Some(id) => items().filter(|i| i.id == id).take(1).for_each(|item| custom(html, item)),
                        None => unicode(html, &used.key, &used.key),
                    }
                }
            });
        } else if category == CUSTOM {
            for pack in packs.iter() {
                html.push_str("<div>");
                heading(&mut html, &pack.name);
                grid(&mut html, &mut |html| pack.items.iter().for_each(|item| custom(html, item)));
                html.push_str("</div>");
            }
        } else {
            let at = (category - SMILEYS) as u8;
            grid(&mut html, &mut |html| {
                table.catalog().iter().filter(|e| e.category == at).for_each(|e| unicode(html, e.emoji, e.name));
            });
        }
        self.scroll.set_inner_html(&html);
        self.scroll.set_scroll_top(0);
    }

    fn rail(&self) {
        let searching = !self.query.borrow().is_empty();
        let packs = !self.packs.borrow().iter().all(|p| p.items.is_empty());
        let used = !self.used.borrow().is_empty();
        let mut html = String::new();
        for (at, (key, english, icon)) in CATEGORIES.into_iter().enumerate() {
            if (at == FREQUENT && !used) || (at == CUSTOM && !packs) {
                continue;
            }
            let on = !searching && self.category.get() == at;
            let tone =
                if on { "bg-site-bg-subtle text-site-accent" } else { "text-site-text-muted hover:text-site-text" };
            let label = esc(word(key, english));
            html.extend([r#"<button type="button" data-category=""#, &at.to_string(), r#"" aria-pressed=""#]);
            html.extend([if on { "true" } else { "false" }, r#"" aria-label=""#, &label, r#"" title=""#, &label]);
            html.extend([
                r#"" class="flex h-9 w-9 shrink-0 items-center justify-center rounded-site-sm transition-colors "#,
                tone,
                "\">",
                &markup(icon, "h-4 w-4"),
                "</button>",
            ]);
        }
        self.nav.set_inner_html(&html);
    }

    fn press(&self, at: &Element) {
        if let Some(key) = at.get_attribute("data-key") {
            let insert = match key.strip_prefix("custom:") {
                Some(id) => {
                    let packs = self.packs.borrow();
                    let item = packs.iter().flat_map(|p| &p.items).find(|i| i.id == id);
                    let Some(item) = item else { return };
                    [":", &item.name, ":"].concat()
                }
                None => key.clone(),
            };
            let next = shortcode::record(&key, self.used.take());
            storage::write_json(FREQUENT_KEY, &next);
            *self.used.borrow_mut() = next;
            self.rail();
            (self.pick)(insert);
        }
    }
}

/// Draws the picker into `host`; `pick` hears each choice. It works while the listeners are kept.
pub fn mount(host: Element, pick: Rc<dyn Fn(String)>) -> Vec<Listener> {
    let search = esc(word("emoji-picker-search-placeholder", "Search emojis…"));
    host.set_inner_html(
        &[
            r#"<div class="flex flex-col overflow-hidden rounded-site" style="width:320px;height:380px;max-width:calc(100vw - 1.5rem)"><div class="shrink-0 p-2"><div class="surface-field flex items-center gap-2 rounded-site-sm px-2">"#,
            &markup(Icon::Search, "h-4 w-4 shrink-0 text-site-text-muted"),
            r#"<input type="search" placeholder=""#,
            &search,
            r#"" aria-label=""#,
            &search,
            r#"" class="h-9 min-w-0 flex-1 bg-transparent text-sm text-site-text outline-none placeholder:text-site-text-muted"></div></div><div data-scroll class="min-h-0 flex-1 overflow-y-auto px-2 pb-2 arrive"></div><nav class="flex shrink-0 items-center gap-0.5 overflow-x-auto border-t border-site-border px-1 py-1" aria-label=""#,
            &esc(word("emoji-picker-categories", "Emoji categories")),
            "\"></nav></div>",
        ]
        .concat(),
    );
    let (Some(scroll), Some(nav)) = (dom::find(&host, "[data-scroll]"), dom::find(&host, "nav")) else {
        return Vec::new();
    };
    let picker = Rc::new(Picker {
        scroll,
        nav,
        table: RefCell::new(emoji_table::loaded()),
        packs: RefCell::default(),
        used: RefCell::new(storage::read(FREQUENT_KEY).map(|s| shortcode::frequent(&s)).unwrap_or_default()),
        query: RefCell::default(),
        category: Cell::new(SMILEYS),
        pick,
    });
    picker.draw();
    let this = picker.clone();
    leptos::task::spawn_local(async move {
        if let Some(table) = emoji_table::load().await {
            *this.table.borrow_mut() = Some(table);
            this.draw();
        }
    });
    let this = picker.clone();
    leptos::task::spawn_local(async move {
        // Without packs the picker still has every Unicode emoji, so a failure is not said.
        if let Ok(packs) = api::get::<Packs>("/api/emoji-packs/installed").await {
            *this.packs.borrow_mut() = packs.installed;
            this.draw();
        }
    });
    let this = picker.clone();
    let typed = on(&host, "input", move |event: Event| {
        if let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
            *this.query.borrow_mut() = input.value();
            this.draw();
        }
    });
    let this = picker.clone();
    let root = host.clone();
    let click = on(&host, "click", move |event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(at) = at.closest("button").ok().flatten() else { return };
        if let Some(category) = at.get_attribute("data-category").and_then(|c| c.parse().ok()) {
            this.category.set(category);
            this.query.borrow_mut().clear();
            if let Some(input) = dom::find::<HtmlInputElement>(&root, "input") {
                input.set_value("");
            }
            this.draw();
        } else {
            this.press(&at);
        }
    });
    vec![typed, click]
}
