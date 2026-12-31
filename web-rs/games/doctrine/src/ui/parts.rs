//! What several pages show: the drawings, the XP bar and rank, the streak, the reactions and the divisiveness badge.

use kit::{Html, T, act, html, number, use_t};

use super::Msg;
use super::api::Reputation;
use crate::engine::{self, ICONS, Reactions};

/// A lucide drawing by the name `tables.ts` gives it.
pub fn icon(name: &str, size: u32, class: &str, style: &str) -> Html {
    let inner = ICONS.get(name).map_or("", |drawing| drawing.0);
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width=(size) height=(size) viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
            class=(class) style=(style) {
            (Html::from_already_escaped_const(inner))
        }
    }
}

/// The card a section stands on.
pub const PANEL: &str = "background: var(--doctrine-bg-secondary); border: 1px solid rgba(255,255,255,0.06)";

pub fn heading(t: T, key: &str, english: &'static str, icon_name: &str) -> Html {
    let title = t.of(key, english);
    html! {
        div class="flex items-center gap-2" {
            (icon(icon_name, 20, "", "color: var(--doctrine-accent)"))
            h1 class="text-xl font-bold" style="color: var(--doctrine-text-primary)" { (title) }
        }
    }
}

/// Still wells while something loads, named for a screen reader.
pub fn loading(label: &str, class: &str, blocks: usize, block: &str) -> Html {
    let well = ["rounded-lg ", block].concat();
    html! {
        div role="status" aria-busy="true" class=(class) {
            span class="sr-only" { (label) }
            @for _ in 0..blocks {
                div aria-hidden="true" class=(well) style="background: var(--doctrine-bg-secondary)" {}
            }
        }
    }
}

/// A table's rows while it loads: `(padding, width, at the end)` for each column.
pub fn table_wait(label: &str, cells: &[(&str, &str, bool)]) -> Html {
    html! {
        tbody aria-busy="true" {
            @for row in 0..8 {
                tr class="border-t border-white/[0.04]" aria-hidden=[(row > 0).then_some("true")] {
                    @for (at, (pad, width, end)) in cells.iter().enumerate() {
                        td class=(pad) {
                            @if row == 0 && at == 0 {
                                span class="sr-only" role="status" { (label) }
                            }
                            span aria-hidden="true" class=(if *end { "flex h-[1lh] items-center justify-end" } else { "flex h-[1lh] items-center" }) {
                                span class="block h-[0.72em] rounded-sm"
                                    style=(["background: var(--doctrine-bg-secondary); inline-size: ", width].concat()) {}
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn rank_badge(xp: i64, size: &str) -> Html {
    let rank = engine::rank(xp);
    let class = ["inline-flex items-center gap-1 rounded font-medium ", size].concat();
    html! {
        span class=(class) style="background: color-mix(in srgb, var(--doctrine-accent, #F97316) 8%, transparent); color: var(--doctrine-accent, #F97316)" {
            span { (rank.badge) }
            span { (rank.name) }
        }
    }
}

pub fn xp_bar(xp: i64) -> Html {
    let c = use_t("c-doctrine");
    let here = engine::rank(xp);
    let (next, done) = engine::progress(xp);
    let width = ["transform: scaleX(", &done.to_string(), "); background: linear-gradient(90deg, var(--doctrine-accent, #F97316), color-mix(in srgb, var(--doctrine-accent, #F97316) 53%, transparent))"].concat();
    html! {
        div class="space-y-1.5" {
            div class="flex items-center justify-between text-xs" {
                span class="font-medium text-white/80" { (here.badge) " " (here.name) }
                @if let Some(next) = next {
                    span class="text-white/60" {
                        (c.with("xp-progress", "{{current}} / {{max}} XP", &[("current", &number(xp as f64)), ("max", &number(next.min_xp as f64))]))
                    }
                }
            }
            div class="h-2 rounded-full overflow-hidden" style="background: var(--doctrine-bg-tertiary, #1C1C20)" {
                div class="h-full w-full origin-left transition-[transform,background-color] duration-500" style=(width) {}
            }
            @if let Some(next) = next {
                p class="text-xs text-white/50" {
                    (c.with("xp-to-next-rank", "{{xp}} XP to {{badge}} {{name}}", &[("xp", &number((next.min_xp - xp) as f64)), ("badge", &next.badge), ("name", &next.name)]))
                }
            }
        }
    }
}

pub fn streak(rep: &Reputation) -> Html {
    let c = use_t("c-doctrine");
    let now = rep.current_streak;
    let flame = match now {
        14.. => "color: #EF4444",
        7.. => "color: #F97316",
        1.. => "color: #F59E0B",
        _ => "color: #52525B",
    };
    html! {
        div class="flex items-center gap-3" {
            div class=(if now >= 14 { "flex items-center gap-1.5 dc-shake" } else { "flex items-center gap-1.5" }) {
                (icon("flame", 20, if now > 0 { "fill-current" } else { "" }, flame))
                span class="text-lg font-bold tabular-nums" style=(if now > 0 { "color: #F5F5F5" } else { "color: #8a8a94" }) {
                    (now)
                }
            }
            div class="text-xs text-white/50 leading-tight" {
                p { (c.s("day-streak", "day streak")) }
                p { (c.with("best-streak", "best: {{longestStreak}}", &[("longestStreak", &rep.longest_streak)])) }
            }
        }
    }
}

pub fn divisiveness(reactions: &Reactions) -> Html {
    let di = reactions.divisiveness();
    if di == 0 {
        return html! {};
    }
    let color = engine::divisive_color(di);
    let style = ["color: ", color, "; background-color: color-mix(in srgb, ", color, " 8%, transparent)"].concat();
    html! {
        span class="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-xs font-mono" style=(style) {
            span class="font-bold" { (di) }
            span class="opacity-70" { "DI" }
        }
    }
}

/// `(the name sent, the drawing, what it is called, its colour)`.
pub const REACTIONS: [(&str, &str, &str, &str); 6] = [
    ("FIRE", "🔥", "Fire", "color: var(--doctrine-reaction-fire, #F97316)"),
    ("BASED", "💪", "Based", "color: var(--doctrine-reaction-based, #22C55E)"),
    ("MID", "😐", "Mid", "color: var(--doctrine-reaction-mid, #6B7280)"),
    ("CRINGE", "😬", "Cringe", "color: var(--doctrine-reaction-cringe, #A855F7)"),
    ("TRASH", "🗑️", "Trash", "color: var(--doctrine-reaction-trash, #EF4444)"),
    ("TUNG", "🪵", "TUNG", "color: var(--doctrine-reaction-tung, #A16207)"),
];

/// What a reaction is to.
pub const SAFEHOUSE: u8 = 0;
pub const DISCLOSURE: u8 = 1;
pub const INCIDENT: u8 = 2;

pub fn reaction_bar(counts: &Reactions, kind: u8, id: &str, busy: bool) -> Html {
    let had = [counts.fire, counts.based, counts.mid, counts.cringe, counts.trash, counts.tung];
    html! {
        div class="flex items-center gap-1 md:gap-1.5 flex-wrap" {
            @for (at, (_, drawing, name, color)) in REACTIONS.iter().enumerate() {
                button type="button" class="dc-react inline-flex items-center gap-1 px-2.5 py-2 md:px-2 md:py-1 rounded-full text-xs transition-colors min-h-11 md:min-h-0 bg-white/5 hover:bg-white/10"
                    data-do=(act(&Msg::React(kind, id.into(), at))) disabled[busy] title=(name) aria-label=(name) aria-pressed="false" {
                    span aria-hidden="true" class="text-base md:text-sm" { (drawing) }
                    @if had[at] > 0 {
                        span class="text-xs tabular-nums" style=(color) { (had[at]) }
                    }
                }
            }
        }
    }
}
