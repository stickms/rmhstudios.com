//! The producer's emoji grid (`components/shared/EmojiPickerPanel`, Unicode alone) from the site's own list
//! (`lib/emoji/catalog.ts`). Its "frequently used" row is not here: a screen has no storage to read.

use kit::{Html, T, html, use_t};

use super::Msg;
use crate::game::act;

const LIST: &str = include_str!("../../../../../../lib/emoji/shortcodes.json");

struct Entry {
    emoji: &'static str,
    names: Vec<&'static str>,
}

/// One entry a character, in the order of the file.
fn catalog() -> Vec<Entry> {
    let mut all: Vec<Entry> = Vec::new();
    for line in LIST.lines() {
        // `  "name": "char",`
        let mut quoted = line.split('"');
        let (Some(name), Some(emoji)) = (quoted.nth(1), quoted.nth(1)) else { continue };
        match all.iter_mut().find(|e| e.emoji == emoji) {
            Some(entry) => entry.names.push(name),
            None => all.push(Entry { emoji, names: vec![name] }),
        }
    }
    all
}

const PEOPLE: u8 = 1;
const NATURE: u8 = 2;
const FOOD: u8 = 3;
const ACTIVITY: u8 = 4;
const TRAVEL: u8 = 5;
const OBJECTS: u8 = 6;
const SYMBOLS: u8 = 7;
const FLAGS: u8 = 8;
const SMILEYS: u8 = 0;

/// First match wins.
#[rustfmt::skip]
const RANGES: &[(u32, u32, u8)] = &[
    (0x1f1e6, 0x1f1ff, FLAGS), (0x1f3f3, 0x1f3f5, FLAGS), (0x1f6a9, 0x1f6a9, FLAGS),
    (0x1f440, 0x1f450, PEOPLE), (0x1f464, 0x1f487, PEOPLE), (0x1f574, 0x1f57a, PEOPLE), (0x1f590, 0x1f596, PEOPLE),
    (0x1f645, 0x1f64f, PEOPLE), (0x1f6b4, 0x1f6b6, PEOPLE), (0x1f918, 0x1f91f, PEOPLE), (0x1f930, 0x1f93e, PEOPLE),
    (0x1f9b5, 0x1f9bb, PEOPLE), (0x1f9cd, 0x1f9df, PEOPLE), (0x1fac3, 0x1fac5, PEOPLE), (0x1faf0, 0x1faf8, PEOPLE),
    (0x1f600, 0x1f644, SMILEYS), (0x1f910, 0x1f917, SMILEYS), (0x1f920, 0x1f92f, SMILEYS), (0x1f970, 0x1f97a, SMILEYS),
    (0x1f9d0, 0x1f9d0, SMILEYS), (0x1fa78, 0x1fa7a, OBJECTS), (0x2639, 0x263a, SMILEYS),
    (0x1f400, 0x1f43f, NATURE), (0x1f330, 0x1f335, NATURE), (0x1f337, 0x1f343, NATURE), (0x1f980, 0x1f9ae, NATURE),
    (0x1f31d, 0x1f321, NATURE), (0x1f324, 0x1f32c, NATURE), (0x2600, 0x2604, NATURE),
    (0x1f345, 0x1f37f, FOOD), (0x1f950, 0x1f96f, FOOD), (0x1f9c0, 0x1f9cc, FOOD), (0x1fad0, 0x1fadf, FOOD),
    (0x2615, 0x2615, FOOD), (0x231a, 0x231b, OBJECTS), (0x260e, 0x260e, OBJECTS), (0x2693, 0x2693, TRAVEL),
    (0x26f5, 0x26f5, TRAVEL), (0x26fd, 0x26fd, TRAVEL), (0x2708, 0x2708, TRAVEL), (0x26f7, 0x26f9, PEOPLE),
    (0x270a, 0x270d, PEOPLE),
    (0x1f380, 0x1f3a0, ACTIVITY), (0x1f3ae, 0x1f3b3, ACTIVITY), (0x1f3c0, 0x1f3c9, ACTIVITY),
    (0x1f939, 0x1f94f, ACTIVITY), (0x26bd, 0x26be, ACTIVITY),
    (0x1f680, 0x1f6a8, TRAVEL), (0x1f6aa, 0x1f6b3, TRAVEL), (0x1f3e0, 0x1f3f0, TRAVEL), (0x1f30d, 0x1f31c, TRAVEL),
    (0x1f5fa, 0x1f5ff, TRAVEL), (0x1f68b, 0x1f6ff, TRAVEL),
    (0x1f4a0, 0x1f4ff, OBJECTS), (0x1f500, 0x1f53d, SYMBOLS), (0x1f550, 0x1f567, SYMBOLS), (0x1f4b0, 0x1f4b9, OBJECTS),
    (0x1f9f0, 0x1f9ff, OBJECTS), (0x1f6e0, 0x1f6ec, OBJECTS), (0x1f52a, 0x1f52c, OBJECTS),
    (0x1f191, 0x1f19a, SYMBOLS), (0x1f200, 0x1f2ff, SYMBOLS), (0x2190, 0x21ff, SYMBOLS), (0x2300, 0x23ff, SYMBOLS),
    (0x25a0, 0x25ff, SYMBOLS), (0x2605, 0x2b55, SYMBOLS), (0x3030, 0x303d, SYMBOLS), (0x1f000, 0x1f0ff, ACTIVITY),
];

fn category(emoji: &str) -> u8 {
    let Some(first) = emoji.chars().next().map(u32::from) else { return SYMBOLS };
    if emoji.encode_utf16().count() > 2 && emoji.contains(['\u{1f3f4}', '\u{1f1e6}']) {
        return FLAGS;
    }
    RANGES.iter().find(|r| (r.0..=r.1).contains(&first)).map_or(SYMBOLS, |r| r.2)
}

/// Key, English and lucide's drawing of each category's button, as one path.
#[rustfmt::skip]
const CATEGORIES: [(&str, &str, &str); 9] = [
    ("emoji-cat-smileys", "Smileys & emotion", "M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0 M8 14s1.5 2 4 2 4-2 4-2 M9 9h.01M15 9h.01"),
    ("emoji-cat-people", "People & body", "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2 M8 7a4 4 0 1 0 8 0a4 4 0 1 0-8 0"),
    ("emoji-cat-nature", "Animals & nature", "M11 20A7 7 0 0 1 9.8 6.1C15.5 5 17 4.48 19 2c1 2 2 4.18 2 8 0 5.5-4.78 10-10 10Z M2 21c0-3 1.85-5.36 5.08-6"),
    ("emoji-cat-food", "Food & drink", "M17 8h1a4 4 0 1 1 0 8h-1M3 8h14v9a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4ZM6 2v2M10 2v2M14 2v2"),
    ("emoji-cat-activity", "Activities", "M6 9H4.5a2.5 2.5 0 0 1 0-5H6M18 9h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22M18 2H6v7a6 6 0 0 0 12 0V2Z"),
    ("emoji-cat-travel", "Travel & places", "M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2z"),
    ("emoji-cat-objects", "Objects", "M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5M9 18h6M10 22h4"),
    ("emoji-cat-symbols", "Symbols", "M4 9h16M4 15h16M10 3 8 21M16 3l-2 18"),
    ("emoji-cat-flags", "Flags", "M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1zM4 22v-7"),
];

/// An exact name before the start of one before a part of one.
fn search<'a>(all: &'a [Entry], query: &str) -> Vec<&'a Entry> {
    let mut scored: Vec<(u8, &Entry)> = all
        .iter()
        .filter_map(|entry| {
            let score = entry.names.iter().map(|name| {
                if *name == query {
                    3
                } else if name.starts_with(query) {
                    2
                } else {
                    u8::from(name.contains(query))
                }
            });
            let best = score.max().unwrap_or(0);
            (best > 0).then_some((best, entry))
        })
        .collect();
    scored.sort_by_key(|s| std::cmp::Reverse(s.0));
    scored.into_iter().take(60).map(|s| s.1).collect()
}

fn cells<'a>(entries: impl Iterator<Item = &'a Entry>) -> Html {
    html! {
        div class="grid grid-cols-6 gap-0.5 sm:grid-cols-8" {
            @for e in entries {
                button type="button" data-key=(e.emoji) data-do=(act(Msg::Add(e.emoji.to_owned())))
                    class="flex h-11 w-11 items-center justify-center rounded-site-sm text-2xl leading-none transition-colors hover:bg-site-surface-hover focus-visible:bg-site-surface-hover sm:h-9 sm:w-9 sm:text-xl"
                    title={ ":" (e.names[0]) ":" } aria-label=(e.names[0]) { (e.emoji) }
            }
        }
    }
}

pub fn view(query: &str, shown: usize) -> Html {
    let t: T = use_t("feed");
    let all = catalog();
    let typed = query.trim().to_lowercase();
    let placeholder = t.s("emoji-picker-search-placeholder", "Search emojis…");
    html! {
        div class="surface-field w-full overflow-hidden rounded-site" data-no-twemoji="true" {
            div class="flex flex-col overflow-hidden rounded-site" style="width:100%;height:320px;max-width:calc(100vw - 1.5rem)" {
                div class="shrink-0 p-2" {
                    div class="surface-field flex items-center gap-2 rounded-site-sm px-2" {
                        input type="search" value=(query) data-input=(act(Msg::Search("$value".into())))
                            placeholder=(placeholder) aria-label=(placeholder)
                            class="h-9 min-w-0 flex-1 bg-transparent text-sm text-site-text outline-none placeholder:text-site-text-muted";
                    }
                }
                div class="min-h-0 flex-1 overflow-y-auto px-2 pb-2" data-key=(if typed.is_empty() { shown } else { CATEGORIES.len() }) {
                    @if typed.is_empty() {
                        (cells(all.iter().filter(|e| usize::from(category(e.emoji)) == shown)))
                    } @else {
                        @let found = search(&all, &typed);
                        @if found.is_empty() {
                            p class="p-4 text-center text-sm text-site-text-muted" { (t.s("emoji-picker-no-results", "No emoji found")) }
                        } @else {
                            (cells(found.into_iter()))
                        }
                    }
                }
                nav class="flex shrink-0 items-center gap-0.5 overflow-x-auto border-t border-site-border px-1 py-1"
                    aria-label=(t.s("emoji-picker-categories", "Emoji categories")) {
                    @for (i, (key, english, drawing)) in CATEGORIES.iter().enumerate() {
                        @let on = typed.is_empty() && i == shown;
                        button type="button" data-do=(act(Msg::Category(i))) aria-pressed=(if on { "true" } else { "false" })
                            aria-label=(t.s(key, english)) title=(t.s(key, english))
                            class={ "flex h-9 w-9 shrink-0 items-center justify-center rounded-site-sm transition-colors " (if on { "bg-site-bg-subtle text-site-accent" } else { "text-site-text-muted hover:text-site-text" }) } {
                            svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
                                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { path d=(drawing) {} }
                        }
                    }
                }
            }
        }
    }
}
