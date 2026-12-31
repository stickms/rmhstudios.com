//! `GeneratedPoemMoment.tsx`, `PoemPresentation.tsx` and `ChapterSummary.tsx`.

use kit::{Html, T, act, html};

use super::dialogue::first_name;
use super::{Msg, Versecraft};
use crate::engine::data::{self, PROGRESS, character};
use crate::engine::json::number;
use crate::engine::persistence::format_playtime;
use crate::engine::store::Act;
use crate::engine::{progress, rules, scoring, sprites};

pub fn moment(game: &Versecraft) -> Html {
    let state = &game.store.state;
    let Some(poem) = &state.current_gen_poem else {
        return html! {
            div class="flex items-center justify-center app-ground" {
                button type="button" class="px-5 py-2 min-h-11 rounded" style="color:#c4a35a" data-do=(act(&Msg::Do(Act::AdvanceChapter))) { "Continue →" }
            }
        };
    };
    let who = state.world.as_ref().and_then(|w| w.character(&poem.character_id));
    let accent = who.map_or("#c4a35a", |c| c.color.as_str());
    let emotion = match &game.given {
        Some((score, _)) if *score >= 68.0 => "happy",
        Some(_) => "thoughtful",
        None => "neutral",
    };
    let sprite = who.and_then(|c| sprites::sprite_url(&c.pack_id, emotion));
    let chosen = &game.picked;
    let text = rules::composed(poem, chosen);
    let (fewest, most) = rules::POEM_WORDS;
    let enough = chosen.len() >= fewest;
    html! {
        div class="relative min-h-[100dvh] flex flex-col items-center-safe px-4 py-10 overflow-y-auto"
            style={ "background:radial-gradient(ellipse at top, " (accent) "18, #13101a 70%)" } {
            div class="w-full max-w-2xl" {
                @if let Some(url) = sprite {
                    div class="flex justify-center mb-2" data-key="face" {
                        img src=(game.asset(&url)) alt="" class="h-40 object-contain" loading="eager";
                    }
                }
                h2 class="text-center text-2xl mb-1" style="font-family:var(--font-cinzel, serif);color:#e8e0d0" { "A Poem" }
                p class="text-center text-sm italic mb-6" style="color:#a89888" { (poem.prompt) }
                div class="min-h-[3.5rem] rounded-lg px-4 py-3 mb-4 flex items-center justify-center text-center" aria-live="polite"
                    style={ "background-color:rgba(26,21,32,0.7);border:1px solid " (accent) "40;font-family:var(--font-eb-garamond, serif);color:#e8e0d0;font-size:1.25rem;font-style:italic" } {
                    @if text.is_empty() {
                        span style="color:#8a8070" { "pick " (number(fewest as f64)) "–" (number(most as f64)) " words…" }
                    } @else {
                        (text)
                    }
                }
                @if let Some((score, reaction)) = &game.given {
                    div class="vc-box text-center mt-2" data-key="said" {
                        div class="text-sm mb-3" style={ "color:" (accent) } {
                            @if *score >= 85.0 { "It lands perfectly." } @else if *score >= 68.0 { "It resonates." } @else { "It connects." }
                            " (+" (number(rules::poem_gain(*score))) " closeness)"
                        }
                        p class="text-base italic mb-6" style="color:#e8e0d0;font-family:var(--site-font-body)" { (reaction) }
                        button type="button" class="px-6 py-2.5 min-h-11 rounded tracking-wide"
                            style={ "background-color:" (accent) "30;border:1px solid " (accent) "66;color:#fff;font-family:var(--font-playfair, serif)" }
                            data-do=(act(&Msg::Do(Act::AdvanceChapter))) { "Continue →" }
                    }
                } @else {
                    div class="flex flex-wrap gap-2 justify-center mb-6" data-key="pool" {
                        @for w in &poem.words {
                            @let on = chosen.contains(&w.id);
                            button type="button" class="px-3.5 py-2 min-h-11 rounded text-sm transition-transform active:scale-95" data-key=(w.id)
                                aria-pressed=(if on { "true" } else { "false" })
                                style={
                                    "background-color:" (if on { [accent, "30"].concat() } else { "rgba(42,34,53,0.6)".to_owned() })
                                    ";border:1px solid " (if on { accent } else { "rgba(196,163,90,0.15)" })
                                    ";color:" (if on { "#fff" } else { "#cbbfae" })
                                }
                                data-do=(act(&Msg::Pick(w.id.clone()))) { (w.text) }
                        }
                    }
                    div class="flex justify-center gap-3" data-key="give" {
                        button type="button" class="px-4 py-2 min-h-11 rounded text-sm" style="color:#999;border:1px solid rgba(196,163,90,0.15)"
                            data-do=(act(&Msg::Unpick)) { "Clear" }
                        button type="button" class="px-6 py-2 min-h-11 rounded text-sm tracking-wide" disabled[!enough]
                            style={
                                "background-color:" (if enough { [accent, "30"].concat() } else { "rgba(42,34,53,0.4)".to_owned() })
                                ";border:1px solid " (accent) "66;color:" (if enough { "#fff" } else { "#777" })
                                ";font-family:var(--font-playfair, serif)"
                            }
                            data-do=(act(&Msg::Give)) { "Give it to " (poem.character_name) }
                    }
                }
            }
        }
    }
}

/// A grade's colour, its ground and its name.
fn grade_style(grade: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    match grade {
        "S" => ("#FFD700", "rgba(255, 215, 0, 0.15)", "grade-masterpiece", "Masterpiece"),
        "A" => ("#4CAF50", "rgba(76, 175, 80, 0.15)", "grade-excellent", "Excellent"),
        "B" => ("#2196F3", "rgba(33, 150, 243, 0.15)", "grade-good", "Good"),
        "C" => ("#FF9800", "rgba(255, 152, 0, 0.15)", "grade-decent", "Decent"),
        "D" => ("#F44336", "rgba(244, 67, 54, 0.15)", "grade-needs-work", "Needs Work"),
        _ => ("#666666", "rgba(102, 102, 102, 0.15)", "grade-rough-draft", "Rough Draft"),
    }
}

pub fn presentation(game: &Versecraft, t: &T) -> Html {
    let state = &game.store.state;
    let (Some(score), Some(latest)) = (&state.current_poem_score, state.poem_history.last()) else {
        return html! {
            div class="flex items-center justify-center app-ground" {
                p style="color:#a89888" { (t.s("no-poem", "No poem to display.")) }
            }
        };
    };
    let (color, ground, key, english) = grade_style(&score.grade);
    let mut scores: Vec<_> = score.character_scores.iter().collect();
    // Highest first, equals as they were.
    kit::js::sort_few(&mut scores, |(_, s)| -(s.score as i64));
    html! {
        div class="flex flex-col items-center justify-center app-ground p-4 md:p-6" {
            div class="vc-turn max-w-xl w-full rounded-lg p-6 md:p-8 mb-6"
                style="background-color:rgba(245, 240, 232, 0.07);border:1px solid rgba(196, 163, 90, 0.2)" {
                div class="text-center mb-6" {
                    p class="text-lg md:text-xl leading-relaxed italic"
                        style="font-family:var(--font-playfair, serif);color:#e8e0d0;white-space:pre-line" { (latest.text) }
                }
                @if game.phase > 0 {
                    div class="vc-stamp text-center mb-4" data-key="stamp" {
                        div class="inline-block px-6 py-3 rounded-lg" style={ "background-color:" (ground) ";border:2px solid " (color) } {
                            span class="text-4xl font-bold" style={ "color:" (color) ";font-family:var(--font-cinzel, serif)" } { (score.grade) }
                            p class="text-sm mt-1" style={ "color:" (color) } { (t.s(key, english)) }
                        }
                    }
                }
                @if game.phase > 1 && !score.bonuses.is_empty() {
                    div class="vc-fade flex flex-wrap gap-2 justify-center mb-4" data-key="bonuses" style="animation-delay:0.5s" {
                        @for bonus in &score.bonuses {
                            span class="text-xs px-2 py-1 rounded-full" style="background-color:rgba(196, 163, 90, 0.2);color:#c4a35a" { (bonus) }
                        }
                    }
                }
            }
            @if game.phase > 1 {
                div class="vc-box max-w-xl w-full space-y-2" data-key="reactions" {
                    @for (i, (id, one)) in scores.iter().take(3).enumerate() {
                        @if let Some(who) = character(id).filter(|_| state.affinity.has(id)) {
                            @let name = first_name(game, id);
                            @let grade = scoring::grade(one.score);
                            @let (color, ground, ..) = grade_style(grade);
                            div class="vc-slide flex items-center gap-3 px-3 py-2 rounded" data-key=(id)
                                style={ "background-color:rgba(42, 34, 53, 0.5);animation-delay:" (kit::js::short(i as f64 * 0.15)) "s" } {
                                div class="w-8 h-8 rounded-full flex items-center justify-center text-sm font-bold flex-shrink-0"
                                    style={ "background-color:" (who.color.0) "40;color:" (who.accent_color.0) ";border:1px solid " (who.color.0) } {
                                    (name.chars().take(1).collect::<String>())
                                }
                                div class="flex-1 min-w-0" {
                                    div class="flex items-center gap-2" {
                                        span class="text-sm font-semibold" style="color:#e8e0d0" { (name) }
                                        span class="text-xs px-1.5 py-0.5 rounded" style={ "background-color:" (ground) ";color:" (color) } { (grade) }
                                        span class="text-xs" style={ "color:" (if one.affinity_change >= 0.0 { "#5cb85c" } else { "#d9534f" }) } {
                                            (if one.affinity_change >= 0.0 { "+" } else { "" }) (number(one.affinity_change))
                                        }
                                    }
                                    p class="text-xs truncate" style="color:#a89888" {
                                        (t.with("character-reaction", "{{name}} {{reaction}} this poem", &[("name", &name), ("reaction", &one.reaction)]))
                                    }
                                }
                                div class="w-20 h-2 rounded-full overflow-hidden flex-shrink-0" style="background-color:rgba(26, 21, 32, 0.8)" {
                                    div class="vc-fill h-full rounded-full" style={
                                        "background-color:" (who.color.0) ";width:" (number(one.score)) "%;animation-delay:"
                                        (kit::js::short(i as f64 * 0.15 + 0.3)) "s"
                                    } {}
                                }
                            }
                        }
                    }
                }
                button type="button" class="vc-fade vc-present mt-8 px-8 py-3 min-h-11 rounded text-base font-semibold transition-colors" data-key="on"
                    style="animation-delay:1s;border:1px solid rgba(196, 163, 90, 0.5);color:#c4a35a"
                    data-do=(act(&Msg::Do(Act::ClosePresentation))) { (t.s("continue", "Continue")) }
            }
        }
    }
}

pub fn summary(game: &Versecraft, t: &T) -> Html {
    let state = &game.store.state;
    let current = state.current_chapter.as_str();
    let title = data::chapter(current)
        .map(|c| c.title.0)
        .or_else(|| PROGRESS.chapters.iter().find(|c| c.id.0 == current).map(|c| c.title.0))
        .unwrap_or("Unknown Chapter");
    let here = state.poem_history.iter().filter(|p| p.chapter == current).count();
    let mut bonds: Vec<_> = state.affinity.iter().filter(|(_, a)| a.affinity > 0.0).collect();
    kit::js::sort_few(&mut bonds, |(_, a)| -(a.affinity as i64));
    let stats = [
        (t.s("poems-written", "Poems Written"), number(here as f64)),
        (t.s("playtime", "Playtime"), format_playtime(state.playtime)),
        (t.s("total-poems", "Total Poems"), number(state.total_poems_written)),
    ];
    html! {
        div class="flex flex-col items-center justify-center app-ground p-4 md:p-6" {
            div class="vc-box max-w-md w-full rounded-lg p-6 md:p-8"
                style="background-color:rgba(42, 34, 53, 0.9);border:1px solid rgba(196, 163, 90, 0.25)" {
                h2 class="text-2xl text-center mb-1" style="font-family:var(--font-cinzel, serif);color:#c4a35a" {
                    (t.s("chapter-complete", "Chapter Complete"))
                }
                p class="text-center text-sm mb-6 italic" style="color:#a89888;font-family:var(--font-playfair, serif)" { (title) }
                div class="space-y-3 mb-6" {
                    @for (label, value) in &stats {
                        div class="flex justify-between text-sm" {
                            span style="color:#a89888" { (label) }
                            span style="color:#e8e0d0" { (value) }
                        }
                    }
                }
                div class="mb-6" {
                    h3 class="text-sm mb-3" style="color:#a89888" { (t.s("relationships", "Relationships")) }
                    div class="space-y-2" {
                        @for (id, bond) in &bonds {
                            @if let Some(who) = character(id) {
                                @let name = first_name(game, id);
                                div class="flex items-center gap-2" data-key=(id) {
                                    div class="w-6 h-6 rounded-full flex items-center justify-center text-xs font-bold flex-shrink-0"
                                        style={ "background-color:" (who.color.0) "40;color:" (who.accent_color.0) } {
                                        (name.chars().take(1).collect::<String>())
                                    }
                                    span class="text-sm flex-1" style="color:#e8e0d0" { (name) }
                                    div class="w-24 h-1.5 rounded-full overflow-hidden" style="background-color:rgba(26, 21, 32, 0.8)" {
                                        div class="vc-fill h-full rounded-full" style={
                                            "background-color:" (who.color.0) ";width:" (kit::js::short((bond.affinity / 50.0 * 100.0).min(100.0)))
                                            "%;animation-delay:0.3s"
                                        } {}
                                    }
                                    span class="text-xs w-8 text-end" style="color:#c4a35a" { (number(bond.affinity)) }
                                }
                            }
                        }
                    }
                }
                div class="flex gap-3 justify-center" {
                    button type="button" class="px-6 py-2.5 min-h-11 rounded text-sm font-semibold transition hover:brightness-125"
                        style="background-color:rgba(196, 163, 90, 0.15);border:1px solid rgba(196, 163, 90, 0.3);color:#a89888"
                        data-do=(act(&Msg::Do(Act::SummaryToMenu))) { (t.s("main-menu", "Main Menu")) }
                    @if progress::next_chapter(current).is_some() {
                        button type="button" class="px-6 py-2.5 min-h-11 rounded text-sm font-semibold transition hover:brightness-125"
                            style="background-color:rgba(196, 163, 90, 0.25);border:1px solid rgba(196, 163, 90, 0.5);color:#c4a35a"
                            data-do=(act(&Msg::Do(Act::NextChapter))) { (t.s("next-chapter", "Next Chapter")) }
                    } @else {
                        button type="button" disabled class="px-6 py-2.5 min-h-11 rounded text-sm font-semibold cursor-not-allowed opacity-50"
                            style="background-color:rgba(196, 163, 90, 0.1);border:1px solid rgba(196, 163, 90, 0.15);color:#a89888" {
                            (t.s("coming-soon", "Coming Soon"))
                        }
                    }
                }
            }
        }
    }
}
