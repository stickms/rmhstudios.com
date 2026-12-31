//! `DialogueScreen.tsx` and `GeneratedDialogueScreen.tsx`: the two stories' lines.

use kit::{Html, T, act, html};

use super::{Msg, Versecraft, generating, menus};
use crate::engine::data::{CAST, character};
use crate::engine::generate::personalize;
use crate::engine::generate::world::MC_SPEAKER;
use crate::engine::json::number;
use crate::engine::store::Act;
use crate::engine::types::Screen;
use crate::engine::{rules, sprites};

/// The player's own voice.
const PLAYER_COLOR: &str = "#8fb8de";

const PADDED: &str = "absolute bottom-0 left-0 right-0 p-4 md:p-6 pb-[calc(1rem+var(--safe-bottom))] md:pb-[calc(1.5rem+var(--safe-bottom))] pl-[calc(1rem+var(--safe-left))] pr-[calc(1rem+var(--safe-right))] md:pl-[calc(1.5rem+var(--safe-left))] md:pr-[calc(1.5rem+var(--safe-right))]";

/// A character's name as the player has them (`getCharacterFirstName`).
pub fn first_name<'a>(game: &Versecraft, id: &'a str) -> &'a str {
    let Some(who) = character(id) else { return id };
    let chosen = game.store.state.settings.character_presentations.get(id).map(String::as_str);
    match chosen.filter(|c| !c.is_empty()).unwrap_or(who.default_presentation.0) {
        "masculine" => who.names.masculine.first.0,
        "nonbinary" => who.names.nonbinary.first.0,
        _ => who.names.feminine.first.0,
    }
}

/// The line as far as it has been written.
fn typed(game: &Versecraft) -> Html {
    let line = &game.line;
    let end = line.text.char_indices().nth(line.shown).map_or(line.text.len(), |(at, _)| at);
    html! {
        span {
            (line.text.get(..end).unwrap_or_default())
            @if !line.done() { span class="animate-pulse" aria-hidden="true" { "|" } }
        }
    }
}

fn choice(i: usize, msg: &Msg, flirt: bool, text: &str, class: &str, delay: f64) -> Html {
    html! {
        button type="button" class={ "vc-choice w-full text-start rounded " (class) }
            style={ "animation-delay:" (kit::js::short(delay)) "s" } data-key=(i) data-do=(act(msg)) {
            @if flirt { span class="me-2 text-pink-400" { "♥" } }
            span class="me-2" style="color:#c4a35a" { "▸" }
            (text)
        }
    }
}

fn open(screen: Screen) -> String {
    act(&Msg::Do(Act::SetScreen(screen)))
}

/// The written story.
pub fn story(game: &Versecraft, t: &T) -> Html {
    let store = &game.store;
    let Some((scene, node)) = store.story_node() else {
        return html! {
            div class="flex items-center justify-center app-ground" {
                p style="color:#a89888" { (t.s("loading", "Loading...")) }
            }
        };
    };
    let (image, fallback) = rules::story_background(scene.background.0, scene.time_of_day.0);
    let filter = rules::time_filter(scene.time_of_day.0, false);
    let speaker = node.speaker.map(|s| s.0);
    let color = speaker.and_then(character).map_or("#c4a35a", |c| c.color.0);
    let pack = if store.state.settings.sprite_pack.as_deref() == Some("hoshiko") { "hoshiko" } else { "default" };
    let count = scene.characters_present.len();
    html! {
        div class="relative w-full app-ground min-h-[100dvh] overflow-hidden cursor-pointer" data-do=(act(&Msg::Click)) {
            div class="absolute inset-0 z-0 transition-colors duration-1000"
                style={ "background-color:" (fallback) ";filter:" (filter) } {
                img src=(game.asset(image)) alt="" class="absolute inset-0 w-full h-full object-cover" loading="eager";
            }
            div class=(PADDED) data-key="words" {
                @for (i, id) in scene.characters_present.iter().enumerate() {
                    @if let Some(who) = character(id.0) {
                        @let speaking = speaker == Some(id.0);
                        @let expression = if speaking { node.expression.map(|e| e.0) } else { None };
                        @let left = if count == 1 { "35%" } else if i == 0 { "10%" } else if i == 1 { "35%" } else { "65%" };
                        div class={ "vc-sprite absolute flex flex-col items-center pointer-events-none " (if speaking { "vc-sprite--on" } else { "vc-sprite--off" }) }
                            data-key=(id.0) style={ "left:" (left) ";bottom:80%" } {
                            div class="vc-bob" {
                                @if let Some(path) = sprites::story_url(id.0, expression, pack) {
                                    div class="relative w-50 h-100 md:w-65 md:h-130" {
                                        img src=(game.asset(&path)) alt=(first_name(game, id.0))
                                            class="absolute inset-0 w-full h-full object-contain object-bottom" loading="eager";
                                        div class="absolute -bottom-4 left-1/2 -translate-x-1/2 w-3/4 h-8 rounded-full blur-xl"
                                            style={ "background-color:" (who.color.0) "30" } {}
                                    }
                                } @else {
                                    div class="w-32 h-64 md:w-40 md:h-80 rounded-t-full" style={
                                        "background:linear-gradient(180deg, " (who.color.0) "80 0%, " (who.accent_color.0) "60 50%, "
                                        (who.color.0) "20 100%);box-shadow:0 0 30px " (who.color.0) "30"
                                    } {}
                                }
                            }
                        }
                    }
                }
                div class="vc-box relative z-20 max-w-4xl mx-auto rounded-lg p-4 md:p-6" data-key=(node.id.0)
                    style="background-color:rgba(26, 21, 32, 0.92);border:1px solid rgba(196, 163, 90, 0.25);backdrop-filter:blur(8px)" {
                    @if let Some(id) = speaker {
                        div class="inline-block px-3 py-1 rounded-sm text-sm font-semibold mb-2" style={
                            "background-color:" (color) "25;border:1px solid " (color) "50;color:" (color)
                            ";font-family:var(--font-playfair, serif)"
                        } { (first_name(game, id)) }
                    }
                    div class="text-base md:text-lg leading-relaxed min-h-[3em]" style=(if speaker.is_some() {
                        "font-family:var(--site-font-body);color:#e8e0d0;font-style:normal"
                    } else {
                        "font-family:var(--font-patrick-hand, serif);color:#a89888;font-style:italic"
                    }) { (typed(game)) }
                    @if let Some(choices) = &node.choices {
                        @if game.line.done() {
                            div class="vc-choices mt-4 space-y-2" {
                                @for (i, c) in choices.iter().enumerate() {
                                    (choice(i, &Msg::Do(Act::StoryChoose(i)), c.kind.0 == "flirt", c.text.0,
                                        "px-4 py-2.5 text-sm md:text-base min-h-11", 0.3 + i as f64 * 0.1))
                                }
                            }
                        }
                    } @else {
                        div class="text-end mt-2 h-5" {
                            @if game.line.done() {
                                button type="button" class="vc-continue text-xs" style="color:#c4a35a" data-do=(act(&Msg::Click)) {
                                    (t.s("click-to-continue", "▸ Click to continue"))
                                }
                            } @else {
                                span class="text-xs" style="color:#c4a35a40" { "..." }
                            }
                        }
                    }
                }
                div class="relative z-20 max-w-4xl mx-auto mt-2 flex gap-2 justify-end" {
                    @for (screen, label) in [
                        (Screen::Menu, t.s("menu", "Menu")),
                        (Screen::Settings, t.s("settings", "Settings")),
                        (Screen::Save, t.s("save", "Save")),
                        (Screen::Journal, t.s("journal", "Journal")),
                    ] {
                        button type="button" class="vc-action text-xs px-3 py-1 min-h-11 rounded transition hover:brightness-125"
                            style="background-color:rgba(26, 21, 32, 0.7);border:1px solid rgba(196, 163, 90, 0.1);color:#9a9094"
                            data-do=(open(screen)) { (label) }
                    }
                }
            }
        }
    }
}

/// A generated story, while its first scene is not there.
fn composing() -> Html {
    generating(
        "Composing your story…",
        &["Opening the first page…", "Bringing the cast into the room…", "Setting the scene…"],
        "Setting the stage for your opening scene.",
        true,
    )
}

/// The generated story.
pub fn generated(game: &Versecraft, t: &T) -> Html {
    let store = &game.store;
    let state = &store.state;
    let (Some(world), Some((scene, node))) = (&state.world, store.node()) else { return composing() };
    let speaker = node.speaker.as_deref().and_then(|id| world.character(id));
    let mine = node.speaker.as_deref() == Some(MC_SPEAKER);
    let color = if mine { PLAYER_COLOR } else { speaker.map_or("#c4a35a", |c| c.color.as_str()) };
    let speech = mine || speaker.is_some();
    let name = if mine {
        Some(personalize::for_settings("{mc}", &state.settings))
    } else {
        speaker.map(|c| c.name.clone())
    };
    let count = scene.characters_present.len();
    let steps: &[&str] = if store.waiting {
        &["Following the thread of the scene…", "Letting it breathe…", "Almost ready…"]
    } else {
        &[
            "Picking up where you left off…",
            "Letting the characters react to you…",
            "Setting the next scene…",
            "Finding the right words…",
        ]
    };
    let background = rules::generated_background(&scene.environment, &scene.time_of_day);
    html! {
        div class="relative w-full min-h-[100dvh] overflow-hidden cursor-pointer" data-do=(act(&Msg::Click)) {
            div class="absolute top-[calc(0.75rem+var(--safe-top))] right-[calc(0.75rem+var(--safe-right))] z-30 pointer-events-none" data-key="chip" {
                span class="px-2.5 py-1 rounded-full text-[11px]"
                    style="background-color:rgba(26,21,32,0.7);border:1px solid rgba(196,163,90,0.18);color:#c4a35a;backdrop-filter:blur(4px)" {
                    "Ch." (number(state.current_chapter_index as f64 + 1.0)) "/" (number(world.route_plan.total_chapters))
                }
            }
            @if state.gen_loading || store.waiting {
                div class="vc-fade absolute inset-0 z-40" data-key="wait" style="background-color:rgba(19,16,26,0.88);backdrop-filter:blur(4px)" {
                    (generating(
                        if store.waiting { "Writing the next scene…" } else { "Turning the page…" },
                        steps,
                        "Shaped by your choices — just a moment.",
                        false,
                    ))
                }
            }
            div class="absolute inset-0 z-0 transition-colors duration-1000" data-key="ground"
                style={ "background-color:#1a1520;filter:" (rules::time_filter(&scene.time_of_day, true)) } {
                img src=(game.asset(&background)) alt="" class="absolute inset-0 w-full h-full object-cover" loading="eager";
            }
            // Every face of the cast, so that a feeling changes without a wait.
            div class="hidden" aria-hidden="true" data-key="faces" {
                @for who in &world.characters {
                    @for url in sprites::pack_urls(&who.pack_id) {
                        img src=(game.asset(&url)) alt="" data-key=(url);
                    }
                }
            }
            div class="absolute inset-x-0 bottom-0 h-2/3 z-[15] pointer-events-none" data-key="scrim"
                style="background:linear-gradient(to top, rgba(12,10,18,0.96) 0%, rgba(12,10,18,0.8) 30%, rgba(12,10,18,0.35) 60%, transparent 100%)" {}
            div class=(PADDED) data-key="words" {
                @for (i, id) in scene.characters_present.iter().enumerate() {
                    @if let Some(who) = world.character(id) {
                        @let speaking = node.speaker.as_deref() == Some(id.as_str());
                        @let emotion = node.emotion.as_deref().filter(|e| speaking && !e.is_empty()).unwrap_or(&who.emotional_default);
                        @let left = if count == 1 { "50%" } else if i == 0 { "24%" } else if i == 1 { "76%" } else { "50%" };
                        @if let Some(url) = sprites::sprite_url(&who.pack_id, emotion) {
                            div class={ "vc-sprite absolute flex flex-col items-center pointer-events-none " (if speaking { "vc-sprite--on" } else { "vc-sprite--back" }) }
                                data-key=(id) style={ "left:" (left) ";bottom:78%" } {
                                div class="vc-bob" {
                                    div class="relative w-[42vw] max-w-[16rem] h-[52svh] sm:w-56 sm:h-96 md:w-72 md:h-[34rem]" {
                                        img src=(game.asset(&url)) alt="" class="absolute inset-0 w-full h-full object-contain object-bottom"
                                            loading="eager" decoding="async" draggable="false";
                                        div class="absolute -bottom-2 left-1/2 -translate-x-1/2 w-3/4 h-8 rounded-full blur-xl"
                                            style={ "background-color:" (who.color) "33" } {}
                                    }
                                }
                            }
                        }
                    }
                }
                div class="vc-box relative z-20 max-w-4xl mx-auto rounded-lg p-4 md:p-6" data-key=(node.id)
                    style="background-color:rgba(18, 14, 24, 0.95);border:1px solid rgba(196, 163, 90, 0.35);box-shadow:0 8px 40px rgba(0,0,0,0.55);backdrop-filter:blur(8px)" {
                    @if let Some(name) = name.filter(|n| speech && !n.is_empty()) {
                        div class="inline-flex items-center gap-1.5 px-3 py-1 rounded text-sm font-semibold mb-2" style={
                            "background-color:" (if mine { "rgba(20,28,40,0.9)" } else { "rgba(12,10,18,0.85)" })
                            ";border:1px solid " (color) ";color:" (rules::lighten(color, 0.45))
                            ";font-family:var(--font-playfair, serif);text-shadow:0 1px 3px rgba(0,0,0,0.7)"
                        } {
                            @if mine { span class="text-[10px] uppercase tracking-wider opacity-70" { "you" } }
                            (name)
                        }
                    }
                    div class={ "text-base md:text-lg leading-relaxed min-h-[3em] " (if mine { "ps-3" } else { "" }) } style={
                        "font-family:" (if speech { "var(--site-font-body)" } else { "var(--font-eb-garamond, serif)" })
                        ";color:" (if mine { "#dfe9f5" } else if speaker.is_some() { "#f1ebdd" } else { "#c2b6a4" })
                        ";font-style:" (if speech { "normal" } else { "italic" })
                        (if mine { ";border-inline-start:2px solid #8fb8de66" } else { "" })
                        ";text-shadow:0 1px 3px rgba(0,0,0,0.6)"
                    } { (typed(game)) }
                    @if let Some(choices) = &node.choices {
                        @if game.line.done() {
                            div class="vc-choices mt-4 space-y-2" {
                                @for (i, c) in choices.iter().enumerate() {
                                    (choice(i, &Msg::Do(Act::Choose(i)), c.tone == "flirt",
                                        &personalize::for_settings(&c.text, &state.settings),
                                        "px-4 py-3 min-h-12 text-sm md:text-base active:scale-[0.99]", 0.25 + i as f64 * 0.08))
                                }
                            }
                        }
                    } @else {
                        div class="text-end mt-2 h-5" {
                            @if game.line.done() {
                                button type="button" class="vc-continue text-xs" style="color:#c4a35a" data-do=(act(&Msg::Click)) { "▸ Click to continue" }
                            }
                        }
                    }
                }
                div class="relative z-20 max-w-4xl mx-auto mt-2 flex gap-2 justify-end items-center flex-wrap" data-do=(act(&Msg::Nothing)) {
                    @for (screen, icon, label) in [(Screen::Menu, "☰", "Menu"), (Screen::Cast, "♥", "Cast"), (Screen::Settings, "⚙", "Settings")] {
                        button type="button" class="vc-action flex items-center gap-1.5 rounded min-h-11 min-w-11 transition-transform active:scale-95"
                            style="padding:6px 12px;background-color:rgba(26,21,32,0.72);border:1px solid rgba(196,163,90,0.15);color:#cbbfae;font-size:12px;backdrop-filter:blur(4px)"
                            aria-label=(label) data-do=(open(screen)) {
                            span style="color:#c4a35a" { (icon) }
                            span class="hidden sm:inline" { (label) }
                        }
                    }
                    (menus::share_seed(&game.menus, &world.seed, true, t))
                }
            }
        }
    }
}

/// The written cast's first three, for the puzzle's little faces.
pub fn three() -> impl Iterator<Item = &'static crate::engine::tables::Character> {
    CAST.characters.iter().take(3)
}
