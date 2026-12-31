//! /admin/emoji-packs, /admin/predictions, /admin/slice-it and /admin/slice-it-content (their routes, and
//! `features/slice-it/ui/admin/ContentDashboard.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone, Who};
use super::parts;
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};

// ── Emoji and sticker packs ──

#[derive(Deserialize)]
struct Packs {
    packs: Vec<Pack>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pack {
    id: String,
    name: String,
    description: Option<String>,
    kind: String,
    visibility: String,
    item_count: usize,
    updated_at: String,
    owner: Who,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    name: String,
    url: String,
    alt: String,
}

pub(in super::super) fn emoji_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/emoji-packs".to_owned()])
}

pub(in super::super) fn emoji(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let body = match answers.found::<Packs>(1) {
        None => desk::trouble(),
        Some(of) if of.packs.is_empty() => {
            parts::hollow(t.s("emoji-packs-review-empty", "No packs are waiting for review."), "", None)
        }
        Some(of) => {
            let rows = of.packs.into_iter().map(pack).collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    let frame = Frame::of("/admin/emoji-packs").title(t.s("emoji-packs-review-title", "Emoji Pack Review")).about(t.s(
        "emoji-packs-review-subtitle",
        "New and edited packs wait here. Only approved packs can be found and installed by other people.",
    ));
    desk::page(address, answers, frame, body)
}

fn pack(p: Pack) -> impl IntoView {
    let t = use_t("admin");
    let to = ["/api/admin/emoji-packs/", &segment(&p.id)].concat();
    let kind = match p.kind.as_str() {
        "sticker" => t.s("emoji-pack-kind-sticker", "Stickers"),
        "mixed" => t.s("emoji-pack-kind-mixed", "Mixed"),
        _ => t.s("emoji-pack-kind-emoji", "Emoji"),
    };
    let failed = t.s("emoji-pack-action-failed", "Could not update that pack.");
    let decide = |action: &'static str, label: &'static str, said: &'static str| {
        Act::post(label, to.clone())
            .body(json!({ "action": action, "version": p.updated_at }))
            .done(said)
            .failed(failed)
            .again()
            .one()
    };
    let approve =
        decide("approve", t.s("emoji-pack-approve", "Approve"), t.s("emoji-pack-approved", "Pack approved.")).view();
    let remove = decide("remove", t.s("emoji-pack-remove", "Remove"), t.s("emoji-pack-removed", "Pack removed."))
        .danger()
        .view();
    let edited = t.s("emoji-pack-edited-ago", "edited {{when}}");
    let (before, after) = edited.split_once("{{when}}").unwrap_or((edited, ""));
    let shown = p.items.len();
    let more = (p.item_count > shown).then(|| {
        let line = t
            .count(
                "emoji-pack-more-items",
                "Showing {{shown}} of {{count}} item.",
                "Showing {{shown}} of {{count}} items.",
                p.item_count,
            )
            .replace("{{shown}}", &shown.to_string());
        view! { <p class="dk-note">{line}</p> }
    });
    let items = p
        .items
        .into_iter()
        .map(|i| {
            view! { <li title=format!(":{}:", i.name)><img src=i.url alt=i.alt width="48" height="48" loading="lazy" decoding="async" /></li> }
        })
        .collect_view();
    let reason = t.s("emoji-pack-reason", "Reason");
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <h2 dir="auto">{p.name}</h2>
                    {desk::badge(kind, Tone::Plain)}
                    {(p.visibility == "unlisted").then(|| desk::badge(t.s("emoji-pack-unlisted", "Unlisted"), Tone::Plain))}
                </p>
                <p class="dk-line dk-note">
                    {desk::who(&p.owner)}
                    <span>{t.count("emoji-pack-item-count", "{{count}} item", "{{count}} items", p.item_count)}</span>
                    <span>{before} {desk::when(&p.updated_at)} {after}</span>
                </p>
                {p.description.filter(|d| !d.is_empty()).map(|d| view! { <p dir="auto">{d}</p> })}
                <ul class="ax-pics">{items}</ul>
                {more}
                <div class="dk-rows__what" data-fields="">
                    <textarea
                        name="reason"
                        rows="2"
                        maxlength="500"
                        aria-label=reason
                        placeholder=t.s("emoji-pack-reason-placeholder", "Optional reason — the owner sees this if the pack is removed.")
                    ></textarea>
                    <div class="dk-rows__do">{approve} {remove}</div>
                </div>
            </div>
        </li>
    }
}

// ── Prediction markets ──

#[derive(Deserialize)]
struct Markets {
    pending: Vec<Market>,
    open: Vec<Market>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Market {
    id: String,
    title: String,
    description: Option<String>,
    is_ai_generated: bool,
    yes_percent: f64,
    volume: f64,
    closes_at: Option<String>,
    creator: Option<Who>,
}

pub(in super::super) fn prediction_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/predictions".to_owned()])
}

pub(in super::super) fn predictions(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let frame = Frame::of("/admin/predictions").title(t.s("predictions-title", "Prediction Markets"));
    let Some(of) = answers.found::<Markets>(1) else {
        let failed = view! { <p class="dk-empty" role="alert">{t.s("predictions-load-failed", "Failed to load predictions.")}</p> };
        return desk::page(address, answers, frame, failed);
    };
    let counted = |said: &'static str, n: usize| format!("{said} ({n})");
    let pending_count = of.pending.len();
    let pending = if of.pending.is_empty() {
        parts::hollow(t.s("none-pending", "Nothing waiting for review."), "", None)
    } else {
        let rows = of.pending.into_iter().map(waiting).collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    let open_count = of.open.len();
    let open = if of.open.is_empty() {
        desk::empty(t.s("none-open", "No open markets."))
    } else {
        let rows = of.open.into_iter().map(open_market).collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    let body = view! {
        {desk::section(counted(t.s("pending-approval", "Pending approval"), pending_count), pending)}
        {desk::section(counted(t.s("open-markets", "Open markets"), open_count), open)}
    };
    desk::page(address, answers, frame, body)
}

fn closes(at: Option<&str>) -> Option<AnyView> {
    let t = use_t("admin");
    at.map(|at| {
        let line = t.s("closes-at", "closes {{time}}");
        let (before, after) = line.split_once("{{time}}").unwrap_or((line, ""));
        view! { <span>{before} {desk::when(at)} {after}</span> }.into_any()
    })
}

fn waiting(m: Market) -> impl IntoView {
    let t = use_t("admin");
    let to = ["/api/admin/predictions/", &segment(&m.id), "/moderate"].concat();
    let failed = t.s("action-failed", "Action failed.");
    let decide = |action: &'static str, label: &'static str, said: &'static str| {
        Act::post(label, to.clone()).body(json!({ "action": action })).done(said).failed(failed)
    };
    let approve = decide("approve", t.s("approve", "Approve"), t.s("approved", "Approved")).view();
    let deny = decide("deny", t.s("deny", "Deny"), t.s("denied", "Denied")).danger().view();
    let creator = match m.creator {
        Some(of) => {
            let name = of.handle.or(of.name).unwrap_or_else(|| t.s("user-fallback", "user").to_owned());
            format!("@{name}")
        }
        None => t.s("system", "system").to_owned(),
    };
    view! {
        <li>
            <div class="dk-rows__what">
                <h3 dir="auto">{m.title}</h3>
                {m.description.filter(|d| !d.is_empty()).map(|d| view! { <p dir="auto">{d}</p> })}
                <p class="dk-line dk-note">
                    <bdi>{creator}</bdi>
                    {closes(m.closes_at.as_deref())}
                </p>
            </div>
            <div class="dk-rows__do">{approve} {deny}</div>
        </li>
    }
}

fn open_market(m: Market) -> impl IntoView {
    let t = use_t("admin");
    let to = ["/api/admin/predictions/", &segment(&m.id), "/resolve"].concat();
    let resolve = |outcome: &'static str, label: &'static str| {
        let ask = t.with(
            "resolve-confirm",
            "Resolve this market to {{outcome}}? This pays out winners and cannot be undone.",
            &[("outcome", &outcome)],
        );
        let said = t.with(
            "resolved-paid",
            "Resolved {{outcome}} — paid {{payouts}} coins",
            &[("outcome", &outcome), ("payouts", &"{{payouts}}")],
        );
        Act::post(label, to.clone())
            .body(json!({ "outcome": outcome }))
            .ask(ask, "")
            .done(said)
            .failed(t.s("action-failed", "Action failed."))
    };
    let yes = resolve("YES", t.s("resolve-yes", "Resolve YES")).view();
    let no = resolve("NO", t.s("resolve-no", "Resolve NO")).danger().view();
    let stats = t.with(
        "market-stats",
        "{{percent}}% YES · {{volume}} vol",
        &[("percent", &desk::decimal(m.yes_percent)), ("volume", &desk::decimal(m.volume))],
    );
    view! {
        <li>
            <div class="dk-rows__what">
                <h3 class="dk-line">
                    <span dir="auto">{m.title}</span>
                    {m.is_ai_generated
                        .then(|| view! { <span title=t.s("ai-generated", "AI generated")>{icon(Icon::Sparkles, "size-4")}<span class="sr-only">{t.s("ai-generated", "AI generated")}</span></span> })}
                </h3>
                <p class="dk-line dk-note"><span>{stats}</span> {closes(m.closes_at.as_deref())}</p>
            </div>
            <div class="dk-rows__do">{yes} {no}</div>
        </li>
    }
}

// ── Slice It: the ranked pool ──

#[derive(Deserialize)]
struct Ranking {
    charts: Vec<Chart>,
    #[serde(default)]
    counts: Counts,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Counts {
    unranked: u64,
    qualified: u64,
    ranked: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chart {
    id: String,
    song_title: String,
    song_artist: String,
    name: String,
    difficulty: String,
    author_name: Option<String>,
    author_handle: Option<String>,
    rating: Option<f64>,
    status: String,
    rank_status: String,
    evidence: Evidence,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Evidence {
    eligible: bool,
    blockers: Vec<String>,
    players: u64,
    plays: u64,
    clear_rate: Option<f64>,
    lint_errors: u64,
}

/// `QUALIFY_MIN_*` of `ranking.server.ts`, shown beside each figure; the server decides.
const MIN_PLAYERS: u64 = 20;
const MIN_PLAYS: u64 = 50;
const MIN_CLEAR_RATE: f64 = 0.05;

fn pool_of(address: &Address) -> &'static str {
    match address.query("status") {
        Some("ranked") => "ranked",
        Some("unranked") => "unranked",
        _ => "qualified",
    }
}

pub(in super::super) fn slice_asks(address: &Address) -> Vec<String> {
    desk::asks([href("/api/slice-it/charts/ranking", &[("status", Some(pool_of(address))), ("limit", Some("25"))])])
}

pub(in super::super) fn slice(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-slice-it");
    let pool = pool_of(address);
    let ranking = answers.found::<Ranking>(1);
    let count = |of: fn(&Counts) -> u64| ranking.as_ref().map(|r| of(&r.counts));
    let tabs = desk::tabs(
        t.s("admin-rank-filter", "Filter charts by pool state"),
        "/admin/slice-it",
        "status",
        pool,
        vec![
            ("qualified", t.s("admin-rank-tab-qualified", "Awaiting review").to_owned(), count(|c| c.qualified)),
            ("ranked", t.s("admin-rank-tab-ranked", "Ranked").to_owned(), count(|c| c.ranked)),
            ("unranked", t.s("admin-rank-tab-unranked", "Unranked").to_owned(), count(|c| c.unranked)),
        ],
    );
    let list = match ranking {
        None => parts::hollow(t.s("admin-rank-empty", "No charts in this state."), "", None),
        Some(r) if r.charts.is_empty() => parts::hollow(t.s("admin-rank-empty", "No charts in this state."), "", None),
        Some(r) => {
            let rows = r.charts.into_iter().map(chart).collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    let frame = Frame::of("/admin/slice-it").title(t.s("admin-rank-title", "Slice It — ranked pool")).about(t.s(
        "admin-rank-lede",
        "Qualification is automatic and reversible. Promotion is not: scores set on a ranked chart become part of every player’s skill rating.",
    ));
    desk::page(address, answers, frame, view! { {tabs} {list} })
}

fn blocker(code: &str) -> String {
    let t = use_t("r-slice-it");
    match code {
        "not-public" => t.s("admin-rank-blocker-not-public", "still a draft"),
        "lint-errors" => t.s("admin-rank-blocker-lint", "has lint errors"),
        "too-few-players" => t.s("admin-rank-blocker-players", "too few distinct players"),
        "too-few-plays" => t.s("admin-rank-blocker-plays", "too few plays"),
        "clear-rate-unknown" => t.s("admin-rank-blocker-no-runs", "nobody has played it"),
        "clear-rate-too-low" => t.s("admin-rank-blocker-clear-rate", "clear rate below the floor"),
        "not-found" => t.s("admin-rank-blocker-missing", "chart row is missing"),
        other => return other.to_owned(),
    }
    .to_owned()
}

fn gate(label: &'static str, value: String, target: String, passed: bool) -> impl IntoView {
    view! {
        <div data-ok=if passed { "yes" } else { "no" }>
            <dt>{label}</dt>
            <dd>
                <b>{value}</b>
                <span class="dk-note">{target}</span>
                <span aria-hidden="true">{if passed { "✓" } else { "✕" }}</span>
            </dd>
        </div>
    }
}

fn chart(row: Chart) -> impl IntoView {
    let t = use_t("r-slice-it");
    let state = match row.rank_status.as_str() {
        "ranked" => desk::badge(t.s("admin-rank-state-ranked", "Ranked"), Tone::Good),
        "qualified" => desk::badge(t.s("admin-rank-state-qualified", "Qualified"), Tone::Warn),
        _ => desk::badge(t.s("admin-rank-state-unranked", "Unranked"), Tone::Plain),
    };
    let act = |action: &'static str, label: &'static str, said: &'static str, off: bool| {
        Act::post(label, "/api/slice-it/charts/ranking")
            .body(json!({ "chartId": row.id, "action": action }))
            .done(said)
            .failed(t.s("admin-rank-action-failed", "That did not go through."))
            .again()
            .off(off)
            .view()
    };
    let promote = act(
        "promote",
        t.s("admin-rank-promote", "Promote"),
        t.s("admin-rank-promoted", "Chart promoted to the ranked pool."),
        row.rank_status != "qualified",
    );
    let demote = act(
        "demote",
        t.s("admin-rank-demote", "Demote"),
        t.s("admin-rank-demoted", "Chart removed from the ranked pool."),
        row.rank_status == "unranked",
    );
    let e = row.evidence;
    let author = row
        .author_handle
        .map(|h| format!("@{h}"))
        .or(row.author_name)
        .unwrap_or_else(|| t.s("admin-rank-no-author", "unnamed author").to_owned());
    let rating = match row.rating {
        None => t.s("admin-rank-unrated", "unrated").to_owned(),
        Some(r) => t.with("admin-rank-rating", "rating {{value}}", &[("value", &format!("{r:.1}"))]).into_owned(),
    };
    let of = |needed: u64| t.with("admin-rank-gate-target", "of {{needed}}", &[("needed", &needed)]).into_owned();
    let clear =
        e.clear_rate.map_or_else(|| t.s("admin-rank-no-runs", "no runs").to_owned(), |r| format!("{:.1}%", r * 100.0));
    let blocked = (!e.blockers.is_empty()).then(|| {
        let listed = e.blockers.iter().map(|b| blocker(b)).collect::<Vec<_>>().join(", ");
        view! { <p><b>{t.s("admin-rank-blockers", "Blocked by:")}</b> " " {listed}</p> }
    });
    let slipped = (row.rank_status == "ranked" && !e.eligible).then(|| {
        let said = t.s(
            "admin-rank-slipped",
            "This chart no longer meets the automatic gate. Nothing demotes it on its own — a rating built on it stays until a human decides.",
        );
        view! { <p class="dk-quote">{said}</p> }
    });
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <h2 dir="auto">{row.song_title}</h2>
                    <span class="dk-note" dir="auto">{row.song_artist}</span>
                    {state}
                </p>
                <p class="dk-line dk-note">
                    <span dir="auto">{row.name}</span>
                    <span>{row.difficulty}</span>
                    <span><bdi>{author}</bdi></span>
                    <span>{rating}</span>
                </p>
            </div>
            <div class="dk-rows__do">{promote} {demote}</div>
            <dl class="ax-gates">
                {gate(
                    t.s("admin-rank-gate-visibility", "Visibility"),
                    row.status.clone(),
                    t.s("admin-rank-gate-visibility-target", "must be public").to_owned(),
                    row.status == "public",
                )}
                {gate(
                    t.s("admin-rank-gate-lint", "Lint errors"),
                    e.lint_errors.to_string(),
                    t.s("admin-rank-gate-lint-target", "must be 0").to_owned(),
                    e.lint_errors == 0,
                )}
                {gate(t.s("admin-rank-gate-players", "Distinct players"), e.players.to_string(), of(MIN_PLAYERS), e.players >= MIN_PLAYERS)}
                {gate(t.s("admin-rank-gate-plays", "Total plays"), e.plays.to_string(), of(MIN_PLAYS), e.plays >= MIN_PLAYS)}
                {gate(
                    t.s("admin-rank-gate-clear-rate", "Clear rate"),
                    clear,
                    t.with("admin-rank-gate-clear-target", "at least {{needed}}%", &[("needed", &format!("{:.0}", MIN_CLEAR_RATE * 100.0))])
                        .into_owned(),
                    e.clear_rate.is_some_and(|r| r >= MIN_CLEAR_RATE),
                )}
            </dl>
            {blocked}
            {slipped}
        </li>
    }
}

// ── Slice It: content and storage ──

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Content {
    storage: Storage,
    stale_charts: u64,
    upload_rate: Vec<Day>,
    totals: Totals,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Storage {
    used_bytes: f64,
    limit_bytes: f64,
    headroom: f64,
    unmeasured: usize,
}

#[derive(Deserialize)]
struct Day {
    day: String,
    count: u64,
}

#[derive(Deserialize)]
struct Totals {
    songs: u64,
    charts: u64,
    runs: u64,
}

#[derive(Deserialize)]
struct Broken {
    charts: Vec<BrokenChart>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrokenChart {
    title: String,
    reasons: Vec<String>,
    dip: f64,
    clear_rate: f64,
    sample_size: u64,
    spikes: u64,
}

pub(in super::super) fn content_asks(_: &Address) -> Vec<String> {
    desk::asks([
        "/api/slice-it/admin/content?view=dashboard".to_owned(),
        "/api/slice-it/admin/content?view=broken".to_owned(),
    ])
}

pub(in super::super) fn content(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-slice-it");
    let frame = Frame::of("/admin/slice-it-content").title(t.s("admin-content-title", "Slice It — content & storage"));
    let (Some(of), Some(broken)) = (answers.found::<Content>(1), answers.found::<Broken>(2)) else {
        let failed =
            view! { <p class="dk-empty" role="alert">{t.s("admin-content-failed", "Could not read the library.")}</p> };
        return desk::page(address, answers, frame, failed);
    };
    let gib = |bytes: f64| format!("{:.2} GiB", bytes / 1_073_741_824.0);
    let s = of.storage;
    let used = format!("{} / {}", gib(s.used_bytes), gib(s.limit_bytes));
    let free = format!("{:.1}% {}", s.headroom * 100.0, t.s("admin-content-headroom", "free"));
    let unmeasured = (s.unmeasured > 0).then(|| {
        let line = t.count(
            "admin-content-unmeasured",
            "{{count}} song has no recorded size, so the total above is a floor.",
            "{{count}} songs have no recorded size, so the total above is a floor.",
            s.unmeasured,
        );
        view! { <p class="dk-note">{line}</p> }
    });
    let storage = view! {
        <div class="ax-storage">
            <b>{gib(s.used_bytes)}</b>
            <meter min="0" max=s.limit_bytes.to_string() value=s.used_bytes.to_string() aria-label=used.clone()></meter>
            <p>{used.clone()} " — " {free}</p>
            {unmeasured}
        </div>
    };
    let figures = desk::stats(vec![
        (t.s("admin-content-songs", "Songs").to_owned(), desk::num(of.totals.songs), String::new()),
        (t.s("admin-content-charts", "Charts").to_owned(), desk::num(of.totals.charts), String::new()),
        (t.s("admin-content-runs", "Runs").to_owned(), desk::num(of.totals.runs), String::new()),
        (t.s("admin-content-stale", "Below current generator").to_owned(), desk::num(of.stale_charts), String::new()),
    ]);
    let uploads = if of.upload_rate.is_empty() {
        desk::empty(t.s("admin-content-no-uploads", "Nothing in this window."))
    } else {
        let points =
            of.upload_rate.into_iter().map(|d| (d.day.get(5..).unwrap_or(&d.day).to_owned(), d.count as f64)).collect();
        desk::bars(t.s("admin-content-uploads", "Uploads per day"), points)
    };
    let looks = if broken.charts.is_empty() {
        desk::empty(t.s("admin-content-no-broken", "Nothing flagged in the recently updated charts."))
    } else {
        let rows = broken
            .charts
            .into_iter()
            .map(|c| {
                let evidence = t.with(
                    "admin-content-evidence",
                    "clear {{clear}}% · dip {{dip}} · {{spikes}} spikes · n={{n}}",
                    &[
                        ("clear", &format!("{:.1}", c.clear_rate * 100.0)),
                        ("dip", &format!("{:.3}", c.dip)),
                        ("spikes", &c.spikes),
                        ("n", &c.sample_size),
                    ],
                );
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <b dir="auto">{c.title}</b>
                            <span class="dk-note">{c.reasons.join(", ")}</span>
                        </div>
                        <span class="dk-note">{evidence}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    let found = t.count(
        "admin-content-orphan-count",
        "{{count}} object with no song pointing at it.",
        "{{count}} objects with no song pointing at them.",
        2,
    );
    let found_one = t.count(
        "admin-content-orphan-count",
        "{{count}} object with no song pointing at it.",
        "{{count}} objects with no song pointing at them.",
        1,
    );
    // The count is the answer's: the script puts it where the braces are.
    let scan = Act::new(t.s("admin-content-scan", "Scan storage"), "GET", "/api/slice-it/admin/content?view=orphans")
        .done(found.replacen('2', "{{count}}", 1))
        .done_one(found_one.replacen('1', "{{count}}", 1))
        .into_element("#ax-orphans")
        .then("none")
        .failed(t.s("admin-content-scan-failed", "The scan did not finish."))
        .view();
    let orphans = view! {
        <p class="dk-note">
            {t.s(
                "admin-content-orphans-note",
                "Listed, never deleted. A listing can race an upload in flight, so this is a candidate list for a person to look at.",
            )}
        </p>
        <div class="dk-line">{scan} <span id="ax-orphans" role="status"></span></div>
    };
    let body = view! {
        {desk::section(t.s("admin-content-storage", "Storage"), view! { {storage} {figures} })}
        {desk::section(t.s("admin-content-uploads", "Uploads per day"), uploads)}
        {desk::section(t.s("admin-content-broken", "Charts that look broken"), looks)}
        {desk::section(t.s("admin-content-orphans", "Orphaned storage objects"), orphans)}
    };
    desk::page(address, answers, frame, body)
}
