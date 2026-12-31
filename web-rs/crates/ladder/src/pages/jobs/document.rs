//! The job as a travel document (`JobDocument.tsx`; the pure half is `lib/rmhladder/job-document.ts`), with its
//! interview reports (`InterviewReports.tsx`).

use std::f64::consts::PI;

use icu_normalizer::DecomposingNormalizerBorrowed;
use leptos::prelude::*;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::address::segment;
use site_ui::dates::{Day, Moment};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Head, Image};

use super::{button_class, external, pay_badge, program_label};
use crate::pages::shell::{login_href, when};

const SITE: &str = "https://rmhstudios.com";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) job: Job,
    is_authenticated: bool,
    reports: Option<Reports>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Job {
    id: String,
    pub(super) owner_id: Option<String>,
    title: Option<String>,
    program_type: Option<String>,
    employment_type: Option<String>,
    remote_status: Option<String>,
    city: Option<String>,
    state: Option<String>,
    location_raw: Option<String>,
    description_summary: Option<String>,
    posting_date: Option<String>,
    application_deadline: Option<String>,
    original_posting_url: Option<String>,
    pay_min_annual: Option<f64>,
    pay_max_annual: Option<f64>,
    pay_period: Option<String>,
    pay_currency: Option<String>,
    user_action: Option<String>,
    application: Option<Application>,
    company: Option<super::Company>,
    #[serde(default)]
    verifications: Vec<super::Verification>,
}

#[derive(Deserialize)]
struct Application {
    status: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reports {
    reports: Vec<Report>,
    count: usize,
    avg_difficulty: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    role_title: String,
    rounds: u32,
    #[serde(default)]
    question_types: Vec<String>,
    outcome: String,
    difficulty: u32,
    body: Option<String>,
}

fn filled(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|t| !t.is_empty())
}

pub(super) fn head(job: &Job) -> Head {
    let title = job.title.as_deref().unwrap_or_default();
    let company = job.company.as_ref().and_then(|c| c.name.clone()).unwrap_or_else(|| "Company".to_owned());
    let description = filled(&job.description_summary)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{title} at {company}, verified by RMH Ladder."));
    let path = format!("/rmhladder/jobs/{}", job.id);
    let mut posting = json!({
        "@context": "https://schema.org",
        "@type": "JobPosting",
        "title": title,
        "description": description,
        "identifier": { "@type": "PropertyValue", "name": company, "value": job.id },
        "hiringOrganization": { "@type": "Organization", "name": company },
        "url": format!("{SITE}{path}"),
        "directApply": false,
    });
    let mut put = |name: &str, value: Value| posting[name] = value;
    if let Some(date) = filled(&job.posting_date) {
        put("datePosted", date.into());
    }
    if let Some(date) = filled(&job.application_deadline) {
        put("validThrough", date.into());
    }
    if let Some(kind) = filled(&job.employment_type) {
        put("employmentType", kind.to_uppercase().into());
    }
    let (city, region) = (filled(&job.city), filled(&job.state));
    if city.is_some() || region.is_some() {
        let mut address = json!({ "@type": "PostalAddress" });
        if let Some(city) = city {
            address["addressLocality"] = city.into();
        }
        if let Some(region) = region {
            address["addressRegion"] = region.into();
        }
        put("jobLocation", json!({ "@type": "Place", "address": address }));
    }
    if job.remote_status.as_deref() == Some("remote_us") {
        put("jobLocationType", "TELECOMMUTE".into());
        put("applicantLocationRequirements", json!({ "@type": "Country", "name": "United States" }));
    }
    if let Some((url, _)) = external(job.original_posting_url.as_deref()) {
        put("sameAs", url.into());
    }
    Head {
        title: format!("{title} | RMH Ladder"),
        image: Some(Image {
            url: format!("/api/og/job/{}?v=planet-1", segment(&job.id)),
            size: Some((1200, 630)),
            alt: Some(format!("{title} at {company}, on RMH Ladder.")),
        }),
        description,
        path,
        json_ld: vec![posting],
        ..Head::default()
    }
}

/// The clauses `computeVerification` writes, one per check, in the order they are stamped.
const CLAUSES: [(&str, &str); 7] = [
    ("sourced", "official .{1,40} API returned the posting|page returned HTTP"),
    ("title", "title matched"),
    ("company", "page contained company name"),
    ("location", "location confirmed US"),
    ("apply", "apply mechanism present"),
    ("requisition", "requisition ID present"),
    ("open", "no expired/closed language detected"),
];

fn says(evidence: &str, pattern: &str) -> bool {
    Regex::new(&format!("(?i){pattern}")).is_ok_and(|re| re.is_match(evidence))
}

fn entry_checks(evidence: &str) -> [bool; 7] {
    CLAUSES.map(|(_, pattern)| says(evidence, pattern))
}

/// The ICAO 9303 check digit of a field: character values weighted 7, 3, 1, summed, mod 10.
fn check_digit(field: &str) -> u32 {
    field
        .chars()
        .zip([7, 3, 1].into_iter().cycle())
        .map(|(c, weight)| c.to_digit(36).unwrap_or(0) * weight)
        .sum::<u32>()
        % 10
}

/// Capital A to Z and digits; anything else is the filler. Accents fold to their letter.
fn mrz_text(input: &str) -> String {
    let folded = DecomposingNormalizerBorrowed::new_nfd().normalize(input);
    let mut out = String::new();
    for c in folded.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).flat_map(char::to_uppercase) {
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('<') {
            out.push('<');
        }
    }
    out
}

fn pad(text: &str, length: usize) -> String {
    text.chars().chain(std::iter::repeat('<')).take(length).collect()
}

fn yymmdd(date: Option<Moment>) -> String {
    match date {
        Some(date) => {
            let iso = date.iso();
            [&iso[2..4], &iso[5..7], &iso[8..10]].concat()
        }
        None => "<<<<<<".to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn machine_zone(
    id: &str,
    company: &str,
    title: &str,
    class: char,
    posted: Option<Moment>,
    expires: Option<Moment>,
    confidence: f64,
    checks: &[bool; 7],
) -> (String, String) {
    let names = format!("{}<<{}", mrz_text(company).trim_matches('<'), mrz_text(title).trim_matches('<'));
    let first = format!("{class}<USA{}", pad(&names, 39));
    let number = pad(&mrz_text(id).replace('<', ""), 9);
    let born = yymmdd(posted);
    let expiry = yymmdd(expires);
    let flags: String = checks.iter().map(|c| if *c { '1' } else { '0' }).collect();
    let score = (confidence + 0.5).floor().clamp(0.0, 99.0) as u32;
    let optional = pad(&format!("{score:02}{flags}"), 14);
    let digits = [&number, &born, &expiry, &optional].map(|field| check_digit(field));
    let [n, b, e, o] = digits;
    let composite = check_digit(&format!("{number}{n}{born}{b}{expiry}{e}{optional}{o}"));
    (first, format!("{number}{n}USA{born}{b}<{expiry}{e}{optional}{o}{composite}"))
}

/// FNV-1a over the text's UTF-16 units.
fn hash32(text: &str) -> u32 {
    text.encode_utf16().fold(0x811c_9dc5, |h, unit| (h ^ u32::from(unit)).wrapping_mul(0x0100_0193))
}

fn class_letter(program: &str) -> char {
    match program {
        "internship" => 'I',
        "summer_analyst" => 'S',
        "summer_associate" => 'A',
        "analyst_program" => 'P',
        "rotational_program" => 'R',
        "new_grad" => 'G',
        "leadership_development" => 'L',
        "entry_level" => 'E',
        "mba" => 'M',
        _ => 'X',
    }
}

/// mulberry32.
fn seeded(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed;
    move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let mut t = a;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// The rosette behind the page: one closed curve, and how many turned copies of it.
fn guilloche(seed: u32) -> (String, u32) {
    let mut rand = seeded(seed);
    let n1 = 5.0 + (rand() * 5.0).floor();
    let n2 = 3.0 + (rand() * 4.0).floor();
    let a1 = 0.04 + rand() * 0.03;
    let a2 = 0.02 + rand() * 0.025;
    let phase = rand() * PI * 2.0;
    let mut d = String::new();
    for i in 0..=300 {
        let t = (f64::from(i) / 300.0) * PI * 2.0;
        let r = 250.0 * (0.62 + a1 * (n1 * t).sin() + a2 * (n2 * t + phase).sin());
        let mark = if i == 0 { 'M' } else { 'L' };
        d.push_str(&format!("{mark}{:.1} {:.1}", 300.0 + r * t.cos(), 300.0 + r * t.sin()));
    }
    d.push('Z');
    (d, 24 + (rand() * 12.0).floor() as u32)
}

/// Between -5 and 5 degrees, the job's own.
fn stamp_tilt(seed: u32, index: u64) -> f64 {
    let mut rand = seeded(seed ^ (index * 2_654_435_761) as u32);
    ((rand() * 10.0 - 5.0) * 10.0 + 0.5).floor() / 10.0
}

/// Each check keeps its own outline.
fn stamp_shape(id: &str) -> AnyView {
    let points = |p: &'static str| view! { <polygon points=p></polygon> }.into_any();
    match id {
        "sourced" => view! {
            <rect x="1" y="1" width="98" height="38"></rect>
            <rect x="4.5" y="4.5" width="91" height="31"></rect>
        }
        .into_any(),
        "title" => view! { <ellipse cx="50" cy="20" rx="49" ry="19"></ellipse> }.into_any(),
        "company" => points("8,1 92,1 99,20 92,39 8,39 1,20"),
        "location" => points("1,1 86,1 99,20 86,39 1,39"),
        "apply" => view! { <path d="M1 1H99V15a5 5 0 0 0 0 10V39H1V25a5 5 0 0 0 0-10Z"></path> }.into_any(),
        "requisition" => points("1,39 1,13 50,1 99,13 99,39"),
        _ => points("12,1 88,1 99,12 99,28 88,39 12,39 1,28 1,12"),
    }
}

fn check_label(id: &str, official: bool) -> &'static str {
    let t = use_t("c-rmhladder");
    match id {
        "sourced" if official => t.s("doc.check.feed", "Read from the company feed"),
        "sourced" => t.s("doc.check.page", "Read from the company page"),
        "title" => t.s("doc.check.title", "Title matched"),
        "company" => t.s("doc.check.company", "Company named"),
        "location" => t.s("doc.check.location", "Location in the US"),
        "apply" => t.s("doc.check.apply", "Way to apply"),
        "requisition" => t.s("doc.check.requisition", "Requisition number"),
        _ => t.s("doc.check.open", "Not marked closed"),
    }
}

fn field(label: &'static str, wide: bool, said: AnyView) -> impl IntoView {
    view! {
        <div class=if wide { "lxd-f lxd-f--wide" } else { "lxd-f" }>
            <dt class="lxd-f__k">{label}</dt>
            <dd class="lxd-f__v">{said}</dd>
        </div>
    }
}

pub(super) fn page(answer: Answer) -> AnyView {
    let t = use_t("c-rmhladder");
    let site = use_t("site");
    let Answer { job, is_authenticated: member, reports } = answer;
    let company = job
        .company
        .as_ref()
        .and_then(|c| c.name.clone())
        .unwrap_or_else(|| site.s("ladder.unknownCompany", "Unknown company").to_owned());
    let company_id = job.company.as_ref().and_then(|c| c.id.clone());
    let verification = job.verifications.first();
    let evidence = verification.and_then(|v| v.evidence.clone());
    let checked = verification.and_then(|v| v.checked_at.as_deref()).and_then(Moment::read);
    let confidence = verification.and_then(|v| v.confidence).unwrap_or(0.0);
    let probable = verification.and_then(|v| v.status.as_deref()) == Some("verified_probable");
    let applied =
        job.application.as_ref().and_then(|a| a.status.as_deref()).is_some_and(|s| !s.is_empty() && s != "not_applied");
    let apply = external(job.original_posting_url.as_deref());
    let place: Vec<&str> = [&job.city, &job.state].into_iter().filter_map(filled).collect();
    let place = if !place.is_empty() {
        place.join(", ")
    } else {
        filled(&job.location_raw).unwrap_or_else(|| site.s("ladder.locationMissing", "Location not listed")).to_owned()
    };
    let program = job.program_type.clone().unwrap_or_default();
    let title = job.title.clone().unwrap_or_default();
    let posted = job.posting_date.as_deref().and_then(Moment::read);
    let deadline = job.application_deadline.as_deref().and_then(Moment::read);
    let checks = entry_checks(evidence.as_deref().unwrap_or_default());
    let official = says(evidence.as_deref().unwrap_or_default(), CLAUSES[0].1.split('|').next().unwrap_or_default());
    let class = class_letter(&program);
    let seed = hash32(&job.id);
    let (rosette, copies) = guilloche(seed);
    let expires = deadline.or_else(|| checked.map(|c| Moment::from_ms(c.ms() + 30 * 86_400_000)));
    let zone = machine_zone(&job.id, &company, &title, class, posted, expires, confidence, &checks);
    let day =
        |date: Option<Moment>| date.map_or_else(|| t.s("doc.none", "Not stated").to_owned(), |d| d.day(Day::Medium));
    let pay = pay_badge(
        job.pay_min_annual,
        job.pay_max_annual,
        job.pay_currency.as_deref(),
        job.pay_period.as_deref(),
        job.employment_type.as_deref(),
        "lxd-pay",
    );
    let unpaid = pay.is_none().then(|| t.s("doc.none", "Not stated"));
    let actions = [
        ("saved", Icon::Bookmark, job.user_action.as_deref() == Some("saved"), site.s("ladder.save", "Save job")),
        (
            "applied",
            Icon::CheckCircle,
            applied,
            if applied { site.s("ladder.applied", "Applied") } else { site.s("ladder.markApplied", "Mark as applied") },
        ),
        ("ignored", Icon::EyeOff, job.user_action.as_deref() == Some("ignored"), site.s("ladder.ignore", "Ignore job")),
    ];
    let back = format!("/rmhladder/jobs/{}", segment(&job.id));
    view! {
        <div class="lxp-doc lx-neutral" data-ground="paper" data-doc=job.id.clone()>
            <div class="lxd-wrap">
                <nav class="lxd-back" aria-label=t.s("doc.backNav", "Back")>
                    <a href="/rmhladder/jobs" class="lxd-back__link">
                        {t.s("doc.backToJobs", "All verified jobs")}
                    </a>
                </nav>
                <article class="lxd-page" aria-labelledby="lxd-title">
                    <svg
                        class="lxd-guil"
                        viewBox="0 0 600 600"
                        aria-hidden="true"
                        focusable="false"
                        preserveAspectRatio="xMidYMid slice"
                    >
                        <defs>
                            <path id="lxd-rosette" d=rosette></path>
                        </defs>
                        {(0..copies)
                            .map(|i| {
                                let turn = f64::from(i * 360) / f64::from(copies) / 2.0;
                                view! {
                                    <use
                                        href="#lxd-rosette"
                                        class=(i % 2 == 1).then_some("lxd-guil__o")
                                        transform=format!("rotate({turn} 300 300)")
                                    ></use>
                                }
                            })
                            .collect_view()}
                    </svg>
                    <header class="lxd-head">
                        <p class="lxd-head__issuer">{t.s("doc.issuer", "RMH Ladder · Entry document")}</p>
                        <p class="lxd-head__class" aria-label=t.s("doc.classLabel", "Class")>{class.to_string()}</p>
                    </header>
                    <div class="lxd-bio">
                        <div class="lxd-id">
                            <p class="lxd-id__k">{t.s("doc.holder", "Company")}</p>
                            <p class="lxd-id__company" dir="auto">{company.clone()}</p>
                            <p class="lxd-id__k">{t.s("doc.role", "Role")}</p>
                            <h1 id="lxd-title" class="lxd-id__title" dir="auto">{title.clone()}</h1>
                        </div>
                        <dl class="lxd-fields">
                            {field(t.s("doc.type", "Type"), false, program_label(&program).into_any())}
                            {field(t.s("doc.place", "Place"), false, place.into_any())}
                            {field(t.s("doc.issued", "Posted"), false, day(posted).into_any())}
                            {field(t.s("doc.expires", "Closes"), false, day(deadline).into_any())}
                            {field(t.s("doc.pay", "Pay"), true, view! { {pay} {unpaid} }.into_any())}
                            {field(
                                t.s("doc.evidence", "Evidence"),
                                true,
                                view! {
                                    <span class="lxd-score">{(confidence + 0.5).floor() as i64}</span>
                                    <span class="lxd-score__of">" / 100 "</span>
                                    <span class="lxd-score__word">
                                        {if probable {
                                            t.s("jobs.ev.probable", "Probable")
                                        } else {
                                            t.s("jobs.ev.verified", "Verified")
                                        }}
                                    </span>
                                }
                                    .into_any(),
                            )}
                        </dl>
                    </div>
                    {verification
                        .is_some()
                        .then(|| {
                            view! {
                                <section class="lxd-visas" aria-labelledby="lxd-visas-h">
                                    <h2 id="lxd-visas-h" class="lxd-h">{t.s("doc.checks", "Entries")}</h2>
                                    <ul class="lxd-stamps">
                                        {CLAUSES
                                            .into_iter()
                                            .zip(checks)
                                            .enumerate()
                                            .map(|(i, ((id, _), present))| {
                                                view! {
                                                    <li
                                                        class="lxd-stamp"
                                                        data-present=present.to_string()
                                                        style=format!("--tilt:{}deg", stamp_tilt(seed, i as u64))
                                                    >
                                                        <svg
                                                            class="lxd-stamp__shape"
                                                            viewBox="0 0 100 40"
                                                            preserveAspectRatio="none"
                                                            aria-hidden="true"
                                                            focusable="false"
                                                        >
                                                            {stamp_shape(id)}
                                                        </svg>
                                                        <span class="lxd-stamp__mark" aria-hidden="true">
                                                            {if present { "✓" } else { "–" }}
                                                        </span>
                                                        <span class="lxd-stamp__text">{check_label(id, official)}</span>
                                                        <span class="lxd-stamp__state">
                                                            {if present {
                                                                t.s("doc.seen", "seen")
                                                            } else {
                                                                t.s("doc.notSeen", "not seen")
                                                            }}
                                                        </span>
                                                    </li>
                                                }
                                            })
                                            .collect_view()}
                                    </ul>
                                    {evidence
                                        .clone()
                                        .filter(|e| !e.is_empty())
                                        .map(|evidence| {
                                            view! {
                                                <p class="lxd-evidence">
                                                    {evidence}
                                                    {checked
                                                        .map(|at| {
                                                            view! {
                                                                " "
                                                                <span class="lxd-evidence__when">
                                                                    {when(
                                                                        at,
                                                                        &site
                                                                            .s("ladder.lastVerified", "Last verified {{time}}")
                                                                            .replace("{{time}}", "{{when}}"),
                                                                    )}
                                                                </span>
                                                            }
                                                        })}
                                                </p>
                                            }
                                        })}
                                </section>
                            }
                        })}
                    {filled(&job.description_summary)
                        .map(str::to_owned)
                        .map(|summary| {
                            view! {
                                <section class="lxd-remarks" aria-labelledby="lxd-remarks-h">
                                    <h2 id="lxd-remarks-h" class="lxd-h">{site.s("ladder.summary", "Role summary")}</h2>
                                    <p class="lxd-remarks__text">{summary}</p>
                                </section>
                            }
                        })}
                    <div class="lxd-desk">
                        {match apply {
                            Some((url, domain)) => {
                                view! {
                                    <a
                                        class="lx-btn lxd-apply"
                                        data-slot="lx-button"
                                        data-variant="primary"
                                        data-size="lg"
                                        href=url
                                        target="_blank"
                                        rel="noopener noreferrer"
                                        data-apply=job.id.clone()
                                        data-domain=domain.clone()
                                    >
                                        {site
                                            .with("ladder.applyOn", "Apply on {{domain}}", &[("domain", &domain)])
                                            .into_owned()}
                                        {icon(Icon::ExternalLink, "")}
                                    </a>
                                }
                                    .into_any()
                            }
                            None => {
                                view! {
                                    <p class="lxd-unavailable">
                                        {site
                                            .s("ladder.applyUnavailable", "The source application link is unavailable.")}
                                    </p>
                                }
                                    .into_any()
                            }
                        }}
                        {if member {
                            view! {
                                <div
                                    class="lxd-actions"
                                    role="group"
                                    aria-label=site.s("ladder.jobActions", "Job tracking actions")
                                >
                                    {actions
                                        .into_iter()
                                        .map(|(value, shape, pressed, label)| {
                                            view! {
                                                <button
                                                    type="button"
                                                    class=button_class("min-h-11")
                                                    data-slot="lx-button"
                                                    data-variant="default"
                                                    data-size="sm"
                                                    aria-pressed=pressed.to_string()
                                                    data-track=value
                                                >
                                                    {icon(shape, "")}
                                                    {label}
                                                </button>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            }
                                .into_any()
                        } else {
                            view! {
                                <a
                                    class="lx-btn min-h-11"
                                    data-slot="lx-button"
                                    data-variant="default"
                                    data-size="default"
                                    href=login_href(&back)
                                >
                                    {site.s("ladder.signInToTrack", "Sign in to track this job")}
                                </a>
                            }
                                .into_any()
                        }}
                    </div>
                    <p class="lxd-mrz" aria-hidden="true">
                        <span>{zone.0}</span>
                        <span>{zone.1}</span>
                    </p>
                </article>
                {company_id
                    .map(|id| {
                        view! {
                            <div class="lxd-reports">
                                {interviews(&id, &company, &title, member, reports)}
                            </div>
                        }
                    })}
            </div>
        </div>
    }
    .into_any()
}

const OUTCOMES: [(&str, &str, &str); 4] = [
    ("offer", "ir-outcome-offer", "Got an offer"),
    ("rejected", "ir-outcome-rejected", "Rejected"),
    ("withdrew", "ir-outcome-withdrew", "Withdrew"),
    ("pending", "ir-outcome-pending", "Still waiting"),
];

fn type_label(kind: &str) -> &'static str {
    let t = use_t("f-ladder-homes");
    match kind {
        "behavioral" => t.s("ir-type-behavioral", "Behavioral"),
        "technical" => t.s("ir-type-technical", "Technical"),
        "coding" => t.s("ir-type-coding", "Coding"),
        "case" => t.s("ir-type-case", "Case"),
        "brainteaser" => t.s("ir-type-brainteaser", "Brainteaser"),
        "fit" => t.s("ir-type-fit", "Fit"),
        "presentation" => t.s("ir-type-presentation", "Presentation"),
        _ => t.s("ir-type-other", "Other"),
    }
}

const QUESTION_TYPES: [&str; 8] =
    ["behavioral", "technical", "coding", "case", "brainteaser", "fit", "presentation", "other"];

fn outcome_label(outcome: &str) -> String {
    let t = use_t("f-ladder-homes");
    OUTCOMES
        .iter()
        .find(|(id, _, _)| *id == outcome)
        .map_or_else(|| outcome.to_owned(), |(_, key, english)| t.s(key, english).to_owned())
}

fn badge(text: String) -> impl IntoView {
    view! { <span data-slot="lx-badge" data-variant="default" class="lx-badge">{text}</span> }
}

fn select(class: &'static str, options: Vec<(String, String)>, chosen: &str) -> impl IntoView + use<> {
    let chosen = chosen.to_owned();
    view! {
        <span class="lx-select" data-size="default">
            <select data-slot="lx-select" class="lx-field lx-select__control" data-ir=class>
                {options
                    .into_iter()
                    .map(|(value, label)| {
                        let selected = value == chosen;
                        view! { <option value=value selected=selected>{label}</option> }
                    })
                    .collect_view()}
            </select>
            {icon(Icon::ChevronDown, "lx-select__chevron")}
        </span>
    }
}

fn interview_form(company_id: &str, role: &str) -> impl IntoView + use<> {
    let t = use_t("f-ladder-homes");
    let numbers = |n: u32| (1..=n).map(|i| (i.to_string(), i.to_string())).collect::<Vec<_>>();
    let outcomes = OUTCOMES.map(|(id, _, _)| (id.to_owned(), outcome_label(id))).to_vec();
    let label = "space-y-1 text-sm";
    let muted = "text-site-text-muted";
    let start: String = role.chars().take(120).collect();
    view! {
        <form
            class="mt-3 space-y-3 py-5"
            data-ir-form=company_id.to_owned()
            data-thanks=t.s("ir-thanks", "Thanks — your report is live.")
            hidden=true
        >
            <p class="text-xs text-site-text-muted">
                {t
                    .s(
                        "ir-form-intro",
                        "Reports are anonymous. Share what was asked, not anything under an NDA, and never names of interviewers.",
                    )}
            </p>
            <div class="grid gap-3 sm:grid-cols-2">
                <label class=label>
                    <span class=muted>{t.s("ir-role", "Role you interviewed for")}</span>
                    <input data-slot="lx-input" class="lx-field" data-ir="role" value=start maxlength="120" required=true />
                </label>
                <label class=label>
                    <span class=muted>{t.s("ir-rounds", "Rounds")}</span>
                    {select("rounds", numbers(10), "3")}
                </label>
                <label class=label>
                    <span class=muted>{t.s("ir-outcome", "Outcome")}</span>
                    {select("outcome", outcomes, "pending")}
                </label>
                <label class=label>
                    <span class=muted>{t.s("ir-difficulty", "Difficulty (1 easy – 5 hard)")}</span>
                    {select("difficulty", numbers(5), "3")}
                </label>
            </div>
            <fieldset>
                <legend class="mb-1 text-sm text-site-text-muted">
                    {t.s("ir-types", "What kinds of questions came up?")}
                </legend>
                <div class="flex flex-wrap gap-2">
                    {QUESTION_TYPES
                        .into_iter()
                        .map(|kind| {
                            view! {
                                <button
                                    type="button"
                                    class="lx-btn min-h-11"
                                    data-slot="lx-button"
                                    data-variant="default"
                                    data-size="sm"
                                    aria-pressed="false"
                                    data-type=kind
                                >
                                    <span class="contents">{type_label(kind)}</span>
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </fieldset>
            <label class="block space-y-1 text-sm">
                <span class=muted>{t.s("ir-body", "Anything else worth knowing? (optional)")}</span>
                <textarea
                    data-slot="lx-textarea"
                    dir="auto"
                    class="lx-field lx-field--area"
                    data-ir="body"
                    maxlength="2000"
                    rows="4"
                ></textarea>
            </label>
            <button
                type="submit"
                class="lx-btn"
                data-slot="lx-button"
                data-variant="default"
                data-size="default"
                disabled=true
            >
                {super::loading_faces(t.s("ir-submit", "Share report").into_any(), "")}
            </button>
        </form>
    }
}

fn interviews(
    company_id: &str,
    company: &str,
    role: &str,
    member: bool,
    reports: Option<Reports>,
) -> impl IntoView + use<> {
    let t = use_t("f-ladder-homes");
    let summary = reports.as_ref().filter(|r| r.count > 0).map(|r| {
        t.count(
            "ir-summary",
            "{{count}} report · average difficulty {{avg}}/5",
            "{{count}} reports · average difficulty {{avg}}/5",
            r.count,
        )
        .replace("{{avg}}", &r.avg_difficulty.unwrap_or(0.0).to_string())
    });
    let list = reports.map(|r| r.reports).unwrap_or_default();
    view! {
        <section aria-labelledby="ladder-interviews-heading" class="min-h-24" data-reports="">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <h2 id="ladder-interviews-heading" class="site-section-label flex items-center gap-2">
                    {icon(Icon::MessagesSquare, "size-4")}
                    {t.s("ir-heading", "Interview reports")}
                    {summary.map(|summary| view! { <span class="font-normal text-site-text-muted">{summary}</span> })}
                </h2>
                {if member {
                    view! {
                        <button
                            type="button"
                            class="lx-btn min-h-11"
                            data-slot="lx-button"
                            data-variant="default"
                            data-size="sm"
                            aria-expanded="false"
                            data-act="ir-share"
                        >
                            <span class="contents">{t.s("ir-share", "Share your interview")}</span>
                        </button>
                    }
                        .into_any()
                } else {
                    view! {
                        <a
                            class="lx-btn min-h-11"
                            data-slot="lx-button"
                            data-variant="default"
                            data-size="sm"
                            href=login_href("/rmhladder/jobs")
                        >
                            {t.s("ir-sign-in", "Sign in to share yours")}
                        </a>
                    }
                        .into_any()
                }}
            </div>
            {member.then(|| interview_form(company_id, role))}
            {if list.is_empty() {
                let empty = t
                    .with("ir-empty", "No one has shared an interview at {{company}} yet.", &[("company", &company)])
                    .into_owned();
                view! { <p class="mt-3 text-sm text-site-text-muted">{empty}</p> }.into_any()
            } else {
                view! {
                    <ul class="mt-3 space-y-3">
                        {list
                            .into_iter()
                            .map(|r| {
                                let flag = t.s("ir-report", "Report this interview report");
                                let meta = t
                                    .with(
                                        "ir-meta",
                                        "{{rounds}} rounds · difficulty {{difficulty}}/5",
                                        &[("rounds", &r.rounds), ("difficulty", &r.difficulty)],
                                    )
                                    .into_owned();
                                view! {
                                    <li class="rounded-site-sm p-3 text-sm">
                                        <div class="flex flex-wrap items-center gap-2">
                                            <span class="font-medium text-site-text">{r.role_title}</span>
                                            {badge(outcome_label(&r.outcome))}
                                            <span class="text-xs text-site-text-muted">{meta}</span>
                                            {member
                                                .then(|| {
                                                    view! {
                                                        <button
                                                            type="button"
                                                            class="lx-btn ms-auto"
                                                            data-slot="lx-button"
                                                            data-variant="ghost"
                                                            data-size="icon-xs"
                                                            aria-label=flag
                                                            title=flag
                                                            data-flag=r.id
                                                        >
                                                            {icon(Icon::Flag, "")}
                                                        </button>
                                                    }
                                                })}
                                        </div>
                                        <div class="mt-2 flex flex-wrap gap-1">
                                            {r
                                                .question_types
                                                .iter()
                                                .map(|q| badge(type_label(q).to_owned()))
                                                .collect_view()}
                                        </div>
                                        {r
                                            .body
                                            .filter(|b| !b.is_empty())
                                            .map(|body| {
                                                view! {
                                                    <p dir="auto" class="mt-2 whitespace-pre-line text-site-text-muted">
                                                        {body}
                                                    </p>
                                                }
                                            })}
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                    .into_any()
            }}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zone_and_the_ornament_match_the_typescript() {
        let checks = entry_checks("official Greenhouse API returned the posting; title matched");
        assert_eq!(checks, [true, true, false, false, false, false, false]);
        assert_eq!(check_digit("L898902C3"), 6);
        assert_eq!(mrz_text("Café & Co."), "CAFE<CO<");
        assert_eq!(hash32("a"), 0xe40c_292c);
        // The numbers `job-document.ts` gives for this job.
        let seed = hash32("cmabc123xyz");
        let (rosette, copies) = guilloche(seed);
        assert_eq!((seed, copies, rosette.len()), (155_603_880, 32, 3613));
        assert!(rosette.starts_with("M455.3 300.0L457.8 303.3L460.2 306.7L462.4 310.2L464.4 313.8"));
        assert_eq!([0, 1, 2, 3, 4, 5, 6].map(|i| stamp_tilt(seed, i)), [-2.1, 2.3, 2.3, 3.6, 4.7, -5.0, -3.1]);
        let checks = entry_checks("official Lever API returned the posting; title matched; location confirmed US");
        let day = |text| Moment::read(text);
        let zone = machine_zone(
            "cmabc123xyz",
            "Café & Co.",
            "Summer Analyst, 2027",
            'S',
            day("2026-12-01T00:00:00Z"),
            day("2027-01-15T00:00:00Z"),
            92.0,
            &checks,
        );
        assert_eq!(zone.0, "S<USACAFE<CO<<SUMMER<ANALYST<2027<<<<<<<<<<<");
        assert_eq!(zone.1, "CMABC123X0USA2612018<2701150921101000<<<<<86");
    }
}
