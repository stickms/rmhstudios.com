//! `/rmhladder`, the board in the hall, and its three front pages (`components/rmhladder/front/`). Their behaviour is
//! `browser/front.rs`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use site_ui::dates::Moment;
use site_ui::i18n::use_t;
use site_ui::link::Link;
use site_ui::pages::{Head, Kept, PAGE};
use site_ui::{Page, pages::drawn};

use super::shell::{frame, when};

const PARTS: &[&str] = &["ladder_shell", "ladder_front"];

const LANDING_TITLE: &str = "RMH Ladder | Verified Early-Career Jobs";
const LANDING_DESCRIPTION: &str = "Internships, new-grad and early-career roles read from company hiring systems twice a day, verified against the live posting, and ranked for you.";
const HOW_DESCRIPTION: &str = "Seven steps from a company hiring system to your list: the boards read, the early-career classifier, 100 points of verification evidence, relevance, rechecks and alerts.";
const RUNGS_DESCRIPTION: &str = "The seven rungs of an RMH Ladder pipeline, from not applied to offer: what each asks of you and the tool the desk gives you there.";
const FAQ_DESCRIPTION: &str = "Where RMH Ladder jobs come from, what verified means, what happens to your resume, and what the ladder will never do.";

pub static PAGES: &[Page] = &[
    Page {
        path: "/rmhladder",
        route: "/rmhladder/",
        title: LANDING_TITLE,
        description: LANDING_DESCRIPTION,
        script: true,
        bare: true,
        parts: PARTS,
        asks: Some(|_| vec!["/api/rmhladder/front".to_owned()]),
        draw: |_, answers| {
            let data: Option<Ledger> = answers.found(0)?;
            drawn(frame(landing(data))).map(|d| d.with_head(head(LANDING_TITLE, LANDING_DESCRIPTION, "/rmhladder")))
        },
        ..PAGE
    },
    Page {
        path: "/rmhladder/how-it-works",
        route: "/rmhladder/how-it-works",
        title: "How it works | RMH Ladder",
        description: HOW_DESCRIPTION,
        script: true,
        bare: true,
        kept: Kept::Shortly,
        parts: PARTS,
        draw: |_, _| {
            drawn(frame(how())).map(|d| {
                d.with_head(crumbed(
                    "How it works | RMH Ladder",
                    HOW_DESCRIPTION,
                    "/rmhladder/how-it-works",
                    "How it works",
                ))
            })
        },
        ..PAGE
    },
    Page {
        path: "/rmhladder/rungs",
        route: "/rmhladder/rungs",
        title: "The rungs | RMH Ladder",
        description: RUNGS_DESCRIPTION,
        script: true,
        bare: true,
        kept: Kept::Shortly,
        parts: PARTS,
        draw: |_, _| {
            drawn(frame(rungs())).map(|d| {
                d.with_head(crumbed("The rungs | RMH Ladder", RUNGS_DESCRIPTION, "/rmhladder/rungs", "The rungs"))
            })
        },
        ..PAGE
    },
    Page {
        path: "/rmhladder/faq",
        route: "/rmhladder/faq",
        title: "Questions | RMH Ladder",
        description: FAQ_DESCRIPTION,
        script: true,
        bare: true,
        kept: Kept::Shortly,
        parts: PARTS,
        draw: |_, _| {
            drawn(frame(faq()))
                .map(|d| d.with_head(crumbed("Questions | RMH Ladder", FAQ_DESCRIPTION, "/rmhladder/faq", "Questions")))
        },
        ..PAGE
    },
];

fn head(title: &str, description: &str, path: &str) -> Head {
    Head { title: title.to_owned(), description: description.to_owned(), path: path.to_owned(), ..Head::default() }
}

/// With `breadcrumbSchema`.
fn crumbed(title: &str, description: &str, path: &str, name: &str) -> Head {
    let item = |position: u8, name: &str, path: &str| {
        serde_json::json!({
            "@type": "ListItem",
            "position": position,
            "name": name,
            "item": format!("https://rmhstudios.com{path}"),
        })
    };
    let crumbs: Value = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "BreadcrumbList",
        "itemListElement": [item(1, "RMH Ladder", "/rmhladder"), item(2, name, path)],
    });
    Head { json_ld: vec![crumbs], ..head(title, description, path) }
}

// The landing.

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ledger {
    overview: Overview,
    top_rows: Vec<Row>,
    expiring_rows: Vec<Row>,
    is_admin: bool,
    is_authenticated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    new_this_week: i64,
    verified_active: i64,
    expiring_soon: i64,
    #[serde(default)]
    open_review_tasks: i64,
    #[serde(default)]
    saved_count: i64,
    last_run: Option<Run>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    started_at: String,
    discovered_count: Option<i64>,
    error_count: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    title: Option<String>,
    program_type: Option<String>,
    city: Option<String>,
    remote_status: Option<String>,
    discovered_at: Option<String>,
    final_relevance: Option<f64>,
    company: Option<Company>,
    latest_verification: Option<Verification>,
}

#[derive(Deserialize)]
struct Company {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Verification {
    status: Option<String>,
}

#[derive(Clone)]
struct BoardRow {
    id: String,
    status: &'static str,
    company: String,
    role: String,
    program: &'static str,
    city: String,
    score: i64,
}

const WEEK_MS: i64 = 7 * 24 * 3600 * 1000;

fn program(kind: &str) -> &'static str {
    let t = use_t("c-rmhladder");
    match kind {
        "internship" => t.s("board.prog.internship", "Intern"),
        "summer_analyst" => t.s("board.prog.summerAnalyst", "Summer analyst"),
        "summer_associate" => t.s("board.prog.summerAssociate", "Summer assoc."),
        "analyst_program" => t.s("board.prog.analyst", "Analyst"),
        "rotational_program" => t.s("board.prog.rotational", "Rotational"),
        "new_grad" => t.s("board.prog.newGrad", "New grad"),
        "leadership_development" => t.s("board.prog.leadership", "Leadership"),
        "entry_level" => t.s("board.prog.entry", "Entry level"),
        "mba" => t.s("board.prog.mba", "MBA"),
        _ => t.s("board.prog.other", "Early career"),
    }
}

fn board_row(row: &Row, expiring: bool, now: Moment) -> BoardRow {
    let probable = row.latest_verification.as_ref().and_then(|v| v.status.as_deref()) == Some("verified_probable");
    let fresh = row
        .discovered_at
        .as_deref()
        .and_then(Moment::read)
        .is_some_and(|found| found.ms() > 0 && now.ms() - found.ms() < WEEK_MS);
    let status = match () {
        () if expiring => "expiring",
        () if fresh => "new",
        () if probable => "probable",
        () => "verified",
    };
    let city = row.city.clone().unwrap_or_default();
    let remote = row.remote_status.as_deref() == Some("remote") && city.is_empty();
    BoardRow {
        id: row.id.clone(),
        status,
        company: row.company.as_ref().and_then(|c| c.name.as_deref()).unwrap_or_default().trim().to_owned(),
        role: row.title.clone().unwrap_or_default(),
        program: program(row.program_type.as_deref().unwrap_or_default()),
        city: if remote { use_t("c-rmhladder").s("board.remote", "Remote").to_owned() } else { city },
        score: (row.final_relevance.unwrap_or(0.0) + 0.5).floor() as i64,
    }
}

/// `fit` of `flap.tsx`: the text as rows of `width` tiles, cut with an ellipsis after `lines` rows.
pub fn fit(text: &str, width: usize, lines: usize) -> Vec<Vec<char>> {
    let upper: Vec<char> = text.to_uppercase().split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
    let trimmed = |chars: &[char]| chars.iter().collect::<String>().trim().chars().collect::<Vec<char>>();
    let mut out: Vec<Vec<char>> = Vec::new();
    let mut rest = upper;
    while out.len() < lines && !rest.is_empty() {
        if rest.len() <= width {
            out.push(std::mem::take(&mut rest));
            break;
        }
        // Break at the last space that fits; a single word longer than the width is cut.
        let at = rest.iter().take(width + 1).rposition(|c| *c == ' ');
        let cut = at.filter(|at| *at > 0).unwrap_or(width);
        out.push(trimmed(&rest[..cut]));
        rest = trimmed(&rest[cut..]);
    }
    if !rest.is_empty()
        && let Some(last) = out.last_mut()
    {
        let kept: String = last.iter().take(width.saturating_sub(1)).collect();
        *last = kept.trim_end().chars().chain(['…']).collect();
    }
    if out.is_empty() {
        out.push(Vec::new());
    }
    for row in &mut out {
        row.resize(row.len().max(width), ' ');
    }
    out
}

fn cell(
    text: &str,
    width: usize,
    lines: usize,
    class: &str,
    full: Option<String>,
    plain: bool,
) -> impl IntoView + use<> {
    let tiles = fit(text, width, lines)
        .into_iter()
        .map(|row| {
            view! {
                <span class="lxb-cell__row">
                    {row
                        .into_iter()
                        .map(|c| {
                            let blank = c == ' ';
                            view! {
                                <span class="lxb-fl" data-blank=blank.then_some("")>
                                    {if blank { '\u{a0}'.to_string() } else { c.to_string() }}
                                </span>
                            }
                        })
                        .collect_view()}
                </span>
            }
        })
        .collect_view();
    view! {
        <span class=format!("lxb-cell {class}") dir="ltr" aria-hidden="true" data-plain=plain.then_some("")>
            {tiles}
        </span>
        {plain.then(|| view! { <span class="lxb-plain" aria-hidden="true">{text.to_owned()}</span> })}
        <span class="sr-only">{full.unwrap_or_else(|| text.to_owned())}</span>
    }
}

fn status_word(status: &str) -> &'static str {
    let t = use_t("c-rmhladder");
    match status {
        "new" => t.s("board.status.new", "New"),
        "expiring" => t.s("board.status.expiring", "Expiring"),
        "probable" => t.s("board.status.probable", "Probable"),
        _ => t.s("board.status.verified", "Verified"),
    }
}

fn board(data: Option<&Ledger>) -> impl IntoView + use<> {
    let t = use_t("c-rmhladder");
    let now = super::shell::now();
    let rows = |rows: &[Row], expiring| rows.iter().map(|r| board_row(r, expiring, now)).collect::<Vec<_>>();
    let top = data.map(|d| rows(&d.top_rows, false)).unwrap_or_default();
    let expiring: Vec<BoardRow> =
        data.map(|d| rows(&d.expiring_rows, true)).unwrap_or_default().into_iter().take(4).collect();
    let empty = top.is_empty() && expiring.is_empty();
    let head = [
        t.s("board.col.status", "Status"),
        t.s("board.col.company", "Company"),
        t.s("board.col.role", "Role"),
        t.s("board.col.programme", "Programme"),
        t.s("board.col.city", "City"),
        t.s("board.col.score", "Fit"),
    ];
    let widest = |pick: fn(&BoardRow) -> &str, min: usize, max: usize| {
        top.iter().chain(&expiring).map(|r| pick(r).chars().count()).fold(min, usize::max).min(max)
    };
    let widths = [
        widest(|r| &r.company, 8, 18),
        widest(|r| &r.role, 12, 28),
        widest(|r| r.program, 6, 14),
        widest(|r| if r.city.is_empty() { "—" } else { &r.city }, 6, 13),
    ];
    let render = move |r: &BoardRow| {
        let [company, role, program_width, city] = widths;
        let filled = (r.score as f64 / (100.0 / 7.0)).ceil().clamp(0.0, 7.0) as usize;
        let status = r.status;
        let shown_city = if r.city.is_empty() { "—".to_owned() } else { r.city.clone() };
        view! {
            <tr class="lxb-row" data-flip-row="" data-status=status>
                <td class="lxb-c-status">
                    {cell(status_word(status), 8, 1, &format!("lxb-st lxb-st--{status}"), None, false)}
                </td>
                <td class="lxb-c-company">{cell(&r.company, company, 2, "", None, true)}</td>
                <th scope="row" class="lxb-c-role">
                    <a href=format!("/rmhladder/jobs/{}", site_ui::address::segment(&r.id)) class="lxb-link">
                        {cell(&r.role, role, 2, "", Some(format!("{}, {}", r.role, r.company)), true)}
                    </a>
                </th>
                <td class="lxb-c-prog">{cell(r.program, program_width, 2, "", None, false)}</td>
                <td class="lxb-c-city">{cell(&shown_city, city, 2, "", None, false)}</td>
                <td class="lxb-c-score">
                    {cell(&format!("{:>3}", r.score), 3, 1, "", None, false)}
                    <span class="lxb-pips" aria-hidden="true">
                        {(0..7).map(|i| view! { <i data-on=(i < filled).then_some("")></i> }).collect_view()}
                    </span>
                </td>
            </tr>
        }
    };
    let known = data.is_some();
    let signed_in = data.is_some_and(|d| d.is_authenticated);
    let group = |class: &'static str, title: &'static str, rows: &[BoardRow]| {
        (!rows.is_empty()).then(|| {
            view! {
                <tbody class=class>
                    <tr class="lxb-grp">
                        <th scope="rowgroup" colspan="6">{title}</th>
                    </tr>
                    {rows.iter().map(&render).collect_view()}
                </tbody>
            }
        })
    };
    let top_title = if signed_in {
        t.s("board.group.top", "Top matches for you")
    } else {
        t.s("board.group.topPublic", "Top matches today")
    };
    let body = if empty {
        let said = if known {
            t.s("board.empty.row", "Nothing on the board yet")
        } else {
            t.s("board.unavailable.row", "Could not be read just now")
        };
        view! {
            <tbody>
                <tr data-flip-row="" class="lxb-empty-row">
                    <td colspan="6">{cell(said, 30, 1, "", None, false)}</td>
                </tr>
                {(0..5)
                    .map(|_| {
                        view! {
                            <tr class="lxb-blank" aria-hidden="true">
                                <td colspan="6">{cell("", 30, 1, "", None, false)}</td>
                            </tr>
                        }
                    })
                    .collect_view()}
            </tbody>
        }
        .into_any()
    } else {
        view! {
            {group("lxb-top", top_title, &top)}
            {group("lxb-exp", t.s("board.group.expiring", "Expiring soon"), &expiring)}
        }
        .into_any()
    };
    view! {
        <div class="lxb-board" data-board="">
            <table class="lxb-table">
                <caption class="sr-only">
                    {t.s("board.caption", "The board: top matches and roles expiring soon, from the last run")}
                </caption>
                <thead>
                    <tr>
                        {head
                            .into_iter()
                            .enumerate()
                            .map(|(i, h)| view! { <th scope="col" class=format!("lxb-h lxb-h--{i}")>{h}</th> })
                            .collect_view()}
                    </tr>
                </thead>
                {body}
            </table>
            {(!empty)
                .then(|| {
                    view! {
                        <p class="lxb-all">
                            <a href="/rmhladder/jobs" class="lxb-link-inline">
                                {t.s("board.all", "Browse all verified jobs")}
                            </a>
                        </p>
                    }
                })}
            {empty
                .then(|| {
                    let line = if known {
                        t
                            .s(
                                "board.empty.line",
                                "No posting has passed all seven steps yet. The board fills at the next run, and the count below is where it will show.",
                            )
                    } else {
                        t
                            .s(
                                "board.unavailable.line",
                                "The ledger could not be read just now. The jobs list will have it as soon as it can.",
                            )
                    };
                    view! { <p class="lxb-empty">{line}</p> }
                })}
        </div>
    }
}

fn big_count(value: i64) -> impl IntoView {
    let text = value.max(0).to_string();
    let length = text.len();
    view! {
        <span class="lxb-count" dir="ltr" aria-hidden="true">
            {format!("{text:0>3}")
                .chars()
                .enumerate()
                .map(|(i, c)| {
                    view! {
                        <span class="lxb-fl lxb-fl--xl" data-dim=(i + length < 3).then_some("")>{c.to_string()}</span>
                    }
                })
                .collect_view()}
        </span>
    }
}

fn last_run(run: Option<&Run>) -> AnyView {
    let t = use_t("site");
    let Some((run, at)) = run.and_then(|run| Some((run, Moment::read(&run.started_at)?))) else {
        return t.s("ladder-awaiting-first-run-line", "Awaiting the first automated update").into_any();
    };
    let errors = run.error_count.unwrap_or(0);
    let line = t
        .count(
            "ladder-last-run-line",
            "Last run · {{ago}} · {{found}} found · {{errors}} error",
            "Last run · {{ago}} · {{found}} found · {{errors}} errors",
            errors.max(0) as usize,
        )
        .replace("{{ago}}", "{{when}}")
        .replace("{{found}}", &run.discovered_count.unwrap_or(0).to_string())
        .replace("{{errors}}", &errors.to_string());
    when(at, &line).into_any()
}

fn step_body(number: usize, name: &'static str, line: &'static str) -> impl IntoView {
    view! {
        <span class="lxb-step__n" aria-hidden="true">{format!("{number:02}")}</span>
        <span class="lxb-step__name">{name}</span>
        <span class="lxb-step__line">{line}</span>
    }
}

fn landing(data: Option<Ledger>) -> AnyView {
    let t = use_t("c-rmhladder");
    let ts = use_t("site");
    let o = data.as_ref().map(|d| &d.overview);
    let mut counts = vec![
        (ts.s("ladder-stat-new", "New this week"), o.map_or(0, |o| o.new_this_week), false),
        (ts.s("ladder-stat-verified", "Verified active"), o.map_or(0, |o| o.verified_active), false),
        (ts.s("ladder-stat-expiring", "Expiring soon"), o.map_or(0, |o| o.expiring_soon), false),
    ];
    if data.as_ref().is_some_and(|d| d.is_admin) {
        counts.push((ts.s("ladder-stat-review", "Open review"), o.map_or(0, |o| o.open_review_tasks), true));
    } else if data.as_ref().is_some_and(|d| d.is_authenticated) {
        counts.push((ts.s("ladder-stat-saved", "Saved jobs"), o.map_or(0, |o| o.saved_count), false));
    }
    let run_line = match data.as_ref() {
        Some(d) => last_run(d.overview.last_run.as_ref()),
        None => t.s("board.unavailable.short", "The last run could not be read just now").into_any(),
    };
    let method = [
        (
            "how-it-works#sources",
            t.s("landing.rung1.name", "Read the source"),
            t.s(
                "landing.rung1.line",
                "Greenhouse, Lever, Ashby, SmartRecruiters and Workday boards, read through their own job feeds.",
            ),
        ),
        (
            "how-it-works#early-career",
            t.s("landing.rung2.name", "Keep the early-career"),
            t.s(
                "landing.rung2.line",
                "Internships, summer analyst classes, new-grad and rotational programmes. Director titles fall out.",
            ),
        ),
        (
            "how-it-works#verify",
            t.s("landing.rung3.name", "Verify against the live page"),
            t.s(
                "landing.rung3.line",
                "A posting earns up to 100 points of evidence. Below 60 it goes to a person, not to you.",
            ),
        ),
        (
            "how-it-works#rank",
            t.s("landing.rung4.name", "Rank for you"),
            t.s(
                "landing.rung4.line",
                "Programme, industry, freshness and deadline, then your watchlist, cities and keywords.",
            ),
        ),
        (
            "rungs",
            t.s("landing.rung5.name", "Climb your pipeline"),
            t.s(
                "landing.rung5.line",
                "Seven rungs from not applied to offer, with prep sheets, packets and referrals on the way.",
            ),
        ),
        (
            "rungs",
            t.s("landing.rung6.name", "Decide on evidence"),
            t.s(
                "landing.rung6.line",
                "Offers compared on annualised pay; your own funnel, response times and quiet applications.",
            ),
        ),
    ];
    let figures = [
        (
            t.s("landing.fig1.figure", "2×"),
            t.s("landing.fig1.label", "runs a day"),
            t.s("landing.fig1.line", "At 11:00 and 23:00 UTC every source is read again, every listed posting rechecked."),
        ),
        (
            t.s("landing.fig2.figure", "85"),
            t.s("landing.fig2.label", "points to be called verified"),
            t.s(
                "landing.fig2.line",
                "Out of 100: the official feed returned it, the title and company match, the US location, the apply button and the requisition ID are all there.",
            ),
        ),
        (
            t.s("landing.fig3.figure", "30"),
            t.s("landing.fig3.label", "days unseen, then retired"),
            t.s(
                "landing.fig3.line",
                "A posting no board has shown for thirty days leaves the ladder, even if nobody took the page down.",
            ),
        ),
    ];
    let tools = [
        (
            "/rmhladder/jobs",
            t.s("landing.tool.jobs.name", "The job board"),
            t.s(
                "landing.tool.jobs.line",
                "Filter by programme, city and pay floor; sort by relevance, posting date, deadline or pay; save a search to come back to.",
            ),
        ),
        (
            "/rmhladder/pipeline",
            t.s("landing.tool.pipeline.name", "The pipeline ladder"),
            t.s(
                "landing.tool.pipeline.line",
                "Every application on its rung, with notes, dates, the resume version you sent and a prep sheet per interview.",
            ),
        ),
        (
            "/rmhladder/resume",
            t.s("landing.tool.resume.name", "Resume review"),
            t.s(
                "landing.tool.resume.line",
                "Contact details are redacted before any model reads it; files are encrypted; matching waits for your confirmation.",
            ),
        ),
        (
            "/rmhladder/referrals",
            t.s("landing.tool.referrals.name", "The referral board"),
            t.s(
                "landing.tool.referrals.line",
                "Members who work somewhere offer to refer; members applying there ask. Interview reports sit beside them.",
            ),
        ),
        (
            "/rmhladder/offers",
            t.s("landing.tool.offers.name", "Offer comparison"),
            t.s(
                "landing.tool.offers.line",
                "Base, bonus, sign-on, equity and paid time off side by side, every figure annualised so a stipend and a salary compare.",
            ),
        ),
        (
            "/rmhladder/insights",
            t.s("landing.tool.insights.name", "Insights"),
            t.s(
                "landing.tool.insights.line",
                "Your funnel, weeks to a first response, what works by programme and source, and which applications went quiet.",
            ),
        ),
    ];
    view! {
        <div class="lxp-board">
            <div class="lxb-hall" data-ground="board">
                <section class="lxb-head" aria-labelledby="lxb-title">
                    <div class="lxb-head__copy">
                        <p class="lxb-label">
                            {t.s("board.kicker", "Verified early-career roles · United States")}
                        </p>
                        <h1 id="lxb-title" class="lxb-title">{t.s("landing.title", "Every rung, verified.")}</h1>
                        <p class="lxb-lede">
                            {t
                                .s(
                                    "landing.lede",
                                    "RMH Ladder reads internship, new-grad and early-career postings straight from company hiring systems twice a day, checks each one against its live page, and ranks what survives for you. No reposts, no expired ghosts, no senior roles dressed as entry level.",
                                )}
                        </p>
                        <div class="lxb-actions">
                            <Link to="/rmhladder/jobs" class="lxb-btn" {..} data-primary="">
                                {t.s("cta.browse", "Browse verified jobs")}
                            </Link>
                            <a href="/rmhladder/how-it-works" class="lxb-btn">
                                {t.s("cta.how", "How the ladder is built")}
                            </a>
                        </div>
                    </div>
                    <aside
                        class="lxb-head__run"
                        aria-label=t.s("board.runLabel", "The next run and today’s counts")
                    >
                        <p class="lxb-label">{t.s("board.next.label", "Next run in · hours : minutes")}</p>
                        <p
                            class="lxb-next"
                            data-next=t.s("board.next.sr", "Next run at 11:00 or 23:00 UTC")
                        >
                            <span class="lxb-next__tiles" dir="ltr" aria-hidden="true">
                                {"--:--"
                                    .chars()
                                    .map(|c| {
                                        let class = if c == ':' { "lxb-colon" } else { "lxb-fl lxb-fl--xl" };
                                        view! { <span class=class>{c.to_string()}</span> }
                                    })
                                    .collect_view()}
                            </span>
                            <span class="sr-only">{t.s("board.next.sr", "Next run at 11:00 or 23:00 UTC")}</span>
                        </p>
                        <p class="lxb-fine">{t.s("board.next.at", "Runs at 11:00 and 23:00 UTC")}</p>
                        <dl class="lxb-counts">
                            {counts
                                .into_iter()
                                .map(|(label, value, review)| {
                                    view! {
                                        <div class="lxb-counts__item">
                                            <dt>
                                                {if review {
                                                    view! {
                                                        <a href="/rmhladder/review" class="lxb-link-inline">{label}</a>
                                                    }
                                                        .into_any()
                                                } else {
                                                    label.into_any()
                                                }}
                                            </dt>
                                            <dd>
                                                {big_count(value)}
                                                <span class="sr-only">{value}</span>
                                            </dd>
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </dl>
                        <p class="lxb-fine lxb-fine--run">{run_line}</p>
                    </aside>
                </section>
                <section class="lxb-boardwrap" aria-label=t.s("board.label", "The board")>
                    {board(data.as_ref())}
                </section>
            </div>
            <div class="lxb-paper" data-ground="paper">
                <section class="lxb-band lxb-method" aria-labelledby="lxb-method-title">
                    <h2 id="lxb-method-title" class="lxb-label lxb-band__label">
                        {t.s("board.method.title", "How a row gets on the board")}
                    </h2>
                    <ol class="lxb-steps">
                        {method
                            .into_iter()
                            .enumerate()
                            .map(|(i, (to, name, line))| {
                                view! {
                                    <li class="lxb-step">
                                        <a href=format!("/rmhladder/{to}") class="lxb-step__link">
                                            {step_body(i + 1, name, line)}
                                        </a>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ol>
                </section>
                <section class="lxb-band lxb-figures" aria-labelledby="lxb-figures-title">
                    <h2 id="lxb-figures-title" class="lxb-label lxb-band__label">
                        {t.s("landing.figures.title", "Three numbers hold it up")}
                    </h2>
                    <ul class="lxb-fig">
                        {figures
                            .into_iter()
                            .map(|(figure, label, line)| {
                                view! {
                                    <li>
                                        <p class="lxb-fig__num">{figure}</p>
                                        <p class="lxb-fig__label">{label}</p>
                                        <p class="lxb-fig__line">{line}</p>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                    <p class="lxb-more">
                        <a href="/rmhladder/how-it-works" class="lxb-link-inline">
                            {t.s("landing.figures.more", "Read every rule the pipeline applies")}
                        </a>
                    </p>
                </section>
                <section class="lxb-band lxb-desk" aria-labelledby="lxb-desk-title">
                    <h2 id="lxb-desk-title" class="lxb-label lxb-band__label">
                        {t.s("landing.tools.title", "What you climb with")}
                    </h2>
                    <p class="lxb-desk__lede">
                        {t
                            .s(
                                "landing.tools.line",
                                "The board is public. The desk is yours once you sign in, and only you can see it.",
                            )}
                    </p>
                    <ol class="lxb-tools">
                        {tools
                            .into_iter()
                            .enumerate()
                            .map(|(i, (to, name, line))| {
                                view! {
                                    <li>
                                        <a href=to class="lxb-tool">
                                            <span class="lxb-tool__n" aria-hidden="true">{format!("{:02}", i + 1)}</span>
                                            <span class="lxb-tool__name">{name}</span>
                                            <span class="lxb-tool__line">{line}</span>
                                            <span class="lxb-tool__go" aria-hidden="true">"→"</span>
                                        </a>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ol>
                </section>
            </div>
        </div>
    }
    .into_any()
}

mod faq;
mod how;
mod rungs;

use faq::faq;
use how::how;
use rungs::rungs;

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn tiles_are_cut_and_padded_as_flap_tsx_does() {
        let rows = |text: &str, width, lines| {
            fit(text, width, lines).into_iter().map(|r| r.into_iter().collect::<String>()).collect::<Vec<_>>()
        };
        assert_eq!(rows("data  analyst intern", 12, 2), ["DATA ANALYST", "INTERN      "]);
        assert_eq!(rows("data analyst intern", 8, 1), ["DATA…   "]);
        assert_eq!(rows("", 3, 1), ["   "]);
    }
}
