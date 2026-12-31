//! How far the reader is (`ProgressScreen.tsx`).

use kit::{Html, T, html};

use super::{Local, Msg, press};
use crate::engine::data::{PROGRESS, character};
use crate::engine::persistence::format_playtime;
use crate::engine::progress::{local as local_progress, merged, percentage};
use crate::engine::store::Store;
use crate::engine::types::Screen;

fn heading(words: &str) -> Html {
    html! { h2 class="text-xl font-semibold mb-4" style="font-family:var(--font-playfair, serif);color:#e8e0d0" { (words) } }
}

pub fn view(store: &Store, local: &Local, t: &T) -> Html {
    let state = &store.state;
    // The account's figures are never shown to someone signed out.
    let account = local.account.as_ref().filter(|_| state.is_logged_in);
    let progress = merged(local_progress(state), account);
    let percent = kit::js::short(percentage(&progress));
    let favorite = state.affinity.iter().filter(|(id, _)| character(id).is_some()).fold(
        None,
        |best: Option<(&String, f64)>, (id, a)| match best {
            Some((_, most)) if a.affinity <= most => best,
            _ => Some((id, a.affinity)),
        },
    );
    let favorite = favorite.and_then(|(id, _)| character(id)).map_or("—", |c| c.names.feminine.first.0);
    let stats = [
        (t.s("stat-poems-written", "Poems Written"), kit::js::short(progress.total_poems_written)),
        (t.s("stat-playtime", "Playtime"), format_playtime(progress.total_playtime)),
        (
            t.s("stat-chapters", "Chapters"),
            [progress.completed_chapters.len().to_string(), PROGRESS.chapters.len().to_string()].join("/"),
        ),
        (t.s("stat-favorite", "Favorite"), favorite.to_owned()),
    ];
    let mut acts: Vec<i64> = Vec::new();
    for chapter in PROGRESS.chapters.iter() {
        if !acts.contains(&(chapter.act as i64)) {
            acts.push(chapter.act as i64);
        }
    }
    kit::js::sort_few(&mut acts, |act| *act);
    let done = |list: &[String], id: &str| list.iter().any(|had| had == id);
    html! {
        div class="app-ground p-4 md:p-8 overflow-y-auto" data-key="progress" {
            div class="max-w-4xl mx-auto" {
                div class="mb-8" {
                    div class="flex items-center justify-between mb-4" {
                        h1 class="text-3xl md:text-4xl font-bold" style="font-family:var(--font-cinzel, serif);color:#e8e0d0" {
                            (t.s("your-journey", "Your Journey"))
                        }
                        button type="button" data-do=(press(Msg::Go(Screen::Menu)))
                            class="px-4 py-2 pointer-coarse:min-h-11 text-sm rounded transition-colors"
                            style="background-color:rgba(42, 34, 53, 0.6);border:1px solid rgba(196, 163, 90, 0.2);color:#a89888" {
                            (t.s("back", "Back"))
                        }
                    }
                    div class="mb-2 flex items-center gap-3" {
                        div class="flex-1 h-3 rounded-full overflow-hidden" style="background-color:rgba(42, 34, 53, 0.8)" {
                            div class="h-full rounded-full" style={ "background-color:#c4a35a;width:" (percent) "%" } {}
                        }
                        span class="text-sm font-semibold" style="color:#c4a35a" { (percent) "%" }
                    }
                    @if local.syncing {
                        p class="text-xs" style="color:#666" role="status" { (t.s("syncing-progress", "Syncing progress...")) }
                    }
                }
                div class="grid grid-cols-2 md:grid-cols-4 gap-3 mb-8" {
                    @for (label, value) in &stats {
                        div class="rounded-lg p-3 text-center"
                            style="background-color:rgba(42, 34, 53, 0.5);border:1px solid rgba(196, 163, 90, 0.1)" {
                            div class="text-lg font-bold" style="color:#c4a35a" { (value) }
                            div class="text-xs" style="color:#888" { (label) }
                        }
                    }
                }
                section class="mb-8" {
                    (heading(t.s("chapters-heading", "Chapters")))
                    @for act in &acts {
                        div class="mb-4" {
                            h3 class="text-sm mb-2" style="color:#c4a35a" { (t.with("act-label", "Act {{act}}", &[("act", act)])) }
                            div class="grid grid-cols-5 gap-2" {
                                @for ch in PROGRESS.chapters.iter().filter(|c| c.act as i64 == *act) {
                                    @let completed = done(&progress.completed_chapters, ch.id.0);
                                    div class="rounded p-2 text-center text-xs"
                                        style={ (if completed {
                                            "background-color:rgba(196, 163, 90, 0.15);border:1px solid rgba(196, 163, 90, 0.3);color:#e8e0d0"
                                        } else {
                                            "background-color:rgba(42, 34, 53, 0.4);border:1px solid rgba(255,255,255,0.05);color:#555"
                                        }) }
                                        title=(if completed { ch.title.0 } else { t.s("locked", "Locked") }) {
                                        @if completed {
                                            div style="color:#c4a35a" { "✓" }
                                            div class="truncate" { (ch.title.0) }
                                        } @else {
                                            div { "🔒" }
                                            div { (t.with("chapter-number", "Ch. {{number}}", &[("number", &kit::js::short(ch.number))])) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                section class="mb-8" {
                    (heading(t.s("character-routes-heading", "Character Routes")))
                    div class="grid grid-cols-1 md:grid-cols-2 gap-3" {
                        @for route in PROGRESS.routes.iter() {
                            @let bond = state.affinity.get(route.character_id.0);
                            @let complete = done(&progress.completed_routes, route.id.0);
                            @let started = bond.is_some_and(|a| a.route_started);
                            @let color = character(route.character_id.0).map_or("#666", |c| c.color.0);
                            @let muse = route.id.0 == "muse";
                            div class="rounded-lg p-4 flex items-center gap-4"
                                style={ "background-color:rgba(42, 34, 53, 0.5);border:1px solid "
                                    @if complete { (color) "60" } @else if started { (color) "30" }
                                    @else { "rgba(255,255,255,0.05)" } } {
                                div class="w-10 h-10 rounded-full flex items-center justify-center text-sm shrink-0" aria-hidden="true"
                                    style={ "background-color:" @if complete || started { (color) "25" } @else { "rgba(42, 34, 53, 0.8)" }
                                        ";border:2px solid " (if complete { color } else { "#333" })
                                        ";color:" (if complete { color } else { "#555" }) } {
                                    @if complete { "✓" } @else if started { "..." } @else { "?" }
                                }
                                div class="flex-1 min-w-0" {
                                    div class="font-semibold" style={ "color:" (if complete || started { "#e8e0d0" } else { "#666" }) } {
                                        (if muse && !started { "???" } else { route.name.0 })
                                    }
                                    div class="text-xs truncate" style="color:#888" {
                                        @if complete { (t.s("route-complete", "Route Complete")) }
                                        @else if started { (t.s("in-progress", "In Progress")) }
                                        @else if muse { (t.s("hidden-route", "Hidden Route")) }
                                        @else { (t.s("locked", "Locked")) }
                                    }
                                    @if let Some(bond) = bond.filter(|a| a.affinity > 0.0) {
                                        div class="mt-1 h-1.5 rounded-full overflow-hidden" style="background-color:rgba(42, 34, 53, 0.8)" {
                                            div class="h-full rounded-full" style={ "background-color:" (color) ";width:"
                                                (kit::js::short((bond.affinity / 1800.0 * 100.0).min(100.0))) "%" } {}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                section class="mb-8" {
                    (heading(&t.with("endings-heading", "Endings ({{unlocked}}/{{total}})", &[
                        ("unlocked", &progress.unlocked_endings.len()),
                        ("total", &PROGRESS.endings.len()),
                    ])))
                    div class="grid grid-cols-2 md:grid-cols-3 gap-3" {
                        @for ending in PROGRESS.endings.iter() {
                            @let unlocked = done(&progress.unlocked_endings, ending.id.0);
                            @let route = PROGRESS.routes.iter().find(|r| r.id.0 == ending.route.0);
                            @let color = route.and_then(|r| character(r.character_id.0)).map_or("#c4a35a", |c| c.color.0);
                            div class="rounded-lg p-3"
                                style={ "background-color:" (if unlocked { "rgba(196, 163, 90, 0.08)" } else { "rgba(42, 34, 53, 0.4)" })
                                    ";border:1px solid " @if unlocked { (color) "40" } @else { "rgba(255,255,255,0.05)" } } {
                                div class="text-sm font-semibold mb-1" style={ "color:" (if unlocked { "#e8e0d0" } else { "#555" }) } {
                                    (if unlocked { ending.name.0 } else { "???" })
                                }
                                div class="text-xs" style={ "color:" (if unlocked { "#a89888" } else { "#444" }) } {
                                    @if unlocked { (ending.description.0) }
                                    @else { (t.s("ending-not-discovered", "Ending not yet discovered")) }
                                }
                            }
                        }
                    }
                }
                @if !state.is_logged_in {
                    p class="text-center text-sm mt-4 mb-8" style="color:#666" {
                        (t.s("sign-in-to-save", "Sign in to save your progress to the cloud"))
                    }
                }
            }
        }
    }
}
