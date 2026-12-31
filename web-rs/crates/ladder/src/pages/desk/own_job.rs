//! A job the member added themselves: the "Yours" mark, the add button, the edit and delete controls and their
//! dialogs (`AddOwnJobButton`, `OwnJobControls`, `OwnJobDialog`). The pipeline and the job page draw them; their
//! behaviour comes with any element marked `data-lx-desk`, so [`controls`] carries one of its own.

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use super::kit;

const LIMIT: usize = 300;
const CURRENCIES: [&str; 10] = ["USD", "CAD", "EUR", "GBP", "AUD", "INR", "JPY", "CHF", "SGD", "NZD"];

/// `isOwnJob`, of a `LadderJob` row as the API sends it.
pub fn is_own(job: &Value) -> bool {
    job["ownerId"].as_str().is_some_and(|owner| !owner.is_empty())
}

pub fn yours() -> AnyView {
    let words = use_t("ladder-own-jobs");
    view! { <span class="t-meta">{words.s("yours", "Yours")}</span> }.into_any()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn count(value: &Value) -> String {
    value.as_i64().map(|n| n.to_string()).unwrap_or_default()
}

fn or(value: &Value, other: &str) -> String {
    value.as_str().unwrap_or(other).to_owned()
}

/// The add button of the pipeline and its dialog. `own` is how many the member has.
pub fn add_button(own: usize) -> AnyView {
    let words = use_t("ladder-own-jobs");
    view! {
        <button
            type="button"
            data-slot="lx-button"
            data-variant="primary"
            data-size="sm"
            class="lx-btn min-h-11"
            data-lx-open="own-add"
        >
            {icon(Icon::Plus, "")}
            " "
            {words.s("add.button", "Add a job you found elsewhere")}
        </button>
        {dialog("own-add".to_owned(), None, own)}
    }
    .into_any()
}

/// The edit and delete buttons of one of the member's own jobs. `job` is its row with its company; after a delete the
/// reader goes to `after_delete`, or the page is read again.
pub fn controls(job: &Value, own: usize, after_delete: Option<&str>) -> AnyView {
    let words = use_t("ladder-own-jobs");
    let id = text(&job["id"]);
    let title = text(&job["title"]);
    let company = text(&job["company"]["name"]);
    let edit = format!("own-edit-{id}");
    let delete = format!("own-delete-{id}");
    view! {
        <div
            class="flex flex-wrap items-center gap-2"
            role="group"
            aria-label=words.s("controls.label", "Your job")
            data-lx-desk="own"
        >
            {yours()}
            <button
                type="button"
                data-slot="lx-button"
                data-variant="ghost"
                data-size="sm"
                class="lx-btn"
                data-lx-open=edit.clone()
                aria-label=words.with("controls.editNamed", "Edit {{title}}", &[("title", &title)]).into_owned()
            >
                {icon(Icon::Pencil, "")}
                {words.s("controls.edit", "Edit job")}
            </button>
            <button
                type="button"
                data-slot="lx-button"
                data-variant="danger"
                data-size="sm"
                class="lx-btn"
                data-lx-open=delete.clone()
                aria-label=words
                    .with(
                        "controls.deleteNamed",
                        "Delete {{title}} at {{company}}",
                        &[("title", &title), ("company", &company)],
                    )
                    .into_owned()
            >
                {icon(Icon::Trash2, "")}
                {words.s("controls.delete", "Delete job")}
            </button>
            {dialog(edit, Some(job), own)}
            {kit::confirm(
                delete,
                words.s("delete.title", "Delete this job?").to_owned(),
                words
                    .s(
                        "delete.description",
                        "This also deletes your application for it, its history and any offer you recorded. This cannot be undone.",
                    )
                    .to_owned(),
                words.s("delete.confirm", "Delete job").to_owned(),
                Some(words.s("action.cancel", "Cancel").to_owned()),
                true,
                "own-delete",
                id,
                [
                    words.s("toast.deleted", "Job deleted").to_owned(),
                    words.s("error.deleteFailed", "Could not delete this job. Try again.").to_owned(),
                ],
                after_delete.map(str::to_owned),
            )}
        </div>
    }
    .into_any()
}

fn error(field: &str) -> AnyView {
    view! { <p id=format!("own-job-{field}-error") class="t-meta text-site-danger" hidden=true></p> }.into_any()
}

struct Input {
    field: &'static str,
    kind: &'static str,
    mode: Option<&'static str>,
    max: Option<u32>,
    auto: bool,
    required: bool,
}

const INPUT: Input = Input { field: "", kind: "text", mode: None, max: None, auto: false, required: false };

fn input(label: &'static str, wide: bool, value: String, of: Input, hint: Option<&'static str>) -> AnyView {
    let id = format!("own-job-{}", of.field);
    let placeholder = (of.kind == "url").then_some("https://");
    view! {
        <div class=if wide { "space-y-2 sm:col-span-2" } else { "space-y-2" }>
            <label data-slot="lx-label" class="lx-label" for=id.clone()>
                {label}
            </label>
            <input
                data-slot="lx-input"
                class="lx-field"
                id=id
                name=of.field
                type=of.kind
                inputmode=of.mode
                maxlength=of.max
                dir=of.auto.then_some("auto")
                required=of.required
                placeholder=placeholder
                value=value
            />
            {error(of.field)}
            {hint.map(|hint| view! { <p class="t-meta" data-lx-hint="">{hint}</p> })}
        </div>
    }
    .into_any()
}

fn choice(field: &'static str, label: &'static str, options: Vec<(String, String)>, selected: &str) -> AnyView {
    let id = format!("own-job-{field}");
    view! {
        <div class="space-y-2">
            <label data-slot="lx-label" class="lx-label" for=id.clone()>
                {label}
            </label>
            {kit::select(&id, "default", None, field, options, selected)}
        </div>
    }
    .into_any()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(value, label)| ((*value).to_owned(), (*label).to_owned())).collect()
}

fn dialog(name: String, job: Option<&Value>, own: usize) -> AnyView {
    let words = use_t("ladder-own-jobs");
    let none = Value::Null;
    let row = job.unwrap_or(&none);
    let capped = job.is_none() && own >= LIMIT;
    let id = text(&row["id"]);
    // `toISOString().slice(0, 10)` of the stored moment, which is how the API writes it.
    let deadline: String = text(&row["applicationDeadline"]).chars().take(10).collect();
    let messages = json!({
        "title": words.s("error.title", "Enter the job title."),
        "company": words.s("error.company", "Enter the company."),
        "link": words.s("error.link", "Enter a link that starts with http:// or https://."),
        "deadline": words.s("error.deadline", "Pick a valid date."),
        "payMin": words.s("error.pay", "Enter pay as a whole number."),
        "payMax": words.s("error.pay", "Enter pay as a whole number."),
        "payOrder": words.s("error.payOrder", "The highest pay must be at least the lowest."),
        "payTooLarge": words.s("error.payTooLarge", "That pay is too large."),
        "field": words.s("error.field", "Check this field."),
        "save": words.s("error.saveFailed", "Could not save this job. Try again."),
    })
    .to_string();
    let done = match job {
        Some(_) => words.s("toast.saved", "Job saved"),
        None => words.s("toast.added", "Job added"),
    };
    let title = match job {
        Some(_) => words.s("dialog.editTitle", "Edit this job"),
        None => words.s("dialog.addTitle", "Add a job you found elsewhere"),
    };
    let description = words
        .s("dialog.description", "Track a job from another site or a friend in your pipeline. Only you can see it.");
    let max = LIMIT;
    let body = view! {
        {kit::header(&name, title.to_owned(), description.to_owned())}
        <form class="grid gap-5" novalidate=true data-lx-form="own" data-id=id data-say-done=done data-messages=messages>
            {capped
                .then(|| {
                    view! {
                        <p role="status" class="t-meta border-b border-site-border pb-2">
                            {words
                                .with(
                                    "dialog.capReached",
                                    "You can track up to {{max}} jobs you added yourself. Delete one first.",
                                    &[("max", &max)],
                                )
                                .into_owned()}
                        </p>
                    }
                })}
            <div class="grid gap-4 sm:grid-cols-2">
                {input(
                    words.s("field.title", "Job title"),
                    true,
                    text(&row["title"]),
                    Input { field: "title", max: Some(160), auto: true, required: true, ..INPUT },
                    None,
                )}
                {input(
                    words.s("field.company", "Company"),
                    true,
                    text(&row["company"]["name"]),
                    Input { field: "company", max: Some(120), auto: true, required: true, ..INPUT },
                    None,
                )}
                {input(
                    words.s("field.link", "Link to the posting"),
                    true,
                    text(&row["originalPostingUrl"]),
                    Input { field: "link", kind: "url", mode: Some("url"), max: Some(2000), auto: true, ..INPUT },
                    Some(words.s("field.linkHint", "Saved as a link only. RMHLadder never opens it.")),
                )}
                {input(
                    words.s("field.location", "Location"),
                    true,
                    text(&row["locationRaw"]),
                    Input { field: "location", max: Some(160), auto: true, ..INPUT },
                    None,
                )}
                {choice(
                    "remoteStatus",
                    words.s("field.remote", "Work setup"),
                    pairs(
                        &[
                            ("onsite", words.s("remote.onsite", "On site")),
                            ("hybrid", words.s("remote.hybrid", "Hybrid")),
                            ("remote_us", words.s("remote.remote", "Remote")),
                        ],
                    ),
                    &or(&row["remoteStatus"], "onsite"),
                )}
                {choice(
                    "employmentType",
                    words.s("field.employment", "Type"),
                    pairs(
                        &[
                            ("internship", words.s("employment.internship", "Internship")),
                            ("full_time", words.s("employment.fullTime", "Full time")),
                        ],
                    ),
                    &or(&row["employmentType"], "internship"),
                )}
                {input(
                    words.s("field.deadline", "Application deadline"),
                    true,
                    deadline,
                    Input { field: "deadline", kind: "date", ..INPUT },
                    None,
                )}
                {input(
                    words.s("field.payMin", "Pay, lowest"),
                    false,
                    count(&row["compensationMin"]),
                    Input { field: "payMin", mode: Some("numeric"), ..INPUT },
                    None,
                )}
                {input(
                    words.s("field.payMax", "Pay, highest"),
                    false,
                    count(&row["compensationMax"]),
                    Input { field: "payMax", mode: Some("numeric"), ..INPUT },
                    None,
                )}
                {choice(
                    "payPeriod",
                    words.s("field.payPeriod", "Paid per"),
                    pairs(
                        &[
                            ("year", words.s("period.year", "Year")),
                            ("month", words.s("period.month", "Month")),
                            ("hour", words.s("period.hour", "Hour")),
                        ],
                    ),
                    &or(&row["payPeriod"], "year"),
                )}
                {choice(
                    "payCurrency",
                    words.s("field.currency", "Currency"),
                    CURRENCIES.iter().map(|code| ((*code).to_owned(), (*code).to_owned())).collect(),
                    &or(&row["payCurrency"], "USD"),
                )}
            </div>
            <p role="alert" class="t-meta text-site-danger" data-lx-form-error="" hidden=true></p>
            <div class="lx-dialog__footer">
                <button type="button" data-slot="lx-button" data-variant="default" data-size="default" class="lx-btn" data-lx-close="">
                    {words.s("action.cancel", "Cancel")}
                </button>
                {kit::loading_button(
                    "submit",
                    "primary",
                    "default",
                    "",
                    match job {
                        Some(_) => words.s("action.save", "Save job"),
                        None => words.s("action.add", "Add job"),
                    }
                    .to_owned(),
                    "",
                    capped,
                )}
            </div>
        </form>
    }
    .into_any();
    kit::dialog(name, true, true, body)
}
