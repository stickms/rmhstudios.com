//! The tracker import (`ui/tracker/import/`): a file or pasted text is read by the server into a preview of dates, and
//! nothing is saved until "Add to my tracker". The file is held only until it is sent.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::i18n::use_t;

use super::data::{Held, Tracker, tracker_path};
use super::net::{self, Chosen};
use super::rules;
use super::widgets::{Check, School, SchoolSearch, Select};
use crate::query::use_query;
use crate::ui::labels;
use crate::web;

/* ------------------------- the file and the paste box, shared with the list import ------------------------- */

#[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
#[derive(Clone, Copy)]
pub struct Words {
    pub notice: &'static str,
    pub only: &'static str,
    pub choose: &'static str,
    pub accepted: &'static str,
    pub remove: &'static str,
    pub paste_label: &'static str,
    pub paste_placeholder: &'static str,
    pub read: &'static str,
    pub stop: &'static str,
    pub reading: &'static str,
    /// The code and the English sentence of a file over 2 MB, and of one that is not read.
    pub too_large: (&'static str, &'static str),
    pub unsupported: (&'static str, &'static str),
}

/// What the member put in: a file, or text. All of it is `Copy`.
#[derive(Clone, Copy)]
pub struct Input {
    name: RwSignal<Option<String>>,
    file: StoredValue<Option<Chosen>, LocalStorage>,
    pub text: RwSignal<String>,
    pub error: RwSignal<Option<String>>,
    pub reading: RwSignal<bool>,
    /// A read that was stopped, or left, is not heard.
    asked: StoredValue<u32>,
}

impl Input {
    pub fn new() -> Self {
        Self {
            name: RwSignal::new(None),
            file: StoredValue::new_local(None),
            text: RwSignal::new(String::new()),
            error: RwSignal::new(None),
            reading: RwSignal::new(false),
            asked: StoredValue::new(0),
        }
    }

    fn filled(&self) -> bool {
        self.name.with(Option::is_some) || self.text.with(|t| !t.trim().is_empty())
    }

    /// Sends what there is to `path` and hands the preview to `then`.
    pub fn read<T: serde::de::DeserializeOwned + 'static>(self, path: &'static str, then: impl FnOnce(T) + 'static) {
        self.asked.update_value(|n| *n += 1);
        let this = self.asked.get_value();
        self.error.set(None);
        self.reading.set(true);
        let file = self.file.get_value();
        let text = self.text.get_untracked();
        web::spawn(async move {
            let answer = match file {
                Some(file) => net::upload::<T>(path, &file).await,
                None => net::call::<T>("POST", path, Some(json!({ "text": text })), 60_000).await,
            };
            if self.asked.try_get_value() != Some(this) {
                return;
            }
            let _ = self.reading.try_set(false);
            match answer {
                Ok(preview) => then(preview),
                Err(refused) => {
                    let _ = self.error.try_set(Some(refused.text()));
                }
            }
        });
    }

    fn stop(self) {
        self.asked.update_value(|n| *n += 1);
        self.reading.set(false);
    }

    #[cfg(feature = "hydrate")]
    fn pick(self, node: NodeRef<leptos::html::Input>, words: Words) {
        let Some(input) = node.get_untracked() else { return };
        self.error.set(None);
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            self.drop_file(node);
            return;
        };
        let refusal = match rules::import_kind(&file.type_(), &file.name()) {
            None => Some(words.unsupported),
            Some(_) if file.size() > rules::IMPORT_FILE_BYTES => Some(words.too_large),
            Some(_) => None,
        };
        if let Some((code, english)) = refusal {
            self.drop_file(node);
            web::spawn(async move {
                let words = net::local_refusal(code, english).await;
                let _ = self.error.try_set(Some(words));
            });
            return;
        }
        self.name.set(Some(file.name()));
        self.file.set_value(Some(file));
    }

    fn drop_file(self, node: NodeRef<leptos::html::Input>) {
        if let Some(input) = node.get_untracked() {
            input.set_value("");
        }
        self.name.set(None);
        self.file.set_value(None);
    }

    pub fn alert(self) -> impl IntoView {
        move || self.error.get().map(|e| view! { <p class="medapp-text mt-3 text-app-danger" role="alert">{e}</p> })
    }
}

fn row_skeleton() -> impl IntoView {
    view! {
        <div aria-hidden="true">
            {(0..4)
                .map(|_| {
                    view! {
                        <div class="flex items-center justify-between gap-4 border-b border-app-border py-4">
                            <span class="medapp-skeleton h-4 w-48"></span>
                            <span class="medapp-skeleton h-4 w-20"></span>
                        </div>
                    }
                })
                .collect_view()}
        </div>
    }
}

#[component]
pub fn FileOrPaste(input: Input, words: Words, #[prop(into)] on_read: Callback<()>) -> impl IntoView {
    let node = NodeRef::<leptos::html::Input>::new();
    let reading = input.reading;
    view! {
        <div class="mt-3">
            <p class="medapp-text">{words.notice}</p>
            <p class="medapp-meta mt-1">{words.only}</p>
            <div class="mt-4 flex flex-wrap items-center gap-2">
                <input
                    node_ref=node
                    type="file"
                    hidden=true
                    accept=rules::IMPORT_ACCEPT
                    on:change=move |_| {
                        #[cfg(feature = "hydrate")]
                        input.pick(node, words);
                    }
                />
                <button
                    type="button"
                    class="medapp-btn"
                    disabled=move || reading.get()
                    on:click=move |_| {
                        if let Some(input) = node.get_untracked() {
                            input.click();
                        }
                    }
                >
                    {words.choose}
                </button>
                <span class="medapp-meta min-w-0 break-words">
                    {move || input.name.get().unwrap_or_else(|| words.accepted.to_owned())}
                </span>
                {move || {
                    input
                        .name
                        .with(Option::is_some)
                        .then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="medapp-btn medapp-btn--tertiary"
                                    disabled=move || reading.get()
                                    on:click=move |_| {
                                        input.error.set(None);
                                        input.drop_file(node);
                                    }
                                >
                                    {words.remove}
                                </button>
                            }
                        })
                }}
            </div>
            <label class="medapp-fieldset mt-4">
                <span class="medapp-label">{words.paste_label}</span>
                <textarea
                    class="medapp-field"
                    dir="auto"
                    rows="6"
                    maxlength=rules::IMPORT_PASTE_CHARS.to_string()
                    disabled=move || input.name.with(Option::is_some) || reading.get()
                    placeholder=words.paste_placeholder
                    prop:value=move || input.text.get()
                    on:input=move |e| input.text.set(event_target_value(&e))
                >
                    {input.text.get_untracked()}
                </textarea>
            </label>
            <div class="mt-4 flex flex-wrap items-center gap-2">
                <button
                    type="button"
                    class="medapp-btn"
                    aria-busy=move || reading.get().then_some("true")
                    disabled=move || reading.get() || !input.filled()
                    on:click=move |_| on_read.run(())
                >
                    {words.read}
                </button>
                {move || {
                    reading
                        .get()
                        .then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="medapp-btn medapp-btn--tertiary"
                                    on:click=move |_| input.stop()
                                >
                                    {words.stop}
                                </button>
                            }
                        })
                }}
            </div>
            {move || {
                reading
                    .get()
                    .then(|| {
                        view! {
                            <div role="status" class="mt-4">
                                <p class="medapp-meta">{words.reading}</p>
                                {row_skeleton()}
                            </div>
                        }
                    })
            }}
        </div>
    }
}

/* ------------------------------ the preview ------------------------------ */

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    cycle_year: i32,
    cycle_from: String,
    truncated: bool,
    dropped: u32,
    rows: Vec<PreviewRow>,
    remaining_today: Option<i64>,
    daily_cap: Option<i64>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreviewRow {
    key: String,
    school_name: String,
    school: Option<School>,
    program: String,
    milestones: Vec<PreviewMilestone>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreviewMilestone {
    #[serde(rename = "type")]
    kind: String,
    date: String,
    year_inferred: bool,
    ambiguous: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct EditMilestone {
    kind: String,
    date: String,
    year_inferred: bool,
    ambiguous: bool,
    /// The member unticked a date that would be added.
    skip: bool,
    /// The member ticked a date that conflicts, to replace the one on the tracker.
    replace: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct EditRow {
    key: String,
    school_name: String,
    school: Option<School>,
    program: String,
    include: bool,
    milestones: Vec<EditMilestone>,
}

/// What the tracker has for one school and program: type to date.
type Existing = HashMap<String, String>;
type Index = HashMap<(String, String), Existing>;

fn editable(rows: Vec<PreviewRow>) -> Vec<EditRow> {
    rows.into_iter()
        .map(|r| EditRow {
            key: r.key,
            include: r.school.is_some(),
            school_name: r.school_name,
            school: r.school,
            program: r.program,
            milestones: r
                .milestones
                .into_iter()
                .map(|m| EditMilestone {
                    kind: m.kind,
                    date: m.date,
                    year_inferred: m.year_inferred,
                    ambiguous: m.ambiguous,
                    skip: false,
                    replace: false,
                })
                .collect(),
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Fate {
    New,
    Same,
    Conflict,
    Invalid,
}

fn fate(m: &EditMilestone, existing: Option<&Existing>, cycle: i32, now: f64) -> Fate {
    if rules::date_problem(cycle, &m.date, now) {
        return Fate::Invalid;
    }
    match existing.and_then(|e| e.get(&m.kind)) {
        None => Fate::New,
        Some(was) if *was == m.date => Fate::Same,
        Some(_) => Fate::Conflict,
    }
}

fn writes(row: &EditRow, m: &EditMilestone, fate: Fate) -> bool {
    if !row.include || row.school.is_none() {
        return false;
    }
    match fate {
        Fate::New => !m.skip,
        Fate::Conflict => m.replace,
        _ => false,
    }
}

fn existing_of<'a>(index: &'a Index, row: &EditRow) -> Option<&'a Existing> {
    index.get(&(row.school.as_ref()?.slug.clone(), row.program.clone()))
}

/// A year the file did not write is chosen again for the new cycle.
fn retarget(rows: &mut [EditRow], cycle: i32) {
    for m in rows.iter_mut().flat_map(|r| &mut r.milestones).filter(|m| m.year_inferred) {
        if rules::day_at(&m.date).is_none() {
            continue;
        }
        let (Ok(month), Ok(day)) = (m.date[5..7].parse(), m.date[8..10].parse::<u32>()) else { continue };
        if let Some(year) = rules::infer_year(&m.kind, month, day, cycle) {
            m.date = format!("{year:04}-{month:02}-{day:02}");
        }
    }
}

/// The save body, with how many dates, schools and replacements it holds.
fn save_body(rows: &[EditRow], index: &Index, cycle: i32, now: f64) -> (Value, [usize; 3]) {
    let mut counts = [0; 3];
    let mut out = Vec::new();
    for row in rows {
        let Some(school) = &row.school else { continue };
        let existing = existing_of(index, row);
        let milestones: Vec<Value> = row
            .milestones
            .iter()
            .filter_map(|m| {
                let fate = fate(m, existing, cycle, now);
                writes(row, m, fate).then(|| {
                    counts[0] += 1;
                    counts[2] += usize::from(fate == Fate::Conflict);
                    json!({ "type": m.kind, "date": m.date, "overwrite": fate == Fate::Conflict })
                })
            })
            .collect();
        if !milestones.is_empty() {
            counts[1] += 1;
            out.push(json!({ "slug": school.slug, "program": row.program, "milestones": milestones }));
        }
    }
    (json!({ "cycleYear": cycle, "rows": out }), counts)
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    cycle_year: i32,
    added: u32,
    overwritten: u32,
    unchanged: u32,
    conflicts: u32,
    invalid: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Input,
    Preview,
    Saved,
}

fn words() -> Words {
    let t = use_t("medschools");
    Words {
        notice: t.s(
            "import-notice",
            "The file's text is sent to our AI provider to read it. RMH does not keep the file, and nothing is saved until you press Add.",
        ),
        only: t.s("import-dates-only", "Only application dates are read. Essays and notes are ignored."),
        choose: t.s("import-choose", "Choose a file"),
        accepted: t.s("import-accepted", "A spreadsheet, Word document, PDF or text file, up to 2 MB"),
        remove: t.s("import-remove-file", "Remove file"),
        paste_label: t.s("import-paste-label", "Or paste the text"),
        paste_placeholder: t.s("import-paste-placeholder", "School, submitted, secondary received, interview invite"),
        read: t.s("import-read", "Read my dates"),
        stop: t.s("import-stop", "Stop"),
        reading: t.s("import-reading", "Reading your dates. This can take a minute."),
        too_large: (
            "MEDSCHOOLS_IMPORT_TOO_LARGE",
            "That file is over 2 MB. Export just the sheet with your dates and try again",
        ),
        unsupported: (
            "MEDSCHOOLS_IMPORT_UNSUPPORTED",
            "That file could not be read. Use a spreadsheet (.xlsx or .csv), a Word document (.docx), a PDF or a text file",
        ),
    }
}

#[component]
pub fn TrackerImport(
    /// The cycle the page shows.
    cycle_year: i32,
    #[prop(into)] on_close: Callback<()>,
    #[prop(into)] on_saved: Callback<i32>,
) -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let now = web::now();
    let stage = RwSignal::new(Stage::Input);
    let input = Input::new();
    let preview = RwSignal::new(None::<Preview>);
    let rows = RwSignal::new(Vec::<EditRow>::new());
    let cycle = RwSignal::new(cycle_year);
    let saving = RwSignal::new(false);
    let saved = RwSignal::new(None::<Saved>);
    let tracker =
        use_query::<Tracker>(move || (stage.get() == Stage::Preview).then(|| tracker_path(Some(cycle.get()))));
    let index = Memo::new(move |_| {
        let mut out = Index::new();
        let data = tracker.data.get();
        let Some(c) = data.as_ref().and_then(|d| d.cycle.as_ref()).filter(|c| c.cycle_year == cycle.get()) else {
            return out;
        };
        for a in &c.applications {
            let dates = a.milestones.iter().map(|m| (m.kind.clone(), m.date.clone())).collect();
            out.insert((a.school.slug.clone(), a.program.clone()), dates);
        }
        out
    });
    let totals = Memo::new(move |_| rows.with(|r| index.with(|i| save_body(r, i, cycle.get(), now).1)));
    let ready = Memo::new(move |_| tracker.data.with(Option::is_some) && tracker.error.with(Option::is_none));

    let read = move |()| {
        input.read::<Preview>("/api/medschools/me/tracker/import/parse", move |res| {
            let _ = cycle.try_set(res.cycle_year);
            let _ = rows.try_set(editable(res.rows.clone()));
            let _ = preview.try_set(Some(res));
            let _ = stage.try_set(Stage::Preview);
        });
    };
    let save = move || {
        saving.set(true);
        input.error.set(None);
        let body = rows.with_untracked(|r| index.with_untracked(|i| save_body(r, i, cycle.get_untracked(), now).0));
        web::spawn(async move {
            match net::call::<Saved>("POST", "/api/medschools/me/tracker/import/save", Some(body), net::WAIT).await {
                Ok(res) => {
                    held.refresh().await;
                    let _ = saved.try_set(Some(res));
                    let _ = stage.try_set(Stage::Saved);
                }
                Err(refused) => {
                    let _ = input.error.try_set(Some(refused.text()));
                }
            }
            let _ = saving.try_set(false);
        });
    };

    let choices = Signal::derive(move || {
        let mut all = rules::cycle_choices(now);
        if !all.contains(&cycle.get()) {
            all.insert(0, cycle.get());
        }
        all.into_iter().map(|y| (y.to_string(), rules::cycle_label(y))).collect::<Vec<_>>()
    });
    let cycle_word = t.s("tracker-cycle-label", "Cycle");

    let preview_view = move |p: Preview| {
        let from = match p.cycle_from.as_str() {
            "dates" => t.s("import-cycle-dates", "Chosen from the dates in your file."),
            "hint" => t.s("import-cycle-hint", "Chosen from the cycle your file names."),
            _ => t.s("import-cycle-default", "Your file has no cycle, so this is the current one."),
        };
        let remaining = p.remaining_today.zip(p.daily_cap).map(|(left, cap)| {
            t.with(
                "import-remaining",
                "{{left}} of {{cap}} questions and imports left today.",
                &[("left", &left), ("cap", &cap)],
            )
            .into_owned()
        });
        let state = Memo::new(move |_| {
            if tracker.error.with(Option::is_some) {
                2
            } else if tracker.data.with(Option::is_none) {
                0
            } else {
                1
            }
        });
        view! {
            <div class="mt-3">
                <div class="medapp-form border-b border-app-border pb-3">
                    <label class="medapp-fieldset">
                        <span class="medapp-label">{cycle_word}</span>
                        <Select
                            label=cycle_word
                            value=Signal::derive(move || cycle.get().to_string())
                            options=choices
                            on_change=Callback::new(move |v: String| {
                                if let Ok(year) = v.parse() {
                                    cycle.set(year);
                                    rows.update(|r| retarget(r, year));
                                }
                            })
                        />
                    </label>
                    <p class="medapp-meta min-w-0 flex-1">{from}</p>
                </div>
                {p
                    .truncated
                    .then(|| {
                        view! {
                            <p class="medapp-meta mt-2">
                                {t.s("import-truncated", "The file was long, so only the first part was read.")}
                            </p>
                        }
                    })}
                {(p.dropped > 0)
                    .then(|| {
                        view! {
                            <p class="medapp-meta mt-2">
                                {t
                                    .with(
                                        "import-dropped",
                                        "{{dropped}} dates were left out: not in your file, not real, or outside the cycle.",
                                        &[("dropped", &p.dropped)],
                                    )
                                    .into_owned()}
                            </p>
                        }
                    })}
                {move || match state.get() {
                    0 => view! {
                        <div role="status" aria-busy="true">
                            {row_skeleton()}
                            <span class="sr-only">
                                {t.s("import-tracker-loading", "Checking your tracker for dates already there…")}
                            </span>
                        </div>
                    }
                        .into_any(),
                    2 => view! {
                        <div class="py-4">
                            <p class="medapp-text" role="alert">
                                {t.s("import-tracker-failed", "Could not check your tracker for dates already there.")}
                            </p>
                            <button type="button" class="medapp-btn mt-2" on:click=move |_| tracker.refetch()>
                                {t.s("retry", "Try again")}
                            </button>
                        </div>
                    }
                        .into_any(),
                    _ => view! { <PreviewRows rows=rows index=index cycle=cycle /> }.into_any(),
                }}
                <div class="mt-4 flex flex-wrap items-center gap-3">
                    <button
                        type="button"
                        class="medapp-btn medapp-btn--primary"
                        data-variant="primary"
                        aria-busy=move || saving.get().then_some("true")
                        disabled=move || saving.get() || totals.get()[0] == 0 || !ready.get()
                        on:click=move |_| save()
                    >
                        {t.s("import-add", "Add to my tracker")}
                    </button>
                    <button
                        type="button"
                        class="medapp-btn medapp-btn--tertiary"
                        disabled=move || saving.get()
                        on:click=move |_| {
                            stage.set(Stage::Input);
                            preview.set(None);
                            input.error.set(None);
                        }
                    >
                        {t.s("import-back", "Start over")}
                    </button>
                    <p class="medapp-meta min-w-0 flex-1" aria-live="polite">
                        {move || {
                            let [dates, schools, replacing] = totals.get();
                            let mut text = if dates == 0 {
                                t.s("import-nothing", "Nothing is ticked to add.").to_owned()
                            } else {
                                t.with(
                                        "import-summary",
                                        "{{dates}} dates for {{schools}} schools will be added.",
                                        &[("dates", &dates), ("schools", &schools)],
                                    )
                                    .into_owned()
                            };
                            if replacing > 0 {
                                text.push(' ');
                                text.push_str(
                                    &t
                                        .with(
                                            "import-summary-replacing",
                                            "{{replacing}} will replace a date you have.",
                                            &[("replacing", &replacing)],
                                        ),
                                );
                            }
                            text
                        }}
                    </p>
                </div>
                {remaining.map(|r| view! { <p class="medapp-meta mt-2">{r}</p> })}
            </div>
        }
    };

    let saved_view = move |s: Saved| {
        let done = t
            .with(
                "import-saved",
                "Added {{added}} dates and replaced {{overwritten}}.",
                &[("added", &s.added), ("overwritten", &s.overwritten)],
            )
            .into_owned();
        let rest = (s.unchanged + s.conflicts + s.invalid > 0).then(|| {
            t.with(
                "import-saved-rest",
                "{{unchanged}} were already there, {{conflicts}} kept your date, {{invalid}} could not be added.",
                &[("unchanged", &s.unchanged), ("conflicts", &s.conflicts), ("invalid", &s.invalid)],
            )
            .into_owned()
        });
        view! {
            <div class="mt-3">
                <p class="medapp-text" role="status">{done}</p>
                {rest.map(|r| view! { <p class="medapp-meta mt-1">{r}</p> })}
                <button type="button" class="medapp-btn mt-4" on:click=move |_| on_saved.run(s.cycle_year)>
                    {t.s("import-done", "Back to my tracker")}
                </button>
            </div>
        }
    };

    view! {
        <section aria-labelledby="import-heading" class="medapp-panel medapp-panel--padded">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <h2 id="import-heading" class="medapp-h2">
                    {t.s("import-title", "Import from a file")}
                </h2>
                {move || {
                    (stage.get() != Stage::Saved)
                        .then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="medapp-btn medapp-btn--tertiary"
                                    disabled=move || saving.get()
                                    on:click=move |_| on_close.run(())
                                >
                                    {t.s("tracker-cancel", "Cancel")}
                                </button>
                            }
                        })
                }}
            </div>
            {move || match stage.get() {
                Stage::Input => view! { <FileOrPaste input=input words=words() on_read=read /> }.into_any(),
                Stage::Preview => preview.get_untracked().map(preview_view).into_any(),
                Stage::Saved => saved.get_untracked().map(saved_view).into_any(),
            }}
            {input.alert()}
        </section>
    }
}

/// One row per school: its program and each date, with what would happen to it.
#[component]
fn PreviewRows(rows: RwSignal<Vec<EditRow>>, index: Memo<Index>, cycle: RwSignal<i32>) -> impl IntoView {
    view! {
        <ul class="medapp-list">
            <For each=move || rows.with(|r| r.iter().map(|r| r.key.clone()).collect::<Vec<_>>()) key=|k| k.clone() let:key>
                <PreviewLine rows=rows index=index cycle=cycle key=key />
            </For>
        </ul>
    }
}

#[component]
fn PreviewLine(rows: RwSignal<Vec<EditRow>>, index: Memo<Index>, cycle: RwSignal<i32>, key: String) -> impl IntoView {
    let t = use_t("medschools");
    let now = web::now();
    let key = StoredValue::new(key);
    let find = move |r: &[EditRow]| r.iter().find(|r| key.with_value(|k| r.key == *k)).cloned();
    let Some(first) = rows.with_untracked(|r| find(r)) else { return ().into_any() };
    let row = Memo::new(move |before: Option<&EditRow>| {
        rows.with(|r| find(r)).or_else(|| before.cloned()).unwrap_or_else(|| first.clone())
    });
    let patch = move |change: &dyn Fn(&mut EditRow)| {
        rows.update(|r| {
            if let Some(row) = r.iter_mut().find(|r| key.with_value(|k| r.key == *k)) {
                change(row);
            }
        });
    };
    let school = Memo::new(move |_| row.with(|r| r.school.clone()));
    let unrecognised = t.s("import-unrecognised-school", "Unrecognised school");
    let written =
        move || row.with(|r| if r.school_name.is_empty() { unrecognised.to_owned() } else { r.school_name.clone() });
    let head = move || {
        let school = school.get();
        let name = school.as_ref().map_or_else(written, |s| s.name.clone());
        let meta = match &school {
            Some(s) => t
                .with("import-row-meta", "{{degree}} · {{state}}", &[("degree", &s.degree), ("state", &s.state)])
                .into_owned(),
            None => t.s("import-unmatched", "Could not match this school. Pick it below.").to_owned(),
        };
        let label = t.with("import-row-label", "Include {{school}}", &[("school", &name)]).into_owned();
        let matched = school.is_some();
        let program = school.map(|s| {
            let options: Vec<(String, String)> = ["REG", "PHD"]
                .into_iter()
                .map(|p| (p.to_owned(), labels::program(p, Some(&s.degree)).to_owned()))
                .collect();
            view! {
                <Select
                    label=t.s("program-select-label", "Program")
                    value=Signal::derive(move || row.with(|r| r.program.clone()))
                    options=options
                    disabled=Signal::derive(move || !row.with(|r| r.include))
                    on_change=Callback::new(move |v: String| patch(&|r| r.program = v.clone()))
                />
            }
        });
        view! {
            <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                <label class="flex min-h-11 min-w-48 flex-1 items-center gap-2 pointer-coarse:min-h-11">
                    <Check
                        checked=Signal::derive(move || row.with(|r| r.include))
                        disabled=Signal::derive(move || !matched)
                        label=label
                        on_change=Callback::new(move |on| patch(&|r| r.include = on))
                    />
                    <span class="min-w-0">
                        <span class="medapp-text block">{name}</span>
                        <span class="medapp-meta block">{meta}</span>
                    </span>
                </label>
                {program}
            </div>
        }
    };
    let below = move || match school.get() {
        None => {
            let label = t
                .with(
                    "import-pick-search",
                    "Pick the school for \"{{name}}\"",
                    &[("name", &row.with_untracked(|r| r.school_name.clone()))],
                )
                .into_owned();
            view! {
                <div class="mt-2">
                    <SchoolSearch
                        label=label
                        placeholder=t.s("import-pick-placeholder", "Search schools")
                        max=6
                        on_pick=Callback::new(move |s: School| {
                            patch(
                                &|r| {
                                    r.school = Some(s.clone());
                                    r.include = true;
                                },
                            );
                        })
                    />
                </div>
            }
            .into_any()
        }
        Some(s) => {
            let kinds: Vec<String> = row.with_untracked(|r| r.milestones.iter().map(|m| m.kind.clone()).collect());
            let lines = kinds
                .into_iter()
                .map(|kind| milestone_line(row, index, cycle, key, rows, s.short_name.clone(), kind, now))
                .collect_view();
            let nothing = move || {
                let cycle = cycle.get();
                row.with(|r| {
                    r.include
                        && index.with(|i| {
                            let existing = existing_of(i, r);
                            !r.milestones.iter().any(|m| writes(r, m, fate(m, existing, cycle, now)))
                        })
                })
            };
            view! {
                <ul class="m-0 mt-1 list-none p-0 ps-6 pointer-coarse:ps-7">{lines}</ul>
                {move || {
                    nothing()
                        .then(|| {
                            view! {
                                <p class="medapp-meta mt-1 ps-6 pointer-coarse:ps-7">
                                    {t.s("import-row-nothing", "Nothing here will be added.")}
                                </p>
                            }
                        })
                }}
            }
            .into_any()
        }
    };
    view! { <li>{head} {below}</li> }.into_any()
}

#[allow(clippy::too_many_arguments)]
fn milestone_line(
    row: Memo<EditRow>,
    index: Memo<Index>,
    cycle: RwSignal<i32>,
    key: StoredValue<String>,
    rows: RwSignal<Vec<EditRow>>,
    school: String,
    kind: String,
    now: f64,
) -> impl IntoView {
    let t = use_t("medschools");
    let kind = StoredValue::new(kind);
    let school = StoredValue::new(school);
    let label = labels::milestone(&kind.get_value());
    let line = Memo::new(move |_| {
        row.with(|r| {
            let m = r.milestones.iter().find(|m| kind.with_value(|k| m.kind == *k))?.clone();
            index.with(|i| {
                let existing = existing_of(i, r);
                let was = existing.and_then(|e| e.get(&m.kind)).cloned();
                Some((fate(&m, existing, cycle.get(), now), was, m, r.include))
            })
        })
    });
    let patch = move |change: &dyn Fn(&mut EditMilestone)| {
        rows.update(|r| {
            let found = r
                .iter_mut()
                .find(|r| key.with_value(|k| r.key == *k))
                .and_then(|r| r.milestones.iter_mut().find(|m| kind.with_value(|k| m.kind == *k)));
            if let Some(m) = found {
                change(m);
            }
        });
    };
    let tick = move || {
        let (fate, was, _, _) = line.get()?;
        let words = match fate {
            Fate::New => t.with("import-tick-add", "Add {{label}}", &[("label", &label)]),
            Fate::Conflict if was.is_some() => t.with("import-tick-replace", "Replace {{label}}", &[("label", &label)]),
            _ => return None,
        };
        let named = t
            .with(
                "import-tick-label",
                "{{action}} for {{school}}",
                &[("school", &school.get_value()), ("action", &words)],
            )
            .into_owned();
        let new = fate == Fate::New;
        Some(view! {
            <Check
                checked=Signal::derive(move || {
                    line.get().is_some_and(|(_, _, m, include)| include && if new { !m.skip } else { m.replace })
                })
                disabled=Signal::derive(move || !line.get().is_some_and(|(_, _, _, include)| include))
                label=named
                on_change=Callback::new(move |on: bool| {
                    patch(&|m| if new { m.skip = !on } else { m.replace = on })
                })
            />
        })
    };
    let shape = Memo::new(move |_| line.with(|l| l.as_ref().map(|(f, was, _, _)| (*f, was.is_some()))));
    let meta = move || {
        let (fate, was, m, _) = line.get()?;
        let mut text = match (fate, was) {
            (Fate::Same, _) => t.s("import-same", "Already on your tracker with this date.").to_owned(),
            (Fate::Conflict, Some(was)) => t
                .with(
                    "import-conflict",
                    "Your tracker has {{date}}. Tick to replace it; unticked, it stays.",
                    &[("date", &rules::day_words(&was, true))],
                )
                .into_owned(),
            (Fate::Invalid, _) => {
                t.s("import-invalid", "This date is outside the cycle, so it will not be added.").to_owned()
            }
            _ => String::new(),
        };
        if m.year_inferred && fate != Fate::Invalid {
            let year = m.date.get(..4).unwrap_or_default();
            text.push(' ');
            text.push_str(&t.with(
                "import-year-inferred",
                "The file had no year; {{year}} was chosen. Check it.",
                &[("year", &year)],
            ));
        }
        if m.ambiguous && fate != Fate::Invalid {
            text.push(' ');
            text.push_str(t.s("import-ambiguous", "Day and month could be the other way round. Check it."));
        }
        Some(text)
    };
    let date_label = t
        .with(
            "import-date-label",
            "{{label}} date for {{school}}",
            &[("label", &label), ("school", &school.get_value())],
        )
        .into_owned();
    let window = move || rules::date_window(cycle.get(), now);
    let date = move || line.with(|l| l.as_ref().map(|(_, _, m, _)| m.date.clone()).unwrap_or_default());
    view! {
        <li class="flex flex-wrap items-center gap-x-3 gap-y-1 py-1">
            <label class="flex min-h-11 min-w-44 flex-1 items-center gap-2 sm:min-h-9 pointer-coarse:min-h-11">
                {move || {
                    shape.get();
                    untrack(tick)
                        .map(IntoAny::into_any)
                        .unwrap_or_else(|| view! { <span class="medapp-check" aria-hidden="true"></span> }.into_any())
                }}
                <span class="medapp-text">{label}</span>
            </label>
            <input
                type="date"
                class="medapp-field"
                min=move || window().0
                max=move || window().1
                value=untrack(date)
                prop:value=date
                disabled=move || !row.with(|r| r.include)
                aria-label=date_label
                on:input=move |e| {
                    let day = event_target_value(&e);
                    if !day.is_empty() {
                        // Theirs now: no cycle change moves it, and no flag is left on it.
                        patch(&|m| {
                            m.date = day.clone();
                            m.year_inferred = false;
                            m.ambiguous = false;
                        });
                    }
                }
            />
            <p class="medapp-meta basis-full ps-6 pointer-coarse:ps-7">{meta}</p>
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(include: bool, milestones: &[(&str, &str, bool)]) -> EditRow {
        EditRow {
            key: "duke|REG".into(),
            school_name: "Duke".into(),
            school: Some(School {
                slug: "duke".into(),
                name: "Duke".into(),
                short_name: "Duke".into(),
                degree: "MD".into(),
                state: "NC".into(),
                city: String::new(),
            }),
            program: "REG".into(),
            include,
            milestones: milestones
                .iter()
                .map(|(kind, date, inferred)| EditMilestone {
                    kind: (*kind).into(),
                    date: (*date).into(),
                    year_inferred: *inferred,
                    ambiguous: false,
                    skip: false,
                    replace: false,
                })
                .collect(),
        }
    }

    #[test]
    fn only_new_and_ticked_dates_are_sent() {
        let now = rules::day_at("2026-10-10").unwrap().ms() as f64;
        let mut rows = vec![row(
            true,
            &[
                ("SECONDARY", "2026-07-02", false),
                ("INTERVIEW", "2026-09-02", false),
                ("COMPLETE", "2026-08-01", false),
                ("HOLD", "2026-12-01", false),
            ],
        )];
        let existing: Existing =
            [("INTERVIEW".to_owned(), "2026-09-01".to_owned()), ("COMPLETE".to_owned(), "2026-08-01".to_owned())]
                .into();
        let index: Index = [(("duke".to_owned(), "REG".to_owned()), existing)].into();
        let (body, counts) = save_body(&rows, &index, 2027, now);
        assert_eq!(counts, [1, 1, 0]);
        assert_eq!(
            body,
            json!({"cycleYear": 2027, "rows": [{"slug": "duke", "program": "REG", "milestones": [
                {"type": "SECONDARY", "date": "2026-07-02", "overwrite": false}]}]})
        );
        rows[0].milestones[1].replace = true;
        assert_eq!(save_body(&rows, &index, 2027, now).1, [2, 1, 1]);
        rows[0].include = false;
        assert_eq!(save_body(&rows, &index, 2027, now).1, [0, 0, 0]);
    }

    #[test]
    fn a_new_cycle_moves_only_years_the_file_did_not_write() {
        let mut rows = vec![row(true, &[("SECONDARY", "2026-07-02", true), ("INTERVIEW", "2026-09-02", false)])];
        retarget(&mut rows, 2026);
        assert_eq!(rows[0].milestones[0].date, "2025-07-02");
        assert_eq!(rows[0].milestones[1].date, "2026-09-02");
    }
}
