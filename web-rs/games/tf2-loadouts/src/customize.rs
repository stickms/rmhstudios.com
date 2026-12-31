//! What can be changed on an item: paint, style, an unusual effect and where it sits, a war paint with its wear and seed,
//! and a killstreak kit. Every change goes to the loadout at once, so to put the dialog away is only that.

use kit::{Html, act, html};
use tf2_loadout::catalog::{CatalogItem, ItemSlot, LISTS, TfClass, wear_name};
use tf2_loadout::killstreak::{killstreaker, killstreakers, sheen, sheens};
use tf2_loadout::loadout::{LoadoutEntry, MAX_SEED, Placement};
use tf2_ui::{Btn, Choice, Kind, LABEL, Modal, Number, Select, icons, t, tick};

use crate::bench::{Bench, Change};
use crate::find::{Line, Search};
use crate::{Msg, Shared, player};

fn on(change: Change) -> String {
    act(&Msg::Change(change))
}

pub fn field(label: &str, control: Html) -> Html {
    html! {
        div class="flex flex-col gap-1" {
            span aria-hidden="true" class=(LABEL) { (label) }
            div { (control) }
        }
    }
}

fn group(label: &str, inside: Html) -> Html {
    html! {
        fieldset class="flex min-w-0 flex-col gap-3 rounded-app-sm border border-app-border p-3" {
            legend class="px-1 text-xs font-semibold text-app-text-muted" { (label) }
            (inside)
        }
    }
}

pub fn view(entry: &LoadoutEntry, item: &CatalogItem, bench: &Bench, shared: &Shared) -> Html {
    let t = t();
    let slot = item.slot_for(bench.class);
    let effects = slot.is_some_and(|slot| item.effect_kind(slot).is_some());
    let weapon = slot.is_some_and(|slot| slot.held().is_some());
    let nothing = !item.paintable && item.styles.is_empty() && !effects && !weapon && !item.festivizable;
    let close = act(&Msg::Customize(false));
    let foot = Btn { kind: Kind::Primary, text: t.s("done", "Done"), press: close.clone(), ..Btn::default() }.html();
    Modal {
        id: "customize",
        title: &item.name,
        about: t.s("customize-desc", "Changes apply to your loadout as you make them."),
        close: &close,
        wide: true,
        sheet: !shared.wide,
        ..Modal::default()
    }
    .html(
        html! {
            div class="grid gap-4 md:grid-cols-[minmax(0,18rem)_minmax(0,1fr)]" {
                div class="flex flex-col gap-2 md:sticky md:top-0 md:self-start" {
                    (player::item("customize", item, entry, bench, shared, "h-64 md:h-72"))
                    @if entry.effect.is_some() && shared.stages.awaits_effect("customize") {
                        p role="status" class="text-[11px] text-app-text-dim pointer-coarse:text-xs" { (t.s("effect-loading", "Loading the game’s particle effect…")) }
                    }
                }
                div class="flex min-w-0 flex-col gap-4" {
                    @if item.paintable { (paint(entry, bench, shared)) }
                    @if !item.styles.is_empty() { (style(entry, item, shared)) }
                    @if effects { (effect(entry, item, bench, shared)) }
                    @if weapon { (war_paint(entry, item, bench, shared)) }
                    @if item.festivizable {
                        (field(t.s("festivized", "Festivized"), html! {
                            @let words = t.s("festivize-weapon", "Festivize this weapon");
                            label class="flex items-center gap-2 text-sm pointer-coarse:min-h-11" {
                                (tick(words, entry.festive == Some(true), &on(Change::Festive))) (words)
                            }
                        }))
                    }
                    @if weapon { (killstreak(entry, shared)) }
                    @if nothing {
                        p class="text-sm text-app-text-dim" { (t.s("nothing-to-customize", "This item has nothing to customize.")) }
                    }
                }
            }
        },
        Some(foot),
    )
}

fn paint(entry: &LoadoutEntry, bench: &Bench, shared: &Shared) -> Html {
    let t = t();
    let label = t.s("paint", "Paint");
    let find = Search {
        id: "paint",
        label,
        none: t.s("no-paint", "No paint"),
        hint: t.s("search-paints", "Search paints"),
        chosen: entry.paint.and_then(|id| bench.index.paint(id)).map(|paint| Line {
            id: paint.id,
            label: &paint.name,
            color: Some(&paint.rgb),
        }),
    };
    let paints = || {
        let paints = bench.index.catalog.paints.iter();
        paints.map(|paint| Line { id: paint.id, label: &paint.name, color: Some(&paint.rgb) }).collect()
    };
    field(label, find.html(shared, paints, |id| on(Change::Paint(id))))
}

fn style(entry: &LoadoutEntry, item: &CatalogItem, shared: &Shared) -> Html {
    let t = t();
    let label = t.s("style", "Style");
    let pick = |key| on(Change::Style(key));
    let own = entry.style.filter(|key| item.style(*key).is_some());
    let mut choices =
        vec![Choice { label: t.s("style-default", "Default"), pick: pick(None), on: own.is_none(), group: "" }];
    choices.extend(item.styles.iter().map(|style| Choice {
        label: &style.name,
        pick: pick(Some(style.key)),
        on: own == Some(style.key),
        group: "",
    }));
    field(label, select("style", label, choices, shared))
}

fn select(id: &str, label: &str, choices: Vec<Choice>, shared: &Shared) -> Html {
    let toggle = act(&Msg::Menu(id.into()));
    let close = act(&Msg::Close);
    Select { id, label, open: shared.is_open(id), toggle, close, choices, class: "h-8 w-full", off: false }.html()
}

/// `1.5×`: always one decimal.
fn times(size: f64) -> String {
    let tenths = kit::js::round(size * 10.0);
    [&(tenths / 10).to_string(), ".", &(tenths % 10).to_string(), "×"].concat()
}

fn effect(entry: &LoadoutEntry, item: &CatalogItem, bench: &Bench, shared: &Shared) -> Html {
    let t = t();
    let (index, class): (_, TfClass) = (&bench.index, bench.class);
    let label = t.s("unusual-effect", "Unusual effect");
    let chosen = entry.effect.and_then(|id| index.effect(id));
    let find = Search {
        id: "effect",
        label,
        none: t.s("no-effect", "None"),
        hint: t.s("search-effects", "Search effects"),
        chosen: chosen.map(|effect| Line::new(effect.id, &effect.name)),
    };
    let effects = || index.effects_for(item, class).map(|effect| Line::new(effect.id, &effect.name)).collect();
    let place = Placement::of(entry.fx.as_ref());
    let percent = |part: f64| [&kit::js::round(part * 100.0).to_string(), "%"].concat();
    let sliders = [
        (t.s("pos-x", "Left / right"), place.x, -1.0, 1.0, percent(place.x)),
        (t.s("pos-y", "Up / down"), place.y, -1.0, 1.0, percent(place.y)),
        (t.s("pos-z", "Front / back"), place.z, -1.0, 1.0, percent(place.z)),
        (t.s("pos-size", "Size"), place.s, 0.25, 3.0, times(place.s)),
    ];
    html! {
        (field(label, find.html(shared, effects, |id| on(Change::Effect(id)))))
        @if chosen.is_some() {
            (group(t.s("effect-position", "Effect position"), html! {
                @for (way, (name, value, least, most, says)) in (0u8..).zip(sliders) {
                    label class="flex items-center gap-3 text-xs" {
                        span class="w-24 shrink-0 text-app-text-muted" { (name) }
                        (Number { label: name, value, least, most, step: 0.01, input: &on(Change::Move(way, "$value".into())), class: "w-full" }.slider())
                        span class="w-10 shrink-0 text-end tabular-nums text-app-text-dim" { (says) }
                    }
                }
                div {
                    (Btn { kind: Kind::Ghost, icon: Some(icons::ROTATE_CCW), text: t.s("reset-position", "Default position"), press: on(Change::Centre), off: entry.fx.is_none(), ..Btn::default() }.html())
                }
            }))
        }
    }
}

/// A decorated weapon has its pattern in it: only its wear and its seed are the player's.
fn war_paint(entry: &LoadoutEntry, item: &CatalogItem, bench: &Bench, shared: &Shared) -> Html {
    let t = t();
    let index = &bench.index;
    let label = t.s("war-paint-pattern", "Pattern");
    let none = t.s("no-war-paint", "No war paint");
    let kits = || index.catalog.kits.iter().filter(|kit| kit.script(item).is_some());
    let lines = || kits().map(|kit| Line::new(kit.id, &kit.name)).collect();
    let wears = (1..=LISTS.wear.len() as i32).filter_map(|wear| {
        let on_now = entry.wear.unwrap_or(1) == wear;
        Some(Choice { label: wear_name(wear)?, pick: on(Change::Wear(wear)), on: on_now, group: "" })
    });
    let (wear, seed) = (t.s("wear", "Wear"), t.s("pattern-seed", "Pattern seed"));
    group(
        t.s("war-paint", "War paint"),
        html! {
            @if let Some(decorated) = &item.decorated {
                @let pattern = index.kit(decorated.kit).map_or("", |kit| kit.name.as_str());
                p class="text-xs text-app-text-muted" {
                    (t.with("decorated-pattern", "This weapon is a {{pattern}} skin; its pattern is fixed.", &[("pattern", &pattern)]))
                }
            } @else if kits().next().is_some() {
                (field(label, Search {
                    id: "kit", label, none, hint: t.s("search-war-paints", "Search war paints"),
                    chosen: entry.kit.and_then(|id| index.kit(id)).map(|kit| Line::new(kit.id, &kit.name)),
                }.html(shared, lines, |id| on(Change::Kit(id)))))
            } @else {
                p class="text-xs text-app-text-dim" {
                    (t.s("war-paint-unavailable", "War paints appear here once the game files have been synced."))
                }
            }
            @if entry.kit.is_some() || item.decorated.is_some() {
                (field(wear, select("wear", wear, wears.collect(), shared)))
                (field(seed, html! {
                    div class="flex items-center gap-2" {
                        (Number {
                            label: seed, value: f64::from(entry.seed.unwrap_or(0)), least: 0.0, most: f64::from(MAX_SEED), step: 1.0,
                            input: &on(Change::Seed("$value".into())), class: "w-full",
                        }.html())
                        (Btn { icon: Some(icons::SHUFFLE), text: t.s("randomize", "Randomize"), press: on(Change::Shuffle), ..Btn::default() }.html())
                    }
                }))
                p class="text-[11px] text-app-text-dim pointer-coarse:text-xs" {
                    (t.s("war-paint-preview-approx", "The preview paints the weapon with the game's own pattern for this war paint. The pattern's random parts come from the seed here, so the same seed can differ from the game in detail."))
                }
            }
        },
    )
}

fn killstreak(entry: &LoadoutEntry, shared: &Shared) -> Html {
    let t = t();
    let none = t.s("no-killstreak", "None");
    let (label, streaker) = (t.s("killstreak-sheen", "Killstreak sheen"), t.s("killstreaker", "Killstreaker"));
    html! {
        (field(label, Search {
            id: "sheen", label, none, hint: t.s("search-sheens", "Search sheens"),
            chosen: entry.sheen.and_then(sheen).map(|sheen| Line::new(sheen.id, sheen.name.0)),
        }.html(shared, || sheens().iter().map(|sheen| Line::new(sheen.id, sheen.name.0)).collect(), |id| on(Change::Sheen(id)))))
        @if entry.sheen.is_some() {
            (field(streaker, Search {
                id: "streaker", label: streaker, none, hint: t.s("search-killstreakers", "Search killstreakers"),
                chosen: entry.streaker.and_then(killstreaker).map(|streaker| Line::new(streaker.id, streaker.name.0)),
            }.html(shared, || killstreakers().iter().map(|streaker| Line::new(streaker.id, streaker.name.0)).collect(), |id| on(Change::Streaker(id)))))
        }
    }
}

/// Whether an item is a taunt for whom it is shown on, and so is performed and not turned around.
pub fn is_taunt(item: &CatalogItem, class: TfClass) -> bool {
    item.slot_for(class).unwrap_or(item.slot) == ItemSlot::Taunt
}
