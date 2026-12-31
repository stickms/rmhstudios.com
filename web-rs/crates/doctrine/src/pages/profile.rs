//! The profile, the standings, the settings and the XP breakdown (`app/routes/strategies/profile/*`,
//! `ui/reputation/{xp-ledger,activity-heatmap}.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::Address;
use site_ui::address::href;
use site_ui::i18n::{LOCALES, Locale, use_t};
use site_ui::icons::Icon;
use site_ui::pages::{Answers, Drawn};
use site_ui::ui::button;

use super::feed::standing;
use super::puzzles::Player;
use super::shell::{self, Reputation, STATUS, date, ic, num};

/// `components/ui/select.tsx`'s field, on a native select.
const SELECT: &str = "w-full cursor-pointer rounded-site border border-site-border bg-site-surface text-site-text text-base sm:text-sm h-10 px-3 py-2";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    rank: i64,
    user: Option<Player>,
    total_xp: i64,
    current_streak: i64,
    level: Option<Level>,
}

#[derive(Deserialize)]
struct Level {
    name: String,
    badge: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ledger {
    rows: Vec<Entry>,
    next_cursor: Option<String>,
    summary: Option<Summary>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    action: String,
    xp_delta: i64,
    at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    gained: i64,
    lost: i64,
    by_action: Vec<ByAction>,
}

#[derive(Deserialize)]
struct ByAction {
    action: String,
    xp: i64,
}

pub fn standings_asks(_: &Address) -> Vec<String> {
    vec![STATUS.into(), "/api/doctrine/reputation/leaderboard?limit=50".into()]
}

pub fn ledger_ask(address: &Address) -> Vec<String> {
    vec![href("/api/doctrine/reputation/ledger", &[("cursor", address.query("cursor"))])]
}

pub fn index(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let ledger_words = use_t("doctrine-ledger");
    let rep: Option<Reputation> = answers.found(1);
    let settings = t.s("settings", "Settings");
    let heatmap = ledger_words.s("heatmap-summary", "Active on {{active}} of the last {{total}} days");
    let stat = |label: &'static str, value: AnyView| {
        view! {
            <div class="rounded-lg p-2.5 md:p-3 text-center" style=shell::PANEL>
                <p class="text-base md:text-lg font-bold tabular-nums" style=shell::ACCENT>{value}</p>
                <p class="text-xs text-white/50 mt-0.5">{label}</p>
            </div>
        }
    };
    let view = view! {
        <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div class="flex items-center justify-between">
                <div class="flex items-center gap-2">
                    {ic(Icon::User, 20, "", shell::ACCENT)}
                    <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("profile", "Profile")}</h1>
                </div>
                <a
                    href="/strategies/profile/settings"
                    aria-label=settings
                    class="size-11 flex items-center justify-center rounded hover:bg-white/5 transition-colors"
                >
                    {ic(Icon::Settings, 16, "text-white/50", "")}
                </a>
            </div>
            {rep
                .map(|rep| {
                    view! {
                        <div class="space-y-6">
                            <div class="rounded-xl p-4 md:p-5 space-y-4" style=shell::PANEL>{standing(&rep, "lg")}</div>
                            <div class="grid grid-cols-3 gap-2 md:gap-3">
                                {stat(t.s("total-xp", "Total XP"), num(rep.total_xp).into_any())}
                                {stat(t.s("sahur-count", "Sahur Count"), rep.sahur_count.to_string().into_any())}
                                {stat(t.s("coalition", "Coalition"), format!("{:.1}x", rep.coalition_score).into_any())}
                            </div>
                            <div class="rounded-lg p-4 space-y-3 overflow-x-auto" style=shell::PANEL>
                                <h3 class="text-sm md:text-xs font-mono uppercase tracking-wider text-white/60">
                                    {t.s("activity", "Activity")}
                                </h3>
                                // The days are those where the reader is: the browser asks for them and fills these.
                                <div class="overflow-x-auto" data-heatmap=heatmap>
                                    <p class="sr-only">
                                        {ledger_words
                                            .with("heatmap-summary", "Active on {{active}} of the last {{total}} days", &[
                                                ("active", &0),
                                                ("total", &112),
                                            ])
                                            .into_owned()}
                                    </p>
                                    <div class="flex gap-[3px]" aria-hidden="true">
                                        {(0..16)
                                            .map(|_| {
                                                view! {
                                                    <div class="flex flex-col gap-[3px]">
                                                        {(0..7)
                                                            .map(|_| {
                                                                view! {
                                                                    <div
                                                                        class="w-2.5 h-2.5 rounded-[2px]"
                                                                        style="background-color:rgba(255,255,255,0.04)"
                                                                        data-day=""
                                                                    ></div>
                                                                }
                                                            })
                                                            .collect_view()}
                                                    </div>
                                                }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                            </div>
                            <div class="flex gap-3">
                                <a
                                    href="/strategies/profile/xp"
                                    class="text-sm md:text-xs text-white/50 hover:text-white/80 transition-colors min-h-11 md:min-h-0 flex items-center"
                                >
                                    {t.s("full-xp-breakdown", "Full XP Breakdown \u{2192}")}
                                </a>
                            </div>
                        </div>
                    }
                })}
        </div>
    };
    let head = shell::hidden(
        "Strategies Profile",
        "Your profile in RMH Strategies, with your XP, rank and reputation.",
        "/strategies/profile",
    );
    shell::page(head, shell::frame(shell::sahur_of(answers), None, false, view))
}

pub fn reputation(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let rows: Vec<Standing> = answers.found(1).unwrap_or_default();
    let anonymous = t.s("anonymous", "Anonymous");
    let heading = "px-4 py-2 text-xs font-mono text-white/50";
    let view = view! {
        <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div class="flex items-center gap-2">
                {ic(Icon::Trophy, 20, "", shell::ACCENT)}
                <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("reputation-leaderboard", "Reputation Leaderboard")}</h1>
            </div>
            <div class="rounded-lg overflow-hidden" style="border:1px solid rgba(255,255,255,0.06)">
                <table class="w-full text-sm">
                    <thead>
                        <tr style="background:var(--doctrine-bg-secondary)">
                            <th scope="col" class=format!("text-start {heading}")>{t.s("col-number", "#")}</th>
                            <th scope="col" class=format!("text-start {heading}")>{t.s("col-agent", "Agent")}</th>
                            <th scope="col" class=format!("text-start {heading}")>{t.s("col-rank", "Rank")}</th>
                            <th scope="col" class=format!("text-end {heading}")>{t.s("col-xp", "XP")}</th>
                            <th scope="col" class=format!("text-end {heading}")>{t.s("col-streak", "Streak")}</th>
                        </tr>
                    </thead>
                    <tbody>
                        {rows
                            .into_iter()
                            .map(|row| {
                                let who = row.user.and_then(|u| u.name.or(u.handle)).unwrap_or_else(|| anonymous.to_owned());
                                view! {
                                    <tr class="border-t border-white/[0.04] hover:bg-white/[0.02]">
                                        <td class="px-4 py-2 font-mono text-white/60">{row.rank}</td>
                                        <td class="px-4 py-2 text-white/80">{who}</td>
                                        <td class="px-4 py-2">
                                            <span class="text-xs">{row.level.map(|l| format!("{} {}", l.badge, l.name))}</span>
                                        </td>
                                        <td class="px-4 py-2 text-end font-mono" style=shell::ACCENT>{num(row.total_xp)}</td>
                                        <td class="px-4 py-2 text-end font-mono text-white/60">{format!("{}d", row.current_streak)}</td>
                                    </tr>
                                }
                            })
                            .collect_view()}
                    </tbody>
                </table>
            </div>
        </div>
    };
    let head = shell::hidden(
        "Strategies Reputation",
        "Your reputation in RMH Strategies, and the leaderboard of everyone's.",
        "/strategies/profile/reputation",
    );
    shell::page(head, shell::frame(shell::sahur_of(answers), None, false, view))
}

pub fn settings(_: &Address, answers: &Answers) -> Option<Drawn> {
    let nav = use_t("nav");
    let t = use_t("r-strategies");
    let here = Locale::current().code;
    let label = "block text-xs font-mono uppercase tracking-wider text-white/60";
    let language = nav.s("language", "Language");
    let view = view! {
        <div class="max-w-2xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div class="flex items-center gap-2">
                {ic(Icon::Settings, 20, "", shell::ACCENT)}
                <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("settings", "Settings")}</h1>
            </div>
            <div class="rounded-lg p-4 space-y-4" style=shell::PANEL>
                <div class="space-y-2">
                    <label for="strategies-language" class=label>{language}</label>
                    <select data-slot="select" id="strategies-language" aria-label=language class=SELECT data-language="">
                        {LOCALES
                            .into_iter()
                            .map(|(code, name)| view! { <option value=code selected=code == here>{name}</option> })
                            .collect_view()}
                    </select>
                </div>
                <div class="space-y-2">
                    <label for="strategies-timezone" class=label>{t.s("timezone-label", "Timezone (for Sahur Mode)")}</label>
                    <select data-slot="select" id="strategies-timezone" class=SELECT data-timezone=""></select>
                    <p class="text-xs text-white/50">
                        {t.s("timezone-hint", "Sahur Mode activates at 3:00 AM in your selected timezone.")}
                    </p>
                </div>
            </div>
            <div class="rounded-lg p-4 space-y-2" style=shell::PANEL>
                <h3 class="text-xs font-mono uppercase tracking-wider text-white/60">{t.s("account-tier", "Account Tier")}</h3>
                <p class="text-sm text-white/60">
                    {t.s("account-tier-desc", "Tier changes are managed by RMH administrators. Contact the team for upgrade requests.")}
                </p>
            </div>
        </div>
    };
    let head = shell::hidden(
        "Strategies Settings",
        "Your time zone for Sahur Mode, your tier and your other RMH Strategies settings.",
        "/strategies/profile/settings",
    );
    shell::page(head, shell::frame(shell::sahur_of(answers), None, false, view))
}

/// The word for a stored action (`labelKeyFor` and `actionLabel`).
fn action(name: &str) -> &'static str {
    let t = use_t("doctrine-ledger");
    match name {
        "PUZZLE_SOLVE" => t.s("action-puzzle-solve", "Puzzle solved"),
        "PUZZLE_SOLVE_STREAK_BONUS" => t.s("action-puzzle-solve-streak-bonus", "Streak bonus"),
        "PUZZLE_TOP_10_PERCENT" => t.s("action-puzzle-top-10-percent", "Top 10 percent finish"),
        "PUZZLE_FIRST_SOLVE" => t.s("action-puzzle-first-solve", "First solve of the day"),
        "PUZZLE_REPLAY_SOLVE" => t.s("action-puzzle-replay-solve", "Replay solved"),
        "SAFEHOUSE_POST_REACTION" => t.s("action-safehouse-post-reaction", "Reacted in the Safehouse"),
        "SAFEHOUSE_COMMENT" => t.s("action-safehouse-comment", "Commented in the Safehouse"),
        "DISCLOSURE_EARLY_VIEW" => t.s("action-disclosure-early-view", "Early disclosure view"),
        "RECRUIT_SIGNUP" => t.s("action-recruit-signup", "Recruit signed up"),
        "RECRUIT_CONVERT_TO_PAID" => t.s("action-recruit-convert-to-paid", "Recruit became a member"),
        "INCIDENT_FIRST_REPORT" => t.s("action-incident-first-report", "First incident report"),
        "INCIDENT_REACTION" => t.s("action-incident-reaction", "Reacted to an incident"),
        "SAHUR_PARTICIPATION" => t.s("action-sahur-participation", "Sahur participation"),
        "SAHUR_CHALLENGE_COMPLETE" => t.s("action-sahur-challenge-complete", "Sahur challenge completed"),
        "NIGHTFALL_ACHIEVEMENT" => t.s("action-nightfall-achievement", "Nightfall achievement"),
        "STOA_SPACE_CREATED" => t.s("action-stoa-space-created", "Created a Stoa space"),
        "WEEKLY_DECAY" => t.s("action-weekly-decay", "Weekly inactivity decay"),
        _ => t.s("action-other", "Other"),
    }
}

fn signed(n: i64) -> impl IntoView {
    view! { {(n > 0).then_some("+")}{num(n)} }
}

fn breakdown(data: Ledger) -> AnyView {
    let t = use_t("doctrine-ledger");
    let line = "flex min-h-11 items-center justify-between gap-3 border-b text-sm md:min-h-9";
    let rule = "border-color:rgba(255,255,255,0.06)";
    let section = "text-sm font-semibold text-white/80";
    view! {
        <div class="space-y-8">
            {data
                .summary
                .map(|summary| {
                    view! {
                        <section aria-labelledby="xp-summary-heading" class="space-y-3">
                            <h2 id="xp-summary-heading" class=section>{t.s("summary-heading", "Last 30 days")}</h2>
                            <dl class="grid grid-cols-2 gap-3">
                                <div>
                                    <dt class="text-xs text-white/50">{t.s("gained", "Gained")}</dt>
                                    <dd class="font-mono text-base tabular-nums" style=shell::ACCENT>{signed(summary.gained)}</dd>
                                </div>
                                <div>
                                    <dt class="text-xs text-white/50">{t.s("lost", "Lost")}</dt>
                                    <dd class="font-mono text-base tabular-nums text-white/80">
                                        {(summary.lost > 0).then_some("-")}
                                        {num(summary.lost.max(0))}
                                    </dd>
                                </div>
                            </dl>
                            {(!summary.by_action.is_empty())
                                .then(|| {
                                    view! {
                                        <ul>
                                            {summary
                                                .by_action
                                                .iter()
                                                .map(|a| {
                                                    view! {
                                                        <li class=line style=rule>
                                                            <span class="text-white/80">{action(&a.action)}</span>
                                                            <span class="font-mono tabular-nums text-white/60">{signed(a.xp)}</span>
                                                        </li>
                                                    }
                                                })
                                                .collect_view()}
                                        </ul>
                                    }
                                })}
                        </section>
                    }
                })}
            <section aria-labelledby="xp-history-heading" class="space-y-3">
                <h2 id="xp-history-heading" class=section>{t.s("history-heading", "Every change")}</h2>
                <ul data-ledger="">
                    {data
                        .rows
                        .into_iter()
                        .map(|row| {
                            view! {
                                <li class=line style=rule>
                                    <div class="min-w-0">
                                        <p class="truncate text-white/80">{action(&row.action)}</p>
                                        <p class="font-mono text-xs text-white/50">{date(&row.at, true)}</p>
                                    </div>
                                    <span class="font-mono tabular-nums" style=(row.xp_delta > 0).then_some(shell::ACCENT)>
                                        {signed(row.xp_delta)}
                                    </span>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
                {data
                    .next_cursor
                    .map(|cursor| {
                        view! {
                            <button type="button" data-slot="button" class=button::DEFAULT data-more=cursor>
                                {t.s("load-more", "Show more")}
                            </button>
                        }
                    })}
            </section>
        </div>
    }
    .into_any()
}

pub fn xp(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("doctrine-ledger");
    let data: Option<Ledger> = answers.found(1);
    // A later page is only ever asked for by "Show more", which needs none of the states below.
    if address.query("cursor").is_some() && data.is_none() {
        return None;
    }
    let body = match data {
        None => view! {
            <div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8">
                <p class="t-heading text-site-text">{t.s("error-title", "Could not load your XP breakdown")}</p>
                <div class="mt-2">
                    <button type="button" data-slot="button" class=button::DEFAULT data-retry="">{t.s("retry", "Try again")}</button>
                </div>
            </div>
        }
        .into_any(),
        Some(data) if data.rows.is_empty() => view! {
            <div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8">
                <p class="t-heading text-site-text">{t.s("empty-title", "No XP yet")}</p>
                <p class="t-body max-w-prose text-site-text-muted">
                    {t.s("empty-body", "Solve a puzzle and each change to your XP will be listed here.")}
                </p>
            </div>
        }
        .into_any(),
        Some(data) => breakdown(data),
    };
    let view = view! {
        <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div class="flex items-center gap-2">
                {ic(Icon::ListOrdered, 20, "", shell::ACCENT)}
                <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("title", "XP breakdown")}</h1>
            </div>
            {body}
            <a
                href="/strategies/profile"
                class="flex min-h-11 items-center text-sm text-white/50 transition-colors hover:text-white/80 md:min-h-0"
            >
                {t.s("back", "Back to profile")}
            </a>
        </div>
    };
    let head = shell::hidden(
        "Strategies XP Breakdown",
        "Where your RMH Strategies XP came from, source by source.",
        "/strategies/profile/xp",
    );
    shell::page(head, shell::frame(shell::sahur_of(answers), None, false, view))
}
