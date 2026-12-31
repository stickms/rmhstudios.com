//! The title screen (`MainMenu.tsx`).

use kit::{Html, T, html};

use super::parts::share_seed;
use super::{Local, Msg, gallery, press};
use crate::engine::sprites::sprite_url;
use crate::engine::store::Store;
use crate::engine::types::Screen;
use crate::ui::{dusk, generating};

fn book_quill() -> Html {
    html! {
        svg viewBox="0 0 120 64" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"
            stroke-linejoin="round" aria-hidden="true" focusable="false" {
            path d="M60 20C48 13 30 13 12 17V52C30 48 48 48 60 54Z" fill="rgba(255,243,220,0.12)" {}
            path d="M60 20C72 13 90 13 108 17V52C90 48 72 48 60 54Z" fill="rgba(255,243,220,0.12)" {}
            path d="M60 20V54" {}
            path d="M21 25C31 23 42 24 52 28M21 32C31 30 42 31 52 35M21 39C31 37 42 38 52 42" stroke-width="1"
                opacity="0.7" {}
            path d="M68 28C78 24 88 24 98 26M68 35C78 31 88 31 98 33" stroke-width="1" opacity="0.7" {}
            path d="M74 46L112 6C109 19 99 31 87 39Z" fill="currentColor" fill-opacity="0.35" {}
            path d="M74 46L110 8M90 22L98 24M84 29L93 30" stroke-width="1.2" {}
        }
    }
}

fn pill(mark: &str, words: &str, msg: Msg, class: &str) -> Html {
    html! {
        button type="button" class=(class) data-do=(press(msg)) {
            span class="vc-btn__mark" aria-hidden="true" { (mark) }
            (words)
        }
    }
}

pub fn view(store: &Store, local: &Local, t: &T) -> Html {
    let state = &store.state;
    if state.is_syncing {
        return generating(
            t.s("loading-your-story", "Loading your story…"),
            &[
                t.s("step-finding-save", "Finding your save…"),
                t.s("step-waking-cast", "Waking the cast…"),
                t.s("step-returning-scene", "Returning to the scene…"),
            ],
            t.s("restoring-your-cast", "Restoring your cast and where you left off."),
            true,
        );
    }
    let tagline = match local.tagline {
        0 => t.s("menu-tagline-1", "A new emotional story every time — written for you."),
        1 => t.s("menu-tagline-2", "Your cast. Your bonds. Your seed to share."),
        2 => t.s("menu-tagline-3", "No two playthroughs are ever the same."),
        _ => t.s("menu-tagline-4", "Prompt a life, or let fate deal the cards."),
    };
    let still = state.settings.reduced_motion == Some(true);
    html! {
        div class="vc-screen" data-key="menu" data-reduced-motion=[still.then_some("true")] {
            (dusk(t, true))
            div class="vc-menu__inner" {
                header class="vc-hero" {
                    h1 class="vc-title" {
                        img class="vc-logo" src="/images/games/logos/versecraft.svg" alt=(t.s("game-title", "Versecraft"))
                            width="1120" height="538" decoding="async";
                    }
                    div class="vc-tagline-wrap" {
                        p class="vc-tagline" data-key={ "tagline-" (local.tagline) } { (tagline) }
                    }
                    div class="vc-ornament" { (book_quill()) }
                }
                div class="vc-panel" {
                    @if let Some(world) = &state.world {
                        div class="vc-story" data-key="story" style={ "background:linear-gradient(150deg, "
                            (world.characters.first().map_or("#4A3B6B", |c| c.color.as_str())) "33, rgba(36,16,70,0.85))" } {
                            p class="vc-story__label" { (t.s("current-story-label", "Your current story")) }
                            p class="vc-story__title" { (world.title) }
                            p class="vc-story__meta" {
                                (t.with("chapter-progress", "Chapter {{current}} of {{total}}", &[
                                    ("current", &(state.current_chapter_index + 1)),
                                    ("total", &kit::js::short(world.route_plan.total_chapters)),
                                ]))
                            }
                            div class="vc-avatars" {
                                @for c in world.characters.iter().take(5) {
                                    div class="vc-avatar" style={ "background:linear-gradient(160deg, " (c.color)
                                        "55, #241046);border:2px solid " (c.color) } {
                                        @if let Some(url) = sprite_url(&c.pack_id, "happy") {
                                            img src=(url) alt=(c.name);
                                        }
                                    }
                                }
                            }
                            div class="vc-story__actions" {
                                (pill("▸", t.s("continue", "Continue"), Msg::Continue, "vc-btn vc-btn--primary"))
                                (pill("♥", t.s("menu-cast", "Cast"), Msg::Go(Screen::Cast), "vc-btn"))
                            }
                            div class="vc-story__share" {
                                (share_seed(local, &world.seed, true))
                                (gallery::publish_button(store, &world.seed))
                            }
                        }
                    }
                    button type="button" class="vc-btn vc-btn--primary vc-new" data-do=(press(Msg::Go(Screen::WorldSetup))) {
                        span class="vc-new__title" { (t.s("new-story", "New Story")) }
                        span class="vc-new__note" { (t.s("new-story-note", "Prompt the life you want, or roll the dice.")) }
                    }
                    @if local.has_save && state.world.is_none() {
                        (pill("▸", t.s("continue", "Continue"), Msg::Continue, "vc-btn"))
                    }
                    div class="vc-grid" {
                        (pill("⧉", t.s("play-a-seed", "Play a seed"), Msg::Go(Screen::WorldSetup), "vc-btn"))
                        (pill("⚙", t.s("settings", "Settings"), Msg::Go(Screen::Settings), "vc-btn"))
                    }
                    a href="/games" class="vc-btn" {
                        span class="vc-btn__mark" aria-hidden="true" { "✕" }
                        (t.s("quit", "Quit"))
                    }
                }
                @if !state.is_logged_in && !local.checking {
                    p class="vc-hint" {
                        (t.s("sign-in-hint", "Sign in to save your stories to the cloud and replay them anywhere."))
                    }
                }
                p class="vc-brand" { "RMH STUDIOS" }
            }
        }
    }
}
