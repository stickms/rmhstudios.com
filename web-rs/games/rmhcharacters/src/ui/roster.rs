//! The roster (the app's main menu): every character on the account, new, import, export all and exit.

use kit::{Cx, act, use_t};
use maud::{Html, html};

use super::widgets::{self, S, V, tc};
use super::{App, Import, ImportMsg, Msg, Route, dialog, icons, summary, with_env};
use crate::engine::formats::{dedupe_ids, import_text};
use crate::engine::pending::pending;
use crate::engine::summary::system_label;
use crate::engine::types::*;

fn row_skeleton(i: usize) -> Html {
    let width = format!("inline-size:{}rem", 9 + (i * 5) % 6);
    html! {
        li aria-hidden="true" class="flex items-center gap-3 border-b border-app-border py-3" {
            span class="flex min-w-0 flex-1 items-center gap-3 py-1" {
                (widgets::skeleton("size-12 shrink-0"))
                span class="flex min-w-0 flex-1 flex-col" {
                    span class="flex h-[1lh] items-center text-base" {
                        div data-slot="skeleton" class="rounded-site-sm bg-site-bg-subtle h-[0.72em]" style=(width) {}
                    }
                    span class="flex h-[1lh] items-center text-sm" { (widgets::skeleton("h-[0.72em] w-40")) }
                    span class="flex h-[1lh] items-center text-xs" { (widgets::skeleton("h-[0.72em] w-16")) }
                }
            }
            (widgets::skeleton("size-9 shrink-0"))
            (widgets::skeleton("size-9 shrink-0"))
        }
    }
}

pub fn view(app: &App, loading: bool) -> Html {
    let t = tc();
    let characters = &app.roster.characters;
    let migrated = app.roster.migrated;
    html! {
        div class="flex flex-col gap-6" {
            header class="flex flex-col gap-2 border-b border-app-border pb-4" {
                div class="flex items-start justify-between gap-3" {
                    h1 class="text-2xl font-semibold text-app-text" { (t.s("title-v2", "RMH Dungeons & Finders")) }
                    (widgets::exit())
                }
                p class="max-w-2xl text-sm text-app-text-muted" {
                    (t.s("intro", "Build and run characters for D&D 5e (2024 rules) and Pathfinder 2e (Remaster). Every number is computed from the rules, the advisor answers questions about your build, and characters move in and out as Foundry VTT, Pathbuilder, D&D Beyond or Markdown."))
                }
                div class="flex flex-wrap gap-2 pt-2" {
                    (widgets::button_off(V::Primary, S::Default, &Msg::Create(GameSystem::Dnd5e), loading,
                        html! { (icons::plus("")) " " (t.s("roster.new5e", "New D&D 5e character")) }))
                    (widgets::button_off(V::Default, S::Default, &Msg::Create(GameSystem::Pf2e), loading,
                        html! { (icons::plus("")) " " (t.s("roster.newPf2e", "New Pathfinder 2e character")) }))
                    (widgets::button_off(V::Default, S::Default, &Msg::Go(Route::Parties), !app.signed_in,
                        html! { (icons::users("")) " " (use_t("character-party").s("parties.open", "Parties")) }))
                    (widgets::button_off(V::Ghost, S::Default, &Msg::Import(ImportMsg::Open), loading,
                        html! { (icons::file_up("")) " " (t.s("roster.import", "Import")) }))
                    @if !characters.is_empty() {
                        (widgets::button(V::Ghost, S::Default, &Msg::ExportAll,
                            html! { (icons::download("")) " " (t.s("roster.exportAll", "Export all")) }))
                    }
                }
            }
            @if migrated > 0 {
                p role="status" class="border-s-2 border-app-accent ps-3 text-sm text-app-text" {
                    (t.count("roster.migrated", "Moved {{count}} character(s) from this browser to your account.",
                        "Moved {{count}} character(s) from this browser to your account.", migrated as i64))
                }
            }
            @if loading {
                div role="status" aria-busy="true" {
                    span class="sr-only" { (t.s("app.loading", "Loading your characters…")) }
                    ul aria-hidden="true" class="flex flex-col" { @for i in 0..3 { (row_skeleton(i)) } }
                }
            } @else if characters.is_empty() {
                div class="flex flex-col items-start gap-2 py-8" {
                    p class="text-base font-medium text-app-text" { (t.s("roster.emptyTitle", "No characters yet")) }
                    p class="text-sm text-app-text-muted" {
                        (t.s("roster.emptyAccount", "Start one above, or import a file from another tool. Characters are saved to your account and open on any device."))
                    }
                }
            } @else {
                ul class="flex flex-col" { @for c in characters { (row(c)) } }
            }
        }
    }
}

fn row(c: &Character) -> Html {
    let t = tc();
    let p = pending(c);
    let to_finish = p.build + p.spells;
    html! {
        li class="flex items-center gap-3 border-b border-app-border py-3" data-key=(c.id) {
            button type="button" data-do=(act(&Msg::Go(Route::Character { id: c.id.clone(), party: None })))
                class="-my-1 -ms-2 flex min-w-0 flex-1 items-center gap-3 rounded-app py-1 ps-2 pe-3 text-start transition-[background-color] duration-100 hover:bg-app-surface-hover" {
                @if let Some(portrait) = c.portrait.as_ref().filter(|p| !p.is_empty()) {
                    img src=(portrait) alt="" class="size-12 shrink-0 rounded-app-sm border border-app-border object-cover";
                } @else {
                    span class="flex size-12 shrink-0 items-center justify-center rounded-app-sm border border-app-border bg-app-bg-subtle" {
                        (icons::user_round("size-5 text-app-text-muted"))
                    }
                }
                span class="flex min-w-0 flex-col" {
                    span class="truncate text-base font-medium text-app-text" {
                        @if c.name.is_empty() { (t.s("roster.unnamed", "Unnamed character")) } @else { (c.name) }
                    }
                    span class="truncate text-sm capitalize text-app-text-muted" { (summary(c)) }
                    span class="flex flex-wrap items-center gap-x-2 font-mono text-xs text-app-text-muted" {
                        (system_label(c.system()))
                        @if to_finish > 0 {
                            span class="inline-flex items-center gap-1 font-sans font-medium text-app-warning" {
                                (icons::alert_triangle("size-3"))
                                (t.count("roster.toFinish", "{{count}} to finish", "{{count}} to finish", to_finish.into()))
                            }
                        }
                    }
                }
            }
            button type="button" class=(widgets::btn(V::Ghost, S::Icon)) data-do=(act(&Msg::Duplicate(c.id.clone())))
                aria-label=(t.with("roster.duplicate", "Duplicate {{name}}", &[("name", &c.name)])) { (icons::copy("")) }
            button type="button" class=(widgets::btn(V::Ghost, S::Icon)) data-do=(act(&Msg::AskDelete(c.id.clone())))
                aria-label=(t.with("roster.delete", "Delete {{name}}", &[("name", &c.name)])) { (icons::trash2("")) }
        }
    }
}

pub fn import_dialog(app: &App) -> Html {
    let t = tc();
    let Some(import) = &app.import else { return html! {} };
    let paste = app.draft("paste");
    let paste_label = t.s("import.paste", "Or paste JSON here");
    dialog::shell(
        "max-w-lg",
        "rmhc-dialog-title",
        html! {
            (dialog::header(t.s("import.title", "Import characters"), Some(t.s("import.formats-v2",
                "Reads RMH Dungeons & Finders, Foundry VTT (dnd5e and pf2e), Pathbuilder 2e and D&D Beyond JSON."))))
            div class="rmhc-drop flex flex-col items-center gap-2 rounded-app border border-dashed border-app-border p-6 text-center"
                data-over=(if import.over { "true" } else { "false" }) data-drop="" role="region"
                aria-label=(t.s("import.dropZone", "File drop area")) {
                (icons::upload("size-6 text-app-text-muted"))
                p class="text-sm text-app-text-muted" { (t.s("import.drop", "Drop a file here, or")) }
                (widgets::button(V::Default, S::Default, &Msg::Import(ImportMsg::Choose), html! { (t.s("import.choose", "Choose file")) }))
                input type="file" accept=".json,application/json" class="sr-only" tabindex="-1" aria-hidden="true" data-file="import";
            }
            textarea data-slot="textarea" dir="auto" class=(widgets::TEXTAREA) rows="4" placeholder=(paste_label) aria-label=(paste_label)
                data-value=(paste) data-input=(act(&Msg::Draft("paste".into(), "$value".into()))) {}
            @if !import.error.is_empty() { p role="alert" class="text-sm text-app-danger" { (import.error) } }
            (dialog::footer(html! {
                (widgets::button(V::Ghost, S::Default, &Msg::Import(ImportMsg::Close), html! { (t.s("common.cancel", "Cancel")) }))
                (widgets::button_off(V::Primary, S::Default, &Msg::Import(ImportMsg::Pasted), paste.trim().is_empty(),
                    html! { (t.s("import.pasteAction", "Import pasted JSON")) }))
            }))
        },
    )
}

pub fn import(app: &mut App, msg: ImportMsg, cx: &mut Cx<Msg>) {
    let t = tc();
    match msg {
        ImportMsg::Open => app.import = Some(Import { over: false, error: String::new() }),
        ImportMsg::Close => app.import = None,
        ImportMsg::Choose => {
            #[cfg(target_arch = "wasm32")]
            cx.run(|_| super::browser::click("input[data-file=import]"));
        }
        ImportMsg::Over(over) => {
            if let Some(import) = &mut app.import {
                import.over = over;
            }
        }
        ImportMsg::Pasted => {
            let text = app.draft("paste").to_owned();
            read(app, &text, cx);
        }
        ImportMsg::File(text) => read(app, &text, cx),
        ImportMsg::TooBig => error(app, t.s("import.tooBig", "That file is larger than 8 MB.")),
        ImportMsg::Unread => error(app, t.s("import.failed", "That file could not be read.")),
    }
}

fn error(app: &mut App, text: &str) {
    if let Some(import) = &mut app.import {
        import.over = false;
        import.error = text.into();
    }
}

fn read(app: &mut App, text: &str, cx: &mut Cx<Msg>) {
    if app.import.is_none() {
        return;
    }
    let result = with_env!(cx, env => import_text(text, &mut env));
    let result = match result {
        Ok(result) => result,
        Err(why) => return error(app, why),
    };
    let list = with_env!(cx, env => dedupe_ids(result.characters, &app.roster.characters, &mut env));
    let only = (list.len() == 1).then(|| list[0].id.clone());
    let count = list.len();
    for turn in app.roster.add(list) {
        app.schedule(turn, cx);
    }
    const DONE: &str = "Imported {{count}} character(s) from {{source}}.";
    let said = tc().count("import.done", DONE, DONE, count as i64).replace("{{source}}", &result.source);
    app.toast(false, said, cx);
    app.drafts.remove("paste");
    app.import = None;
    if let Some(id) = only {
        app.go(Route::Character { id, party: None }, cx);
    }
}
