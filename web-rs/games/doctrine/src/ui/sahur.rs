//! `strategies/sahur.tsx` and `sahur-overlay.tsx`.

use kit::{Html, T, act, html, use_t};

use super::parts::{PANEL, icon};
use super::{Doctrine, Msg};
use crate::engine::FACTS;

/// Over the whole page for three seconds as the window opens, or until it is pressed.
pub fn overlay(it: &Doctrine, c: T) -> Html {
    if !(it.sahur_active && it.greeting) {
        return html! {};
    }
    html! {
        button type="button" data-key="greeting" data-do=(act(&Msg::Enter))
            class="dc-greeting fixed inset-0 z-[100] flex w-full items-center justify-center cursor-pointer"
            style="background: radial-gradient(ellipse at center, #2D1A00 0%, #1A0F00 50%, #0A0500 100%)" {
            span class="dc-pop block text-center px-6" {
                span class="dc-beat block text-5xl md:text-7xl font-black tracking-tight" style="color: #F59E0B; text-shadow: 0 0 40px rgba(245,158,11,0.5)" {
                    (FACTS.sahur.greeting)
                }
                span class="block text-base md:text-lg text-amber-300/60 mt-3 md:mt-4 font-mono" {
                    (it.sahur_minutes) " minutes remaining — " (FACTS.sahur.xp_multiplier) "x XP"
                }
                span class="block text-sm text-amber-300/60 mt-4 md:mt-6" { (c.s("tap-to-enter", "Tap to enter")) }
            }
        }
    }
}

pub fn page(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    let minutes = it.sahur_minutes;
    let times = FACTS.sahur.xp_multiplier;
    if it.sahur_active {
        return html! {
            div class="max-w-3xl mx-auto px-4 py-6 space-y-8 pb-20 md:pb-6" data-key="open" {
                div class="text-center space-y-4" {
                    h1 class="text-4xl font-black" style="color: #F59E0B; text-shadow: 0 0 30px rgba(245,158,11,0.4)" {
                        (FACTS.sahur.greeting)
                    }
                    div class="flex items-center justify-center gap-4" {
                        span class="flex items-center gap-1 text-sm font-bold text-amber-400" {
                            (icon("zap", 16, "", "")) " " (t.with("xp-multiplier-label", "{{multiplier}}x XP", &[("multiplier", &times)]))
                        }
                        span class="flex items-center gap-1 text-sm text-amber-300/60" {
                            (icon("clock", 16, "", "")) " " (t.count("min-remaining", "{{count}} min remaining", "{{count}} min remaining", minutes))
                        }
                    }
                }
                div class="rounded-xl p-6 text-center space-y-4" style="background: rgba(245,158,11,0.05); border: 1px solid rgba(245,158,11,0.2)" {
                    (icon("moon", 32, "mx-auto text-amber-400", ""))
                    h2 class="text-lg font-bold text-amber-300" { (t.s("sahur-challenge-heading", "Sahur Challenge")) }
                    p class="text-sm text-amber-300/60" {
                        (t.s("sahur-challenge-desc", "The exclusive 3 AM puzzle is available now. Complete it before the window closes. Miss it and it's gone. No archive. No second chance."))
                    }
                    a href="/strategies/puzzles" class="inline-flex items-center min-h-11 px-6 rounded-lg text-sm font-bold transition hover:brightness-110"
                        style="background: #F59E0B; color: #000" {
                        (t.s("play-sahur-puzzle", "Play Sahur Puzzle"))
                    }
                }
                div class="text-center" {
                    p class="text-xs font-mono text-amber-400/60" {
                        (t.s("temporal-monopoly", "TEMPORAL MONOPOLY — THIS CONTENT SELF-DESTRUCTS AT 4:00 AM"))
                    }
                }
            }
        };
    }
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" data-key="closed" {
            div class="flex items-center gap-2" {
                (icon("moon", 20, "text-white/50", ""))
                h1 class="text-xl font-bold" style="color: var(--doctrine-text-primary)" { (t.s("sahur-mode-title", "Sahur Mode")) }
            }
            div class="rounded-xl p-8 text-center space-y-6" style=(PANEL) {
                (icon("moon", 48, "mx-auto text-white/10", ""))
                h2 class="text-lg font-semibold text-white/60" { (t.s("not-active", "Not Active")) }
                p class="text-sm text-white/50 max-w-md mx-auto" {
                    (t.s("not-active-desc", "Sahur Mode activates between 3:00–4:00 AM in your local timezone. Triple XP. Exclusive puzzles. Bat cursor. TUNG TUNG TUNG."))
                }
                div class="inline-flex items-center gap-2 px-4 py-2 rounded-lg" style="background: var(--doctrine-bg-tertiary)" {
                    (icon("clock", 14, "text-white/50", ""))
                    span class="text-sm font-mono text-white/60" {
                        @if minutes > 0 {
                            (t.with("until-sahur", "{{hours}}h {{minutes}}m until Sahur", &[("hours", &(minutes / 60)), ("minutes", &(minutes % 60))]))
                        } @else {
                            (t.s("calculating", "Calculating..."))
                        }
                    }
                }
            }
            div class="rounded-lg p-4 space-y-2" style=(PANEL) {
                h3 class="text-xs font-mono uppercase tracking-wider text-white/60" { (t.s("what-happens-heading", "What happens during Sahur")) }
                ul class="text-xs text-white/50 space-y-1" {
                    li { "• " (t.with("benefit-xp", "All XP earned is multiplied by {{multiplier}}x", &[("multiplier", &times)])) }
                    li { "• " (t.s("benefit-puzzle", "An exclusive puzzle appears (no archive, no replays)")) }
                    li { "• " (t.s("benefit-theme", "The entire UI transforms with the Sahur theme")) }
                    li { "• " (t.s("benefit-badge", "Participation earns a unique daily badge on your profile")) }
                    li { "• " (t.s("benefit-cursor", "The cursor becomes a baseball bat")) }
                }
            }
        }
    }
}
