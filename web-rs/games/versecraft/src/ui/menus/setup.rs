//! A new story (`WorldSetup.tsx`).

use kit::{Html, T, html};

use super::parts::{BOOK_OPEN, icon};
use super::{Local, Msg, field, press};
use crate::engine::store::Store;
use crate::engine::types::{Screen, Settings};
use crate::ui::generating;

pub const EXAMPLES: [&str; 4] = [
    "a burnt-out comp-sci senior who secretly writes poetry at 3am",
    "a transfer student starting over after losing someone",
    "a theatre kid who feels most real on stage",
    "a quiet art major learning to be seen",
];

/// The form, begun from the settings.
#[derive(Default)]
pub struct Form {
    pub name: String,
    pub pronouns: String,
    pub custom_on: bool,
    pub custom: String,
    pub attraction: String,
    pub prompt: String,
    /// Counts the prompts put in by a press, so that the field is made anew with them.
    pub filled: u32,
    pub seed: String,
    pub intense: bool,
}

impl Form {
    pub fn of(settings: &Settings) -> Self {
        let custom = settings.custom_pronouns.clone().unwrap_or_default();
        Self {
            name: if settings.player_name == "Ash" { String::new() } else { settings.player_name.clone() },
            pronouns: settings.player_pronouns.clone(),
            custom_on: !custom.is_empty(),
            custom,
            attraction: settings.attraction.clone().unwrap_or_else(|| "everyone".to_owned()),
            intense: settings.mature_default == Some(true),
            ..Self::default()
        }
    }
}

const FIELD: &str = "w-full px-3 py-2.5 rounded text-base";
const FIELD_STYLE: &str =
    "background-color:rgba(42, 34, 53, 0.6);border:1px solid rgba(196, 163, 90, 0.2);color:#e8e0d0";
const LABEL: &str = "color:#c4a35a;font-family:var(--font-playfair, serif)";

fn choice(words: &str, on: bool, msg: Msg, class: &str) -> Html {
    let (ground, edge) = if on { ("0.2", "0.5") } else { ("", "0.15") };
    let ground = if on { ["rgba(196, 163, 90, ", ground, ")"].concat() } else { "rgba(42, 34, 53, 0.6)".to_owned() };
    html! {
        button type="button" class=(class) aria-pressed=(if on { "true" } else { "false" }) data-do=(press(msg))
            style={ "background-color:" (ground) ";border:1px solid rgba(196, 163, 90, " (edge) ");color:#e8e0d0" } {
            (words)
        }
    }
}

pub fn view(store: &Store, local: &Local, t: &T) -> Html {
    if store.state.gen_loading {
        return generating(
            "Composing your world…",
            &[
                "Summoning a cast of characters…",
                "Giving each of them a secret, a fear, a dream…",
                "Imagining the setting and its mood…",
                "Casting their faces and looks…",
                "Plotting the emotional arc of your route…",
                "Writing the opening scene…",
                "Almost there…",
            ],
            "The story is being written just for you — this can take a few seconds.",
            true,
        );
    }
    let form = &local.form;
    let seeded = !form.seed.trim().is_empty();
    html! {
        div data-key="world-setup" class="relative flex flex-col items-center-safe min-h-[100dvh] overflow-y-auto py-12 pl-[max(1rem,var(--safe-left))] pr-[max(1rem,var(--safe-right))]" {
            div class="relative z-10 w-full max-w-lg" {
                h1 class="text-3xl md:text-4xl font-bold mb-1 text-center" style="font-family:var(--font-cinzel, serif);color:#e8e0d0" {
                    "Begin a Verse"
                }
                p class="text-sm italic text-center mb-8" style="color:#a89888" {
                    "Every seed is a different world, cast, and story. Yours alone — and shareable."
                }
                div class="space-y-5" {
                    div {
                        label for="vc-setup-name" class="block text-sm mb-1.5" style=(LABEL) { "Your name" }
                        input id="vc-setup-name" class=(FIELD) style=(FIELD_STYLE) value=(form.name)
                            data-input=(field(Msg::Name)) placeholder="What should they call you?";
                    }
                    div {
                        p class="block text-sm mb-1.5" style=(LABEL) { "Your pronouns" }
                        div class="flex gap-2 flex-wrap" role="group" aria-label="Your pronouns" {
                            @for p in ["she/her", "he/him", "they/them"] {
                                (choice(p, !form.custom_on && form.pronouns == p, Msg::Pronouns(p.to_owned()),
                                    "flex-1 px-3 py-2 pointer-coarse:min-h-11 rounded text-sm transition-colors"))
                            }
                            (choice("custom", form.custom_on, Msg::CustomOn,
                                "px-3 py-2 pointer-coarse:min-h-11 rounded text-sm transition-colors"))
                        }
                        @if form.custom_on {
                            input aria-label=(t.s("field-custom-pronouns", "Custom pronouns")) class={ (FIELD) " mt-2" }
                                style=(FIELD_STYLE) value=(form.custom) data-input=(field(Msg::Custom))
                                placeholder="e.g. ze/zir/zirs";
                        }
                    }
                    div {
                        p class="block text-sm mb-1.5" style=(LABEL) { "Drawn to" }
                        div class="flex gap-2 flex-wrap" role="group" aria-label="Drawn to" {
                            @for (value, words) in [("women", "Women"), ("men", "Men"), ("everyone", "Everyone"), ("none", "No romance")] {
                                (choice(words, form.attraction == value, Msg::Drawn(value.to_owned()),
                                    "flex-1 px-3 py-2 pointer-coarse:min-h-11 rounded text-sm transition-colors whitespace-nowrap"))
                            }
                        }
                        p class="text-xs mt-1.5" style="color:#777" {
                            "Shapes who the story lets you fall for — or keeps it all platonic."
                        }
                    }
                    div {
                        label for="vc-setup-experience" class="block text-sm mb-1.5" style=(LABEL) {
                            "Describe the experience you want " span style="color:#666" { "(optional)" }
                        }
                        textarea id="vc-setup-experience" data-key={ "prompt-" (form.filled) } dir="auto" class=(FIELD)
                            style={ (FIELD_STYLE) ";min-height:90px;resize:vertical" } data-input=(field(Msg::Prompt))
                            placeholder="e.g. a burnt-out college student who finds a found-family in a poetry club…" {
                            (form.prompt)
                        }
                        div class="flex flex-wrap gap-1.5 mt-2" {
                            @for (i, example) in EXAMPLES.iter().enumerate() {
                                button type="button" data-do=(press(Msg::Example(i)))
                                    class="text-xs px-2 py-1 pointer-coarse:min-h-11 rounded transition hover:brightness-125"
                                    style="background-color:rgba(42, 34, 53, 0.5);border:1px solid rgba(196, 163, 90, 0.12);color:#a89888" {
                                    // All four are ASCII.
                                    @if example.len() > 38 { (&example[..36]) "…" } @else { (example) }
                                }
                            }
                        }
                    }
                    button type="button" data-do=(press(Msg::Intense)) aria-pressed=(if form.intense { "true" } else { "false" })
                        class="w-full flex items-center gap-3 px-3 py-2.5 rounded text-start transition-colors"
                        style="background-color:rgba(42, 34, 53, 0.5);border:1px solid rgba(196, 163, 90, 0.15)" {
                        span class="flex-shrink-0 w-5 h-5 rounded flex items-center justify-center text-xs" aria-hidden="true"
                            style={ "background-color:" (if form.intense { "rgba(196,163,90,0.3)" } else { "transparent" })
                                ";border:1px solid rgba(196,163,90,0.5);color:#e8e0d0" } {
                            (if form.intense { "✓" } else { "" })
                        }
                        span class="text-sm" style="color:#e8e0d0" {
                            "Allow mature & dark themes"
                            span class="block text-xs" style="color:#888" {
                                "grief, mental health, loss, desire — handled with care. For adult players."
                            }
                        }
                    }
                    div class="flex gap-3 pt-1" {
                        button type="button" data-do=(press(Msg::Begin))
                            class="flex-1 px-6 py-3 rounded text-base tracking-wide transition-transform hover:scale-[1.02] active:scale-[0.98]"
                            style="background-color:rgba(196, 163, 90, 0.22);border:1px solid rgba(196, 163, 90, 0.5);color:#e8e0d0;font-family:var(--font-playfair, serif)" {
                            "▸ Begin"
                        }
                        button type="button" data-do=(press(Msg::Surprise))
                            class="px-5 py-3 rounded text-base transition-transform hover:scale-[1.02] active:scale-[0.98]"
                            style="background-color:rgba(42, 34, 53, 0.6);border:1px solid rgba(196, 163, 90, 0.2);color:#e8e0d0;font-family:var(--font-playfair, serif)" {
                            "🎲 Surprise me"
                        }
                    }
                    div class="pt-4 mt-2" style="border-top:1px solid rgba(196, 163, 90, 0.12)" {
                        label for="vc-setup-seed" class="block text-sm mb-1.5" style=(LABEL) { "Play a shared version" }
                        div class="flex gap-2" {
                            input id="vc-setup-seed" class=(FIELD) style=(FIELD_STYLE) value=(form.seed)
                                data-input=(field(Msg::Seed)) placeholder="enter a seed code, e.g. ember-tide-hush-417";
                            button type="button" class="px-4 py-2 rounded text-sm whitespace-nowrap" disabled[!seeded]
                                data-do=(press(Msg::LoadSeed))
                                style={ "background-color:rgba(42, 34, 53, 0.6);border:1px solid rgba(196, 163, 90, 0.2);color:"
                                    (if seeded { "#e8e0d0" } else { "#666" }) } {
                                "Load"
                            }
                        }
                        div class="mt-2" {
                            button type="button" data-do=(press(Msg::Gallery))
                                class="w-full rounded px-4 py-2 pointer-coarse:min-h-11 text-sm transition hover:brightness-125"
                                style="background-color:rgba(42, 34, 53, 0.6);border:1px solid rgba(196, 163, 90, 0.2);color:#e8e0d0" {
                                (icon(BOOK_OPEN, "me-2 inline size-4 align-text-bottom"))
                                (kit::use_t("f-async-games").s("gallery-open", "Browse the seed gallery"))
                            }
                        }
                    }
                    button type="button" class="w-full text-center text-xs mt-2 pointer-coarse:min-h-11 transition hover:brightness-125"
                        style="color:#777" data-do=(press(Msg::Go(Screen::Menu))) {
                        "← Back to menu"
                    }
                }
            }
        }
    }
}
