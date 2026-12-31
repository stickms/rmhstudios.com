//! What can go in one slot: a search, a type, and the items, sixty at a time.

use kit::{Html, act, html};
use tf2_loadout::catalog::{CatalogItem, Index, ItemSlot, TfClass, wear_name};
use tf2_loadout::loadout::LoadoutEntry;
use tf2_loadout::rules;
use tf2_loadout::warpaint::kit_of;
use tf2_ui::{
    Btn, Choice, Hue, IconBtn, Kind, Modal, Select, Size, empty_note, icon, icons, panel_head, pill, search, t,
    tile_button,
};

use crate::bench::Bench;
use crate::stage::Seen;
use crate::{Msg, Shared, build, customize, player};

const PART: usize = 60;

pub struct Picker {
    /// The slot.
    pub key: String,
    /// The ids of all that fits it, in the catalog's order, and of those the search and the type leave.
    all: Vec<i32>,
    found: Vec<i32>,
    kinds: Vec<String>,
    query: String,
    kind: String,
    shown: usize,
    /// An item looked at before it is put on.
    pub looking: Option<i32>,
    pub customizing: bool,
}

impl Picker {
    pub fn new(index: &Index, class: TfClass, key: String) -> Self {
        let mut all = Vec::new();
        let mut kinds: Vec<String> = Vec::new();
        for item in index.items_for(class, &key) {
            all.push(item.id);
            if !item.kind.is_empty() && !kinds.contains(&item.kind) {
                kinds.push(item.kind.clone());
            }
        }
        kinds.sort_unstable();
        Self {
            key,
            found: all.clone(),
            all,
            kinds,
            query: String::new(),
            kind: String::new(),
            shown: PART,
            looking: None,
            customizing: false,
        }
    }

    fn search(&mut self, index: &Index) {
        let text = self.query.trim().to_lowercase();
        let fits = |item: &CatalogItem| {
            (self.kind.is_empty() || item.kind == self.kind)
                && (text.is_empty()
                    || item.name.to_lowercase().contains(&text)
                    || item.kind.to_lowercase().contains(&text))
        };
        self.found = self.all.iter().copied().filter(|id| index.item(*id).is_some_and(fits)).collect();
        self.shown = PART;
    }

    pub fn update(&mut self, msg: Msg, index: &Index, class: TfClass) {
        match msg {
            Msg::Query(text) => {
                self.query = text;
                self.search(index);
            }
            Msg::Kind(kind) => {
                self.kind = kind;
                self.search(index);
            }
            Msg::More if self.shown < self.found.len() => self.shown += PART,
            Msg::Look(id) => self.looking = index.item(id).filter(|item| item.usable_by(class)).map(|item| item.id),
            Msg::LookAway => self.looking = None,
            Msg::Customize(open) => self.customizing = open,
            _ => {}
        }
    }

    /// In a sheet (`inside`) that has a title and a way out of its own, or beside the slots.
    pub fn view(&self, bench: &Bench, shared: &Shared, inside: bool) -> Html {
        let t = t();
        let current = bench.current();
        let empty = |size| {
            Btn {
                kind: Kind::Ghost,
                size,
                icon: Some(icons::TRASH_2),
                text: t.s("empty-the-slot", "Empty"),
                press: act(&Msg::Empty),
                ..Btn::default()
            }
            .html()
        };
        html! {
            div data-picker class="flex flex-col" {
                @if !inside {
                    // A phone on its side has no height for two bars that stay: they scroll away there.
                    div class="sticky top-0 z-10 bg-app-bg-subtle [@media(max-height:560px)]:static" {
                        (panel_head(&build::slot_name(&self.key), html! {
                            @if current.is_some() { (empty(Size::Xs)) }
                            (IconBtn { icon: Some(icons::X), small: true, label: t.s("close", "Close"), press: act(&Msg::Shut), ..IconBtn::default() }.html())
                        }))
                    }
                } @else if current.is_some() {
                    div class="flex justify-end px-3 pt-1" { (empty(Size::Sm)) }
                }
                @if let Some((entry, Some(item))) = current { (chosen(bench, shared, entry, item)) }
                (self.bar(shared, inside))
                (self.items(bench))
            }
        }
    }

    fn bar(&self, shared: &Shared, inside: bool) -> Html {
        let t = t();
        let hint = t.count("search-items", "Search {{count}} item", "Search {{count}} items", self.all.len() as i64);
        let shown = self.shown.min(self.found.len());
        let pick = |kind: &str| act(&Msg::Kind(kind.into()));
        let mut kinds =
            vec![Choice { label: t.s("all-types", "All types"), pick: pick(""), on: self.kind.is_empty(), group: "" }];
        kinds.extend(self.kinds.iter().map(|kind| Choice {
            label: kind,
            pick: pick(kind),
            on: self.kind == *kind,
            group: "",
        }));
        let top = if inside { "top-0" } else { "top-9 pointer-coarse:top-11" };
        html! {
            div class={ "sticky z-10 flex flex-wrap gap-2 border-b border-app-border bg-app-bg-subtle p-3 [@media(max-height:560px)]:static " (top) } {
                div class="relative min-w-40 flex-1" { (search(&self.query, &hint, r#"{"Query":"$value"}"#)) }
                @if self.kinds.len() > 1 {
                    (Select {
                        id: "kind", label: t.s("item-type", "Item type"), open: shared.is_open("kind"), toggle: act(&Msg::Menu("kind".into())),
                        close: act(&Msg::Close), choices: kinds, class: "h-10 w-40", off: false,
                    }.html())
                }
                p role="status" class="basis-full text-[11px] text-app-text-dim pointer-coarse:text-xs" {
                    (t.with("showing-count", "Showing {{shown}} of {{total}}", &[("shown", &shown), ("total", &self.found.len())]))
                }
            }
        }
    }

    fn items(&self, bench: &Bench) -> Html {
        let t = t();
        if self.found.is_empty() {
            return empty_note(t.s("no-items-match", "No items match."));
        }
        let index = &bench.index;
        let worn = bench.slots.get(self.key.as_str()).map(|entry| entry.item);
        let clashes = rules::clashes(index, &bench.slots, &self.key);
        html! {
            ul data-hovers=(r#"{"Hover":"$value"}"#) class="grid grid-cols-2 gap-2 p-3 sm:grid-cols-3 xl:grid-cols-4" {
                @for item in self.found.iter().take(self.shown).filter_map(|id| index.item(*id)) {
                    @let on = worn == Some(item.id);
                    li data-key=(item.id) data-hover=(item.id) class="flex min-w-0 flex-col gap-1 [contain-intrinsic-size:auto_9rem] [content-visibility:auto]" {
                        (tile_button(item, None, &item.name, &act(&Msg::Equip(item.id)), Some(on), !on && clashes(item)))
                        div class="flex items-center gap-1" {
                            span aria-hidden="true" class="flex min-w-0 flex-1 items-center gap-1 truncate text-xs" style=[ink(item)] {
                                @if on { (icon(icons::CHECK, "size-3 shrink-0")) }
                                span class="truncate" { (item.name) }
                            }
                            (IconBtn {
                                icon: Some(icons::EYE), small: true, label: &t.with("preview-item", "Preview {{name}}", &[("name", &item.name)]),
                                press: act(&Msg::Look(item.id)), ..IconBtn::default()
                            }.html())
                        }
                    }
                }
            }
            @if self.found.len() > self.shown {
                div data-key={ "end-" (self.shown) "-" (self.found.len()) } data-seen=(act(&Msg::More)) aria-hidden="true" class="h-8" {}
            }
        }
    }

    /// The dialog that is over the picker, if one is.
    pub fn over(&self, bench: &Bench, shared: &Shared) -> Html {
        if let Some(item) = self.looking.and_then(|id| bench.index.item(id)) {
            return self.look(item, bench, shared);
        }
        match bench.current() {
            Some((entry, Some(item))) if self.customizing => customize::view(entry, item, bench, shared),
            _ => html! {},
        }
    }

    /// What of it is to be turned around.
    pub fn stages(&self, bench: &Bench, shared: &Shared) -> Vec<(&'static str, Seen)> {
        let looking = self.looking.and_then(|id| bench.index.item(id));
        let plain = looking.map(|item| (item, LoadoutEntry::plain(item.id)));
        let current = bench.current().and_then(|(entry, item)| Some((item?, *entry)));
        let places = [
            ("slot", current),
            ("look", plain),
            ("customize", current.filter(|_| self.customizing && plain.is_none())),
        ];
        let there = places.into_iter().filter_map(|(id, one)| Some((id, one?)));
        there.map(|(id, (item, entry))| (id, player::seen_item(item, &entry, bench, shared))).collect()
    }

    fn look(&self, item: &CatalogItem, bench: &Bench, shared: &Shared) -> Html {
        let t = t();
        let close = act(&Msg::LookAway);
        let on = bench.slots.get(self.key.as_str()).is_some_and(|entry| entry.item == item.id);
        let tier = item.tier_name();
        let about = if tier.is_empty() || item.kind.is_empty() {
            [item.kind.as_str(), tier].concat()
        } else {
            [&item.kind, " · ", tier].concat()
        };
        let foot = html! {
            (Btn { text: t.s("close", "Close"), press: close.clone(), ..Btn::default() }.html())
            (Btn {
                kind: Kind::Primary, text: if on { t.s("equipped", "Equipped") } else { t.s("equip", "Equip") }, press: act(&Msg::LookEquip),
                off: on, ..Btn::default()
            }.html())
        };
        Modal { id: "look", title: &item.name, about: &about, close: &close, sheet: !shared.wide, ..Modal::default() }
            .html(player::item("look", item, &LoadoutEntry::plain(item.id), bench, shared, "h-72"), Some(foot))
    }
}

/// A name's colour, where its quality has one.
fn ink(item: &CatalogItem) -> Option<String> {
    item.quality.accent().map(|color| ["color:", color].concat())
}

/// A pill with a colour in it.
fn dotted(color: &str, text: &str) -> Html {
    html! {
        span class="inline-flex items-center gap-1 rounded-app-sm bg-app-surface-hover px-1.5 py-0.5 text-[11px] font-semibold text-app-text-muted pointer-coarse:text-xs" {
            span aria-hidden="true" class="inline-block size-2.5 rounded-full border border-app-border-bright" style={ "background:" (color) } {}
            (text)
        }
    }
}

/// The pattern's name, or its number when the catalog has it no more.
pub fn kit_name(index: &Index, item: Option<&CatalogItem>, entry: &LoadoutEntry) -> Option<String> {
    let id = kit_of(item, entry)?;
    Some(index.kit(id).map_or_else(|| ["#", &id.to_string()].concat(), |kit| kit.name.clone()))
}

/// The item in the slot, turned around, with what was changed on it.
fn chosen(bench: &Bench, shared: &Shared, entry: &LoadoutEntry, item: &CatalogItem) -> Html {
    let t = t();
    let index = &bench.index;
    let slot = item.slot_for(bench.class);
    let changes = item.paintable
        || !item.styles.is_empty()
        || slot.is_some_and(|slot| slot.cosmetic() || slot == ItemSlot::Taunt || slot.held().is_some());
    let wear = entry.wear.and_then(wear_name);
    let kit = kit_name(index, Some(item), entry);
    let painted: Vec<&str> = kit.as_deref().into_iter().chain(wear).collect();
    html! {
        div class="grid gap-3 border-b border-app-border p-3 sm:grid-cols-[13rem_minmax(0,1fr)]" {
            (player::item("slot", item, entry, bench, shared, "h-56"))
            div class="flex min-w-0 flex-col gap-3" {
                div class="min-w-0" {
                    p class="truncate text-sm font-semibold" style=[ink(item)] { (item.name) }
                    p class="truncate text-xs text-app-text-dim" { (item.kind) }
                }
                @if changes {
                    div class="flex flex-wrap items-center gap-1.5" {
                        (Btn { icon: Some(icons::SLIDERS_HORIZONTAL), text: t.s("customize", "Customize"), press: act(&Msg::Customize(true)), ..Btn::default() }.html())
                        @if let Some(paint) = entry.paint.and_then(|id| index.paint(id)) { (dotted(&paint.rgb, &paint.name)) }
                        @if let Some(style) = entry.style.and_then(|key| item.style(key)) { (pill(Hue::Neutral, &style.name)) }
                        @if let Some(effect) = entry.effect.and_then(|id| index.effect(id)) { (pill(Hue::Accent, &effect.name)) }
                        @if !painted.is_empty() { (pill(Hue::Neutral, &painted.join(" · "))) }
                        @if entry.festive == Some(true) { (pill(Hue::Accent, t.s("festivized", "Festivized"))) }
                        @if let Some(tier) = item.rarity { (dotted(&tier.color(1.0), item.tier_name())) }
                    }
                }
            }
        }
    }
}
