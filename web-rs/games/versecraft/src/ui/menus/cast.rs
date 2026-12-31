//! The cast and the end of a story (`CastScreen.tsx`, `CompletionScreen.tsx`). Their words are not translated there.

use kit::{Html, html};

use super::parts::share_seed;
use super::{Local, Msg, gallery, press};
use crate::engine::generate::personalize::for_settings;
use crate::engine::rules::closest;
use crate::engine::sprites::sprite_url;
use crate::engine::store::Store;
use crate::engine::types::Screen;

const BONDS: [&str; 11] = [
    "Stranger",
    "Acquaintance",
    "Familiar",
    "Friendly",
    "Close",
    "Trusted",
    "Confidant",
    "Bonded",
    "Devoted",
    "Intimate",
    "Soulbound",
];

fn bond(level: f64) -> Option<&'static str> {
    BONDS.get(level as usize).copied()
}

const PRIMARY: &str = "background-color:rgba(196,163,90,0.22);border:1px solid rgba(196,163,90,0.5);color:#e8e0d0;font-family:var(--font-playfair, serif)";

pub fn cast(store: &Store, local: &Local) -> Html {
    let state = &store.state;
    let Some(world) = &state.world else {
        return html! {
            div class="flex flex-col items-center justify-center min-h-[100dvh] gap-4 px-4 text-center" data-key="no-cast" {
                p style="color:#a89888" { "No story in progress yet." }
                button type="button" class="px-5 py-2.5 rounded" data-do=(press(Msg::Go(Screen::WorldSetup)))
                    style="background-color:rgba(196,163,90,0.2);border:1px solid rgba(196,163,90,0.5);color:#e8e0d0" {
                    "Begin a Verse"
                }
            }
        };
    };
    html! {
        div data-key="cast" class="min-h-[100dvh] overflow-y-auto pl-[max(1rem,var(--safe-left))] pr-[max(1rem,var(--safe-right))] py-6 md:py-10"
            style="background:radial-gradient(ellipse at top, #241c2e, #13101a 75%)" {
            div class="max-w-4xl mx-auto" {
                div class="flex items-center justify-between gap-3 mb-1 flex-wrap" {
                    button type="button" class="text-sm px-3 py-2 pointer-coarse:min-h-11 rounded -ms-1" style="color:#a89888"
                        data-do=(press(Msg::Back)) { "← Back" }
                    (share_seed(local, &world.seed, true))
                }
                h1 class="text-2xl md:text-3xl text-center mb-1" style="font-family:var(--font-cinzel, serif);color:#e8e0d0" {
                    (world.title)
                }
                p class="text-center text-sm italic mb-6 px-2" style="color:#a89888" { (for_settings(&world.premise, &state.settings)) }
                div class="grid grid-cols-1 sm:grid-cols-2 gap-3 md:gap-4" {
                    @for c in &world.characters {
                        @let a = state.affinity.get(&c.id);
                        @let points = a.map_or(0.0, |a| a.affinity);
                        @let percent = f64::from(kit::js::round(points / 1800.0 * 100.0)).min(100.0);
                        div class="flex gap-3 rounded-xl p-3 overflow-hidden" data-key=(c.id)
                            style={ "background-color:rgba(26,21,32,0.7);border:1px solid " (c.color) "40" } {
                            div class="flex-shrink-0 w-20 h-24 rounded-lg overflow-hidden flex items-end justify-center"
                                style={ "background:linear-gradient(160deg, " (c.color) "33, transparent)" } {
                                @if let Some(url) = sprite_url(&c.pack_id, "happy") {
                                    img src=(url) alt=(c.name) class="h-[120%] object-contain object-bottom";
                                }
                            }
                            div class="min-w-0 flex-1" {
                                div class="flex items-baseline gap-2 flex-wrap" {
                                    span class="text-lg font-semibold"
                                        style={ "color:" (c.color) ";font-family:var(--font-playfair, serif)" } { (c.name) }
                                    span class="text-xs" style="color:#888" { (c.pronouns) " · " (kit::js::short(c.age)) }
                                }
                                div class="text-xs mb-1.5" style="color:#a89888" { (c.archetype) " — " (c.role) }
                                p class="text-xs leading-snug mb-2 line-clamp-3" style="color:#cbbfae" { (c.personality) }
                                div class="flex items-center gap-2" {
                                    div class="flex-1 h-2 rounded-full overflow-hidden" style="background-color:rgba(255,255,255,0.08)" {
                                        div class="h-full rounded-full"
                                            style={ "width:" (kit::js::short(percent)) "%;background-color:" (c.color) } {}
                                    }
                                    span class="text-[11px] whitespace-nowrap" style={ "color:" (c.accent_color) } {
                                        (bond(a.map_or(0.0, |a| a.level)).unwrap_or("Stranger"))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn completion(store: &Store, local: &Local) -> Html {
    let state = &store.state;
    // `entered` has sent a reader without a story to the menu.
    let Some(world) = &state.world else { return html! {} };
    let near = closest(world, &state.affinity);
    let level = near.and_then(|c| state.affinity.get(&c.id)).map_or(0.0, |a| a.level);
    let poems = state.total_poems_written;
    html! {
        div data-key="complete" class="min-h-[100dvh] overflow-y-auto flex flex-col items-center-safe justify-center-safe px-4 py-10"
            style={ "background:radial-gradient(ellipse at center, " (near.map_or("#4A3B6B", |c| c.color.as_str())) "22, #13101a 70%)" } {
            div class="w-full max-w-lg text-center" {
                div class="text-xs tracking-[0.4em] uppercase mb-3" style="color:#c4a35a" { "Your story ends" }
                h1 class="text-3xl md:text-4xl mb-2" style="font-family:var(--font-cinzel, serif);color:#e8e0d0" { (world.title) }
                p class="text-sm italic mb-6" style="color:#a89888" { (for_settings(&world.tagline, &state.settings)) }
                @if let Some(c) = near {
                    div class="flex flex-col items-center mb-6" {
                        div class="w-28 h-32 rounded-xl overflow-hidden flex items-end justify-center mb-2"
                            style={ "background:linear-gradient(160deg, " (c.color) "40, transparent)" } {
                            @if let Some(url) = sprite_url(&c.pack_id, "happy") {
                                img src=(url) alt=(c.name) class="h-[120%] object-contain object-bottom";
                            }
                        }
                        p class="text-sm" style="color:#cbbfae" {
                            "You grew closest to "
                            span style={ "color:" (c.color) ";font-weight:600" } { (c.name) }
                            " — " (bond(level).unwrap_or("Familiar")) "."
                        }
                    }
                }
                div class="text-xs mb-6" style="color:#888" {
                    (kit::js::short(world.route_plan.total_chapters)) " chapters · " (kit::js::short(poems)) " poem"
                    (if poems == 1.0 { "" } else { "s" }) " written"
                }
                div class="flex flex-col items-center gap-2 mb-6" {
                    span class="text-xs" style="color:#a89888" { "Share this version" }
                    (share_seed(local, &world.seed, false))
                    (gallery::publish_button(store, &world.seed))
                }
                div class="flex flex-col sm:flex-row gap-3 justify-center" {
                    button type="button" data-do=(press(Msg::Replay)) class="px-5 py-3 rounded text-base active:scale-95 transition-transform"
                        style="background-color:rgba(42,34,53,0.7);border:1px solid rgba(196,163,90,0.25);color:#e8e0d0;font-family:var(--font-playfair, serif)" {
                        "↻ Replay this version"
                    }
                    button type="button" data-do=(press(Msg::Go(Screen::WorldSetup)))
                        class="px-5 py-3 rounded text-base active:scale-95 transition-transform" style=(PRIMARY) {
                        "✦ New story"
                    }
                }
                button type="button" data-do=(press(Msg::Go(Screen::Menu))) class="mt-5 text-xs pointer-coarse:min-h-11"
                    style="color:#777" { "← Main menu" }
            }
        }
    }
}
