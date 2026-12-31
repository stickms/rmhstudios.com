//! The editor frame both systems share (name, tabs, export, print), and the tabs both systems share: inventory, story
//! and the advisor.

use kit::{Cx, act, use_t};
use maud::{Html, html};
use serde::{Deserialize, Serialize};

use super::widgets::{self, PickerItem, S, V, tc};
use super::{
    AdviceMsg, App, Edit, Msg as Top, Route, Tab, build5e, buildpf, dialog, icons, markdown, rolls, sheet5e, sheetpf,
};
use crate::engine::advisor::AdvisorFailure;
use crate::engine::dnd5e as d5;
use crate::engine::formats::{EXPORTS, ExportFormat, export_character};
use crate::engine::pending::pending;
use crate::engine::pf2e as p2;
use crate::engine::recommend::{self, resolve_recommendation};
use crate::engine::store::SyncState;
use crate::engine::summary::system_label;
use crate::engine::types::*;

#[derive(Default)]
pub struct Editor {
    pub tab: Tab,
    pub export: bool,
    /// The level-up dialog: the class (5e) and what was typed into the die's box.
    pub level_up: Option<(String, String)>,
    /// The short rest dialog.
    pub rest: Option<sheet5e::Rest>,
    /// The recommendation whose rules are open: the turn and the row.
    open_rec: Option<(usize, usize)>,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Export,
    ExportAs(ExportFormat),
    LevelUp,
    LevelClass(String),
    LevelRoll(String),
    LevelApply,
    Rest,
    Recommendation(usize, usize),
    Apply(usize, usize),
    ChoosePortrait,
    RemovePortrait,
    Portrait(super::Portrait),
}

pub fn close_dialogs(app: &mut App) {
    if app.editor.rest.as_ref().is_some_and(|r| r.busy) {
        return;
    }
    app.editor.export = false;
    app.editor.level_up = None;
    app.editor.rest = None;
}

pub fn dialogs(app: &App) -> Html {
    let Some(c) = app.character() else { return html! {} };
    let t = tc();
    html! {
        @if app.editor.export {
            (dialog::shell("max-w-md", "rmhc-dialog-title", html! {
                (dialog::header(t.s("export.title", "Export character"), Some(t.s("export.body-v2",
                    "Choose a format. RMH Dungeons & Finders JSON keeps everything; Foundry exports also carry a full copy so they import back losslessly."))))
                ul class="flex flex-col" {
                    @for (format, _, systems) in EXPORTS {
                        @if systems.contains(&c.system()) {
                            li class="border-b border-app-border py-2 last:border-b-0" {
                                button type="button" data-slot="button" class=(widgets::cn(&widgets::btn(V::Ghost, S::Default), "w-full justify-start"))
                                    data-do=(act(&Top::Editor(Msg::ExportAs(format)))) {
                                    (icons::download("")) " " (export_label(format))
                                }
                            }
                        }
                    }
                }
            }))
        } @else if app.editor.level_up.is_some() {
            @match c {
                Character::Dnd5e(c) => (build5e::level_up(app, c)),
                Character::Pf2e(c) => (buildpf::level_up(c)),
            }
        } @else if let (Some(rest), Character::Dnd5e(c)) = (&app.editor.rest, c) {
            (sheet5e::rest_dialog(c, rest))
        }
    }
}

fn export_label(format: ExportFormat) -> &'static str {
    let t = tc();
    match format {
        ExportFormat::Native => t.s("export.native-v2", "RMH Dungeons & Finders JSON"),
        ExportFormat::Foundry => t.s("export.foundry", "Foundry VTT actor JSON"),
        ExportFormat::Pathbuilder => t.s("export.pathbuilder", "Pathbuilder 2e JSON"),
        ExportFormat::Markdown => t.s("export.markdown", "Markdown sheet"),
    }
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Top>) {
    let Some(c) = app.character().cloned() else { return };
    match msg {
        Msg::Export => app.editor.export = true,
        Msg::ExportAs(format) => {
            let file = super::with_env!(cx, env => export_character(&c, format, &mut env));
            match file {
                Ok(_file) => {
                    #[cfg(target_arch = "wasm32")]
                    cx.run(move |_| super::browser::download(&_file.filename, _file.mime, &_file.body));
                    app.editor.export = false;
                }
                Err(why) => app.toast(true, why, cx),
            }
        }
        Msg::LevelUp => {
            let class = c.as_dnd5e().and_then(|c| c.classes.first()).map(|k| k.class_id.clone()).unwrap_or_default();
            app.editor.level_up = Some((class, String::new()));
        }
        Msg::LevelClass(id) => {
            if let Some(l) = &mut app.editor.level_up {
                l.0 = id;
            }
        }
        Msg::LevelRoll(roll) => {
            if let Some(l) = &mut app.editor.level_up {
                l.1 = roll;
            }
        }
        Msg::LevelApply => {
            let Some((class, roll)) = app.editor.level_up.clone() else { return };
            let next = match &c {
                Character::Dnd5e(c) => build5e::levelled(c, &class, &roll).map(Character::Dnd5e),
                Character::Pf2e(c) => buildpf::levelled(c).map(Character::Pf2e),
            };
            if let Some(next) = next {
                app.editor.level_up = None;
                let turn = app.roster.put(next, cx.clock);
                app.schedule(turn, cx);
            }
        }
        Msg::Rest => app.editor.rest = Some(sheet5e::Rest::default()),
        Msg::Recommendation(turn, row) => {
            app.editor.open_rec = (app.editor.open_rec != Some((turn, row))).then_some((turn, row));
        }
        Msg::Apply(turn, row) => {
            let thread = app.advisor.thread(&c.id);
            let Some(rec) = thread.turns.get(turn).and_then(|t| t.recommendations.get(row)) else { return };
            let next = super::with_env!(cx, env => recommend::apply(rec, &c, &mut env));
            if next != c {
                let turn = app.roster.put(next, cx.clock);
                app.schedule(turn, cx);
            }
        }
        Msg::ChoosePortrait => {
            #[cfg(target_arch = "wasm32")]
            cx.run(|_| super::browser::click("input[data-file=portrait]"));
        }
        Msg::RemovePortrait => {
            let turn = app.roster.update(&c.id, cx.clock, |c| c.portrait = None);
            app.schedule(turn, cx);
        }
        Msg::Portrait((id, portrait)) => match portrait {
            Some(portrait) => {
                if app.roster.get(&id).is_some() {
                    let turn = app.roster.update(&id, cx.clock, |c| c.portrait = Some(portrait));
                    app.schedule(turn, cx);
                }
            }
            None => app.toast(true, tc().s("story.badImage", "That image could not be read."), cx),
        },
    }
}

fn subtitle(c: &Character) -> String {
    let t = tc();
    match c {
        Character::Dnd5e(c) => {
            let level = d5::total_level(c);
            let classes: Vec<String> = c
                .classes
                .iter()
                .map(|k| format!("{} {}", d5::class_of(&k.class_id).map_or(k.class_id.as_str(), |x| &x.name), k.level))
                .collect();
            if level > 0 && !classes.is_empty() {
                let species = d5::species_of(&c.species_id).map_or("", |s| &s.name);
                t.with(
                    "e5.subtitle",
                    "Level {{level}} {{species}} {{classes}}",
                    &[("level", &level), ("species", &species), ("classes", &classes.join(" / "))],
                )
                .into_owned()
            } else {
                t.s("e5.new", "New character — start on the Build tab").into()
            }
        }
        Character::Pf2e(c) => match p2::class_of(c) {
            Some(klass) => t
                .with(
                    "ep.subtitle",
                    "Level {{level}} {{heritage}} {{ancestry}} {{klass}}",
                    &[
                        ("level", &c.level),
                        ("heritage", &p2::heritage_of(c).map_or("", |h| &h.name)),
                        ("ancestry", &p2::ancestry_of(c).map_or("", |a| &a.name)),
                        ("klass", &&*klass.name),
                    ],
                )
                .into_owned(),
            None => t.s("e5.new", "New character — start on the Build tab").into(),
        },
    }
}

fn save_state(app: &App, id: &str) -> Html {
    let t = tc();
    let state = app.roster.sync_of(id);
    if state == SyncState::Error {
        return html! {
            span role="alert" class="inline-flex items-center gap-2 text-sm text-app-danger" {
                (icons::cloud_off("size-4"))
                (t.s("editor.saveFailed", "Not saved"))
                (widgets::button(V::Default, S::Sm, &Top::RetrySave(id.into()), html! { (t.s("app.retry", "Try again")) }))
            }
        };
    }
    let saved = state == SyncState::Saved;
    html! {
        span class="inline-flex items-center gap-1.5 font-mono text-xs text-app-text-muted" aria-live="polite" {
            @if saved { (icons::check("size-3.5")) " " (t.s("editor.saved", "Saved")) }
            @else { (icons::loader2("size-3.5")) " " (t.s("editor.saving", "Saving…")) }
        }
    }
}

pub fn view(app: &App, c: &Character) -> Html {
    let t = tc();
    let todo = pending(c);
    let tab = app.editor.tab;
    let can_level = match c {
        Character::Dnd5e(c) => !c.classes.is_empty() && d5::total_level(c) < 20,
        Character::Pf2e(c) => p2::class_of(c).is_some() && c.level < 20,
    };
    let party = matches!(&app.route, Route::Character { party: Some(_), .. });
    let name_label = t.s("editor.name", "Character name");
    html! {
        div class="flex flex-col gap-3" data-key=(c.id) {
            header class="flex flex-col gap-3 border-b border-app-border pb-3" {
                div class="rmhc-noprint flex flex-wrap items-center gap-2" {
                    (widgets::button(V::Ghost, S::Default,
                        &Top::Go(match &app.route {
                            Route::Character { party: Some(p), .. } if party => Route::Party { id: p.clone() },
                            _ => Route::Roster,
                        }),
                        html! { (icons::arrow_left("")) " " (t.s("editor.back", "All characters")) }))
                    span class="flex-1" {}
                    (save_state(app, &c.id))
                    @if can_level {
                        (widgets::button(V::Primary, S::Default, &Top::Editor(Msg::LevelUp),
                            html! { (icons::sparkles("")) " " (t.s("editor.levelUp", "Level up")) }))
                    }
                    (widgets::button(V::Default, S::Default, &Top::Editor(Msg::Export),
                        html! { (icons::download("")) " " (t.s("editor.export", "Export")) }))
                    (widgets::button(V::Ghost, S::Default, &Top::Print,
                        html! { (icons::printer("")) " " (t.s("editor.print", "Print or PDF")) }))
                }
                div class="flex flex-wrap items-end gap-3" {
                    div class="flex min-w-0 flex-1 flex-col gap-1" {
                        input data-slot="input" class=(widgets::cn(widgets::INPUT, "text-lg font-semibold").replace("sm:text-sm ", ""))
                            value=(c.name) placeholder=(t.s("editor.namePlaceholder", "Character name")) aria-label=(name_label)
                            data-input=(act(&Top::Edit(Edit::Name("$value".into()))));
                        p class="text-sm text-app-text-muted" {
                            (subtitle(c)) " · " span class="font-mono text-xs" { (system_label(c.system())) }
                        }
                    }
                }
                @if todo.build + todo.spells > 0 {
                    div class="rmhc-noprint flex flex-wrap items-center gap-x-3 gap-y-1 border-l-2 border-app-warning pl-3 text-sm text-app-text" role="status" {
                        @let spells = t.count("editor.pendingSpells", "{{count}} spell pick(s) still open", "{{count}} spell pick(s) still open", todo.spells.into());
                        span {
                            (icons::alert_triangle("mr-1.5 inline size-4 align-text-bottom text-app-warning"))
                            @if todo.build > 0 {
                                (t.count("editor.pendingBuild", "{{count}} build choice(s) still to make", "{{count}} build choice(s) still to make", todo.build.into()))
                                @if todo.spells > 0 { " · " (spells) }
                            } @else {
                                (spells)
                            }
                        }
                        @let target = if todo.build > 0 { Tab::Build } else { Tab::Spells };
                        @if tab != target {
                            (widgets::button(V::Ghost, S::Xs, &Top::Tab(target), html! { (t.s("editor.showPending", "Show me")) }))
                        }
                    }
                }
                div class="rmhc-noprint" { (tabs(tab, todo.build, todo.spells)) }
            }
            div role="tabpanel" id={ "rmhc-panel-" (tab.id()) } aria-labelledby={ "rmhc-tab-" (tab.id()) } data-key=(tab.id()) {
                (panel(app, c))
            }
        }
    }
}

fn tabs(current: Tab, build: i32, spells: i32) -> Html {
    let t = tc();
    html! {
        div data-slot="liquid-tabs-sheet" class="surface-field w-full min-w-0 max-w-full rounded-[var(--site-control-radius)]" {
            div role="tablist" data-slot="liquid-tabs" data-tab-size="default" data-tab-fit="content" data-tab-appearance="thumb"
                class="relative w-full min-w-0 p-1" aria-label=(t.s("editor.sections", "Character sections")) {
                @for tab in Tab::ALL {
                    @let active = tab == current;
                    @let label = match tab {
                        Tab::Build => t.s("tab.build", "Build"),
                        Tab::Sheet => t.s("tab.sheet", "Sheet"),
                        Tab::Spells => t.s("tab.spells", "Spells"),
                        Tab::Inventory => t.s("tab.inventory", "Inventory"),
                        Tab::Story => t.s("tab.story", "Story"),
                        Tab::Advisor => t.s("tab.advisor", "Advisor"),
                    };
                    @let badge = match tab { Tab::Build => build, Tab::Spells => spells, _ => 0 };
                    @let ink = if active { "text-[color:var(--app-text)]" } else { "text-[color:var(--app-text-muted)] hover:text-[color:var(--app-text)]" };
                    button type="button" role="tab" id={ "rmhc-tab-" (tab.id()) } aria-controls={ "rmhc-panel-" (tab.id()) }
                        aria-selected=(if active { "true" } else { "false" }) tabindex=(if active { "0" } else { "-1" })
                        data-tab-active=(if active { "true" } else { "false" }) data-do=(act(&Top::Tab(tab)))
                        class={ "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius,var(--site-control-radius))] font-medium whitespace-nowrap transition-colors duration-site-fast min-h-10 pointer-coarse:min-h-11 px-4.5 py-2.5 text-sm " (ink) } {
                        @if active {
                            span aria-hidden="true" data-tab-capsule="" class="absolute inset-0" {
                                span data-tab-thumb="" class="absolute inset-0 rounded-[var(--tab-radius,var(--site-control-radius))]" {}
                            }
                        }
                        span class="liquid-tabs__label relative z-1" { (label) }
                        @if badge > 0 {
                            span class="relative z-1 inline-flex min-w-5 items-center justify-center rounded-full bg-site-notify px-1.5 text-xs font-semibold text-site-notify-fg" { (badge) }
                        }
                    }
                }
            }
        }
    }
}

/// The strip's arrows: the next tab from the one shown.
#[cfg(target_arch = "wasm32")]
pub fn step(tab: Tab, by: i32) -> Tab {
    Tab::ALL[(tab as i32 + by).rem_euclid(Tab::ALL.len() as i32) as usize]
}

fn panel(app: &App, c: &Character) -> Html {
    match (app.editor.tab, c) {
        (Tab::Build, Character::Dnd5e(c)) => build5e::view(app, c),
        (Tab::Build, Character::Pf2e(c)) => buildpf::view(app, c),
        (Tab::Sheet, Character::Dnd5e(sheet)) => html! {
            (rolls::bar(app, c))
            (sheet5e::view(app, sheet, false))
        },
        (Tab::Sheet, Character::Pf2e(sheet)) => html! {
            (rolls::bar(app, c))
            (sheetpf::view(app, sheet, false))
        },
        (Tab::Spells, Character::Dnd5e(c)) => sheet5e::spells(app, c),
        (Tab::Spells, Character::Pf2e(c)) => sheetpf::spells(app, c),
        (Tab::Inventory, _) => inventory(app, c),
        (Tab::Story, _) => story(app, c),
        (Tab::Advisor, _) => advisor(app, c),
    }
}

// ── Inventory ───────────────────────────────────────────────────────────────────────────────────────────────────────

fn bulk_label(b: f64) -> String {
    if b == 0.0 {
        "—".into()
    } else if b < 1.0 {
        "L".into()
    } else {
        kit::js::short(b)
    }
}

/// The equipment list of a system, as the picker shows it.
fn catalog(c: &Character) -> Vec<PickerItem> {
    let item =
        |id: &str, name: &str, meta: String, text: String| PickerItem { id: id.into(), name: name.into(), meta, text };
    let join = |list: &[kit::data::Text]| list.iter().map(|t| &**t).collect::<Vec<_>>().join(", ");
    match c {
        Character::Dnd5e(_) => {
            let d = crate::engine::data::dnd5e();
            let weapons = d.weapons.iter().map(|w| {
                let range = w.range.as_ref().map(|r| format!(" · {r}")).unwrap_or_default();
                item(
                    &w.id,
                    &w.name,
                    format!("{} {} · {} {} · {}", w.category, w.kind, w.damage, w.damage_type, w.mastery),
                    format!("{}{range} · {}", join(&w.properties), w.cost),
                )
            });
            let armor = d.armor.iter().map(|a| {
                let cap = match a.dex_cap {
                    None => " + Dex".to_owned(),
                    Some(0) => String::new(),
                    Some(n) => format!(" + Dex (max {n})"),
                };
                let strength = a.strength.filter(|&s| s != 0).map(|s| format!("Str {s} · ")).unwrap_or_default();
                let stealth = if a.stealth_disadvantage { "Stealth disadvantage · " } else { "" };
                item(
                    &a.id,
                    &a.name,
                    format!("{} armor · AC {}{cap}", a.category, a.ac),
                    format!("{strength}{stealth}{}", a.cost),
                )
            });
            let gear = d.gear.iter().map(|g| {
                item(&g.id, &g.name, g.cost.to_string(), g.text.as_ref().map(ToString::to_string).unwrap_or_default())
            });
            weapons.chain(armor).chain(gear).collect()
        }
        Character::Pf2e(_) => {
            let d = crate::engine::data::pf2e();
            let weapons = d.weapons.iter().map(|w| {
                let range = w.range.filter(|&r| r != 0).map(|r| format!(" · range {r} ft")).unwrap_or_default();
                item(
                    &w.id,
                    &w.name,
                    format!("{} {} · {} {} · {}", w.category, w.kind, w.damage, w.damage_type, w.group),
                    format!(
                        "{} · hands {}{range} · bulk {} · {}",
                        join(&w.traits),
                        w.hands,
                        bulk_label(w.bulk),
                        w.price
                    ),
                )
            });
            let armor = d.armor.iter().map(|a| {
                let cap = a.dex_cap.map(|n| format!(" · Dex cap {n}")).unwrap_or_default();
                let strength = a.strength.map(|s| format!("Str +{s} · ")).unwrap_or_default();
                item(
                    &a.id,
                    &a.name,
                    format!("{} · +{} AC{cap}", a.category, a.ac_bonus),
                    format!(
                        "{strength}check {} · speed {} · {} · bulk {} · {}",
                        a.check_penalty,
                        a.speed_penalty,
                        join(&a.traits),
                        bulk_label(a.bulk),
                        a.price
                    ),
                )
            });
            let gear = d.gear.iter().map(|g| {
                item(
                    &g.id,
                    &g.name,
                    format!("{} · bulk {}", g.price, bulk_label(g.bulk)),
                    g.text.as_ref().map(ToString::to_string).unwrap_or_default(),
                )
            });
            weapons.chain(armor).chain(gear).collect()
        }
    }
}

fn form(body: Html) -> Html {
    html! { form class="mt-3 flex gap-2" { (body) } }
}

/// A field that is not the character's until its form is sent.
pub fn draft_input(app: &App, key: &str, placeholder: &str) -> Html {
    html! {
        input data-slot="input" class=(widgets::INPUT) value=(app.draft(key)) placeholder=(placeholder) aria-label=(placeholder)
            data-input=(act(&Top::Draft(key.into(), "$value".into())));
    }
}

fn number_input(class: &str, value: String, label: Option<&str>, msg: Edit) -> Html {
    html! {
        input data-slot="input" type="number" min="0" class=(widgets::cn(widgets::INPUT, class)) value=(value) aria-label=[label]
            data-input=(act(&Top::Edit(msg)));
    }
}

fn inventory(app: &App, c: &Character) -> Html {
    let t = tc();
    let load = match c {
        Character::Dnd5e(sheet) => {
            let carried: f64 = c.inventory.iter().map(|i| i.weight.unwrap_or(0.0) * i.quantity).sum();
            let max = d5::ability_scores(sheet)[Ability::Str] * 15;
            t.with(
                "e5.carry",
                "{{w}} / {{max}} lb",
                &[("w", &kit::js::short(f64::from(kit::js::round(carried * 10.0)) / 10.0)), ("max", &max)],
            )
            .into_owned()
        }
        Character::Pf2e(sheet) => {
            let bulk = p2::bulk(sheet);
            t.with("ep.bulk", "Bulk {{b}} / {{e}}", &[("b", &kit::js::short(bulk.carried)), ("e", &bulk.encumbered)])
                .into_owned()
        }
    };
    let coins: &[(&str, f64)] = &[
        ("pp", c.currency.pp),
        ("gp", c.currency.gp),
        ("ep", c.currency.ep),
        ("sp", c.currency.sp),
        ("cp", c.currency.cp),
    ];
    let owned: Vec<String> = c.inventory.iter().filter_map(|i| i.ref_id.clone()).filter(|x| !x.is_empty()).collect();
    let write_in = t.s("inv.customPlaceholder", "Write in an item");
    html! {
        div class="rmhc-columns" {
            div {
                (widgets::section(t.s("inv.carried", "Carried"), 0, "",
                    html! { span class="font-mono text-xs text-app-text-muted" { (load) } },
                    html! {
                        @if c.inventory.is_empty() {
                            (widgets::muted("", t.s("inv.empty", "Nothing carried yet. Add gear from the list or write an item in.")))
                        }
                        ul class="flex flex-col" {
                            @for i in &c.inventory {
                                li class="flex flex-wrap items-center gap-2 border-b border-app-border py-2 last:border-b-0" data-key=(i.id) {
                                    input data-slot="input" class=(widgets::cn(widgets::INPUT, "min-w-0 flex-1")) value=(i.name)
                                        aria-label=(t.s("inv.name", "Item name")) data-input=(act(&Top::Edit(Edit::ItemName(i.id.clone(), "$value".into()))));
                                    (number_input("w-20", kit::js::short(i.quantity), Some(t.s("inv.quantity", "Quantity")), Edit::ItemQuantity(i.id.clone(), "$value".into())))
                                    label class="inline-flex items-center gap-1.5 text-sm text-app-text-muted" {
                                        (widgets::checkbox(i.equipped, None, &Top::Edit(Edit::ItemEquipped(i.id.clone(), !i.equipped))))
                                        (t.s("inv.equipped", "Equipped"))
                                    }
                                    button type="button" class=(widgets::btn(V::Ghost, S::Icon)) data-do=(act(&Top::Edit(Edit::ItemRemove(i.id.clone()))))
                                        aria-label=(t.with("inv.remove", "Remove {{name}}", &[("name", &i.name)])) { (icons::trash2("")) }
                                }
                            }
                        }
                        (form(html! {
                            (draft_input(app, "item", write_in))
                            (widgets::submit(V::Default, &Top::Edit(Edit::ItemAdd), false, html! { (t.s("inv.add", "Add")) }))
                        }))
                    }))
                (widgets::section(t.s("inv.coins", "Coins"), 0, "", html! {}, html! {
                    div class="grid grid-cols-5 gap-2" {
                        @for (key, value) in coins {
                            @if *key != "ep" || c.system() == GameSystem::Dnd5e {
                                (widgets::field(&key.to_uppercase(), number_input("", kit::js::short(*value), None, Edit::Coin((*key).into(), "$value".into()))))
                            }
                        }
                    }
                }))
            }
            (widgets::section(t.s("inv.catalog", "Equipment list"), 0, "", html! {}, widgets::picker(
                "catalog", &catalog(c), &owned, app.picker_state("catalog"),
                t.s("inv.search", "Search weapons, armor and gear"), t.s("inv.noMatch", "No equipment matches."),
                |id| Top::Edit(Edit::ToggleCatalog(id.into())))))
        }
    }
}

// ── Story ───────────────────────────────────────────────────────────────────────────────────────────────────────────

fn text_area(label: &str, field: &str, value: &str, rows: u8) -> Html {
    widgets::field(
        label,
        html! {
            textarea data-slot="textarea" dir="auto" class=(widgets::TEXTAREA) rows=(rows) data-value=(value)
                data-input=(act(&Top::Edit(Edit::Text(field.into(), "$value".into())))) {}
        },
    )
}

fn story(app: &App, c: &Character) -> Html {
    let t = tc();
    let add_language = t.s("story.addLanguage", "Add a language");
    let portrait = c.portrait.as_ref().filter(|p| !p.is_empty());
    html! {
        div class="rmhc-columns" {
            div {
                (widgets::section(t.s("story.portrait", "Portrait"), 0, "", html! {}, html! {
                    div class="flex items-center gap-4" {
                        @if let Some(src) = portrait {
                            img src=(src) alt=(t.with("story.portraitAlt", "Portrait of {{name}}", &[("name", &c.name)]))
                                class="size-28 rounded-app border border-app-border object-cover";
                        } @else {
                            div class="size-28 rounded-app border border-app-border bg-app-bg-subtle" {}
                        }
                        div class="flex flex-col gap-2" {
                            (widgets::button(V::Default, S::Default, &Top::Editor(Msg::ChoosePortrait),
                                html! { (icons::image_up("")) " " (t.s("story.upload", "Upload image")) }))
                            @if portrait.is_some() {
                                (widgets::button(V::Ghost, S::Default, &Top::Editor(Msg::RemovePortrait),
                                    html! { (t.s("story.removePortrait", "Remove")) }))
                            }
                        }
                        input type="file" accept="image/png,image/jpeg,image/webp,image/gif" class="sr-only" tabindex="-1"
                            aria-hidden="true" data-file="portrait" data-for=(c.id);
                    }
                }))
                (widgets::section(t.s("story.identity", "Identity"), 0, "", html! {}, html! {
                    div class="flex flex-col gap-3" {
                        (widgets::field(t.s("story.player", "Player name"), html! {
                            input data-slot="input" class=(widgets::INPUT) value=(c.player_name)
                                data-input=(act(&Top::Edit(Edit::Text("playerName".into(), "$value".into()))));
                        }))
                        div class="flex min-w-0 flex-col gap-1 text-sm" {
                            span class="font-medium text-app-text-muted" { (t.s("story.languages", "Languages")) }
                            div class="flex flex-wrap gap-2" {
                                @for l in &c.languages {
                                    button type="button" data-slot="button" data-key=(l) class=(widgets::btn(V::Ghost, S::Xs))
                                        data-do=(act(&Top::Edit(Edit::RemoveLanguage(l.clone()))))
                                        aria-label=(t.with("story.removeLanguage", "Remove {{name}}", &[("name", l)])) { (l) " ×" }
                                }
                            }
                        }
                        form class="flex gap-2" {
                            (draft_input(app, "language", add_language))
                            (widgets::submit(V::Default, &Top::Edit(Edit::AddLanguage), false, html! { (t.s("inv.add", "Add")) }))
                        }
                    }
                }))
                (widgets::section(t.s("story.description", "Description"), 0, "", html! {}, html! {
                    div class="flex flex-col gap-3" {
                        (text_area(t.s("story.appearance", "Appearance"), "appearance", &c.appearance, 3))
                        (text_area(t.s("story.personality", "Personality, ideals, bonds and flaws"), "personality", &c.personality, 4))
                    }
                }))
            }
            div {
                (widgets::section(t.s("story.backstory", "Backstory"), 0, "", html! {},
                    text_area(t.s("story.backstory", "Backstory"), "backstory", &c.backstory, 10)))
                (widgets::section(t.s("story.notes", "Notes"), 0, "", html! {},
                    text_area(t.s("story.notes", "Notes"), "notes", &c.notes, 6)))
                (widgets::section(t.s("story.custom", "Homebrew and other books"), 0, "",
                    widgets::button(V::Default, S::Sm, &Top::Edit(Edit::AddCustom),
                        html! { (icons::plus("")) " " (t.s("story.addEntry", "Add entry")) }),
                    html! {
                        p class="mb-3 text-sm text-app-text-muted" {
                            (t.s("story.customHint", "Anything the built-in rules do not carry: a subclass, feat, item or spell from another book, or a GM ruling. It prints on the sheet and the advisor reads it."))
                        }
                        ul class="flex flex-col" {
                            @for e in &c.custom {
                                @let kind = e.kind.clone().unwrap_or_default();
                                li class="flex flex-col gap-2 border-b border-app-border py-3 last:border-b-0" data-key=(e.id) {
                                    div class="flex gap-2" {
                                        input data-slot="input" class=(widgets::INPUT) value=(e.name) placeholder=(t.s("story.entryName", "Name"))
                                            aria-label=(t.s("story.entryName", "Name")) data-input=(act(&Top::Edit(Edit::CustomName(e.id.clone(), "$value".into()))));
                                        input data-slot="input" class=(widgets::cn(widgets::INPUT, "w-36")) value=(kind) placeholder=(t.s("story.entryKind", "Kind"))
                                            aria-label=(t.s("story.entryKind", "Kind")) data-input=(act(&Top::Edit(Edit::CustomKind(e.id.clone(), "$value".into()))));
                                        button type="button" class=(widgets::btn(V::Ghost, S::Icon)) data-do=(act(&Top::Edit(Edit::CustomRemove(e.id.clone()))))
                                            aria-label=(t.s("story.removeEntry", "Remove entry")) { (icons::trash2("")) }
                                    }
                                    textarea data-slot="textarea" dir="auto" class=(widgets::TEXTAREA) rows="3" data-value=(e.text)
                                        aria-label=(t.s("story.entryText", "Rules text"))
                                        data-input=(act(&Top::Edit(Edit::CustomText(e.id.clone(), "$value".into())))) {}
                                }
                            }
                        }
                    }))
            }
        }
    }
}

// ── Advisor ─────────────────────────────────────────────────────────────────────────────────────────────────────────

fn advisor(app: &App, c: &Character) -> Html {
    let t = tc();
    let thread = app.advisor.thread(&c.id);
    let draft = app.draft("advisor");
    let (level_up, picks, items) = (
        t.s("advisor.q.levelUp", "What should I take when I level up?"),
        t.s("advisor.q.spellPicks", "Recommend spells for my character."),
        t.s("advisor.q.items", "What magic items and gear should I look for?"),
    );
    let check = t.s("advisor.q.check", "Check my sheet for rules mistakes.");
    let prompts = match c.system() {
        GameSystem::Dnd5e => vec![
            level_up,
            picks,
            items,
            t.s("advisor.q.feat", "Which feat or Ability Score Improvement fits my build best?"),
            t.s("advisor.q.multiclass", "Is a multiclass worth it for this character?"),
            t.s("advisor.q.spells", "Which spells should I prepare for a typical adventuring day?"),
            t.s("advisor.q.turn", "What does a strong turn in combat look like for me?"),
            check,
        ],
        GameSystem::Pf2e => vec![
            level_up,
            picks,
            items,
            t.s("advisor.q.pfFeats", "Which class and skill feats should I plan for the next few levels?"),
            t.s("advisor.q.archetype", "Which archetype dedication would suit this character?"),
            t.s("advisor.q.actions", "How should I spend my three actions each turn?"),
            t.s("advisor.q.pfSpells", "Which spells should I prepare or learn next?"),
            check,
        ],
    };
    let placeholder = t.s("advisor.placeholder", "Ask about your build, a rule, or your next level");
    html! {
        div class="flex flex-col gap-4" {
            (widgets::section(t.s("advisor.title", "Advisor"), 0, "", html! {}, html! {
                (widgets::muted("mb-3", t.s("advisor.introAny", "Ask anything: rules, builds, spells, items, tactics, backstory. The advisor reads your full sheet, including what your next level grants. Anything it recommends is listed with why; hover a name for the rules, and add it to your sheet in one click. Check its suggestions with your GM.")))
                div class="flex flex-wrap gap-2" {
                    @for p in prompts {
                        button type="button" data-slot="button" disabled[thread.busy] data-do=(act(&Top::Advice(AdviceMsg::Ask(p.into()))))
                            class=(widgets::cn(&widgets::btn(V::Default, S::Sm), "h-auto min-h-9 max-w-full whitespace-normal py-1.5 text-left")) { (p) }
                    }
                }
            }))
            ol class="flex flex-col gap-4" aria-live="polite" {
                @for (i, x) in thread.turns.iter().enumerate() {
                    @let mine = x.role == "user";
                    li data-key=(i) class=(if mine { "border-l-2 border-app-accent pl-3" } else { "border-l-2 border-app-border pl-3" }) {
                        p class="mb-1 font-mono text-xs text-app-text-muted" {
                            @if mine { (t.s("advisor.you", "You")) } @else { (t.s("advisor.name", "Advisor")) }
                        }
                        @if mine {
                            p class="text-sm text-app-text" { (x.content) }
                        } @else {
                            div class="rmhc-markdown text-sm leading-relaxed text-app-text" { (markdown::markdown(&x.content)) }
                            @if !x.recommendations.is_empty() { (recommendations(app, c, i, &x.recommendations)) }
                        }
                    }
                }
                @if thread.busy {
                    li class="text-sm text-app-text-muted" { (t.s("advisor.thinking", "Reading your sheet…")) }
                }
            }
            @if let Some(error) = thread.error {
                p role="alert" class="text-sm text-app-danger" {
                    @match error {
                        AdvisorFailure::Limited => (t.s("advisor.limited", "Too many questions in a row. Wait a minute and ask again.")),
                        AdvisorFailure::Unavailable => (t.s("advisor.unavailable", "The advisor is unavailable right now.")),
                        AdvisorFailure::Failed => (t.s("advisor.failed", "The advisor could not answer. Try again.")),
                    }
                }
            }
            form class="flex flex-col gap-2" {
                textarea data-slot="textarea" dir="auto" class=(widgets::TEXTAREA) rows="3" maxlength=(crate::engine::summary::limits::QUESTION)
                    data-value=(draft) data-enter="" data-input=(act(&Top::Draft("advisor".into(), "$value".into())))
                    placeholder=(placeholder) aria-label=(placeholder) {}
                div class="flex justify-end gap-2" {
                    @if !thread.turns.is_empty() {
                        (widgets::button_off(V::Ghost, S::Default, &Top::Advice(AdviceMsg::Clear), thread.busy,
                            html! { (t.s("advisor.clear", "Clear")) }))
                    }
                    (widgets::submit(V::Primary, &Top::Advice(AdviceMsg::Send), thread.busy || draft.trim().is_empty(),
                        html! { (icons::send("")) " " (t.s("advisor.ask", "Ask")) }))
                }
            }
        }
    }
}

const PREVIEW_CHARS: usize = 280;

fn recommendations(app: &App, c: &Character, turn: usize, recs: &[recommend::Recommendation]) -> Html {
    let t = tc();
    html! {
        div class="mt-3" {
            p class="mb-1 text-sm font-medium text-app-text-muted" { (t.s("rec.title", "Recommended")) }
            ul class="flex flex-col" {
                @for (i, rec) in recs.iter().enumerate() {
                    @let r = resolve_recommendation(rec, c);
                    @let expanded = app.editor.open_rec == Some((turn, i));
                    li class="border-b border-app-border py-2.5 last:border-b-0" data-key=(i) {
                        div class="flex flex-wrap items-start gap-x-3 gap-y-2" {
                            div class="flex min-w-0 flex-1 flex-col gap-1" {
                                div class="flex flex-wrap items-center gap-2" {
                                    @if let Some(details) = &r.details {
                                        @let more = if details.text.chars().count() > PREVIEW_CHARS { "…" } else { "" };
                                        @let preview: String = details.text.chars().take(PREVIEW_CHARS).collect();
                                        button type="button" aria-expanded=(if expanded { "true" } else { "false" })
                                            title={ (details.meta) "\n\n" (preview) (more) }
                                            data-do=(act(&Top::Editor(Msg::Recommendation(turn, i))))
                                            class="inline-flex items-center gap-1 rounded-app-sm text-left text-sm font-semibold text-app-text underline decoration-dotted underline-offset-4 hover:decoration-solid" {
                                            (details.title)
                                            (icons::chevron_down(if expanded { "size-3.5 transition-transform duration-150 rotate-180" } else { "size-3.5 transition-transform duration-150" }))
                                        }
                                    } @else {
                                        span class="text-sm font-semibold text-app-text" { (rec.name) }
                                    }
                                    span class="rounded-app-sm border border-app-border px-1.5 py-0.5 font-mono text-caption text-app-text-muted" { (kind_label(&rec.kind)) }
                                    @if r.details.is_none() {
                                        span class="font-mono text-caption text-app-text-muted" { (t.s("rec.notInData", "not in the built-in rules")) }
                                    }
                                }
                                @if !rec.why.is_empty() {
                                    p class="text-sm text-app-text" {
                                        span class="font-medium text-app-text-muted" { (t.s("rec.why", "Why:")) " " }
                                        (rec.why)
                                    }
                                }
                            }
                            @if let Some(action) = &r.action {
                                @if action.done {
                                    span class="inline-flex items-center gap-1 text-sm text-app-success" { (icons::check("size-4")) " " (t.s("rec.added", "Added")) }
                                } @else {
                                    (widgets::button(V::Default, S::Sm, &Top::Editor(Msg::Apply(turn, i)), html! {
                                        (icons::plus("")) " "
                                        @match action.label {
                                            "add-spell" => (t.s("rec.addSpell", "Add spell")),
                                            "add-item" => (t.s("rec.addItem", "Add to inventory")),
                                            "add-feat" => (t.s("rec.addFeat", "Add feat")),
                                            _ => (t.s("rec.addNote", "Add as note")),
                                        }
                                    }))
                                }
                            }
                        }
                        @if expanded && let Some(details) = &r.details {
                            div class="mt-2 border-l-2 border-app-border pl-3" {
                                p class="font-mono text-xs text-app-text-muted" { (details.meta) }
                                p class="rmhc-prose mt-1 text-sm text-app-text-muted" { (details.text) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn kind_label(kind: &str) -> &str {
    let t = use_t("c-rmhcharacters");
    match kind {
        "spell" => t.s("rec.kind.spell", "Spell"),
        "feat" => t.s("rec.kind.feat", "Feat"),
        "item" => t.s("rec.kind.item", "Item"),
        "weapon" => t.s("rec.kind.weapon", "Weapon"),
        "armor" => t.s("rec.kind.armor", "Armor"),
        "class" => t.s("rec.kind.class", "Class"),
        "subclass" => t.s("rec.kind.subclass", "Subclass"),
        "species" => t.s("rec.kind.species", "Species"),
        "ancestry" => t.s("rec.kind.ancestry", "Ancestry"),
        "heritage" => t.s("rec.kind.heritage", "Heritage"),
        "background" => t.s("rec.kind.background", "Background"),
        "archetype" => t.s("rec.kind.archetype", "Archetype"),
        "other" => t.s("rec.kind.other", "Option"),
        other => other,
    }
}
