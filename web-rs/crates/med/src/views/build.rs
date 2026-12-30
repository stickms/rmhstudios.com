//! `/med/lists/build`: the AI school-list builder (`ui/builder/`). The member asks in words; the schools come back
//! grouped by the label code computed, each with its comparison and cited figures. Nothing is stored unless they save
//! the list. Signed out it is the sign-in prompt and sends nothing.

use std::collections::HashSet;
use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;
use site_ui::address::{Address, segment};
use site_ui::i18n::use_t;

use crate::app::use_med;
#[cfg(feature = "ssr")]
use crate::query::Cache;
use crate::query::use_query;
use crate::ui::{MedEmpty, MedSignedOut, PageHead, SchoolCrest};
use crate::views::ask::{AI_TIMEOUT_MS, AskStatus, THINK_TIMEOUT_MS, ask_status_path, full_day, iso};
use crate::views::school::facts::kind_label;
use crate::views::school::facts::rules::{fragment_url, is_pdf};
use crate::views::school::facts::source_ref::SourceRef;
use crate::views::stats::{OnboardingNote, StatsRes, hours_label, mission_label, refusal};
use crate::web::{self, Cancel, Failure};

pub const READY: bool = true;

const BUILD: &str = "/api/medschools/me/list-builder";
const STATS: &str = "/api/medschools/me/stats";
const REQUEST_MAX: u32 = 400;
/// AAMC's table of MCAT percentile ranks in effect (`data/medschools/mcat-percentiles.json`).
const PERCENTILE_PERIOD: &str = "May 1, 2026 \u{2013} April 30, 2027";
const PERCENTILE_PAGE: &str = "https://www.aamc.org/services/mcat-admissions-officers/resources/percentile-ranks";
const LABEL_ORDER: [&str; 5] = ["reach", "target", "likely", "not-enough-data", "not-compared"];

pub fn asks(_: &Address) -> Vec<String> {
    Vec::new()
}

pub fn member_asks(_: &Address) -> Vec<String> {
    vec![ask_status_path(), STATS.to_owned()]
}

#[cfg(feature = "ssr")]
pub fn head(_: &Address, _: &Cache) -> Option<site_ui::pages::Head> {
    Some(site_ui::pages::Head {
        title: "Build a list | RMH Studios".into(),
        description: "Build a private list of medical schools from published class figures.".into(),
        path: "/med/lists/build".into(),
        hidden: true,
        ..Default::default()
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuildRes {
    status: String,
    stats_missing: bool,
    schools: Vec<School>,
    member: Vec<Member>,
    filters: Filters,
    notice: Option<String>,
}

#[derive(Deserialize)]
struct Filters {
    unused: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct School {
    slug: String,
    name: String,
    short_name: String,
    state: String,
    degree: String,
    program: String,
    label: String,
    comparisons: Vec<Comparison>,
    figures: Vec<Figure>,
    city: String,
    notes: Vec<String>,
    reason: Option<Reason>,
}

#[derive(Deserialize)]
struct Reason {
    text: String,
    cites: Vec<String>,
}

#[derive(Deserialize)]
struct Comparison {
    metric: String,
    yours: String,
    theirs: String,
    stat: String,
    band: String,
    mcat: Option<Weighed>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Weighed {
    latest: f64,
    earlier: Vec<f64>,
    yours_pct: Option<Percentile>,
    theirs_pct: Option<Percentile>,
}

#[derive(Deserialize)]
struct Percentile {
    printed: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Figure {
    #[serde(rename = "ref")]
    id: String,
    kind: String,
    value: String,
    class_label: String,
    entering_year: Option<i32>,
    source_url: String,
    checked_on: String,
    evidence: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    #[serde(rename = "ref")]
    id: String,
    kind: String,
    value: String,
    year: Option<i32>,
    month: Option<u32>,
    category: Option<String>,
    #[serde(default)]
    missions: Vec<String>,
    for_labels: Option<ForLabels>,
}

#[derive(Deserialize)]
struct ForLabels {
    score: f64,
    earlier: Vec<f64>,
    percentile: Option<Percentile>,
}

#[derive(Clone)]
enum Run {
    Idle,
    Pending,
    Done(Arc<BuildRes>),
    Failed(Failure),
}

/// The name a saved list starts with: the request's first words, at most 60 characters.
fn default_list_name(request: &str) -> String {
    let one = request.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.encode_utf16().count() <= 60 {
        return one;
    }
    let mut units = 0;
    let cut: String = one
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= 57
        })
        .collect();
    format!("{}\u{2026}", cut.trim_end())
}

#[component]
pub fn BuildPage() -> impl IntoView {
    let t = use_t("medschools");
    let title = t.s("builder-title", "Build a list");
    if !use_med().signed_in() {
        return view! {
            <PageHead title=title />
            <MedSignedOut
                title=t.s("builder-signed-out-title", "Sign in to build a list")
                description=t.s("builder-signed-out-body", "Lists you save are private to your account.")
            />
        }
        .into_any();
    }
    view! { <Builder /> }.into_any()
}

#[component]
fn Builder() -> impl IntoView {
    let t = use_t("medschools");
    let title = t.s("builder-title", "Build a list");
    let status = use_query::<AskStatus>(|| Some(ask_status_path()));
    let stats = use_query::<StatsRes>(|| Some(STATS.to_owned()));
    let request = RwSignal::new(String::new());
    let use_stats = RwSignal::new(true);
    let think = RwSignal::new(false);
    let run = RwSignal::new(Run::Idle);
    let asked = StoredValue::new(0_u32);
    let cancel = StoredValue::new_local(Cancel::default());
    let selected = RwSignal::new(HashSet::<String>::new());
    let name = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    let saved_list = RwSignal::new(None::<String>);

    let has_stats = Memo::new(move |_| {
        stats.data.with(|d| {
            d.as_ref().and_then(|d| d.stats.as_ref()).is_some_and(|s| !s.mcat.is_empty() || s.gpa.cumulative.is_some())
        })
    });
    let thinking_available = Memo::new(move |_| status.data.with(|s| s.as_ref().is_some_and(|s| s.thinking_available)));
    let configured = Memo::new(move |_| status.data.with(|s| s.as_ref().is_none_or(|s| s.configured)));
    let remaining = Memo::new(move |_| status.data.with(|s| s.as_ref().and_then(|s| s.remaining_today)));
    let pending = Memo::new(move |_| run.with(|r| matches!(r, Run::Pending)));
    let can_build = Memo::new(move |_| {
        configured.get()
            && remaining.get() != Some(0)
            && request.with(|r| r.trim().encode_utf16().count()) >= 3
            && !pending.get()
    });
    let built = Memo::new(move |_| run.with(|r| matches!(r, Run::Done(_))));

    let build = move || {
        if !can_build.get_untracked() {
            return;
        }
        saved_list.set(None);
        let typed = request.get_untracked();
        let thinking = thinking_available.get_untracked() && think.get_untracked();
        let mut body = json!({ "request": typed.trim(), "useStats": use_stats.get_untracked() });
        if thinking {
            body["think"] = true.into();
        }
        cancel.with_value(Cancel::abort);
        asked.update_value(|n| *n += 1);
        let this = asked.get_value();
        let taken_back = Cancel::new();
        cancel.set_value(taken_back.clone());
        run.set(Run::Pending);
        web::spawn(async move {
            let ms = if thinking { THINK_TIMEOUT_MS } else { AI_TIMEOUT_MS };
            let answer = web::post_abortable::<BuildRes>(BUILD, &body, ms, &taken_back).await;
            if asked.try_get_value() != Some(this) {
                return;
            }
            match answer {
                Ok(res) => {
                    selected.set(res.schools.iter().map(|s| s.slug.clone()).collect());
                    name.set(default_list_name(&typed));
                    run.set(Run::Done(Arc::new(res)));
                }
                Err(e) => run.set(Run::Failed(Failure { status: e.status, message: e.message })),
            }
            status.refetch();
        });
    };
    let take_back = move || {
        asked.update_value(|n| *n += 1);
        cancel.with_value(Cancel::abort);
        run.set(Run::Idle);
        status.refetch();
    };
    let save = move || {
        let Run::Done(res) = run.get_untracked() else { return };
        let items: Vec<_> = res
            .schools
            .iter()
            .filter(|s| selected.with_untracked(|set| set.contains(&s.slug)))
            .map(|s| json!({ "slug": s.slug, "program": s.program }))
            .collect();
        let typed = name.with_untracked(|n| n.trim().to_owned());
        if items.is_empty() || typed.is_empty() {
            return;
        }
        saving.set(true);
        web::spawn(async move {
            #[derive(Deserialize)]
            struct Saved {
                name: String,
            }
            let body = json!({ "name": typed, "items": items });
            match web::send::<Saved>("POST", &format!("{BUILD}/save"), &body).await {
                Ok(list) => saved_list.set(Some(list.name)),
                Err(e) => web::toast(refusal(&e), true),
            }
            saving.set(false);
        });
    };

    let switch = move |id: &'static str, on: RwSignal<bool>, described: Option<&'static str>| {
        view! {
            <button
                type="button"
                role="switch"
                id=id
                class="medapp-switch"
                data-slot="med-switch"
                aria-checked=move || on.get().to_string()
                aria-labelledby=format!("{id}-label")
                aria-describedby=described
                disabled=move || pending.get()
                on:click=move |_| on.update(|on| *on = !*on)
            ></button>
        }
    };
    let quota = move || {
        status.data.with(|s| {
            let s = s.as_ref()?;
            if s.tier == "admin" {
                return Some(t.s("ask-admin-unlimited", "Admin: no daily limit").to_owned());
            }
            let (n, cap) = s.remaining_today.zip(s.daily_cap)?;
            Some(
                t.with("ask-remaining", "{{n}} of {{cap}} questions left today", &[("n", &iso(n)), ("cap", &iso(cap))])
                    .into_owned(),
            )
        })
    };

    let outcome = move || match run.get() {
        Run::Idle => ().into_any(),
        Run::Pending => view! {
            <p class="medapp-meta" role="status" aria-busy="true">
                {t.s("builder-pending", "Choosing schools from the published data. This takes a few seconds.")}
            </p>
        }
        .into_any(),
        Run::Failed(error) => view! { <p class="medapp-text" role="alert">{refusal(&error)}</p> }.into_any(),
        Run::Done(res) => {
            let empty = match res.status.as_str() {
                "declined" => Some(t.s("builder-declined", "That does not look like a request for a school list.")),
                "no-candidates" => Some(t.s("builder-no-candidates", "No school matches all of that.")),
                "no-picks" => Some(t.s("builder-no-picks", "No schools could be chosen from the data.")),
                _ => None,
            };
            let content = match empty {
                Some(words) => view! {
                    <MedEmpty title=words description=t.s("builder-try-again", "Try fewer limits or other words.") />
                }
                .into_any(),
                None => {
                    let total = res.schools.len();
                    let slugs = StoredValue::new(res.schools.iter().map(|s| s.slug.clone()).collect::<Vec<_>>());
                    let ticked = Memo::new(move |_| {
                        selected.with(|set| slugs.with_value(|all| all.iter().filter(|s| set.contains(*s)).count()))
                    });
                    let toggle = Callback::new(move |(slug, on): (String, bool)| {
                        saved_list.set(None);
                        selected.update(|set| {
                            if on {
                                set.insert(slug);
                            } else {
                                set.remove(&slug);
                            }
                        });
                    });
                    view! {
                        <section
                            class="medapp-panel medapp-panel--padded"
                            aria-label=t.s("builder-result", "Suggested schools")
                        >
                            {result(&res, selected, toggle)}
                            <form
                                class="medapp-form medapp-subrule"
                                on:submit=move |e| {
                                    e.prevent_default();
                                    save();
                                }
                            >
                                <div class="medapp-fieldset">
                                    <label class="medapp-label" for="med-build-name">
                                        {t.s("builder-list-name", "List name")}
                                    </label>
                                    <input
                                        id="med-build-name"
                                        data-slot="med-input"
                                        class="medapp-field"
                                        maxlength="60"
                                        value=name.get_untracked()
                                        prop:value=move || name.get()
                                        disabled=move || saving.get()
                                        on:input:target=move |e| name.set(e.target().value())
                                    />
                                </div>
                                <div class="medapp-actions">
                                    <button
                                        type="submit"
                                        data-slot="med-button"
                                        data-variant="primary"
                                        class="medapp-btn medapp-btn--primary"
                                        aria-busy=move || saving.get().then_some("true")
                                        disabled=move || {
                                            saving.get() || ticked.get() == 0 || name.with(|n| n.trim().is_empty())
                                        }
                                    >
                                        {t.s("builder-save", "Save as a list")}
                                    </button>
                                </div>
                            </form>
                            <p class="medapp-meta" role="status">
                                {move || match saved_list.get() {
                                    Some(saved) => {
                                        view! {
                                            {t
                                                .with(
                                                    "builder-saved",
                                                    "Saved as \u{201c}{{name}}\u{201d}.",
                                                    &[("name", &saved)],
                                                )
                                                .into_owned()}
                                            " "
                                            <a href="/med/lists" class="medapp-link">
                                                {t.s("builder-open-lists", "Open my lists")}
                                            </a>
                                        }
                                            .into_any()
                                    }
                                    None => {
                                        t.with(
                                                "builder-ticked",
                                                "{{n}} of {{total}} schools ticked. Nothing is kept unless you save.",
                                                &[("n", &iso(ticked.get())), ("total", &iso(total))],
                                            )
                                            .into_owned()
                                            .into_any()
                                    }
                                }}
                            </p>
                        </section>
                    }
                    .into_any()
                }
            };
            view! { <div class="arrive">{content}</div> }.into_any()
        }
    };

    let intro = view! {
        {t.s(
            "builder-intro",
            "Describe the schools you want. Labels compare your MCAT and GPA with each class\u{2019}s published figures \
             only. They are not a chance of admission.",
        )}
    }
    .into_any();
    view! {
        <PageHead title=title sub=intro />
        <OnboardingNote />
        <section class="medapp-panel medapp-panel--padded medapp-build__form" aria-label=title>
            <form
                class="flex flex-col gap-3"
                on:submit=move |e| {
                    e.prevent_default();
                    build();
                }
            >
                <label for="med-build-request" class="medapp-label">
                    {t.s("builder-request-label", "What are you looking for?")}
                </label>
                <textarea
                    id="med-build-request"
                    data-slot="med-textarea"
                    dir="auto"
                    class="medapp-field"
                    rows="3"
                    maxlength=REQUEST_MAX
                    placeholder=t
                        .s(
                            "builder-request-placeholder",
                            "20 schools in the Northeast, research-heavy. I\u{2019}m a Texas resident.",
                        )
                    disabled=move || pending.get()
                    prop:value=move || request.get()
                    on:input:target=move |e| request.set(e.target().value())
                ></textarea>
                <div class="flex items-start gap-3">
                    {switch("med-build-stats", use_stats, Some("med-build-stats-help"))}
                    <div class="flex min-w-0 flex-col">
                        <span id="med-build-stats-label" class="medapp-label">
                            {t.s("builder-use-stats", "Use my stats")}
                        </span>
                        <span id="med-build-stats-help" class="medapp-meta">
                            {move || {
                                if has_stats.get() {
                                    t.s(
                                        "builder-use-stats-help",
                                        "Sends your latest MCAT total, GPAs, hours and home state to the AI for this list only.",
                                    )
                                } else {
                                    t.s("builder-use-stats-none", "You have no MCAT or GPA saved yet.")
                                }
                            }}
                            " "
                            <a href="/med/stats" class="medapp-link">
                                {move || {
                                    if has_stats.get() {
                                        t.s("builder-edit-stats", "Edit my stats")
                                    } else {
                                        t.s("builder-add-stats", "Add your stats")
                                    }
                                }}
                            </a>
                        </span>
                    </div>
                </div>
                {move || {
                    thinking_available
                        .get()
                        .then(|| {
                            view! {
                                <div class="flex items-start gap-3">
                                    {switch("med-build-think", think, None)}
                                    <span id="med-build-think-label" class="medapp-label">
                                        {t.s("ask-think-label", "Think it through")}
                                    </span>
                                </div>
                            }
                        })
                }}
                <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
                    <button
                        type="submit"
                        data-slot="med-button"
                        data-variant=move || if built.get() { "secondary" } else { "primary" }
                        class=move || if built.get() { "medapp-btn" } else { "medapp-btn medapp-btn--primary" }
                        aria-busy=move || pending.get().then_some("true")
                        disabled=move || pending.get() || !can_build.get()
                    >
                        {move || {
                            if built.get() {
                                t.s("builder-rebuild", "Build again")
                            } else {
                                t.s("builder-submit", "Build list")
                            }
                        }}
                    </button>
                    {move || {
                        pending
                            .get()
                            .then(|| {
                                view! {
                                    <button
                                        type="button"
                                        data-slot="med-button"
                                        data-variant="tertiary"
                                        class="medapp-btn medapp-btn--tertiary"
                                        on:click=move |_| take_back()
                                    >
                                        {t.s("ask-cancel", "Cancel")}
                                    </button>
                                }
                            })
                    }}
                    <p class="medapp-meta ms-auto">{quota}</p>
                </div>
                <p class="medapp-meta">
                    {t.s(
                        "builder-provider-note",
                        "Your request goes to an AI provider to build the list. Nothing is kept unless you save it.",
                    )}
                </p>
            </form>
        </section>
        {outcome}
    }
}

fn label_text(label: &str) -> &'static str {
    let t = use_t("medschools");
    match label {
        "reach" => t.s("builder-label-reach", "Reach"),
        "target" => t.s("builder-label-target", "Target"),
        "likely" => t.s("builder-label-likely", "Likely"),
        "not-enough-data" => t.s("builder-label-no-data", "Not enough published data"),
        _ => t.s("builder-label-not-compared", "Schools"),
    }
}

fn group_note(label: &str) -> &'static str {
    let t = use_t("medschools");
    match label {
        "reach" => t.s("builder-group-reach", "One of your figures is below the class\u{2019}s published figure."),
        "target" => t.s("builder-group-target", "Your figures are near the class\u{2019}s published figures."),
        "likely" => {
            t.s("builder-group-likely", "Both your MCAT and GPA are above the class\u{2019}s published figures.")
        }
        "not-enough-data" => t.s(
            "builder-group-no-data",
            "The school publishes no MCAT or GPA figure we could compare, so it is not labelled.",
        ),
        _ => t.s("builder-group-not-compared", "Not compared with your stats."),
    }
}

/// "512 \u{b7} percentile rank 84"; the score alone when the table has no rank for it.
fn with_percentile(score: &str, percentile: Option<&Percentile>) -> String {
    let t = use_t("medschools");
    let Some(p) = percentile else { return score.to_owned() };
    let rank = if p.printed == "<1" {
        t.s("builder-pct-under-1", "percentile rank under 1").to_owned()
    } else {
        t.with("builder-pct-rank", "percentile rank {{rank}}", &[("rank", &p.printed)]).into_owned()
    };
    t.with("builder-mcat-pct", "{{score}} \u{b7} {{rank}}", &[("score", &score), ("rank", &rank)]).into_owned()
}

/// "512 (latest 514, earlier 505)".
fn weighted(score: &str, latest: &str, earlier: &[f64]) -> String {
    let earlier = earlier.iter().map(f64::to_string).collect::<Vec<_>>().join(", ");
    use_t("medschools")
        .with(
            "builder-mcat-weighted",
            "{{score}} (latest {{latest}}, earlier {{earlier}})",
            &[("score", &score), ("latest", &latest), ("earlier", &earlier)],
        )
        .into_owned()
}

fn comparison_text(c: &Comparison) -> String {
    let t = use_t("medschools");
    let stat = match c.stat.as_str() {
        "median" => t.s("builder-stat-median", "median"),
        "mean" => t.s("builder-stat-mean", "mean"),
        _ => t.s("builder-stat-unnamed", "published figure"),
    };
    if c.metric != "MCAT" {
        return t
            .with(
                "builder-compare-gpa",
                "Your GPA {{yours}} vs the class\u{2019}s {{stat}} {{theirs}}",
                &[("yours", &c.yours), ("stat", &stat), ("theirs", &c.theirs)],
            )
            .into_owned();
    }
    let m = c.mcat.as_ref();
    let score = match m {
        Some(m) if !m.earlier.is_empty() => weighted(&c.yours, &m.latest.to_string(), &m.earlier),
        _ => c.yours.clone(),
    };
    let yours = with_percentile(&score, m.and_then(|m| m.yours_pct.as_ref()));
    let theirs = with_percentile(&c.theirs, m.and_then(|m| m.theirs_pct.as_ref()));
    let line = t
        .with(
            "builder-compare-mcat",
            "Your MCAT {{yours}} vs the class\u{2019}s {{stat}} {{theirs}}",
            &[("yours", &yours), ("stat", &stat), ("theirs", &theirs)],
        )
        .into_owned();
    if c.band == "not-compared" {
        return t
            .with(
                "builder-compare-not-compared",
                "{{line}}: not compared, because the figure has no rank in AAMC\u{2019}s percentile table",
                &[("line", &line)],
            )
            .into_owned();
    }
    line
}

/// `March 2025` in the page's language. Results exist in the browser only.
fn month_year(year: i32, month: u32) -> String {
    #[cfg(feature = "hydrate")]
    {
        let options = js_sys::Object::new();
        for (name, value) in [("month", "long"), ("year", "numeric"), ("timeZone", "UTC")] {
            let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
        }
        let date = js_sys::Date::new(&format!("{year:04}-{month:02}-01T00:00:00Z").into());
        date.to_locale_date_string(site_ui::i18n::Locale::current().code, &options).into()
    }
    #[cfg(not(feature = "hydrate"))]
    {
        format!("{year:04}-{month:02}")
    }
}

fn member_line(m: &Member) -> String {
    let t = use_t("medschools");
    let value = |key: &str, english: &'static str| t.with(key, english, &[("value", &m.value)]).into_owned();
    match m.kind.as_str() {
        "mcat" => match m.year.zip(m.month) {
            Some((year, month)) => t
                .with(
                    "builder-yours-mcat",
                    "Your most recent MCAT total ({{when}}): {{value}}",
                    &[("when", &month_year(year, month)), ("value", &m.value)],
                )
                .into_owned(),
            None => value("builder-yours-mcat-plain", "Your most recent MCAT total: {{value}}"),
        },
        "gpa" => value("builder-yours-gpa", "Your cumulative GPA: {{value}}"),
        "science-gpa" => value("builder-yours-sgpa", "Your science GPA: {{value}}"),
        "home-state" => value("builder-yours-home", "Your home state: {{value}}"),
        "hours" => {
            let category = m.category.as_deref().map(hours_label).unwrap_or_default();
            t.with(
                "builder-yours-hours",
                "{{category}} hours: {{value}}",
                &[("category", &category), ("value", &m.value)],
            )
            .into_owned()
        }
        _ => {
            let missions = m.missions.iter().map(|m| mission_label(m)).collect::<Vec<_>>().join(", ");
            t.with("builder-yours-missions", "Your mission interests: {{missions}}", &[("missions", &missions)])
                .into_owned()
        }
    }
}

fn percentile_source() -> impl IntoView {
    let t = use_t("medschools");
    let period: &[(&str, &dyn std::fmt::Display)] = &[("period", &PERCENTILE_PERIOD)];
    view! {
        <SourceRef
            name=t.s("builder-pct-source-name", "AAMC MCAT percentile ranks")
            detail=Some(t.with("builder-pct-source-detail", "In effect {{period}}", period).into_owned())
            href=PERCENTILE_PAGE
            attribution=t
                .with(
                    "builder-pct-source",
                    "Source: AAMC, Percentile Ranks for MCAT Total and Section Scores, {{period}}",
                    period,
                )
                .into_owned()
        />
    }
}

/// A figure's ref without its school's prefix (`c2f3` reads `3`).
fn cite_number(id: &str) -> &str {
    let Some(rest) = id.strip_prefix('c') else { return id };
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    match after.strip_prefix('f') {
        Some(number) if after.len() < rest.len() => number,
        _ => id,
    }
}

fn figure_row(f: &Figure, school: &str) -> AnyView {
    let t = use_t("medschools");
    let day = full_day(&f.checked_on, true);
    let checked = t.with("profile-checked", "Checked {{date}}", &[("date", &day)]).into_owned();
    let number = cite_number(&f.id).to_owned();
    if f.kind == "MDPHD_PROGRAM" || f.kind == "MSTP_T32" {
        let program = f.kind == "MDPHD_PROGRAM";
        let name =
            if program { t.s("builder-fig-mdphd", "MD-PhD program") } else { t.s("builder-fig-mstp", "NIH MSTP") };
        let source = if program {
            t.with("builder-src-mdphd", "{{school}} MD-PhD page", &[("school", &school)]).into_owned()
        } else {
            t.s("builder-src-mstp", "NIH RePORTER").to_owned()
        };
        let attribution = format!("{source}. {checked}");
        return view! {
            <li class="medapp-srcrow medapp-build__fig" data-ref=f.id.clone()>
                <span>
                    <span class="medapp-build__cite">{number}</span>
                    " "
                    {name}
                    {(!f.value.is_empty())
                        .then(|| view! { <span class="medapp-meta">{format!(" \u{b7} {}", f.value)}</span> })}
                </span>
                <SourceRef name=source detail=Some(checked) href=f.source_url.clone() attribution=attribution />
            </li>
        }
        .into_any();
    }
    let source = t.with("profile-source-name", "{{school}} class profile", &[("school", &school)]).into_owned();
    let class = match f.entering_year {
        None => f.class_label.clone(),
        Some(year) => t.with("profile-class-entered", "Entered {{year}}", &[("year", &year)]).into_owned(),
    };
    let href = if is_pdf(&f.source_url) || f.evidence.is_empty() {
        f.source_url.clone()
    } else {
        fragment_url(&f.source_url, &f.evidence)
    };
    let attribution = format!("{source}, {class}. {checked}");
    view! {
        <li class="medapp-srcrow medapp-build__fig" data-ref=f.id.clone()>
            <span>
                <span class="medapp-build__cite">{number}</span>
                " "
                {kind_label(&f.kind)}
                " "
                <strong class="medapp-build__num">{f.value.clone()}</strong>
                <span class="medapp-meta">{format!(" \u{b7} {class}")}</span>
            </span>
            <SourceRef
                name=source
                detail=Some(checked)
                quote=(!f.evidence.is_empty()).then(|| f.evidence.clone())
                href=href
                attribution=attribution
            />
        </li>
    }
    .into_any()
}

fn school_row(
    s: &School,
    member: &[Member],
    selected: RwSignal<HashSet<String>>,
    toggle: Callback<(String, bool)>,
) -> impl IntoView {
    let t = use_t("medschools");
    let id = format!("build-{}", s.slug);
    let id_for = id.clone();
    let slug = s.slug.clone();
    let checked = move || selected.with(|set| set.contains(&slug));
    let slug = s.slug.clone();
    let cite = |r: &String| -> Option<String> {
        if s.figures.iter().any(|f| f.id == *r) {
            return Some(cite_number(r).to_owned());
        }
        member.iter().any(|m| m.id == *r).then(|| t.s("builder-cite-yours", "yours").to_owned())
    };
    let place: &[(&str, &dyn std::fmt::Display)] = &[("degree", &s.degree), ("city", &s.city), ("state", &s.state)];
    let meta = if s.notes.iter().any(|n| n == "home-state") {
        t.with("builder-school-meta-home", "{{degree}} \u{b7} {{city}}, {{state}} \u{b7} In your home state", place)
    } else {
        t.with("index-school-meta", "{{degree}} \u{b7} {{city}}, {{state}}", place)
    }
    .into_owned();
    let comparisons = (!s.comparisons.is_empty()).then(|| {
        let rows = s
            .comparisons
            .iter()
            .map(|c| {
                let ranked = c.mcat.as_ref().is_some_and(|m| m.yours_pct.is_some() || m.theirs_pct.is_some());
                if ranked {
                    view! {
                        <li class="medapp-srcrow">
                            <span>{comparison_text(c)}</span>
                            {percentile_source()}
                        </li>
                    }
                    .into_any()
                } else {
                    view! { <li>{comparison_text(c)}</li> }.into_any()
                }
            })
            .collect_view();
        view! { <ul class="medapp-build__compare">{rows}</ul> }
    });
    let reason = s.reason.as_ref().map(|reason| {
        let cites = reason.cites.iter().filter_map(cite).collect::<Vec<_>>().join(", ");
        view! {
            <p class="medapp-text">
                {reason.text.clone()}
                " "
                <span class="medapp-meta">{format!("[{cites}]")}</span>
            </p>
        }
    });
    let figures = if s.figures.is_empty() {
        view! {
            <p class="medapp-meta">
                {t.s("builder-no-figures", "No published class figures. See the school\u{2019}s Facts tab.")}
            </p>
        }
        .into_any()
    } else {
        view! {
            <ul class="medapp-build__figs" aria-label=t.s("builder-figures", "Figures used")>
                {s.figures.iter().map(|f| figure_row(f, &s.short_name)).collect_view()}
            </ul>
        }
        .into_any()
    };
    view! {
        <li class="medapp-item medapp-build__row">
            <div class="medapp-item__head">
                <label class="medapp-build__tick" for=id_for>
                    <input
                        id=id
                        type="checkbox"
                        class="medapp-check"
                        checked=true
                        prop:checked=checked
                        aria-label=t
                            .with("builder-include", "Include {{school}}", &[("school", &s.name)])
                            .into_owned()
                        on:change:target=move |e| toggle.run((slug.clone(), e.target().checked()))
                    />
                </label>
                <SchoolCrest slug=s.slug.clone() name=s.name.clone() size=40 />
                <div class="medapp-item__title">
                    <a href=format!("/med/{}?tab=facts", segment(&s.slug)) class="medapp-name">
                        {s.name.clone()}
                    </a>
                    <span class="medapp-build__label medapp-build__label--under">{label_text(&s.label)}</span>
                    <span class="medapp-meta">{meta}</span>
                </div>
                <span class="medapp-build__label medapp-build__label--side">{label_text(&s.label)}</span>
            </div>
            <div class="medapp-build__body">{comparisons} {reason} {figures}</div>
        </li>
    }
}

/// A built list, grouped by the label code computed (never the model): reach, target, likely, then the schools with not
/// enough published data.
fn result(res: &BuildRes, selected: RwSignal<HashSet<String>>, toggle: Callback<(String, bool)>) -> impl IntoView {
    let t = use_t("medschools");
    let removed = (res.notice.as_deref() == Some("removed-ungrounded")).then(|| {
        view! {
            <p class="medapp-meta" role="status">
                {t.s(
                    "builder-notice-removed",
                    "Some reasons were removed because a figure in them was not in the cited data.",
                )}
            </p>
        }
    });
    let missing = res.stats_missing.then(|| {
        view! {
            <p class="medapp-meta" role="status">
                {t.s("builder-stats-missing", "You have no MCAT or GPA saved, so nothing was compared.")}
                " "
                <a href="/med/stats" class="medapp-link">
                    {t.s("builder-add-stats", "Add your stats")}
                </a>
            </p>
        }
    });
    let unused = (!res.filters.unused.is_empty()).then(|| {
        let missions = res.filters.unused.iter().map(|m| mission_label(m)).collect::<Vec<_>>().join(", ");
        view! {
            <p class="medapp-meta">
                {t
                    .with(
                        "builder-unused",
                        "RMH has no public data on {{missions}}, so it did not choose any school.",
                        &[("missions", &missions)],
                    )
                    .into_owned()}
            </p>
        }
    });
    let groups = LABEL_ORDER
        .iter()
        .filter_map(|label| {
            let list: Vec<&School> = res.schools.iter().filter(|s| s.label == *label).collect();
            if list.is_empty() {
                return None;
            }
            let heading = format!("build-group-{label}");
            let labelled = heading.clone();
            Some(view! {
                <section class="medapp-build__group" aria-labelledby=labelled>
                    <div class="medapp-head__text">
                        <h2 id=heading class="medapp-h2">
                            {format!("{} ({})", label_text(label), list.len())}
                        </h2>
                        <p class="medapp-meta">{group_note(label)}</p>
                    </div>
                    <ul class="medapp-rows">
                        {list
                            .into_iter()
                            .map(|s| school_row(s, &res.member, selected, toggle))
                            .collect_view()}
                    </ul>
                </section>
            })
        })
        .collect_view();
    let yours = (!res.member.is_empty()).then(|| {
        let rows = res
            .member
            .iter()
            .map(|m| {
                let labels = m.for_labels.as_ref().map(|f| {
                    let score = if f.earlier.is_empty() {
                        f.score.to_string()
                    } else {
                        let latest = m.value.parse::<f64>().map_or_else(|_| m.value.clone(), |n| n.to_string());
                        weighted(&f.score.to_string(), &latest, &f.earlier)
                    };
                    let score = with_percentile(&score, f.percentile.as_ref());
                    let words = t
                        .with("builder-yours-mcat-labels", "MCAT used for labels: {{score}}", &[("score", &score)])
                        .into_owned();
                    view! {
                        <span class="medapp-srcrow">
                            <span>{words}</span>
                            {f.percentile.is_some().then(percentile_source)}
                        </span>
                    }
                });
                view! {
                    <li class="medapp-meta">{member_line(m)} {labels}</li>
                }
            })
            .collect_view();
        view! {
            <section class="medapp-build__group" aria-labelledby="build-yours">
                <h2 id="build-yours" class="medapp-h3">
                    {t.s("builder-yours", "Your figures used")}
                </h2>
                <ul class="medapp-build__yours">{rows}</ul>
            </section>
        }
    });
    view! { <div class="medapp-build">{removed} {missing} {unused} {groups} {yours}</div> }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_list_is_named_after_the_request() {
        assert_eq!(default_list_name("  20 schools\n in Texas "), "20 schools in Texas");
        let long = "a ".repeat(60);
        assert_eq!(default_list_name(&long), format!("{}a\u{2026}", "a ".repeat(28)));
        assert_eq!(cite_number("c2f13"), "13");
    }
}
