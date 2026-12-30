//! One tracked application (`ApplicationRow.tsx`), its milestone form, the chance and silence lines, and the timeline.
//! Nothing is optimistic: a form closes only after the server has answered and the tracker has been read again.

use leptos::prelude::*;
use serde_json::json;
use site_ui::i18n::{Locale, use_t};
use site_ui::icons::{Icon, icon};
use site_ui::islands::menu::{MenuItem, MenuState};

use super::data::{Application, Chance, Held, Milestone};
use super::net::{self, Refused};
use super::widgets::{RowMenu, Select};
use super::{rules, sections};
use crate::ui::labels;
use crate::ui::status::{Status, StatusIcon};
use crate::ui::when::EventTime;
use crate::web;

#[derive(Clone, PartialEq)]
enum Panel {
    None,
    /// A new milestone, or the one being edited.
    Milestone(Option<Milestone>),
    Notes,
}

fn step_icon(kind: &str) -> AnyView {
    match Status::of(kind) {
        Some(status) => view! { <StatusIcon status=status size="sm" /> }.into_any(),
        None => {
            let what = if kind == "COMPLETE" { Icon::ClipboardCheck } else { Icon::Send };
            view! {
                <span class="medapp-status-icon medapp-status-icon--sm medapp-status--plain" aria-hidden="true">
                    {icon(what, "")}
                </span>
            }
            .into_any()
        }
    }
}

/// The words of a step, in its status hue when it has one.
fn step_words(kind: &str) -> AnyView {
    let words = labels::milestone(kind);
    match Status::of(kind) {
        Some(status) => {
            view! { <span class=format!("medapp-status-text medapp-status--{}", status.stem())>{words}</span> }
                .into_any()
        }
        None => words.into_any(),
    }
}

#[component]
pub fn ApplicationRow(
    app: Memo<Application>,
    cycle_year: i32,
    /// Whether this cycle shares anonymously: the remove confirmation says shared events go too.
    #[prop(into)]
    sharing: Signal<bool>,
) -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let panel = RwSignal::new(Panel::None);
    let menu = MenuState::new();
    let notes = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let id = app.with_untracked(|a| a.id.clone());
    let path = StoredValue::new(format!("/api/medschools/me/tracker/applications/{id}"));
    let chance = Memo::new(move |_| {
        held.chances.data.get().and_then(|c| c.chances.iter().find(|c| c.application_id == id).cloned())
    });

    // One write at a time, its refusal under the row.
    let guarded = move |method: &'static str, body: Option<serde_json::Value>, done: Option<Panel>| {
        busy.set(true);
        error.set(None);
        let path = path.get_value();
        web::spawn(async move {
            match net::write(method, &path, body).await {
                Ok(()) => {
                    held.refresh().await;
                    if let Some(next) = done {
                        let _ = panel.try_set(next);
                    }
                }
                Err(refused) => {
                    let _ = error.try_set(Some(refused.text()));
                }
            }
            let _ = busy.try_set(false);
        });
    };

    let remove = move || {
        let short = app.with_untracked(|a| a.school.short_name.clone());
        let title =
            t.with("tracker-remove-title", "Remove {{school}} from your tracker?", &[("school", &short)]).into_owned();
        let words = if sharing.get_untracked() {
            t.s(
                "tracker-remove-shared",
                "Its milestones are deleted, and any you shared anonymously are removed from the public pages at once. The public totals follow at the next daily update.",
            )
        } else {
            t.s("tracker-remove-private", "Its milestones and notes are deleted.")
        };
        web::spawn(async move {
            let label = t.s("tracker-remove", "Remove").to_owned();
            if web::confirm(title, Some(words.to_owned()), Some(label), true).await {
                guarded("DELETE", None, None);
            }
        });
    };
    let edit_notes = move || {
        notes.set(app.with_untracked(|a| a.notes.clone().unwrap_or_default()));
        panel.set(Panel::Notes);
    };
    let add = move || panel.set(Panel::Milestone(None));

    let school = app.with_untracked(|a| a.school.clone());
    let name = if school.active {
        view! {
            <a href=format!("/med/{}", school.slug) class="medapp-name">
                {school.name.clone()}
            </a>
        }
        .into_any()
    } else {
        view! { <span class="medapp-name">{school.name.clone()}</span> }.into_any()
    };
    let meta = move || {
        app.with(|a| {
            t.with(
                "tracker-school-meta",
                "{{degree}} · {{state}} · {{program}}",
                &[
                    ("degree", &a.school.degree),
                    ("state", &a.school.state),
                    ("program", &labels::program(&a.program, Some(&a.school.degree))),
                ],
            )
            .into_owned()
        })
    };
    let actions =
        t.with("tracker-row-actions", "Actions for {{school}}", &[("school", &school.short_name)]).into_owned();

    let steps = move || {
        let list = app.with(|a| a.milestones.clone());
        if list.is_empty() {
            return view! {
                <div class="mt-2">
                    <button
                        type="button"
                        class="medapp-btn medapp-btn--tertiary -ms-3"
                        on:click=move |_| add()
                    >
                        {icon(Icon::Plus, "size-4")}
                        {t.s("tracker-add-milestone", "Add milestone")}
                    </button>
                </div>
            }
            .into_any();
        }
        view! {
            <ul class="medapp-steps">
                {list
                    .into_iter()
                    .map(|m| {
                        let label = t
                            .with(
                                "tracker-milestone-line",
                                "{{type}}, {{date}}",
                                &[
                                    ("type", &labels::milestone(&m.kind)),
                                    ("date", &rules::day_words(&m.date, false)),
                                ],
                            )
                            .into_owned();
                        let edit = t
                            .with("tracker-milestone-edit", "Edit {{milestone}}", &[("milestone", &label)])
                            .into_owned();
                        let chosen = m.clone();
                        view! {
                            <li>
                                <button
                                    type="button"
                                    class="medapp-step"
                                    aria-label=edit
                                    on:click=move |_| panel.set(Panel::Milestone(Some(chosen.clone())))
                                >
                                    {step_icon(&m.kind)}
                                    <span class="medapp-step__label">{step_words(&m.kind)}</span>
                                    <EventTime iso=m.date.clone() day_only=true nested=true class="medapp-date" />
                                </button>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    };

    let note = move || {
        let text = app.with(|a| a.notes.clone()).filter(|n| !n.is_empty())?;
        (panel.get() != Panel::Notes).then(|| {
            view! {
                <button type="button" class="medapp-notebtn" on:click=move |_| edit_notes()>
                    <span class="sr-only">{format!("{} ", t.s("tracker-edit-notes", "Edit notes"))}</span>
                    {text}
                </button>
            }
        })
    };

    let open = Memo::new(move |_| panel.get());
    let form = move || match open.get() {
        Panel::None => ().into_any(),
        Panel::Milestone(editing) => view! {
            <MilestoneForm
                cycle_year=cycle_year
                existing=app.with_untracked(|a| a.milestones.clone())
                editing=editing
                path=path.get_value()
                on_done=Callback::new(move |()| panel.set(Panel::None))
            />
        }
        .into_any(),
        Panel::Notes => view! {
            <form
                class="medapp-stack medapp-subrule"
                on:submit=move |e| {
                    e.prevent_default();
                    let text = notes.get_untracked();
                    let text = (!text.trim().is_empty()).then_some(text);
                    guarded("PATCH", Some(json!({ "notes": text })), Some(Panel::None));
                }
            >
                <textarea
                    class="medapp-field"
                    dir="auto"
                    aria-label=t.s("tracker-notes-label", "Notes")
                    maxlength=rules::TRACKER_NOTES.to_string()
                    rows="3"
                    disabled=move || busy.get()
                    prop:value=move || notes.get()
                    on:input=move |e| notes.set(event_target_value(&e))
                >
                    {notes.get_untracked()}
                </textarea>
                <div class="medapp-actions">
                    <button
                        type="submit"
                        class="medapp-btn"
                        aria-busy=move || busy.get().then_some("true")
                        disabled=move || busy.get()
                    >
                        {t.s("tracker-save", "Save")}
                    </button>
                    <button
                        type="button"
                        class="medapp-btn medapp-btn--tertiary"
                        disabled=move || busy.get()
                        on:click=move |_| panel.set(Panel::None)
                    >
                        {t.s("tracker-cancel", "Cancel")}
                    </button>
                </div>
            </form>
        }
        .into_any(),
    };

    view! {
        <li class="medapp-item">
            <div class="medapp-item__head">
                <div class="medapp-item__title">
                    {name}
                    <p class="medapp-meta">{meta}</p>
                </div>
                <div class="medapp-item__actions">
                    <RowMenu state=menu label=actions menu_label=t.s("tracker-row-menu", "School actions")>
                        <MenuItem
                            icon=Icon::Plus.data()
                            on_select=Callback::new(move |()| {
                                menu.close();
                                add();
                            })
                        >
                            {t.s("tracker-add-milestone", "Add milestone")}
                        </MenuItem>
                        <MenuItem
                            icon=Icon::Pencil.data()
                            on_select=Callback::new(move |()| {
                                menu.close();
                                edit_notes();
                            })
                        >
                            {t.s("tracker-edit-notes", "Edit notes")}
                        </MenuItem>
                        <MenuItem
                            icon=Icon::Trash2.data()
                            danger=true
                            on_select=Callback::new(move |()| {
                                menu.close();
                                remove();
                            })
                        >
                            {t.s("tracker-remove", "Remove")}
                        </MenuItem>
                    </RowMenu>
                </div>
            </div>
            {steps}
            {move || chance.get().map(|c| view! { {silence_line(&c)} {chance_line(&c)} })}
            {note}
            {form}
            {move || error.get().map(|e| view! { <p class="medapp-meta mt-2" role="alert">{e}</p> })}
        </li>
    }
}

/// Add or edit one milestone. Adding offers only the types not set yet; editing fixes the type.
#[component]
fn MilestoneForm(
    cycle_year: i32,
    existing: Vec<Milestone>,
    editing: Option<Milestone>,
    /// The application's address.
    path: String,
    on_done: Callback<()>,
) -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let set: Vec<&str> = existing.iter().map(|m| m.kind.as_str()).collect();
    let types: Vec<String> = match &editing {
        Some(m) => vec![m.kind.clone()],
        None => rules::unset_types(&set).into_iter().map(str::to_owned).collect(),
    };
    let cancel = move || {
        view! {
            <button type="button" class="medapp-btn medapp-btn--tertiary" on:click=move |_| on_done.run(())>
                {t.s("tracker-cancel", "Cancel")}
            </button>
        }
    };
    if types.is_empty() {
        return view! {
            <div class="medapp-actions medapp-subrule">
                <p class="medapp-meta">
                    {t.s("tracker-milestones-all-set", "Every milestone is already set for this school.")}
                </p>
                {cancel()}
            </div>
        }
        .into_any();
    }
    let kind = RwSignal::new(types[0].clone());
    let date = RwSignal::new(editing.as_ref().map(|m| m.date.clone()).unwrap_or_default());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let (min, max) = rules::date_window(cycle_year, web::now());
    let path = StoredValue::new(path);
    let send = move |method: &'static str, body: Option<serde_json::Value>| {
        busy.set(true);
        error.set(None);
        let at = format!("{}/milestones/{}", path.get_value(), kind.get_untracked());
        web::spawn(async move {
            match net::write(method, &at, body).await {
                Ok(()) => {
                    held.refresh().await;
                    on_done.try_run(());
                }
                Err(refused) => {
                    let _ = error.try_set(Some(Refused::text(&refused)));
                    let _ = busy.try_set(false);
                }
            }
        });
    };
    let options: Vec<(String, String)> = types.into_iter().map(|k| (k.clone(), labels::milestone(&k).into())).collect();
    let fixed = editing.is_some();
    let type_label = t.s("tracker-milestone-type", "Milestone");
    view! {
        <form
            class="medapp-form medapp-subrule"
            on:submit=move |e| {
                e.prevent_default();
                let day = date.get_untracked();
                if !day.is_empty() {
                    send("PUT", Some(json!({ "date": day })));
                }
            }
        >
            <label class="medapp-fieldset">
                <span class="medapp-label">{type_label}</span>
                <Select
                    label=type_label
                    value=kind
                    options=options
                    on_change=Callback::new(move |v| kind.set(v))
                    disabled=Signal::derive(move || fixed || busy.get())
                />
            </label>
            <label class="medapp-fieldset">
                <span class="medapp-label">{t.s("tracker-milestone-date", "Date")}</span>
                <input
                    type="date"
                    class="medapp-field"
                    required=true
                    min=min
                    max=max
                    value=date.get_untracked()
                    disabled=move || busy.get()
                    prop:value=move || date.get()
                    on:input=move |e| date.set(event_target_value(&e))
                />
            </label>
            <div class="medapp-actions">
                <button
                    type="submit"
                    class="medapp-btn"
                    aria-busy=move || busy.get().then_some("true")
                    disabled=move || busy.get() || date.with(String::is_empty)
                >
                    {t.s("tracker-save", "Save")}
                </button>
                {fixed
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                class="medapp-btn medapp-btn--danger"
                                disabled=move || busy.get()
                                aria-label=t.s("tracker-milestone-remove-label", "Remove milestone")
                                on:click=move |_| send("DELETE", None)
                            >
                                {t.s("tracker-milestone-remove", "Remove")}
                            </button>
                        }
                    })}
                <button
                    type="button"
                    class="medapp-btn medapp-btn--tertiary"
                    disabled=move || busy.get()
                    on:click=move |_| on_done.run(())
                >
                    {t.s("tracker-cancel", "Cancel")}
                </button>
            </div>
            {move || error.get().map(|e| view! { <p class="medapp-meta basis-full" role="alert">{e}</p> })}
        </form>
    }
    .into_any()
}

/// `12%` as the page's language writes it.
fn percent(of_hundred: f64) -> String {
    #[cfg(feature = "hydrate")]
    {
        let options = js_sys::Object::new();
        for (key, value) in [("style", "percent".into()), ("maximumFractionDigits", wasm_bindgen::JsValue::from(0))] {
            let _ = js_sys::Reflect::set(&options, &key.into(), &value);
        }
        let locales = js_sys::Array::of1(&Locale::current().code.into());
        let format = js_sys::Intl::NumberFormat::new(&locales, &options).format();
        if let Ok(text) = format.call1(&wasm_bindgen::JsValue::NULL, &(of_hundred / 100.0).into())
            && let Some(text) = text.as_string()
        {
            return text;
        }
    }
    let _ = Locale::current();
    format!("{}%", of_hundred.round())
}

/// The invite chance: nothing for a closed application.
fn chance_line(chance: &Chance) -> Option<impl IntoView + use<>> {
    let t = use_t("medschools");
    if chance.status == "closed" {
        return None;
    }
    // Numbers and dates sit in first-strong isolates.
    let iso = |v: String| format!("\u{2068}{v}\u{2069}");
    let mut lead = None;
    let mut horizons = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    match chance.status.as_str() {
        "estimate" => {
            lead = Some(t.s("chance-lead", "If you have not heard by today, the chance of an interview invite:"));
            horizons = chance
                .points
                .iter()
                .map(|p| {
                    let (day, pct) = (iso(rules::day_words(&p.on, false)), iso(percent(p.percent)));
                    t.with("chance-horizon", "by {{date}} · {{percent}}", &[("percent", &pct), ("date", &day)])
                        .into_owned()
                })
                .collect();
            if let (Some(as_of), Some(basis)) = (&chance.as_of, chance.basis) {
                lines.push(
                    t.with(
                        "chance-basis",
                        "Estimate as of {{date}}, from at least {{n}} members' applications at this school.",
                        &[("date", &rules::day_words(as_of, false)), ("n", &sections::number(basis))],
                    )
                    .into_owned(),
                );
            }
        }
        "thin" => lines.push(
            t.s("chance-thin", "Not enough data yet for an estimate here. It needs at least 20 members at this school.")
                .into(),
        ),
        "no-complete" => lines.push(
            t.s(
                "chance-no-complete-or-secondary",
                "Add the date your application was complete, or the date you submitted the secondary, to see an estimate.",
            )
            .into(),
        ),
        "not-complete-yet" => lines.push(
            if chance.complete_from.as_deref() == Some("secondary-submitted") {
                t.s(
                    "chance-not-complete-yet-secondary",
                    "The secondary submitted date is still ahead. The estimate starts once it has passed.",
                )
            } else {
                t.s("chance-not-complete-yet", "The complete date is still ahead. The estimate starts once it has passed.")
            }
            .into(),
        ),
        "invited" => {
            let day = chance.invited_on.as_deref().map(|d| rules::day_words(d, false)).unwrap_or_default();
            lines.push(t.with("chance-invited", "Invited on {{date}}.", &[("date", &day)]).into_owned());
        }
        "beyond" => lines.push(
            t.s("chance-beyond", "Too few comparable applications are still waiting at this point for an estimate.")
                .into(),
        ),
        _ => {}
    }
    if lines.is_empty() && horizons.is_empty() {
        return None;
    }
    Some(view! {
        <div class="medapp-aside" data-chance=chance.status.clone()>
            {lead.map(|l| view! { <p class="medapp-meta">{l}</p> })}
            {(!horizons.is_empty())
                .then(|| {
                    view! {
                        <ul class="medapp-horizons">
                            {horizons.into_iter().map(|h| view! { <li>{h}</li> }).collect_view()}
                        </ul>
                    }
                })}
            {lines.into_iter().map(|line| view! { <p class="medapp-meta">{line}</p> }).collect_view()}
        </div>
    })
}

/// The silence check: the weeks since complete, beside when invites tracked for this school came.
fn silence_line(chance: &Chance) -> Option<impl IntoView + use<>> {
    let t = use_t("medschools");
    let weeks = chance.waiting_weeks?;
    let typical = match chance.status.as_str() {
        "thin" => None,
        "estimate" | "beyond" => chance.typical.as_ref(),
        _ => return None,
    };
    let secondary = chance.complete_from.as_deref() == Some("secondary-submitted");
    let n = usize::try_from(weeks).unwrap_or(0);
    let waited = match (secondary, weeks) {
        (true, 0) => t
            .s("silence-waited-zero-secondary", "No reply yet: less than a week since your secondary was submitted.")
            .to_owned(),
        (true, _) => t
            .count(
                "silence-waited-secondary",
                "No reply yet: {{n}} week since your secondary was submitted.",
                "No reply yet: {{n}} weeks since your secondary was submitted.",
                n,
            )
            .replace("{{n}}", &weeks.to_string()),
        (false, 0) => t.s("silence-waited-zero", "No reply yet: less than a week since complete.").to_owned(),
        (false, _) => t
            .count(
                "silence-waited",
                "No reply yet: {{n}} week since complete.",
                "No reply yet: {{n}} weeks since complete.",
                n,
            )
            .replace("{{n}}", &weeks.to_string()),
    };
    let mut lines: Vec<String> = Vec::new();
    let mut at = "plain";
    if chance.status == "thin" {
        at = "thin";
        lines.push(t.s("silence-thin", "Not enough shared data for this school yet.").into());
    } else if let Some(w) = typical {
        at = rules::silence_position(weeks, w.half_week, w.most_week, w.last_week);
        lines.push(
            t.with(
                "silence-typical",
                "Half of the invites tracked for this school came by week {{half}}, and most by week {{most}}.",
                &[("half", &w.half_week), ("most", &w.most_week)],
            )
            .into_owned(),
        );
        if at == "beyond-range" {
            lines.push(
                t.with(
                    "silence-beyond",
                    "Tracked members are counted through week {{last}}; your wait is past that.",
                    &[("last", &w.last_week)],
                )
                .into_owned(),
            );
        }
    }
    Some(view! {
        <div class="medapp-aside" data-silence=at>
            <p class="medapp-text font-medium">{waited}</p>
            {lines.into_iter().map(|line| view! { <p class="medapp-meta">{line}</p> }).collect_view()}
        </div>
    })
}

/// The member's own milestones across every school, oldest first, each with the wait since the step before it.
pub fn timeline(apps: &[Application]) -> Option<impl IntoView + use<>> {
    let t = use_t("medschools");
    let mut rows: Vec<(&Application, &Milestone)> =
        apps.iter().flat_map(|a| a.milestones.iter().map(move |m| (a, m))).collect();
    if rows.is_empty() {
        return None;
    }
    let order = |kind: &str| rules::MILESTONE_TYPES.iter().position(|t| *t == kind);
    rows.sort_by(|(a, m), (b, n)| {
        (&m.date, &a.school.name, &a.id, order(&m.kind)).cmp(&(&n.date, &b.school.name, &b.id, order(&n.kind)))
    });
    let items = rows
        .into_iter()
        .map(|(app, m)| {
            let steps: Vec<(&str, &str)> = app.milestones.iter().map(|m| (m.kind.as_str(), m.date.as_str())).collect();
            let wait = rules::wait(&steps, &m.kind, &m.date);
            let short = &app.school.short_name;
            let words = match Status::of(&m.kind) {
                Some(_) => view! {
                    <span>
                        {step_words(&m.kind)}
                        {format!(" {}", t.with("timeline-entry-school", "· {{school}}", &[("school", short)]))}
                    </span>
                }
                .into_any(),
                None => view! {
                    <span>
                        {t
                            .with(
                                "timeline-entry",
                                "{{milestone}} · {{school}}",
                                &[("milestone", &labels::milestone(&m.kind)), ("school", short)],
                            )
                            .into_owned()}
                    </span>
                }
                .into_any(),
            };
            let wait = wait.map(|(days, since)| {
                let n = usize::try_from(days).unwrap_or(0);
                let text = t
                    .count("timeline-wait", "{{n}} day after {{since}}", "{{n}} days after {{since}}", n)
                    .replace("{{n}}", &sections::number(u32::try_from(days).unwrap_or(0)))
                    .replace("{{since}}", labels::milestone(since));
                view! { <span class="medapp-timeline__wait">{text}</span> }
            });
            view! {
                <li>
                    <EventTime iso=m.date.clone() day_only=true />
                    {step_icon(&m.kind)}
                    <span class="medapp-timeline__body">{words} {wait}</span>
                </li>
            }
        })
        .collect_view();
    Some(view! {
        <section class="medapp-section medapp-section--panel" aria-labelledby="med-timeline-heading" data-timeline="">
            <h2 id="med-timeline-heading" class="medapp-h2">
                {t.s("timeline-heading", "Timeline")}
            </h2>
            <p class="medapp-meta">{t.s("timeline-private", "Only you can see this.")}</p>
            <ol class="medapp-timeline">{items}</ol>
        </section>
    })
}
