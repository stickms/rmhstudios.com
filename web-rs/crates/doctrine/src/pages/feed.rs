//! The dashboard, the incidents and Sahur (`app/routes/strategies/{index,incidents,sahur}.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::Address;
use site_ui::i18n::use_t;
use site_ui::icons::Icon;
use site_ui::pages::{Answers, Drawn};

use super::calc;
use super::shell::{self, Reputation, STATUS, XP_MULTIPLIER, date, ic, num};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Incident {
    id: String,
    codename: String,
    severity: String,
    title: String,
    narrative: String,
    status: String,
    created_at: String,
    #[serde(default)]
    reactions: Vec<Reaction>,
    #[serde(default, rename = "_count")]
    count: Count,
}

#[derive(Deserialize)]
struct Reaction {
    reaction: String,
}

#[derive(Default, Deserialize)]
struct Count {
    #[serde(default)]
    reports: i64,
}

#[derive(Deserialize)]
struct Puzzle {}

pub fn dashboard_asks(_: &Address) -> Vec<String> {
    vec![STATUS.into(), "/api/doctrine/incidents?limit=3".into(), "/api/doctrine/puzzles/today".into()]
}

pub fn incidents_asks(_: &Address) -> Vec<String> {
    vec![STATUS.into(), "/api/doctrine/incidents?limit=20".into()]
}

fn severity_color(severity: &str) -> &'static str {
    match severity {
        "COSMETIC" => "#6B7280",
        "DEGRADED" => "#F59E0B",
        "CATASTROPHIC" => "#DC2626",
        _ => "#EF4444",
    }
}

/// `3h 5m`, or a dash before it is known.
fn until(minutes: i64) -> String {
    if minutes > 0 { format!("{}h {}m", minutes / 60, minutes % 60) } else { "\u{2014}".into() }
}

fn xp_bar(xp: i64) -> impl IntoView {
    let t = use_t("c-doctrine");
    let current = calc::rank(xp);
    let (next, share) = calc::progress(xp);
    view! {
        <div class="space-y-1.5">
            <div class="flex items-center justify-between text-xs">
                <span class="font-medium text-white/80">{current.badge} " " {current.name}</span>
                {next
                    .map(|next| {
                        view! {
                            <span
                                class="text-white/60"
                                data-fill=t.s("xp-progress", "{{current}} / {{max}} XP")
                                data-current=xp
                                data-max=next.min_xp
                            >
                                {t
                                    .with(
                                        "xp-progress",
                                        "{{current}} / {{max}} XP",
                                        &[("current", &calc::grouped(xp)), ("max", &calc::grouped(next.min_xp))],
                                    )
                                    .into_owned()}
                            </span>
                        }
                    })}
            </div>
            <div class="h-2 rounded-full overflow-hidden" style="background:var(--doctrine-bg-tertiary, #1C1C20)">
                <div
                    class="h-full w-full origin-left transition-[transform,background-color] duration-500"
                    style=format!(
                        "transform:scaleX({share});background:linear-gradient(90deg, var(--doctrine-accent, #F97316), var(--doctrine-accent, #F97316)88)",
                    )
                ></div>
            </div>
            {next
                .map(|next| {
                    let left = next.min_xp - xp;
                    let template = t
                        .with("xp-to-next-rank", "{{xp}} XP to {{badge}} {{name}}", &[
                            ("xp", &"{{xp}}"),
                            ("badge", &next.badge),
                            ("name", &next.name),
                        ])
                        .into_owned();
                    view! {
                        <p class="text-xs text-white/50" data-fill=template.clone() data-xp=left>
                            {template.replace("{{xp}}", &calc::grouped(left))}
                        </p>
                    }
                })}
        </div>
    }
}

/// The rank, the streak and the way to the next rank: the top of the dashboard's and the profile's card.
pub fn standing(rep: &Reputation, size: &'static str) -> impl IntoView + use<> {
    view! {
        <div class="flex items-center justify-between">
            {shell::rank_badge(rep.total_xp, size)}
            {shell::streak(rep.current_streak, rep.longest_streak)}
        </div>
        {xp_bar(rep.total_xp)}
    }
}

fn quick(
    to: &'static str,
    glyph: Icon,
    label: &'static str,
    count: Option<(usize, &'static str)>,
    color: &str,
    pulse: bool,
    sahur: bool,
) -> impl IntoView + use<> {
    let base = "rounded-lg p-3 md:p-4 flex flex-col items-center gap-2 text-center transition-colors hover:bg-white/[0.02] min-h-11";
    let t = use_t("r-strategies");
    let words = sahur.then(|| [t.s("sahur-live", "SAHUR LIVE"), t.s("sahur", "Sahur")]);
    view! {
        <a href=to class=format!("{base} {}", if pulse { "animate-pulse" } else { "" }) style=shell::PANEL>
            {ic(glyph, 20, "", format!("color:{color}"))}
            <span class="text-sm md:text-xs font-medium text-white/80">
                {match words {
                    Some([live, not]) => if pulse { live } else { not },
                    None => label,
                }}
            </span>
            {count
                .filter(|(n, _)| *n > 0)
                .map(|(n, word)| view! { <span class="text-xs text-white/50">{n} " " {word}</span> })}
        </a>
    }
}

pub fn dashboard(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let sahur = shell::sahur_of(answers);
    let incidents: Vec<Incident> = answers.found(1).unwrap_or_default();
    let puzzles: Vec<Puzzle> = answers.found(2).unwrap_or_default();
    let rep: Option<Reputation> = answers.found(3);
    let active: Vec<&Incident> = incidents.iter().filter(|i| i.status == "ACTIVE").collect();
    let projects = [
        (
            t.s("project-daily-puzzles", "Daily Puzzles"),
            t.s("project-daily-puzzles-desc", "Alibi, Spectrum, Outcast, Chainlink, Impostor"),
            "active",
            true,
            Some("/strategies/puzzles"),
        ),
        (
            t.s("project-safehouse", "Safehouse"),
            t.s("project-safehouse-desc", "Insider content, dev logs, disclosures"),
            "active",
            false,
            Some("/strategies/safehouse"),
        ),
        (
            t.s("project-nightfall", "Nightfall Onslaught"),
            t.s("project-nightfall-desc", "Tower defense action game"),
            "beta",
            false,
            None,
        ),
    ];
    let words = use_t("c-doctrine");
    let view = view! {
        <div class="max-w-4xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div>
                <h1 class="text-2xl font-bold" style=shell::HEADING>
                    {t.s("coalition-dashboard", "Coalition Dashboard")}
                </h1>
            </div>
            {rep
                .map(|rep| {
                    view! {
                        <div class="rounded-xl p-5 space-y-4" style=shell::PANEL>
                            {standing(&rep, "md")}
                            {(rep.coalition_score > 1.0)
                                .then(|| {
                                    view! {
                                        <p class="text-sm md:text-xs text-white/50 font-mono">
                                            {t
                                                .with(
                                                    "coalition-multiplier",
                                                    "Coalition Multiplier: {{score}}x",
                                                    &[("score", &format!("{:.1}", rep.coalition_score))],
                                                )
                                                .into_owned()}
                                        </p>
                                    }
                                })}
                        </div>
                    }
                })}
            {(!active.is_empty())
                .then(|| {
                    view! {
                        <div class="space-y-2">
                            <h2 class="text-sm md:text-xs font-mono uppercase tracking-wider" style="color:var(--doctrine-error)">
                                {t.s("active-incidents", "Active Incidents")}
                            </h2>
                            {active
                                .iter()
                                .map(|incident| {
                                    let color = severity_color(&incident.severity);
                                    view! {
                                        <a href="/strategies/incidents">
                                            <div
                                                class="doctrine-crisis rounded-lg p-3 flex items-center gap-3 cursor-pointer transition-colors hover:bg-white/[0.02]"
                                                style=format!(
                                                    "background:{color}08;border:1px solid {color}30;--crisis-low:{color}30;--crisis-high:{color}60",
                                                )
                                            >
                                                {ic(Icon::AlertTriangle, 16, "", format!("color:{color}"))}
                                                <div class="flex-1 min-w-0">
                                                    <div class="flex items-center gap-2">
                                                        <span class="text-xs font-mono" style=format!("color:{color}")>
                                                            {incident.codename.clone()}
                                                        </span>
                                                        <span
                                                            class="text-xs font-mono uppercase px-1 rounded"
                                                            style=format!("color:{color};background:{color}15")
                                                        >
                                                            {incident.severity.clone()}
                                                        </span>
                                                    </div>
                                                    <p class="text-sm text-white/80 truncate">{incident.title.clone()}</p>
                                                </div>
                                                <span class="text-xs text-white/50 shrink-0">{words.s("view-arrow", "View \u{2192}")}</span>
                                            </div>
                                        </a>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }
                })}
            <div class="grid grid-cols-2 md:grid-cols-4 gap-2 md:gap-3">
                {quick("/strategies/puzzles", Icon::Puzzle, t.s("puzzles", "Puzzles"), Some((puzzles.len(), t.s("today", "today"))), "#F97316", false, false)}
                {quick("/strategies/safehouse", Icon::Shield, t.s("safehouse", "Safehouse"), None, "#22D3EE", false, false)}
                {quick("/strategies/incidents", Icon::AlertTriangle, t.s("incidents", "Incidents"), Some((active.len(), t.s("active", "active"))), "#EF4444", false, false)}
                {quick("/strategies/sahur", Icon::Moon, "", None, if sahur.active { "#F59E0B" } else { "#6B7280" }, sahur.active, true)}
            </div>
            {(!sahur.active)
                .then(|| {
                    view! {
                        <div class="rounded-lg p-4 flex items-center justify-between" style=shell::PANEL>
                            <div class="flex items-center gap-2">
                                {ic(Icon::Moon, 16, "text-amber-400/60", "")}
                                <span class="text-sm md:text-xs text-white/60">{t.s("next-sahur-mode", "Next Sahur Mode (3x XP)")}</span>
                            </div>
                            <span class="text-sm md:text-xs font-mono text-white/50" data-until="">
                                {until(sahur.minutes_remaining)}
                            </span>
                        </div>
                    }
                })}
            <div class="space-y-3">
                <h2 class="text-sm md:text-xs font-mono uppercase tracking-wider" style=shell::MUTED>
                    {t.s("coalition", "Coalition")}
                </h2>
                <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
                    {projects
                        .map(|(name, about, status, mine, url)| {
                            let color = if status == "active" { "#22C55E" } else { "#F59E0B" };
                            let edge = if mine { "var(--doctrine-accent, #F97316)30" } else { "rgba(255,255,255,0.06)" };
                            view! {
                                <div
                                    class="rounded-lg p-4 space-y-2 transition-colors hover:bg-white/[0.02]"
                                    style=format!("background:var(--doctrine-bg-secondary, #141416);border:1px solid {edge}")
                                >
                                    <div class="flex items-center justify-between">
                                        <h3 class="text-sm font-semibold text-white/90">{name}</h3>
                                        <span
                                            class="text-xs font-mono uppercase px-1.5 py-0.5 rounded"
                                            style=format!("color:{color};background-color:{color}15")
                                        >
                                            {status}
                                        </span>
                                    </div>
                                    <p class="text-xs text-white/60">{about}</p>
                                    <div class="flex items-center justify-between">
                                        {mine
                                            .then(|| {
                                                view! {
                                                    <span class="text-xs text-green-400/80 flex items-center gap-1">
                                                        <span class="w-1.5 h-1.5 rounded-full bg-green-400 inline-block"></span>
                                                        {words.s("active", "Active")}
                                                    </span>
                                                }
                                            })}
                                        {url
                                            .map(|url| {
                                                view! {
                                                    <a href=url class="text-xs text-white/50 hover:text-white/80 flex items-center gap-1 min-h-11 md:min-h-0">
                                                        {words.s("open", "Open")}
                                                        " "
                                                        {ic(Icon::ExternalLink, 12, "", "")}
                                                    </a>
                                                }
                                            })}
                                    </div>
                                </div>
                            }
                        })
                        .collect_view()}
                </div>
            </div>
        </div>
    };
    shell::page(shell::app_head(), shell::frame(sahur, None, false, view))
}

pub fn incidents(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let sahur = shell::sahur_of(answers);
    let data: Option<Vec<Incident>> = answers.found(1);
    let none = data.as_ref().is_some_and(Vec::is_empty);
    let view = view! {
        <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div class="flex items-center gap-2">
                {ic(Icon::AlertTriangle, 20, "", "color:var(--doctrine-error)")}
                <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("incident-feed", "Incident Feed")}</h1>
            </div>
            <p class="text-sm" style=shell::MUTED>
                {t.s("hall-of-incidents-desc", "Every failure is content. Every outage is an event. This is the Hall of Incidents.")}
            </p>
            <div class="space-y-3">
                {data
                    .unwrap_or_default()
                    .into_iter()
                    .map(|incident| {
                        let counts = calc::aggregate(incident.reactions.iter().map(|r| r.reaction.as_str()));
                        let severe = severity_color(&incident.severity);
                        let (status, tone) = match incident.status.as_str() {
                            "ACTIVE" => ("ACTIVE".to_owned(), "#EF4444"),
                            "MITIGATED" => ("MITIGATED".to_owned(), "#F59E0B"),
                            "RESOLVED" => ("RESOLVED".to_owned(), "#22C55E"),
                            "LEGENDARY" => ("LEGENDARY".to_owned(), "#A855F7"),
                            other => (other.to_owned(), "#6B7280"),
                        };
                        let edge = if incident.status == "ACTIVE" {
                            format!("1px solid {severe}30")
                        } else {
                            "1px solid rgba(255,255,255,0.06)".to_owned()
                        };
                        view! {
                            <article
                                class="rounded-lg p-4 space-y-3 transition-colors hover:bg-white/[0.02]"
                                style=format!("background:var(--doctrine-bg-secondary, #141416);border:{edge}")
                            >
                                <div class="flex items-center gap-1.5 md:gap-2 flex-wrap">
                                    <span class="text-xs md:text-xs font-mono" style=format!("color:{severe}")>{incident.codename}</span>
                                    <span
                                        class="text-xs md:text-xs font-mono uppercase px-1.5 md:px-1 py-0.5 rounded"
                                        style=format!("color:{severe};background:{severe}15")
                                    >
                                        {incident.severity}
                                    </span>
                                    <span
                                        class="text-xs md:text-xs font-mono uppercase px-1.5 md:px-1 py-0.5 rounded"
                                        style=format!("color:{tone};background:{tone}15")
                                    >
                                        {status}
                                    </span>
                                    {shell::divisive(counts)}
                                    <div class="basis-full md:basis-auto md:ms-auto flex items-center gap-2 text-white/50">
                                        <span class="flex items-center gap-1 text-xs md:text-xs">
                                            {ic(Icon::MessageSquare, 10, "", "")}
                                            " "
                                            {num(incident.count.reports)}
                                        </span>
                                        <span class="flex items-center gap-1 text-xs md:text-xs">
                                            {ic(Icon::Clock, 10, "", "")}
                                            " "
                                            {date(&incident.created_at, false)}
                                        </span>
                                    </div>
                                </div>
                                <h3 class="text-base font-semibold text-white/90">{incident.title}</h3>
                                <p class="text-sm text-white/50 line-clamp-2">{incident.narrative}</p>
                                {shell::reaction_bar(counts, "incidentId", &incident.id)}
                            </article>
                        }
                    })
                    .collect_view()}
            </div>
            {none
                .then(|| {
                    view! {
                        <div class="text-center py-16">
                            {ic(Icon::AlertTriangle, 32, "mx-auto mb-3 opacity-10", "")}
                            <p class="text-sm text-white/50">{t.s("all-systems-nominal", "All systems nominal. For now.")}</p>
                        </div>
                    }
                })}
        </div>
    };
    let head = shell::head(
        "Incidents",
        "Live incident reports and community notices for RMH Strategies.",
        "/strategies/incidents",
    );
    shell::page(head, shell::frame(sahur, None, false, view))
}

pub fn sahur(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let sahur = shell::sahur_of(answers);
    let minutes = sahur.minutes_remaining;
    let view = if sahur.active {
        view! {
            <div class="max-w-3xl mx-auto px-4 py-6 space-y-8 pb-20 md:pb-6">
                <div class="text-center space-y-4">
                    <h1 class="text-4xl font-black" style="color:#F59E0B;text-shadow:0 0 30px rgba(245,158,11,0.4)">
                        {shell::GREETING}
                    </h1>
                    <div class="flex items-center justify-center gap-4">
                        <span class="flex items-center gap-1 text-sm font-bold text-amber-400">
                            {ic(Icon::Zap, 16, "", "")}
                            " "
                            {t.with("xp-multiplier-label", "{{multiplier}}x XP", &[("multiplier", &XP_MULTIPLIER)]).into_owned()}
                        </span>
                        <span class="flex items-center gap-1 text-sm text-amber-300/60">
                            {ic(Icon::Clock, 16, "", "")}
                            " "
                            <span data-remaining=shell::forms("r-strategies", "min-remaining", "{{count}} min remaining", "{{count}} min remaining")>
                                {t.count("min-remaining", "{{count}} min remaining", "{{count}} min remaining", minutes.max(0) as usize).into_owned()}
                            </span>
                        </span>
                    </div>
                </div>
                <div
                    class="rounded-xl p-6 text-center space-y-4"
                    style="background:rgba(245,158,11,0.05);border:1px solid rgba(245,158,11,0.2)"
                >
                    {ic(Icon::Moon, 32, "mx-auto text-amber-400", "")}
                    <h2 class="text-lg font-bold text-amber-300">{t.s("sahur-challenge-heading", "Sahur Challenge")}</h2>
                    <p class="text-sm text-amber-300/60">
                        {t.s("sahur-challenge-desc", "The exclusive 3 AM puzzle is available now. Complete it before the window closes. Miss it and it's gone. No archive. No second chance.")}
                    </p>
                    <a
                        href="/strategies/puzzles"
                        class="inline-flex items-center min-h-11 px-6 rounded-lg text-sm font-bold transition hover:brightness-110"
                        style="background:#F59E0B;color:#000"
                    >
                        {t.s("play-sahur-puzzle", "Play Sahur Puzzle")}
                    </a>
                </div>
                <div class="text-center">
                    <p class="text-xs font-mono text-amber-400/60">
                        {t.s("temporal-monopoly", "TEMPORAL MONOPOLY \u{2014} THIS CONTENT SELF-DESTRUCTS AT 4:00 AM")}
                    </p>
                </div>
            </div>
        }
        .into_any()
    } else {
        let template = t.s("until-sahur", "{{hours}}h {{minutes}}m until Sahur");
        let said = if minutes > 0 {
            t.with(
                "until-sahur",
                "{{hours}}h {{minutes}}m until Sahur",
                &[("hours", &(minutes / 60)), ("minutes", &(minutes % 60))],
            )
            .into_owned()
        } else {
            t.s("calculating", "Calculating...").to_owned()
        };
        let benefits = [
            t.with("benefit-xp", "All XP earned is multiplied by {{multiplier}}x", &[("multiplier", &XP_MULTIPLIER)])
                .into_owned(),
            t.s("benefit-puzzle", "An exclusive puzzle appears (no archive, no replays)").to_owned(),
            t.s("benefit-theme", "The entire UI transforms with the Sahur theme").to_owned(),
            t.s("benefit-badge", "Participation earns a unique daily badge on your profile").to_owned(),
            t.s("benefit-cursor", "The cursor becomes a baseball bat").to_owned(),
        ];
        view! {
            <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
                <div class="flex items-center gap-2">
                    {ic(Icon::Moon, 20, "text-white/50", "")}
                    <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("sahur-mode-title", "Sahur Mode")}</h1>
                </div>
                <div class="rounded-xl p-8 text-center space-y-6" style=shell::PANEL>
                    {ic(Icon::Moon, 48, "mx-auto text-white/10", "")}
                    <h2 class="text-lg font-semibold text-white/60">{t.s("not-active", "Not Active")}</h2>
                    <p class="text-sm text-white/50 max-w-md mx-auto">
                        {t.s("not-active-desc", "Sahur Mode activates between 3:00\u{2013}4:00 AM in your local timezone. Triple XP. Exclusive puzzles. Bat cursor. TUNG TUNG TUNG.")}
                    </p>
                    <div class="inline-flex items-center gap-2 px-4 py-2 rounded-lg" style="background:var(--doctrine-bg-tertiary)">
                        {ic(Icon::Clock, 14, "text-white/50", "")}
                        <span class="text-sm font-mono text-white/60" data-until-sahur=template>{said}</span>
                    </div>
                </div>
                <div class="rounded-lg p-4 space-y-2" style=shell::PANEL>
                    <h3 class="text-xs font-mono uppercase tracking-wider text-white/60">
                        {t.s("what-happens-heading", "What happens during Sahur")}
                    </h3>
                    <ul class="text-xs text-white/50 space-y-1">
                        {benefits.map(|line| view! { <li>"\u{2022} " {line}</li> }).collect_view()}
                    </ul>
                </div>
            </div>
        }
        .into_any()
    };
    let head = shell::head("Sahur", "Countdown to the next sahur window in RMH Strategies.", "/strategies/sahur");
    let theme = sahur.active.then_some("sahur");
    shell::page(head, shell::frame(sahur, theme, false, view))
}
