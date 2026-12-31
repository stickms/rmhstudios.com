//! `WordSelectPuzzle.tsx`, with the first poem's tutorial, and `LineArrangePuzzle.tsx`.

use kit::{Html, T, act, html};

use super::dialogue::{first_name, three};
use super::{Msg, Versecraft};
use crate::engine::data::character;
use crate::engine::json::number;
use crate::engine::store::Act;
use crate::engine::{rules, words};

/// Title, what it says and its tip, with the keys of each.
const STEPS: [[[&str; 2]; 3]; 3] = [
    [
        ["tutorial-step0-title", "Your First Poem"],
        [
            "tutorial-step0-content",
            "You're about to write your first poem by selecting words from the pool. Each word you pick becomes part of your poem — the order you select them in is the order they'll appear.",
        ],
        ["tutorial-step0-tip", "There's no wrong answer. Write what feels right to you."],
    ],
    [
        ["tutorial-step1-title", "Reading the Room"],
        [
            "tutorial-step1-content",
            "Every word is subtly tinted with the color of the character who'd like it most. Pay attention to these hints — they'll guide you toward words that resonate with specific people.",
        ],
        [
            "tutorial-step1-tip",
            "You don't have to please everyone. Targeting one character deeply can be more effective than trying to impress all three.",
        ],
    ],
    [
        ["tutorial-step2-title", "Bonus Techniques"],
        ["tutorial-step2-content", "You can earn bonus points with poetic techniques:"],
        ["tutorial-step2-tip", "Bonuses apply to every character's score, so they're always worth pursuing."],
    ],
];

fn none(t: &T) -> Html {
    html! {
        div class="flex items-center justify-center app-ground" {
            p style="color:#a89888" { (t.s("no-puzzle-loaded", "No puzzle loaded.")) }
        }
    }
}

fn tutorial(game: &Versecraft, step: usize, t: &T) -> Html {
    let step = step.min(STEPS.len() - 1);
    let [title, content, tip] = STEPS[step].map(|[key, english]| t.s(key, english));
    let last = step + 1 == STEPS.len();
    html! {
        div class="vc-fade fixed inset-0 z-50 flex items-center-safe justify-center-safe overflow-y-auto p-4"
            data-key="tutorial" style="background-color:rgba(10, 8, 15, 0.85)" role="dialog" aria-modal="true" aria-label=(title) {
            div class="vc-box max-w-lg w-full rounded-lg p-6 md:p-8" data-key=(step)
                style="background-color:rgba(26, 21, 32, 0.98);border:1px solid rgba(196, 163, 90, 0.3);backdrop-filter:blur(12px)" {
                div class="flex gap-2 mb-4" aria-hidden="true" {
                    @for i in 0..STEPS.len() {
                        div class="h-1 flex-1 rounded-full transition-colors duration-300"
                            style={ "background-color:" (if i <= step { "#c4a35a" } else { "rgba(196, 163, 90, 0.15)" }) } {}
                    }
                }
                h3 class="text-lg md:text-xl mb-3" style="font-family:var(--font-cinzel, serif);color:#c4a35a" { (title) }
                p class="text-sm md:text-base leading-relaxed mb-4" style="color:#d0c8b8" { (content) }
                @if last {
                    ul class="space-y-2 mb-4 ms-1" {
                        @for bullet in [
                            t.s("tutorial-bullet-alliteration", "Alliteration — Pick 3+ words starting with the same letter"),
                            t.s("tutorial-bullet-rhyming", "Rhyming Pair — Select words that rhyme with each other"),
                            t.s("tutorial-bullet-vocabulary", "Literary Vocabulary — Use rare, sophisticated words"),
                        ] {
                            li class="flex items-start gap-2 text-sm" style="color:#b8b0a0" {
                                span style="color:#c4a35a" class="mt-0.5 shrink-0" { "♦" }
                                (bullet)
                            }
                        }
                    }
                }
                @if step == 1 {
                    div class="space-y-2 mb-4" {
                        @for who in ["luna", "kai", "milo"].iter().filter_map(|id| character(id)) {
                            @let name = first_name(game, who.id.0);
                            @let tastes = who.loved_word_categories.iter().take(3).map(|c| c.0.replace('_', " ")).collect::<Vec<_>>().join(", ");
                            div class="flex items-center gap-3 p-3 rounded" style={ "background-color:" (who.color.0) "12;border:1px solid " (who.color.0) "30" } {
                                div class="w-8 h-8 rounded-full flex items-center justify-center text-sm font-bold shrink-0"
                                    style={ "background-color:" (who.color.0) "40;color:" (who.accent_color.0) } { (initial(name)) }
                                div class="min-w-0" {
                                    span class="text-sm font-semibold block" style={ "color:" (who.accent_color.0) } { (name) }
                                    span class="text-xs block" style="color:#8a8070" {
                                        (t.with("tutorial-char-loves", "Loves: {{tastes}}", &[("tastes", &tastes)]))
                                    }
                                }
                                div class="w-4 h-4 rounded-sm shrink-0 ms-auto" style={ "background-color:" (who.color.0) }
                                    title=(t.with("tutorial-char-color-hint", "Words tinted this color appeal to {{name}}", &[("name", &name)])) {}
                            }
                        }
                    }
                }
                div class="text-xs p-3 rounded mb-5" style="background-color:rgba(196, 163, 90, 0.08);border:1px solid rgba(196, 163, 90, 0.15);color:#a89878" {
                    span style="color:#c4a35a" { (t.s("tip-label", "Tip: ")) }
                    (tip)
                }
                div class="flex justify-between items-center" {
                    @if step > 0 {
                        button type="button" class="text-sm px-4 py-2 min-h-11 rounded transition-colors"
                            style="color:#a89888;border:1px solid rgba(196, 163, 90, 0.15)"
                            data-do=(act(&Msg::Tutorial(Some(step - 1)))) { (t.s("back", "Back")) }
                    } @else {
                        button type="button" class="text-sm px-4 py-2 min-h-11 rounded transition-colors" style="color:#8a8070"
                            data-do=(act(&Msg::Tutorial(None))) { (t.s("skip", "Skip")) }
                    }
                    button type="button" class="text-sm px-6 py-2 min-h-11 rounded font-semibold transition-colors"
                        style="background-color:rgba(196, 163, 90, 0.25);border:1px solid rgba(196, 163, 90, 0.5);color:#c4a35a"
                        data-do=(act(&Msg::Tutorial((!last).then_some(step + 1)))) {
                        @if last { (t.s("start-writing", "Start Writing")) } @else { (t.s("next", "Next")) }
                    }
                }
            }
        }
    }
}

fn initial(name: &str) -> String {
    name.chars().take(1).collect()
}

pub fn word_select(game: &Versecraft, t: &T) -> Html {
    let state = &game.store.state;
    let Some(puzzle) = &state.current_puzzle else { return none(t) };
    let most = puzzle.required_word_count.unwrap_or(0.0);
    let chosen = &state.selected_words;
    let full = chosen.len() as f64 >= most;
    let ready = chosen.len() as f64 == most;
    let text = words::by_ids(chosen).iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    let (picked, total) = (number(chosen.len() as f64), number(most));
    html! {
        div class="flex flex-col app-ground" {
            @if state.total_poems_written == 0.0 {
                @if let Some(step) = game.tutorial { (tutorial(game, step, t)) }
            }
            div class="p-4 md:p-6 text-center" data-key="head" style="background-color:rgba(26, 21, 32, 0.9)" {
                h2 class="text-xl md:text-2xl mb-2" style="font-family:var(--font-cinzel, serif);color:#c4a35a" { (puzzle.theme) }
                p class="text-sm md:text-base" style="color:#a89888" { (puzzle.prompt_text) }
                p class="text-sm mt-2" style="color:#8a8070" {
                    (t.count("select-words-prompt", "Select {{count}} word to compose your poem",
                        "Select {{count}} words to compose your poem", most as i64))
                }
            }
            div class="flex-1 p-4 md:p-6 overflow-y-auto" data-key="pool" {
                div class="max-w-4xl mx-auto flex flex-wrap gap-2 justify-center" {
                    @for (i, word) in puzzle.word_pool.iter().flatten().enumerate() {
                        @let on = chosen.contains(&word.id);
                        @let hint = rules::best_character(word).map_or("#c4a35a", |c| c.color.0);
                        @let off = full && !on;
                        div class="vc-pop" data-key=(word.id) style={ "animation-delay:" (kit::js::short(i as f64 * 0.01)) "s" } {
                            button type="button" class={ "vc-word px-3 py-2 min-h-11 rounded text-sm md:text-base transition relative " (if off { "vc-word--off" } else { "" }) }
                                aria-pressed=(if on { "true" } else { "false" })
                                style={
                                    "background-color:" (if on { [hint, "30"].concat() } else { "rgba(42, 34, 53, 0.7)".to_owned() })
                                    ";border:1px solid " (if on { [hint, "70"].concat() } else { "rgba(196, 163, 90, 0.15)".to_owned() })
                                    ";color:" (if on { "#e8e0d0" } else { "#a89888" })
                                    ";font-family:var(--site-font-body);cursor:" (if off { "not-allowed" } else { "pointer" })
                                    ";opacity:" (if off { "0.5" } else { "1" })
                                }
                                data-do=(act(&Msg::Do(Act::ToggleWord(word.id.clone())))) {
                                (word.text)
                                @if on {
                                    div class="vc-tick absolute -top-1 -right-1 w-4 h-4 rounded-full flex items-center justify-center text-xs"
                                        style={ "background-color:" (hint) ";color:#1a1520" } aria-hidden="true" { "✓" }
                                }
                            }
                        }
                    }
                }
            }
            div class="p-4 md:p-6" data-key="poem" style="background-color:rgba(26, 21, 32, 0.95);border-top:1px solid rgba(196, 163, 90, 0.2)" {
                div class="max-w-4xl mx-auto" {
                    div class="min-h-[60px] p-3 rounded mb-3" style="background-color:rgba(245, 240, 232, 0.05);border:1px solid rgba(196, 163, 90, 0.1)" aria-live="polite" {
                        @if chosen.is_empty() {
                            p class="text-sm italic" style="color:#8a8070" { (t.s("poem-placeholder", "Your poem will appear here...")) }
                        } @else {
                            p class="text-base md:text-lg italic leading-relaxed" style="font-family:var(--font-playfair, serif);color:#e8e0d0" { (text) }
                        }
                    }
                    div class="flex items-center justify-between flex-wrap gap-2" {
                        div class="flex items-center gap-4" {
                            span class="text-sm font-mono" style={ "color:" (if ready { "#c4a35a" } else { "#a89888" }) } {
                                (t.with("words-selected-count", "{{selected}}/{{total}} selected", &[("selected", &picked), ("total", &total)]))
                            }
                            div class="flex gap-1" {
                                @for who in three() {
                                    div class="w-6 h-6 rounded-full flex items-center justify-center text-xs"
                                        style={ "background-color:" (who.color.0) "30;border:1px solid " (who.color.0) "50;color:" (who.accent_color.0) }
                                        title=(first_name(game, who.id.0)) {
                                        (initial(match who.default_presentation.0 {
                                            "masculine" => who.names.masculine.first.0,
                                            "nonbinary" => who.names.nonbinary.first.0,
                                            _ => who.names.feminine.first.0,
                                        }))
                                    }
                                }
                            }
                        }
                        div class="flex gap-2" {
                            button type="button" class="px-4 py-2 min-h-11 rounded text-sm transition-colors"
                                style="background-color:rgba(42, 34, 53, 0.6);border:1px solid rgba(196, 163, 90, 0.15);color:#a89888"
                                data-do=(act(&Msg::Do(Act::ClearWords))) { (t.s("clear", "Clear")) }
                            button type="button" class="px-6 py-2 min-h-11 rounded text-sm font-semibold transition-colors" disabled[!ready]
                                style=(if ready {
                                    "background-color:rgba(196, 163, 90, 0.3);border:1px solid rgba(196, 163, 90, 0.6);color:#c4a35a;cursor:pointer"
                                } else {
                                    "background-color:rgba(42, 34, 53, 0.3);border:1px solid rgba(196, 163, 90, 0.1);color:#777;cursor:not-allowed"
                                })
                                data-do=(act(&Msg::Do(Act::SubmitWords))) { (t.s("submit-poem", "Submit Poem")) }
                        }
                    }
                }
            }
        }
    }
}

/// The template of a line's drag: the kit writes the pointer where `"$drag"` stands.
fn dragged(id: &str) -> String {
    let id = kit::json::write(id).unwrap_or_default();
    ["{\"Drag\":{\"id\":", &id, ",\"drag\":\"$drag\"}}"].concat()
}

pub fn line_arrange(game: &Versecraft, t: &T) -> Html {
    let Some(puzzle) = &game.store.state.current_puzzle else { return none(t) };
    let lines = game.store.arranged_lines();
    let total = lines.len();
    html! {
        div class="flex flex-col app-ground" {
            div class="p-4 md:p-6 text-center" style="background-color:rgba(26, 21, 32, 0.9)" {
                h2 class="text-xl md:text-2xl mb-2" style="font-family:var(--font-cinzel, serif);color:#c4a35a" {
                    (t.s("arrange-the-lines", "Arrange the Lines"))
                }
                p class="text-sm md:text-base" style="color:#a89888" {
                    @if puzzle.prompt_text.is_empty() {
                        (t.s("drag-drop-lines-prompt", "Drag and drop the lines to create the best poem."))
                    } @else {
                        (puzzle.prompt_text)
                    }
                }
            }
            div class="flex-1 p-4 md:p-6" data-jelly-zone="playfield" {
                div class="max-w-2xl mx-auto" {
                    div {
                        @for (i, line) in lines.iter().enumerate() {
                            @let held = game.drag.as_ref().is_some_and(|d| d.id == line.id);
                            @let moved = game.moved.as_ref().filter(|(id, _)| *id == line.id).map(|(_, down)| *down);
                            div data-key=(line.id) data-at={ "line:" (line.id) } data-gesture="" style={ "position:relative;z-index:" (if held { "10" } else { "0" }) } {
                                div class={ "vc-line flex items-center gap-3 px-4 py-3 rounded mb-2 transition " (if held { "vc-line--held" } else { "" }) } {
                                    // The only place a press starts a drag, so that the rest of the row scrolls.
                                    span aria-hidden="true" class="vc-grip flex w-11 -my-3 self-stretch shrink-0 cursor-grab touch-none items-center justify-center active:cursor-grabbing"
                                        style="color:#8a7a55" data-drag=(dragged(&line.id)) { "⠿" }
                                    span class="text-sm" style="color:#8a8070" { (number(i as f64 + 1.0)) "." }
                                    div class="flex gap-1" {
                                        @if line.strong_opener {
                                            span class="text-xs px-1.5 py-0.5 rounded" style="background-color:rgba(92, 184, 92, 0.2);color:#5cb85c" { (t.s("opener", "opener")) }
                                        }
                                        @if line.strong_closer {
                                            span class="text-xs px-1.5 py-0.5 rounded" style="background-color:rgba(196, 163, 90, 0.2);color:#c4a35a" { (t.s("closer", "closer")) }
                                        }
                                    }
                                    p class="flex-1 text-sm md:text-base italic" style="font-family:var(--font-playfair, serif);color:#e8e0d0" { (line.text) }
                                    div class="flex flex-col" {
                                        button type="button" aria-label=(t.s("move-line-up", "Move line up")) disabled[i == 0]
                                            class="flex size-11 items-center justify-center text-base disabled:opacity-25"
                                            style="color:#c4a35a;touch-action:manipulation"
                                            data-refocus[(moved == Some(false) && i > 0) || (moved == Some(true) && i + 1 == total)]
                                            data-do=(act(&Msg::Move(i as i64, i as i64 - 1))) { "▲" }
                                        button type="button" aria-label=(t.s("move-line-down", "Move line down")) disabled[i + 1 == total]
                                            class="flex size-11 items-center justify-center text-base disabled:opacity-25"
                                            style="color:#c4a35a;touch-action:manipulation"
                                            data-refocus[(moved == Some(true) && i + 1 < total) || (moved == Some(false) && i == 0)]
                                            data-do=(act(&Msg::Move(i as i64, i as i64 + 1))) { "▼" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div class="p-4 md:p-6" style="background-color:rgba(26, 21, 32, 0.95);border-top:1px solid rgba(196, 163, 90, 0.2)" {
                div class="max-w-2xl mx-auto flex justify-end" {
                    button type="button" class="min-h-11 px-8 py-2.5 rounded text-base font-semibold transition-colors"
                        style="background-color:rgba(196, 163, 90, 0.3);border:1px solid rgba(196, 163, 90, 0.6);color:#c4a35a"
                        data-do=(act(&Msg::Do(Act::SubmitLines))) { (t.s("submit-arrangement", "Submit Arrangement")) }
                }
            }
        }
    }
}
