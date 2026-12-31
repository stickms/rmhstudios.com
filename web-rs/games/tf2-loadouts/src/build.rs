//! The builder's page: the classes, what can be done with the loadout, the player, the slots, and the picker beside
//! them or, where there is no room, over them.

use kit::{Html, act, html};
use tf2_loadout::api::Visibility;
use tf2_loadout::catalog::{Index, TfClass};
use tf2_loadout::loadout::{COSMETIC_SLOTS, MAX_COSMETIC_SLOTS, cosmetic_keys, taunt_keys};
use tf2_loadout::rules::Warning;
use tf2_loadout::worn::{InTaunt, effect, taunt, taunt_effect, taunt_weapon, worn};
use tf2_ui::{
    Btn, Header, Hue, Kind, Modal, Tab, Tabs, empty_note, header, icon, icons, panel_head, pill, t, tile_button,
};

use crate::bench::Bench;
use crate::player::{self, Look};
use crate::stage::Seen;
use crate::{Msg, Shared, class_name};

pub fn slot_name(key: &str) -> String {
    let t = t();
    if let Some(n) = key.strip_prefix("cosmetic") {
        return t.with("slot-cosmetic", "Cosmetic {{n}}", &[("n", &n)]).into();
    }
    if let Some(n) = key.strip_prefix("taunt") {
        return t.with("slot-taunt", "Taunt {{n}}", &[("n", &n)]).into();
    }
    match key {
        "primary" => t.s("slot-primary", "Primary"),
        "secondary" => t.s("slot-secondary", "Secondary"),
        "melee" => t.s("slot-melee", "Melee"),
        "building" => t.s("slot-building", "Sapper / Toolbox"),
        "pda" => t.s("slot-pda", "PDA"),
        "pda2" => t.s("slot-pda2", "PDA 2"),
        "action" => t.s("slot-action", "Action"),
        key => return key.into(),
    }
    .into()
}

/// Why the game would not do it.
pub fn warnings(all: &[Warning], index: &Index) -> Html {
    let t = t();
    let name = |id: i32| index.item(id).map_or_else(|| ["#", &id.to_string()].concat(), |item| item.name.clone());
    let line = |warning: &Warning| match *warning {
        Warning::TooMany(count) => t
            .count(
                "warn-limit",
                "{{count}} cosmetic equipped; the game allows {{limit}}.",
                "{{count}} cosmetics equipped; the game allows {{limit}}.",
                count as i64,
            )
            .replace("{{limit}}", &COSMETIC_SLOTS.to_string()),
        Warning::Overlap(a, b) => t
            .with(
                "warn-overlap",
                "{{a}} and {{b}} cover the same part of the body.",
                &[("a", &name(a)), ("b", &name(b))],
            )
            .into(),
        Warning::Twice(id) => {
            t.with("warn-duplicate", "{{item}} is equipped more than once.", &[("item", &name(id))]).into()
        }
        Warning::WrongClass(id) => {
            t.with("warn-class", "{{item}} cannot be used by this class.", &[("item", &name(id))]).into()
        }
    };
    html! {
        div role="status" class="rounded-app-sm border border-app-warning/50 bg-app-warning/10 p-2.5" {
            p class="flex items-center gap-1.5 text-xs font-semibold text-app-warning" {
                (icon(icons::ALERT_TRIANGLE, "size-4 shrink-0"))
                (t.s("not-possible", "Not possible in the game"))
            }
            ul class="mt-1.5 list-disc space-y-0.5 ps-5 text-xs text-app-text-muted" {
                @for warning in all { li { (line(warning)) } }
            }
        }
    }
}

/// What is said while the catalog is on its way, and when it did not come.
pub fn waiting(shared: &Shared) -> Html {
    let t = t();
    if shared.lost {
        return html! {
            p role="alert" class="arrive p-10 text-center text-sm text-app-danger" {
                (t.s("catalog-error", "Could not load the item catalog.")) " "
                button type="button" class="underline pointer-coarse:min-h-11" data-do=(act(&Msg::Again)) { (t.s("retry", "Retry")) }
            }
        };
    }
    html! { p role="status" class="p-10 text-center text-sm text-app-text-muted" { (t.s("catalog-loading", "Loading the item catalog…")) } }
}

pub fn page(bench: Option<&Bench>, shared: &Shared) -> Html {
    let t = t();
    let mine = html! {
        a href="/tf2/loadout/mine" class="inline-flex h-8 items-center gap-1.5 rounded-app-sm border border-app-border-bright px-3 text-xs font-semibold hover:bg-app-surface-hover pointer-coarse:h-11" {
            (icon(icons::FOLDER_OPEN, "size-4")) (t.s("my-loadouts", "My loadouts"))
        }
    };
    html! {
        // From `lg` on the page is as large as the window, and only its columns scroll.
        div class="app-page flex min-h-dvh flex-col bg-app-bg text-app-text lg:h-dvh lg:overflow-hidden" {
            (header(Header { title: t.s("loadout-title-v2", "TF2 Loadout Previewer"), back: ("/tf2", t.s("tf2-menu", "Team Fortress 2")), actions: mine, heading: true }))
            @match bench {
                Some(bench) => { (builder(bench, shared)) }
                None => { (waiting(shared)) }
            }
        }
        @if let Some(bench) = bench { (over(bench, shared)) }
    }
}

/// The dialogs, the lowest first.
fn over(bench: &Bench, shared: &Shared) -> Html {
    let t = t();
    html! {
        @if let Some(picker) = &bench.picker {
            @if !shared.wide {
                (Modal {
                    id: "sheet", title: &slot_name(&picker.key), about: t.s("sheet-desc", "Choose an item for this slot. Close the sheet when you are done."),
                    close: &act(&Msg::Shut), sheet: true, ..Modal::default()
                }.html(html! { div data-key={ (bench.class.word()) (picker.key) } class="-mx-4 -my-3" { (picker.view(bench, shared, true)) } }, None))
            }
            (picker.over(bench, shared))
        }
        @if let Some(form) = &bench.form { (form.view(bench.remote.is_some(), bench.saving.is_some(), shared)) }
        @if bench.chat.open { (bench.chat.view(bench, shared)) }
    }
}

fn builder(bench: &Bench, shared: &Shared) -> Html {
    let t = t();
    html! {
        main class="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-4 px-4 pb-16 pt-4 lg:min-h-0 lg:overflow-hidden lg:pb-4" {
            (bar(bench, shared))
            div class="grid gap-4 lg:min-h-0 lg:flex-1 lg:grid-cols-[minmax(0,24rem)_minmax(0,1fr)] lg:grid-rows-[minmax(0,1fr)]" {
                section aria-label=(t.s("loadout-slots", "Loadout slots")) class="flex min-w-0 flex-col gap-4 lg:min-h-0" {
                    (figure(bench, shared))
                    div class="flex flex-col gap-4 lg:min-h-0 lg:flex-1 lg:overflow-y-auto lg:overscroll-contain lg:pe-1" { (slots(bench)) }
                }
                @if shared.wide {
                    section aria-label=(t.s("item-picker", "Item picker"))
                        data-key={ "picker-" (bench.class.word()) (bench.selected().unwrap_or_default()) }
                        class="min-h-96 overflow-y-auto overscroll-contain rounded-app border border-app-border bg-app-bg-subtle lg:min-h-0" {
                        @match &bench.picker {
                            Some(picker) => { (picker.view(bench, shared, false)) }
                            None => { (empty_note(t.s("pick-a-slot", "Pick a slot on the left to choose an item for it."))) }
                        }
                    }
                }
            }
            p role="status" aria-live="polite" class="sr-only" { (bench.said) }
        }
    }
}

fn bar(bench: &Bench, shared: &Shared) -> Html {
    let t = t();
    let tabs = TfClass::ALL.map(|class| Tab {
        label: class_name(class),
        icon: None,
        count: None,
        press: act(&Msg::Class(class)),
        on: class == bench.class,
    });
    let saving = bench.saving.is_some();
    // A saved loadout stays its class's.
    let fixed = !bench.ready || bench.remote.is_some() || saving;
    let empty = bench.slots.0.is_empty();
    let kept = bench.remote.is_some() && !bench.dirty();
    html! {
        div class="flex flex-wrap items-center justify-between gap-3" {
            div class="max-w-full min-w-0" {
                (Tabs {
                    id: "class", label: t.s("class", "Class"), small: false, tabs: tabs.into(), open: shared.is_open("class"),
                    toggle: act(&Msg::Menu("class".into())), close: act(&Msg::Close),
                }.html_but(|at| fixed && TfClass::ALL[at] != bench.class))
            }
            div class="flex flex-wrap items-center gap-2" {
                @if let Some(remote) = &bench.remote {
                    span dir="auto" class="max-w-48 truncate text-sm font-semibold" { (remote.title) }
                    @match remote.visibility {
                        Visibility::Public => { (pill(Hue::Success, t.s("public", "Public"))) }
                        Visibility::Unlisted => { (pill(Hue::Info, t.s("unlisted", "Unlisted"))) }
                        Visibility::Private => {}
                    }
                    (Btn { kind: Kind::Ghost, icon: Some(icons::PLUS), text: t.s("new-loadout", "New"), press: act(&Msg::New), off: saving, ..Btn::default() }.html())
                    @if remote.visibility != Visibility::Private {
                        (Btn { icon: Some(icons::COPY), text: t.s("copy-link", "Copy link"), press: act(&Msg::Share), ..Btn::default() }.html())
                    }
                }
                (Btn { icon: Some(icons::SPARKLES), text: t.s("ai-open", "Ask AI"), press: act(&Msg::Assistant(true)), off: !bench.ready, ..Btn::default() }.html())
                (Btn { kind: Kind::Ghost, icon: Some(icons::ROTATE_CCW), text: t.s("reset-stock", "Stock"), press: act(&Msg::Stock), off: !bench.ready, ..Btn::default() }.html())
                (Btn { kind: Kind::Ghost, icon: Some(icons::TRASH_2), text: t.s("clear-all", "Clear"), press: act(&Msg::Clear), off: empty, ..Btn::default() }.html())
                (Btn {
                    kind: Kind::Primary, icon: Some(icons::SAVE),
                    text: if bench.remote.is_some() { t.s("save-changes", "Save changes") } else { t.s("save-loadout", "Save loadout") },
                    press: act(&Msg::Save), off: empty || kept, ..Btn::default()
                }.html())
            }
        }
    }
}

/// What the player has on, and does.
pub fn look<'a>(bench: &'a Bench, shared: &Shared) -> Look<'a> {
    let (index, slots) = (&bench.index, &bench.slots);
    let doing = bench.taunting.as_ref().and_then(|key| slots.get(key.as_str()));
    // Before anything is chosen the loadout's first taunt plays. Once a weapon is, the player stands with it.
    let first = if bench.held.is_none() { taunt(slots) } else { None };
    let item = doing.or(first).map(|entry| entry.item);
    // Only while the taunt is what is seen does it put the weapon away.
    let plays = item.filter(|id| bench.clip.is_none() && shared.clips.taunt(*id, bench.class).is_some());
    let weapon: Option<InTaunt> = plays.map(|id| taunt_weapon(index, id));
    Look {
        worn: worn(index, slots, &bench.cosmetics(), bench.held, weapon),
        taunt: item,
        effect: match doing {
            Some(entry) => effect(index, entry),
            None => first.and_then(|_| taunt_effect(index, slots)),
        },
        clip: bench.clip.as_deref(),
    }
}

pub fn stages(bench: &Bench, shared: &Shared) -> Vec<(&'static str, Seen)> {
    let mut out = vec![("player", player::seen(bench.class, &look(bench, shared), shared))];
    out.extend(bench.picker.iter().flat_map(|picker| picker.stages(bench, shared)));
    out
}

fn figure(bench: &Bench, shared: &Shared) -> Html {
    let high = "h-72 sm:h-80 lg:h-[clamp(13rem,34dvh,20rem)]";
    player::player("player", bench.class, &look(bench, shared), shared, high, player::clips(bench, shared))
}

fn slots(bench: &Bench) -> Html {
    let t = t();
    let cosmetics = bench.cosmetics();
    let rest: Vec<String> = std::iter::once("action".to_owned()).chain(taunt_keys()).collect();
    let more = html! {
        @if cosmetics.len() < MAX_COSMETIC_SLOTS {
            button type="button" data-key="add" data-do=(act(&Msg::AddSlot)) disabled[!bench.ready]
                class="flex aspect-square min-w-0 flex-col items-center justify-center gap-1 rounded-app-sm border border-dashed border-app-border text-xs text-app-text-dim hover:border-app-accent hover:text-app-text" {
                (icon(icons::PLUS, "size-5")) (t.s("add-cosmetic-slot", "Add slot"))
            }
        }
    };
    html! {
        @if !bench.warnings.is_empty() { div class="rounded-app border border-app-border bg-app-bg-subtle p-3" { (warnings(&bench.warnings, &bench.index)) } }
        (group(t.s("weapons", "Weapons"), &bench.weapons, bench, html! {}))
        (group(t.s("cosmetics", "Cosmetics"), &cosmetics, bench, more))
        (group(t.s("action-and-taunts", "Action & taunts"), &rest, bench, html! {}))
        p class="text-xs text-app-text-dim" {
            (t.with("catalog-source", "Items from {{source}}, updated automatically.", &[("source", &bench.index.catalog.source.label)]))
        }
    }
}

fn group(title: &str, keys: &[String], bench: &Bench, more: Html) -> Html {
    html! {
        div class="rounded-app border border-app-border bg-app-bg-subtle" {
            (panel_head(title, html! {}))
            div class="grid grid-cols-3 gap-2 p-3 sm:grid-cols-4 lg:grid-cols-2 xl:grid-cols-3" {
                @for key in keys { (cell(key, bench)) }
                (more)
            }
        }
    }
}

/// Whether an item of the loadout is part of a clash, which its slot then shows in yellow.
fn clashes(bench: &Bench, id: i32) -> bool {
    bench.warnings.iter().any(|warning| match *warning {
        Warning::Overlap(a, b) => id == a || id == b,
        Warning::Twice(item) => id == item,
        _ => false,
    })
}

fn cell(key: &str, bench: &Bench) -> Html {
    let t = t();
    let label = slot_name(key);
    let index = &bench.index;
    let entry = bench.slots.get(key);
    let item = entry.and_then(|entry| index.item(entry.item));
    let effect = entry.and_then(|entry| index.effect(entry.effect?));
    let on = bench.selected() == Some(key);
    let press = act(&Msg::Slot(key.into()));
    html! {
        div data-key=(key) class="flex min-w-0 flex-col gap-1" {
            span class="truncate text-[11px] font-semibold tracking-wider text-app-text-dim uppercase pointer-coarse:text-xs" { (label) }
            @match (entry, item) {
                (Some(entry), Some(item)) => {
                    @let clash = key.starts_with("cosmetic") && clashes(bench, item.id);
                    (tile_button(item, entry.paint.and_then(|id| index.paint(id)), &[&label, ": ", &item.name].concat(), &press, Some(on), clash))
                }
                _ => {
                    @let says = match entry {
                        Some(entry) => t.with("unknown-item-slot", "{{slot}}: item {{id}} (no longer in the game)", &[("slot", &label), ("id", &entry.item)]),
                        None => t.with("empty-slot", "{{slot}}: empty", &[("slot", &label)]),
                    };
                    @let edge = if on { "border-app-accent ring-2 ring-app-accent" } else { "border-app-border-bright" };
                    button type="button" data-do=(press) aria-pressed=(if on { "true" } else { "false" }) aria-label=(says) disabled[!bench.ready]
                        class={ "flex aspect-[5/4] w-full items-center justify-center rounded-app-sm border-2 border-dashed text-xs text-app-text-dim transition-[box-shadow] duration-(--app-duration-fast) hover:ring-2 hover:ring-app-border-bright " (edge) } {
                        @match entry {
                            Some(entry) => { "#" (entry.item) }
                            None => { (icon(icons::PLUS, "size-4")) }
                        }
                    }
                }
            }
            span class="min-h-4 truncate text-xs text-app-text-muted" {
                @if let Some(item) = item { (item.name) }
                @if let Some(effect) = effect { " · " (effect.name) }
            }
        }
    }
}

/// The cosmetic slots a loadout to look at has.
pub fn worn_keys(slots: &tf2_loadout::loadout::LoadoutSlots) -> Vec<String> {
    cosmetic_keys(slots, COSMETIC_SLOTS)
}
