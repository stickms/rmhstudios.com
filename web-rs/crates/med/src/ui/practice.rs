//! Practice mode (`ui/practice/*`, `engine/practice.ts`): one question at a time, a countdown the member controls, a
//! notes box and the follow-up generator. Notes stay in the page: they are sent only in a follow-up request the member
//! asks for. Also `OptionGroup` (`ui/OptionGroup.tsx`), which the countdown's length is chosen with.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::i18n::{Locale, use_t};
use site_ui::icons::{Icon, icon};

use crate::app::use_med;
use crate::query::use_query;
use crate::web::{self, Cancel};

/* ------------------------- the option group ------------------------- */

/// The option an arrow key lands on from `index`, wrapping. Left and right swap in a right-to-left row.
fn next_option(key: &str, index: usize, count: usize, rtl: bool) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let forward = if rtl { "ArrowLeft" } else { "ArrowRight" };
    let back = if rtl { "ArrowRight" } else { "ArrowLeft" };
    match key {
        k if k == forward || k == "ArrowDown" => Some((index + 1) % count),
        k if k == back || k == "ArrowUp" => Some((index + count - 1) % count),
        "Home" => Some(0),
        "End" => Some(count - 1),
        _ => None,
    }
}

/// A single-select button group: a radiogroup with one tab stop, whose arrows move and select.
#[component]
pub fn OptionGroup(
    #[prop(into)] label: String,
    #[prop(into)] value: Signal<String>,
    options: Vec<(String, String)>,
    #[prop(into)] on_change: Callback<String>,
) -> impl IntoView {
    let group = NodeRef::<leptos::html::Div>::new();
    let values = StoredValue::new(options.iter().map(|o| o.0.clone()).collect::<Vec<_>>());
    let selected = move || values.with_value(|v| v.iter().position(|x| value.with(|now| now == x)).unwrap_or(0));
    let keys = move |e: leptos::ev::KeyboardEvent| {
        let count = values.with_value(Vec::len);
        let rtl = Locale::current().dir() == "rtl";
        let Some(next) = next_option(&e.key(), selected(), count, rtl) else { return };
        e.prevent_default();
        let Some(chosen) = values.with_value(|v| v.get(next).cloned()) else { return };
        on_change.run(chosen);
        #[cfg(feature = "hydrate")]
        if let Some(group) = group.get_untracked()
            && let Ok(all) = group.query_selector_all("[role=\"radio\"]")
            && let Some(node) = all.item(next as u32)
        {
            use wasm_bindgen::JsCast;
            if let Ok(button) = node.dyn_into::<web_sys::HtmlElement>() {
                let _ = button.focus();
            }
        }
    };
    view! {
        <div node_ref=group role="radiogroup" aria-label=label class="medapp-chips" on:keydown=keys>
            {options
                .into_iter()
                .enumerate()
                .map(|(i, (option, text))| {
                    view! {
                        <button
                            type="button"
                            role="radio"
                            aria-checked=move || (selected() == i).to_string()
                            tabindex=move || if selected() == i { "0" } else { "-1" }
                            class="medapp-chip"
                            on:click=move |_| on_change.run(option.clone())
                        >
                            {text}
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

/* ------------------------- the countdown and the picking ------------------------- */

const SECONDS: [u32; 3] = [60, 120, 180];
const NOTES_MAX: u32 = 2000;
/// `AI_TIMEOUT_MS`, and `QA_THINK_CLIENT_TIMEOUT_MS` with thinking on.
const AI_TIMEOUT_MS: u32 = 60_000;
const THINK_TIMEOUT_MS: u32 = 97_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Idle,
    Running,
    Paused,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Timer {
    status: Status,
    duration: u32,
    remaining: u32,
}

#[derive(Clone, Copy)]
enum Act {
    Start,
    Pause,
    Reset,
    Tick,
    Duration(u32),
}

fn fresh(duration: u32) -> Timer {
    Timer { status: Status::Idle, duration, remaining: duration }
}

fn step(s: Timer, act: Act) -> Timer {
    match act {
        // A finished timer needs a reset first.
        Act::Start if matches!(s.status, Status::Idle | Status::Paused) => Timer { status: Status::Running, ..s },
        Act::Pause if s.status == Status::Running => Timer { status: Status::Paused, ..s },
        Act::Reset => fresh(s.duration),
        Act::Tick if s.status == Status::Running => {
            let remaining = s.remaining.saturating_sub(1);
            let status = if remaining == 0 { Status::Done } else { s.status };
            Timer { remaining, status, ..s }
        }
        Act::Duration(seconds) => fresh(seconds),
        _ => s,
    }
}

fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A random index, never `current` when there is another. `random` is in `[0, 1)`.
pub fn pick_random(count: usize, current: Option<usize>, random: f64) -> Option<usize> {
    if count <= 1 {
        return (count == 1).then_some(0);
    }
    let current = current.filter(|c| *c < count);
    let pool = count - usize::from(current.is_some());
    let r = ((random * pool as f64) as usize).min(pool - 1);
    Some(match current {
        Some(current) if r >= current => r + 1,
        _ => r,
    })
}

/// The next index, wrapping; from none it is the first.
pub fn pick_next(count: usize, current: Option<usize>) -> Option<usize> {
    (count > 0).then(|| current.filter(|c| *c < count).map_or(0, |c| (c + 1) % count))
}

fn random() -> f64 {
    #[cfg(feature = "hydrate")]
    return js_sys::Math::random();
    #[cfg(not(feature = "hydrate"))]
    0.0
}

fn tick(timer: RwSignal<Timer>, run: StoredValue<u32>, this: u32) {
    web::later(1000, move || {
        if run.try_get_value() != Some(this) {
            return;
        }
        let _ = timer.try_update(|t| *t = step(*t, Act::Tick));
        if timer.try_get_untracked().is_some_and(|t| t.status == Status::Running) {
            tick(timer, run, this);
        }
    });
}

/// The countdown. It starts only when the member presses Start and changes once a second with no animation.
#[component]
pub fn PracticeTimer(#[prop(into)] reset_key: Signal<String>) -> impl IntoView {
    let t = use_t("medschools");
    let timer = RwSignal::new(fresh(120));
    let run = StoredValue::new(0_u32);
    let act = move |a: Act| {
        let before = timer.get_untracked();
        let next = step(before, a);
        timer.set(next);
        // Each start is a chain of its own; anything else ends the chain.
        if next.status != before.status {
            run.update_value(|n| *n += 1);
            if next.status == Status::Running {
                tick(timer, run, run.get_value());
            }
        }
    };
    // A new question starts a fresh clock.
    let asked = Memo::new(move |_| reset_key.get());
    Effect::new(move || {
        asked.track();
        act(Act::Reset);
    });
    on_cleanup(move || {
        run.try_update_value(|n| *n += 1);
    });
    let options = SECONDS
        .iter()
        .map(|n| {
            let label = t.count("practice-minutes", "{{count}} minute", "{{count}} minutes", (*n / 60) as usize);
            (n.to_string(), label.into_owned())
        })
        .collect::<Vec<_>>();
    view! {
        <div class="medapp-section medapp-timer">
            <OptionGroup
                label=t.s("practice-length-label", "Time to answer")
                value=Signal::derive(move || timer.get().duration.to_string())
                options=options
                on_change=Callback::new(move |v: String| {
                    if let Ok(seconds) = v.parse() {
                        act(Act::Duration(seconds));
                    }
                })
            />
            <p
                class="medapp-clock"
                role="timer"
                aria-label=t.s("practice-clock-label", "Time left")
                data-status=move || match timer.get().status {
                    Status::Idle => "idle",
                    Status::Running => "running",
                    Status::Paused => "paused",
                    Status::Done => "done",
                }
            >
                {move || clock(timer.get().remaining)}
            </p>
            <div class="medapp-actions">
                {move || {
                    let status = timer.get().status;
                    if status == Status::Running {
                        view! {
                            <button type="button" class="medapp-btn" on:click=move |_| act(Act::Pause)>
                                {t.s("practice-pause", "Pause")}
                            </button>
                        }
                            .into_any()
                    } else {
                        let label = if status == Status::Paused {
                            t.s("practice-resume", "Resume")
                        } else {
                            t.s("practice-start", "Start")
                        };
                        view! {
                            <button
                                type="button"
                                class="medapp-btn medapp-btn--primary"
                                disabled=status == Status::Done
                                on:click=move |_| act(Act::Start)
                            >
                                {label}
                            </button>
                        }
                            .into_any()
                    }
                }}
                <button
                    type="button"
                    class="medapp-btn medapp-btn--tertiary"
                    disabled=move || timer.get().status == Status::Idle
                    on:click=move |_| act(Act::Reset)
                >
                    {t.s("practice-reset", "Reset")}
                </button>
                <span role="status" class="medapp-meta">
                    {move || (timer.get().status == Status::Done).then(|| t.s("practice-done", "Time is up."))}
                </span>
            </div>
        </div>
    }
}

/* ------------------------- follow-ups ------------------------- */

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AskStatus {
    configured: bool,
    remaining_today: Option<u32>,
    thinking_available: bool,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Followups {
    followups: Vec<String>,
    remaining_today: Option<u32>,
}

#[derive(serde::Serialize)]
struct FollowupsBody {
    question: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    slug: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    think: Option<bool>,
}

/// "Suggest follow-ups": what an interviewer might ask next. One suggestion takes one of the day's Q&A questions.
/// Signed out it says to sign in and sends nothing.
#[component]
pub fn FollowupsSection(
    #[prop(into)] question: Signal<String>,
    #[prop(into)] notes: Signal<String>,
    #[prop(optional_no_strip)] slug: Option<String>,
) -> impl IntoView {
    let t = use_t("medschools");
    let med = use_med();
    if !med.signed_in() {
        return view! {
            <p class="medapp-meta">{t.s("practice-followups-signed-out", "Sign in to get follow-up questions.")}</p>
        }
        .into_any();
    }
    let status = use_query::<AskStatus>(|| Some("/api/medschools/me/ask".to_owned()));
    let think = RwSignal::new(false);
    let pending = RwSignal::new(false);
    let answer = RwSignal::new(None::<Followups>);
    let failed = RwSignal::new(None::<String>);
    let slug = StoredValue::new(slug);
    let thinking = move || status.data.get().is_some_and(|s| s.thinking_available);
    let remaining = move || {
        answer.get().and_then(|a| a.remaining_today).or_else(|| status.data.get().and_then(|s| s.remaining_today))
    };
    let configured = move || status.data.get().is_none_or(|s| s.configured);
    let submit = move |_| {
        if pending.get_untracked() {
            return;
        }
        let think_now = status.data.get_untracked().is_some_and(|s| s.thinking_available) && think.get_untracked();
        let body = FollowupsBody {
            question: question.get_untracked(),
            notes: Some(notes.get_untracked().trim().to_owned()).filter(|n| !n.is_empty()),
            slug: slug.get_value(),
            think: think_now.then_some(true),
        };
        pending.set(true);
        failed.set(None);
        web::spawn(async move {
            let ms = if think_now { THINK_TIMEOUT_MS } else { AI_TIMEOUT_MS };
            let said =
                web::post_abortable::<Followups>("/api/medschools/me/interview/followups", &body, ms, &Cancel::new())
                    .await;
            match said {
                Ok(data) => {
                    let _ = answer.try_set(Some(data));
                }
                Err(error) => {
                    let words = error
                        .message
                        .unwrap_or_else(|| use_t("errors").s("generic", "Something went wrong").to_owned());
                    let _ = answer.try_set(None);
                    let _ = failed.try_set(Some(words));
                }
            }
            let _ = pending.try_set(false);
            status.refetch();
        });
    };
    view! {
        <section class="medapp-section" aria-labelledby="medapp-followups-h">
            <h3 id="medapp-followups-h" class="medapp-h3">
                {t.s("practice-followups-title", "Follow-up questions")}
            </h3>
            <p class="medapp-meta">
                {t
                    .s(
                        "practice-followups-help",
                        "The model suggests what an interviewer might ask next. Your question and notes are sent for this one request and are not stored. Each suggestion uses one of your daily questions.",
                    )}
            </p>
            {move || {
                thinking()
                    .then(|| {
                        view! {
                            <div class="medapp-controls">
                                <button
                                    type="button"
                                    role="switch"
                                    aria-checked=move || think.get().to_string()
                                    disabled=move || pending.get()
                                    aria-labelledby="medapp-followups-think"
                                    data-slot="med-switch"
                                    class="medapp-switch"
                                    on:click=move |_| think.update(|v| *v = !*v)
                                ></button>
                                <span id="medapp-followups-think" class="medapp-label">
                                    {t.s("ask-think-label", "Think it through")}
                                </span>
                            </div>
                        }
                    })
            }}
            <div class="medapp-controls">
                <button
                    type="button"
                    class="medapp-btn"
                    aria-busy=move || pending.get().to_string()
                    disabled=move || !configured() || remaining() == Some(0) || pending.get()
                    on:click=submit
                >
                    {t.s("practice-followups-submit", "Suggest follow-ups")}
                </button>
                {move || {
                    remaining()
                        .map(|n| {
                            let text = t
                                .count(
                                    "practice-followups-left",
                                    "{{count}} question left today",
                                    "{{count}} questions left today",
                                    n as usize,
                                );
                            view! { <span class="medapp-meta">{text.into_owned()}</span> }
                        })
                }}
            </div>
            {move || {
                (!configured())
                    .then(|| {
                        view! {
                            <p class="medapp-meta">
                                {t.s("practice-followups-off", "Suggestions are not available right now.")}
                            </p>
                        }
                    })
            }}
            {move || {
                failed.get().map(|words| view! { <p class="medapp-text" role="alert">{words}</p> })
            }}
            {move || {
                answer
                    .get()
                    .map(|a| {
                        view! {
                            <ol class="medapp-list">
                                {a
                                    .followups
                                    .into_iter()
                                    .map(|f| view! { <li class="medapp-text">{f}</li> })
                                    .collect_view()}
                            </ol>
                        }
                    })
            }}
        </section>
    }
    .into_any()
}

/* ------------------------- the panel ------------------------- */

#[derive(Clone, Debug, PartialEq)]
pub struct PracticeQuestion {
    /// Stable within the list; a new one resets the clock and the notes.
    pub key: String,
    pub text: String,
}

/// One question at a time (random or next). `select_key` lets a list below choose the question.
#[component]
pub fn PracticePanel(
    #[prop(into)] questions: Signal<Vec<PracticeQuestion>>,
    #[prop(optional_no_strip)] slug: Option<String>,
    #[prop(optional, into)] select_key: Option<Signal<Option<String>>>,
) -> impl IntoView {
    let t = use_t("medschools");
    let index = RwSignal::new(None::<usize>);
    let notes = RwSignal::new(String::new());
    let choose = move |i: Option<usize>| {
        index.set(i);
        notes.set(String::new());
    };
    if let Some(select_key) = select_key {
        Effect::new(move || {
            let Some(key) = select_key.get() else { return };
            if let Some(i) = questions.with(|q| q.iter().position(|q| q.key == key)) {
                choose(Some(i));
            }
        });
    }
    // The list changed under the member (another program): start again.
    Effect::new(move || {
        let count = questions.with(Vec::len);
        if index.get_untracked().is_some_and(|i| i >= count) {
            index.set(None);
        }
    });
    let current = Memo::new(move |_| index.get().and_then(|i| questions.with(|q| q.get(i).cloned())));
    let has = Memo::new(move |_| current.with(Option::is_some));
    let text = Signal::derive(move || current.get().map(|q| q.text).unwrap_or_default());
    let key = Signal::derive(move || current.get().map(|q| q.key).unwrap_or_default());
    let slug = StoredValue::new(slug);
    move || {
        if questions.with(Vec::is_empty) {
            return None;
        }
        Some(view! {
            <section class="medapp-section medapp-section--panel" aria-label=t.s("practice-title", "Practice")>
                <div class="medapp-actions">
                    <button
                        type="button"
                        class="medapp-btn"
                        on:click=move |_| {
                            choose(pick_random(questions.with_untracked(Vec::len), index.get_untracked(), random()))
                        }
                    >
                        {icon(Icon::Shuffle, "size-4")}
                        {t.s("practice-random", "Random question")}
                    </button>
                    <button
                        type="button"
                        class="medapp-btn"
                        on:click=move |_| {
                            choose(pick_next(questions.with_untracked(Vec::len), index.get_untracked()))
                        }
                    >
                        {t.s("practice-next", "Next question")}
                        {icon(Icon::ArrowRight, "size-4 rtl:-scale-x-100")}
                    </button>
                </div>
                {move || {
                    if has.get() {
                        view! {
                            <div class="medapp-section">
                                <p class="medapp-h2" aria-live="polite">
                                    {move || text.get()}
                                </p>
                                <PracticeTimer reset_key=key />
                                <div class="medapp-stack">
                                    <label for="medapp-practice-notes" class="medapp-label">
                                        {t.s("practice-notes-label", "Your notes")}
                                    </label>
                                    <textarea
                                        id="medapp-practice-notes"
                                        dir="auto"
                                        data-slot="med-textarea"
                                        class="medapp-field"
                                        rows="5"
                                        maxlength=NOTES_MAX
                                        prop:value=move || notes.get()
                                        on:input:target=move |e| notes.set(e.target().value())
                                    ></textarea>
                                    <p class="medapp-meta">
                                        {t
                                            .s(
                                                "practice-notes-help",
                                                "Notes stay in this page. They are not saved and are cleared when you change question.",
                                            )}
                                    </p>
                                </div>
                                <FollowupsSection question=text notes=notes slug=slug.get_value() />
                            </div>
                        }
                            .into_any()
                    } else {
                        view! { <p class="medapp-meta">{t.s("practice-pick", "Pick a question to start.")}</p> }
                            .into_any()
                    }
                }}
            </section>
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock() {
        let s = step(fresh(60), Act::Start);
        assert_eq!(step(s, Act::Tick).remaining, 59);
        let done = (0..60).fold(s, |s, _| step(s, Act::Tick));
        assert_eq!((done.status, done.remaining), (Status::Done, 0));
        assert_eq!(step(done, Act::Start), done);
        assert_eq!(step(fresh(60), Act::Tick), fresh(60));
        assert_eq!(clock(125), "2:05");
    }

    #[test]
    fn picking() {
        assert_eq!(pick_random(3, Some(1), 0.0), Some(0));
        assert_eq!(pick_random(3, Some(1), 0.99), Some(2));
        assert_eq!(pick_random(0, None, 0.5), None);
        assert_eq!((pick_next(3, None), pick_next(3, Some(2))), (Some(0), Some(0)));
        assert_eq!(next_option("ArrowLeft", 0, 3, true), Some(1));
    }
}
