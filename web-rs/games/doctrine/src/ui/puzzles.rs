//! `strategies/puzzles/{index,archive,leaderboard}.tsx`.

use kit::{Html, act, html, use_t};

use super::api::Person;
use super::parts::{loading, streak, table_wait};
use super::{Doctrine, Load, MODES, Msg};
use crate::engine::fixed1;

/// `(mode, name, key, English, colour)`.
const INFO: [(&str, &str, &str, &str, &str); 5] = [
    ("ALIBI", "Alibi", "mode-alibi-desc", "Find the liar among suspects", "#EF4444"),
    ("SPECTRUM", "Spectrum", "mode-spectrum-desc", "Arrange items on a scale", "#8B5CF6"),
    ("OUTCAST", "Outcast", "mode-outcast-desc", "Find the word that doesn't belong", "#22C55E"),
    ("CHAINLINK", "Chainlink", "mode-chainlink-desc", "Connect words in a chain", "#3B82F6"),
    ("IMPOSTOR", "Impostor", "mode-impostor-desc", "Spot the wrong definition", "#F59E0B"),
];

pub fn name_of(user: Option<&Person>) -> String {
    let t = use_t("r-strategies");
    let named = user.and_then(|user| user.name.as_ref().or(user.handle.as_ref()));
    named.map_or_else(|| t.s("anonymous", "Anonymous").to_owned(), String::clone)
}

pub fn index(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            div class="flex items-center justify-between" {
                div {
                    h1 class="text-xl font-bold" style="color: var(--doctrine-text-primary)" { (t.s("todays-puzzles", "Today's Puzzles")) }
                    p class="text-sm mt-1" style="color: var(--doctrine-text-muted)" {
                        (t.s("puzzles-tagline", "One thing. Maximum intensity. No second chances."))
                    }
                }
                @if let Some(rep) = it.reputation.had() { (streak(rep)) }
            }
            @if it.today.waits() {
                (loading(t.s("puzzles-loading", "Loading puzzles…"), "grid grid-cols-1 md:grid-cols-2 gap-3", 5, "h-28"))
            }
            div class="grid grid-cols-1 md:grid-cols-2 gap-3 dc-arrive" {
                @for puzzle in it.today.had().into_iter().flatten() {
                    @let (_, name, key, english, color) = INFO.iter().find(|info| info.0 == puzzle.mode).copied()
                        .unwrap_or(("", "", "", "", "#6B7280"));
                    a href=(["/strategies/puzzles/", &puzzle.mode.to_ascii_lowercase()].concat()) data-key=(puzzle.id)
                        class="block rounded-lg p-5 space-y-2 transition-transform hover:scale-[1.01] active:scale-[0.99]"
                        style=(["background: var(--doctrine-bg-secondary); border: 1px solid ", color, "20"].concat()) {
                        div class="flex items-center justify-between" {
                            span class="text-xs font-mono font-bold uppercase" style=(["color: ", color].concat()) {
                                (if name.is_empty() { puzzle.mode.as_str() } else { name })
                            }
                            div class="flex gap-0.5" {
                                @for dot in 0..5 {
                                    div class="w-1.5 h-1.5 rounded-full" style=(["background: ", if dot < puzzle.difficulty { color } else { "rgba(255,255,255,0.1)" }].concat()) {}
                                }
                            }
                        }
                        p class="text-sm text-white/80" { (if key.is_empty() { english } else { t.of(key, english) }) }
                        @if puzzle.is_sahur {
                            span class="text-xs font-bold text-amber-400" { (t.s("sahur-exclusive", "SAHUR EXCLUSIVE")) }
                        }
                    }
                }
            }
            div class="flex flex-wrap gap-x-4" {
                a href="/strategies/puzzles/archive" class="text-xs text-white/50 hover:text-white/80 transition-colors min-h-11 flex items-center" {
                    (t.s("browse-archive", "Browse Archive →"))
                }
                a href="/strategies/puzzles/leaderboard" class="text-xs text-white/50 hover:text-white/80 transition-colors min-h-11 flex items-center" {
                    (t.s("leaderboards-index", "Leaderboards →"))
                }
            }
        }
    }
}

pub fn archive() -> Html {
    let t = use_t("r-strategies");
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            h1 class="text-xl font-bold" style="color: var(--doctrine-text-primary)" { (t.s("puzzle-archive", "Puzzle Archive")) }
            p class="text-sm" style="color: var(--doctrine-text-muted)" {
                (t.s("archive-description", "Browse past puzzles. History is classified until it isn't."))
            }
            div class="text-center py-16" {
                p class="text-sm text-white/50" { (t.s("archive-coming-soon", "Archive coming in Phase 1: First Light")) }
            }
        }
    }
}

pub fn leaderboard(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    let scores = &it.scores[it.tab];
    const PAD: &str = "px-2.5 md:px-4 py-2.5 md:py-2";
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            (super::parts::heading(t, "leaderboards", t.s("leaderboards", "Leaderboards"), "trophy"))
            div role="group" aria-label=(t.s("leaderboard-mode", "Puzzle mode")) class="flex gap-1 overflow-x-auto" {
                @for (at, mode) in MODES.iter().enumerate() {
                    button type="button" data-do=(act(&Msg::Tab(at))) aria-pressed=(if it.tab == at { "true" } else { "false" })
                        class=(if it.tab == at { "px-3 py-2.5 md:py-1.5 text-sm md:text-xs font-mono rounded transition-colors shrink-0 min-h-11 md:min-h-0 text-white bg-white/10" } else { "px-3 py-2.5 md:py-1.5 text-sm md:text-xs font-mono rounded transition-colors shrink-0 min-h-11 md:min-h-0 text-white/60 hover:text-white/90" }) {
                        (mode)
                    }
                }
            }
            div class="rounded-lg overflow-x-auto" style="border: 1px solid rgba(255,255,255,0.06)" {
                table class="w-full text-sm" {
                    thead {
                        tr style="background: var(--doctrine-bg-secondary)" {
                            th scope="col" class="text-start px-2.5 md:px-4 py-2 text-xs font-mono text-white/50" { "#" }
                            th scope="col" class="text-start px-2.5 md:px-4 py-2 text-xs font-mono text-white/50" { (t.s("player", "Player")) }
                            th scope="col" class="text-end px-2.5 md:px-4 py-2 text-xs font-mono text-white/50" { (t.s("score", "Score")) }
                            th scope="col" class="text-end px-2.5 md:px-4 py-2 text-xs font-mono text-white/50" { (t.s("time", "Time")) }
                        }
                    }
                    @if scores.waits() {
                        (table_wait(t.s("leaderboard-loading", "Loading the leaderboard…"), &[(PAD, "1.25rem", false), (PAD, "8rem", false), (PAD, "2.5rem", true), (PAD, "2.5rem", true)]))
                    } @else {
                        tbody class="dc-arrive" {
                            @for row in scores.had().into_iter().flatten() {
                                tr class="border-t border-white/[0.04] hover:bg-white/[0.02]" {
                                    td class="px-2.5 md:px-4 py-2.5 md:py-2 font-mono text-white/60" { (row.rank) }
                                    td class="px-2.5 md:px-4 py-2.5 md:py-2 text-white/80" { (name_of(row.user.as_ref())) }
                                    td class="px-2.5 md:px-4 py-2.5 md:py-2 text-end font-mono" style="color: var(--doctrine-accent)" { (row.score) }
                                    td class="px-2.5 md:px-4 py-2.5 md:py-2 text-end font-mono text-white/60" { (fixed1(row.time_ms / 1000.0)) "s" }
                                }
                            }
                            @if matches!(scores, Load::No) || scores.had().is_some_and(Vec::is_empty) {
                                tr {
                                    td colspan="4" class="px-4 py-8 text-center text-white/50" {
                                        (t.s("no-submissions", "No submissions yet today. Be the first."))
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
