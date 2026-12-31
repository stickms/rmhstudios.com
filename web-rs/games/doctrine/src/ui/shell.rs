//! `app/routes/strategies.tsx`, its navigation and banner, and the dashboard (`strategies/index.tsx`).

use kit::{Html, T, html, use_t};

use super::api::Incident;
use super::parts::{PANEL, icon, rank_badge, streak, xp_bar};
use super::{Doctrine, Route};
use crate::engine::{FACTS, fixed1};

/// `(where, drawing, key, English)`.
const NAV: [(&str, &str, &str, &str); 7] = [
    ("/strategies", "house", "nav-dashboard", "Dashboard"),
    ("/strategies/puzzles", "puzzle", "nav-puzzles", "Puzzles"),
    ("/strategies/safehouse", "shield", "nav-safehouse", "Safehouse"),
    ("/strategies/incidents", "alert", "nav-incidents", "Incidents"),
    ("/strategies/sahur", "moon", "nav-sahur", "Sahur"),
    ("/strategies/puzzles/leaderboard", "trophy", "nav-leaderboard", "Leaderboard"),
    ("/strategies/profile", "user", "nav-profile", "Profile"),
];

fn path(route: &Route) -> &'static str {
    match route {
        Route::Dashboard => "/strategies",
        Route::Puzzles => "/strategies/puzzles",
        Route::Play(_) => "/strategies/puzzles/",
        Route::Archive => "/strategies/puzzles/archive",
        Route::Leaderboard => "/strategies/puzzles/leaderboard",
        Route::Safehouse => "/strategies/safehouse",
        Route::Drops => "/strategies/safehouse/drops",
        Route::Recruit => "/strategies/safehouse/recruit",
        Route::Incidents => "/strategies/incidents",
        Route::Sahur => "/strategies/sahur",
        Route::Profile => "/strategies/profile",
        Route::Standings => "/strategies/profile/reputation",
        Route::Xp => "/strategies/profile/xp",
        Route::Settings => "/strategies/profile/settings",
    }
}

fn active(route: &Route, to: &str) -> bool {
    path(route) == to || to != "/strategies" && path(route).starts_with(to)
}

pub fn banner(c: T) -> Html {
    html! {
        div class="h-7 flex items-center justify-center gap-2 text-xs font-mono tracking-wider shrink-0 select-none"
            style="background: var(--doctrine-bg-secondary, #141416); color: var(--doctrine-text-muted, #52525B); border-bottom: 1px solid rgba(255,255,255,0.06)" {
            span style="color: var(--doctrine-accent, #F97316)" { (c.s("doctrine-engine", "DOCTRINE ENGINE")) }
            span { "—" }
            span { (FACTS.phase) }
            span { "—" }
            span { (c.s("perpetual-beta", "PERPETUAL BETA")) }
        }
    }
}

pub fn nav(it: &Doctrine, c: T) -> Html {
    let shared = use_t("shared");
    html! {
        nav class="flex flex-col h-full" {
            div class="p-4 border-b border-white/10" {
                a href="/strategies" class="block" {
                    h2 class="text-sm font-bold tracking-widest uppercase" style="color: var(--doctrine-accent, #F97316)" {
                        "RMH Strategies"
                    }
                    p class="text-xs font-mono text-white/60 mt-0.5" { (FACTS.phase) }
                }
            }
            div class="flex-1 py-2 space-y-0.5 overflow-y-auto" {
                @for (to, drawing, key, english) in NAV {
                    @let here = active(&it.route, to);
                    a href=(to) aria-current=[here.then_some("page")]
                        class=(if here { "flex items-center gap-3 px-4 py-2.5 text-sm transition-colors text-white bg-white/10" } else { "flex items-center gap-3 px-4 py-2.5 text-sm transition-colors text-white/60 hover:text-white hover:bg-white/5" }) {
                        (icon(drawing, 18, "", ""))
                        span { (c.of(key, english)) }
                        @if key == "nav-sahur" && it.sahur_active {
                            span class="ms-auto text-xs font-bold px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-400 animate-pulse" {
                                (c.s("live-badge", "LIVE"))
                            }
                        }
                    }
                }
            }
            a href="/games" class="flex items-center gap-3 px-4 min-h-11 text-sm text-white/60 hover:text-white hover:bg-white/5 border-t border-white/10" {
                (icon("arrow-left", 18, "rtl:-scale-x-100", ""))
                (shared.s("back-to-games", "Back to games"))
            }
        }
    }
}

pub fn mobile_nav(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    let items = [
        ("/strategies", "house", t.s("nav-dashboard", "Dashboard")),
        ("/strategies/puzzles", "puzzle", t.s("nav-puzzles", "Puzzles")),
        ("/strategies/safehouse", "shield", t.s("nav-safehouse", "Safehouse")),
        ("/strategies/incidents", "alert", t.s("nav-incidents", "Incidents")),
        ("/strategies/profile", "user", t.s("nav-profile", "Profile")),
    ];
    html! {
        nav aria-label=(t.s("nav-mobile", "Strategies")) class="md:hidden fixed inset-x-3 z-40 flex items-center justify-around rounded-full border border-white/10 py-1"
            style="background: var(--doctrine-bg-secondary, #141416); bottom: calc(env(safe-area-inset-bottom, 0px) + 0.75rem)" {
            @for (to, drawing, label) in items {
                @let here = active(&it.route, to);
                a href=(to) aria-label=(label) aria-current=[here.then_some("page")]
                    class=(if here { "min-w-11 min-h-11 flex items-center justify-center transition-colors text-white" } else { "min-w-11 min-h-11 flex items-center justify-center transition-colors text-white/60 hover:text-white" }) {
                    (icon(drawing, 22, "", ""))
                }
            }
        }
    }
}

fn severity(severity: &str) -> &'static str {
    match severity {
        "COSMETIC" => "#6B7280",
        "DEGRADED" => "#F59E0B",
        "CATASTROPHIC" => "#DC2626",
        _ => "#EF4444",
    }
}

fn crisis(incident: &Incident) -> Html {
    let c = use_t("c-doctrine");
    let color = severity(&incident.severity);
    let style = ["background: ", color, "08; border: 1px solid ", color, "30; --dc-edge: ", color].concat();
    html! {
        a href="/strategies/incidents" class="block" {
            div class="dc-crisis rounded-lg p-3 flex items-center gap-3 cursor-pointer transition-colors hover:bg-white/[0.02]" style=(style) {
                (icon("alert", 16, "", &["color: ", color].concat()))
                div class="flex-1 min-w-0" {
                    div class="flex items-center gap-2" {
                        span class="text-xs font-mono" style=(["color: ", color].concat()) { (incident.codename) }
                        span class="text-xs font-mono uppercase px-1 rounded" style=(["color: ", color, "; background: ", color, "15"].concat()) {
                            (incident.severity)
                        }
                    }
                    p class="text-sm text-white/80 truncate" { (incident.title) }
                }
                span class="text-xs text-white/50 shrink-0" { (c.s("view-arrow", "View →")) }
            }
        }
    }
}

fn quick(to: &str, drawing: &str, label: &str, count: Option<(usize, &str)>, color: &str, pulse: bool) -> Html {
    let base = "rounded-lg p-3 md:p-4 flex flex-col items-center gap-2 text-center transition-colors hover:bg-white/[0.02] min-h-11";
    let class = if pulse { [base, " animate-pulse"].concat() } else { base.into() };
    html! {
        a href=(to) class=(class) style=(PANEL) {
            (icon(drawing, 20, "", &["color: ", color].concat()))
            span class="text-sm md:text-xs font-medium text-white/80" { (label) }
            @if let Some((count, counted)) = count.filter(|(count, _)| *count > 0) {
                span class="text-xs text-white/50" { (count) " " (counted) }
            }
        }
    }
}

fn project(name: &str, about: &str, status: &str, mine: bool, url: Option<&str>) -> Html {
    let c = use_t("c-doctrine");
    let color = match status {
        "active" => "#22C55E",
        "beta" => "#F59E0B",
        _ => "#6B7280",
    };
    let edge = if mine {
        "color-mix(in srgb, var(--doctrine-accent, #F97316) 19%, transparent)"
    } else {
        "rgba(255,255,255,0.06)"
    };
    html! {
        div class="rounded-lg p-4 space-y-2 transition-colors hover:bg-white/[0.02]"
            style=(["background: var(--doctrine-bg-secondary, #141416); border: 1px solid ", edge].concat()) {
            div class="flex items-center justify-between" {
                h3 class="text-sm font-semibold text-white/90" { (name) }
                span class="text-xs font-mono uppercase px-1.5 py-0.5 rounded" style=(["color: ", color, "; background-color: ", color, "15"].concat()) {
                    (status)
                }
            }
            p class="text-xs text-white/60" { (about) }
            div class="flex items-center justify-between" {
                @if mine {
                    span class="text-xs text-green-400/80 flex items-center gap-1" {
                        span class="w-1.5 h-1.5 rounded-full bg-green-400 inline-block" {}
                        (c.s("active", "Active"))
                    }
                }
                @if let Some(url) = url {
                    a href=(url) class="text-xs text-white/50 hover:text-white/80 flex items-center gap-1 min-h-11 md:min-h-0" {
                        (c.s("open", "Open")) " " (icon("external", 12, "", ""))
                    }
                }
            }
        }
    }
}

pub fn dashboard(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    let shared = use_t("shared");
    let active: Vec<&Incident> =
        it.incidents.had().map_or_else(Vec::new, |all| all.iter().filter(|i| i.status == "ACTIVE").collect());
    let puzzles = it.today.had().map_or(0, Vec::len);
    let next = it.sahur_minutes;
    let sahur = if it.sahur_active { t.s("sahur-live", "SAHUR LIVE") } else { t.s("sahur", "Sahur") };
    html! {
        div class="max-w-4xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            div {
                h1 class="text-2xl font-bold" style="color: var(--doctrine-text-primary)" {
                    (t.s("coalition-dashboard", "Coalition Dashboard"))
                }
            }
            @if let Some(rep) = it.reputation.had() {
                div class="rounded-xl p-5 space-y-4 dc-arrive" style=(PANEL) {
                    div class="flex items-center justify-between" {
                        (rank_badge(rep.total_xp, "text-sm px-2 py-1"))
                        (streak(rep))
                    }
                    (xp_bar(rep.total_xp))
                    @if rep.coalition_score > 1.0 {
                        p class="text-sm md:text-xs text-white/50 font-mono" {
                            (t.with("coalition-multiplier", "Coalition Multiplier: {{score}}x", &[("score", &fixed1(rep.coalition_score))]))
                        }
                    }
                }
            }
            @if !active.is_empty() {
                div class="space-y-2 dc-arrive" {
                    h2 class="text-sm md:text-xs font-mono uppercase tracking-wider" style="color: var(--doctrine-error)" {
                        (t.s("active-incidents", "Active Incidents"))
                    }
                    @for incident in &active {
                        (crisis(incident))
                    }
                }
            }
            div class="grid grid-cols-2 md:grid-cols-4 gap-2 md:gap-3" {
                (quick("/strategies/puzzles", "puzzle", t.s("puzzles", "Puzzles"), Some((puzzles, t.s("today", "today"))), "#F97316", false))
                (quick("/strategies/safehouse", "shield", t.s("safehouse", "Safehouse"), None, "#22D3EE", false))
                (quick("/strategies/incidents", "alert", t.s("incidents", "Incidents"), Some((active.len(), t.s("active", "active"))), "#EF4444", false))
                (quick("/strategies/sahur", "moon", sahur, None, if it.sahur_active { "#F59E0B" } else { "#6B7280" }, it.sahur_active))
            }
            @if !it.sahur_active {
                div class="rounded-lg p-4 flex items-center justify-between" style=(PANEL) {
                    div class="flex items-center gap-2" {
                        (icon("moon", 16, "text-amber-400/60", ""))
                        span class="text-sm md:text-xs text-white/60" { (t.s("next-sahur-mode", "Next Sahur Mode (3x XP)")) }
                    }
                    span class="text-sm md:text-xs font-mono text-white/50" {
                        @if next > 0 { (next / 60) "h " (next % 60) "m" } @else { "—" }
                    }
                }
            }
            div class="space-y-3" {
                h2 class="text-sm md:text-xs font-mono uppercase tracking-wider" style="color: var(--doctrine-text-muted)" {
                    (t.s("coalition", "Coalition"))
                }
                div class="grid grid-cols-1 md:grid-cols-2 gap-3" {
                    (project(t.s("project-daily-puzzles", "Daily Puzzles"), t.s("project-daily-puzzles-desc", "Alibi, Spectrum, Outcast, Chainlink, Impostor"), "active", true, Some("/strategies/puzzles")))
                    (project(t.s("project-safehouse", "Safehouse"), t.s("project-safehouse-desc", "Insider content, dev logs, disclosures"), "active", false, Some("/strategies/safehouse")))
                    (project(t.s("project-nightfall", "Nightfall Onslaught"), t.s("project-nightfall-desc", "Tower defense action game"), "beta", false, None))
                }
            }
            // The sidebar has it on a wide screen.
            a href="/games" class="md:hidden flex items-center gap-2 min-h-11 text-sm text-white/60" {
                (icon("arrow-left", 16, "rtl:-scale-x-100", ""))
                (shared.s("back-to-games", "Back to games"))
            }
        }
    }
}
