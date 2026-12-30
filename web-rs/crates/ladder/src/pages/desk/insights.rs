//! /rmhladder/insights: the member's search as numbers. Another range or quiet window is this page at
//! `?range=&quiet=`, which the browser asks for and takes the numbers from; the address bar does not change.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::Address;
use site_ui::calc::html::esc;
use site_ui::dates::{Day, Moment};
use site_ui::i18n::use_t;
use site_ui::pages::{Answers, Drawn, Page, drawn};

use super::{answer, head, kit, money};

/// `MIN_APPLICATIONS`, `MIN_GROUP_SIZE` and `RESPONSE_BUCKETS` of `lib/rmhladder/insights.ts`.
const MIN_APPLICATIONS: i64 = 3;
const MIN_GROUP_SIZE: i64 = 5;
const RESPONSE_BUCKETS: usize = 6;
const RANGES: [&str; 3] = ["90d", "1y", "all"];
const QUIET: [&str; 3] = ["14", "21", "30"];

pub const PAGE: Page = Page {
    path: "/rmhladder/insights",
    route: "/rmhladder/insights",
    title: "Insights | RMH Ladder | RMH Studios",
    script: true,
    bare: true,
    parts: &["ladder_desk"],
    member_asks: Some(|address| {
        let (range, quiet) = chosen(address);
        vec![format!("/api/rmhladder/insights?range={range}&quietDays={quiet}")]
    }),
    draw,
    ..site_ui::pages::PAGE
};

fn chosen(address: &Address) -> (&'static str, &'static str) {
    let pick = |name: &str, choices: [&'static str; 3], otherwise| {
        choices.into_iter().find(|c| address.query(name) == Some(c)).unwrap_or(otherwise)
    };
    (pick("range", RANGES, "90d"), pick("quiet", QUIET, "21"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Read {
    applications: i64,
    funnel: Vec<Step>,
    response: Response,
    weeks: Vec<Week>,
    breakdowns: Vec<Breakdown>,
    quiet: Vec<Quiet>,
    outcomes: Outcomes,
}

#[derive(Deserialize)]
struct Step {
    id: String,
    count: i64,
    conversion: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    count: i64,
    median_days: Option<f64>,
    p75_days: Option<f64>,
    buckets: Vec<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Week {
    week_start: String,
    applications: i64,
    responses: i64,
}

#[derive(Deserialize)]
struct Breakdown {
    dimension: String,
    groups: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    value: String,
    applications: i64,
    response_rate: Option<f64>,
    interview_rate: Option<f64>,
    offer_rate: Option<f64>,
    suppressed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quiet {
    application_id: String,
    job_id: String,
    company: String,
    title: String,
    applied_date: Option<String>,
    follow_up_date: Option<String>,
    days_quiet: i64,
}

#[derive(Deserialize)]
struct Outcomes {
    offers: i64,
    accepted: i64,
    declined: i64,
    withdrawn: i64,
    rejected: i64,
}

fn counted(n: i64) -> usize {
    usize::try_from(n).unwrap_or(0)
}

fn number(n: i64) -> AnyView {
    view! { <span inner_html=money::whole(n)></span> }.into_any()
}

fn tabs(range: &str) -> AnyView {
    let words = use_t("ladder-insights");
    let labels = [words.s("range.90d", "90 days"), words.s("range.1y", "1 year"), words.s("range.all", "All time")];
    view! {
        <div role="tablist" aria-label=words.s("range.label", "Time range") class="lx-tabs">
            {RANGES
                .iter()
                .zip(labels)
                .map(|(id, label)| {
                    let on = *id == range;
                    view! {
                        <button
                            type="button"
                            role="tab"
                            id=format!("insights-range-{id}")
                            aria-selected=if on { "true" } else { "false" }
                            tabindex=if on { "0" } else { "-1" }
                            class=if on { "lx-tabs__tab is-active" } else { "lx-tabs__tab" }
                            data-lx-range=*id
                        >
                            <span>{label}</span>
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
    .into_any()
}

fn header(range: &str) -> AnyView {
    let words = use_t("ladder-insights");
    view! {
        <div class="flex flex-wrap items-center justify-between gap-3">
            <p class="t-body max-w-prose text-site-text-muted">
                {words.s("page.intro", "Your search as numbers, from the status changes you have recorded on the pipeline.")}
            </p>
            {tabs(range)}
        </div>
    }
    .into_any()
}

/// `BarChart`: hatched columns, with a table for those who do not see them. No value here is negative.
fn bars(bars: Vec<(String, i64)>, label: &'static str, summary: &'static str, columns: [&'static str; 2]) -> AnyView {
    let max = bars.iter().map(|(_, v)| *v).max().unwrap_or(0).max(0);
    let span = if max == 0 { 1.0 } else { max as f64 };
    let zero = max as f64 / span * 100.0;
    let ends = bars.first().zip(bars.last()).map(|(a, b)| (a.0.clone(), b.0.clone()));
    view! {
        <figure class="lx-bars">
            <figcaption class="sr-only">{summary}</figcaption>
            <div aria-hidden="true" class="lx-bars__plot">
                {bars
                    .iter()
                    .map(|(_, value)| {
                        let style = format!(
                            "height:{}%;min-height:{};bottom:{}%",
                            *value as f64 / span * 100.0,
                            if *value == 0 { "0" } else { "2px" },
                            100.0 - zero,
                        );
                        view! {
                            <div class="lx-bars__slot">
                                <div class="lx-bars__bar" data-sign="pos" style=style></div>
                            </div>
                        }
                    })
                    .collect_view()}
                <div class="lx-bars__zero" style=format!("top:{zero}%")></div>
            </div>
            {ends
                .map(|(first, last)| {
                    view! {
                        <div aria-hidden="true" class="lx-bars__ends">
                            <span>{first}</span>
                            <span>{last}</span>
                        </div>
                    }
                })}
            <div class="sr-only">
                <table>
                    <caption>{label}</caption>
                    <thead>
                        <tr>
                            <th scope="col">{columns[0]}</th>
                            <th scope="col">{columns[1]}</th>
                        </tr>
                    </thead>
                    <tbody>
                        {bars
                            .iter()
                            .map(|(label, value)| {
                                view! {
                                    <tr>
                                        <th scope="row">{label.clone()}</th>
                                        <td>{number(*value)}</td>
                                    </tr>
                                }
                            })
                            .collect_view()}
                    </tbody>
                </table>
            </div>
        </figure>
    }
    .into_any()
}

fn days(n: f64) -> AnyView {
    let words = use_t("ladder-insights");
    // A fraction takes the plural of a number that is not one.
    let count = if n.fract() == 0.0 { n as usize } else { 2 };
    let text = words.count("response.days", "{{n}} day", "{{n}} days", count).replace("{{n}}", &money::decimal(n));
    view! { <dd class="t-title m-0" inner_html=text></dd> }.into_any()
}

fn funnel(read: &Read) -> AnyView {
    let words = use_t("ladder-insights");
    let name = |id: &str| match id {
        "applied" => words.s("funnel.applied", "Applied"),
        "responded" => words.s("funnel.responded", "Responded"),
        "interviewing" => words.s("funnel.interviewing", "Interviewing"),
        "final_round" => words.s("funnel.finalRound", "Final round"),
        _ => words.s("funnel.offer", "Offer"),
    };
    view! {
        <section aria-labelledby="insights-funnel" class="space-y-2">
            <h2 id="insights-funnel" class="t-heading">
                {words.s("funnel.title", "Funnel")}
            </h2>
            <ol>
                {read
                    .funnel
                    .iter()
                    .map(|step| {
                        let line = match step.conversion {
                            None => words.s("funnel.start", "Every application you sent").to_owned(),
                            Some(share) => {
                                words
                                    .with(
                                        "funnel.conversion",
                                        "{{share}} of the step before",
                                        &[("share", &money::percent(share))],
                                    )
                                    .into_owned()
                            }
                        };
                        view! {
                            <li class="flex flex-wrap items-baseline justify-between gap-x-4 border-b border-site-border py-3">
                                <span class="t-body">
                                    {name(&step.id)}
                                    <span class="t-meta block" inner_html=line></span>
                                </span>
                                <span class="t-heading">{number(step.count)}</span>
                            </li>
                        }
                    })
                    .collect_view()}
            </ol>
            <p class="t-meta">
                {words
                    .s(
                        "funnel.note",
                        "A step counts if the application ever reached it, so a rejection after an interview still counts as an interview.",
                    )}
            </p>
        </section>
    }
    .into_any()
}

fn response(read: &Read) -> AnyView {
    let words = use_t("ladder-insights");
    let response = &read.response;
    let body = if response.count == 0 {
        view! {
            <p class="t-body text-site-text-muted">
                {words.s("response.none", "No application in this range has a response yet.")}
            </p>
        }
        .into_any()
    } else {
        let buckets = response
            .buckets
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let n = index + 1;
                let label = if index == RESPONSE_BUCKETS - 1 {
                    words.with("response.bucketLast", "Week {{n}} or later", &[("n", &n)])
                } else {
                    words.with("response.bucket", "Week {{n}}", &[("n", &n)])
                };
                (label.into_owned(), *value)
            })
            .collect();
        view! {
            <dl class="grid grid-cols-2 gap-4 sm:max-w-md">
                <div>
                    <dt class="t-label">{words.s("response.median", "Median")}</dt>
                    {days(response.median_days.unwrap_or(0.0))}
                </div>
                <div>
                    <dt class="t-label">{words.s("response.p75", "75th percentile")}</dt>
                    {days(response.p75_days.unwrap_or(0.0))}
                </div>
            </dl>
            {bars(
                buckets,
                words.s("response.chartLabel", "Responses by weeks waited"),
                words.s("response.chartSummary", "How many applications first heard back after each number of weeks."),
                [words.s("response.chartWeeks", "Weeks waited"), words.s("response.chartCount", "Applications")],
            )}
        }
        .into_any()
    };
    view! {
        <section aria-labelledby="insights-response" class="space-y-3">
            <h2 id="insights-response" class="t-heading">
                {words.s("response.title", "Time to first response")}
            </h2>
            {body}
        </section>
    }
    .into_any()
}

fn weeks(read: &Read) -> AnyView {
    let words = use_t("ladder-insights");
    let label = |start: &str| {
        Moment::read(&format!("{start}T00:00:00Z")).map_or_else(|| start.to_owned(), |m| m.day(Day::Short))
    };
    let body = if read.weeks.is_empty() {
        view! { <p class="t-body text-site-text-muted">{words.s("weeks.none", "Nothing to chart in this range.")}</p> }
            .into_any()
    } else {
        let week = words.s("chart.week", "Week starting");
        let sent = words.s("weeks.applications", "Applications sent");
        let heard = words.s("weeks.responses", "First responses");
        view! {
            <div>
                <h3 class="t-label mb-1">{sent}</h3>
                {bars(
                    read.weeks.iter().map(|w| (label(&w.week_start), w.applications)).collect(),
                    words.s("weeks.applicationsLabel", "Applications sent per week"),
                    words.s("weeks.applicationsSummary", "Applications sent in each week of the range."),
                    [week, sent],
                )}
            </div>
            <div>
                <h3 class="t-label mb-1">{heard}</h3>
                {bars(
                    read.weeks.iter().map(|w| (label(&w.week_start), w.responses)).collect(),
                    words.s("weeks.responsesLabel", "First responses per week"),
                    words.s("weeks.responsesSummary", "Applications that first heard back in each week of the range."),
                    [week, heard],
                )}
            </div>
        }
        .into_any()
    };
    view! {
        <section aria-labelledby="insights-weeks" class="space-y-4">
            <h2 id="insights-weeks" class="t-heading">
                {words.s("weeks.title", "Per week")}
            </h2>
            {body}
        </section>
    }
    .into_any()
}

fn breakdowns(read: &Read) -> AnyView {
    let words = use_t("ladder-insights");
    let rate = |share: Option<f64>| view! { <span inner_html=money::percent(share.unwrap_or(0.0))></span> };
    let body = if read.breakdowns.is_empty() {
        view! {
            <p class="t-body text-site-text-muted">
                {words.s("breakdown.none", "There is nothing to compare yet: the applications share one value.")}
            </p>
        }
        .into_any()
    } else {
        read.breakdowns
            .iter()
            .map(|breakdown| {
                let name = match breakdown.dimension.as_str() {
                    "referral" => words.s("breakdown.referral", "Referral"),
                    "source" => words.s("breakdown.source", "Where the job was posted"),
                    _ => words.s("breakdown.program", "Program type"),
                };
                view! {
                    <div class="overflow-x-auto">
                        <table class="w-full min-w-max border-collapse text-start">
                            <caption class="t-label pb-2 text-start">{name}</caption>
                            <thead>
                                <tr class="border-b border-site-border">
                                    <th scope="col" class="t-label py-2 pr-4">{words.s("breakdown.group", "Group")}</th>
                                    <th scope="col" class="t-label py-2 pr-4">
                                        {words.s("breakdown.applications", "Applications")}
                                    </th>
                                    <th scope="col" class="t-label py-2 pr-4">
                                        {words.s("breakdown.response", "Response rate")}
                                    </th>
                                    <th scope="col" class="t-label py-2 pr-4">
                                        {words.s("breakdown.interview", "Interview rate")}
                                    </th>
                                    <th scope="col" class="t-label py-2">{words.s("breakdown.offer", "Offer rate")}</th>
                                </tr>
                            </thead>
                            <tbody>
                                {breakdown
                                    .groups
                                    .iter()
                                    .map(|group| {
                                        let value = match group.value.as_str() {
                                            "referral" => {
                                                words.s("breakdown.withReferral", "With a referral").to_owned()
                                            }
                                            "no_referral" => {
                                                words.s("breakdown.withoutReferral", "Without a referral").to_owned()
                                            }
                                            other => other.to_owned(),
                                        };
                                        let rates = if group.suppressed {
                                            view! {
                                                <td colspan="3" class="t-meta py-3">
                                                    {words
                                                        .with(
                                                            "breakdown.tooFew",
                                                            "Too few to compare (under {{min}} applications)",
                                                            &[("min", &MIN_GROUP_SIZE)],
                                                        )
                                                        .into_owned()}
                                                </td>
                                            }
                                                .into_any()
                                        } else {
                                            view! {
                                                <td class="t-body py-3 pr-4">{rate(group.response_rate)}</td>
                                                <td class="t-body py-3 pr-4">{rate(group.interview_rate)}</td>
                                                <td class="t-body py-3">{rate(group.offer_rate)}</td>
                                            }
                                                .into_any()
                                        };
                                        view! {
                                            <tr class="border-b border-site-border">
                                                <th scope="row" class="t-body py-3 pr-4 font-normal">{value}</th>
                                                <td class="t-body py-3 pr-4">{number(group.applications)}</td>
                                                {rates}
                                            </tr>
                                        }
                                    })
                                    .collect_view()}
                            </tbody>
                        </table>
                    </div>
                }
            })
            .collect_view()
            .into_any()
    };
    view! {
        <section aria-labelledby="insights-breakdown" class="space-y-4">
            <h2 id="insights-breakdown" class="t-heading">
                {words.s("breakdown.title", "What works")}
            </h2>
            {body}
        </section>
    }
    .into_any()
}

fn small(label: &'static str, act: &'static str, expanded: Option<&'static str>) -> AnyView {
    view! {
        <button
            type="button"
            data-slot="lx-button"
            data-variant="default"
            data-size="sm"
            class="lx-btn"
            aria-expanded=expanded
            data-lx-act=act
        >
            {label}
        </button>
    }
    .into_any()
}

fn quiet_row(item: &Quiet) -> AnyView {
    let words = use_t("ladder-insights");
    let mut line = esc(&item.company).to_string();
    let mut add = |part: std::borrow::Cow<'static, str>| {
        line += " · ";
        line += &part;
    };
    if let Some(date) = item.applied_date.as_deref().filter(|d| !d.is_empty()) {
        add(words.with("quiet.applied", "applied {{date}}", &[("date", &esc(date))]));
    }
    add(words.count("quiet.quietFor", "{{count}} day quiet", "{{count}} days quiet", counted(item.days_quiet)));
    let follow = item.follow_up_date.clone().unwrap_or_default();
    if !follow.is_empty() {
        add(words.with("quiet.followUp", "follow-up {{date}}", &[("date", &esc(&follow))]));
    }
    view! {
        <li class="border-b border-site-border py-3" data-job=item.job_id.clone() data-row=item.application_id.clone()>
            <div class="flex flex-wrap items-center justify-between gap-3">
                <span class="t-body">
                    {item.title.clone()}
                    <span class="t-meta block" inner_html=line></span>
                </span>
                <span class="flex flex-wrap gap-2">
                    {small(words.s("quiet.setFollowUp", "Set follow-up"), "quiet-edit", Some("false"))}
                    {small(words.s("quiet.markRejected", "Mark rejected"), "quiet-reject", None)}
                </span>
            </div>
            <form class="mt-3 flex flex-wrap items-center gap-2" data-lx-form="quiet" hidden=true>
                <input
                    data-slot="lx-input"
                    class="lx-field w-auto"
                    type="date"
                    name="day"
                    required=true
                    aria-label=words.s("quiet.followUpDate", "Follow-up date")
                    value=follow
                />
                <button
                    type="submit"
                    data-slot="lx-button"
                    data-variant="default"
                    data-size="sm"
                    class="lx-btn"
                    disabled=item.follow_up_date.is_none()
                >
                    {words.s("quiet.save", "Save")}
                </button>
            </form>
        </li>
    }
    .into_any()
}

fn quiet(read: &Read, window: &str) -> AnyView {
    let words = use_t("ladder-insights");
    let choices = QUIET
        .iter()
        .map(|choice| {
            let n: usize = choice.parse().unwrap_or(0);
            let label = words
                .count("quiet.choice", "{{n}} day without news", "{{n}} days without news", n)
                .replace("{{n}}", choice);
            ((*choice).to_owned(), label)
        })
        .collect();
    view! {
        <section aria-labelledby="insights-quiet" class="space-y-2">
            <div class="flex flex-wrap items-center justify-between gap-3">
                <h2 id="insights-quiet" class="t-heading">
                    {words.s("quiet.title", "Quiet applications")}
                </h2>
                {kit::select(
                    "insights-quiet-days",
                    "sm",
                    Some(words.s("quiet.window", "Quiet after").to_owned()),
                    "quiet",
                    choices,
                    window,
                )}
            </div>
            {if read.quiet.is_empty() {
                view! {
                    <p class="t-body text-site-text-muted">{words.s("quiet.none", "No application has gone quiet.")}</p>
                }
                    .into_any()
            } else {
                view! { <ul>{read.quiet.iter().map(quiet_row).collect_view()}</ul> }.into_any()
            }}
        </section>
    }
    .into_any()
}

fn outcomes(read: &Read) -> AnyView {
    let words = use_t("ladder-insights");
    let outcomes = &read.outcomes;
    let rows = [
        (words.s("outcomes.offers", "Offers received"), outcomes.offers),
        (words.s("outcomes.accepted", "Offers accepted"), outcomes.accepted),
        (words.s("outcomes.declined", "Offers declined"), outcomes.declined),
        (words.s("outcomes.withdrawn", "Withdrawn"), outcomes.withdrawn),
        (words.s("outcomes.rejected", "Rejected"), outcomes.rejected),
    ];
    view! {
        <section aria-labelledby="insights-outcomes" class="space-y-2">
            <h2 id="insights-outcomes" class="t-heading">
                {words.s("outcomes.title", "Outcomes")}
            </h2>
            <dl>
                {rows
                    .into_iter()
                    .map(|(label, n)| {
                        view! {
                            <div class="flex items-baseline justify-between gap-4 border-b border-site-border py-3">
                                <dt class="t-body">{label}</dt>
                                <dd class="t-heading m-0">{number(n)}</dd>
                            </div>
                        }
                    })
                    .collect_view()}
            </dl>
        </section>
    }
    .into_any()
}

fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let read: Read = answer(answers)?;
    let words = use_t("ladder-insights");
    let (range, window) = chosen(address);
    let view = if read.applications < MIN_APPLICATIONS {
        let n = read.applications.to_string();
        let hint = words
            .count(
                "empty.hint",
                "Insights start at {{min}} applications. You have {{n}} in this range. Try a longer range or mark more applications as applied on the pipeline.",
                "Insights start at {{min}} applications. You have {{n}} in this range. Try a longer range or mark more applications as applied on the pipeline.",
                counted(read.applications),
            )
            .replace("{{n}}", &n)
            .replace("{{min}}", &MIN_APPLICATIONS.to_string());
        view! {
            <div class="space-y-6">
                {header(range)}
                {kit::empty_state(words.s("empty.title", "Not enough applications yet").to_owned(), hint, None)}
            </div>
        }
        .into_any()
    } else {
        view! {
            <div class="space-y-10">
                {header(range)}
                {funnel(&read)}
                {response(&read)}
                {weeks(&read)}
                {breakdowns(&read)}
                {quiet(&read, window)}
                {outcomes(&read)}
            </div>
        }
        .into_any()
    };
    let retry = view! {
        <button type="button" data-slot="lx-button" data-variant="default" data-size="default" class="lx-btn" data-lx-act="retry">
            {words.s("page.retry", "Try again")}
        </button>
    }
    .into_any();
    let body = view! {
        <div
            data-lx-desk="insights"
            data-say-rejected=words.s("quiet.rejectedDone", "Marked as rejected")
            data-say-follow=words.s("quiet.followUpDone", "Follow-up date saved")
            data-say-failed=words.s("quiet.failed", "That did not save. Try again.")
        >
            <div data-lx-swap="insights">
                {view}
            </div>
            <template data-lx-failed="">
                {kit::empty_state(
                    words.s("page.error", "Insights did not load").to_owned(),
                    words.s("page.errorHint", "Check your connection and try again.").to_owned(),
                    Some(retry),
                )}
            </template>
        </div>
    }
    .into_any();
    Some(drawn(crate::pages::shell::frame(body))?.with_head(head("Insights | RMH Ladder", PAGE.path)))
}
