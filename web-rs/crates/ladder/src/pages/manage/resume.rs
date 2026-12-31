//! /rmhladder/resume (`app/routes/rmhladder/resume.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use site_ui::address::{Address, segment};
use site_ui::i18n::{T, use_t};
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Answers, Drawn};

use super::kit::{badge, empty};

#[derive(Deserialize)]
struct Loaded {
    resumes: Vec<Resume>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Resume {
    id: String,
    name: String,
    active_version_id: Option<String>,
    versions: Vec<Version>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    id: String,
    version_number: i64,
    filename: String,
    size_bytes: u64,
    parse_status: String,
    confirmed_at: Option<String>,
    latest_review: Option<Review>,
    #[serde(default)]
    matches: Vec<Match>,
}

#[derive(Deserialize)]
struct Review {
    status: Option<String>,
    #[serde(default)]
    profile: Value,
    #[serde(default)]
    review: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    job_id: String,
    score: i64,
    explanation: Option<String>,
    job: Option<Job>,
}

#[derive(Deserialize)]
struct Job {
    title: Option<String>,
    company: Option<Company>,
}

#[derive(Deserialize)]
struct Company {
    name: Option<String>,
}

fn size(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    }
}

/// A `Button` with `loading` words: both faces take their place (`ui/button.tsx`).
fn faces(label: impl IntoView + 'static, waiting: &'static str) -> impl IntoView {
    view! {
        <span class="lx-btn__stack">
            <span class="lx-btn__face" data-face="rest">{label}</span>
            <span class="lx-btn__face is-invisible" data-face="busy" aria-hidden="true">
                {icon(Icon::Loader2, "")}
                {waiting}
            </span>
        </span>
    }
}

fn review_panel(review: &Value) -> impl IntoView + use<> {
    let score = review["overallScore"].as_f64().unwrap_or(0.0);
    let summary = review["summary"].as_str().unwrap_or_default().to_owned();
    let strengths: Vec<String> =
        review["strengths"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let issues = review["issues"]
        .as_array()
        .into_iter()
        .flatten()
        .take(5)
        .map(|issue| {
            view! {
                <div class="border-l-2 border-site-warning pl-3 text-sm">
                    <p class="font-medium">{issue["message"].as_str().unwrap_or_default().to_owned()}</p>
                    <p class="text-site-text-muted">{issue["suggestion"].as_str().unwrap_or_default().to_owned()}</p>
                </div>
            }
        })
        .collect_view();
    view! {
        <section class="grid gap-4 surface-field rounded-site-sm p-4 md:grid-cols-[auto_1fr]">
            <div class="flex size-20 items-center justify-center rounded-full border-4 border-site-accent font-mono text-2xl">{score}</div>
            <div class="space-y-3">
                <p>{summary}</p>
                {(!strengths.is_empty()).then(|| view! {
                    <ul class="list-disc space-y-1 pl-5 text-sm text-site-text-muted">
                        {strengths.into_iter().map(|item| view! { <li>{item}</li> }).collect_view()}
                    </ul>
                })}
                {issues}
            </div>
        </section>
    }
}

fn confirmation(t: T, resume: &str, version: &str, profile: &Value) -> impl IntoView + use<> {
    let headline = profile["headline"].as_str().unwrap_or_default().to_owned();
    let years = profile["yearsExperience"].as_f64().map(|n| n.to_string()).unwrap_or_default();
    let skills =
        profile["skills"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
    view! {
        <section class="surface-field space-y-4 rounded-site-sm border border-site-accent/40 p-4" data-profile=profile.to_string()>
            <div>
                <h3 class="site-section-label">{t.s("ladder.resume.confirmTitle", "Confirm the extracted profile")}</h3>
                <p class="text-sm text-site-text-muted">{t.s("ladder.resume.confirmDescription", "Correct anything the model got wrong. Matching stays off until you confirm.")}</p>
            </div>
            <div class="grid gap-3 md:grid-cols-2">
                <label class="space-y-2 text-sm">
                    <span>{t.s("ladder.resume.headline", "Headline")}</span>
                    <input data-slot="lx-input" class="lx-field" value=headline data-field="headline" data-keep=["headline:", version].concat() data-k=["headline:", version].concat() />
                </label>
                <label class="space-y-2 text-sm">
                    <span>{t.s("ladder.resume.years", "Years of experience")}</span>
                    <input type="number" min="0" max="60" data-slot="lx-input" class="lx-field" value=years data-field="years" data-keep=["years:", version].concat() data-k=["years:", version].concat() />
                </label>
                <label class="space-y-2 text-sm md:col-span-2">
                    <span>{t.s("ladder.resume.skills", "Skills (comma-separated)")}</span>
                    <input data-slot="lx-input" class="lx-field" value=skills data-field="skills" data-keep=["skills:", version].concat() data-k=["skills:", version].concat() />
                </label>
            </div>
            <button
                type="button"
                data-slot="lx-button"
                data-variant="default"
                data-size="default"
                class="lx-btn"
                data-act="confirm"
                data-value=resume.to_owned()
                data-version=version.to_owned()
                data-k=["confirm:", version].concat()
            >
                {faces(
                    view! { {icon(Icon::CircleCheck, "")} {t.s("ladder.resume.confirmAndMatch", "Confirm and match roles")} },
                    t.s("ladder.resume.matching", "Matching roles…"),
                )}
            </button>
        </section>
    }
}

fn card(t: T, resume: Resume) -> Option<impl IntoView> {
    let Resume { id, name, active_version_id, mut versions } = resume;
    let at = versions.iter().position(|v| Some(&v.id) == active_version_id.as_ref()).unwrap_or(0);
    let version = (!versions.is_empty()).then(|| versions.swap_remove(at))?;
    let line = [
        version.filename.as_str(),
        &size(version.size_bytes),
        &t.with("ladder.resume.version", "Version {{version}}", &[("version", &version.version_number)]),
    ]
    .join(" · ");
    let complete = version.latest_review.as_ref().is_some_and(|r| r.status.as_deref() == Some("complete"));
    let review = version.latest_review.as_ref().filter(|r| r.review.is_object()).map(|r| review_panel(&r.review));
    let draft = version
        .latest_review
        .as_ref()
        .filter(|r| r.profile.is_object() && version.confirmed_at.is_none())
        .map(|r| confirmation(t, &id, &version.id, &r.profile));
    let matches = (!version.matches.is_empty()).then(|| {
        let rows = version
            .matches
            .iter()
            .take(12)
            .map(|m| {
                let title = m
                    .job
                    .as_ref()
                    .and_then(|j| j.title.clone())
                    .unwrap_or_else(|| t.s("ladder.resume.role", "Role").to_owned());
                let company = m.job.as_ref().and_then(|j| j.company.as_ref()).and_then(|c| c.name.clone());
                view! {
                    <a href=format!("/rmhladder/jobs/{}", segment(&m.job_id)) class="rounded-site-sm p-4 transition-colors hover:bg-site-surface-hover">
                        <div class="flex items-start justify-between gap-3">
                            <div>
                                <p class="font-medium">{title}</p>
                                <p class="text-sm text-site-text-muted">{company}</p>
                            </div>
                            <span class="font-mono text-lg text-site-accent">{m.score}</span>
                        </div>
                        <p class="mt-2 line-clamp-2 text-sm text-site-text-muted">{m.explanation.clone()}</p>
                    </a>
                }
            })
            .collect_view();
        view! {
            <section class="space-y-3">
                <h3 class="site-section-label">{t.s("ladder.resume.matches", "Best role matches")}</h3>
                <div class="grid gap-3 md:grid-cols-2">{rows}</div>
            </section>
        }
    });
    let again = if complete {
        t.s("ladder.resume.reviewAgain", "Review again")
    } else {
        t.s("ladder.resume.review", "Review with AI")
    };
    Some(view! {
        <section class="lx-section">
            <div class="flex items-start justify-between gap-3">
                <div class="min-w-0">
                    <h2 class="t-heading text-site-text">{name}</h2>
                    <p class="text-sm leading-relaxed text-site-text-muted">{line}</p>
                </div>
                <div class="flex shrink-0 gap-2">
                    <a data-slot="lx-button" data-variant="ghost" data-size="icon-sm" class="lx-btn" href=format!("/api/rmhladder/resume/{}", segment(&id)) aria-label=t.s("ladder.resume.download", "Download resume")>
                        {icon(Icon::Download, "")}
                    </a>
                    <button type="button" data-slot="lx-button" data-variant="ghost" data-size="icon-sm" class="lx-btn" aria-label=t.s("ladder.resume.delete", "Delete resume") data-act="delete" data-value=id.clone() data-k=["delete:", &id].concat()>
                        <span class="lx-btn__stack">
                            <span class="lx-btn__face" data-face="rest">{icon(Icon::Trash2, "")}</span>
                            <span class="lx-btn__face is-invisible" data-face="busy" aria-hidden="true">{icon(Icon::Loader2, "")}</span>
                        </span>
                    </button>
                </div>
            </div>
            <div class="mt-4 space-y-5">
                <div class="flex flex-wrap items-center gap-3">
                    {badge("default", None, version.parse_status.replace('_', " "))}
                    <button
                        type="button"
                        data-slot="lx-button"
                        data-variant="default"
                        data-size="default"
                        class="lx-btn"
                        disabled=""
                        data-act="analyze"
                        data-value=id.clone()
                        data-version=version.id.clone()
                        data-k=["analyze:", &version.id].concat()
                    >
                        {faces(view! { {icon(Icon::Sparkles, "")} {again} }, t.s("ladder.resume.reviewing", "Reviewing…"))}
                    </button>
                    {version.confirmed_at.is_some().then(|| view! {
                        <span class="flex items-center gap-1 text-sm text-site-success">
                            {icon(Icon::CircleCheck, "size-4")}
                            {t.s("ladder.resume.confirmed", "Profile confirmed")}
                        </span>
                    })}
                </div>
                {review}
                {draft}
                {matches}
            </div>
        </section>
    })
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    super::signed_in(false)?;
    let data: Loaded = answers.found(0)?;
    let t = use_t("site");
    let cards = if data.resumes.is_empty() {
        empty(
            t.s("ladder.resume.emptyTitle", "No resumes yet"),
            Some(t.s("ladder.resume.emptyHint", "Upload one to get a private review and role matches.")),
        )
        .into_any()
    } else {
        data.resumes.into_iter().filter_map(|resume| card(t, resume)).collect_view().into_any()
    };
    let body = view! {
        <div
            class="space-y-4"
            data-ladder-manage="resume"
            data-say-question=t.s("ladder.resume.confirmDelete", "Delete this resume and every private version?")
            data-say-uploaded=t.s("ladder.resume.uploaded", "Resume uploaded privately")
            data-say-unuploaded=t.s("ladder.resume.uploadFailed", "Could not upload resume")
            data-say-ready=t.s("ladder.resume.reviewReady", "AI review is ready. Confirm the extracted profile to generate matches.")
            data-say-unreviewed=t.s("ladder.resume.reviewFailed", "Could not review resume")
            data-say-deleted=t.s("ladder.resume.deleted", "Resume deleted")
            data-say-undeleted=t.s("ladder.resume.deleteFailed", "Could not delete resume")
            data-say-matched=t.s("ladder.resume.matchesReady", "Profile confirmed and matches refreshed")
        >
            <section class="lx-section" aria-labelledby="rl-resume-title">
                <h2 id="rl-resume-title" class="lx-section__title">
                    <span class="flex items-center gap-2">
                        {icon(Icon::FileText, "size-5 text-site-accent")}
                        {t.s("ladder.resume.title", "Resume reviewer")}
                    </span>
                </h2>
                <p class="mt-2 text-sm leading-relaxed text-site-text-muted">{t.s("ladder.resume.description", "Upload a PDF or DOCX. Contact details are redacted before AI review, files and extracted text are encrypted, and matches only use a profile after you confirm it.")}</p>
                <div class="mt-4">
                    <label class="surface-field flex min-h-32 cursor-pointer flex-col items-center justify-center gap-3 border-dashed p-6 text-center hover:border-site-accent">
                        {icon(Icon::Upload, "size-7 text-site-accent")}
                        <span class="font-medium" data-upload-label="" data-busy=t.s("ladder.resume.uploading", "Encrypting and uploading…")>{t.s("ladder.resume.choose", "Choose a PDF or DOCX resume")}</span>
                        <span class="text-sm text-site-text-muted">{t.s("ladder.resume.limit", "Up to 10 MiB")}</span>
                        <input
                            class="sr-only"
                            type="file"
                            accept=".pdf,.docx,application/pdf,application/vnd.openxmlformats-officedocument.wordprocessingml.document"
                            data-upload=""
                        />
                    </label>
                    <label class="mt-4 flex items-start gap-3 text-sm text-site-text-muted">
                        <input type="checkbox" data-slot="lx-checkbox" class="lx-check mt-1" data-consent="" data-keep="consent" data-k="consent" />
                        <span>{t.s("ladder.resume.aiConsent", "I agree to send a contact-redacted copy to the configured AI provider for review. The provider never receives the original file.")}</span>
                    </label>
                </div>
            </section>
            {cards}
        </div>
    };
    super::page(address, "Resume", body)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_size_is_said_as_the_page_said_it() {
        assert_eq!(super::size(1025), "2 KB");
        assert_eq!(super::size(1_572_864), "1.5 MB");
    }
}
