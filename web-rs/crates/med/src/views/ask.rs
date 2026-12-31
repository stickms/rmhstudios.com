//! `/med/ask` and the Ask panel (`ui/AskPage.tsx`, `ui/ask/`): a question about the public data, signed in only. Nothing
//! is sent until the member asks, each question costs one of their day's, and the answer lives in this page alone.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;
use site_ui::address::Address;
#[cfg(not(feature = "hydrate"))]
use site_ui::dates::{Day, Moment};
use site_ui::i18n::use_t;

use crate::app::use_med;
#[cfg(feature = "ssr")]
use crate::query::Cache;
use crate::query::use_query;
use crate::ui::{MedSignedOut, PageHead};
use crate::views::stats::refusal;
use crate::web::{self, Cancel, Failure, Refused};

pub const READY: bool = true;

const ASK: &str = "/api/medschools/me/ask";
const LIMIT: &str = "/api/medschools/me/qa-limit-request";
const THINK_KEY: &str = "rmh-medschool-ask-think";
/// As long as `api()` waits for a model's answer, and longer for a thinking one (`ai-budget.ts`).
pub(crate) const AI_TIMEOUT_MS: u32 = 60_000;
pub(crate) const THINK_TIMEOUT_MS: u32 = 97_000;
const QUESTION_MAX: usize = 400;
const QUESTION_MIN: usize = 3;
const NOTE_MAX: u32 = 500;

pub fn asks(_: &Address) -> Vec<String> {
    Vec::new()
}

pub fn member_asks(_: &Address) -> Vec<String> {
    vec![ASK.to_owned()]
}

#[cfg(feature = "ssr")]
pub fn head(_: &Address, _: &Cache) -> Option<site_ui::pages::Head> {
    Some(site_ui::pages::Head {
        title: "Ask the data | RMH Med Schools".into(),
        description: "Ask a question about med school admissions data. Answers cite the rows they use.".into(),
        path: "/med/ask".into(),
        hidden: true,
        ..Default::default()
    })
}

/// What a page needs before a question (`MedAskStatusRes`).
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AskStatus {
    pub configured: bool,
    pub tier: String,
    pub remaining_today: Option<u32>,
    pub daily_cap: Option<u32>,
    pub thinking_available: bool,
}

pub(crate) fn ask_status_path() -> String {
    ASK.to_owned()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AskRes {
    status: String,
    segments: Vec<Segment>,
    citations: Vec<Citation>,
    notice: Option<String>,
    decline: Option<String>,
    schools: Vec<School>,
    cycle_year: Option<i32>,
    mine: Option<Vec<Chance>>,
    #[serde(default)]
    thinking: bool,
}

#[derive(Deserialize)]
struct Segment {
    text: String,
    cites: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Citation {
    #[serde(rename = "ref")]
    id: String,
    label: String,
    source_name: String,
    school_slug: Option<String>,
    updated_at: Option<String>,
    href: String,
    source_href: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct School {
    slug: String,
    short_name: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Chance {
    school: School,
    program: String,
    status: String,
    complete_from: Option<String>,
    invited_on: Option<String>,
    as_of: Option<String>,
    basis: Option<u64>,
    #[serde(default)]
    points: Vec<Point>,
}

#[derive(Deserialize, Clone)]
struct Point {
    on: String,
    percent: f64,
}

/// A number in a first-strong isolate, so a right-to-left sentence keeps it where the translator put it.
pub(crate) fn iso(n: impl std::fmt::Display) -> String {
    format!("\u{2068}{n}\u{2069}")
}

/// `Dec 28, 2026` or `December 28, 2026`, of the UTC day of `at`.
pub(crate) fn full_day(at: &str, long: bool) -> String {
    let day = at.get(..10).unwrap_or(at);
    let midnight = format!("{day}T00:00:00Z");
    #[cfg(feature = "hydrate")]
    {
        let options = js_sys::Object::new();
        let month = if long { "long" } else { "short" };
        for (name, value) in [("year", "numeric"), ("month", month), ("day", "numeric"), ("timeZone", "UTC")] {
            let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
        }
        let date = js_sys::Date::new(&midnight.as_str().into());
        date.to_locale_date_string(site_ui::i18n::Locale::current().code, &options).into()
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let written = if long { Day::Long } else { Day::Medium };
        Moment::read(&midnight).map_or_else(|| day.to_owned(), |m| m.day(written))
    }
}

/// `percent` (0 to 100) as a whole percent in the page's language.
fn percent(value: f64) -> String {
    #[cfg(feature = "hydrate")]
    {
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"style".into(), &"percent".into());
        let _ = js_sys::Reflect::set(&options, &"maximumFractionDigits".into(), &0.into());
        let locales = js_sys::Array::of1(&site_ui::i18n::Locale::current().code.into());
        let format = js_sys::Intl::NumberFormat::new(&locales, &options).format();
        format
            .call1(&wasm_bindgen::JsValue::UNDEFINED, &(value / 100.0).into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| format!("{value:.0}%"))
    }
    #[cfg(not(feature = "hydrate"))]
    {
        format!("{value:.0}%")
    }
}

#[derive(Clone)]
enum Run {
    Idle,
    Pending { think: bool },
    Done { res: Arc<AskRes>, seconds: u32 },
    Failed(Refused),
}

#[component]
pub fn AskPage() -> impl IntoView {
    let t = use_t("medschools");
    // `?q=` only fills the field: control characters are spaces, at most 400 characters.
    let question: String = use_med()
        .address
        .with_untracked(|a| a.query("q").map(str::to_owned))
        .map(|q| q.chars().map(|c| if c.is_ascii_control() { ' ' } else { c }).collect::<String>())
        .map(|q| q.trim().chars().take(QUESTION_MAX).collect())
        .unwrap_or_default();
    let sub = view! {
        {t.s(
            "ask-intro",
            "Ask about schools, cycles, interviews or timing. Answers use only RMH\u{2019}s public data and cite the \
             rows they use.",
        )}
        " "
        <a href="/med" class="medapp-link">
            {t.s("ask-browse", "Browse schools")}
        </a>
    }
    .into_any();
    view! {
        <PageHead title=t.s("ask-title", "Ask the data") sub=sub />
        <div class="medapp-panel medapp-panel--padded max-w-3xl">
            <AskPanel initial_question=question />
        </div>
    }
}

/// The question, its answer and the request for a higher limit. `slug` pins a school (the school page's panel, with
/// `section` for its heading); without it the question names its schools. Signed out it is the sign-in prompt.
#[component]
pub fn AskPanel(
    #[prop(optional, into)] slug: Option<String>,
    #[prop(optional, into)] school_name: Option<String>,
    #[prop(optional)] section: bool,
    #[prop(optional, into)] initial_question: String,
) -> impl IntoView {
    let t = use_t("medschools");
    let med = use_med();
    if !med.signed_in() {
        let title = t.s("ask-signed-out-title", "Sign in to ask a question");
        let body = t.s("ask-signed-out-body", "Answers use RMH\u{2019}s public data. You need an account to ask.");
        let Some(slug) = slug else {
            return view! { <MedSignedOut title=title description=body /> }.into_any();
        };
        let back = format!("/med/{}#ask", site_ui::address::segment(&slug));
        let login = site_ui::address::href("/login", &[("callbackURL", Some(back.as_str()))]);
        return view! {
            <div class="medapp-panel medapp-empty-state" data-slot="med-signed-out">
                <h2 class="medapp-h2">{title}</h2>
                <p class="medapp-meta">{body}</p>
                <div class="medapp-actions">
                    <a href=login class="medapp-btn medapp-btn--primary" data-variant="primary">
                        {t.s("signed-out-action", "Sign in")}
                    </a>
                </div>
            </div>
        }
        .into_any();
    }

    let pinned = slug.is_some();
    let slug = StoredValue::new(slug);
    let status = use_query::<AskStatus>(|| Some(ASK.to_owned()));
    let question = RwSignal::new(initial_question);
    let run = RwSignal::new(Run::Idle);
    let think = RwSignal::new(false);
    // Which question is on its way; the answer to one the member took back is dropped.
    let asked = StoredValue::new(0_u32);
    let cancel = StoredValue::new_local(Cancel::default());
    // Read after mounting, so that both drawings agree.
    Effect::new(move |_| think.set(web::stored(THINK_KEY).as_deref() == Some("1")));

    let thinking_available = Memo::new(move |_| status.data.with(|s| s.as_ref().is_some_and(|s| s.thinking_available)));
    let configured = Memo::new(move |_| status.data.with(|s| s.as_ref().is_none_or(|s| s.configured)));
    let remaining = Memo::new(move |_| status.data.with(|s| s.as_ref().and_then(|s| s.remaining_today)));
    let cap = Memo::new(move |_| status.data.with(|s| s.as_ref().and_then(|s| s.daily_cap)));
    let tier = Memo::new(move |_| status.data.with(|s| s.as_ref().map(|s| s.tier.clone())));
    let pending = Memo::new(move |_| run.with(|r| matches!(r, Run::Pending { .. })));
    let can_ask = Memo::new(move |_| {
        configured.get()
            && remaining.get() != Some(0)
            && question.with(|q| q.trim().encode_utf16().count()) >= QUESTION_MIN
            && !pending.get()
    });
    let showing_suggestions = Memo::new(move |_| run.with(|r| matches!(r, Run::Idle | Run::Failed(_))));

    let ask = move || {
        if !can_ask.get_untracked() {
            return;
        }
        let thinking = thinking_available.get_untracked() && think.get_untracked();
        let mut body = json!({ "question": question.with_untracked(|q| q.trim().to_owned()) });
        if let Some(slug) = slug.get_value() {
            body["slug"] = slug.into();
        }
        if thinking {
            body["think"] = true.into();
        }
        asked.update_value(|n| *n += 1);
        let this = asked.get_value();
        let taken_back = Cancel::new();
        cancel.set_value(taken_back.clone());
        run.set(Run::Pending { think: thinking });
        let started = web::now();
        web::spawn(async move {
            let ms = if thinking { THINK_TIMEOUT_MS } else { AI_TIMEOUT_MS };
            let answer = web::post_abortable::<AskRes>(ASK, &body, ms, &taken_back).await;
            if asked.try_get_value() != Some(this) {
                return;
            }
            let seconds = ((web::now() - started) / 1000.0).round().max(0.0) as u32;
            run.set(match answer {
                Ok(res) => Run::Done { res: Arc::new(res), seconds },
                Err(error) => Run::Failed(error),
            });
            status.refetch();
        });
    };
    let take_back = move || {
        if !pending.get_untracked() {
            return;
        }
        asked.update_value(|n| *n += 1);
        cancel.with_value(Cancel::abort);
        run.set(Run::Idle);
    };

    let title = section.then(|| match &school_name {
        Some(school) => t.with("ask-heading-school", "Ask about {{school}}", &[("school", school)]).into_owned(),
        None => t.s("ask-heading", "Ask the data").to_owned(),
    });
    let unnamed = title.is_none().then(|| t.s("ask-heading", "Ask the data"));
    let used = move || question.with(|q| q.encode_utf16().count());
    let suggestions = suggestions(pinned);

    let outcome = move || match run.get() {
        Run::Idle => ().into_any(),
        Run::Pending { think } => view! { <Pending think=think /> }.into_any(),
        Run::Failed(error) => view! {
            <p class="medapp-text border-t border-app-border pt-3" role="alert">
                {error_text(&error)}
            </p>
        }
        .into_any(),
        Run::Done { res, seconds } => view! { <div class="arrive">{answer(&res, seconds)}</div> }.into_any(),
    };

    view! {
        <section
            id="ask"
            class="flex flex-col gap-3"
            aria-label=unnamed
        >
            {title.map(|title| view! { <h2 class="medapp-h2">{title}</h2> })}
            <form
                class="flex flex-col gap-2"
                on:submit=move |e| {
                    e.prevent_default();
                    ask();
                }
            >
                <label for="med-ask-question" class="medapp-label">
                    {t.s("ask-field-label", "Your question")}
                </label>
                <textarea
                    id="med-ask-question"
                    data-slot="med-textarea"
                    dir="auto"
                    class="medapp-field"
                    maxlength=QUESTION_MAX
                    rows="3"
                    aria-describedby="med-ask-count"
                    disabled=move || pending.get()
                    prop:value=move || question.get()
                    on:input:target=move |e| question.set(e.target().value())
                >
                    {question.get_untracked()}
                </textarea>
                {move || {
                    thinking_available
                        .get()
                        .then(|| {
                            view! {
                                <div class="flex items-start gap-3">
                                    <button
                                        type="button"
                                        role="switch"
                                        id="med-ask-think"
                                        class="medapp-switch"
                                        data-slot="med-switch"
                                        aria-checked=move || think.get().to_string()
                                        aria-labelledby="med-ask-think-label"
                                        aria-describedby="med-ask-think-help"
                                        disabled=move || pending.get()
                                        on:click=move |_| {
                                            let on = !think.get_untracked();
                                            think.set(on);
                                            web::store(THINK_KEY, Some(if on { "1" } else { "0" }));
                                        }
                                    ></button>
                                    <div class="flex min-w-0 flex-col">
                                        <span id="med-ask-think-label" class="medapp-label">
                                            {t.s("ask-think-label", "Think it through")}
                                        </span>
                                        <span id="med-ask-think-help" class="medapp-meta">
                                            {t
                                                .s(
                                                    "ask-think-help-90s",
                                                    "Slower, more careful answer. Can take up to a minute and a half.",
                                                )}
                                        </span>
                                    </div>
                                </div>
                            }
                        })
                }}
                <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
                    <button
                        type="submit"
                        data-slot="med-button"
                        data-variant="primary"
                        class="medapp-btn medapp-btn--primary"
                        aria-busy=move || pending.get().then_some("true")
                        disabled=move || pending.get() || !can_ask.get()
                    >
                        {t.s("ask-submit", "Ask")}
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
                    <p id="med-ask-count" class="medapp-meta ms-auto">
                        {move || {
                            t.with(
                                    "ask-char-count",
                                    "{{n}} of {{max}}",
                                    &[("n", &iso(used())), ("max", &iso(QUESTION_MAX))],
                                )
                                .into_owned()
                        }}
                    </p>
                </div>
                {move || {
                    if tier.get().as_deref() == Some("admin") {
                        Some(t.s("ask-admin-unlimited", "Admin: no daily limit").to_owned())
                    } else {
                        remaining
                            .get()
                            .zip(cap.get())
                            .map(|(n, cap)| {
                                t.with(
                                        "ask-remaining",
                                        "{{n}} of {{cap}} questions left today",
                                        &[("n", &iso(n)), ("cap", &iso(cap))],
                                    )
                                    .into_owned()
                            })
                    }
                        .map(|words| view! { <p class="medapp-meta" data-testid="ask-remaining">{words}</p> })
                }}
                {move || {
                    (!configured.get())
                        .then(|| {
                            view! {
                                <p class="medapp-meta" role="status">
                                    {t.s("ask-unconfigured", "Questions are not available right now.")}
                                </p>
                            }
                        })
                }}
                <p class="medapp-meta">
                    {t.s(
                        "ask-privacy",
                        "Your question is sent to our AI provider to write the answer. RMH does not keep it.",
                    )}
                </p>
                <div hidden=move || !showing_suggestions.get()>
                    <p class="medapp-label mt-2">{t.s("ask-suggest-heading", "Try one")}</p>
                    <ul class="medapp-list mt-1">
                        {suggestions
                            .into_iter()
                            .map(|text| {
                                view! {
                                    <li class="medapp-list__pick">
                                        <button
                                            type="button"
                                            class="medapp-pick medapp-text"
                                            disabled=move || pending.get()
                                            on:click=move |_| question.set(text.to_owned())
                                        >
                                            {text}
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </div>
            </form>
            <LimitRequest tier=tier />
            {outcome}
        </section>
    }
    .into_any()
}

/// The starter questions: a school's panel needs no name, the Ask page names one.
fn suggestions(pinned: bool) -> Vec<&'static str> {
    let t = use_t("medschools");
    if pinned {
        return vec![
            t.s("ask-suggest-interviews", "How many interviews has this school reported this cycle?"),
            t.s("ask-suggest-stats", "What are the MCAT and GPA medians?"),
            t.s("ask-suggest-timing", "When do interview invitations usually go out?"),
        ];
    }
    vec![
        t.s("ask-suggest-page-interviews", "How many interviews has Duke reported this cycle?"),
        t.s("ask-suggest-page-stats", "What are the MCAT and GPA medians at Emory?"),
        t.s("ask-suggest-page-timing", "When do interview invitations usually go out at Duke?"),
        t.s("ask-suggest-compare", "Compare reported interviews at Duke and Emory."),
        t.s("ask-suggest-format", "Which Texas schools use MMI interviews?"),
    ]
}

fn error_text(error: &Refused) -> String {
    let t = use_t("medschools");
    let said = refusal(&Failure { status: error.status, message: error.message.clone() });
    let base = said.trim_end_matches(['.', '\u{3002}']);
    let after = match error.code.as_deref() {
        Some("MEDSCHOOLS_QA_DAILY_CAP") => t.s("ask-cap-reset", "Questions reset at 00:00 UTC."),
        // The busy sentence already says when to try again.
        Some("MEDSCHOOLS_QA_BUSY") => return format!("{base}."),
        Some("MEDSCHOOLS_QA_PAUSED" | "AI_UNAVAILABLE") => {
            t.s("ask-retry-later", "Your question is kept. Try again in a few minutes.")
        }
        _ => t.s("ask-retry", "Your question is kept. Try again."),
    };
    format!("{base}. {after}")
}

/// The wait: a status line, seconds for a thinking question, and still blocks the shape of an answer.
#[component]
fn Pending(think: bool) -> impl IntoView {
    let t = use_t("medschools");
    let elapsed = RwSignal::new(0_u32);
    #[cfg(feature = "hydrate")]
    if think {
        let started = web::now();
        let every = std::time::Duration::from_secs(1);
        if let Ok(timer) =
            set_interval_with_handle(move || elapsed.set(((web::now() - started) / 1000.0) as u32), every)
        {
            on_cleanup(move || timer.clear());
        }
    }
    view! {
        <div role="status" aria-busy="true" class="mt-6">
            <p class="medapp-meta">
                {move || {
                    if think {
                        t.with("ask-pending-thinking", "Thinking\u{2026} {{n}} s", &[("n", &iso(elapsed.get()))])
                            .into_owned()
                    } else {
                        t.s("ask-pending", "Checking the data. This takes a few seconds.").to_owned()
                    }
                }}
            </p>
            <div aria-hidden="true" class="mt-2 border-t border-app-border">
                {(0..3)
                    .map(|_| {
                        view! {
                            <div class="flex flex-col gap-2 border-b border-app-border py-3">
                                <span class="medapp-skeleton h-4 w-full"></span>
                                <span class="medapp-skeleton h-4 w-2/3"></span>
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

/// "Need more questions?" (`LimitRequest.tsx`). An admin and a paying member never see it.
#[component]
fn LimitRequest(tier: Memo<Option<String>>) -> impl IntoView {
    let t = use_t("medschools");
    let hidden = Memo::new(move |_| matches!(tier.get().as_deref(), None | Some("admin" | "member")));
    let state = use_query::<LimitState>(move || (!hidden.get()).then(|| LIMIT.to_owned()));
    let note = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let submit = move || {
        if busy.get_untracked() {
            return;
        }
        let typed = note.with_untracked(|n| n.trim().to_owned());
        let body = if typed.is_empty() { json!({}) } else { json!({ "note": typed }) };
        busy.set(true);
        web::spawn(async move {
            match web::send::<LimitState>("POST", LIMIT, &body).await {
                Ok(res) => {
                    state.data.set(Some(Arc::new(res)));
                    note.set(String::new());
                    web::toast(t.s("ask-limit-sent", "Request sent"), false);
                }
                Err(error) => {
                    web::toast(refusal(&error), true);
                    state.refetch();
                }
            }
            busy.set(false);
        });
    };
    move || {
        let s = state.data.get().filter(|s| !hidden.get() && s.state != "not-needed")?;
        let reply = s.admin_note.as_deref().filter(|note| !note.is_empty()).map(|note| {
            view! { <p class="medapp-meta">{t.with("ask-limit-reply", "Reply: {{note}}", &[("note", &note)])}</p> }
        });
        let body = match s.state.as_str() {
            "pending" => view! {
                <p class="medapp-text" role="status">
                    {t.s("ask-limit-pending", "Your request for a higher limit is waiting for review.")}
                </p>
            }
            .into_any(),
            "approved" => view! {
                <p class="medapp-text" role="status">
                    {t.s("ask-limit-approved", "Your higher limit is on.")}
                </p>
                {reply}
            }
            .into_any(),
            "declined" => {
                let date = s.reapply_on.as_deref().map(|at| full_day(at, false)).unwrap_or_default();
                view! {
                    <p class="medapp-text" role="status">
                        {t
                            .with(
                                "ask-limit-declined",
                                "Your request for a higher limit was not approved. You can ask again on {{date}}.",
                                &[("date", &date)],
                            )}
                    </p>
                    {reply}
                }
                .into_any()
            }
            _ => view! {
                <form
                    class="flex flex-col gap-2"
                    on:submit=move |e| {
                        e.prevent_default();
                        submit();
                    }
                >
                    <label for="med-ask-limit" class="medapp-label">
                        {t.s("ask-limit-heading", "Need more questions? Request a higher limit")}
                    </label>
                    <textarea
                        id="med-ask-limit"
                        data-slot="med-textarea"
                        dir="auto"
                        class="medapp-field"
                        maxlength=NOTE_MAX
                        rows="2"
                        placeholder=t.s("ask-limit-note", "Why do you need more? (optional)")
                        aria-label=t.s("ask-limit-note-label", "Reason for a higher limit (optional)")
                        disabled=move || busy.get()
                        prop:value=move || note.get()
                        on:input:target=move |e| note.set(e.target().value())
                    ></textarea>
                    <div>
                        <button
                            type="submit"
                            data-slot="med-button"
                            data-variant="secondary"
                            class="medapp-btn"
                            aria-busy=move || busy.get().then_some("true")
                            disabled=move || busy.get()
                        >
                            {t.s("ask-limit-submit", "Submit")}
                        </button>
                    </div>
                </form>
            }
            .into_any(),
        };
        Some(view! {
            <div class="medapp-subrule flex flex-col gap-2" data-testid="ask-limit-request">
                {body}
            </div>
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LimitState {
    state: String,
    admin_note: Option<String>,
    reapply_on: Option<String>,
}

/// What the member reads after a question (`AnswerView.tsx`).
fn answer(res: &AskRes, seconds: u32) -> impl IntoView {
    let t = use_t("medschools");
    let number_of = |id: &str| res.citations.iter().position(|c| c.id == id).map(|at| at + 1);
    let decline = res.decline.as_deref();
    let empty = if !res.segments.is_empty() {
        None
    } else if res.status == "no-school" || decline == Some("name-a-school") {
        Some(t.s("ask-empty-no-school", "Name a school, or ask from its page."))
    } else if res.status == "declined" || decline == Some("out-of-scope") {
        Some(t.s(
            "ask-empty-declined",
            "I answer questions about reported admissions data. I cannot estimate your chance of admission.",
        ))
    } else if decline == Some("ungrounded") {
        Some(t.s(
            "ask-empty-ungrounded",
            "I could not match an answer to RMH data. Try a question about one school\u{2019}s figures.",
        ))
    } else if res.mine.is_some() {
        // `mine` can be the whole answer.
        None
    } else {
        Some(t.s("ask-empty-no-data", "RMH has no data for this question."))
    };
    let notice = match res.notice.as_deref() {
        Some("mine-unavailable") => Some(t.s(
            "ask-notice-mine-unavailable",
            "Your own estimate could not be loaded just now. Try again, or open My tracker.",
        )),
        Some("removed-ungrounded") => Some(t.s(
            "ask-notice-removed",
            "Some statements were removed because their figures could not be matched to the data.",
        )),
        Some("thin") => {
            Some(t.s("ask-notice-thin", "RMH has little data on this yet, so the answer may be incomplete."))
        }
        _ => None,
    };
    let member_reported = !res.segments.is_empty() && res.citations.iter().any(|c| c.label == "Interview question");
    let used = (!res.schools.is_empty()).then(|| {
        let schools = res.schools.iter().map(|s| s.short_name.as_str()).collect::<Vec<_>>().join(", ");
        match res.cycle_year {
            Some(year) => {
                let cycle = format!("\u{2066}{}\u{2013}{year}\u{2069}", year - 1);
                t.with(
                    "ask-used-cycle",
                    "Based on {{schools}} \u{b7} {{cycle}}",
                    &[("schools", &schools), ("cycle", &cycle)],
                )
                .into_owned()
            }
            None => t.with("ask-used", "Based on {{schools}}", &[("schools", &schools)]).into_owned(),
        }
    });
    let segments = res
        .segments
        .iter()
        .map(|segment| {
            let mut numbers: Vec<usize> = segment.cites.iter().filter_map(|r| number_of(r)).collect();
            numbers.sort_unstable();
            numbers.dedup();
            let sources = (!numbers.is_empty()).then(|| {
                view! {
                    <p class="medapp-meta mt-1 flex flex-wrap items-center gap-x-1">
                        <span>{t.s("ask-segment-sources", "Sources:")}</span>
                        {numbers
                            .into_iter()
                            .map(|n| {
                                view! {
                                    <a
                                        href=format!("#cite-{n}")
                                        aria-label=t
                                            .with("ask-segment-source-n", "Source {{n}}", &[("n", &n)])
                                            .into_owned()
                                        class="inline-flex items-center justify-center underline pointer-coarse:min-h-11 pointer-coarse:min-w-11"
                                    >
                                        {n}
                                    </a>
                                }
                            })
                            .collect_view()}
                    </p>
                }
            });
            view! {
                <li>
                    <p class="medapp-text" dir="auto">
                        {segment.text.clone()}
                    </p>
                    {sources}
                </li>
            }
        })
        .collect_view();
    view! {
        <div data-ask-status=res.status.clone() data-testid="ask-answer">
            {(!res.segments.is_empty()).then(|| view! { <ol class="medapp-list">{segments}</ol> })}
            {empty.map(|words| view! { <p class="medapp-text py-3">{words}</p> })}
            {notice.map(|words| view! { <p class="medapp-meta mt-2">{words}</p> })}
            {res
                .thinking
                .then(|| {
                    view! {
                        <p class="medapp-meta mt-1" data-testid="ask-thought">
                            {t.with("ask-thought-for", "Thought for {{n}} s", &[("n", &iso(seconds))])}
                        </p>
                    }
                })}
            {member_reported
                .then(|| {
                    view! {
                        <p class="medapp-meta mt-1">
                            {t
                                .s(
                                    "ask-notice-member-reported",
                                    "Interview questions and comments are reported by members. RMH checks the figures in an answer, not what members wrote.",
                                )}
                        </p>
                    }
                })}
            {used.map(|words| view! { <p class="medapp-meta mt-1">{words}</p> })}
            {res.mine.as_deref().map(my_chance)}
            {citations(res)}
        </div>
    }
}

/// The member's own invite-timing estimate, beside the answer and never part of it (`MyChance.tsx`).
fn my_chance(mine: &[Chance]) -> impl IntoView {
    let t = use_t("medschools");
    let shown: Vec<&Chance> = mine.iter().filter(|c| c.status != "closed").collect();
    let rows = shown
        .iter()
        .map(|c| {
            let twice = shown.iter().filter(|o| o.school.slug == c.school.slug).count() > 1;
            let label = if twice {
                let program = match c.program.as_str() {
                    "PHD" => t.s("ask-mine-phd", "Combined degree"),
                    _ => t.s("ask-mine-reg", "Regular"),
                };
                t.with(
                    "ask-mine-school-program",
                    "{{school}} \u{b7} {{program}}",
                    &[("school", &c.school.short_name), ("program", &program)],
                )
                .into_owned()
            } else {
                c.school.short_name.clone()
            };
            view! {
                <div class="mt-2">
                    <p class="medapp-label">{label}</p>
                    {chance_line(c)}
                </div>
            }
        })
        .collect_view();
    let none = shown.is_empty().then(|| {
        view! {
            <p class="medapp-text mt-2">
                {t.s("ask-mine-none", "You have no open application at this school.")}
                " "
                <a href="/med/tracker" class="medapp-link">
                    {t.s("ask-mine-add", "Add this school to your tracker")}
                </a>
            </p>
        }
    });
    view! {
        <section class="mt-6" aria-labelledby="ask-mine-heading">
            <h3 id="ask-mine-heading" class="medapp-h3">
                {t.s("ask-mine-heading", "Your estimate")}
            </h3>
            {none}
            {rows}
        </section>
    }
}

/// One application's invite chance (`tracker/ChanceLine.tsx`).
fn chance_line(chance: &Chance) -> Option<AnyView> {
    use crate::ui::when::{number, utc_day};
    let t = use_t("medschools");
    let isolated_day = |on: &str| iso(utc_day(on));
    let mut lead = None;
    let mut horizons = Vec::new();
    let line: Option<String> = match chance.status.as_str() {
        "estimate" => {
            lead = Some(t.s("chance-lead", "If you have not heard by today, the chance of an interview invite:"));
            horizons = chance
                .points
                .iter()
                .map(|p| {
                    t.with(
                        "chance-horizon",
                        "by {{date}} \u{b7} {{percent}}",
                        &[("percent", &iso(percent(p.percent))), ("date", &isolated_day(&p.on))],
                    )
                    .into_owned()
                })
                .collect();
            chance.as_of.as_deref().zip(chance.basis).map(|(as_of, basis)| {
                t.with(
                    "chance-basis",
                    "Estimate as of {{date}}, from at least {{n}} members' applications at this school.",
                    &[("date", &utc_day(as_of)), ("n", &number(basis))],
                )
                .into_owned()
            })
        }
        "thin" => Some(
            t.s(
                "chance-thin",
                "Not enough data yet for an estimate here. It needs at least 20 members at this school.",
            )
            .to_owned(),
        ),
        "no-complete" => Some(
            t.s(
                "chance-no-complete-or-secondary",
                "Add the date your application was complete, or the date you submitted the secondary, to see an \
                 estimate.",
            )
            .to_owned(),
        ),
        "not-complete-yet" => Some(
            if chance.complete_from.as_deref() == Some("secondary-submitted") {
                t.s(
                    "chance-not-complete-yet-secondary",
                    "The secondary submitted date is still ahead. The estimate starts once it has passed.",
                )
            } else {
                t.s(
                    "chance-not-complete-yet",
                    "The complete date is still ahead. The estimate starts once it has passed.",
                )
            }
            .to_owned(),
        ),
        "invited" => {
            let date = chance.invited_on.as_deref().map(utc_day).unwrap_or_default();
            Some(t.with("chance-invited", "Invited on {{date}}.", &[("date", &date)]).into_owned())
        }
        "beyond" => Some(
            t.s("chance-beyond", "Too few comparable applications are still waiting at this point for an estimate.")
                .to_owned(),
        ),
        _ => None,
    };
    if line.is_none() && horizons.is_empty() {
        return None;
    }
    Some(
        view! {
            <div class="medapp-aside" data-chance=chance.status.clone()>
                {lead.map(|lead| view! { <p class="medapp-meta">{lead}</p> })}
                {(!horizons.is_empty())
                    .then(|| {
                        view! {
                            <ul class="medapp-horizons">
                                {horizons.into_iter().map(|h| view! { <li>{h}</li> }).collect_view()}
                            </ul>
                        }
                    })}
                {line.map(|line| view! { <p class="medapp-meta">{line}</p> })}
            </div>
        }
        .into_any(),
    )
}

/// The rows an answer used, numbered as the response lists them (`Citations.tsx`).
fn citations(res: &AskRes) -> Option<impl IntoView + use<>> {
    let t = use_t("medschools");
    if res.citations.is_empty() {
        return None;
    }
    let rows = res
        .citations
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let n = i + 1;
            let school = res
                .schools
                .iter()
                .find(|s| Some(s.slug.as_str()) == c.school_slug.as_deref())
                .map(|s| s.short_name.clone());
            let when = match &c.updated_at {
                Some(at) => {
                    let date = iso(full_day(at, false));
                    let counts = ["Applicant statistics", "Reported events", "Cycle history"];
                    let (key, english) = if counts.contains(&c.label.as_str()) {
                        ("ask-source-refreshed", "source refreshed {{date}}")
                    } else {
                        ("ask-source-updated", "updated {{date}}")
                    };
                    t.with(key, english, &[("date", &date)]).into_owned()
                }
                None => t.s("ask-source-unknown", "update time unknown").to_owned(),
            };
            let label = match c.label.as_str() {
                "Applicant statistics" => t.s("ask-label-stats", "Applicant statistics").to_owned(),
                "Interview profile" => t.s("ask-label-profile", "Interview profile").to_owned(),
                "Interview question" => t.s("ask-label-question", "Interview question").to_owned(),
                "Reported events" => t.s("ask-label-events", "Reported events").to_owned(),
                "Cycle history" => t.s("ask-label-history", "Cycle history").to_owned(),
                "Forecast" => t.s("ask-label-forecast", "Forecast").to_owned(),
                other => other.to_owned(),
            };
            let meta = [school.unwrap_or_default(), c.source_name.clone(), when]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" \u{b7} ");
            let external = c.source_href.clone().map(|href| {
                view! {
                    <a
                        href=href
                        target="_blank"
                        rel="noopener noreferrer"
                        class="inline-flex items-center underline pointer-coarse:min-h-11"
                    >
                        {t.with("ask-source-external", "View at {{source}}", &[("source", &c.source_name)])}
                    </a>
                }
            });
            view! {
                <li id=format!("cite-{n}")>
                    <p class="medapp-text font-medium">
                        <span class="medapp-meta">{n}</span>
                        " "
                        {label}
                    </p>
                    <p class="medapp-meta mt-1 wrap-anywhere">{meta}</p>
                    <p class="medapp-text mt-1 flex flex-wrap gap-x-4">
                        <a href=c.href.clone() class="inline-flex items-center underline pointer-coarse:min-h-11">
                            {t.s("ask-source-open", "Open on RMH")}
                        </a>
                        {external}
                    </p>
                </li>
            }
        })
        .collect_view();
    Some(view! {
        <section class="mt-6" aria-labelledby="ask-sources-heading">
            <h3 id="ask-sources-heading" class="medapp-label">
                {t.s("ask-sources-heading", "Sources")}
            </h3>
            <ol class="medapp-list mt-1">{rows}</ol>
        </section>
    })
}
