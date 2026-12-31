//! The list import (`ui/lists/import/`): a file or pasted text is read into a preview of school names, and nothing is
//! saved until "Add to list".

use std::collections::HashSet;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::i18n::use_t;

use super::data::{Held, List};
use crate::ui::{SchoolCrest, labels};
use crate::views::tracker::net;
use crate::views::tracker::rules;
use crate::views::tracker::widgets::{Check, School, SchoolSearch, Select};
use crate::views::tracker::{FileOrPaste, Input, Words};
use crate::web;

/// Under the row's words: the checkbox and its gap.
const INDENT: &str = "ps-8 pointer-coarse:ps-9";

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    truncated: bool,
    dropped: usize,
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
}

#[derive(Clone, Debug, PartialEq)]
struct EditRow {
    key: String,
    school_name: String,
    school: Option<School>,
    program: String,
    include: bool,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    list: SavedList,
    added: usize,
    already_there: u32,
    invalid: u32,
}

#[derive(Clone, Deserialize)]
struct SavedList {
    name: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Fate {
    Add,
    There,
    Duplicate,
    Skip,
    Unmatched,
}

/// `slug|program` of what a list holds.
type Holds = HashSet<String>;

fn key_of(row: &EditRow) -> Option<String> {
    Some(format!("{}|{}", row.school.as_ref()?.slug, row.program))
}

fn holds(list: Option<&List>) -> Holds {
    list.map(|l| l.items.iter().map(|i| format!("{}|{}", i.school.slug, i.program)).collect()).unwrap_or_default()
}

/// Each row's fate, in order.
fn fates(rows: &[EditRow], existing: &Holds) -> Vec<Fate> {
    let mut seen = HashSet::new();
    rows.iter()
        .map(|row| {
            let Some(key) = key_of(row) else { return Fate::Unmatched };
            if existing.contains(&key) {
                Fate::There
            } else if !row.include {
                Fate::Skip
            } else if !seen.insert(key) {
                Fate::Duplicate
            } else {
                Fate::Add
            }
        })
        .collect()
}

/// The save body: only the rows that will be added. A new list is named, an old one by its id.
fn save_body(rows: &[EditRow], existing: &Holds, list: Option<&str>, name: &str) -> Value {
    let items: Vec<Value> = rows
        .iter()
        .zip(fates(rows, existing))
        .filter(|(_, fate)| *fate == Fate::Add)
        .filter_map(|(row, _)| Some(json!({ "slug": row.school.as_ref()?.slug, "program": row.program })))
        .collect();
    let target = match list {
        Some(id) => json!({ "listId": id }),
        None => json!({ "newList": name.trim() }),
    };
    json!({ "target": target, "items": items })
}

fn words() -> Words {
    let t = use_t("medschools");
    Words {
        notice: t.s(
            "lists-import-notice",
            "The file's text is sent to our AI provider to read it. RMH does not keep the file, and nothing is saved until you press Add.",
        ),
        only: t.s(
            "lists-import-names-only",
            "Only school names are read, with MD-PhD or DO-PhD where your file says so. Everything else is ignored.",
        ),
        choose: t.s("lists-import-choose", "Choose a file"),
        accepted: t.s("lists-import-accepted", "A spreadsheet, Word document, PDF or text file, up to 2 MB"),
        remove: t.s("lists-import-remove-file", "Remove file"),
        paste_label: t.s("lists-import-paste-label", "Or paste the text"),
        paste_placeholder: t.s("lists-import-paste-placeholder", "One school per line, e.g. Duke, UCSF, Johns Hopkins MD-PhD"),
        read: t.s("lists-import-read", "Read the schools"),
        stop: t.s("lists-import-stop", "Stop"),
        reading: t.s("lists-import-reading", "Reading your schools. This can take a minute."),
        too_large: (
            "MEDSCHOOLS_LIST_IMPORT_TOO_LARGE",
            "That file is over 2 MB. Save just the school names in a smaller file, or paste them",
        ),
        unsupported: (
            "MEDSCHOOLS_LIST_IMPORT_UNSUPPORTED",
            "That file could not be read. Use a spreadsheet (.xlsx or .csv), a Word document (.docx), a PDF or a text file with your school names",
        ),
    }
}

#[component]
pub fn ListImport(
    /// The list the schools go into, followed as it is read again; None for a new list.
    list: Option<Memo<List>>,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let input = Input::new();
    let preview = RwSignal::new(None::<Preview>);
    let saved = RwSignal::new(None::<Saved>);
    let rows = RwSignal::new(Vec::<EditRow>::new());
    let name = RwSignal::new(t.s("lists-import-new-default", "Imported schools").to_owned());
    let saving = RwSignal::new(false);
    let existing = Memo::new(move |_| list.map(|l| l.with(|l| holds(Some(l)))).unwrap_or_default());
    let had = move || list.map_or(0, |l| l.with(|l| l.items.len()));
    let adding = Memo::new(move |_| {
        rows.with(|r| existing.with(|e| fates(r, e).into_iter().filter(|f| *f == Fate::Add).count()))
    });
    let over = Memo::new(move |_| had() + adding.get() > rules::ITEMS_PER_LIST);
    let problem = Memo::new(move |_| {
        if list.is_some() {
            return None;
        }
        name.with(|n| {
            let clean = n.trim();
            if clean.is_empty() { Some("empty") } else { (clean.chars().count() > rules::LIST_NAME).then_some("long") }
        })
    });

    let read = move |()| {
        input.read::<Preview>("/api/medschools/me/lists/import/parse", move |res| {
            let editable = existing.with_untracked(|existing| {
                res.rows
                    .iter()
                    .map(|r| {
                        let mut row = EditRow {
                            key: r.key.clone(),
                            school_name: r.school_name.clone(),
                            school: r.school.clone(),
                            program: r.program.clone(),
                            include: false,
                        };
                        row.include = key_of(&row).is_some_and(|k| !existing.contains(&k));
                        row
                    })
                    .collect::<Vec<_>>()
            });
            let _ = rows.try_set(editable);
            let _ = preview.try_set(Some(res));
        });
    };
    let save = move || {
        // A second press sends nothing.
        if saving.get_untracked() {
            return;
        }
        saving.set(true);
        input.error.set(None);
        let id = list.map(|l| l.with_untracked(|l| l.id.clone()));
        let body =
            rows.with_untracked(|r| existing.with_untracked(|e| save_body(r, e, id.as_deref(), &name.get_untracked())));
        web::spawn(async move {
            match net::call::<Saved>("POST", "/api/medschools/me/lists/import/save", Some(body), net::WAIT).await {
                Ok(res) => {
                    held.refresh().await;
                    let _ = saved.try_set(Some(res));
                }
                Err(refused) => {
                    let _ = input.error.try_set(Some(refused.text()));
                }
            }
            let _ = saving.try_set(false);
        });
    };

    let heading = match list {
        Some(list) => {
            let into = list.with_untracked(|l| l.name.clone());
            t.with("lists-import-into-title", "Import into {{name}}", &[("name", &into)]).into_owned()
        }
        None => t.s("lists-import-new-title", "Import a new list").to_owned(),
    };

    let preview_view = move |p: Preview| {
        let name_field = list.is_none().then(|| {
            view! {
                <label class="medapp-fieldset border-b border-app-border pb-3">
                    <span class="medapp-label">{t.s("lists-import-name-label", "List name")}</span>
                    <input
                        class="medapp-field"
                        maxlength=(rules::LIST_NAME * 2).to_string()
                        aria-invalid=move || problem.get().map(|_| "true")
                        value=name.get_untracked()
                        prop:value=move || name.get()
                        on:input=move |e| name.set(event_target_value(&e))
                    />
                    {move || match problem.get() {
                        Some("empty") => {
                            Some(
                                view! {
                                    <span class="medapp-meta">
                                        {t.s("lists-import-name-empty", "Give the list a name.").to_owned()}
                                    </span>
                                },
                            )
                        }
                        Some(_) => {
                            Some(
                                view! {
                                    <span class="medapp-meta">
                                        {t
                                            .with(
                                                "lists-import-name-long",
                                                "Use {{max}} characters or fewer.",
                                                &[("max", &rules::LIST_NAME)],
                                            )
                                            .into_owned()}
                                    </span>
                                },
                            )
                        }
                        None => None,
                    }}
                </label>
            }
        });
        let truncated = p.truncated.then(|| {
            t.with(
                "lists-import-truncated",
                "The file was long, so only the first part was read (a list holds {{max}} schools).",
                &[("max", &rules::ITEMS_PER_LIST)],
            )
            .into_owned()
        });
        let dropped = (p.dropped > 0).then(|| {
            t.count(
                "lists-import-dropped",
                "{{count}} name was left out because your file does not contain it.",
                "{{count}} names were left out because your file does not contain them.",
                p.dropped,
            )
        });
        let remaining = p.remaining_today.zip(p.daily_cap).map(|(left, cap)| {
            t.with(
                "lists-import-remaining",
                "{{left}} of {{cap}} questions and imports left today.",
                &[("left", &left), ("cap", &cap)],
            )
            .into_owned()
        });
        view! {
            <div class="mt-3">
                {name_field}
                {truncated.map(|words| view! { <p class="medapp-meta mt-2">{words}</p> })}
                {dropped.map(|words| view! { <p class="medapp-meta mt-2">{words}</p> })}
                <ul class="medapp-list">
                    <For
                        each=move || rows.with(|r| r.iter().map(|r| r.key.clone()).collect::<Vec<_>>())
                        key=|k| k.clone()
                        let:key
                    >
                        <PreviewLine rows=rows existing=existing key=key />
                    </For>
                </ul>
                <div class="mt-4 flex flex-wrap items-center gap-3">
                    <button
                        type="button"
                        class="medapp-btn medapp-btn--primary"
                        data-variant="primary"
                        aria-busy=move || saving.get().then_some("true")
                        disabled=move || {
                            saving.get() || adding.get() == 0 || over.get() || problem.get().is_some()
                        }
                        on:click=move |_| save()
                    >
                        {t.s("lists-import-add", "Add to list")}
                    </button>
                    <button
                        type="button"
                        class="medapp-btn medapp-btn--tertiary"
                        disabled=move || saving.get()
                        on:click=move |_| {
                            preview.set(None);
                            input.error.set(None);
                        }
                    >
                        {t.s("lists-import-back", "Start over")}
                    </button>
                    <p class="medapp-meta min-w-0 flex-1 basis-48" aria-live="polite">
                        {move || {
                            if over.get() {
                                t.with(
                                        "lists-import-over-cap",
                                        "A list holds up to {{max}} schools. Untick some to add the rest.",
                                        &[("max", &rules::ITEMS_PER_LIST)],
                                    )
                                    .into_owned()
                            } else if adding.get() == 0 {
                                t.s("lists-import-nothing", "Nothing is ticked to add.").to_owned()
                            } else {
                                t.count(
                                        "lists-import-summary",
                                        "{{count}} school will be added.",
                                        "{{count}} schools will be added.",
                                        adding.get(),
                                    )
                                    .into_owned()
                            }
                        }}
                    </p>
                </div>
                {remaining.map(|words| view! { <p class="medapp-meta mt-2">{words}</p> })}
            </div>
        }
    };
    let saved_view = move |s: Saved| {
        let done = t
            .count(
                "lists-import-saved",
                "Added {{count}} school to {{name}}.",
                "Added {{count}} schools to {{name}}.",
                s.added,
            )
            .replace("{{name}}", &s.list.name);
        let rest = (s.already_there + s.invalid > 0).then(|| {
            t.with(
                "lists-import-saved-rest",
                "Already there: {{there}}. Could not be added: {{invalid}}.",
                &[("there", &s.already_there), ("invalid", &s.invalid)],
            )
            .into_owned()
        });
        view! {
            <div class="mt-3">
                <p class="medapp-text" role="status">{done}</p>
                {rest.map(|words| view! { <p class="medapp-meta mt-1">{words}</p> })}
                <button type="button" class="medapp-btn mt-4" on:click=move |_| on_close.run(())>
                    {t.s("lists-import-done", "Back to my lists")}
                </button>
            </div>
        }
    };
    // 0: the file and the box; 1: the preview; 2: done.
    let stage =
        Memo::new(move |_| if saved.with(Option::is_some) { 2 } else { u8::from(preview.with(Option::is_some)) });

    view! {
        <section aria-labelledby="lists-import-heading" class="medapp-panel medapp-panel--padded">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <h2 id="lists-import-heading" class="medapp-h2 min-w-0 break-words">
                    {heading}
                </h2>
                {move || {
                    (stage.get() != 2)
                        .then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="medapp-btn medapp-btn--tertiary"
                                    disabled=move || saving.get()
                                    on:click=move |_| on_close.run(())
                                >
                                    {t.s("lists-import-cancel", "Cancel")}
                                </button>
                            }
                        })
                }}
            </div>
            {move || match stage.get() {
                0 => view! { <FileOrPaste input=input words=words() on_read=read /> }.into_any(),
                1 => preview.get_untracked().map(preview_view).into_any(),
                _ => saved.get_untracked().map(saved_view).into_any(),
            }}
            {input.alert()}
        </section>
    }
}

#[component]
fn PreviewLine(rows: RwSignal<Vec<EditRow>>, existing: Memo<Holds>, key: String) -> impl IntoView {
    let t = use_t("medschools");
    let key = StoredValue::new(key);
    let find = move |r: &[EditRow]| r.iter().find(|r| key.with_value(|k| r.key == *k)).cloned();
    let Some(first) = rows.with_untracked(|r| find(r)) else { return ().into_any() };
    let row = Memo::new(move |before: Option<&EditRow>| {
        rows.with(|r| find(r)).or_else(|| before.cloned()).unwrap_or_else(|| first.clone())
    });
    let fate = Memo::new(move |_| {
        rows.with(|r| {
            let at = r.iter().position(|r| key.with_value(|k| r.key == *k));
            existing.with(|e| at.and_then(|at| fates(r, e).get(at).copied())).unwrap_or(Fate::Skip)
        })
    });
    let patch = move |change: &dyn Fn(&mut EditRow)| {
        rows.update(|r| {
            if let Some(row) = r.iter_mut().find(|r| key.with_value(|k| r.key == *k)) {
                change(row);
            }
        });
    };
    let school = Memo::new(move |_| row.with(|r| r.school.clone()));
    let unrecognised = t.s("lists-import-unrecognised", "Unrecognised school");
    let head = move || {
        let school = school.get();
        let written = row.with_untracked(|r| r.school_name.clone());
        let shown = match &school {
            Some(s) => s.name.clone(),
            None if written.is_empty() => unrecognised.to_owned(),
            None => written.clone(),
        };
        let label = t.with("lists-import-row-label", "Add {{school}}", &[("school", &shown)]).into_owned();
        let title = school.as_ref().map_or_else(|| unrecognised.to_owned(), |s| s.name.clone());
        let meta = match &school {
            Some(s) => t
                .with("lists-import-row-meta", "{{degree}} · {{state}}", &[("degree", &s.degree), ("state", &s.state)])
                .into_owned(),
            None => t.with("lists-import-written", "Your file says \"{{name}}\"", &[("name", &written)]).into_owned(),
        };
        let matched = school.is_some();
        let crest = school.as_ref().map(|s| view! { <SchoolCrest slug=s.slug.clone() name=s.name.clone() size=40 /> });
        let program = school.map(|s| {
            let label =
                t.with("lists-import-program-label", "Program for {{school}}", &[("school", &s.name)]).into_owned();
            let options = vec![
                ("ANY".to_owned(), t.s("program-either", "Either program").to_owned()),
                ("REG".to_owned(), labels::program("REG", Some(&s.degree)).to_owned()),
                ("PHD".to_owned(), labels::program("PHD", Some(&s.degree)).to_owned()),
            ];
            view! {
                <div class=format!("w-full sm:w-auto {INDENT} sm:ps-0")>
                    <Select
                        class="w-full max-w-56 sm:w-44"
                        label=label
                        value=Signal::derive(move || row.with(|r| r.program.clone()))
                        options=options
                        on_change=Callback::new(move |v: String| patch(&|r| r.program = v.clone()))
                    />
                </div>
            }
        });
        view! {
            <div class="flex flex-wrap items-center gap-x-3 gap-y-2">
                <label class="flex min-h-11 min-w-0 flex-1 basis-56 items-center gap-3">
                    <Check
                        checked=Signal::derive(move || {
                            matched && fate.get() != Fate::There && row.with(|r| r.include)
                        })
                        disabled=Signal::derive(move || !matched || fate.get() == Fate::There)
                        label=label
                        on_change=Callback::new(move |on| patch(&|r| r.include = on))
                    />
                    {crest}
                    <span class="min-w-0">
                        <span class="medapp-text block break-words">{title}</span>
                        <span class="medapp-meta block break-words">{meta}</span>
                    </span>
                </label>
                {program}
            </div>
        }
    };
    let note = move || {
        let words = match fate.get() {
            Fate::There => {
                t.s("lists-import-there-program", "Already on this list. Choose another program to add it again.")
            }
            Fate::Duplicate => t.s("lists-import-duplicate", "Named twice in your file; added once."),
            Fate::Unmatched => t.s("lists-import-unmatched", "Could not match this name to one school. Pick it below."),
            _ => return None,
        };
        Some(view! { <p class=format!("medapp-meta mt-1 {INDENT}")>{words}</p> })
    };
    let unmatched = Memo::new(move |_| school.with(Option::is_none));
    let picker = move || {
        unmatched.get().then(|| {
            let written = row.with_untracked(|r| r.school_name.clone());
            let label =
                t.with("import-pick-search", "Pick the school for \"{{name}}\"", &[("name", &written)]).into_owned();
            view! {
                <div class=INDENT>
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
                </div>
            }
        })
    };
    view! { <li>{head} {note} {picker}</li> }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(slug: Option<&str>, program: &str, include: bool) -> EditRow {
        EditRow {
            key: String::new(),
            school_name: String::new(),
            school: slug.map(|slug| School {
                slug: slug.into(),
                name: slug.into(),
                short_name: slug.into(),
                degree: "MD".into(),
                state: String::new(),
                city: String::new(),
            }),
            program: program.into(),
            include,
        }
    }

    #[test]
    fn only_rows_that_will_be_added_are_sent() {
        let rows = [
            row(Some("duke"), "ANY", true),
            row(Some("duke"), "ANY", true),
            row(Some("ucsf"), "REG", true),
            row(Some("yale"), "ANY", false),
            row(None, "ANY", true),
        ];
        let existing: Holds = ["ucsf|REG".to_owned()].into();
        assert_eq!(fates(&rows, &existing), [Fate::Add, Fate::Duplicate, Fate::There, Fate::Skip, Fate::Unmatched]);
        assert_eq!(
            save_body(&rows, &existing, None, "  Mine "),
            json!({"target": {"newList": "Mine"}, "items": [{"slug": "duke", "program": "ANY"}]})
        );
        assert_eq!(save_body(&rows, &existing, Some("l1"), "x")["target"], json!({"listId": "l1"}));
    }
}
