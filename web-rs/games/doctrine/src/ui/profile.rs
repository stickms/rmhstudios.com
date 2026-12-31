//! `strategies/profile/*`, `activity-heatmap.tsx` and `xp-ledger.tsx`.

use kit::{Answer, Cx, Html, T, act, html, number, use_t};

use super::api::{LedgerPage, Row, Summary};
use super::parts::{self, PANEL, icon, loading, rank_badge, streak, table_wait, xp_bar};
use super::puzzles::name_of;
use super::{Doctrine, Msg, What, ask};
use crate::engine::{self, FACTS, fixed1};
use crate::host;

#[derive(Debug, Default)]
pub struct Ledger {
    pub rows: Vec<Row>,
    pub summary: Option<Summary>,
    next: Option<String>,
    /// The first page came, or failed.
    pub seen: bool,
    pub failed: bool,
    pub busy: bool,
}

impl Ledger {
    pub(crate) fn ask(&mut self, cx: &mut Cx<Msg>, cursor: Option<String>) {
        self.busy = true;
        let more = cursor.is_some();
        let path = match cursor {
            Some(cursor) => ["/api/doctrine/reputation/ledger?cursor=", &super::encode(&cursor)].concat(),
            None => "/api/doctrine/reputation/ledger".into(),
        };
        ask(cx, &path, What::Ledger(more));
    }

    pub(crate) fn retry(&mut self, cx: &mut Cx<Msg>) {
        if self.failed && !self.busy {
            (self.failed, self.seen) = (false, false);
            self.ask(cx, None);
        }
    }

    pub(crate) fn more(&mut self, cx: &mut Cx<Msg>) {
        if !self.busy
            && let Some(cursor) = self.next.clone()
        {
            self.ask(cx, Some(cursor));
        }
    }

    pub(crate) fn answered(&mut self, more: bool, answer: Answer) {
        self.busy = false;
        match answer.found::<LedgerPage>() {
            Some(page) => {
                self.seen = true;
                if !more {
                    self.rows.clear();
                    self.summary = page.summary;
                }
                self.rows.extend(page.rows);
                self.next = page.next_cursor;
            }
            None if !more => (self.seen, self.failed) = (true, true),
            None => {}
        }
    }
}

/// What the settings page offers. The time zone is not kept: nor does React's page keep it.
#[derive(Debug, Default)]
pub struct Settings {
    pub zone: String,
    zones: Vec<String>,
}

impl Settings {
    pub(crate) fn read() -> Self {
        let (zone, mut zones) = (host::zone(), host::zones());
        // `UTC` is a device's zone and not in the browser's list: without it the field would name another.
        if !zones.contains(&zone) {
            zones.insert(0, zone.clone());
        }
        Self { zone, zones }
    }
}

fn stat(label: &str, value: String) -> Html {
    html! {
        div class="rounded-lg p-2.5 md:p-3 text-center" style=(PANEL) {
            p class="text-base md:text-lg font-bold tabular-nums" style="color: var(--doctrine-accent)" { (value) }
            p class="text-xs text-white/50 mt-0.5" { (label) }
        }
    }
}

fn heatmap(it: &Doctrine) -> Html {
    let ledger = use_t("doctrine-ledger");
    let days = it.activity.had().map(|activity| &activity.days);
    let cells =
        engine::heatmap(|date| days.and_then(|days| days.get(date)).copied().unwrap_or(0), host::today(it.now), 16);
    let active = cells.iter().filter(|cell| cell.count > 0).count();
    let color = |level: u8| match level {
        0 => "background-color: rgba(255,255,255,0.04)",
        1 => "background-color: rgba(249,115,22,0.2)",
        2 => "background-color: rgba(249,115,22,0.4)",
        3 => "background-color: rgba(249,115,22,0.7)",
        _ => "background-color: var(--doctrine-accent, #F97316)",
    };
    html! {
        div class="overflow-x-auto" {
            p class="sr-only" {
                (ledger.with("heatmap-summary", "Active on {{active}} of the last {{total}} days", &[("active", &active), ("total", &cells.len())]))
            }
            div class="flex gap-[3px]" aria-hidden="true" {
                @for week in cells.chunks(7) {
                    div class="flex flex-col gap-[3px]" {
                        @for cell in week {
                            div class="w-2.5 h-2.5 rounded-[2px]" style=(color(cell.level))
                                title=([&cell.date, ": ", &cell.count.to_string(), " actions"].concat()) {}
                        }
                    }
                }
            }
        }
    }
}

pub fn page(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            div class="flex items-center justify-between" {
                (parts::heading(t, "profile", t.s("profile", "Profile"), "user"))
                a href="/strategies/profile/settings" aria-label=(t.s("settings", "Settings"))
                    class="size-11 flex items-center justify-center rounded hover:bg-white/5 transition-colors" {
                    (icon("settings", 16, "text-white/50", ""))
                }
            }
            @if it.reputation.waits() && it.member {
                div role="status" aria-busy="true" class="space-y-6" {
                    span class="sr-only" { (t.s("profile-loading", "Loading your profile…")) }
                    div aria-hidden="true" class="h-36 rounded-xl" style="background: var(--doctrine-bg-secondary)" {}
                    div class="grid grid-cols-3 gap-2 md:gap-3" {
                        @for _ in 0..3 { div aria-hidden="true" class="h-16 rounded-lg" style="background: var(--doctrine-bg-secondary)" {} }
                    }
                    div aria-hidden="true" class="h-40 rounded-lg" style="background: var(--doctrine-bg-secondary)" {}
                }
            } @else if let Some(rep) = it.reputation.had() {
                div class="space-y-6 dc-arrive" {
                    div class="rounded-xl p-4 md:p-5 space-y-4" style=(PANEL) {
                        div class="flex items-center justify-between" {
                            (rank_badge(rep.total_xp, "text-base px-3 py-1.5"))
                            (streak(rep))
                        }
                        (xp_bar(rep.total_xp))
                    }
                    div class="grid grid-cols-3 gap-2 md:gap-3" {
                        (stat(t.s("total-xp", "Total XP"), number(rep.total_xp as f64)))
                        (stat(t.s("sahur-count", "Sahur Count"), rep.sahur_count.to_string()))
                        (stat(t.s("coalition", "Coalition"), [&fixed1(rep.coalition_score), "x"].concat()))
                    }
                    div class="rounded-lg p-4 space-y-3 overflow-x-auto" style=(PANEL) {
                        h3 class="text-sm md:text-xs font-mono uppercase tracking-wider text-white/60" { (t.s("activity", "Activity")) }
                        (heatmap(it))
                    }
                    div class="flex gap-3" {
                        a href="/strategies/profile/xp" class="text-sm md:text-xs text-white/50 hover:text-white/80 transition-colors min-h-11 md:min-h-0 flex items-center" {
                            (t.s("full-xp-breakdown", "Full XP Breakdown →"))
                        }
                    }
                }
            }
        }
    }
}

pub fn standings(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            (parts::heading(t, "reputation-leaderboard", t.s("reputation-leaderboard", "Reputation Leaderboard"), "trophy"))
            div class="rounded-lg overflow-x-auto" style="border: 1px solid rgba(255,255,255,0.06)" {
                table class="w-full text-sm" {
                    thead {
                        tr style="background: var(--doctrine-bg-secondary)" {
                            th scope="col" class="text-start px-4 py-2 text-xs font-mono text-white/50" { (t.s("col-number", "#")) }
                            th scope="col" class="text-start px-4 py-2 text-xs font-mono text-white/50" { (t.s("col-agent", "Agent")) }
                            th scope="col" class="text-start px-4 py-2 text-xs font-mono text-white/50" { (t.s("col-rank", "Rank")) }
                            th scope="col" class="text-end px-4 py-2 text-xs font-mono text-white/50" { (t.s("col-xp", "XP")) }
                            th scope="col" class="text-end px-4 py-2 text-xs font-mono text-white/50" { (t.s("col-streak", "Streak")) }
                        }
                    }
                    @if it.standings.waits() {
                        (table_wait(t.s("reputation-loading", "Loading the standings…"), &[("px-4 py-2", "1.25rem", false), ("px-4 py-2", "8rem", false), ("px-4 py-2", "5rem", false), ("px-4 py-2", "3rem", true), ("px-4 py-2", "1.5rem", true)]))
                    } @else {
                        tbody class="dc-arrive" {
                            @for entry in it.standings.had().into_iter().flatten() {
                                tr class="border-t border-white/[0.04] hover:bg-white/[0.02]" {
                                    td class="px-4 py-2 font-mono text-white/60" { (entry.rank) }
                                    td class="px-4 py-2 text-white/80" { (name_of(entry.user.as_ref())) }
                                    td class="px-4 py-2" {
                                        span class="text-xs" {
                                            @if let Some(level) = &entry.level { (level.badge) " " (level.name) }
                                        }
                                    }
                                    td class="px-4 py-2 text-end font-mono" style="color: var(--doctrine-accent)" { (number(entry.total_xp as f64)) }
                                    td class="px-4 py-2 text-end font-mono text-white/60" { (entry.current_streak) "d" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The literal call for each label key of the ledger.
fn action_label(t: T, action: &str) -> &'static str {
    match engine::label_key(action) {
        "action-puzzle-solve" => t.s("action-puzzle-solve", "Puzzle solved"),
        "action-puzzle-solve-streak-bonus" => t.s("action-puzzle-solve-streak-bonus", "Streak bonus"),
        "action-puzzle-top-10-percent" => t.s("action-puzzle-top-10-percent", "Top 10 percent finish"),
        "action-puzzle-first-solve" => t.s("action-puzzle-first-solve", "First solve of the day"),
        "action-puzzle-replay-solve" => t.s("action-puzzle-replay-solve", "Replay solved"),
        "action-safehouse-post-reaction" => t.s("action-safehouse-post-reaction", "Reacted in the Safehouse"),
        "action-safehouse-comment" => t.s("action-safehouse-comment", "Commented in the Safehouse"),
        "action-disclosure-early-view" => t.s("action-disclosure-early-view", "Early disclosure view"),
        "action-recruit-signup" => t.s("action-recruit-signup", "Recruit signed up"),
        "action-recruit-convert-to-paid" => t.s("action-recruit-convert-to-paid", "Recruit became a member"),
        "action-incident-first-report" => t.s("action-incident-first-report", "First incident report"),
        "action-incident-reaction" => t.s("action-incident-reaction", "Reacted to an incident"),
        "action-sahur-participation" => t.s("action-sahur-participation", "Sahur participation"),
        "action-sahur-challenge-complete" => t.s("action-sahur-challenge-complete", "Sahur challenge completed"),
        "action-nightfall-achievement" => t.s("action-nightfall-achievement", "Nightfall achievement"),
        "action-stoa-space-created" => t.s("action-stoa-space-created", "Created a Stoa space"),
        "action-weekly-decay" => t.s("action-weekly-decay", "Weekly inactivity decay"),
        _ => t.s("action-other", "Other"),
    }
}

fn signed(n: i64) -> String {
    let said = number(n as f64);
    if n > 0 { ["+", &said].concat() } else { said }
}

const RULE: &str = "border-color: rgba(255,255,255,0.06)";
const LINE: &str = "flex min-h-11 items-center justify-between gap-3 border-b text-sm md:min-h-9";
const BUTTON: &str = "inline-flex min-h-11 items-center rounded-lg border border-white/15 px-4 text-sm text-white/80 hover:bg-white/10 disabled:opacity-40";

fn breakdown(it: &Doctrine) -> Html {
    let t = use_t("doctrine-ledger");
    let ledger = &it.ledger;
    if !ledger.seen {
        return loading(t.s("loading", "Loading your XP breakdown…"), "space-y-3", 4, "h-10");
    }
    let empty = |title: &str, inside: Html| {
        html! {
            div class="flex flex-col items-center gap-3 py-12 text-center" {
                p class="text-base font-semibold text-white/80" { (title) }
                (inside)
            }
        }
    };
    if ledger.failed {
        return empty(
            t.s("error-title", "Could not load your XP breakdown"),
            html! {
                button type="button" data-do=(act(&Msg::Retry)) class=(BUTTON) { (t.s("retry", "Try again")) }
            },
        );
    }
    if ledger.rows.is_empty() {
        return empty(
            t.s("empty-title", "No XP yet"),
            html! {
                p class="text-sm text-white/50" { (t.s("empty-body", "Solve a puzzle and each change to your XP will be listed here.")) }
            },
        );
    }
    html! {
        div class="space-y-8 dc-arrive" {
            @if let Some(summary) = &ledger.summary {
                section aria-labelledby="xp-summary-heading" class="space-y-3" {
                    h2 id="xp-summary-heading" class="text-sm font-semibold text-white/80" { (t.s("summary-heading", "Last 30 days")) }
                    dl class="grid grid-cols-2 gap-3" {
                        div {
                            dt class="text-xs text-white/50" { (t.s("gained", "Gained")) }
                            dd class="font-mono text-base tabular-nums" style="color: var(--doctrine-accent)" { (signed(summary.gained)) }
                        }
                        div {
                            dt class="text-xs text-white/50" { (t.s("lost", "Lost")) }
                            dd class="font-mono text-base tabular-nums text-white/80" {
                                @if summary.lost > 0 { "-" (number(summary.lost as f64)) } @else { (number(0.0)) }
                            }
                        }
                    }
                    @if !summary.by_action.is_empty() {
                        ul {
                            @for a in &summary.by_action {
                                li data-key=(a.action) class=(LINE) style=(RULE) {
                                    span class="text-white/80" { (action_label(t, &a.action)) }
                                    span class="font-mono tabular-nums text-white/60" { (signed(a.xp)) }
                                }
                            }
                        }
                    }
                }
            }
            section aria-labelledby="xp-history-heading" class="space-y-3" {
                h2 id="xp-history-heading" class="text-sm font-semibold text-white/80" { (t.s("history-heading", "Every change")) }
                ul {
                    @for row in &ledger.rows {
                        li data-key=(row.id) class=(LINE) style=(RULE) {
                            div class="min-w-0" {
                                p class="truncate text-white/80" { (action_label(t, &row.action)) }
                                p class="font-mono text-xs text-white/50" {
                                    (engine::instant(&row.at).map(|ms| host::date(ms, true)).unwrap_or_default())
                                }
                            }
                            span class="font-mono tabular-nums" style=(if row.xp_delta > 0 { "color: var(--doctrine-accent)" } else { "" }) {
                                (signed(row.xp_delta))
                            }
                        }
                    }
                }
                @if ledger.next.is_some() {
                    button type="button" data-do=(act(&Msg::More)) disabled[ledger.busy] class=(BUTTON) { (t.s("load-more", "Show more")) }
                }
            }
        }
    }
}

pub fn ledger(it: &Doctrine) -> Html {
    let t = use_t("doctrine-ledger");
    html! {
        div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            (parts::heading(t, "title", t.s("title", "XP breakdown"), "ledger"))
            (breakdown(it))
            a href="/strategies/profile" class="flex min-h-11 items-center text-sm text-white/50 transition-colors hover:text-white/80 md:min-h-0" {
                (t.s("back", "Back to profile"))
            }
        }
    }
}

pub fn settings(it: &Doctrine) -> Html {
    let t = use_t("r-strategies");
    let nav = use_t("nav");
    let language = kit::words::language();
    const SELECT: &str =
        "w-full min-h-11 rounded-lg border border-white/10 bg-white/5 px-3 text-base md:text-sm text-white/90";
    const LABEL: &str = "block text-xs font-mono uppercase tracking-wider text-white/60";
    html! {
        div class="max-w-2xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6" {
            (parts::heading(t, "settings", t.s("settings", "Settings"), "settings"))
            div class="rounded-lg p-4 space-y-4" style=(PANEL) {
                div class="space-y-2" {
                    label for="strategies-language" class=(LABEL) { (nav.s("language", "Language")) }
                    select id="strategies-language" class=(SELECT) data-change=(act(&Msg::Language("$value".into()))) {
                        @for (code, name) in &FACTS.locales {
                            option value=(code) selected[code.0 == language] { (name) }
                        }
                    }
                }
                div class="space-y-2" {
                    label for="strategies-timezone" class=(LABEL) { (t.s("timezone-label", "Timezone (for Sahur Mode)")) }
                    select id="strategies-timezone" class=(SELECT) data-change=(act(&Msg::Zone("$value".into()))) {
                        @for zone in &it.settings.zones {
                            option value=(zone) selected[*zone == it.settings.zone] { (zone) }
                        }
                    }
                    p class="text-xs text-white/50" { (t.s("timezone-hint", "Sahur Mode activates at 3:00 AM in your selected timezone.")) }
                }
            }
            div class="rounded-lg p-4 space-y-2" style=(PANEL) {
                h3 class="text-xs font-mono uppercase tracking-wider text-white/60" { (t.s("account-tier", "Account Tier")) }
                p class="text-sm text-white/60" {
                    (t.s("account-tier-desc", "Tier changes are managed by RMH administrators. Contact the team for upgrade requests."))
                }
            }
        }
    }
}
