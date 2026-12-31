//! The frame every page of /strategies is drawn in (`app/routes/strategies.tsx`, `features/doctrine/ui/layout`), and
//! the pieces several of them share.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::Address;
use site_ui::dates::{Day, Moment};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, markup};
use site_ui::link::current_path;
use site_ui::pages::{Answers, Drawn, Head, Image, drawn};

use super::calc::{self, Reactions};

const PHASE: &str = "Phase 0: Genesis";
pub const XP_MULTIPLIER: u32 = 3;
pub const GREETING: &str = "TUNG TUNG TUNG SAHUUUUUR";
/// The description of the app in the catalogue (`features/doctrine/catalog.ts`).
pub const ABOUT: &str = "The coalition command center: daily puzzles, a tiered safehouse, reputation, Sahur Mode.";
pub const PANEL: &str = "background:var(--doctrine-bg-secondary);border:1px solid rgba(255,255,255,0.06)";
pub const HEADING: &str = "color:var(--doctrine-text-primary)";
pub const MUTED: &str = "color:var(--doctrine-text-muted)";
pub const ACCENT: &str = "color:var(--doctrine-accent)";

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sahur {
    pub active: bool,
    pub minutes_remaining: i64,
}

#[derive(Deserialize)]
struct SahurAnswer {
    status: Sahur,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reputation {
    pub total_xp: i64,
    pub current_streak: i64,
    pub longest_streak: i64,
    #[serde(default)]
    pub coalition_score: f64,
    #[serde(default)]
    pub sahur_count: i64,
}

pub const STATUS: &str = "/api/doctrine/sahur/status";

/// Every page's first ask.
pub fn status_ask(_: &Address) -> Vec<String> {
    vec![STATUS.to_owned()]
}

pub fn reputation_ask(_: &Address) -> Vec<String> {
    vec!["/api/doctrine/reputation".to_owned()]
}

/// Inactive where it could not be asked, as the hook's silent failure leaves it.
pub fn sahur_of(answers: &Answers) -> Sahur {
    answers.found::<SahurAnswer>(0).map(|a| a.status).unwrap_or_default()
}

pub fn now() -> Moment {
    Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    )
}

/// A lucide icon at `size`, with what else it is told.
pub fn ic<S: Into<String>>(icon: Icon, size: u32, class: &str, style: S) -> impl IntoView + use<S> {
    sized(icon, size, class, style.into(), "none")
}

pub fn sized(icon: Icon, size: u32, class: &str, style: String, fill: &'static str) -> impl IntoView + use<> {
    let whole = markup(icon, class);
    let (open, rest) = whole.split_once('>').unwrap_or_default();
    let body = rest.strip_suffix("</svg>").unwrap_or(rest).to_owned();
    let class = open.split_once("class=\"").and_then(|(_, c)| c.split_once('"')).map(|(c, _)| c.to_owned());
    let style = (!style.is_empty()).then_some(style);
    view! {
        <svg
            xmlns="http://www.w3.org/2000/svg"
            width=size
            height=size
            viewBox="0 0 24 24"
            fill=fill
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            class=class
            style=style
            aria-hidden="true"
            inner_html=body
        ></svg>
    }
}

/// A number the browser writes again in the reader's language.
pub fn num(n: i64) -> impl IntoView + use<> {
    view! { <span data-n=n>{calc::grouped(n)}</span> }
}

/// A moment's day, written again in the browser where the reader is. `medium` is `dateStyle: 'medium'`; the other is
/// `toLocaleDateString()`.
pub fn date(at: &str, medium: bool) -> impl IntoView + use<> {
    let text = Moment::read(at).map(|at| {
        if medium {
            return at.day(Day::Medium);
        }
        let iso = at.iso();
        let part = |from: usize, to: usize| iso.get(from..to).and_then(|s| s.parse::<u32>().ok()).unwrap_or_default();
        format!("{}/{}/{}", part(5, 7), part(8, 10), part(0, 4))
    });
    view! { <span data-date=at.to_owned() data-medium=medium.then_some("")>{text.unwrap_or_else(|| "Invalid Date".into())}</span> }
}

/// The plural forms of a phrase, for the browser to pick from as its count changes.
pub fn forms(namespace: &str, key: &str, one: &'static str, other: &'static str) -> String {
    let t = use_t(namespace);
    let mut out = serde_json::Map::new();
    out.insert("one".into(), t.own(&format!("{key}_one")).unwrap_or(one).into());
    out.insert("other".into(), t.own(&format!("{key}_other")).unwrap_or(other).into());
    for category in ["zero", "two", "few", "many"] {
        if let Some(word) = t.own(&format!("{key}_{category}")) {
            out.insert(category.into(), word.into());
        }
    }
    serde_json::Value::Object(out).to_string()
}

pub fn rank_badge(xp: i64, size: &'static str) -> impl IntoView {
    let rank = calc::rank(xp);
    let sizes = if size == "lg" { "text-base px-3 py-1.5" } else { "text-sm px-2 py-1" };
    view! {
        <span
            class=format!("inline-flex items-center gap-1 rounded font-medium {sizes}")
            style="background:var(--doctrine-accent, #F97316)15;color:var(--doctrine-accent, #F97316)"
        >
            <span>{rank.badge}</span>
            <span>{rank.name}</span>
        </span>
    }
}

pub fn streak(streak: i64, longest: i64) -> impl IntoView {
    let t = use_t("c-doctrine");
    let on_fire = streak >= 14;
    let flame = if on_fire {
        "#EF4444"
    } else if streak >= 7 {
        "#F97316"
    } else if streak > 0 {
        "#F59E0B"
    } else {
        "#52525B"
    };
    view! {
        <div class="flex items-center gap-3">
            <div class=if on_fire { "flex items-center gap-1.5 doctrine-on-fire" } else { "flex items-center gap-1.5" }>
                {sized(Icon::Flame, 20, "", format!("color:{flame}"), if streak > 0 { "currentColor" } else { "none" })}
                <span
                    class="text-lg font-bold tabular-nums"
                    style=format!("color:{}", if streak > 0 { "#F5F5F5" } else { "#52525B" })
                >
                    {streak}
                </span>
            </div>
            <div class="text-xs text-white/50 leading-tight">
                <p>{t.s("day-streak", "day streak")}</p>
                <p>{t.with("best-streak", "best: {{longestStreak}}", &[("longestStreak", &longest)]).into_owned()}</p>
            </div>
        </div>
    }
}

pub fn divisive(counts: Reactions) -> Option<impl IntoView> {
    let di = calc::divisiveness(counts);
    let color = match di {
        70.. => "var(--color-reaction-fire, #F97316)",
        50.. => "var(--color-warning, #EAB308)",
        20.. => "var(--color-text-secondary, #A1A1AA)",
        _ => "var(--color-text-muted, #52525B)",
    };
    (di > 0).then(|| {
        view! {
            <span
                class="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-xs font-mono"
                style=format!("color:{color};background-color:{color}15")
            >
                <span class="font-bold">{di}</span>
                <span class="opacity-70">"DI"</span>
            </span>
        }
    })
}

/// `ReactionBar`. `target` is the field of the reaction's body that names what it is on.
pub fn reaction_bar(counts: Reactions, target: &'static str, id: &str) -> impl IntoView + use<> {
    const REACTIONS: [(&str, &str, &str); 6] = [
        ("\u{1f525}", "Fire", "var(--doctrine-reaction-fire, #F97316)"),
        ("\u{1f4aa}", "Based", "var(--doctrine-reaction-based, #22C55E)"),
        ("\u{1f610}", "Mid", "var(--doctrine-reaction-mid, #6B7280)"),
        ("\u{1f62c}", "Cringe", "var(--doctrine-reaction-cringe, #A855F7)"),
        ("\u{1f5d1}\u{fe0f}", "Trash", "var(--doctrine-reaction-trash, #EF4444)"),
        ("\u{1fab5}", "TUNG", "var(--doctrine-reaction-tung, #A16207)"),
    ];
    view! {
        <div class="flex items-center gap-1 md:gap-1.5 flex-wrap" data-reactions=target data-id=id.to_owned()>
            {REACTIONS
                .iter()
                .zip(calc::REACTION_KEYS)
                .zip(counts)
                .map(|(((emoji, label, color), key), count)| {
                    view! {
                        <button
                            class="doctrine-react inline-flex items-center gap-1 px-2.5 py-2 md:px-2 md:py-1 rounded-full text-xs transition-colors min-h-11 md:min-h-0 bg-white/5 hover:bg-white/10"
                            title=*label
                            type="button"
                            aria-label=*label
                            aria-pressed="false"
                            data-react=key.to_ascii_uppercase()
                        >
                            <span aria-hidden="true" class="text-base md:text-sm">{*emoji}</span>
                            {(count > 0)
                                .then(|| {
                                    view! {
                                        <span class="text-xs md:text-xs tabular-nums" style=format!("color:{color}")>
                                            {count}
                                        </span>
                                    }
                                })}
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

/// `DoctrineLoading`'s blocks and table rows are only for what the browser fetches; a page is sent with its answers.
pub fn loading_rows(label: &'static str, cells: &'static [(&'static str, &'static str, bool)]) -> impl IntoView {
    view! {
        <tbody aria-busy="true">
            {(0..8)
                .map(|row| {
                    view! {
                        <tr class="border-t border-white/[0.04]" aria-hidden=(row > 0).then_some("true")>
                            {cells
                                .iter()
                                .enumerate()
                                .map(|(i, (pad, width, end))| {
                                    view! {
                                        <td class=*pad>
                                            {(row == 0 && i == 0)
                                                .then(|| view! { <span class="sr-only" role="status">{label}</span> })}
                                            <span
                                                aria-hidden="true"
                                                class=if *end { "flex h-[1lh] items-center justify-end" } else { "flex h-[1lh] items-center" }
                                            >
                                                <span
                                                    class="block h-[0.72em] rounded-sm"
                                                    style=format!("background:var(--doctrine-bg-secondary);inline-size:{width}")
                                                ></span>
                                            </span>
                                        </td>
                                    }
                                })
                                .collect_view()}
                        </tr>
                    }
                })
                .collect_view()}
        </tbody>
    }
}

fn is_within(path: &str, to: &str) -> bool {
    path == to || (to != "/strategies" && path.starts_with(to))
}

fn sidebar(sahur: bool) -> impl IntoView {
    let t = use_t("c-doctrine");
    let path = current_path();
    let items = [
        ("/strategies", Icon::Home, t.s("nav-dashboard", "Dashboard")),
        ("/strategies/puzzles", Icon::Puzzle, t.s("nav-puzzles", "Puzzles")),
        ("/strategies/safehouse", Icon::Shield, t.s("nav-safehouse", "Safehouse")),
        ("/strategies/incidents", Icon::AlertTriangle, t.s("nav-incidents", "Incidents")),
        ("/strategies/sahur", Icon::Moon, t.s("nav-sahur", "Sahur")),
        ("/strategies/puzzles/leaderboard", Icon::Trophy, t.s("nav-leaderboard", "Leaderboard")),
        ("/strategies/profile", Icon::User, t.s("nav-profile", "Profile")),
    ];
    view! {
        <nav class="flex flex-col h-full">
            <div class="p-4 border-b border-white/10">
                <a href="/strategies" class="block">
                    <h2 class="text-sm font-bold tracking-widest uppercase" style="color:var(--doctrine-accent, #F97316)">
                        "RMH Strategies"
                    </h2>
                    <p class="text-xs font-mono text-white/60 mt-0.5">{PHASE}</p>
                </a>
            </div>
            <div class="flex-1 py-2 space-y-0.5 overflow-y-auto">
                {items
                    .map(|(to, glyph, label)| {
                        let active = is_within(&path, to);
                        let tone = if active { "text-white bg-white/10" } else { "text-white/60 hover:text-white hover:bg-white/5" };
                        view! {
                            <a
                                href=to
                                class=format!("flex items-center gap-3 px-4 py-2.5 text-sm transition-colors {tone}")
                                aria-current=active.then_some("page")
                            >
                                {ic(glyph, 18, "", "")}
                                <span>{label}</span>
                                {(to == "/strategies/sahur")
                                    .then(|| {
                                        view! {
                                            <span
                                                class="ms-auto text-xs font-bold px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-400 animate-pulse"
                                                data-sahur-only=""
                                                hidden=!sahur
                                            >
                                                {t.s("live-badge", "LIVE")}
                                            </span>
                                        }
                                    })}
                            </a>
                        }
                    })
                    .collect_view()}
            </div>
        </nav>
    }
}

fn mobile_nav() -> impl IntoView {
    let t = use_t("r-strategies");
    let path = current_path();
    let items = [
        ("/strategies", Icon::Home, t.s("nav-dashboard", "Dashboard")),
        ("/strategies/puzzles", Icon::Puzzle, t.s("nav-puzzles", "Puzzles")),
        ("/strategies/safehouse", Icon::Shield, t.s("nav-safehouse", "Safehouse")),
        ("/strategies/incidents", Icon::AlertTriangle, t.s("nav-incidents", "Incidents")),
        ("/strategies/profile", Icon::User, t.s("nav-profile", "Profile")),
    ];
    view! {
        <nav
            aria-label=t.s("nav-mobile", "Strategies")
            class="md:hidden fixed inset-x-3 z-40 flex items-center justify-around rounded-full border border-white/10 py-1"
            style="background:var(--doctrine-bg-secondary, #141416);bottom:calc(env(safe-area-inset-bottom, 0px) + 0.75rem)"
        >
            {items
                .map(|(to, glyph, label)| {
                    let active = is_within(&path, to);
                    let tone = if active { "text-white" } else { "text-white/60 hover:text-white" };
                    view! {
                        <a
                            href=to
                            aria-label=label
                            aria-current=active.then_some("page")
                            class=format!("min-w-11 min-h-11 flex items-center justify-center transition-colors {tone}")
                        >
                            {ic(glyph, 22, "", "")}
                        </a>
                    }
                })
                .collect_view()}
        </nav>
    }
}

/// `SahurOverlay`: there while Sahur is, shown by the browser once a visit.
fn overlay(sahur: Sahur) -> Option<impl IntoView> {
    let tap = use_t("c-doctrine").s("tap-to-enter", "Tap to enter");
    sahur.active.then(|| {
        view! {
            <div
                class="doctrine-sahur fixed inset-0 z-[100] flex items-center justify-center cursor-pointer"
                style="background:radial-gradient(ellipse at center, #2D1A00 0%, #1A0F00 50%, #0A0500 100%)"
                data-overlay=""
                hidden=""
            >
                <div class="doctrine-sahur-card text-center px-6">
                    <p
                        class="doctrine-sahur-shout text-5xl md:text-7xl font-black tracking-tight"
                        style="color:#F59E0B;text-shadow:0 0 40px rgba(245,158,11,0.5)"
                    >
                        {GREETING}
                    </p>
                    <p class="text-base md:text-lg text-amber-300/60 mt-3 md:mt-4 font-mono">
                        <span data-minutes="">{sahur.minutes_remaining}</span>
                        " minutes remaining \u{2014} "
                        {XP_MULTIPLIER}
                        "x XP"
                    </p>
                    <p class="text-sm text-amber-300/60 mt-4 md:mt-6">{tap}</p>
                </div>
            </div>
        }
    })
}

/// The layout with its banner and navigation. A puzzle is played without them (`bare`).
pub fn frame(sahur: Sahur, theme: Option<&'static str>, bare: bool, content: impl IntoView + 'static) -> AnyView {
    let t = use_t("c-doctrine");
    let active = if sahur.active { "1" } else { "0" };
    if bare {
        return view! {
            <div data-theme=theme class="doctrine-layout" data-doctrine=active data-bare="">
                {overlay(sahur)}
                {content}
            </div>
        }
        .into_any();
    }
    view! {
        <div data-theme=theme class="doctrine-layout flex flex-col" data-doctrine=active>
            <div
                class="h-7 flex items-center justify-center gap-2 text-xs font-mono tracking-wider shrink-0 select-none"
                style="background:var(--doctrine-bg-secondary, #141416);color:var(--doctrine-text-muted, #52525B);border-bottom:1px solid rgba(255,255,255,0.06)"
            >
                <span style="color:var(--doctrine-accent, #F97316)">{t.s("doctrine-engine", "DOCTRINE ENGINE")}</span>
                <span>"\u{2014}"</span>
                <span>{PHASE}</span>
                <span>"\u{2014}"</span>
                <span>{t.s("perpetual-beta", "PERPETUAL BETA")}</span>
            </div>
            <div class="flex flex-1 min-h-0">
                <aside class="hidden md:block w-56 shrink-0 doctrine-sidebar sticky top-0 h-[calc(100dvh-1.75rem)] overflow-y-auto">
                    {sidebar(sahur.active)}
                </aside>
                <main class="flex-1 min-w-0">{content}</main>
            </div>
            {mobile_nav()}
            {overlay(sahur)}
        </div>
    }
    .into_any()
}

/// The app's own head (`appRouteHead('rmh-strategies')`).
pub fn app_head() -> Head {
    Head {
        title: "RMH Strategies | RMH Studios".into(),
        description: ABOUT.into(),
        path: "/strategies".into(),
        image: Some(Image {
            url: "/api/og/app/rmh-strategies?v=planet-1".into(),
            size: Some((1200, 630)),
            alt: Some("RMH Strategies on RMH Studios.".into()),
        }),
        ..Head::default()
    }
}

/// `buildMeta` with its canonical address.
pub fn head(title: &str, description: &str, path: &str) -> Head {
    Head {
        title: [title, " | RMH Strategies | RMH Studios"].concat(),
        description: description.into(),
        path: path.into(),
        ..Head::default()
    }
}

/// `noindexHead`.
pub fn hidden(title: &str, description: &str, path: &str) -> Head {
    Head {
        title: [title, " | RMH Studios"].concat(),
        description: description.into(),
        path: path.into(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    }
}

pub fn page(head: Head, view: AnyView) -> Option<Drawn> {
    drawn(view).map(|d| d.with_head(head))
}
