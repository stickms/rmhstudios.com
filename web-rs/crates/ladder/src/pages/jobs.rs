//! The job board and one job's travel document (`app/routes/rmhladder/jobs/`, `components/rmhladder/jobs/`). Their
//! behaviour is `browser/jobs.rs`: a filter draws the page again here and swaps it in.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::address::{Address, href, segment};
use site_ui::dates::{Day, Moment};
use site_ui::i18n::{Locale, use_t};
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Head, PAGE, Said};
use site_ui::viewer::Viewer;
use site_ui::{Page, pages::drawn};

use super::shell::{frame, now, when};

mod document;

const PARTS: &[&str] = &["ladder_shell", "ladder_jobs"];

const TITLE: &str = "Browse Jobs | RMH Ladder";
const DESCRIPTION: &str =
    "Search verified internships, new-grad programs, and early-career roles from official sources.";

const PRESETS: [&str; 8] = ["new", "finance", "consulting", "tech", "expiring", "remote", "saved", "ignored"];
const SORTS: [&str; 4] = ["relevance", "posted", "deadline", "pay"];
const PROGRAM_TYPES: [&str; 9] = [
    "internship",
    "summer_analyst",
    "summer_associate",
    "analyst_program",
    "rotational_program",
    "new_grad",
    "leadership_development",
    "entry_level",
    "mba",
];
const FLOORS: [u32; 5] = [40_000, 60_000, 80_000, 100_000, 150_000];
const DAY_MS: i64 = 86_400_000;

pub static PAGES: &[Page] = &[
    Page {
        path: "/rmhladder/jobs",
        route: "/rmhladder/jobs",
        title: TITLE,
        description: DESCRIPTION,
        script: true,
        bare: true,
        parts: PARTS,
        asks: Some(|address| vec![list_ask(address)]),
        draw: |address, answers| {
            let listed: Listed = answers.found(0)?;
            drawn(frame(ledger(&Filters::of(address), listed))).map(|d| {
                d.with_head(Head {
                    title: TITLE.to_owned(),
                    description: DESCRIPTION.to_owned(),
                    path: "/rmhladder/jobs".to_owned(),
                    ..Head::default()
                })
            })
        },
        ..PAGE
    },
    Page {
        path: "/rmhladder/jobs/:jobId",
        route: "/rmhladder/jobs/:jobId",
        title: "Job unavailable | RMH Ladder",
        script: true,
        bare: true,
        parts: PARTS,
        asks: Some(|address| vec![format!("/api/rmhladder/jobs/{}", segment(address.param("jobId")))]),
        draw: |_, answers| {
            // A job that is not there is React's 404.
            let Said::Found(answer) = answers.said::<document::Answer>(0)? else { return None };
            // A member's own job has edit and delete dialogs, which React draws.
            if answer.job.owner_id.is_some() {
                return None;
            }
            let head = document::head(&answer.job);
            drawn(frame(document::page(answer))).map(|d| d.with_head(head))
        },
        ..PAGE
    },
];

/// The address's filters, read as the React route's `validateSearch` reads them.
#[derive(Default)]
struct Filters {
    preset: Option<&'static str>,
    q: Option<String>,
    cities: Vec<String>,
    program_types: Vec<String>,
    sort: Option<&'static str>,
    min_pay: Option<u32>,
    /// Pages of 50 shown, after "Load more".
    pages: u32,
}

/// A value as the router writes it: JSON where it would otherwise read as something else.
fn text(raw: &str) -> Option<String> {
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::String(said)) => Some(said),
        Ok(_) => None,
        Err(_) => Some(raw.to_owned()),
    }
}

fn texts(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

impl Filters {
    fn of(address: &Address) -> Self {
        let word = |name: &str, known: &'static [&'static str]| {
            let said = text(address.query(name)?)?;
            known.iter().copied().find(|k| *k == said)
        };
        let min_pay = address.query("minPay").and_then(|raw| {
            let raw = text(raw).unwrap_or_else(|| raw.to_owned());
            raw.parse::<u32>().ok().filter(|n| (1..=1_000_000).contains(n))
        });
        Filters {
            preset: word("preset", &PRESETS),
            q: address.query("q").and_then(text).filter(|q| !q.is_empty()),
            cities: address.query("cities").map(texts).unwrap_or_default(),
            program_types: address.query("programTypes").map(texts).unwrap_or_default(),
            sort: word("sort", &SORTS),
            min_pay,
            pages: address.query("pages").and_then(|p| p.parse().ok()).unwrap_or(1).clamp(1, 100),
        }
    }

    /// As the browser holds them, to change one and ask again.
    fn json(&self) -> String {
        let mut out = serde_json::Map::new();
        let mut put = |name: &str, value: Value| {
            if !value.is_null() {
                out.insert(name.to_owned(), value);
            }
        };
        put("preset", json!(self.preset));
        put("q", json!(self.q));
        put("cities", if self.cities.is_empty() { Value::Null } else { json!(self.cities) });
        put("programTypes", if self.program_types.is_empty() { Value::Null } else { json!(self.program_types) });
        put("sort", json!(self.sort));
        put("minPay", json!(self.min_pay));
        Value::Object(out).to_string()
    }

    /// How many are on (`activeCount`).
    fn count(&self) -> usize {
        usize::from(self.preset.is_some())
            + self.program_types.len()
            + usize::from(!self.cities.is_empty())
            + usize::from(self.q.is_some())
            + usize::from(self.min_pay.is_some())
            + usize::from(self.sort.is_some_and(|s| s != "relevance"))
    }
}

fn list_ask(address: &Address) -> String {
    let filters = Filters::of(address);
    let array = |list: &[String]| (!list.is_empty()).then(|| json!(list).to_string());
    let (cities, programs) = (array(&filters.cities), array(&filters.program_types));
    let min_pay = filters.min_pay.map(|n| n.to_string());
    let pages = (filters.pages > 1).then(|| filters.pages.to_string());
    href(
        "/api/rmhladder/jobs",
        &[
            ("preset", filters.preset),
            ("q", filters.q.as_deref()),
            ("cities", cities.as_deref()),
            ("programTypes", programs.as_deref()),
            ("sort", filters.sort),
            ("minPay", min_pay.as_deref()),
            ("pages", pages.as_deref()),
        ],
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    rows: Vec<Row>,
    next_cursor: Option<String>,
    is_authenticated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    title: Option<String>,
    program_type: Option<String>,
    employment_type: Option<String>,
    city: Option<String>,
    state: Option<String>,
    posting_date: Option<String>,
    discovered_at: Option<String>,
    last_seen_at: Option<String>,
    application_deadline: Option<String>,
    original_posting_url: Option<String>,
    pay_min_annual: Option<f64>,
    pay_max_annual: Option<f64>,
    pay_period: Option<String>,
    pay_currency: Option<String>,
    user_action: Option<String>,
    application_status: Option<String>,
    company: Option<Company>,
    latest_verification: Option<Verification>,
}

#[derive(Deserialize)]
struct Company {
    id: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Verification {
    status: Option<String>,
    confidence: Option<f64>,
    evidence: Option<String>,
    checked_at: Option<String>,
}

fn moment(text: &Option<String>) -> Option<Moment> {
    text.as_deref().and_then(Moment::read)
}

/// The UTC Monday that starts the week holding `at` (`weekStart`), in milliseconds.
fn week_start(at: i64) -> i64 {
    let day = at.div_euclid(DAY_MS);
    // 1 January 1970 was a Thursday.
    (day - (day + 3).rem_euclid(7)) * DAY_MS
}

/// Postings per week over the last twelve, oldest first (`arrivalWeeks`).
fn arrival_weeks(dates: impl Iterator<Item = i64>, now: i64) -> [(i64, usize); 12] {
    let last = week_start(now);
    let mut weeks = std::array::from_fn(|i| (last - (11 - i as i64) * 7 * DAY_MS, 0));
    let first = weeks[0].0;
    for date in dates {
        let index = (week_start(date) - first) / (7 * DAY_MS);
        if let Some((_, count)) = usize::try_from(index).ok().and_then(|i| weeks.get_mut(i)) {
            *count += 1;
        }
    }
    weeks
}

fn evidence_tens(confidence: f64) -> usize {
    let whole = (confidence + 0.5).floor().clamp(0.0, 100.0);
    (whole / 10.0 + 0.5).floor() as usize
}

/// `shortMoney`: whole thousands for a yearly amount.
fn short_money(amount: f64, currency: &str) -> String {
    let symbol = [("USD", "$"), ("GBP", "£"), ("EUR", "€"), ("JPY", "¥"), ("INR", "₹")]
        .iter()
        .find(|(code, _)| *code == currency)
        .map(|(_, symbol)| *symbol);
    let body = if amount >= 1000.0 {
        format!("{}k", (amount / 1000.0 + 0.5).floor() as i64)
    } else {
        ((amount + 0.5).floor() as i64).to_string()
    };
    match symbol {
        Some(symbol) => format!("{symbol}{body}"),
        None => format!("{currency} {body}"),
    }
}

/// `formatPay`.
fn format_pay(currency: &str, low: f64, high: f64) -> String {
    let (low, high) = (short_money(low, currency), short_money(high, currency));
    if low == high { format!("≈ {low}/yr") } else { format!("≈ {low}–{high}/yr") }
}

/// `PayBadge`; nothing when the posting stated no pay.
#[allow(clippy::too_many_arguments)]
fn pay_badge(
    min: Option<f64>,
    max: Option<f64>,
    currency: Option<&str>,
    period: Option<&str>,
    employment: Option<&str>,
    class: &'static str,
) -> Option<AnyView> {
    let (min, max) = (min.filter(|n| *n != 0.0)?, max.filter(|n| *n != 0.0)?);
    let t = use_t("f-ladder-homes");
    let period = match period {
        Some("hour") => "hourly",
        Some("week") => "weekly",
        Some("month") => "monthly",
        _ => "yearly",
    };
    let detail = t
        .with(
            "pay-detail",
            "Posted {{period}}; shown per year at a full-time year (2,080 hours).",
            &[("period", &period)],
        )
        .into_owned();
    let annualized = employment == Some("internship");
    Some(
        view! {
            <span class=class title=detail>
                {format_pay(currency.unwrap_or("USD"), min, max)}
                {annualized
                    .then(|| {
                        view! {
                            <span class="ms-1 text-xs font-normal text-site-text-muted">
                                {t.s("pay-annualized", "annualized")}
                            </span>
                        }
                    })}
            </span>
        }
        .into_any(),
    )
}

/// The address, if it is one a link may go to (`safeExternalUrl`), and its host without `www.` (`sourceDomain`).
fn external(raw: Option<&str>) -> Option<(String, String)> {
    let url = url::Url::parse(raw?).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
    let host = url.host_str()?;
    let domain = host.strip_prefix("www.").unwrap_or(host).to_owned();
    Some((url.into(), domain))
}

fn program_label(kind: &str) -> &'static str {
    let t = use_t("c-rmhladder");
    match kind {
        "internship" => t.s("jobs.program.internship", "Internship"),
        "summer_analyst" => t.s("jobs.program.summerAnalyst", "Summer analyst"),
        "summer_associate" => t.s("jobs.program.summerAssociate", "Summer associate"),
        "analyst_program" => t.s("jobs.program.analystProgram", "Analyst program"),
        "rotational_program" => t.s("jobs.program.rotational", "Rotational program"),
        "new_grad" => t.s("jobs.program.newGrad", "New grad"),
        "leadership_development" => t.s("jobs.program.ldp", "Leadership development"),
        "entry_level" => t.s("jobs.program.entryLevel", "Entry level"),
        "mba" => t.s("jobs.program.mba", "MBA"),
        _ => t.s("jobs.program.other", "Other"),
    }
}

fn preset_label(preset: &str) -> &'static str {
    let t = use_t("c-rmhladder");
    match preset {
        "new" => t.s("jobs.preset.new", "New this week"),
        "finance" => t.s("jobs.preset.finance", "Finance"),
        "consulting" => t.s("jobs.preset.consulting", "Consulting"),
        "tech" => t.s("jobs.preset.tech", "Technology"),
        "expiring" => t.s("jobs.preset.expiring", "Closing soon"),
        "remote" => t.s("jobs.preset.remote", "Remote"),
        "saved" => t.s("jobs.preset.saved", "Saved"),
        _ => t.s("jobs.preset.ignored", "Ignored"),
    }
}

/// The lines of `Intl`'s weekday, day and month, in English. The browser writes another language's.
fn today_line(at: Moment) -> String {
    const WEEKDAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
    let weekday = WEEKDAYS[at.ms().div_euclid(DAY_MS).rem_euclid(7) as usize];
    // "December 30, 2026" without its year.
    let long = at.day(Day::Long);
    let day = long.rsplit_once(',').map_or(long.as_str(), |(day, _)| day);
    if Locale::current().code == "en" { format!("{weekday}, {day}") } else { day.to_owned() }
}

fn job_count(count: usize) -> String {
    use_t("c-rmhladder").count("jobs.title", "verified job", "verified jobs", count).into_owned()
}

fn results_count(count: usize) -> String {
    use_t("site").count("ladder.resultsCount", "{{count}} verified jobs", "{{count}} verified jobs", count).into_owned()
}

fn arrivals(rows: &[Row], at: Moment) -> impl IntoView + use<> {
    let t = use_t("c-rmhladder");
    let stamps = rows.iter().filter_map(|r| moment(&r.posting_date).or_else(|| moment(&r.discovered_at)));
    let weeks = arrival_weeks(stamps.map(Moment::ms), at.ms());
    let max = weeks.iter().map(|w| w.1).max().unwrap_or(0).max(1);
    let total: usize = weeks.iter().map(|w| w.1).sum();
    let month = |start: i64| Moment::from_ms(start).iso()[5..7].to_owned();
    let day = |start: i64| Moment::from_ms(start).iso()[8..10].trim_start_matches('0').to_owned();
    let more = weeks
        .iter()
        .enumerate()
        .map(|(i, (start, count))| {
            let (start, count) = (*start, *count);
            let first = i == 0 || month(start) != month(weeks[i - 1].0);
            let month_day = Moment::from_ms(start).day(Day::Short);
            let label = t
                .count(
                    "jobs.weekLabel",
                    "Week of {{date}}: {{count}} posting",
                    "Week of {{date}}: {{count}} postings",
                    count,
                )
                .replace("{{date}}", &month_day);
            let height = ((count as f64 / max as f64) * 52.0 + 0.5).floor().max(if count > 0 { 4.0 } else { 1.0 });
            view! {
                <button
                    type="button"
                    role="radio"
                    aria-checked="false"
                    aria-label=label
                    tabindex="-1"
                    class="lxl-wk"
                    data-week=start
                    data-word=job_count(count)
                    data-results=results_count(count)
                >
                    <span class="lxl-wk__n">{(count > 0).then_some(count)}</span>
                    <span class="lxl-wk__bar" style=format!("block-size:{height}px") aria-hidden="true"></span>
                    <span class="lxl-wk__d">{if first { month_day } else { day(start) }}</span>
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="lxl-arrivals">
            <p class="lxl-arrivals__head" id="lxl-arrivals-label">{t.s("jobs.arrivals", "Found per week")}</p>
            <div role="radiogroup" aria-labelledby="lxl-arrivals-label" class="lxl-arrivals__plot">
                <button
                    type="button"
                    role="radio"
                    aria-checked="true"
                    tabindex="0"
                    class="lxl-wk lxl-wk--all"
                    data-week="all"
                    data-word=job_count(rows.len())
                    data-results=results_count(rows.len())
                >
                    <span class="lxl-wk__n">{total}</span>
                    <span class="lxl-wk__bar lxl-wk__bar--all" aria-hidden="true"></span>
                    <span class="lxl-wk__d">{t.s("jobs.allWeeks", "All")}</span>
                </button>
                {more}
            </div>
        </div>
    }
}

/// The spinner and the two faces of a button that waits (`Button` with `loading`).
fn loading_faces(label: AnyView, waiting: &'static str) -> impl IntoView {
    view! {
        <span class="lx-btn__stack">
            <span class="lx-btn__face">{label}</span>
            <span class="lx-btn__face is-invisible" aria-hidden="true">
                {icon(Icon::Loader2, "")}
                {waiting}
            </span>
        </span>
    }
}

fn button_class(extra: &str) -> String {
    format!("lx-btn {extra}")
}

fn rail(filters: &Filters, member: bool) -> impl IntoView + use<> {
    let t = use_t("c-rmhladder");
    let site = use_t("site");
    let homes = use_t("f-ladder-homes");
    let by_pay = filters.sort == Some("pay");
    let sort = filters.sort.unwrap_or("relevance");
    let count = filters.count();
    let mut sorts = vec![
        ("relevance", site.s("ladder.relevance", "Relevance")),
        ("posted", site.s("ladder.posted", "Posted")),
        ("deadline", site.s("ladder.deadline", "Deadline")),
    ];
    if by_pay {
        sorts.push(("pay", site.s("ladder.pay", "Pay")));
    }
    let chosen = filters.min_pay.map(|n| n.to_string()).unwrap_or_default();
    view! {
        <aside class="lxl-rail" aria-label=site.s("ladder.jobFilters", "Job filters")>
            <button
                type="button"
                class=button_class("lxl-rail__toggle")
                data-slot="lx-button"
                data-variant="default"
                data-size="default"
                aria-expanded="false"
                aria-controls="lxl-panel"
                data-act="filters"
            >
                {icon(Icon::SlidersHorizontal, "")}
                {t.with("jobs.filtersButton", "Filters ({{count}})", &[("count", &count)]).into_owned()}
            </button>
            <div id="lxl-panel" class="lxl-rail__panel" data-open="false" role="search">
                <fieldset class="lxl-set">
                    <legend class="lxl-set__head">{t.s("jobs.desks", "Desks")}</legend>
                    <div class="lxl-desks">
                        {PRESETS
                            .into_iter()
                            .filter(|p| member || (*p != "saved" && *p != "ignored"))
                            .map(|p| {
                                view! {
                                    <button
                                        type="button"
                                        class=button_class("lxl-desk")
                                        data-slot="lx-button"
                                        data-variant="default"
                                        data-size="xs"
                                        aria-pressed=(filters.preset == Some(p)).to_string()
                                        data-preset=p
                                    >
                                        <span class="contents">{preset_label(p)}</span>
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                </fieldset>
                <fieldset class="lxl-set">
                    <legend class="lxl-set__head">{site.s("ladder.programTypes", "Program types")}</legend>
                    <ul class="lxl-checks">
                        {PROGRAM_TYPES
                            .into_iter()
                            .map(|kind| {
                                view! {
                                    <li>
                                        <label class="lxl-check">
                                            <input
                                                type="checkbox"
                                                data-slot="lx-checkbox"
                                                class="lx-check"
                                                data-program=kind
                                                checked=filters.program_types.iter().any(|p| p == kind)
                                            />
                                            <span>{program_label(kind)}</span>
                                        </label>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </fieldset>
                <div class="lxl-set">
                    <label class="lxl-set__head" for="lxl-panel-city">{t.s("jobs.city", "City")}</label>
                    <input
                        data-slot="lx-input"
                        class="lx-field"
                        id="lxl-panel-city"
                        type="text"
                        placeholder=site.s("ladder.citiesPlaceholder", "Cities (comma-separated)")
                        value=filters.cities.join(", ")
                        aria-label=site.s("ladder.filterCities", "Filter by cities")
                    />
                </div>
                <div class="lxl-set">
                    <label class="lxl-set__head" for="lxl-panel-q">{t.s("jobs.search", "Search")}</label>
                    <input
                        data-slot="lx-input"
                        class="lx-field"
                        id="lxl-panel-q"
                        type="search"
                        placeholder=site.s("ladder.searchJobs", "Search jobs or companies…")
                        value=filters.q.clone().unwrap_or_default()
                        aria-label=site.s("ladder.searchJobTitles", "Search jobs, companies, and locations")
                    />
                </div>
                <div class="lxl-set">
                    <label class="lxl-set__head" for="lxl-panel-sort">{t.s("jobs.sort", "Order")}</label>
                    <span class="lx-select" data-size="default">
                        <select
                            data-slot="lx-select"
                            class="lx-field lx-select__control"
                            id="lxl-panel-sort"
                            aria-label=site.s("ladder.sortJobs", "Sort jobs by")
                        >
                            {sorts
                                .into_iter()
                                .map(|(value, label)| {
                                    view! { <option value=value selected=value == sort>{label}</option> }
                                })
                                .collect_view()}
                        </select>
                        {icon(Icon::ChevronDown, "lx-select__chevron")}
                    </span>
                </div>
                <div class="lxl-set">
                    <label class="lxl-set__head" for="lxl-panel-pay">{t.s("jobs.payFloor", "Pay")}</label>
                    <span class="lx-select" data-size="default">
                        <select
                            data-slot="lx-select"
                            class="lx-field lx-select__control"
                            id="lxl-panel-pay"
                            aria-label=homes.s("pay-min-label", "Minimum annualized pay")
                        >
                            <option value="" selected=chosen.is_empty()>{homes.s("pay-any", "Any pay")}</option>
                            {FLOORS
                                .into_iter()
                                .map(|floor| {
                                    let value = floor.to_string();
                                    let selected = value == chosen;
                                    view! {
                                        <option value=value selected=selected>
                                            {homes
                                                .with("pay-at-least", "At least ${{k}}k/yr", &[("k", &(floor / 1000))])
                                                .into_owned()}
                                        </option>
                                    }
                                })
                                .collect_view()}
                        </select>
                        {icon(Icon::ChevronDown, "lx-select__chevron")}
                    </span>
                    <button
                        type="button"
                        class=button_class("lxl-paysort")
                        data-slot="lx-button"
                        data-variant="default"
                        data-size="sm"
                        aria-pressed=by_pay.to_string()
                        data-act="paysort"
                    >
                        {icon(Icon::ArrowDownWideNarrow, "")}
                        {homes.s("pay-sort", "Highest pay first")}
                    </button>
                    <p class="lxl-note">
                        {homes.s("pay-note", "Only postings that state their pay are filtered by it.")}
                    </p>
                </div>
                {member.then(save_search)}
            </div>
        </aside>
    }
}

/// `SaveSearchDialog`, whose words React does not translate either.
fn save_search() -> impl IntoView {
    view! {
        <button
            type="button"
            class=button_class("min-h-11")
            data-slot="lx-button"
            data-variant="default"
            data-size="sm"
            data-act="save-search"
        >
            {icon(Icon::BookmarkPlus, "")}
            " Save this search"
        </button>
        <dialog class="lx-dialog" data-save-search="" aria-labelledby="lxl-save-title" aria-describedby="lxl-save-text">
            <div class="lx-dialog__plate">
                <div class="lx-dialog__header">
                    <h2 id="lxl-save-title" class="lx-dialog__title">"Save this search"</h2>
                    <p id="lxl-save-text" class="lx-dialog__description">
                        "Reuse these filters and get notified when new verified roles match."
                    </p>
                </div>
                <div class="space-y-4 py-2">
                    <div class="space-y-2">
                        <label data-slot="lx-label" class="lx-label" for="ladder-search-name">"Search name"</label>
                        <input
                            data-slot="lx-input"
                            class="lx-field"
                            id="ladder-search-name"
                            maxlength="100"
                            placeholder="e.g. New York finance internships"
                        />
                    </div>
                    <label class="flex min-h-11 items-center gap-3 rounded-site-sm p-3 text-sm text-site-text">
                        <input type="checkbox" data-slot="lx-checkbox" class="lx-check" data-alerts="" checked=true />
                        {icon(Icon::BellRing, "size-4 text-site-text-muted")}
                        "Alert me about new matches"
                    </label>
                </div>
                <div class="lx-dialog__footer">
                    <button
                        type="button"
                        class="lx-btn"
                        data-slot="lx-button"
                        data-variant="default"
                        data-size="default"
                        data-act="save-close"
                    >
                        <span class="contents">"Cancel"</span>
                    </button>
                    <button
                        type="button"
                        class="lx-btn"
                        data-slot="lx-button"
                        data-variant="default"
                        data-size="default"
                        data-act="save-do"
                        disabled=true
                    >
                        {loading_faces("Save search".into_any(), "Saving…")}
                    </button>
                </div>
                <button type="button" class="lx-dialog__close" aria-label=use_t("c-rmhladder").s("kit.close", "Close") data-act="save-close">
                    {icon(Icon::X, "")}
                </button>
            </div>
        </dialog>
    }
}

fn icon_action(value: &'static str, shape: Icon, pressed: bool, label: &'static str) -> impl IntoView {
    view! {
        <button
            type="button"
            class="lx-btn"
            data-slot="lx-button"
            data-variant="default"
            data-size="icon-sm"
            aria-label=label
            title=label
            aria-pressed=pressed.to_string()
            data-track=value
        >
            {icon(shape, "")}
        </button>
    }
}

fn row(row: &Row, member: bool, at: Moment) -> impl IntoView + use<> {
    let t = use_t("c-rmhladder");
    let site = use_t("site");
    let company = row
        .company
        .as_ref()
        .and_then(|c| c.name.clone())
        .unwrap_or_else(|| site.s("ladder.unknownCompany", "Unknown company").to_owned());
    let place: Vec<&str> =
        [&row.city, &row.state].into_iter().filter_map(|p| p.as_deref()).filter(|p| !p.is_empty()).collect();
    let place = if place.is_empty() {
        site.s("ladder.locationMissing", "Location not listed").to_owned()
    } else {
        place.join(", ")
    };
    let verification = row.latest_verification.as_ref();
    let probable = verification.and_then(|v| v.status.as_deref()) == Some("verified_probable");
    let score = verification.and_then(|v| v.confidence).unwrap_or(0.0);
    let filled = evidence_tens(score);
    let apply = external(row.original_posting_url.as_deref());
    let deadline = moment(&row.application_deadline);
    let left = deadline.map(|d| (d.ms() - at.ms() + DAY_MS - 1).div_euclid(DAY_MS));
    let closing = left.is_some_and(|l| (0..=14).contains(&l));
    let seen = moment(&row.last_seen_at);
    let stamp = moment(&row.posting_date).or_else(|| moment(&row.discovered_at));
    let applied = row.application_status.as_deref().is_some_and(|s| !s.is_empty() && s != "not_applied");
    let saved = row.user_action.as_deref() == Some("saved");
    let ignored = row.user_action.as_deref() == Some("ignored");
    let pay = pay_badge(
        row.pay_min_annual,
        row.pay_max_annual,
        row.pay_currency.as_deref(),
        row.pay_period.as_deref(),
        row.employment_type.as_deref(),
        "lxl-pay",
    );
    let domain = apply.as_ref().map(|(_, domain)| domain.clone());
    view! {
        <div
            role="row"
            class="lxl-row"
            data-job=row.id.clone()
            data-week=stamp.map(|s| week_start(s.ms()))
        >
            <span role="cell" class="lxl-c lxl-c--role">
                <a href=format!("/rmhladder/jobs/{}", segment(&row.id)) class="lxl-role" dir="auto">
                    {row.title.clone().unwrap_or_default()}
                </a>
                <span class="lxl-company" dir="auto">{company}</span>
            </span>
            <span role="cell" class="lxl-c lxl-c--where">
                <span>{place}</span>
                <span class="lxl-sub">{program_label(row.program_type.as_deref().unwrap_or_default())}</span>
            </span>
            <span role="cell" class="lxl-c lxl-c--pay">{pay}</span>
            <span role="cell" class="lxl-c lxl-c--due">
                {match deadline {
                    Some(deadline) => {
                        let soon = closing.then(|| {
                            let left = left.unwrap_or(0).max(0) as usize;
                            t.count("jobs.closesIn", "Closes in {{count}} day", "Closes in {{count}} days", left)
                                .into_owned()
                        });
                        view! {
                            <span class=if closing { "lxl-due lxl-due--soon" } else { "lxl-due" }>
                                {deadline.day(Day::Medium)}
                            </span>
                            {soon.map(|soon| view! { <span class="lxl-sub lxl-sub--soon">{soon}</span> })}
                        }
                            .into_any()
                    }
                    None => {
                        view! {
                            <span class="lxl-none" aria-label=t.s("jobs.noDeadline", "No deadline stated")>"—"</span>
                        }
                            .into_any()
                    }
                }}
            </span>
            <span role="cell" class="lxl-c lxl-c--ev">
                <span class="lxl-ev" data-kind=if probable { "probable" } else { "verified" }>
                    <span class="lxl-ev__bar" aria-hidden="true">
                        {(0..10)
                            .map(|i| view! { <span class="lxl-ev__seg" data-on=(i < filled).to_string()></span> })
                            .collect_view()}
                    </span>
                    <span class="lxl-ev__score">{(score + 0.5).floor() as i64}</span>
                    <span class="lxl-ev__word">
                        {if probable {
                            t.s("jobs.ev.probable", "Probable")
                        } else {
                            t.s("jobs.ev.verified", "Verified")
                        }}
                    </span>
                </span>
                <span class="lxl-sub">
                    {domain.clone()}
                    {(domain.is_some() && seen.is_some()).then_some(" · ")}
                    {seen.map(|seen| when(seen, t.s("jobs.seen", "seen {{when}}")))}
                </span>
            </span>
            <span role="cell" class="lxl-c lxl-c--act">
                {member
                    .then(|| {
                        view! {
                            <span
                                class="lxl-acts"
                                role="group"
                                aria-label=site.s("ladder.jobActions", "Job tracking actions")
                            >
                                {icon_action(
                                    "saved",
                                    Icon::Bookmark,
                                    saved,
                                    if saved {
                                        site.s("ladder.unsave", "Unsave job")
                                    } else {
                                        site.s("ladder.save", "Save job")
                                    },
                                )}
                                {icon_action(
                                    "applied",
                                    Icon::CheckCircle,
                                    applied,
                                    if applied {
                                        site.s("ladder.applied", "Applied")
                                    } else {
                                        site.s("ladder.markApplied", "Mark as applied")
                                    },
                                )}
                                {icon_action(
                                    "ignored",
                                    Icon::EyeOff,
                                    ignored,
                                    if ignored {
                                        site.s("ladder.unignore", "Unignore job")
                                    } else {
                                        site.s("ladder.ignore", "Ignore job")
                                    },
                                )}
                            </span>
                        }
                    })}
                {apply
                    .map(|(url, domain)| {
                        view! {
                            <a
                                class="lx-btn lxl-apply"
                                data-slot="lx-button"
                                data-variant="default"
                                data-size="xs"
                                href=url
                                target="_blank"
                                rel="noopener noreferrer"
                                aria-label=site
                                    .with("ladder.applyOn", "Apply on {{domain}}", &[("domain", &domain)])
                                    .into_owned()
                                data-apply=row.id.clone()
                                data-domain=domain
                            >
                                {site.s("ladder.apply", "Apply")}
                                {icon(Icon::ExternalLink, "")}
                            </a>
                        }
                    })}
            </span>
        </div>
    }
}

fn empty_state() -> impl IntoView {
    let t = use_t("c-rmhladder");
    view! {
        <div data-slot="lx-empty-state" class="lx-empty">
            <svg class="lx-empty__arch" viewBox="0 0 48 40" aria-hidden="true">
                <path d="M6 39V20a18 18 0 0 1 36 0v19"></path>
                <path d="M12 39V21a12 12 0 0 1 24 0v18"></path>
                <path d="M2 39h44M21 3h6v5h-6z"></path>
            </svg>
            <p class="lx-empty__title">{t.s("jobs.empty", "No verified jobs match")}</p>
            <p class="lx-empty__text">
                {t.s("jobs.emptyHint", "Try removing a filter or choosing a broader program type.")}
            </p>
        </div>
    }
}

fn ledger(filters: &Filters, listed: Listed) -> AnyView {
    let t = use_t("c-rmhladder");
    let site = use_t("site");
    let at = now();
    let Listed { rows, next_cursor, is_authenticated: member } = listed;
    let member = member && use_context::<StoredValue<Viewer>>().is_some();
    let more = next_cursor.is_some();
    let shown = rows.len();
    let today = today_line(at);
    let postings = site.s("ladder.jobPostings", "Job postings");
    view! {
        <div
            class="lxp-ledger lx-neutral"
            data-ground="paper"
            data-ledger=filters.json()
            data-pages=filters.pages
            data-more=more.then_some("")
        >
            <header class="lxl-mast">
                <div class="lxl-mast__line">
                    <p class="lxl-mast__date" data-today=at.iso()>{today}</p>
                </div>
                <hr class="lxs-rule" aria-hidden="true" />
                <h1 class="lxl-mast__title">
                    <span class="lxl-mast__n">{format!("{shown}{}", if more { "+" } else { "" })}</span>
                    {format!(" {}", job_count(shown))}
                </h1>
                <p class="lxl-mast__lede">
                    {t
                        .s(
                            "jobs.lede",
                            "Each row was read from the company’s own board and checked again. The bar is how much of the evidence was found, out of 100.",
                        )}
                </p>
                {arrivals(&rows, at)}
            </header>
            <div class="lxl-body">
                {rail(filters, member)}
                <section class="lxl-main" aria-label=postings>
                    {if rows.is_empty() {
                        empty_state().into_any()
                    } else {
                        view! {
                            <div data-empty="" hidden=true>{empty_state()}</div>
                            <p class="sr-only" role="status" aria-live="polite" data-results="">
                                {results_count(shown)}
                            </p>
                            <div role="table" class="lxl-table" aria-label=postings>
                                <div role="row" class="lxl-row lxl-row--head">
                                    <span role="columnheader" class="lxl-c lxl-c--role">
                                        {site.s("ladder.titleCompany", "Title / Company")}
                                    </span>
                                    <span role="columnheader" class="lxl-c lxl-c--where">
                                        {site.s("ladder.location", "Location")}
                                    </span>
                                    <span role="columnheader" class="lxl-c lxl-c--pay">
                                        {site.s("ladder.pay", "Pay")}
                                    </span>
                                    <span role="columnheader" class="lxl-c lxl-c--due">
                                        {site.s("ladder.deadline", "Deadline")}
                                    </span>
                                    <span role="columnheader" class="lxl-c lxl-c--ev">
                                        {t.s("jobs.evidence", "Evidence")}
                                    </span>
                                    <span role="columnheader" class="lxl-c lxl-c--act">
                                        {site.s("ladder.actions", "Actions")}
                                    </span>
                                </div>
                                {rows.iter().map(|r| row(r, member, at)).collect_view()}
                            </div>
                            {more
                                .then(|| {
                                    view! {
                                        <button
                                            type="button"
                                            class="lx-btn lxl-more"
                                            data-slot="lx-button"
                                            data-variant="default"
                                            data-size="default"
                                            data-act="more"
                                        >
                                            {loading_faces(
                                                t.s("jobs.more", "Load more").into_any(),
                                                t.s("jobs.loading", "Loading…"),
                                            )}
                                        </button>
                                    }
                                })}
                        }
                            .into_any()
                    }}
                </section>
            </div>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(text: &str) -> i64 {
        Moment::read(text).unwrap().ms()
    }

    #[test]
    fn weeks_start_on_monday_as_week_start_does() {
        let monday = ms("2026-12-28T00:00:00Z");
        assert_eq!(week_start(ms("2026-12-30T15:00:00Z")), monday);
        assert_eq!(week_start(ms("2027-01-03T23:59:59Z")), monday);
        assert_eq!(week_start(monday), monday);
        let weeks = arrival_weeks(
            [ms("2026-12-29T00:00:00Z"), ms("2026-10-12T00:00:00Z"), ms("2026-10-11T00:00:00Z")].into_iter(),
            ms("2026-12-30T00:00:00Z"),
        );
        assert_eq!((weeks[0].0, weeks[0].1, weeks[11].1), (ms("2026-10-12T00:00:00Z"), 1, 1));
    }

    #[test]
    fn pay_and_evidence_as_the_typescript_says_them() {
        assert_eq!(format_pay("USD", 96_000.0, 96_000.0), "≈ $96k/yr");
        assert_eq!(format_pay("GBP", 80_400.0, 95_000.0), "≈ £80k–£95k/yr");
        assert_eq!(format_pay("CHF", 90_000.0, 90_000.0), "≈ CHF 90k/yr");
        assert_eq!([evidence_tens(85.0), evidence_tens(84.0), evidence_tens(120.0)], [9, 8, 10]);
    }

    #[test]
    fn filters_are_read_as_the_router_writes_them() {
        let read = |query: &str| Filters::of(&Address::matched("/j", "/j", Some(query)).unwrap());
        let filters = read("q=%22123%22&cities=%5B%22Austin%22%5D&minPay=60000&sort=pay&preset=nope");
        assert_eq!(filters.q.as_deref(), Some("123"));
        assert_eq!(
            (filters.cities, filters.min_pay, filters.sort, filters.preset),
            (vec!["Austin".to_owned()], Some(60_000), Some("pay"), None)
        );
        assert_eq!(read("q=123").q, None);
    }
}
