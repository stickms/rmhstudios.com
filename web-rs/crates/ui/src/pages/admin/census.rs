//! /admin/census (`census.tsx`, `CensusPanel.tsx`): every table and product, live or from a stored month, with the
//! quiet verdict worked out here by the rules of `lib/admin/census.ts`. `?month=`, `?tab=products`, `?filter=`, `?q=`.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame};
use crate::address::{Address, href};
use crate::dates::Moment;
use crate::i18n::use_t;

const HERE: &str = "/admin/census";
const DAY_MS: i64 = 86_400_000;
const SCAN_MAX_KB: u64 = 1024;

#[derive(Deserialize)]
struct Response {
    source: String,
    census: Census,
    baseline: Option<Baseline>,
    #[serde(default)]
    snapshots: Vec<Snapshot>,
}

#[derive(Deserialize)]
struct Snapshot {
    month: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Census {
    taken_at: String,
    active_days: i64,
    quiet_days: i64,
    stats_reset: Option<String>,
    tables: Vec<Table>,
    products: Vec<Product>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Baseline {
    taken_at: String,
    stats_reset: Option<String>,
    writes: HashMap<String, i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Table {
    table: String,
    live_rows: i64,
    inserts: i64,
    updates: i64,
    deletes: i64,
    index_scans: i64,
    bytes: i64,
    newest_row: Option<String>,
    newest_row_column: Option<String>,
    last_autoanalyze: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Product {
    id: String,
    title: String,
    kind: String,
    tracked: bool,
    actives: i64,
    playtime_actives: i64,
    history_actives: i64,
    players: i64,
    last_active_at: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Verdict {
    Quiet,
    Unknown,
    Active,
}

impl Verdict {
    fn key(self) -> &'static str {
        match self {
            Self::Quiet => "quiet",
            Self::Unknown => "unknown",
            Self::Active => "active",
        }
    }

    fn said(self) -> &'static str {
        let t = use_t("admin");
        match self {
            Self::Quiet => t.s("census-verdict-quiet", "Quiet"),
            Self::Active => t.s("census-verdict-active", "Active"),
            Self::Unknown => t.s("census-verdict-unknown", "Unknown"),
        }
    }

    fn cell(self, basis: &'static str) -> AnyView {
        let tone = match self {
            Self::Quiet => desk::Tone::Warn,
            Self::Active => desk::Tone::Good,
            Self::Unknown => desk::Tone::Plain,
        };
        let order = (self as u8).to_string();
        view! { <td data-v=order>{desk::badge(self.said(), tone)} " " <small class="dk-note">{basis}</small></td> }
            .into_any()
    }
}

fn ms(iso: &str) -> Option<i64> {
    Moment::read(iso).map(Moment::ms)
}

fn writes(t: &Table) -> i64 {
    t.inserts + t.updates + t.deletes
}

/// `tableQuiet`: the verdict and what it rests on.
fn table_quiet(row: &Table, census: &Census, baseline: Option<&Baseline>) -> (Verdict, &'static str) {
    let t = use_t("admin");
    let cutoff = ms(&census.taken_at).unwrap_or_default() - census.quiet_days * DAY_MS;
    let newest = row.newest_row.as_deref().and_then(ms);
    let analysed = row.last_autoanalyze.as_deref().and_then(ms);
    let reset = census.stats_reset.as_deref().and_then(ms);
    let writes = writes(row);
    let newest_said = || t.s("census-basis-newest-row", "newest row");
    let counters = || t.s("census-basis-counters", "write counters");
    if newest.is_some_and(|at| at >= cutoff) {
        return (Verdict::Active, newest_said());
    }
    if analysed.is_some_and(|at| at >= cutoff) {
        return (Verdict::Active, t.s("census-basis-autoanalyze", "autoanalyze"));
    }
    if writes > 0 && reset.is_some_and(|at| at >= cutoff) {
        return (Verdict::Active, counters());
    }
    if let Some(b) = baseline
        && let Some(before) = b.writes.get(&row.table)
        && ms(&b.taken_at).is_some_and(|at| at <= cutoff)
        && b.stats_reset == census.stats_reset
        && writes >= *before
    {
        let verdict = if writes > *before { Verdict::Active } else { Verdict::Quiet };
        return (verdict, t.s("census-basis-snapshots", "monthly snapshots"));
    }
    if writes == 0 && reset.is_some_and(|at| at < cutoff) {
        return (Verdict::Quiet, counters());
    }
    if newest.is_some() {
        return (Verdict::Quiet, newest_said());
    }
    (Verdict::Unknown, "")
}

fn product_quiet(p: &Product, census: &Census) -> Verdict {
    if !p.tracked {
        return Verdict::Unknown;
    }
    let cutoff = ms(&census.taken_at).unwrap_or_default() - census.quiet_days * DAY_MS;
    match p.last_active_at.as_deref().and_then(ms) {
        Some(at) if at >= cutoff => Verdict::Active,
        _ => Verdict::Quiet,
    }
}

fn day(iso: &str) -> String {
    iso.get(..10).unwrap_or(iso).to_owned()
}

fn minute(iso: &str) -> String {
    format!("{} {}", iso.get(..10).unwrap_or(iso), iso.get(11..16).unwrap_or_default())
}

fn bytes(n: i64) -> String {
    let n = n.max(0) as f64;
    if n < 1_048_576.0 {
        format!("{} kB", desk::num((n / 1024.0).round() as u64))
    } else {
        format!("{} MB", desk::num((n / 1_048_576.0).round() as u64))
    }
}

fn number(n: i64) -> AnyView {
    view! { <td data-num="" data-v=n.to_string()>{desk::num(n.max(0) as u64)}</td> }.into_any()
}

fn month_of(address: &Address) -> Option<&str> {
    address.query("month").filter(|m| m.len() == 7 && m.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    desk::asks([href("/api/admin/census", &[("month", month_of(address))])])
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let frame = Frame::of(HERE)
        .title(t.s("census-title", "Census"))
        .about(t.s("census-description", "Every table and every product, with the signs of use the database keeps."));
    let Some(of) = answers.found::<Response>(1) else {
        let said = view! {
            <p class="dk-empty" role="alert">
                <b>{t.s("census-unavailable", "Could not load the census.")}</b> " "
                {t.s("census-unavailable-hint", "Reload the page. If it keeps failing, the database statistics could not be read.")}
            </p>
        };
        return desk::page(address, answers, frame, said);
    };
    let census = &of.census;
    let baseline = of.baseline.as_ref();
    let tab = if address.query("tab") == Some("products") { "products" } else { "tables" };
    let filter = match address.query("filter") {
        Some("quiet") => "quiet",
        Some("unknown") => "unknown",
        Some("active") => "active",
        _ => "all",
    };
    let q = address.query("q").map(str::trim).unwrap_or_default().to_owned();
    let needle = q.to_lowercase();
    let month = month_of(address).unwrap_or_default().to_owned();

    let mut tables: Vec<(&Table, Verdict, &'static str)> = census
        .tables
        .iter()
        .map(|row| {
            let (verdict, basis) = table_quiet(row, census, baseline);
            (row, verdict, basis)
        })
        .collect();
    let empty = tables.iter().filter(|r| r.0.live_rows == 0).count();
    let quiet_tables = tables.iter().filter(|r| r.1 == Verdict::Quiet).count();
    let unknown = tables.iter().filter(|r| r.1 == Verdict::Unknown).count();
    let all_tables = tables.len();
    let listed: Vec<&Product> = census.products.iter().filter(|p| p.kind != "uncatalogued").collect();
    let active_products = listed.iter().filter(|p| p.actives > 0).count();
    let quiet_products = listed.iter().filter(|p| product_quiet(p, census) == Verdict::Quiet).count();
    tables.retain(|r| {
        (filter == "all" || r.1.key() == filter) && (needle.is_empty() || r.0.table.to_lowercase().contains(&needle))
    });
    tables.sort_by_key(|row| std::cmp::Reverse(row.0.live_rows));
    let mut products: Vec<(&Product, Verdict)> =
        census.products.iter().map(|p| (p, product_quiet(p, census))).collect();
    products.retain(|(p, v)| {
        (filter == "all" || v.key() == filter)
            && (needle.is_empty() || p.id.contains(&needle) || p.title.to_lowercase().contains(&needle))
    });
    products.sort_by_key(|row| std::cmp::Reverse(row.0.actives));

    let mut sources = vec![(String::new(), t.s("census-source-live", "Live, as of now").to_owned())];
    sources.extend(of.snapshots.iter().map(|s| {
        (s.month.clone(), t.with("census-source-month", "Snapshot {{month}}", &[("month", &s.month)]).into_owned())
    }));
    let days = census.quiet_days.max(0) as usize;
    let quiet_for = t
        .count("census-filter-quiet", "Quiet for {{days}} day", "Quiet for {{days}} days", days)
        .replace("{{days}}", &days.to_string());
    let form = desk::filters(
        HERE,
        vec![("tab", tab.to_owned())],
        view! {
            {desk::field(t.s("census-source", "Census to show"), desk::select("month", &month, sources))}
            {desk::field(t.s("census-search", "Filter by name"), view! { <input type="search" name="q" value=q.clone() /> })}
            {desk::field(
                t.s("census-filter", "Rows to show"),
                desk::select(
                    "filter",
                    filter,
                    vec![
                        ("all".into(), t.s("census-filter-all", "All").into()),
                        ("quiet".into(), quiet_for),
                        ("unknown".into(), Verdict::Unknown.said().into()),
                        ("active".into(), Verdict::Active.said().into()),
                    ],
                ),
            )}
        },
    );

    let taken = minute(&census.taken_at);
    let taken = match of.source.as_str() {
        "live" => t.with("census-taken-live", "Live. Taken {{at}} UTC.", &[("at", &taken)]),
        "cron" => t.with("census-taken-cron", "Stored by the monthly job. Taken {{at}} UTC.", &[("at", &taken)]),
        _ => t.with("census-taken-manual", "Stored by an admin. Taken {{at}} UTC.", &[("at", &taken)]),
    };
    let since = match &census.stats_reset {
        Some(at) => t.with("census-counters-since", "Counters since {{at}} UTC.", &[("at", &minute(at))]).into_owned(),
        None => t.s("census-counters-never-reset", "Counters were never reset, so their start is unknown.").to_owned(),
    };
    let compared = match baseline {
        Some(b) => t.with(
            "census-baseline",
            "Write counters are compared with the snapshot taken {{at}} UTC.",
            &[("at", &minute(&b.taken_at))],
        ),
        None => t.with(
            "census-no-baseline",
            "No stored snapshot is {{days}} days old yet, so most tables without a timestamp column read \"unknown\".",
            &[("days", &census.quiet_days)],
        ),
    };
    let summary_tables = t.with(
        "census-summary-tables",
        "{{tables}} tables: {{empty}} empty, {{quiet}} quiet, {{unknown}} unknown.",
        &[
            ("tables", &desk::num(all_tables as u64)),
            ("empty", &desk::num(empty as u64)),
            ("quiet", &desk::num(quiet_tables as u64)),
            ("unknown", &desk::num(unknown as u64)),
        ],
    );
    let summary_products = t.with(
        "census-summary-products",
        "{{products}} products: {{active}} with actives, {{quiet}} quiet.",
        &[
            ("products", &desk::num(listed.len() as u64)),
            ("active", &desk::num(active_products as u64)),
            ("quiet", &desk::num(quiet_products as u64)),
        ],
    );
    let about = view! {
        <div class="dk-sheet">
            <p class="dk-note">{t.s("census-no-last-write", "Postgres does not record when a table was last written. Every column here is an indirect sign of use; the notes under the list say what each one is.")}</p>
            <p>{taken.into_owned()} " " {since}</p>
            <p>{compared.into_owned()}</p>
            <p><b>{summary_tables.into_owned()} " " {summary_products.into_owned()}</b></p>
        </div>
    };

    let tab_link = |value: &'static str, label: &'static str, n: usize| {
        let to = href(
            HERE,
            &[
                ("tab", (value == "products").then_some(value)),
                ("month", month_of(address)),
                ("filter", (filter != "all").then_some(filter)),
                ("q", (!q.is_empty()).then_some(q.as_str())),
            ],
        );
        view! { <a href=crate::link::localized(&to) aria-current=(value == tab).then_some("page")><span>{label}</span> <b class="dk-count">{desk::num(n as u64)}</b></a> }
    };
    let tabs = view! {
        <nav class="dk-tabs" aria-label=t.s("census-tabs", "Census sections")>
            {tab_link("tables", t.s("census-tab-tables", "Tables"), tables.len())}
            {tab_link("products", t.s("census-tab-products", "Products"), products.len())}
        </nav>
    };
    let note = |key: &str, english: &'static str| view! { <li>{t.s(key, english)}</li> };
    let quiet_col =
        t.count("census-col-quiet", "{{days}} day", "{{days}} days", days).replace("{{days}}", &days.to_string());

    let body = if tab == "tables" {
        let list = if tables.is_empty() {
            desk::empty(t.s("census-no-tables", "No table matches."))
        } else {
            let rows = tables
                .iter()
                .map(|(row, verdict, basis)| {
                    let newest = match &row.newest_row {
                        Some(at) => day(at),
                        None if row.newest_row_column.is_some() => t.s("census-newest-empty", "no rows").to_owned(),
                        None => t.s("census-newest-not-read", "not read").to_owned(),
                    };
                    view! {
                        <tr>
                            {desk::cell(view! { <code>{row.table.clone()}</code> })}
                            {number(row.live_rows)}
                            {number(writes(row))}
                            {number(row.index_scans)}
                            <td data-num="" data-v=row.bytes.to_string()>{bytes(row.bytes)}</td>
                            <td data-v=row.newest_row.clone().unwrap_or_default()>{newest}</td>
                            {desk::cell(row.last_autoanalyze.as_deref().map(day))}
                            {verdict.cell(basis)}
                        </tr>
                    }
                    .into_any()
                })
                .collect();
            desk::table(
                t.s("census-tab-tables", "Tables"),
                vec![
                    desk::col(t.s("census-col-table", "Table")),
                    desk::num_col(t.s("census-col-rows", "Rows")),
                    desk::num_col(t.s("census-col-writes", "Writes")),
                    desk::num_col(t.s("census-col-index-reads", "Index reads")),
                    desk::num_col(t.s("census-col-size", "Size")),
                    desk::col(t.s("census-col-newest-row", "Newest row")),
                    desk::col(t.s("census-col-autoanalyze", "Autoanalyze")),
                    desk::col(quiet_col),
                ],
                rows,
            )
        };
        let kb = desk::num(SCAN_MAX_KB);
        let newest = t.with("census-note-newest-row-b", "Newest row is the largest updatedAt or createdAt, in UTC. It is read only where that is cheap: through an index on the column, or by scanning a table of at most {{kb}} kB. A larger table without such an index says \"not read\". It dates the last insert or update made through the site; a delete never shows.", &[("kb", &kb)]).into_owned();
        let verdicts = t.with("census-note-verdict-snapshots", "Active: the newest row or an autoanalyze is inside {{days}} days, or the counters started inside them and show writes. Then, once a stored snapshot is {{days}} days old, the write counter decides: moved since that snapshot is active, unmoved is quiet. Without one, quiet means the counters cover all {{days}} days and show no write, or the newest row is older. Unknown: none of these can be shown.", &[("days", &census.quiet_days)]).into_owned();
        let notes = view! {
            <ul class="dk-sheet dk-note">
                {note("census-note-no-last-write", "Postgres does not record when a table was last written. Nothing here is a last-write time; each column is one indirect sign.")}
                {note("census-note-rows", "Rows is the planner's estimate of live rows, not a count.")}
                {note("census-note-writes", "Writes is rows inserted, updated and deleted since the counters started. A reset or a crash restarts them, so read it with the start time above.")}
                {note("census-note-index-reads", "Index reads is index scans since the counters started. Sequential scans are left out because a backup makes one per table. Reading a newest row through an index adds one index read each time the census runs.")}
                <li>{newest}</li>
                {note("census-note-autoanalyze", "Autoanalyze is when autovacuum last analysed the table. It does that only after enough rows changed, so a recent date means recent writes; an old or empty one means little.")}
                <li>{verdicts}</li>
            </ul>
        };
        view! { {list} {desk::section(t.s("census-notes-title", "What the columns mean"), notes)} }.into_any()
    } else {
        let list = if products.is_empty() {
            desk::empty(t.s("census-no-products", "No product matches."))
        } else {
            let rows = products
                .iter()
                .map(|(p, verdict)| {
                    let kind = match p.kind.as_str() {
                        "game" => t.s("census-kind-game", "Game"),
                        "app" => t.s("census-kind-app", "App"),
                        _ => t.s("census-kind-uncatalogued", "Not in the catalogue"),
                    };
                    let actives = if p.tracked {
                        number(p.actives)
                    } else {
                        view! { <td data-num="" data-v="0"><span class="dk-note">{t.s("census-not-measured", "not measured")}</span></td> }.into_any()
                    };
                    let last = p.last_active_at.as_deref().map_or_else(|| t.s("census-never", "never").to_owned(), day);
                    view! {
                        <tr>
                            {desk::cell(view! { <b>{p.title.clone()}</b> " " <small class="dk-note">{p.id.clone()}</small> })}
                            {desk::cell(kind)}
                            {actives}
                            {number(p.playtime_actives)}
                            {number(p.history_actives)}
                            {number(p.players)}
                            <td data-v=p.last_active_at.clone().unwrap_or_default()>{last}</td>
                            {verdict.cell("")}
                        </tr>
                    }
                    .into_any()
                })
                .collect();
            desk::table(
                t.s("census-tab-products", "Products"),
                vec![
                    desk::col(t.s("census-col-product", "Product")),
                    desk::col(t.s("census-col-kind", "Kind")),
                    desk::num_col(
                        t.with("census-col-actives", "{{days}}-day actives", &[("days", &census.active_days)])
                            .into_owned(),
                    ),
                    desk::num_col(t.s("census-col-playtime", "Playtime")),
                    desk::num_col(t.s("census-col-history", "History")),
                    desk::num_col(t.s("census-col-players", "Players, all time")),
                    desk::col(t.s("census-col-last-active", "Last active")),
                    desk::col(quiet_col),
                ],
                rows,
            )
        };
        let active = census.active_days.max(0) as usize;
        let actives = t.count("census-note-actives", "Actives are distinct signed-in users in the last {{days}} day. Signed-out visitors are not counted anywhere.", "Actives are distinct signed-in users in the last {{days}} days. Signed-out visitors are not counted anywhere.", active).replace("{{days}}", &active.to_string());
        let notes = view! {
            <ul class="dk-sheet dk-note">
                <li>{actives}</li>
                {note("census-note-playtime", "Playtime counts users with a heartbeat on the product's pages, by UTC day. History counts users whose history holds a visit to it. The total counts each user once.")}
                {note("census-note-not-measured", "An off-site or unlisted product sends no heartbeat. Its zero means \"not measured\", and it is never marked quiet.")}
            </ul>
        };
        view! { {list} {desk::section(t.s("census-notes-title", "What the columns mean"), notes)} }.into_any()
    };

    // One snapshot is kept a month, the month being UTC's: with this month's stored, it is said before it is written
    // over.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let this_month = Moment::from_ms(now).iso().get(..7).unwrap_or_default().to_owned();
    let saved = t.with("census-snapshot-saved", "Snapshot for {{month}} saved.", &[("month", &this_month)]);
    let take = Act::post(t.s("census-take-snapshot", "Take snapshot now"), "/api/admin/census")
        .body(serde_json::json!({}))
        .done(saved.into_owned());
    let take = if of.snapshots.iter().any(|s| s.month == this_month) {
        let title = t.with("census-replace-title", "Replace the {{month}} snapshot?", &[("month", &this_month)]);
        take.ask(
            title.into_owned(),
            t.s(
                "census-replace-body",
                "One snapshot is kept per month. Taking one now overwrites the one stored for this month.",
            ),
        )
        .view()
    } else {
        take.view()
    };
    desk::page(address, answers, frame.actions(take), view! { {form} {about} {tabs} {body} })
}
