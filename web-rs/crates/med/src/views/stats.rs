//! `/med/stats`, "My stats" (`ui/stats/`): the member's own applicant stats. Every field is optional and private. Signed
//! out it is the sign-in prompt and sends nothing. The whole form saves at once; with `?welcome=1` it is the onboarding,
//! the four sections as steps.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;
use site_ui::address::Address;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use crate::app::use_med;
use crate::engine::applicant::{
    self, ActivityDraft, AttemptDraft, Draft, GRADUATE_TYPES, HOURS_CATEGORIES, MISSIONS, POSTBACC_TYPES, Problem,
    Problems, Stats,
};
use crate::engine::state_names;
#[cfg(feature = "ssr")]
use crate::query::Cache;
use crate::query::use_query;
use crate::ui::{MedEmpty, MedSignedOut, PageHead};
use crate::web::{self, Failure};

pub const READY: bool = true;

const STATS: &str = "/api/medschools/me/stats";
const STEPS: [&str; 4] = ["mcat", "gpa", "hours", "about"];

pub fn asks(_: &Address) -> Vec<String> {
    Vec::new()
}

pub fn member_asks(_: &Address) -> Vec<String> {
    vec![STATS.to_owned()]
}

#[cfg(feature = "ssr")]
pub fn head(_: &Address, _: &Cache) -> Option<site_ui::pages::Head> {
    Some(site_ui::pages::Head {
        title: "My stats | RMH Studios".into(),
        description: "Your private applicant stats for RMH Med Schools.".into(),
        path: "/med/stats".into(),
        hidden: true,
        ..Default::default()
    })
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsRes {
    pub stats: Option<Stats>,
    pub onboarding: String,
    pub home_state: Option<String>,
}

fn draft_from(res: &StatsRes) -> Draft {
    applicant::draft_of(res.stats.as_ref(), res.home_state.as_deref())
}

/// What a refused request says: the server's words, or the site's generic line.
pub(crate) fn refusal(failure: &Failure) -> String {
    failure.message.clone().unwrap_or_else(|| use_t("errors").s("generic", "Something went wrong").to_owned())
}

pub(crate) fn hours_label(category: &str) -> &'static str {
    let t = use_t("medschools");
    match category {
        "CLINICAL" => t.s("stats-hours-clinical", "Clinical"),
        "RESEARCH" => t.s("stats-hours-research", "Research"),
        "VOLUNTEER_CLINICAL" => t.s("stats-hours-volunteer-clinical", "Volunteering, clinical"),
        "VOLUNTEER_NONCLINICAL" => t.s("stats-hours-volunteer-nonclinical", "Volunteering, non-clinical"),
        "SHADOWING" => t.s("stats-hours-shadowing", "Shadowing"),
        "LEADERSHIP" => t.s("stats-hours-leadership", "Leadership"),
        _ => t.s("stats-hours-teaching", "Teaching"),
    }
}

pub(crate) fn mission_label(mission: &str) -> &'static str {
    let t = use_t("medschools");
    match mission {
        "research" => t.s("stats-mission-research", "Research"),
        "primary-care" => t.s("stats-mission-primary-care", "Primary care"),
        "rural" => t.s("stats-mission-rural", "Rural"),
        "underserved" => t.s("stats-mission-underserved", "Underserved"),
        "urban" => t.s("stats-mission-urban", "Urban"),
        "global-health" => t.s("stats-mission-global-health", "Global health"),
        "public-health" => t.s("stats-mission-public-health", "Public health"),
        _ => t.s("stats-mission-academic", "Academic medicine"),
    }
}

fn step_title(step: &str) -> &'static str {
    let t = use_t("medschools");
    match step {
        "mcat" => t.s("stats-mcat-heading", "MCAT"),
        "gpa" => t.s("stats-gpa-heading", "GPA"),
        "hours" => t.s("stats-hours-heading", "Hours"),
        _ => t.s("stats-about-heading", "About you"),
    }
}

fn problem_text(problem: Problem) -> &'static str {
    let t = use_t("medschools");
    match problem {
        Problem::Date => t.s("stats-problem-date", "Give the month of the test."),
        Problem::Section => t.s("stats-problem-section", "Each section score is 118 to 132."),
        Problem::Total => t.s("stats-problem-total", "A total is 472 to 528."),
        Problem::Sum => t.s("stats-problem-sum", "The total is not the sum of the four sections."),
        Problem::Empty => t.s("stats-problem-empty", "Give the total, or all four section scores."),
        Problem::Gpa => t.s("stats-problem-gpa", "A GPA is 0.00 to 4.00."),
        Problem::Title => t.s("stats-problem-title", "Give each activity a name."),
        Problem::Number => t.s("stats-problem-number", "Use a whole number."),
    }
}

/// What the sections share.
#[derive(Clone, Copy)]
struct Form {
    draft: RwSignal<Draft>,
    problems: RwSignal<Problems>,
    busy: RwSignal<bool>,
    saved: RwSignal<bool>,
    /// The member has typed: what arrives from the server no longer replaces the fields.
    edited: StoredValue<bool>,
}

impl Form {
    fn change(self, edit: impl FnOnce(&mut Draft)) {
        self.edited.set_value(true);
        self.saved.set(false);
        self.draft.update(edit);
    }

    fn problem(self, key: String) -> Memo<Option<Problem>> {
        let problems = self.problems;
        Memo::new(move |_| problems.with(|p| p.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)))
    }
}

type Getter = Box<dyn Fn(&Draft) -> String + Send + Sync>;

/// One text field bound to a place in the draft.
struct Input {
    id: String,
    kind: &'static str,
    mode: Option<&'static str>,
    max: Option<u32>,
    placeholder: Option<&'static str>,
    class: &'static str,
}

impl Input {
    fn numeric(id: String, max: u32) -> Self {
        Self { id, kind: "text", mode: Some("numeric"), max: Some(max), placeholder: None, class: "medapp-field" }
    }

    fn view(
        self,
        form: Form,
        invalid: Option<Memo<Option<Problem>>>,
        get: impl Fn(&Draft) -> String + Send + Sync + 'static,
        set: impl Fn(&mut Draft, String) + Send + Sync + 'static,
    ) -> impl IntoView {
        let get: Getter = Box::new(get);
        let get = StoredValue::new(get);
        let value = move || form.draft.with(|d| get.with_value(|g| g(d)));
        view! {
            <input
                id=self.id
                type=self.kind
                data-slot="med-input"
                class=self.class
                inputmode=self.mode
                autocomplete=self.mode.map(|_| "off")
                maxlength=self.max
                min=(self.kind == "month").then_some("2010-01")
                placeholder=self.placeholder
                value=untrack(value)
                prop:value=value
                disabled=move || form.busy.get()
                aria-invalid=move || invalid.and_then(|p| p.get()).map(|_| "true")
                on:input:target=move |e| {
                    let typed = e.target().value();
                    form.change(|d| set(d, typed));
                }
            />
        }
    }
}

fn field(
    label: &'static str,
    id: String,
    hint: impl Fn() -> Option<&'static str> + Send + 'static,
    child: impl IntoView + 'static,
) -> impl IntoView {
    view! {
        <div class="medapp-fieldset">
            <label class="medapp-label" for=id>
                {label}
            </label>
            {child}
            {move || hint().map(|hint| view! { <span class="medapp-meta">{hint}</span> })}
        </div>
    }
}

/// A native select; the first option is "Not set".
fn select(
    form: Form,
    id: String,
    options: Vec<(String, String)>,
    get: fn(&Draft) -> String,
    set: fn(&mut Draft, String),
) -> impl IntoView {
    let value = move || form.draft.with(get);
    let chosen = untrack(value);
    let not_set = use_t("medschools").s("stats-not-set", "Not set");
    view! {
        <select
            id=id
            class="medapp-field medapp-select"
            disabled=move || form.busy.get()
            prop:value=value
            on:change:target=move |e| {
                let picked = e.target().value();
                form.change(|d| set(d, picked));
            }
        >
            <option value="">{not_set}</option>
            {options
                .into_iter()
                .map(|(v, label)| {
                    let on = v == chosen;
                    view! {
                        <option value=v selected=on>
                            {label}
                        </option>
                    }
                })
                .collect_view()}
        </select>
    }
}

fn attempt_row(form: Form, i: usize) -> impl IntoView {
    let t = use_t("medschools");
    let problem = form.problem(format!("mcat.{i}"));
    let err_id = format!("stats-mcat-{i}-err");
    let described = err_id.clone();
    let text = |key: &str, label: &'static str, mut input: Input, pick: fn(&mut AttemptDraft) -> &mut String| {
        let id = format!("stats-mcat-{i}-{key}");
        input.id = id.clone();
        field(
            label,
            id,
            || None,
            input.view(
                form,
                None,
                move |d| d.mcat.get(i).map(|a| pick(&mut a.clone()).clone()).unwrap_or_default(),
                move |d, v| {
                    if let Some(a) = d.mcat.get_mut(i) {
                        *pick(a) = v;
                    }
                },
            ),
        )
    };
    let number =
        |max: u32, placeholder: Option<&'static str>| Input { placeholder, ..Input::numeric(String::new(), max) };
    let month =
        Input { id: String::new(), kind: "month", mode: None, max: None, placeholder: None, class: "medapp-field" };
    view! {
        <fieldset
            class="medapp-stats__attempt"
            aria-describedby=move || problem.get().map(|_| described.clone())
        >
            <legend class="medapp-label">
                {t.with("stats-mcat-attempt", "Attempt {{n}}", &[("n", &(i + 1))])}
            </legend>
            <div class="medapp-stats__grid">
                {text("month", t.s("stats-mcat-month", "Month"), month, |a| &mut a.month)}
                {text("day", t.s("stats-mcat-day", "Day (optional)"), number(2, None), |a| &mut a.day)}
                {text("total", t.s("stats-mcat-total", "Total"), number(3, Some("472\u{2013}528")), |a| &mut a.total)}
                {text("cpbs", t.s("stats-mcat-cpbs", "Chem/Phys"), number(3, Some("118\u{2013}132")), |a| &mut a.cpbs)}
                {text("cars", t.s("stats-mcat-cars", "CARS"), number(3, Some("118\u{2013}132")), |a| &mut a.cars)}
                {text("bbls", t.s("stats-mcat-bbls", "Bio/Biochem"), number(3, Some("118\u{2013}132")), |a| &mut a.bbls)}
                {text("psbb", t.s("stats-mcat-psbb", "Psych/Soc"), number(3, Some("118\u{2013}132")), |a| &mut a.psbb)}
            </div>
            <div class="medapp-stats__rowend">
                {move || {
                    problem
                        .get()
                        .map(|p| {
                            view! {
                                <p id=err_id.clone() class="medapp-meta medapp-stats__err" role="alert">
                                    {problem_text(p)}
                                </p>
                            }
                        })
                }}
                <button
                    type="button"
                    data-slot="med-button"
                    data-variant="tertiary"
                    class="medapp-btn medapp-btn--tertiary"
                    disabled=move || form.busy.get()
                    on:click=move |_| {
                        form.change(|d| {
                            if i < d.mcat.len() {
                                d.mcat.remove(i);
                            }
                        })
                    }
                >
                    {icon(Icon::Trash2, "size-4")}
                    {t.s("stats-mcat-remove", "Remove attempt")}
                </button>
            </div>
        </fieldset>
    }
}

fn mcat_section(form: Form) -> impl IntoView {
    let t = use_t("medschools");
    let count = Memo::new(move |_| form.draft.with(|d| d.mcat.len()));
    view! {
        <div class="medapp-stats__body">
            <p class="medapp-meta">
                {t.s(
                    "stats-mcat-help",
                    "One row per attempt. A total alone is fine; with all four sections the total is their sum.",
                )}
            </p>
            {move || (0..count.get()).map(|i| attempt_row(form, i)).collect_view()}
            <div>
                <button
                    type="button"
                    data-slot="med-button"
                    data-variant="secondary"
                    class="medapp-btn"
                    disabled=move || { form.busy.get() || count.get() >= applicant::MAX_ATTEMPTS }
                    on:click=move |_| form.change(|d| d.mcat.push(AttemptDraft::default()))
                >
                    {icon(Icon::Plus, "size-4")}
                    {move || {
                        if count.get() == 0 {
                            t.s("stats-mcat-add-first", "Add an MCAT score")
                        } else {
                            t.s("stats-mcat-add", "Add another attempt")
                        }
                    }}
                </button>
            </div>
        </div>
    }
}

fn gpa_field(
    form: Form,
    key: &'static str,
    label: &'static str,
    get: fn(&Draft) -> &String,
    set: fn(&mut Draft) -> &mut String,
) -> impl IntoView {
    let problem = form.problem(format!("gpa.{key}"));
    let id = format!("stats-gpa-{key}");
    let input = Input {
        id: id.clone(),
        kind: "text",
        mode: Some("decimal"),
        max: Some(4),
        placeholder: Some("0.00\u{2013}4.00"),
        class: "medapp-field",
    };
    field(
        label,
        id,
        move || problem.get().map(problem_text),
        input.view(form, Some(problem), move |d| get(d).clone(), move |d, v| *set(d) = v),
    )
}

fn gpa_section(form: Form) -> impl IntoView {
    let t = use_t("medschools");
    let postbacc = POSTBACC_TYPES
        .iter()
        .map(|p| {
            let label = match *p {
                "FORMAL" => t.s("stats-postbacc-formal", "Formal program"),
                _ => t.s("stats-postbacc-informal", "Informal (DIY)"),
            };
            ((*p).to_owned(), label.to_owned())
        })
        .collect();
    let graduate = GRADUATE_TYPES
        .iter()
        .map(|p| {
            let label = match *p {
                "SMP" => t.s("stats-graduate-smp", "Special master\u{2019}s (SMP)"),
                "MASTERS" => t.s("stats-graduate-masters", "Other master\u{2019}s"),
                _ => t.s("stats-graduate-other", "Other"),
            };
            ((*p).to_owned(), label.to_owned())
        })
        .collect();
    view! {
        <div class="medapp-stats__body">
            <div class="medapp-fields">
                {gpa_field(
                    form,
                    "cumulative",
                    t.s("stats-gpa-cumulative", "Cumulative GPA"),
                    |d| &d.cumulative,
                    |d| &mut d.cumulative,
                )}
                {gpa_field(
                    form,
                    "science",
                    t.s("stats-gpa-science", "Science GPA (BCPM)"),
                    |d| &d.science,
                    |d| &mut d.science,
                )}
            </div>
            <div class="medapp-fields">
                {gpa_field(
                    form,
                    "postbacc",
                    t.s("stats-gpa-postbacc", "Post-bacc GPA"),
                    |d| &d.postbacc,
                    |d| &mut d.postbacc,
                )}
                {field(
                    t.s("stats-gpa-postbacc-type", "Post-bacc type"),
                    "stats-gpa-pbtype".to_owned(),
                    || None,
                    select(
                        form,
                        "stats-gpa-pbtype".to_owned(),
                        postbacc,
                        |d| d.postbacc_type.clone(),
                        |d, v| d.postbacc_type = v,
                    ),
                )}
            </div>
            <div class="medapp-fields">
                {gpa_field(
                    form,
                    "graduate",
                    t.s("stats-gpa-graduate", "SMP or graduate GPA"),
                    |d| &d.graduate,
                    |d| &mut d.graduate,
                )}
                {field(
                    t.s("stats-gpa-graduate-type", "Program type"),
                    "stats-gpa-gtype".to_owned(),
                    || None,
                    select(
                        form,
                        "stats-gpa-gtype".to_owned(),
                        graduate,
                        |d| d.graduate_type.clone(),
                        |d, v| d.graduate_type = v,
                    ),
                )}
            </div>
        </div>
    }
}

fn activity_row(form: Form, h: usize, k: usize) -> impl IntoView {
    let t = use_t("medschools");
    let category = HOURS_CATEGORIES[h];
    let text = move |key: &str, label: &'static str, mut input: Input, pick: fn(&mut ActivityDraft) -> &mut String| {
        let id = format!("stats-hours-{category}-{k}-{key}");
        input.id = id.clone();
        field(
            label,
            id,
            || None,
            input.view(
                form,
                None,
                move |d| d.hours[h].activities.get(k).map(|a| pick(&mut a.clone()).clone()).unwrap_or_default(),
                move |d, v| {
                    if let Some(a) = d.hours[h].activities.get_mut(k) {
                        *pick(a) = v;
                    }
                },
            ),
        )
    };
    let title = Input {
        id: String::new(),
        kind: "text",
        mode: None,
        max: Some(applicant::MAX_TITLE),
        placeholder: None,
        class: "medapp-field",
    };
    let remove = t.s("stats-activity-remove", "Remove activity");
    view! {
        <div class="medapp-stats__activity">
            {text("title", t.s("stats-activity-title", "Activity"), title, |a| &mut a.title)}
            {text(
                "hours",
                t.s("stats-activity-hours", "Hours"),
                Input::numeric(String::new(), 5),
                |a| &mut a.hours,
            )}
            <button
                type="button"
                data-slot="med-icon-button"
                class="medapp-round"
                aria-label=remove
                title=remove
                disabled=move || form.busy.get()
                on:click=move |_| {
                    form.change(|d| {
                        if k < d.hours[h].activities.len() {
                            d.hours[h].activities.remove(k);
                        }
                    })
                }
            >
                {icon(Icon::Trash2, "size-4")}
            </button>
        </div>
    }
}

fn hours_row(form: Form, h: usize) -> impl IntoView {
    let t = use_t("medschools");
    let category = HOURS_CATEGORIES[h];
    let problem = form.problem(format!("hours.{category}"));
    let detailed = Memo::new(move |_| {
        form.draft.with(|d| !d.hours[h].note.trim().is_empty() || !d.hours[h].activities.is_empty())
    });
    let count = Memo::new(move |_| form.draft.with(|d| d.hours[h].activities.len()));
    let id = format!("stats-hours-{category}");
    let note_id = format!("{id}-note");
    let hours = Input { class: "medapp-field medapp-stats__num", ..Input::numeric(id.clone(), 5) };
    let note = move || form.draft.with(|d| d.hours[h].note.clone());
    view! {
        <div class="medapp-item">
            <div class="medapp-stats__hours">
                <label class="medapp-label" for=id>
                    {hours_label(category)}
                </label>
                {hours
                    .view(
                        form,
                        Some(problem),
                        move |d| d.hours[h].hours.clone(),
                        move |d, v| d.hours[h].hours = v,
                    )}
            </div>
            {move || {
                problem
                    .get()
                    .map(|p| view! { <p class="medapp-meta medapp-stats__err" role="alert">{problem_text(p)}</p> })
            }}
            <details class="medapp-more" open=move || detailed.get()>
                <summary>{t.s("stats-hours-details", "Add details")}</summary>
                <div class="medapp-stats__details">
                    {field(
                        t.s("stats-hours-note", "Note"),
                        note_id.clone(),
                        || None,
                        view! {
                            <textarea
                                id=note_id
                                data-slot="med-textarea"
                                dir="auto"
                                class="medapp-field"
                                rows="2"
                                maxlength=applicant::MAX_NOTE
                                prop:value=note
                                disabled=move || form.busy.get()
                                on:input:target=move |e| {
                                    let typed = e.target().value();
                                    form.change(|d| d.hours[h].note = typed);
                                }
                            >
                                {untrack(note)}
                            </textarea>
                        },
                    )}
                    {move || (0..count.get()).map(|k| activity_row(form, h, k)).collect_view()}
                    <div>
                        <button
                            type="button"
                            data-slot="med-button"
                            data-variant="tertiary"
                            class="medapp-btn medapp-btn--tertiary"
                            disabled=move || {
                                form.busy.get() || count.get() >= applicant::MAX_ACTIVITIES_PER_CATEGORY
                            }
                            on:click=move |_| {
                                form.change(|d| d.hours[h].activities.push(ActivityDraft::default()))
                            }
                        >
                            {icon(Icon::Plus, "size-4")}
                            {t.s("stats-activity-add", "Add an activity")}
                        </button>
                    </div>
                </div>
            </details>
        </div>
    }
}

fn hours_section(form: Form) -> impl IntoView {
    let t = use_t("medschools");
    view! {
        <div class="medapp-stats__body">
            <p class="medapp-meta">
                {t.s("stats-hours-help", "A number for each is enough. Details are optional.")}
            </p>
            <div class="medapp-rows">
                {(0..HOURS_CATEGORIES.len()).map(|h| hours_row(form, h)).collect_view()}
            </div>
        </div>
    }
}

fn about_section(form: Form) -> impl IntoView {
    let t = use_t("medschools");
    let states =
        state_names::HOME_STATES.iter().map(|(code, name)| ((*code).to_owned(), format!("{name} ({code})"))).collect();
    let count =
        |key: &'static str, label: &'static str, get: fn(&Draft) -> &String, set: fn(&mut Draft) -> &mut String| {
            let problem = form.problem(format!("count.{key}"));
            let id = format!("stats-about-{key}");
            field(
                label,
                id.clone(),
                move || problem.get().map(problem_text),
                Input::numeric(id, 3).view(form, Some(problem), move |d| get(d).clone(), move |d, v| *set(d) = v),
            )
        };
    view! {
        <div class="medapp-stats__body">
            <div class="medapp-fields">
                {field(
                    t.s("stats-home-state", "State of residence"),
                    "stats-about-home".to_owned(),
                    move || Some(t.s("stats-home-state-hint", "The same as your home-state preference.")),
                    select(
                        form,
                        "stats-about-home".to_owned(),
                        states,
                        |d| d.home_state.clone(),
                        |d, v| d.home_state = v,
                    ),
                )}
            </div>
            <div class="medapp-fieldset">
                <span class="medapp-label" id="stats-about-missions">
                    {t.s("stats-missions", "Mission interests (optional)")}
                </span>
                <div class="medapp-stats__chips" role="group" aria-labelledby="stats-about-missions">
                    {MISSIONS
                        .iter()
                        .map(|m| {
                            let on = move || form.draft.with(|d| d.missions.iter().any(|x| x == m));
                            view! {
                                <button
                                    type="button"
                                    class="medapp-chip"
                                    aria-pressed=move || on().to_string()
                                    disabled=move || form.busy.get()
                                    on:click=move |_| {
                                        form.change(|d| {
                                            match d.missions.iter().position(|x| x == m) {
                                                Some(at) => {
                                                    d.missions.remove(at);
                                                }
                                                None => d.missions.push((*m).to_owned()),
                                            }
                                        })
                                    }
                                >
                                    {mission_label(m)}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </div>
            <div class="medapp-fields">
                {count(
                    "publications",
                    t.s("stats-publications", "Publications"),
                    |d| &d.publications,
                    |d| &mut d.publications,
                )}
                {count(
                    "presentations",
                    t.s("stats-presentations", "Posters and presentations"),
                    |d| &d.presentations,
                    |d| &mut d.presentations,
                )}
            </div>
        </div>
    }
}

fn section(step: &str, form: Form) -> AnyView {
    match step {
        "mcat" => mcat_section(form).into_any(),
        "gpa" => gpa_section(form).into_any(),
        "hours" => hours_section(form).into_any(),
        _ => about_section(form).into_any(),
    }
}

fn skeleton() -> impl IntoView {
    let line = |width: &'static str| {
        view! {
            <span aria-hidden="true" class="flex h-[1lh] items-center">
                <span class="medapp-skeleton h-[0.72em] max-w-full" style=format!("inline-size: {width}")></span>
            </span>
        }
    };
    view! {
        <div class="medapp-swap" role="status" aria-busy="true">
            <section aria-hidden="true" class="medapp-section medapp-section--panel">
                <h2 class="medapp-h2">{line("8rem")}</h2>
                <div class="medapp-fields">
                    {(0..4)
                        .map(|_| {
                            view! {
                                <div class="medapp-fieldset">
                                    <span class="medapp-label">{line("6rem")}</span>
                                    <span class="medapp-skeleton block h-[var(--app-med-control)] w-full"></span>
                                </div>
                            }
                        })
                        .collect_view()}
                </div>
            </section>
            <span class="sr-only">{use_t("medschools").s("loading", "Loading\u{2026}")}</span>
        </div>
    }
}

fn title() -> &'static str {
    use_t("medschools").s("stats-title", "My stats")
}

fn signed_out() -> impl IntoView {
    let t = use_t("medschools");
    view! {
        <PageHead title=title() />
        <MedSignedOut
            title=t.s("stats-signed-out-title", "Sign in to keep your stats")
            description=t.s("stats-signed-out-body", "Your stats are private to your account.")
        />
    }
}

#[component]
pub fn StatsPage() -> impl IntoView {
    if !use_med().signed_in() {
        return signed_out().into_any();
    }
    view! { <MyStats /> }.into_any()
}

#[component]
fn MyStats() -> impl IntoView {
    let t = use_t("medschools");
    let med = use_med();
    let welcome = move || med.param("welcome").as_deref() == Some("1");
    let welcome = Memo::new(move |_| welcome());
    let stats = use_query::<StatsRes>(|| Some(STATS.to_owned()));
    let first = stats.data.get_untracked().map(|res| draft_from(&res)).unwrap_or_default();
    let form = Form {
        draft: RwSignal::new(first),
        problems: RwSignal::new(Vec::new()),
        busy: RwSignal::new(false),
        saved: RwSignal::new(false),
        edited: StoredValue::new(false),
    };
    Effect::new(move |_| {
        if let Some(res) = stats.data.get()
            && !form.edited.get_value()
        {
            form.draft.set(draft_from(&res));
        }
    });
    let ready = Memo::new(move |_| stats.data.with(Option::is_some));
    let stored = Memo::new(move |_| stats.data.with(|d| d.as_ref().is_some_and(|d| d.stats.is_some())));
    let expired = Memo::new(move |_| stats.error.with(|e| e.as_ref().is_some_and(|e| e.status == 401)));
    let step = RwSignal::new(0_usize);
    // The onboarding ended: Some(true) saved, Some(false) skipped.
    let finished = RwSignal::new(None::<bool>);

    // The stored answer becomes what the form shows.
    let take = move |res: StatsRes| {
        form.edited.set_value(true);
        form.draft.set(draft_from(&res));
        stats.data.set(Some(std::sync::Arc::new(res)));
    };
    let save = move || {
        if !ready.get_untracked() {
            return;
        }
        let body = match applicant::body_of(&form.draft.get_untracked()) {
            Ok(body) => body,
            Err(found) => {
                let first = found.first().map(|(k, _)| k.clone()).unwrap_or_default();
                form.problems.set(found);
                let at = STEPS.iter().position(|s| first.starts_with(if *s == "about" { "count" } else { s }));
                if let Some(at) = at
                    && welcome.get_untracked()
                {
                    step.set(at);
                }
                return;
            }
        };
        form.problems.set(Vec::new());
        form.busy.set(true);
        web::spawn(async move {
            match web::send::<StatsRes>("PUT", STATS, &body).await {
                Ok(res) => {
                    take(res);
                    form.saved.set(true);
                    if welcome.get_untracked() {
                        finished.set(Some(true));
                    }
                }
                Err(e) => web::toast(refusal(&e), true),
            }
            form.busy.set(false);
        });
    };
    let skip = move || {
        form.busy.set(true);
        web::spawn(async move {
            let path = format!("{STATS}/onboarding");
            match web::send::<StatsRes>("PUT", &path, &json!({ "state": "skipped" })).await {
                Ok(res) => {
                    stats.data.set(Some(std::sync::Arc::new(res)));
                    finished.set(Some(false));
                }
                Err(e) => web::toast(refusal(&e), true),
            }
            form.busy.set(false);
        });
    };
    let clear = move || {
        web::spawn(async move {
            let ok = web::confirm(
                t.s("stats-clear-title", "Remove your stats?").to_owned(),
                Some(
                    t.s(
                        "stats-clear-body",
                        "Every score, GPA, hour and note you entered is deleted. Your lists and tracker are not \
                         changed.",
                    )
                    .to_owned(),
                ),
                Some(t.s("stats-clear", "Remove my stats").to_owned()),
                true,
            )
            .await;
            if !ok {
                return;
            }
            form.busy.set(true);
            match web::act::<StatsRes>("DELETE", STATS).await {
                Ok(res) => {
                    take(res);
                    form.saved.set(false);
                }
                Err(e) => web::toast(refusal(&e), true),
            }
            form.busy.set(false);
        });
    };

    let sub = move || {
        view! {
            {t.s("stats-intro", "Add what you\u{2019}re comfortable sharing. It\u{2019}s private to you.")}
            " "
            {t.s(
                "stats-privacy",
                "Never shown to anyone else or counted in any public figure. Sent to the AI only when you build a list \
                 with \u{201c}Use my stats\u{201d}.",
            )}
        }
        .into_any()
    };
    let body = move || {
        if !ready.get() {
            return skeleton().into_any();
        }
        let content = if welcome.get() && finished.get().is_some() {
            let words = if finished.get() == Some(true) {
                t.s("stats-onboard-saved", "Your stats are saved.")
            } else {
                t.s("stats-onboard-skipped", "Skipped. You can add them any time from My stats.")
            };
            let action = view! {
                <a href="/med/lists" class="medapp-btn medapp-btn--primary">
                    {t.s("stats-onboard-lists", "Go to my lists")}
                </a>
                <a href="/med/lists/build" class="medapp-btn">
                    {t.s("stats-build", "Build a list with AI")}
                </a>
            }
            .into_any();
            view! { <MedEmpty title=words action=action /> }.into_any()
        } else if welcome.get() {
            let at = step.get().min(STEPS.len() - 1);
            let current = STEPS[at];
            let last = at == STEPS.len() - 1;
            view! {
                <section
                    class="medapp-panel medapp-panel--padded medapp-stats"
                    aria-labelledby="stats-step-heading"
                >
                    <p class="medapp-meta" aria-live="polite">
                        {t
                            .with(
                                "stats-step-of",
                                "Step {{n}} of {{total}}",
                                &[("n", &(at + 1)), ("total", &STEPS.len())],
                            )}
                    </p>
                    <h2 id="stats-step-heading" class="medapp-h2">
                        {step_title(current)}
                    </h2>
                    {untrack(|| section(current, form))}
                    <div class="medapp-actions medapp-stats__actions">
                        {if last {
                            view! {
                                <button
                                    type="button"
                                    data-slot="med-button"
                                    data-variant="primary"
                                    class="medapp-btn medapp-btn--primary"
                                    aria-busy=move || form.busy.get().then_some("true")
                                    disabled=move || form.busy.get()
                                    on:click=move |_| save()
                                >
                                    {t.s("stats-save", "Save my stats")}
                                </button>
                            }
                                .into_any()
                        } else {
                            view! {
                                <button
                                    type="button"
                                    data-slot="med-button"
                                    data-variant="primary"
                                    class="medapp-btn medapp-btn--primary"
                                    disabled=move || form.busy.get()
                                    on:click=move |_| step.set(at + 1)
                                >
                                    {t.s("stats-next", "Next")}
                                </button>
                            }
                                .into_any()
                        }}
                        {(at > 0)
                            .then(|| {
                                view! {
                                    <button
                                        type="button"
                                        data-slot="med-button"
                                        data-variant="secondary"
                                        class="medapp-btn"
                                        disabled=move || form.busy.get()
                                        on:click=move |_| step.set(at - 1)
                                    >
                                        {t.s("stats-back", "Back")}
                                    </button>
                                }
                            })}
                        <button
                            type="button"
                            data-slot="med-button"
                            data-variant="tertiary"
                            class="medapp-btn medapp-btn--tertiary"
                            disabled=move || form.busy.get()
                            on:click=move |_| skip()
                        >
                            {t.s("stats-skip", "Skip for now")}
                        </button>
                    </div>
                </section>
            }
            .into_any()
        } else {
            view! {
                <div class="medapp-sections">
                    {STEPS
                        .iter()
                        .map(|s| {
                            let heading = format!("stats-{s}-heading");
                            let labelled = heading.clone();
                            view! {
                                <section
                                    class="medapp-panel medapp-panel--padded medapp-stats"
                                    aria-labelledby=labelled
                                >
                                    <h2 id=heading class="medapp-h2">
                                        {step_title(s)}
                                    </h2>
                                    {untrack(|| section(s, form))}
                                </section>
                            }
                        })
                        .collect_view()}
                    <div class="medapp-actions medapp-stats__actions">
                        <button
                            type="button"
                            data-slot="med-button"
                            data-variant="primary"
                            class="medapp-btn medapp-btn--primary"
                            aria-busy=move || form.busy.get().then_some("true")
                            disabled=move || form.busy.get()
                            on:click=move |_| save()
                        >
                            {t.s("stats-save", "Save my stats")}
                        </button>
                        <a href="/med/lists/build" class="medapp-btn">
                            {t.s("stats-build", "Build a list with AI")}
                        </a>
                        {move || {
                            stored
                                .get()
                                .then(|| {
                                    view! {
                                        <button
                                            type="button"
                                            data-slot="med-button"
                                            data-variant="danger"
                                            class="medapp-btn medapp-btn--danger"
                                            disabled=move || form.busy.get()
                                            on:click=move |_| clear()
                                        >
                                            {t.s("stats-clear", "Remove my stats")}
                                        </button>
                                    }
                                })
                        }}
                        {move || {
                            if form.saved.get() {
                                Some(
                                    view! {
                                        <p class="medapp-meta" role="status">
                                            {t.s("stats-saved", "Saved.")}
                                        </p>
                                    }
                                        .into_any(),
                                )
                            } else if form.problems.with(|p| !p.is_empty()) {
                                Some(
                                    view! {
                                        <p class="medapp-meta medapp-stats__err" role="alert">
                                            {t
                                                .s(
                                                    "stats-fix",
                                                    "Some entries need a look before they can be saved.",
                                                )}
                                        </p>
                                    }
                                        .into_any(),
                                )
                            } else {
                                None
                            }
                        }}
                    </div>
                </div>
            }
            .into_any()
        };
        view! { <div class="medapp-swap">{content}</div> }.into_any()
    };

    move || {
        if expired.get() {
            signed_out().into_any()
        } else {
            view! {
                <PageHead title=title() sub=sub() />
                {body}
            }
            .into_any()
        }
    }
}

/// The gentle onboarding step (`OnboardingNote.tsx`), on the lists page and the builder, while the member has neither
/// saved stats nor pressed "Skip for now". Nothing while the status is loading, failed or done.
#[component]
pub fn OnboardingNote() -> impl IntoView {
    let t = use_t("medschools");
    let signed_in = use_med().signed_in();
    let stats = use_query::<StatsRes>(move || signed_in.then(|| STATS.to_owned()));
    let busy = RwSignal::new(false);
    let pending = Memo::new(move |_| stats.data.with(|d| d.as_ref().is_some_and(|d| d.onboarding == "pending")));
    let skip = move || {
        busy.set(true);
        web::spawn(async move {
            let path = format!("{STATS}/onboarding");
            match web::send::<StatsRes>("PUT", &path, &json!({ "state": "skipped" })).await {
                Ok(res) => stats.data.set(Some(std::sync::Arc::new(res))),
                Err(e) => web::toast(refusal(&e), true),
            }
            let _ = busy.try_set(false);
        });
    };
    move || {
        pending.get().then(|| {
            view! {
                <aside
                    class="medapp-panel medapp-panel--padded medapp-onboard"
                    aria-labelledby="medschools-onboard-heading"
                >
                    <h2 id="medschools-onboard-heading" class="medapp-h3">
                        {t.s("stats-onboard-heading", "Your stats, if you like")}
                    </h2>
                    <p class="medapp-text">
                        {t.s("stats-intro", "Add what you\u{2019}re comfortable sharing. It\u{2019}s private to you.")}
                    </p>
                    <p class="medapp-meta">
                        {t.s(
                            "stats-onboard-why",
                            "With them, the list builder can compare your MCAT and GPA with each school\u{2019}s \
                             published class figures.",
                        )}
                    </p>
                    <div class="medapp-actions">
                        <a href="/med/stats?welcome=1" class="medapp-btn">
                            {t.s("stats-onboard-add", "Add my stats")}
                        </a>
                        <button
                            type="button"
                            data-slot="med-button"
                            data-variant="tertiary"
                            class="medapp-btn medapp-btn--tertiary"
                            aria-busy=move || busy.get().then_some("true")
                            disabled=move || busy.get()
                            on:click=move |_| skip()
                        >
                            {t.s("stats-skip", "Skip for now")}
                        </button>
                    </div>
                </aside>
            }
        })
    }
}
