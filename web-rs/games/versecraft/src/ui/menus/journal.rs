//! The poems written (`PoemJournal.tsx`).

use kit::{Html, T, html};

use super::{Local, Msg, press, web};
use crate::engine::data::character;
use crate::engine::store::Store;
use crate::engine::types::Settings;

fn grade_color(grade: &str) -> &'static str {
    match grade {
        "S" => "#FFD700",
        "A" => "#4CAF50",
        "B" => "#2196F3",
        "C" => "#FF9800",
        "D" => "#F44336",
        _ => "#666666",
    }
}

/// `getCharacterFirstName`.
fn first_name(c: &'static crate::engine::tables::Character, settings: &Settings) -> &'static str {
    let shown = settings.character_presentations.get(c.id.0).filter(|p| !p.is_empty());
    match shown.map_or(c.default_presentation.0, String::as_str) {
        "masculine" => c.names.masculine.first.0,
        "nonbinary" => c.names.nonbinary.first.0,
        _ => c.names.feminine.first.0,
    }
}

pub fn view(store: &Store, local: &Local, t: &T) -> Html {
    let poems = &store.state.poem_history;
    let chosen = local.poem.as_ref().and_then(|id| poems.iter().find(|p| p.id == *id));
    html! {
        div class="flex flex-col app-ground" data-key="journal" {
            div class="flex items-center justify-between p-4"
                style="background-color:rgba(26, 21, 32, 0.9);border-bottom:1px solid rgba(196, 163, 90, 0.15)" {
                h2 class="text-xl" style="font-family:var(--font-cinzel, serif);color:#c4a35a" {
                    (t.s("poem-journal", "Poem Journal"))
                }
                button type="button" data-do=(press(Msg::Back))
                    class="text-sm px-4 py-1.5 pointer-coarse:min-h-11 rounded transition-colors"
                    style="background-color:rgba(42, 34, 53, 0.6);border:1px solid rgba(196, 163, 90, 0.15);color:#a89888" {
                    (t.s("close", "Close"))
                }
            }
            div class="flex-1 flex flex-col md:flex-row" {
                div class="w-full md:w-72 p-3 space-y-1 overflow-y-auto md:border-e" style="border-color:rgba(196, 163, 90, 0.1)" {
                    @if poems.is_empty() {
                        p class="text-sm text-center py-8" style="color:#555" { (t.s("no-poems-yet", "No poems written yet.")) }
                    }
                    @for poem in poems {
                        @let on = chosen.is_some_and(|c| c.id == poem.id);
                        @let color = grade_color(&poem.grade);
                        button type="button" class="w-full text-start px-3 py-2 rounded transition-colors" data-key=(poem.id)
                            aria-pressed=(if on { "true" } else { "false" }) data-do=(press(Msg::Poem(poem.id.clone())))
                            style={ "background-color:" (if on { "rgba(196, 163, 90, 0.15)" } else { "rgba(42, 34, 53, 0.4)" })
                                ";border:1px solid " (if on { "rgba(196, 163, 90, 0.4)" } else { "transparent" }) } {
                            div class="flex items-center gap-2 mb-1" {
                                span class="text-xs font-bold px-1.5 py-0.5 rounded"
                                    style={ "background-color:" (color) "20;color:" (color) } { (poem.grade) }
                                span class="text-xs" style="color:#666" { (web::date(poem.timestamp)) }
                            }
                            p class="text-sm truncate italic" style="color:#a89888;font-family:var(--font-playfair, serif)" {
                                (poem.text.chars().take(60).collect::<String>())
                                @if poem.text.chars().count() > 60 { "..." }
                            }
                        }
                    }
                }
                div class="flex-1 p-4 md:p-6" {
                    @if let Some(poem) = chosen {
                        div data-key=(poem.id) {
                            div class="rounded-lg p-6 mb-4"
                                style="background-color:rgba(245, 240, 232, 0.05);border:1px solid rgba(196, 163, 90, 0.15)" {
                                p class="text-lg leading-relaxed italic text-center"
                                    style="font-family:var(--font-playfair, serif);color:#e8e0d0;white-space:pre-line" { (poem.text) }
                            }
                            div class="flex items-center gap-4 mb-4" {
                                span class="text-3xl font-bold"
                                    style={ "color:" (grade_color(&poem.grade)) ";font-family:var(--font-cinzel, serif)" } {
                                    (poem.grade)
                                }
                                div {
                                    p class="text-xs" style="color:#666" { (poem.puzzle_type.replace('_', " ")) " | " (poem.chapter) }
                                    p class="text-xs" style="color:#555" { (web::date_time(poem.timestamp)) }
                                }
                            }
                            (scores(&poem.scores.0, &store.state.settings))
                        }
                    } @else {
                        p class="text-sm text-center py-12" style="color:#555" {
                            (t.s("select-poem-prompt", "Select a poem to view details."))
                        }
                    }
                }
            }
        }
    }
}

fn scores(scores: &[(String, f64)], settings: &Settings) -> Html {
    let mut ranked: Vec<(&str, f64)> = scores.iter().map(|(id, s)| (id.as_str(), *s)).collect();
    // Highest first, equals as they were.
    kit::js::sort_few(&mut ranked, |(_, s)| -((*s * 1000.0) as i64));
    html! {
        div class="space-y-2" {
            @for (id, score) in ranked {
                @if let Some(c) = character(id) {
                    @let name = first_name(c, settings);
                    div class="flex items-center gap-2" {
                        div class="w-5 h-5 rounded-full flex items-center justify-center text-xs flex-shrink-0"
                            style={ "background-color:" (c.color.0) "40;color:" (c.accent_color.0) } {
                            (name.chars().take(1).collect::<String>())
                        }
                        span class="text-xs w-16" style="color:#a89888" { (name) }
                        div class="flex-1 h-1.5 rounded-full overflow-hidden" style="background-color:rgba(26, 21, 32, 0.8)" {
                            div class="h-full w-full origin-left rtl:origin-right transition-[transform,background-color]"
                                style={ "transform:scaleX(" (kit::js::short(score / 100.0)) ");background-color:" (c.color.0) } {}
                        }
                        span class="text-xs w-8 text-end" style="color:#a89888" { (kit::js::short(score)) }
                    }
                }
            }
        }
    }
}
