//! Settings (`GameSettings.tsx`).

use kit::{Html, T, html};

use super::{Local, Msg, field, press};
use crate::engine::json::number;
use crate::engine::store::Store;

fn section(title: &str, rows: Html) -> Html {
    html! {
        div class="rounded-xl p-4 md:p-5" style="background-color:rgba(26,21,32,0.6);border:1px solid rgba(196,163,90,0.15)" {
            h3 class="text-xs uppercase tracking-[0.25em] mb-3" style="color:#c4a35a" { (title) }
            div class="space-y-4" { (rows) }
        }
    }
}

fn row(label: &str, hint: &str, control: Html) -> Html {
    html! {
        div class="flex items-center justify-between gap-4" {
            div class="min-w-0" {
                div class="text-sm" style="color:#e8e0d0" { (label) }
                @if !hint.is_empty() { div class="text-xs" style="color:#7a7163" { (hint) } }
            }
            div class="flex-shrink-0" { (control) }
        }
    }
}

fn toggle(label: &str, on: bool, msg: Msg) -> Html {
    html! {
        button type="button" class="relative rounded-full transition-colors" aria-pressed=(if on { "true" } else { "false" })
            aria-label=(label) data-do=(press(msg))
            style={ "width:48px;height:28px;background-color:" (if on { "rgba(196,163,90,0.5)" } else { "rgba(255,255,255,0.1)" })
                ";border:1px solid rgba(196,163,90,0.3)" } {
            span class="absolute top-0.5 rounded-full transition-[left] motion-reduce:transition-none"
                style={ "width:22px;height:22px;background-color:" (if on { "#e8e0d0" } else { "#8a8076" })
                    ";left:" (if on { "24px" } else { "2px" }) } {}
        }
    }
}

fn segmented(label: &str, value: &str, options: &[(&str, &str)], msg: fn(String) -> Msg) -> Html {
    html! {
        div class="flex rounded-lg overflow-hidden" style="border:1px solid rgba(196,163,90,0.2)" role="group" aria-label=(label) {
            @for (v, words) in options {
                button type="button" class="px-3 py-1.5 pointer-coarse:min-h-11 text-xs transition-colors"
                    aria-pressed=(if value == *v { "true" } else { "false" }) data-do=(press(msg((*v).to_owned())))
                    style={ "background-color:" (if value == *v { "rgba(196,163,90,0.25)" } else { "transparent" })
                        ";color:" (if value == *v { "#fff" } else { "#a89888" }) } {
                    (words)
                }
            }
        }
    }
}

fn slider(label: &str, value: f64, msg: fn(String) -> Msg) -> Html {
    html! {
        input aria-label=(label) type="range" min="0" max="1" step="0.05" value=(number(value)) data-input=(field(msg))
            class="w-36 accent-amber-500";
    }
}

pub fn view(store: &Store, local: &Local, t: &T) -> Html {
    let s = &store.state.settings;
    let name = if s.player_name == "Ash" { "" } else { &s.player_name };
    let mature = s.mature_default == Some(true);
    let still = s.reduced_motion == Some(true);
    html! {
        div data-key="settings" class="min-h-[100dvh] overflow-y-auto pl-[max(1rem,var(--safe-left))] pr-[max(1rem,var(--safe-right))] py-6 md:py-10"
            style="background:radial-gradient(ellipse at top, #221b2c, #13101a 75%)" {
            div class="max-w-lg mx-auto" {
                div class="flex items-center gap-3 mb-5" {
                    button type="button" class="text-sm px-3 py-2 pointer-coarse:min-h-11 rounded -ms-1" style="color:#a89888"
                        data-do=(press(Msg::Back)) { "← Back" }
                    h1 class="text-2xl" style="font-family:var(--font-cinzel, serif);color:#e8e0d0" { "Settings" }
                }
                div class="space-y-4" {
                    (section("Player", html! {
                        (row("Name", "What the cast calls you in new stories.", html! {
                            input aria-label=(t.s("field-player-name", "Your name")) value=(name) placeholder="You"
                                data-input=(field(Msg::PlayerName)) class="w-36 px-3 py-2 rounded text-base text-end"
                                style="background-color:rgba(42,34,53,0.6);border:1px solid rgba(196,163,90,0.2);color:#e8e0d0";
                        }))
                        (row("Pronouns", "", segmented("Pronouns", &s.player_pronouns,
                            &[("she/her", "she"), ("he/him", "he"), ("they/them", "they")], Msg::PlayerPronouns)))
                    }))
                    (section("Story", html! {
                        (row("Mature & dark themes", "Default for new stories (grief, mental health, desire).",
                            toggle("Mature & dark themes", mature, Msg::Mature(!mature))))
                        (row("Text speed", "", segmented("Text speed", &s.text_speed,
                            &[("slow", "Slow"), ("normal", "Normal"), ("fast", "Fast"), ("instant", "Instant")], Msg::TextSpeed)))
                    }))
                    (section("Display", row("Reduced motion", "", toggle("Reduced motion", still, Msg::Reduced(!still)))))
                    (section("Audio", html! {
                        (row("Music", "", slider(t.s("field-music-volume", "Music volume"), s.music_volume, Msg::Music)))
                        (row("Sound effects", "", slider(t.s("field-sfx-volume", "Sound effects volume"), s.sfx_volume, Msg::Sfx)))
                    }))
                    (section("Data", row("Local save", "Clears the auto-save on this device.", html! {
                        button type="button" data-do=(press(Msg::ClearLocal)) class="px-3 py-2 pointer-coarse:min-h-11 rounded text-xs"
                            style="background-color:rgba(180,60,70,0.15);border:1px solid rgba(180,60,70,0.4);color:#e8a0a8" {
                            (if local.cleared { "Cleared ✓" } else { "Clear" })
                        }
                    })))
                }
            }
        }
    }
}
