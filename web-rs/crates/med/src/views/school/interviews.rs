//! The Interviews tab (`InterviewsTab.tsx`): Overview, Questions, Format and feedback, and Practice (`?itab=`). Also the
//! school's detail as these tabs read it.

mod flows;
mod release;
mod timeline;

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::address::Address;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use super::data;
use super::facts::fmt;
use crate::app::use_med;
use crate::query::use_query;
use crate::shell::use_source;
use crate::ui::controls::MedSearch;
use crate::ui::practice::{OptionGroup, PracticePanel, PracticeQuestion};
use crate::ui::{MedEmpty, labels};

/// Whether this tab is drawn yet: until then its address is React's.
pub const READY: bool = true;

const SUB_TABS: [&str; 4] = ["overview", "questions", "format", "practice"];
/// The order a school's primary source is chosen in (`PRIMARY_ORDER`).
const PRIMARY_ORDER: [&str; 5] = ["CYCLETRACK", "ADMIT", "SDN", "RMH", "MDAPPLICANTS"];

/* ------------------------- what is asked ------------------------- */

pub fn detail_path(slug: &str) -> String {
    data::detail_path(slug)
}

/// The address's `?program=`: `ALL` where it is silent or says something else.
pub fn program_of(address: &Address) -> &'static str {
    match address.query("program").map(str::to_ascii_uppercase).as_deref() {
        Some("REG") => "REG",
        Some("PHD") => "PHD",
        _ => "ALL",
    }
}

/// The program in effect, as the school page reads it: the address's, else the member's preference through the school's
/// own degree. With it, whether a preference would override the default (`program_set` writes `ALL` then).
pub fn program_now(degree: Signal<Option<String>>) -> (Signal<&'static str>, Callback<&'static str>) {
    let med = use_med();
    let signed_in = med.signed_in();
    let prefs = use_query::<super::Prefs>(move || signed_in.then(|| super::PREFS.to_owned()));
    let program = Memo::new(move |_| {
        med.address.with(|a| a.query("program").map(|_| program_of(a))).unwrap_or_else(|| {
            degree.get().zip(prefs.data.get()).map_or("ALL", |(degree, p)| p.programs().school_program(&degree))
        })
    });
    let set = Callback::new(move |next: &'static str| {
        let preferred = prefs.data.get_untracked().is_some_and(|p| !p.programs().is_all());
        med.set_query(&[("program", (next != "ALL" || preferred).then_some(next))], false);
    });
    (program.into(), set)
}

fn itab_of(address: &Address) -> &'static str {
    let asked = address.query("itab").unwrap_or_default();
    SUB_TABS.into_iter().find(|t| *t == asked).unwrap_or("overview")
}

/// Whether the address asks for Admit's figures first.
fn admit_in(address: &Address) -> bool {
    address.query("source").is_some_and(|s| s.eq_ignore_ascii_case("admit"))
}

fn activity_path(slug: &str, program: &str, admit: bool) -> String {
    data::activity_path(slug, program, None, admit.then_some("admit"))
}

/// What the tab asks of the API when the page is opened on it (`admit`: the reader's source is in the address).
pub fn asks(slug: &str, address: &Address) -> Vec<String> {
    if itab_of(address) != "overview" {
        return Vec::new();
    }
    let program = program_of(address);
    vec![
        activity_path(slug, program, admit_in(address)),
        timeline::path(slug, program),
        release::path(slug, program),
        flows::path(slug),
    ]
}

/* ------------------------- the school ------------------------- */

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct School {
    pub short_name: String,
    /// `MD` or `DO`.
    pub degree: String,
    pub website: Option<String>,
    pub admissions_url: Option<String>,
    pub mdphd_url: Option<String>,
    pub interview_format: Option<String>,
    pub interview_type: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub source: String,
    pub href: String,
    pub scope: String,
    pub cycle_year: Option<i32>,
}

#[derive(Clone, Debug, Deserialize)]
struct Accounted {
    of: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    source: String,
    program: Option<String>,
    cycle_year: i32,
    residence: String,
    all_cycles: bool,
    gpa_median: Option<f64>,
    gpa_low: Option<f64>,
    gpa_high: Option<f64>,
    mcat_median: Option<f64>,
    mcat_low: Option<f64>,
    mcat_high: Option<f64>,
    interview_to_acceptance_pct: Option<f64>,
    application_to_interview_pct: Option<f64>,
    application_count: Option<f64>,
    interview_count: Option<f64>,
    admitted_count: Option<f64>,
    research_hours: Option<f64>,
    clinical_hours: Option<f64>,
    non_clinical_hours: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
struct Split {
    #[serde(rename = "inState")]
    in_state: f64,
    #[serde(rename = "outOfState")]
    out_of_state: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    source: String,
    format: Option<String>,
    file_type: Option<String>,
    avg_difficulty: Option<f64>,
    avg_stress: Option<f64>,
    avg_impression: Option<f64>,
    interview_count: Option<f64>,
    interview_style: Option<String>,
    interview_length: Option<String>,
    split: Option<Split>,
    #[serde(default)]
    feedback_positive: Vec<String>,
    #[serde(default)]
    feedback_negative: Vec<String>,
    #[serde(default)]
    feedback_before: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Question {
    text: String,
    source: String,
    votes: Option<usize>,
    cycle_year: Option<i32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub school: School,
    pub cycle_year: i32,
    accounted: Option<Accounted>,
    #[serde(default)]
    pub links: Vec<Link>,
    #[serde(default)]
    stats: Vec<Stats>,
    #[serde(default)]
    profiles: Vec<Profile>,
    #[serde(default)]
    questions: Vec<Question>,
}

#[derive(Deserialize)]
struct ActivitySource {
    source: String,
    total: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ActivityType {
    event_type: String,
    primary: Option<String>,
    sources: Vec<ActivitySource>,
}

#[derive(Deserialize)]
struct Activity {
    types: Vec<ActivityType>,
}

/* ------------------------- the tab ------------------------- */

#[component]
pub fn InterviewsTab(#[prop(into)] slug: String) -> impl IntoView {
    let t = use_t("medschools");
    let med = use_med();
    let itab = Memo::new(move |_| med.address.with(itab_of));
    let detail = {
        let slug = slug.clone();
        use_query::<Detail>(move || Some(detail_path(&slug)))
    };
    let (program, _) = program_now(Signal::derive(move || detail.data.get().map(|d| d.school.degree.clone())));
    let options = SUB_TABS
        .iter()
        .map(|id| {
            let label = match *id {
                "overview" => t.s("interviews-tab-overview", "Overview"),
                "questions" => t.s("interviews-tab-questions", "Questions"),
                "format" => t.s("interviews-tab-format", "Format and feedback"),
                _ => t.s("interviews-tab-practice", "Practice"),
            };
            ((*id).to_owned(), label.to_owned())
        })
        .collect::<Vec<_>>();
    let slug = StoredValue::new(slug);
    view! {
        <div class="medapp-tab">
            <OptionGroup
                label=t.s("interviews-tabs-label", "Interview sections")
                value=Signal::derive(move || itab.get().to_owned())
                options=options
                on_change=Callback::new(move |next: String| {
                    let value = (next != "overview").then_some(next.as_str());
                    med.set_query(&[("itab", value)], false);
                })
            />
            {move || {
                let Some(detail) = detail.data.get() else {
                    return super::facts::placeholder(4).into_any();
                };
                let slug = slug.get_value();
                let body = match itab.get() {
                    "overview" => view! { <Overview slug=slug detail=detail.clone() program=program /> }.into_any(),
                    "questions" => questions(detail.clone()),
                    "practice" => practice(slug, &detail),
                    _ => format_and_feedback(&detail),
                };
                view! {
                    {body}
                    {source_links(&detail.links)}
                }
                    .into_any()
            }}
        </div>
    }
}

/// "Source: …" links to the school's page or thread on each source (`SourceLinks.tsx`).
pub fn source_links(links: &[Link]) -> Option<AnyView> {
    let t = use_t("medschools");
    (!links.is_empty()).then(|| {
        view! {
            <p class="medapp-sourcelinks">
                <span>{t.s("sources-label", "Sources")}</span>
                {links
                    .iter()
                    .map(|l| {
                        let name = labels::source(&l.source);
                        let (full, short) = match (l.scope.as_str(), l.cycle_year) {
                            ("summary", _) => (
                                t.s("source-line-summary", "Source: {{name}}, interview feedback").replace("{{name}}", name),
                                t.s("source-short-summary", "{{name}} feedback").replace("{{name}}", name),
                            ),
                            (_, Some(year)) => (
                                t.s("source-line-cycle", "Source: {{name}}, {{year}} cycle")
                                    .replace("{{name}}", name)
                                    .replace("{{year}}", &year.to_string()),
                                t.s("source-short-cycle", "{{name}} {{year}}")
                                    .replace("{{name}}", name)
                                    .replace("{{year}}", &year.to_string()),
                            ),
                            _ => (t.s("source-line", "Source: {{name}}").replace("{{name}}", name), name.to_owned()),
                        };
                        view! {
                            <a
                                href=l.href.clone()
                                target="_blank"
                                rel="noopener noreferrer"
                                class="medapp-sourcelink"
                                aria-label=full.clone()
                                title=full
                            >
                                {icon(Icon::BookOpen, "size-3.5")}
                                {short}
                            </a>
                        }
                    })
                    .collect_view()}
            </p>
        }
        .into_any()
    })
}

fn none_yet() -> AnyView {
    let title = use_t("medschools").s("interviews-empty", "No interview data has been collected for this school yet.");
    view! { <MedEmpty title=title /> }.into_any()
}

fn row_list(rows: Vec<(&'static str, String)>) -> Option<AnyView> {
    (!rows.is_empty()).then(|| {
        view! {
            <dl class="medapp-defs">
                {rows
                    .into_iter()
                    .map(|(label, value)| {
                        view! {
                            <div>
                                <dt>{label}</dt>
                                <dd>{value}</dd>
                            </div>
                        }
                    })
                    .collect_view()}
            </dl>
        }
        .into_any()
    })
}

/// The rows that have a value.
fn filled(rows: impl IntoIterator<Item = (&'static str, Option<String>)>) -> Vec<(&'static str, String)> {
    rows.into_iter().filter_map(|(label, value)| Some((label, value.filter(|v| !v.is_empty())?))).collect()
}

fn stat_rows(s: &Stats) -> Vec<(&'static str, String)> {
    let t = use_t("medschools");
    let n = |v: Option<f64>| v.map(fmt::number);
    // Admit publishes its rates as fractions.
    let rate = |v: Option<f64>| v.map(|v| fmt::percent(v, 1));
    let range = |mid: Option<f64>, low: Option<f64>, high: Option<f64>| {
        let mid = fmt::number(mid?);
        Some(match (low, high) {
            (Some(low), Some(high)) => t
                .s("school-range", "{{mid}} ({{lo}} to {{hi}})")
                .replace("{{mid}}", &mid)
                .replace("{{lo}}", &fmt::number(low))
                .replace("{{hi}}", &fmt::number(high)),
            _ => mid,
        })
    };
    filled([
        (t.s("school-stat-gpa", "GPA median"), range(s.gpa_median, s.gpa_low, s.gpa_high)),
        (t.s("school-stat-mcat", "MCAT median"), range(s.mcat_median, s.mcat_low, s.mcat_high)),
        (t.s("school-stat-applications", "Applications"), n(s.application_count)),
        (t.s("school-stat-interviews", "Interviews"), n(s.interview_count)),
        (t.s("school-stat-admitted", "Admitted"), n(s.admitted_count)),
        (t.s("school-stat-app-to-int", "Application to interview"), rate(s.application_to_interview_pct)),
        (t.s("school-stat-int-to-acc", "Interview to acceptance"), rate(s.interview_to_acceptance_pct)),
        (t.s("school-stat-research", "Research hours"), n(s.research_hours)),
        (t.s("school-stat-clinical", "Clinical hours"), n(s.clinical_hours)),
        (t.s("school-stat-nonclinical", "Non-clinical hours"), n(s.non_clinical_hours)),
    ])
}

fn stat_heading(s: &Stats, degree: &str) -> String {
    let t = use_t("medschools");
    let source = labels::source(&s.source);
    let base = if s.all_cycles {
        t.s("school-stats-all-cycles", "{{source}}, all reported cycles").replace("{{source}}", source)
    } else {
        t.s("school-stats-cycle", "{{source}}, {{year}} cycle")
            .replace("{{source}}", source)
            .replace("{{year}}", &s.cycle_year.to_string())
    };
    let extra = [
        s.program.as_deref().map(|p| labels::program(p, Some(degree))),
        match s.residence.as_str() {
            "IN_STATE" => Some(t.s("school-profile-in-state", "In-state")),
            "OUT_OF_STATE" => Some(t.s("school-profile-out-of-state", "Out-of-state")),
            _ => None,
        },
    ];
    extra.into_iter().flatten().fold(base, |all, x| format!("{all} · {x}"))
}

/// How full the bar is: 0 to 1, never past full.
fn fill_of(reported: f64, per_year: f64) -> f64 {
    if per_year > 0.0 { (reported / per_year).clamp(0.0, 1.0) } else { 0.0 }
}

/// What the Overview says of this school under one program filter.
struct Summary<'a> {
    stats: Vec<&'a Stats>,
    primary: Option<&'a str>,
    reported: f64,
    per_year: Option<f64>,
}

impl<'a> Summary<'a> {
    fn of(detail: &'a Detail, activity: Option<&'a Activity>, program: &str) -> Self {
        let stats = detail
            .stats
            .iter()
            .filter(|s| program == "ALL" || s.program.as_ref().is_none_or(|p| p == program))
            .collect();
        let interview = activity.and_then(|a| a.types.iter().find(|x| x.event_type == "INTERVIEW"));
        let primary = interview.and_then(|i| i.primary.as_deref());
        let recorded = interview
            .and_then(|i| i.sources.iter().find(|s| Some(s.source.as_str()) == primary))
            .map_or(0.0, |s| s.total);
        // With Admit's figures (and every program, its total is not split) the card says Admit's own total.
        let admit_total =
            detail.accounted.as_ref().filter(|_| primary == Some("ADMIT") && program == "ALL").map_or(0.0, |a| a.of);
        let per_year = detail
            .stats
            .iter()
            .find(|s| s.source == "ADMIT" && s.residence == "GLOBAL" && s.interview_count.is_some_and(|c| c > 0.0))
            .and_then(|s| s.interview_count);
        Self { stats, primary, reported: recorded.max(admit_total), per_year }
    }

    fn invites(&self) -> bool {
        self.reported > 0.0
    }

    fn empty(&self) -> bool {
        !self.invites() && self.per_year.is_none() && self.stats.iter().all(|s| stat_rows(s).is_empty())
    }
}

/// Reported invites this cycle against about as many interviews a year.
fn compare(summary: &Summary) -> Option<impl IntoView + use<>> {
    let t = use_t("medschools");
    let Summary { primary, reported, per_year, .. } = *summary;
    let invites = summary.invites();
    (invites || per_year.is_some()).then(|| {
        let heading = t
            .count(
                "interviews-reported-heading",
                "{{n}} reported interview invite this cycle",
                "{{n}} reported interview invites this cycle",
                reported as usize,
            )
            .replace("{{n}}", &fmt::number(reported));
        let source_line = primary.filter(|_| invites).map(|p| {
            let text = t.s("source-line", "Source: {{name}}").replace("{{name}}", labels::source(p));
            view! { <p class="medapp-meta">{text}</p> }
        });
        let bar = per_year.map(|per_year| {
            let width = (fill_of(reported, per_year) * 100.0).round();
            view! {
                <p class="medapp-text">
                    {t.s("interviews-per-year", "About {{m}} interviews a year").replace("{{m}}", &fmt::number(per_year))}
                </p>
                <div
                    role="progressbar"
                    aria-label=t.s("interviews-progress-label", "Reported invites against interviews a year")
                    aria-valuemin="0"
                    aria-valuemax=per_year.to_string()
                    aria-valuenow=reported.min(per_year).to_string()
                    class="medapp-bar-track"
                >
                    <span style=format!("inline-size:{width}%;background:var(--app-med-interview-text)")></span>
                </div>
                <p class="medapp-meta">
                    {t
                        .s(
                            "interviews-projected",
                            "Projected from the number of interviews reported over all cycles. Source: Admit.org",
                        )}
                </p>
            }
        });
        view! {
            <section aria-labelledby="medschools-int-compare" class="medapp-section medapp-section--panel">
                <h2 id="medschools-int-compare" class="medapp-h2">
                    {heading}
                </h2>
                {source_line}
                {bar}
            </section>
        }
    })
}

fn stat_cards(summary: &Summary, degree: &str) -> impl IntoView + use<> {
    PRIMARY_ORDER
        .iter()
        .flat_map(|src| summary.stats.iter().filter(move |s| s.source == *src))
        .filter_map(|s| {
            let list = row_list(stat_rows(s))?;
            Some(view! {
                <div class="medapp-section medapp-section--panel">
                    <h3 class="medapp-h3">{stat_heading(s, degree)}</h3>
                    {list}
                </div>
            })
        })
        .collect_view()
}

#[component]
fn Overview(slug: String, detail: std::sync::Arc<Detail>, program: Signal<&'static str>) -> impl IntoView {
    let source = use_source();
    let activity = {
        let slug = slug.clone();
        use_query::<Activity>(move || Some(activity_path(&slug, program.get(), source.param().is_some())))
    };
    let slug = StoredValue::new(slug);
    let detail = StoredValue::new(detail);
    // Whether there is anything to say, and whether there are invites: the sections that ask for themselves are made
    // once for these, so a new answer above does not ask them again.
    let shape = Memo::new(move |_| {
        let data = activity.data.get();
        let program = program.get();
        detail.with_value(|d| {
            let summary = Summary::of(d, data.as_deref(), program);
            (summary.empty(), summary.invites())
        })
    });
    let empty = Memo::new(move |_| shape.get().0);
    let invites = Memo::new(move |_| shape.get().1);
    move || {
        if empty.get() {
            return none_yet();
        }
        view! {
            <div class="medapp-tab">
                {move || {
                    let data = activity.data.get();
                    let program = program.get();
                    detail.with_value(|d| compare(&Summary::of(d, data.as_deref(), program)))
                }}
                {move || {
                    invites
                        .get()
                        .then(|| {
                            view! {
                                <timeline::InterviewTimeline
                                    slug=slug.get_value()
                                    cycle_year=detail.with_value(|d| d.cycle_year)
                                    program=program
                                />
                            }
                        })
                }}
                <release::ReleaseTimesSection slug=slug.get_value() program=program />
                <flows::FlowsSection slug=slug.get_value() />
                {move || {
                    let data = activity.data.get();
                    let program = program.get();
                    detail.with_value(|d| stat_cards(&Summary::of(d, data.as_deref(), program), &d.school.degree))
                }}
            </div>
        }
        .into_any()
    }
}

/// Practice over this school's stored questions.
fn practice(slug: String, detail: &Detail) -> AnyView {
    let t = use_t("medschools");
    let questions: Vec<PracticeQuestion> = detail
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| PracticeQuestion { key: format!("q-{i}"), text: q.text.clone() })
        .collect();
    let body = if questions.is_empty() {
        view! { <MedEmpty title=t.s("practice-school-empty", "No questions have been collected for this school yet.") /> }
            .into_any()
    } else {
        view! { <PracticePanel questions=Signal::stored(questions) slug=Some(slug) /> }.into_any()
    };
    view! {
        <div class="medapp-section">
            {body}
            <p class="medapp-meta">
                <a href="/med/practice" class="medapp-link">
                    {t.s("practice-general-link", "General questions for any school")}
                </a>
            </p>
        </div>
    }
    .into_any()
}

fn questions(detail: std::sync::Arc<Detail>) -> AnyView {
    let t = use_t("medschools");
    if detail.questions.is_empty() {
        return none_yet();
    }
    let text = RwSignal::new(String::new());
    let label = t.s("interviews-questions-search", "Search questions");
    view! {
        <div class="medapp-section">
            <MedSearch
                value=text
                on_change=Callback::new(move |v| text.set(v))
                label=label
                placeholder=label
                maxlength=80
            />
            {move || {
                let needle = text.get().trim().to_lowercase();
                let shown: Vec<&Question> = detail
                    .questions
                    .iter()
                    .filter(|q| needle.is_empty() || q.text.to_lowercase().contains(&needle))
                    .collect();
                if shown.is_empty() {
                    return view! {
                        <p class="medapp-meta">{t.s("interviews-questions-none", "No question matches.")}</p>
                    }
                        .into_any();
                }
                view! {
                    <ul class="medapp-list medapp-panel">
                        {shown
                            .into_iter()
                            .map(|q| {
                                let votes = q
                                    .votes
                                    .map(|n| {
                                        t.count("school-question-votes", "{{count}} vote", "{{count}} votes", n)
                                            .into_owned()
                                    });
                                let meta = [
                                    Some(labels::source(&q.source).to_owned()),
                                    q.cycle_year.map(|y| y.to_string()),
                                    votes,
                                ]
                                    .into_iter()
                                    .flatten()
                                    .collect::<Vec<_>>()
                                    .join(" · ");
                                view! {
                                    <li>
                                        <p class="medapp-text">{q.text.clone()}</p>
                                        <p class="medapp-meta">{meta}</p>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                    .into_any()
            }}
        </div>
    }
    .into_any()
}

fn profile_rows(p: &Profile) -> Vec<(&'static str, String)> {
    let t = use_t("medschools");
    let n = |v: Option<f64>| v.map(fmt::number);
    let mut rows = filled([
        (t.s("school-profile-format", "Format"), p.format.clone()),
        (t.s("school-profile-file", "Invitation"), p.file_type.clone()),
        (t.s("school-profile-style", "Style"), p.interview_style.clone()),
        (t.s("school-profile-length", "Length"), p.interview_length.clone()),
        (t.s("school-profile-difficulty", "Difficulty"), n(p.avg_difficulty)),
        (t.s("school-profile-stress", "Stress"), n(p.avg_stress)),
        (t.s("school-profile-impression", "Impression"), n(p.avg_impression)),
        (t.s("school-profile-count", "Interviews reported"), n(p.interview_count)),
    ]);
    if let Some(split) = &p.split {
        rows.push((t.s("school-profile-in-state", "In-state"), fmt::number(split.in_state)));
        rows.push((t.s("school-profile-out-of-state", "Out-of-state"), fmt::number(split.out_of_state)));
    }
    rows
}

fn format_and_feedback(detail: &Detail) -> AnyView {
    let t = use_t("medschools");
    let sources: Vec<&str> =
        PRIMARY_ORDER.into_iter().filter(|s| detail.profiles.iter().any(|p| p.source == *s)).collect();
    if sources.is_empty() {
        return none_yet();
    }
    view! {
        <div class="medapp-tab">
            {sources
                .into_iter()
                .map(|src| {
                    let id = format!("medschools-int-{src}");
                    let labelled = id.clone();
                    view! {
                        <section class="medapp-section medapp-section--panel" aria-labelledby=labelled>
                            <h2 id=id class="medapp-h2">
                                {labels::source(src)}
                            </h2>
                            {detail
                                .profiles
                                .iter()
                                .filter(|p| p.source == src)
                                .map(|p| {
                                    let quotes = [
                                        (t.s("school-feedback-before", "Before"), &p.feedback_before),
                                        (t.s("school-feedback-positive", "Positive"), &p.feedback_positive),
                                        (t.s("school-feedback-negative", "Negative"), &p.feedback_negative),
                                    ];
                                    view! {
                                        <div>
                                            {row_list(profile_rows(p))}
                                            {quotes
                                                .into_iter()
                                                .flat_map(|(kind, list)| list.iter().map(move |text| (kind, text.clone())))
                                                .map(|(kind, text)| {
                                                    view! {
                                                        <p class="medapp-text medapp-quote">
                                                            <span class="medapp-meta">{kind}</span>
                                                            "  "
                                                            {text}
                                                        </p>
                                                    }
                                                })
                                                .collect_view()}
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </section>
                    }
                })
                .collect_view()}
        </div>
    }
    .into_any()
}
